//! The device timeline: queue work (finish, submit, uploads, present) runs in
//! order on one thread per device instead of in the JS call, as a browser's GPU
//! process does. Calls that need the queue's results first wait for it to drain.
//!
//! Callbacks into JS go through the JS thread's loop where there is one (Android,
//! Apple), else wait for the JS thread's next call into WebGPU.

use std::cell::RefCell;
use std::sync::{mpsc, Arc, OnceLock};

use crate::thread_poster::ThreadPoster;

type Job = Box<dyn FnOnce() + Send>;

/// An error scope open on the JS thread. Work queued while it was open reports
/// into it from the queue thread.
#[derive(Debug)]
pub(crate) struct ScopeSlot {
    filter: wgt::error::ErrorFilter,
    error: parking_lot::Mutex<Option<wgt::error::Error>>,
}

impl ScopeSlot {
    pub(crate) fn new(filter: wgt::error::ErrorFilter) -> Arc<Self> {
        Arc::new(ScopeSlot {
            filter,
            error: parking_lot::Mutex::new(None),
        })
    }

    pub(crate) fn take(&self) -> Option<wgt::error::Error> {
        self.error.lock().take()
    }
}

/// The scopes open when a call was made.
#[derive(Clone, Default)]
pub(crate) struct ScopeSnapshot(pub(crate) Vec<Arc<ScopeSlot>>);

impl PartialEq for ScopeSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .zip(&other.0)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

struct PendingSubmit {
    queue: Arc<wgpu_core::device::queue::Queue>,
    scopes: ScopeSnapshot,
    buffers: Vec<Arc<wgpu_core::command::CommandBuffer>>,
}

thread_local! {
    static CURRENT_SCOPES: RefCell<Option<ScopeSnapshot>> = const { RefCell::new(None) };
    static PENDING_SUBMIT: RefCell<Option<PendingSubmit>> = const { RefCell::new(None) };
    #[cfg(test)]
    static TEST_FLUSH_HOOKS: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(Vec::new()) };
}

fn has_pending_submit() -> bool {
    let has_buffers = PENDING_SUBMIT.with(|cell| cell.borrow().is_some());
    #[cfg(test)]
    if TEST_FLUSH_HOOKS.with(|cell| !cell.borrow().is_empty()) {
        return true;
    }
    has_buffers
}

pub(crate) fn defer_submit(
    queue: Arc<wgpu_core::device::queue::Queue>,
    scopes: ScopeSnapshot,
    mut buffers: Vec<Arc<wgpu_core::command::CommandBuffer>>,
) {
    if buffers.is_empty() {
        return;
    }
    let needs_flush = PENDING_SUBMIT.with(|cell| {
        cell.borrow().as_ref().is_some_and(|pending| {
            !Arc::ptr_eq(&pending.queue, &queue) || pending.scopes != scopes
        })
    });
    if needs_flush {
        flush_pending_submit();
    }
    PENDING_SUBMIT.with(|cell| {
        let mut borrow = cell.borrow_mut();
        match borrow.as_mut() {
            Some(pending) => pending.buffers.append(&mut buffers),
            None => {
                *borrow = Some(PendingSubmit {
                    queue,
                    scopes,
                    buffers,
                });
            }
        }
    });
}

pub(crate) fn flush_pending_submit() -> Option<wgpu_core::SubmissionIndex> {
    let result = PENDING_SUBMIT
        .with(|cell| cell.borrow_mut().take())
        .and_then(|pending| with_scopes(&pending.scopes, || pending.queue.submit(&pending.buffers)));
    #[cfg(test)]
    {
        let hooks = TEST_FLUSH_HOOKS.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
        for hook in hooks {
            hook();
        }
    }
    result
}

pub(crate) fn submit_now_with_pending(
    queue: &Arc<wgpu_core::device::queue::Queue>,
    scopes: ScopeSnapshot,
    extra_buffer: Arc<wgpu_core::command::CommandBuffer>,
) -> Option<wgpu_core::SubmissionIndex> {
    let mut extra = Some(extra_buffer);
    let coalesced = PENDING_SUBMIT.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(pending) = borrow.as_mut() {
            if Arc::ptr_eq(&pending.queue, queue) && pending.scopes == scopes {
                pending.buffers.push(extra.take().unwrap());
                return true;
            }
        }
        false
    });
    if coalesced {
        return flush_pending_submit();
    }
    flush_pending_submit();
    with_scopes(&scopes, || queue.submit(&[extra.unwrap()]))
}

fn filter_of(error: &wgt::error::Error) -> wgt::error::ErrorFilter {
    match error {
        wgt::error::Error::OutOfMemory { .. } => wgt::error::ErrorFilter::OutOfMemory,
        wgt::error::Error::Validation { .. } => wgt::error::ErrorFilter::Validation,
        _ => wgt::error::ErrorFilter::Internal,
    }
}

/// Runs `f` with errors reported into `scopes`.
pub(crate) fn with_scopes<R>(scopes: &ScopeSnapshot, f: impl FnOnce() -> R) -> R {
    let previous = CURRENT_SCOPES.with(|current| current.replace(Some(scopes.clone())));
    let result = f();
    CURRENT_SCOPES.with(|current| *current.borrow_mut() = previous);
    result
}

/// Stores `error` in the innermost matching scope of the running job. Hands it
/// back if there is none: it is uncaptured.
pub(crate) fn capture(error: wgt::error::Error) -> Result<(), wgt::error::Error> {
    CURRENT_SCOPES.with(|current| {
        let current = current.borrow();
        let Some(scopes) = current.as_ref() else {
            return Err(error);
        };
        let filter = filter_of(&error);
        match scopes.0.iter().rev().find(|slot| slot.filter == filter) {
            Some(slot) => {
                let mut slot = slot.error.lock();
                if slot.is_none() {
                    *slot = Some(error);
                }
                Ok(())
            }
            None => Err(error),
        }
    })
}

/// Display priority, like a browser's GPU thread: frames wait on this thread.
fn raise_priority() {
    #[cfg(target_os = "android")]
    unsafe {
        // THREAD_PRIORITY_DISPLAY
        libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, -4);
    }
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    unsafe {
        // QOS_CLASS_USER_INTERACTIVE, as the main thread.
        extern "C" {
            fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
        }
        pthread_set_qos_class_self_np(0x21, 0);
    }
}

pub(crate) struct QueueThread {
    /// Work recorded since the last send: sent together, one wakeup per batch.
    recorded: parking_lot::Mutex<Vec<Job>>,
    sender: parking_lot::Mutex<Option<mpsc::Sender<Job>>>,
    pending: Arc<(parking_lot::Mutex<usize>, parking_lot::Condvar)>,
    poster: Option<Arc<ThreadPoster>>,
    js_thread: std::thread::ThreadId,
    /// Callbacks for the JS thread when it has no loop to post to.
    for_js: parking_lot::Mutex<Vec<Job>>,
    worker: OnceLock<std::thread::ThreadId>,
}

impl QueueThread {
    fn new() -> Self {
        QueueThread {
            recorded: parking_lot::Mutex::new(Vec::new()),
            sender: parking_lot::Mutex::new(None),
            pending: Arc::default(),
            poster: ThreadPoster::for_current_thread(),
            js_thread: std::thread::current().id(),
            for_js: parking_lot::Mutex::new(Vec::new()),
            worker: OnceLock::new(),
        }
    }

    fn on_worker(&self) -> bool {
        self.worker.get() == Some(&std::thread::current().id())
    }

    /// Runs `job` after everything queued before it, without waking the queue
    /// thread: it goes with the next `enqueue`, `flush` or `drain`.
    pub(crate) fn record(&self, job: Job) {
        if self.on_worker() {
            job();
            return;
        }
        self.deliver_to_js();
        self.recorded.lock().push(job);
    }

    /// Runs `job` after everything queued before it.
    pub(crate) fn enqueue(&self, job: Job) {
        self.record(job);
        self.flush();
    }

    /// Sends what was recorded.
    pub(crate) fn flush(&self) {
        let jobs = std::mem::take(&mut *self.recorded.lock());
        if jobs.is_empty() {
            return;
        }
        self.send(Box::new(move || {
            for job in jobs {
                job();
            }
        }));
    }

    fn send(&self, job: Job) {
        *self.pending.0.lock() += 1;
        let mut sender = self.sender.lock();
        let sender = sender.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let pending = Arc::clone(&self.pending);
            let handle = std::thread::Builder::new()
                .name("webgpu-queue".into())
                .spawn(move || {
                    raise_priority();
                    while let Ok(mut job) = rx.recv() {
                        loop {
                            job();
                            match rx.try_recv() {
                                Ok(next) => {
                                    *pending.0.lock() -= 1;
                                    job = next;
                                    continue;
                                }
                                Err(_) => {
                                    while has_pending_submit() {
                                        flush_pending_submit();
                                    }
                                    let mut count = pending.0.lock();
                                    *count -= 1;
                                    if *count == 0 {
                                        pending.1.notify_all();
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    while has_pending_submit() {
                        flush_pending_submit();
                    }
                })
                .expect("webgpu queue thread");
            let _ = self.worker.set(handle.thread().id());
            tx
        });
        if let Err(mpsc::SendError(job)) = sender.send(job) {
            *self.pending.0.lock() -= 1;
            job();
        }
    }

    /// Blocks until everything queued so far has run.
    pub(crate) fn drain(&self) {
        if self.on_worker() {
            while has_pending_submit() {
                flush_pending_submit();
            }
            return;
        }
        self.flush();
        let mut count = self.pending.0.lock();
        while *count > 0 {
            self.pending.1.wait(&mut count);
        }
        drop(count);
        self.deliver_to_js();
    }

    /// Whether `post_to_js` reaches the JS thread without it calling back in.
    pub(crate) fn has_js_loop(&self) -> bool {
        self.poster.is_some()
    }

    /// Runs `task` on the JS thread.
    pub(crate) fn post_to_js(&self, task: Job) {
        if std::thread::current().id() == self.js_thread {
            task();
        } else if let Some(poster) = self.poster.as_ref() {
            poster.post(task);
        } else {
            self.for_js.lock().push(task);
        }
    }

    fn deliver_to_js(&self) {
        if std::thread::current().id() != self.js_thread {
            return;
        }
        let tasks = std::mem::take(&mut *self.for_js.lock());
        for task in tasks {
            task();
        }
    }
}

/// Shared by every object of a device; the thread starts on first use, from the
/// JS thread whose loop callbacks are posted back to.
#[derive(Default)]
pub(crate) struct Timeline(OnceLock<QueueThread>);

impl std::fmt::Debug for Timeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Timeline")
    }
}

impl Timeline {
    pub(crate) fn get(&self) -> &QueueThread {
        self.0.get_or_init(QueueThread::new)
    }

    /// Waits for queued work, if the thread was ever started.
    pub(crate) fn drain(&self) {
        if let Some(thread) = self.0.get() {
            thread.drain();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    fn register_test_flush_hook(hook: impl FnOnce() + 'static) {
        TEST_FLUSH_HOOKS.with(|cell| cell.borrow_mut().push(Box::new(hook)));
    }

    #[test]
    fn drain_flushes_pending_submits_in_order() {
        let timeline = Timeline::default();
        let events = Arc::new(Mutex::new(Vec::new()));

        let e1 = Arc::clone(&events);
        timeline.get().record(Box::new(move || {
            e1.lock().unwrap().push("record-before");
        }));

        let e2 = Arc::clone(&events);
        timeline.get().enqueue(Box::new(move || {
            e2.lock().unwrap().push("enqueue-submit-1");
            let e_flush = Arc::clone(&e2);
            register_test_flush_hook(move || {
                e_flush.lock().unwrap().push("flush-pending-1");
            });
        }));

        let e3 = Arc::clone(&events);
        timeline.get().record(Box::new(move || {
            flush_pending_submit();
            e3.lock().unwrap().push("record-after-flush");
        }));

        let e4 = Arc::clone(&events);
        timeline.get().enqueue(Box::new(move || {
            e4.lock().unwrap().push("enqueue-submit-2");
            let e_flush = Arc::clone(&e4);
            register_test_flush_hook(move || {
                e_flush.lock().unwrap().push("flush-pending-2");
            });
        }));

        timeline.drain();

        assert_eq!(
            *events.lock().unwrap(),
            vec![
                "record-before",
                "enqueue-submit-1",
                "flush-pending-1",
                "record-after-flush",
                "enqueue-submit-2",
                "flush-pending-2",
            ]
        );
    }

    #[test]
    fn idle_wait_flushes_pending_submit_without_drain() {
        let timeline = Timeline::default();
        let (tx, rx) = mpsc::channel();
        let events = Arc::new(Mutex::new(Vec::new()));

        let e1 = Arc::clone(&events);
        timeline.get().enqueue(Box::new(move || {
            e1.lock().unwrap().push("submit-1");
            let e_flush = Arc::clone(&e1);
            let tx_flush = tx.clone();
            register_test_flush_hook(move || {
                e_flush.lock().unwrap().push("idle-flushed");
                let _ = tx_flush.send(());
            });
        }));

        rx.recv_timeout(Duration::from_secs(2))
            .expect("worker thread must flush pending submit before parking on rx.recv()");
        assert_eq!(*events.lock().unwrap(), vec!["submit-1", "idle-flushed"]);
    }

    #[test]
    fn scope_snapshot_equality_uses_slot_identity() {
        let s1 = ScopeSlot::new(wgt::error::ErrorFilter::Validation);
        let s2 = ScopeSlot::new(wgt::error::ErrorFilter::Validation);
        let snap1 = ScopeSnapshot(vec![Arc::clone(&s1)]);
        let snap1_same = ScopeSnapshot(vec![Arc::clone(&s1)]);
        let snap2 = ScopeSnapshot(vec![Arc::clone(&s2)]);

        assert!(snap1 == snap1_same);
        assert!(snap1 != snap2);
        assert!(ScopeSnapshot::default() == ScopeSnapshot::default());
        assert!(snap1 != ScopeSnapshot::default());
    }
}
