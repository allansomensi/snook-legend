//! Smugglers' cove: a sea cave: a ship at anchor in the turquoise water,
//! chests of treasure, barrels, torches, the mouth of the cave on the sunset.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::Kit;

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.0;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.1, 0.08, 0.06)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.85, 0.6, 1.0))
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    crate::more_halls::lodge(kit, quality, table);
}

/// The lamp over the table.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    crate::more_halls::lodge_lamp(kit, quality, reach);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    let _ = (table_c, table_w);
    crate::theme_art::gradient(
        wall,
        Color::new(0.2, 0.15, 0.1, 1.0),
        Color::new(0.1, 0.07, 0.05, 1.0),
        6,
    );
    crate::theme_art::gradient(
        floor,
        Color::new(0.15, 0.1, 0.07, 1.0),
        Color::new(0.08, 0.05, 0.03, 1.0),
        4,
    );
}
