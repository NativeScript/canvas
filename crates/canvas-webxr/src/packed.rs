//! A frame and its events as one run of doubles, so that a frame costs a single call into native
//! and no allocation there. codec.ts reads it: change both together.
//!
//! ```text
//! frame:  hasFrame, predictedDisplayTime, shouldRender, visibility, floorOffsetY, colorTexture,
//!         colorTextureD3D11, viewerPose, viewCount, inputCount, eventCount, views, inputs, events
//! pose:   state (0 none, 1 tracked, 2 emulated position), position 3, orientation 4,
//!         hasVelocity, linear 3, angular 3
//! view:   eye, position 3, orientation 4, projection 16, viewport 4, scale (NaN none)
//! input:  id, handedness, targetRayMode, target ray pose, grip pose, buttonCount (-1 no gamepad),
//!         axisCount, buttons (pressed, touched, value), axes
//! event:  kind, value
//! ```

use crate::types::{
    XrNativeEvent, XrNativeFrame, XrNativeInputSource, XrNativePose, XrNativeView, XrSessionInfo,
};

fn flag(value: bool) -> f64 {
    value as u8 as f64
}

fn pose(out: &mut Vec<f64>, pose: Option<&XrNativePose>) {
    let Some(pose) = pose else {
        out.extend([0.0; 15]);
        return;
    };
    out.push(if pose.emulated_position { 2.0 } else { 1.0 });
    out.extend(pose.position);
    out.extend(pose.orientation);
    let velocity = pose.velocity.unwrap_or_default();
    out.push(flag(pose.velocity.is_some()));
    out.extend(velocity.linear);
    out.extend(velocity.angular);
}

fn view(out: &mut Vec<f64>, view: &XrNativeView) {
    out.push(view.eye.code());
    out.extend(view.position);
    out.extend(view.orientation);
    out.extend(view.projection_matrix);
    let viewport = view.viewport;
    out.extend([viewport.x, viewport.y, viewport.width, viewport.height].map(f64::from));
    out.push(view.recommended_viewport_scale.unwrap_or(f64::NAN));
}

fn input(out: &mut Vec<f64>, source: &XrNativeInputSource) {
    out.extend([
        source.id as f64,
        source.handedness.code(),
        source.target_ray_mode.code(),
    ]);
    pose(out, source.target_ray_pose.as_ref());
    pose(out, source.grip_pose.as_ref());
    let Some(gamepad) = &source.gamepad else {
        out.extend([-1.0, 0.0]);
        return;
    };
    out.extend([gamepad.buttons.len() as f64, gamepad.axes.len() as f64]);
    for button in &gamepad.buttons {
        out.extend([flag(button.pressed), flag(button.touched), button.value]);
    }
    out.extend(&gamepad.axes);
}

/// Replaces what is in `out`.
pub fn pack_frame(out: &mut Vec<f64>, frame: Option<&XrNativeFrame>, events: &[XrNativeEvent]) {
    out.clear();
    match frame {
        Some(frame) => {
            out.extend([
                1.0,
                frame.predicted_display_time,
                flag(frame.should_render),
                frame.visibility_state.code(),
                frame.floor_offset_y,
                frame.color_texture as f64,
                frame.color_texture_d3d11 as f64,
            ]);
            pose(out, frame.viewer_pose.as_ref());
            out.extend(
                [frame.views.len(), frame.input_sources.len(), events.len()].map(|n| n as f64),
            );
            frame.views.iter().for_each(|v| view(out, v));
            frame
                .input_sources
                .iter()
                .for_each(|source| input(out, source));
        }
        None => {
            out.extend([0.0; 7]);
            pose(out, None);
            out.extend([0.0, 0.0, events.len() as f64]);
        }
    }
    for event in events {
        out.extend([event.kind.code(), event.value]);
    }
}

/// sessionId, blend mode, interaction mode, visibility, features, width, height, rendersToCanvas,
/// frameRate (NaN none), supported frame rates.
pub fn pack_session(info: &XrSessionInfo) -> Vec<f64> {
    let mut out = vec![
        info.session_id as f64,
        info.environment_blend_mode.code(),
        info.interaction_mode.code(),
        info.visibility_state.code(),
        info.features.0 as f64,
        info.recommended_width as f64,
        info.recommended_height as f64,
        flag(info.renders_to_canvas),
        info.frame_rate.unwrap_or(f64::NAN),
    ];
    out.extend(&info.supported_frame_rates);
    out
}
