//! Runs every threaded WebGL context. Its GL context is created, used, presented and dropped on
//! this one thread, so the JS thread never waits on the driver: calls that return nothing queue up
//! behind each other, and the rest run here while the caller waits. One thread for all of them keeps
//! reads from one context into another (texImage2D from a WebGL canvas) on a single thread.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;

const BATCH_FLUSH_AT: usize = 64;

struct Worker {
    queue: Mutex<VecDeque<Vec<Job>>>,
    signal: Condvar,
}

impl Worker {
    fn push_batch(&self, jobs: Vec<Job>) {
        if jobs.is_empty() {
            return;
        }
        if let Ok(mut queue) = self.queue.lock() {
            queue.push_back(jobs);
        }
        self.signal.notify_one();
    }
}

struct Batch(RefCell<Vec<Job>>);

impl Batch {
    const fn new() -> Self {
        Self(RefCell::new(Vec::new()))
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        let jobs = std::mem::take(self.0.get_mut());
        if jobs.is_empty() {
            return;
        }
        if let Some(worker) = worker() {
            worker.push_batch(jobs);
        } else {
            for job in jobs {
                job();
            }
        }
    }
}

static WORKER: OnceLock<Option<Arc<Worker>>> = OnceLock::new();

/// Threaded canvases (WebGL here, 2D on its render thread) with a frame waiting behind another
/// that hasn't reached the screen yet: the GPU is behind them. One count per JS thread.
pub(crate) type Behind = &'static AtomicU32;

thread_local! {
    // Leaked: JS reads it as memory.
    static BEHIND: Behind = Box::leak(Box::new(AtomicU32::new(0)));
    static ON_GL_THREAD: Cell<bool> = const { Cell::new(false) };
    /// Work tried again until it's done (`retry`), by key.
    static RETRIES: RefCell<Vec<(usize, Box<dyn FnMut() -> bool>)>> = const { RefCell::new(Vec::new()) };
    static BATCH: Batch = const { Batch::new() };
}

/// How soon an idle thread tries its retries again.
const RETRY_AFTER: Duration = Duration::from_millis(4);

fn worker() -> Option<Arc<Worker>> {
    WORKER
        .get_or_init(|| {
            let worker = Arc::new(Worker {
                queue: Mutex::new(VecDeque::new()),
                signal: Condvar::new(),
            });
            let shared = Arc::clone(&worker);
            std::thread::Builder::new()
                .name("nsc-webgl".to_owned())
                .spawn(move || run(shared))
                .ok()
                .map(|_| worker)
        })
        .clone()
}

fn raise_priority() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        // XAML surfaces are drawn from here.
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    #[cfg(target_os = "android")]
    unsafe {
        // THREAD_PRIORITY_DISPLAY, for this thread only.
        libc::setpriority(libc::PRIO_PROCESS, 0, -4);
    }
    #[cfg(any(
        target_os = "ios",
        target_os = "tvos",
        target_os = "visionos",
        target_os = "macos"
    ))]
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

fn run(worker: Arc<Worker>) {
    raise_priority();
    ON_GL_THREAD.with(|on| on.set(true));
    let mut batches: Vec<Vec<Job>> = Vec::new();
    loop {
        {
            let Ok(mut queue) = worker.queue.lock() else {
                return;
            };
            while queue.is_empty() {
                if RETRIES.with(|retries| retries.borrow().is_empty()) {
                    queue = match worker.signal.wait(queue) {
                        Ok(queue) => queue,
                        Err(_) => return,
                    };
                    continue;
                }
                let timed_out;
                (queue, timed_out) = match worker.signal.wait_timeout(queue, RETRY_AFTER) {
                    Ok((queue, timeout)) => (queue, timeout.timed_out()),
                    Err(_) => return,
                };
                if timed_out {
                    break;
                }
            }
            batches.extend(queue.drain(..));
        }
        for batch in batches.drain(..) {
            let _display = canvas_core::gpu::gl::lock_display();
            for job in batch {
                job();
            }
        }
        let _display = canvas_core::gpu::gl::lock_display();
        run_retries();
    }
}

fn run_retries() {
    let mut retries = RETRIES.with(|retries| std::mem::take(&mut *retries.borrow_mut()));
    retries.retain_mut(|(_, retry)| retry());
    RETRIES.with(|current| {
        // Registered while they ran: those replace them.
        let mut current = current.borrow_mut();
        retries.retain(|(key, _)| !current.iter().any(|(other, _)| other == key));
        current.append(&mut retries);
    });
}

/// GL thread: runs `f` again after each batch of jobs and every few milliseconds while idle, until
/// it returns false. Replaces an earlier retry for `key`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn retry(key: usize, f: impl FnMut() -> bool + 'static) {
    RETRIES.with(|retries| {
        let mut retries = retries.borrow_mut();
        retries.retain(|(other, _)| *other != key);
        retries.push((key, Box::new(f)));
    });
}

pub(crate) fn cancel_retry(key: usize) {
    RETRIES.with(|retries| retries.borrow_mut().retain(|(other, _)| *other != key));
}

/// Whether contexts can be threaded at all: false if the thread could not be started.
pub(crate) fn available() -> bool {
    worker().is_some()
}

pub(crate) fn on_gl_thread() -> bool {
    ON_GL_THREAD.with(|on| on.get())
}

fn take_batch() -> Vec<Job> {
    BATCH.with(|batch| std::mem::take(&mut *batch.0.borrow_mut()))
}

fn push_and_flush(worker: &Worker, job: Job) {
    let mut jobs = take_batch();
    if jobs.is_empty() {
        jobs.reserve_exact(1);
    }
    jobs.push(job);
    worker.push_batch(jobs);
}

pub(crate) fn flush() {
    if on_gl_thread() {
        return;
    }
    let jobs = take_batch();
    if jobs.is_empty() {
        return;
    }
    match worker() {
        Some(worker) => worker.push_batch(jobs),
        None => {
            for job in jobs {
                job();
            }
        }
    }
}

/// Queues `job` behind every earlier one. On the GL thread itself (a job calling back into the
/// FFI) it runs at once: it belongs to the job that is running.
pub(crate) fn post(job: impl FnOnce() + Send + 'static) {
    if on_gl_thread() {
        job();
        return;
    }
    let Some(worker) = worker() else {
        job();
        return;
    };
    let full = BATCH.with(|batch| {
        let mut batch = batch.0.borrow_mut();
        if batch.is_empty() {
            batch.reserve_exact(BATCH_FLUSH_AT);
        }
        batch.push(Box::new(job));
        (batch.len() >= BATCH_FLUSH_AT).then(|| std::mem::take(&mut *batch))
    });
    if let Some(jobs) = full {
        worker.push_batch(jobs);
    }
}

pub(crate) fn post_and_flush(job: impl FnOnce() + Send + 'static) {
    if on_gl_thread() {
        job();
        return;
    }
    match worker() {
        Some(worker) => push_and_flush(&worker, Box::new(job)),
        None => job(),
    }
}

struct AssertSend<T>(T);

// Only built by `sync`, which blocks until the value has crossed back.
unsafe impl<T> Send for AssertSend<T> {}

/// Runs `f` after every queued job and returns its result, blocking the caller until then. Because
/// the caller waits, `f` may borrow from its stack and needn't be `Send`: nothing else touches what
/// it captures while it runs.
pub(crate) fn sync<R>(f: impl FnOnce() -> R) -> R {
    if on_gl_thread() {
        return f();
    }
    let Some(worker) = worker() else {
        return f();
    };
    let (tx, rx) = mpsc::sync_channel::<AssertSend<R>>(1);
    let f = AssertSend(f);
    let job: Box<dyn FnOnce() + '_> = Box::new(move || {
        let f = f;
        let _ = tx.send(AssertSend((f.0)()));
    });
    // SAFETY: `recv` below doesn't return until the job has run and dropped its captures, so the
    // borrows it holds outlive it, and AssertSend covers the thread hop.
    let job: Job = unsafe { std::mem::transmute::<Box<dyn FnOnce() + '_>, Job>(job) };
    push_and_flush(&worker, job);
    // The WebGL thread takes the display lock for the job.
    match canvas_core::gpu::gl::without_display_lock(|| rx.recv()) {
        Ok(value) => value.0,
        // The job was dropped without running: only if it panicked.
        Err(_) => panic!("webgl thread job failed"),
    }
}

/// Frames a context may have queued before it counts as behind: one being presented, one next.
pub(crate) const BEHIND_AT: u32 = 2;

pub(crate) fn behind_counter() -> Behind {
    BEHIND.with(|behind| *behind)
}

/// A context's queued presents went from `before` to `before + 1`.
pub(crate) fn frame_queued(behind: Behind, before: u32) {
    if before + 1 == BEHIND_AT {
        canvas_behind(behind);
    }
}

/// A context's queued presents went from `before` to `before - 1`.
pub(crate) fn frame_presented(behind: Behind, before: u32) {
    if before == BEHIND_AT {
        canvas_caught_up(behind);
    }
}

pub(crate) fn canvas_behind(behind: Behind) {
    behind.fetch_add(1, Ordering::AcqRel);
}

pub(crate) fn canvas_caught_up(behind: Behind) {
    behind.fetch_sub(1, Ordering::AcqRel);
}

/// How many of the calling thread's threaded canvases are behind. The JS side holds
/// requestAnimationFrame back while any are, as a browser does when its compositor falls behind,
/// rather than queue more work.
#[no_mangle]
pub extern "C" fn canvas_native_canvases_behind() -> u32 {
    behind_counter().load(Ordering::Acquire)
}

/// Where that count lives, for the JS side to read as memory every frame instead of calling in.
#[no_mangle]
pub extern "C" fn canvas_native_canvases_behind_address() -> *const u32 {
    behind_counter().as_ptr()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[test]
    fn buffers_until_threshold_and_flushes_in_fifo_order() {
        let (tx, rx) = mpsc::channel();
        let order = Arc::new(Mutex::new(Vec::new()));
        let count = Arc::new(AtomicUsize::new(0));
        let order_worker = Arc::clone(&order);
        let count_worker = Arc::clone(&count);

        std::thread::spawn(move || {
            for i in 0..BATCH_FLUSH_AT - 1 {
                let order = Arc::clone(&order_worker);
                let count = Arc::clone(&count_worker);
                post(move || {
                    order.lock().unwrap().push(i);
                    count.fetch_add(1, Ordering::SeqCst);
                });
            }
            assert_eq!(count_worker.load(Ordering::SeqCst), 0);

            let order = Arc::clone(&order_worker);
            let count = Arc::clone(&count_worker);
            let tx_first = tx.clone();
            post(move || {
                order.lock().unwrap().push(BATCH_FLUSH_AT - 1);
                count.fetch_add(1, Ordering::SeqCst);
                let _ = tx_first.send(());
            });
            rx.recv_timeout(Duration::from_secs(2))
                .expect("batch should flush automatically at BATCH_FLUSH_AT");
            assert_eq!(count_worker.load(Ordering::SeqCst), BATCH_FLUSH_AT);

            let order = Arc::clone(&order_worker);
            let count = Arc::clone(&count_worker);
            post(move || {
                order.lock().unwrap().push(BATCH_FLUSH_AT);
                count.fetch_add(1, Ordering::SeqCst);
                let _ = tx.send(());
            });
            flush();
            rx.recv_timeout(Duration::from_secs(2))
                .expect("flush should deliver trailing jobs immediately");
        })
        .join()
        .unwrap();

        let recorded = order.lock().unwrap().clone();
        assert_eq!(recorded, (0..=BATCH_FLUSH_AT).collect::<Vec<_>>());
    }

    #[test]
    fn post_and_flush_delivers_trailing_jobs_immediately() {
        let (tx, rx) = mpsc::channel();
        let order = Arc::new(Mutex::new(Vec::new()));
        let order_worker = Arc::clone(&order);

        std::thread::spawn(move || {
            for i in 0..5 {
                let order = Arc::clone(&order_worker);
                post(move || order.lock().unwrap().push(i));
            }
            let order = Arc::clone(&order_worker);
            post_and_flush(move || {
                order.lock().unwrap().push(5);
                let _ = tx.send(());
            });
            rx.recv_timeout(Duration::from_secs(2))
                .expect("post_and_flush should flush immediately");
        })
        .join()
        .unwrap();

        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn sync_flushes_pending_batch_in_order() {
        let order = Arc::new(Mutex::new(Vec::new()));
        let order_worker = Arc::clone(&order);

        std::thread::spawn(move || {
            for i in 0..4 {
                let order = Arc::clone(&order_worker);
                post(move || order.lock().unwrap().push(i));
            }
            let len = sync(|| {
                let mut guard = order_worker.lock().unwrap();
                guard.push(4);
                guard.len()
            });
            assert_eq!(len, 5);
        })
        .join()
        .unwrap();

        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn exiting_thread_flushes_remaining_batch() {
        let (tx, rx) = mpsc::channel();
        let order = Arc::new(Mutex::new(Vec::new()));
        let order_worker = Arc::clone(&order);

        std::thread::spawn(move || {
            for i in 0..3 {
                let order = Arc::clone(&order_worker);
                let tx = (i == 2).then(|| tx.clone());
                post(move || {
                    order.lock().unwrap().push(i);
                    if let Some(tx) = tx {
                        let _ = tx.send(());
                    }
                });
            }
        })
        .join()
        .unwrap();

        rx.recv_timeout(Duration::from_secs(2))
            .expect("Batch::drop should flush on thread exit");
        assert_eq!(*order.lock().unwrap(), vec![0, 1, 2]);
    }
}
