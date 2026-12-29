mod avplayer;
mod frame;
mod gl;
mod planes;
mod render;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use avplayer::*;
use canvas_ohos::arkui;
use napi::bindgen_prelude::{FnArgs, Function, ObjectFinalize, Uint8Array};
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi::{Env, Error, Result};
use napi_derive::napi;

pub use frame::NSCVideoFrame;
use render::Renderer;

type EventCallback<'a> = Function<'a, FnArgs<(String, Option<String>)>, UnknownReturnValue>;
type Emitter = ThreadsafeFunction<
  (String, Option<String>),
  UnknownReturnValue,
  FnArgs<(String, Option<String>)>,
  napi::Status,
  false,
  true,
>;

fn emit(emitter: &Emitter, event: &str, detail: Option<String>) {
  emitter.call((event.to_string(), detail), ThreadsafeFunctionCallMode::NonBlocking);
}

static NEXT_PLAYER: AtomicU64 = AtomicU64::new(1);

thread_local! {
  static VIEWS: RefCell<HashMap<usize, Arc<Renderer>>> = RefCell::new(HashMap::new());
}

enum Source {
  File(File, i64),
  Url(CString),
}

const NO_SEEK: i32 = -1;

struct Player {
  handle: Handle,
  emitter: Arc<Emitter>,
  renderer: Option<Arc<Renderer>>,
  source: Mutex<Option<Source>>,
  state: AtomicI32,
  opened: AtomicBool,
  play: AtomicBool,
  looping: AtomicBool,
  muted: AtomicBool,
  volume: Mutex<f64>,
  /// Milliseconds, until the seek is done.
  seeking: AtomicI32,
}

unsafe impl Send for Player {}
unsafe impl Sync for Player {}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Player {
  fn emit(&self, event: &str, detail: Option<String>) {
    emit(&self.emitter, event, detail);
  }

  fn state(&self) -> i32 {
    self.state.load(Ordering::Acquire)
  }

  fn ready(&self) -> bool {
    matches!(self.state(), PREPARED | PLAYING | PAUSED | COMPLETED)
  }

  fn open_source(&self) {
    let result = match lock(&self.source).as_ref() {
      Some(Source::File(file, size)) => unsafe { OH_AVPlayer_SetFDSource(self.handle, file.as_raw_fd(), 0, *size) },
      Some(Source::Url(url)) => unsafe { OH_AVPlayer_SetURLSource(self.handle, url.as_ptr()) },
      None => return,
    };
    if result != 0 {
      self.emit("error", Some(format!("The source could not be opened ({result})")));
    }
  }

  fn apply_volume(&self) {
    let volume = if self.muted.load(Ordering::Relaxed) { 0. } else { *lock(&self.volume) as f32 };
    unsafe { OH_AVPlayer_SetVolume(self.handle, volume, volume) };
  }

  fn state_changed(&self, state: i32) {
    self.state.store(state, Ordering::Release);
    match state {
      IDLE => self.open_source(),
      INITIALIZED => unsafe {
        if let Some(renderer) = &self.renderer {
          OH_AVPlayer_SetVideoSurface(self.handle, renderer.decoder_window());
        }
        OH_AVPlayer_Prepare(self.handle);
      },
      PREPARED => {
        self.update_size(None);
        unsafe { OH_AVPlayer_SetLooping(self.handle, self.looping.load(Ordering::Relaxed)) };
        self.apply_volume();
        if !self.opened.swap(true, Ordering::AcqRel) {
          self.emit("opened", None);
        }
        let position = self.seeking.load(Ordering::Acquire);
        if position != NO_SEEK {
          unsafe { OH_AVPlayer_Seek(self.handle, position, SEEK_CLOSEST) };
        }
        if self.play.swap(false, Ordering::AcqRel) {
          unsafe { OH_AVPlayer_Play(self.handle) };
        }
      }
      PLAYING | PAUSED => self.emit("state", Some(state.to_string())),
      COMPLETED if !self.looping.load(Ordering::Relaxed) => self.emit("ended", None),
      _ => {}
    }
  }

  fn update_size(&self, size: Option<(i32, i32)>) {
    let Some(renderer) = &self.renderer else {
      return;
    };
    let size = size.or_else(|| {
      Some((read(self.handle, OH_AVPlayer_GetVideoWidth)?, read(self.handle, OH_AVPlayer_GetVideoHeight)?))
    });
    if let Some((width, height)) = size.filter(|(width, height)| *width > 0 && *height > 0) {
      renderer.frames.width.store(width as u32, Ordering::Release);
      renderer.frames.height.store(height as u32, Ordering::Release);
    }
  }

  fn position(&self) -> i32 {
    let seeking = self.seeking.load(Ordering::Acquire);
    if seeking != NO_SEEK {
      return seeking;
    }
    match self.state() {
      COMPLETED => self.duration().unwrap_or(0),
      _ if self.ready() => read(self.handle, OH_AVPlayer_GetCurrentTime).unwrap_or(0),
      _ => 0,
    }
  }

  fn duration(&self) -> Option<i32> {
    read(self.handle, OH_AVPlayer_GetDuration).filter(|duration| *duration > 0)
  }
}

unsafe extern "C" fn on_info(_: Handle, kind: i32, info: Format, data: *mut c_void) {
  let player = unsafe { &*(data as *const Player) };
  match kind {
    INFO_STATE => {
      if let Some(state) = unsafe { avplayer::state(info) } {
        player.state_changed(state);
      }
    }
    INFO_SEEK_DONE => {
      if player.seeking.swap(NO_SEEK, Ordering::AcqRel) != NO_SEEK {
        player.emit("seeked", None);
      }
    }
    INFO_RESOLUTION => player.update_size(unsafe { resolution(info) }),
    INFO_DURATION => player.emit("durationchange", None),
    INFO_BUFFERING if unsafe { buffering(info) } == Some(BUFFERING_START) => player.emit("waiting", None),
    _ => {}
  }
}

unsafe extern "C" fn on_error(_: Handle, code: i32, text: *const c_char, data: *mut c_void) {
  let player = unsafe { &*(data as *const Player) };
  let text = unsafe { message(text) };
  player.emit("error", Some(format!("{text} ({code})")));
}

fn view(component: arkui::XComponent) -> Option<Arc<Renderer>> {
  VIEWS.with(|views| views.borrow().get(&(component as usize)).cloned())
}

unsafe extern "C" fn surface_changed(component: arkui::XComponent, window: arkui::Window) {
  if let Some(renderer) = view(component) {
    let (width, height) = arkui::window_size(component, window);
    renderer.set_window(Some((window as usize, width, height)));
  }
}

unsafe extern "C" fn surface_destroyed(component: arkui::XComponent, _: arkui::Window) {
  if let Some(renderer) = view(component) {
    renderer.set_window(None);
  }
}

unsafe extern "C" fn touched(_: arkui::XComponent, _: arkui::Window) {}

static CALLBACKS: arkui::Callbacks = arkui::Callbacks {
  created: surface_changed,
  changed: surface_changed,
  destroyed: surface_destroyed,
  touch: touched,
};

#[napi(js_name = "NSCMediaPlayer", custom_finalize)]
pub struct NSCMediaPlayer {
  id: u64,
  player: Option<Arc<Player>>,
  component: usize,
}

impl ObjectFinalize for NSCMediaPlayer {
  fn finalize(mut self, _: Env) -> Result<()> {
    self.close();
    Ok(())
  }
}

#[napi]
impl NSCMediaPlayer {
  #[napi(
    constructor,
    ts_args_type = "onEvent: (type: string, detail?: string) => void, video?: boolean"
  )]
  pub fn new(on_event: EventCallback, video: Option<bool>) -> Result<Self> {
    let emitter: Arc<Emitter> = Arc::new(
      on_event
        .build_threadsafe_function::<(String, Option<String>)>()
        .weak::<true>()
        .build_callback(|ctx| Ok(FnArgs::from(ctx.value)))?,
    );
    let handle = unsafe { OH_AVPlayer_Create() };
    if handle.is_null() {
      return Err(Error::from_reason("The system's media player is not available"));
    }
    let renderer = video.unwrap_or(false).then(|| {
      let emitter = emitter.clone();
      Renderer::new(move |resized| {
        if resized {
          emit(&emitter, "resize", None);
        }
        emit(&emitter, "frame", None);
      })
    });
    let player = Arc::new(Player {
      handle,
      emitter,
      renderer: renderer.flatten().map(Arc::new),
      source: Mutex::new(None),
      state: AtomicI32::new(IDLE),
      opened: AtomicBool::new(false),
      play: AtomicBool::new(false),
      looping: AtomicBool::new(false),
      muted: AtomicBool::new(false),
      volume: Mutex::new(1.),
      seeking: AtomicI32::new(NO_SEEK),
    });
    let data = Arc::into_raw(player.clone()) as *mut c_void;
    unsafe {
      OH_AVPlayer_SetOnInfoCallback(handle, on_info, data);
      OH_AVPlayer_SetOnErrorCallback(handle, on_error, data);
    }
    Ok(Self { id: NEXT_PLAYER.fetch_add(1, Ordering::Relaxed), player: Some(player), component: 0 })
  }

  fn renderer(&self) -> Option<&Arc<Renderer>> {
    self.player.as_ref()?.renderer.as_ref()
  }

  #[napi(ts_return_type = "NSCVideoFrame | null")]
  pub fn gpu_frame(&self, gpu: Option<bool>) -> Option<NSCVideoFrame> {
    NSCVideoFrame::latest(self.id, self.renderer()?, gpu.unwrap_or(true))
  }

  #[napi(getter)]
  pub fn gpu_frames(&self) -> bool {
    self.renderer().is_some()
  }

  #[napi(getter)]
  pub fn device_key(&self) -> f64 {
    0.
  }

  #[napi(getter)]
  pub fn widget(&mut self) -> f64 {
    let Some(renderer) = self.renderer().cloned() else {
      return 0.;
    };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let name = format!("ns-video-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let Some((node, component)) = arkui::create_xcomponent(&name, true) else {
      return 0.;
    };
    self.forget_view();
    VIEWS.with(|views| views.borrow_mut().insert(component as usize, renderer));
    self.component = component as usize;
    arkui::register(component, &CALLBACKS);
    node as usize as f64
  }

  fn forget_view(&mut self) {
    let component = std::mem::take(&mut self.component);
    let old = VIEWS.with(|views| views.borrow_mut().remove(&component));
    if let Some(renderer) = old {
      renderer.set_window(None);
    }
  }

  #[napi]
  pub fn set_source(&self, source: String) {
    let Some(player) = &self.player else {
      return;
    };
    player.opened.store(false, Ordering::Release);
    player.play.store(false, Ordering::Release);
    player.seeking.store(NO_SEEK, Ordering::Release);
    let path = source.strip_prefix("file://").unwrap_or(&source);
    let opened = if path.starts_with('/') {
      File::open(path)
        .and_then(|file| Ok((file.metadata()?.len() as i64, file)))
        .map(|(size, file)| Source::File(file, size))
        .map_err(|error| error.to_string())
    } else {
      CString::new(source).map(Source::Url).map_err(|error| error.to_string())
    };
    match opened {
      Ok(source) => *lock(&player.source) = Some(source),
      Err(error) => {
        *lock(&player.source) = None;
        player.emit("error", Some(error));
      }
    }
    if player.state() == IDLE {
      player.open_source();
    } else {
      unsafe { OH_AVPlayer_Reset(player.handle) };
    }
  }

  #[napi]
  pub fn play(&self) -> bool {
    let Some(player) = &self.player else {
      return false;
    };
    if player.ready() {
      return unsafe { OH_AVPlayer_Play(player.handle) } == 0;
    }
    player.play.store(true, Ordering::Release);
    lock(&player.source).is_some()
  }

  #[napi]
  pub fn pause(&self) {
    if let Some(player) = &self.player {
      player.play.store(false, Ordering::Release);
      if player.state() == PLAYING {
        unsafe { OH_AVPlayer_Pause(player.handle) };
      }
    }
  }

  #[napi(getter)]
  pub fn current_time(&self) -> f64 {
    self.player.as_ref().map_or(0., |player| player.position() as f64 / 1000.)
  }

  #[napi(setter)]
  pub fn set_current_time(&self, seconds: f64) {
    if let Some(player) = &self.player {
      let mut position = (seconds.max(0.) * 1000.).min(i32::MAX as f64) as i32;
      if let Some(duration) = player.duration() {
        position = position.min(duration);
      }
      player.seeking.store(position, Ordering::Release);
      if player.ready() {
        unsafe { OH_AVPlayer_Seek(player.handle, position, SEEK_CLOSEST) };
      }
    }
  }

  #[napi(getter)]
  pub fn duration(&self) -> f64 {
    let duration = self.player.as_ref().and_then(|player| player.duration());
    duration.map_or(f64::INFINITY, |duration| duration as f64 / 1000.)
  }

  #[napi(getter)]
  pub fn volume(&self) -> f64 {
    self.player.as_ref().map_or(1., |player| *lock(&player.volume))
  }

  #[napi(setter)]
  pub fn set_volume(&self, volume: f64) {
    if let Some(player) = &self.player {
      *lock(&player.volume) = volume.clamp(0., 1.);
      player.apply_volume();
    }
  }

  #[napi(getter)]
  pub fn muted(&self) -> bool {
    self.player.as_ref().is_some_and(|player| player.muted.load(Ordering::Relaxed))
  }

  #[napi(setter)]
  pub fn set_muted(&self, muted: bool) {
    if let Some(player) = &self.player {
      player.muted.store(muted, Ordering::Relaxed);
      player.apply_volume();
    }
  }

  #[napi(getter, js_name = "loop")]
  pub fn looping(&self) -> bool {
    self.player.as_ref().is_some_and(|player| player.looping.load(Ordering::Relaxed))
  }

  #[napi(setter, js_name = "loop")]
  pub fn set_looping(&self, looping: bool) {
    if let Some(player) = &self.player {
      player.looping.store(looping, Ordering::Relaxed);
      if player.ready() {
        unsafe { OH_AVPlayer_SetLooping(player.handle, looping) };
      }
    }
  }

  #[napi(getter)]
  pub fn video_width(&self) -> u32 {
    self.renderer().map_or(0, |renderer| renderer.frames.width.load(Ordering::Acquire))
  }

  #[napi(getter)]
  pub fn video_height(&self) -> u32 {
    self.renderer().map_or(0, |renderer| renderer.frames.height.load(Ordering::Acquire))
  }

  #[napi(getter)]
  pub fn frame_id(&self) -> f64 {
    self.renderer().map_or(0., |renderer| renderer.frames.id.load(Ordering::Acquire) as f64)
  }

  #[napi]
  pub fn read_pixels_into(&self, mut out: Uint8Array) -> bool {
    self.renderer().is_some_and(|renderer| renderer.read_into(unsafe { out.as_mut() }))
  }

  #[napi]
  pub fn close(&mut self) {
    self.forget_view();
    let Some(player) = self.player.take() else {
      return;
    };
    // Releasing waits for the decoder.
    std::thread::spawn(move || unsafe {
      OH_AVPlayer_ReleaseSync(player.handle);
      drop(Arc::from_raw(Arc::as_ptr(&player)));
    });
  }
}
