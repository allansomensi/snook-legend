//! Aquarium: a dark gallery between three great tanks, deep blue water
//! behind the glass with its reef, its fish and the light falling through
//! it, a vault of glass under the sea for a ceiling, columns of jellyfish
//! and portholes on the fourth wall, ripples of light on a polished floor.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::add_view;
use crate::halls::{
    BRASS, LEATHER, Lighting, Wall, add_glow, cell, lamp_xs, light, rgb, table_lights, walls,
};
use crate::living::{self, Kind, Motes, View};
use crate::more_halls::{both, wall_box, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.6;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.04, 0.085, 0.13)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(0.86, 0.95, 1.0, 1.0))
}

/// The tanks' windows: their sill and head.
const SILL: f32 = 0.55;
const HEAD: f32 = 2.75;
/// How deep the tanks are behind their glass, where their sand lies at the
/// glass and where their water ends above.
const DEPTH: f32 = 2.2;
const SAND: f32 = 0.3;
const SURFACE: f32 = 3.45;
/// The opening of the vault in the ceiling (half its length and width) and
/// how high the glass rises over it.
const VAULT: Vec2 = vec2(4.3, 1.5);
const RISE: f32 = 0.95;

// --- Textures ------------------------------------------------------------------

/// Light through moving water: a net of bright lines, 0..1. Tileable.
fn caustic(u: f32, v: f32) -> f32 {
    // The net sways: the points are looked up a little aside.
    let wu = u + 0.03 * (TAU * (v * 2.0 + 0.1)).sin() + 0.012 * (TAU * (v * 5.0 + u * 3.0)).sin();
    let wv = v + 0.03 * (TAU * (u * 2.0 + 0.35)).sin() + 0.012 * (TAU * (u * 5.0 - v * 3.0)).cos();
    let net = |n: i32, seed: u32| {
        let (x, y) = (wu * n as f32, wv * n as f32);
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let (mut f1, mut f2) = (9.0f32, 9.0f32);
        for j in -1..=1 {
            for i in -1..=1 {
                let (gx, gy) = (cx + i, cy + j);
                let (hx, hy) = (gx.rem_euclid(n), gy.rem_euclid(n));
                let px = gx as f32 + 0.15 + 0.7 * hash(hx, hy, seed);
                let py = gy as f32 + 0.15 + 0.7 * hash(hx, hy, seed + 1);
                let d = (px - x).hypot(py - y);
                if d < f1 {
                    f2 = f1;
                    f1 = d;
                } else if d < f2 {
                    f2 = d;
                }
            }
        }
        tx::smooth(0.13, 0.0, f2 - f1)
    };
    // Brighter in places, as the swell gathers the light.
    let swell = 0.35 + 0.65 * tx::smooth(0.25, 0.75, fbm(u * 3.0, v * 3.0, 3, 415, 2));
    ((net(4, 411) * 0.85 + net(7, 413) * 0.3) * swell).min(1.0)
}

/// The ripples of light as a picture to lay over the floor and the walls:
/// pale aqua, see-through where there is no light.
fn ripples() -> Pixels {
    let size: u16 = 256;
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let k = caustic(x as f32 / size as f32, y as f32 / size as f32);
            rgba.extend_from_slice(&[150, 235, 255, (k * 255.0) as u8]);
        }
    }
    Pixels { width: size, height: size, rgba }
}

/// The water of a tank seen through its glass (2:1; `u` wraps): blue
/// deepening downwards, shafts of light from the surface, a far reef, a
/// nearer one with sea fans and weed, shoals of small fish, and far off a
/// ray, a shark and a turtle.
fn water() -> Pixels {
    tx::image_wh(512, 256, |u, v| {
        let mut c = tx::mix([0.10, 0.52, 0.70], [0.03, 0.24, 0.50], tx::smooth(0.0, 0.45, v));
        c = tx::mix(c, [0.012, 0.075, 0.22], tx::smooth(0.35, 1.0, v));
        // Shafts of light, leaning, fading with depth.
        let s = u + v * 0.22;
        let ray = noise(s * 14.0, 0.0, 14, 421) * 0.6 + noise(s * 34.0, 0.0, 34, 423) * 0.4;
        let shaft = tx::smooth(0.48, 0.85, ray) * (1.0 - v).powf(1.6);
        c = tx::mix(c, [0.45, 0.85, 0.88], shaft * 0.5);
        // The surface, bright and broken, along the top.
        let top = tx::smooth(0.1, 0.0, v);
        c = tx::mix(c, [0.55, 0.92, 0.95], top * (0.35 + 0.65 * caustic(u * 2.0, v * 3.0)));

        // Far off: a ray, a shark and a turtle, pale shapes in the blue.
        let far = [0.035, 0.17, 0.36];
        let wrap = |x: f32| (x + 0.5).rem_euclid(1.0) - 0.5;
        {
            // The ray: two wings and a long tail.
            let (x, y) = (wrap(u - 0.24) * 2.0, v - 0.27);
            let wing = (x.abs() / 0.15 + (y + x.abs() * 0.25).abs() / 0.035) < 1.0;
            let tail = x > 0.0 && x < 0.3 && (y - x * 0.08).abs() < 0.004 * (1.0 - x / 0.3) + 0.001;
            if wing || tail {
                c = tx::mix(c, far, 0.5);
            }
            // The shark: a long body, a tail, a fin on its back.
            let (x, y) = (wrap(u - 0.72) * 2.0, v - 0.4);
            let body = (x / 0.17).powi(2) + (y / (0.028 * (1.0 - x * 1.5))).powi(2) < 1.0;
            let fin = (-0.02..0.05).contains(&x) && y < 0.0 && y > -0.06 + (x + 0.02) * 0.75;
            let fluke =
                (0.15..0.22).contains(&x) && (y.abs() < (x - 0.14) * 0.75) && y.abs() > (x - 0.19);
            if body || fin || fluke {
                c = tx::mix(c, [0.03, 0.14, 0.31], 0.5);
            }
            // The turtle: a shell and four flippers.
            let (x, y) = (wrap(u - 0.47) * 2.0, v - 0.17);
            let shell = (x / 0.05).powi(2) + (y / 0.028).powi(2) < 1.0;
            let head = ((x + 0.062) / 0.016).powi(2) + (y / 0.012).powi(2) < 1.0;
            let flip = ((x + 0.02 - y.abs() * 0.8) / 0.016).powi(2)
                + ((y.abs() - 0.04) / 0.026).powi(2)
                < 1.0;
            if shell || head || flip {
                c = tx::mix(c, far, 0.5);
            }
        }
        // Shoals: flecks of silver that turn together.
        let (gx, gy) = (u * 96.0, v * 64.0);
        let school = fbm(u * 6.0, v * 5.0, 6, 425, 3);
        let id = (gx as i32, gy as i32);
        if school > 0.6 && v < 0.7 && hash(id.0, id.1, 427) > 0.6 {
            let fx = gx.fract() - 0.5 - (hash(id.0, id.1, 428) - 0.5) * 0.5;
            let fy = gy.fract() - 0.5 - (hash(id.0, id.1, 429) - 0.5) * 0.6;
            if (fx / 0.24).powi(2) + (fy / 0.1).powi(2) < 1.0 {
                c = tx::mix(c, [0.55, 0.80, 0.90], 0.55 * (1.0 - v));
            }
        }
        // The far reef, soft in the haze.
        let ridge = |scale: f32, base: f32, amp: f32, seed: u32| {
            base - amp * fbm(u * scale, 0.3, scale as i32, seed, 4)
                - amp * 0.25 * (noise(u * scale * 6.0, 0.0, (scale * 6.0) as i32, seed + 9)).powi(2)
        };
        let r0 = ridge(4.0, 0.80, 0.26, 431);
        if v > r0 {
            c = tx::mix([0.03, 0.17, 0.35], [0.015, 0.085, 0.21], tx::smooth(r0, r0 + 0.2, v));
        }
        // Weed and sea fans rising from the nearer reef.
        let r1 = ridge(6.0, 0.93, 0.26, 433);
        let cells = 40.0;
        let k = (u * cells).floor() as i32;
        if hash(k, 1, 435) > 0.45 {
            let cu = (k as f32 + 0.5) / cells;
            let top = r1 - 0.08 - 0.2 * hash(k, 2, 437);
            let sway = 0.006 * ((v * 26.0) + k as f32).sin() * tx::smooth(r1, top, v);
            let thick = 0.0022 + 0.004 * tx::smooth(top, r1, v);
            if v > top && (u - cu - sway).abs() < thick {
                c = tx::mix(c, [0.02, 0.16, 0.17], 0.85);
            }
        }
        if v > r1 {
            // Corals: dull patches of colour in the dark of the reef.
            let patch = fbm(u * 24.0, v * 12.0, 24, 439, 3);
            let hue = noise(u * 9.0, v * 5.0, 9, 441);
            let coral = if hue > 0.5 { [0.34, 0.10, 0.30] } else { [0.36, 0.20, 0.10] };
            c = tx::mix([0.012, 0.07, 0.17], coral, tx::smooth(0.55, 0.75, patch) * 0.7);
            c = tx::mix(c, [0.01, 0.045, 0.12], tx::smooth(r1 + 0.02, r1 + 0.22, v));
        }
        tx::to8(c)
    })
}

/// The sea's surface seen from below, for the glass vault and the tops of
/// the tanks: bright in the middle (`v` 0.5), a net of light all over it,
/// a ray and a few fish passing overhead. `u` wraps.
fn surface() -> Pixels {
    image(256, |u, v| {
        let mid = 1.0 - (v - 0.5).abs() * 2.0;
        let mut c = tx::mix([0.03, 0.22, 0.44], [0.16, 0.62, 0.78], tx::smooth(0.0, 1.0, mid));
        let k = caustic(u * 2.0, v * 2.0);
        c = tx::mix(c, [0.72, 0.97, 0.98], k * (0.25 + 0.55 * mid));
        let glare = tx::smooth(0.3, 0.0, ((u - 0.5) * 1.4).hypot(v - 0.5));
        c = tx::mix(c, [0.85, 1.0, 1.0], glare * 0.35);
        let shade = [0.03, 0.17, 0.33];
        // A ray gliding over, and a loose line of fish.
        let (x, y) = (u - 0.22, v - 0.4);
        let wing = (y.abs() / 0.1 + (x + y.abs() * 0.3).abs() / 0.05) < 1.0;
        let tail = x > 0.0 && x < 0.2 && y.abs() < 0.004;
        if wing || tail {
            c = tx::mix(c, shade, 0.8);
        }
        for k in 0..7 {
            let (fx, fy) = (0.55 + 0.055 * k as f32, 0.62 + 0.05 * (k as f32 * 1.9).sin());
            let (x, y) = (u - fx, v - fy);
            let body = (x / 0.022).powi(2) + (y / 0.008).powi(2) < 1.0;
            let fluke = (0.018..0.032).contains(&x) && y.abs() < (x - 0.016) * 0.8;
            if body || fluke {
                c = tx::mix(c, shade, 0.75);
            }
        }
        tx::to8(c)
    })
}

/// The jellyfish of a column tank: bells of pale light trailing their
/// arms in violet water. `u` wraps (twice round the column).
fn jellyfish() -> Pixels {
    // What the picture measures on the column (metres).
    const W: f32 = 1.38;
    const H: f32 = 2.1;
    image(256, |u, v| {
        let glow = 1.0 - ((u * 2.0).fract() - 0.5).abs() * 2.0;
        let mut c = tx::mix([0.06, 0.03, 0.22], [0.20, 0.07, 0.42], tx::smooth(0.0, 1.0, v));
        c = tx::mix(c, [0.30, 0.16, 0.62], glow * 0.35);
        // Specks drifting in the water.
        if hash((u * 256.0) as i32, (v * 256.0) as i32, 451) > 0.994 {
            c = tx::mix(c, [0.8, 0.8, 1.0], 0.5);
        }
        for k in 0..7 {
            let cu = (k as f32 + 0.5) / 7.0 + (hash(k, 1, 453) - 0.5) * 0.06;
            let cv = 0.12 + 0.62 * hash(k, 2, 455);
            let r = 0.09 + 0.07 * hash(k, 3, 457);
            let tone = [[1.0, 0.62, 0.86], [0.60, 0.92, 1.0], [1.0, 0.80, 0.55]][k as usize % 3];
            let x = ((u - cu + 0.5).rem_euclid(1.0) - 0.5) * W;
            let y = (v - cv) * H;
            // The arms: wavy threads below the bell, fading out.
            if y > 0.0 && y < r * 4.5 {
                let fade = 1.0 - y / (r * 4.5);
                for a in -3..=3 {
                    let off = a as f32 * r * 0.26;
                    let wave = r * 0.12 * ((y / r) * 3.0 + a as f32 * 1.7 + k as f32).sin();
                    let thick = if a == 0 { r * 0.1 } else { r * 0.03 };
                    if (x - off - wave * (1.0 + y / r * 0.3)).abs() < thick {
                        c = tx::mix(c, tone, 0.6 * fade);
                    }
                }
            }
            // The bell: a dome, brightest at its rim, ribbed.
            let d = (x / r).powi(2) + (y / (r * 0.85)).powi(2);
            if d < 1.0 && y < r * 0.12 {
                let rim = d.powi(2);
                let rib = 0.85 + 0.15 * ((x / r) * 9.0).cos();
                c = tx::mix(c, tone, (0.45 + 0.55 * rim) * rib);
                if d < 0.2 {
                    c = tx::mix(c, [1.0, 1.0, 1.0], 0.35);
                }
            }
        }
        tx::to8(c)
    })
}

/// The gallery's walls: dark blue panels, brushed, with fine joints and a
/// rivet in each corner. Tileable (two panels across).
fn panels() -> Pixels {
    image(256, |u, v| {
        let (x, y) = ((u * 2.0).fract(), v);
        let brush = noise(0.0, v * 180.0, 180, 461) * 0.6 + noise(u * 3.0, v * 60.0, 60, 463) * 0.4;
        let cloud = fbm(u * 3.0, v * 3.0, 3, 465, 3);
        let mut t = 0.35 + (brush - 0.5) * 0.3 + (cloud - 0.5) * 0.4;
        let edge = x.min(1.0 - x).min((y.min(1.0 - y)) * 2.0);
        if edge < 0.008 {
            t = 1.3;
        } else if edge < 0.02 {
            t -= 0.25;
        }
        let rivet = (x.min(1.0 - x) - 0.05).hypot((y.min(1.0 - y) - 0.025) * 2.0);
        if rivet < 0.012 {
            t -= 0.5;
        }
        tx::to8(tx::mix([0.40, 0.50, 0.62], [0.13, 0.17, 0.25], t))
    })
}

/// The floor: big slabs of black stone, polished, with pale veins and
/// thin joints. Tileable (two slabs each way).
fn slabs() -> Pixels {
    image(512, |u, v| {
        let (x, y) = ((u * 2.0).fract(), (v * 2.0).fract());
        let id = (u * 2.0) as i32 + (v * 2.0) as i32 * 2;
        let cloud = fbm(u * 4.0 + id as f32 * 0.5, v * 4.0, 4, 471, 4);
        let vein = fbm(u * 6.0, v * 6.0, 6, 473 + id as u32, 4);
        let line = tx::smooth(0.035, 0.0, (vein - 0.5).abs());
        let mut c = tx::mix([0.13, 0.17, 0.22], [0.26, 0.32, 0.40], cloud);
        c = tx::mix(c, [0.50, 0.60, 0.68], line * 0.5 * tx::smooth(0.3, 0.7, cloud));
        let speck = hash((u * 512.0) as i32, (v * 512.0) as i32, 475);
        if speck > 0.985 {
            c = tx::mix(c, [0.6, 0.7, 0.8], 0.35);
        }
        if x.min(1.0 - x).min(y.min(1.0 - y)) < 0.006 {
            c = [0.05, 0.065, 0.09];
        }
        tx::to8(c)
    })
}

/// A sea creature drawn as a sign (`x`, `y` in -1..1): a fish, a ray, a
/// jellyfish or a starfish.
fn creature(kind: i32, x: f32, y: f32) -> bool {
    match kind {
        0 => {
            let body = (x / 0.62).powi(2) + (y / 0.36).powi(2) < 1.0 && x < 0.55;
            body || ((0.45..0.95).contains(&x) && y.abs() < (x - 0.4) * 0.8)
        }
        1 => {
            (x.abs() / 0.9 + (y + x.abs() * 0.3).abs() / 0.4) < 1.0
                || (x.abs() < 0.03 && (0.0..0.9).contains(&y))
        }
        2 => {
            let bell = (x / 0.6).powi(2) + ((y + 0.2) / 0.5).powi(2) < 1.0 && y < -0.05;
            let arms = (-0.05..0.85).contains(&y) && ((x * 4.0 + 0.5).fract() - 0.5).abs() < 0.14;
            bell || (arms && x.abs() < 0.55)
        }
        _ => {
            let (r, a) = (x.hypot(y), y.atan2(x));
            r < 0.42 + 0.42 * ((a * 2.5 + 0.6).cos().abs()).powi(3)
        }
    }
}

/// The gallery's signs on one sheet: the lit chart of the creatures (the
/// left half) and two brass plates (the right). The writing is made-up
/// marks.
fn signs() -> Pixels {
    image(256, |u, v| {
        if u < 0.5 {
            // The chart: four creatures, each with its lines of marks.
            let (p, q) = (u * 2.0, v);
            let mut c = tx::mix([0.02, 0.13, 0.24], [0.01, 0.07, 0.16], q);
            let line = [0.45, 0.95, 1.0];
            let edge = p.min(1.0 - p).min(q.min(1.0 - q) * 2.0);
            if (0.05..0.065).contains(&edge) {
                c = line;
            }
            if (0.06..0.1).contains(&q) && (0.2..0.8).contains(&p) && (p * 14.0).fract() < 0.7 {
                c = line;
            }
            let row = ((q - 0.13) / 0.2).floor();
            if (0.0..4.0).contains(&row) {
                let y = ((q - 0.13) / 0.2).fract();
                let (ix, iy) = ((p - 0.3) / 0.18, (y - 0.45) / 0.36);
                if creature(row as i32, ix, iy) {
                    c = tx::mix([0.9, 1.0, 1.0], line, ix.hypot(iy));
                }
                let mark = ((y - 0.2) / 0.16).floor();
                if p > 0.55 && p < 0.9 && (0.0..4.0).contains(&mark) {
                    let my = ((y - 0.2) / 0.16).fract();
                    let dash = hash((p * 22.0) as i32, (row * 4.0 + mark) as i32, 481) > 0.3;
                    if my < 0.4 && dash && (p * 22.0).fract() < 0.75 && p < 0.9 - mark * 0.06 {
                        c = tx::mix(c, line, 0.75);
                    }
                }
            }
            return tx::to8(c);
        }
        // A brass plate: an engraved border, a creature, lines of marks.
        let (p, q) = ((u - 0.5) * 2.0, (v * 2.0).fract());
        let kind = if v < 0.5 { 0 } else { 3 };
        let brushed = noise(p * 4.0, q * 120.0, 120, 483) - 0.5;
        let mut c = tx::mix([0.80, 0.62, 0.28], [0.62, 0.44, 0.17], q + brushed * 0.5);
        let cut = [0.25, 0.16, 0.06];
        let edge = p.min(1.0 - p).min(q.min(1.0 - q));
        if (0.05..0.065).contains(&edge) {
            c = cut;
        }
        if creature(kind, (p - 0.24) / 0.15, (q - 0.5) / 0.26) {
            c = cut;
        }
        let row = ((q - 0.22) / 0.12).floor();
        if p > 0.46 && p < 0.9 && (0.0..5.0).contains(&row) {
            let my = ((q - 0.22) / 0.12).fract();
            let big = row == 0.0;
            let dash = hash((p * 20.0) as i32, row as i32 + kind * 7, 485) > 0.25;
            if my < if big { 0.6 } else { 0.3 } && dash && (p * 20.0).fract() < 0.7 {
                c = cut;
            }
        }
        for (x, y) in [(0.03f32, 0.06f32), (0.97, 0.06), (0.03, 0.94), (0.97, 0.94)] {
            if (p - x).hypot((q - y) * 0.6) < 0.012 {
                c = [0.9, 0.75, 0.4];
            }
        }
        tx::to8(c)
    })
}

/// Where each sign lies on the [`signs`] sheet: (u0, v0, u1, v1).
const CHART: [f32; 4] = [0.004, 0.004, 0.496, 0.996];
const PLATES: [[f32; 4]; 2] = [[0.504, 0.004, 0.996, 0.496], [0.504, 0.504, 0.996, 0.996]];

// --- Shapes --------------------------------------------------------------------

/// A point of a wall: `along` it, `y` up, `out` into the room.
fn on(w: &Wall, along: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * along + Vec3::Y * y + w.inward * out
}

/// A rectangle showing the part `uv` of a texture.
fn decal(mb: &mut MeshBuilder, c: Vec3, right: Vec3, up: Vec3, size: Vec2, uv: [f32; 4]) {
    let (r, u) = (right * size.x / 2.0, up * size.y / 2.0);
    mb.quad(
        [c - r - u, c + r - u, c + r + u, c - r + u],
        [vec2(uv[0], uv[3]), vec2(uv[2], uv[3]), vec2(uv[2], uv[1]), vec2(uv[0], uv[1])],
        WHITE,
    );
}

/// A ring of tube in the plane facing `n`.
fn ring(mb: &mut MeshBuilder, c: Vec3, n: Vec3, radius: f32, r: f32, segs: u32, color: Color) {
    let side = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y.cross(n).normalize_or_zero() };
    let up = n.cross(side);
    for k in 0..segs {
        let a0 = k as f32 / segs as f32 * TAU;
        let a1 = (k + 1) as f32 / segs as f32 * TAU;
        let p = |a: f32| c + (side * a.cos() + up * a.sin()) * radius;
        tube(mb, p(a0), p(a1), r, 6, color);
    }
}

/// A ball (a bubble, a knob), smooth.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(4);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * PI;
            (-a.cos() * r, a.sin() * r)
        })
        .collect();
    mb.lathe(c, &profile, segs, color);
}

/// A round window on the water: a disc showing the part of the texture
/// round `uv`, `span` wide and tall.
fn round_view(mb: &mut MeshBuilder, c: Vec3, n: Vec3, r: f32, segs: u32, uv: Vec2, span: Vec2) {
    let side = Vec3::Y.cross(n).normalize_or_zero();
    let mid = mb.push(c, uv, n, WHITE);
    let rim: Vec<u16> = (0..=segs)
        .map(|k| {
            let a = k as f32 / segs as f32 * TAU;
            let p = c + (side * a.cos() + Vec3::Y * a.sin()) * r;
            mb.push(p, uv + vec2(a.cos() * span.x, -a.sin() * span.y) / 2.0, n, WHITE)
        })
        .collect();
    for k in rim.windows(2) {
        mb.indices.extend_from_slice(&[mid, k[0], k[1]]);
    }
}

/// How a fish looks: the colours of its back and its belly, its stripes
/// if it has them, the colour of its fins, its height for its length.
type Look = (Color, Color, Option<Color>, Color, f32);

/// A fish swimming along `dir` (level), `len` long: a body of rings
/// tapering to the tail, darker along the back than the belly, a tail fin
/// and a fin on the back.
fn fish(mb: &mut MeshBuilder, at: Vec3, dir: Vec3, len: f32, look: Look) {
    let (back, belly, bands, fins, tall) = look;
    let side = Vec3::Y.cross(dir).normalize_or_zero();
    // Along the body from the nose: (place, half height) for a length of 1.
    const RINGS: [(f32, f32); 7] = [
        (0.0, 0.02),
        (0.08, 0.3),
        (0.25, 0.48),
        (0.45, 0.5),
        (0.65, 0.36),
        (0.8, 0.18),
        (0.88, 0.1),
    ];
    const AROUND: usize = 8;
    let first = mb.len() as u16;
    let spot = |t: f32| at + dir * (0.5 - t) * len;
    for (i, (t, h)) in RINGS.iter().enumerate() {
        let half = h * tall * len;
        for k in 0..AROUND {
            let a = k as f32 / AROUND as f32 * TAU;
            let n = side * a.cos() * 0.42 + Vec3::Y * a.sin();
            let up = a.sin() * 0.5 + 0.5;
            let mut c = Color::new(
                belly.r + (back.r - belly.r) * up,
                belly.g + (back.g - belly.g) * up,
                belly.b + (back.b - belly.b) * up,
                1.0,
            );
            if let Some(b) = bands
                && i % 2 == 0
                && i > 0
            {
                c = b;
            }
            let normal = (side * a.cos() + Vec3::Y * a.sin() * 0.42).normalize_or_zero();
            mb.push(spot(*t) + n * half, Vec2::ZERO, normal, c);
        }
    }
    for i in 0..(RINGS.len() - 1) as u16 {
        for k in 0..AROUND as u16 {
            let (a, b) = (first + i * AROUND as u16 + k, first + i * AROUND as u16 + (k + 1) % 8);
            let (c, d) = (a + AROUND as u16, b + AROUND as u16);
            mb.indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
    // The tail: a forked fin; the fin on the back.
    let h = tall * len;
    let root = spot(0.86);
    for s in [-1.0f32, 1.0] {
        mb.quad(
            [
                root + Vec3::Y * s * h * 0.08,
                root - Vec3::Y * s * h * 0.02,
                spot(1.02) + Vec3::Y * s * h * 0.12,
                spot(1.14) + Vec3::Y * s * h * 0.52,
            ],
            [Vec2::ZERO; 4],
            fins,
        );
    }
    mb.quad(
        [
            spot(0.26) + Vec3::Y * h * 0.44,
            spot(0.62) + Vec3::Y * h * 0.34,
            spot(0.7) + Vec3::Y * h * 0.62,
            spot(0.42) + Vec3::Y * h * 0.82,
        ],
        [Vec2::ZERO; 4],
        fins,
    );
    // A fin at each side, swept back.
    for s in [-1.0f32, 1.0] {
        let from = spot(0.3) + side * s * h * 0.2 - Vec3::Y * h * 0.12;
        mb.quad(
            [
                from,
                spot(0.4) + side * s * h * 0.2 - Vec3::Y * h * 0.2,
                spot(0.56) + side * s * h * 0.75 - Vec3::Y * h * 0.36,
                spot(0.46) + side * s * h * 0.7 - Vec3::Y * h * 0.2,
            ],
            [Vec2::ZERO; 4],
            fins,
        );
    }
}

/// A small fish of a shoal: a flat body and a tail.
fn minnow(mb: &mut MeshBuilder, at: Vec3, dir: Vec3, len: f32, color: Color) {
    let (f, u) = (dir * len / 2.0, Vec3::Y * len * 0.17);
    let pale = Color::new(color.r * 0.7, color.g * 0.8, color.b * 0.9, 1.0);
    mb.quad([at + f, at + u, at - f * 0.6, at - u], [Vec2::ZERO; 4], color);
    mb.quad([at - f * 0.5, at - f + u, at - f * 0.85, at - f - u], [Vec2::ZERO; 4], pale);
}

/// A rock on the sand: a lump, no two alike.
fn rock(mb: &mut MeshBuilder, at: Vec3, r: f32, seed: i32, segs: u32, color: Color) {
    let first = mb.len();
    mb.lathe(
        at - Vec3::Y * r * 0.15,
        &[(0.0, r), (r * 0.3, r * 1.08), (r * 0.62, r * 0.86), (r * 0.86, r * 0.5), (r, 0.0)],
        segs,
        color,
    );
    let squash = 0.7 + 0.5 * hash(seed, 1, 491);
    for v in &mut mb.vertices[first..] {
        let d = v.position - at;
        let a = d.z.atan2(d.x);
        let lump = 0.86 + 0.28 * noise(a / TAU * 5.0 + 5.0, d.y * 6.0, 5, 493 + seed as u32);
        v.position = at + vec3(d.x * lump * squash, d.y * (0.8 + 0.3 * lump), d.z * lump);
    }
}

/// A staghorn coral: branches forking upwards, paler at their tips.
fn staghorn(mb: &mut MeshBuilder, base: Vec3, h: f32, seed: i32, branches: i32, color: Color) {
    let tip = Color::new(color.r * 0.5 + 0.5, color.g * 0.5 + 0.5, color.b * 0.5 + 0.45, 1.0);
    for b in 0..branches {
        let a = (b as f32 + hash(seed, b, 495)) / branches as f32 * TAU;
        let lean = 0.2 + 0.3 * hash(seed, b, 497);
        let knee = base + vec3(a.cos() * lean, 0.45 + 0.2 * hash(seed, b, 499), a.sin() * lean) * h;
        tube(mb, base, knee, 0.035 * h, 5, color);
        for t in 0..2 {
            let a2 = a + (t as f32 - 0.5) * 1.6;
            let end = knee + vec3(a2.cos() * 0.2, 0.32 + 0.14 * t as f32, a2.sin() * 0.2) * h;
            tube(mb, knee, end, 0.024 * h, 5, color);
            tube(mb, end, end + (end - knee) * 0.3, 0.017 * h, 5, tip);
        }
    }
}

/// A sea fan: a flat fan of lace on a short stalk, facing `n`.
fn sea_fan(mb: &mut MeshBuilder, base: Vec3, n: Vec3, r: f32, seed: i32, color: Color) {
    let first = mb.len();
    let side = Vec3::Y.cross(n).normalize_or_zero();
    let dark = Color::new(color.r * 0.7, color.g * 0.7, color.b * 0.75, 1.0);
    let c = base + Vec3::Y * r * 0.25;
    tube(mb, base, c, r * 0.03, 5, dark);
    let blades = 10;
    let edge = |k: i32, grow: f32| {
        let a = 0.5 + (k as f32 / blades as f32) * (PI - 1.0);
        let reach = r * (0.7 + 0.3 * hash(seed, k, 501)) * grow;
        c + (side * a.cos() + Vec3::Y * a.sin()) * reach
    };
    for k in 0..blades {
        mb.quad([c, edge(k, 1.0), edge(k + 1, 1.0), c], [Vec2::ZERO; 4], color);
        // The ribs of the lace, standing a little off it.
        tube(mb, c + n * 0.006, edge(k, 1.04) + n * 0.006, r * 0.012, 4, dark);
    }
    tube(mb, c + n * 0.006, edge(blades, 1.04) + n * 0.006, r * 0.012, 4, dark);
    lively::sway(mb, first, |p| 0.04 * ((p.y - base.y) / r).clamp(0.0, 1.0));
}

/// A blade of weed swaying up from the sand.
fn weed(mb: &mut MeshBuilder, base: Vec3, side: Vec3, h: f32, phase: f32, color: Color) {
    let first = mb.len();
    let steps = 6;
    let p = |t: f32| base + Vec3::Y * h * t + side * (0.09 * h * (t * 5.0 + phase).sin() * t);
    for k in 0..steps {
        let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
        let w = |t: f32| side * 0.045 * (1.0 - t * 0.8);
        let c = Color::new(color.r * (0.7 + 0.5 * t0), color.g * (0.7 + 0.5 * t0), color.b, 1.0);
        mb.quad([p(t0) - w(t0), p(t0) + w(t0), p(t1) + w(t1), p(t1) - w(t1)], [Vec2::ZERO; 4], c);
    }
    lively::sway(mb, first, |p| 0.13 * ((p.y - base.y) / h).clamp(0.0, 1.0).powi(2) * h);
}

/// Puts what was added to `mb` since `from` under the water of the tank
/// behind `w`: lit from above, bluer and dimmer the farther it is from
/// the glass and the deeper it lies.
fn submerge(mb: &mut MeshBuilder, from: usize, w: &Wall) {
    let sun = (w.inward * 0.45 + Vec3::Y).normalize();
    for v in &mut mb.vertices[from..] {
        let n = v.normal.truncate();
        let k = (0.55 + 0.5 * n.dot(sun)).max(0.4);
        let depth = ((w.start - v.position).dot(w.inward) / DEPTH).clamp(0.0, 1.0);
        let h = (v.position.y / SURFACE).clamp(0.0, 1.0);
        let water = [0.02 + 0.05 * h, 0.12 + 0.24 * h, 0.27 + 0.27 * h];
        let filter = [0.72, 0.95, 1.05];
        for i in 0..3 {
            let c = v.color[i] as f32 / 255.0 * k * (0.7 + 0.4 * h) * filter[i];
            let c = c + (water[i] - c) * depth.powf(0.8) * 0.82;
            v.color[i] = (c.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

/// What lives in the tanks: what stands still (or sways), what swims, and
/// where bubbles rise from, if the scenery lives.
struct Sea {
    alive: bool,
    life: MeshBuilder,
    swimming: MeshBuilder,
    vents: Vec<Vec3>,
}

/// What lives in the tank behind the wall `w` between `a` and `b`: sand,
/// rocks, corals, sea fans and weed, fish of many colours, a shoal, and
/// (`shark`) a shark cruising at the back.
fn reef(sea: &mut Sea, w: &Wall, (a, b): (f32, f32), seed: i32, quality: Quality, shark: bool) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let Sea { alive, life: mb, swimming, vents } = sea;
    let alive = *alive;
    let from = mb.len();
    let sand = |out: f32| SAND + 0.3 * (-out / DEPTH);
    // The sand, rising to the back of the tank.
    let rows = 4;
    let cols = ((b - a) / 0.8) as u32;
    let first = mb.len();
    mb.grid(
        on(w, a, SAND, 0.0),
        w.along * (b - a),
        -w.inward * DEPTH + Vec3::Y * 0.3,
        cols,
        rows,
        rgb(214, 204, 172),
        1.0,
    );
    for v in &mut mb.vertices[first..] {
        let (x, z) = (v.position.x * 2.3, v.position.z * 2.3);
        v.position.y += 0.07 * (noise(x + 40.0, z + 40.0, 64, 503 + seed as u32) - 0.5);
        v.normal = Vec4::Y;
    }
    let corals = [
        rgb(255, 120, 90),
        rgb(250, 150, 60),
        rgb(240, 90, 150),
        rgb(250, 210, 90),
        rgb(170, 110, 230),
        rgb(255, 170, 170),
    ];
    let stone = rgb(120, 126, 132);
    let segs: u32 = if detailed { 10 } else { 6 };
    let spots = ((b - a)
        / if detailed {
            0.62
        } else if medium {
            0.9
        } else {
            1.15
        }) as i32;
    for k in 0..spots {
        let h1 = |i: i32| hash(seed * 31 + k, i, 505);
        let along = a + (b - a) * (k as f32 + 0.2 + 0.6 * h1(0)) / spots as f32;
        let out = -(0.3 + 1.35 * h1(1) * h1(1));
        let base = on(w, along, sand(out) - 0.02, out);
        let color = corals[(h1(2) * 6.0) as usize % 6];
        match (h1(3) * 6.0) as i32 {
            0 => {
                rock(mb, base, 0.22 + 0.2 * h1(4), k, segs, stone);
                if medium {
                    // Tube sponges on the rock.
                    for t in 0..3 {
                        let at = base + vec3(0.12 * t as f32 - 0.12, 0.2, 0.05 * t as f32);
                        let h = 0.18 + 0.1 * hash(k, t, 507);
                        mb.lathe(at, &[(0.0, 0.035), (h, 0.055), (h, 0.035)], 6, color);
                    }
                }
            }
            1 => {
                staghorn(mb, base, 0.5 + 0.4 * h1(4), seed + k, if detailed { 5 } else { 3 }, color)
            }
            2 => {
                // A brain coral: a dome.
                let r = 0.16 + 0.16 * h1(4);
                mb.lathe(
                    base,
                    &[
                        (0.0, r),
                        (r * 0.38, r * 0.92),
                        (r * 0.7, r * 0.7),
                        (r * 0.92, r * 0.38),
                        (r, 0.0),
                    ],
                    segs,
                    color,
                );
            }
            3 => {
                rock(mb, base, 0.16, k + 50, segs, stone);
                sea_fan(mb, base + Vec3::Y * 0.1, w.inward, 0.3 + 0.22 * h1(4), seed + k, color);
            }
            4 => {
                for t in 0..(if detailed { 4 } else { 2 }) {
                    let at = base + w.along * (0.1 * t as f32 - 0.15) - w.inward * 0.06 * t as f32;
                    let h = 0.9 + 1.1 * hash(seed + k, t, 509);
                    weed(mb, at, w.along, h, h1(5) * 6.0 + t as f32, rgb(70, 150, 70));
                }
            }
            _ => {
                rock(mb, base, 0.3 + 0.25 * h1(4), k + 90, segs, stone);
                if medium {
                    staghorn(mb, base + Vec3::Y * 0.25, 0.3, seed + k + 7, 3, color);
                }
            }
        }
    }
    // The fish: (colour of the back, of the belly, stripes, fins, height).
    let kinds: [Look; 6] = [
        (rgb(250, 120, 30), rgb(255, 170, 70), Some(rgb(245, 245, 240)), rgb(250, 120, 30), 0.5),
        (rgb(250, 215, 50), rgb(255, 240, 150), None, rgb(250, 215, 50), 0.75),
        (rgb(40, 90, 230), rgb(80, 150, 250), None, rgb(250, 215, 50), 0.6),
        (rgb(150, 160, 175), rgb(235, 240, 245), None, rgb(120, 130, 150), 0.42),
        (rgb(230, 70, 110), rgb(255, 170, 120), None, rgb(250, 240, 200), 0.55),
        (rgb(40, 40, 50), rgb(245, 245, 235), Some(rgb(250, 215, 50)), rgb(40, 40, 50), 0.85),
    ];
    let count = ((b - a)
        * if detailed {
            1.3
        } else if medium {
            0.8
        } else {
            0.65
        }) as i32;
    for k in 0..count {
        let h1 = |i: i32| hash(seed * 17 + k, i, 511);
        let along = a + 0.4 + (b - a - 0.8) * (k as f32 + h1(0)) / count as f32;
        let at = on(w, along, 0.9 + 1.7 * h1(1), -(0.25 + 1.1 * h1(2)));
        let heading = if h1(3) > 0.5 { 1.0 } else { -1.0 };
        let dir = (w.along * heading + w.inward * (h1(4) - 0.5) * 0.7).normalize();
        let (long, kind) = (0.2 + 0.2 * h1(6), kinds[(h1(5) * 6.0) as usize % 6]);
        if alive {
            // (Its loop stays inside the tank, clear of the glass.)
            let at = on(w, along, 0.9 + 1.7 * h1(1), -(0.45 + 0.9 * h1(2)));
            let reach = (0.6 + 1.3 * h1(8)).min(along - a - 0.2).min(b - along - 0.2).max(0.4);
            let speed = heading * (0.12 + 0.16 * h1(9));
            let first = swimming.len();
            fish(swimming, at, w.along * heading, long, kind);
            submerge(swimming, first, w);
            let axes = (at, w.along * heading, w.inward * heading);
            living::swims(swimming, first, axes, (reach, speed.abs(), h1(10) * TAU), long);
        } else {
            fish(mb, at, dir, long, kind);
        }
    }
    if medium {
        // A shoal turning together in the middle of the tank.
        let mid = (a + b) / 2.0 + (hash(seed, 3, 513) - 0.5) * (b - a) * 0.4;
        let n = if detailed { 26 } else { 14 };
        for k in 0..n {
            let t = k as f32 / n as f32;
            let swirl = t * 5.0 + seed as f32;
            let at = on(
                w,
                mid + (t - 0.5) * 2.4 + 0.15 * (k as f32 * 2.4).sin(),
                1.9 + 0.35 * swirl.sin() + 0.12 * (k as f32 * 1.3).cos(),
                -(0.8 + 0.35 * (swirl * 0.7).cos() + 0.1 * (k as f32 * 3.1).sin()),
            );
            let dir = (w.along + Vec3::Y * 0.3 * swirl.cos()).normalize();
            if alive {
                // (All on one loop, a little apart: they turn together.)
                let first = swimming.len();
                minnow(swimming, at, w.along, 0.13, rgb(215, 230, 240));
                submerge(swimming, first, w);
                let phase = seed as f32 + 0.12 * hash(k, seed, 521);
                let axes = (at, w.along, w.inward);
                living::swims(swimming, first, axes, (1.1, 0.3, phase), 0.13);
            } else {
                minnow(mb, at, dir, 0.13, rgb(215, 230, 240));
            }
        }
    }
    if detailed {
        // Strings of bubbles rising from the sand.
        for s in 0..2 {
            let along = a + (b - a) * (0.22 + 0.5 * s as f32 + 0.1 * hash(seed, s, 515));
            let out = -(0.5 + 0.5 * hash(seed, s, 517));
            if alive {
                vents.push(on(w, along, sand(out), out));
                continue;
            }
            for k in 0..9 {
                let y = sand(out) + 0.2 + k as f32 * 0.3 + 0.1 * hash(seed + s, k, 519);
                let drift = 0.05 * (k as f32 * 1.9).sin();
                ball(
                    mb,
                    on(w, along + drift, y, out),
                    0.014 + 0.003 * k as f32,
                    6,
                    rgb(225, 245, 250),
                );
            }
        }
    }
    if shark {
        let at = on(w, (a + b) / 2.0 + 1.8, 2.15, -1.55);
        let dir = (-w.along + w.inward * 0.25).normalize();
        let grey = (rgb(90, 105, 125), rgb(225, 232, 238), None, rgb(80, 95, 115), 0.2);
        if alive {
            let first = swimming.len();
            fish(swimming, at, w.along, 1.7, grey);
            submerge(swimming, first, w);
            let reach = (b - a) / 2.0 - 1.9;
            let at = on(w, (a + b) / 2.0, 2.15, -1.3);
            let from = on(w, (a + b) / 2.0 + 1.8, 2.15, -1.55);
            for v in &mut swimming.vertices[first..] {
                v.position += at - from;
            }
            living::swims(swimming, first, (at, w.along, w.inward), (reach, 0.3, 1.0), 1.7);
        } else {
            fish(mb, at, dir, 1.7, grey);
        }
    }
    submerge(mb, from, w);
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 20 } else { 12 };
    let ((water_px, slabs_px), (panels_px, jelly_px)) =
        both(|| both(water, slabs), || both(panels, jellyfish));
    let (surface_px, ripples_px) = both(surface, ripples);
    let water_tex = Some(kit.texture(water_px, true));
    let floor_tex = Some(kit.texture(slabs_px, true));
    let panel_tex = Some(kit.texture(panels_px, true));
    let jelly_tex = Some(kit.texture(jelly_px, true));
    let surface_tex = Some(kit.texture(surface_px, true));
    let ripple_tex = Some(kit.texture(ripples_px, true));
    let signs_tex = Some(kit.texture(signs(), false));
    let walls = walls();
    // The tanks: (wall, from, to along it, how many panes).
    let tanks: [(usize, f32, f32, u32); 3] =
        [(0, 0.7, 2.0 * HX - 0.7, 4), (2, 0.8, 2.0 * HZ - 0.8, 3), (3, 0.8, 2.0 * HZ - 0.8, 3)];
    let columns = [vec3(-HX + 0.72, 0.0, HZ - 0.72), vec3(HX - 0.72, 0.0, HZ - 0.72)];

    // A clean, neutral light over the table; the blue of the tanks from
    // three sides, the sea's light through the vault, the violet of the
    // jellyfish and the lit charts on the fourth wall.
    let mut lights = table_lights(vec3(1.0, 0.97, 0.93), table);
    for &(wi, a, b, panes) in &tanks {
        let w = &walls[wi];
        for k in 0..panes {
            let along = a + (b - a) * (k as f32 + 0.5) / panes as f32;
            lights.push(light(on(w, along, 1.7, -0.5), vec3(0.22, 0.6, 0.95), 0.62, false));
        }
    }
    for x in [-2.8f32, 0.0, 2.8] {
        lights.push(light(vec3(x, HEIGHT + 0.5, 0.0), vec3(0.3, 0.8, 0.9), 0.42, true));
    }
    for c in columns {
        lights.push(light(c + Vec3::Y * 1.6, vec3(0.7, 0.36, 1.0), 0.55, false));
    }
    for x in [-1.35f32, 1.35] {
        lights.push(light(vec3(x, 1.6, HZ - 0.3), vec3(0.3, 0.8, 0.95), 0.3, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.085, 0.13, 0.2), table, 2.7);
    let cell = cell(quality);
    for c in columns {
        lit.occlude_box(c + Vec3::Y * 1.6, vec3(0.9, 3.2, 0.9));
    }

    // The floor of polished black stone.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 2.4,
    );
    lit.floor(kit, floor, floor_tex, 0.34, (1.2, 120.0, 0.6));

    // The ceiling round the vault's opening.
    let mut panel = MeshBuilder::default();
    let dark = rgb(150, 160, 176);
    for (x0, x1, z0, z1) in [
        (-HX, HX, -HZ, -VAULT.y),
        (-HX, HX, VAULT.y, HZ),
        (-HX, -VAULT.x, -VAULT.y, VAULT.y),
        (VAULT.x, HX, -VAULT.y, VAULT.y),
    ] {
        panel.grid(
            vec3(x0, HEIGHT, z0),
            vec3(x1 - x0, 0.0, 0.0),
            vec3(0.0, 0.0, z1 - z0),
            ((x1 - x0) / cell).ceil() as u32,
            ((z1 - z0) / cell).ceil() as u32,
            dark,
            1.0 / 1.6,
        );
    }

    // The walls, with the tanks' windows in three of them.
    let mut steel = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut sea = MeshBuilder::default();
    let mut tops = MeshBuilder::default();
    let mut reefs = Sea {
        alive: kit.alive,
        life: MeshBuilder::default(),
        swimming: MeshBuilder::default(),
        vents: Vec::new(),
    };
    let mut panes = MeshBuilder::default();
    let mut signs = MeshBuilder::default();
    let mut lights_on = MeshBuilder::default();
    let frame = rgb(34, 38, 46);
    let gold = rgb(214, 168, 80);
    let led = rgb(120, 235, 255);
    for (i, w) in walls.iter().enumerate() {
        let tank = tanks.iter().find(|t| t.0 == i);
        let holes: Vec<(f32, f32, f32, f32)> =
            tank.map(|t| vec![(t.1, t.2, SILL, HEAD)]).unwrap_or_default();
        wall_with_holes(&mut panel, w, &holes, 0.0, HEIGHT, cell, WHITE, 1.0 / 1.6);
        // The skirting with a line of light over it, and a cornice.
        wall_box(&mut steel, w, w.length / 2.0, 0.05, 0.02, vec3(w.length, 0.1, 0.04), frame);
        wall_box(&mut glow, w, w.length / 2.0, 0.11, 0.015, vec3(w.length, 0.014, 0.03), led);
        wall_box(
            &mut steel,
            w,
            w.length / 2.0,
            HEIGHT - 0.07,
            0.05,
            vec3(w.length, 0.14, 0.1),
            frame,
        );
        let Some(&(_, a, b, count)) = tank else { continue };
        let (mid, wide, tall) = ((a + b) / 2.0, b - a, HEAD - SILL);
        // The frame: reveals set into the wall, a heavy surround on its
        // face with a brass bead inside it, and the mullions.
        for x in [a - 0.06, b + 0.06] {
            wall_box(
                &mut steel,
                w,
                x,
                (SILL + HEAD) / 2.0,
                -0.04,
                vec3(0.12, tall + 0.24, 0.2),
                frame,
            );
        }
        for y in [SILL - 0.06, HEAD + 0.06] {
            wall_box(&mut steel, w, mid, y, -0.04, vec3(wide + 0.24, 0.12, 0.2), frame);
        }
        if medium {
            for x in [a + 0.01, b - 0.01] {
                wall_box(
                    &mut brass,
                    w,
                    x,
                    (SILL + HEAD) / 2.0,
                    0.045,
                    vec3(0.02, tall, 0.03),
                    gold,
                );
            }
            for y in [SILL + 0.01, HEAD - 0.01] {
                wall_box(&mut brass, w, mid, y, 0.045, vec3(wide, 0.02, 0.03), gold);
            }
        }
        for k in 1..count {
            let x = a + wide * k as f32 / count as f32;
            wall_box(&mut steel, w, x, (SILL + HEAD) / 2.0, -0.03, vec3(0.09, tall, 0.16), frame);
        }
        // The sill is a ledge with a line of light under its lip.
        wall_box(&mut steel, w, mid, SILL - 0.14, 0.07, vec3(wide + 0.3, 0.05, 0.14), frame);
        wall_box(&mut glow, w, mid, SILL - 0.172, 0.12, vec3(wide + 0.2, 0.012, 0.02), led);

        // The water behind: the far view, the surface above, the reef.
        let first = sea.len();
        crate::room::picture(
            &mut sea,
            on(w, mid, (SAND + SURFACE) / 2.0, -DEPTH),
            w.along,
            Vec3::Y,
            wide,
            SURFACE - SAND,
            WHITE,
        );
        let tiles = wide / ((SURFACE - SAND) * 2.0);
        let shift = [0.0, 0.0, 0.3, 0.62][i];
        for v in &mut sea.vertices[first..] {
            v.uv.x = v.uv.x * tiles + shift;
        }
        // The ends of the tank, lost in the blue.
        for (along, to) in [(a, -1.0f32), (b, 1.0)] {
            let c = on(w, along, (SAND + SURFACE) / 2.0, -DEPTH / 2.0);
            let first = sea.len();
            crate::room::picture(
                &mut sea,
                c,
                w.inward * to,
                Vec3::Y,
                DEPTH,
                SURFACE - SAND,
                rgb(150, 170, 190),
            );
            for v in &mut sea.vertices[first..] {
                v.uv.x = 0.02 + v.uv.x * 0.05;
            }
        }
        tops.quad(
            [
                on(w, a, SURFACE, 0.0),
                on(w, b, SURFACE, 0.0),
                on(w, b, SURFACE, -DEPTH),
                on(w, a, SURFACE, -DEPTH),
            ],
            [vec2(0.0, 0.5), vec2(wide / 3.0, 0.5), vec2(wide / 3.0, 0.0), vec2(0.0, 0.0)],
            rgb(200, 215, 225),
        );
        reef(&mut reefs, w, (a, b), i as i32 + 1, quality, i == 0);
        let swimming = std::mem::take(&mut reefs.swimming);
        if kit.alive {
            let loops = living::tank(w.along, w.inward, 0.24);
            kit.live(Kind::Swim, swimming, None, loops, Surface::UNLIT);
        }
        // The glass: a faint sheen over the water.
        panes.quad(
            [
                on(w, a, SILL, -0.07),
                on(w, b, SILL, -0.07),
                on(w, b, HEAD, -0.07),
                on(w, a, HEAD, -0.07),
            ],
            [Vec2::ZERO; 4],
            Color::new(0.55, 0.8, 0.95, 0.07),
        );

        // A brass rail before the glass on slim posts, and plates that
        // tell of what swims behind it.
        let posts = (wide / 1.6).round() as i32;
        let rail = |x: f32, y: f32| on(w, x, y, 0.42);
        tube(&mut brass, rail(a + 0.1, 0.95), rail(b - 0.1, 0.95), 0.022, 10, gold);
        if medium {
            tube(&mut steel, rail(a + 0.1, 0.5), rail(b - 0.1, 0.5), 0.012, 6, frame);
        }
        for k in 0..=posts {
            let x = a + 0.1 + (wide - 0.2) * k as f32 / posts as f32;
            tube(&mut steel, rail(x, 0.0), rail(x, 0.93), 0.016, 8, frame);
            steel.lathe(rail(x, 0.0), &[(0.0, 0.05), (0.012, 0.05), (0.02, 0.02)], 10, frame);
            if medium {
                ball(&mut brass, rail(x, 0.95), 0.032, 10, gold);
            }
            if k % 2 == 1 || (k > 0 && k < posts && posts < 5) {
                // A plate on a stalk, tilted to be read from above.
                let c = on(w, x, 1.02, 0.5);
                let up = (Vec3::Y * 0.6 - w.inward * 0.8).normalize();
                tube(&mut brass, rail(x, 0.95), c - up * 0.02 - Vec3::Y * 0.01, 0.008, 5, gold);
                decal(
                    &mut signs,
                    c,
                    -w.along,
                    up,
                    vec2(0.34, 0.22),
                    PLATES[(k as usize / 2 + i) % 2],
                );
                let back = c - up.cross(w.along).normalize() * 0.004;
                crate::room::picture(&mut brass, back, w.along, up, 0.35, 0.23, rgb(150, 116, 56));
            }
        }
    }

    // The vault: glass under the sea, on steel ribs.
    let mut vault = MeshBuilder::default();
    let arcs: u32 = if detailed { 14 } else { 8 };
    let arch = |t: f32| {
        let a = (t - 0.5) * PI;
        vec3(0.0, HEIGHT + RISE * a.cos(), VAULT.y * a.sin())
    };
    for k in 0..arcs {
        let (t0, t1) = (k as f32 / arcs as f32, (k + 1) as f32 / arcs as f32);
        let (p0, p1) = (arch(t0), arch(t1));
        let x = Vec3::X * VAULT.x;
        vault.quad(
            [p0 - x, p0 + x, p1 + x, p1 - x],
            [vec2(0.0, t0), vec2(2.0, t0), vec2(2.0, t1), vec2(0.0, t1)],
            WHITE,
        );
        // The ends of the vault, deeper blue.
        for s in [-1.0f32, 1.0] {
            let base = vec3(s * VAULT.x, HEIGHT, 0.0);
            let deep = rgb(120, 150, 180);
            let i = [
                vault.push(base, vec2(0.5, 0.02), -Vec3::X * s, deep),
                vault.push(p0 + x * s, vec2(0.5 + p0.z * 0.2, 0.1), -Vec3::X * s, deep),
                vault.push(p1 + x * s, vec2(0.5 + p1.z * 0.2, 0.1), -Vec3::X * s, deep),
            ];
            vault.indices.extend_from_slice(&i);
        }
    }
    let ribs: i32 = if medium { 8 } else { 4 };
    for r in 0..=ribs {
        let x = -VAULT.x + 2.0 * VAULT.x * r as f32 / ribs as f32;
        for k in 0..arcs {
            let (t0, t1) = (k as f32 / arcs as f32, (k + 1) as f32 / arcs as f32);
            let inset = |t: f32| arch(t) * vec3(1.0, 1.0, 0.985) - Vec3::Y * 0.02 + Vec3::X * x;
            tube(&mut steel, inset(t0), inset(t1), 0.035, 6, frame);
        }
    }
    tube(
        &mut steel,
        vec3(-VAULT.x, HEIGHT + RISE - 0.03, 0.0),
        vec3(VAULT.x, HEIGHT + RISE - 0.03, 0.0),
        0.04,
        8,
        frame,
    );
    // The curb round the opening, a line of light inside it.
    for s in [-1.0f32, 1.0] {
        steel.cuboid(
            vec3(0.0, HEIGHT - 0.04, s * (VAULT.y + 0.05)),
            vec3(2.0 * VAULT.x + 0.2, 0.12, 0.14),
            0.0,
            frame,
            1.0,
        );
        steel.cuboid(
            vec3(s * (VAULT.x + 0.05), HEIGHT - 0.04, 0.0),
            vec3(0.14, 0.12, 2.0 * VAULT.y),
            0.0,
            frame,
            1.0,
        );
        glow.cuboid(
            vec3(0.0, HEIGHT + 0.03, s * (VAULT.y - 0.015)),
            vec3(2.0 * VAULT.x, 0.02, 0.02),
            0.0,
            led,
            1.0,
        );
    }

    // The fourth wall: portholes on the water, lit charts between them,
    // benches below, a diver's helmet on a plinth in the middle.
    let w = &walls[1];
    let mut ports = MeshBuilder::default();
    let mut leather = MeshBuilder::default();
    let views = [vec2(0.24, 0.3), vec2(0.47, 0.2), vec2(0.72, 0.42)];
    for (k, x) in [-2.75f32, 0.0, 2.75].iter().enumerate() {
        let c = on(w, HX - x, 1.78, 0.012);
        let r = if k == 1 { 0.62 } else { 0.55 };
        round_view(&mut ports, c, w.inward, r, segs * 2, views[k], vec2(0.2, 0.4) * (r / 0.55));
        ring(&mut brass, c + w.inward * 0.02, w.inward, r + 0.03, 0.05, 32, gold);
        ring(&mut steel, c + w.inward * 0.01, w.inward, r + 0.1, 0.03, 24, frame);
        if medium {
            for b in 0..12 {
                let a = b as f32 / 12.0 * TAU;
                let at = c + (w.along * a.cos() + Vec3::Y * a.sin()) * (r + 0.03) + w.inward * 0.07;
                ball(&mut brass, at, 0.018, 6, gold);
            }
        }
        if k != 1 {
            // A bench: a leather seat on a dark base, light under it.
            let m = HX - x;
            wall_box(&mut steel, w, m, 0.2, 0.32, vec3(1.5, 0.28, 0.4), frame);
            wall_box(&mut glow, w, m, 0.05, 0.32, vec3(1.4, 0.012, 0.36), led);
            for s in [-1.0f32, 1.0] {
                wall_box(&mut brass, w, m + s * 0.7, 0.03, 0.32, vec3(0.05, 0.06, 0.42), gold);
            }
            crate::halls::cushion(
                &mut leather,
                on(w, m, 0.4, 0.32),
                vec3(1.6, 0.12, 0.5),
                0.0,
                rgb(30, 52, 74),
            );
        }
    }
    for x in [-1.38f32, 1.38] {
        let c = on(w, HX - x, 1.65, 0.05);
        wall_box(&mut steel, w, HX - x, 1.65, 0.02, vec3(0.62, 1.32, 0.05), frame);
        decal(&mut lights_on, c, -w.along, Vec3::Y, vec2(0.54, 1.24), CHART);
    }
    {
        // The helmet: a copper globe with three round windows, a collar
        // of brass, on a dark plinth with its plate.
        let at = on(w, HX, 0.0, 0.42);
        steel.cuboid(at + Vec3::Y * 0.42, vec3(0.5, 0.84, 0.5), 0.0, frame, 1.0);
        steel.cuboid(at + Vec3::Y * 0.86, vec3(0.58, 0.05, 0.58), 0.0, frame, 1.0);
        decal(
            &mut signs,
            at + Vec3::Y * 0.55 + w.inward * 0.252,
            -w.along,
            Vec3::Y,
            vec2(0.34, 0.22),
            PLATES[1],
        );
        let copper = rgb(204, 124, 76);
        let head = at + Vec3::Y * 1.2;
        brass.lathe(
            at + Vec3::Y * 0.885,
            &[(0.0, 0.25), (0.03, 0.25), (0.08, 0.2), (0.13, 0.16), (0.16, 0.165), (0.18, 0.15)],
            segs,
            gold,
        );
        ball(&mut brass, head, 0.2, segs, copper);
        for (dir, r) in [(w.inward, 0.085), (w.along, 0.06), (-w.along, 0.06), (Vec3::Y, 0.05)] {
            let c = head + dir * 0.19;
            ring(&mut brass, c + dir * 0.012, dir, r, 0.016, 14, gold);
            if dir.y < 0.5 {
                disc_facing(&mut steel, c + dir * 0.014, dir, r, 14, rgb(20, 40, 60));
                if medium {
                    // The guard over each window.
                    for s in [-0.4f32, 0.4] {
                        let side = Vec3::Y.cross(dir) * r * s;
                        tube(
                            &mut brass,
                            c + side - Vec3::Y * r * 0.9 + dir * 0.02,
                            c + side + Vec3::Y * r * 0.9 + dir * 0.02,
                            0.005,
                            4,
                            gold,
                        );
                    }
                }
            }
        }
    }

    // The columns of jellyfish in the corners.
    let mut jelly = MeshBuilder::default();
    for c in columns {
        let first = jelly.len();
        jelly.lathe(c, &[(0.55, 0.42), (2.66, 0.42)], segs * 2, WHITE);
        for v in &mut jelly.vertices[first..] {
            v.uv = vec2(v.uv.x * 2.0, 1.0 - (v.position.y - 0.55) / 2.11);
        }
        steel.lathe(
            c,
            &[
                (0.0, 0.52),
                (0.05, 0.52),
                (0.07, 0.48),
                (0.48, 0.48),
                (0.5, 0.5),
                (0.56, 0.5),
                (0.56, 0.42),
            ],
            segs * 2,
            frame,
        );
        steel.lathe(
            c,
            &[(2.65, 0.42), (2.65, 0.5), (2.72, 0.5), (2.76, 0.47), (HEIGHT, 0.47)],
            segs * 2,
            frame,
        );
        brass.frustum_at(c + Vec3::Y * 0.5, 0.0, 0.503, 0.045, 0.503, segs * 2, gold);
        brass.frustum_at(c + Vec3::Y * 2.66, 0.0, 0.503, 0.045, 0.503, segs * 2, gold);
        kit.glow(c + Vec3::Y * 1.6, 1.0, Color::new(0.62, 0.4, 1.0, 0.22), false);
    }

    // Ripples of light from the water: on the floor, strongest before
    // the tanks and under the vault, and on the wall of the portholes.
    let mut light_net = MeshBuilder::default();
    let step = if detailed { 0.5 } else { 1.0 };
    let (nx, nz) = ((2.0 * HX / step) as u32, (2.0 * HZ / step) as u32);
    light_net.grid(
        vec3(-HX, 0.005, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 2.6,
    );
    for v in &mut light_net.vertices {
        let p = v.position;
        let near = (HX - p.x.abs()).min(p.z + HZ);
        let tanks = 1.0 - crate::halls::smooth(0.2, 2.8, near);
        let vault = 1.0 - crate::halls::smooth(0.8, 2.6, p.z.abs());
        let mut k = 0.05 + 0.2 * tanks.max(vault * 0.5);
        // Fainter under the table, in its shadow.
        if p.x.abs() < table.x + 0.3 && p.z.abs() < table.y + 0.3 {
            k *= 0.25;
        }
        v.color = [255, 255, 255, (k * 255.0) as u8];
    }
    if medium {
        let w = &walls[1];
        let first = light_net.len();
        light_net.grid(
            on(w, 0.0, 0.0, 0.004),
            w.along * w.length,
            Vec3::Y * HEIGHT,
            11,
            4,
            WHITE,
            1.0 / 1.9,
        );
        for v in &mut light_net.vertices[first..] {
            let k = 0.08 * (1.0 - (v.position.y / HEIGHT - 0.5).abs() * 1.4).max(0.0);
            v.color = [255, 255, 255, (k * 255.0) as u8];
        }
    }

    lit.add(kit, panel, panel_tex);
    lit.shiny(kit, steel, None, (0.5, 50.0, 0.25));
    lit.shiny(kit, brass, None, BRASS);
    lit.shiny(kit, leather, None, LEATHER);
    lit.shiny(kit, signs, signs_tex, BRASS);
    let deep = View { waver: 0.5, drift: 0.02, ..View::STILL };
    add_view(kit, sea, water_tex, deep);
    add_view(kit, ports, water_tex, deep);
    let mut both_tops = vault;
    let base = both_tops.len() as u16;
    both_tops.vertices.extend(tops.vertices);
    both_tops.indices.extend(tops.indices.iter().map(|i| i + base));
    let waves = View { waver: 1.0, scroll: vec2(0.012, 0.02), ..View::STILL };
    add_view(kit, both_tops, surface_tex, waves);
    add_glow(kit, reefs.life, None);
    // (They rise, slowly, for ever.)
    add_view(
        kit,
        jelly,
        jelly_tex,
        View { waver: 0.35, scroll: vec2(0.004, 0.012), ..View::STILL },
    );
    let bubbles = Motes {
        motion: 1.0,
        shape: 1.0,
        glow: 0.7,
        velocity: vec3(0.0, 0.42, 0.0),
        life: 6.6,
        swirl: 0.06,
        rate: 2.4,
        growth: 0.6,
        ..Motes::DRIFT
    };
    let pale = Color::new(0.85, 0.96, 1.0, 0.9);
    kit.float(living::motes_from(bubbles, &reefs.vents, 16, (0.008, 0.022), &[pale]));
    add_glow(kit, lights_on, signs_tex);
    add_glow(kit, glow, None);
    kit.add(light_net, ripple_tex, Surface::UNLIT, Layer::Blended);
    kit.add(panes, None, Surface::baked(1.0, 200.0, 0.6), Layer::Blended);
    for x in [-1.38f32, 1.38] {
        kit.glow(vec3(x, 1.65, HZ - 0.1), 0.7, Color::new(0.3, 0.85, 1.0, 0.16), false);
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three bells of frosted glass, like jellyfish,
/// on a brass rail hung from the vault, bubbles of glass rising up their
/// stems.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs: u32 = if quality != Quality::Low { 32 } else { 18 };
    let grow = reach - 0.45;
    let mut bells = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let gold = rgb(214, 168, 80);
    let rail = LAMP_Y + 0.52;
    for (k, x) in lamp_xs(reach).into_iter().enumerate() {
        let at = vec3(x, LAMP_Y, 0.0);
        // The bell: a deep dome with a lip, white light inside it.
        let first = bells.len();
        bells.lathe(
            at,
            &[
                (0.0, 0.17),
                (0.006, 0.176),
                (0.02, 0.172),
                (0.06, 0.16),
                (0.105, 0.132),
                (0.14, 0.092),
                (0.16, 0.05),
                (0.168, 0.02),
            ],
            segs,
            rgb(156, 212, 226),
        );
        // Brightest at the lip, deeper in colour towards the crown.
        for v in &mut bells.vertices[first..] {
            let k = 1.0 - 0.36 * ((v.position.y - LAMP_Y) / 0.168).clamp(0.0, 1.0);
            v.color = [(190.0 * k) as u8, (232.0 * k) as u8, (240.0 * k.sqrt()) as u8, 255];
        }
        glow.frustum_at(at, 0.002, 0.168, 0.1, 0.12, segs, rgb(244, 252, 255));
        glow.disc(at + Vec3::Y * 0.1, 0.12, segs, rgb(244, 252, 255));
        glow.disc(at + Vec3::Y * 0.05, 0.04, 16, WHITE);
        brass.lathe(
            at + Vec3::Y * 0.165,
            &[(0.0, 0.04), (0.012, 0.042), (0.03, 0.02), (0.05, 0.012)],
            segs / 2,
            gold,
        );
        tube(&mut brass, at + Vec3::Y * 0.2, vec3(x, rail, 0.0), 0.007, 6, gold);
        // Bubbles up the stem, smaller as they rise.
        if quality >= Quality::Medium {
            for (b, r) in [0.034f32, 0.024, 0.016].iter().enumerate() {
                let y = 0.27 + 0.085 * b as f32 + 0.02 * ((k + b) % 2) as f32;
                let side = if (k + b) % 2 == 0 { 1.0 } else { -1.0 };
                ball(&mut glass, at + vec3(side * (r + 0.004), y, 0.0), *r, 12, rgb(150, 205, 222));
            }
        }
    }
    // The rail, its ends turned up, and two rods into the vault.
    let half = 0.62 + grow;
    tube(&mut brass, vec3(-half, rail, 0.0), vec3(half, rail, 0.0), 0.012, 8, gold);
    for s in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(s * half, rail, 0.0), 0.024, 10, gold);
        let x = s * (0.3 + grow * 0.5);
        tube(&mut brass, vec3(x, rail, 0.0), vec3(x, HEIGHT + RISE - 0.06, 0.0), 0.005, 5, gold);
    }
    kit.add(bells, None, Surface::baked(0.9, 80.0, 0.4), Layer::Lamp);
    kit.add(brass, None, Surface::lit(1.2, 70.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glass, None, Surface::baked(1.6, 120.0, 0.7), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    gradient(wall, rgb(20, 28, 44), rgb(12, 16, 28), 4);
    // The tank's window: water deepening, shafts of light.
    let win = Rect::new(wall.x + wall.w * 0.05, wall.y + wall.h * 0.14, wall.w * 0.9, wall.h * 0.7);
    gradient(win, rgb(40, 150, 190), rgb(6, 30, 70), 10);
    for k in 0..5 {
        let x = win.x + win.w * (0.12 + 0.19 * k as f32);
        let lean = win.w * 0.06;
        quad(
            vec2(x, win.y),
            vec2(x + win.w * 0.05, win.y),
            vec2(x + win.w * 0.03 - lean, win.y + win.h * 0.8),
            vec2(x - lean, win.y + win.h * 0.8),
            rgba(150, 230, 240, 0.13),
        );
    }
    // The reef: rocks, corals, weed.
    let base = win.y + win.h;
    for (k, (x, r, c)) in [
        (0.14f32, 0.13f32, rgb(14, 50, 84)),
        (0.3, 0.1, rgb(150, 60, 110)),
        (0.44, 0.13, rgb(18, 60, 92)),
        (0.64, 0.09, rgb(190, 100, 60)),
        (0.86, 0.13, rgb(14, 50, 84)),
    ]
    .iter()
    .enumerate()
    {
        let h = win.h * r * (1.7 + 0.5 * (k % 2) as f32);
        crate::paint::draw_ellipse(win.x + win.w * x, base, win.w * r, h, *c);
    }
    for k in 0..4 {
        let x = win.x + win.w * (0.2 + 0.2 * k as f32);
        draw_line(
            x,
            base,
            x + 2.0,
            base - win.h * (0.3 + 0.08 * (k % 2) as f32),
            1.5,
            rgb(30, 110, 90),
        );
    }
    // Fish: a few bright ones and a shoal.
    let swim = |c: Vec2, s: f32, color: Color| {
        crate::paint::draw_ellipse(c.x, c.y, s, s * 0.5, color);
        quad(
            c + vec2(s * 0.8, 0.0),
            c + vec2(s * 1.6, -s * 0.5),
            c + vec2(s * 1.4, 0.0),
            c + vec2(s * 1.6, s * 0.5),
            color,
        );
    };
    swim(vec2(win.x + win.w * 0.26, win.y + win.h * 0.36), 4.0, rgb(255, 150, 50));
    swim(vec2(win.x + win.w * 0.7, win.y + win.h * 0.52), 3.4, rgb(250, 220, 70));
    swim(vec2(win.x + win.w * 0.55, win.y + win.h * 0.24), 6.0, rgb(30, 80, 120));
    for k in 0..7 {
        let c = vec2(
            win.x + win.w * (0.74 + 0.03 * k as f32),
            win.y + win.h * (0.22 + 0.03 * ((k * 2) % 3) as f32),
        );
        swim(c, 1.5, rgb(190, 225, 240));
    }
    // The wall under the window again (the reef is cut off by the sill),
    // the frame, its mullions and the brass rail before it.
    draw_rectangle(wall.x, base, wall.w, wall.y + wall.h - base, rgb(13, 18, 30));
    let frame = rgb(8, 10, 16);
    draw_rectangle_lines(win.x - 1.5, win.y - 1.5, win.w + 3.0, win.h + 3.0, 3.0, frame);
    for k in 1..3 {
        let x = win.x + win.w * k as f32 / 3.0;
        draw_rectangle(x - 1.2, win.y, 2.4, win.h, frame);
    }
    let rail = wall.y + wall.h * 0.93;
    draw_line(wall.x, rail, wall.x + wall.w, rail, 1.4, rgb(214, 168, 80));
    draw_line(
        wall.x,
        wall.y + wall.h - 1.0,
        wall.x + wall.w,
        wall.y + wall.h - 1.0,
        1.2,
        rgb(120, 235, 255),
    );
    // The polished floor with its ripples of light.
    gradient(floor, rgb(16, 40, 62), rgb(8, 14, 24), 5);
    for k in 0..6 {
        let y = floor.y + floor.h * (0.12 + 0.15 * k as f32);
        let x = floor.x + floor.w * (0.08 + 0.13 * ((k * 3) % 5) as f32);
        draw_line(x, y, x + floor.w * 0.2, y + 1.5, 1.0, rgba(140, 230, 250, 0.3));
        draw_line(x + floor.w * 0.3, y + 2.0, x + floor.w * 0.42, y, 1.0, rgba(140, 230, 250, 0.2));
    }
    // The bells of glass over the table.
    shades(vec2(table_c.x, wall.y + wall.h * 0.38), table_w, rgb(176, 222, 232), wall.y);
}
