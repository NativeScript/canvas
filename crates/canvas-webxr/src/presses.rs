//! Input sources that last as long as a press: touches and pinches.

use crate::types::{XrEventKind, XrNativeEvent};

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

struct Press<T> {
    pointer: i32,
    source_id: u32,
    at: T,
    phase: Phase,
    /// Ended before JS saw it start.
    quick_end: Option<bool>,
}

pub struct Presses<T> {
    presses: Vec<Press<T>>,
    next_source_id: u32,
}

impl<T> Default for Presses<T> {
    fn default() -> Self {
        Self {
            presses: Vec::new(),
            next_source_id: 0,
        }
    }
}

impl<T: Copy> Presses<T> {
    /// `phase` is 0 down, 1 move, 2 up, 3 cancel.
    /// Without `at` it stays where it was.
    pub fn press(&mut self, pointer: i32, phase: u32, at: Option<T>) {
        if phase == 0 {
            let Some(at) = at else {
                return;
            };
            self.next_source_id += 1;
            self.presses.push(Press {
                pointer,
                source_id: self.next_source_id,
                at,
                phase: Phase::Started,
                quick_end: None,
            });
            return;
        }
        let Some(press) = self.presses.iter_mut().find(|press| {
            press.pointer == pointer
                && press.quick_end.is_none()
                && matches!(press.phase, Phase::Started | Phase::Held)
        }) else {
            return;
        };
        press.at = at.unwrap_or(press.at);
        if phase < 2 {
            return;
        }
        let cancelled = phase == 3;
        if press.phase == Phase::Started {
            press.quick_end = Some(cancelled);
        } else {
            press.phase = Phase::Ended { cancelled };
        }
    }

    /// The sources of a new frame, each with its id, whose events go to `events`.
    pub fn next_frame<'a>(
        &'a mut self,
        events: &'a mut Vec<XrNativeEvent>,
    ) -> impl Iterator<Item = (u32, T)> + 'a {
        self.presses.retain(|press| press.phase != Phase::Gone);
        self.presses.iter_mut().map(|press| {
            let id = press.source_id;
            let mut event = |kind| events.push(XrNativeEvent::input(kind, id));
            press.phase = match press.phase {
                Phase::Started => {
                    event(XrEventKind::SelectStart);
                    match press.quick_end {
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
            (id, press.at)
        })
    }
}
