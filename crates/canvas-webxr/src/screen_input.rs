//! Touches on the canvas as `screen` input sources: one per touch, for as long as it lasts.

use crate::math::RigidTransform;
use crate::types::{
    XrEventKind, XrHandedness, XrNativeEvent, XrNativeFrame, XrNativeInputSource, XrNativePose,
    XrTargetRayMode,
};

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// JS hasn't seen the source yet, so it can't take events.
    Started,
    Held,
    Ended {
        cancelled: bool,
    },
    /// Was reported as ended; the next frame drops it.
    Gone,
}

struct Touch {
    pointer: i32,
    source_id: u32,
    x: f64,
    y: f64,
    phase: Phase,
    /// Ended before JS saw it start.
    quick_end: Option<bool>,
}

#[derive(Default)]
pub struct ScreenInput {
    touches: Vec<Touch>,
    next_source_id: u32,
}

impl ScreenInput {
    /// `x` and `y` go from -1 to 1, right and up. `phase` is 0 down, 1 move, 2 up, 3 cancel.
    pub fn touch(&mut self, pointer: i32, phase: u32, x: f64, y: f64) {
        if phase == 0 {
            self.next_source_id += 1;
            self.touches.push(Touch {
                pointer,
                source_id: self.next_source_id,
                x,
                y,
                phase: Phase::Started,
                quick_end: None,
            });
            return;
        }
        let Some(touch) = self.touches.iter_mut().find(|touch| {
            touch.pointer == pointer
                && touch.quick_end.is_none()
                && matches!(touch.phase, Phase::Started | Phase::Held)
        }) else {
            return;
        };
        (touch.x, touch.y) = (x, y);
        if phase < 2 {
            return;
        }
        let cancelled = phase == 3;
        if touch.phase == Phase::Started {
            touch.quick_end = Some(cancelled);
        } else {
            touch.phase = Phase::Ended { cancelled };
        }
    }

    /// Adds the touches to `frame`, whose first view they are cast through.
    pub fn update(&mut self, frame: &mut XrNativeFrame, events: &mut Vec<XrNativeEvent>) {
        self.touches.retain(|touch| touch.phase != Phase::Gone);
        let Some(view) = frame.views.first() else {
            return;
        };
        let viewer = RigidTransform {
            position: view.position,
            orientation: view.orientation,
        };
        let projection = view.projection_matrix;
        for touch in &mut self.touches {
            let id = touch.source_id;
            let mut event = |kind| events.push(XrNativeEvent::input(kind, id));
            touch.phase = match touch.phase {
                Phase::Started => {
                    event(XrEventKind::SelectStart);
                    match touch.quick_end {
                        Some(cancelled) => Phase::Ended { cancelled },
                        None => Phase::Held,
                    }
                }
                Phase::Ended { cancelled } => {
                    if !cancelled {
                        event(XrEventKind::Select);
                    }
                    event(XrEventKind::SelectEnd);
                    Phase::Gone
                }
                phase => phase,
            };
            // The direction that projects to (x, y).
            let direction = [
                (touch.x + projection[8]) / projection[0],
                (touch.y + projection[9]) / projection[5],
                -1.0,
            ];
            let ray = viewer.mul(&RigidTransform {
                position: [0.0; 3],
                orientation: facing(direction),
            });
            frame.input_sources.push(XrNativeInputSource {
                id,
                handedness: XrHandedness::None,
                target_ray_mode: XrTargetRayMode::Screen,
                target_ray_pose: Some(XrNativePose {
                    position: ray.position,
                    orientation: ray.orientation,
                    emulated_position: false,
                    velocity: None,
                }),
                grip_pose: None,
                gamepad: None,
            });
        }
    }
}

/// The shortest turn from -z to `direction`, which points ahead.
fn facing(direction: [f64; 3]) -> [f64; 4] {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    // cross(-z, d) and 1 + dot(-z, d), normalized.
    let q = [y / length, -x / length, 0.0, 1.0 - z / length];
    let norm = (q[0] * q[0] + q[1] * q[1] + q[3] * q[3]).sqrt();
    q.map(|component| component / norm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{perspective_symmetric, rotate_vec3};
    use crate::types::{XrEye, XrNativeView, XrNativeViewport};

    fn frame() -> XrNativeFrame {
        let mut frame = XrNativeFrame::hidden(0.0);
        frame.views.push(XrNativeView {
            eye: XrEye::None,
            position: [1.0, 2.0, 3.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            projection_matrix: perspective_symmetric(std::f64::consts::FRAC_PI_2, 2.0, 0.1, 10.0),
            viewport: XrNativeViewport {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
            },
            recommended_viewport_scale: None,
        });
        frame
    }

    fn step(input: &mut ScreenInput) -> (Vec<XrNativeInputSource>, Vec<XrEventKind>) {
        let (mut frame, mut events) = (frame(), Vec::new());
        input.update(&mut frame, &mut events);
        (
            frame.input_sources,
            events.iter().map(|event| event.kind).collect(),
        )
    }

    #[test]
    fn a_touch_is_a_source_until_it_ends() {
        let mut input = ScreenInput::default();
        input.touch(7, 0, 0.0, 0.0);
        let (sources, events) = step(&mut input);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].target_ray_mode, XrTargetRayMode::Screen);
        assert_eq!(events, [XrEventKind::SelectStart]);
        assert_eq!(step(&mut input).1, []);

        input.touch(7, 2, 0.0, 0.0);
        let (sources, events) = step(&mut input);
        assert_eq!(sources.len(), 1);
        assert_eq!(events, [XrEventKind::Select, XrEventKind::SelectEnd]);
        assert!(step(&mut input).0.is_empty());
    }

    #[test]
    fn a_tap_within_one_frame_is_still_a_select() {
        let mut input = ScreenInput::default();
        input.touch(1, 0, 0.0, 0.0);
        input.touch(1, 2, 0.0, 0.0);
        input.touch(1, 0, 0.5, 0.0);
        assert_eq!(
            step(&mut input).1,
            [XrEventKind::SelectStart, XrEventKind::SelectStart]
        );
        assert_eq!(
            step(&mut input).1,
            [XrEventKind::Select, XrEventKind::SelectEnd]
        );
        assert_eq!(step(&mut input).0.len(), 1);
    }

    #[test]
    fn a_cancelled_touch_selects_nothing() {
        let mut input = ScreenInput::default();
        input.touch(1, 0, 0.0, 0.0);
        step(&mut input);
        input.touch(1, 3, 0.0, 0.0);
        assert_eq!(step(&mut input).1, [XrEventKind::SelectEnd]);
    }

    #[test]
    fn the_ray_goes_through_the_touched_point() {
        let mut input = ScreenInput::default();
        input.touch(1, 0, 1.0, 0.5);
        let pose = step(&mut input).0[0].target_ray_pose.unwrap();
        assert_eq!(pose.position, [1.0, 2.0, 3.0]);
        let ray = rotate_vec3(pose.orientation, [0.0, 0.0, -1.0]);
        // 90 degrees tall and twice as wide: the right edge is 2 across at 1 ahead.
        assert!((ray[0] / -ray[2] - 2.0).abs() < 1e-9);
        assert!((ray[1] / -ray[2] - 0.5).abs() < 1e-9);
    }
}
