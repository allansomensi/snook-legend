//! Treehouse: a treehouse high in the canopy: plank walls round a great
//! trunk, rope bridges, lanterns, the forest at golden hour.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//! The roof is pitched above the usual ceiling, three sides are open on
//! the forest (a painted ring a few metres out, real trunks and boughs in
//! between), and the fourth is a plank wall with a round window.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::{
    BRASS, Lighting, add_glow, band, cell, cushion, lamp_xs, light, shaft, table_lights, walls,
};
use crate::more_halls::{both, wall_with_holes};
use crate::room::{HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect): rough planks do not.
pub const MIRROR_FADE: f32 = 0.0;

/// The top of the half-height walls and of the rope railings.
const RAIL: f32 = 1.0;
/// The height of the roof at the walls and at its ridge.
const EAVES: f32 = 2.75;
const RIDGE: f32 = 4.25;
/// How far outside the walls the painted forest stands, and the heights
/// of its foot and of its top.
const OUT: f32 = 5.5;
const DEEP: f32 = -3.0;
const CROWN: f32 = 7.0;
/// The plank texture: one tile (six boards) to 1.2 m.
const UVW: f32 = 1.0 / 1.2;
/// The great trunk, in the corner.
const TRUNK: Vec3 = vec3(-5.4, 0.0, -3.9);
/// Towards the evening sun.
const SUN: Vec3 = vec3(-0.352, 0.755, -0.553);
/// The trapdoor: (x0, x1, z0, z1).
const HOLE: (f32, f32, f32, f32) = (-4.7, -3.9, 2.65, 3.45);
/// The middle of the rope bridge, and where it lands.
const BRIDGE_X: f32 = 2.75;
const BRIDGE_END: f32 = HZ + 3.1;

const POLE: Color = Color::new(0.8, 0.62, 0.42, 1.0);
const DARK_WOOD: Color = Color::new(0.5, 0.36, 0.24, 1.0);
const ROPE: Color = Color::new(0.74, 0.62, 0.4, 1.0);
const IRON: Color = Color::new(0.14, 0.13, 0.12, 1.0);
const BARK: Color = Color::new(0.92, 0.86, 0.78, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.13, 0.11, 0.05)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.115, Color::new(1.0, 0.84, 0.55, 1.0))
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

/// A number in 0..1 that is always the same for the same thing and part.
fn rnd(i: usize, j: u32) -> f32 {
    hash(i as i32, j as i32, 4177)
}

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// The height of the underside of the roof over a point `z` across the room.
fn roof_y(z: f32) -> f32 {
    RIDGE - (RIDGE - EAVES) * z.abs() / HZ
}

/// The builders of the hall, one for each texture and finish.
#[derive(Default)]
struct Parts {
    /// Sawn and peeled wood (the plank texture).
    wood: MeshBuilder,
    /// The trunks and the boughs (the bark texture).
    bark: MeshBuilder,
    /// The underside of the roof.
    thatch: MeshBuilder,
    /// Plain colours: rope, iron, clay.
    plain: MeshBuilder,
    leaves: MeshBuilder,
    brass: MeshBuilder,
    /// Patchwork.
    cloth: MeshBuilder,
    /// What shines by itself: paper lanterns, flames, fireflies.
    glowing: MeshBuilder,
    /// See-through glass.
    glass: MeshBuilder,
    /// Halos: where, how wide, their colour.
    glows: Vec<(Vec3, f32, Color)>,
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], uv: [Vec2; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    if n.dot(out) < 0.0 {
        mb.quad([p[0], p[3], p[2], p[1]], [uv[0], uv[3], uv[2], uv[1]], color);
    } else {
        mb.quad(p, uv, color);
    }
}

/// A box from its centre and its three half axes (any way up), with the
/// grain of the plank texture running along `ax`.
fn obox(mb: &mut MeshBuilder, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, color: Color) {
    let (lx, ly, lz) = (ax.length(), ay.length(), az.length());
    // Each box starts in the middle of a board of its own.
    let seed = (c.x * 31.0 + c.y * 57.0 + c.z * 93.0).floor() as i32;
    let o = vec2((hash(seed, 0, 77) * 6.0).floor() / 6.0 + 1.0 / 12.0, hash(seed, 1, 77));
    for (n, p, q, lp, lq) in [
        (ay, ax, az, lx, lz),
        (-ay, ax, az, lx, lz),
        (az, ax, ay, lx, ly),
        (-az, ax, ay, lx, ly),
        (ax, ay, az, ly, lz),
        (-ax, ay, az, ly, lz),
    ] {
        let m = c + n;
        let corners = [m - p - q, m + p - q, m + p + q, m - p + q];
        let uv = [(-lq, -lp), (-lq, lp), (lq, lp), (lq, -lp)]
            .map(|(a, b)| vec2(o.x + a * UVW, o.y + b * UVW));
        face(mb, corners, uv, n, color);
    }
}

/// A board or a beam from `a` to `b`, `w` wide and `h` deep.
fn beam(mb: &mut MeshBuilder, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let side = if axis.y.abs() > 0.99 { Vec3::X } else { axis.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(axis);
    obox(mb, (a + b) / 2.0, (b - a) / 2.0, up * h / 2.0, side * w / 2.0, color);
}

/// A round limb through `pts` (point, radius): a pole, a rope, a bough, a
/// trunk. `u` is the span of the texture round it, `v_scale` its scale
/// along it, `gnarl` how uneven its girth is.
fn limb(
    mb: &mut MeshBuilder,
    pts: &[(Vec3, f32)],
    sides: u32,
    color: Color,
    u: (f32, f32),
    v_scale: f32,
    gnarl: f32,
) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let first = mb.len() as u16;
    let mut side = Vec3::X;
    let mut along = 0.0;
    for i in 0..n {
        let (p, r) = pts[i];
        let t = (pts[(i + 1).min(n - 1)].0 - pts[i.saturating_sub(1)].0).normalize_or_zero();
        if i == 0 {
            let reference = if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
            side = t.cross(reference).normalize_or_zero();
        } else {
            along += (p - pts[i - 1].0).length();
            side = (side - t * side.dot(t)).normalize_or_zero();
        }
        let up = t.cross(side);
        for k in 0..=sides {
            let a = k as f32 / sides as f32 * TAU;
            let d = side * a.cos() + up * a.sin();
            let lump = 1.0 + gnarl * (hash((k % sides) as i32, i as i32, 913) - 0.5);
            let uv = vec2(u.0 + (u.1 - u.0) * k as f32 / sides as f32, along * v_scale);
            mb.push(p + d * r * lump, uv, d, color);
        }
    }
    let stride = sides as u16 + 1;
    for i in 0..n as u16 - 1 {
        for k in 0..sides as u16 {
            let a = first + i * stride + k;
            let b = a + stride;
            mb.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
}

/// A peeled pole from `a` to `b` (the plank texture, along one board).
fn pole(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, sides: u32, color: Color) {
    let j = (hash((a.x * 13.0) as i32, (a.z * 17.0 + a.y * 5.0) as i32, 5) * 6.0).floor();
    limb(mb, &[(a, r), (b, r)], sides, color, ((j + 0.1) / 6.0, (j + 0.9) / 6.0), UVW, 0.0);
}

/// A plain rod or cord from `a` to `b`.
fn rod(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, sides: u32, color: Color) {
    limb(mb, &[(a, r), (b, r)], sides, color, (0.0, 0.0), 0.0, 0.0);
}

/// A rope hanging from `a` to `b`, sagging `sag` in the middle.
fn rope(mb: &mut MeshBuilder, a: Vec3, b: Vec3, sag: f32, r: f32, sides: u32, color: Color) {
    let steps = if sag.abs() < 0.005 { 1 } else { 6 };
    let pts: Vec<(Vec3, f32)> = (0..=steps)
        .map(|k| {
            let t = k as f32 / steps as f32;
            (a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t), r)
        })
        .collect();
    limb(mb, &pts, sides, color, (0.0, 0.0), 0.0, 0.0);
}

/// A ball, `squash` times as tall as it is wide.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, squash: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * PI;
            ((r - r * a.cos()) * squash, r * a.sin())
        })
        .collect();
    mb.lathe(c - Vec3::Y * r * squash, &profile, segs, color);
}

/// A ring of round rod in the plane of `u` and `v`.
fn ring(
    mb: &mut MeshBuilder,
    c: Vec3,
    (u, v): (Vec3, Vec3),
    radius: f32,
    r: f32,
    (segs, sides): (u32, u32),
    color: Color,
) {
    let pts: Vec<(Vec3, f32)> = (0..=segs)
        .map(|k| {
            let a = k as f32 / segs as f32 * TAU;
            (c + (u * a.cos() + v * a.sin()) * radius, r)
        })
        .collect();
    limb(mb, &pts, sides, color, (0.0, 0.0), 0.0, 0.0);
}

// --- Foliage -------------------------------------------------------------------

/// The green of a leaf: deep in the shade, yellow where the sun catches
/// it (`sunny` 0..1), now and then already turning gold.
fn leaf_green(sunny: f32, pick: f32) -> [f32; 3] {
    let c = mix([0.1, 0.3, 0.09], [0.6, 0.72, 0.16], sunny);
    if pick > 0.9 { mix(c, [0.95, 0.66, 0.16], 0.75) } else { mix(c, [0.24, 0.5, 0.2], pick * 0.5) }
}

/// One leaf: a pointed blade from `root`, `reach` long and `2 * half`
/// wide, shaded as the surface of a crown whose normal is `n`.
fn leaf(mb: &mut MeshBuilder, root: Vec3, reach: Vec3, half: Vec3, n: Vec3, c: [f32; 3]) {
    let col =
        |k: f32| Color::new((c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), 1.0);
    let mid = root + reach * 0.42;
    let i = [
        mb.push(root, Vec2::ZERO, n, col(0.6)),
        mb.push(mid + half, Vec2::ZERO, n, col(0.95)),
        mb.push(root + reach, Vec2::ZERO, n, col(1.2)),
        mb.push(mid - half, Vec2::ZERO, n, col(0.8)),
    ];
    mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
}

/// A spray: a twig from `at` along `dir` with leaves in pairs along it and
/// one at its tip: how long it is, how many pairs, how long a leaf.
/// `heart` is the middle of the crown it belongs to.
fn spray(
    p: &mut Parts,
    at: Vec3,
    dir: Vec3,
    (len, pairs, size): (f32, usize, f32),
    heart: Vec3,
    seed: usize,
) {
    let side = dir.cross(Vec3::Y).normalize_or_zero();
    let point = |t: f32| at + dir * len * t - Vec3::Y * 0.22 * len * t * t;
    rod(&mut p.bark, at, point(0.9), 0.01, 3, tone(BARK, 0.55));
    let mut one = |root: Vec3, d: Vec3, l: f32, j: u32| {
        let out = (root + d * l * 0.5 - heart).normalize_or_zero();
        let sunny = (out.dot(SUN) * 0.5 + 0.5) * 0.75 + 0.25 * rnd(seed, j * 5 + 1);
        let n = (Vec3::Y * 0.55 + out * 0.6 + SUN * 0.35).normalize_or_zero();
        let across = d.cross(Vec3::Y + side * (rnd(seed, j * 5 + 2) - 0.5)).normalize_or_zero();
        let c = leaf_green(sunny, rnd(seed, j * 5 + 3));
        leaf(&mut p.leaves, root, d * l, across * l * 0.27, n, c);
    };
    for k in 0..pairs {
        let t = (k as f32 + 0.6) / (pairs as f32 + 0.4);
        for (s, j) in [(1.0f32, 0u32), (-1.0, 1)] {
            let j = k as u32 * 2 + j;
            let lift = (rnd(seed, j * 5) - 0.45) * 0.5;
            let d = (dir * 0.55 + side * s * 0.85 + Vec3::Y * lift).normalize_or_zero();
            one(point(t), d, size * (1.15 - 0.35 * t) * (0.85 + 0.3 * rnd(seed, j * 5 + 4)), j);
        }
    }
    one(point(1.0), (dir - Vec3::Y * 0.3).normalize_or_zero(), size * 0.95, 99);
}

/// A bough from `from` to `to` with `sprays` sprays of leaves in layers
/// along its outer half and a tuft at its tip.
fn bough(p: &mut Parts, from: Vec3, to: Vec3, r: f32, sprays: usize, size: f32, seed: usize) {
    let len = (to - from).length();
    let mid = from.lerp(to, 0.5) + Vec3::Y * 0.1 * len;
    let curve = |t: f32| from.lerp(mid, t).lerp(mid.lerp(to, t), t);
    let pts: Vec<(Vec3, f32)> =
        (0..=4).map(|k| (curve(k as f32 / 4.0), r * (1.0 - 0.17 * k as f32))).collect();
    limb(&mut p.bark, &pts, 5, BARK, (0.0, 0.5), 0.6, 0.1);
    let dir = (to - from).normalize_or_zero();
    let side = dir.cross(Vec3::Y).normalize_or_zero();
    let heart = from.lerp(to, 0.7) - Vec3::Y * 0.12;
    for k in 0..sprays {
        let t = 0.3 + 0.7 * k as f32 / (sprays.max(2) - 1) as f32;
        let turn = if k % 2 == 0 { 1.0 } else { -1.0 };
        let yaw = turn * (0.35 + 0.95 * rnd(seed, k as u32 * 3));
        let pitch = (rnd(seed, k as u32 * 3 + 1) - 0.4) * 0.7;
        let d = (dir * yaw.cos() + side * yaw.sin() + Vec3::Y * pitch).normalize_or_zero();
        let reach = size * (1.9 + 0.9 * rnd(seed, k as u32 * 3 + 2));
        spray(p, curve(t), d, (reach, 5, size), heart, seed * 31 + k);
    }
    spray(p, to, dir, (size * 2.2, 4, size), heart, seed * 31 + 77);
}

/// A tree of the forest standing outside: a slim trunk from below the
/// floor to above the roof, leaning a little.
fn tree(p: &mut Parts, at: Vec2, r: f32, sides: u32, seed: usize) {
    let lean = vec3(rnd(seed, 0) - 0.5, 0.0, rnd(seed, 1) - 0.5) * 0.5;
    let pts: Vec<(Vec3, f32)> = (0..=4)
        .map(|k| {
            let t = k as f32 / 4.0;
            let y = DEEP - 0.2 + (CROWN - DEEP + 0.4) * t;
            (vec3(at.x, y, at.y) + lean * (t - 0.4) * (t - 0.4) * 4.0, r * (1.15 - 0.3 * t))
        })
        .collect();
    limb(&mut p.bark, &pts, sides, BARK, (0.0, 1.0), 0.5, 0.12);
}

// --- Things --------------------------------------------------------------------

/// A paper lantern hanging at `at` (its top).
fn paper_lantern(p: &mut Parts, at: Vec3, r: f32, color: Color, segs: u32, halo: bool) {
    let c = at - Vec3::Y * (r * 0.85 + 0.03);
    ball(&mut p.glowing, c, r, 0.85, segs, color);
    rod(&mut p.plain, at, at - Vec3::Y * 0.04, 0.004, 3, IRON);
    p.plain.frustum_at(c + Vec3::Y * (r * 0.78), 0.0, r * 0.4, 0.025, r * 0.3, 5, IRON);
    p.plain.frustum_at(c - Vec3::Y * (r * 0.86), 0.0, r * 0.3, 0.02, r * 0.4, 5, IRON);
    if halo {
        p.glows.push((c, r * 2.6, Color::new(color.r, color.g * 0.85, color.b * 0.6, 0.3)));
    }
}

/// A storm lantern standing at `at`: an iron foot and cap, a glass chimney
/// with a flame, a wire handle.
fn storm_lantern(p: &mut Parts, at: Vec3, segs: u32) {
    p.plain.lathe(at, &[(0.0, 0.07), (0.03, 0.07), (0.05, 0.045), (0.07, 0.045)], segs, IRON);
    p.glowing.lathe(
        at + Vec3::Y * 0.07,
        &[(0.0, 0.04), (0.05, 0.06), (0.1, 0.06), (0.15, 0.035)],
        segs,
        rgb(255, 196, 96),
    );
    p.plain.lathe(
        at + Vec3::Y * 0.22,
        &[(0.0, 0.04), (0.015, 0.06), (0.03, 0.06), (0.06, 0.02), (0.07, 0.02)],
        segs,
        IRON,
    );
    ring(&mut p.plain, at + Vec3::Y * 0.2, (Vec3::X, Vec3::Y), 0.08, 0.004, (10, 3), IRON);
    p.glows.push((at + Vec3::Y * 0.14, 0.3, Color::new(1.0, 0.7, 0.3, 0.45)));
}

/// A jar of fireflies standing at `at`.
fn firefly_jar(p: &mut Parts, at: Vec3, seed: usize) {
    let glass = Color::new(0.8, 0.95, 0.85, 0.22);
    p.glass.lathe(
        at,
        &[(0.0, 0.055), (0.012, 0.062), (0.13, 0.062), (0.15, 0.045), (0.17, 0.045)],
        10,
        glass,
    );
    p.plain.lathe(at + Vec3::Y * 0.17, &[(0.0, 0.048), (0.012, 0.048)], 8, rgb(150, 120, 70));
    for k in 0..5 {
        let c = at
            + vec3(
                (rnd(seed, k) - 0.5) * 0.07,
                0.03 + rnd(seed, k + 9) * 0.11,
                (rnd(seed, k + 18) - 0.5) * 0.07,
            );
        ball(&mut p.glowing, c, 0.008, 1.0, 4, rgb(236, 255, 130));
    }
    p.glows.push((at + Vec3::Y * 0.09, 0.2, Color::new(0.85, 1.0, 0.4, 0.5)));
}

/// A crate of boards with battens round its edges.
fn crate_box(p: &mut Parts, c: Vec3, half: f32, yaw: f32, shade: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let (x, z) = (rot * Vec3::X * half, rot * Vec3::Z * half);
    obox(&mut p.wood, c, Vec3::Y * half, x, z, tone(POLE, shade));
    let b = 0.035;
    let batten = tone(DARK_WOOD, shade * 1.1);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let edge = c + x * sx * (1.0 - b / half) + z * sz * (1.0 - b / half);
        let (bx, bz) = (x * (b / half) * 1.3, z * (b / half) * 1.3);
        obox(&mut p.wood, edge, Vec3::Y * (half + 0.004), bx, bz, batten);
    }
    for sy in [-1.0f32, 1.0] {
        for (u, v) in [(x, z), (z, x)] {
            for s in [-1.0f32, 1.0] {
                let m = c + Vec3::Y * sy * (half - b) + v * s * 1.02;
                obox(&mut p.wood, m, u, Vec3::Y * b, v * (0.02 / half), batten);
            }
        }
    }
}

/// The carved owl on the sill: `at` is under its feet, `yaw` 0 looks +Z.
fn owl(p: &mut Parts, at: Vec3, yaw: f32, segs: u32) {
    let rot = Quat::from_rotation_y(yaw);
    let wood = rgb(150, 100, 58);
    let w = &mut p.plain;
    w.lathe(
        at,
        &[
            (0.0, 0.07),
            (0.02, 0.095),
            (0.1, 0.115),
            (0.2, 0.105),
            (0.27, 0.1),
            (0.33, 0.085),
            (0.37, 0.05),
            (0.385, 0.0),
        ],
        segs,
        wood,
    );
    // The ear tufts, the brow, the eyes and the beak.
    for s in [-1.0f32, 1.0] {
        let tuft = at + rot * vec3(s * 0.062, 0.34, 0.0);
        w.lathe(tuft, &[(0.0, 0.028), (0.075, 0.0)], 5, tone(wood, 0.85));
        let eye = at + rot * vec3(s * 0.04, 0.29, 0.082);
        let n = rot * vec3(s * 0.25, 0.05, 1.0).normalize();
        disc_facing(w, eye, n, 0.034, 10, rgb(226, 190, 120));
        disc_facing(w, eye + n * 0.003, n, 0.016, 8, rgb(30, 20, 14));
        // A folded wing down each side.
        let wing = at + rot * vec3(s * 0.1, 0.15, -0.01);
        obox(
            w,
            wing,
            Vec3::Y * 0.09,
            rot * Vec3::X * 0.012,
            rot * Vec3::Z * 0.06,
            tone(wood, 0.78),
        );
    }
    let beak = at + rot * vec3(0.0, 0.265, 0.092);
    rod(w, beak, beak + rot * vec3(0.0, -0.04, 0.012), 0.012, 4, rgb(70, 50, 30));
    // Feathers cut in rows down its breast.
    for row in 0..3 {
        let c = at + Vec3::Y * (0.08 + row as f32 * 0.05);
        ring(
            w,
            c,
            (rot * Vec3::X, rot * Vec3::Z),
            0.117 - row as f32 * 0.003,
            0.006,
            (10, 3),
            tone(wood, 0.7),
        );
    }
}

/// The bird house on the trunk: `out` is the way its door faces.
fn bird_house(p: &mut Parts, at: Vec3, out: Vec3) {
    let side = Vec3::Y.cross(out).normalize_or_zero();
    let paint = rgb(196, 92, 60);
    obox(&mut p.wood, at, Vec3::Y * 0.13, side * 0.1, out * 0.09, paint);
    for s in [-1.0f32, 1.0] {
        let c = at + Vec3::Y * 0.18 + side * s * 0.065;
        let slope = (side * s * 0.1 - Vec3::Y * 0.085).normalize();
        let up = slope.cross(out).normalize() * 0.012;
        obox(&mut p.wood, c, out * 0.12, slope * 0.105, up, rgb(120, 86, 56));
    }
    disc_facing(&mut p.plain, at + out * 0.092 + Vec3::Y * 0.02, out, 0.032, 10, rgb(20, 14, 10));
    let peg = at + out * 0.09 - Vec3::Y * 0.05;
    rod(&mut p.plain, peg, peg + out * 0.07, 0.007, 4, rgb(120, 86, 56));
    obox(&mut p.wood, at - out * 0.1, Vec3::Y * 0.2, side * 0.04, out * 0.012, DARK_WOOD);
}

/// The rope railing between two posts whose feet are `a` and `b`: a hand
/// rope, a foot rope and a net between them.
fn net_rail(p: &mut Parts, a: Vec3, b: Vec3, quality: Quality) {
    let wide = (b - a).length();
    let top = |t: f32| a.lerp(b, t) + Vec3::Y * (RAIL + 0.04 - 0.06 * wide * t * (1.0 - t));
    let low = |t: f32| a.lerp(b, t) + Vec3::Y * 0.1;
    let sides = if quality >= Quality::High { 5 } else { 4 };
    rope(&mut p.plain, top(0.0), top(1.0), 0.015 * wide, 0.02, sides, ROPE);
    rope(&mut p.plain, low(0.0), low(1.0), 0.0, 0.016, sides, ROPE);
    let cord = tone(ROPE, 0.9);
    let n = ((wide / 0.24).round() as usize).max(2);
    for k in 0..n {
        let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        if quality >= Quality::High {
            rod(&mut p.plain, top(t0), low(t1), 0.006, 3, cord);
            rod(&mut p.plain, top(t1), low(t0), 0.006, 3, cord);
        } else if quality == Quality::Medium || k % 2 == 0 {
            rod(&mut p.plain, top(t0), low(t0), 0.007, 3, cord);
        }
    }
}

// --- The room ------------------------------------------------------------------

/// The frame of the house: the walls, the posts, the roof.
fn shell(p: &mut Parts, quality: Quality, cell: f32) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let sides = if detailed { 8 } else { 5 };
    let walls = walls();
    let boards = rgb(232, 214, 190);

    // The half-height plank walls at the back and on the left, with a
    // sill board on top and battens along them.
    for i in [0usize, 2] {
        let w = &walls[i];
        band(&mut p.wood, w, 0.0, w.length, 0.0, RAIL, cell, boards, UVW);
        let at = |a: f32, y: f32, out: f32| w.start + w.along * a + Vec3::Y * y + w.inward * out;
        let half = w.along * w.length / 2.0;
        let mid = w.length / 2.0;
        obox(&mut p.wood, at(mid, RAIL + 0.02, 0.05), half, Vec3::Y * 0.022, w.inward * 0.11, POLE);
        for y in [0.1, RAIL - 0.14] {
            let c = at(mid, y, 0.012);
            obox(&mut p.wood, c, half, Vec3::Y * 0.05, w.inward * 0.012, tone(DARK_WOOD, 1.1));
        }
    }
    // The plank wall on the right, to the eaves, with the round window.
    let w = &walls[3];
    let (wc, wr) = (vec3(HX, 1.72, 0.0), 0.62);
    let sq = wr + 0.1;
    let hole = [(HZ - sq, HZ + sq, wc.y - sq, wc.y + sq)];
    wall_with_holes(&mut p.wood, w, &hole, 0.0, EAVES, cell, boards, UVW);
    let segs = if detailed { 32 } else { 16 };
    for k in 0..segs {
        let corner = |k: u32, far: bool| {
            let a = k as f32 / segs as f32 * TAU;
            let d = vec3(0.0, a.sin(), a.cos());
            let reach = if far { sq / a.cos().abs().max(a.sin().abs()) } else { wr };
            wc + d * reach
        };
        let q = [corner(k, false), corner(k + 1, false), corner(k + 1, true), corner(k, true)];
        let uv = q.map(|v| vec2((v.z + HZ) * UVW, -v.y * UVW));
        face(&mut p.wood, q, uv, w.inward, boards);
    }
    // Its frame: a hoop of bent wood, a cross of glazing bars.
    let c = wc - Vec3::X * 0.02;
    ring(&mut p.wood, c, (Vec3::Z, Vec3::Y), wr, 0.05, (segs, 6), tone(DARK_WOOD, 1.15));
    for d in [Vec3::Z, Vec3::Y] {
        rod(&mut p.wood, c - d * wr, c + d * wr, 0.02, 5, tone(DARK_WOOD, 1.15));
    }
    let n = -Vec3::X;
    disc_facing(&mut p.glass, wc + Vec3::X * 0.01, n, wr, segs, Color::new(0.9, 0.95, 0.8, 0.08));
    // A skirting board and a rail along the wall.
    for (y, h) in [(0.07, 0.07), (RAIL, 0.045)] {
        let c = vec3(HX - 0.015, y, 0.0);
        obox(&mut p.wood, c, Vec3::Z * HZ, Vec3::Y * h, Vec3::X * 0.015, tone(DARK_WOOD, 1.1));
    }

    // The gables: boards from the eaves up to the ridge.
    for sx in [-1.0f32, 1.0] {
        let rows = 4;
        let cols = if detailed { 10 } else { 5 };
        for j in 0..rows {
            let y0 = EAVES + (RIDGE - EAVES) * j as f32 / rows as f32;
            let y1 = EAVES + (RIDGE - EAVES) * (j + 1) as f32 / rows as f32;
            let half = |y: f32| HZ * (RIDGE - y) / (RIDGE - EAVES);
            for k in 0..cols {
                let f = |k: u32| k as f32 / cols as f32 * 2.0 - 1.0;
                let pt = |k: u32, y: f32| vec3(sx * HX, y, f(k) * half(y));
                let q = [pt(k, y0), pt(k + 1, y0), pt(k + 1, y1), pt(k, y1)];
                let uv = q.map(|v| vec2((v.z + HZ) * UVW, -v.y * UVW));
                face(&mut p.wood, q, uv, -Vec3::X * sx, tone(boards, 0.92));
            }
        }
    }

    // The posts: one at every corner, six along the back and the front,
    // three along each side.
    let post = |p: &mut Parts, x: f32, z: f32| {
        pole(&mut p.wood, vec3(x, 0.0, z), vec3(x, EAVES, z), 0.075, sides, POLE);
    };
    for k in 0..=6 {
        let x = -HX + 0.04 + (2.0 * HX - 0.08) * k as f32 / 6.0;
        for sz in [-1.0f32, 1.0] {
            post(p, x, sz * (HZ - 0.04));
            // Knee braces up to the plate.
            if medium && k > 0 && k < 6 {
                for s in [-1.0f32, 1.0] {
                    let a = vec3(x, EAVES - 0.55, sz * (HZ - 0.04));
                    let b = vec3(x + s * 0.5, EAVES - 0.07, sz * (HZ - 0.04));
                    pole(&mut p.wood, a, b, 0.038, 5, tone(POLE, 0.92));
                }
            }
        }
    }
    for z in [-2.0f32, 0.0, 2.0] {
        post(p, -HX + 0.04, z);
    }
    for z in [-2.4f32, 2.4] {
        post(p, HX - 0.04, z);
    }
    // The plates on the posts, and the beam the front edge of the floor
    // rests on.
    for sz in [-1.0f32, 1.0] {
        let z = sz * (HZ - 0.04);
        pole(&mut p.wood, vec3(-HX, EAVES, z), vec3(HX, EAVES, z), 0.085, sides, POLE);
    }
    for sx in [-1.0f32, 1.0] {
        let x = sx * (HX - 0.04);
        pole(&mut p.wood, vec3(x, EAVES, -HZ), vec3(x, EAVES, HZ), 0.085, sides, POLE);
    }
    beam(&mut p.wood, vec3(-HX, 0.03, HZ - 0.05), vec3(HX, 0.03, HZ - 0.05), 0.1, 0.06, DARK_WOOD);
    // The rope railing along the front, open where the bridge leaves.
    for k in 0..6 {
        let x = |k: usize| -HX + 0.04 + (2.0 * HX - 0.08) * k as f32 / 6.0;
        let z = HZ - 0.04;
        let (a, b) = (vec3(x(k), 0.0, z), vec3(x(k + 1), 0.0, z));
        if a.x < BRIDGE_X && b.x > BRIDGE_X {
            net_rail(p, a, vec3(BRIDGE_X - 0.56, 0.0, z), quality);
            net_rail(p, vec3(BRIDGE_X + 0.56, 0.0, z), b, quality);
        } else {
            net_rail(p, a, b, quality);
        }
    }

    // The roof: thatch on rafters of round poles, two purlins a side, the
    // ridge pole.
    let over = 0.55;
    let eave_y = roof_y(HZ + over);
    for sz in [-1.0f32, 1.0] {
        let origin = vec3(-HX - 0.3, eave_y, sz * (HZ + over));
        let up = vec3(0.0, RIDGE - eave_y, -sz * (HZ + over));
        let along = Vec3::X * (2.0 * HX + 0.6);
        let (nu, nv) = ((up.length() / cell).ceil() as u32, (along.length() / cell).ceil() as u32);
        let first = p.thatch.len();
        if sz > 0.0 {
            p.thatch.grid(origin, up, along, nu, nv, WHITE, 1.0 / 1.6);
        } else {
            p.thatch.grid(origin + along, up, -along, nu, nv, WHITE, 1.0 / 1.6);
        }
        // Lit as the underside it is.
        for v in &mut p.thatch.vertices[first..] {
            if v.normal.y > 0.0 {
                v.normal = -v.normal;
            }
        }
        let step = if medium { 1 } else { 2 };
        for k in (0..=12).step_by(step) {
            let x = -HX + 0.04 + (2.0 * HX - 0.08) * k as f32 / 12.0;
            let a = vec3(x, roof_y(HZ + over * 0.8) - 0.055, sz * (HZ + over * 0.8));
            let b = vec3(x, RIDGE - 0.07, sz * 0.03);
            pole(&mut p.wood, a, b, 0.045, if detailed { 6 } else { 4 }, tone(POLE, 0.95));
        }
        for f in [1.0f32 / 3.0, 2.0 / 3.0] {
            let z = sz * HZ * f;
            let y = roof_y(z) - 0.14;
            pole(&mut p.wood, vec3(-HX, y, z), vec3(HX, y, z), 0.05, 5, tone(POLE, 0.88));
        }
    }
    let y = RIDGE - 0.15;
    pole(&mut p.wood, vec3(-HX, y, 0.0), vec3(HX, y, 0.0), 0.075, sides, tone(POLE, 0.9));

    // Four trusses: a tie beam from plate to plate, a king post, two struts.
    for x in [-3.6f32, -1.8, 1.8, 3.6] {
        let tie = EAVES + 0.14;
        pole(&mut p.wood, vec3(x, tie, -HZ), vec3(x, tie, HZ), 0.075, sides, POLE);
        pole(&mut p.wood, vec3(x, tie, 0.0), vec3(x, RIDGE - 0.2, 0.0), 0.05, 5, POLE);
        if medium {
            for sz in [-1.0f32, 1.0] {
                let b = vec3(x, roof_y(1.9) - 0.1, sz * 1.9);
                pole(&mut p.wood, vec3(x, tie + 0.05, sz * 0.1), b, 0.04, 5, tone(POLE, 0.92));
            }
            // Lashed with rope where they cross.
            for z in [-HZ + 0.06, 0.0, HZ - 0.06] {
                let c = vec3(x, tie, z);
                ring(&mut p.plain, c, (Vec3::X, Vec3::Y), 0.082, 0.012, (8, 3), ROPE);
            }
        }
    }
    // The pole the lamp hangs from, lying on the two middle ties.
    let y = EAVES + 0.26;
    pole(&mut p.wood, vec3(-2.1, y, 0.0), vec3(2.1, y, 0.0), 0.05, 6, tone(POLE, 0.95));
}

/// The great trunk in the corner, its boughs under the roof, and the
/// trees of the forest standing round the house.
fn trees(p: &mut Parts, quality: Quality) {
    let detailed = quality >= Quality::High;
    let medium = quality >= Quality::Medium;
    let sides = if detailed { 20 } else { 12 };
    let pts: Vec<(Vec3, f32)> = (0..=18)
        .map(|k| {
            let y = DEEP - 0.2 + k as f32 * 0.45;
            let sway = vec3((y * 0.9).sin() * 0.04, 0.0, (y * 0.7).cos() * 0.04);
            (TRUNK + Vec3::Y * y + sway, 1.02 - 0.012 * k as f32)
        })
        .collect();
    limb(&mut p.bark, &pts, sides, BARK, (0.0, 3.0), 1.0 / 3.2, 0.1);
    // A rope wound round it, at hand height.
    if medium {
        for k in 0..4 {
            let c = TRUNK + Vec3::Y * (1.2 + k as f32 * 0.035);
            ring(&mut p.plain, c, (Vec3::X, Vec3::Z), 1.0, 0.018, (sides, 4), ROPE);
        }
    }

    let n = if detailed {
        8
    } else if medium {
        5
    } else {
        3
    };
    let leafy = if detailed { 0.23 } else { 0.28 };
    // The great boughs: one along the back under the roof, one along the
    // left side, one out over the forest.
    let great = |p: &mut Parts, pts: &[(Vec3, f32)]| {
        limb(&mut p.bark, pts, if detailed { 9 } else { 6 }, BARK, (0.0, 1.0), 0.5, 0.12);
    };
    let back = [
        (TRUNK + vec3(0.7, 2.3, 0.45), 0.2),
        (vec3(-3.3, 2.96, -2.8), 0.16),
        (vec3(-1.9, 3.12, -2.4), 0.13),
        (vec3(-0.4, 3.3, -1.95), 0.1),
        (vec3(0.9, 3.45, -1.6), 0.06),
    ];
    great(p, &back);
    bough(p, back[2].0, vec3(-1.5, 2.8, -3.4), 0.05, n, leafy, 11);
    bough(p, back[3].0, vec3(0.3, 3.0, -2.9), 0.045, n, leafy, 12);
    bough(p, back[4].0, vec3(2.0, 3.3, -2.3), 0.04, n, leafy, 13);
    bough(p, back[1].0, vec3(-2.9, 2.65, -3.7), 0.045, n, leafy, 14);
    let left = [
        (TRUNK + vec3(0.3, 2.4, 0.8), 0.19),
        (vec3(-5.0, 2.85, -1.5), 0.15),
        (vec3(-4.95, 2.96, 0.2), 0.11),
        (vec3(-5.0, 3.0, 1.7), 0.07),
    ];
    great(p, &left);
    bough(p, left[1].0, vec3(-4.3, 3.05, -0.7), 0.045, n, leafy, 21);
    bough(p, left[2].0, vec3(-4.3, 3.2, 1.2), 0.04, n, leafy, 22);
    bough(p, left[3].0, vec3(-5.1, 2.8, 2.9), 0.04, n, leafy, 23);
    let outer = [
        (TRUNK + vec3(0.9, 1.6, -0.3), 0.2),
        (vec3(-3.4, 2.0, -4.7), 0.14),
        (vec3(-2.2, 2.3, -5.4), 0.09),
    ];
    great(p, &outer);
    bough(p, outer[1].0, vec3(-2.6, 1.75, -4.75), 0.045, n, leafy * 1.1, 31);
    bough(p, outer[2].0, vec3(-0.9, 2.45, -5.5), 0.04, n, leafy * 1.1, 32);
    bough(p, outer[2].0, vec3(-2.6, 2.9, -6.4), 0.04, n, leafy * 1.1, 33);

    // The forest: (where, girth), then the boughs that cross the openings
    // (from which tree, towards where).
    let stand = [
        (vec2(-1.7, -7.2), 0.2),
        (vec2(4.4, -5.9), 0.27),
        (vec2(1.4, -8.6), 0.17),
        (vec2(-2.9, 6.5), 0.25),
        (vec2(-6.0, 5.6), 0.28),
        (vec2(6.4, 5.4), 0.24),
        (vec2(-8.0, 0.8), 0.28),
        (vec2(-7.2, 3.3), 0.18),
        (vec2(7.4, 0.9), 0.24),
        (vec2(-8.6, -2.2), 0.2),
        (vec2(0.6, 8.0), 0.18),
    ];
    for (k, (at, r)) in stand.iter().enumerate() {
        if medium || k % 2 == 0 {
            tree(p, *at, *r, if detailed { 8 } else { 6 }, 40 + k);
        }
    }
    let crossing = [
        (0usize, 2.4, vec3(-0.2, 2.75, -5.6)),
        (1, 2.9, vec3(3.3, 2.6, -4.8)),
        (1, 1.6, vec3(5.6, 1.9, -4.9)),
        (1, 2.2, vec3(2.6, 1.7, -6.6)),
        (2, 2.0, vec3(2.9, 2.5, -7.9)),
        (3, 2.2, vec3(-1.5, 2.5, 5.2)),
        (3, 0.9, vec3(-4.0, 1.3, 5.6)),
        (3, 3.0, vec3(-3.9, 2.7, 4.9)),
        (4, 1.9, vec3(-5.0, 2.3, 4.7)),
        (5, 2.3, vec3(5.2, 2.6, 4.9)),
        (5, 1.2, vec3(4.9, 0.9, 5.6)),
        (6, 2.0, vec3(-6.6, 2.4, 0.9)),
        (6, 1.3, vec3(-6.8, 1.5, -0.6)),
        (7, 2.5, vec3(-6.2, 2.6, 2.6)),
        (8, 1.9, vec3(6.5, 2.0, 0.2)),
        (9, 2.4, vec3(-7.0, 2.7, -1.8)),
        (10, 1.7, vec3(1.3, 2.3, 6.7)),
        (10, 2.9, vec3(0.2, 3.0, 6.3)),
    ];
    for (k, (from, y, to)) in crossing.iter().enumerate() {
        if !medium && (from % 2 == 1 || k % 2 == 1) {
            continue;
        }
        let (at, r) = stand[*from];
        let root = vec3(at.x, *y, at.y);
        bough(p, root, *to, r * 0.3, n, leafy * 1.15, 60 + k);
    }
}

/// The rope bridge to the next tree, and the little hut on its platform.
fn bridge(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let (z0, z1) = (HZ + 0.02, BRIDGE_END);
    let half = 0.5;
    let deck = |t: f32| vec3(BRIDGE_X, -0.02 - 0.3 * 4.0 * t * (1.0 - t), z0 + (z1 - z0) * t);
    // Two posts at its head, with the railing's ropes tied to them.
    for s in [-1.0f32, 1.0] {
        let x = BRIDGE_X + s * (half + 0.06);
        pole(&mut p.wood, vec3(x, 0.0, HZ - 0.04), vec3(x, 1.2, HZ - 0.04), 0.06, 6, POLE);
        ball(&mut p.plain, vec3(x, 1.22, HZ - 0.04), 0.07, 0.8, 6, tone(POLE, 0.9));
    }
    let planks = 15;
    for k in 0..planks {
        let c = deck((k as f32 + 0.5) / planks as f32);
        let tilt = (rnd(200 + k, 0) - 0.5) * 0.05;
        let ax = vec3(half + 0.04, tilt, 0.0);
        let shade = 0.8 + 0.3 * rnd(200 + k, 1);
        obox(&mut p.wood, c, ax, Vec3::Y * 0.016, Vec3::Z * 0.085, tone(POLE, shade));
    }
    let steps = 8;
    for s in [-1.0f32, 1.0] {
        let x = Vec3::X * s * half;
        let hand = |t: f32| deck(t) + x + Vec3::Y * (0.98 + 0.22 * (2.0 * t - 1.0).powi(2));
        for k in 0..steps {
            let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
            rod(&mut p.plain, deck(t0) + x * 1.04, deck(t1) + x * 1.04, 0.022, 4, ROPE);
            rod(&mut p.plain, hand(t0), hand(t1), 0.02, 4, ROPE);
            if medium && k > 0 {
                rod(&mut p.plain, hand(t0), deck(t0) + x * 1.04, 0.008, 3, tone(ROPE, 0.9));
            }
            if detailed {
                let tm = (t0 + t1) / 2.0;
                rod(&mut p.plain, hand(tm), deck(tm) + x * 1.04, 0.008, 3, tone(ROPE, 0.9));
            }
        }
    }

    // The tree at the far end, the round deck about it and the hut.
    let at = vec3(BRIDGE_X, 0.0, BRIDGE_END + 1.0);
    let segs = if detailed { 16 } else { 10 };
    tree(p, vec2(at.x, at.z + 0.25), 0.34, if detailed { 10 } else { 6 }, 91);
    p.wood.lathe(at - Vec3::Y * 0.14, &[(0.0, 1.0), (0.12, 1.05)], segs, tone(POLE, 0.85));
    let hut = at + vec3(0.0, 0.0, 0.3);
    let wall = rgb(206, 170, 126);
    obox(&mut p.wood, hut + Vec3::Y * 0.65, Vec3::Y * 0.65, Vec3::X * 0.62, Vec3::Z * 0.45, wall);
    // Its door, its lit window and its roof of thatch.
    let front = hut.z - 0.455;
    let door = [
        vec3(hut.x - 0.5, 0.0, front),
        vec3(hut.x - 0.08, 0.0, front),
        vec3(hut.x - 0.08, 0.95, front),
        vec3(hut.x - 0.5, 0.95, front),
    ];
    face(&mut p.plain, door, [Vec2::ZERO; 4], -Vec3::Z, rgb(60, 36, 22));
    let win = vec3(hut.x + 0.28, 0.78, front);
    let pane = [
        win + vec3(-0.17, -0.17, 0.0),
        win + vec3(0.17, -0.17, 0.0),
        win + vec3(0.17, 0.17, 0.0),
        win + vec3(-0.17, 0.17, 0.0),
    ];
    face(&mut p.glowing, pane, [Vec2::ZERO; 4], -Vec3::Z, rgb(255, 206, 110));
    for d in [Vec3::X, Vec3::Y] {
        let c = win - Vec3::Z * 0.004;
        rod(&mut p.plain, c - d * 0.17, c + d * 0.17, 0.012, 4, rgb(70, 44, 26));
    }
    p.glows.push((win - Vec3::Z * 0.05, 0.5, Color::new(1.0, 0.75, 0.35, 0.4)));
    p.thatch.lathe(
        hut + Vec3::Y * 1.22,
        &[(0.0, 0.98), (0.06, 0.95), (0.55, 0.3), (0.72, 0.0)],
        segs,
        rgb(220, 200, 170),
    );
    if medium {
        // A rail of rope on posts round the deck, and a lantern by the door.
        for k in 0..6 {
            let a = PI * (0.13 + k as f32 * 0.148) + PI;
            let foot = at + vec3(a.cos(), 0.0, a.sin()) * 0.98;
            if (foot.x - BRIDGE_X).abs() < 0.5 {
                continue;
            }
            pole(&mut p.wood, foot, foot + Vec3::Y * 0.85, 0.035, 5, POLE);
        }
        paper_lantern(p, vec3(hut.x - 0.7, 1.25, front - 0.08), 0.085, rgb(255, 170, 80), 8, true);
    }
}

/// What stands, hangs and lies about the house.
fn props(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 16 } else { 10 };

    // The trapdoor in the corner: a frame of boards round the hole, the lid
    // standing open, a rope ladder going down into the leaves.
    let (x0, x1, z0, z1) = HOLE;
    let (hx, hz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let dark = tone(DARK_WOOD, 0.8);
    for (c, half) in [
        (vec3(hx, 0.0, z0 - 0.04), vec3(0.48, 0.0, 0.04)),
        (vec3(hx, 0.0, z1 + 0.04), vec3(0.48, 0.0, 0.04)),
        (vec3(x0 - 0.04, 0.0, hz), vec3(0.04, 0.0, 0.4)),
        (vec3(x1 + 0.04, 0.0, hz), vec3(0.04, 0.0, 0.4)),
    ] {
        let long = if half.x > half.z { Vec3::X * half.x } else { Vec3::Z * half.z };
        let short = if half.x > half.z { Vec3::Z * half.z } else { Vec3::X * half.x };
        obox(&mut p.wood, c - Vec3::Y * 0.1, long, Vec3::Y * 0.125, short, dark);
    }
    let up = vec3(-0.3, 0.95, 0.0).normalize();
    let lid = vec3(x0 - 0.05, 0.03, hz) + up * 0.42;
    let thick = up.cross(Vec3::Z).normalize();
    obox(&mut p.wood, lid, Vec3::Z * 0.42, up * 0.42, thick * 0.02, POLE);
    for s in [-1.0f32, 1.0] {
        let c = lid + up * s * 0.28 - thick * 0.03;
        obox(&mut p.wood, c, Vec3::Z * 0.4, up * 0.045, thick * 0.012, dark);
    }
    ring(&mut p.plain, lid + up * 0.3 - thick * 0.05, (Vec3::Z, up), 0.05, 0.008, (8, 3), IRON);
    for s in [-1.0f32, 1.0] {
        let top = vec3(hx + s * 0.2, 0.02, z1 - 0.03);
        let foot = vec3(hx + s * 0.2, DEEP + 0.3, z1 - 0.25);
        rod(&mut p.plain, top + vec3(0.0, 0.03, 0.12), top, 0.016, 4, ROPE);
        rod(&mut p.plain, top, foot, 0.016, 4, ROPE);
    }
    for k in 0..9 {
        let t = (k as f32 + 0.6) / 9.5;
        let c = vec3(hx, 0.02, z1 - 0.03).lerp(vec3(hx, DEEP + 0.3, z1 - 0.25), t);
        pole(&mut p.wood, c - Vec3::X * 0.24, c + Vec3::X * 0.24, 0.016, 4, POLE);
    }

    // The hammock along the left side, slung from the trunk to a post.
    let (ha, hb) = (vec3(-5.0, 1.55, -2.95), vec3(-5.36, 1.55, 2.0));
    let (ns, nt) = (if detailed { 14 } else { 8 }, if detailed { 6 } else { 4 });
    let sling = |s: f32, t: f32| {
        let s2 = 0.14 + 0.72 * s;
        let c = ha.lerp(hb, s2) - Vec3::Y * 0.78 * (s2 * PI).sin().powf(0.8);
        let wide = 0.1 + 0.3 * (s * PI).sin().powf(0.5);
        c + vec3(t * wide * 0.92, t * t * wide * 0.55, 0.0)
    };
    let stripes = [rgb(226, 206, 160), rgb(196, 84, 56), rgb(226, 206, 160), rgb(60, 130, 124)];
    for i in 0..ns {
        for j in 0..nt {
            let (s0, s1) = (i as f32 / ns as f32, (i + 1) as f32 / ns as f32);
            let (t0, t1) =
                (j as f32 / nt as f32 * 2.0 - 1.0, (j + 1) as f32 / nt as f32 * 2.0 - 1.0);
            let q = [sling(s0, t0), sling(s1, t0), sling(s1, t1), sling(s0, t1)];
            face(&mut p.plain, q, [Vec2::ZERO; 4], Vec3::Y, stripes[i % 4]);
        }
    }
    for (end, s) in [(ha, 0.0f32), (hb, 1.0)] {
        for j in 0..=nt {
            let t = j as f32 / nt as f32 * 2.0 - 1.0;
            rod(&mut p.plain, end, sling(s, t), 0.006, 3, ROPE);
        }
        ring(&mut p.plain, end, (Vec3::X, Vec3::Y), 0.03, 0.007, (8, 3), IRON);
    }
    pole(&mut p.wood, sling(0.0, -1.0), sling(0.0, 1.0), 0.014, 4, POLE);
    pole(&mut p.wood, sling(1.0, -1.0), sling(1.0, 1.0), 0.014, 4, POLE);
    // A pillow in it.
    let pil = sling(0.82, 0.0) + Vec3::Y * 0.09;
    obox(&mut p.cloth, pil, Vec3::X * 0.2, Vec3::Y * 0.06, Vec3::Z * 0.15, WHITE);

    // The bird house on the trunk, facing the room.
    let out = vec3(0.75, 0.0, 0.66).normalize();
    bird_house(p, TRUNK + Vec3::Y * 2.0 + out * 1.1, out);

    // The telescope at the front railing: brass, on a tripod.
    let apex = vec3(-1.15, 1.22, HZ - 0.55);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        let foot = vec3(apex.x + a.cos() * 0.34, 0.0, apex.z + a.sin() * 0.34);
        pole(&mut p.wood, apex - Vec3::Y * 0.04, foot, 0.02, 5, DARK_WOOD);
    }
    ball(&mut p.brass, apex, 0.04, 1.0, 8, rgb(214, 170, 84));
    let aim = vec3(0.22, 0.2, 1.0).normalize();
    let brass = rgb(226, 180, 90);
    let tube = [
        (apex + Vec3::Y * 0.06 - aim * 0.42, 0.02),
        (apex + Vec3::Y * 0.06 - aim * 0.38, 0.028),
        (apex + Vec3::Y * 0.06 - aim * 0.15, 0.028),
        (apex + Vec3::Y * 0.06 - aim * 0.15, 0.04),
        (apex + Vec3::Y * 0.06 + aim * 0.38, 0.046),
        (apex + Vec3::Y * 0.06 + aim * 0.38, 0.054),
        (apex + Vec3::Y * 0.06 + aim * 0.46, 0.054),
    ];
    limb(&mut p.brass, &tube, segs.min(12), brass, (0.0, 0.0), 0.0, 0.0);
    disc_facing(&mut p.plain, tube[6].0 - aim * 0.01, aim, 0.05, 10, rgb(40, 60, 70));
    disc_facing(&mut p.plain, tube[0].0 + aim * 0.002, -aim, 0.02, 8, rgb(20, 20, 24));

    // The bench under the round window: a chest of boards, a patchwork
    // seat, cushions against the wall.
    let bx = HX - 0.34;
    obox(&mut p.wood, vec3(bx, 0.2, 0.0), Vec3::Z * 1.3, Vec3::Y * 0.2, Vec3::X * 0.3, DARK_WOOD);
    cushion(&mut p.cloth, vec3(bx - 0.01, 0.47, 0.0), vec3(0.6, 0.13, 2.56), 0.0, WHITE);
    for (k, z) in [-1.0f32, -0.48, 0.1, 0.62, 1.05].into_iter().enumerate() {
        if !medium && k % 2 == 1 {
            continue;
        }
        let lean = vec3(0.34, 0.94, (rnd(300 + k, 0) - 0.5) * 0.3).normalize();
        let wide = lean.cross(Vec3::X).normalize();
        let c = vec3(HX - 0.17, 0.74, z);
        let size = 0.17 + 0.04 * rnd(300 + k, 1);
        let shade = tone(WHITE, 0.82 + 0.18 * rnd(300 + k, 2));
        obox(&mut p.cloth, c, lean * size, wide * size, lean.cross(wide) * 0.055, shade);
    }

    // Shelves either side of the window: jars, pots, books lying flat.
    for (side, sz) in [-1.0f32, 1.0].into_iter().enumerate() {
        for (row, y) in [1.42f32, 1.92].into_iter().enumerate() {
            let c = vec3(HX - 0.12, y, sz * 2.0);
            obox(&mut p.wood, c, Vec3::Z * 0.52, Vec3::Y * 0.016, Vec3::X * 0.12, POLE);
            for s in [-1.0f32, 1.0] {
                let a = c + vec3(0.1, -0.02, s * 0.42);
                pole(&mut p.wood, a, a + vec3(-0.18, 0.0, 0.0), 0.014, 4, DARK_WOOD);
                pole(
                    &mut p.wood,
                    a + vec3(0.0, -0.2, 0.0),
                    a + vec3(-0.18, 0.0, 0.0),
                    0.012,
                    4,
                    DARK_WOOD,
                );
            }
            if !medium {
                continue;
            }
            let top = c + Vec3::Y * 0.016;
            match (side, row) {
                (0, 0) => {
                    // Books lying in a pile, and a pot.
                    for (k, col) in [rgb(140, 50, 40), rgb(50, 90, 80), rgb(190, 150, 70)]
                        .into_iter()
                        .enumerate()
                    {
                        let b = top + vec3(0.0, 0.02 + k as f32 * 0.04, 0.2 - k as f32 * 0.015);
                        let turn = Quat::from_rotation_y(k as f32 * 0.25);
                        obox(
                            &mut p.plain,
                            b,
                            turn * Vec3::Z * 0.11,
                            Vec3::Y * 0.018,
                            turn * Vec3::X * 0.08,
                            col,
                        );
                    }
                    p.plain.lathe(
                        top + Vec3::Z * -0.25,
                        &[(0.0, 0.05), (0.1, 0.075), (0.12, 0.08)],
                        segs,
                        rgb(176, 96, 60),
                    );
                    let heart = top + vec3(0.0, 0.22, -0.25);
                    for k in 0..5 {
                        let a = k as f32 / 5.0 * TAU;
                        let d = vec3(a.cos() * 0.6, 0.8, a.sin() * 0.6).normalize();
                        spray(p, top + vec3(0.0, 0.1, -0.25), d, (0.26, 2, 0.1), heart, 400 + k);
                    }
                }
                (0, 1) => {
                    firefly_jar(p, top + Vec3::Z * 0.25, 410);
                    firefly_jar(p, top + Vec3::Z * -0.05, 411);
                }
                (1, 0) => {
                    firefly_jar(p, top + Vec3::Z * -0.3, 412);
                    storm_lantern(p, top + Vec3::Z * 0.2, segs.min(10));
                }
                _ => {
                    // A coil of rope and a clay jug.
                    for k in 0..4 {
                        let c = top + vec3(0.0, 0.02 + k as f32 * 0.032, 0.22);
                        ring(&mut p.plain, c, (Vec3::X, Vec3::Z), 0.085, 0.017, (12, 4), ROPE);
                    }
                    p.plain.lathe(
                        top + Vec3::Z * -0.2,
                        &[(0.0, 0.05), (0.04, 0.085), (0.12, 0.09), (0.18, 0.04), (0.23, 0.045)],
                        segs,
                        rgb(150, 110, 80),
                    );
                }
            }
        }
    }

    // Crates in the back corner on the right, a storm lantern on them.
    crate_box(p, vec3(4.8, 0.27, -3.3), 0.27, 0.1, 1.0);
    crate_box(p, vec3(4.12, 0.2, -3.42), 0.2, -0.2, 0.9);
    if medium {
        crate_box(p, vec3(4.84, 0.74, -3.34), 0.2, 0.5, 1.08);
        storm_lantern(p, vec3(4.12, 0.4, -3.42), segs.min(10));
    }
    // A barrel in the front corner with a bush in a pot on it, a straw hat
    // on a peg above.
    let at = vec3(4.85, 0.0, 3.3);
    let first = p.wood.len();
    p.wood.lathe(
        at,
        &[(0.0, 0.25), (0.18, 0.3), (0.38, 0.32), (0.58, 0.3), (0.76, 0.25)],
        segs,
        tone(POLE, 0.9),
    );
    for v in &mut p.wood.vertices[first..] {
        v.uv = vec2(v.uv.x * 2.0, v.uv.y * UVW);
    }
    for y in [0.1, 0.38, 0.66] {
        let r = 0.3 - (y - 0.38f32).abs() * 0.14;
        ring(&mut p.plain, at + Vec3::Y * y, (Vec3::X, Vec3::Z), r + 0.012, 0.012, (segs, 4), IRON);
    }
    let pot = at + Vec3::Y * 0.76;
    p.plain.lathe(pot, &[(0.0, 0.1), (0.16, 0.15), (0.19, 0.16)], segs, rgb(176, 96, 60));
    let heart = pot + Vec3::Y * 0.45;
    let sprigs = if detailed { 9 } else { 5 };
    for k in 0..sprigs {
        let a = k as f32 / sprigs as f32 * TAU;
        let rise = 0.6 + 0.9 * rnd(430, k as u32);
        let d = vec3(a.cos(), rise, a.sin()).normalize();
        spray(p, pot + Vec3::Y * 0.17, d, (0.5, 3, 0.15), heart, 431 + k);
    }
    if medium {
        let peg = vec3(HX - 0.01, 1.75, 3.25);
        rod(&mut p.plain, peg, peg - Vec3::X * 0.1, 0.012, 5, DARK_WOOD);
        let hat = peg + vec3(-0.07, -0.12, 0.0);
        let straw = rgb(226, 196, 120);
        let n = -Vec3::X;
        disc_facing(&mut p.plain, hat, n, 0.24, segs, straw);
        ball(&mut p.plain, hat + n * 0.02, 0.11, 1.0, 8, tone(straw, 0.92));
        ring(
            &mut p.plain,
            hat + n * 0.03,
            (Vec3::Z, Vec3::Y),
            0.105,
            0.012,
            (12, 3),
            rgb(160, 60, 44),
        );
    }

    // A paper kite hung on the gable over the window, its tail of bows
    // trailing down beside it.
    if medium {
        let c = vec3(HX - 0.035, 3.42, 0.0);
        let tips = [
            vec3(0.0, 0.44, 0.0),
            vec3(0.0, 0.0, 0.36),
            vec3(0.0, -0.62, 0.0),
            vec3(0.0, 0.0, -0.36),
        ];
        let paint = [rgb(214, 70, 50), rgb(244, 190, 70), rgb(50, 140, 134), rgb(240, 226, 190)];
        for k in 0..4 {
            let (a, b) = (c + tips[k], c + tips[(k + 1) % 4]);
            let i = [a, b, c].map(|q| p.plain.push(q, Vec2::ZERO, -Vec3::X, paint[k]));
            p.plain.indices.extend_from_slice(&i);
        }
        let stick = rgb(120, 86, 56);
        rod(
            &mut p.plain,
            c + tips[0] - Vec3::X * 0.008,
            c + tips[2] - Vec3::X * 0.008,
            0.006,
            3,
            stick,
        );
        rod(
            &mut p.plain,
            c + tips[1] - Vec3::X * 0.008,
            c + tips[3] - Vec3::X * 0.008,
            0.006,
            3,
            stick,
        );
        let tail = |t: f32| c + vec3(0.0, -0.62 - 0.62 * t, 0.95 * t + 0.12 * (t * 9.0).sin());
        for k in 0..8 {
            let (t0, t1) = (k as f32 / 8.0, (k + 1) as f32 / 8.0);
            rod(&mut p.plain, tail(t0), tail(t1), 0.004, 3, rgb(230, 220, 190));
            if k % 2 == 1 {
                let at = tail(t1) - Vec3::X * 0.006;
                for s in [-1.0f32, 1.0] {
                    let i = [at, at + vec3(0.0, 0.05, s * 0.07), at + vec3(0.0, -0.05, s * 0.07)]
                        .map(|q| p.plain.push(q, Vec2::ZERO, -Vec3::X, paint[(k / 2) % 3]));
                    p.plain.indices.extend_from_slice(&i);
                }
            }
        }
    }

    // On the sill of the back wall: the carved owl, jars of fireflies, pots.
    let sill = |x: f32| vec3(x, RAIL + 0.042, -HZ + 0.09);
    owl(p, sill(0.95), 0.25, segs);
    if medium {
        firefly_jar(p, sill(-2.6), 420);
        firefly_jar(p, sill(3.1), 421);
    }
    if detailed {
        firefly_jar(p, sill(-2.38), 422);
        firefly_jar(p, vec3(-HX + 0.09, RAIL + 0.042, 0.6), 423);
    }
    for (k, x) in [-0.75f32, 4.5].into_iter().enumerate() {
        let at = sill(x);
        p.plain.lathe(at, &[(0.0, 0.06), (0.11, 0.085), (0.13, 0.09)], segs, rgb(176, 96, 60));
        let heart = at + Vec3::Y * 0.3;
        for j in 0..if medium { 6 } else { 4 } {
            let a = j as f32 / 6.0 * TAU + k as f32;
            let d = vec3(a.cos(), 0.9, a.sin()).normalize();
            spray(p, at + Vec3::Y * 0.11, d, (0.3, 2, 0.11), heart, 440 + k * 9 + j);
        }
    }

    // The bucket on a pulley outside the back wall, its rope made fast to
    // a post.
    let hang = vec3(2.75, 2.42, -HZ - 0.42);
    obox(&mut p.wood, hang + Vec3::Y * 0.1, Vec3::Y * 0.1, Vec3::X * 0.035, Vec3::Z * 0.06, POLE);
    let first = p.plain.len();
    p.plain.lathe(
        Vec3::ZERO,
        &[(-0.02, 0.0), (-0.02, 0.085), (0.02, 0.085), (0.02, 0.0)],
        12,
        IRON,
    );
    for v in &mut p.plain.vertices[first..] {
        // Turned on its side: the wheel's axle lies along X.
        let (q, n) = (v.position, v.normal);
        v.position = hang + vec3(q.y, q.x, q.z);
        v.normal = vec4(n.y, n.x, n.z, 0.0);
    }
    let pail = hang + vec3(0.0, -1.0, 0.085);
    rod(&mut p.plain, hang + vec3(0.0, 0.0, 0.085), pail, 0.01, 4, ROPE);
    rope(&mut p.plain, hang - Vec3::Z * 0.085, vec3(1.87, 1.25, -HZ + 0.02), 0.1, 0.01, 4, ROPE);
    let tin = rgb(150, 150, 140);
    let foot = pail - Vec3::Y * 0.42;
    p.plain.frustum_at(foot, 0.0, 0.1, 0.26, 0.135, segs, tin);
    p.plain.disc(foot + Vec3::Y * 0.2, 0.125, segs, rgb(60, 80, 90));
    ring(&mut p.plain, foot + Vec3::Y * 0.26, (Vec3::X, Vec3::Z), 0.136, 0.008, (segs, 3), IRON);
    let bail: Vec<(Vec3, f32)> = (0..=8)
        .map(|k| {
            let a = k as f32 / 8.0 * PI;
            (foot + vec3(a.cos() * 0.135, 0.26 + a.sin() * 0.16, 0.0), 0.006)
        })
        .collect();
    limb(&mut p.plain, &bail, 3, IRON, (0.0, 0.0), 0.0, 0.0);

    // Strings of paper lanterns under the plates, from post to post.
    let paper = [
        rgb(255, 196, 96),
        rgb(255, 140, 74),
        rgb(252, 226, 160),
        rgb(238, 104, 80),
        rgb(196, 226, 132),
    ];
    let per_bay = if detailed {
        4
    } else if medium {
        3
    } else {
        2
    };
    let seg = if detailed { 10 } else { 6 };
    let mut hung = 0;
    for sz in [-1.0f32, 1.0] {
        for k in 0..6 {
            // (The great bough fills the first bay at the back.)
            if sz < 0.0 && k == 0 {
                continue;
            }
            let x = |k: usize| -HX + 0.04 + (2.0 * HX - 0.08) * k as f32 / 6.0;
            let z = sz * (HZ - 0.16);
            let (a, b) = (vec3(x(k), 2.52, z), vec3(x(k + 1), 2.52, z));
            rope(&mut p.plain, a, b, 0.2, 0.005, 3, IRON);
            for j in 0..per_bay {
                let t = (j as f32 + 0.5) / per_bay as f32;
                let at = a.lerp(b, t) - Vec3::Y * 0.2 * 4.0 * t * (1.0 - t);
                let r = 0.075 + 0.025 * rnd(500 + hung, 0);
                paper_lantern(p, at, r, paper[hung % paper.len()], seg, medium && hung % 2 == 0);
                hung += 1;
            }
        }
    }
    // A lantern on a bracket at each end of the plank wall.
    for sz in [-1.0f32, 1.0] {
        let at = vec3(HX - 0.3, 2.3, sz * 3.2);
        rod(&mut p.plain, at + vec3(0.3, 0.12, 0.0), at + Vec3::Y * 0.12, 0.012, 4, IRON);
        rod(&mut p.plain, at + Vec3::Y * 0.12, at, 0.004, 3, IRON);
        paper_lantern(p, at, 0.12, rgb(255, 186, 96), seg, true);
    }
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((deck_px, forest_px), (boards_px, bark_px)) =
        both(|| both(deck_planks, forest), || both(boards, bark));
    let ((thatch_px, crowns_px), (patch_px, dapple_px)) =
        both(|| both(thatch, crowns), || both(patchwork, dapples));
    let deck_tex = Some(kit.texture(deck_px, true));
    let forest_tex = Some(kit.texture(forest_px, true));
    let boards_tex = Some(kit.texture(boards_px, true));
    let bark_tex = Some(kit.texture(bark_px, true));
    let thatch_tex = Some(kit.texture(thatch_px, true));
    let crowns_tex = Some(kit.texture(crowns_px, true));
    let patch_tex = Some(kit.texture(patch_px, true));
    let dapple_tex = Some(kit.texture(dapple_px, true));

    // The low sun through the leaves behind the back wall, the green of
    // the forest from the front, the strings of lanterns, the lamps.
    let mut lights = table_lights(vec3(1.0, 0.84, 0.58), table);
    lights.push(light(SUN * 14.0, vec3(1.0, 0.74, 0.42), 34.0, false));
    lights.push(light(vec3(0.0, 2.6, HZ + 3.5), vec3(0.5, 0.64, 0.46), 1.3, false));
    for sz in [-1.0f32, 1.0] {
        for x in [-2.7f32, 0.9, 4.5] {
            lights.push(light(vec3(x, 2.3, sz * (HZ - 0.2)), vec3(1.0, 0.62, 0.3), 0.42, false));
        }
        lights.push(light(vec3(HX - 0.3, 2.15, sz * 3.2), vec3(1.0, 0.66, 0.32), 0.5, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.44, 0.42, 0.3), table, 2.6);
    let cell = cell(quality);
    // The bench, the crates and the great trunk cast shadows.
    lit.occlude_box(vec3(HX - 0.34, 0.27, 0.0), vec3(0.6, 0.54, 2.6));
    lit.occlude_box(vec3(4.8, 0.4, -3.3), vec3(0.55, 0.8, 0.55));
    lit.occlude_box(TRUNK + Vec3::Y * 1.6, vec3(1.6, 3.2, 1.6));

    // The floor of rough planks, laid round the trapdoor.
    let (x0, x1, z0, z1) = HOLE;
    let mut floor = MeshBuilder::default();
    for (ax, bx, az, bz) in
        [(-HX, HX, -HZ, z0), (-HX, HX, z1, HZ), (-HX, x0, z0, z1), (x1, HX, z0, z1)]
    {
        let (nx, nz) = (((bx - ax) / cell).ceil() as u32, ((bz - az) / cell).ceil() as u32);
        floor.grid(vec3(ax, 0.0, bz), Vec3::X * (bx - ax), Vec3::Z * (az - bz), nx, nz, WHITE, 1.0);
    }
    for v in &mut floor.vertices {
        v.uv = vec2(v.position.x, v.position.z) / 2.2;
    }
    lit.floor(kit, floor, deck_tex, 0.0, (0.12, 16.0, 0.04));

    let mut p = Parts::default();
    shell(&mut p, quality, cell);
    trees(&mut p, quality);
    bridge(&mut p, quality);
    props(&mut p, quality);

    // The forest: a painted ring round the house, the crowns of the trees
    // below and the canopy overhead.
    let mut view = MeshBuilder::default();
    let (ax, az) = (HX + OUT, HZ + OUT);
    let ring = [vec2(-ax, -az), vec2(ax, -az), vec2(ax, az), vec2(-ax, az)];
    let period = 4.0 * (ax + az) / 3.0;
    let mut s = 0.0;
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        let (u0, u1) = (s / period, (s + (b - a).length()) / period);
        s += (b - a).length();
        view.quad(
            [
                vec3(a.x, DEEP, a.y),
                vec3(b.x, DEEP, b.y),
                vec3(b.x, CROWN, b.y),
                vec3(a.x, CROWN, a.y),
            ],
            [vec2(u0, 1.0), vec2(u1, 1.0), vec2(u1, 0.0), vec2(u0, 0.0)],
            WHITE,
        );
    }
    add_glow(kit, view, forest_tex);
    let mut crown = MeshBuilder::default();
    for (y, k) in [(DEEP, 0.5f32), (CROWN, 1.0)] {
        let q = [vec3(-ax, y, az), vec3(ax, y, az), vec3(ax, y, -az), vec3(-ax, y, -az)];
        let uv = q.map(|v| vec2(v.x, v.z) / 5.0);
        crown.quad(q, uv, Color::new(k, k, k * 0.9, 1.0));
    }
    add_glow(kit, crown, crowns_tex);

    for (at, size, color) in p.glows.drain(..) {
        if detailed || size > 0.25 {
            kit.glow(at, size, color, false);
        }
    }
    // Fireflies out among the leaves.
    if medium {
        for k in 0..if detailed { 26 } else { 12 } {
            let a = rnd(700 + k, 0) * TAU;
            let far = 1.0 + 3.2 * rnd(700 + k, 1);
            let at = vec3(
                (HX + far) * a.cos().clamp(-0.9, 0.9) / 0.9,
                0.4 + 2.4 * rnd(700 + k, 2),
                (HZ + far) * a.sin().clamp(-0.9, 0.9) / 0.9,
            );
            if at.x > HX {
                continue;
            }
            ball(&mut p.glowing, at, 0.012, 1.0, 4, rgb(236, 255, 130));
            if k % 2 == 0 {
                kit.glow(at, 0.09, Color::new(0.85, 1.0, 0.4, 0.5), false);
            }
        }
    }

    lit.add(kit, p.wood, boards_tex);
    lit.add(kit, p.bark, bark_tex);
    lit.add(kit, p.thatch, thatch_tex);
    lit.add(kit, p.plain, None);
    lit.add(kit, lively::stir(p.leaves, 0.045), None);
    lit.add(kit, lively::stir(p.cloth, 0.012), patch_tex);
    lit.shiny(kit, p.brass, None, BRASS);
    add_glow(kit, p.glowing, None);
    kit.add(p.glass, None, Surface::baked(1.2, 120.0, 0.5), Layer::Blended);

    // Sunlight through the leaves: dappled patches on the floor under the
    // open sides, and shafts in the air.
    if medium {
        let gold = Color::new(1.0, 0.84, 0.5, 0.34);
        let land = |q: Vec3| {
            let t = q.y / SUN.y;
            vec3(q.x - SUN.x * t, 0.006, q.z - SUN.z * t)
        };
        let mut sunlight = MeshBuilder::default();
        let mut shafts = MeshBuilder::default();
        let mut bay = |a: Vec3, b: Vec3, k: usize| {
            let open = [a + Vec3::Y * (RAIL + 0.05), b + Vec3::Y * (RAIL + 0.05), b, a]
                .map(|q| if q.y < RAIL + 0.01 { q + Vec3::Y * (EAVES - 0.25) } else { q });
            let on_floor = open.map(land);
            if on_floor.iter().any(|q| (q.x < x1 + 0.1 && q.z > z0 - 0.1) || q.x > HX) {
                return;
            }
            let uv = on_floor.map(|q| vec2(q.x, q.z) / 1.9);
            face(&mut sunlight, on_floor, uv, Vec3::Y, gold);
            if detailed && k.is_multiple_of(2) {
                shaft(&mut shafts, open, on_floor, Color::new(1.0, 0.84, 0.5, 0.06));
            }
        };
        for k in 1..6 {
            let x = |k: usize| -HX + 0.04 + (2.0 * HX - 0.08) * k as f32 / 6.0;
            bay(vec3(x(k) + 0.1, 0.0, -HZ), vec3(x(k + 1) - 0.1, 0.0, -HZ), k);
        }
        for (k, z) in [-2.0f32, 0.0].into_iter().enumerate() {
            bay(vec3(-HX, 0.0, z + 1.9), vec3(-HX, 0.0, z + 0.1), k + 1);
        }
        kit.add(sunlight, dapple_tex, Surface::UNLIT, Layer::Blended);
        kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    }
}

/// The lamp over the table: a crooked branch hung on two ropes, three
/// lanterns of wood and paper hanging from it.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let medium = quality >= Quality::Medium;
    let mut wood = MeshBuilder::default();
    let mut green = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let bark = rgb(168, 124, 82);
    let frame = rgb(70, 46, 28);
    let branch_y = LAMP_Y + 0.46;
    let half = 0.66 + grow;
    // The branch: thick at one end, crooked, with a stub of a side twig.
    let n = 8;
    let at = |t: f32| {
        let x = -half + 2.0 * half * t;
        vec3(x, branch_y + 0.03 * (t * 7.0).sin(), 0.035 * (t * 5.0 + 1.0).sin())
    };
    let pts: Vec<(Vec3, f32)> =
        (0..=n).map(|k| (at(k as f32 / n as f32), 0.04 - 0.016 * k as f32 / n as f32)).collect();
    limb(&mut wood, &pts, if medium { 8 } else { 5 }, bark, (0.0, 0.0), 0.0, 0.14);
    for (k, end) in [(0usize, -Vec3::X), (n, Vec3::X)] {
        disc_facing(&mut wood, pts[k].0, end, pts[k].1, 8, rgb(200, 160, 110));
    }
    let twig = at(0.72);
    rod(&mut wood, twig, twig + vec3(0.16, 0.12, 0.1), 0.012, 4, bark);
    if medium {
        // A few leaves still on it.
        let mut p = Parts::default();
        let heart = twig + vec3(0.15, 0.0, 0.1);
        let out = vec3(0.7, 0.3, 0.6).normalize();
        spray(&mut p, twig + vec3(0.16, 0.12, 0.1), out, (0.2, 2, 0.09), heart, 3);
        let out = vec3(-0.6, 0.5, -0.6).normalize();
        spray(&mut p, at(0.08), out, (0.18, 2, 0.08), at(0.08), 4);
        green = p.leaves;
        wood.vertices.reserve(p.bark.len());
        let first = wood.len() as u16;
        wood.vertices.extend(p.bark.vertices);
        wood.indices.extend(p.bark.indices.iter().map(|i| i + first));
    }
    // The two ropes up to the pole under the roof, knotted round the branch.
    for s in [-1.0f32, 1.0] {
        let t = 0.5 + s * 0.36;
        let c = at(t);
        rod(&mut wood, c, vec3(c.x, EAVES + 0.26, 0.0), 0.009, 5, rgb(190, 160, 104));
        for k in 0..3 {
            let c = c + Vec3::X * (k as f32 - 1.0) * 0.018;
            ring(&mut wood, c, (Vec3::Y, Vec3::Z), 0.036, 0.009, (8, 3), rgb(190, 160, 104));
        }
    }
    let segs = 6;
    for x in lamp_xs(reach) {
        let foot = vec3(x, LAMP_Y, 0.0);
        // The paper: six panes, glowing; the frame of slats round them.
        glow.lathe(
            foot,
            &[(0.0, 0.085), (0.025, 0.108), (0.2, 0.108), (0.225, 0.085)],
            segs,
            rgb(255, 214, 140),
        );
        glow.disc(foot + Vec3::Y * 0.003, 0.085, segs, rgb(255, 240, 200));
        let corner = |k: u32, y: f32, r: f32| {
            let a = k as f32 / segs as f32 * TAU;
            foot + vec3(a.cos() * r, y, a.sin() * r)
        };
        for k in 0..segs {
            rod(&mut wood, corner(k, 0.0, 0.088), corner(k, 0.025, 0.112), 0.006, 4, frame);
            rod(&mut wood, corner(k, 0.025, 0.112), corner(k, 0.2, 0.112), 0.006, 4, frame);
            rod(&mut wood, corner(k, 0.2, 0.112), corner(k, 0.225, 0.088), 0.006, 4, frame);
            for (y, r) in [(0.0, 0.088), (0.025, 0.112), (0.2, 0.112)] {
                rod(&mut wood, corner(k, y, r), corner(k + 1, y, r), 0.005, 4, frame);
            }
        }
        // Its roof of wood, the knob on top and the cord to the branch.
        wood.lathe(
            foot + Vec3::Y * 0.225,
            &[(0.0, 0.13), (0.012, 0.13), (0.07, 0.035), (0.085, 0.03), (0.1, 0.0)],
            segs,
            frame,
        );
        let t = (x + half) / (2.0 * half);
        rod(&mut wood, foot + Vec3::Y * 0.31, at(t), 0.005, 4, rgb(190, 160, 104));
        ring(&mut wood, at(t), (Vec3::Y, Vec3::Z), 0.034, 0.006, (8, 3), rgb(190, 160, 104));
    }
    kit.add(wood, None, Surface::lit(0.12, 12.0, 0.1, 0.0), Layer::Lamp);
    kit.add(green, None, Surface::lit(0.1, 10.0, 0.1, 0.0), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The floor: rough planks of uneven widths with dark gaps between them,
/// butt joints, nail heads, knots and a little moss (tileable; the planks
/// run along `u`).
fn deck_planks() -> Pixels {
    const EDGES: [f32; 9] = [0.0, 0.13, 0.245, 0.385, 0.5, 0.63, 0.745, 0.87, 1.0];
    image(512, |u, v| {
        let k = EDGES.iter().rposition(|e| *e <= v).unwrap_or(0).min(7);
        let (lo, hi) = (EDGES[k], EDGES[k + 1]);
        let within = (v - lo) / (hi - lo);
        let uu = (u + hash(k as i32, 0, 311)).fract() * 2.0;
        let id = k as i32 * 7 + uu.floor() as i32;
        let grain = fbm(u * 8.0, v * 96.0, 8, 300 + id as u32, 4);
        let fine = noise(u * 64.0, v * 256.0, 64, 331);
        let shade = 0.78 + 0.4 * hash(id, 1, 312);
        let mut c = mix([0.46, 0.31, 0.18], [0.74, 0.56, 0.35], grain * 0.8 + fine * 0.2);
        c = c.map(|x| x * shade);
        // Weathered grey along the edges of each plank, moss in a few gaps.
        let edge = (within.min(1.0 - within) * 6.0).min(1.0);
        c = mix(mix(c, [0.5, 0.46, 0.38], 0.3), c, edge);
        let moss = fbm(u * 4.0, v * 4.0, 4, 340, 3);
        c = mix(c, [0.3, 0.38, 0.14], smooth(0.62, 0.8, moss) * (1.0 - edge) * 0.8);
        // A knot or two.
        let kc = vec2(hash(id, 2, 313) * 0.5, 0.25 + 0.5 * hash(id, 3, 313));
        let d = vec2((uu.fract() * 0.5 - kc.x) * 5.0, (within - kc.y) * (hi - lo) * 12.0).length();
        if hash(id, 4, 313) > 0.45 {
            c = mix(c, [0.2, 0.12, 0.07], smooth(0.11, 0.03, d));
            c = mix(c, [0.36, 0.24, 0.14], smooth(0.2, 0.12, d) * 0.4);
        }
        // Nails each side of the joints, the joints and the gaps.
        let along = uu.fract();
        let nail =
            vec2((along.min(1.0 - along) - 0.03) * 256.0, ((within - 0.5).abs() - 0.28) * 60.0);
        c = mix(c, [0.12, 0.1, 0.09], smooth(2.2, 1.2, nail.length()));
        let gap = within.min(1.0 - within) * (hi - lo);
        c = mix([0.05, 0.035, 0.02], c, smooth(0.002, 0.006, gap));
        c = mix([0.07, 0.05, 0.03], c, smooth(0.001, 0.004, along.min(1.0 - along)));
        to8(c)
    })
}

/// The walls: rough-sawn boards standing on end, six to a tile, each its
/// own shade, with saw marks and dark joints (tileable).
fn boards() -> Pixels {
    image(256, |u, v| {
        let k = (u * 6.0).floor();
        let within = u * 6.0 - k;
        let grain = fbm(u * 96.0, v * 4.0, 4, 350 + k as u32, 4);
        let saw = noise(u * 6.0, v * 64.0, 64, 356);
        let shade = 0.8 + 0.32 * hash(k as i32, 0, 357);
        let mut c = mix([0.5, 0.35, 0.21], [0.76, 0.58, 0.38], grain * 0.85 + saw * 0.15);
        c = c.map(|x| x * shade);
        let kc = vec2(0.3 + 0.4 * hash(k as i32, 1, 357), hash(k as i32, 2, 357));
        let d = vec2((within - kc.x) / 6.0, (v - kc.y + 0.5).rem_euclid(1.0) - 0.5).length();
        if hash(k as i32, 3, 357) > 0.6 {
            c = mix(c, [0.3, 0.19, 0.11], smooth(0.028, 0.008, d) * 0.8);
        }
        let edge = within.min(1.0 - within);
        c = mix([0.07, 0.05, 0.03], c, smooth(0.015, 0.05, edge));
        to8(c)
    })
}

/// Bark: deep furrows running up the trunk, pale ridges, moss on one side
/// (tileable).
fn bark() -> Pixels {
    image(256, |u, v| {
        let warp = fbm(u * 8.0, v * 8.0, 8, 360, 3) * 1.6;
        let f = fbm(u * 32.0 + warp, v * 8.0, 8, 361, 4);
        let ridge = 1.0 - (2.0 * f - 1.0).abs();
        let fine = noise(u * 64.0, v * 32.0, 32, 362);
        let mut c = mix(
            [0.14, 0.09, 0.06],
            [0.52, 0.4, 0.27],
            smooth(0.35, 0.95, ridge) * (0.8 + 0.2 * fine),
        );
        let moss = fbm(u * 4.0, v * 4.0, 4, 363, 4);
        c = mix(c, [0.26, 0.4, 0.12], smooth(0.52, 0.72, moss) * (0.35 + 0.5 * ridge));
        to8(c)
    })
}

/// Thatch seen from below: reeds running along `u` in overlapping
/// courses, four to a tile (tileable).
fn thatch() -> Pixels {
    image(256, |u, v| {
        let ragged = noise(v * 32.0, 0.5, 32, 370) * 0.1;
        let course = ((u + ragged) * 4.0).rem_euclid(1.0);
        let reed = fbm(u * 8.0, v * 128.0, 8, 371, 3);
        let fine = noise(u * 32.0, v * 256.0, 32, 372);
        let mut c = mix([0.4, 0.29, 0.14], [0.86, 0.7, 0.4], reed * 0.7 + fine * 0.3);
        let shadow = 0.55 + 0.45 * smooth(0.0, 0.3, course);
        c = c.map(|x| x * shadow);
        to8(c)
    })
}

/// The crowns of trees seen from above or below: clumps of leaves, dark
/// between them (tileable).
fn crowns() -> Pixels {
    image(256, |u, v| {
        let big = fbm(u * 4.0, v * 4.0, 4, 380, 4);
        let leafy = fbm(u * 32.0, v * 32.0, 32, 381, 3);
        let mut c = mix([0.03, 0.08, 0.04], [0.2, 0.36, 0.1], smooth(0.3, 0.62, big));
        c = mix(c, [0.62, 0.66, 0.2], smooth(0.5, 0.8, big * 0.6 + leafy * 0.5));
        c = c.map(|x| x * (0.7 + 0.5 * leafy));
        to8(c)
    })
}

/// Patchwork: sixteen squares of printed and woven cloth, each with its
/// own colour and pattern, sewn with pale thread (tileable).
fn patchwork() -> Pixels {
    const CLOTH: [[f32; 3]; 8] = [
        [0.7, 0.24, 0.16],
        [0.86, 0.66, 0.24],
        [0.2, 0.46, 0.44],
        [0.9, 0.84, 0.7],
        [0.44, 0.52, 0.22],
        [0.5, 0.24, 0.36],
        [0.36, 0.5, 0.68],
        [0.82, 0.44, 0.2],
    ];
    image(256, |u, v| {
        let (i, j) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        let (x, y) = (u * 4.0 - i as f32, v * 4.0 - j as f32);
        let pick = (hash(i, j, 390) * 8.0) as usize % 8;
        let other = CLOTH[(pick + 3 + (hash(i, j, 391) * 3.0) as usize) % 8];
        let base = CLOTH[pick];
        let mark = match (hash(i, j, 392) * 5.0) as u32 {
            0 => ((x * 5.0).fract() < 0.4) as u8 as f32,
            1 => {
                let d = vec2((x * 4.0).fract() - 0.5, (y * 4.0).fract() - 0.5).length();
                smooth(0.3, 0.2, d)
            }
            2 => (((x * 4.0).floor() + (y * 4.0).floor()) as i32 % 2) as f32,
            3 => (((x + y) * 5.0).fract() < 0.3) as u8 as f32,
            _ => 0.0,
        };
        let mut c = mix(base, other, mark * 0.7);
        let weave = noise(u * 128.0, v * 128.0, 128, 393);
        c = c.map(|k| k * (0.86 + 0.2 * weave));
        // The seams, and the stitches across them.
        let edge = x.min(1.0 - x).min(y.min(1.0 - y));
        c = mix(c.map(|k| k * 0.6), c, smooth(0.0, 0.05, edge));
        let stitch = ((x + y) * 14.0).fract() < 0.5;
        if (0.05..0.085).contains(&edge) && stitch {
            c = mix(c, [0.94, 0.9, 0.78], 0.8);
        }
        to8(c)
    })
}

/// Sunlight through leaves: soft bright spots, clear between them
/// (tileable; the alpha is the light).
fn dapples() -> Pixels {
    let size = 256u16;
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            // Round spots of light, one to a cell, some large, some small.
            let cells = 7.0;
            let (cx, cy) = ((u * cells).floor(), (v * cells).floor());
            let mut a = 0.0f32;
            for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
                let (gx, gy) = (cx + i as f32, cy + j as f32);
                let (hx, hy) = (gx.rem_euclid(cells) as i32, gy.rem_euclid(cells) as i32);
                let centre = vec2(gx + hash(hx, hy, 395), gy + hash(hx, hy, 396));
                let r = 0.2 + 0.42 * hash(hx, hy, 397);
                let d = (vec2(u, v) * cells - centre).length() / r;
                a = a.max(smooth(1.0, 0.45, d) * (0.5 + 0.5 * hash(hx, hy, 398)));
            }
            rgba.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Pixels { width: size, height: size, rgba }
}

/// The forest round the house at golden hour, painted once and laid three
/// times round it (tileable along `u`): a gap in the trees on a valley
/// with a river under the low sun, layer on layer of trunks and leaves
/// growing darker towards the eye, and, on the far side, the lit windows
/// of other houses in other trees.
fn forest() -> Pixels {
    /// Metres across one tile, and the cells of noise across it.
    const WIDE: f32 = 27.33;
    const CELLS: f32 = 24.0;
    /// The middle of the gap on the valley, and of the far village.
    const GAP: f32 = 0.4;
    const HUTS: [(f32, f32, f32); 7] = [
        (0.93, 1.25, 1.0),
        (0.975, 2.0, 0.7),
        (0.885, 0.55, 0.8),
        (0.8, 1.9, 0.6),
        (0.63, 1.4, 0.8),
        (0.06, 0.9, 0.9),
        (0.145, 2.2, 0.6),
    ];
    const BIRDS: [(f32, f32, f32); 6] = [
        (0.36, 3.5, 1.0),
        (0.375, 3.75, 0.8),
        (0.345, 3.9, 0.7),
        (0.44, 2.9, 0.9),
        (0.455, 3.1, 0.6),
        (0.41, 4.3, 0.7),
    ];
    image_wh(1024, 512, |u, v| {
        let y = CROWN - v * (CROWN - DEEP);
        let x = u * CELLS;
        let yc = y * CELLS / WIDE;
        // How far round from the gap (0) to the side away from the sun (1).
        let du = (u - GAP + 0.5).rem_euclid(1.0) - 0.5;
        let away = 0.5 - 0.5 * (du * TAU).cos();
        let metres = vec2(du * WIDE, y);

        // The evening sky, the sun low in the gap.
        let height = smooth(-0.5, 6.5, y);
        let warm = mix([1.0, 0.74, 0.36], [0.98, 0.9, 0.64], height);
        let cool = mix([0.9, 0.64, 0.5], [0.6, 0.68, 0.76], height);
        let mut c = mix(warm, cool, away * 0.85);
        let sun = (metres - vec2(0.3, 2.7)).length();
        c = mix(c, [1.0, 0.97, 0.8], (-sun * sun / 1.6).exp());
        c = mix(c, [1.0, 0.86, 0.5], (-sun * sun / 14.0).exp() * 0.55);

        // Birds over the valley.
        for (bu, by, size) in BIRDS {
            let d = vec2((u - bu) * WIDE, y - by) / (0.16 * size);
            if d.x.abs() < 1.0 && (d.y - 0.5 + d.x.abs() * (0.9 - 0.4 * d.x.abs())).abs() < 0.17 {
                c = mix(c, [0.2, 0.14, 0.1], 0.85);
            }
        }

        // The far hills, the nearer ones, and the forest on the valley
        // floor with the river winding down it.
        let h1 = 1.75 + 1.5 * fbm(x * 0.25, 3.0, 6, 401, 3);
        if y < h1 {
            c = mix(c, [0.74, 0.6, 0.46], 0.5 + 0.2 * smooth(h1, h1 - 1.2, y));
        }
        let h2 = 0.9 + 1.4 * fbm(x * 0.5 + 7.0, 9.0, 12, 402, 4);
        if y < h2 {
            let trees = fbm(x * 8.0, yc * 16.0, 192, 403, 2);
            let slope = mix([0.5, 0.48, 0.28], [0.34, 0.4, 0.24], trees);
            c = mix(slope, [0.86, 0.68, 0.42], 0.28 * smooth(h2 - 1.6, h2, y) + 0.12);
        }
        let h3 = 0.25 + 0.7 * fbm(x * 1.0 + 3.0, 5.0, 24, 404, 4);
        if y < h3 {
            let trees = fbm(x * 12.0, yc * 24.0, 288, 405, 3);
            let top = fbm(x * 12.0, (yc + 0.01) * 24.0, 288, 405, 3);
            let mut g = mix([0.12, 0.22, 0.1], [0.34, 0.42, 0.16], trees);
            g = mix(g, [0.8, 0.66, 0.28], smooth(0.0, 0.06, trees - top) * 0.7);
            let depth = h3 - y;
            let bend = 0.05 * (depth * 2.4).sin() + 0.02 * (depth * 5.3).sin();
            let wide = 0.0035 + 0.012 * depth;
            let river = smooth(wide, wide * 0.6, (du - 0.012 - bend).abs());
            g = mix(g, [1.0, 0.86, 0.56], river * smooth(3.4, 0.2, depth));
            c = mix(g, [0.9, 0.74, 0.46], 0.3 * smooth(0.9, 0.0, depth));
        }
        // Mist lying in the valley.
        c = mix(c, [1.0, 0.86, 0.6], 0.35 * (-(y - h3 - 0.1).powi(2) / 0.2).exp() * (1.0 - away));

        // Three layers of forest. Each: how fine its leaves are, how much
        // of the gap it leaves open, its greens, how hazy it is.
        let window = (-(du * du) / 0.012).exp() * smooth(-1.6, -0.6, y) * smooth(4.6, 3.4, y);
        let dense = 0.24 * smooth(3.2, 5.6, y) + 0.3 * smooth(-0.6, -2.6, y);
        for layer in 0..3u32 {
            let l = layer as f32;
            let fine = [2.0, 1.0, 0.5][layer as usize];
            let seed = 410 + layer * 10;
            let haze = [0.45, 0.2, 0.0][layer as usize];
            let period = (CELLS * fine) as i32;
            let mask = |yy: f32| {
                fbm(x * fine, yy * fine * 1.2, period, seed, 4)
                    + 0.1 * noise(x * fine * 8.0, yy * fine * 8.0, period * 8, seed + 5)
            };
            let level = 0.47 + l * 0.025 + window * (0.35 + 0.2 * l) - dense * (0.5 + 0.3 * l)
                + away * 0.03 * (2.0 - l);
            let here = mask(yc);
            // Trunks: one or two to a cell, each leaning its own way.
            let cells = [40.0, 18.0, 8.0][layer as usize];
            let cell = (u * cells).floor();
            let mut trunk = 0.0f32;
            let mut lit_side = 0.0;
            for n in [cell - 1.0, cell, cell + 1.0] {
                let id = n.rem_euclid(cells) as i32;
                if hash(id, 0, seed + 6) < 0.3 + 0.25 * window * l {
                    continue;
                }
                let lean = (hash(id, 1, seed + 6) - 0.5) * 0.012;
                let centre = (n + 0.2 + 0.6 * hash(id, 2, seed + 6)) / cells + lean * (y - 1.0);
                let girth = (0.0022 + 0.0042 * l * l * 0.5 + 0.001 * l) * (1.15 - 0.03 * y);
                let d = (u - centre) / girth;
                let cover = smooth(1.0, 0.7, d.abs());
                if cover > trunk {
                    trunk = cover;
                    lit_side = 0.5 - 0.5 * d;
                }
            }
            let deep = [[0.24, 0.32, 0.16], [0.13, 0.24, 0.09], [0.06, 0.13, 0.05]][layer as usize];
            let bright = [[0.6, 0.6, 0.26], [0.48, 0.56, 0.16], [0.3, 0.44, 0.1]][layer as usize];
            let far = mix(warm, cool, away * 0.6);
            if trunk > 0.0 {
                let furrow = noise(u * 900.0, yc * 6.0, 4096, seed + 7);
                let wood = mix(
                    [0.13, 0.09, 0.06],
                    [0.66, 0.44, 0.2],
                    lit_side * (1.0 - away * 0.7) * furrow,
                );
                c = mix(c, mix(wood, far, haze), trunk);
            }
            if here > level {
                // Leaves: lit along the top of each clump, flecked with
                // light, dark in its heart.
                let above = mask(yc + 0.035 / fine);
                let fleck = noise(x * 40.0, yc * 40.0, 960, seed + 8);
                let rim = smooth(0.0, 0.05, here - above) * (1.0 - 0.5 * away);
                let mut g = mix(deep, bright, smooth(0.25, 0.8, fleck) * 0.6 + rim * 0.5);
                g = mix(g, [0.95, 0.78, 0.3], rim * smooth(0.55, 0.9, fleck) * 0.8);
                g = mix(g, deep.map(|k| k * 0.6), smooth(level + 0.05, level + 0.25, here) * 0.6);
                c = mix(mix(g, far, haze), c, smooth(level + 0.012, level, here));
            }
            if layer == 1 {
                // The village in the trees, behind the nearest leaves:
                // little houses with a lit window, a lantern at the door.
                for (hu, hy, size) in HUTS {
                    let d =
                        vec2((u - hu + 0.5).rem_euclid(1.0) - 0.5, 0.0) * WIDE + vec2(0.0, y - hy);
                    let d = d / size;
                    let roof = d.y > 0.3 && d.y < 0.75 && d.x.abs() < (0.75 - d.y) * 1.3;
                    let walls = d.y > -0.3 && d.y <= 0.3 && d.x.abs() < 0.42;
                    let deck = d.y > -0.38 && d.y <= -0.3 && d.x.abs() < 0.8;
                    if roof || walls || deck {
                        c = mix([0.16, 0.11, 0.08], far, 0.12);
                    }
                    if (d.x - 0.12).abs() < 0.13 && d.y.abs() < 0.13 {
                        c = [1.0, 0.82, 0.4];
                    }
                    let lamp = (d - vec2(-0.62, 0.1)).length();
                    c = mix(c, [1.0, 0.7, 0.3], (-lamp * lamp / 0.012).exp());
                    c = mix(c, [1.0, 0.7, 0.3], (-d.length_squared() / 0.5).exp() * 0.22);
                }
            }
        }
        // Rays of the sun through the gap, and the dusk gathering below.
        let ray = noise((metres.x + metres.y * 0.6) * 1.6, 2.0, 4096, 440);
        let near_sun = (-sun * sun / 60.0).exp();
        c = mix(c, [1.0, 0.86, 0.5], smooth(0.45, 0.9, ray) * near_sun * 0.3);
        c = c.map(|k| k * (0.55 + 0.45 * smooth(-3.0, -0.6, y)));
        to8(c)
    })
}

// --- The shop ------------------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    // The evening sky through the trees, the sun low over the valley.
    gradient(wall, rgb(250, 214, 140), rgb(255, 176, 84), 6);
    let sun = vec2(wall.x + wall.w * 0.56, wall.y + wall.h * 0.56);
    draw_circle(sun.x, sun.y, wall.h * 0.34, rgba(255, 236, 170, 0.3));
    draw_circle(sun.x, sun.y, wall.h * 0.2, rgba(255, 244, 200, 0.5));
    draw_circle(sun.x, sun.y, wall.h * 0.1, rgb(255, 250, 226));
    // Hills, the river, and the trunks of the forest.
    let hills =
        [(0.0f32, 0.62f32), (0.2, 0.5), (0.42, 0.66), (0.62, 0.52), (0.84, 0.64), (1.0, 0.54)];
    for h in hills.windows(2) {
        quad(
            vec2(wall.x + wall.w * h[0].0, wall.y + wall.h * h[0].1),
            vec2(wall.x + wall.w * h[1].0, wall.y + wall.h * h[1].1),
            vec2(wall.x + wall.w * h[1].0, wall.y + wall.h),
            vec2(wall.x + wall.w * h[0].0, wall.y + wall.h),
            rgb(150, 138, 84),
        );
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.72, wall.w, wall.h * 0.28, rgb(70, 96, 48));
    quad(
        vec2(sun.x - 1.0, wall.y + wall.h * 0.72),
        vec2(sun.x + 1.5, wall.y + wall.h * 0.72),
        vec2(sun.x + 9.0, wall.y + wall.h),
        vec2(sun.x - 2.0, wall.y + wall.h),
        rgb(255, 222, 150),
    );
    for (k, cx) in [0.3f32, 0.44, 0.7, 0.86].into_iter().enumerate() {
        let x = wall.x + wall.w * cx;
        let w = 2.0 + (k % 2) as f32 * 1.5;
        draw_rectangle(x, wall.y, w, wall.h, rgb(58, 44, 28));
        draw_rectangle(x, wall.y, w * 0.35, wall.h, rgb(150, 104, 52));
    }
    // Leaves hanging down from above, lit along their edge.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(40, 84, 34));
    for k in 0..15 {
        let r = wall.h * (0.09 + 0.05 * ((k * 7 % 5) as f32 / 4.0));
        let x = wall.x + r + (wall.w - 2.0 * r) * k as f32 / 14.0;
        let y = wall.y + r + 0.5;
        draw_circle(x, y + 1.2, r, rgb(150, 160, 50));
        draw_circle(x, y, r, rgb(40, 84, 34));
    }
    // The great trunk on the left.
    let trunk = Rect::new(wall.x, wall.y, wall.w * 0.17, wall.h);
    draw_rectangle(trunk.x, trunk.y, trunk.w, trunk.h, rgb(84, 60, 40));
    for k in 0..4 {
        let x = trunk.x + trunk.w * (k as f32 + 0.5) / 4.0;
        draw_line(x, trunk.y, x + 1.0, trunk.y + trunk.h, 1.0, rgba(36, 24, 16, 0.7));
    }
    draw_rectangle(trunk.x + trunk.w - 2.0, trunk.y, 2.0, trunk.h, rgb(150, 110, 64));
    // The posts, the plate over them, the plank wall and the rope rail.
    let low = wall.y + wall.h * 0.74;
    draw_rectangle(
        trunk.x + trunk.w,
        low,
        wall.w * 0.5 - trunk.w,
        wall.h * 0.26,
        rgb(150, 108, 66),
    );
    for k in 0..7 {
        let x = trunk.x + trunk.w + (wall.w * 0.5 - trunk.w) * k as f32 / 7.0;
        draw_line(x, low, x, wall.y + wall.h, 1.0, rgba(60, 38, 22, 0.8));
    }
    draw_rectangle(trunk.x + trunk.w, low - 1.5, wall.w * 0.5 - trunk.w, 2.5, rgb(196, 150, 96));
    for cx in [0.5f32, 0.75, 1.0] {
        let x = wall.x + wall.w * cx - if cx > 0.99 { 3.0 } else { 1.5 };
        draw_rectangle(x, wall.y, 3.0, wall.h, rgb(176, 130, 80));
    }
    for k in 0..2 {
        let (a, b) =
            (wall.x + wall.w * (0.5 + 0.25 * k as f32), wall.x + wall.w * (0.75 + 0.25 * k as f32));
        for (y, t) in [(low, 1.4f32), (wall.y + wall.h - 1.5, 1.0)] {
            draw_line(a, y, (a + b) / 2.0, y + 2.0, t, rgb(226, 196, 130));
            draw_line((a + b) / 2.0, y + 2.0, b, y, t, rgb(226, 196, 130));
        }
        for j in 1..6 {
            let x = a + (b - a) * j as f32 / 6.0;
            draw_line(x, low + 1.5, x, wall.y + wall.h, 0.6, rgba(226, 196, 130, 0.7));
        }
    }
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.07, rgb(120, 84, 48));
    // A string of paper lanterns.
    let paper = [rgb(255, 196, 96), rgb(255, 140, 74), rgb(196, 226, 132), rgb(238, 104, 80)];
    for k in 0..8 {
        let t = (k as f32 + 0.5) / 8.0;
        let x = wall.x + wall.w * (0.19 + 0.8 * t);
        let y = wall.y + wall.h * (0.13 + 0.1 * (t * 3.0 * PI).sin().abs());
        draw_circle(x, y, 4.2, rgba(255, 190, 90, 0.25));
        draw_ellipse(x, y, 2.3, 2.0, paper[k % 4]);
    }
    // The planks of the floor, and the sun across them.
    gradient(floor, rgb(170, 122, 74), rgb(92, 62, 36), 5);
    for k in 1..6 {
        let y = floor.y + floor.h * (k as f32 / 6.0).powf(1.3);
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(40, 24, 12, 0.65));
    }
    draw_triangle(
        vec2(floor.x + floor.w * 0.5, floor.y),
        vec2(floor.x + floor.w * 0.72, floor.y),
        vec2(floor.x + floor.w * 0.95, floor.y + floor.h),
        rgba(255, 214, 130, 0.22),
    );
    // The lamp: three lanterns under a branch.
    let top = wall.y + wall.h * 0.34;
    draw_line(
        table_c.x - table_w * 0.32,
        top,
        table_c.x + table_w * 0.32,
        top - 1.5,
        2.2,
        rgb(84, 58, 36),
    );
    shades(vec2(table_c.x, top + wall.h * 0.24), table_w, rgb(255, 206, 120), top);
}
