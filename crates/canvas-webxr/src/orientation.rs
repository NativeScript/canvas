//! The device's own orientation, for inline sessions with a `local` space.

use crate::math::{normalize_quat, quat_mul, rotate_vec3};
use std::f64::consts::FRAC_1_SQRT_2;

/// Sensors report in a world whose z axis points up; in WebXR's it is y.
const Z_UP_TO_Y_UP: [f64; 4] = [-FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2];

/// `device` turns the device's natural axes (x right, y up the screen, z out of it) to the sensors'
/// world. `screen_angle` is how far the UI is turned from the natural orientation, in degrees.
fn viewer_orientation(device: [f64; 4], screen_angle: f64) -> [f64; 4] {
    let half = -screen_angle.to_radians() / 2.0;
    quat_mul(
        quat_mul(Z_UP_TO_Y_UP, device),
        [0.0, 0.0, half.sin(), half.cos()],
    )
}

/// The turn about y that puts `orientation`'s heading at 0.
pub(crate) fn recentring(orientation: [f64; 4]) -> [f64; 4] {
    let forward = rotate_vec3(orientation, [0.0, 0.0, -1.0]);
    // Pointing straight up or down there is no heading but the top of the screen's.
    let heading = if forward[0].hypot(forward[2]) > 0.1 {
        forward
    } else {
        let up = rotate_vec3(orientation, [0.0, 1.0, 0.0]);
        let sign = -forward[1].signum();
        [up[0] * sign, 0.0, up[2] * sign]
    };
    let half = heading[0].atan2(-heading[2]) / 2.0;
    [0.0, half.sin(), 0.0, half.cos()]
}

/// One session's view of the sensors: `local` faces where the device did when it started.
pub(crate) struct DeviceOrientation {
    recentring: Option<[f64; 4]>,
}

impl DeviceOrientation {
    /// None if the device has no such sensor.
    pub(crate) fn start() -> Option<Self> {
        source::start().then_some(Self { recentring: None })
    }

    pub(crate) fn latest(&mut self) -> Option<[f64; 4]> {
        let (device, screen_angle) = source::latest()?;
        let orientation = viewer_orientation(normalize_quat(device).ok()?, screen_angle);
        let recentring = *self
            .recentring
            .get_or_insert_with(|| recentring(orientation));
        normalize_quat(quat_mul(recentring, orientation)).ok()
    }
}

impl Drop for DeviceOrientation {
    fn drop(&mut self) {
        source::stop();
    }
}

#[cfg(target_os = "android")]
pub use source::set_screen_angle;

/// Android's sensors through the NDK.
#[cfg(target_os = "android")]
mod source {
    use parking_lot::Mutex;
    use std::ffi::{c_int, c_void};

    const TYPE_GAME_ROTATION_VECTOR: c_int = 15;
    const PERIOD_US: i32 = 10_000;

    /// `ASensorEvent`, whose `vector` starts the data union.
    #[repr(C)]
    struct SensorEvent {
        version: i32,
        sensor: i32,
        kind: i32,
        reserved0: i32,
        timestamp: i64,
        data: [f32; 16],
        flags: u32,
        reserved1: [i32; 3],
    }

    type Callback = extern "C" fn(fd: c_int, events: c_int, data: *mut c_void) -> c_int;

    #[link(name = "android")]
    extern "C" {
        fn ALooper_forThread() -> *mut c_void;
        fn ASensorManager_getInstance() -> *mut c_void;
        fn ASensorManager_getDefaultSensor(manager: *mut c_void, kind: c_int) -> *const c_void;
        fn ASensorManager_createEventQueue(
            manager: *mut c_void,
            looper: *mut c_void,
            ident: c_int,
            callback: Callback,
            data: *mut c_void,
        ) -> *mut c_void;
        fn ASensorManager_destroyEventQueue(manager: *mut c_void, queue: *mut c_void) -> c_int;
        fn ASensorEventQueue_enableSensor(queue: *mut c_void, sensor: *const c_void) -> c_int;
        fn ASensorEventQueue_disableSensor(queue: *mut c_void, sensor: *const c_void) -> c_int;
        fn ASensorEventQueue_setEventRate(
            queue: *mut c_void,
            sensor: *const c_void,
            usec: i32,
        ) -> c_int;
        fn ASensorEventQueue_getEvents(
            queue: *mut c_void,
            events: *mut SensorEvent,
            count: usize,
        ) -> isize;
    }

    struct Sensor {
        users: usize,
        queue: *mut c_void,
        latest: Option<[f64; 4]>,
        screen_angle: f64,
    }

    unsafe impl Send for Sensor {}

    static SENSOR: Mutex<Sensor> = Mutex::new(Sensor {
        users: 0,
        queue: std::ptr::null_mut(),
        latest: None,
        screen_angle: 0.0,
    });

    extern "C" fn on_events(_: c_int, _: c_int, _: *mut c_void) -> c_int {
        let mut sensor = SENSOR.lock();
        if sensor.queue.is_null() {
            return 0;
        }
        let mut event: SensorEvent = unsafe { std::mem::zeroed() };
        while unsafe { ASensorEventQueue_getEvents(sensor.queue, &mut event, 1) } > 0 {
            let [x, y, z, w, ..] = event.data;
            sensor.latest = Some([x, y, z, w].map(f64::from));
        }
        1
    }

    pub fn set_screen_angle(degrees: f64) {
        SENSOR.lock().screen_angle = degrees;
    }

    pub(super) fn start() -> bool {
        let mut sensor = SENSOR.lock();
        if sensor.users == 0 {
            unsafe {
                let looper = ALooper_forThread();
                let manager = ASensorManager_getInstance();
                if looper.is_null() || manager.is_null() {
                    return false;
                }
                let rotation = ASensorManager_getDefaultSensor(manager, TYPE_GAME_ROTATION_VECTOR);
                if rotation.is_null() {
                    return false;
                }
                let queue = ASensorManager_createEventQueue(
                    manager,
                    looper,
                    0,
                    on_events,
                    std::ptr::null_mut(),
                );
                if queue.is_null() {
                    return false;
                }
                ASensorEventQueue_enableSensor(queue, rotation);
                ASensorEventQueue_setEventRate(queue, rotation, PERIOD_US);
                sensor.queue = queue;
            }
        }
        sensor.users += 1;
        true
    }

    pub(super) fn latest() -> Option<([f64; 4], f64)> {
        let sensor = SENSOR.lock();
        Some((sensor.latest?, sensor.screen_angle))
    }

    pub(super) fn stop() {
        let mut sensor = SENSOR.lock();
        sensor.users = sensor.users.saturating_sub(1);
        if sensor.users > 0 {
            return;
        }
        sensor.latest = None;
        let queue = std::mem::replace(&mut sensor.queue, std::ptr::null_mut());
        // Its callback takes the lock.
        drop(sensor);
        unsafe {
            let manager = ASensorManager_getInstance();
            let rotation = ASensorManager_getDefaultSensor(manager, TYPE_GAME_ROTATION_VECTOR);
            ASensorEventQueue_disableSensor(queue, rotation);
            ASensorManager_destroyEventQueue(manager, queue);
        }
    }
}

/// CoreMotion, which the platform code owns.
#[cfg(target_vendor = "apple")]
mod source {
    use crate::device::platform;

    pub(super) fn start() -> bool {
        platform().is_some_and(|platform| platform.start_motion())
    }

    pub(super) fn latest() -> Option<([f64; 4], f64)> {
        platform()?.motion()
    }

    pub(super) fn stop() {
        if let Some(platform) = platform() {
            platform.stop_motion();
        }
    }
}

#[cfg(not(any(target_os = "android", target_vendor = "apple")))]
mod source {
    pub(super) fn start() -> bool {
        false
    }

    pub(super) fn latest() -> Option<([f64; 4], f64)> {
        None
    }

    pub(super) fn stop() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(axis: usize, degrees: f64) -> [f64; 4] {
        let half = degrees.to_radians() / 2.0;
        let mut q = [0.0, 0.0, 0.0, half.cos()];
        q[axis] = half.sin();
        q
    }

    fn assert_vec(actual: [f64; 3], expected: [f64; 3]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-9, "{actual:?} != {expected:?}");
        }
    }

    fn forward(q: [f64; 4]) -> [f64; 3] {
        rotate_vec3(q, [0.0, 0.0, -1.0])
    }

    fn up(q: [f64; 4]) -> [f64; 3] {
        rotate_vec3(q, [0.0, 1.0, 0.0])
    }

    #[test]
    fn a_phone_held_upright_looks_ahead() {
        let viewer = viewer_orientation(about(0, 90.0), 0.0);
        assert_vec(forward(viewer), [0.0, 0.0, -1.0]);
        assert_vec(up(viewer), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_phone_on_a_table_looks_down() {
        let viewer = viewer_orientation(about(0, 0.0), 0.0);
        assert_vec(forward(viewer), [0.0, -1.0, 0.0]);
    }

    #[test]
    fn a_landscape_ui_keeps_up_pointing_up() {
        // Upright, then turned a quarter counterclockwise, with the UI following.
        let device = quat_mul(about(0, 90.0), about(2, 90.0));
        let viewer = viewer_orientation(device, 90.0);
        assert_vec(forward(viewer), [0.0, 0.0, -1.0]);
        assert_vec(up(viewer), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn recentring_drops_the_heading_only() {
        // Facing west, tilted 30 degrees down.
        let device = quat_mul(about(2, 90.0), about(0, 60.0));
        let viewer = viewer_orientation(device, 0.0);
        let centred = quat_mul(recentring(viewer), viewer);
        let (sin, cos) = 30f64.to_radians().sin_cos();
        assert_vec(forward(centred), [0.0, -sin, -cos]);
        assert!(up(centred)[1] > 0.0);
    }

    #[test]
    fn recentring_works_flat_on_a_table() {
        let viewer = viewer_orientation(about(2, 70.0), 0.0);
        let centred = quat_mul(recentring(viewer), viewer);
        assert_vec(forward(centred), [0.0, -1.0, 0.0]);
        assert_vec(up(centred), [0.0, 0.0, -1.0]);
    }
}
