//! The touch screen (the Android app): what changes when the game is played
//! with fingers instead of a mouse and a keyboard.
//!
//! - The first finger is the mouse (vendor/miniquad's Android backend), so
//!   every screen works as it does with a mouse; two fingers turn the table
//!   and pinch to zoom ([`TwoFingers`]).
//! - The interface is as large as the screens allow ([`crate::ui::update_scale`]),
//!   nothing stays highlighted where the last tap was, and the texts say
//!   "tap" for "click" (`crate::i18n`).
//! - A text field brings up the on-screen keyboard ([`Keyboard`]), and the
//!   interface slides up to keep the field in sight above it.
//! - What only a desktop has is left out: the keys, full screen, Quit.
//!
//! A development build on a desktop turns it on with `SNOOK_LEGEND_TOUCH=1`
//! (with `--window 2400x1080`, a phone's screen), to see the phone's
//! interface without one.

use std::sync::OnceLock;

use macroquad::prelude::*;

/// The game is played on a touch screen.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "android") || crate::dev::flag("SNOOK_LEGEND_TOUCH"))
}

/// The on-screen keyboard: up while a text field has the focus, and the
/// field let go when the player puts the keyboard away.
#[derive(Default)]
pub struct Keyboard {
    /// The game asked for the keyboard (a field has the focus).
    asked: bool,
    /// The keyboard came up since it was asked for.
    seen: bool,
    /// The field it was asked for.
    field: Option<u64>,
}

impl Keyboard {
    /// Call once a frame with the text field that has the focus (if one
    /// has) and whether a field was tapped; returns true when the player
    /// put the keyboard away (the field should let go of the focus, so a tap
    /// on it brings the keyboard back).
    pub fn update(&mut self, field: Option<u64>, tapped_field: bool) -> bool {
        let typing = field.is_some();
        // Asked again for another field: the keyboard starts afresh there
        // (nothing it was composing goes on in the new field).
        if typing && (!self.asked || field != self.field || tapped_field && !self.up_now()) {
            self.asked = true;
            self.seen = false;
            self.field = field;
            macroquad::miniquad::window::show_keyboard(true);
        } else if !typing && self.asked {
            self.asked = false;
            self.field = None;
            macroquad::miniquad::window::show_keyboard(false);
        }
        if self.asked && self.up_now() {
            self.seen = true;
        }
        if self.asked && self.seen && !self.up_now() {
            self.asked = false;
            self.field = None;
            return true;
        }
        false
    }

    /// How many pixels of the screen the keyboard covers, from the bottom
    /// (0 when it is away): the interface slides up by as much as the
    /// field being typed in needs (see `crate::ui`). A development build
    /// on a desktop plays a keyboard of `SNOOK_LEGEND_KEYBOARD_HEIGHT`
    /// pixels while a field has the focus.
    pub fn covers(&self) -> f32 {
        #[cfg(target_os = "android")]
        return crate::android::keyboard_height() as f32;
        #[cfg(not(target_os = "android"))]
        if self.asked {
            crate::dev::var("SNOOK_LEGEND_KEYBOARD_HEIGHT")
                .and_then(|h| h.parse().ok())
                .unwrap_or(0.0)
        } else {
            0.0
        }
    }

    fn up_now(&self) -> bool {
        #[cfg(target_os = "android")]
        return crate::android::keyboard_visible();
        #[cfg(not(target_os = "android"))]
        false
    }
}

/// How many fingers are on the screen.
pub fn fingers() -> usize {
    touches()
        .iter()
        .filter(|t| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled))
        .count()
}

/// Two fingers on the screen, followed from frame to frame.
#[derive(Default)]
pub struct TwoFingers {
    last: Option<(Vec2, f32)>,
}

/// What two fingers did since the last frame.
pub struct Gesture {
    /// The point between them (pixels).
    pub middle: Vec2,
    /// How far that point moved (pixels): both fingers dragged together.
    pub moved: Vec2,
    /// How much further apart they are (above 1 spread, below 1 pinched).
    pub spread: f32,
}

impl TwoFingers {
    /// Call once a frame; `None` unless two fingers are down (and were last
    /// frame too).
    pub fn update(&mut self) -> Option<Gesture> {
        let mut live: Vec<Touch> = touches()
            .into_iter()
            .filter(|t| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            .collect();
        if live.len() < 2 {
            self.last = None;
            return None;
        }
        live.sort_by_key(|t| t.id);
        let (a, b) = (live[0].position, live[1].position);
        let (middle, apart) = ((a + b) * 0.5, a.distance(b).max(1.0));
        let change =
            self.last.map(|(m, d)| Gesture { middle, moved: middle - m, spread: apart / d });
        self.last = Some((middle, apart));
        change
    }
}
