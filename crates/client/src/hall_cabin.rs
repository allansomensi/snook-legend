//! Captain's cabin: the captain's cabin of a sailing ship: stern windows on a moonlit sea, charts, lanterns, chests.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface, Turn};
use crate::hall_textures as tx;
use crate::halls::add_view;
use crate::halls::{
    Lighting, Wall, add_glow, bottles, cell, cushion, floor_and_ceiling, lamp_xs, light, rgb, rug,
    table_lights, walls,
};
use crate::living::Fire;
use crate::living::View;
use crate::more_halls::{both, wall_box, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.3;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.11, 0.08, 0.055)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.84, 0.58, 1.0))
}

const BRASS_C: Color = Color::new(0.68, 0.49, 0.19, 1.0);
const IRON: Color = Color::new(0.1, 0.1, 0.105, 1.0);

// --- Shapes --------------------------------------------------------------------

/// A point of a wall: `a` metres along it, `y` up, `out` into the room.
fn wp(w: &Wall, a: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * a + Vec3::Y * y + w.inward * out
}

/// A quad turned so that it faces `toward`, with texture coordinates in
/// metres × `uv`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], toward: Vec3, color: Color, uv: f32) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(toward) < 0.0 { [p[3], p[2], p[1], p[0]] } else { p };
    mb.quad_world_uv(p, color, uv);
}

/// A box from `a` to `b`, `w` wide along `side` (across its length) and
/// `h` thick the other way.
#[allow(clippy::too_many_arguments)]
fn bar(mb: &mut MeshBuilder, a: Vec3, b: Vec3, side: Vec3, w: f32, h: f32, color: Color, uv: f32) {
    let axis = (b - a).normalize_or_zero();
    let side = side.normalize_or_zero();
    let up = axis.cross(side).normalize_or_zero();
    let (s, u) = (side * w / 2.0, up * h / 2.0);
    face(mb, [a + s - u, b + s - u, b + s + u, a + s + u], side, color, uv);
    face(mb, [a - s - u, b - s - u, b - s + u, a - s + u], -side, color, uv);
    face(mb, [a - s + u, b - s + u, b + s + u, a + s + u], up, color, uv);
    face(mb, [a - s - u, b - s - u, b + s - u, a + s - u], -up, color, uv);
    face(mb, [a - s - u, a + s - u, a + s + u, a - s + u], -axis, color, uv);
    face(mb, [b - s - u, b + s - u, b + s + u, b - s + u], axis, color, uv);
}

/// A ball squashed to the half sizes `radii`.
fn blob(mb: &mut MeshBuilder, c: Vec3, radii: Vec3, segs: u32, color: Color) {
    let rings = (segs / 2).max(4);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let t = k as f32 / rings as f32 * std::f32::consts::PI;
            (-t.cos(), if k == 0 || k == rings { 0.0 } else { t.sin() })
        })
        .collect();
    let first = mb.len();
    mb.lathe(Vec3::ZERO, &profile, segs, color);
    for v in &mut mb.vertices[first..] {
        let n = (v.position / radii).normalize_or_zero();
        v.normal = n.extend(0.0);
        v.position = c + v.position * radii;
    }
}

/// A flat plate with the outline `pts` (convex, counter-clockwise seen
/// from +Z) in the plane `z`, facing +Z.
fn plate(mb: &mut MeshBuilder, pts: &[Vec2], z: f32, color: Color) {
    let first = mb.push(pts[0].extend(z), Vec2::ZERO, Vec3::Z, color);
    let mut prev = mb.push(pts[1].extend(z), Vec2::ZERO, Vec3::Z, color);
    for p in &pts[2..] {
        let cur = mb.push(p.extend(z), Vec2::ZERO, Vec3::Z, color);
        mb.indices.extend_from_slice(&[first, prev, cur]);
        prev = cur;
    }
}

/// A slab with the outline `pts` (see [`plate`]) between `z0` and `z1`.
fn slab(mb: &mut MeshBuilder, pts: &[Vec2], z0: f32, z1: f32, color: Color) {
    plate(mb, pts, z1, color);
    let back: Vec<Vec2> = pts.iter().rev().copied().collect();
    let first = mb.len();
    plate(mb, &back, z0, color);
    for v in &mut mb.vertices[first..] {
        v.normal = (-Vec3::Z).extend(0.0);
    }
    let mid = pts.iter().fold(Vec2::ZERO, |s, p| s + *p) / pts.len() as f32;
    for k in 0..pts.len() {
        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
        let out = ((a + b) / 2.0 - mid).extend(0.0);
        face(mb, [a.extend(z0), b.extend(z0), b.extend(z1), a.extend(z1)], out, color, 1.0);
    }
}

/// Adds `src` to `dst`, turned by `rot` and moved to `at`.
fn place(dst: &mut MeshBuilder, src: &MeshBuilder, at: Vec3, rot: Quat) {
    let base = dst.vertices.len();
    assert!(base + src.vertices.len() < u16::MAX as usize, "mesh too large");
    for v in &src.vertices {
        let mut v = *v;
        v.position = at + rot * v.position;
        v.normal = (rot * v.normal.truncate()).extend(0.0);
        dst.vertices.push(v);
    }
    dst.indices.extend(src.indices.iter().map(|i| i + base as u16));
}

/// A pool of light lying on the floor (the glow texture), of half sizes
/// `hx` and `hz`.
fn floor_pool(mb: &mut MeshBuilder, c: Vec3, hx: f32, hz: f32, color: Color) {
    mb.quad(
        [
            c + vec3(-hx, 0.0, hz),
            c + vec3(hx, 0.0, hz),
            c + vec3(hx, 0.0, -hz),
            c + vec3(-hx, 0.0, -hz),
        ],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        color,
    );
}

/// A candle with its flame; returns where the flame burns.
fn candle(wax: &mut MeshBuilder, flames: &mut MeshBuilder, at: Vec3, h: f32, segs: u32) -> Vec3 {
    wax.lathe(at, &[(0.0, 0.014), (h, 0.013), (h + 0.004, 0.006)], segs, rgb(236, 224, 196));
    let top = at + Vec3::Y * (h + 0.004);
    let from = flames.indices.len();
    flames.lathe(
        top,
        &[(0.0, 0.0), (0.012, 0.009), (0.03, 0.007), (0.055, 0.0)],
        segs.max(6),
        rgb(255, 206, 110),
    );
    flames.burns(from, Fire::candle(top));
    top + Vec3::Y * 0.03
}

/// A chain hanging from `top` down to `foot` (links on High, a rod below).
fn chain(mb: &mut MeshBuilder, top: Vec3, foot: Vec3, links: bool, color: Color) {
    if !links {
        tube(mb, top, foot, 0.006, 5, color);
        return;
    }
    let n = ((top - foot).length() / 0.055).ceil().max(1.0) as usize;
    let d = (foot - top) / n as f32;
    let side = d.cross(Vec3::X).normalize_or_zero();
    let other = d.cross(side).normalize_or_zero();
    for k in 0..n {
        let (a, b) = (top + d * (k as f32 - 0.1), top + d * (k as f32 + 1.1));
        let s = if k % 2 == 0 { side } else { other };
        bar(mb, a, b, s, 0.03, 0.007, color, 1.0);
    }
}

/// A ring of tube round `c` in the plane across `n`.
#[allow(clippy::too_many_arguments)]
fn ring(
    mb: &mut MeshBuilder,
    c: Vec3,
    n: Vec3,
    radius: f32,
    r: f32,
    segs: u32,
    sides: u32,
    color: Color,
) {
    let side = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = side.cross(n).normalize_or_zero();
    let v = n.cross(u);
    let p = |k: u32| {
        let a = k as f32 / segs as f32 * std::f32::consts::TAU;
        c + (u * a.cos() + v * a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, sides, color);
    }
}

/// A rod with closed ends (a telescope's tube, a rolled chart).
fn rod(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color, ends: Color) {
    tube(mb, a, b, r, segs, color);
    let d = (b - a).normalize_or_zero();
    disc_facing(mb, a, -d, r, segs, ends);
    disc_facing(mb, b, d, r, segs, ends);
}

// --- Textures ------------------------------------------------------------------

/// Mahogany panelling: two raised panels a tile, each in a frame of
/// stiles and rails, the bevels catching the light.
fn panelling() -> Pixels {
    image(256, |u, v| {
        let px = (u * 2.0).fract();
        let k = (u * 2.0) as u32;
        // Metres from the frame's edges (a panel is 0.5 m by 1 m).
        let dx = px.min(1.0 - px) * 0.5;
        let (top, bottom) = (v - 0.09, 0.87 - v);
        let side = dx - 0.065;
        let inset = side.min(top).min(bottom);
        let figure = fbm(u * 4.0, v * 4.0, 4, 401 + k, 4) - 0.5;
        let mut t = 0.42 + figure * 0.4;
        let mut shade = 1.0;
        if inset < 0.0 {
            // The frame: the stiles' grain runs up, the rails' across.
            let grain = if side < 0.0 {
                noise(u * 110.0, v * 5.0, 256, 403) - 0.5
            } else {
                noise(u * 6.0, v * 100.0, 256, 405) - 0.5
            };
            t += grain * 0.3;
            if dx < 0.003
                || v < 0.004
                || side >= 0.0 && side.min(-top.min(bottom)) < 0.004 && side < 0.004
            {
                shade = 0.5;
            }
        } else if inset < 0.03 {
            // The bevel round the panel: dark under the top rail, light
            // over the bottom one.
            shade = if inset == top {
                0.55
            } else if inset == bottom {
                1.35
            } else if px < 0.5 {
                0.75
            } else {
                1.15
            };
        } else {
            let grain = noise(u * 80.0, v * 4.0 + k as f32, 256, 407) - 0.5;
            t += grain * 0.35 - 0.06;
            if inset < 0.036 {
                shade = 1.2;
            }
        }
        let c = tx::mix([0.44, 0.21, 0.10], [0.15, 0.065, 0.03], t);
        tx::to8(c.map(|c| c * shade))
    })
}

/// The deck: long planks, oiled dark, their seams payed with pitch,
/// treenails at the butts.
fn deck(size: u16) -> Pixels {
    image(size, |u, v| {
        let b = (v * 6.0).floor();
        let y = v * 6.0 - b;
        let along = (u + hash(b as i32, 1, 411)).fract();
        let tone = (hash(b as i32, 2, 411) - 0.5) * 0.28;
        let grain = fbm(u * 2.0, y * 2.0 + b * 1.7, 2, 413, 4) - 0.5;
        let streak = noise(u * 64.0, y * 3.0 + b * 5.0, 64, 415) - 0.5;
        let wear = fbm(u * 4.0, v * 4.0, 4, 417, 3) - 0.5;
        let mut t = 0.38 + tone + grain * 0.5 + streak * 0.22 - wear * 0.3;
        let nail = |cx: f32| {
            ((along - cx) * 6.0 * 1.2).hypot(y - 0.28) < 0.07
                || ((along - cx) * 6.0 * 1.2).hypot(y - 0.72) < 0.07
        };
        if nail(0.02) || nail(0.98) {
            t += 0.3;
        }
        if !(0.045..=0.955).contains(&y) || along < 0.004 {
            return [9, 7, 6];
        }
        textures::lerp3([0.52, 0.35, 0.19], [0.19, 0.11, 0.055], t)
    })
}

/// The planking of the deck overhead and of the ship's sides.
fn boards() -> Pixels {
    image(256, |u, v| {
        let k = (v * 5.0).floor();
        let y = v * 5.0 - k;
        let tone = (hash(k as i32, 1, 421) - 0.5) * 0.3;
        let grain = fbm(u * 2.0, y * 3.0 + k, 2, 423, 4) - 0.5;
        let streak = noise(u * 4.0, y * 14.0 + k * 5.0, 256, 425) - 0.5;
        let mut t = 0.36 + tone + grain * 0.5 + streak * 0.25;
        if !(0.035..=0.965).contains(&y) {
            t = 1.35;
        } else if y < 0.08 {
            t -= 0.12;
        }
        textures::lerp3([0.50, 0.32, 0.17], [0.15, 0.08, 0.04], t)
    })
}

/// The moonlit sea astern (2:1): a full moon among silver-edged clouds,
/// its path glittering on the swell, an island with one light and a ship
/// under sail on the horizon.
fn moonlit_sea() -> Pixels {
    const HORIZON: f32 = 0.52;
    // How many times as wide as tall the picture is hung.
    const WIDE: f32 = 2.86;
    tx::image_wh(512, 256, |u, v| {
        let moon = vec2(0.43, 0.3);
        let dm = ((u - moon.x) * WIDE).hypot(v - moon.y);
        if v < HORIZON {
            let h = v / HORIZON;
            let mut c = tx::mix([0.015, 0.03, 0.085], [0.09, 0.15, 0.27], tx::smooth(0.0, 1.0, h));
            let star = hash((u * 512.0) as i32, (v * 256.0) as i32, 431);
            if star > 0.9965 {
                c = tx::mix(c, [0.9, 0.92, 1.0], (star - 0.9965) * 240.0 * (1.0 - h));
            }
            // The moon and the glow round it.
            c = tx::mix(c, [0.45, 0.55, 0.75], tx::smooth(0.42, 0.0, dm) * 0.55);
            if dm < 0.052 {
                let mare = fbm(u * 40.0, v * 20.0, 64, 433, 3);
                c = tx::mix([1.0, 0.98, 0.9], [0.78, 0.8, 0.82], tx::smooth(0.45, 0.7, mare));
                c = tx::mix(c, [0.6, 0.68, 0.8], tx::smooth(0.044, 0.052, dm));
            }
            // Clouds in long banks, silver where the moon is behind them.
            let bank = fbm(u * 5.0 + 3.0, v * 16.0, 64, 435, 5);
            let cover = tx::smooth(0.5, 0.68, bank) * tx::smooth(0.02, 0.2, h);
            let lit = tx::smooth(0.5, 0.05, dm);
            let cloud = tx::mix(
                [0.045, 0.06, 0.11],
                [0.62, 0.68, 0.8],
                lit * (0.35 + 0.65 * tx::smooth(0.7, 0.5, bank)),
            );
            c = tx::mix(c, cloud, cover * 0.92);
            // The island: a dark hump with a light on it.
            let island = HORIZON
                - 0.05
                    * tx::smooth(0.08, 0.0, (u - 0.14).abs())
                    * (0.7 + 0.5 * noise(u * 60.0, 0.5, 64, 437));
            if v > island {
                c = [0.02, 0.035, 0.06];
            }
            if ((u - 0.155) * WIDE).hypot(v - HORIZON + 0.036) < 0.006 {
                c = [1.0, 0.8, 0.45];
            }
            // The ship: a hull and three masts of pale sails.
            let (sx, sy) = ((u - 0.74) * WIDE, HORIZON - v);
            if sy < 0.012 && sx.abs() < 0.05 - (0.012 - sy) * 0.8 && sy > 0.0 {
                c = [0.02, 0.03, 0.05];
            }
            for (mx, mh) in [(-0.03f32, 0.062f32), (0.0, 0.08), (0.03, 0.056)] {
                let dx = sx - mx;
                if dx.abs() < 0.0015 && sy < mh + 0.008 && sy > 0.01 {
                    c = [0.02, 0.03, 0.05];
                }
                for (k, top) in [mh, mh * 0.66, mh * 0.36].into_iter().enumerate() {
                    let wide = 0.008 + k as f32 * 0.003;
                    if sy < top && sy > top - mh * 0.26 && dx > -wide * 0.6 && dx < wide * 1.4 {
                        c = tx::mix(
                            [0.34, 0.4, 0.52],
                            [0.2, 0.25, 0.36],
                            (dx + wide) / (2.0 * wide),
                        );
                    }
                }
            }
            return tx::to8(c);
        }
        // The sea: dark swell, the moon's path widening towards the ship.
        let d = (v - HORIZON) / (1.0 - HORIZON);
        let mut c = tx::mix([0.07, 0.12, 0.2], [0.012, 0.03, 0.06], tx::smooth(0.0, 0.7, d));
        let stretch = 30.0 + 260.0 * (1.0 - d).powi(2);
        let ripple = noise(u * 26.0, v * stretch, 256, 439) * 0.6
            + noise(u * 60.0, v * stretch * 2.2, 256, 441) * 0.4;
        let path = tx::smooth(0.025 + d * 0.2, 0.0, (u - moon.x).abs());
        let glitter = path * tx::smooth(0.5 - path * 0.25, 0.72, ripple);
        c = tx::mix(c, [0.86, 0.92, 1.0], glitter * 0.95);
        c = tx::mix(c, [0.2, 0.3, 0.45], tx::smooth(0.62, 0.85, ripple) * (1.0 - path) * 0.35);
        c = tx::mix(c, [0.25, 0.36, 0.5], tx::smooth(0.03, 0.0, d) * 0.5);
        // The ship's own wake, pale and broken, close under the stern.
        let wake = tx::smooth(0.5, 1.0, d) * tx::smooth(0.35, 0.0, (u - 0.5).abs() - d * 0.2);
        let foam = fbm(u * 30.0, v * 40.0, 64, 443, 3);
        c = tx::mix(c, [0.5, 0.6, 0.7], wake * tx::smooth(0.5, 0.75, foam) * 0.6);
        tx::to8(c)
    })
}

/// A sea chart spread on the table: a coast with its soundings and hills,
/// rhumb lines from a compass rose, a course pricked in red. No words.
fn chart(u: f32, v: f32) -> [f32; 3] {
    let ink = [0.2, 0.12, 0.06];
    let stain = fbm(u * 5.0, v * 5.0, 8, 451, 4);
    let mut c = tx::mix([0.88, 0.79, 0.60], [0.68, 0.56, 0.38], stain);
    let (x, y) = (u * 1.3, v);
    let f = fbm(u * 3.0 + 0.3, v * 3.0, 8, 453, 5) + 0.3 * (0.45 - u) + 0.12 * (0.4 - v);
    let rose = vec2(0.92, 0.68);
    let (d, a) = ((x - rose.x).hypot(y - rose.y), (y - rose.y).atan2(x - rose.x));
    let turn = (a / std::f32::consts::TAU + 1.0).fract();
    if f > 0.52 {
        // The land: tinted, with little hills drawn on it.
        c = tx::mix(c, [0.70, 0.62, 0.34], 0.55);
        let (hx, hy) =
            ((u * 14.0).fract() - 0.5, (v * 14.0 + (u * 14.0).floor() * 0.4).fract() - 0.5);
        if f > 0.6 && hy > 0.0 && hy < 0.3 - hx.abs() * 1.2 && hy > 0.22 - hx.abs() * 1.2 {
            c = ink;
        }
    } else {
        // The sea: rhumb lines, lines of latitude, hatching off the coast.
        if d > 0.12 && ((turn * 16.0 + 0.5).fract() - 0.5).abs() < 0.0035 / d.max(0.05) * 0.3 {
            c = tx::mix(c, ink, 0.4);
        }
        if (u * 6.0).fract() < 0.012 || (v * 5.0).fract() < 0.012 {
            c = tx::mix(c, ink, 0.3);
        }
        if f > 0.44 && (f * 90.0).fract() < 0.25 {
            c = tx::mix(c, [0.3, 0.38, 0.42], 0.5 * tx::smooth(0.44, 0.5, f));
        }
        // Soundings: scattered ticks.
        let (gx, gy) = ((u * 22.0).floor(), (v * 22.0).floor());
        if hash(gx as i32, gy as i32, 455) > 0.82
            && ((u * 22.0).fract() - 0.5).abs() < 0.2
            && ((v * 22.0).fract() - 0.5).abs() < 0.07
        {
            c = tx::mix(c, ink, 0.7);
        }
    }
    if (f - 0.52).abs() < 0.007 {
        c = ink;
    }
    // The course: a dashed red line to a cross.
    let course = 0.24 + 0.5 * u + 0.07 * (u * 9.0).sin();
    if (0.16..0.66).contains(&u) && (v - course).abs() < 0.006 && (u * 28.0).fract() < 0.6 {
        c = [0.62, 0.1, 0.07];
    }
    let (cx, cy) = ((u - 0.68) * 1.3, v - (0.24 + 0.34 + 0.07 * (0.68f32 * 9.0).sin()));
    if cx.abs().max(cy.abs()) < 0.03 && ((cx - cy).abs() < 0.006 || (cx + cy).abs() < 0.006) {
        c = [0.62, 0.1, 0.07];
    }
    // The compass rose: a star of eight points in a ring.
    if d < 0.115 {
        let point = ((turn * 8.0).fract() - 0.5).abs() * 2.0;
        let long = if (turn * 8.0) as i32 % 2 == 0 { 0.1 } else { 0.06 };
        if d < 0.018 + long * point.powf(1.6) {
            c = if ((turn * 16.0) as i32) % 2 == 0 { ink } else { [0.66, 0.16, 0.1] };
        } else if (d - 0.105).abs() < 0.004 {
            c = ink;
        } else {
            c = tx::mix(c, [0.9, 0.82, 0.62], 0.5);
        }
    }
    // A scale of miles and the border.
    if (0.925..0.94).contains(&v) && (0.08..0.38).contains(&u) {
        c = if ((u - 0.08) / 0.05) as i32 % 2 == 0 { ink } else { [0.9, 0.84, 0.68] };
    }
    let edge = u.min(1.0 - u).min(v.min(1.0 - v));
    if (0.022..0.03).contains(&edge) || (0.036..0.039).contains(&edge) {
        c = ink;
    }
    c
}

/// A map of the world in two round halves, of lands nobody has seen,
/// drawn for a frame 1.4 times as wide as tall.
fn hemispheres(u: f32, v: f32) -> [f32; 3] {
    let ink = [0.22, 0.13, 0.07];
    let stain = fbm(u * 4.0, v * 4.0, 8, 461, 4);
    let mut c = tx::mix([0.84, 0.74, 0.54], [0.64, 0.52, 0.34], stain);
    let (x, y) = (u * 1.4, v);
    for (k, cx) in [0.37f32, 1.03].into_iter().enumerate() {
        let (dx, dy) = (x - cx, y - 0.5);
        let d = dx.hypot(dy);
        const R: f32 = 0.31;
        if d < R {
            let lat = (dy / R).asin();
            let lon = (dx / (R * lat.cos()).max(1e-3)).clamp(-1.0, 1.0).asin();
            let land = fbm(lon * 1.6 + 4.0 + k as f32 * 7.0, lat * 1.8 + 4.0, 64, 463, 5);
            c = if land > 0.52 {
                tx::mix(
                    [0.62, 0.58, 0.32],
                    [0.70, 0.50, 0.30],
                    fbm(lon * 6.0 + 9.0, lat * 6.0 + 9.0, 64, 465, 2),
                )
            } else {
                tx::mix([0.52, 0.62, 0.60], [0.66, 0.70, 0.62], stain)
            };
            if (land - 0.52).abs() < 0.012 {
                c = ink;
            }
            let line =
                |t: f32| ((t / std::f32::consts::PI * 6.0 + 0.5).fract() - 0.5).abs() < 0.035;
            if line(lat) || line(lon) {
                c = tx::mix(c, ink, 0.35);
            }
        }
        if (d - R).abs() < 0.008 || (d - R - 0.022).abs() < 0.003 {
            c = ink;
        }
    }
    // Wind roses in the corners and a border.
    for (cx, cy) in [(0.1f32, 0.1f32), (1.3, 0.1), (0.1, 0.9), (1.3, 0.9), (0.7, 0.12), (0.7, 0.88)]
    {
        let (d, a) = ((x - cx).hypot(y - cy), (y - cy).atan2(x - cx));
        let point = (((a / std::f32::consts::TAU + 1.0) * 8.0).fract() - 0.5).abs() * 2.0;
        if d < 0.012 + 0.05 * point.powf(2.0) {
            c = [0.6, 0.16, 0.1];
        }
    }
    let edge = (x.min(1.4 - x)).min(y.min(1.0 - y));
    if (0.02..0.03).contains(&edge) {
        c = ink;
    }
    c
}

/// The cabin's carpet (2:1): a navy field of small stars, a compass star
/// in the middle, a red border with a wave running round it.
fn carpet(u: f32, v: f32) -> [f32; 3] {
    let navy = [0.065, 0.10, 0.24];
    let red = [0.46, 0.08, 0.07];
    let cream = [0.80, 0.72, 0.54];
    let gold = [0.72, 0.52, 0.2];
    let (x, y) = (u * 2.0, v);
    let (ex, ey) = (x.min(2.0 - x), y.min(1.0 - y));
    let edge = ex.min(ey);
    if edge < 0.014 {
        return cream;
    }
    if edge < 0.13 {
        if (edge - 0.03).abs() < 0.006 || (edge - 0.118).abs() < 0.006 {
            return gold;
        }
        if edge < 0.03 || edge > 0.118 {
            return navy;
        }
        // The wave: a cream line rolling along the red border.
        let along = if ex < ey { y } else { x };
        let wave = 0.074 + 0.022 * (along * 34.0).sin();
        return if (edge - wave).abs() < 0.008 {
            cream
        } else if edge < wave {
            red
        } else {
            [0.36, 0.05, 0.06]
        };
    }
    // The compass star in the middle.
    let (mx, my) = (x - 1.0, y - 0.5);
    let (r, a) = (mx.hypot(my), my.atan2(mx));
    let turn = (a / std::f32::consts::TAU + 1.0).fract();
    if r < 0.34 {
        let point = ((turn * 8.0).fract() - 0.5).abs() * 2.0;
        let long = if (turn * 8.0) as i32 % 2 == 0 { 0.3 } else { 0.18 };
        if r < 0.03 + long * point.powf(1.8) {
            return if ((turn * 16.0) as i32) % 2 == 0 { cream } else { gold };
        }
        if (r - 0.325).abs() < 0.012 {
            return gold;
        }
        return red;
    }
    // The field: a lattice of small stars.
    let (fa, fb) = (((x + y) * 5.0).fract() - 0.5, ((x - y) * 5.0 + 10.0).fract() - 0.5);
    if fa.abs() + fb.abs() < 0.11 {
        return cream;
    }
    if fa.abs().max(fb.abs()) > 0.47 {
        return [0.09, 0.15, 0.32];
    }
    navy
}

/// The carpet (top half), the chart and the map of the world (bottom).
fn paper_atlas() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        if v < 0.5 {
            let c = carpet(u, v * 2.0);
            let rib = ((v * 512.0) as i32 % 2) as f32 * 0.06;
            let wool = fbm(u * 64.0, v * 64.0, 64, 471, 2) - 0.5;
            return tx::to8(c.map(|c| c * (0.94 + wool * 0.3 - rib)));
        }
        let (s, t) = ((u * 2.0).fract(), v * 2.0 - 1.0);
        let c = if u < 0.5 { chart(s, t) } else { hemispheres(s, t) };
        // Old paper: foxed, and creased where it was folded.
        let fox = fbm(u * 40.0, v * 40.0, 64, 473, 3);
        let crease =
            if ((s - 0.5).abs() < 0.004 || (t - 0.5).abs() < 0.004) && u < 0.5 { 0.9 } else { 1.0 };
        tx::to8(c.map(|c| c * (0.9 + fox * 0.16) * crease))
    })
}

// --- Things of the cabin ---------------------------------------------------------

/// A lantern hung at `hook` swinging as the ship rolls.
fn roll(hook: Vec3, k: usize) -> Turn {
    Turn::swing(hook, Vec3::X, 1.05 + (k % 3) as f32 * 0.04, 0.07)
}

/// A brass lantern hanging from `top`: a vented cap, horn panes between
/// four rods, a base. Returns where its flame burns.
fn lantern(brass: &mut MeshBuilder, glow: &mut MeshBuilder, top: Vec3, segs: u32) -> Vec3 {
    blob(brass, top - Vec3::Y * 0.02, Vec3::splat(0.016), 6, BRASS_C);
    brass.lathe(
        top - Vec3::Y * 0.15,
        &[
            (0.0, 0.078),
            (0.012, 0.082),
            (0.024, 0.07),
            (0.06, 0.04),
            (0.075, 0.04),
            (0.085, 0.05),
            (0.095, 0.03),
            (0.11, 0.0),
        ],
        segs,
        BRASS_C,
    );
    let first = glow.len();
    glow.lathe(top - Vec3::Y * 0.34, &[(0.0, 0.06), (0.19, 0.06)], segs, WHITE);
    // The panes are brightest where the flame is.
    for v in &mut glow.vertices[first..] {
        let t = ((v.position.y - (top.y - 0.34)) / 0.19 - 0.4).abs();
        let c = vec3(1.0, 0.86, 0.52).lerp(vec3(1.0, 0.6, 0.24), (t * 2.2).min(1.0));
        v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
    }
    for k in 0..4 {
        let a = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
        let p = top + vec3(a.cos() * 0.066, -0.34, a.sin() * 0.066);
        tube(brass, p, p + Vec3::Y * 0.2, 0.006, 4, BRASS_C);
    }
    brass.lathe(top - Vec3::Y * 0.25, &[(0.0, 0.0645), (0.01, 0.0645)], segs, BRASS_C);
    brass.lathe(
        top - Vec3::Y * 0.385,
        &[(0.0, 0.045), (0.012, 0.075), (0.04, 0.078), (0.05, 0.066)],
        segs,
        BRASS_C,
    );
    top - Vec3::Y * 0.25
}

/// A barrel standing at `at`, bound with iron hoops.
fn barrel(wood: &mut MeshBuilder, iron: &mut MeshBuilder, at: Vec3, segs: u32) {
    wood.lathe(
        at,
        &[(0.0, 0.2), (0.18, 0.255), (0.36, 0.27), (0.54, 0.255), (0.72, 0.2), (0.7, 0.18)],
        segs,
        rgb(190, 165, 140),
    );
    wood.disc(at + Vec3::Y * 0.7, 0.185, segs, rgb(150, 130, 112));
    for y in [0.07f32, 0.24, 0.48, 0.65] {
        let r = 0.2 + 0.07 * (1.0 - ((y - 0.36) / 0.36).powi(2)) + 0.004;
        iron.lathe(at + Vec3::Y * (y - 0.02), &[(0.0, r), (0.04, r)], segs, IRON);
    }
}

/// A sea chest at the origin, its front facing +Z: `open` throws the lid
/// back and shows the gold inside.
fn chest(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    gold: &mut MeshBuilder,
    open: bool,
    segs: u32,
) {
    let oak = rgb(170, 140, 110);
    let (w, h, d) = (0.9f32, 0.42f32, 0.5f32);
    // The box: four sides and a bottom, so it can stand open.
    for (c, s) in [
        (vec3(0.0, h / 2.0, d / 2.0 - 0.015), vec3(w, h, 0.03)),
        (vec3(0.0, h / 2.0, -d / 2.0 + 0.015), vec3(w, h, 0.03)),
        (vec3(w / 2.0 - 0.015, h / 2.0, 0.0), vec3(0.03, h, d)),
        (vec3(-w / 2.0 + 0.015, h / 2.0, 0.0), vec3(0.03, h, d)),
        (vec3(0.0, 0.04, 0.0), vec3(w, 0.03, d)),
    ] {
        wood.cuboid(c, s, 0.0, oak, 1.0);
    }
    // The lid: a low arch, bound with brass like the box.
    let arch: Vec<Vec2> = (0..=6)
        .map(|k| {
            let a = k as f32 / 6.0 * std::f32::consts::PI;
            vec2(a.cos() * d / 2.0, a.sin() * 0.14)
        })
        .collect();
    let mut lid = MeshBuilder::default();
    let mut bands = MeshBuilder::default();
    slab(&mut lid, &arch, -w / 2.0, w / 2.0, oak);
    let wider: Vec<Vec2> = arch.iter().map(|p| *p * 1.05 - vec2(0.0, 0.004)).collect();
    for x in [-0.38f32, 0.0, 0.38] {
        slab(&mut bands, &wider, x - 0.025, x + 0.025, BRASS_C);
        for z in [d / 2.0 + 0.003, -d / 2.0 - 0.003] {
            brass.cuboid(vec3(x, h / 2.0, z), vec3(0.05, h, 0.008), 0.0, BRASS_C, 1.0);
        }
    }
    // (The slab's outline lies in its own X and Y: turned, its length
    // runs along the chest.)
    let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let (at, rot) = if open {
        // Thrown back on its hinges along the back edge.
        let back = Quat::from_rotation_x(-1.9);
        (vec3(0.0, h, -d / 2.0) + back * vec3(0.0, 0.0, d / 2.0), back * turn)
    } else {
        (vec3(0.0, h, 0.0), turn)
    };
    place(wood, &lid, at, rot);
    place(brass, &bands, at, rot);
    brass.cuboid(vec3(0.0, h - 0.07, d / 2.0 + 0.008), vec3(0.09, 0.12, 0.015), 0.0, BRASS_C, 1.0);
    if open {
        // Gold to the brim: a heap, loose coins on it, a few stones.
        let coin = rgb(236, 180, 60);
        blob(
            gold,
            vec3(0.0, h - 0.1, 0.0),
            vec3(w / 2.0 - 0.04, 0.12, d / 2.0 - 0.04),
            segs.max(10),
            coin,
        );
        for k in 0..18 {
            let (a, r) = (k as f32 * 2.4, 0.06 + (k % 5) as f32 * 0.05);
            let p = vec3(a.cos() * r * 1.6, h - 0.03 + 0.07 * (1.0 - r / 0.3), a.sin() * r * 0.8);
            let tilt =
                vec3((k as f32 * 1.7).sin() * 0.5, 1.0, (k as f32 * 2.9).cos() * 0.5).normalize();
            disc_facing(gold, p, tilt, 0.028, 8, rgb(255, 214, 96));
        }
        for (k, (x, z)) in [(-0.2f32, 0.06f32), (0.16, -0.08), (0.05, 0.12)].into_iter().enumerate()
        {
            let c = [rgb(190, 30, 40), rgb(40, 150, 90), rgb(60, 90, 200)][k];
            blob(gold, vec3(x, h + 0.005, z), Vec3::splat(0.022), 6, c);
        }
    }
}

/// A curtain hanging from `top` (its upper corner at the side it is
/// drawn to), `wide` along `dir`, gathered by a tie two thirds down.
#[allow(clippy::too_many_arguments)]
fn drape(
    mb: &mut MeshBuilder,
    top: Vec3,
    dir: Vec3,
    out: Vec3,
    wide: f32,
    long: f32,
    color: Color,
) {
    let (cols, rows) = (8u16, 8u16);
    let first = mb.len() as u16;
    for j in 0..=rows {
        for i in 0..=cols {
            let (s, t) = (i as f32 / cols as f32, j as f32 / rows as f32);
            // Pinched in at the tie, spreading again below it.
            let pinch = 1.0 - 0.6 * tx::smooth(0.0, 0.66, t) + 0.25 * tx::smooth(0.66, 1.0, t);
            let fold = (s * 16.0).sin();
            let p = top + dir * s * wide * pinch - Vec3::Y * long * t + out * (0.03 + 0.025 * fold);
            let n = (out - dir * (s * 16.0).cos() * 0.6).normalize_or_zero();
            let shade = 0.8 + 0.2 * fold;
            let c = Color::new(color.r * shade, color.g * shade, color.b * shade, 1.0);
            mb.push(p, Vec2::ZERO, n, c);
        }
    }
    for j in 0..rows {
        for i in 0..cols {
            let p = first + j * (cols + 1) + i;
            let q = p + cols + 1;
            mb.indices.extend_from_slice(&[p, q, q + 1, p, q + 1, p + 1]);
        }
    }
}

// The stern: how far the windows reach to each side, how far their
// gallery bows out astern, how far it rakes, and its heights.
const STERN_HALF: f32 = 3.3;
const BOW: f32 = 0.5;
const RAKE: f32 = 0.16;
const SEAT: f32 = 0.5;
const SILL: f32 = 0.84;
const HEAD: f32 = 2.45;

/// A point of the stern gallery `z` across and `y` up.
fn stern(z: f32, y: f32) -> Vec3 {
    let bow = BOW * (1.0 - (z / STERN_HALF).powi(2));
    vec3(HX + bow + RAKE * (y - SEAT) / (HEAD - SEAT), y, z)
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let big = quality == Quality::Ultra;
    let segs: u32 = if detailed { 12 } else { 8 };
    let ((panel_px, deck_px), (sea_px, paper_px)) = both(
        || both(panelling, move || deck(if big { 512 } else { 256 })),
        || both(moonlit_sea, paper_atlas),
    );
    let panel_tex = Some(kit.texture(panel_px, true));
    let deck_tex = Some(kit.texture(deck_px, true));
    let sea_tex = Some(kit.texture(sea_px, false));
    let paper_tex = Some(kit.texture(paper_px, false));
    let boards_tex = Some(kit.texture(boards(), true));
    let oak_tex =
        Some(kit.texture(textures::fine_wood([0.48, 0.28, 0.14], [0.19, 0.09, 0.04], 481), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    let beams: Vec<f32> = (-3..=3).map(|k| k as f32 * 1.375).collect();
    let chart_table = vec3(1.375, 0.0, HZ - 0.78);
    // Lanterns: on the ribs of the long walls, under the beams in the
    // corners, and a cluster over the chart table.
    let mut hanging: Vec<Vec3> = Vec::new();
    for x in [-2.75f32, 2.75] {
        for sz in [-1.0f32, 1.0] {
            hanging.push(vec3(x, 2.22, sz * (HZ - 0.34)));
        }
    }
    for (x, z) in [(-4.125f32, -1.4f32), (4.125, -1.4), (4.125, 1.4), (-4.125, 1.0)] {
        hanging.push(vec3(x, 2.74, z));
    }
    let cluster = [
        vec3(chart_table.x - 0.5, 2.5, chart_table.z + 0.05),
        vec3(chart_table.x, 2.68, chart_table.z - 0.1),
        vec3(chart_table.x + 0.5, 2.56, chart_table.z + 0.1),
    ];

    // The lamps over the table, the lanterns, and the moon through the
    // stern windows.
    let mut lights = table_lights(vec3(1.0, 0.82, 0.56), table);
    for p in &hanging {
        lights.push(light(*p - Vec3::Y * 0.25, vec3(1.0, 0.66, 0.32), 0.5, false));
    }
    lights.push(light(cluster[1] - Vec3::Y * 0.4, vec3(1.0, 0.68, 0.34), 0.8, false));
    lights.push(light(vec3(-1.9, 1.15, HZ - 0.5), vec3(1.0, 0.7, 0.36), 0.25, false));
    for z in [-2.2f32, 0.0, 2.2] {
        lights.push(light(vec3(HX - 0.3, 1.9, z), vec3(0.42, 0.56, 1.0), 0.8, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.17, 0.18), table, 3.0);
    let cell = cell(quality);
    lit.occlude_box(vec3(HX - 0.2, 0.25, 0.0), vec3(0.5, 0.5, 2.0 * STERN_HALF));
    lit.occlude_box(chart_table + Vec3::Y * 0.45, vec3(2.3, 0.9, 1.05));
    lit.occlude_box(vec3(-4.25, 0.35, HZ - 0.45), vec3(2.3, 0.7, 0.9));
    lit.occlude_box(vec3(-1.4, 0.4, HZ - 0.32), vec3(1.3, 0.8, 0.6));

    // The deck underfoot and the deck overhead.
    let mut floor = MeshBuilder::default();
    let mut planks = MeshBuilder::default();
    floor_and_ceiling(&mut floor, &mut planks, cell, 1.0 / 1.2, 1.0, rgb(236, 226, 214));
    lit.floor(kit, floor, deck_tex, 0.1, (0.4, 40.0, 0.2));

    // The sides: panelling to the height of a rail, planking above it.
    let mut panel = MeshBuilder::default();
    let mut timber = MeshBuilder::default();
    let stern_hole = [(HZ - STERN_HALF, HZ + STERN_HALF, 0.0, HEAD)];
    let dark_oak = rgb(200, 180, 160);
    for (i, w) in walls.iter().enumerate() {
        let holes: &[(f32, f32, f32, f32)] = if i == 3 { &stern_hole } else { &[] };
        wall_with_holes(&mut panel, w, holes, 0.0, 1.0, cell, WHITE, 1.0);
        wall_with_holes(&mut planks, w, holes, 1.0, HEIGHT, cell, rgb(214, 196, 180), 1.0);
        let spans: &[(f32, f32)] = if i == 3 {
            &[(0.0, HZ - STERN_HALF), (HZ + STERN_HALF, 2.0 * HZ)]
        } else {
            &[(0.0, w.length)]
        };
        for &(a, b) in spans {
            let mid = (a + b) / 2.0;
            wall_box(&mut timber, w, mid, 1.03, 0.03, vec3(b - a, 0.08, 0.06), dark_oak);
            wall_box(&mut timber, w, mid, 0.975, 0.015, vec3(b - a, 0.03, 0.03), dark_oak);
            wall_box(&mut timber, w, mid, 0.07, 0.02, vec3(b - a, 0.14, 0.04), dark_oak);
        }
        // A post in every corner.
        let corner = wp(w, 0.0, HEIGHT / 2.0, 0.0) + (w.inward + w.along) * 0.08;
        timber.cuboid(corner, vec3(0.2, HEIGHT, 0.2), 0.0, dark_oak, 1.0);
    }

    // Deck beams overhead on hanging knees, two carlings fore and aft,
    // and ribs up the sides under every other beam.
    for (k, x) in beams.iter().enumerate() {
        timber.cuboid(vec3(*x, HEIGHT - 0.11, 0.0), vec3(0.17, 0.22, 2.0 * HZ), 0.0, dark_oak, 1.0);
        for sz in [-1.0f32, 1.0] {
            let steps = if detailed { 5 } else { 3 };
            let at = |j: usize| {
                let t = j as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
                vec3(*x, 2.42 + 0.56 * t.sin(), sz * (HZ - 0.06 - 0.55 * (1.0 - t.cos())))
            };
            for j in 0..steps {
                bar(&mut timber, at(j), at(j + 1), Vec3::X, 0.13, 0.12, dark_oak, 1.0);
            }
            if k % 2 == 1 {
                timber.cuboid(
                    vec3(*x, 1.3, sz * (HZ - 0.05)),
                    vec3(0.15, 2.6, 0.1),
                    0.0,
                    dark_oak,
                    1.0,
                );
            }
        }
    }
    for z in [-1.45f32, 1.45] {
        timber.cuboid(vec3(0.0, HEIGHT - 0.06, z), vec3(2.0 * HX, 0.12, 0.12), 0.0, dark_oak, 1.0);
    }

    // The stern: a gallery of leaded windows bowed out over the sea, a
    // locker seat along it, a carved beam over its head.
    let mut dark = MeshBuilder::default();
    let mut soft = MeshBuilder::default();
    let mut sheen = MeshBuilder::default();
    let mut sea = MeshBuilder::default();
    {
        let facets = if medium { 7 } else { 5 };
        let (cols, rows) = if detailed {
            (4, 6)
        } else if medium {
            (3, 5)
        } else {
            (2, 4)
        };
        let zs: Vec<f32> = (0..=facets)
            .map(|k| -STERN_HALF + 2.0 * STERN_HALF * k as f32 / facets as f32)
            .collect();
        let lead = rgb(52, 40, 30);
        let front = HX - 0.45;
        for k in 0..facets {
            let (z0, z1) = (zs[k], zs[k + 1]);
            let p = |z: f32, y: f32| stern(z, y);
            face(
                &mut timber,
                [p(z0, SEAT), p(z1, SEAT), p(z1, SILL), p(z0, SILL)],
                -Vec3::X,
                dark_oak,
                1.0,
            );
            face(
                &mut timber,
                [vec3(front, SEAT, z0), vec3(front, SEAT, z1), p(z1, SEAT), p(z0, SEAT)],
                Vec3::Y,
                dark_oak,
                1.0,
            );
            face(
                &mut timber,
                [vec3(HX - 0.02, HEAD, z0), vec3(HX - 0.02, HEAD, z1), p(z1, HEAD), p(z0, HEAD)],
                -Vec3::Y,
                dark_oak,
                1.0,
            );
            // The rails, the mullions and the leads of the small panes.
            bar(&mut timber, p(z0, SILL), p(z1, SILL), Vec3::Y, 0.08, 0.14, dark_oak, 1.0);
            bar(
                &mut timber,
                p(z0, HEAD - 0.04),
                p(z1, HEAD - 0.04),
                Vec3::Y,
                0.08,
                0.14,
                dark_oak,
                1.0,
            );
            bar(&mut timber, p(z0, SILL), p(z0, HEAD), Vec3::Z, 0.1, 0.13, dark_oak, 1.0);
            if k + 1 == facets {
                bar(&mut timber, p(z1, SILL), p(z1, HEAD), Vec3::Z, 0.1, 0.13, dark_oak, 1.0);
            }
            for c in 1..cols {
                let z = z0 + (z1 - z0) * c as f32 / cols as f32;
                let at = |y: f32| {
                    p(z0, y).lerp(p(z1, y), c as f32 / cols as f32) * vec3(1.0, 1.0, 0.0)
                        + Vec3::Z * z
                };
                bar(&mut dark, at(SILL), at(HEAD), Vec3::Z, 0.018, 0.03, lead, 1.0);
            }
            for r in 1..rows {
                let y = SILL + (HEAD - SILL) * r as f32 / rows as f32;
                bar(&mut dark, p(z0, y), p(z1, y), Vec3::Y, 0.018, 0.03, lead, 1.0);
            }
            // The glass: a faint sheen over the view.
            sheen.quad(
                [p(z0, SILL), p(z1, SILL), p(z1, HEAD), p(z0, HEAD)],
                [Vec2::ZERO; 4],
                Color::new(0.55, 0.7, 0.9, 0.06),
            );
        }
        // The seat's front, in panels, and its ends.
        let n = (2.0 * STERN_HALF / 0.55).round() as usize;
        for k in 0..n {
            let (z0, z1) = (
                -STERN_HALF + 2.0 * STERN_HALF * k as f32 / n as f32,
                -STERN_HALF + 2.0 * STERN_HALF * (k + 1) as f32 / n as f32,
            );
            panel.quad(
                [
                    vec3(front, 0.0, z1),
                    vec3(front, 0.0, z0),
                    vec3(front, SEAT, z0),
                    vec3(front, SEAT, z1),
                ],
                [vec2(0.5, 1.0), vec2(0.0, 1.0), vec2(0.0, 0.0), vec2(0.5, 0.0)],
                WHITE,
            );
        }
        for sz in [-1.0f32, 1.0] {
            let z = sz * STERN_HALF;
            face(
                &mut timber,
                [vec3(front, 0.0, z), vec3(HX, 0.0, z), vec3(HX, SEAT, z), vec3(front, SEAT, z)],
                Vec3::Z * sz,
                dark_oak,
                1.0,
            );
        }
        timber.cuboid(
            vec3(front + 0.01, SEAT, 0.0),
            vec3(0.06, 0.05, 2.0 * STERN_HALF + 0.04),
            0.0,
            dark_oak,
            1.0,
        );
        // The beam over the windows, with a gilt bead along it.
        timber.cuboid(
            vec3(HX - 0.06, HEAD + 0.1, 0.0),
            vec3(0.16, 0.24, 2.0 * STERN_HALF + 0.2),
            0.0,
            dark_oak,
            1.0,
        );
        // Long cushions on the seat and a few loose ones.
        for k in -1..=1 {
            cushion(
                &mut soft,
                vec3(HX - 0.08, SEAT + 0.05, k as f32 * 2.1),
                vec3(0.66, 0.1, 2.02),
                0.0,
                rgb(30, 70, 110),
            );
        }
        if medium {
            for (z, yaw, c) in [
                (-2.6f32, 0.3f32, rgb(150, 30, 34)),
                (2.4, -0.4, rgb(190, 150, 60)),
                (0.4, 0.2, rgb(150, 30, 34)),
            ] {
                cushion(&mut soft, vec3(HX + 0.05, SEAT + 0.2, z), vec3(0.14, 0.34, 0.4), yaw, c);
            }
        }
        // The sea and the sky, far astern.
        // (Its ends are drawn out towards the ship's sides, so no gap
        // shows from any corner of the cabin.)
        let (far, half) = (HX + 4.0, 8.0);
        let (top, bottom) = (1.55 + 0.52 * 5.6, 1.55 - 0.48 * 5.6);
        sea.quad(
            [
                vec3(far, bottom, half),
                vec3(far, bottom, -half),
                vec3(far, top, -half),
                vec3(far, top, half),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            WHITE,
        );
        for (sz, u) in [(1.0f32, 0.002f32), (-1.0, 0.998)] {
            let z = sz * half;
            face(
                &mut sea,
                [vec3(HX, bottom, z), vec3(far, bottom, z), vec3(far, top, z), vec3(HX, top, z)],
                -Vec3::Z * sz,
                WHITE,
                1.0,
            );
            let n = sea.vertices.len();
            for v in &mut sea.vertices[n - 4..] {
                v.uv = vec2(u, (top - v.position.y) / (top - bottom));
            }
        }
    }

    let mut brass = MeshBuilder::default();
    let mut glassy = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut paper = MeshBuilder::default();
    let mut gold = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // The lanterns: on brackets from the ribs, on chains from the beams.
    for (k, top) in hanging.iter().enumerate() {
        if k < 4 {
            let wall_z = top.z.signum() * (HZ - 0.1);
            let hook = *top + Vec3::Y * 0.04;
            tube(&mut brass, vec3(top.x, top.y + 0.04, wall_z), hook, 0.008, 5, BRASS_C);
            tube(
                &mut brass,
                vec3(top.x, top.y - 0.2, wall_z),
                hook - Vec3::Z * top.z.signum() * 0.03,
                0.006,
                5,
                BRASS_C,
            );
        } else {
            chain(&mut brass, vec3(top.x, HEIGHT - 0.2, top.z), *top, false, BRASS_C);
        }
        let from = (brass.indices.len(), glow.indices.len());
        let at = lantern(&mut brass, &mut glow, *top, segs);
        brass.turns(from.0, roll(*top, k));
        glow.turns(from.1, roll(*top, k));
        halos.push((at, 0.3, Color::new(1.0, 0.7, 0.34, 0.5)));
    }
    for top in cluster {
        let hook = vec3(top.x, HEIGHT - 0.2, top.z);
        let from = (brass.indices.len(), glow.indices.len());
        chain(&mut brass, hook, top, false, BRASS_C);
        let at = lantern(&mut brass, &mut glow, top, segs);
        brass.turns(from.0, roll(hook, 7));
        glow.turns(from.1, roll(hook, 7));
        halos.push((at, 0.3, Color::new(1.0, 0.7, 0.34, 0.45)));
    }

    // The chart table by the front wall: the chart spread on it under
    // dividers, a telescope, rulers, books and a candle.
    {
        let c = chart_table;
        let wood = rgb(205, 180, 160);
        timber.cuboid(c + Vec3::Y * 0.87, vec3(2.3, 0.06, 1.05), 0.0, wood, 1.0);
        timber.cuboid(c + Vec3::Y * 0.77, vec3(2.14, 0.14, 0.9), 0.0, wood, 1.0);
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            timber.lathe(
                c + vec3(sx * 1.0, 0.0, sz * 0.4),
                &[
                    (0.0, 0.04),
                    (0.06, 0.055),
                    (0.1, 0.035),
                    (0.3, 0.05),
                    (0.5, 0.035),
                    (0.56, 0.055),
                    (0.7, 0.055),
                ],
                segs,
                wood,
            );
        }
        for sx in [-1.0f32, 1.0] {
            timber.cuboid(c + vec3(sx * 1.0, 0.14, 0.0), vec3(0.05, 0.05, 0.8), 0.0, wood, 1.0);
            if detailed {
                blob(&mut brass, c + vec3(sx * 0.5, 0.77, -0.455), Vec3::splat(0.02), 8, BRASS_C);
            }
        }
        timber.cuboid(c + Vec3::Y * 0.14, vec3(2.0, 0.05, 0.05), 0.0, wood, 1.0);
        let top = c + Vec3::Y * 0.9;
        // The chart, a little askew, its corners held down.
        let rot = Quat::from_rotation_y(0.12);
        let (hx, hz) = (0.68, 0.46);
        let at = top + vec3(-0.25, 0.004, 0.0);
        let corners =
            [vec3(-hx, 0.0, hz), vec3(hx, 0.0, hz), vec3(hx, 0.0, -hz), vec3(-hx, 0.0, -hz)]
                .map(|p| at + rot * p);
        paper.quad(
            corners,
            [vec2(0.004, 0.996), vec2(0.496, 0.996), vec2(0.496, 0.504), vec2(0.004, 0.504)],
            WHITE,
        );
        if medium {
            // Dividers standing open on the chart, a pair of rulers.
            let pivot = at + vec3(0.05, 0.17, 0.1);
            for dx in [-0.05f32, 0.05] {
                tube(
                    &mut brass,
                    pivot,
                    at + vec3(0.05 + dx, 0.002, 0.1 + dx * 0.3),
                    0.005,
                    5,
                    BRASS_C,
                );
            }
            blob(&mut brass, pivot, Vec3::splat(0.012), 6, BRASS_C);
            for dz in [0.0f32, 0.05] {
                bar(
                    &mut dark,
                    at + rot * vec3(-0.45, 0.008, -0.2 + dz),
                    at + rot * vec3(0.0, 0.008, -0.3 + dz),
                    Vec3::Y,
                    0.008,
                    0.035,
                    rgb(40, 26, 18),
                    1.0,
                );
            }
            // The telescope, drawn out, lying by the chart.
            let (a, d) = (top + vec3(0.55, 0.035, 0.3), vec3(0.94, 0.0, -0.34).normalize());
            rod(&mut brass, a, a + d * 0.3, 0.033, segs, BRASS_C, rgb(30, 30, 40));
            rod(&mut brass, a + d * 0.3, a + d * 0.52, 0.027, segs, BRASS_C, BRASS_C);
            rod(&mut brass, a + d * 0.52, a + d * 0.7, 0.021, segs, BRASS_C, rgb(20, 20, 24));
            tube(&mut paint, a + d * 0.02, a + d * 0.24, 0.035, segs, rgb(70, 36, 24));
            // A candle in a brass stick with a pan, and books.
            let stick = top + vec3(0.85, 0.0, -0.3);
            brass.lathe(
                stick,
                &[
                    (0.0, 0.075),
                    (0.012, 0.08),
                    (0.018, 0.02),
                    (0.07, 0.016),
                    (0.08, 0.03),
                    (0.09, 0.03),
                ],
                segs,
                BRASS_C,
            );
            let f = candle(&mut paint, &mut glow, stick + Vec3::Y * 0.085, 0.12, 6);
            halos.push((f, 0.14, Color::new(1.0, 0.76, 0.42, 0.5)));
            for (k, (s, col)) in [
                (vec3(0.3, 0.05, 0.22), rgb(110, 30, 26)),
                (vec3(0.27, 0.04, 0.2), rgb(30, 60, 44)),
                (vec3(0.24, 0.035, 0.17), rgb(40, 40, 90)),
            ]
            .into_iter()
            .enumerate()
            {
                let y = [0.025f32, 0.07, 0.108][k];
                paint.cuboid(top + vec3(-0.95, y, -0.32), s, 0.2 * k as f32 - 0.1, col, 1.0);
            }
            // A rolled chart and a small compass in its box.
            rod(
                &mut paint,
                top + vec3(-1.0, 0.035, 0.3),
                top + vec3(-0.45, 0.035, 0.42),
                0.035,
                8,
                rgb(216, 196, 150),
                rgb(150, 130, 96),
            );
            timber.cuboid(top + vec3(0.6, 0.025, -0.05), vec3(0.14, 0.05, 0.14), 0.3, wood, 1.0);
            brass.disc(top + vec3(0.6, 0.051, -0.05), 0.055, 12, BRASS_C);
            paint.disc(top + vec3(0.6, 0.052, -0.05), 0.045, 12, rgb(226, 214, 180));
        }
        // A ship's clock and a glass on the wall over it, and a shelf.
        let w = &walls[1];
        let a = HX - c.x;
        for (da, r) in [(-0.3f32, 0.15f32), (0.3, 0.12)] {
            let at = wp(w, a + da, 1.95, 0.0);
            let mut m = MeshBuilder::default();
            m.lathe(
                Vec3::ZERO,
                &[(0.0, r), (0.03, r), (0.05, r * 0.86), (0.05, r * 0.8)],
                segs + 4,
                BRASS_C,
            );
            place(&mut brass, &m, at, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            disc_facing(
                &mut paint,
                at + w.inward * 0.052,
                w.inward,
                r * 0.8,
                segs + 4,
                rgb(232, 224, 200),
            );
            let hands =
                if da < 0.0 { [(0.7f32, 0.6f32), (-0.4, 0.8)] } else { [(0.3, 0.75), (0.3, 0.75)] };
            for (ang, len) in hands {
                let d = (w.along * ang.sin() + Vec3::Y * ang.cos()) * r * len;
                tube(
                    &mut dark,
                    at + w.inward * 0.056,
                    at + w.inward * 0.056 + d,
                    0.005,
                    4,
                    rgb(20, 16, 14),
                );
            }
        }
        if medium {
            wall_box(&mut timber, w, a, 1.52, 0.11, vec3(1.8, 0.03, 0.22), wood);
            wall_box(&mut timber, w, a, 1.57, 0.21, vec3(1.8, 0.05, 0.015), wood);
            let colors = [
                rgb(110, 30, 26),
                rgb(30, 60, 44),
                rgb(40, 40, 90),
                rgb(120, 90, 40),
                rgb(70, 40, 30),
            ];
            for k in 0..9 {
                let h = 0.22 + (k * 7 % 4) as f32 * 0.02;
                let at = wp(w, a - 0.82 + k as f32 * 0.062, 1.535 + h / 2.0, 0.1);
                paint.cuboid(at, vec3(0.05, h, 0.16), 0.0, colors[k % 5], 1.0);
            }
            bottles(&mut glassy, wp(w, a + 0.1, 1.535, 0.11), w.along, 6, 8);
        }
    }

    // The globe on its stand, by the chart table.
    {
        let at = vec3(3.3, 0.0, HZ - 0.62);
        let wood = rgb(190, 160, 135);
        let c = at + Vec3::Y * 0.98;
        let first = paint.len();
        blob(&mut paint, c, Vec3::splat(0.27), if detailed { 24 } else { 14 }, WHITE);
        for v in &mut paint.vertices[first..] {
            let n = v.normal.truncate();
            let land = fbm(n.x * 1.7 + 5.0 + n.z, n.y * 1.9 + 5.0 - n.z * 0.7, 64, 491, 4);
            let c = if land > 0.54 {
                [170, 140, 70]
            } else if land > 0.515 {
                [60, 48, 30]
            } else {
                [48, 84, 98]
            };
            v.color = [c[0], c[1], c[2], 255];
        }
        // A brass meridian, a wooden horizon ring on four turned legs.
        ring(&mut brass, c, Vec3::X, 0.285, 0.008, 24, 5, BRASS_C);
        let mut hr = MeshBuilder::default();
        hr.lathe(
            Vec3::ZERO,
            &[(0.0, 0.3), (0.0, 0.37), (0.03, 0.37), (0.03, 0.3)],
            if detailed { 24 } else { 14 },
            wood,
        );
        place(&mut timber, &hr, c - Vec3::Y * 0.015, Quat::IDENTITY);
        for k in 0..4 {
            let a = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
            let d = vec3(a.cos(), 0.0, a.sin());
            timber.lathe(
                at + d * 0.33,
                &[
                    (0.0, 0.03),
                    (0.05, 0.04),
                    (0.1, 0.022),
                    (0.5, 0.03),
                    (0.86, 0.022),
                    (0.96, 0.035),
                ],
                8,
                wood,
            );
            tube(&mut timber, at + d * 0.33 + Vec3::Y * 0.3, at + Vec3::Y * 0.3, 0.016, 5, wood);
        }
        timber.lathe(at + Vec3::Y * 0.28, &[(0.0, 0.05), (0.04, 0.05), (0.42, 0.02)], 8, wood);
    }

    // Sea chests: one open by the stern, full of gold; one shut under the
    // cutlasses on the back wall.
    {
        let (mut w, mut b, mut g) =
            (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
        chest(&mut w, &mut b, &mut g, true, segs);
        let (at, rot) =
            (vec3(4.35, 0.0, HZ - 0.55), Quat::from_rotation_y(std::f32::consts::PI + 0.45));
        place(&mut timber, &w, at, rot);
        place(&mut brass, &b, at, rot);
        place(&mut gold, &g, at, rot);
        halos.push((at + Vec3::Y * 0.5, 0.3, Color::new(1.0, 0.8, 0.3, 0.3)));
        let (mut w, mut b, mut g) =
            (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
        chest(&mut w, &mut b, &mut g, false, segs);
        let (at, rot) = (vec3(-4.2, 0.0, -HZ + 0.36), Quat::from_rotation_y(0.08));
        place(&mut timber, &w, at, rot);
        place(&mut brass, &b, at, rot);
    }

    // The gun: a short cannon on its truck carriage, run in and lashed
    // before its closed port in the back wall.
    {
        let gx = 1.375;
        let w = &walls[0];
        let trunnion = vec3(gx, 0.62, -HZ + 0.95);
        let black = rgb(52, 52, 58);
        let mut b = MeshBuilder::default();
        let s = if detailed { 20 } else { 10 };
        b.lathe(
            Vec3::ZERO,
            &[
                (0.0, 0.0),
                (0.02, 0.045),
                (0.05, 0.05),
                (0.08, 0.028),
                (0.1, 0.03),
                (0.11, 0.125),
                (0.15, 0.13),
                (0.17, 0.118),
                (0.62, 0.104),
                (0.64, 0.113),
                (0.66, 0.102),
                (1.2, 0.082),
                (1.22, 0.09),
                (1.24, 0.08),
                (1.4, 0.076),
                (1.44, 0.1),
                (1.5, 0.1),
                (1.5, 0.05),
                (1.3, 0.05),
            ],
            s,
            black,
        );
        let aim = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        place(&mut glassy, &b, trunnion + Vec3::Z * 0.65, aim);
        rod(
            &mut glassy,
            trunnion - Vec3::X * 0.24,
            trunnion + Vec3::X * 0.24,
            0.045,
            8,
            black,
            black,
        );
        // The carriage: two cheeks, a bed, axles and four trucks.
        let wood = rgb(150, 64, 44);
        let cheek = [
            vec2(-0.75, 0.2),
            vec2(0.42, 0.2),
            vec2(0.42, 0.58),
            vec2(0.15, 0.62),
            vec2(-0.75, 0.34),
        ];
        let mut ch = MeshBuilder::default();
        slab(&mut ch, &cheek, -0.035, 0.035, wood);
        for sx in [-1.0f32, 1.0] {
            let at = vec3(gx + sx * 0.19, 0.0, trunnion.z);
            place(&mut timber, &ch, at, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        }
        timber.cuboid(vec3(gx, 0.24, trunnion.z + 0.15), vec3(0.34, 0.06, 1.1), 0.0, wood, 1.0);
        timber.cuboid(vec3(gx, 0.42, trunnion.z + 0.5), vec3(0.16, 0.1, 0.3), 0.0, wood, 1.0);
        for (dz, r) in [(-0.22f32, 0.17f32), (0.55, 0.14)] {
            let z = trunnion.z + dz;
            tube(&mut dark, vec3(gx - 0.36, r, z), vec3(gx + 0.36, r, z), 0.03, 6, IRON);
            for sx in [-1.0f32, 1.0] {
                let (a, b) = (vec3(gx + sx * 0.25, r, z), vec3(gx + sx * 0.34, r, z));
                rod(&mut timber, a, b, r, s, wood, wood);
            }
        }
        // The port lid, red inside, on iron straps; a ring to haul it by.
        wall_box(&mut timber, w, gx + HX, 0.72, 0.03, vec3(0.86, 0.76, 0.06), rgb(160, 50, 36));
        for da in [-0.25f32, 0.25] {
            wall_box(&mut dark, w, gx + HX + da, 0.82, 0.064, vec3(0.05, 0.6, 0.012), IRON);
        }
        ring(&mut dark, wp(w, gx + HX, 0.5, 0.075), Vec3::Z, 0.05, 0.008, 10, 4, IRON);
        if medium {
            // The breeching: a stout rope from ring bolts in the side
            // round the breech.
            let rope = rgb(140, 110, 72);
            let knob = trunnion + vec3(0.0, 0.0, 0.62);
            for sx in [-1.0f32, 1.0] {
                let bolt = wp(w, gx + HX + sx * 0.62, 0.62, 0.04);
                ring(&mut dark, bolt, Vec3::X, 0.04, 0.008, 8, 4, IRON);
                let n = 6;
                let p = |k: i32| {
                    let t = k as f32 / n as f32;
                    let side = sx * (0.62 - 0.58 * t * t);
                    vec3(
                        gx + side,
                        0.62 - 0.16 * (t * std::f32::consts::PI).sin(),
                        bolt.z + (knob.z - bolt.z) * t,
                    )
                };
                for k in 0..n {
                    tube(&mut paint, p(k), p(k + 1), 0.017, 6, rope);
                }
            }
            // Round shot in a rack, the rammer and the sponge overhead.
            for k in 0..5 {
                let at = if k < 3 {
                    vec3(gx + 0.75 + k as f32 * 0.13, 0.065, -HZ + 0.2)
                } else {
                    vec3(gx + 0.815 + (k - 3) as f32 * 0.13, 0.17, -HZ + 0.2)
                };
                blob(&mut glassy, at, Vec3::splat(0.065), 10, black);
            }
            for (y, head) in [(1.72f32, rgb(60, 40, 28)), (1.86, rgb(200, 190, 170))] {
                let (a, b) = (wp(w, gx + HX - 0.85, y, 0.07), wp(w, gx + HX + 0.85, y, 0.07));
                tube(&mut paint, a, b, 0.017, 6, rgb(150, 110, 70));
                rod(&mut paint, b - w.along * 0.2, b, 0.05, 8, head, head);
                for t in [0.25f32, 0.75] {
                    wall_box(
                        &mut dark,
                        w,
                        gx + HX - 0.85 + 1.7 * t,
                        y - 0.02,
                        0.05,
                        vec3(0.02, 0.03, 0.1),
                        IRON,
                    );
                }
            }
        }
        lit.occlude_box(vec3(gx, 0.35, trunnion.z), vec3(0.6, 0.7, 1.6));
    }

    // On the back wall beside the gun: a sideboard with bottles, a rack
    // of rolled charts over it; crossed cutlasses; a bookshelf.
    {
        let w = &walls[0];
        let wood = rgb(200, 172, 150);
        let a = HX - 1.375;
        wall_box(&mut timber, w, a, 0.44, 0.24, vec3(1.4, 0.88, 0.48), wood);
        wall_box(&mut timber, w, a, 0.9, 0.25, vec3(1.48, 0.04, 0.54), wood);
        for da in [-0.35f32, 0.35] {
            wall_box(&mut dark, w, a + da, 0.46, 0.483, vec3(0.6, 0.72, 0.006), rgb(60, 34, 20));
            wall_box(&mut timber, w, a + da, 0.46, 0.486, vec3(0.5, 0.62, 0.008), wood);
            blob(&mut brass, wp(w, a + da * 0.14, 0.5, 0.5), Vec3::splat(0.018), 8, BRASS_C);
        }
        if medium {
            bottles(&mut glassy, wp(w, a - 0.55, 0.92, 0.2), w.along, 5, 8);
            // A decanter and two pewter mugs.
            glassy.lathe(
                wp(w, a + 0.2, 0.92, 0.25),
                &[
                    (0.0, 0.06),
                    (0.02, 0.075),
                    (0.1, 0.07),
                    (0.16, 0.022),
                    (0.24, 0.02),
                    (0.25, 0.03),
                ],
                segs,
                rgb(150, 70, 30),
            );
            for da in [0.42f32, 0.56] {
                glassy.lathe(
                    wp(w, a + da, 0.92, 0.3),
                    &[(0.0, 0.04), (0.1, 0.035), (0.105, 0.04), (0.105, 0.03)],
                    segs,
                    rgb(110, 110, 116),
                );
            }
        }
        // The chart rack: pigeonholes, most with a roll in them.
        let (rw, rh, ry) = (1.3f32, 0.62f32, 1.72f32);
        wall_box(&mut dark, w, a, ry, 0.01, vec3(rw, rh, 0.02), rgb(36, 20, 12));
        let (cols, rows) = (6, 3);
        for k in 0..=cols {
            wall_box(
                &mut timber,
                w,
                a - rw / 2.0 + rw * k as f32 / cols as f32,
                ry,
                0.12,
                vec3(0.025, rh + 0.025, 0.24),
                wood,
            );
        }
        for k in 0..=rows {
            wall_box(
                &mut timber,
                w,
                a,
                ry - rh / 2.0 + rh * k as f32 / rows as f32,
                0.12,
                vec3(rw + 0.025, 0.025, 0.24),
                wood,
            );
        }
        if medium {
            for k in 0..cols * rows {
                if k % 5 == 3 {
                    continue;
                }
                let (i, j) = (k % cols, k / cols);
                let at = wp(
                    w,
                    a - rw / 2.0
                        + rw * (i as f32 + 0.5) / cols as f32
                        + ((k * 7 % 3) as f32 - 1.0) * 0.02,
                    ry - rh / 2.0 + rh * j as f32 / rows as f32 + 0.058,
                    0.02,
                );
                let len = 0.22 + (k * 5 % 4) as f32 * 0.018;
                let tone = 200 + (k * 13 % 30) as u8;
                rod(
                    &mut paint,
                    at,
                    at + w.inward * len,
                    0.042,
                    8,
                    rgb(tone, tone - 20, tone - 70),
                    rgb(120, 100, 70),
                );
            }
        }
        // Crossed cutlasses over the shut chest.
        let c = wp(w, HX - 4.2, 1.6, 0.03);
        for turn in [-0.8f32, 0.8] {
            let mut m = MeshBuilder::default();
            let mut g = MeshBuilder::default();
            slab(
                &mut m,
                &[
                    vec2(-0.03, 0.0),
                    vec2(0.035, 0.0),
                    vec2(0.045, 0.42),
                    vec2(0.02, 0.66),
                    vec2(-0.02, 0.4),
                ],
                -0.003,
                0.003,
                rgb(120, 124, 134),
            );
            g.cuboid(vec3(0.0, -0.01, 0.0), vec3(0.14, 0.02, 0.03), 0.0, BRASS_C, 1.0);
            tube(&mut g, vec3(0.0, -0.14, 0.0), vec3(0.0, -0.01, 0.0), 0.014, 6, rgb(50, 30, 22));
            for k in 0..4 {
                let t = k as f32 / 4.0 * std::f32::consts::PI;
                let p = |t: f32| {
                    vec3(0.03 + 0.045 * t.sin(), -0.01 - 0.13 * (t / std::f32::consts::PI), 0.0)
                };
                tube(&mut g, p(t), p(t + std::f32::consts::FRAC_PI_4), 0.006, 4, BRASS_C);
            }
            let rot = Quat::from_rotation_z(turn);
            place(&mut glassy, &m, c + rot * vec3(0.0, -0.3, 0.0), rot);
            place(&mut brass, &g, c + rot * vec3(0.0, -0.3, 0.0), rot);
        }
        // The bookshelf near the stern: two rows behind fiddle rails.
        if medium {
            let a = HX + 4.1;
            let colors = [
                rgb(110, 30, 26),
                rgb(30, 60, 44),
                rgb(40, 40, 90),
                rgb(120, 90, 40),
                rgb(70, 40, 30),
                rgb(150, 130, 90),
            ];
            for (row, y) in [1.35f32, 1.75].into_iter().enumerate() {
                wall_box(&mut timber, w, a, y, 0.11, vec3(1.3, 0.03, 0.22), wood);
                wall_box(&mut timber, w, a, y + 0.07, 0.21, vec3(1.3, 0.02, 0.015), wood);
                let mut x = a - 0.6;
                let mut k = row * 5;
                while x < a + 0.55 {
                    let (t, h) =
                        (0.035 + (k * 3 % 4) as f32 * 0.012, 0.2 + (k * 7 % 5) as f32 * 0.022);
                    if k % 9 != 6 {
                        paint.cuboid(
                            wp(w, x + t / 2.0, y + 0.015 + h / 2.0, 0.1),
                            vec3(t, h, 0.15),
                            0.0,
                            colors[k % 6],
                            1.0,
                        );
                    }
                    x += t + 0.004;
                    k += 1;
                }
            }
            for sa in [-0.65f32, 0.65] {
                wall_box(&mut timber, w, a + sa, 1.68, 0.11, vec3(0.03, 0.72, 0.22), wood);
            }
        }
    }

    // On the forward bulkhead: the door, the ship's wheel over barrels
    // and a coil of rope, and a tall locker.
    {
        let w = &walls[2];
        let wood = rgb(200, 172, 150);
        // The door: four panels, a brass knob and a lock plate.
        let a = HZ;
        panel.quad(
            [
                wp(w, a - 0.45, 0.0, 0.035),
                wp(w, a + 0.45, 0.0, 0.035),
                wp(w, a + 0.45, 2.0, 0.035),
                wp(w, a - 0.45, 2.0, 0.035),
            ],
            [vec2(0.0, 2.0), vec2(1.0, 2.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            rgb(236, 220, 210),
        );
        for da in [-0.5f32, 0.5] {
            wall_box(&mut timber, w, a + da, 1.03, 0.035, vec3(0.1, 2.06, 0.07), wood);
        }
        wall_box(&mut timber, w, a, 2.08, 0.04, vec3(1.2, 0.14, 0.08), wood);
        blob(&mut brass, wp(w, a + 0.34, 1.02, 0.07), Vec3::splat(0.03), 10, BRASS_C);
        wall_box(&mut brass, w, a + 0.34, 1.0, 0.04, vec3(0.06, 0.18, 0.008), BRASS_C);
        // The wheel: a rim of felloes, eight spokes with turned handles,
        // a brass boss.
        let c = wp(w, HZ + 2.35, 1.72, 0.1);
        let ws = if detailed { 24 } else { 12 };
        let wood = rgb(255, 236, 214);
        ring(&mut timber, c, Vec3::X, 0.5, 0.045, ws, 6, wood);
        ring(&mut brass, c + Vec3::X * 0.035, Vec3::X, 0.5, 0.016, ws, 4, BRASS_C);
        blob(&mut timber, c, vec3(0.08, 0.12, 0.12), segs, wood);
        blob(&mut brass, c + Vec3::X * 0.06, vec3(0.04, 0.06, 0.06), segs, BRASS_C);
        for k in 0..8 {
            let t = k as f32 / 8.0 * std::f32::consts::TAU;
            let d = vec3(0.0, t.cos(), t.sin());
            tube(&mut timber, c + d * 0.08, c + d * 0.54, 0.026, 6, wood);
            tube(&mut timber, c + d * 0.54, c + d * 0.72, 0.018, 6, wood);
            blob(&mut timber, c + d * 0.63, vec3(0.028, 0.028, 0.028) + d.abs() * 0.035, 6, wood);
            blob(&mut timber, c + d * 0.73, Vec3::splat(0.026), 6, wood);
        }
        tube(&mut dark, c, c - Vec3::X * 0.1, 0.03, 6, IRON);
        if medium {
            barrel(&mut timber, &mut dark, vec3(-HX + 0.4, 0.0, -2.9), segs + 2);
            barrel(&mut timber, &mut dark, vec3(-HX + 0.42, 0.0, -2.3), segs + 2);
            // The rope: coiled down flat, the end over a barrel's head.
            let rope = rgb(176, 146, 100);
            for k in 0..4 {
                let r = 0.3 - (k % 2) as f32 * 0.035;
                ring(
                    &mut paint,
                    vec3(-HX + 0.55, 0.03 + k as f32 * 0.05, -1.6),
                    Vec3::Y,
                    r,
                    0.028,
                    10,
                    5,
                    rope,
                );
            }
        }
        // The locker: cupboards below, shelves of bottles and rolls above.
        let a = HZ - 2.0;
        wall_box(&mut timber, w, a, 0.45, 0.21, vec3(1.3, 0.9, 0.42), wood);
        wall_box(&mut dark, w, a, 1.5, 0.01, vec3(1.3, 1.2, 0.02), rgb(36, 20, 12));
        for da in [-0.65f32, 0.65] {
            wall_box(&mut timber, w, a + da, 1.5, 0.16, vec3(0.04, 1.24, 0.32), wood);
        }
        for y in [0.92f32, 1.32, 1.72, 2.12] {
            wall_box(&mut timber, w, a, y, 0.17, vec3(1.34, 0.035, 0.34), wood);
        }
        wall_box(&mut timber, w, a, 2.18, 0.18, vec3(1.42, 0.09, 0.38), wood);
        for da in [-0.32f32, 0.32] {
            wall_box(&mut dark, w, a + da, 0.45, 0.423, vec3(0.56, 0.74, 0.006), rgb(60, 34, 20));
            wall_box(&mut timber, w, a + da, 0.45, 0.426, vec3(0.46, 0.64, 0.008), wood);
            blob(&mut brass, wp(w, a + da * 0.16, 0.5, 0.44), Vec3::splat(0.018), 8, BRASS_C);
        }
        if medium {
            bottles(&mut glassy, wp(w, a - 0.5, 0.94, 0.2), w.along, 6, 8);
            bottles(&mut glassy, wp(w, a + 0.05, 1.34, 0.2), w.along, 5, 8);
            for k in 0..4 {
                let at = wp(w, a - 0.5 + k as f32 * 0.1, 1.38 + (k % 2) as f32 * 0.07, 0.06);
                rod(
                    &mut paint,
                    at,
                    at + w.inward * 0.24,
                    0.04,
                    8,
                    rgb(214, 194, 146),
                    rgb(120, 100, 70),
                );
            }
            for y in [0.98f32, 1.38, 1.78] {
                wall_box(&mut brass, w, a, y, 0.33, vec3(1.26, 0.012, 0.012), BRASS_C);
            }
            // A lantern put by, a skull-less row of mugs and a box.
            for k in 0..3 {
                glassy.lathe(
                    wp(w, a - 0.45 + k as f32 * 0.14, 1.74, 0.2),
                    &[(0.0, 0.04), (0.1, 0.035), (0.105, 0.04), (0.105, 0.03)],
                    segs,
                    rgb(110, 110, 116),
                );
            }
            timber.cuboid(
                wp(w, a + 0.3, 1.82, 0.18),
                vec3(0.2, 0.16, 0.3),
                0.0,
                rgb(150, 110, 80),
                1.0,
            );
        }
        lit.occlude_box(wp(w, a, 1.1, 0.2), vec3(0.4, 2.2, 1.3));
    }

    // The bunk in its alcove by the front wall: drawers under it, a
    // pelmet over it, red curtains looped back at each end.
    {
        let wood = rgb(200, 172, 150);
        let (x0, x1, zf) = (-HX + 0.1, -3.1f32, HZ - 0.92);
        let mid = (x0 + x1) / 2.0;
        timber.cuboid(vec3(mid, 0.25, HZ - 0.46), vec3(x1 - x0, 0.5, 0.92), 0.0, wood, 1.0);
        timber.cuboid(vec3(mid, 0.6, zf), vec3(x1 - x0, 0.2, 0.04), 0.0, wood, 1.0);
        timber.cuboid(vec3(x1, 1.25, HZ - 0.46), vec3(0.06, 2.5, 0.96), 0.0, wood, 1.0);
        timber.cuboid(vec3(x0 - 0.03, 1.25, zf), vec3(0.1, 2.5, 0.1), 0.0, wood, 1.0);
        timber.cuboid(vec3(mid, 2.38, zf), vec3(x1 - x0 + 0.06, 0.26, 0.07), 0.0, wood, 1.0);
        timber.cuboid(vec3(mid, 2.52, HZ - 0.46), vec3(x1 - x0 + 0.06, 0.04, 0.96), 0.0, wood, 1.0);
        brass.cuboid(vec3(mid, 2.28, zf - 0.036), vec3(x1 - x0, 0.016, 0.01), 0.0, BRASS_C, 1.0);
        for dx in [-0.55f32, 0.55] {
            dark.cuboid(
                vec3(mid + dx, 0.25, zf + 0.002 - 0.004),
                vec3(0.96, 0.36, 0.008),
                0.0,
                rgb(60, 34, 20),
                1.0,
            );
            timber.cuboid(vec3(mid + dx, 0.25, zf - 0.006), vec3(0.88, 0.28, 0.01), 0.0, wood, 1.0);
            for kx in [-0.22f32, 0.22] {
                blob(
                    &mut brass,
                    vec3(mid + dx + kx, 0.25, zf - 0.02),
                    Vec3::splat(0.018),
                    8,
                    BRASS_C,
                );
            }
        }
        // The bedding: a mattress, a pillow, a blanket turned down.
        soft.cuboid(
            vec3(mid, 0.57, HZ - 0.45),
            vec3(x1 - x0 - 0.08, 0.14, 0.84),
            0.0,
            rgb(214, 204, 180),
            1.0,
        );
        cushion(
            &mut soft,
            vec3(x0 + 0.36, 0.7, HZ - 0.45),
            vec3(0.42, 0.12, 0.6),
            0.0,
            rgb(232, 226, 210),
        );
        soft.cuboid(
            vec3(mid + 0.3, 0.655, HZ - 0.45),
            vec3(1.5, 0.05, 0.86),
            0.0,
            rgb(40, 56, 110),
            1.0,
        );
        soft.cuboid(
            vec3(mid - 0.42, 0.685, HZ - 0.45),
            vec3(0.14, 0.03, 0.86),
            0.0,
            rgb(200, 190, 160),
            1.0,
        );
        let red = rgb(150, 26, 30);
        drape(&mut soft, vec3(x0 + 0.03, 2.26, zf - 0.03), Vec3::X, -Vec3::Z, 0.7, 1.75, red);
        drape(&mut soft, vec3(x1 - 0.04, 2.26, zf - 0.03), -Vec3::X, -Vec3::Z, 0.7, 1.75, red);
        if medium {
            for x in [x0 + 0.03 + 0.14, x1 - 0.04 - 0.14] {
                ring(
                    &mut brass,
                    vec3(x, 2.26 - 1.75 * 0.66, zf - 0.06),
                    Vec3::Y,
                    0.155,
                    0.01,
                    12,
                    4,
                    BRASS_C,
                );
            }
        }
    }

    // The captain's desk and his chair, the map of the world over it.
    {
        let w = &walls[1];
        let wood = rgb(205, 176, 152);
        let c = vec3(-1.4, 0.0, HZ - 0.34);
        timber.cuboid(c + Vec3::Y * 0.77, vec3(1.36, 0.045, 0.68), 0.0, wood, 1.0);
        for sx in [-1.0f32, 1.0] {
            timber.cuboid(c + vec3(sx * 0.48, 0.375, 0.0), vec3(0.38, 0.75, 0.62), 0.0, wood, 1.0);
            for (k, y) in [0.16f32, 0.4, 0.62].into_iter().enumerate() {
                dark.cuboid(
                    c + vec3(sx * 0.48, y, -0.311),
                    vec3(0.32, 0.2, 0.004),
                    0.0,
                    rgb(60, 34, 20),
                    1.0,
                );
                timber.cuboid(
                    c + vec3(sx * 0.48, y, -0.314),
                    vec3(0.28, 0.16, 0.006),
                    0.0,
                    wood,
                    1.0,
                );
                if detailed || k == 1 {
                    blob(
                        &mut brass,
                        c + vec3(sx * 0.48, y, -0.325),
                        Vec3::splat(0.015),
                        6,
                        BRASS_C,
                    );
                }
            }
        }
        timber.cuboid(c + vec3(0.0, 0.93, 0.24), vec3(1.36, 0.28, 0.2), 0.0, wood, 1.0);
        for k in 0..4 {
            let x = -0.51 + k as f32 * 0.34;
            dark.cuboid(
                c + vec3(x, 0.93, 0.138),
                vec3(0.3, 0.22, 0.004),
                0.0,
                rgb(60, 34, 20),
                1.0,
            );
            timber.cuboid(c + vec3(x, 0.93, 0.135), vec3(0.26, 0.18, 0.006), 0.0, wood, 1.0);
            blob(&mut brass, c + vec3(x, 0.93, 0.126), Vec3::splat(0.012), 6, BRASS_C);
        }
        let top = c + Vec3::Y * 0.793;
        if medium {
            // The log, open, a pen in the inkwell, a candle, a sand glass.
            for sx in [-1.0f32, 1.0] {
                let rot = Quat::from_rotation_z(sx * 0.12);
                let at = top + vec3(sx * 0.11 - 0.1, 0.02, -0.12);
                let page = [
                    vec3(-0.11, 0.0, 0.15),
                    vec3(0.11, 0.0, 0.15),
                    vec3(0.11, 0.0, -0.15),
                    vec3(-0.11, 0.0, -0.15),
                ]
                .map(|p| at + rot * p);
                paint.quad(page, [Vec2::ZERO; 4], rgb(230, 218, 186));
                for k in 0..5 {
                    let z = -0.1 + k as f32 * 0.045;
                    let line = [
                        vec3(-0.08, 0.002, z + 0.004),
                        vec3(0.08, 0.002, z + 0.004),
                        vec3(0.08, 0.002, z - 0.004),
                        vec3(-0.08, 0.002, z - 0.004),
                    ]
                    .map(|p| at + rot * p);
                    if detailed {
                        paint.quad(line, [Vec2::ZERO; 4], rgb(90, 70, 50));
                    }
                }
            }
            paint.cuboid(
                top + vec3(-0.1, 0.006, -0.12),
                vec3(0.48, 0.012, 0.33),
                0.0,
                rgb(80, 30, 24),
                1.0,
            );
            glassy.lathe(
                top + vec3(0.32, 0.0, -0.18),
                &[(0.0, 0.035), (0.04, 0.035), (0.05, 0.015), (0.06, 0.02)],
                8,
                rgb(24, 24, 30),
            );
            let nib = top + vec3(0.32, 0.05, -0.18);
            let tip = nib + vec3(0.1, 0.26, 0.06);
            paint.quad(
                [
                    nib + vec3(-0.004, 0.0, 0.0),
                    nib + vec3(0.004, 0.0, 0.0),
                    tip + vec3(0.03, 0.0, 0.0),
                    tip + vec3(-0.03, -0.04, 0.0),
                ],
                [Vec2::ZERO; 4],
                rgb(236, 232, 220),
            );
            let stick = top + vec3(-0.5, 0.0, -0.16);
            brass.lathe(
                stick,
                &[
                    (0.0, 0.07),
                    (0.012, 0.075),
                    (0.018, 0.02),
                    (0.07, 0.016),
                    (0.08, 0.03),
                    (0.09, 0.03),
                ],
                segs,
                BRASS_C,
            );
            let f = candle(&mut paint, &mut glow, stick + Vec3::Y * 0.085, 0.14, 6);
            halos.push((f, 0.14, Color::new(1.0, 0.76, 0.42, 0.5)));
            let sand = top + vec3(0.52, 0.0, -0.05);
            brass.lathe(sand, &[(0.0, 0.04), (0.01, 0.04)], 8, BRASS_C);
            brass.lathe(sand + Vec3::Y * 0.15, &[(0.0, 0.04), (0.01, 0.04)], 8, BRASS_C);
            glassy.lathe(
                sand + Vec3::Y * 0.01,
                &[(0.0, 0.03), (0.05, 0.028), (0.07, 0.006), (0.09, 0.028), (0.14, 0.03)],
                8,
                rgb(200, 190, 150),
            );
        }
        // The chair: a leather seat, a high back with a carved rail.
        let mut t = MeshBuilder::default();
        let mut s = MeshBuilder::default();
        t.cuboid(vec3(0.0, 0.45, 0.0), vec3(0.52, 0.06, 0.5), 0.0, wood, 1.0);
        cushion(&mut s, vec3(0.0, 0.5, 0.01), vec3(0.46, 0.05, 0.44), 0.0, rgb(90, 30, 24));
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let h = if sz < 0.0 { 1.34 } else { 0.68 };
            t.cuboid(vec3(sx * 0.23, h / 2.0, sz * 0.22), vec3(0.05, h, 0.05), 0.0, wood, 1.0);
        }
        for sx in [-1.0f32, 1.0] {
            t.cuboid(vec3(sx * 0.25, 0.68, 0.02), vec3(0.06, 0.04, 0.46), 0.0, wood, 1.0);
        }
        slab(
            &mut t,
            &[
                vec2(-0.27, 1.22),
                vec2(0.27, 1.22),
                vec2(0.27, 1.34),
                vec2(0.12, 1.42),
                vec2(-0.12, 1.42),
                vec2(-0.27, 1.34),
            ],
            -0.245,
            -0.2,
            wood,
        );
        t.cuboid(vec3(0.0, 0.6, -0.22), vec3(0.42, 0.05, 0.03), 0.0, wood, 1.0);
        s.cuboid(vec3(0.0, 0.92, -0.2), vec3(0.36, 0.54, 0.035), 0.0, rgb(90, 30, 24), 1.0);
        let (at, rot) = (vec3(-1.3, 0.0, HZ - 1.2), Quat::from_rotation_y(0.3));
        place(&mut timber, &t, at, rot);
        place(&mut soft, &s, at, rot);
        // The map of the world in a gilt frame.
        let a = HX - c.x;
        let at = wp(w, a, 1.95, 0.03);
        paper.quad(
            [
                at + vec3(0.62, -0.44, 0.0),
                at + vec3(-0.62, -0.44, 0.0),
                at + vec3(-0.62, 0.44, 0.0),
                at + vec3(0.62, 0.44, 0.0),
            ],
            [vec2(0.504, 0.996), vec2(0.996, 0.996), vec2(0.996, 0.504), vec2(0.504, 0.504)],
            WHITE,
        );
        for (da, dy, sw, sh) in [
            (0.0f32, 0.46f32, 1.34f32, 0.05f32),
            (0.0, -0.46, 1.34, 0.05),
            (0.645, 0.0, 0.05, 0.92),
            (-0.645, 0.0, 0.05, 0.92),
        ] {
            wall_box(&mut brass, w, a + da, 1.95 + dy, 0.03, vec3(sw, sh, 0.05), rgb(170, 124, 52));
        }
    }

    // A telescope on a tripod by the stern windows, looking out.
    if medium {
        let at = vec3(HX - 1.05, 0.0, -HZ + 0.95);
        let head = at + Vec3::Y * 1.38;
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU + 0.5;
            tube(
                &mut timber,
                at + vec3(a.cos(), 0.0, a.sin()) * 0.42,
                head,
                0.018,
                6,
                rgb(190, 150, 110),
            );
        }
        blob(&mut brass, head, Vec3::splat(0.04), 8, BRASS_C);
        let d = vec3(0.86, 0.16, 0.45).normalize();
        let a = head + Vec3::Y * 0.06 - d * 0.4;
        rod(&mut brass, a, a + d * 0.3, 0.024, segs, BRASS_C, rgb(20, 20, 24));
        rod(&mut brass, a + d * 0.3, a + d * 0.62, 0.032, segs, BRASS_C, BRASS_C);
        rod(&mut brass, a + d * 0.62, a + d * 0.95, 0.04, segs, BRASS_C, rgb(40, 60, 90));
        tube(&mut paint, a + d * 0.64, a + d * 0.9, 0.042, segs, rgb(70, 36, 24));
    }

    // The carpet under the table.
    {
        let mut r = MeshBuilder::default();
        rug(&mut r, (table.x + 1.15).min(3.0), (table.y + 0.9).min(2.05));
        for v in &mut r.vertices {
            v.uv = vec2(v.uv.x, 0.002 + v.uv.y * 0.496);
        }
        place(&mut paper, &r, Vec3::ZERO, Quat::IDENTITY);
    }

    // (The grain of the fittings is finer than a metre to a tile.)
    for v in &mut timber.vertices {
        v.uv *= 1.7;
    }
    lit.add(kit, planks, boards_tex);
    lit.shiny(kit, panel, panel_tex, (0.35, 40.0, 0.2));
    lit.shiny(kit, timber, oak_tex, (0.25, 30.0, 0.14));
    lit.add(kit, dark, None);
    lit.add(kit, paint, None);
    lit.add(kit, soft, None);
    lit.add(kit, paper, paper_tex);
    lit.shiny(kit, brass, None, (1.5, 80.0, 0.35));
    lit.shiny(kit, glassy, None, (1.6, 120.0, 0.45));
    lit.shiny(kit, gold, None, (2.0, 60.0, 0.3));
    for v in &mut sea.vertices {
        v.color = [236, 240, 255, 255];
    }
    let view = View {
        horizon: 0.52,
        sea: 1.0,
        drift: 0.012,
        clouds: (0.0, 0.42),
        twinkle: 0.35,
        wide: 2.0,
        ..View::STILL
    };
    add_view(kit, sea, sea_tex, view);
    add_glow(kit, glow, None);
    kit.add(sheen, None, Surface::baked(1.0, 200.0, 0.5), Layer::Blended);
    if medium {
        // The moon on the deck before the stern windows, the lanterns'
        // light on the sides.
        let mut pools = MeshBuilder::default();
        for z in [-2.2f32, 0.0, 2.2] {
            floor_pool(
                &mut pools,
                vec3(HX - 1.6, 0.012, z),
                1.2,
                0.95,
                Color::new(0.5, 0.66, 1.0, 0.2),
            );
        }
        for top in hanging.iter().take(4) {
            let w = &walls[if top.z < 0.0 { 0 } else { 1 }];
            let a = if top.z < 0.0 { top.x + HX } else { HX - top.x };
            crate::halls::pool(
                &mut pools,
                wp(w, a, 2.0, 0.11),
                w.inward,
                1.8,
                1.8,
                Color::new(1.0, 0.66, 0.3, 0.2),
            );
        }
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: three brass shades with a gallery of amber
/// glass, in gimbal rings under a brass rail that hangs on chains.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 32 } else { 18 };
    let detailed = quality >= Quality::High;
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let rail_y = LAMP_Y + 0.4;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        brass.lathe(
            at,
            &[
                (0.0, 0.17),
                (0.008, 0.176),
                (0.018, 0.168),
                (0.05, 0.13),
                (0.09, 0.085),
                (0.115, 0.066),
                (0.12, 0.075),
                (0.13, 0.075),
                (0.135, 0.06),
                (0.18, 0.06),
                (0.185, 0.078),
                (0.195, 0.078),
                (0.21, 0.045),
                (0.235, 0.02),
                (0.25, 0.0),
            ],
            segs,
            BRASS_C,
        );
        // The gallery of amber glass under the cap, the light inside.
        glow.lathe(at + Vec3::Y * 0.138, &[(0.0, 0.062), (0.04, 0.062)], segs, rgb(255, 176, 84));
        glow.frustum_at(at, 0.002, 0.165, 0.08, 0.1, segs, rgb(255, 214, 150));
        glow.disc(at + Vec3::Y * 0.08, 0.1, segs, rgb(255, 214, 150));
        glow.disc(at + Vec3::Y * 0.05, 0.035, 16, rgb(255, 252, 238));
        // The gimbal: a ring round the shade on two pivots, hung by a
        // stirrup from the rail.
        if quality != Quality::Low {
            ring(
                &mut brass,
                at + Vec3::Y * 0.1,
                Vec3::Z,
                0.215,
                0.007,
                if detailed { 28 } else { 14 },
                5,
                BRASS_C,
            );
        }
        for sx in [-1.0f32, 1.0] {
            tube(
                &mut brass,
                at + vec3(sx * 0.085, 0.1, 0.0),
                at + vec3(sx * 0.215, 0.1, 0.0),
                0.006,
                5,
                BRASS_C,
            );
        }
        tube(&mut brass, at + Vec3::Y * 0.31, vec3(x, rail_y, 0.0), 0.006, 6, BRASS_C);
        blob(&mut brass, at + Vec3::Y * 0.255, Vec3::splat(0.016), 8, BRASS_C);
    }
    // The rail, a knob at each end, on two chains from the beams.
    let half = 0.7 + grow;
    tube(&mut brass, vec3(-half, rail_y, 0.0), vec3(half, rail_y, 0.0), 0.016, 10, BRASS_C);
    for x in [-half, half] {
        blob(&mut brass, vec3(x, rail_y, 0.0), Vec3::splat(0.03), 10, BRASS_C);
    }
    for x in [-0.55 - grow, 0.55 + grow] {
        chain(&mut brass, vec3(x, HEIGHT, 0.0), vec3(x, rail_y, 0.0), detailed, rgb(150, 112, 50));
    }
    kit.add(brass, None, Surface::lit(1.3, 70.0, 0.12, 0.45), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, rgb, rgba, shades};
    // Dark panelled timber.
    gradient(wall, rgb(70, 38, 20), rgb(44, 22, 12), 6);
    // The stern windows: the night sky, the moon, its path on the sea.
    let win =
        Rect::new(wall.x + wall.w * 0.11, wall.y + wall.h * 0.17, wall.w * 0.78, wall.h * 0.55);
    let horizon = win.y + win.h * 0.6;
    gradient(Rect::new(win.x, win.y, win.w, horizon - win.y), rgb(8, 14, 38), rgb(40, 60, 104), 6);
    gradient(
        Rect::new(win.x, horizon, win.w, win.y + win.h - horizon),
        rgb(30, 50, 84),
        rgb(8, 16, 32),
        4,
    );
    let moon = vec2(win.x + win.w * 0.76, win.y + win.h * 0.27);
    draw_circle(moon.x, moon.y, win.h * 0.34, rgba(150, 180, 230, 0.12));
    draw_circle(moon.x, moon.y, win.h * 0.24, rgba(150, 180, 230, 0.18));
    draw_circle(moon.x, moon.y, win.h * 0.15, rgb(246, 244, 226));
    for k in 0..4 {
        let y = horizon + 1.5 + k as f32 * (win.y + win.h - horizon - 2.0) / 4.0;
        let half = 2.5 + k as f32 * 2.2;
        draw_line(moon.x - half, y, moon.x + half, y, 1.5, rgba(226, 238, 255, 0.9));
    }
    // A cloud, and an island far off.
    draw_ellipse(
        win.x + win.w * 0.3,
        win.y + win.h * 0.24,
        win.w * 0.14,
        win.h * 0.06,
        rgba(110, 130, 175, 0.45),
    );
    draw_ellipse(win.x + win.w * 0.16, horizon, win.w * 0.07, win.h * 0.06, rgb(6, 10, 20));
    // The mullions and the leads of the small panes.
    for k in 0..=12 {
        let x = win.x + win.w * k as f32 / 12.0;
        if k % 2 == 0 {
            draw_line(x, win.y, x, win.y + win.h, 2.6, rgb(58, 30, 16));
        } else {
            draw_line(x, win.y, x, win.y + win.h, 0.7, rgba(24, 14, 10, 0.75));
        }
    }
    for k in 1..3 {
        let y = win.y + win.h * k as f32 / 3.0;
        draw_line(win.x, y, win.x + win.w, y, 0.7, rgba(24, 14, 10, 0.75));
    }
    draw_rectangle(win.x - 2.0, win.y - 3.0, win.w + 4.0, 3.5, rgb(58, 30, 16));
    draw_rectangle(win.x - 2.0, win.y + win.h, win.w + 4.0, 3.5, rgb(58, 30, 16));
    // The seat under them, the beams overhead, a lantern at each side.
    draw_rectangle(wall.x, wall.y + wall.h * 0.84, wall.w, wall.h * 0.16, rgb(52, 26, 14));
    draw_rectangle(win.x, wall.y + wall.h * 0.78, win.w, wall.h * 0.07, rgb(30, 64, 100));
    for k in 0..6 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 6.0;
        draw_rectangle(x - 2.5, wall.y, 5.0, wall.h * 0.09, rgb(34, 17, 9));
    }
    for cx in [0.055f32, 0.945] {
        let (x, y) = (wall.x + wall.w * cx, wall.y + wall.h * 0.36);
        draw_circle(x, y, wall.w * 0.05, rgba(255, 170, 70, 0.22));
        draw_line(x, wall.y + wall.h * 0.09, x, y - 4.0, 1.0, rgb(150, 110, 50));
        draw_rectangle(x - 2.6, y - 4.0, 5.2, 8.0, rgb(255, 200, 110));
        draw_rectangle(x - 3.4, y - 5.5, 6.8, 1.8, rgb(170, 124, 52));
        draw_rectangle(x - 3.4, y + 3.8, 6.8, 1.8, rgb(170, 124, 52));
    }
    // The deck and the carpet.
    gradient(floor, rgb(92, 58, 32), rgb(46, 28, 15), 5);
    for k in 1..5 {
        let y = floor.y + floor.h * (k as f32 / 5.0).powf(1.3);
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(14, 9, 6, 0.6));
    }
    draw_ellipse(
        win.x + win.w * 0.4,
        floor.y + floor.h * 0.12,
        win.w * 0.3,
        floor.h * 0.1,
        rgba(110, 150, 230, 0.16),
    );
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.85,
        floor.h * 0.3,
        rgb(120, 24, 22),
    );
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.72,
        floor.h * 0.24,
        rgb(18, 30, 70),
    );
    shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(196, 148, 60), wall.y);
}
