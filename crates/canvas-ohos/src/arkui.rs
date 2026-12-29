//! All in HarmonyOS 5.0.0 (API 12) unless looked up with `optional`.

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

pub type Node = *mut c_void;
pub type XComponent = *mut c_void;
pub type Window = *mut c_void;

const NATIVE_NODE: i32 = 0;
const UNIT_PX: i32 = 0;
const NODE_XCOMPONENT: i32 = 12;
/// API 18: before it the type is an attribute.
const NODE_XCOMPONENT_TEXTURE: i32 = 20;
const TEXTURE_NODE_API: i32 = 18;
const ATTRIBUTE_ID: i32 = 1000 * NODE_XCOMPONENT;
const ATTRIBUTE_TYPE: i32 = ATTRIBUTE_ID + 1;
const TYPE_TEXTURE: i32 = 2;

const AXIS_END: i32 = 3;

const SET_BUFFER_GEOMETRY: i32 = 0;
const SET_TIMEOUT: i32 = 10;
const GET_BUFFERQUEUE_SIZE: i32 = 17;
/// The system waits 3 seconds for a free buffer; a late frame is better dropped.
const BUFFER_TIMEOUT_MS: i32 = 100;

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Scaling {
  ToWindow = 1,
  Crop = 2,
  None = 3,
  Fit = 4,
}

#[repr(C)]
struct AttributeItem {
  value: *const i32,
  size: i32,
  string: *const c_char,
  object: *mut c_void,
}

/// The first fields of `ArkUI_NativeNodeAPI_1`.
#[repr(C)]
struct NodeApi {
  version: i32,
  create: unsafe extern "C" fn(i32) -> Node,
  dispose: unsafe extern "C" fn(Node),
  children: [*const c_void; 5],
  set_attribute: unsafe extern "C" fn(Node, i32, *const AttributeItem) -> i32,
  others: [*const c_void; 29],
  set_length_unit: unsafe extern "C" fn(Node, i32) -> i32,
}

type SurfaceCallback = unsafe extern "C" fn(XComponent, Window);

#[repr(C)]
pub struct Callbacks {
  pub created: SurfaceCallback,
  pub changed: SurfaceCallback,
  pub destroyed: SurfaceCallback,
  pub touch: SurfaceCallback,
}

#[link(name = "ace_ndk.z")]
extern "C" {
  fn OH_ArkUI_QueryModuleInterfaceByName(kind: i32, name: *const c_char) -> *mut c_void;
  fn OH_NativeXComponent_GetNativeXComponent(node: Node) -> XComponent;
  fn OH_NativeXComponent_RegisterCallback(component: XComponent, callbacks: *const Callbacks) -> i32;
  fn OH_NativeXComponent_GetXComponentSize(
    component: XComponent,
    window: Window,
    width: *mut u64,
    height: *mut u64,
  ) -> i32;
  fn OH_ArkUI_NodeEvent_GetInputEvent(event: *mut c_void) -> *mut c_void;
  fn OH_ArkUI_UIInputEvent_GetAction(event: *const c_void) -> i32;
  fn OH_ArkUI_UIInputEvent_GetToolType(event: *const c_void) -> i32;
  fn OH_ArkUI_PointerEvent_GetPointerCount(event: *const c_void) -> u32;
  fn OH_ArkUI_PointerEvent_GetPointerId(event: *const c_void, index: u32) -> i32;
  fn OH_ArkUI_PointerEvent_GetXByIndex(event: *const c_void, index: u32) -> f32;
  fn OH_ArkUI_PointerEvent_GetYByIndex(event: *const c_void, index: u32) -> f32;
  fn OH_ArkUI_PointerEvent_GetPressure(event: *const c_void, index: u32) -> f32;
  fn OH_ArkUI_PointerEvent_GetTiltX(event: *const c_void, index: u32) -> f32;
  fn OH_ArkUI_PointerEvent_GetTiltY(event: *const c_void, index: u32) -> f32;
  fn OH_ArkUI_MouseEvent_GetMouseButton(event: *const c_void) -> i32;
  fn OH_ArkUI_MouseEvent_GetMouseAction(event: *const c_void) -> i32;
  fn OH_ArkUI_AxisEvent_GetVerticalAxisValue(event: *const c_void) -> f64;
  fn OH_ArkUI_AxisEvent_GetHorizontalAxisValue(event: *const c_void) -> f64;
}

#[link(name = "native_window")]
extern "C" {
  fn OH_NativeWindow_NativeWindowHandleOpt(window: Window, code: i32, ...) -> i32;
  fn OH_NativeWindow_NativeWindowSetScalingModeV2(window: Window, mode: i32) -> i32;
}

#[link(name = "deviceinfo_ndk.z")]
extern "C" {
  fn OH_GetSdkApiVersion() -> i32;
}

fn optional<T: Copy>(name: &CStr) -> Option<T> {
  extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
  }
  let address = unsafe { dlsym(std::ptr::null_mut(), name.as_ptr()) };
  (!address.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, T>(&address) })
}

fn node_api() -> Option<&'static NodeApi> {
  unsafe {
    (OH_ArkUI_QueryModuleInterfaceByName(NATIVE_NODE, c"ArkUI_NativeNodeAPI_1".as_ptr()) as *const NodeApi)
      .as_ref()
  }
}

/// A texture blends with the page like other nodes; a surface is composited by the system, which is cheaper.
pub fn create_xcomponent(name: &str, surface: bool) -> Option<(Node, XComponent)> {
  let api = node_api()?;
  unsafe {
    let texture_node = !surface && OH_GetSdkApiVersion() >= TEXTURE_NODE_API;
    let node = (api.create)(if texture_node { NODE_XCOMPONENT_TEXTURE } else { NODE_XCOMPONENT });
    if node.is_null() {
      return None;
    }
    // The default is vp, for attributes and events.
    (api.set_length_unit)(node, UNIT_PX);
    let name = CString::new(name).ok()?;
    let mut item = AttributeItem {
      value: std::ptr::null(),
      size: 0,
      string: name.as_ptr(),
      object: std::ptr::null_mut(),
    };
    (api.set_attribute)(node, ATTRIBUTE_ID, &item);
    if !texture_node && !surface {
      item = AttributeItem { value: &TYPE_TEXTURE, size: 1, string: std::ptr::null(), ..item };
      (api.set_attribute)(node, ATTRIBUTE_TYPE, &item);
    }
    let component = OH_NativeXComponent_GetNativeXComponent(node);
    if component.is_null() {
      (api.dispose)(node);
      return None;
    }
    Some((node, component))
  }
}

pub fn register(component: XComponent, callbacks: &'static Callbacks) {
  unsafe { OH_NativeXComponent_RegisterCallback(component, callbacks) };
}

pub fn window_size(component: XComponent, window: Window) -> (i32, i32) {
  let (mut width, mut height) = (0, 0);
  unsafe { OH_NativeXComponent_GetXComponentSize(component, window, &mut width, &mut height) };
  (width as i32, height as i32)
}

pub fn set_window_buffers(window: Window, width: i32, height: i32, scaling: Scaling) {
  unsafe {
    OH_NativeWindow_NativeWindowHandleOpt(window, SET_BUFFER_GEOMETRY, width, height);
    OH_NativeWindow_NativeWindowHandleOpt(window, SET_TIMEOUT, BUFFER_TIMEOUT_MS);
    OH_NativeWindow_NativeWindowSetScalingModeV2(window, scaling as i32);
  }
}

pub fn buffer_count(window: Window) -> i32 {
  let mut count = 0;
  unsafe { OH_NativeWindow_NativeWindowHandleOpt(window, GET_BUFFERQUEUE_SIZE, &mut count as *mut i32) };
  count
}

/// `[action, tool, changed pointer id, then id, x, y, pressure, tiltX, tiltY per pointer]`.
pub fn read_touch(event: *mut c_void) -> Vec<f64> {
  type ChangedPointer = unsafe extern "C" fn(*const c_void, *mut u32) -> i32;
  static CHANGED: OnceLock<Option<ChangedPointer>> = OnceLock::new();
  unsafe {
    let input = OH_ArkUI_NodeEvent_GetInputEvent(event);
    if input.is_null() {
      return Vec::new();
    }
    let changed = CHANGED
      .get_or_init(|| optional(c"OH_ArkUI_PointerEvent_GetChangedPointerId"))
      .and_then(|get| {
        let mut id = 0;
        (get(input, &mut id) == 0).then_some(id as f64)
      });
    let count = OH_ArkUI_PointerEvent_GetPointerCount(input);
    let mut out = Vec::with_capacity(3 + count as usize * 6);
    out.extend([
      OH_ArkUI_UIInputEvent_GetAction(input) as f64,
      OH_ArkUI_UIInputEvent_GetToolType(input) as f64,
      changed.unwrap_or(-1.),
    ]);
    for index in 0..count {
      out.extend([
        OH_ArkUI_PointerEvent_GetPointerId(input, index) as f64,
        OH_ArkUI_PointerEvent_GetXByIndex(input, index) as f64,
        OH_ArkUI_PointerEvent_GetYByIndex(input, index) as f64,
        OH_ArkUI_PointerEvent_GetPressure(input, index) as f64,
        OH_ArkUI_PointerEvent_GetTiltX(input, index) as f64,
        OH_ArkUI_PointerEvent_GetTiltY(input, index) as f64,
      ]);
    }
    out
  }
}

/// `[action, button, x, y]`.
pub fn read_mouse(event: *mut c_void) -> Vec<f64> {
  unsafe {
    let input = OH_ArkUI_NodeEvent_GetInputEvent(event);
    if input.is_null() {
      return Vec::new();
    }
    vec![
      OH_ArkUI_MouseEvent_GetMouseAction(input) as f64,
      OH_ArkUI_MouseEvent_GetMouseButton(input) as f64,
      OH_ArkUI_PointerEvent_GetXByIndex(input, 0) as f64,
      OH_ArkUI_PointerEvent_GetYByIndex(input, 0) as f64,
    ]
  }
}

/// `[deltaX, deltaY, x, y]`, none for the end of a scroll: it repeats the last deltas.
pub fn read_wheel(event: *mut c_void) -> Vec<f64> {
  type GetAction = unsafe extern "C" fn(*const c_void) -> i32;
  static GET_ACTION: OnceLock<Option<GetAction>> = OnceLock::new();
  unsafe {
    let input = OH_ArkUI_NodeEvent_GetInputEvent(event);
    let action = GET_ACTION.get_or_init(|| optional(c"OH_ArkUI_AxisEvent_GetAxisAction"));
    if input.is_null() || action.is_some_and(|action| action(input) >= AXIS_END) {
      return Vec::new();
    }
    vec![
      OH_ArkUI_AxisEvent_GetHorizontalAxisValue(input),
      OH_ArkUI_AxisEvent_GetVerticalAxisValue(input),
      OH_ArkUI_PointerEvent_GetXByIndex(input, 0) as f64,
      OH_ArkUI_PointerEvent_GetYByIndex(input, 0) as f64,
    ]
  }
}
