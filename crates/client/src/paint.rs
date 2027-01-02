//! Drawing helpers with the same names as macroquad's shape functions, but
//! multiplied by a global opacity, so a whole layer of the interface (the
//! in-game HUD) can fade in and out smoothly.

use std::sync::atomic::{AtomicU32, Ordering};

use macroquad::prelude::{Color, Vec2};
use macroquad::shapes as mq;

static OPACITY: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// The fade of a screen coming in (on top of [`OPACITY`]).
static SCREEN: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Opacity applied to everything drawn through this module (and the UI text).
pub fn set_opacity(a: f32) {
    OPACITY.store(a.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// The opacity set with [`set_opacity`] (a layer's: save it and set it
/// back, or multiply it, around something drawn fainter).
pub fn opacity() -> f32 {
    f32::from_bits(OPACITY.load(Ordering::Relaxed))
}

/// How opaque what is drawn now shows: the layer's opacity and the fade of
/// a screen coming in. (Never set back with [`set_opacity`]: that would
/// keep the fade for good.)
pub fn alpha() -> f32 {
    opacity() * f32::from_bits(SCREEN.load(Ordering::Relaxed))
}

/// How far a screen that just opened has faded in (1: all there).
pub fn set_screen_fade(a: f32) {
    SCREEN.store(a.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

/// Runs `f` with everything drawn as opaque as it is (no layer's opacity, no
/// screen's fade), for a drawing that is kept (see [`crate::aa::record`]).
pub fn opaque<R>(f: impl FnOnce() -> R) -> R {
    let one = 1.0f32.to_bits();
    let layer = OPACITY.swap(one, Ordering::Relaxed);
    let screen = SCREEN.swap(one, Ordering::Relaxed);
    let out = f();
    OPACITY.store(layer, Ordering::Relaxed);
    SCREEN.store(screen, Ordering::Relaxed);
    out
}

pub fn fade(c: Color) -> Color {
    Color::new(c.r, c.g, c.b, c.a * alpha())
}

pub fn draw_rectangle(x: f32, y: f32, w: f32, h: f32, c: Color) {
    mq::draw_rectangle(x, y, w, h, fade(c));
}

/// (Circles, lines and ellipses are anti-aliased: see [`crate::aa`].)
pub fn draw_circle(x: f32, y: f32, r: f32, c: Color) {
    crate::aa::circle(Vec2::new(x, y), r, fade(c));
}

pub fn draw_circle_lines(x: f32, y: f32, r: f32, t: f32, c: Color) {
    crate::aa::circle_lines(Vec2::new(x, y), r, t, fade(c));
}

pub fn draw_line(x1: f32, y1: f32, x2: f32, y2: f32, t: f32, c: Color) {
    crate::aa::line(Vec2::new(x1, y1), Vec2::new(x2, y2), t, fade(c));
}

pub fn draw_triangle(a: Vec2, b: Vec2, c: Vec2, color: Color) {
    mq::draw_triangle(a, b, c, fade(color));
}

pub fn draw_ellipse(x: f32, y: f32, w: f32, h: f32, c: Color) {
    crate::aa::ellipse(Vec2::new(x, y), w, h, fade(c));
}
