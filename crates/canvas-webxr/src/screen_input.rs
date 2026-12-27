//! Touches on the canvas as `screen` input sources: one per touch, for as long as it lasts.

use crate::math::{facing, RigidTransform};
use crate::presses::Presses;
use crate::types::{
    XrHandedness, XrNativeEvent, XrNativeFrame, XrNativeInputSource, XrNativePose, XrTargetRayMode,
};

#[derive(Default)]
pub struct ScreenInput(Presses<[f64; 2]>);

impl ScreenInput {
    /// `x` and `y` go from -1 to 1, right and up. `phase` is 0 down, 1 move, 2 up, 3 cancel.
    pub fn touch(&mut self, pointer: i32, phase: u32, x: f64, y: f64) {
        self.0.press(pointer, phase, Some([x, y]));
    }

    /// Adds the touches to `frame`, whose first view they are cast through.
    pub fn update(&mut self, frame: &mut XrNativeFrame, events: &mut Vec<XrNativeEvent>) {
        let Some(view) = frame.views.first() else {
            return;
        };
        let viewer = RigidTransform {
            position: view.position,
            orientation: view.orientation,
        };
        let projection = view.projection_matrix;
        for (id, [x, y]) in self.0.next_frame(events) {
            // The direction that projects to (x, y).
            let ray = viewer.mul(&RigidTransform {
                position: [0.0; 3],
                orientation: facing([
                    (x + projection[8]) / projection[0],
                    (y + projection[9]) / projection[5],
                    -1.0,
                ]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{perspective_symmetric, rotate_vec3};
    use crate::types::{XrEventKind, XrEye, XrNativeView, XrNativeViewport};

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
