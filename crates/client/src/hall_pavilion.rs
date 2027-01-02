//! Moon pavilion: a pavilion in a moonlit garden: paper screens, tatami, paper lanterns, a bonsai, a full moon outside.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{
    Lighting, SATIN, VARNISH, Wall, add_glow, cell, cushion, lamp_xs, light, rgb, table_lights,
    walls,
};
use crate::living::View;
use crate::more_halls::{both, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect): tatami is matte.
pub const MIRROR_FADE: f32 = 0.0;

/// The width of a bay of the long walls: six bays, a post between each.
const BAY: f32 = 2.0 * HX / 6.0;
/// The height of the lintel the screens slide under.
const LINTEL: f32 = 2.4;
/// The garden's picture: its length along the wall and the wings (metres),
/// the height of its top edge and its height.
const VIEW_W: f32 = 18.5;
const VIEW_TOP: f32 = 3.7;
const VIEW_H: f32 = 4.2;
/// How far behind the back wall the garden's picture stands.
const VIEW_OUT: f32 = 3.4;
/// The level of the garden's ground below the floor.
const GROUND: f32 = -0.32;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.1, 0.085, 0.08)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.13, Color::new(1.0, 0.86, 0.62, 1.0))
}

// --- Textures --------------------------------------------------------------------

/// The distance from `p` to the segment `a b`.
fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (pa - ba * t).length()
}

/// The distance from `p` to a line through `points`.
fn path(p: Vec2, points: &[(f32, f32)]) -> f32 {
    points
        .windows(2)
        .map(|w| seg(p, vec2(w[0].0, w[0].1), vec2(w[1].0, w[1].1)))
        .fold(f32::MAX, f32::min)
}

/// Tatami: two rows of mats of woven rush (one mat long, the rows offset by
/// half a mat), a dark cloth border along each mat's long sides. Tileable.
fn tatami() -> Pixels {
    image(512, |u, v| {
        let row = (v * 2.0).floor();
        let fv = (v * 2.0).fract();
        let fu = (u + row * 0.5).fract();
        // The rushes run across the mat; the warp makes ribs along it.
        let rush =
            noise(u * 256.0, v * 4.0, 4, 301) * 0.65 + noise(u * 128.0, v * 8.0, 8, 303) * 0.35;
        let rib = (fv * 58.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let tone = fbm(u * 4.0, v * 4.0, 4, 305, 3);
        let fresh = if row < 0.5 { [0.75, 0.70, 0.45] } else { [0.72, 0.69, 0.47] };
        let mut c = mix(fresh, [0.57, 0.53, 0.33], rush * 0.55 + tone * 0.45);
        c = c.map(|x| x * (0.9 + 0.1 * rib));
        // The joint between two mats of a row.
        let joint = fu.min(1.0 - fu);
        c = c.map(|x| x * (0.5 + 0.5 * smooth(0.0, 0.006, joint)));
        // The cloth borders, with a small woven figure.
        let edge = fv.min(1.0 - fv);
        if edge < 0.036 {
            let (a, b) = ((u * 96.0).fract() - 0.5, (edge / 0.036).fract() - 0.5);
            let figure = smooth(0.42, 0.3, a.abs() + b.abs());
            let weave = noise(u * 256.0, v * 256.0, 256, 307);
            c = mix([0.07, 0.09, 0.17], [0.42, 0.36, 0.2], figure * 0.55);
            c = c.map(|x| x * (0.8 + 0.3 * weave) * (0.45 + 0.55 * smooth(0.0, 0.004, edge)));
        } else {
            c = c.map(|x| x * (0.8 + 0.2 * smooth(0.036, 0.05, edge)));
        }
        to8(c)
    })
}

/// Timber with a straight grain that runs along the texture. Tileable.
fn timber_grain() -> Pixels {
    image(256, |u, v| {
        let warp = fbm(u * 4.0, v * 4.0, 4, 311, 3);
        let streak =
            noise(u * 4.0, v * 96.0, 4, 313) * 0.6 + noise(u * 8.0, v * 40.0, 8, 315) * 0.4;
        let ring = ((v * 14.0 + warp * 0.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let t = 0.2 + 0.46 * streak + 0.2 * ring.powf(3.0);
        to8(mix([0.86, 0.68, 0.5], [0.5, 0.33, 0.2], t))
    })
}

/// A paper screen: four by four panes of paper in a fine lattice. Tileable.
fn shoji_paper() -> Pixels {
    image(256, |u, v| {
        let d = |x: f32| {
            let f = (x * 4.0).fract();
            f.min(1.0 - f) / 4.0
        };
        let near = d(u).min(d(v));
        let fibre =
            fbm(u * 32.0, v * 8.0, 8, 321, 3) * 0.6 + noise(u * 96.0, v * 96.0, 32, 323) * 0.4;
        let mut c = [1.0, 0.95, 0.84].map(|x: f32| x * (0.88 + 0.12 * fibre));
        // The lattice throws a soft shadow on the paper.
        c = c.map(|x| x * (0.8 + 0.2 * smooth(0.004, 0.03, near)));
        to8(mix(c, [0.19, 0.12, 0.075], smooth(0.0085, 0.0055, near)))
    })
}

/// The ceiling: a coffer of cedar boards in dark battens. Tileable.
fn coffer() -> Pixels {
    image(256, |u, v| {
        let edge = u.min(1.0 - u).min(v.min(1.0 - v));
        let board = (u * 3.0).fract();
        let grain = noise(u * 96.0, v * 4.0, 4, 331) * 0.6 + noise(u * 48.0, v * 8.0, 8, 333) * 0.4;
        let tone = hash((u * 3.0) as i32, 0, 335);
        let mut c = mix([0.66, 0.47, 0.3], [0.44, 0.29, 0.17], grain * 0.7 + tone * 0.3);
        c = c.map(|x| x * (0.6 + 0.4 * smooth(0.0, 0.012, board.min(1.0 - board) / 3.0)));
        // The batten and its shadow on the boards.
        c = c.map(|x| x * (0.55 + 0.45 * smooth(0.035, 0.08, edge)));
        let batten = mix([0.24, 0.15, 0.09], [0.15, 0.09, 0.055], grain);
        to8(mix(c, batten, smooth(0.04, 0.034, edge)))
    })
}

/// Sand plaster with flecks of straw. Tileable.
fn plaster() -> Pixels {
    image(256, |u, v| {
        let cloud = fbm(u * 4.0, v * 4.0, 4, 341, 4);
        let sand = noise(u * 128.0, v * 128.0, 128, 343);
        let mut c = mix([0.80, 0.72, 0.53], [0.66, 0.59, 0.42], cloud * 0.7 + sand * 0.3);
        let fleck = hash((u * 128.0) as i32, (v * 256.0) as i32, 345);
        if fleck > 0.975 {
            c = mix(c, [0.93, 0.86, 0.62], 0.5);
        }
        to8(c)
    })
}

/// The moonlit garden behind the open screens: a great full moon over misty
/// hills, a pond with its reflection, an arched bridge, a pine and a maple.
/// The picture is [`VIEW_W`] metres long and [`VIEW_H`] high.
fn garden() -> Pixels {
    const MOON: Vec2 = vec2(8.45, 1.94);
    const MOON_R: f32 = 0.42;
    image_wh(1024, 512, |u, v| {
        let (s, y) = (u * VIEW_W, VIEW_TOP - v * VIEW_H);
        let p = vec2(s, y);
        let d = (p - MOON).length();
        // The night sky, pale round the moon, thin clouds, stars.
        let mut c = mix([0.09, 0.16, 0.33], [0.015, 0.03, 0.09], smooth(1.3, 3.6, y));
        let halo = (-(d - MOON_R).max(0.0) * 1.15).exp();
        c = mix(c, [0.4, 0.54, 0.86], halo * 0.6);
        let cloud = smooth(0.5, 0.74, fbm(s * 0.45, y * 3.0, 64, 351, 4)) * smooth(1.4, 2.1, y);
        c = mix(c, mix([0.1, 0.15, 0.28], [0.62, 0.7, 0.88], halo), cloud * 0.5);
        let star = hash((u * 1024.0) as i32, (v * 512.0) as i32, 353);
        if star > 0.9972 && y > 1.7 && d > 0.6 {
            c = mix(c, [0.92, 0.95, 1.0], (star - 0.9972) * 330.0 * (1.0 - cloud));
        }
        if d < MOON_R + 0.012 {
            let seas = fbm(s * 2.4 + 5.0, y * 2.4, 64, 355, 4);
            let face = mix([1.0, 0.98, 0.88], [0.76, 0.78, 0.76], smooth(0.48, 0.68, seas));
            let face = face.map(|x| x * (0.92 + 0.08 * smooth(MOON_R, MOON_R * 0.6, d)));
            c = mix(c, face, smooth(MOON_R + 0.012, MOON_R - 0.012, d));
            c = mix(c, [0.7, 0.76, 0.9], cloud * 0.22);
        }
        // Two ranges of hills in the mist.
        let far = 1.34 + 0.5 * fbm(s * 0.17 + 2.0, 0.5, 64, 357, 4);
        if y < far {
            c = mix([0.07, 0.12, 0.25], [0.2, 0.28, 0.46], smooth(far, 1.15, y));
        }
        let near = 1.2
            + 0.42 * fbm(s * 0.31 + 9.0, 1.5, 64, 359, 4)
            + 0.035 * fbm(s * 7.0, 2.5, 64, 361, 2);
        if y < near {
            c = mix([0.03, 0.055, 0.115], [0.13, 0.19, 0.32], smooth(near, 1.12, y));
        }
        // The far bank: bushes and reeds.
        let bank = 1.2 + 0.1 * fbm(s * 1.7, 3.3, 64, 363, 3) + 0.05 * fbm(s * 9.0, 7.7, 64, 365, 2);
        let moss = fbm(s * 1.6, y * 5.0, 64, 367, 4);
        if y < bank {
            c = mix([0.018, 0.04, 0.04], [0.05, 0.095, 0.08], moss * smooth(bank, bank - 0.5, y));
            c = mix(c, [0.1, 0.17, 0.2], smooth(bank - 0.035, bank, y) * 0.35);
        }
        // The pond, with the moon in it.
        let shore = ((s - 9.3) / 4.4).powi(2)
            + ((y - 0.78) / 0.44).powi(2)
            + (fbm(s * 0.8, y * 2.0, 64, 369, 3) - 0.5) * 0.3;
        let bridge_y = |s: f32| 1.0 + 0.3 * (1.0 - ((s - 12.6) / 1.1).powi(2));
        if shore < 1.0 {
            let mut w = mix([0.02, 0.045, 0.1], [0.08, 0.14, 0.29], smooth(0.4, 1.2, y));
            let ripple = smooth(0.42, 0.62, noise(s * 2.6, y * 46.0, 64, 371));
            let wide = 0.2 + (1.2 - y) * 0.42;
            let streak = (-((s - MOON.x) / wide).powi(2)).exp();
            w = mix(w, [0.86, 0.9, 0.94], streak * ripple * 0.92);
            w = mix(w, [0.16, 0.24, 0.42], ripple * 0.16);
            // The bridge, mirrored in the water.
            let mirrored = 1.9 - y;
            if (s - 12.6).abs() < 1.1 && (mirrored - bridge_y(s)).abs() < 0.05 {
                w = mix(w, [0.2, 0.05, 0.045], 0.5 * ripple + 0.2);
            }
            c = mix(w, [0.1, 0.13, 0.15], smooth(0.9, 1.0, shore) * 0.8);
        }
        // The arched bridge: its deck, the rail and its posts.
        let t = (s - 12.6) / 1.1;
        if t.abs() < 1.05 {
            let deck = bridge_y(s);
            let red = mix([0.3, 0.07, 0.055], [0.55, 0.2, 0.15], smooth(-0.02, 0.03, y - deck));
            let post = ((s - 12.6) / 0.275).fract().abs();
            let post = post.min(1.0 - post) * 0.275;
            if (y - deck).abs() < 0.04
                || (y - deck - 0.24).abs() < 0.02
                || (post < 0.022 && y > deck && y < deck + 0.3)
            {
                c = red;
            }
        }
        // A stone lantern on the far bank, its flame lit.
        let lantern = (p - vec2(11.2, 1.27)).length();
        c = mix(c, [1.0, 0.62, 0.26], (-(lantern / 0.11).powi(2)).exp() * 0.9);
        // The pine: a leaning trunk, boughs, flat pads of needles.
        let trunk = path(p, &[(4.9, 0.3), (5.12, 1.2), (5.7, 1.78), (6.0, 2.4)])
            .min(path(p, &[(5.7, 1.78), (6.9, 2.06), (7.7, 1.98)]) + 0.03)
            .min(path(p, &[(5.12, 1.2), (4.2, 1.5)]) + 0.03)
            .min(path(p, &[(6.0, 2.4), (5.2, 2.72)]) + 0.035);
        if trunk < 0.075 - (y - 0.3).max(0.0) * 0.012 {
            c = mix([0.02, 0.025, 0.03], [0.1, 0.1, 0.11], smooth(0.02, 0.07, trunk) * 0.6);
        }
        let needles = fbm(s * 9.0, y * 9.0, 64, 373, 3);
        for (px, py, rx, ry) in [
            (6.05, 2.5, 0.8, 0.2),
            (5.1, 2.82, 0.62, 0.17),
            (6.95, 2.14, 0.62, 0.16),
            (7.72, 2.03, 0.42, 0.13),
            (4.15, 1.6, 0.62, 0.17),
            (4.95, 2.2, 0.5, 0.14),
            (6.5, 2.95, 0.5, 0.14),
        ] {
            let (dx, dy) = ((s - px) / rx, (y - py) / ry);
            let dy = if dy < 0.0 { dy * 2.4 } else { dy };
            let e = dx * dx + dy * dy + (needles - 0.5) * 0.7;
            if e < 1.0 {
                let top = smooth(0.1, 0.8, dy) * smooth(0.35, 0.75, needles);
                let pad = mix([0.012, 0.03, 0.03], [0.08, 0.15, 0.16], top);
                c = mix(c, pad, smooth(1.0, 0.86, e));
            }
        }
        // The maple, its leaves red even by moonlight.
        let maple = path(p, &[(15.3, 0.3), (15.2, 1.2), (14.8, 1.75)])
            .min(path(p, &[(15.2, 1.2), (15.85, 1.8)]) + 0.02);
        if maple < 0.06 {
            c = [0.03, 0.025, 0.03];
        }
        let leaves = fbm(s * 7.0, y * 7.0, 64, 375, 3);
        for (px, py, r) in [
            (14.6, 2.05, 0.78),
            (15.55, 2.2, 0.82),
            (16.25, 1.9, 0.6),
            (15.0, 2.65, 0.6),
            (14.0, 1.72, 0.46),
        ] {
            let e = (p - vec2(px, py)).length() / r + (leaves - 0.5) * 0.9;
            if e < 1.0 {
                let lit = smooth(0.35, 0.7, leaves) * smooth(-0.6, 0.6, (y - py) / r);
                let leaf = mix([0.1, 0.022, 0.03], [0.5, 0.12, 0.08], lit);
                c = mix(c, leaf, smooth(1.0, 0.8, e));
            }
        }
        // The moss runs down to the ground under the veranda.
        c = mix(c, [0.03, 0.05, 0.05], smooth(0.25, -0.3, y));
        to8(c)
    })
}

/// The pavilion's pictures in one image: the hanging scroll (an ink
/// landscape, the left quarter) and the folding screen (cranes on gold).
fn pictures() -> Pixels {
    image_wh(
        512,
        512,
        |u, v| if u < 0.25 { scroll(u / 0.25, v) } else { cranes((u - 0.25) / 0.75, v) },
    )
}

/// A hanging scroll: an ink landscape of peaks in the mist on a silk mount.
fn scroll(u: f32, v: f32) -> [u8; 3] {
    let weave = noise(u * 60.0, v * 200.0, 64, 381);
    let figure = ((u * 9.0).fract() - 0.5).abs() + ((v * 30.0).fract() - 0.5).abs();
    let mut c = mix([0.2, 0.27, 0.22], [0.3, 0.36, 0.27], smooth(0.5, 0.3, figure) * 0.6);
    c = c.map(|x| x * (0.85 + 0.25 * weave));
    if (0.13..0.87).contains(&u) && (0.14..0.84).contains(&v) {
        // The strips of gold cloth above and below the painting.
        c = [0.62, 0.5, 0.25].map(|x| x * (0.85 + 0.25 * weave));
    }
    if (0.13..0.87).contains(&u) && (0.17..0.81).contains(&v) {
        let (a, b) = ((u - 0.13) / 0.74, (v - 0.17) / 0.64);
        let paper = 0.94 + 0.06 * fbm(a * 6.0, b * 16.0, 64, 383, 3);
        c = [0.9, 0.86, 0.75].map(|x| x * paper);
        let ink = |c: [f32; 3], t: f32| mix(c, [0.09, 0.09, 0.1], t);
        // The moon: a pale ring.
        let moon = (vec2((a - 0.7) * 0.74 * 0.46, (b - 0.16) * 0.64 * 1.5)).length();
        c = ink(c, smooth(0.012, 0.0, (moon - 0.05).abs()) * 0.35);
        // Three ranges of peaks, each a wash that fades into the mist below.
        for (k, (base, amp, dark)) in
            [(0.34f32, 0.2f32, 0.3f32), (0.52, 0.22, 0.55), (0.72, 0.16, 0.85)].iter().enumerate()
        {
            let peaks = fbm(a * 2.6 + k as f32 * 3.7, 0.5, 64, 385 + k as u32, 4);
            let sharp = 1.0 - ((a * (2.0 + k as f32) + k as f32 * 0.37).fract() - 0.5).abs() * 2.0;
            let top = base - amp * (peaks - 0.35) - amp * 0.35 * sharp;
            if b > top {
                let wash = smooth(top + 0.16, top, b);
                let dry = 0.75 + 0.5 * noise(a * 40.0, b * 90.0, 64, 389);
                c = ink(c, wash * dark * dry);
            }
        }
        // A waterfall, a few strokes of an invented hand, a red seal.
        if (a - 0.36 - (b - 0.5) * 0.06).abs() < 0.012 && (0.5..0.74).contains(&b) {
            c = [0.9, 0.87, 0.78];
        }
        let brush = vec2(a, b * 3.0);
        let wave: Vec<(f32, f32)> = (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                (0.2 + 0.05 * (t * 9.0).sin(), 0.16 + t * 0.5)
            })
            .collect();
        let marks = path(brush, &wave)
            .min(((brush - vec2(0.2, 0.78)).length() - 0.04).abs())
            .min((brush - vec2(0.2, 0.9)).length() - 0.012);
        let dry = noise(a * 90.0, b * 200.0, 64, 391);
        c = ink(c, smooth(0.02, 0.007, marks + dry * 0.008) * 0.9);
        if (a - 0.2).abs() < 0.045 && (b - 0.345).abs() < 0.02 {
            c = [0.68, 0.13, 0.1];
        }
    }
    to8(c)
}

/// A crane standing at `at` (its body), `size` metres long, in a picture
/// measured in metres (y up): its colour at `p`, if it covers it.
fn crane(p: Vec2, at: Vec2, size: f32, flip: bool, bowed: bool) -> Option<[f32; 3]> {
    let mut q = (p - at) / size;
    if flip {
        q.x = -q.x;
    }
    let white = [0.96, 0.95, 0.9];
    let black = [0.06, 0.06, 0.07];
    let head = if bowed { vec2(0.56, 0.2) } else { vec2(0.5, 0.92) };
    let neck = if bowed {
        [(0.3, 0.1), (0.42, 0.36), (0.55, 0.36), (head.x, head.y)]
    } else {
        [(0.3, 0.1), (0.46, 0.4), (0.38, 0.7), (head.x, head.y)]
    };
    // The red crown, the head and the bill.
    if (q - head - vec2(0.0, 0.05)).length() < 0.035 {
        return Some([0.78, 0.12, 0.08]);
    }
    if (q - head).length() < 0.06 {
        return Some(white);
    }
    let tip = head + if bowed { vec2(0.1, -0.2) } else { vec2(0.24, -0.04) };
    if seg(q, head, tip) < 0.018 {
        return Some([0.35, 0.3, 0.2]);
    }
    if path(q, &neck) < 0.04 {
        return Some(black);
    }
    // The body, the black plumes of the tail, the legs.
    let body = vec2(q.x / 0.42, (q.y + q.x * 0.25) / 0.22);
    if body.length() < 1.0 {
        let shade = 0.86 + 0.14 * smooth(-0.6, 0.5, body.y);
        return Some(white.map(|x| x * shade));
    }
    let tail = vec2((q.x + 0.42) / 0.26, (q.y - 0.02 + (q.x + 0.42) * 0.5) / 0.15);
    if tail.length() < 1.0 {
        return Some(black);
    }
    let legs = path(q, &[(0.02, -0.18), (0.06, -0.55), (0.03, -0.95), (0.14, -0.96)])
        .min(path(q, &[(-0.08, -0.16), (-0.1, -0.5), (-0.03, -0.95), (0.08, -0.97)]));
    if legs < 0.018 {
        return Some([0.2, 0.19, 0.18]);
    }
    None
}

/// The folding screen: two cranes on gold leaf, a red sun, a pine bough,
/// waves below.
fn cranes(u: f32, v: f32) -> [u8; 3] {
    let p = vec2(u * 2.4, (1.0 - v) * 1.5);
    // Squares of gold leaf, each of its own tone, with dark joints.
    let leaf = vec2((p.x / 0.12).fract(), (p.y / 0.12).fract());
    let tone = hash((p.x / 0.12) as i32, (p.y / 0.12) as i32, 401);
    let cloud = fbm(p.x * 1.3, p.y * 1.3, 64, 403, 4);
    let mut c = mix([0.8, 0.63, 0.27], [0.62, 0.45, 0.16], tone * 0.35 + cloud * 0.5);
    let joint = leaf.x.min(1.0 - leaf.x).min(leaf.y.min(1.0 - leaf.y));
    c = c.map(|x| x * (0.86 + 0.14 * smooth(0.0, 0.05, joint)));
    // The sun.
    if (p - vec2(1.86, 1.14)).length() < 0.19 {
        c = [0.72, 0.14, 0.09];
    }
    // The waves: rows of arcs.
    for row in 0..3 {
        let y0 = 0.06 + row as f32 * 0.07;
        let x = p.x / 0.16 + row as f32 * 0.5;
        let arc = y0 + 0.06 * (1.0 - ((x.fract() - 0.5) * 2.0).powi(2)).max(0.0).sqrt();
        if p.y < arc {
            c = mix([0.1, 0.17, 0.3], [0.8, 0.84, 0.82], smooth(0.012, 0.0, arc - p.y));
        }
    }
    // The pine bough coming in from the corner.
    let bough = path(p, &[(0.0, 1.38), (0.35, 1.3), (0.72, 1.36), (1.02, 1.26)])
        .min(path(p, &[(0.35, 1.3), (0.5, 1.1)]));
    if bough < 0.022 {
        c = [0.2, 0.12, 0.07];
    }
    let needles = fbm(p.x * 16.0, p.y * 16.0, 64, 405, 3);
    for (x, y, rx, ry) in [
        (0.2, 1.42, 0.26, 0.08),
        (0.72, 1.42, 0.22, 0.07),
        (1.02, 1.3, 0.17, 0.06),
        (0.5, 1.12, 0.17, 0.06),
    ] {
        let (dx, dy) = ((p.x - x) / rx, (p.y - y) / ry);
        let dy = if dy < 0.0 { dy * 2.0 } else { dy };
        if dx * dx + dy * dy + (needles - 0.5) * 0.6 < 1.0 {
            c = mix([0.05, 0.16, 0.1], [0.14, 0.3, 0.16], needles);
        }
    }
    if let Some(bird) = crane(p, vec2(0.78, 0.72), 0.5, false, false) {
        c = bird;
    }
    if let Some(bird) = crane(p, vec2(1.62, 0.6), 0.44, true, true) {
        c = bird;
    }
    to8(c)
}

// --- Shapes ----------------------------------------------------------------------

/// A point of wall `w`: `along` it, `y` up, `out` from it into the room.
fn at(w: &Wall, along: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * along + Vec3::Y * y + w.inward * out
}

/// A timber: a box whose grain (the texture's length) runs along its
/// longest side, cut in lengths so the baked light varies along it.
fn timber(mb: &mut MeshBuilder, c: Vec3, s: Vec3, color: Color) {
    let long = if s.x >= s.y && s.x >= s.z {
        0
    } else if s.y >= s.z {
        1
    } else {
        2
    };
    let pieces = (s[long] / 1.0).ceil().max(1.0) as usize;
    let h = s / 2.0;
    // A different part of the grain for each timber.
    let shift = vec2(c.x * 0.37 + c.z * 0.61, c.y * 0.53 + c.x * 0.29);
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        let n = if axis == long { 1 } else { pieces };
        for sign in [-1.0f32, 1.0] {
            for k in 0..n {
                let (t0, t1) =
                    (k as f32 / n as f32 * 2.0 - 1.0, (k + 1) as f32 / n as f32 * 2.0 - 1.0);
                let corner = |sa: f32, sb: f32| {
                    let mut p = c;
                    p[axis] += sign * h[axis];
                    p[a] += sa * h[a];
                    p[b] += sb * h[b];
                    p
                };
                let (a0, a1, b0, b1) = if a == long {
                    (t0, t1, -1.0, 1.0)
                } else if b == long {
                    (-1.0, 1.0, t0, t1)
                } else {
                    (-1.0, 1.0, -1.0, 1.0)
                };
                let mut q = [corner(a0, b0), corner(a1, b0), corner(a1, b1), corner(a0, b1)];
                if sign < 0.0 {
                    q.swap(1, 3);
                }
                let (gu, gv) = if b == long { (b, a) } else { (a, b) };
                let uv = q.map(|p| vec2(p[gu] * 0.9, p[gv] * 2.2) + shift);
                mb.quad(q, uv, color);
            }
        }
    }
}

/// A timber on wall `w`: its middle `along` the wall, `y` up and `out`
/// from it, its size along the wall, up and out.
fn wall_timber(
    mb: &mut MeshBuilder,
    w: &Wall,
    along: f32,
    y: f32,
    out: f32,
    size: Vec3,
    color: Color,
) {
    let s = w.along.abs() * size.x + Vec3::Y * size.y + w.inward.abs() * size.z;
    timber(mb, at(w, along, y, out), s, color);
}

/// Paper in its lattice on wall `w`, from `a` to `b` along it and between
/// two heights, `out` from the wall; `pane` is the size of a pane and
/// `tint(point)` the light that comes through the paper there.
fn paper(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (y0, y1): (f32, f32),
    out: f32,
    pane: Vec2,
    tint: &dyn Fn(Vec3) -> Color,
) {
    let (nu, nv) =
        (((b - a) / 0.5).ceil().max(1.0) as u16, ((y1 - y0) / 0.5).ceil().max(1.0) as u16);
    let first = mb.len() as u16;
    for j in 0..=nv {
        for i in 0..=nu {
            let (fu, fv) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let p = at(w, a + (b - a) * fu, y0 + (y1 - y0) * fv, out);
            let uv = vec2((b - a) * fu / pane.x, (y1 - y0) * (1.0 - fv) / pane.y) / 4.0;
            mb.push(p, uv, w.inward, tint(p));
        }
    }
    let row = nu + 1;
    for j in 0..nv {
        for i in 0..nu {
            let k = first + j * row + i;
            mb.indices.extend_from_slice(&[k, k + 1, k + row + 1, k, k + row + 1, k + row]);
        }
    }
}

/// A sliding paper screen on wall `w` from `a` to `b` along it, `top`
/// high: a frame, a low board, and the paper in its lattice.
fn shoji(
    frame: &mut MeshBuilder,
    sheets: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (top, out): (f32, f32),
    wood: Color,
    tint: &dyn Fn(Vec3) -> Color,
) {
    let (mid, wide) = ((a + b) / 2.0, b - a - 0.08);
    for x in [a + 0.02, b - 0.02] {
        wall_timber(frame, w, x, top / 2.0, out, vec3(0.04, top, 0.032), wood);
    }
    wall_timber(frame, w, mid, top - 0.025, out, vec3(wide, 0.05, 0.03), wood);
    wall_timber(frame, w, mid, 0.035, out, vec3(wide, 0.07, 0.03), wood);
    wall_timber(frame, w, mid, 0.385, out, vec3(wide, 0.03, 0.03), wood);
    let board = Color::new(wood.r * 1.25, wood.g * 1.2, wood.b * 1.15, 1.0);
    wall_timber(frame, w, mid, 0.22, out, vec3(wide, 0.3, 0.012), board);
    let tall = top - 0.05 - 0.4;
    let rows = (tall / 0.25).round().max(1.0);
    paper(
        sheets,
        w,
        (a + 0.04, b - 0.04),
        (0.4, top - 0.05),
        out,
        vec2(wide / 4.0, tall / rows),
        tint,
    );
}

/// A recess in wall `w` from `a` to `b` along it, between two heights,
/// `deep` behind the wall: its back, its sides and its ceiling.
fn recess(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (y0, y1): (f32, f32),
    deep: f32,
    cell: f32,
    color: Color,
) {
    let n = |len: f32| (len / cell).ceil().max(1.0) as u32;
    let (wide, tall) = (b - a, y1 - y0);
    let (u, v, o) = (w.along * wide, Vec3::Y * tall, w.inward * deep);
    mb.grid(at(w, a, y0, -deep), u, v, n(wide), n(tall), color, 1.0);
    mb.grid(at(w, a, y0, -deep), v, o, n(tall), n(deep), color, 1.0);
    mb.grid(at(w, b, y0, -deep), o, v, n(deep), n(tall), color, 1.0);
    mb.grid(at(w, a, y1, -deep), u, o, n(wide), n(deep), color, 1.0);
}

/// A rounded shape (a cushion of needles, a stone, a bud): an ellipsoid.
fn blob(mb: &mut MeshBuilder, c: Vec3, rx: f32, ry: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32 * std::f32::consts::PI;
            (-ry * t.cos(), rx * t.sin())
        })
        .collect();
    mb.lathe(c, &profile, segs, color);
}

/// A standing paper lantern: a tall box of paper in a timber frame on four
/// legs, with a handle over it.
fn floor_lantern(frame: &mut MeshBuilder, glow: &mut MeshBuilder, base: Vec3, wood: Color) {
    let (half, top) = (0.15, 1.12);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let c = base + vec3(sx * half, top / 2.0, sz * half);
        timber(frame, c, vec3(0.028, top, 0.028), wood);
    }
    for y in [0.3, 0.68, top - 0.014] {
        for s in [-1.0f32, 1.0] {
            timber(frame, base + vec3(0.0, y, s * half), vec3(2.0 * half, 0.024, 0.024), wood);
            timber(frame, base + vec3(s * half, y, 0.0), vec3(0.024, 0.024, 2.0 * half), wood);
        }
    }
    timber(frame, base + Vec3::Y * 0.292, vec3(2.0 * half, 0.012, 2.0 * half), wood);
    timber(
        frame,
        base + Vec3::Y * (top + 0.004),
        vec3(2.0 * half + 0.05, 0.016, 2.0 * half + 0.05),
        wood,
    );
    // The handle.
    for s in [-1.0f32, 1.0] {
        timber(frame, base + vec3(s * half, top + 0.09, 0.0), vec3(0.022, 0.16, 0.022), wood);
    }
    timber(frame, base + vec3(0.0, top + 0.17, 0.0), vec3(2.0 * half + 0.06, 0.022, 0.026), wood);
    // The paper, brightest at the height of the flame.
    let h = half - 0.008;
    let ys = [0.31f32, 0.5, 0.68, 0.9, top - 0.02];
    let tone = [0.86f32, 1.0, 0.94, 0.8, 0.66];
    for (a, b) in [
        ((-1.0f32, 1.0f32), (1.0f32, 1.0f32)),
        ((1.0, 1.0), (1.0, -1.0)),
        ((1.0, -1.0), (-1.0, -1.0)),
        ((-1.0, -1.0), (-1.0, 1.0)),
    ] {
        for k in 0..ys.len() - 1 {
            let p = |c: (f32, f32), y: f32| base + vec3(c.0 * h, y, c.1 * h);
            let col = |t: f32| Color::new(t, 0.80 * t, 0.52 * t * t, 1.0);
            let n = vec3(a.0 + b.0, 0.0, a.1 + b.1).normalize_or_zero();
            let i = [
                glow.push(p(a, ys[k]), Vec2::ZERO, n, col(tone[k])),
                glow.push(p(b, ys[k]), Vec2::ZERO, n, col(tone[k])),
                glow.push(p(b, ys[k + 1]), Vec2::ZERO, n, col(tone[k + 1])),
                glow.push(p(a, ys[k + 1]), Vec2::ZERO, n, col(tone[k + 1])),
            ];
            glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
}

/// A round paper lantern hanging from `top`: ribbed paper between two
/// black caps.
fn hanging_lantern(dark: &mut MeshBuilder, glow: &mut MeshBuilder, top: Vec3, segs: u32) {
    let (r, tall) = (0.17, 0.44);
    let c = top - Vec3::Y * (0.3 + tall / 2.0);
    tube(dark, top, c + Vec3::Y * tall / 2.0, 0.004, 4, rgb(20, 16, 14));
    let rings = 12;
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32;
            let bulge = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
            ((t - 0.5) * tall, r * (0.5 + 0.5 * bulge))
        })
        .collect();
    let first = glow.len();
    glow.lathe(c, &profile, segs, WHITE);
    // The ribs: every other ring is a little darker; the flame is low.
    for v in &mut glow.vertices[first..] {
        let t = (v.position.y - c.y) / tall + 0.5;
        let ring = (t * rings as f32).round() as i32;
        let rib = if ring % 2 == 0 { 1.0 } else { 0.86 };
        let k = rib * (0.72 + 0.28 * (1.0 - (t - 0.38).abs() * 1.6).clamp(0.0, 1.0));
        v.color = [(255.0 * k) as u8, (176.0 * k) as u8, (92.0 * k * k) as u8, 255];
    }
    for s in [-1.0f32, 1.0] {
        let y = c + Vec3::Y * (s * tall / 2.0 - 0.02);
        dark.lathe(y, &[(0.0, r * 0.52), (0.04, r * 0.52)], segs, rgb(24, 18, 16));
        dark.disc(y, r * 0.52, segs, rgb(24, 18, 16));
    }
    // A tassel under it.
    tube(
        dark,
        c - Vec3::Y * (tall / 2.0 + 0.02),
        c - Vec3::Y * (tall / 2.0 + 0.16),
        0.008,
        5,
        rgb(150, 30, 26),
    );
}

// --- The room --------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed {
        20
    } else if medium {
        14
    } else {
        10
    };
    let ((tatami_px, garden_px), (pictures_px, (shoji_px, timber_px))) =
        both(|| both(tatami, garden), || both(pictures, || both(shoji_paper, timber_grain)));
    let tatami_tex = Some(kit.texture(tatami_px, true));
    let garden_tex = Some(kit.texture(garden_px, false));
    let pictures_tex = Some(kit.texture(pictures_px, false));
    let shoji_tex = Some(kit.texture(shoji_px, true));
    let timber_tex = Some(kit.texture(timber_px, true));
    let coffer_tex = Some(kit.texture(coffer(), true));
    let plaster_tex = Some(kit.texture(plaster(), true));

    // Paper lanterns in the corners and under the eaves, the screens of the
    // front wall lit from behind, and the cold light of the moon.
    let lanterns = [
        vec3(-HX + 0.5, 0.0, -HZ + 0.5),
        vec3(HX - 0.5, 0.0, -HZ + 0.5),
        vec3(HX - 0.5, 0.0, HZ - 0.5),
        vec3(-2.3, 0.0, HZ - 0.5),
    ];
    let hanging = [vec3(-2.75, 2.5, -HZ - 0.8), vec3(2.75, 2.5, -HZ - 0.8)];
    let warm = vec3(1.0, 0.68, 0.36);
    let moon = vec3(0.4, 0.55, 1.0);
    let mut lights = table_lights(vec3(1.0, 0.86, 0.64), table);
    for p in lanterns {
        lights.push(light(p + Vec3::Y * 0.7, warm, 0.5, false));
    }
    for p in hanging {
        lights.push(light(p - Vec3::Y * 0.55, vec3(1.0, 0.6, 0.3), 0.4, false));
    }
    for x in [-3.0f32, 0.0, 3.0] {
        lights.push(light(vec3(x, 2.2, -HZ - 1.4), moon, 0.8, false));
        lights.push(light(vec3(x * 1.2, 1.4, HZ + 0.4), vec3(1.0, 0.74, 0.46), 0.5, false));
    }
    lights.push(light(vec3(HX + 0.5, 1.5, 0.0), moon, 0.55, false));
    lights.push(light(vec3(-HX - 0.15, 2.3, -0.3), vec3(1.0, 0.8, 0.55), 1.0, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.17, 0.17, 0.21), table, 3.0);
    let cell = cell(quality);
    lit.occlude_box(vec3(-HX + 0.3, 0.45, -2.6), vec3(0.5, 0.9, 1.3));
    lit.occlude_box(vec3(4.1, 0.17, 2.95), vec3(0.9, 0.34, 0.6));

    // The floor of tatami, six mats along the room and nine rows across.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0,
    );
    for v in &mut floor.vertices {
        v.uv = vec2((v.position.x + HX) / BAY, (v.position.z + HZ) / (16.0 / 9.0));
    }
    lit.floor(kit, floor, tatami_tex, 0.0, (0.08, 10.0, 0.0));

    // The ceiling: coffers of cedar between beams on every bay.
    let mut ceiling = MeshBuilder::default();
    ceiling.grid(
        vec3(-HX, HEIGHT, -HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, 2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0,
    );
    for v in &mut ceiling.vertices {
        v.uv = vec2((v.position.x + HX) / (BAY / 2.0), (v.position.z + HZ) / (BAY / 2.0));
    }
    lit.add(kit, ceiling, coffer_tex);

    let post = rgb(132, 96, 74);
    let beam = rgb(120, 86, 66);
    let pale = rgb(214, 176, 132);
    let mut wood = MeshBuilder::default();
    for k in 1..6 {
        let x = -HX + k as f32 * BAY;
        timber(&mut wood, vec3(x, HEIGHT - 0.08, 0.0), vec3(0.13, 0.16, 2.0 * HZ), beam);
    }
    for z in [-2.0f32, 0.0, 2.0] {
        timber(&mut wood, vec3(0.0, HEIGHT - 0.06, z), vec3(2.0 * HX, 0.12, 0.11), beam);
    }

    // The walls: posts, a rail at the lintel's height all round, the frieze.
    let ws = walls();
    let mut sand = MeshBuilder::default();
    let mut sheets = MeshBuilder::default();
    let cool = |p: Vec3| {
        let k = 0.5 + 0.2 * smooth(0.0, 2.4, p.y);
        Color::new(0.5 * k, 0.66 * k, k, 1.0)
    };
    let lamp_lit = |p: Vec3| {
        let near = [-3.6f32, 0.0, 3.6]
            .iter()
            .map(|x| (-((p.x - x).powi(2) + (p.y - 1.2).powi(2) * 1.6) / 1.6).exp())
            .fold(0.0, f32::max);
        let k = 0.4 + 0.56 * near;
        Color::new(k, 0.8 * k, 0.54 * k, 1.0)
    };
    let frieze = (LINTEL + 0.13, HEIGHT - 0.1);
    for (i, w) in ws.iter().enumerate() {
        // The corner post, the rail and the plate under the ceiling.
        timber(&mut wood, at(w, 0.08, HEIGHT / 2.0, 0.08), vec3(0.17, HEIGHT, 0.17), post);
        wall_timber(
            &mut wood,
            w,
            w.length / 2.0,
            LINTEL + 0.065,
            0.08,
            vec3(w.length, 0.13, 0.1),
            beam,
        );
        wall_timber(
            &mut wood,
            w,
            w.length / 2.0,
            HEIGHT - 0.05,
            0.07,
            vec3(w.length, 0.1, 0.1),
            beam,
        );
        let posts: Vec<f32> = match i {
            0 | 1 => (1..6).map(|k| k as f32 * BAY).collect(),
            2 => vec![1.18, 2.925, 5.47],
            _ => vec![2.4, 5.6],
        };
        for &a in &posts {
            wall_timber(&mut wood, w, a, HEIGHT / 2.0, 0.045, vec3(0.15, HEIGHT, 0.15), post);
        }
        match i {
            // The back wall: the four middle bays open on the garden, the
            // screens slid to the ends; the front wall: screens all along.
            0 | 1 => {
                let tint: &dyn Fn(Vec3) -> Color = if i == 0 { &cool } else { &lamp_lit };
                for k in 0..6 {
                    let a = k as f32 * BAY;
                    paper(&mut sheets, w, (a, a + BAY), frieze, 0.03, vec2(0.115, 0.12), tint);
                    if i == 0 && (1..5).contains(&k) {
                        continue;
                    }
                    let lap = 0.03;
                    shoji(
                        &mut wood,
                        &mut sheets,
                        w,
                        (a + 0.07, a + BAY / 2.0 + lap),
                        (LINTEL, 0.035),
                        pale,
                        tint,
                    );
                    shoji(
                        &mut wood,
                        &mut sheets,
                        w,
                        (a + BAY / 2.0 - lap, a + BAY - 0.07),
                        (LINTEL, 0.075),
                        pale,
                        tint,
                    );
                }
                // The sill the screens slide in.
                wall_timber(
                    &mut wood,
                    w,
                    w.length / 2.0,
                    0.006,
                    0.06,
                    vec3(w.length, 0.012, 0.14),
                    beam,
                );
            }
            // The left wall: plaster, with the alcove and the shelves.
            2 => {
                let holes =
                    [(1.25, 2.85, 0.0, 2.1), (3.0, 5.4, 0.0, 2.1), (6.15, 7.05, 1.35, 2.15)];
                wall_with_holes(&mut sand, w, &holes, 0.0, HEIGHT, cell, WHITE, 1.0);
            }
            // The right wall: a round window in plaster between screens.
            _ => {
                let (c, r) = (vec3(HX, 1.4, 0.0), 0.85);
                let hole = [(HZ - r, HZ + r, c.y - r, c.y + r)];
                let first = sand.len();
                wall_with_holes(&mut sand, w, &hole, 0.0, HEIGHT, cell, WHITE, 1.0);
                // Screens in the two end bays hide the plaster there.
                for v in &mut sand.vertices[first..] {
                    let a = (v.position - w.start).dot(w.along);
                    if v.position.y < LINTEL && !(2.4..=5.6).contains(&a) {
                        v.position += w.inward * -0.02;
                    }
                }
                // The plaster between the square opening and the circle.
                let n = 32;
                for k in 0..n {
                    let ang = |k: i32| k as f32 / n as f32 * std::f32::consts::TAU;
                    let dir = |a: f32| w.along * a.cos() + Vec3::Y * a.sin();
                    let round = |a: f32| c + dir(a) * r;
                    let square = |a: f32| c + dir(a) * (r / a.cos().abs().max(a.sin().abs()));
                    let (a0, a1) = (ang(k), ang(k + 1));
                    let q = [round(a0), square(a0), square(a1), round(a1)];
                    let uv = q.map(|p| vec2((p - w.start).dot(w.along), -p.y));
                    sand.quad(q, uv, WHITE);
                    // The reveal, and a timber ring round the window.
                    let deep = -w.inward * 0.16;
                    let (n0, n1) = (-dir(a0), -dir(a1));
                    let j = [
                        wood.push(round(a0), vec2(a0, 0.0), n0, beam),
                        wood.push(round(a1), vec2(a1, 0.0), n1, beam),
                        wood.push(round(a1) + deep, vec2(a1, 0.3), n1, beam),
                        wood.push(round(a0) + deep, vec2(a0, 0.3), n0, beam),
                    ];
                    wood.indices.extend_from_slice(&[j[0], j[1], j[2], j[0], j[2], j[3]]);
                    let o = w.inward * 0.012;
                    let rim = |a: f32, rr: f32| c + dir(a) * rr + o;
                    wood.quad(
                        [
                            rim(a0, r - 0.01),
                            rim(a0, r + 0.075),
                            rim(a1, r + 0.075),
                            rim(a1, r - 0.01),
                        ],
                        [
                            vec2(a0 * 2.0, 0.0),
                            vec2(a0 * 2.0, 0.2),
                            vec2(a1 * 2.0, 0.2),
                            vec2(a1 * 2.0, 0.0),
                        ],
                        post,
                    );
                }
                // Bars of bamboo across it.
                let bamboo = rgb(150, 132, 84);
                for o in [-0.36f32, 0.0, 0.36] {
                    let half = (r * r - o * o).sqrt();
                    let back = -w.inward * 0.1;
                    tube(
                        &mut wood,
                        c + w.along * o - Vec3::Y * half + back,
                        c + w.along * o + Vec3::Y * half + back,
                        0.014,
                        6,
                        bamboo,
                    );
                    if o != 0.0 {
                        let b2 = -w.inward * 0.125;
                        tube(
                            &mut wood,
                            c + Vec3::Y * o - w.along * half + b2,
                            c + Vec3::Y * o + w.along * half + b2,
                            0.014,
                            6,
                            bamboo,
                        );
                    }
                }
                for (a, b) in [(0.16, 2.325), (5.675, 7.84)] {
                    let m = (a + b) / 2.0;
                    shoji(&mut wood, &mut sheets, w, (a, m + 0.03), (LINTEL, 0.035), pale, &cool);
                    shoji(&mut wood, &mut sheets, w, (m - 0.03, b), (LINTEL, 0.075), pale, &cool);
                }
                wall_timber(&mut wood, w, HZ, 0.05, 0.02, vec3(3.05, 0.1, 0.04), beam);
            }
        }
    }

    // The garden: its picture behind the open wall, bent round the ends,
    // and a part of it behind the round window.
    let mut view = MeshBuilder::default();
    {
        let z = -HZ - VIEW_OUT;
        let line = [
            vec3(-HX - 2.5, 0.0, z + 2.8),
            vec3(-HX, 0.0, z),
            vec3(HX, 0.0, z),
            vec3(HX + 2.5, 0.0, z + 2.8),
        ];
        let mut s = 0.0;
        for k in 0..3 {
            let (a, b) = (line[k], line[k + 1]);
            let len = (b - a).length();
            let (y0, y1) = (Vec3::Y * (VIEW_TOP - VIEW_H), Vec3::Y * VIEW_TOP);
            let (u0, u1) = (s / VIEW_W, (s + len) / VIEW_W);
            view.quad(
                [a + y0, b + y0, b + y1, a + y1],
                [vec2(u0, 1.0), vec2(u1, 1.0), vec2(u1, 0.0), vec2(u0, 0.0)],
                WHITE,
            );
            s += len;
        }
        let x = HX + 2.2;
        let (y0, y1) = (VIEW_TOP - VIEW_H, VIEW_TOP);
        view.quad(
            [vec3(x, y0, -3.7), vec3(x, y0, 3.7), vec3(x, y1, 3.7), vec3(x, y1, -3.7)],
            [vec2(0.565, 1.0), vec2(0.965, 1.0), vec2(0.965, 0.0), vec2(0.565, 0.0)],
            WHITE,
        );
        // The ground between the veranda and the picture: raked gravel,
        // pale under the moon, that runs into the moss.
        let mut ground = MeshBuilder::default();
        let (nu, nv) = (28u16, 5u16);
        for j in 0..=nv {
            for i in 0..=nu {
                let (fu, fv) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let p = vec3(
                    (-HX - 3.0) + (2.0 * HX + 6.0) * fu,
                    GROUND,
                    -HZ - 1.0 + (z + 0.9 + HZ) * fv,
                );
                let k = (1.0 - fv).powf(1.3) * (0.85 + 0.3 * hash(i as i32, j as i32, 421));
                let c = Color::new(0.03 + 0.13 * k, 0.05 + 0.17 * k, 0.05 + 0.25 * k, 1.0);
                ground.push(p, Vec2::ZERO, Vec3::Y, c);
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let k = j * (nu + 1) + i;
                ground.indices.extend_from_slice(&[
                    k,
                    k + 1,
                    k + nu + 2,
                    k,
                    k + nu + 2,
                    k + nu + 1,
                ]);
            }
        }
        add_glow(kit, ground, None);
    }
    let (w, h) = (VIEW_W, VIEW_H);
    let pond = [9.3 / w, (VIEW_TOP - 0.78) / h, 4.4 / w, 0.44 / h];
    let view_wide = w / h;
    let moving = View { twinkle: 0.4, wide: view_wide, pond, ..View::STILL };
    add_view(kit, view, garden_tex, moving);

    // The veranda: a deck of boards, the eaves on their rafters.
    let mut stone = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    {
        let deck = rgb(150, 112, 84);
        let boards = if medium { 7 } else { 1 };
        let wide = 1.4 / boards as f32;
        for k in 0..boards {
            let z = -HZ - wide * (k as f32 + 0.5);
            timber(&mut wood, vec3(0.0, -0.05, z), vec3(2.0 * HX + 5.0, 0.1, wide - 0.006), deck);
        }
        timber(&mut wood, vec3(0.0, -0.2, -HZ - 1.36), vec3(2.0 * HX + 5.0, 0.24, 0.06), beam);
        let eave = LINTEL + 0.24;
        wood.grid(
            vec3(-HX - 2.5, eave, -HZ - 1.7),
            vec3(2.0 * HX + 5.0, 0.0, 0.0),
            vec3(0.0, 0.0, 1.7),
            16,
            2,
            rgb(96, 70, 54),
            1.0,
        );
        let step = if medium { BAY / 4.0 } else { BAY / 2.0 };
        let mut x = -HX - 2.0 * BAY / 4.0;
        while x < HX + 1.0 {
            timber(&mut wood, vec3(x, eave - 0.045, -HZ - 0.85), vec3(0.06, 0.09, 1.7), beam);
            x += step;
        }
        timber(
            &mut wood,
            vec3(0.0, eave - 0.08, -HZ - 1.68),
            vec3(2.0 * HX + 5.0, 0.16, 0.07),
            beam,
        );
        for p in hanging {
            hanging_lantern(&mut dark, &mut glow, vec3(p.x, eave - 0.09, p.z), segs);
            halos.push((p - Vec3::Y * 0.55, 0.42, Color::new(1.0, 0.6, 0.28, 0.5)));
        }
        // A stepping stone before the deck and a path of stones to the pond.
        let rock = rgb(150, 156, 170);
        stone.cuboid(vec3(-0.9, GROUND + 0.1, -HZ - 1.75), vec3(1.3, 0.2, 0.55), 0.0, rock, 1.0);
        if medium {
            for (k, (x, z)) in [(-0.7f32, 2.35f32), (-0.2, 2.75), (-0.5, 3.15)].iter().enumerate() {
                let c = vec3(*x, GROUND - 0.02, -HZ - z);
                blob(&mut stone, c, 0.24 + k as f32 * 0.02, 0.05, 8, rock);
            }
            // Rocks and clipped shrubs at the garden's edge.
            for (x, z, r, h) in
                [(-3.6f32, 2.1f32, 0.42f32, 0.3f32), (-4.25, 2.5, 0.3, 0.2), (4.6, 2.3, 0.5, 0.34)]
            {
                blob(&mut stone, vec3(x, GROUND + h * 0.5, -HZ - z), r, h, 8, rgb(120, 128, 142));
            }
            for (x, z, r) in
                [(-2.6f32, 2.5f32, 0.45f32), (1.0, 2.7, 0.4), (5.3, 2.7, 0.5), (-5.2, 2.3, 0.5)]
            {
                blob(
                    &mut stone,
                    vec3(x, GROUND + r * 0.45, -HZ - z),
                    r,
                    r * 0.62,
                    10,
                    rgb(34, 70, 52),
                );
            }
        }
        // A stone lantern in the garden, its flame lit.
        let base = vec3(2.55, GROUND, -HZ - 2.15);
        let grey = rgb(168, 172, 184);
        let six = 6;
        stone.lathe(
            base,
            &[(0.0, 0.2), (0.07, 0.19), (0.1, 0.09), (0.62, 0.075), (0.66, 0.2), (0.72, 0.2)],
            six,
            grey,
        );
        stone.cuboid(base + Vec3::Y * 0.84, vec3(0.24, 0.24, 0.24), 0.0, grey, 1.0);
        stone.lathe(
            base + Vec3::Y * 0.96,
            &[(0.0, 0.36), (0.04, 0.34), (0.2, 0.07), (0.22, 0.0)],
            six,
            grey,
        );
        blob(&mut stone, base + Vec3::Y * 1.22, 0.055, 0.07, 6, grey);
        for (n, side) in
            [(Vec3::Z, Vec3::X), (Vec3::X, -Vec3::Z), (-Vec3::Z, -Vec3::X), (-Vec3::X, Vec3::Z)]
        {
            let c = base + Vec3::Y * 0.84 + n * 0.122;
            crate::room::picture(&mut glow, c, side, Vec3::Y, 0.13, 0.14, rgb(255, 190, 110));
        }
        halos.push((base + Vec3::Y * 0.84, 0.4, Color::new(1.0, 0.62, 0.28, 0.5)));
    }

    // The alcove of the left wall: a raised floor of dark boards, the
    // hanging scroll, a bonsai on a stand, flowers in a dish.
    let mut art = MeshBuilder::default();
    let mut lacquer = MeshBuilder::default();
    let mut green = MeshBuilder::default();
    let mut clay = MeshBuilder::default();
    {
        let w = &ws[2];
        let alcove = Color::new(0.8, 0.84, 0.74, 1.0);
        recess(&mut sand, w, (3.0, 5.4), (0.0, 2.6), 0.7, cell, alcove);
        recess(&mut sand, w, (1.25, 2.85), (0.0, 2.6), 0.5, cell, alcove);
        wall_timber(&mut wood, w, 4.2, 0.065, -0.31, vec3(2.4, 0.13, 0.78), rgb(92, 62, 48));
        for (a, b) in [(1.25, 2.85), (3.0, 5.4)] {
            wall_timber(
                &mut wood,
                w,
                (a + b) / 2.0,
                2.1 + 0.045,
                0.0,
                vec3(b - a, 0.09, 0.1),
                beam,
            );
        }
        // The post between the two: a trunk left round, polished.
        tube(
            &mut lacquer,
            at(w, 2.925, 0.0, 0.07),
            at(w, 2.925, LINTEL, 0.07),
            0.075,
            segs.max(12),
            rgb(150, 92, 58),
        );
        // The scroll.
        let c = at(w, 4.5, 1.22, -0.68);
        crate::room::picture(&mut art, c, w.along, Vec3::Y, 0.56, 1.7, WHITE);
        for v in art.vertices.iter_mut() {
            v.uv.x *= 0.25;
        }
        for (y, r) in [(0.85f32, 0.016f32), (-0.85, 0.022)] {
            tube(
                &mut lacquer,
                c + Vec3::Y * y - w.along * 0.31 + w.inward * 0.012,
                c + Vec3::Y * y + w.along * 0.31 + w.inward * 0.012,
                r,
                8,
                rgb(60, 30, 22),
            );
        }
        for s in [-1.0f32, 1.0] {
            tube(
                &mut dark,
                c + vec3(0.0, 0.85, 0.0) + w.along * 0.22 * s,
                c + vec3(0.0, 1.06, 0.0),
                0.003,
                4,
                rgb(30, 24, 20),
            );
        }
        // The bonsai on its stand.
        let stand = at(w, 3.6, 0.13, -0.32);
        timber(&mut wood, stand + Vec3::Y * 0.27, vec3(0.3, 0.03, 0.5), rgb(84, 52, 40));
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            timber(
                &mut wood,
                stand + vec3(sx * 0.12, 0.13, sz * 0.21),
                vec3(0.03, 0.26, 0.03),
                rgb(84, 52, 40),
            );
        }
        let pot = stand + Vec3::Y * 0.285;
        clay.cuboid(pot + Vec3::Y * 0.04, vec3(0.2, 0.08, 0.32), 0.0, rgb(62, 84, 110), 1.0);
        clay.cuboid(pot + Vec3::Y * 0.082, vec3(0.17, 0.004, 0.29), 0.0, rgb(40, 52, 34), 1.0);
        let trunk = [
            vec3(0.0, 0.08, 0.03),
            vec3(0.01, 0.2, -0.03),
            vec3(-0.01, 0.31, 0.04),
            vec3(0.01, 0.42, -0.02),
            vec3(0.0, 0.5, -0.07),
        ];
        let bark = rgb(96, 70, 52);
        for (k, s) in trunk.windows(2).enumerate() {
            tube(&mut green, pot + s[0], pot + s[1], 0.026 - k as f32 * 0.005, 7, bark);
        }
        for (k, (from, to, r)) in [
            (1usize, vec3(0.02, 0.24, -0.17), 0.1f32),
            (2, vec3(-0.01, 0.36, 0.17), 0.09),
            (3, vec3(0.02, 0.45, -0.15), 0.075),
            (4, vec3(0.0, 0.55, -0.05), 0.085),
            (2, vec3(0.03, 0.3, 0.06), 0.06),
        ]
        .iter()
        .enumerate()
        {
            tube(&mut green, pot + trunk[*from], pot + *to, 0.008, 5, bark);
            let leaf = [rgb(46, 92, 50), rgb(58, 108, 56)][k % 2];
            blob(
                &mut green,
                pot + *to + Vec3::Y * 0.015,
                *r,
                r * 0.42,
                if detailed { 12 } else { 8 },
                leaf,
            );
        }
        // Flowers in a shallow dish: three stems of different heights.
        if medium {
            let dish = at(w, 5.0, 0.13, -0.3);
            clay.lathe(
                dish,
                &[(0.0, 0.07), (0.02, 0.15), (0.05, 0.165), (0.05, 0.15), (0.025, 0.0)],
                segs,
                rgb(52, 50, 56),
            );
            for (k, (lean, h)) in [
                (vec3(0.02, 0.0, -0.1), 0.78f32),
                (vec3(0.06, 0.0, 0.12), 0.52),
                (vec3(0.1, 0.0, -0.02), 0.3),
            ]
            .iter()
            .enumerate()
            {
                let tip = dish + *lean + Vec3::Y * *h;
                let mid = dish + *lean * 0.3 + Vec3::Y * *h * 0.55;
                tube(&mut green, dish + Vec3::Y * 0.03, mid, 0.006, 5, rgb(70, 90, 50));
                tube(&mut green, mid, tip, 0.005, 5, rgb(70, 90, 50));
                let petal = [rgb(244, 236, 226), rgb(226, 120, 140), rgb(240, 200, 90)][k];
                blob(&mut clay, tip, 0.045, 0.035, 8, petal);
                // A long leaf beside each stem.
                let side = vec3(0.0, 0.0, 0.03);
                green.quad(
                    [
                        dish + Vec3::Y * 0.04 - side,
                        dish + Vec3::Y * 0.04 + side,
                        mid + *lean * 0.6 + side * 0.2,
                        mid + *lean * 0.6 - side * 0.2,
                    ],
                    [Vec2::ZERO; 4],
                    rgb(52, 104, 56),
                );
            }
        }
        // The shelves beside the alcove: two boards at different heights,
        // a cupboard above and one below.
        let shelf = rgb(104, 70, 52);
        wall_timber(&mut wood, w, 1.75, 1.0, -0.27, vec3(1.0, 0.03, 0.42), shelf);
        wall_timber(&mut wood, w, 2.37, 1.28, -0.27, vec3(0.96, 0.03, 0.42), shelf);
        wall_timber(&mut wood, w, 2.1, 1.14, -0.12, vec3(0.03, 0.25, 0.03), shelf);
        for (y, h) in [(0.19f32, 0.38f32), (1.9, 0.4)] {
            wall_timber(&mut wood, w, 2.05, y, -0.25, vec3(1.6, h, 0.44), shelf);
            // Its two small sliding doors of gold paper.
            for (k, a) in [1.66f32, 2.44].iter().enumerate() {
                let c = at(w, *a, y, -0.025 + 0.004);
                crate::room::picture(
                    &mut clay,
                    c,
                    w.along,
                    Vec3::Y,
                    0.74,
                    h - 0.08,
                    rgb(196, 170, 112),
                );
                let pull = at(w, a + if k == 0 { 0.27 } else { -0.27 }, y, -0.019);
                disc_facing(&mut dark, pull, w.inward, 0.022, 10, rgb(30, 24, 20));
            }
        }
        if medium {
            // On the shelves: a tea caddy, a vase, a lacquer box, an incense burner.
            let on = |a: f32, y: f32| at(w, a, y + 0.015, -0.27);
            clay.lathe(
                on(1.5, 1.0),
                &[(0.0, 0.04), (0.015, 0.05), (0.09, 0.05), (0.1, 0.035), (0.11, 0.035)],
                segs,
                rgb(40, 26, 22),
            );
            clay.lathe(
                on(1.95, 1.0),
                &[(0.0, 0.035), (0.06, 0.07), (0.14, 0.05), (0.2, 0.02), (0.24, 0.03)],
                segs,
                rgb(210, 216, 210),
            );
            lacquer.cuboid(
                on(2.3, 1.28) + Vec3::Y * 0.04,
                vec3(0.16, 0.08, 0.24),
                0.0,
                rgb(150, 26, 22),
                1.0,
            );
            clay.lathe(
                on(2.66, 1.28),
                &[(0.0, 0.03), (0.01, 0.06), (0.06, 0.07), (0.08, 0.05), (0.1, 0.012)],
                segs,
                rgb(92, 110, 96),
            );
            lacquer.cuboid(
                at(w, 2.05, 0.38 + 0.03, -0.25),
                vec3(0.2, 0.06, 0.3),
                0.0,
                rgb(26, 22, 22),
                1.0,
            );
        }
        // A small paper window, a chest under it with two practice swords.
        let (a, b, lo, hi) = (6.15, 7.05, 1.35, 2.15);
        paper(&mut sheets, w, (a, b), (lo, hi), -0.05, vec2(0.225, 0.2), &cool);
        for x in [a, b] {
            wall_timber(
                &mut wood,
                w,
                x,
                (lo + hi) / 2.0,
                0.0,
                vec3(0.05, hi - lo + 0.05, 0.1),
                beam,
            );
        }
        for y in [lo, hi] {
            wall_timber(&mut wood, w, (a + b) / 2.0, y, 0.0, vec3(b - a, 0.05, 0.1), beam);
        }
        let chest = rgb(110, 70, 50);
        wall_timber(&mut wood, w, 6.6, 0.44, 0.26, vec3(1.3, 0.8, 0.46), chest);
        wall_timber(&mut wood, w, 6.6, 0.02, 0.26, vec3(1.36, 0.04, 0.5), rgb(70, 46, 36));
        wall_timber(&mut wood, w, 6.6, 0.85, 0.26, vec3(1.36, 0.03, 0.5), rgb(70, 46, 36));
        for row in 0..3 {
            let y = 0.19 + row as f32 * 0.25;
            for a in [6.29f32, 6.91] {
                let c = at(w, a, y, 0.493);
                crate::room::picture(&mut dark, c, -w.along, Vec3::Y, 0.58, 0.21, rgb(26, 18, 14));
                let face = at(w, a, y, 0.497);
                crate::room::picture(
                    &mut lacquer,
                    face,
                    -w.along,
                    Vec3::Y,
                    0.56,
                    0.19,
                    rgb(124, 80, 56),
                );
                for s in [-1.0f32, 1.0] {
                    lacquer.cuboid(
                        at(w, a + s * 0.07, y, 0.505),
                        vec3(0.012, 0.03, 0.03),
                        0.0,
                        rgb(28, 26, 26),
                        1.0,
                    );
                }
                lacquer.cuboid(
                    at(w, a, y - 0.012, 0.512),
                    vec3(0.012, 0.012, 0.15),
                    0.0,
                    rgb(28, 26, 26),
                    1.0,
                );
            }
        }
        // The sword stand: two uprights with pegs, two wooden swords.
        let top = 0.865;
        for s in [-1.0f32, 1.0] {
            let c = at(w, 6.6 + s * 0.34, top, 0.24);
            timber(&mut wood, c + Vec3::Y * 0.015, vec3(0.2, 0.03, 0.06), rgb(60, 36, 28));
            timber(&mut wood, c + Vec3::Y * 0.2, vec3(0.035, 0.36, 0.04), rgb(60, 36, 28));
        }
        for (k, y) in [0.22f32, 0.36].iter().enumerate() {
            let oak = [rgb(206, 170, 118), rgb(150, 92, 56)][k];
            let p = |t: f32| at(w, 6.6 + t * 0.52, top + y + 0.03 * (1.0 - t * t), 0.27);
            for j in 0..6 {
                let (t0, t1) = (j as f32 / 3.0 - 1.0, (j + 1) as f32 / 3.0 - 1.0);
                tube(&mut lacquer, p(t0), p(t1), 0.015 - j as f32 * 0.0008, 7, oak);
            }
        }
    }

    // The folding screen in the front left corner: four leaves, cranes on gold.
    {
        let fold = [
            vec3(-5.05, 0.0, 2.75),
            vec3(-4.6, 0.0, 3.25),
            vec3(-3.95, 0.0, 3.1),
            vec3(-3.35, 0.0, 3.42),
            vec3(-2.72, 0.0, 3.2),
        ];
        for k in 0..4 {
            let (a, b) = (fold[k], fold[k + 1]);
            let (y0, y1) = (Vec3::Y * 0.05, Vec3::Y * 1.6);
            let n = (b - a).cross(Vec3::Y).normalize_or_zero();
            let front = -n * 0.012;
            let (u0, u1) = (0.25 + 0.75 * k as f32 / 4.0, 0.25 + 0.75 * (k + 1) as f32 / 4.0);
            art.quad(
                [a + y0 + front, b + y0 + front, b + y1 + front, a + y1 + front],
                [vec2(u0, 1.0), vec2(u1, 1.0), vec2(u1, 0.0), vec2(u0, 0.0)],
                WHITE,
            );
            // Its black lacquer frame and its back.
            let black = rgb(24, 20, 20);
            dark.quad(
                [b + y0 + n * 0.012, a + y0 + n * 0.012, a + y1 + n * 0.012, b + y1 + n * 0.012],
                [Vec2::ZERO; 4],
                rgb(60, 44, 36),
            );
            for y in [0.035f32, 1.615] {
                let (p, q) = (a + Vec3::Y * y, b + Vec3::Y * y);
                tube(&mut lacquer, p, q, 0.017, 4, black);
            }
            tube(&mut lacquer, a, a + Vec3::Y * 1.63, 0.017, 4, black);
            if k == 3 {
                tube(&mut lacquer, b, b + Vec3::Y * 1.63, 0.017, 4, black);
            }
        }
    }

    // Tea by the front wall: a low table, the pot and cups on a tray, two
    // cushions; flowering branches in a tall jar before the screens.
    let mut cloth = MeshBuilder::default();
    {
        let c = vec3(4.1, 0.0, 2.95);
        let low = rgb(96, 60, 44);
        timber(&mut wood, c + Vec3::Y * 0.32, vec3(1.0, 0.035, 0.62), low);
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            timber(&mut wood, c + vec3(sx * 0.42, 0.15, sz * 0.24), vec3(0.05, 0.3, 0.05), low);
        }
        cushion(
            &mut cloth,
            c + vec3(-0.92, 0.04, 0.0),
            vec3(0.56, 0.08, 0.56),
            0.12,
            rgb(40, 56, 110),
        );
        cushion(
            &mut cloth,
            c + vec3(0.1, 0.04, -0.72),
            vec3(0.56, 0.08, 0.56),
            -0.1,
            rgb(130, 40, 40),
        );
        let top = c + Vec3::Y * 0.3375;
        lacquer.cuboid(
            top + vec3(0.05, 0.008, 0.0),
            vec3(0.5, 0.016, 0.34),
            0.0,
            rgb(120, 22, 20),
            1.0,
        );
        if medium {
            // The teapot: its body, lid, spout and a handle over it.
            let pot = top + vec3(-0.05, 0.016, 0.02);
            let iron = rgb(44, 46, 52);
            clay.lathe(
                pot,
                &[
                    (0.0, 0.05),
                    (0.02, 0.075),
                    (0.06, 0.082),
                    (0.09, 0.06),
                    (0.1, 0.03),
                    (0.115, 0.012),
                    (0.125, 0.014),
                ],
                segs,
                iron,
            );
            tube(
                &mut clay,
                pot + vec3(0.07, 0.05, 0.0),
                pot + vec3(0.14, 0.09, 0.0),
                0.011,
                6,
                iron,
            );
            let arc: Vec<Vec3> = (0..=6)
                .map(|k| {
                    let t = k as f32 / 6.0 * std::f32::consts::PI;
                    pot + vec3(0.0, 0.09 + t.sin() * 0.075, t.cos() * 0.06)
                })
                .collect();
            for s in arc.windows(2) {
                tube(&mut clay, s[0], s[1], 0.005, 5, iron);
            }
            for (dx, dz) in [(0.17f32, -0.08f32), (0.2, 0.07), (-0.2, -0.09)] {
                let cup = top + vec3(0.05 + dx, 0.016, dz);
                clay.lathe(
                    cup,
                    &[(0.0, 0.02), (0.01, 0.03), (0.05, 0.036), (0.05, 0.03), (0.015, 0.0)],
                    segs.min(12),
                    rgb(214, 220, 212),
                );
                clay.disc(cup + Vec3::Y * 0.04, 0.03, segs.min(12), rgb(110, 124, 60));
            }
        }
        // The jar of branches in blossom.
        let jar = vec3(0.35, 0.0, HZ - 0.55);
        clay.lathe(
            jar,
            &[
                (0.0, 0.1),
                (0.04, 0.16),
                (0.24, 0.2),
                (0.4, 0.14),
                (0.5, 0.075),
                (0.56, 0.09),
                (0.56, 0.07),
            ],
            segs,
            rgb(48, 78, 96),
        );
        let twig = rgb(60, 40, 34);
        let branches: [&[Vec3]; 3] = [
            &[
                vec3(0.0, 0.5, 0.0),
                vec3(-0.1, 0.95, -0.03),
                vec3(-0.34, 1.3, 0.02),
                vec3(-0.42, 1.68, -0.05),
            ],
            &[
                vec3(0.0, 0.5, 0.0),
                vec3(0.14, 0.9, 0.0),
                vec3(0.2, 1.3, -0.06),
                vec3(0.42, 1.52, -0.02),
            ],
            &[
                vec3(0.0, 0.5, 0.0),
                vec3(0.02, 1.0, -0.05),
                vec3(-0.05, 1.45, -0.02),
                vec3(0.08, 1.9, -0.06),
            ],
        ];
        for (b, line) in branches.iter().enumerate() {
            for (k, s) in line.windows(2).enumerate() {
                tube(&mut green, jar + s[0], jar + s[1], 0.012 - k as f32 * 0.003, 5, twig);
                if !medium {
                    continue;
                }
                // Blossoms along the upper lengths, a side twig at each joint.
                let twig_tip =
                    jar + s[1] + vec3(if (b + k) % 2 == 0 { 0.16 } else { -0.15 }, 0.12, 0.03);
                tube(&mut green, jar + s[1], twig_tip, 0.004, 4, twig);
                let n = if k == 0 { 0 } else { 4 };
                for j in 0..n {
                    let t = (j as f32 + 0.5) / n as f32;
                    let h = hash(j, (b * 7 + k) as i32, 411) - 0.5;
                    let on = if j % 2 == 0 {
                        (jar + s[0]).lerp(jar + s[1], t)
                    } else {
                        (jar + s[1]).lerp(twig_tip, t)
                    };
                    let pink = [rgb(246, 196, 206), rgb(250, 222, 226), rgb(236, 160, 180)]
                        [(j as usize + b) % 3];
                    blob(&mut cloth, on + vec3(h * 0.05, 0.02, h * 0.04), 0.03, 0.024, 6, pink);
                }
            }
        }
    }
    // A board for a game of stones by the right wall, with its two bowls.
    if medium {
        let c = vec3(HX - 0.75, 0.0, -2.45);
        timber(&mut wood, c + Vec3::Y * 0.2, vec3(0.46, 0.2, 0.46), rgb(226, 186, 120));
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            clay.lathe(
                c + vec3(sx * 0.17, 0.0, sz * 0.17),
                &[(0.0, 0.025), (0.05, 0.045), (0.1, 0.03)],
                8,
                rgb(150, 110, 70),
            );
        }
        for (dz, stones) in [(-0.38f32, rgb(236, 234, 226)), (0.38, rgb(30, 30, 34))] {
            let bowl = c + vec3(0.05, 0.0, dz);
            clay.lathe(
                bowl,
                &[(0.0, 0.05), (0.03, 0.085), (0.08, 0.09), (0.1, 0.07)],
                segs,
                rgb(70, 40, 30),
            );
            clay.disc(bowl + Vec3::Y * 0.085, 0.074, segs, stones);
        }
        cushion(
            &mut cloth,
            c + vec3(-0.62, 0.04, 0.0),
            vec3(0.56, 0.08, 0.56),
            0.0,
            rgb(52, 84, 70),
        );
    }

    // The standing lanterns.
    for p in lanterns {
        floor_lantern(&mut wood, &mut glow, p, rgb(84, 56, 44));
        halos.push((p + Vec3::Y * 0.6, 0.5, Color::new(1.0, 0.7, 0.36, 0.42)));
    }

    lit.add(kit, wood, timber_tex);
    lit.add(kit, sand, plaster_tex);
    lit.add(kit, art, pictures_tex);
    lit.add(kit, stone, None);
    lit.add(kit, lively::stir(green, 0.02), None);
    lit.add(kit, cloth, None);
    lit.add(kit, dark, None);
    lit.shiny(kit, lacquer, None, VARNISH);
    lit.shiny(kit, clay, None, SATIN);
    add_glow(kit, sheets, shoji_tex);
    add_glow(kit, glow, None);

    // The moonlight that falls through each open bay onto the mats.
    if medium {
        let mut pools = MeshBuilder::default();
        for k in 1..5 {
            let (a, b) = (-HX + k as f32 * BAY + 0.1, -HX + (k + 1) as f32 * BAY - 0.1);
            let (near, far) = (-HZ + 0.02, -HZ + 2.3);
            let slant = 0.55;
            let bright = Color::new(0.5, 0.68, 1.0, 0.2);
            let clear = Color::new(0.5, 0.68, 1.0, 0.0);
            let n = Vec3::Y;
            let i = [
                pools.push(vec3(a, 0.006, near), Vec2::ZERO, n, bright),
                pools.push(vec3(b, 0.006, near), Vec2::ZERO, n, bright),
                pools.push(vec3(b + slant, 0.006, far), Vec2::ZERO, n, clear),
                pools.push(vec3(a + slant, 0.006, far), Vec2::ZERO, n, clear),
            ];
            pools.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        kit.add(pools, None, Surface::UNLIT, Layer::Blended);
    }
    for (p, size, color) in halos {
        kit.glow(p, size, color, false);
    }
}

/// The lamp over the table: a long lantern of paper in a timber lattice,
/// hung from the beam by two hangers.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let half = reach + 0.34;
    let (wide, tall) = (0.17, 0.26);
    let mut frame = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let wood = rgb(58, 36, 26);
    let (y0, y1) = (LAMP_Y, LAMP_Y + tall);
    let bar = |mb: &mut MeshBuilder, c: Vec3, s: Vec3| mb.cuboid(c, s, 0.0, wood, 1.0);
    // The long rails, the roof board and the uprights of the lattice.
    for z in [-wide, wide] {
        for y in [y0 + 0.012, y1 - 0.012] {
            bar(&mut frame, vec3(0.0, y, z), vec3(2.0 * half + 0.03, 0.024, 0.024));
        }
    }
    bar(&mut frame, vec3(0.0, y1 + 0.012, 0.0), vec3(2.0 * half + 0.16, 0.024, 2.0 * wide + 0.14));
    bar(&mut frame, vec3(0.0, y1 + 0.04, 0.0), vec3(2.0 * half - 0.1, 0.035, 2.0 * wide - 0.1));
    let bays = ((2.0 * half) / if quality >= Quality::Medium { 0.2 } else { 0.4 }).round() as i32;
    for k in 0..=bays {
        let x = -half + 2.0 * half * k as f32 / bays as f32;
        let thick = if k == 0 || k == bays { 0.026 } else { 0.012 };
        for z in [-wide, wide] {
            bar(&mut frame, vec3(x, (y0 + y1) / 2.0, z), vec3(thick, tall, thick + 0.004));
        }
        if k % 2 == 0 || quality >= Quality::High {
            bar(&mut frame, vec3(x, y0 + 0.008, 0.0), vec3(thick.min(0.014), 0.012, 2.0 * wide));
        }
    }
    for x in [-half, half] {
        for y in [y0 + 0.012, y1 - 0.012, (y0 + y1) / 2.0] {
            bar(
                &mut frame,
                vec3(x, y, 0.0),
                vec3(0.024, if y == (y0 + y1) / 2.0 { 0.012 } else { 0.024 }, 2.0 * wide),
            );
        }
        bar(&mut frame, vec3(x, (y0 + y1) / 2.0, 0.0), vec3(0.016, tall, 0.012));
    }
    for z in [-wide, wide] {
        bar(&mut frame, vec3(0.0, (y0 + y1) / 2.0 + 0.03, z), vec3(2.0 * half, 0.01, 0.014));
    }
    // The hangers, and a tassel at each end.
    for x in [-half * 0.62, half * 0.62] {
        bar(&mut frame, vec3(x, (y1 + HEIGHT) / 2.0, 0.0), vec3(0.03, HEIGHT - y1, 0.03));
        bar(&mut frame, vec3(x, HEIGHT - 0.14, 0.0), vec3(0.16, 0.03, 0.05));
    }
    // The paper: its long sides, its ends and the sheet under the flames.
    let d = wide - 0.006;
    let paper = |k: f32| Color::new(k, 0.86 * k, 0.6 * k * k, 1.0);
    let cols = 12;
    for z in [-d, d] {
        for k in 0..cols {
            let x = |k: i32| -half + 2.0 * half * k as f32 / cols as f32;
            // Brighter where a flame stands behind the paper.
            let tone = |x: f32| {
                let near = lamp_xs(reach)
                    .iter()
                    .map(|l| (-((x - l) / 0.26).powi(2)).exp())
                    .fold(0.0, f32::max);
                0.74 + 0.26 * near
            };
            let n = vec3(0.0, 0.0, z.signum());
            let (xa, xb) = (x(k), x(k + 1));
            let i = [
                glow.push(vec3(xa, y0, z), Vec2::ZERO, n, paper(tone(xa))),
                glow.push(vec3(xb, y0, z), Vec2::ZERO, n, paper(tone(xb))),
                glow.push(vec3(xb, y1, z), Vec2::ZERO, n, paper(tone(xb) * 0.8)),
                glow.push(vec3(xa, y1, z), Vec2::ZERO, n, paper(tone(xa) * 0.8)),
            ];
            glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
    for x in [-half + 0.006, half - 0.006] {
        glow.quad(
            [vec3(x, y0, -d), vec3(x, y0, d), vec3(x, y1, d), vec3(x, y1, -d)],
            [Vec2::ZERO; 4],
            paper(0.74),
        );
    }
    glow.quad(
        [
            vec3(-half, y0 + 0.004, d),
            vec3(half, y0 + 0.004, d),
            vec3(half, y0 + 0.004, -d),
            vec3(-half, y0 + 0.004, -d),
        ],
        [Vec2::ZERO; 4],
        rgb(255, 236, 196),
    );
    kit.add(frame, None, Surface::lit(0.3, 24.0, 0.05, 0.12), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The night garden through the open screens: the moon, hills, a pine.
    gradient(wall, rgb(10, 16, 44), rgb(34, 58, 110), 8);
    let moon = vec2(wall.x + wall.w * 0.33, wall.y + wall.h * 0.46);
    let r = wall.h * 0.26;
    draw_circle(moon.x, moon.y, r * 1.5, rgba(120, 160, 230, 0.16));
    draw_circle(moon.x, moon.y, r * 1.2, rgba(150, 185, 240, 0.2));
    draw_circle(moon.x, moon.y, r, rgb(250, 246, 222));
    draw_circle(moon.x - r * 0.3, moon.y - r * 0.2, r * 0.22, rgba(206, 208, 200, 0.6));
    draw_circle(moon.x + r * 0.25, moon.y + r * 0.3, r * 0.16, rgba(206, 208, 200, 0.5));
    for k in 0..6 {
        let (x0, x1) = (wall.x + wall.w * k as f32 / 6.0, wall.x + wall.w * (k + 1) as f32 / 6.0);
        let top = wall.y + wall.h * (0.74 - 0.1 * ((k * 5 % 3) as f32 / 2.0));
        let base = wall.y + wall.h;
        let peak = vec2(x0 + (x1 - x0) * (0.3 + 0.2 * (k % 3) as f32), top);
        draw_triangle(vec2(x0, base), peak, vec2(x1, base), rgb(22, 38, 72));
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.86, wall.w, wall.h * 0.14, rgb(14, 26, 44));
    draw_rectangle(
        moon.x - r * 0.45,
        wall.y + wall.h * 0.9,
        r * 0.9,
        1.5,
        rgba(240, 240, 226, 0.8),
    );
    draw_rectangle(
        moon.x - r * 0.3,
        wall.y + wall.h * 0.95,
        r * 0.6,
        1.5,
        rgba(240, 240, 226, 0.6),
    );
    // The pine's trunk and its pads of needles.
    let pine = vec2(wall.x + wall.w * 0.66, wall.y + wall.h);
    draw_line(pine.x, pine.y, pine.x + wall.w * 0.05, wall.y + wall.h * 0.3, 2.5, rgb(8, 14, 16));
    for (dx, dy, w) in
        [(0.05f32, 0.3f32, 0.13f32), (0.0, 0.44, 0.09), (0.1, 0.5, 0.1), (0.03, 0.2, 0.08)]
    {
        let c = vec2(pine.x + wall.w * dx, wall.y + wall.h * dy);
        draw_ellipse(c.x, c.y, wall.w * w, wall.h * 0.05, rgb(8, 20, 20));
    }
    // The paper screens slid to the sides, the posts, the lintel.
    let paper = rgb(246, 214, 160);
    for (x, w) in [(0.0f32, 0.17f32), (0.83, 0.17)] {
        let s = Rect::new(wall.x + wall.w * x, wall.y + wall.h * 0.16, wall.w * w, wall.h * 0.84);
        gradient(s, rgb(214, 170, 110), paper, 5);
        for k in 1..3 {
            let lx = s.x + s.w * k as f32 / 3.0;
            draw_line(lx, s.y, lx, s.y + s.h, 1.0, rgb(70, 44, 30));
        }
        for k in 1..6 {
            let ly = s.y + s.h * k as f32 / 6.0;
            draw_line(s.x, ly, s.x + s.w, ly, 1.0, rgb(70, 44, 30));
        }
    }
    let timber = rgb(52, 32, 22);
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(34, 22, 16));
    draw_rectangle(wall.x, wall.y + wall.h * 0.1, wall.w, wall.h * 0.07, timber);
    for x in [0.0f32, 0.17, 0.5, 0.83, 1.0] {
        draw_rectangle(wall.x + wall.w * x - 2.0, wall.y, 4.0, wall.h, timber);
    }
    // A paper lantern hanging on each side.
    for x in [0.21f32, 0.79] {
        let c = vec2(wall.x + wall.w * x, wall.y + wall.h * 0.36);
        draw_line(c.x, wall.y + wall.h * 0.17, c.x, c.y, 1.0, rgb(20, 14, 12));
        draw_circle(c.x, c.y, wall.h * 0.16, rgba(255, 170, 80, 0.2));
        draw_ellipse(c.x, c.y, wall.h * 0.07, wall.h * 0.1, rgb(255, 176, 92));
        draw_rectangle(
            c.x - wall.h * 0.04,
            c.y - wall.h * 0.115,
            wall.h * 0.08,
            2.0,
            rgb(24, 18, 16),
        );
        draw_rectangle(
            c.x - wall.h * 0.04,
            c.y + wall.h * 0.095,
            wall.h * 0.08,
            2.0,
            rgb(24, 18, 16),
        );
    }
    // The tatami, its borders, the moonlight on it.
    gradient(floor, rgb(150, 142, 92), rgb(94, 88, 56), 5);
    for k in 1..6 {
        let t = k as f32 / 6.0;
        let (top, bottom) = (floor.x + floor.w * t, floor.x + floor.w * (t * 1.4 - 0.2));
        draw_line(top, floor.y, bottom, floor.y + floor.h, 1.5, rgb(26, 32, 52));
    }
    draw_line(
        floor.x,
        floor.y + floor.h * 0.45,
        floor.x + floor.w,
        floor.y + floor.h * 0.45,
        1.5,
        rgb(26, 32, 52),
    );
    quad(
        vec2(floor.x + floor.w * 0.2, floor.y),
        vec2(floor.x + floor.w * 0.8, floor.y),
        vec2(floor.x + floor.w * 0.95, floor.y + floor.h * 0.5),
        vec2(floor.x + floor.w * 0.25, floor.y + floor.h * 0.5),
        rgba(130, 170, 255, 0.13),
    );
    draw_rectangle(floor.x, floor.y, floor.w, 2.0, rgb(40, 26, 18));
    // The long paper lantern over the table.
    let c = vec2(table_c.x, wall.y + wall.h * 0.52);
    for sx in [-1.0f32, 1.0] {
        draw_line(
            c.x + sx * table_w * 0.22,
            wall.y,
            c.x + sx * table_w * 0.22,
            c.y,
            1.0,
            rgb(20, 14, 12),
        );
    }
    draw_rectangle(
        c.x - table_w * 0.3,
        c.y - 1.0,
        table_w * 0.6,
        wall.h * 0.13,
        rgb(255, 226, 164),
    );
    draw_rectangle(c.x - table_w * 0.32, c.y - 2.5, table_w * 0.64, 2.0, timber);
    draw_rectangle(c.x - table_w * 0.3, c.y + wall.h * 0.13 - 1.5, table_w * 0.6, 1.5, timber);
    for k in 0..=6 {
        let x = c.x - table_w * 0.3 + table_w * 0.6 * k as f32 / 6.0;
        draw_line(x, c.y, x, c.y + wall.h * 0.13, 1.0, timber);
    }
}
