use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Mutex, MutexGuard, OnceLock};

use libloading::Library;
use napi::bindgen_prelude::{Float32Array, Function, ObjectFinalize};
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi::{Env, Result, Status};
use napi_derive::napi;

use crate::layout::*;

const STANDARD_BUTTONS: f32 = 17.0;
const LEFT_TRIGGER: usize = 6;
const RIGHT_TRIGGER: usize = 7;

const BUTTONS: [(&str, usize); 16] = [
  ("ButtonA", 0),
  ("ButtonB", 1),
  ("ButtonX", 2),
  ("ButtonY", 3),
  ("LeftShoulder", 4),
  ("RightShoulder", 5),
  ("LeftTrigger", LEFT_TRIGGER),
  ("RightTrigger", RIGHT_TRIGGER),
  ("ButtonMenu", 9),
  ("LeftThumbstick", 10),
  ("RightThumbstick", 11),
  ("Dpad_UpButton", 12),
  ("Dpad_DownButton", 13),
  ("Dpad_LeftButton", 14),
  ("Dpad_RightButton", 15),
  ("ButtonHome", 16),
];

#[derive(Default, Clone)]
struct Pad {
  id: String,
  axes: [f32; 4],
  buttons: [f32; 17],
}

#[derive(Default)]
struct State {
  pads: HashMap<String, Pad>,
  slots: [Option<String>; MAX_GAMEPADS],
  dirty: bool,
  on_change: Option<ChangeFunction>,
}

type ChangeFunction = ThreadsafeFunction<(), UnknownReturnValue, (), Status, false, true>;

fn state() -> MutexGuard<'static, State> {
  static STATE: OnceLock<Mutex<State>> = OnceLock::new();
  STATE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn library() -> Option<&'static Library> {
  static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
  LIBRARY.get_or_init(|| unsafe { Library::new("libohgame_controller.z.so") }.ok()).as_ref()
}

fn function<T: Copy>(name: &str) -> Option<T> {
  unsafe { library()?.get::<T>(name.as_bytes()).ok().map(|symbol| *symbol) }
}

unsafe fn get<T: Default>(name: &str, object: *const c_void) -> T {
  let mut value = T::default();
  if let Some(get) = function::<unsafe extern "C" fn(*const c_void, *mut T) -> c_int>(name) {
    get(object, &mut value);
  }
  value
}

unsafe fn get_string(name: &str, object: *const c_void) -> String {
  let mut value: *mut c_char = std::ptr::null_mut();
  if let Some(get) = function::<unsafe extern "C" fn(*const c_void, *mut *mut c_char) -> c_int>(name) {
    get(object, &mut value);
  }
  if value.is_null() {
    return String::new();
  }
  let string = CStr::from_ptr(value).to_string_lossy().into_owned();
  libc::free(value as *mut c_void);
  string
}

unsafe fn add_device(device: *const c_void) {
  const GAME_PAD: c_int = 1;
  if get::<c_int>("OH_GameDevice_DeviceInfo_GetDeviceType", device) != GAME_PAD {
    return;
  }
  let name = get_string("OH_GameDevice_DeviceInfo_GetName", device);
  let product: i32 = get("OH_GameDevice_DeviceInfo_GetProduct", device);
  let pad = Pad {
    id: format!("{name} (STANDARD GAMEPAD Product: {product:04x})"),
    ..Default::default()
  };
  let id = get_string("OH_GameDevice_DeviceInfo_GetDeviceId", device);
  state().pads.entry(id).or_insert(pad);
}

unsafe extern "C" fn on_device(event: *const c_void) {
  const OFFLINE: c_int = 0;
  let mut device = std::ptr::null_mut::<c_void>();
  if let Some(info) = function::<unsafe extern "C" fn(*const c_void, *mut *mut c_void) -> c_int>(
    "OH_GameDevice_DeviceEvent_GetDeviceInfo",
  ) {
    info(event, &mut device);
  }
  if device.is_null() {
    return;
  }
  if get::<c_int>("OH_GameDevice_DeviceEvent_GetChangedType", event) == OFFLINE {
    let id = get_string("OH_GameDevice_DeviceInfo_GetDeviceId", device);
    state().pads.remove(&id);
  } else {
    add_device(device);
  }
  if let Some(destroy) =
    function::<unsafe extern "C" fn(*mut *mut c_void) -> c_int>("OH_GameDevice_DestroyDeviceInfo")
  {
    destroy(&mut device);
  }
  let mut state = state();
  state.dirty = true;
  if let Some(on_change) = &state.on_change {
    on_change.call((), ThreadsafeFunctionCallMode::NonBlocking);
  }
}

unsafe extern "C" fn on_button<const INDEX: usize>(event: *const c_void) {
  const UP: c_int = 1;
  let id = get_string("OH_GamePad_ButtonEvent_GetDeviceId", event);
  let down = get::<c_int>("OH_GamePad_ButtonEvent_GetButtonAction", event) != UP;
  if let Some(pad) = state().pads.get_mut(&id) {
    let analog = INDEX == LEFT_TRIGGER || INDEX == RIGHT_TRIGGER;
    if !(analog && down && pad.buttons[INDEX] > 0.0) {
      pad.buttons[INDEX] = down as u8 as f32;
    }
  }
}

unsafe extern "C" fn on_axis(event: *const c_void) {
  let id = get_string("OH_GamePad_AxisEvent_GetDeviceId", event);
  let value = |axis: &str| get::<f64>(&format!("OH_GamePad_AxisEvent_Get{axis}AxisValue"), event) as f32;
  let source = get::<c_int>("OH_GamePad_AxisEvent_GetAxisSourceType", event);
  let mut state = state();
  let Some(pad) = state.pads.get_mut(&id) else {
    return;
  };
  match source {
    0 => {
      let (x, y) = (value("HatX"), value("HatY"));
      for (index, pressed) in [(12, y < -0.5), (13, y > 0.5), (14, x < -0.5), (15, x > 0.5)] {
        pad.buttons[index] = pressed as u8 as f32;
      }
    }
    1 => (pad.axes[0], pad.axes[1]) = (value("X"), value("Y")),
    2 => (pad.axes[2], pad.axes[3]) = (value("Z"), value("RZ")),
    3 => pad.buttons[LEFT_TRIGGER] = value("Brake"),
    4 => pad.buttons[RIGHT_TRIGGER] = value("Gas"),
    _ => {}
  }
}

type Monitor = unsafe extern "C" fn(*const c_void);

fn button_monitor(index: usize) -> Monitor {
  macro_rules! monitors {
    ($($index:literal)*) => {
      match index {
        $($index => on_button::<$index>,)*
        _ => on_button::<0>,
      }
    };
  }
  monitors!(1 2 3 4 5 6 7 9 10 11 12 13 14 15 16)
}

/// Once per process: the kit keeps one monitor of each kind.
fn watch() {
  static WATCHING: OnceLock<()> = OnceLock::new();
  WATCHING.get_or_init(|| unsafe {
    type Register = unsafe extern "C" fn(Monitor) -> c_int;
    let register = |name: &str, monitor: Monitor| {
      if let Some(register) = function::<Register>(name) {
        register(monitor);
      }
    };
    register("OH_GameDevice_RegisterDeviceMonitor", on_device);
    for (name, index) in BUTTONS {
      register(&format!("OH_GamePad_{name}_RegisterButtonInputMonitor"), button_monitor(index));
    }
    for name in ["Dpad", "LeftThumbstick", "RightThumbstick", "LeftTrigger", "RightTrigger"] {
      register(&format!("OH_GamePad_{name}_RegisterAxisInputMonitor"), on_axis);
    }
    add_present_devices();
  });
}

unsafe fn add_present_devices() {
  type All = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
  type At = unsafe extern "C" fn(*const c_void, c_int, *mut *mut c_void) -> c_int;
  let (Some(all), Some(at), Some(destroy), Some(destroy_all)) = (
    function::<All>("OH_GameDevice_GetAllDeviceInfos"),
    function::<At>("OH_GameDevice_AllDeviceInfos_GetDeviceInfo"),
    function::<All>("OH_GameDevice_DestroyDeviceInfo"),
    function::<All>("OH_GameDevice_DestroyAllDeviceInfos"),
  ) else {
    return;
  };
  let mut devices = std::ptr::null_mut();
  if all(&mut devices) != 0 || devices.is_null() {
    return;
  }
  for index in 0..get::<c_int>("OH_GameDevice_AllDeviceInfos_GetCount", devices) {
    let mut device = std::ptr::null_mut();
    if at(devices, index, &mut device) == 0 && !device.is_null() {
      add_device(device);
      destroy(&mut device);
    }
  }
  destroy_all(&mut devices);
}

impl State {
  fn sync(&mut self, buffer: &mut [f32]) -> u32 {
    let mut changed = 0u32;
    for index in 0..MAX_GAMEPADS {
      if self.slots[index].as_ref().is_some_and(|id| !self.pads.contains_key(id)) {
        self.slots[index] = None;
        buffer[index * SLOT_STRIDE..(index + 1) * SLOT_STRIDE].fill(0.0);
        changed |= 1 << index;
      }
    }
    for id in self.pads.keys() {
      if self.slots.iter().flatten().any(|slot| slot == id) {
        continue;
      }
      let Some(index) = self.slots.iter().position(Option::is_none) else {
        break;
      };
      let slot = &mut buffer[index * SLOT_STRIDE..(index + 1) * SLOT_STRIDE];
      slot.fill(0.0);
      slot[SLOT_CONNECTED] = 1.0;
      slot[SLOT_MAPPING] = MAPPING_STANDARD;
      slot[SLOT_AXIS_COUNT] = STANDARD_AXES;
      slot[SLOT_BUTTON_COUNT] = STANDARD_BUTTONS;
      self.slots[index] = Some(id.clone());
      changed |= 1 << index;
    }
    changed
  }
}

type ChangeCallback<'a> = Function<'a, (), UnknownReturnValue>;

#[napi(js_name = "NSCGamepadPoller", custom_finalize)]
pub struct NSCGamepadPoller {}

impl ObjectFinalize for NSCGamepadPoller {
  fn finalize(mut self, _: Env) -> Result<()> {
    self.close();
    Ok(())
  }
}

#[napi]
impl NSCGamepadPoller {
  #[napi(constructor, ts_args_type = "onConnectionChanged: () => void")]
  pub fn new(on_change: ChangeCallback) -> Result<Self> {
    let on_change = on_change.build_threadsafe_function::<()>().weak::<true>().build()?;
    {
      let mut state = state();
      state.on_change = Some(on_change);
      state.slots = Default::default();
      state.dirty = true;
    }
    watch();
    Ok(Self {})
  }

  #[napi]
  pub fn poll(&mut self, mut buffer: Float32Array) -> u32 {
    // SAFETY: the JS caller owns the array and is blocked for the duration of the call.
    let buffer: &mut [f32] = unsafe { buffer.as_mut() };
    if buffer.len() < MAX_GAMEPADS * SLOT_STRIDE {
      return 0;
    }
    let mut state = state();
    let changed = if std::mem::take(&mut state.dirty) { state.sync(buffer) } else { 0 };
    for index in 0..MAX_GAMEPADS {
      let Some(pad) = state.slots[index].as_ref().and_then(|id| state.pads.get(id)) else {
        continue;
      };
      let slot = &mut buffer[index * SLOT_STRIDE..(index + 1) * SLOT_STRIDE];
      slot[SLOT_AXES..SLOT_AXES + 4].copy_from_slice(&pad.axes);
      for (button, value) in pad.buttons.into_iter().enumerate() {
        write_button(slot, button, value, value > TRIGGER_PRESSED);
      }
      slot[SLOT_SEQUENCE] = (slot[SLOT_SEQUENCE] + 1.0) % SEQUENCE_WRAP;
    }
    changed
  }

  #[napi]
  pub fn id(&self, index: u32) -> String {
    let state = state();
    let pad = state.slots.get(index as usize).and_then(Option::as_ref).and_then(|id| state.pads.get(id));
    pad.map(|pad| pad.id.clone()).unwrap_or_default()
  }

  #[napi]
  pub fn close(&mut self) {
    let mut state = state();
    state.on_change = None;
    state.slots = Default::default();
  }
}
