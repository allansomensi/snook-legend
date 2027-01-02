//! Jungle temple: a ruined temple in the jungle: mossy stone, great carved
//! faces, roots and vines, a waterfall, shafts of sun.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! A hall of great weathered blocks, half fallen in. A colossal stone face
//! fills the middle of the back wall between two niches with their idols
//! and braziers. The left wall has a doorway under a corbelled arch, held
//! in the roots of a tree; the right wall and the roof over it have come
//! down, and the jungle shows beyond: trunks, lianas, mist and a far
//! stepped pyramid. A thin waterfall drops through a second hole in the
//! roof into a basin against the front wall, by an explorer's camp.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, Wall, add_glow, band, cell, lamp_xs, light, rgb, table_lights, walls,
};
use crate::living::{self, Kind, Motes, View, Water};
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect; these are worn flagstones).
pub const MIRROR_FADE: f32 = 0.0;

/// How many metres one tile of the block texture covers.
const BLOCK_TILE: f32 = 2.56;
/// The hole in the roof over the fallen wall, and the one the waterfall
/// drops through: (x0, x1, z0, z1).
const GAP: (f32, f32, f32, f32) = (3.3, HX, -2.3, 2.3);
const WELL: (f32, f32, f32, f32) = (-3.7, -1.5, 2.5, HZ);
/// Where the waterfall drops, along the front wall.
const FALL_X: f32 = -2.6;

const STONE: Color = Color::new(0.92, 0.9, 0.84, 1.0);
const STONE_DARK: Color = Color::new(0.6, 0.6, 0.55, 1.0);
const MOSS: Color = Color::new(0.36, 0.52, 0.2, 1.0);
const BARK: Color = Color::new(0.36, 0.27, 0.19, 1.0);
const LEAF: Color = Color::new(0.2, 0.5, 0.16, 1.0);
const GOLD: Color = Color::new(0.9, 0.68, 0.24, 1.0);
const CLAY: Color = Color::new(0.72, 0.4, 0.24, 1.0);
const CANVAS: Color = Color::new(0.78, 0.72, 0.56, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.08, 0.11, 0.06)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.9, 0.62, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// The walls: courses of great weathered blocks, moss creeping out of the
/// joints and down from the ledges, lichen, streaks of damp.
fn blocks() -> Pixels {
    image(512, |u, v| {
        let cy = v * 4.0;
        let (row, fy) = (cy.floor() as i32, cy.fract());
        let n = [2, 3, 2, 3][row.rem_euclid(4) as usize];
        let cx = (u + hash(row, 1, 7)).fract() * n as f32;
        let (col, fx) = (cx.floor() as i32, cx.fract());
        let shade = 0.78 + 0.3 * hash(col, row, 9);
        // The distance to the nearest joint, in metres, with a worn edge.
        let wear = 0.012 * (fbm(u * 40.0, v * 40.0, 40, 13, 3) - 0.5);
        let dx = fx.min(1.0 - fx) * BLOCK_TILE / n as f32;
        let dy = fy.min(1.0 - fy) * BLOCK_TILE / 4.0;
        let d = dx.min(dy) + wear;
        let grain = fbm(u * 28.0, v * 28.0, 28, 17, 4);
        let pit = noise(u * 150.0, v * 150.0, 150, 19);
        let mut c = mix([0.36, 0.35, 0.31], [0.66, 0.63, 0.55], grain);
        c = [c[0] * shade, c[1] * shade, c[2] * shade];
        if pit > 0.78 {
            c = mix(c, [0.2, 0.2, 0.18], (pit - 0.78) * 3.0);
        }
        // Streaks of damp running down.
        let streak = fbm(u * 36.0, v * 3.0, 36, 23, 3);
        c = mix(c, [0.2, 0.23, 0.2], 0.4 * smooth(0.55, 0.8, streak));
        c = mix([0.07, 0.07, 0.06], c, smooth(0.0, 0.016, d));
        // Moss: out of the joints, on the ledge under each course, in patches.
        let m = fbm(u * 9.0, v * 9.0, 9, 29, 4);
        let fine = fbm(u * 90.0, v * 90.0, 90, 31, 2);
        let ledge = (1.0 - smooth(0.0, 0.2, 1.0 - fy)) * smooth(0.3, 0.6, m + 0.2 * fine);
        let joint = (1.0 - smooth(0.0, 0.07, d)) * smooth(0.3, 0.55, m);
        let patch = smooth(0.62, 0.74, m + 0.1 * fine);
        let moss = mix([0.12, 0.24, 0.07], [0.34, 0.5, 0.16], fine);
        c = mix(c, moss, (ledge * 0.85 + joint + patch * 0.8).min(1.0));
        // Lichen: pale rings here and there.
        let l = noise(u * 22.0, v * 22.0, 22, 37);
        if l > 0.8 && m < 0.5 {
            c = mix(c, [0.72, 0.74, 0.58], (l - 0.8) * 3.5 * fine);
        }
        to8(c)
    })
}

/// Stone with no joints, for what is carved: pitted, mossy in patches.
fn carved() -> Pixels {
    image(256, |u, v| {
        let grain = fbm(u * 14.0, v * 14.0, 14, 41, 4);
        let pit = noise(u * 80.0, v * 80.0, 80, 43);
        let mut c = mix([0.42, 0.41, 0.36], [0.7, 0.67, 0.58], grain);
        if pit > 0.74 {
            c = mix(c, [0.24, 0.24, 0.21], (pit - 0.74) * 3.0);
        }
        let m = fbm(u * 5.0, v * 5.0, 5, 47, 4);
        let fine = fbm(u * 60.0, v * 60.0, 60, 49, 2);
        let moss = mix([0.14, 0.26, 0.08], [0.36, 0.5, 0.18], fine);
        c = mix(c, moss, 0.85 * smooth(0.56, 0.7, m + 0.12 * fine));
        to8(c)
    })
}

/// The floor: worn flagstones of every shape, grass and moss in the wide
/// joints, fallen leaves.
fn flags() -> Pixels {
    image(512, |u, v| {
        let n = 5;
        let (cx, cy) = (u * n as f32, v * n as f32);
        let (ix, iy) = (cx.floor() as i32, cy.floor() as i32);
        // The two nearest stones' middles.
        let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, (0, 0));
        for oy in -1..=1 {
            for ox in -1..=1 {
                let (gx, gy) = (ix + ox, iy + oy);
                let (wx, wy) = (gx.rem_euclid(n), gy.rem_euclid(n));
                let px = gx as f32 + 0.2 + 0.6 * hash(wx, wy, 51);
                let py = gy as f32 + 0.2 + 0.6 * hash(wx, wy, 53);
                // Square-ish stones: a distance between a circle's and a box's.
                let (ax, ay) = ((cx - px).abs(), (cy - py).abs());
                let d = 0.6 * ax.max(ay) + 0.4 * ax.hypot(ay);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    id = (wx, wy);
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
        let rough = fbm(u * 50.0, v * 50.0, 50, 55, 3);
        let edge = d2 - d1 + 0.05 * (rough - 0.5);
        let shade = 0.78 + 0.3 * hash(id.0, id.1, 57);
        let grain = fbm(u * 24.0, v * 24.0, 24, 59, 4);
        let mut c = mix([0.34, 0.33, 0.29], [0.62, 0.59, 0.5], grain);
        c = [c[0] * shade, c[1] * shade, c[2] * shade];
        // Worn smooth and pale where feet have passed, in the middle.
        c = mix(c, [0.66, 0.63, 0.55], 0.25 * smooth(0.1, 0.5, edge));
        let pit = noise(u * 140.0, v * 140.0, 140, 61);
        if pit > 0.8 {
            c = mix(c, [0.2, 0.2, 0.18], (pit - 0.8) * 3.0);
        }
        // The joints: earth, with grass and moss.
        let fine = fbm(u * 110.0, v * 110.0, 110, 63, 2);
        let m = fbm(u * 7.0, v * 7.0, 7, 65, 3);
        let grass = mix([0.1, 0.22, 0.06], [0.36, 0.52, 0.16], fine);
        let earth = mix([0.1, 0.08, 0.05], grass, smooth(0.3, 0.55, m + 0.3 * fine));
        c = mix(earth, c, smooth(0.035, 0.085, edge));
        c = mix(c, grass, 0.7 * (1.0 - smooth(0.06, 0.2, edge)) * smooth(0.5, 0.7, m));
        // Fallen leaves.
        for k in 0..26 {
            let (lx, ly) = (hash(k, 1, 67), hash(k, 2, 67));
            let (mut ex, mut ey) = (u - lx, v - ly);
            ex -= ex.round();
            ey -= ey.round();
            let (s, co) = (hash(k, 3, 67) * TAU).sin_cos();
            let (a, b) = ((ex * co + ey * s) / 0.022, (ey * co - ex * s) / 0.009);
            let r = a.hypot(b);
            if r < 1.0 {
                let tone = [[0.62, 0.4, 0.1], [0.5, 0.22, 0.08], [0.6, 0.52, 0.14]][k as usize % 3];
                c = if b.abs() < 0.12 { mix(tone, [0.2, 0.1, 0.04], 0.5) } else { tone };
            }
        }
        to8(c)
    })
}

/// Whether an invented glyph is cut at (`x`, `y`) of its square (0..1):
/// a few simple signs put together, chosen by `seed`.
fn glyph(x: f32, y: f32, seed: u32) -> bool {
    let (sx, sy) = (x - 0.5, y - 0.5);
    // A rounded frame.
    let frame = sx.abs().max(sy.abs());
    let corner = (sx.abs() - 0.3).max(0.0).hypot((sy.abs() - 0.3).max(0.0));
    if frame > 0.46 || corner > 0.13 {
        return false;
    }
    if frame > 0.4 || corner > 0.085 {
        return true;
    }
    let pick = |k: i32| (hash(seed as i32, k, 71) * 6.0) as u32;
    let sign = |kind: u32, px: f32, py: f32| -> bool {
        match kind {
            // A spiral.
            0 => {
                let (r, a) = (px.hypot(py), py.atan2(px));
                r < 0.95 && ((r * 2.6 - a / TAU).fract() - 0.5).abs() < 0.22
            }
            // Bars over dots.
            1 => {
                let bar = py > 0.0 && ((py * 3.0).fract() - 0.5).abs() < 0.3 && px.abs() < 0.85;
                let dot = py < -0.2 && ((px + 1.0) * 1.5).fract().hypot(py + 0.55) < 0.3;
                bar || ((((px + 1.0) * 1.5).fract() - 0.5).hypot(py + 0.55) < 0.25 && dot)
            }
            // An eye.
            2 => {
                let lid = (px / 0.9).hypot(py / 0.5);
                (0.72..1.0).contains(&lid) || px.hypot(py) < 0.22
            }
            // A stepped fret.
            3 => {
                let step = (px * 2.5).floor() / 2.5;
                (py - step * 0.8).abs() < 0.16
                    || (((px * 2.5).fract() - 0.5).abs() > 0.34
                        && (py - step * 0.8 - 0.16).abs() < 0.2)
            }
            // Rings.
            4 => {
                let r = px.hypot(py);
                (0.7..0.92).contains(&r) || (0.3..0.5).contains(&r)
            }
            // A comb: a bar with teeth.
            _ => {
                (py < -0.4 && px.abs() < 0.9 && py > -0.75)
                    || (py > -0.4 && py < 0.8 && ((px * 2.5).fract().abs() - 0.5).abs() < 0.22)
            }
        }
    };
    // One great sign over two small ones.
    sign(pick(0), sx / 0.34, (sy + 0.12) / 0.2)
        || sign(pick(1), (sx + 0.17) / 0.13, (sy - 0.23) / 0.11)
        || sign(pick(2), (sx - 0.17) / 0.13, (sy - 0.23) / 0.11)
}

/// Stone with `cut` carved into it: dark in the cut, a lit edge under it.
fn incise(stone: [f32; 3], cut: bool, above: bool) -> [f32; 3] {
    if cut {
        mix(stone, [0.08, 0.08, 0.07], 0.62)
    } else if above {
        mix(stone, [0.95, 0.92, 0.8], 0.4)
    } else {
        stone
    }
}

/// A panel of glyphs: two columns of four, repeating.
fn glyphs() -> Pixels {
    image_wh(256, 512, |u, v| {
        let grain = fbm(u * 12.0, v * 24.0, 12, 73, 4);
        let m = fbm(u * 4.0, v * 8.0, 4, 75, 3);
        let mut stone = mix([0.4, 0.39, 0.34], [0.68, 0.65, 0.56], grain);
        stone = mix(stone, [0.24, 0.36, 0.12], 0.7 * smooth(0.6, 0.75, m));
        let at = |u: f32, v: f32| {
            let (cx, cy) = (u.rem_euclid(1.0) * 2.0, v.rem_euclid(1.0) * 4.0);
            glyph(cx.fract(), cy.fract(), (cx.floor() + 2.0 * cy.floor()) as u32 + 3)
        };
        to8(incise(stone, at(u, v), at(u, v - 0.006)))
    })
}

/// The calendar disc in the floor: rings of glyphs round a sun.
fn calendar() -> Pixels {
    image(512, |u, v| {
        let grain = fbm(u * 20.0, v * 20.0, 20, 77, 4);
        let m = fbm(u * 6.0, v * 6.0, 6, 79, 3);
        let mut stone = mix([0.4, 0.38, 0.32], [0.7, 0.66, 0.54], grain);
        stone = mix(stone, [0.22, 0.34, 0.11], 0.75 * smooth(0.6, 0.74, m));
        let at = |u: f32, v: f32| {
            let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let (r, turn) = (x.hypot(y), (y.atan2(x) / TAU).rem_euclid(1.0));
            let ring = |r0: f32, r1: f32, n: f32, seed: u32| {
                let k = (turn * n).floor();
                glyph((turn * n).fract(), (r - r0) / (r1 - r0), k as u32 * 7 + seed)
            };
            if r > 0.98 {
                false
            } else if r > 0.94 || (0.6..0.62).contains(&r) || (0.3..0.32).contains(&r) {
                true
            } else if r > 0.86 {
                // Teeth round the rim.
                ((turn * 52.0).fract() - 0.5).abs() < 0.25
            } else if r > 0.62 {
                ring(0.62, 0.86, 18.0, 11)
            } else if r > 0.32 {
                ring(0.32, 0.6, 8.0, 5)
            } else {
                // The sun: a spiral in a ring of rays.
                let ray = r > 0.2 && ((turn * 12.0).fract() - 0.5).abs() < 0.28 * (0.32 - r) / 0.12;
                let a = turn * TAU;
                ray || (r < 0.17 && ((r * 14.0 - a / TAU).fract() - 0.5).abs() < 0.22)
            }
        };
        to8(incise(stone, at(u, v), at(u, v - 0.004)))
    })
}

/// The jungle beyond the fallen wall: under the canopy, between trunks and
/// lianas, tree tops in the mist and a stepped pyramid above them.
fn jungle() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let sun = (u - 0.66).hypot((v - 0.3) * 0.5);
        let mut c = mix([0.52, 0.74, 0.92], [0.98, 0.96, 0.8], smooth(0.0, 0.58, v));
        c = mix(c, [1.0, 0.99, 0.88], 0.85 * (-sun * sun / 0.02).exp());
        // Far hills in the haze.
        let hills = 0.52 + 0.1 * (fbm(u * 5.0, 1.5, 64, 3, 4) - 0.5);
        c = mix(c, [0.66, 0.8, 0.76], smooth(hills - 0.004, hills + 0.004, v));
        // The pyramid: nine steps, a stair up the middle, a shrine on top.
        let (px, top, base) = (0.41f32, 0.36f32, 0.64f32);
        let dx = u - px;
        if (top..base).contains(&v) {
            let t = (v - top) / (base - top);
            let half = 0.014 + 0.105 * ((t * 9.0).floor() + 1.0) / 9.0;
            if dx.abs() < half {
                let riser = (t * 9.0).fract() < 0.16;
                let mut s = if dx < -half * 0.2 { [0.74, 0.76, 0.66] } else { [0.56, 0.62, 0.58] };
                if riser {
                    s = mix(s, [0.9, 0.9, 0.78], 0.5);
                }
                if dx.abs() < 0.011 {
                    s = mix(s, [0.42, 0.48, 0.46], 0.6);
                }
                let weeds = fbm(u * 120.0, v * 60.0, 128, 81, 3);
                c = mix(s, [0.42, 0.6, 0.4], 0.5 * smooth(0.5, 0.7, weeds));
            }
        }
        if (top - 0.04..top).contains(&v) && dx.abs() < 0.02 {
            c = if dx.abs() < 0.006 && v > top - 0.028 {
                [0.3, 0.36, 0.36]
            } else {
                [0.7, 0.72, 0.62]
            };
        }
        if (top - 0.07..top - 0.04).contains(&v) && dx.abs() < 0.012 * (v - top + 0.075) / 0.035 {
            c = [0.62, 0.66, 0.58];
        }
        // Three depths of tree tops, each darker and nearer.
        let layers = [
            (0.585f32, 0.05f32, 9.0f32, [0.52, 0.7, 0.54], [0.72, 0.84, 0.66]),
            (0.66, 0.07, 15.0, [0.2, 0.44, 0.2], [0.5, 0.7, 0.34]),
            (0.77, 0.08, 24.0, [0.05, 0.2, 0.07], [0.2, 0.42, 0.14]),
        ];
        for (k, (r0, amp, f, dark, lite)) in layers.into_iter().enumerate() {
            let s = 85 + k as u32 * 4;
            let ridge = r0
                + amp * (fbm(u * f, k as f32 * 3.7, 128, s, 4) - 0.5)
                + 0.012 * noise(u * f * 7.0, 0.5, 512, s + 1);
            if v > ridge {
                let clump = fbm(u * f * 5.0, v * f * 5.0, 512, s + 2, 3);
                let crown = 1.0 - smooth(0.0, 0.06, v - ridge);
                let leaf = mix(dark, lite, (clump * 0.7 + crown * 0.5).min(1.0));
                // Mist gathers at the feet of each depth.
                c = mix(
                    leaf,
                    [0.78, 0.86, 0.76],
                    0.3 * (1.0 - k as f32 / 2.0) * smooth(0.02, 0.1, v - ridge),
                );
            }
        }
        // Trunks: pale and thin far off, dark and broad close by.
        let trunks = [
            (0.06f32, 0.034f32, 1.0f32),
            (0.2, 0.011, 0.35),
            (0.3, 0.017, 0.6),
            (0.53, 0.009, 0.3),
            (0.62, 0.021, 0.75),
            (0.79, 0.012, 0.45),
            (0.93, 0.04, 1.0),
        ];
        for (tu, w, near) in trunks {
            let sway = 0.012 * (v * 6.0 + tu * 40.0).sin();
            let d = u - tu - sway;
            let ww = w * (0.8 + 0.5 * v * v);
            if d.abs() < ww {
                let bark = fbm(u * 300.0, v * 30.0, 512, 97, 3);
                let mut b = mix([0.1, 0.07, 0.05], [0.3, 0.23, 0.16], bark);
                if d > ww * 0.35 {
                    b = mix(b, [0.7, 0.62, 0.4], 0.45);
                }
                b = mix(
                    b,
                    [0.2, 0.4, 0.14],
                    0.5 * smooth(0.6, 0.8, fbm(u * 60.0, v * 20.0, 512, 99, 3)),
                );
                c = mix([0.62, 0.74, 0.66], b, near);
            }
        }
        // Lianas looped from trunk to trunk, and others hanging straight.
        for (ua, ub, v0, sag) in [
            (0.06f32, 0.3f32, 0.14f32, 0.2f32),
            (0.62, 0.93, 0.1, 0.27),
            (0.2, 0.53, 0.06, 0.13),
            (0.3, 0.62, 0.2, 0.3),
        ] {
            if (ua..ub).contains(&u) {
                let t = (u - ua) / (ub - ua);
                if (v - v0 - sag * 4.0 * t * (1.0 - t)).abs() < 0.0035 {
                    c = [0.12, 0.14, 0.07];
                }
            }
        }
        for k in 0..9 {
            let (x, len) = (hash(k, 1, 101), 0.2 + 0.4 * hash(k, 2, 101));
            if v < len && (u - x - 0.004 * (v * 40.0 + k as f32).sin()).abs() < 0.0018 {
                c = [0.1, 0.16, 0.07];
            }
        }
        // The canopy overhead, the sky in its gaps; great leaves below.
        let roof = 0.2 + 0.2 * (fbm(u * 11.0, 7.7, 128, 103, 4) - 0.5);
        if v < roof {
            let dapple = noise(u * 70.0, v * 50.0, 512, 105);
            let clump = fbm(u * 40.0, v * 30.0, 512, 107, 3);
            if dapple < 0.7 || v < roof - 0.1 {
                c = mix([0.04, 0.16, 0.05], [0.3, 0.56, 0.16], clump * (0.5 + 0.5 * v / roof));
            }
        }
        let brush = 0.9 + 0.05 * (u * 55.0).sin() * (u * 23.0 + 1.0).cos();
        if v > brush {
            let blade = ((u * 80.0 + v * 30.0).sin() * 0.5 + 0.5).powf(2.0);
            c = mix([0.03, 0.12, 0.04], [0.16, 0.4, 0.12], blade);
        }
        // Parrots on the wing.
        for (bx, by, s) in
            [(0.52f32, 0.3f32, 1.0f32), (0.56, 0.27, 0.8), (0.24, 0.33, 0.9), (0.74, 0.42, 0.7)]
        {
            let (ex, ey) = ((u - bx) / (0.011 * s), (v - by) / (0.007 * s));
            if ex.hypot(ey) < 1.0 {
                c = [0.86, 0.12, 0.1];
            }
            let wing = ((ex + 0.2) / 0.7).hypot((ey + 1.3 - 0.8 * ex.abs()) / 1.2);
            if wing < 1.0 {
                c = if ey < -1.6 { [0.1, 0.3, 0.8] } else { [0.95, 0.76, 0.1] };
            }
            if (ex - 1.3).hypot(ey * 2.0) < 0.5 {
                c = [0.1, 0.3, 0.8];
            }
        }
        // Rays of sun slanting through.
        let s = u - 0.66 + (v - 0.3) * 0.55;
        let ray = smooth(0.5, 0.7, fbm(s * 26.0, 0.3, 512, 109, 2));
        c = mix(
            c,
            [1.0, 0.98, 0.8],
            0.16 * ray * smooth(0.2, 0.4, v) * (1.0 - smooth(0.7, 0.95, v)),
        );
        to8(c)
    })
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A colour between `a` and `b`.
fn blend(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.0)
}

/// A ball of radii `r` (an ellipsoid), with texture coordinates in metres.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color) {
    let rings = (segs / 2).max(2);
    let first = mb.len() as u16;
    for j in 0..=rings {
        let a = j as f32 / rings as f32 * PI;
        for k in 0..=segs {
            let b = k as f32 / segs as f32 * TAU;
            let d = vec3(a.sin() * b.cos(), a.cos(), a.sin() * b.sin());
            let p = c + d * r;
            mb.push(p, vec2(p.x + p.z, -p.y) * 0.7, (d / r).normalize_or_zero(), color);
        }
    }
    let row = segs as u16 + 1;
    for j in 0..rings as u16 {
        for k in 0..segs as u16 {
            let i = first + j * row + k;
            mb.indices.extend_from_slice(&[i, i + row, i + row + 1, i, i + row + 1, i + 1]);
        }
    }
}

/// A rod through `pts`, each with its radius, `sides` round: its rings are
/// shared from one length to the next, so it costs few vertices.
fn sweep(mb: &mut MeshBuilder, pts: &[(Vec3, f32)], sides: u32, color: Color) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let first = mb.len() as u16;
    let mut u = Vec3::ZERO;
    let mut run = 0.0;
    for (k, &(at, r)) in pts.iter().enumerate() {
        let (prev, next) = (pts[k.saturating_sub(1)].0, pts[(k + 1).min(n - 1)].0);
        let axis = (next - prev).normalize_or_zero();
        // Carried along from ring to ring, so the rod does not twist.
        if k == 0 {
            let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
            u = axis.cross(side).normalize_or_zero();
        } else {
            u = (u - axis * u.dot(axis)).normalize_or_zero();
            run += (at - prev).length();
        }
        let v = axis.cross(u);
        for j in 0..=sides {
            let a = j as f32 / sides as f32 * TAU;
            let d = u * a.cos() + v * a.sin();
            mb.push(at + d * r, vec2(j as f32 / sides as f32, run), d, color);
        }
    }
    let row = sides as u16 + 1;
    for k in 0..n as u16 - 1 {
        let (a, b) = (first + k * row, first + (k + 1) * row);
        for j in 0..sides as u16 {
            mb.indices.extend_from_slice(&[a + j, a + j + 1, b + j + 1, a + j, b + j + 1, b + j]);
        }
    }
}

/// A rod from `a` to `c`.
fn tube(mb: &mut MeshBuilder, a: Vec3, c: Vec3, r: f32, sides: u32, color: Color) {
    sweep(mb, &[(a, r), (c, r)], sides, color);
}

/// A flat face of four corners whose normal is made to point along `out`,
/// with texture coordinates in metres times `uv`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color, uv: f32) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, uv);
}

/// Greens what faces up of the vertices from `first` on: moss lies where
/// the rain does.
fn mossy(mb: &mut MeshBuilder, first: usize, much: f32) {
    for v in &mut mb.vertices[first..] {
        let k = much * smooth(0.35, 0.95, v.normal.y);
        let c = [MOSS.r, MOSS.g, MOSS.b];
        for (i, m) in c.into_iter().enumerate() {
            let old = v.color[i] as f32;
            v.color[i] = (old + (m * 255.0 - old) * k) as u8;
        }
    }
}

/// A block of stone, mossy on top.
fn block(mb: &mut MeshBuilder, c: Vec3, size: Vec3, yaw: f32, color: Color) {
    let first = mb.len();
    mb.cuboid(c, size, yaw, color, 1.0 / BLOCK_TILE);
    mossy(mb, first, 0.8);
}

/// A place and a heading in the room: `x` to its right, `z` out of its
/// front, as a thing is drawn on paper.
#[derive(Clone, Copy)]
struct Frame {
    o: Vec3,
    yaw: f32,
}

impl Frame {
    /// Against wall `w`, `along` metres along it and `out` from it, facing
    /// the room.
    fn on(w: &Wall, along: f32, out: f32) -> Frame {
        Frame { o: w.start + w.along * along + w.inward * out, yaw: w.inward.x.atan2(w.inward.z) }
    }

    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.o + Quat::from_rotation_y(self.yaw) * vec3(x, y, z)
    }

    fn dir(&self, x: f32, y: f32, z: f32) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * vec3(x, y, z)
    }

    /// A block of `size` centred on `c`.
    fn block(&self, mb: &mut MeshBuilder, c: Vec3, size: Vec3, color: Color) {
        block(mb, self.p(c.x, c.y, c.z), size, self.yaw, color);
    }

    /// An upright picture facing the front, from `a` to `b` at depth `z`,
    /// with the texture coordinates `uv` (left, top, right, bottom).
    fn panel(
        &self,
        mb: &mut MeshBuilder,
        a: Vec2,
        b: Vec2,
        z: f32,
        uv: (f32, f32, f32, f32),
        color: Color,
    ) {
        mb.quad(
            [self.p(a.x, a.y, z), self.p(b.x, a.y, z), self.p(b.x, b.y, z), self.p(a.x, b.y, z)],
            [vec2(uv.0, uv.3), vec2(uv.2, uv.3), vec2(uv.2, uv.1), vec2(uv.0, uv.1)],
            color,
        );
    }
}

/// The meshes the room is made of, by material.
#[derive(Default)]
struct Parts {
    /// Blocks, with their joints.
    stone: MeshBuilder,
    /// Carved stone, without joints.
    carved: MeshBuilder,
    glyphs: MeshBuilder,
    /// Bark, clay, wood, canvas.
    plain: MeshBuilder,
    leaves: MeshBuilder,
    water: MeshBuilder,
    fire: MeshBuilder,
    /// What the jungle's picture is drawn on.
    view: MeshBuilder,
    /// See-through: falling water, mist.
    veil: MeshBuilder,
    /// The waterfall where the scenery lives.
    falls: Vec<living::LivePart>,
    alive: bool,
    /// What gold the robbers left.
    gold: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
    segs: u32,
    medium: bool,
    detailed: bool,
}

/// A great leaf springing from `base` towards `dir`: it rises `lift` and
/// droops again, `len` long and `width` across, folded along its rib.
fn blade(
    mb: &mut MeshBuilder,
    base: Vec3,
    dir: Vec3,
    (len, width, lift): (f32, f32, f32),
    color: Color,
) {
    let side = vec3(-dir.z, 0.0, dir.x);
    let steps = 4;
    let first = mb.len() as u16;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let mid = base + dir * len * t + Vec3::Y * (lift * t - (lift + 0.25 * len) * t * t);
        let w = width * (PI * t.powf(0.75)).sin().max(0.0) * 0.5;
        let c = tone(color, 0.75 + 0.45 * t);
        let n = (Vec3::Y + dir * (t - 0.4)).normalize_or_zero();
        mb.push(mid - side * w + Vec3::Y * w * 0.3, Vec2::ZERO, n, c);
        mb.push(mid, Vec2::ZERO, n, tone(c, 0.7));
        mb.push(mid + side * w + Vec3::Y * w * 0.3, Vec2::ZERO, n, c);
    }
    for k in 0..steps as u16 {
        let i = first + k * 3;
        mb.indices.extend_from_slice(&[i, i + 1, i + 4, i, i + 4, i + 3]);
        mb.indices.extend_from_slice(&[i + 1, i + 2, i + 5, i + 1, i + 5, i + 4]);
    }
}

/// A plant of `n` great leaves round `at`, each about `len` long.
fn plant(p: &mut Parts, at: Vec3, n: u32, len: f32, seed: u32) {
    for k in 0..n {
        let (r0, r1) = (hash(k as i32, 1, seed), hash(k as i32, 2, seed));
        let a = (k as f32 + 0.6 * r0) / n as f32 * TAU;
        let dir = vec3(a.cos(), 0.0, a.sin());
        let l = len * (0.65 + 0.5 * r1);
        let green = blend(LEAF, rgb(120, 170, 60), r0 * 0.5);
        blade(
            &mut p.leaves,
            at + dir * 0.03,
            dir,
            (l, l * (0.3 + 0.2 * r0), l * (0.5 + 0.9 * r1)),
            green,
        );
    }
}

/// A fern: many narrow fronds arching out of `at`.
fn fern(p: &mut Parts, at: Vec3, len: f32, seed: u32) {
    let n = if p.medium { 9 } else { 6 };
    for k in 0..n {
        let r0 = hash(k, 3, seed);
        let a = (k as f32 + 0.5 * r0) / n as f32 * TAU;
        let dir = vec3(a.cos(), 0.0, a.sin());
        let l = len * (0.7 + 0.5 * r0);
        blade(
            &mut p.leaves,
            at,
            dir,
            (l, l * 0.2, l * (0.7 + 0.5 * r0)),
            tone(LEAF, 0.9 + 0.4 * r0),
        );
    }
}

/// A vine hanging from `top`, `len` long, with a leaf at every joint.
fn vine(p: &mut Parts, top: Vec3, len: f32, seed: u32) {
    let steps = if p.detailed { 6 } else { 4 };
    let sway = vec3(hash(1, 1, seed) - 0.5, 0.0, hash(1, 2, seed) - 0.5) * 0.25;
    let at = |t: f32| top - Vec3::Y * len * t + sway * (t * 5.0 + seed as f32).sin() * t;
    let pts: Vec<(Vec3, f32)> = (0..=steps).map(|k| (at(k as f32 / steps as f32), 0.009)).collect();
    sweep(&mut p.plain, &pts, 3, rgb(60, 80, 34));
    for k in 1..=steps {
        let q = at(k as f32 / steps as f32);
        let a = hash(k, 3, seed) * TAU;
        let d = vec3(a.cos(), -0.5, a.sin()) * 0.085;
        let side = vec3(-a.sin(), 0.0, a.cos()) * 0.032;
        let green = tone(LEAF, 0.7 + 0.5 * hash(k, 4, seed));
        let n = vec3(a.cos(), 1.0, a.sin()).normalize();
        let i = [q, q + d * 0.5 + side, q + d, q + d * 0.5 - side]
            .map(|c| p.leaves.push(c, Vec2::ZERO, n, green));
        p.leaves.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
}

/// A root or a branch through `pts`, tapering from `r0` to `r1`.
fn root(p: &mut Parts, pts: &[Vec3], r0: f32, r1: f32) {
    let n = pts.len();
    let with: Vec<(Vec3, f32)> = pts
        .iter()
        .enumerate()
        .map(|(k, &q)| (q, r0 + (r1 - r0) * k as f32 / (n - 1) as f32))
        .collect();
    let sides = if p.detailed { 7 } else { 5 };
    let first = p.plain.len();
    sweep(&mut p.plain, &with, sides, BARK);
    // Paler above, where lichen grows, darker in the folds.
    for (k, v) in p.plain.vertices[first..].iter_mut().enumerate() {
        let lit = 0.75 + 0.5 * hash(k as i32 / 3, 5, 111) * smooth(-0.6, 0.8, v.normal.y);
        for c in v.color.iter_mut().take(3) {
            *c = (*c as f32 * lit).min(255.0) as u8;
        }
    }
}

/// A drum of a fallen column lying at `at`, its axis along `dir`.
fn drum(p: &mut Parts, at: Vec3, dir: Vec3, r: f32, len: f32) {
    let (a, b) = (at - dir * len / 2.0, at + dir * len / 2.0);
    let first = p.carved.len();
    let sides = p.segs.min(14);
    sweep(&mut p.carved, &[(a, r), (b, r)], sides, STONE);
    for v in &mut p.carved.vertices[first..] {
        v.uv = vec2(v.uv.x * 3.0, v.uv.y);
    }
    disc_facing(&mut p.carved, a, -dir, r, sides, STONE_DARK);
    disc_facing(&mut p.carved, b, dir, r, sides, STONE_DARK);
    mossy(&mut p.carved, first, 0.7);
}

/// A clay pot standing at `at`, `h` high.
fn pot(p: &mut Parts, at: Vec3, h: f32, color: Color) {
    let r = h * 0.42;
    p.plain.lathe(
        at,
        &[
            (0.0, r * 0.45),
            (h * 0.08, r * 0.6),
            (h * 0.4, r),
            (h * 0.62, r * 0.92),
            (h * 0.82, r * 0.45),
            (h * 0.9, r * 0.42),
            (h, r * 0.58),
            (h * 0.98, r * 0.4),
        ],
        p.segs.min(12),
        color,
    );
}

/// Flames in a bowl at `at`, about `r` across.
fn flames(p: &mut Parts, at: Vec3, r: f32) {
    let colors = [rgb(255, 150, 40), rgb(255, 210, 100), rgb(255, 110, 30)];
    let n = if p.medium { 6 } else { 4 };
    let from = p.fire.indices.len();
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + 0.3;
        let (c, h) =
            (at + vec3(a.cos(), 0.0, a.sin()) * r * 0.4, r * (1.3 + 0.7 * hash(k, 1, 113)));
        for turn in [0.0f32, FRAC_PI_2] {
            let side = vec3((a + turn).cos(), 0.0, (a + turn).sin()) * r * 0.42;
            let tip = c + Vec3::Y * h + side * 0.2;
            p.fire.quad([c - side, c + side, tip, tip], [Vec2::ZERO; 4], colors[k as usize % 3]);
        }
    }
    p.fire.burns_round(from, at, r * 0.8, r * 2.4);
    p.fire.disc(at + Vec3::Y * 0.004, r * 0.9, 8, rgb(230, 80, 24));
    p.halos.push((at + Vec3::Y * r, r * 3.0, Color::new(1.0, 0.55, 0.2, 0.45)));
}

/// A brazier standing at `at`: a carved stone bowl on a foot, alight.
fn brazier(p: &mut Parts, at: Vec3) {
    let first = p.carved.len();
    p.carved.lathe(
        at,
        &[
            (0.0, 0.2),
            (0.07, 0.19),
            (0.11, 0.1),
            (0.42, 0.085),
            (0.5, 0.17),
            (0.6, 0.27),
            (0.66, 0.29),
            (0.66, 0.25),
            (0.61, 0.2),
        ],
        p.segs.min(12),
        STONE,
    );
    for v in &mut p.carved.vertices[first..] {
        v.uv = vec2(v.uv.x * 2.0, v.uv.y * 1.5);
    }
    flames(p, at + Vec3::Y * 0.61, 0.2);
}

/// A seated idol on its plinth at `f`, about 0.95 m high.
fn idol(p: &mut Parts, f: Frame) {
    let s = p.segs.min(10);
    let mb = &mut p.carved;
    let first = mb.len();
    mb.cuboid(f.p(0.0, 0.07, 0.0), vec3(0.5, 0.14, 0.36), f.yaw, STONE_DARK, 1.0);
    ball(mb, f.p(0.0, 0.24, 0.03), vec3(0.23, 0.11, 0.17), s, STONE);
    ball(mb, f.p(0.0, 0.45, -0.02), vec3(0.16, 0.2, 0.12), s, STONE);
    for sx in [-1.0f32, 1.0] {
        ball(mb, f.p(sx * 0.17, 0.4, 0.03), vec3(0.055, 0.16, 0.07), s.min(6), STONE);
    }
    ball(mb, f.p(0.0, 0.72, 0.0), vec3(0.125, 0.13, 0.12), s, STONE);
    mb.cuboid(f.p(0.0, 0.85, -0.01), vec3(0.34, 0.08, 0.2), f.yaw, STONE, 1.0);
    mb.cuboid(f.p(0.0, 0.94, -0.01), vec3(0.16, 0.12, 0.14), f.yaw, STONE_DARK, 1.0);
    for sx in [-1.0f32, 1.0] {
        mb.cuboid(f.p(sx * 0.15, 0.7, -0.01), vec3(0.05, 0.14, 0.08), f.yaw, STONE_DARK, 1.0);
    }
    mossy(mb, first, 0.6);
}

/// A carved stela standing against a wall at `f`: a round-topped slab of
/// glyphs, `w` wide and `h` high.
fn stela(p: &mut Parts, f: Frame, w: f32, h: f32) {
    let t = 0.24;
    let first = p.carved.len();
    p.carved.cuboid(
        f.p(0.0, (h - w / 2.0) / 2.0, t / 2.0),
        vec3(w, h - w / 2.0, t),
        f.yaw,
        STONE,
        1.0,
    );
    let (a, b) = (f.p(0.0, h - w / 2.0, 0.0), f.p(0.0, h - w / 2.0, t));
    let sides = p.segs.max(12);
    sweep(&mut p.carved, &[(a, w / 2.0), (b, w / 2.0)], sides, STONE);
    disc_facing(&mut p.carved, b, f.dir(0.0, 0.0, 1.0), w / 2.0, sides, STONE);
    p.carved.cuboid(
        f.p(0.0, 0.08, t / 2.0 + 0.03),
        vec3(w + 0.16, 0.16, t + 0.14),
        f.yaw,
        STONE_DARK,
        1.0,
    );
    mossy(&mut p.carved, first, 0.7);
    // The glyphs, in a sunk panel.
    let (pw, lo, hi) = (w * 0.36, 0.24, h - w * 0.42);
    let uv = (0.0, 0.0, 2.0 * pw / 0.6, (hi - lo) / 1.2);
    f.panel(&mut p.glyphs, vec2(-pw, lo), vec2(pw, hi), t + 0.004, uv, WHITE);
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((blocks_px, flags_px), (jungle_px, (glyphs_px, calendar_px))) =
        both(|| both(blocks, flags), || both(jungle, || both(glyphs, calendar)));
    let blocks_tex = Some(kit.texture(blocks_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let jungle_tex = Some(kit.texture(jungle_px, false));
    let glyphs_tex = Some(kit.texture(glyphs_px, true));
    let calendar_tex = Some(kit.texture(calendar_px, false));
    let carved_tex = Some(kit.texture(carved(), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    let cell = cell(quality);
    let mut p = Parts {
        alive: kit.alive,
        segs: if detailed {
            18
        } else if medium {
            12
        } else {
            8
        },
        medium,
        detailed,
        ..Default::default()
    };

    // The sun through the two holes in the roof and the fallen wall, the
    // braziers by the niches, the lantern of the camp.
    let niches = [-3.55f32, 3.55];
    let lantern = vec3(4.35, 0.62, 3.3);
    let sun = vec3(1.0, 0.93, 0.68);
    let mut lights = table_lights(vec3(1.0, 0.86, 0.6), table);
    lights.push(light(vec3(4.5, 4.4, 0.0), sun, 6.0, true));
    lights.push(light(vec3(HX + 0.9, 2.0, 0.0), vec3(0.8, 1.0, 0.62), 1.7, false));
    lights.push(light(vec3(FALL_X, 4.2, 3.2), sun, 3.2, true));
    for x in niches {
        lights.push(light(vec3(x, 1.0, -HZ + 1.0), vec3(1.0, 0.5, 0.16), 0.75, false));
    }
    lights.push(light(lantern + Vec3::Y * 0.15, vec3(1.0, 0.7, 0.36), 0.4, false));
    lights.push(light(vec3(-HX - 1.2, 1.3, 0.0), vec3(0.4, 0.9, 0.6), 0.5, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.25, 0.19), table, 3.2);
    lit.occlude_box(vec3(0.0, 1.5, -HZ + 0.3), vec3(2.4, 3.0, 0.6));
    lit.occlude_box(vec3(FALL_X, 0.25, HZ - 0.55), vec3(2.2, 0.5, 1.1));

    // The floor of flagstones, with the calendar disc before the doorway.
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    let mut floor = MeshBuilder::default();
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 2.4,
    );
    lit.floor(kit, floor, flags_tex, 0.0, (0.0, 1.0, 0.0));
    let mut disc = MeshBuilder::default();
    let c = vec3(-3.85, 0.006, 0.0);
    let n = if detailed { 28 } else { 14 };
    // In rings, so the baked light can vary across it.
    let rings = if detailed { 3 } else { 1 };
    for j in 0..rings {
        let (r0, r1) = (1.08 * j as f32 / rings as f32, 1.08 * (j + 1) as f32 / rings as f32);
        for k in 0..n {
            let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
            let q = |a: f32, r: f32| c + vec3(a.cos(), 0.0, a.sin()) * r;
            let uv = |a: f32, r: f32| {
                vec2(0.5 + 0.5 * a.cos() * r / 1.08, 0.5 + 0.5 * a.sin() * r / 1.08)
            };
            disc.quad(
                [q(a1, r1), q(a0, r1), q(a0, r0), q(a1, r0)],
                [uv(a1, r1), uv(a0, r1), uv(a0, r0), uv(a1, r0)],
                WHITE,
            );
        }
    }
    lit.add(kit, disc, calendar_tex);

    // The roof: great slabs on stone beams, with its two holes.
    let holes = [GAP, WELL];
    let open = |x: f32, z: f32| {
        holes.iter().any(|h| x > h.0 + 0.01 && x < h.1 - 0.01 && z > h.2 + 0.01 && z < h.3 - 0.01)
    };
    let step = cell * 2.0;
    let (cx, cz) = ((2.0 * HX / step).round() as u32, (2.0 * HZ / step).round() as u32);
    let slab = Color::new(0.95, 0.93, 0.86, 1.0);
    for i in 0..cx {
        for j in 0..cz {
            let (x0, x1) = (
                -HX + 2.0 * HX * i as f32 / cx as f32,
                -HX + 2.0 * HX * (i + 1) as f32 / cx as f32,
            );
            let (z0, z1) = (
                -HZ + 2.0 * HZ * j as f32 / cz as f32,
                -HZ + 2.0 * HZ * (j + 1) as f32 / cz as f32,
            );
            if open((x0 + x1) / 2.0, (z0 + z1) / 2.0) {
                continue;
            }
            let q = |x: f32, z: f32| vec3(x, HEIGHT, z);
            let uv = |x: f32, z: f32| vec2(x, z) / BLOCK_TILE;
            p.stone.quad(
                [q(x0, z0), q(x1, z0), q(x1, z1), q(x0, z1)],
                [uv(x0, z0), uv(x1, z0), uv(x1, z1), uv(x0, z1)],
                slab,
            );
        }
    }
    for x in [-4.4f32, -2.2, 0.0, 2.2] {
        let z1 = if open(x, 3.5) { WELL.2 - 0.1 } else { HZ };
        let c = vec3(x, HEIGHT - 0.14, (z1 - HZ) / 2.0);
        p.stone.cuboid(c, vec3(0.36, 0.28, z1 + HZ), 0.0, STONE_DARK, 1.0 / BLOCK_TILE);
    }
    // The broken edges of the slabs round each hole, and the sky above.
    for (k, h) in holes.iter().enumerate() {
        let n = if medium { 5 } else { 3 };
        for (ax, a0, a1, at) in [
            (true, h.0, h.1, h.2),
            (true, h.0, h.1, h.3),
            (false, h.2, h.3, h.0),
            (false, h.2, h.3, h.1),
        ] {
            // (No edge where the hole runs into a wall.)
            if (!ax && at.abs() >= HX - 0.01) || (ax && at.abs() >= HZ - 0.01) {
                continue;
            }
            for j in 0..n {
                let r = hash(j, k as i32 * 4 + ax as i32, (at * 10.0) as u32 + 121);
                let (b0, b1) = (
                    a0 + (a1 - a0) * j as f32 / n as f32,
                    a0 + (a1 - a0) * (j + 1) as f32 / n as f32,
                );
                let (mid, len) = ((b0 + b1) / 2.0, b1 - b0 + 0.02);
                let deep = 0.3 + 0.25 * r;
                let c =
                    if ax { vec3(mid, HEIGHT + 0.16, at) } else { vec3(at, HEIGHT + 0.16, mid) };
                let size = if ax {
                    vec3(len, 0.42 + 0.14 * r, deep)
                } else {
                    vec3(deep, 0.42 + 0.14 * r, len)
                };
                block(&mut p.stone, c, size, 0.0, tone(STONE, 0.85 + 0.2 * r));
            }
        }
        let (mx, mz) = ((h.0 + h.1) / 2.0, (h.2 + h.3) / 2.0);
        let (sx, sz) = ((h.1 - h.0) / 2.0 + 2.2, (h.3 - h.2) / 2.0 + 2.2);
        let y = HEIGHT + 1.6;
        // The canopy overhead: the top of the jungle's picture.
        p.view.quad(
            [
                vec3(mx - sx, y, mz - sz),
                vec3(mx + sx, y, mz - sz),
                vec3(mx + sx, y, mz + sz),
                vec3(mx - sx, y, mz + sz),
            ],
            [vec2(0.1, 0.0), vec2(0.5, 0.0), vec2(0.5, 0.3), vec2(0.1, 0.3)],
            WHITE,
        );
    }

    // The walls of great blocks, damp and green at the foot.
    let uv = 1.0 / BLOCK_TILE;
    let mut wall_mb = MeshBuilder::default();
    let wcell = cell * 1.5;
    for (wi, w) in walls.iter().enumerate() {
        match wi {
            2 => {
                band(&mut wall_mb, w, 0.0, 3.25, 0.0, HEIGHT, wcell, STONE, uv);
                band(&mut wall_mb, w, 4.75, w.length, 0.0, HEIGHT, wcell, STONE, uv);
                band(&mut wall_mb, w, 3.25, 4.75, 2.75, HEIGHT, wcell, STONE, uv);
            }
            3 => {
                band(&mut wall_mb, w, 0.0, HZ + GAP.2, 0.0, HEIGHT, wcell, STONE, uv);
                band(&mut wall_mb, w, HZ + GAP.3, w.length, 0.0, HEIGHT, wcell, STONE, uv);
            }
            _ => band(&mut wall_mb, w, 0.0, w.length, 0.0, HEIGHT, wcell, STONE, uv),
        }
    }
    for v in &mut wall_mb.vertices {
        let k = 1.0 - smooth(0.0, 1.0, v.position.y);
        v.color =
            [(235.0 - 90.0 * k) as u8, (230.0 - 50.0 * k) as u8, (214.0 - 100.0 * k) as u8, 255];
    }
    p.stone.vertices.reserve(wall_mb.len());
    let base = p.stone.len() as u16;
    p.stone.vertices.extend(wall_mb.vertices.iter().copied());
    p.stone.indices.extend(wall_mb.indices.iter().map(|i| i + base));
    // A plinth course along the foot of the whole walls.
    for (wi, w) in walls.iter().enumerate() {
        let runs: &[(f32, f32)] = match wi {
            2 => &[(0.0, 3.2), (4.8, 8.0)],
            3 => &[(0.0, 1.7), (6.3, 8.0)],
            _ => &[(0.0, 11.0)],
        };
        for &(a, b) in runs {
            let c = w.start + w.along * ((a + b) / 2.0) + Vec3::Y * 0.14 + w.inward * 0.05;
            let size = w.along.abs() * (b - a) + Vec3::Y * 0.28 + w.inward.abs() * 0.1;
            block(&mut p.stone, c, size, 0.0, STONE_DARK);
        }
    }

    // A pier of blocks in every corner, each under a capital.
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let c = vec3(sx * (HX - 0.24), 0.0, sz * (HZ - 0.24));
        for k in 0..4 {
            let (y0, y1) = (0.72 * k as f32, 0.72 * (k + 1) as f32);
            let w = 0.56 - 0.02 * k as f32 + 0.03 * hash(k, (sx + 2.0 * sz) as i32, 221);
            block(
                &mut p.stone,
                c + Vec3::Y * (y0 + y1) / 2.0,
                vec3(w, y1 - y0, w),
                0.0,
                tone(STONE, 0.9 + 0.04 * k as f32),
            );
        }
        block(&mut p.stone, c + Vec3::Y * 2.99, vec3(0.74, 0.22, 0.74), 0.0, STONE);
    }
    // A frieze of glyphs between two string courses along the front wall
    // and the back wall's ends.
    let friezes: &[(usize, f32, f32)] =
        &[(1, 0.55, 6.7), (0, 0.55, 1.1), (0, 9.9, 10.45), (2, 0.55, 2.3), (2, 6.0, 7.45)];
    for &(wi, a, b) in friezes.iter().take(if medium { 5 } else { 1 }) {
        let w = &walls[wi];
        let f = Frame::on(w, (a + b) / 2.0, 0.0);
        let half = (b - a) / 2.0;
        for y in [2.26f32, 2.72] {
            f.block(&mut p.stone, vec3(0.0, y, 0.06), vec3(2.0 * half, 0.12, 0.12), STONE);
        }
        f.panel(
            &mut p.glyphs,
            vec2(-half, 2.32),
            vec2(half, 2.66),
            0.02,
            (0.0, 0.5, 2.0 * half / 0.68, 0.75),
            tone(WHITE, 0.92),
        );
    }
    // Tufts of grass at the foot of the walls.
    if detailed {
        for k in 0..46 {
            let (r0, r1, r2) = (hash(k, 1, 223), hash(k, 2, 223), hash(k, 3, 223));
            let w = &walls[(k % 4) as usize];
            let along = 0.4 + (w.length - 0.8) * r0;
            let at = w.start + w.along * along + w.inward * (0.16 + 0.5 * r1 * r1);
            if at.x > HX - 1.0 && at.z.abs() < GAP.3 || (at.x + HX < 1.0 && at.z.abs() < 1.0) {
                continue;
            }
            for j in 0..4 {
                let a = (j as f32 + r2) * 1.7;
                let d = vec3(a.cos(), 0.0, a.sin());
                let side = vec3(-a.sin(), 0.0, a.cos()) * 0.012;
                let tip = at + d * (0.06 + 0.06 * r1) + Vec3::Y * (0.14 + 0.16 * r2);
                let green = tone(LEAF, 0.9 + 0.6 * hash(k, 4 + j, 223));
                let i = [at - side, at + side, tip]
                    .map(|q| p.leaves.push(q, Vec2::ZERO, Vec3::Y, green));
                p.leaves.indices.extend_from_slice(&i);
            }
        }
    }

    colossus(&mut p, Frame::on(&walls[0], HX, 0.0));
    for (k, x) in niches.into_iter().enumerate() {
        niche(&mut p, Frame::on(&walls[0], HX + x, 0.0));
        brazier(&mut p, vec3(x + if k == 0 { 0.95 } else { -0.95 }, 0.0, -HZ + 0.8));
    }
    doorway(&mut p, Frame::on(&walls[2], HZ, 0.0));
    breach(&mut p, Frame::on(&walls[3], HZ, 0.0));
    waterfall(&mut p, Frame::on(&walls[1], HX - FALL_X, 0.0));
    camp(&mut p, lantern);

    // Stelae against the front wall, pots, fallen drums of a column.
    stela(&mut p, Frame::on(&walls[1], HX - 0.9, 0.04), 0.8, 2.0);
    if medium {
        stela(&mut p, Frame::on(&walls[1], HX - 2.35, 0.04), 0.62, 1.5);
        stela(&mut p, Frame::on(&walls[0], HX - 1.95, 0.04), 0.6, 1.55);
        stela(&mut p, Frame::on(&walls[0], HX + 1.95, 0.04), 0.6, 1.4);
    }
    drum(&mut p, vec3(-4.75, 0.26, -3.3), Vec3::Y, 0.4, 0.52);
    drum(&mut p, vec3(-4.72, 0.78, -3.28), Vec3::Y, 0.39, 0.52);
    drum(&mut p, vec3(-3.9, 0.4, -2.75), vec3(0.8, 0.0, 0.6).normalize(), 0.4, 0.55);
    if medium {
        drum(&mut p, vec3(4.75, 0.38, -3.2), vec3(0.3, 0.0, 0.95).normalize(), 0.38, 0.6);
        pot(&mut p, vec3(1.9, 0.0, 3.45), 0.62, CLAY);
        pot(&mut p, vec3(2.45, 0.0, 3.6), 0.44, tone(CLAY, 0.8));
        pot(&mut p, vec3(2.3, 0.0, 3.1), 0.34, tone(CLAY, 1.15));
        pot(&mut p, vec3(-4.9, 0.0, 2.6), 0.7, tone(CLAY, 0.9));
        pot(&mut p, vec3(-4.6, 0.0, 3.3), 0.46, CLAY);
    }

    // Green things: great leaves in the corners and by the water, ferns at
    // the foot of the walls, vines from the roof.
    plant(&mut p, vec3(-5.0, 0.0, -3.7), 7, 1.1, 131);
    plant(&mut p, vec3(5.0, 0.0, -3.6), 7, 1.2, 133);
    plant(&mut p, vec3(-0.9, 0.0, 3.6), 6, 0.9, 135);
    plant(&mut p, vec3(-4.4, 0.0, 3.55), 7, 1.1, 137);
    if medium {
        plant(&mut p, vec3(3.6, 3.25, -2.1), 6, 0.9, 139);
        plant(&mut p, vec3(-1.3, 3.25, 2.7), 6, 0.8, 141);
        plant(&mut p, vec3(-3.9, 3.25, 2.6), 5, 0.8, 143);
        for (k, (x, z)) in [
            (-2.5f32, -3.75f32),
            (2.6, -3.75),
            (-5.2, 1.4),
            (-5.2, -1.3),
            (0.3, 3.75),
            (3.4, 3.7),
            (5.2, 2.7),
            (-5.15, -2.3),
        ]
        .into_iter()
        .enumerate()
        {
            fern(&mut p, vec3(x, 0.02, z), 0.55, 151 + k as u32);
        }
    }
    let vines: &[(f32, f32, f32)] = &[
        (3.4, -1.7, 1.3),
        (3.35, 0.6, 0.9),
        (3.4, 1.9, 1.5),
        (4.2, -2.25, 1.1),
        (4.9, 2.25, 1.6),
        (-1.55, 2.9, 1.2),
        (-3.65, 3.1, 1.5),
        (-2.2, 2.55, 0.8),
        (-3.1, 2.55, 1.1),
        (-5.4, -2.9, 1.2),
        (-0.6, -3.9, 0.9),
        (1.4, -3.92, 1.2),
        (5.4, -3.0, 1.0),
        (-5.42, 3.0, 1.3),
        (3.38, -0.6, 0.7),
        (3.9, 2.25, 0.8),
        (4.6, -2.26, 1.5),
        (-2.7, 2.52, 0.6),
        (-1.52, 3.5, 0.9),
        (2.2, 3.9, 1.1),
        (4.3, 3.92, 0.9),
        (-3.3, -3.92, 1.0),
        (3.6, -3.92, 1.3),
        (-5.42, -0.9, 0.7),
    ];
    let count = if detailed {
        vines.len()
    } else if medium {
        12
    } else {
        5
    };
    for (k, &(x, z, len)) in vines.iter().take(count).enumerate() {
        vine(&mut p, vec3(x, HEIGHT + 0.05, z), len, 161 + k as u32);
    }
    // Butterflies in the sun.
    if medium {
        for (k, (x, y, z)) in [
            (3.9f32, 1.5f32, 1.2f32),
            (4.3, 2.1, -0.8),
            (3.5, 1.1, -1.5),
            (-2.2, 1.4, 3.0),
            (4.8, 1.7, 0.3),
        ]
        .into_iter()
        .enumerate()
        {
            let c = vec3(x, y, z);
            let color = [rgb(60, 150, 255), rgb(255, 170, 40), rgb(250, 240, 120)][k % 3];
            let a = k as f32 * 1.9;
            let (fwd, side) =
                (vec3(a.cos(), 0.0, a.sin()) * 0.016, vec3(-a.sin(), 0.5, a.cos()) * 0.028);
            for s in [-1.0f32, 1.0] {
                let wing = side * vec3(s, 1.0, s);
                p.fire.quad(
                    [c - fwd, c + fwd, c + fwd * 0.6 + wing, c - fwd * 0.2 + wing * 0.8],
                    [Vec2::ZERO; 4],
                    color,
                );
            }
        }
    }

    lit.add(kit, p.stone, blocks_tex);
    lit.add(kit, p.carved, carved_tex);
    lit.add(kit, p.glyphs, glyphs_tex);
    lit.add(kit, p.plain, None);
    lit.add(kit, lively::stir(p.leaves, 0.025), None);
    if kit.alive {
        let basin = Water {
            swell: 0.008,
            ripple: 0.24,
            scale: 0.3,
            horizon: vec3(0.5, 0.62, 0.5),
            zenith: vec3(0.42, 0.56, 0.46),
            glitter: vec3(1.0, 0.96, 0.75),
            light: vec3(3.0, 7.0, 2.0),
            caustics: 0.9,
            ..Water::POOL
        };
        kit.live(Kind::Water, p.water, None, basin.params(), Surface::UNLIT);
        for fall in p.falls {
            kit.float(fall);
        }
    } else {
        lit.shiny(kit, p.water, None, GLASS);
    }
    lit.shiny(kit, p.gold, None, BRASS);
    add_glow(kit, p.fire, None);
    add_view(kit, p.view, jungle_tex, View { waver: 0.06, ..View::STILL });
    kit.add(p.veil, None, Surface::UNLIT, Layer::Blended);

    // Shafts of sun through the holes in the roof, and their pools of
    // light on the flagstones.
    if medium {
        let mut shafts = MeshBuilder::default();
        let mut pools = MeshBuilder::default();
        let beams: &[(f32, f32, f32, f32, f32)] = &[
            // x, z, half width, half depth, how far it slants.
            (4.3, -1.3, 0.5, 0.35, -1.0),
            (4.5, 0.2, 0.6, 0.45, -1.3),
            (4.1, 1.5, 0.4, 0.35, -0.9),
            (FALL_X + 0.5, 3.3, 0.45, 0.3, 0.5),
            (FALL_X - 0.6, 3.2, 0.3, 0.3, 0.3),
        ];
        for &(x, z, hw, hd, slant) in beams.iter().take(if detailed { 5 } else { 3 }) {
            let top = |sx: f32, sz: f32| vec3(x + sx * hw, HEIGHT + 0.3, z + sz * hd);
            let foot = |sx: f32, sz: f32| vec3(x + slant + sx * hw * 1.3, 0.02, z + sz * hd * 1.3);
            let order = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            crate::halls::shaft(
                &mut shafts,
                order.map(|(a, b)| top(a, b)),
                order.map(|(a, b)| foot(a, b)),
                Color::new(1.0, 0.95, 0.7, 0.11),
            );
            let c = vec3(x + slant, 0.012, z);
            let (rx, rz) = (hw * 2.4, hd * 2.6);
            pools.quad(
                [
                    c + vec3(-rx, 0.0, rz),
                    c + vec3(rx, 0.0, rz),
                    c + vec3(rx, 0.0, -rz),
                    c + vec3(-rx, 0.0, -rz),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                Color::new(1.0, 0.95, 0.66, 0.34),
            );
        }
        // The braziers' glow on the wall behind them.
        for x in niches {
            let at = vec3(x + if x < 0.0 { 0.95 } else { -0.95 }, 1.1, -HZ);
            crate::halls::pool(&mut pools, at, Vec3::Z, 1.8, 2.0, Color::new(1.0, 0.5, 0.18, 0.22));
        }
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
        kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    }
    // Fireflies in the dark corners.
    for (x, y, z) in [
        (-4.9f32, 1.2f32, -3.2f32),
        (-4.5, 1.8, -3.6),
        (-5.0, 0.9, 2.9),
        (-4.3, 1.5, 3.5),
        (0.4, 1.3, 3.7),
        (2.6, 1.9, -3.7),
        (-2.6, 2.2, -3.7),
    ] {
        p.halos.push((vec3(x, y, z), 0.045, Color::new(0.8, 1.0, 0.35, 0.9)));
    }
    for (at, size, color) in p.halos {
        kit.glow(at, size, color, false);
    }
}

/// The colossal face in the middle of the back wall: serene, its eyes
/// closed, under a stepped headdress, half held by roots.
fn colossus(p: &mut Parts, f: Frame) {
    let s = p.segs;
    let first = p.carved.len();
    let mb = &mut p.carved;
    let pale = tone(STONE, 1.06);
    // The slab it is cut from, the collar, the headdress and the ears.
    mb.cuboid(f.p(0.0, 1.6, 0.1), vec3(2.9, 3.2, 0.2), f.yaw, STONE_DARK, 1.0);
    mb.cuboid(f.p(0.0, 0.32, 0.3), vec3(2.5, 0.64, 0.6), f.yaw, STONE, 1.0);
    mb.cuboid(f.p(0.0, 2.5, 0.34), vec3(2.3, 0.3, 0.52), f.yaw, STONE, 1.0);
    mb.cuboid(f.p(0.0, 2.78, 0.28), vec3(1.9, 0.3, 0.44), f.yaw, pale, 1.0);
    mb.cuboid(f.p(0.0, 3.03, 0.22), vec3(1.3, 0.3, 0.36), f.yaw, STONE, 1.0);
    for sx in [-1.0f32, 1.0] {
        mb.cuboid(f.p(sx * 1.12, 1.62, 0.26), vec3(0.24, 1.2, 0.36), f.yaw, STONE, 1.0);
        let c = f.p(sx * 1.14, 1.12, 0.46);
        disc_facing(mb, c, f.dir(0.0, 0.0, 1.0), 0.2, s.min(14), pale);
        disc_facing(&mut p.gold, c + f.dir(0.0, 0.0, 0.004), f.dir(0.0, 0.0, 1.0), 0.09, 12, GOLD);
        mb.cuboid(f.p(sx * 1.14, 1.12, 0.36), vec3(0.3, 0.3, 0.19), f.yaw, STONE, 1.0);
    }
    // The face: brow, cheeks, chin.
    ball(mb, f.p(0.0, 1.62, 0.2), vec3(1.0, 1.02, 0.5), s, pale);
    ball(mb, f.p(0.0, 0.98, 0.26), vec3(0.62, 0.42, 0.4), s, pale);
    for sx in [-1.0f32, 1.0] {
        ball(mb, f.p(sx * 0.5, 1.4, 0.42), vec3(0.36, 0.3, 0.24), s.min(12), pale);
        // The closed eyes under the ridge of the brow.
        ball(mb, f.p(sx * 0.44, 1.84, 0.56), vec3(0.27, 0.115, 0.1), s.min(12), pale);
        let brow: Vec<(Vec3, f32)> =
            [(0.1f32, 2.02f32, 0.66f32), (0.42, 2.11, 0.64), (0.76, 2.04, 0.54), (0.92, 1.9, 0.4)]
                .into_iter()
                .map(|(x, y, z)| (f.p(sx * x, y, z), 0.065))
                .collect();
        sweep(mb, &brow, 6, STONE);
        let lid: Vec<(Vec3, f32)> =
            [(0.19f32, 1.83f32, 0.63f32), (0.44, 1.795, 0.668), (0.69, 1.83, 0.62)]
                .into_iter()
                .map(|(x, y, z)| (f.p(sx * x, y, z), 0.014))
                .collect();
        sweep(mb, &lid, 4, rgb(70, 68, 60));
        // The wings of the nose.
        ball(mb, f.p(sx * 0.16, 1.36, 0.74), vec3(0.11, 0.085, 0.12), 8, pale);
    }
    // The nose: a long ridge from the brow to a broad, rounded tip.
    ball(mb, f.p(0.0, 1.72, 0.66), vec3(0.085, 0.34, 0.16), s.min(12), pale);
    ball(mb, f.p(0.0, 1.5, 0.72), vec3(0.12, 0.2, 0.17), s.min(12), pale);
    ball(mb, f.p(0.0, 1.4, 0.8), vec3(0.125, 0.105, 0.13), s.min(12), pale);
    // A jewel of stone on the brow.
    ball(mb, f.p(0.0, 2.24, 0.62), vec3(0.1, 0.1, 0.07), 10, STONE);
    // The mouth: full lips, a dark line between.
    ball(mb, f.p(0.0, 1.085, 0.6), vec3(0.4, 0.075, 0.13), s.min(12), pale);
    ball(mb, f.p(0.0, 0.965, 0.6), vec3(0.32, 0.085, 0.13), s.min(12), pale);
    let line: Vec<(Vec3, f32)> =
        [(-0.38f32, 1.04f32, 0.6f32), (0.0, 1.022, 0.735), (0.38, 1.04, 0.6)]
            .into_iter()
            .map(|(x, y, z)| (f.p(x, y, z), 0.012))
            .collect();
    sweep(mb, &line, 4, rgb(60, 58, 52));
    mossy(mb, first, 0.75);
    // Glyphs across the band of the headdress and the collar.
    let dz = 0.006;
    f.panel(
        &mut p.glyphs,
        vec2(-1.05, 2.38),
        vec2(1.05, 2.62),
        0.6 + dz,
        (0.0, 0.0, 7.0, 0.2),
        WHITE,
    );
    f.panel(
        &mut p.glyphs,
        vec2(-1.15, 0.14),
        vec2(1.15, 0.5),
        0.6 + dz,
        (0.0, 0.25, 6.4, 0.5),
        WHITE,
    );
    // A sun of gold on the headdress, and offerings on the collar.
    let sun = f.p(0.0, 2.8, 0.505);
    disc_facing(&mut p.gold, sun, f.dir(0.0, 0.0, 1.0), 0.17, 16, GOLD);
    disc_facing(
        &mut p.gold,
        sun + f.dir(0.0, 0.0, 0.012),
        f.dir(0.0, 0.0, 1.0),
        0.09,
        12,
        tone(GOLD, 0.7),
    );
    let rays = if p.medium { 12 } else { 8 };
    for k in 0..rays {
        let a = k as f32 / rays as f32 * TAU;
        let d = f.dir(a.cos(), a.sin(), 0.0);
        let side = f.dir(-a.sin(), a.cos(), 0.0) * 0.03;
        let (lo, hi) =
            (sun + d * 0.17 + f.dir(0.0, 0.0, 0.004), sun + d * 0.27 + f.dir(0.0, 0.0, 0.004));
        face(&mut p.gold, [lo - side, lo + side, hi, hi], f.dir(0.0, 0.0, 1.0), GOLD, 1.0);
    }
    if p.medium {
        for (x, r) in [(-0.7f32, 0.11f32), (0.62, 0.09), (0.85, 0.06)] {
            p.gold.lathe(
                f.p(x, 0.64, 0.42),
                &[
                    (0.0, r * 0.5),
                    (0.015, r * 0.55),
                    (r * 0.5, r),
                    (r * 0.6, r * 1.05),
                    (r * 0.5, r * 0.9),
                ],
                10,
                GOLD,
            );
        }
        pot(p, f.p(-0.3, 0.64, 0.4), 0.22, tone(CLAY, 0.9));
    }
    // Roots down over it from the roof: one across an eye.
    let q = |x: f32, y: f32, z: f32| f.p(x, y, z);
    root(
        p,
        &[
            q(-1.05, 3.25, 0.3),
            q(-0.98, 2.95, 0.6),
            q(-0.86, 2.45, 0.7),
            q(-0.74, 2.1, 0.66),
            q(-0.7, 1.8, 0.64),
            q(-0.82, 1.3, 0.6),
            q(-1.0, 0.7, 0.68),
            q(-1.1, 0.3, 0.7),
            q(-1.3, 0.0, 0.95),
        ],
        0.075,
        0.04,
    );
    root(
        p,
        &[
            q(0.6, 3.25, 0.3),
            q(0.7, 2.9, 0.56),
            q(1.0, 2.4, 0.66),
            q(1.3, 1.7, 0.5),
            q(1.38, 0.9, 0.42),
            q(1.5, 0.0, 0.5),
        ],
        0.075,
        0.035,
    );
    if p.medium {
        root(
            p,
            &[q(-0.86, 2.45, 0.7), q(-0.3, 2.66, 0.62), q(0.3, 2.7, 0.6), q(0.7, 2.9, 0.56)],
            0.035,
            0.03,
        );
        root(
            p,
            &[
                q(-0.82, 1.3, 0.6),
                q(-0.7, 1.0, 0.56),
                q(-0.6, 0.66, 0.64),
                q(-0.6, 0.3, 0.68),
                q(-0.5, 0.0, 0.8),
            ],
            0.035,
            0.02,
        );
        root(p, &[q(1.0, 2.4, 0.66), q(0.86, 1.9, 0.62), q(0.95, 1.5, 0.5)], 0.03, 0.015);
        vine(p, q(-0.3, 3.2, 0.5), 0.8, 171);
        vine(p, q(1.15, 3.2, 0.45), 1.3, 173);
        fern(p, q(0.9, 3.1, 0.35), 0.45, 175);
        fern(p, q(-1.25, 0.66, 0.4), 0.4, 177);
    }
}

/// A stepped niche in the back wall, with its idol.
fn niche(p: &mut Parts, f: Frame) {
    // The dark of the recess, the sill, the jambs and the corbelled head.
    f.panel(
        &mut p.plain,
        vec2(-0.5, 0.6),
        vec2(0.5, 2.25),
        0.02,
        (0.0, 0.0, 1.0, 1.0),
        rgb(26, 26, 22),
    );
    f.block(&mut p.stone, vec3(0.0, 0.42, 0.25), vec3(1.5, 0.3, 0.5), STONE);
    for sx in [-1.0f32, 1.0] {
        f.block(&mut p.stone, vec3(sx * 0.6, 1.25, 0.14), vec3(0.3, 1.4, 0.28), STONE);
        f.block(
            &mut p.stone,
            vec3(sx * 0.42, 2.07, 0.16),
            vec3(0.66, 0.26, 0.32),
            tone(STONE, 0.92),
        );
    }
    f.block(&mut p.stone, vec3(0.0, 2.33, 0.18), vec3(1.3, 0.26, 0.36), STONE);
    f.block(&mut p.stone, vec3(0.0, 2.58, 0.15), vec3(0.8, 0.24, 0.3), tone(STONE, 0.9));
    let seat = Frame { o: f.p(0.0, 0.57, 0.26), yaw: f.yaw };
    idol(p, seat);
}

/// The doorway in the left wall: a corbelled arch on a dark passage, held
/// in the roots of a great tree.
fn doorway(p: &mut Parts, f: Frame) {
    let depth = 1.9;
    let dark = tone(STONE, 0.75);
    // The steps of the arch, each course reaching further over the way.
    for (k, half) in [0.52f32, 0.3].into_iter().enumerate() {
        let (lo, hi) = (2.0 + 0.38 * k as f32, 2.38 + 0.38 * k as f32);
        for sx in [-1.0f32, 1.0] {
            let c = vec3(sx * (0.75 + half) / 2.0, (lo + hi) / 2.0, -0.35);
            f.block(&mut p.stone, c, vec3(0.75 - half, hi - lo, 0.86), STONE);
        }
    }
    // The passage: its walls, its floor, the lintel and the far end.
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.75;
        face(
            &mut p.stone,
            [f.p(x, 0.0, 0.0), f.p(x, 0.0, -depth), f.p(x, 2.76, -depth), f.p(x, 2.76, 0.0)],
            f.dir(-sx, 0.0, 0.0),
            dark,
            1.0 / BLOCK_TILE,
        );
    }
    face(
        &mut p.stone,
        [
            f.p(-0.75, 0.0, 0.0),
            f.p(0.75, 0.0, 0.0),
            f.p(0.75, 0.0, -depth),
            f.p(-0.75, 0.0, -depth),
        ],
        Vec3::Y,
        tone(STONE, 0.6),
        1.0 / BLOCK_TILE,
    );
    face(
        &mut p.stone,
        [
            f.p(-0.75, 2.76, 0.0),
            f.p(0.75, 2.76, 0.0),
            f.p(0.75, 2.76, -depth),
            f.p(-0.75, 2.76, -depth),
        ],
        Vec3::NEG_Y,
        tone(STONE, 0.5),
        1.0 / BLOCK_TILE,
    );
    face(
        &mut p.stone,
        [
            f.p(-0.75, 0.0, -depth),
            f.p(0.75, 0.0, -depth),
            f.p(0.75, 2.76, -depth),
            f.p(-0.75, 2.76, -depth),
        ],
        f.dir(0.0, 0.0, 1.0),
        tone(STONE, 0.55),
        1.0 / BLOCK_TILE,
    );
    // Daylight from a turning of the passage, green through the leaves.
    f.panel(
        &mut p.view,
        vec2(-0.75, 0.0),
        vec2(-0.2, 1.9),
        -depth + 0.01,
        (0.44, 0.6, 0.5, 0.86),
        Color::new(0.5, 0.62, 0.5, 1.0),
    );
    // A threshold, and jambs standing proud of the wall.
    f.block(&mut p.stone, vec3(0.0, 0.05, 0.1), vec3(1.9, 0.1, 0.5), STONE_DARK);
    for sx in [-1.0f32, 1.0] {
        f.block(&mut p.stone, vec3(sx * 0.93, 1.0, 0.07), vec3(0.34, 2.0, 0.16), STONE);
    }
    f.block(&mut p.stone, vec3(0.0, 2.92, 0.08), vec3(2.3, 0.3, 0.18), STONE);
    // The roots: down both jambs and across the lintel, spreading on the
    // floor.
    let q = |x: f32, y: f32, z: f32| f.p(x, y, z);
    root(
        p,
        &[
            q(1.5, 3.25, 0.2),
            q(1.35, 2.95, 0.3),
            q(1.15, 2.4, 0.26),
            q(1.05, 1.6, 0.24),
            q(1.1, 0.8, 0.3),
            q(1.25, 0.25, 0.5),
            q(1.5, 0.04, 1.0),
            q(1.6, 0.0, 1.5),
        ],
        0.17,
        0.05,
    );
    root(
        p,
        &[
            q(1.9, 3.25, 0.14),
            q(1.85, 2.5, 0.2),
            q(1.7, 1.5, 0.18),
            q(1.8, 0.6, 0.24),
            q(2.1, 0.1, 0.5),
            q(2.5, 0.0, 0.9),
        ],
        0.13,
        0.04,
    );
    root(
        p,
        &[
            q(1.35, 2.95, 0.3),
            q(0.7, 2.74, 0.34),
            q(0.0, 2.6, 0.32),
            q(-0.7, 2.3, 0.3),
            q(-1.02, 1.6, 0.27),
            q(-1.1, 0.8, 0.28),
            q(-1.3, 0.2, 0.45),
            q(-1.7, 0.0, 0.8),
        ],
        0.11,
        0.04,
    );
    if p.medium {
        root(
            p,
            &[
                q(0.2, 3.25, 0.15),
                q(0.3, 2.9, 0.3),
                q(0.42, 2.3, 0.2),
                q(0.5, 1.5, 0.12),
                q(0.56, 0.7, 0.16),
                q(0.5, 0.0, 0.3),
            ],
            0.05,
            0.025,
        );
        root(
            p,
            &[q(1.05, 1.6, 0.24), q(0.84, 1.2, 0.2), q(0.8, 0.6, 0.22), q(0.9, 0.0, 0.42)],
            0.045,
            0.02,
        );
        root(p, &[q(1.15, 2.4, 0.26), q(1.5, 2.0, 0.16), q(1.7, 1.5, 0.18)], 0.05, 0.03);
        root(
            p,
            &[q(-0.7, 2.3, 0.3), q(-1.3, 2.5, 0.14), q(-1.9, 2.2, 0.1), q(-2.3, 1.5, 0.1)],
            0.045,
            0.02,
        );
        vine(p, q(-0.3, 2.62, 0.2), 0.7, 181);
        vine(p, q(0.25, 2.62, 0.22), 1.0, 183);
        fern(p, q(1.5, 3.15, 0.3), 0.5, 185);
        fern(p, q(-1.5, 0.02, 0.4), 0.5, 187);
    }
}

/// The fallen right wall: what is left of its courses, blocks on the
/// floor, and the jungle beyond.
fn breach(p: &mut Parts, f: Frame) {
    let half = GAP.3;
    // The ragged remains, a course lower from block to block.
    let stumps: &[(f32, f32, f32)] = &[
        (-2.3, -1.72, 2.3),
        (-1.72, -1.05, 1.5),
        (-1.05, -0.4, 0.86),
        (-0.4, 0.5, 0.52),
        (0.5, 1.16, 0.64),
        (1.16, 1.76, 1.14),
        (1.76, 2.3, 1.92),
    ];
    for (k, &(a, b, h)) in stumps.iter().enumerate() {
        let c = vec3((a + b) / 2.0, h / 2.0, -0.3 + 0.03 * (k % 3) as f32);
        f.block(&mut p.stone, c, vec3(b - a, h, 0.62), tone(STONE, 0.9 + 0.05 * (k % 3) as f32));
    }
    // The broken ends of the wall each side, its full thickness showing.
    for sx in [-1.0f32, 1.0] {
        f.block(
            &mut p.stone,
            vec3(sx * (half + 0.18), HEIGHT / 2.0 + 0.2, -0.3),
            vec3(0.36, HEIGHT + 0.4, 0.62),
            STONE,
        );
    }
    // Blocks where they fell.
    let fallen: &[(f32, f32, f32, Vec3)] = &[
        (-1.4, 0.75, 0.5, vec3(0.7, 0.44, 0.5)),
        (0.9, 0.6, -0.3, vec3(0.6, 0.4, 0.52)),
        (1.75, 1.2, 0.9, vec3(0.55, 0.36, 0.42)),
        (-0.2, 1.1, 1.2, vec3(0.5, 0.3, 0.4)),
        (-1.9, 0.5, 2.1, vec3(0.5, 0.36, 0.36)),
    ];
    let count = if p.medium { fallen.len() } else { 3 };
    for &(x, z, yaw, size) in fallen.iter().take(count) {
        block(&mut p.stone, f.p(x, size.y / 2.0 - 0.03, z), size, f.yaw + yaw, STONE);
    }
    // The ground outside, and the jungle's picture standing beyond it.
    let far = 3.2;
    let ground = rgb(58, 84, 40);
    let first = p.leaves.len();
    p.leaves.quad(
        [
            f.p(-8.0, -0.02, 0.0),
            f.p(8.0, -0.02, 0.0),
            f.p(8.0, -0.02, -far),
            f.p(-8.0, -0.02, -far),
        ],
        [Vec2::ZERO; 4],
        ground,
    );
    for v in &mut p.leaves.vertices[first..] {
        v.normal = vec4(0.0, 1.0, 0.0, 0.0);
    }
    // (The picture is as the wall sees it: mirrored for the room.)
    p.view.quad(
        [f.p(-8.0, -0.6, -far), f.p(8.0, -0.6, -far), f.p(8.0, 5.9, -far), f.p(-8.0, 5.9, -far)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );
    // Between the two: a great trunk with its roots and lianas, leaves.
    let q = |x: f32, y: f32, z: f32| f.p(x, y, z);
    root(
        p,
        &[
            q(1.5, 0.0, -1.5),
            q(1.45, 1.2, -1.45),
            q(1.55, 2.6, -1.5),
            q(1.4, 4.2, -1.4),
            q(1.5, 6.0, -1.5),
        ],
        0.34,
        0.26,
    );
    root(p, &[q(1.45, 1.0, -1.45), q(1.2, 0.4, -1.1), q(0.8, 0.0, -0.75)], 0.14, 0.06);
    root(p, &[q(1.45, 0.9, -1.45), q(1.9, 0.3, -1.2), q(2.4, 0.0, -0.9)], 0.13, 0.05);
    if p.medium {
        root(
            p,
            &[q(-2.0, 0.0, -2.2), q(-1.9, 2.0, -2.15), q(-2.05, 4.0, -2.2), q(-2.0, 6.0, -2.2)],
            0.2,
            0.16,
        );
        let liana: Vec<(Vec3, f32)> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                (q(-1.9 + 3.3 * t, 3.9 - 5.2 * t * (1.0 - t), -2.1 + 0.6 * t), 0.022)
            })
            .collect();
        sweep(&mut p.plain, &liana, 4, rgb(70, 74, 40));
        for (k, (x, z, n, len)) in [
            (-0.6f32, -0.9f32, 7u32, 1.2f32),
            (0.4, -1.6, 6, 1.0),
            (-1.4, -1.3, 6, 0.9),
            (2.3, -1.9, 6, 1.1),
        ]
        .into_iter()
        .enumerate()
        {
            plant(p, q(x, 0.0, z), n, len, 191 + k as u32);
        }
        fern(p, q(-0.8, 0.52, -0.25), 0.4, 197);
        fern(p, q(1.45, 1.14, -0.25), 0.36, 199);
        vine(p, q(-2.25, 3.0, 0.02), 1.4, 201);
        vine(p, q(2.25, 3.1, 0.04), 1.0, 203);
    } else {
        plant(p, q(-0.6, 0.0, -0.9), 6, 1.2, 191);
    }
}

/// The waterfall and its basin against the front wall.
fn waterfall(p: &mut Parts, f: Frame) {
    let (hw, deep, rim) = (1.05f32, 1.0f32, 0.46f32);
    // The basin: three walls of stone against the wall, the water in it.
    f.block(&mut p.stone, vec3(0.0, rim / 2.0, deep - 0.11), vec3(2.0 * hw, rim, 0.22), STONE);
    for sx in [-1.0f32, 1.0] {
        f.block(
            &mut p.stone,
            vec3(sx * (hw - 0.11), rim / 2.0, deep / 2.0 - 0.11),
            vec3(0.22, rim, deep - 0.22),
            STONE,
        );
        f.block(
            &mut p.stone,
            vec3(sx * (hw - 0.05), rim + 0.06, deep - 0.07),
            vec3(0.34, 0.16, 0.34),
            tone(STONE, 0.9),
        );
    }
    let level = rim - 0.09;
    let (nx, nz) = if p.detailed { (5, 3) } else { (2, 1) };
    // (Living water has its own, finer sheet.)
    p.water.grid(
        f.p(-hw + 0.2, level, deep - 0.2),
        f.dir(2.0 * hw - 0.4, 0.0, 0.0),
        f.dir(0.0, 0.0, -(deep - 0.2)),
        nx,
        nz,
        rgb(40, 110, 96),
        1.0,
    );
    // Lily pads, one in flower.
    let pads: &[(f32, f32, f32)] = &[
        (-0.5, 0.55, 0.13),
        (0.45, 0.62, 0.11),
        (0.62, 0.3, 0.08),
        (-0.25, 0.3, 0.09),
        (0.1, 0.66, 0.07),
    ];
    for (k, &(x, z, r)) in pads.iter().take(if p.medium { 5 } else { 3 }).enumerate() {
        let c = f.p(x, level + 0.004, z);
        let first = p.leaves.len();
        p.leaves.disc(c, r, 9, tone(LEAF, 1.0 + 0.2 * k as f32));
        // (A notch: the first slice is taken out.)
        p.leaves.indices.truncate(p.leaves.indices.len() - 3);
        let _ = first;
        if k == 0 {
            for j in 0..6 {
                let a = j as f32 / 6.0 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let side = vec3(-a.sin(), 0.0, a.cos()) * 0.018;
                let (lo, hi) = (c + Vec3::Y * 0.01, c + d * 0.055 + Vec3::Y * 0.05);
                p.fire.quad([lo - side, lo + side, hi, hi], [Vec2::ZERO; 4], rgb(250, 190, 214));
            }
            p.fire.disc(c + Vec3::Y * 0.03, 0.014, 6, rgb(255, 220, 90));
        }
    }
    // The broken ledge the water runs off, high in the wall.
    f.block(&mut p.stone, vec3(0.0, HEIGHT + 0.12, 0.22), vec3(0.9, 0.3, 0.5), STONE_DARK);
    f.block(&mut p.stone, vec3(0.5, HEIGHT - 0.2, 0.14), vec3(0.5, 0.3, 0.3), STONE);
    // The water falling: thin sheets, thicker in the middle, and the foam
    // where it strikes.
    // The wall behind runs dark with wet, and green.
    let wet = Color::new(0.06, 0.16, 0.08, 0.5);
    f.panel(&mut p.veil, vec2(-0.55, rim), vec2(0.55, HEIGHT), 0.008, (0.0, 0.0, 1.0, 1.0), wet);
    // (Each sheet is clear at its edges and white down its middle.)
    let fall = |mb: &mut MeshBuilder, x0: f32, x1: f32, z: f32, alpha: f32| {
        let n = f.dir(0.0, 0.0, 1.0);
        let top = HEIGHT + 0.26;
        let steps = 5;
        let first = mb.len() as u16;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let y = top + (level - top) * t;
            // It spreads and thins as it drops, and wavers.
            let grow = 1.0 + 0.35 * t;
            let mid = (x0 + x1) / 2.0 + 0.012 * (t * 9.0 + x0 * 30.0).sin();
            let a = alpha * (1.0 - 0.3 * t);
            let out = z + 0.06 * t * t;
            for (x, a) in [(x0, 0.0), ((x0 + x1) / 2.0, a), (x1, 0.0)] {
                let c = Color::new(0.86, 0.97, 0.98, a);
                mb.push(f.p(mid + (x - (x0 + x1) / 2.0) * grow, y, out), Vec2::ZERO, n, c);
            }
        }
        for k in 0..steps as u16 {
            let i = first + k * 3;
            mb.indices.extend_from_slice(&[i, i + 1, i + 4, i, i + 4, i + 3]);
            mb.indices.extend_from_slice(&[i + 1, i + 2, i + 5, i + 1, i + 5, i + 4]);
        }
    };
    if p.alive {
        let bright = vec3(0.9, 1.0, 0.97);
        for (x, z, w0, w1, broken) in [
            (0.0f32, 0.43f32, 0.5f32, 0.7f32, 0.45f32),
            (-0.07, 0.46, 0.3, 0.42, 0.25),
            (0.12, 0.485, 0.2, 0.3, 0.6),
            (-0.3, 0.42, 0.1, 0.16, 0.8),
        ] {
            let top = HEIGHT + 0.26;
            let path: Vec<(Vec3, f32)> = (0..=10)
                .map(|k| {
                    let t = k as f32 / 10.0;
                    (f.p(x, top + (level - top) * t, z + 0.08 * t * t), w0 + (w1 - w0) * t)
                })
                .collect();
            p.falls.push(living::stream(&path, f.dir(1.0, 0.0, 0.0), broken, bright));
        }
        let lands: Vec<Vec3> = (0..14)
            .map(|k| f.p(-0.32 + 0.05 * k as f32, level, 0.5 + 0.02 * (k % 3) as f32))
            .collect();
        p.falls.push(living::spray(&lands, if p.detailed { 26 } else { 14 }, 1.5));
        // Mist over the basin.
        let mist = Motes {
            motion: 1.0,
            velocity: f.dir(0.0, 0.0, 0.07) + Vec3::Y * 0.1,
            life: 5.0,
            swirl: 0.3,
            rate: 0.4,
            growth: 1.6,
            ..Motes::DRIFT
        };
        let pale = [Color::new(0.8, 1.0, 0.94, 0.045)];
        p.falls.push(living::motes_from(mist, &lands, 3, (0.16, 0.3), &pale));
    } else {
        fall(&mut p.veil, -0.24, 0.22, 0.44, 0.5);
        fall(&mut p.veil, -0.15, 0.02, 0.455, 0.75);
    }
    if p.medium && !p.alive {
        fall(&mut p.veil, 0.02, 0.17, 0.46, 0.7);
        fall(&mut p.veil, -0.07, 0.06, 0.47, 0.6);
        fall(&mut p.veil, -0.34, -0.22, 0.43, 0.5);
    }
    let foam = f.p(0.0, level + 0.006, 0.5);
    p.veil.disc(foam, 0.26, 12, Color::new(0.9, 1.0, 1.0, 0.3));
    p.veil.disc(foam + Vec3::Y * 0.004, 0.13, 10, Color::new(1.0, 1.0, 1.0, 0.5));
    p.halos.push((f.p(0.0, level + 0.2, 0.5), 0.5, Color::new(0.8, 1.0, 0.95, 0.22)));
    if p.medium {
        fern(p, f.p(-0.95, rim + 0.12, 0.9), 0.4, 211);
        fern(p, f.p(0.5, HEIGHT - 0.06, 0.2), 0.45, 213);
        plant(p, f.p(1.25, 0.0, 0.35), 6, 0.8, 215);
    }
}

/// The explorer's camp in the corner by the fallen wall: a canvas chair, a
/// crate with a lantern, a rolled map and a pith helmet, a pack.
fn camp(p: &mut Parts, lantern: Vec3) {
    let wood = rgb(150, 108, 62);
    // The crate, of boards with battens, and what stands on it.
    let top = lantern.y - 0.07;
    let c = vec3(lantern.x + 0.12, top / 2.0, lantern.z);
    p.plain.cuboid(c, vec3(0.7, top, 0.5), 0.25, wood, 1.0);
    if p.medium {
        for (dx, dz) in [(-0.3f32, 0.0f32), (0.3, 0.0)] {
            let rot = Quat::from_rotation_y(0.25);
            for s in [-1.0f32, 1.0] {
                let at = c + rot * vec3(dx, 0.0, dz + s * 0.255);
                p.plain.cuboid(at, vec3(0.07, top + 0.004, 0.02), 0.25, tone(wood, 0.72), 1.0);
            }
        }
    }
    // The lantern: a tank, a glowing glass, a cap, a wire handle.
    let base = lantern - Vec3::Y * 0.07;
    let metal = rgb(40, 84, 60);
    p.plain.lathe(base, &[(0.0, 0.07), (0.035, 0.075), (0.05, 0.045), (0.06, 0.045)], 10, metal);
    p.fire.lathe(
        base,
        &[(0.06, 0.04), (0.11, 0.06), (0.17, 0.038)],
        10,
        Color::new(1.0, 0.82, 0.46, 1.0),
    );
    p.plain.lathe(base, &[(0.17, 0.045), (0.2, 0.03), (0.215, 0.036), (0.23, 0.0)], 10, metal);
    let handle: Vec<(Vec3, f32)> = (0..=6)
        .map(|k| {
            let a = k as f32 / 6.0 * PI;
            (base + vec3(0.075 * a.cos(), 0.11 + 0.17 * a.sin(), 0.0), 0.004)
        })
        .collect();
    sweep(&mut p.plain, &handle, 3, rgb(30, 30, 30));
    p.halos.push((lantern + Vec3::Y * 0.04, 0.3, Color::new(1.0, 0.72, 0.36, 0.5)));
    // The helmet and the rolled map.
    let hat = vec3(lantern.x + 0.3, top, lantern.z - 0.06);
    p.plain.lathe(
        hat,
        &[
            (0.0, 0.17),
            (0.012, 0.165),
            (0.02, 0.105),
            (0.06, 0.1),
            (0.105, 0.08),
            (0.135, 0.045),
            (0.148, 0.0),
        ],
        p.segs.min(12),
        rgb(196, 176, 126),
    );
    p.plain.lathe(hat, &[(0.022, 0.108), (0.045, 0.104)], p.segs.min(12), rgb(90, 60, 36));
    if p.medium {
        let (a, b) = (
            vec3(lantern.x - 0.05, top + 0.03, lantern.z + 0.2),
            vec3(lantern.x + 0.38, top + 0.03, lantern.z + 0.14),
        );
        tube(&mut p.plain, a, b, 0.028, 8, rgb(226, 208, 164));
        disc_facing(&mut p.plain, b, (b - a).normalize(), 0.028, 8, rgb(190, 170, 126));
        tube(&mut p.plain, a.lerp(b, 0.45), a.lerp(b, 0.55), 0.03, 6, rgb(150, 40, 30));
    }
    // The canvas chair: two crossed frames, a seat and a back slung between.
    let f = Frame { o: vec3(lantern.x - 0.55, 0.0, lantern.z - 0.6), yaw: -2.2 };
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.26;
        tube(&mut p.plain, f.p(x, 0.0, -0.22), f.p(x, 0.5, 0.22), 0.016, 4, wood);
        tube(&mut p.plain, f.p(x, 0.0, 0.22), f.p(x, 0.92, -0.28), 0.016, 4, wood);
        tube(&mut p.plain, f.p(x, 0.56, -0.26), f.p(x, 0.6, 0.24), 0.014, 4, wood);
    }
    for (y, z) in [(0.02f32, -0.22f32), (0.02, 0.22)] {
        tube(&mut p.plain, f.p(-0.26, y, z), f.p(0.26, y, z), 0.014, 4, wood);
    }
    let cloth = |mb: &mut MeshBuilder, pts: [Vec3; 4], out: Vec3| {
        let first = mb.len();
        mb.quad(pts, [Vec2::ZERO; 4], CANVAS);
        for v in &mut mb.vertices[first..] {
            v.normal = out.extend(0.0);
        }
    };
    let (sag, up) = (f.p(0.0, 0.4, 0.0) - f.p(0.0, 0.46, 0.0), Vec3::Y);
    for (a, b) in [(-0.22f32, 0.0f32), (0.0, 0.22)] {
        let dip = |z: f32| if z == 0.0 { sag } else { Vec3::ZERO };
        cloth(
            &mut p.plain,
            [
                f.p(-0.26, 0.46, b) + dip(b),
                f.p(0.26, 0.46, b) + dip(b),
                f.p(0.26, 0.46, a) + dip(a),
                f.p(-0.26, 0.46, a) + dip(a),
            ],
            up,
        );
    }
    cloth(
        &mut p.plain,
        [
            f.p(-0.26, 0.62, -0.13),
            f.p(0.26, 0.62, -0.13),
            f.p(0.26, 0.9, -0.27),
            f.p(-0.26, 0.9, -0.27),
        ],
        f.dir(0.0, 0.4, 1.0).normalize(),
    );
    // A pick and a spade leaning in the corner.
    if p.medium {
        let iron = rgb(70, 72, 76);
        let foot = vec3(HX - 0.5, 0.0, HZ - 0.28);
        let head = foot + vec3(0.32, 1.05, 0.2);
        tube(&mut p.plain, foot, head, 0.016, 5, wood);
        let cross: Vec<(Vec3, f32)> = [
            (-0.24f32, -0.07f32, 0.006f32),
            (-0.1, 0.0, 0.016),
            (0.1, 0.0, 0.016),
            (0.24, -0.07, 0.006),
        ]
        .into_iter()
        .map(|(dz, dy, r)| (head + vec3(0.0, dy - 0.03, dz - 0.1), r))
        .collect();
        sweep(&mut p.plain, &cross, 4, iron);
        let foot = vec3(HX - 0.9, 0.0, HZ - 0.2);
        let grip = foot + vec3(0.1, 1.1, 0.12);
        tube(&mut p.plain, foot + (grip - foot) * 0.25, grip, 0.015, 5, wood);
        let first = p.plain.len();
        p.plain.quad(
            [
                foot + vec3(-0.09, 0.0, 0.0),
                foot + vec3(0.09, 0.0, 0.0),
                foot + vec3(0.11, 0.28, 0.03),
                foot + vec3(-0.07, 0.28, 0.03),
            ],
            [Vec2::ZERO; 4],
            iron,
        );
        for v in &mut p.plain.vertices[first..] {
            v.normal = vec4(0.0, 0.3, -1.0, 0.0);
        }
        // A coil of rope on the floor.
        for k in 0..3 {
            let c = vec3(lantern.x - 0.2, 0.025 + 0.04 * k as f32, lantern.z + 0.5);
            let pts: Vec<(Vec3, f32)> = (0..=10)
                .map(|j| {
                    let a = j as f32 / 10.0 * TAU;
                    (c + vec3(a.cos(), 0.0, a.sin()) * (0.17 - 0.012 * k as f32), 0.022)
                })
                .collect();
            sweep(&mut p.plain, &pts, 4, rgb(170, 140, 90));
        }
    }
    // A pack and a bedroll against the wall.
    if p.medium {
        let at = vec3(lantern.x + 0.5, 0.0, lantern.z + 0.42);
        ball(&mut p.plain, at + Vec3::Y * 0.2, vec3(0.2, 0.23, 0.15), 8, rgb(110, 104, 60));
        p.plain.cuboid(
            at + vec3(0.0, 0.3, -0.12),
            vec3(0.24, 0.16, 0.06),
            0.0,
            rgb(92, 84, 46),
            1.0,
        );
        let (a, b) = (at + vec3(-0.75, 0.1, 0.1), at + vec3(-0.25, 0.1, 0.14));
        tube(&mut p.plain, a, b, 0.1, 8, rgb(150, 60, 44));
        disc_facing(&mut p.plain, a, (a - b).normalize(), 0.1, 8, rgb(200, 180, 140));
        disc_facing(&mut p.plain, b, (b - a).normalize(), 0.1, 8, rgb(200, 180, 140));
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three woven bamboo shades on a bamboo pole
/// slung from the roof on ropes, jade charms between them.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 24 } else { 14 };
    let rim = 0.17;
    let straw = rgb(206, 170, 96);
    let bamboo = rgb(176, 160, 84);
    let rope = rgb(120, 96, 60);
    let mut shades = MeshBuilder::default();
    let mut cane = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let pole_y = LAMP_Y + 0.36;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // A wide cone of woven cane: darker bands where the weave is bound.
        let profile = [
            (0.0, rim),
            (0.012, rim * 0.99),
            (0.04, 0.142),
            (0.075, 0.105),
            (0.11, 0.066),
            (0.14, 0.032),
            (0.158, 0.012),
        ];
        let first = shades.len();
        shades.lathe(at, &profile, segs, straw);
        for (k, v) in shades.vertices[first..].iter_mut().enumerate() {
            let (ring, spoke) = (k % profile.len(), k / profile.len());
            let dim = if ring == 0 || ring == 3 {
                0.62
            } else if spoke % 2 == 0 {
                0.9
            } else {
                1.0
            };
            for c in v.color.iter_mut().take(3) {
                *c = (*c as f32 * dim) as u8;
            }
        }
        glow.lathe(at, &[(0.003, rim * 0.96), (0.08, rim * 0.6)], segs, rgb(255, 232, 170));
        glow.disc(at + Vec3::Y * 0.045, 0.035, 12, rgb(255, 250, 230));
        // The rope up to the pole, knotted round it.
        tube(&mut cane, at + Vec3::Y * 0.15, vec3(x, pole_y, 0.0), 0.006, 5, rope);
        cane.lathe(
            vec3(x, pole_y - 0.035, 0.0),
            &[(0.0, 0.02), (0.02, 0.04), (0.05, 0.04), (0.07, 0.02)],
            8,
            rope,
        );
    }
    // The pole: lengths of bamboo between its knots.
    let end = 0.74 + grow;
    let joints = 7;
    for k in 0..joints {
        let (x0, x1) = (
            -end + 2.0 * end * k as f32 / joints as f32,
            -end + 2.0 * end * (k + 1) as f32 / joints as f32,
        );
        let c = if k % 2 == 0 { bamboo } else { rgb(160, 150, 76) };
        sweep(
            &mut cane,
            &[
                (vec3(x0, pole_y, 0.0), 0.028),
                (vec3(x0 + 0.02, pole_y, 0.0), 0.024),
                (vec3(x1 - 0.02, pole_y, 0.0), 0.024),
                (vec3(x1, pole_y, 0.0), 0.028),
            ],
            8,
            c,
        );
    }
    for s in [-1.0f32, 1.0] {
        disc_facing(&mut cane, vec3(s * end, pole_y, 0.0), Vec3::X * s, 0.028, 8, rgb(90, 80, 40));
        // The ropes to the roof.
        let x = s * (reach * 0.5 + 0.12);
        tube(&mut cane, vec3(x, pole_y, 0.0), vec3(x, HEIGHT, 0.0), 0.007, 5, rope);
        cane.lathe(
            vec3(x, pole_y - 0.035, 0.0),
            &[(0.0, 0.02), (0.02, 0.042), (0.05, 0.042), (0.07, 0.02)],
            8,
            rope,
        );
        if quality >= Quality::Medium {
            // A charm of jade on a cord, and a sprig of leaves.
            let c = vec3(s * reach * 0.5, pole_y - 0.2, 0.0);
            tube(&mut cane, vec3(c.x, pole_y, 0.0), c, 0.003, 4, rope);
            disc_facing(&mut cane, c - Vec3::Y * 0.035, Vec3::Z, 0.04, 10, rgb(70, 170, 120));
            disc_facing(&mut cane, c - Vec3::Y * 0.035, Vec3::NEG_Z, 0.04, 10, rgb(70, 170, 120));
            for k in 0..3 {
                let a = k as f32 * 0.8 - 0.8;
                let base = vec3(s * (end - 0.1), pole_y + 0.02, 0.0);
                blade(
                    &mut cane,
                    base,
                    vec3(s * a.cos(), 0.0, a.sin()),
                    (0.2, 0.07, 0.1),
                    rgb(70, 140, 50),
                );
            }
        }
    }
    kit.add(shades, None, Surface::lit(0.15, 12.0, 0.1, 0.0), Layer::Lamp);
    kit.add(cane, None, Surface::lit(0.3, 24.0, 0.08, 0.1), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The picture in the shop ---------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    let (x0, y0, w, h) = (wall.x, wall.y, wall.w, wall.h);
    // The jungle through the fallen wall: sky, a far pyramid, tree tops.
    let gap = Rect::new(x0 + w * 0.6, y0, w * 0.4, h);
    gradient(gap, rgb(150, 200, 230), rgb(246, 240, 196), 5);
    let (px, top) = (gap.x + gap.w * 0.42, y0 + h * 0.2);
    for k in 0..5 {
        let half = gap.w * (0.05 + 0.045 * k as f32);
        let y = top + h * 0.09 * k as f32;
        draw_rectangle(
            px - half,
            y,
            2.0 * half,
            h * 0.09 + 0.5,
            rgb(170 - 6 * k as u8, 180 - 6 * k as u8, 160 - 6 * k as u8),
        );
    }
    draw_rectangle(px - gap.w * 0.03, top - h * 0.07, gap.w * 0.06, h * 0.07, rgb(180, 186, 166));
    for k in 0..9 {
        let x = gap.x + gap.w * k as f32 / 8.0;
        draw_circle(x, y0 + h * 0.74, gap.w * 0.1, rgb(96, 150, 90));
    }
    for k in 0..8 {
        let x = gap.x + gap.w * (k as f32 + 0.5) / 8.0;
        draw_circle(x, y0 + h * 0.9, gap.w * 0.11, rgb(36, 92, 44));
    }
    draw_rectangle(gap.x + gap.w * 0.78, y0, gap.w * 0.09, h, rgb(52, 38, 26));
    draw_line(gap.x, y0 + h * 0.1, gap.x + gap.w * 0.8, y0 + h * 0.34, 1.0, rgb(40, 56, 26));
    // The walls of mossy blocks.
    let stone = Rect::new(x0, y0, w * 0.6, h);
    gradient(stone, rgb(118, 116, 100), rgb(84, 92, 70), 5);
    let rows = 5;
    for r in 0..rows {
        let y = y0 + h * r as f32 / rows as f32;
        draw_line(x0, y, x0 + stone.w, y, 1.0, rgba(30, 32, 24, 0.8));
        let n = 4 + r % 2;
        for k in 0..n {
            let x = x0 + stone.w * (k as f32 + 0.5 * (r % 2) as f32) / n as f32;
            draw_line(x, y, x, y + h / rows as f32, 1.0, rgba(30, 32, 24, 0.8));
            if (k + r) % 3 == 0 {
                draw_ellipse(x + 3.0, y + 1.5, 5.0, 2.0, rgba(70, 120, 40, 0.8));
            }
        }
    }
    // The broken edge of the wall, in steps down to the floor.
    for (k, fy) in [0.0f32, 0.3, 0.55, 0.78].into_iter().enumerate() {
        let x = gap.x + gap.w * 0.07 * k as f32;
        draw_rectangle(
            x - 1.0,
            y0 + h * fy,
            gap.w * 0.075,
            h * (1.0 - fy),
            rgb(104 - 8 * k as u8, 104 - 6 * k as u8, 88 - 6 * k as u8),
        );
    }
    // The great face: a headdress, closed eyes, a nose, a mouth.
    let (cx, cy, fw) = (x0 + w * 0.26, y0 + h * 0.56, w * 0.2);
    draw_rectangle(cx - fw * 0.62, y0 + h * 0.1, fw * 1.24, h * 0.9, rgb(96, 96, 82));
    draw_rectangle(cx - fw * 0.56, y0 + h * 0.14, fw * 1.12, h * 0.13, rgb(150, 146, 124));
    draw_rectangle(cx - fw * 0.4, y0 + h * 0.05, fw * 0.8, h * 0.1, rgb(136, 134, 114));
    draw_ellipse(cx, cy, fw * 0.5, h * 0.33, rgb(158, 154, 132));
    for s in [-1.0f32, 1.0] {
        draw_rectangle(cx + s * fw * 0.56 - 2.0, cy - h * 0.16, 4.0, h * 0.34, rgb(132, 130, 110));
        draw_line(
            cx + s * fw * 0.08,
            cy - h * 0.12,
            cx + s * fw * 0.38,
            cy - h * 0.13,
            2.0,
            rgb(98, 96, 82),
        );
        draw_line(
            cx + s * fw * 0.12,
            cy - h * 0.06,
            cx + s * fw * 0.34,
            cy - h * 0.06,
            1.2,
            rgb(60, 60, 52),
        );
    }
    quad(
        vec2(cx - 1.5, cy - h * 0.1),
        vec2(cx + 1.5, cy - h * 0.1),
        vec2(cx + fw * 0.1, cy + h * 0.08),
        vec2(cx - fw * 0.1, cy + h * 0.08),
        rgb(176, 172, 148),
    );
    draw_ellipse(cx, cy + h * 0.17, fw * 0.2, h * 0.03, rgb(112, 108, 92));
    // Roots over it, and moss.
    draw_line(cx - fw * 0.5, y0, cx - fw * 0.2, cy - h * 0.1, 2.5, rgb(74, 54, 36));
    draw_line(cx - fw * 0.2, cy - h * 0.1, cx - fw * 0.46, y0 + h, 2.0, rgb(74, 54, 36));
    draw_line(cx + fw * 0.4, y0, cx + fw * 0.66, y0 + h, 2.0, rgb(84, 62, 40));
    draw_ellipse(cx + fw * 0.3, y0 + h * 0.09, fw * 0.2, 2.5, rgba(80, 130, 46, 0.9));
    // A brazier by it, and the waterfall at the left.
    let bx = x0 + w * 0.47;
    draw_rectangle(bx - 1.5, y0 + h * 0.78, 3.0, h * 0.22, rgb(110, 108, 94));
    draw_ellipse(bx, y0 + h * 0.78, 6.0, 2.5, rgb(126, 122, 106));
    draw_triangle(
        vec2(bx - 4.0, y0 + h * 0.77),
        vec2(bx + 4.0, y0 + h * 0.77),
        vec2(bx, y0 + h * 0.58),
        rgb(255, 150, 40),
    );
    draw_triangle(
        vec2(bx - 2.0, y0 + h * 0.77),
        vec2(bx + 2.0, y0 + h * 0.77),
        vec2(bx, y0 + h * 0.66),
        rgb(255, 226, 120),
    );
    let fx = x0 + w * 0.06;
    draw_rectangle(fx - 2.0, y0, 4.0, h * 0.9, rgba(214, 240, 244, 0.85));
    draw_ellipse(fx, y0 + h * 0.92, 10.0, 3.5, rgb(52, 120, 108));
    draw_ellipse(fx, y0 + h * 0.9, 5.0, 2.0, rgba(240, 255, 255, 0.9));
    // Flagstones, a shaft of sun across them.
    gradient(floor, rgb(110, 108, 90), rgb(70, 72, 58), 4);
    for k in 1..4 {
        let y = floor.y + floor.h * k as f32 / 4.0;
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(50, 80, 34, 0.8));
    }
    for k in 0..9 {
        let x = floor.x + floor.w * k as f32 / 8.0;
        let y = floor.y + floor.h * (k % 4) as f32 / 4.0;
        draw_line(x, y, x - 3.0, y + floor.h / 4.0, 1.0, rgba(50, 80, 34, 0.8));
    }
    quad(
        vec2(gap.x + gap.w * 0.3, y0),
        vec2(gap.x + gap.w * 0.62, y0),
        vec2(gap.x + gap.w * 0.2, floor.y + floor.h),
        vec2(gap.x - gap.w * 0.25, floor.y + floor.h),
        rgba(255, 244, 180, 0.2),
    );
    // Great leaves in the corners.
    for (lx, s) in [(x0 + 4.0, 1.0f32), (x0 + w - 4.0, -1.0)] {
        for k in 0..4 {
            let a = 0.5 + k as f32 * 0.42;
            let tip = vec2(lx + s * 16.0 * a.cos(), floor.y + 4.0 - 16.0 * a.sin());
            draw_triangle(
                vec2(lx - 2.0, floor.y + 5.0),
                vec2(lx + 2.0, floor.y + 5.0),
                tip,
                rgb(40 + 14 * k as u8, 120 + 10 * k as u8, 44),
            );
        }
    }
    // The lamp: woven shades on a bamboo pole.
    let bar = y0 + h * 0.2;
    draw_line(
        table_c.x - table_w * 0.3,
        bar,
        table_c.x + table_w * 0.3,
        bar,
        2.0,
        rgb(176, 160, 84),
    );
    shades(vec2(table_c.x, y0 + h * 0.34), table_w, rgb(206, 170, 96), bar);
}
