//! Drives the system's player from a thread of its own, as some of its calls take long.

use std::ffi::{c_int, CStr, CString};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use super::frames::Frames;
use super::system::{self, Player as Api};
use super::{lock, Emit};
use crate::egl::gl::Ptr;

pub enum Command {
  Source(Option<CString>),
  Play,
  Pause,
  /// Milliseconds
  Seek(i32),
  Sound,
  Loop,
  /// The view is gone: gives up the decoder until the player is used again.
  Rest,
  /// There is a view.
  Wake,
  Close,
  /// From the system's player with this number, as an old one may still have something to say.
  From(u32, Event),
}

pub enum Event {
  Prepared,
  /// The first frame after a start or a seek, at this position.
  Landed(i32),
  /// The frame a seek asked for.
  Reached,
  SeekDone,
  Completed,
  Interrupted,
  Failed(c_int),
}

const NONE: i32 = -1;

/// What the JS thread reads and sets.
pub struct Shared {
  /// There is a source that didn't fail.
  pub loaded: AtomicBool,
  handle: Mutex<usize>,
  pub duration: AtomicI32,
  /// What a paused or ended player shows, or where a seek goes. `NONE`: ask the system.
  position: AtomicI32,
  pub volume: Mutex<f64>,
  pub muted: AtomicBool,
  pub looping: AtomicBool,
}

impl Shared {
  pub fn new() -> Self {
    Self {
      loaded: AtomicBool::new(false),
      handle: Mutex::new(0),
      duration: AtomicI32::new(0),
      position: AtomicI32::new(NONE),
      volume: Mutex::new(1.),
      muted: AtomicBool::new(false),
      looping: AtomicBool::new(false),
    }
  }

  pub fn position(&self) -> i32 {
    // first, as a player that closes has set its position by then
    let handle = lock(&self.handle);
    let position = self.position.load(Ordering::Acquire);
    if position != NONE {
      return position;
    }
    let mut position = 0;
    if let Some(api) = Api::get().filter(|_| *handle != 0) {
      unsafe { (api.player_get_play_position)(*handle as Ptr, &mut position) };
    }
    position.max(0)
  }

  pub fn seek_to(&self, position: i32) {
    self.position.store(position, Ordering::Release);
  }
}

/// Hides every frame.
const ALL: i32 = i32::MAX;

/// Later than this after the position asked for isn't the frame for it.
const TOLERANCE: i32 = 60;

/// What the system's callbacks get.
struct Listener {
  number: u32,
  commands: Mutex<Sender<Command>>,
  frames: Option<Arc<Frames>>,
  api: &'static Api,
  handle: AtomicUsize,
  /// The next frame is the first one.
  landing: AtomicBool,
  /// Frames before this position aren't shown.
  hide_before: AtomicI32,
}

impl Listener {
  unsafe fn send(data: Ptr, event: Event) {
    let listener = unsafe { &*(data as *const Listener) };
    let _ = lock(&listener.commands).send(Command::From(listener.number, event));
  }

  fn position(&self) -> i32 {
    let mut position = 0;
    unsafe { (self.api.player_get_play_position)(self.handle.load(Ordering::Acquire) as Ptr, &mut position) };
    position
  }
}

unsafe extern "C" fn prepared(data: Ptr) {
  unsafe { Listener::send(data, Event::Prepared) };
}

unsafe extern "C" fn seek_done(data: Ptr) {
  unsafe { Listener::send(data, Event::SeekDone) };
}

unsafe extern "C" fn completed(data: Ptr) {
  unsafe { Listener::send(data, Event::Completed) };
}

unsafe extern "C" fn interrupted(_: c_int, data: Ptr) {
  unsafe { Listener::send(data, Event::Interrupted) };
}

unsafe extern "C" fn failed(code: c_int, data: Ptr) {
  unsafe { Listener::send(data, Event::Failed(code)) };
}

unsafe extern "C" fn decoded(packet: Ptr, data: Ptr) {
  let listener = unsafe { &*(data as *const Listener) };
  let Some(frames) = &listener.frames else {
    return;
  };
  let from = listener.hide_before.load(Ordering::Acquire);
  if listener.landing.swap(false, Ordering::AcqRel) {
    let position = listener.position();
    if from == NONE || position <= from + TOLERANCE {
      frames.arrived(packet);
    } else {
      listener.hide_before.store(ALL, Ordering::Release);
      frames.skip(packet);
    }
    unsafe { Listener::send(data, Event::Landed(position)) };
  } else if from == NONE {
    frames.arrived(packet);
  } else if from == ALL || listener.position() < from {
    frames.skip(packet);
  } else {
    listener.hide_before.store(NONE, Ordering::Release);
    frames.arrived(packet);
    unsafe { Listener::send(data, Event::Reached) };
  }
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
  Closed,
  Preparing,
  Ready,
}

/// The system only decodes while it plays. So a paused video plays, without sound, until it has the frame
/// to show.
#[derive(PartialEq, Clone, Copy)]
enum Awaiting {
  Nothing,
  FirstFrame,
  Landing,
  /// The frame asked for, which comes some time after the keyframe.
  Exact,
}

/// The system seeks to a keyframe: the next one when going forward, the one before when going back.
/// It also stays five seconds away from the end.
#[derive(Default)]
struct Seek {
  target: i32,
  /// Where the next keyframe is, once known.
  after: Option<i32>,
  /// Wherever this lands is fine.
  last: bool,
}

/// The longest way from a keyframe to the frame asked for, in milliseconds.
const MAX_WAY: i32 = 6000;

/// A video that plays may go on this much later than asked.
const MAX_LATE: i32 = 1000;

const HARDWARE: c_int = 0;
const SOFTWARE: c_int = 1;

/// A TV decodes two videos in hardware. Another one would pause the first.
const DECODERS: u32 = 2;

/// The largest video the hardware has frames for.
const MAX_PIXELS: i32 = 1920 * 1088;

static DECODERS_USED: AtomicU32 = AtomicU32::new(0);

extern "C" {
  fn free(memory: Ptr);
}

#[derive(PartialEq, Clone, Copy)]
enum Decoder {
  /// The system's choice, which is software when an app wants the frames.
  Default,
  Hardware,
  /// The hardware can't decode the video.
  Refused,
}

pub struct Control {
  api: &'static Api,
  shared: Arc<Shared>,
  frames: Option<Arc<Frames>>,
  emit: Emit,
  commands: Sender<Command>,
  handle: Ptr,
  listener: *mut Listener,
  number: u32,
  source: Option<CString>,
  phase: Phase,
  awaiting: Awaiting,
  decoder: Decoder,
  /// Players share the audio decoder of the TV, and one that takes it pauses the others. So sound is
  /// decoded in software where possible.
  software_sound: bool,
  /// `opened` was sent for this source.
  opened: bool,
  /// The source has video.
  video: bool,
  wanted: bool,
  playing: bool,
  /// The system's player plays, maybe only for a frame.
  running: bool,
  reopened: bool,
  /// What the system's player was told.
  looping: bool,
  ended: bool,
  seek: Seek,
  /// The system's player is on its way to another position.
  jumping: bool,
  /// `seeked` is still to be sent.
  seeking: bool,
  next_seek: Option<i32>,
}

// the player can be used from any thread
unsafe impl Send for Control {}

impl Control {
  pub fn new(api: &'static Api, shared: Arc<Shared>, frames: Option<Arc<Frames>>, emit: Emit, commands: Sender<Command>) -> Self {
    Self {
      api,
      shared,
      frames,
      emit,
      commands,
      handle: std::ptr::null_mut(),
      listener: std::ptr::null_mut(),
      number: 0,
      source: None,
      phase: Phase::Closed,
      awaiting: Awaiting::Nothing,
      decoder: Decoder::Default,
      software_sound: true,
      opened: false,
      video: false,
      wanted: false,
      playing: false,
      running: false,
      reopened: false,
      looping: false,
      ended: false,
      seek: Seek::default(),
      jumping: false,
      seeking: false,
      next_seek: None,
    }
  }

  pub fn run(mut self, queue: Receiver<Command>) {
    while let Ok(command) = queue.recv() {
      match command {
        Command::Source(source) => self.load(source),
        Command::Play => self.play(),
        Command::Pause => self.pause(),
        Command::Seek(position) => self.seek(position),
        Command::Sound => self.apply_sound(),
        Command::Loop => self.apply_loop(),
        Command::Rest => self.rest(),
        Command::Wake if !self.opened => self.open(),
        Command::Wake => {}
        Command::From(number, event) if number == self.number => self.handle(event),
        Command::From(..) => {}
        Command::Close => break,
      }
    }
    self.close();
    self.leave_decoder();
  }

  fn load(&mut self, source: Option<CString>) {
    self.close();
    self.leave_decoder();
    if let Some(frames) = &self.frames {
      frames.forget();
    }
    self.source = source;
    self.decoder = Decoder::Default;
    self.software_sound = true;
    self.opened = false;
    self.reopened = false;
    self.wanted = false;
    self.shared.duration.store(0, Ordering::Release);
    self.shared.seek_to(0);
    self.open();
  }

  fn rest(&mut self) {
    if self.phase == Phase::Closed {
      return;
    }
    let position = self.shared.position();
    self.shared.seek_to(position);
    self.wanted = false;
    self.close();
    self.leave_decoder();
    self.decoder = Decoder::Default;
    self.next_seek = (position > 0).then_some(position);
  }

  fn open(&mut self) {
    let Some(source) = self.source.clone().filter(|_| self.phase == Phase::Closed) else {
      return;
    };
    let mut handle = std::ptr::null_mut();
    let created = unsafe { (self.api.player_create)(&mut handle) };
    if created != 0 {
      return self.fail(created);
    }
    self.handle = handle;
    self.listener = Box::into_raw(Box::new(Listener {
      number: self.number,
      commands: Mutex::new(self.commands.clone()),
      frames: self.frames.clone(),
      api: self.api,
      handle: AtomicUsize::new(handle as usize),
      landing: AtomicBool::new(false),
      hide_before: AtomicI32::new(NONE),
    }));
    self.phase = Phase::Preparing;
    let (api, data) = (self.api, self.listener as Ptr);
    let result = unsafe {
      (api.player_set_completed_cb)(handle, completed, data);
      (api.player_set_interrupted_cb)(handle, interrupted, data);
      (api.player_set_error_cb)(handle, failed, data);
      if self.frames.is_some() {
        (api.player_set_media_packet_video_frame_decoded_cb)(handle, decoded, data);
      }
      if self.software_sound {
        (api.player_set_audio_codec_type)(handle, SOFTWARE);
      }
      if self.decoder == Decoder::Hardware {
        (api.player_set_video_codec_type)(handle, HARDWARE);
      }
      match (api.player_set_uri)(handle, source.as_ptr()) {
        0 => (api.player_prepare_async)(handle, prepared, data),
        error => error,
      }
    };
    if result != 0 {
      self.fail(result);
    }
  }

  fn close(&mut self) {
    self.number += 1;
    self.phase = Phase::Closed;
    self.awaiting = Awaiting::Nothing;
    self.playing = false;
    self.running = false;
    self.looping = false;
    self.ended = false;
    self.jumping = false;
    self.seeking = false;
    self.next_seek = None;
    *lock(&self.shared.handle) = 0;
    let handle = std::mem::replace(&mut self.handle, std::ptr::null_mut());
    if !handle.is_null() {
      unsafe { (self.api.player_stop)(handle) };
      // the player waits for the frames it gave away
      if let Some(frames) = &self.frames {
        frames.give_back();
      }
      unsafe {
        (self.api.player_unprepare)(handle);
        (self.api.player_destroy)(handle);
      }
    }
    if !self.listener.is_null() {
      drop(unsafe { Box::from_raw(std::mem::replace(&mut self.listener, std::ptr::null_mut())) });
    }
  }

  fn fail(&mut self, code: c_int) {
    let (preparing, next_seek) = (self.phase == Phase::Preparing, self.next_seek);
    self.close();
    if preparing && (self.decoder == Decoder::Hardware || std::mem::take(&mut self.software_sound)) {
      self.leave_decoder();
      self.next_seek = next_seek;
      return self.open();
    }
    self.leave_decoder();
    self.source = None;
    self.shared.loaded.store(false, Ordering::Release);
    self.wanted = false;
    (self.emit)("error", Some(system::message(code)));
  }

  fn handle(&mut self, event: Event) {
    match event {
      Event::Prepared => self.prepared(),
      Event::Landed(position) => self.landed(position),
      Event::Reached if self.awaiting == Awaiting::Exact => self.settle(Some(self.seek.target)),
      Event::Reached => {}
      Event::SeekDone => self.seek_done(),
      Event::Completed => self.completed(),
      Event::Interrupted => self.interrupted(),
      Event::Failed(code) => self.fail(code),
    }
  }

  /// Only H.264 is safe to ask the hardware for: with other formats the system's player hangs.
  fn hardware_can_decode(&self, width: i32, height: i32) -> bool {
    let (mut audio, mut video) = (std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
      (self.api.player_get_codec_info)(self.handle, &mut audio, &mut video);
      let h264 = !video.is_null() && CStr::from_ptr(video) == c"h264";
      free(audio as Ptr);
      free(video as Ptr);
      h264 && width * height <= MAX_PIXELS
    }
  }

  fn take_decoder(&mut self) -> bool {
    if DECODERS_USED.fetch_add(1, Ordering::AcqRel) >= DECODERS {
      DECODERS_USED.fetch_sub(1, Ordering::AcqRel);
      return false;
    }
    self.decoder = Decoder::Hardware;
    true
  }

  fn leave_decoder(&mut self) {
    if self.decoder == Decoder::Hardware {
      self.decoder = Decoder::Refused;
      DECODERS_USED.fetch_sub(1, Ordering::AcqRel);
    }
  }

  fn listener(&self) -> &Listener {
    unsafe { &*self.listener }
  }

  fn prepared(&mut self) {
    self.phase = Phase::Ready;
    let (mut duration, mut width, mut height) = (0, 0, 0);
    unsafe {
      (self.api.player_get_duration)(self.handle, &mut duration);
      (self.api.player_get_video_size)(self.handle, &mut width, &mut height);
    }
    self.video = self.frames.is_some() && width > 0 && height > 0;
    if self.video && self.decoder == Decoder::Default && self.hardware_can_decode(width, height) && self.take_decoder() {
      let next_seek = self.next_seek;
      self.close();
      self.next_seek = next_seek;
      return self.open();
    }
    self.shared.duration.store(duration, Ordering::Release);
    *lock(&self.shared.handle) = self.handle as usize;
    self.apply_loop();
    self.apply_sound();
    if self.video {
      self.await_frame(Awaiting::FirstFrame, NONE);
    } else {
      self.report_opened();
      self.settle(Some(0));
    }
  }

  fn report_opened(&mut self) {
    if !std::mem::replace(&mut self.opened, true) {
      (self.emit)("opened", None);
    }
  }

  /// `from`: frames before this position aren't shown.
  fn await_frame(&mut self, awaiting: Awaiting, from: i32) {
    self.awaiting = awaiting;
    self.apply_sound();
    self.listener().hide_before.store(from, Ordering::Release);
    self.listener().landing.store(true, Ordering::Release);
    self.run_player();
  }

  /// False when it can't.
  fn run_player(&mut self) -> bool {
    if self.running {
      return true;
    }
    let result = unsafe { (self.api.player_start)(self.handle) };
    self.running = result == 0;
    if self.running {
      self.reopened = false;
    } else if std::mem::replace(&mut self.reopened, true) {
      self.fail(result);
    } else {
      // the system took the decoder away for good
      let position = self.shared.position();
      self.shared.seek_to(position);
      self.close();
      self.next_seek = (position > 0).then_some(position);
      self.open();
    }
    self.running
  }

  fn pause_player(&mut self) {
    if std::mem::take(&mut self.running) {
      unsafe { (self.api.player_pause)(self.handle) };
    }
  }

  fn landed(&mut self, position: i32) {
    match std::mem::replace(&mut self.awaiting, Awaiting::Nothing) {
      Awaiting::FirstFrame => {
        self.report_opened();
        return self.settle(Some(0));
      }
      Awaiting::Landing => {}
      _ => return,
    }
    if self.next_seek.is_some() {
      return self.settle(None);
    }
    let (late, way) = (position - self.seek.target, self.seek.target - position);
    if late > TOLERANCE && !self.seek.last && !(self.wanted && late <= MAX_LATE) {
      self.seek.after = Some(late);
      return self.jump();
    }
    if way > MAX_WAY && self.seek.after.is_some_and(|after| after < way) {
      self.seek.last = true;
      return self.jump();
    }
    if !self.wanted && !self.seek.last && way > 0 && way <= MAX_WAY {
      self.awaiting = Awaiting::Exact;
      self.listener().hide_before.store(self.seek.target, Ordering::Release);
      return;
    }
    self.settle(None);
  }

  /// Goes on playing or pauses, after loading or a seek. `position` is what a paused player shows.
  fn settle(&mut self, position: Option<i32>) {
    self.awaiting = Awaiting::Nothing;
    if let Some(position) = self.next_seek.take() {
      return self.seek(position);
    }
    self.listener().hide_before.store(NONE, Ordering::Release);
    if self.wanted {
      if self.run_player() {
        self.shared.seek_to(NONE);
        if !std::mem::replace(&mut self.playing, true) {
          (self.emit)("state", Some("3".into()));
        }
      }
    } else {
      self.pause_player();
      self.shared.seek_to(position.unwrap_or(NONE));
    }
    if std::mem::take(&mut self.seeking) {
      (self.emit)("seeked", None);
    }
  }

  fn busy(&self) -> bool {
    self.jumping || matches!(self.awaiting, Awaiting::FirstFrame | Awaiting::Landing)
  }

  fn play(&mut self) {
    self.wanted = self.source.is_some();
    self.apply_sound();
    if self.playing || !self.wanted {
      return;
    }
    if self.phase != Phase::Ready || self.busy() {
      return self.open();
    }
    if self.ended {
      self.seek(0);
    } else {
      self.settle(None);
    }
  }

  fn pause(&mut self) {
    self.wanted = false;
    if std::mem::take(&mut self.playing) {
      if !self.busy() {
        self.pause_player();
      }
      (self.emit)("state", Some("4".into()));
    }
  }

  fn seek(&mut self, position: i32) {
    self.shared.seek_to(position);
    if self.phase != Phase::Ready || self.busy() {
      self.next_seek = Some(position);
      return self.open();
    }
    self.seeking = true;
    self.seek = Seek { target: position, ..Seek::default() };
    self.jump();
  }

  fn jump(&mut self) {
    self.listener().hide_before.store(ALL, Ordering::Release);
    let data = self.listener as Ptr;
    let result = unsafe { (self.api.player_set_play_position)(self.handle, self.seek.target, true, seek_done, data) };
    let ended = std::mem::take(&mut self.ended);
    self.jumping = result == 0;
    if ended && !self.jumping {
      self.close();
      self.seeking = true;
      self.next_seek = (self.seek.target > 0).then_some(self.seek.target);
      self.open();
    } else if !self.jumping {
      self.settle(None);
    }
  }

  fn seek_done(&mut self) {
    self.jumping = false;
    if self.next_seek.is_some() || !self.video {
      self.settle(None);
    } else {
      self.await_frame(Awaiting::Landing, if self.wanted || self.seek.last { NONE } else { self.seek.target });
    }
  }

  fn completed(&mut self) {
    if self.shared.looping.load(Ordering::Relaxed) {
      return;
    }
    if !self.playing {
      // the last frame is as close as it gets
      if let Some(frames) = &self.frames {
        frames.show_skipped();
      }
      return self.settle(None);
    }
    self.pause_player();
    self.ended = true;
    self.wanted = false;
    self.playing = false;
    self.shared.seek_to(self.shared.duration.load(Ordering::Acquire));
    (self.emit)("ended", None);
  }

  /// Another app took the decoder.
  fn interrupted(&mut self) {
    self.running = false;
    self.playing = false;
    if std::mem::take(&mut self.wanted) {
      (self.emit)("interrupted", None);
    }
    if self.awaiting != Awaiting::Nothing {
      self.report_opened();
      self.settle(None);
    }
  }

  fn apply_sound(&self) {
    if !self.handle.is_null() {
      let volume = *lock(&self.shared.volume) as f32;
      unsafe {
        (self.api.player_set_volume)(self.handle, volume, volume);
        (self.api.player_set_mute)(self.handle, !self.wanted || self.shared.muted.load(Ordering::Relaxed));
      }
    }
  }

  fn apply_loop(&mut self) {
    let looping = self.shared.looping.load(Ordering::Relaxed);
    // setting it, even to false, keeps an ended player from seeking back
    if !self.handle.is_null() && looping != self.looping {
      unsafe { (self.api.player_set_looping)(self.handle, looping) };
      self.looping = looping;
    }
  }
}
