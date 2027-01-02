//! Old West saloon: weathered plank walls, batwing doors on the desert at
//! dusk, a long bar with its brass rail and a great mirror, an upright
//! piano, a pot-belly stove, card tables in the corners, oil lamps on the
//! walls and a wagon-wheel chandelier over the table.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, Wall, add_glow, backdrop, bottles, cell, floor_and_ceiling,
    lamp_xs, light, pool, rgb, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::{both, wall_box, wall_with_holes, window_frame};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect). The boards are dry and dusty.
pub const MIRROR_FADE: f32 = 0.0;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.12, 0.075, 0.05)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.82, 0.56, 1.0))
}

/// The height of the dado rail: darker boards below it.
const DADO: f32 = 0.95;
/// The windows' sill and head.
const SILL: f32 = 0.9;
const HEAD: f32 = 2.3;
/// The top of the doorway.
const DOOR: f32 = 2.3;
/// Where the horizon of the desert outside is, from the top of its picture.
const HORIZON: f32 = 0.56;
/// The oil lamps on the walls: (wall, metres along it).
const WALL_LAMPS: [(usize, f32); 8] = [
    (0, HX - 3.62),
    (0, HX + 3.62),
    (1, HX - 1.6),
    (1, HX + 1.6),
    (2, HZ - 1.9),
    (2, HZ + 1.9),
    (3, HZ - 1.3),
    (3, HZ + 1.3),
];
/// The height of the wall lamps' flames.
const LAMP_H: f32 = 1.95;

// --- Textures ------------------------------------------------------------------

/// Weathered boards standing side by side (6 a tile): streaky grain, knots,
/// dark gaps, nail heads, patches bleached grey by the sun. Tileable.
fn boards() -> Pixels {
    image(256, |u, v| {
        let n = 6.0;
        let b = (u * n).floor();
        let within = u * n - b;
        let id = b as i32;
        let tone = (hash(id, 1, 301) - 0.5) * 0.32;
        // Long streaks running up each board, broken by a slow figure.
        let x = within * 22.0 + b * 31.0;
        let warp = fbm(u * 4.0, v * 4.0, 4, 303, 3) - 0.5;
        let streak = noise(x + warp * 5.0, 0.0, 256, 305) * 0.65
            + noise(x * 3.0 + warp * 9.0, 0.0, 256, 307) * 0.35;
        let blotch = fbm(u * 3.0 + b * 0.7, v * 2.0, 2, 309, 3) - 0.5;
        let mut t = 0.4 + tone + (streak - 0.5) * 0.5 + blotch * 0.3;
        // A knot on some boards: rings round a dark heart.
        let kv = hash(id, 2, 311);
        if hash(id, 3, 313) > 0.45 {
            let (dx, dy) = ((within - 0.5) * 0.9, (v - kv + 0.5).rem_euclid(1.0) - 0.5);
            let d = (dx * dx + dy * dy * 9.0).sqrt();
            if d < 0.16 {
                t += (1.0 - d / 0.16) * (0.35 + 0.25 * (d * 90.0).sin());
            }
        }
        // The gap between two boards and the shadow of its edge.
        if within < 0.035 {
            t = 1.35;
        } else if within < 0.08 || within > 0.97 {
            t += 0.22;
        }
        // Two rows of nail heads.
        for row in [0.07f32, 0.57] {
            for side in [0.22f32, 0.8] {
                let d = ((within - side) * 0.166).hypot(v - row);
                if d < 0.006 {
                    t = 1.2;
                }
            }
        }
        let c = tx::mix([0.66, 0.47, 0.30], [0.19, 0.11, 0.065], t);
        // Bleached, grey patches.
        let grey = tx::smooth(0.5, 0.8, fbm(u * 5.0, v * 5.0, 5, 317, 3)) * 0.45;
        let l = (c[0] + c[1] + c[2]) / 3.0;
        tx::to8(tx::mix(c, [l * 1.05, l * 1.0, l * 0.92], grey))
    })
}

/// The floor: wide, worn boards lying along `u` (8 a tile), paler where
/// boots have scuffed them, dirt in the gaps. Tileable.
fn floorboards() -> Pixels {
    image(512, |u, v| {
        let n = 8.0;
        let b = (v * n).floor();
        let within = v * n - b;
        // Each row of boards starts somewhere else along its length.
        let along = (u + hash(b as i32, 3, 321)).fract() * 2.0;
        let board = along.floor();
        let x = along - board;
        let id = b as i32 * 7 + board as i32;
        let tone = (hash(id, 0, 323) - 0.5) * 0.3;
        let y = within * 26.0 + b * 37.0;
        let warp = fbm(u * 6.0, v * 6.0, 6, 325, 3) - 0.5;
        let streak = noise(0.0, y + warp * 4.0, 512, 327) * 0.6
            + noise(0.0, y * 3.0 + warp * 8.0, 512, 329) * 0.4;
        let mut t = 0.42 + tone + (streak - 0.5) * 0.5;
        // Scuffs: pale, dusty patches.
        let wear = fbm(u * 4.0, v * 4.0, 4, 331, 4);
        t -= tx::smooth(0.5, 0.75, wear) * 0.22;
        t += tx::smooth(0.42, 0.2, wear) * 0.12;
        if !(0.03..=0.975).contains(&within) {
            t = 1.3;
        } else if within < 0.07 {
            t += 0.2;
        }
        if !(0.004..=0.996).contains(&x) {
            t = 1.2;
        }
        // Nails at the boards' ends.
        if (x - 0.02).abs() < 0.004
            && ((within - 0.25).abs() < 0.035 || (within - 0.75).abs() < 0.035)
        {
            t = 1.1;
        }
        tx::to8(tx::mix([0.60, 0.45, 0.31], [0.16, 0.10, 0.065], t))
    })
}

/// A mesa's skyline: flat tops and steep sides, 0..1 high, `scale` of them
/// across the picture.
fn skyline(u: f32, scale: f32, seed: u32) -> f32 {
    let n = noise(u * scale, 0.0, scale as i32, seed) * 3.0;
    let step = n.floor() + tx::smooth(0.0, 0.22, n.fract());
    let rough = noise(u * scale * 9.0, 0.0, (scale * 9.0) as i32, seed + 1) - 0.5;
    (step / 3.0 + rough * 0.035).max(0.0)
}

/// The desert at dusk at a point of its picture (2:1; `u` wraps): a violet
/// sky burning orange where the sun went down, thin clouds, two ranges of
/// mesas, a trail leading to them through the sagebrush, tall cacti.
fn desert_at(u: f32, v: f32) -> [f32; 3] {
    let mut c;
    let middle = (u - 0.5).abs();
    if v < HORIZON {
        let h = v / HORIZON;
        c = tx::mix([0.07, 0.05, 0.20], [0.30, 0.14, 0.40], tx::smooth(0.0, 0.5, h));
        c = tx::mix(c, [0.80, 0.30, 0.36], tx::smooth(0.4, 0.8, h));
        c = tx::mix(c, [1.0, 0.56, 0.22], tx::smooth(0.72, 1.0, h));
        // The afterglow over the place the sun went down.
        let glow = tx::smooth(0.42, 0.0, middle) * tx::smooth(0.45, 1.0, h);
        c = tx::mix(c, [1.0, 0.86, 0.50], glow * 0.7);
        // The first stars.
        let star = hash((u * 512.0) as i32, (v * 256.0) as i32, 341);
        if star > 0.9965 && h < 0.45 {
            c = tx::mix(c, [1.0, 0.96, 0.9], (star - 0.9965) * 280.0 * (1.0 - h * 2.0));
        }
        // Long thin clouds, their bellies lit from below the horizon.
        let cloud = fbm(u * 4.0, v * 20.0, 4, 343, 4);
        let band = tx::smooth(0.54, 0.7, cloud)
            * tx::smooth(0.15, 0.4, h)
            * (1.0 - tx::smooth(0.9, 1.0, h));
        let lit = tx::mix([0.42, 0.18, 0.36], [1.0, 0.52, 0.34], tx::smooth(0.3, 0.9, h));
        c = tx::mix(c, lit, band * 0.8);
    } else {
        // The plain: dusty rose far off, dark near, tufts of sagebrush.
        let d = (v - HORIZON) / (1.0 - HORIZON);
        c = tx::mix([0.50, 0.24, 0.24], [0.13, 0.075, 0.11], tx::smooth(0.0, 0.75, d));
        let tuft = noise(u * 90.0, d * d * 60.0, 90, 345);
        if tuft > 0.7 {
            c = tx::mix(c, [0.07, 0.06, 0.08], (tuft - 0.7) * 2.4);
        }
        // The trail to the door, winding off to the mesas.
        let centre = 0.5 + 0.05 * (d * 5.0).sin() * (1.0 - d);
        let width = 0.006 + 0.11 * d * d;
        let on = tx::smooth(width, width * 0.7, (u - centre).abs());
        c = tx::mix(c, [0.56, 0.31, 0.25], on * (0.75 - 0.35 * d));
    }
    // The far range, pale in the haze, and the near one.
    let far = HORIZON + 0.004 - 0.02 - 0.17 * skyline(u, 6.0, 347);
    if v > far && v < HORIZON + 0.004 {
        let k = tx::smooth(far, HORIZON, v);
        c = tx::mix([0.50, 0.21, 0.36], [0.62, 0.30, 0.32], k);
        // The side that still catches the glow.
        c = tx::mix(c, [0.95, 0.5, 0.3], tx::smooth(0.3, 0.0, middle) * 0.25);
    }
    let near = HORIZON + 0.03 - 0.12 * skyline(u + 0.37, 4.0, 349) * tx::smooth(0.05, 0.2, middle);
    if v > near && v < HORIZON + 0.03 {
        let shade = fbm(u * 40.0, v * 30.0, 40, 351, 3);
        c = tx::mix([0.20, 0.085, 0.19], [0.30, 0.13, 0.20], shade);
    }
    // Saguaros, black against the sky, the nearer the taller.
    const CELLS: f32 = 9.0;
    let cell = (u * CELLS).floor() as i32;
    for k in [cell - 1, cell, cell + 1] {
        let id = k.rem_euclid(CELLS as i32);
        if hash(id, 1, 353) < 0.3 || (id as f32 + 0.5 - CELLS / 2.0).abs() < 1.0 {
            continue;
        }
        let cu = (k as f32 + 0.25 + hash(id, 2, 355) * 0.5) / CELLS;
        let depth = 0.12 + hash(id, 3, 357) * 0.6;
        let base = HORIZON + (1.0 - HORIZON) * depth;
        let tall = 0.1 + 0.42 * depth;
        // In units of the picture's height (the backdrop is about 2.5:1).
        let x = (u - cu) / 0.4;
        let y = base - v;
        let w = tall * 0.075;
        let round = |x: f32, y: f32, top: f32| x.abs() < w && y < top - (x / w).powi(2) * w;
        let mut on = y > 0.0 && round(x, y, tall);
        // An arm on each side: out from the trunk, then up.
        for (side, at, up) in [(-1.0f32, 0.42f32, 0.3f32), (1.0, 0.56, 0.24)] {
            let (ax, ay) = (side * w * 3.2, tall * at);
            let reach = (x * side) > 0.0 && (x * side) < w * 3.2 + w * 0.7;
            on |= reach && (y - ay).abs() < w * 0.7;
            on |= round((x - ax) / 0.75, y - ay + w * 0.7, tall * up) && y > ay - w * 0.7;
        }
        if on {
            c = [0.055, 0.04, 0.07];
        }
    }
    c
}

/// The desert outside, for the backdrops behind the doors and the windows.
fn desert() -> Pixels {
    tx::image_wh(512, 256, |u, v| tx::to8(desert_at(u, v)))
}

/// The great mirror behind the bar (2:1): old silvered glass with the warm
/// blur of the room and its lamps in it, the silver gone in spots near the
/// edges.
fn mirror() -> Pixels {
    tx::image_wh(256, 128, |u, v| {
        let mut c = tx::mix([0.36, 0.33, 0.32], [0.56, 0.48, 0.40], tx::smooth(0.0, 1.0, v));
        // The ceiling's beams, dark across the top.
        let beam = ((u * 5.0 + 0.5).fract() - 0.5).abs() < 0.07 && v < 0.2;
        if beam {
            c = [0.24, 0.19, 0.16];
        }
        // The lamps of the room, out of focus.
        for (x, y, r, k) in [
            (0.5f32, 0.42f32, 0.10f32, 1.0f32),
            (0.38, 0.42, 0.07, 0.8),
            (0.62, 0.42, 0.07, 0.8),
            (0.12, 0.5, 0.06, 0.6),
            (0.88, 0.5, 0.06, 0.6),
            (0.25, 0.58, 0.035, 0.5),
            (0.75, 0.58, 0.035, 0.5),
        ] {
            let d = ((u - x) * 2.0).hypot(v - y);
            c = tx::mix(c, [1.0, 0.84, 0.55], tx::smooth(r * 2.2, 0.0, d) * k);
        }
        // The green of the table's cloth, low in the glass.
        let cloth = tx::smooth(0.16, 0.0, ((u - 0.5) * 0.9).hypot((v - 0.8) * 2.2));
        c = tx::mix(c, [0.12, 0.40, 0.24], cloth * 0.55);
        // The violet of the doorway on one side.
        let door = tx::smooth(0.1, 0.0, (u - 0.93).abs()) * tx::smooth(0.9, 0.3, v);
        c = tx::mix(c, [0.55, 0.30, 0.50], door * 0.4);
        // Where the silver has gone.
        let edge = u.min(1.0 - u).min((v.min(1.0 - v)) * 2.0);
        let spots = fbm(u * 24.0, v * 12.0, 24, 361, 3);
        let gone = tx::smooth(0.74, 0.9, spots * 0.8 + tx::smooth(0.12, 0.0, edge) * 0.5);
        c = tx::mix(c, [0.16, 0.13, 0.11], gone * 0.7);
        let sheen = tx::smooth(0.5, 0.0, (u - v * 0.5 - 0.2).abs()) * 0.07;
        tx::to8(c.map(|x| x + sheen))
    })
}

/// A made-up glyph in a cell (`a`, `b` in 0..1): blocks of a 3 × 4 grid.
fn glyph(a: f32, b: f32, id: i32, seed: u32) -> bool {
    if !(0.12..0.88).contains(&a) || !(0.05..0.95).contains(&b) {
        return false;
    }
    let (i, j) = ((a * 3.0) as i32, (b * 4.0) as i32);
    // A stem down the left, so the marks look written.
    i == 0 || hash(id * 16 + i + j * 3, 7, seed) > 0.5
}

/// A poster nailed to the wall: yellowed paper, a heading of heavy marks,
/// a hat and a neckerchief with no face between them, lines of small
/// marks and a reward in big ones. No letters of any language.
fn poster(p: f32, q: f32) -> [f32; 3] {
    let stain = fbm(p * 5.0, q * 5.0, 5, 371, 4);
    let mut c = tx::mix([0.86, 0.76, 0.56], [0.62, 0.48, 0.30], stain * 0.9);
    let ink = [0.14, 0.09, 0.06];
    let edge = p.min(1.0 - p).min(q.min(1.0 - q));
    if (0.045..0.06).contains(&edge) {
        c = ink;
    }
    if (0.1..0.2).contains(&q) && (0.12..0.88).contains(&p) {
        let x = (p - 0.12) / 0.76 * 6.0;
        if glyph(x.fract(), (q - 0.1) / 0.1, x as i32, 373) {
            c = ink;
        }
    }
    // The picture: a hat over a blank oval, a neckerchief below.
    if (0.25..0.62).contains(&q) && (0.24..0.76).contains(&p) {
        c = tx::mix([0.70, 0.58, 0.40], [0.5, 0.4, 0.27], stain);
        let (x, y) = ((p - 0.5) / 0.26, (q - 0.25) / 0.37);
        let brim = (x / 0.8).powi(2) + ((y - 0.36) / 0.06).powi(2) < 1.0;
        let crown = x.abs() < 0.4 - (0.3 - y).max(0.0) * 0.3 && (0.1..0.36).contains(&y);
        let oval = (x / 0.36).powi(2) + ((y - 0.56) / 0.22).powi(2) < 1.0;
        let scarf = y > 0.74 && x.abs() < (y - 0.66) * 2.2;
        if brim || crown || scarf {
            c = ink;
        } else if oval {
            c = [0.36, 0.27, 0.18];
        }
        let frame = (p - 0.24).min(0.76 - p).min((q - 0.25).min(0.62 - q));
        if frame < 0.012 {
            c = ink;
        }
    }
    for (row, y) in [0.67f32, 0.72, 0.77].iter().enumerate() {
        if (q - y).abs() < 0.012 && (0.16..0.84).contains(&p) {
            let x = (p - 0.16) / 0.68 * 14.0;
            if hash(x as i32, row as i32, 375) > 0.25 && (0.15..0.85).contains(&x.fract()) {
                c = ink;
            }
        }
    }
    if (0.82..0.92).contains(&q) && (0.2..0.8).contains(&p) {
        let x = (p - 0.2) / 0.6 * 4.0;
        if glyph(x.fract(), (q - 0.82) / 0.1, x as i32 + 9, 377) {
            c = [0.42, 0.10, 0.07];
        }
    }
    c
}

/// A woven rug: bands of terracotta, cream and indigo, a row of diamonds
/// down the middle, fringed ends (`p` across, `q` along).
fn woven(p: f32, q: f32) -> [f32; 3] {
    let (red, cream, blue, black) =
        ([0.58, 0.20, 0.12], [0.80, 0.70, 0.52], [0.13, 0.17, 0.33], [0.07, 0.06, 0.06]);
    if !(0.04..0.96).contains(&q) {
        // The fringe.
        return if (p * 40.0).fract() < 0.6 { cream } else { [0.2, 0.15, 0.1] };
    }
    let s = ((q - 0.5).abs() * 2.0 - 0.0) * 1.04;
    let mut c = if s < 0.34 {
        // The diamonds, stepped like weaving.
        let x = ((p * 3.0).fract() - 0.5).abs() * 2.0;
        let y = ((q - 0.5) * 9.0).rem_euclid(1.0);
        let d = ((x * 8.0).floor() / 8.0) + (((y - 0.5).abs() * 2.0 * 8.0).floor() / 8.0);
        if d < 0.5 {
            blue
        } else if d < 0.75 {
            cream
        } else {
            red
        }
    } else if s < 0.4 {
        black
    } else if s < 0.52 {
        cream
    } else if s < 0.58 {
        blue
    } else if s < 0.8 {
        // Small teeth along the red bands.
        if ((p * 24.0).fract() < 0.5) == (s < 0.69) { red } else { [0.48, 0.15, 0.10] }
    } else if s < 0.86 {
        black
    } else {
        cream
    };
    let weave = 0.9 + 0.1 * (hash((p * 128.0) as i32, (q * 96.0) as i32, 381) - 0.5) * 2.0;
    if !(0.03..0.97).contains(&p) {
        c = black;
    }
    c.map(|x| x * weave)
}

/// The small pictures of the saloon on one sheet: the poster (top left),
/// a painting of the desert (top right), the piano's keys (a strip across
/// the middle), the rug (bottom left) and a page of music (bottom right).
fn sheet() -> Pixels {
    image(256, |u, v| {
        if v < 0.5 {
            if u < 0.5 {
                return tx::to8(poster(u * 2.0, v * 2.0));
            }
            // The painting: the same desert in oils, darkened by smoke.
            let (p, q) = ((u - 0.5) * 2.0, v * 2.0);
            let c = desert_at(0.2 + p * 0.6, 0.2 + q * 0.62);
            let canvas = noise(p * 90.0, q * 60.0, 90, 383) - 0.5;
            let vignette = 1.0 - 0.5 * ((p - 0.5).hypot(q - 0.5) * 1.3).powi(2);
            return tx::to8(c.map(|x| x * (0.9 + canvas * 0.14) * vignette));
        }
        if v < 0.625 {
            // The keys: 36 white ones, the black ones in twos and threes.
            let l = (v - 0.5) / 0.125;
            let x = u * 36.0;
            let near = (x + 0.5).floor();
            let black = l < 0.62
                && (x - near).abs() < 0.3
                && matches!((near as i32).rem_euclid(7), 1 | 2 | 4 | 5 | 6);
            if black {
                return [18, 16, 16];
            }
            if x.fract() < 0.07 || l > 0.96 {
                return [70, 60, 48];
            }
            let ivory = 0.92 - 0.08 * l - hash(x as i32, 0, 385) * 0.06;
            return tx::to8([ivory, ivory * 0.95, ivory * 0.82]);
        }
        let q = (v - 0.625) / 0.375;
        if u < 0.5 {
            return tx::to8(woven(u * 2.0, q));
        }
        // The music: staves of five lines and scattered notes.
        let p = (u - 0.5) * 2.0;
        let mut c = [0.88, 0.84, 0.72];
        let s = (q * 5.0).fract();
        let on_staff = (0.2..0.72).contains(&s) && (0.08..0.92).contains(&p);
        if on_staff && ((s - 0.2) * 9.6).fract() < 0.16 {
            c = [0.3, 0.27, 0.22];
        }
        let note = hash((p * 22.0) as i32, (q * 5.0) as i32, 387);
        let ny = 0.25 + (note * 7.0).fract() * 0.42;
        if on_staff && note > 0.45 && ((p * 22.0).fract() - 0.5).hypot((s - ny) * 3.0) < 0.3 {
            c = [0.1, 0.09, 0.08];
        }
        tx::to8(c)
    })
}

/// Where each small picture lies on the [`sheet`]: (u0, v0, u1, v1).
const POSTER: [f32; 4] = [0.004, 0.004, 0.496, 0.496];
const PAINTING: [f32; 4] = [0.504, 0.004, 0.996, 0.496];
const KEYS: [f32; 4] = [0.0, 0.504, 1.0, 0.621];
const RUG: [f32; 4] = [0.004, 0.629, 0.496, 0.996];
const MUSIC: [f32; 4] = [0.504, 0.629, 0.996, 0.996];

// --- Shapes --------------------------------------------------------------------

/// The meshes of the saloon, one for each material.
#[derive(Default)]
struct Parts {
    /// Varnished wood (the fine wood texture).
    wood: MeshBuilder,
    /// Rough boards (the wall's texture).
    planks: MeshBuilder,
    /// Black iron.
    iron: MeshBuilder,
    brass: MeshBuilder,
    glass: MeshBuilder,
    /// Flames and lit glass.
    glow: MeshBuilder,
    /// Paint, cloth, paper, bone: plain colours.
    plain: MeshBuilder,
    /// The small pictures of the [`sheet`].
    sheet: MeshBuilder,
    /// Pools of light on the walls and the floor.
    pools: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
}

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

/// The parts of a wall of `length` left between the `gaps`, in order.
fn runs(length: f32, gaps: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for &(a, b) in gaps {
        if a > at {
            out.push((at, a));
        }
        at = b;
    }
    if at < length {
        out.push((at, length));
    }
    out
}

/// A turned post standing at `base`: beads at its foot and head, a swell
/// between them.
fn turned(mb: &mut MeshBuilder, base: Vec3, h: f32, r: f32, segs: u32, color: Color) {
    let profile = [
        (0.0, r * 1.35),
        (h * 0.05, r * 1.35),
        (h * 0.08, r * 0.8),
        (h * 0.12, r * 1.15),
        (h * 0.16, r * 0.75),
        (h * 0.5, r),
        (h * 0.84, r * 0.75),
        (h * 0.88, r * 1.15),
        (h * 0.92, r * 0.8),
        (h * 0.95, r * 1.35),
        (h, r * 1.35),
    ];
    mb.lathe(base, &profile, segs, color);
}

/// An oil lamp standing at `at`: a brass font, a burner, a glass chimney
/// bright with its flame. Returns where the flame is.
fn oil_lamp(p: &mut Parts, at: Vec3, segs: u32) -> Vec3 {
    p.brass.lathe(
        at,
        &[
            (0.0, 0.04),
            (0.008, 0.045),
            (0.02, 0.022),
            (0.035, 0.05),
            (0.06, 0.056),
            (0.08, 0.04),
            (0.09, 0.024),
            (0.105, 0.03),
        ],
        segs,
        rgb(214, 160, 70),
    );
    p.glow.lathe(
        at + Vec3::Y * 0.105,
        &[(0.0, 0.026), (0.04, 0.042), (0.075, 0.04), (0.12, 0.024), (0.2, 0.02)],
        segs,
        rgb(255, 206, 128),
    );
    p.glow.lathe(
        at + Vec3::Y * 0.125,
        &[(0.0, 0.03), (0.03, 0.043), (0.055, 0.03)],
        segs,
        rgb(255, 236, 190),
    );
    at + Vec3::Y * 0.17
}

/// An oil lamp on a wall bracket, a brass reflector behind its flame, and
/// its light on the boards.
fn wall_lamp(p: &mut Parts, w: &Wall, along: f32, segs: u32) {
    let iron = rgb(30, 27, 25);
    wall_box(&mut p.iron, w, along, LAMP_H - 0.1, 0.008, vec3(0.09, 0.34, 0.016), iron);
    let foot = on(w, along, LAMP_H - 0.17, 0.15);
    tube(&mut p.iron, on(w, along, LAMP_H - 0.2, 0.01), foot + Vec3::Y * 0.004, 0.009, 6, iron);
    tube(&mut p.iron, on(w, along, LAMP_H - 0.02, 0.01), foot + Vec3::Y * 0.03, 0.006, 5, iron);
    p.iron.lathe(foot - Vec3::Y * 0.006, &[(0.0, 0.0), (0.0, 0.05), (0.008, 0.05)], segs, iron);
    let flame = oil_lamp(p, foot, segs);
    disc_facing(&mut p.brass, on(w, along, LAMP_H, 0.03), w.inward, 0.1, segs, rgb(226, 176, 84));
    p.halos.push((flame, 0.26, Color::new(1.0, 0.7, 0.36, 0.5)));
    pool(
        &mut p.pools,
        on(w, along, LAMP_H + 0.1, 0.0),
        w.inward,
        1.7,
        2.0,
        Color::new(1.0, 0.72, 0.4, 0.2),
    );
}

/// A plain wooden chair at `at`, its back to `yaw` + π.
fn chair(mb: &mut MeshBuilder, at: Vec3, yaw: f32, color: Color) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let dark = Color::new(color.r * 0.8, color.g * 0.8, color.b * 0.8, 1.0);
    mb.cuboid(p(0.0, 0.45, 0.0), vec3(0.42, 0.035, 0.42), yaw, color, 2.0);
    for sx in [-1.0f32, 1.0] {
        mb.cuboid(p(sx * 0.18, 0.22, 0.18), vec3(0.04, 0.44, 0.04), yaw, dark, 2.0);
        mb.cuboid(p(sx * 0.18, 0.48, -0.19), vec3(0.04, 0.96, 0.04), yaw, dark, 2.0);
        mb.cuboid(p(sx * 0.18, 0.2, 0.0), vec3(0.022, 0.03, 0.36), yaw, dark, 2.0);
    }
    for y in [0.66f32, 0.86] {
        mb.cuboid(p(0.0, y, -0.19), vec3(0.34, 0.09, 0.02), yaw, color, 2.0);
    }
    mb.cuboid(p(0.0, 0.16, 0.18), vec3(0.34, 0.03, 0.022), yaw, dark, 2.0);
}

/// A round card table at `c` with a green baize top, three chairs round
/// it, and a hand of cards left on it.
fn card_table(p: &mut Parts, c: Vec3, turn: f32, quality: Quality) {
    let segs = if quality >= Quality::High { 28 } else { 16 };
    let wood = rgb(150, 100, 64);
    p.wood.lathe(
        c + Vec3::Y * 0.7,
        &[(0.0, 0.1), (0.0, 0.5), (0.012, 0.52), (0.04, 0.52), (0.052, 0.5)],
        segs,
        wood,
    );
    p.plain.disc(c + Vec3::Y * 0.7535, 0.43, segs, rgb(40, 84, 50));
    p.wood.lathe(
        c,
        &[(0.04, 0.06), (0.1, 0.085), (0.16, 0.05), (0.4, 0.04), (0.56, 0.075), (0.7, 0.06)],
        segs / 2,
        rgb(120, 78, 50),
    );
    for k in 0..4 {
        let yaw = turn + k as f32 * FRAC_PI_2;
        let dir = Quat::from_rotation_y(yaw) * Vec3::X;
        p.wood.cuboid(
            c + dir * 0.2 + Vec3::Y * 0.035,
            vec3(0.42, 0.06, 0.07),
            yaw,
            rgb(120, 78, 50),
            2.0,
        );
    }
    for k in 0..3 {
        let a = turn + 0.5 + k as f32 * TAU / 3.0;
        let dir = vec3(a.cos(), 0.0, a.sin());
        // Facing the middle of the table (a chair's front is its +Z).
        let yaw = (-dir.x).atan2(-dir.z);
        chair(&mut p.wood, c + dir * (0.78 + 0.1 * (k % 2) as f32), yaw + 0.2 * k as f32, wood);
    }
    if quality >= Quality::Medium {
        // Cards face down and face up, coins, a bottle and two glasses.
        let top = c + Vec3::Y * 0.7545;
        for k in 0..7 {
            let a = turn + k as f32 * 1.7;
            let at = top + vec3(a.cos(), 0.0, a.sin()) * (0.12 + 0.035 * (k % 4) as f32);
            let rot = Quat::from_rotation_y(a * 2.3);
            let (r, u) = (rot * Vec3::X * 0.031, rot * Vec3::Z * 0.044);
            let at = at + Vec3::Y * 0.0006 * k as f32;
            let color = if k % 3 == 0 { rgb(150, 40, 36) } else { rgb(236, 228, 208) };
            p.plain.quad([at - r + u, at + r + u, at + r - u, at - r - u], [Vec2::ZERO; 4], color);
        }
        bottles(&mut p.glass, top + vec3(-0.2, 0.0, 0.22), Vec3::X, 1, 8);
        for (x, z) in [(0.26f32, 0.1f32), (-0.1, -0.3)] {
            p.glass.lathe(
                top + vec3(x, 0.0, z),
                &[(0.0, 0.024), (0.07, 0.03), (0.072, 0.026), (0.012, 0.02)],
                8,
                rgb(190, 200, 205),
            );
        }
        for k in 0..3 {
            let at = top + vec3(0.14 + 0.05 * k as f32, 0.0, -0.2 + 0.03 * k as f32);
            p.brass.lathe(
                at,
                &[(0.0, 0.016), (0.004 + 0.004 * k as f32, 0.016)],
                8,
                rgb(226, 180, 80),
            );
        }
    }
}

/// A barrel standing at `at`: staves swelling to the middle, iron hoops.
fn barrel(p: &mut Parts, at: Vec3, segs: u32) {
    let first = p.planks.len();
    p.planks.lathe(
        at,
        &[
            (0.0, 0.25),
            (0.03, 0.27),
            (0.24, 0.315),
            (0.45, 0.33),
            (0.66, 0.315),
            (0.87, 0.27),
            (0.9, 0.25),
        ],
        segs,
        rgb(205, 165, 125),
    );
    // The staves: the boards three times round.
    for v in &mut p.planks.vertices[first..] {
        if (v.position.y - at.y - 0.9).abs() > 1e-3 {
            v.uv = vec2(v.uv.x * 2.0, v.uv.y);
        }
    }
    for (y, r) in [(0.06f32, 0.279f32), (0.24, 0.319), (0.62, 0.323), (0.8, 0.289)] {
        p.iron.frustum_at(at + Vec3::Y * y, 0.0, r, 0.045, r, segs, rgb(44, 40, 38));
    }
}

/// One leaf of the batwing doors, hinged at `hinge` and reaching along
/// `dir`: a frame with a shaped top and louvres.
fn batwing(mb: &mut MeshBuilder, hinge: Vec3, dir: Vec3, color: Color) {
    let yaw = (-dir.z).atan2(dir.x);
    let dark = Color::new(color.r * 0.75, color.g * 0.75, color.b * 0.75, 1.0);
    let mut bar = |s: f32, y: f32, w: f32, h: f32, t: f32, c: Color| {
        mb.cuboid(hinge + dir * s + Vec3::Y * y, vec3(w, h, t), yaw, c, 2.0);
    };
    const W: f32 = 0.7;
    // The stiles (the hinge's is taller), the rails, the shaped top.
    bar(0.035, 1.02, 0.07, 1.2, 0.04, color);
    bar(W - 0.035, 0.96, 0.07, 0.96, 0.04, color);
    bar(W / 2.0, 0.53, W - 0.1, 0.1, 0.036, color);
    bar(W / 2.0, 1.4, W - 0.1, 0.08, 0.036, color);
    for (k, s) in [0.14f32, 0.26, 0.38].iter().enumerate() {
        bar(*s, 1.59 - 0.05 * k as f32, 0.13, 0.05 + 0.02 * k as f32, 0.036, color);
    }
    bar(0.3, 1.47, 0.52, 0.06, 0.036, color);
    // The louvres.
    for k in 0..9 {
        bar(W / 2.0, 0.63 + 0.082 * k as f32, W - 0.14, 0.05, 0.014, dark);
    }
}

/// A wagon wheel on a wall (or lying flat): a wooden rim with an iron
/// tyre, a hub, `spokes` spokes.
fn wagon_wheel(
    wood: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    c: Vec3,
    n: Vec3,
    radius: f32,
    spokes: u32,
    segs: u32,
) {
    let side = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y.cross(n).normalize_or_zero() };
    let up = n.cross(side);
    let timber = rgb(150, 104, 66);
    ring(wood, c, n, radius - 0.03, 0.032, segs, timber);
    ring(iron, c, n, radius + 0.004, 0.014, segs, rgb(46, 42, 40));
    tube(wood, c - n * 0.07, c + n * 0.07, 0.075, 12, rgb(120, 80, 50));
    disc_facing(wood, c + n * 0.07, n, 0.075, 12, rgb(120, 80, 50));
    disc_facing(wood, c - n * 0.07, -n, 0.075, 12, rgb(120, 80, 50));
    tube(iron, c - n * 0.085, c + n * 0.085, 0.035, 8, rgb(46, 42, 40));
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * TAU;
        let dir = side * a.cos() + up * a.sin();
        tube(wood, c + dir * 0.06, c + dir * (radius - 0.04), 0.017, 6, timber);
    }
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 16 } else { 10 };
    let ((boards_px, floor_px), (desert_px, wood_px)) = both(
        || both(boards, floorboards),
        || both(desert, || textures::fine_wood([0.56, 0.31, 0.16], [0.20, 0.09, 0.05], 391)),
    );
    let boards_tex = Some(kit.texture(boards_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let desert_tex = Some(kit.texture(desert_px, true));
    let wood_tex = Some(kit.texture(wood_px, true));
    let mirror_tex = Some(kit.texture(mirror(), false));
    let sheet_tex = Some(kit.texture(sheet(), false));
    let glow_tex = Some(kit.texture(textures::glow(), false));
    let walls = walls();

    // The lamps over the table, the oil lamps on the walls and over the
    // bar, the stove's fire, and the last light of the day through the
    // doors and the windows.
    let stove = vec3(-HX + 0.8, 0.0, 0.0);
    let warm = vec3(1.0, 0.68, 0.36);
    let mut lights = table_lights(vec3(1.0, 0.84, 0.6), table);
    for (wi, along) in WALL_LAMPS {
        lights.push(light(on(&walls[wi], along, LAMP_H, 0.2), warm, 0.5, false));
    }
    for x in [-1.6f32, 1.6] {
        lights.push(light(vec3(x, 2.2, -HZ + 1.25), vec3(1.0, 0.74, 0.42), 0.7, true));
    }
    lights.push(light(stove + vec3(0.5, 0.5, 0.0), vec3(1.0, 0.42, 0.12), 0.8, false));
    lights.push(light(vec3(0.0, 2.25, HZ - 0.5), warm, 0.35, false));
    for z in [-2.5f32, 0.0, 2.5] {
        lights.push(light(vec3(HX + 0.7, 1.7, z), vec3(0.58, 0.40, 0.82), 0.55, false));
    }
    lights.push(light(vec3(HX + 0.3, 0.9, 0.0), vec3(1.0, 0.5, 0.3), 0.4, false));
    for x in [-3.2f32, 3.2] {
        lights.push(light(vec3(x, 1.7, HZ + 0.7), vec3(0.58, 0.40, 0.82), 0.45, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.24, 0.18, 0.16), table, 3.1);
    let cell = cell(quality);
    // The bar, the back bar, the piano and the stove cast shadows.
    lit.occlude_box(vec3(0.0, 0.55, -HZ + 1.15), vec3(5.6, 1.1, 0.5));
    lit.occlude_box(vec3(0.0, 1.3, -HZ + 0.25), vec3(6.1, 2.6, 0.5));
    lit.occlude_box(vec3(0.0, 0.7, HZ - 0.2), vec3(1.5, 1.4, 0.4));
    lit.occlude_box(stove + Vec3::Y * 0.5, vec3(0.5, 1.0, 0.5));

    // The floor of worn boards and the ceiling of boards on beams.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    floor_and_ceiling(&mut floor, &mut ceiling, cell, 0.4, 1.0 / 1.2, rgb(176, 140, 112));
    for v in &mut ceiling.vertices {
        v.uv = vec2(v.uv.y, v.uv.x);
    }
    lit.floor(kit, floor, floor_tex, 0.0, (0.12, 16.0, 0.05));
    lit.add(kit, ceiling, boards_tex);

    let mut p = Parts::default();
    shell(&mut p, kit, &lit, quality, cell, (boards_tex, desert_tex));
    bar(&mut p, kit, quality, mirror_tex);
    piano(&mut p, &walls[1], quality);
    pot_belly(&mut p, stove, quality);
    furnishings(&mut p, &walls, quality);
    for (wi, along) in WALL_LAMPS {
        wall_lamp(&mut p, &walls[wi], along, segs.min(12));
    }

    // The last of the sun on the floor inside the doors, and the stove's
    // glow before it.
    if medium {
        for (c, half, color) in [
            (vec3(HX - 1.3, 0.006, 0.0), vec2(1.5, 1.0), Color::new(1.0, 0.5, 0.34, 0.2)),
            (stove + vec3(0.7, 0.006, 0.0), vec2(0.9, 0.9), Color::new(1.0, 0.45, 0.15, 0.22)),
        ] {
            p.pools.quad(
                [
                    c + vec3(-half.x, 0.0, half.y),
                    c + vec3(half.x, 0.0, half.y),
                    c + vec3(half.x, 0.0, -half.y),
                    c + vec3(-half.x, 0.0, -half.y),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        }
    }
    lit.shiny(kit, p.wood, wood_tex, SATIN);
    lit.add(kit, p.planks, boards_tex);
    lit.add(kit, p.iron, None);
    lit.shiny(kit, p.brass, None, BRASS);
    lit.shiny(kit, p.glass, None, GLASS);
    lit.add(kit, p.plain, None);
    lit.add(kit, p.sheet, sheet_tex);
    add_glow(kit, p.glow, None);
    kit.add(p.pools, glow_tex, Surface::UNLIT, Layer::Blended);
    for (at, size, color) in p.halos {
        kit.glow(at, size, color, false);
    }
}

/// The walls with their doorway and windows, the desert behind them, the
/// porch outside, the beams, and all the trim that makes the room look
/// built.
fn shell(
    p: &mut Parts,
    kit: &mut Kit,
    lit: &Lighting,
    quality: Quality,
    cell: f32,
    (boards_tex, desert_tex): (Option<usize>, Option<usize>),
) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let mut wall = MeshBuilder::default();
    let mut sky = MeshBuilder::default();
    let trim = rgb(132, 92, 60);
    let lower = rgb(196, 150, 118);
    for (i, w) in walls().iter().enumerate() {
        let holes: Vec<(f32, f32, f32, f32)> = match i {
            1 => vec![(HX - 3.9, HX - 2.5, SILL, HEAD), (HX + 2.5, HX + 3.9, SILL, HEAD)],
            3 => vec![
                (HZ - 3.15, HZ - 1.85, SILL, HEAD),
                (HZ - 0.75, HZ + 0.75, 0.0, DOOR),
                (HZ + 1.85, HZ + 3.15, SILL, HEAD),
            ],
            _ => Vec::new(),
        };
        wall_with_holes(&mut wall, w, &holes, 0.0, DADO, cell, lower, 1.0 / 1.2);
        wall_with_holes(&mut wall, w, &holes, DADO, HEIGHT, cell, WHITE, 1.0 / 1.2);
        let gaps: Vec<(f32, f32)> = holes.iter().map(|h| (h.0 - 0.09, h.1 + 0.09)).collect();
        let doors: Vec<(f32, f32)> =
            gaps.iter().zip(&holes).filter(|(_, h)| h.2 == 0.0).map(|(g, _)| *g).collect();
        // The dado rail, the skirting and the plate under the ceiling.
        for (a, b) in runs(w.length, &gaps) {
            let (mid, len) = ((a + b) / 2.0, b - a);
            wall_box(&mut p.wood, w, mid, DADO, 0.02, vec3(len, 0.07, 0.04), trim);
            wall_box(&mut p.wood, w, mid, DADO + 0.045, 0.03, vec3(len, 0.02, 0.06), trim);
        }
        for (a, b) in runs(w.length, &doors) {
            wall_box(&mut p.wood, w, (a + b) / 2.0, 0.08, 0.015, vec3(b - a, 0.16, 0.03), trim);
        }
        wall_box(
            &mut p.wood,
            w,
            w.length / 2.0,
            HEIGHT - 0.1,
            0.06,
            vec3(w.length, 0.2, 0.12),
            trim,
        );
        // A post in each corner.
        wall_box(&mut p.wood, w, 0.07, HEIGHT / 2.0, 0.07, vec3(0.14, HEIGHT, 0.14), trim);
        for &h in &holes {
            let (mid, wide) = ((h.0 + h.1) / 2.0, h.1 - h.0);
            let door = h.2 == 0.0;
            if door {
                // The door's jambs and head, set into the wall.
                for x in [h.0 + 0.03, h.1 - 0.03] {
                    wall_box(&mut p.wood, w, x, h.3 / 2.0, -0.1, vec3(0.06, h.3, 0.2), trim);
                }
                wall_box(&mut p.wood, w, mid, h.3 - 0.03, -0.1, vec3(wide, 0.06, 0.2), trim);
            } else {
                window_frame(&mut p.wood, w, h, 0.2, (2, 2), 0.06, trim);
            }
            // The casing round the opening, a lintel board across its top.
            for x in [h.0 - 0.045, h.1 + 0.045] {
                let (lo, hi) = (if door { 0.0 } else { h.2 - 0.09 }, h.3 + 0.09);
                wall_box(
                    &mut p.wood,
                    w,
                    x,
                    (lo + hi) / 2.0,
                    0.018,
                    vec3(0.09, hi - lo, 0.036),
                    trim,
                );
            }
            wall_box(&mut p.wood, w, mid, h.3 + 0.055, 0.025, vec3(wide + 0.3, 0.11, 0.05), trim);
            if !door {
                wall_box(
                    &mut p.wood,
                    w,
                    mid,
                    h.2 - 0.045,
                    0.02,
                    vec3(wide + 0.18, 0.09, 0.04),
                    trim,
                );
                if medium {
                    curtains(p, w, h);
                }
            }
        }
        if !holes.is_empty() {
            backdrop(&mut sky, w, 1.5, -1.4, 3.8, false, if i == 3 { 1.0 } else { 2.0 });
        }
    }
    lit.add(kit, wall, boards_tex);
    let dusk = View { drift: 0.012, clouds: (0.0, 0.4), heat: 1.0, horizon: 1.01, ..View::STILL };
    add_view(kit, sky, desert_tex, dusk);

    // Hewn beams across the ceiling, on a plate along each long wall.
    let beam = rgb(118, 82, 54);
    for k in -3..=3 {
        let x = k as f32 * 1.6;
        p.wood.cuboid(vec3(x, HEIGHT - 0.12, 0.0), vec3(0.2, 0.24, 2.0 * HZ), 0.0, beam, 1.0);
        if medium {
            // A brace at each end of every beam.
            for sz in [-1.0f32, 1.0] {
                let z = sz * (HZ - 0.12);
                p.wood.cuboid(vec3(x, HEIGHT - 0.3, z), vec3(0.14, 0.14, 0.2), 0.0, beam, 1.0);
            }
        }
    }

    // The batwing doors: one leaf pushed a little into the room.
    let leaf = rgb(170, 108, 62);
    let x = HX - 0.1;
    let a = 0.32f32;
    batwing(&mut p.wood, vec3(x, 0.0, -0.69), vec3(-a.sin(), 0.0, a.cos()), leaf);
    let a = 0.1f32;
    batwing(&mut p.wood, vec3(x, 0.0, 0.69), vec3(a.sin(), 0.0, -a.cos()), leaf);

    // Outside: the porch's boards, its posts and its roof's edge, dark
    // against the sky; they are lit by the dusk, not by the room.
    let mut porch = MeshBuilder::default();
    let dusk = rgb(92, 62, 74);
    porch.quad(
        [
            vec3(HX, -0.02, 3.9),
            vec3(HX + 1.2, -0.02, 3.9),
            vec3(HX + 1.2, -0.02, -3.9),
            vec3(HX, -0.02, -3.9),
        ],
        [vec2(0.0, 6.5), vec2(1.0, 6.5), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        dusk,
    );
    let shadow = rgb(34, 22, 30);
    porch.cuboid(vec3(HX + 1.2, -0.11, 0.0), vec3(0.06, 0.2, 7.8), 0.0, shadow, 1.0);
    for z in [-3.7f32, -1.25, 1.25, 3.7] {
        porch.cuboid(vec3(HX + 1.14, 1.4, z), vec3(0.11, 2.8, 0.11), 0.0, shadow, 1.0);
    }
    porch.cuboid(vec3(HX + 1.14, 2.72, 0.0), vec3(0.12, 0.16, 7.8), 0.0, shadow, 1.0);
    if medium {
        // A hitching rail between two of the posts.
        porch.cuboid(vec3(HX + 1.14, 0.95, 2.475), vec3(0.07, 0.07, 2.45), 0.0, shadow, 1.0);
        porch.cuboid(vec3(HX + 1.14, 0.95, -2.475), vec3(0.07, 0.07, 2.45), 0.0, shadow, 1.0);
    }
    add_glow(kit, porch, boards_tex);

    // Horns over the doors, on a wooden shield.
    if medium {
        let w = &walls()[3];
        let c = on(w, HZ, 2.74, 0.0);
        wall_box(&mut p.wood, w, HZ, 2.74, 0.02, vec3(0.3, 0.36, 0.04), rgb(120, 78, 48));
        p.plain.cuboid(c + w.inward * 0.07, vec3(0.06, 0.13, 0.2), 0.0, rgb(214, 200, 176), 1.0);
        let steps = if detailed { 7 } else { 4 };
        for s in [-1.0f32, 1.0] {
            let at = |t: f32| {
                c + w.inward * (0.07 + 0.1 * t * t)
                    + Vec3::Z * s * (0.1 + 0.62 * t)
                    + Vec3::Y * (0.03 - 0.1 * (t * PI).sin() + 0.34 * t * t * t)
            };
            for k in 0..steps {
                let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
                let tone = 214.0 - 90.0 * t0;
                tube(
                    &mut p.plain,
                    at(t0),
                    at(t1),
                    0.04 * (1.0 - t0 * 0.85),
                    8,
                    rgb(tone as u8, (tone * 0.93) as u8, (tone * 0.8) as u8),
                );
            }
        }
    }
}

/// Short curtains gathered at each side of a window on a brass rod, a
/// valance across its top.
fn curtains(p: &mut Parts, w: &Wall, h: (f32, f32, f32, f32)) {
    let (a, b, _, head) = h;
    let rod = head + 0.02;
    tube(
        &mut p.brass,
        on(w, a - 0.12, rod, 0.07),
        on(w, b + 0.12, rod, 0.07),
        0.012,
        6,
        rgb(214, 166, 76),
    );
    let reds = [rgb(150, 44, 38), rgb(112, 30, 28)];
    let mut fold = |from: f32, to: f32, bottom: f32, folds: usize| {
        for k in 0..folds {
            let (t0, t1) = (k as f32 / folds as f32, (k + 1) as f32 / folds as f32);
            let (x0, x1) = (from + (to - from) * t0, from + (to - from) * t1);
            let (o0, o1) = (0.05 + 0.03 * (k % 2) as f32, 0.05 + 0.03 * ((k + 1) % 2) as f32);
            let (p0, p1) = (on(w, x0, bottom, o0), on(w, x1, bottom, o1));
            let (p2, p3) = (on(w, x1, rod, o1), on(w, x0, rod, o0));
            p.plain.quad([p0, p1, p2, p3], [Vec2::ZERO; 4], reds[k % 2]);
        }
    };
    fold(a - 0.1, a + 0.26, h.2 - 0.05, 6);
    fold(b - 0.26, b + 0.1, h.2 - 0.05, 6);
    fold(a + 0.26, b - 0.26, head - 0.22, 10);
}

/// The bar along the back wall: the counter with its panels, top and
/// brass foot rail; behind it the back bar with the great mirror in its
/// carved frame, columns, shelves of bottles and a crown.
fn bar(p: &mut Parts, kit: &mut Kit, quality: Quality, mirror_tex: Option<usize>) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 16 } else { 10 };
    let w = &walls()[0];
    let (mahogany, dark, pale) = (rgb(150, 92, 58), rgb(104, 62, 40), rgb(186, 122, 78));
    let brass = rgb(220, 170, 76);

    // The counter: a plinth, the body with raised panels between
    // pilasters, a thick top with a rounded edge.
    const FRONT: f32 = 1.4;
    wall_box(&mut p.wood, w, HX, 0.06, FRONT - 0.26, vec3(5.64, 0.12, 0.56), dark);
    wall_box(&mut p.wood, w, HX, 0.57, FRONT - 0.25, vec3(5.6, 0.92, 0.5), mahogany);
    wall_box(&mut p.wood, w, HX, 1.065, FRONT - 0.21, vec3(5.8, 0.07, 0.68), pale);
    tube(
        &mut p.wood,
        on(w, HX - 2.9, 1.065, FRONT + 0.13),
        on(w, HX + 2.9, 1.065, FRONT + 0.13),
        0.035,
        8,
        pale,
    );
    wall_box(&mut p.wood, w, HX, 0.99, FRONT + 0.015, vec3(5.64, 0.06, 0.03), dark);
    let panels = 7;
    for k in 0..=panels {
        let x = HX - 2.75 + 5.5 * k as f32 / panels as f32;
        wall_box(&mut p.wood, w, x, 0.56, FRONT + 0.015, vec3(0.1, 0.84, 0.03), dark);
        if k < panels && medium {
            let mid = x + 5.5 / panels as f32 / 2.0;
            wall_box(&mut p.wood, w, mid, 0.56, FRONT + 0.008, vec3(0.56, 0.62, 0.016), pale);
            wall_box(&mut p.wood, w, mid, 0.56, FRONT + 0.016, vec3(0.44, 0.5, 0.016), mahogany);
        }
    }
    // The brass foot rail on its brackets.
    let rail = |x: f32| on(w, HX + x, 0.2, FRONT + 0.2);
    tube(&mut p.brass, rail(-2.7), rail(2.7), 0.024, 10, brass);
    for k in 0..6 {
        let x = -2.7 + 5.4 * k as f32 / 5.0;
        tube(&mut p.brass, rail(x), on(w, HX + x, 0.14, FRONT), 0.014, 6, brass);
        p.brass.lathe(
            rail(x) - Vec3::Y * 0.2,
            &[(0.0, 0.03), (0.01, 0.012), (0.18, 0.012)],
            8,
            brass,
        );
    }

    // The back bar: a cabinet with doors, its top, the columns.
    wall_box(&mut p.wood, w, HX, 0.5, 0.25, vec3(6.1, 1.0, 0.5), mahogany);
    wall_box(&mut p.wood, w, HX, 1.025, 0.27, vec3(6.2, 0.05, 0.56), pale);
    if medium {
        for k in 0..8 {
            let x = HX - 3.05 + 6.1 * (k as f32 + 0.5) / 8.0;
            wall_box(&mut p.wood, w, x, 0.5, 0.505, vec3(0.6, 0.76, 0.016), dark);
            wall_box(&mut p.wood, w, x, 0.5, 0.512, vec3(0.46, 0.6, 0.016), mahogany);
            p.brass.lathe(
                on(w, x + 0.2, 0.62, 0.52),
                &[(0.0, 0.012), (0.012, 0.016), (0.024, 0.0)],
                6,
                brass,
            );
        }
    }
    // The back of the shelves, a dark board.
    wall_box(&mut p.wood, w, HX, 1.78, 0.02, vec3(6.1, 1.46, 0.04), dark);
    for x in [-3.0f32, -1.45, 1.45, 3.0] {
        turned(&mut p.wood, on(w, HX + x, 1.05, 0.3), 1.45, 0.055, segs, pale);
    }
    // The crown: an entablature, a cornice, a stepped pediment over the
    // mirror with a carved shell in its middle.
    wall_box(&mut p.wood, w, HX, 2.56, 0.2, vec3(6.2, 0.12, 0.4), mahogany);
    wall_box(&mut p.wood, w, HX, 2.645, 0.23, vec3(6.3, 0.05, 0.46), pale);
    wall_box(&mut p.wood, w, HX, 2.71, 0.16, vec3(3.0, 0.08, 0.3), mahogany);
    wall_box(&mut p.wood, w, HX, 2.79, 0.14, vec3(2.0, 0.08, 0.26), mahogany);
    if medium {
        disc_facing(&mut p.brass, on(w, HX, 2.78, 0.275), w.inward, 0.12, segs, brass);
        for k in 0..12 {
            let x = HX - 2.9 + 5.8 * k as f32 / 11.0;
            wall_box(&mut p.wood, w, x, 2.47, 0.36, vec3(0.1, 0.06, 0.08), pale);
        }
    }

    // The mirror in its frame.
    let mut glass = MeshBuilder::default();
    let c = on(w, HX, 1.8, 0.058);
    // It shows the lit room, so it is not dimmed by the shade it hangs in.
    crate::room::picture(&mut glass, c, w.along, Vec3::Y, 2.6, 1.3, rgb(200, 192, 182));
    kit.add(glass, mirror_tex, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Solid);
    for sx in [-1.0f32, 1.0] {
        wall_box(&mut p.wood, w, HX + sx * 1.33, 1.8, 0.06, vec3(0.08, 1.42, 0.06), pale);
    }
    for y in [1.13f32, 2.47] {
        wall_box(&mut p.wood, w, HX, y, 0.06, vec3(2.74, 0.08, 0.06), pale);
    }
    if medium {
        for (sx, sy) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let at = on(w, HX + sx * 1.33, 1.8 + sy * 0.67, 0.09);
            disc_facing(&mut p.brass, at, w.inward, 0.045, 10, brass);
        }
    }

    // Shelves of bottles each side of the mirror, more on the cabinet.
    let count = if detailed { 10 } else { 8 };
    let bsegs = 6;
    for sx in [-1.0f32, 1.0] {
        let mid = HX + sx * 2.22;
        for (k, y) in [1.5f32, 1.98].iter().enumerate() {
            wall_box(&mut p.wood, w, mid, *y, 0.16, vec3(1.42, 0.035, 0.26), pale);
            if medium || k == 0 {
                let from = on(w, mid - 0.6 + 0.03 * k as f32, y + 0.018, 0.17);
                bottles(&mut p.glass, from, w.along * (1.2 / count as f32 / 0.11), count, bsegs);
            }
        }
        if medium {
            let from = on(w, mid - 0.55, 1.05, 0.2);
            bottles(&mut p.glass, from, w.along * (1.1 / 7.0 / 0.11), 7, bsegs);
        }
    }

    // On the counter: bottles, a row of glasses, the till.
    if medium {
        bottles(&mut p.glass, on(w, HX - 1.5, 1.1, FRONT - 0.3), w.along, 3, bsegs);
        for k in 0..6 {
            p.glass.lathe(
                on(w, HX + 0.5 + 0.1 * k as f32, 1.1, FRONT - 0.36 + 0.07 * (k % 2) as f32),
                &[(0.0, 0.024), (0.075, 0.031), (0.077, 0.027), (0.012, 0.02)],
                8,
                rgb(190, 200, 205),
            );
        }
        // The till: a brass box with a rounded top and a drawer.
        let at = HX + 2.2;
        wall_box(&mut p.wood, w, at, 1.14, FRONT - 0.25, vec3(0.44, 0.08, 0.4), dark);
        wall_box(&mut p.brass, w, at, 1.3, FRONT - 0.27, vec3(0.38, 0.24, 0.3), brass);
        tube(
            &mut p.brass,
            on(w, at - 0.19, 1.42, FRONT - 0.3),
            on(w, at + 0.19, 1.42, FRONT - 0.3),
            0.12,
            12,
            brass,
        );
        for sx in [-1.0f32, 1.0] {
            disc_facing(
                &mut p.brass,
                on(w, at + sx * 0.19, 1.42, FRONT - 0.3),
                w.along * sx,
                0.12,
                12,
                brass,
            );
        }
        for row in 0..3 {
            for k in 0..5 {
                let b = on(
                    w,
                    at - 0.12 + 0.06 * k as f32,
                    1.24 + 0.05 * row as f32,
                    FRONT - 0.1 - 0.02 * row as f32,
                );
                disc_facing(
                    &mut p.plain,
                    b,
                    (w.inward + Vec3::Y * 0.4).normalize(),
                    0.018,
                    8,
                    rgb(236, 228, 210),
                );
            }
        }
    }

    // Stools before the bar: a round seat on a turned leg and a foot ring.
    for (k, x) in [-2.1f32, -0.7, 0.7, 2.1].iter().enumerate() {
        if !medium && k % 2 == 1 {
            continue;
        }
        let at = on(w, HX + x, 0.0, FRONT + 0.52);
        p.wood.lathe(
            at,
            &[(0.0, 0.17), (0.03, 0.16), (0.05, 0.04), (0.36, 0.03), (0.66, 0.045), (0.7, 0.12)],
            segs,
            dark,
        );
        p.wood.lathe(
            at + Vec3::Y * 0.7,
            &[(0.0, 0.15), (0.015, 0.17), (0.05, 0.17), (0.065, 0.15)],
            segs,
            rgb(150, 60, 40),
        );
        if detailed {
            ring(&mut p.brass, at + Vec3::Y * 0.26, Vec3::Y, 0.13, 0.01, 10, brass);
        }
    }

    // Two oil lamps hang over the bar from the beams.
    for x in [-1.6f32, 1.6] {
        let at = vec3(x, 2.18, -HZ + 1.25);
        tube(
            &mut p.iron,
            at + Vec3::Y * 0.3,
            vec3(x, HEIGHT - 0.24, at.z),
            0.006,
            5,
            rgb(30, 27, 25),
        );
        p.iron.lathe(
            at + Vec3::Y * 0.22,
            &[(0.0, 0.17), (0.01, 0.16), (0.05, 0.06), (0.08, 0.02)],
            segs,
            rgb(40, 60, 44),
        );
        let flame = oil_lamp(p, at, segs);
        for s in [-1.0f32, 1.0] {
            tube(
                &mut p.brass,
                at + vec3(s * 0.05, 0.05, 0.0),
                at + vec3(s * 0.15, 0.23, 0.0),
                0.004,
                4,
                brass,
            );
        }
        p.halos.push((flame, 0.3, Color::new(1.0, 0.72, 0.4, 0.5)));
    }
}

/// The upright piano against the front wall, its stool, a painting over it.
fn piano(p: &mut Parts, w: &Wall, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let segs: u32 = if quality >= Quality::High { 14 } else { 8 };
    let (case, dark, pale) = (rgb(96, 56, 36), rgb(64, 36, 24), rgb(138, 84, 52));
    let brass = rgb(220, 170, 76);
    let m = HX;
    wall_box(&mut p.wood, w, m, 0.06, 0.21, vec3(1.54, 0.12, 0.42), dark);
    wall_box(&mut p.wood, w, m, 0.72, 0.2, vec3(1.5, 1.2, 0.36), case);
    wall_box(&mut p.wood, w, m, 1.34, 0.21, vec3(1.58, 0.04, 0.44), dark);
    // The key bed with its cheeks, the fall board over the keys.
    wall_box(&mut p.wood, w, m, 0.7, 0.52, vec3(1.5, 0.08, 0.3), case);
    for s in [-1.0f32, 1.0] {
        wall_box(&mut p.wood, w, m + s * 0.71, 0.79, 0.5, vec3(0.08, 0.12, 0.3), dark);
        turned(&mut p.wood, on(w, m + s * 0.69, 0.0, 0.62), 0.66, 0.032, segs, dark);
    }
    wall_box(&mut p.wood, w, m, 0.82, 0.4, vec3(1.34, 0.12, 0.03), dark);
    // The keys, lying flat.
    let c = on(w, m, 0.742, 0.545);
    let (r, u) = (-w.along * 0.67, w.inward * 0.075);
    p.sheet.quad(
        [c - r + u, c + r + u, c + r - u, c - r - u],
        [
            vec2(KEYS[0], KEYS[3]),
            vec2(KEYS[2], KEYS[3]),
            vec2(KEYS[2], KEYS[1]),
            vec2(KEYS[0], KEYS[1]),
        ],
        WHITE,
    );
    // Panels on the front, the music desk and its page.
    wall_box(&mut p.wood, w, m, 1.1, 0.385, vec3(1.26, 0.36, 0.014), pale);
    wall_box(&mut p.wood, w, m, 1.1, 0.392, vec3(1.14, 0.26, 0.014), case);
    wall_box(&mut p.wood, w, m, 0.36, 0.385, vec3(1.26, 0.4, 0.014), pale);
    wall_box(&mut p.wood, w, m, 0.36, 0.392, vec3(1.14, 0.3, 0.014), case);
    wall_box(&mut p.wood, w, m, 0.93, 0.42, vec3(0.7, 0.02, 0.06), dark);
    if medium {
        let up = (Vec3::Y - w.inward * 0.18).normalize();
        decal(&mut p.sheet, on(w, m, 1.06, 0.425), -w.along, up, vec2(0.34, 0.24), MUSIC);
        // Two brass pedals, and a candle on a brass arm at each side.
        for s in [-1.0f32, 1.0] {
            wall_box(&mut p.brass, w, m + s * 0.07, 0.03, 0.44, vec3(0.035, 0.014, 0.1), brass);
            let arm = on(w, m + s * 0.5, 1.12, 0.4);
            tube(&mut p.brass, arm, arm + w.inward * 0.1, 0.007, 5, brass);
            p.brass.lathe(
                arm + w.inward * 0.1,
                &[(0.0, 0.0), (0.0, 0.03), (0.012, 0.022)],
                8,
                brass,
            );
            p.plain.lathe(
                arm + w.inward * 0.1,
                &[(0.0, 0.011), (0.1, 0.011)],
                6,
                rgb(236, 226, 200),
            );
            p.glow.lathe(
                arm + w.inward * 0.1 + Vec3::Y * 0.1,
                &[(0.0, 0.007), (0.012, 0.01), (0.04, 0.0)],
                6,
                rgb(255, 214, 130),
            );
            p.halos.push((
                arm + w.inward * 0.1 + Vec3::Y * 0.12,
                0.1,
                Color::new(1.0, 0.75, 0.4, 0.45),
            ));
        }
        // On the lid: an oil lamp, a bottle and a glass.
        let flame = oil_lamp(p, on(w, m - 0.5, 1.36, 0.2), segs);
        p.halos.push((flame, 0.24, Color::new(1.0, 0.7, 0.36, 0.5)));
        bottles(&mut p.glass, on(w, m + 0.45, 1.36, 0.2), w.along, 1, 8);
        p.glass.lathe(
            on(w, m + 0.3, 1.36, 0.26),
            &[(0.0, 0.024), (0.075, 0.031), (0.077, 0.027), (0.012, 0.02)],
            8,
            rgb(190, 200, 205),
        );
    }
    // The stool: a round seat that screws up and down, on three feet.
    let at = on(w, m, 0.0, 1.0);
    p.wood.lathe(
        at,
        &[
            (0.1, 0.05),
            (0.16, 0.03),
            (0.36, 0.028),
            (0.44, 0.06),
            (0.46, 0.17),
            (0.5, 0.18),
            (0.52, 0.16),
        ],
        segs,
        dark,
    );
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.5;
        let dir = vec3(a.cos(), 0.0, a.sin());
        tube(&mut p.wood, at + Vec3::Y * 0.13, at + dir * 0.2 + Vec3::Y * 0.015, 0.02, 6, dark);
    }
    // The painting in a gilt frame.
    let c = on(w, m, 2.16, 0.03);
    decal(&mut p.sheet, c, -w.along, Vec3::Y, vec2(1.2, 0.72), PAINTING);
    let gilt = rgb(196, 150, 70);
    for s in [-1.0f32, 1.0] {
        wall_box(&mut p.brass, w, m + s * 0.63, 2.16, 0.03, vec3(0.07, 0.86, 0.06), gilt);
        wall_box(&mut p.brass, w, m, 2.16 + s * 0.395, 0.03, vec3(1.33, 0.07, 0.06), gilt);
    }
    // A woven rug under the stool.
    if medium {
        let c = on(w, m, 0.004, 1.05);
        let (r, u) = (w.along * 1.25, w.inward * 0.7);
        p.sheet.quad(
            [c - r - u, c - r + u, c + r + u, c + r - u],
            [
                vec2(RUG[0], RUG[1]),
                vec2(RUG[2], RUG[1]),
                vec2(RUG[2], RUG[3]),
                vec2(RUG[0], RUG[3]),
            ],
            WHITE,
        );
    }
}

/// The pot-belly stove before the left wall, on a stone slab, its pipe
/// up to the ceiling and out through the wall, logs stacked beside it.
fn pot_belly(p: &mut Parts, at: Vec3, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let segs: u32 = if quality >= Quality::High { 22 } else { 12 };
    let iron = rgb(36, 33, 32);
    p.plain.cuboid(at + Vec3::Y * 0.02, vec3(1.2, 0.04, 1.3), 0.0, rgb(120, 112, 104), 1.0);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + 0.785;
        let dir = vec3(a.cos(), 0.0, a.sin());
        tube(
            &mut p.iron,
            at + dir * 0.24 + Vec3::Y * 0.04,
            at + dir * 0.17 + Vec3::Y * 0.2,
            0.022,
            6,
            iron,
        );
    }
    p.iron.lathe(
        at,
        &[
            (0.17, 0.0),
            (0.17, 0.2),
            (0.2, 0.235),
            (0.24, 0.2),
            (0.3, 0.22),
            (0.42, 0.29),
            (0.55, 0.315),
            (0.68, 0.29),
            (0.8, 0.225),
            (0.86, 0.2),
            (0.9, 0.24),
            (0.94, 0.2),
            (0.98, 0.14),
            (1.03, 0.085),
        ],
        segs,
        iron,
    );
    // The pipe: up, then back through the wall.
    let (top, bend) = (at + Vec3::Y * 1.03, vec3(at.x, 2.5, at.z));
    tube(&mut p.iron, top, bend, 0.07, segs, rgb(44, 41, 40));
    tube(&mut p.iron, bend, vec3(-HX, 2.62, at.z), 0.07, segs, rgb(44, 41, 40));
    for y in [1.5f32, 2.1] {
        p.iron.frustum_at(vec3(at.x, y, at.z), 0.0, 0.076, 0.03, 0.076, segs, iron);
    }
    // The door, its window red with the fire behind iron bars.
    let face = at + vec3(0.322, 0.55, 0.0);
    p.iron.cuboid(face - Vec3::X * 0.02, vec3(0.04, 0.26, 0.24), 0.0, rgb(48, 44, 42), 1.0);
    p.glow.cuboid(face + Vec3::X * 0.002, vec3(0.006, 0.15, 0.15), 0.0, rgb(255, 136, 40), 1.0);
    p.glow.cuboid(
        face + vec3(0.003, -0.02, 0.0),
        vec3(0.006, 0.07, 0.09),
        0.0,
        rgb(255, 214, 110),
        1.0,
    );
    for k in -1..=1 {
        p.iron.cuboid(
            face + vec3(0.008, 0.0, k as f32 * 0.05),
            vec3(0.008, 0.15, 0.012),
            0.0,
            iron,
            1.0,
        );
    }
    p.iron.cuboid(face + vec3(0.0, -0.22, 0.0), vec3(0.03, 0.08, 0.16), 0.0, rgb(48, 44, 42), 1.0);
    p.halos.push((face + Vec3::X * 0.05, 0.4, Color::new(1.0, 0.5, 0.16, 0.5)));
    if medium {
        // Split logs stacked by the stove, a brass scuttle of coal.
        for row in 0..3 {
            for k in 0..(4 - row) {
                let z = at.z + 0.75 + (k as f32 + row as f32 * 0.5) * 0.14;
                let y = 0.1 + row as f32 * 0.12;
                let (a, b) = (vec3(-HX + 0.1, y, z), vec3(-HX + 0.55, y, z));
                tube(&mut p.wood, a, b, 0.06, 7, rgb(150, 104, 66));
                disc_facing(
                    &mut p.plain,
                    b + Vec3::X * 0.001,
                    Vec3::X,
                    0.06,
                    7,
                    rgb(196, 160, 110),
                );
            }
        }
        let c = at + vec3(0.1, 0.04, -0.62);
        p.brass.lathe(
            c,
            &[(0.0, 0.1), (0.02, 0.12), (0.22, 0.17), (0.24, 0.16)],
            12,
            rgb(150, 96, 56),
        );
        p.plain.disc(c + Vec3::Y * 0.2, 0.15, 12, rgb(20, 18, 18));
    }
}

/// What stands in the corners and hangs on the walls: card tables,
/// barrels, crates, the staff door, posters, a wagon wheel, a hat shelf.
fn furnishings(p: &mut Parts, walls: &[Wall; 4], quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 18 } else { 10 };
    card_table(p, vec3(-4.25, 0.0, 2.75), 0.3, quality);
    card_table(p, vec3(4.25, 0.0, 2.75), 1.4, quality);

    // Barrels in the back left corner, one lying on a cradle.
    barrel(p, vec3(-HX + 0.5, 0.0, -HZ + 0.5), segs);
    barrel(p, vec3(-HX + 0.48, 0.0, -HZ + 1.25), segs);
    if medium {
        barrel(p, vec3(-HX + 1.2, 0.0, -HZ + 0.45), segs);
        barrel(p, vec3(-HX + 0.7, 0.9, -HZ + 0.62), segs);
    }
    // Crates and sacks in the back right corner, by the staff door.
    let crate_wood = rgb(214, 176, 132);
    p.planks.cuboid(vec3(HX - 0.42, 0.3, -HZ + 1.75), vec3(0.66, 0.6, 0.7), 0.1, crate_wood, 1.6);
    if medium {
        p.planks.cuboid(
            vec3(HX - 0.42, 0.82, -HZ + 1.72),
            vec3(0.5, 0.44, 0.52),
            -0.2,
            crate_wood,
            1.6,
        );
        p.planks.cuboid(vec3(HX - 0.4, 0.25, -HZ + 2.5), vec3(0.5, 0.5, 0.5), 0.5, crate_wood, 1.6);
        for (k, (x, y, z)) in
            [(0.5f32, 0.14f32, 0.42f32), (0.52, 0.4, 0.44), (1.0, 0.13, 0.4)].iter().enumerate()
        {
            crate::halls::cushion(
                &mut p.plain,
                vec3(HX - x, *y, -HZ + z),
                vec3(0.44, 0.26, 0.7),
                0.2 * k as f32,
                rgb(176, 150, 108),
            );
        }
    }
    // The staff door: boards with a brace across them, a brass knob.
    {
        let w = &walls[0];
        let (m, trim) = (HX + 4.5, rgb(132, 92, 60));
        wall_box(&mut p.planks, w, m, 1.0, 0.02, vec3(0.9, 2.0, 0.04), rgb(190, 130, 96));
        for x in [-0.5f32, 0.5] {
            wall_box(&mut p.wood, w, m + x, 1.03, 0.025, vec3(0.1, 2.06, 0.05), trim);
        }
        wall_box(&mut p.wood, w, m, 2.08, 0.03, vec3(1.2, 0.12, 0.06), trim);
        for y in [0.35f32, 1.65] {
            wall_box(&mut p.wood, w, m, y, 0.045, vec3(0.88, 0.12, 0.02), trim);
        }
        p.brass.lathe(
            on(w, m - 0.34, 1.0, 0.04),
            &[(0.0, 0.0), (0.0, 0.03), (0.02, 0.035), (0.04, 0.0)],
            8,
            rgb(220, 170, 76),
        );
    }
    // A brass spittoon at the end of the bar.
    if medium {
        p.brass.lathe(
            vec3(-3.15, 0.0, -HZ + 1.75),
            &[(0.0, 0.09), (0.02, 0.11), (0.1, 0.12), (0.15, 0.06), (0.19, 0.11), (0.2, 0.1)],
            12,
            rgb(214, 160, 70),
        );
    }

    // The left wall: two posters, a wagon wheel, a shelf with a hat and
    // a coil of rope on a peg.
    let w = &walls[2];
    for (k, (z, tilt)) in [(-0.95f32, 0.03f32), (0.95, -0.04), (-1.4, -0.05)].iter().enumerate() {
        if k == 2 && !medium {
            continue;
        }
        let y = 1.62 - 0.1 * (k % 2) as f32;
        let c = on(w, HZ - z, y, 0.006 + 0.002 * k as f32);
        let up = (Vec3::Y + w.along * *tilt).normalize();
        let right = up.cross(w.inward);
        decal(&mut p.sheet, c, right, up, vec2(0.42, 0.58), POSTER);
        p.iron.cuboid(
            c + up * 0.26 + w.inward * 0.004,
            vec3(0.012, 0.012, 0.012),
            0.0,
            rgb(40, 36, 34),
            1.0,
        );
    }
    let wheel_segs = if detailed { 24 } else { 14 };
    wagon_wheel(
        &mut p.wood,
        &mut p.iron,
        on(w, HZ - 2.95, 1.95, 0.1),
        w.inward,
        0.6,
        12,
        wheel_segs,
    );
    {
        let m = HZ + 2.9;
        wall_box(&mut p.wood, w, m, 1.72, 0.1, vec3(0.9, 0.035, 0.2), rgb(132, 92, 60));
        for x in [-0.36f32, 0.36] {
            wall_box(&mut p.wood, w, m + x, 1.64, 0.06, vec3(0.04, 0.14, 0.12), rgb(104, 62, 40));
        }
        // The hat, the lamp's light on its crown.
        let felt = rgb(120, 84, 56);
        p.plain.lathe(
            on(w, m - 0.15, 1.74, 0.12),
            &[(0.0, 0.2), (0.012, 0.205), (0.02, 0.1), (0.1, 0.09), (0.13, 0.075), (0.14, 0.03)],
            segs,
            felt,
        );
        p.plain.frustum_at(
            on(w, m - 0.15, 1.762, 0.12),
            0.0,
            0.102,
            0.025,
            0.1,
            segs,
            rgb(40, 28, 22),
        );
        if medium {
            tube(
                &mut p.wood,
                on(w, m + 0.2, 1.5, 0.0),
                on(w, m + 0.2, 1.52, 0.1),
                0.014,
                6,
                rgb(104, 62, 40),
            );
            for k in 0..3 {
                let c = on(w, m + 0.2, 1.33 + 0.012 * k as f32, 0.04 + 0.02 * k as f32);
                ring(
                    &mut p.plain,
                    c,
                    w.inward,
                    0.17 - 0.008 * k as f32,
                    0.012,
                    12,
                    rgb(190, 160, 110),
                );
            }
        }
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: a wagon wheel hung flat on chains from the
/// beam, three shaded oil lamps under it, small ones standing on its rim.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let medium = quality >= Quality::Medium;
    let segs: u32 = if quality != Quality::Low { 28 } else { 16 };
    let mut wood = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut shades = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let radius = reach + 0.2;
    let wheel = vec3(0.0, LAMP_Y + 0.46, 0.0);
    wagon_wheel(&mut wood, &mut iron, wheel, Vec3::Y, radius, 8, segs);
    // Chains from the rim to a ring under the beam, and a rod to the hub.
    let black = rgb(34, 31, 30);
    let hook = vec3(0.0, HEIGHT - 0.34, 0.0);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + 0.785;
        let from = wheel + vec3(a.cos(), 0.0, a.sin()) * (radius - 0.03) + Vec3::Y * 0.03;
        let links = if medium { 7 } else { 1 };
        for l in 0..links {
            let (t0, t1) = (l as f32 / links as f32, (l + 1) as f32 / links as f32);
            let r = if l % 2 == 0 { 0.008 } else { 0.005 };
            tube(&mut iron, from.lerp(hook, t0), from.lerp(hook, t1), r, 5, black);
        }
    }
    tube(&mut iron, hook, vec3(0.0, HEIGHT - 0.24, 0.0), 0.012, 6, black);
    iron.lathe(
        hook - Vec3::Y * 0.02,
        &[(0.0, 0.0), (0.0, 0.035), (0.04, 0.035), (0.04, 0.0)],
        10,
        black,
    );

    let tin = rgb(34, 66, 46);
    let gold = rgb(220, 170, 76);
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // The shade: green enamel outside, white within, a brass collar.
        shades.lathe(
            at,
            &[
                (0.0, 0.17),
                (0.012, 0.166),
                (0.05, 0.12),
                (0.09, 0.07),
                (0.115, 0.05),
                (0.125, 0.046),
            ],
            segs,
            tin,
        );
        glow.frustum_at(at, 0.003, 0.158, 0.075, 0.066, segs, rgb(255, 222, 160));
        glow.disc(at + Vec3::Y * 0.075, 0.066, segs, rgb(255, 222, 160));
        glow.disc(at + Vec3::Y * 0.05, 0.035, 14, rgb(255, 250, 232));
        brass.lathe(
            at + Vec3::Y * 0.12,
            &[(0.0, 0.05), (0.02, 0.052), (0.03, 0.04), (0.045, 0.034)],
            segs / 2,
            gold,
        );
        // The chimney through the shade's top, the font over it, and the
        // bail it hangs by.
        glow.lathe(
            at + Vec3::Y * 0.165,
            &[(0.0, 0.03), (0.035, 0.04), (0.08, 0.03), (0.14, 0.022)],
            segs / 2,
            rgb(255, 200, 120),
        );
        let top = at + Vec3::Y * 0.36;
        for s in [-1.0f32, 1.0] {
            let side = vec3(0.0, 0.0, s);
            tube(
                &mut brass,
                at + side * 0.165 + Vec3::Y * 0.01,
                at + side * 0.12 + Vec3::Y * 0.25,
                0.004,
                5,
                gold,
            );
            tube(&mut brass, at + side * 0.12 + Vec3::Y * 0.25, top, 0.004, 5, gold);
        }
        brass.lathe(
            top - Vec3::Y * 0.012,
            &[(0.0, 0.0), (0.0, 0.018), (0.02, 0.018), (0.03, 0.0)],
            8,
            gold,
        );
        tube(&mut iron, top, vec3(x, wheel.y, 0.0), 0.005, 5, black);
    }
    if medium {
        // Small lamps standing on the rim, between the chains.
        for k in 0..4 {
            let a = k as f32 * FRAC_PI_2;
            let at = wheel + vec3(a.cos(), 0.0, a.sin()) * (radius - 0.03) + Vec3::Y * 0.03;
            brass.lathe(at, &[(0.0, 0.03), (0.01, 0.034), (0.03, 0.02), (0.045, 0.026)], 10, gold);
            glow.lathe(
                at + Vec3::Y * 0.045,
                &[(0.0, 0.02), (0.03, 0.03), (0.07, 0.024), (0.12, 0.016)],
                10,
                rgb(255, 204, 124),
            );
            kit.glow(at + Vec3::Y * 0.09, 0.14, Color::new(1.0, 0.72, 0.38, 0.45), true);
        }
    }
    kit.add(wood, None, Surface::lit(0.25, 20.0, 0.05, 0.1), Layer::Lamp);
    kit.add(iron, None, Surface::lit(0.4, 24.0, 0.05, 0.1), Layer::Lamp);
    kit.add(brass, None, Surface::lit(1.2, 70.0, 0.1, 0.5), Layer::Lamp);
    kit.add(shades, None, Surface::lit(0.7, 50.0, 0.15, 0.3), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    gradient(wall, rgb(132, 88, 54), rgb(84, 52, 32), 6);
    // The boards of the wall.
    for k in 0..22 {
        let x = wall.x + wall.w * k as f32 / 22.0;
        draw_line(x, wall.y, x, wall.y + wall.h, 1.0, rgba(40, 22, 12, 0.5));
    }
    // The doorway on the desert at dusk: sky, mesas, a cactus.
    let door =
        Rect::new(wall.x + wall.w * 0.62, wall.y + wall.h * 0.2, wall.w * 0.24, wall.h * 0.8);
    let sky = Rect::new(door.x, door.y, door.w, door.h * 0.46);
    gradient(sky, rgb(56, 34, 96), rgb(255, 140, 60), 9);
    draw_circle(door.x + door.w * 0.5, sky.y + sky.h, door.w * 0.2, rgba(255, 214, 130, 0.55));
    let ground = Rect::new(door.x, sky.y + sky.h, door.w, door.h - sky.h);
    gradient(ground, rgb(120, 60, 60), rgb(44, 26, 36), 4);
    let mesa = rgb(96, 44, 76);
    let base = sky.y + sky.h;
    quad(
        vec2(door.x, base),
        vec2(door.x, base - door.h * 0.14),
        vec2(door.x + door.w * 0.3, base - door.h * 0.14),
        vec2(door.x + door.w * 0.38, base),
        mesa,
    );
    quad(
        vec2(door.x + door.w * 0.66, base),
        vec2(door.x + door.w * 0.72, base - door.h * 0.09),
        vec2(door.x + door.w, base - door.h * 0.09),
        vec2(door.x + door.w, base),
        mesa,
    );
    let cactus = rgb(20, 14, 24);
    let cx = door.x + door.w * 0.76;
    draw_rectangle(cx - 1.5, base - door.h * 0.2, 3.0, door.h * 0.34, cactus);
    draw_rectangle(cx - 5.0, base - door.h * 0.1, 4.0, 2.0, cactus);
    draw_rectangle(cx - 5.5, base - door.h * 0.17, 2.0, door.h * 0.07, cactus);
    draw_rectangle(cx + 1.0, base - door.h * 0.05, 4.5, 2.0, cactus);
    draw_rectangle(cx + 4.0, base - door.h * 0.13, 2.0, door.h * 0.08, cactus);
    // The frame and the batwing doors.
    let frame = rgb(70, 42, 26);
    draw_rectangle_lines(door.x - 1.5, door.y - 1.5, door.w + 3.0, door.h + 3.0, 3.0, frame);
    let leaf = rgb(150, 92, 52);
    for (x, w) in [(door.x, door.w * 0.47), (door.x + door.w * 0.53, door.w * 0.47)] {
        let (top, h) = (door.y + door.h * 0.52, door.h * 0.32);
        draw_rectangle(x, top, w, h, leaf);
        for k in 1..5 {
            let y = top + h * k as f32 / 5.0;
            draw_line(x + 1.0, y, x + w - 1.0, y, 1.0, rgb(96, 56, 32));
        }
    }
    // The bar's mirror in its frame, bottles on a shelf beside it.
    let glass =
        Rect::new(wall.x + wall.w * 0.08, wall.y + wall.h * 0.3, wall.w * 0.3, wall.h * 0.36);
    draw_rectangle(glass.x - 2.0, glass.y - 2.0, glass.w + 4.0, glass.h + 4.0, rgb(92, 52, 30));
    gradient(glass, rgb(92, 84, 80), rgb(150, 124, 100), 4);
    draw_circle(glass.x + glass.w * 0.5, glass.y + glass.h * 0.45, 3.0, rgba(255, 214, 140, 0.8));
    draw_rectangle(
        wall.x + wall.w * 0.41,
        wall.y + wall.h * 0.62,
        wall.w * 0.16,
        2.0,
        rgb(92, 52, 30),
    );
    for k in 0..5 {
        let x = wall.x + wall.w * (0.42 + k as f32 * 0.03);
        let c = [rgb(40, 110, 50), rgb(160, 90, 30), rgb(130, 30, 30)][k % 3];
        draw_rectangle(x, wall.y + wall.h * 0.47, 2.5, wall.h * 0.15, c);
    }
    // The counter along the wall's foot, its brass rail.
    draw_rectangle(wall.x, wall.y + wall.h * 0.78, wall.w * 0.58, wall.h * 0.22, rgb(96, 54, 32));
    draw_rectangle(wall.x, wall.y + wall.h * 0.76, wall.w * 0.59, 2.5, rgb(150, 92, 56));
    draw_line(
        wall.x,
        wall.y + wall.h * 0.95,
        wall.x + wall.w * 0.58,
        wall.y + wall.h * 0.95,
        1.2,
        rgb(226, 180, 84),
    );
    // An oil lamp on the wall and its glow.
    let lamp = vec2(wall.x + wall.w * 0.92, wall.y + wall.h * 0.4);
    draw_circle(lamp.x, lamp.y, wall.h * 0.14, rgba(255, 170, 80, 0.2));
    draw_rectangle(lamp.x - 1.2, lamp.y - 3.0, 2.4, 6.0, rgb(255, 214, 140));
    // The floor boards.
    gradient(floor, rgb(110, 76, 48), rgb(56, 36, 22), 5);
    for k in 1..5 {
        let y = floor.y + floor.h * k as f32 / 5.0;
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(30, 18, 10, 0.5));
    }
    // The wagon wheel over the table, its lamps under it.
    let top = wall.y + wall.h * 0.24;
    crate::paint::draw_ellipse(table_c.x, top, table_w * 0.36, wall.h * 0.05, rgb(60, 36, 22));
    crate::paint::draw_ellipse(
        table_c.x,
        top - 1.0,
        table_w * 0.3,
        wall.h * 0.03,
        rgb(132, 88, 54),
    );
    draw_line(table_c.x - table_w * 0.3, top, table_c.x, wall.y, 1.0, rgb(24, 18, 14));
    draw_line(table_c.x + table_w * 0.3, top, table_c.x, wall.y, 1.0, rgb(24, 18, 14));
    shades(vec2(table_c.x, wall.y + wall.h * 0.38), table_w, rgb(34, 84, 54), top);
}
