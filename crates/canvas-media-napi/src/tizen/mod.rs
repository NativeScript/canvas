//! `NSCMediaPlayer` on Samsung TVs: the system's player, whose frames a `NativeScript.NativeGLView`
//! shows.

mod copy;
mod frames;
mod player;
pub(crate) mod system;
mod view;

use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use napi::bindgen_prelude::{FnArgs, Function, ObjectFinalize, Uint8Array};
use napi::threadsafe_function::{ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi::{Env, Error, Result};
use napi_derive::napi;

use crate::egl::NSCVideoFrame;
use frames::Frames;
use player::{Command, Control, Shared};
use view::Scene;

type EventCallback<'a> = Function<'a, FnArgs<(String, Option<String>)>, UnknownReturnValue>;
type Emit = Arc<dyn Fn(&str, Option<String>) + Send + Sync>;

static NEXT_PLAYER: AtomicU64 = AtomicU64::new(1);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[napi(js_name = "NSCMediaPlayer", custom_finalize)]
pub struct NSCMediaPlayer {
  id: u64,
  commands: Sender<Command>,
  shared: Arc<Shared>,
  frames: Option<Arc<Frames>>,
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
    let emitter = on_event
      .build_threadsafe_function::<(String, Option<String>)>()
      .weak::<true>()
      .build_callback(|ctx| Ok(FnArgs::from(ctx.value)))?;
    let emit: Emit = Arc::new(move |event, detail| {
      emitter.call((event.to_string(), detail), ThreadsafeFunctionCallMode::NonBlocking);
    });
    let api = system::Player::get().ok_or_else(|| Error::from_reason("The system's media player is not available"))?;
    let id = NEXT_PLAYER.fetch_add(1, Ordering::Relaxed);
    let shared = Arc::new(Shared::new());
    let frames = video.unwrap_or(false).then(|| Arc::new(Frames::new(emit.clone())));
    let (commands, queue) = channel();
    let control = Control::new(api, shared.clone(), frames.clone(), emit, commands.clone());
    std::thread::Builder::new()
      .name("canvas-player".into())
      .spawn(move || control.run(queue))
      .map_err(|error| Error::from_reason(error.to_string()))?;
    Ok(Self { id, commands, shared, frames })
  }

  fn send(&self, command: Command) {
    let _ = self.commands.send(command);
  }

  /// What `NativeScript.NativeGLView` takes. Each call is for one view.
  #[napi]
  pub fn view_arguments(&self) -> Option<Vec<f64>> {
    let data = Arc::into_raw(self.frames.as_ref()?.scene.clone()) as usize;
    Some([view::render as *const () as usize, view::release as *const () as usize, data].map(|address| address as f64).to_vec())
  }

  /// The addresses of the view and of the function that redraws it, or zeros when the view is removed.
  #[napi]
  pub fn set_view(&self, request: f64, view: f64) {
    if let Some(frames) = &self.frames {
      lock(&frames.scene).set_view(request as usize, view as usize);
      Scene::redraw(&frames.scene);
      self.send(if view == 0. { Command::Rest } else { Command::Wake });
    }
  }

  #[napi]
  pub fn redraw(&self) {
    if let Some(frames) = &self.frames {
      Scene::redraw(&frames.scene);
    }
  }

  #[napi(ts_return_type = "NSCVideoFrame | null")]
  pub fn gpu_frame(&self, gpu: Option<bool>) -> Option<NSCVideoFrame> {
    NSCVideoFrame::latest(self.id, self.frames.clone()?, gpu.unwrap_or(true))
  }

  #[napi(getter)]
  pub fn gpu_frames(&self) -> bool {
    self.frames.is_some()
  }

  #[napi(getter)]
  pub fn device_key(&self) -> f64 {
    0.
  }

  #[napi]
  pub fn set_source(&self, source: String) {
    let path = source.strip_prefix("file://").unwrap_or(&source);
    let source = CString::new(path).ok().filter(|path| !path.is_empty());
    self.shared.loaded.store(source.is_some(), Ordering::Release);
    self.send(Command::Source(source));
  }

  #[napi]
  pub fn play(&self) -> bool {
    self.send(Command::Play);
    self.shared.loaded.load(Ordering::Acquire)
  }

  #[napi]
  pub fn pause(&self) {
    self.send(Command::Pause);
  }

  #[napi(getter)]
  pub fn current_time(&self) -> f64 {
    self.shared.position() as f64 / 1000.
  }

  #[napi(setter)]
  pub fn set_current_time(&self, seconds: f64) {
    let mut position = (seconds.max(0.) * 1000.).min(i32::MAX as f64) as i32;
    let duration = self.shared.duration.load(Ordering::Acquire);
    if duration > 0 {
      position = position.min(duration);
    }
    self.shared.seek_to(position);
    self.send(Command::Seek(position));
  }

  #[napi(getter)]
  pub fn duration(&self) -> f64 {
    match self.shared.duration.load(Ordering::Acquire) {
      duration if duration > 0 => duration as f64 / 1000.,
      _ => f64::INFINITY,
    }
  }

  #[napi(getter)]
  pub fn volume(&self) -> f64 {
    *lock(&self.shared.volume)
  }

  #[napi(setter)]
  pub fn set_volume(&self, volume: f64) {
    *lock(&self.shared.volume) = volume.clamp(0., 1.);
    self.send(Command::Sound);
  }

  #[napi(getter)]
  pub fn muted(&self) -> bool {
    self.shared.muted.load(Ordering::Relaxed)
  }

  #[napi(setter)]
  pub fn set_muted(&self, muted: bool) {
    self.shared.muted.store(muted, Ordering::Relaxed);
    self.send(Command::Sound);
  }

  #[napi(getter, js_name = "loop")]
  pub fn looping(&self) -> bool {
    self.shared.looping.load(Ordering::Relaxed)
  }

  #[napi(setter, js_name = "loop")]
  pub fn set_looping(&self, looping: bool) {
    self.shared.looping.store(looping, Ordering::Relaxed);
    self.send(Command::Loop);
  }

  #[napi(getter)]
  pub fn video_width(&self) -> u32 {
    self.frames.as_ref().map_or(0, |frames| frames.size().0)
  }

  #[napi(getter)]
  pub fn video_height(&self) -> u32 {
    self.frames.as_ref().map_or(0, |frames| frames.size().1)
  }

  #[napi(getter)]
  pub fn frame_id(&self) -> f64 {
    self.frames.as_ref().map_or(0., |frames| frames.id() as f64)
  }

  #[napi]
  pub fn read_pixels_into(&self, mut out: Uint8Array) -> bool {
    self.frames.as_ref().is_some_and(|frames| frames.read_into(unsafe { out.as_mut() }))
  }

  #[napi]
  pub fn close(&mut self) {
    self.send(Command::Close);
    if let Some(frames) = self.frames.take() {
      lock(&frames.scene).set_view(0, 0);
    }
  }
}
