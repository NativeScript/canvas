//! Tracked controllers, laid out as WebXR's `xr-standard` gamepads.

use openxr as xr;

use crate::openxr_backend::{failed, native_pose};
use crate::types::{
    XrError, XrEventKind, XrHandedness, XrNativeEvent, XrNativeGamepad, XrNativeGamepadButton,
    XrNativeInputSource, XrTargetRayMode,
};

#[derive(Clone, Copy)]
enum Control {
    Trigger,
    Squeeze,
    Touchpad,
    TouchpadPress,
    Stick,
    StickPress,
    A,
    B,
}

struct Profile {
    path: &'static str,
    /// Ids from the WebXR input profiles registry, the most specific first.
    ids: &'static [&'static str],
    /// Same paths for both hands.
    both: &'static [(Control, &'static str)],
    left: &'static [(Control, &'static str)],
    right: &'static [(Control, &'static str)],
}

const PROFILES: &[Profile] = &[
    Profile {
        path: "/interaction_profiles/khr/simple_controller",
        ids: &["generic-trigger"],
        both: &[(Control::Trigger, "select/click")],
        left: &[],
        right: &[],
    },
    Profile {
        path: "/interaction_profiles/oculus/touch_controller",
        ids: &[
            "oculus-touch-v3",
            "oculus-touch-v2",
            "oculus-touch",
            "generic-trigger-squeeze-thumbstick",
        ],
        both: &[
            (Control::Trigger, "trigger/value"),
            (Control::Squeeze, "squeeze/value"),
            (Control::Stick, "thumbstick"),
            (Control::StickPress, "thumbstick/click"),
        ],
        left: &[(Control::A, "x/click"), (Control::B, "y/click")],
        right: &[(Control::A, "a/click"), (Control::B, "b/click")],
    },
    Profile {
        path: "/interaction_profiles/valve/index_controller",
        ids: &[
            "valve-index",
            "htc-vive",
            "generic-trigger-squeeze-touchpad-thumbstick",
        ],
        both: &[
            (Control::Trigger, "trigger/value"),
            (Control::Squeeze, "squeeze/value"),
            (Control::Touchpad, "trackpad"),
            (Control::TouchpadPress, "trackpad/force"),
            (Control::Stick, "thumbstick"),
            (Control::StickPress, "thumbstick/click"),
            (Control::A, "a/click"),
            (Control::B, "b/click"),
        ],
        left: &[],
        right: &[],
    },
    Profile {
        path: "/interaction_profiles/htc/vive_controller",
        ids: &["htc-vive", "generic-trigger-squeeze-touchpad"],
        both: &[
            (Control::Trigger, "trigger/value"),
            (Control::Squeeze, "squeeze/click"),
            (Control::Touchpad, "trackpad"),
            (Control::TouchpadPress, "trackpad/click"),
        ],
        left: &[],
        right: &[],
    },
    Profile {
        path: "/interaction_profiles/microsoft/motion_controller",
        ids: &[
            "microsoft-mixed-reality",
            "windows-mixed-reality",
            "generic-trigger-squeeze-touchpad-thumbstick",
        ],
        both: &[
            (Control::Trigger, "trigger/value"),
            (Control::Squeeze, "squeeze/click"),
            (Control::Touchpad, "trackpad"),
            (Control::TouchpadPress, "trackpad/click"),
            (Control::Stick, "thumbstick"),
            (Control::StickPress, "thumbstick/click"),
        ],
        left: &[],
        right: &[],
    },
];

struct Actions {
    set: xr::ActionSet,
    aim: xr::Action<xr::Posef>,
    grip: xr::Action<xr::Posef>,
    trigger: xr::Action<f32>,
    squeeze: xr::Action<f32>,
    touchpad: xr::Action<xr::Vector2f>,
    touchpad_press: xr::Action<f32>,
    stick: xr::Action<xr::Vector2f>,
    stick_press: xr::Action<f32>,
    a: xr::Action<f32>,
    b: xr::Action<f32>,
}

impl Actions {
    fn new(instance: &xr::Instance, hands: &[xr::Path]) -> xr::Result<Self> {
        let set = instance.create_action_set("webxr", "WebXR", 0)?;
        let float = |name: &str, label: &str| set.create_action::<f32>(name, label, hands);
        let axes = |name: &str, label: &str| set.create_action::<xr::Vector2f>(name, label, hands);
        let pose = |name: &str, label: &str| set.create_action::<xr::Posef>(name, label, hands);
        Ok(Self {
            aim: pose("aim", "Point")?,
            grip: pose("grip", "Hold")?,
            trigger: float("trigger", "Select")?,
            squeeze: float("squeeze", "Squeeze")?,
            touchpad: axes("touchpad", "Touchpad")?,
            touchpad_press: float("touchpad_press", "Touchpad press")?,
            stick: axes("thumbstick", "Thumbstick")?,
            stick_press: float("thumbstick_press", "Thumbstick press")?,
            a: float("a", "First button")?,
            b: float("b", "Second button")?,
            set,
        })
    }

    fn bind(&self, control: Control, path: xr::Path) -> xr::Binding<'_> {
        match control {
            Control::Trigger => xr::Binding::new(&self.trigger, path),
            Control::Squeeze => xr::Binding::new(&self.squeeze, path),
            Control::Touchpad => xr::Binding::new(&self.touchpad, path),
            Control::TouchpadPress => xr::Binding::new(&self.touchpad_press, path),
            Control::Stick => xr::Binding::new(&self.stick, path),
            Control::StickPress => xr::Binding::new(&self.stick_press, path),
            Control::A => xr::Binding::new(&self.a, path),
            Control::B => xr::Binding::new(&self.b, path),
        }
    }

    /// A runtime refuses the profiles it doesn't know, which is no reason to stop.
    fn suggest(&self, instance: &xr::Instance, profile: &Profile) -> xr::Result<()> {
        let mut bindings = Vec::new();
        for (hand, own) in [("left", profile.left), ("right", profile.right)] {
            let path =
                |input: &str| instance.string_to_path(&format!("/user/hand/{hand}/input/{input}"));
            bindings.push(xr::Binding::new(&self.aim, path("aim/pose")?));
            bindings.push(xr::Binding::new(&self.grip, path("grip/pose")?));
            for &(control, input) in profile.both.iter().chain(own) {
                bindings.push(self.bind(control, path(input)?));
            }
        }
        instance
            .suggest_interaction_profile_bindings(instance.string_to_path(profile.path)?, &bindings)
    }
}

struct Hand {
    /// New whenever the profile is: a WebXR input source keeps its profiles for life.
    id: u32,
    handedness: XrHandedness,
    path: xr::Path,
    aim: xr::Space,
    grip: xr::Space,
    profile: Option<&'static Profile>,
    selecting: bool,
    squeezing: bool,
}

/// Declared before the actions its spaces come from.
pub(crate) struct Input {
    hands: Vec<Hand>,
    actions: Actions,
    next_id: u32,
}

impl Input {
    pub(crate) fn new(
        instance: &xr::Instance,
        session: &xr::Session<xr::AnyGraphics>,
    ) -> Result<Self, XrError> {
        Self::build(instance, session).map_err(failed("set up its controllers"))
    }

    fn build(instance: &xr::Instance, session: &xr::Session<xr::AnyGraphics>) -> xr::Result<Self> {
        let paths = [
            instance.string_to_path("/user/hand/left")?,
            instance.string_to_path("/user/hand/right")?,
        ];
        let actions = Actions::new(instance, &paths)?;
        for profile in PROFILES {
            let _ = actions.suggest(instance, profile);
        }
        session.attach_action_sets(&[&actions.set])?;
        let hand = |id, handedness, path| {
            Ok(Hand {
                id,
                handedness,
                path,
                aim: actions
                    .aim
                    .create_space(session.clone(), path, xr::Posef::IDENTITY)?,
                grip: actions
                    .grip
                    .create_space(session.clone(), path, xr::Posef::IDENTITY)?,
                profile: None,
                selecting: false,
                squeezing: false,
            })
        };
        Ok(Self {
            hands: vec![
                hand(1, XrHandedness::Left, paths[0])?,
                hand(2, XrHandedness::Right, paths[1])?,
            ],
            actions,
            next_id: 3,
        })
    }

    pub(crate) fn profiles_changed(
        &mut self,
        instance: &xr::Instance,
        session: &xr::Session<xr::AnyGraphics>,
    ) {
        for hand in &mut self.hands {
            let profile = session
                .current_interaction_profile(hand.path)
                .and_then(|path| instance.path_to_string(path))
                .ok()
                .and_then(|path| PROFILES.iter().find(|profile| profile.path == path));
            let changed = match (hand.profile, profile) {
                (Some(old), Some(new)) => old.path != new.path,
                (old, new) => old.is_some() != new.is_some(),
            };
            if changed {
                hand.profile = profile;
                hand.id = self.next_id;
                self.next_id += 1;
            }
        }
    }

    pub(crate) fn profiles(&self, id: u32) -> Vec<String> {
        self.hands
            .iter()
            .find(|hand| hand.id == id)
            .and_then(|hand| hand.profile)
            .map(|profile| profile.ids.iter().map(|id| id.to_string()).collect())
            .unwrap_or_default()
    }

    pub(crate) fn sources(
        &mut self,
        session: &xr::Session<xr::AnyGraphics>,
        local: &xr::Space,
        time: xr::Time,
        events: &mut Vec<XrNativeEvent>,
    ) -> Vec<XrNativeInputSource> {
        let actions = &self.actions;
        let _ = session.sync_actions(&[xr::ActiveActionSet::new(&actions.set)]);
        let mut sources = Vec::with_capacity(self.hands.len());
        for hand in &mut self.hands {
            let path = hand.path;
            if !actions.aim.is_active(session, path).unwrap_or(false) {
                hand.selecting = false;
                hand.squeezing = false;
                continue;
            }
            let value = |action: &xr::Action<f32>| {
                action
                    .state(session, path)
                    .map_or(0.0, |state| state.current_state as f64)
            };
            // OpenXR's y points up, a gamepad's down.
            let axes = |action: &xr::Action<xr::Vector2f>| {
                action.state(session, path).map_or([0.0; 2], |state| {
                    let value = state.current_state;
                    [value.x as f64, -value.y as f64]
                })
            };
            let trigger = XrNativeGamepadButton::analog(value(&actions.trigger));
            let squeeze = XrNativeGamepadButton::analog(value(&actions.squeeze));
            let id = hand.id;
            use XrEventKind::*;
            for (was, is, [start, act, end]) in [
                (
                    &mut hand.selecting,
                    trigger.pressed,
                    [SelectStart, Select, SelectEnd],
                ),
                (
                    &mut hand.squeezing,
                    squeeze.pressed,
                    [SqueezeStart, Squeeze, SqueezeEnd],
                ),
            ] {
                let kinds: &[_] = match (*was, is) {
                    (false, true) => &[start],
                    (true, false) => &[act, end],
                    _ => &[],
                };
                events.extend(kinds.iter().map(|&kind| XrNativeEvent::input(kind, id)));
                *was = is;
            }

            let (touchpad, stick) = (axes(&actions.touchpad), axes(&actions.stick));
            let press = |action, axes: [f64; 2]| {
                let mut button = XrNativeGamepadButton::analog(value(action));
                button.touched |= axes != [0.0; 2];
                button
            };
            let locate = |space: &xr::Space| {
                space
                    .locate(local, time)
                    .ok()
                    .and_then(|location| native_pose(&location))
            };
            sources.push(XrNativeInputSource {
                id,
                handedness: hand.handedness,
                target_ray_mode: XrTargetRayMode::TrackedPointer,
                target_ray_pose: locate(&hand.aim),
                grip_pose: locate(&hand.grip),
                gamepad: Some(XrNativeGamepad {
                    buttons: vec![
                        trigger,
                        squeeze,
                        press(&actions.touchpad_press, touchpad),
                        press(&actions.stick_press, stick),
                        XrNativeGamepadButton::digital(value(&actions.a) > 0.5),
                        XrNativeGamepadButton::digital(value(&actions.b) > 0.5),
                    ],
                    axes: [touchpad, stick].concat(),
                }),
            });
        }
        sources
    }
}
