//! Glasshouse: a Victorian glasshouse: an iron and glass vault, palms and ferns, daylight, a tiled floor.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! Three walls are glass on a brick plinth, with the garden beyond; the
//! fourth is the brick wall of the house, with a wall fountain over a lily
//! pond between two trellises. The roof is a glazed pitch on arched iron
//! trusses, higher than the other halls' ceilings.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, add_glow, backdrop, band, cell, lamp_xs, light, rgb, shaft,
    table_lights, walls,
};
use crate::living::{self, Kind, View, Water};
use crate::more_halls::{both, wall_box};
use crate::room::{HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.3;

/// The top of the brick plinth under the glass.
const PLINTH: f32 = 0.7;
/// The rail between the tall lights and the arched ones above them.
const TRANSOM: f32 = 2.12;
/// Where the walls end and the roof begins.
const EAVES: f32 = 2.75;
/// The ridge of the glazed roof.
const RIDGE: f32 = 4.05;
/// The height of the raised planting beds.
const BED: f32 = 0.46;
/// The way the sunlight travels (it comes over the front wall).
const SUN: Vec3 = vec3(-0.25, -0.8, -0.55);

/// The white paint of the ironwork, and the dark green of the furniture.
const WHITE_IRON: Color = Color::new(0.93, 0.94, 0.9, 1.0);
const GREEN_IRON: Color = Color::new(0.1, 0.22, 0.16, 1.0);
const STONE: Color = Color::new(0.84, 0.8, 0.72, 1.0);
const TERRACOTTA: Color = Color::new(0.78, 0.42, 0.26, 1.0);
const SOIL: Color = Color::new(0.2, 0.14, 0.1, 1.0);

/// The colour of the sky overhead (the two sky textures meet in it).
const ZENITH: [f32; 3] = [0.2, 0.44, 0.84];

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.14, 0.17, 0.17)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.155, Color::new(1.0, 0.95, 0.82, 1.0))
}

/// The height of the roof's glass over a point `z` across the room.
fn roof_y(z: f32) -> f32 {
    RIDGE - (RIDGE - EAVES) * z.abs() / HZ
}

/// A number in 0..1 that is always the same for the same plant and leaf.
fn rnd(i: usize, j: u32) -> f32 {
    hash(i as i32, j as i32, 733)
}

/// A colour `k` times as bright.
fn tone(c: [f32; 3], k: f32) -> Color {
    Color::new((c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), 1.0)
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad(p, [Vec2::ZERO; 4], color);
}

/// A straight bar between two points, `w` wide and `h` deep.
fn bar(mb: &mut MeshBuilder, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let side = if axis.y.abs() > 0.99 { Vec3::X } else { axis.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(axis);
    let (s, u) = (side * w / 2.0, up * h / 2.0);
    face(mb, [a - s + u, a + s + u, b + s + u, b - s + u], up, color);
    face(mb, [a - s - u, a + s - u, b + s - u, b - s - u], -up, color);
    face(mb, [a + s - u, a + s + u, b + s + u, b + s - u], side, color);
    face(mb, [a - s - u, a - s + u, b - s + u, b - s - u], -side, color);
    face(mb, [a - s - u, a + s - u, a + s + u, a - s + u], -axis, color);
    face(mb, [b - s - u, b + s - u, b + s + u, b - s + u], axis, color);
}

/// A flat arc of a ring (a casting, a hoop of strap iron) in the plane of
/// `u` and `v`, between the radii `r0` and `r1`, facing `out`.
fn flat_arc(
    mb: &mut MeshBuilder,
    c: Vec3,
    (u, v): (Vec3, Vec3),
    (r0, r1): (f32, f32),
    (from, to): (f32, f32),
    segs: u32,
    (out, color): (Vec3, Color),
) {
    let p = |a: f32, r: f32| c + (u * a.cos() + v * a.sin()) * r;
    for k in 0..segs {
        let a0 = from + (to - from) * k as f32 / segs as f32;
        let a1 = from + (to - from) * (k + 1) as f32 / segs as f32;
        face(mb, [p(a0, r0), p(a1, r0), p(a1, r1), p(a0, r1)], out, color);
    }
}

/// A ring of round rod in the plane of `u` and `v`.
fn ring_tube(
    mb: &mut MeshBuilder,
    c: Vec3,
    (u, v): (Vec3, Vec3),
    radius: f32,
    r: f32,
    segs: u32,
    color: Color,
) {
    let p = |k: u32| {
        let a = k as f32 / segs as f32 * TAU;
        c + (u * a.cos() + v * a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, 5, color);
    }
}

/// A ball.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * PI;
            (r - r * a.cos(), r * a.sin())
        })
        .collect();
    mb.lathe(c - Vec3::Y * r, &profile, segs, color);
}

// --- Plants --------------------------------------------------------------------

/// A leaf blade: a triangle from a root `2 * half` wide to its tip, lit
/// from above whichever way it was drawn.
fn blade(mb: &mut MeshBuilder, root: Vec3, half: Vec3, tip: Vec3, dark: Color, light: Color) {
    let mut n = half.cross(tip - root).normalize_or_zero();
    if n.y < 0.0 {
        n = -n;
    }
    let i = [
        mb.push(root - half, Vec2::ZERO, n, dark),
        mb.push(root + half, Vec2::ZERO, n, dark),
        mb.push(tip, Vec2::ZERO, n, light),
    ];
    mb.indices.extend_from_slice(&i);
}

/// A feathered frond: how long its rib is, how it rises and droops, how
/// many pairs of leaflets it has and how long they are.
struct Feather {
    len: f32,
    lift: f32,
    droop: f32,
    pairs: usize,
    leaflet: f32,
    /// A fern's frond: widest at its foot, with broad pinnae.
    fern: bool,
}

/// A feathered frond (a palm's, a fern's) growing from `base` towards `yaw`.
fn feather(mb: &mut MeshBuilder, base: Vec3, yaw: f32, f: &Feather, green: [f32; 3], seed: usize) {
    let dir = vec3(yaw.cos(), 0.0, yaw.sin());
    let side = vec3(-dir.z, 0.0, dir.x);
    let p = |t: f32| base + dir * (f.len * t) + Vec3::Y * (f.lift * t - f.droop * t * t);
    // The rib, paler than the leaflets.
    let rib = Color::new(green[0] * 1.2 + 0.12, green[1] * 1.1 + 0.05, green[2] * 0.8, 1.0);
    let steps = if f.fern { 2 } else { 3 };
    for s in 0..steps {
        let (t0, t1) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
        let w = |t: f32| 0.011 * (1.0 - t) + 0.003;
        mb.quad(
            [
                p(t0) - side * w(t0),
                p(t0) + side * w(t0),
                p(t1) + side * w(t1),
                p(t1) - side * w(t1),
            ],
            [Vec2::ZERO; 4],
            rib,
        );
    }
    for k in 0..f.pairs {
        let t = 0.1 + 0.88 * (k as f32 + 0.5) / f.pairs as f32;
        let at = p(t);
        let tan = (p(t + 0.02) - p(t - 0.02)).normalize_or_zero();
        let shape = if f.fern {
            (1.0 - t).powf(0.8) * (t * 5.0).min(1.0) + 0.1
        } else {
            (PI * (0.08 + 0.84 * t)).sin().powf(0.6)
        };
        let l = f.leaflet * shape;
        let h = rnd(seed * 31 + k, 1);
        let dark = tone(green, 0.6 + 0.2 * h);
        let pale = tone(green, 1.0 + 0.35 * h);
        let (sag, wide) = if f.fern { (0.12, 0.2) } else { (0.42, 0.13) };
        for s in [-1.0f32, 1.0] {
            let tip = at + side * (s * l * 0.86) + tan * (l * 0.42) - Vec3::Y * (l * sag);
            blade(mb, at, tan * (l * wide).max(0.012), tip, dark, pale);
        }
    }
}

/// A palm: a ringed trunk `height` tall and a crown of feathered fronds.
fn palm(
    trunks: &mut MeshBuilder,
    leaves: &mut MeshBuilder,
    at: Vec3,
    height: f32,
    (fronds, pairs): (usize, usize),
    len: f32,
    seed: usize,
) {
    // The trunk: ringed with the scars of old fronds, swollen at the foot.
    let rings = (height / 0.11).ceil().max(2.0) as usize;
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let t = k as f32 / rings as f32;
            let r = 0.085 - 0.03 * t + 0.05 * (1.0 - t * 6.0).max(0.0);
            (height * t, r + if k % 2 == 0 { 0.009 } else { 0.0 })
        })
        .collect();
    trunks.lathe(at, &profile, 10, rgb(128, 104, 78));
    let top = at + Vec3::Y * height;
    let green = [0.2, 0.42, 0.16];
    for k in 0..fronds {
        // The young fronds stand up in the middle, the old ones hang.
        let age = k as f32 / fronds as f32;
        let yaw = k as f32 * 2.399_963 + rnd(seed + k, 2) * 0.4;
        let l = len * (0.78 + 0.22 * rnd(seed + k, 3)) * (0.8 + 0.25 * age);
        let f = Feather {
            len: l * (0.55 + 0.4 * age),
            lift: l * (0.95 - 0.85 * age),
            droop: l * (0.4 + 0.45 * age),
            pairs,
            leaflet: len * 0.25,
            fern: false,
        };
        let g = [green[0] + 0.08 * (1.0 - age), green[1] + 0.1 * (1.0 - age), green[2]];
        feather(leaves, top, yaw, &f, g, seed * 17 + k);
    }
}

/// A clump of fern: arching fronds all round.
fn fern(leaves: &mut MeshBuilder, at: Vec3, size: f32, fronds: usize, pairs: usize, seed: usize) {
    for k in 0..fronds {
        let yaw = k as f32 / fronds as f32 * TAU + rnd(seed + k, 4) * 0.5;
        let l = size * (0.7 + 0.5 * rnd(seed + k, 5));
        let up = rnd(seed + k, 6);
        let f = Feather {
            len: l * (0.9 - 0.35 * up),
            lift: l * (0.5 + 0.7 * up),
            droop: l * (0.75 + 0.2 * up),
            pairs,
            leaflet: size * 0.3,
            fern: true,
        };
        let g = [0.2 + 0.1 * up, 0.46 + 0.12 * up, 0.14];
        feather(leaves, at, yaw, &f, g, seed * 13 + k);
    }
}

/// A fan palm: a stout trunk and round fans of blades on long stalks.
fn fan_palm(
    trunks: &mut MeshBuilder,
    leaves: &mut MeshBuilder,
    at: Vec3,
    height: f32,
    fans: usize,
    blades: usize,
    seed: usize,
) {
    // The trunk, shaggy with the stubs of old stalks.
    let rings = (height / 0.09).ceil().max(2.0) as usize;
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let t = k as f32 / rings as f32;
            (height * t, 0.075 + 0.02 * t + if k % 2 == 0 { 0.016 } else { 0.0 })
        })
        .collect();
    trunks.lathe(at, &profile, 10, rgb(104, 82, 58));
    let top = at + Vec3::Y * height;
    for k in 0..fans {
        let age = k as f32 / fans as f32;
        let yaw = k as f32 * 2.399_963 + rnd(seed + k, 7) * 0.5;
        let dir = vec3(yaw.cos(), 0.0, yaw.sin());
        let side = vec3(-dir.z, 0.0, dir.x);
        // The stalk rises steeply when young and leans out when old.
        let rise = 1.25 - 1.3 * age;
        let d = (dir * rise.cos() + Vec3::Y * rise.sin()).normalize_or_zero();
        let stalk = 0.55 + 0.35 * rnd(seed + k, 8);
        let end = top + d * stalk;
        let w = side * 0.009;
        face(leaves, [top - w, top + w, end + w, end - w], Vec3::Y, rgb(120, 150, 70));
        // The fan opens in the plane of the stalk and `side`.
        let radius = 0.46 + 0.14 * rnd(seed + k, 9);
        let g = [0.2 + 0.06 * (1.0 - age), 0.44 + 0.08 * (1.0 - age), 0.2];
        for b in 0..blades {
            let a = (b as f32 / (blades - 1).max(1) as f32 - 0.5) * 3.9;
            let out = d * a.cos() + side * a.sin();
            // The tips of the blades droop.
            let tip = end + out * radius - Vec3::Y * radius * 0.22 * a.abs().min(1.6);
            let half = (d * -a.sin() + side * a.cos()) * 0.05;
            let h = rnd(seed * 7 + k * 31 + b, 10);
            blade(
                leaves,
                end + out * 0.02,
                half,
                tip,
                tone(g, 0.7 + 0.2 * h),
                tone(g, 1.1 + 0.3 * h),
            );
        }
    }
}

/// A broad leaf with a midrib (a banana's paddle, a strap), folded a little
/// along it, textured with [`leaf`]. `paddle`: wide to near the tip.
fn broad_leaf(
    mb: &mut MeshBuilder,
    (base, yaw): (Vec3, f32),
    (len, lift, droop): (f32, f32, f32),
    width: f32,
    segs: usize,
    paddle: bool,
    color: Color,
) {
    let dir = vec3(yaw.cos(), 0.0, yaw.sin());
    let side = vec3(-dir.z, 0.0, dir.x);
    let p = |t: f32| base + dir * (len * t) + Vec3::Y * (lift * t - droop * t * t);
    let w = |t: f32| {
        if paddle {
            width * (t * 5.0).min(1.0).powf(0.6) * (1.0 - t.powi(3)).max(0.0).sqrt() + 0.004
        } else {
            width * (t * 4.0).clamp(0.3, 1.0) * (1.0 - t).powf(0.7) + 0.003
        }
    };
    for s in 0..segs {
        let (t0, t1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
        let (a0, a1) = (p(t0), p(t1));
        let edge = |a: Vec3, t: f32, s: f32| a + side * (s * w(t)) + Vec3::Y * (w(t) * 0.3);
        let (v0, v1) = (t0 * len * 2.0, t1 * len * 2.0);
        // Paler towards the tip, where the light comes through.
        let c = Color::new(
            color.r * (0.85 + 0.3 * t0),
            color.g * (0.85 + 0.3 * t0),
            color.b * (0.85 + 0.2 * t0),
            1.0,
        );
        mb.quad(
            [edge(a0, t0, -1.0), a0, a1, edge(a1, t1, -1.0)],
            [vec2(0.0, v0), vec2(0.5, v0), vec2(0.5, v1), vec2(0.0, v1)],
            c,
        );
        mb.quad(
            [a0, edge(a0, t0, 1.0), edge(a1, t1, 1.0), a1],
            [vec2(0.5, v0), vec2(1.0, v0), vec2(1.0, v1), vec2(0.5, v1)],
            c,
        );
    }
}

/// A banana plant: a thick green stem and great paddle leaves.
fn banana(
    trunks: &mut MeshBuilder,
    broad: &mut MeshBuilder,
    at: Vec3,
    height: f32,
    leaves: usize,
    seed: usize,
) {
    trunks.lathe(at, &[(0.0, 0.1), (height * 0.5, 0.075), (height, 0.045)], 10, rgb(150, 160, 84));
    let top = at + Vec3::Y * (height - 0.05);
    for k in 0..leaves {
        let age = k as f32 / leaves as f32;
        let yaw = k as f32 * 2.399_963 + rnd(seed + k, 11) * 0.5;
        let len = 1.0 + 0.45 * rnd(seed + k, 12);
        let shape = (len * (0.5 + 0.45 * age), len * (0.95 - 0.7 * age), len * (0.35 + 0.5 * age));
        let c = Color::new(0.42 + 0.1 * (1.0 - age), 0.66 + 0.08 * (1.0 - age), 0.24, 1.0);
        broad_leaf(broad, (top, yaw), shape, 0.2, 6, true, c);
    }
}

/// A rosette of strap leaves (a clivia, a bird's-nest fern).
fn rosette(broad: &mut MeshBuilder, at: Vec3, size: f32, leaves: usize, seed: usize, c: Color) {
    for k in 0..leaves {
        let up = rnd(seed + k, 13);
        let yaw = k as f32 * 2.399_963;
        let len = size * (0.75 + 0.4 * rnd(seed + k, 14));
        let shape = (len * (0.8 - 0.4 * up), len * (0.5 + 0.7 * up), len * (0.6 + 0.2 * up));
        let c = Color::new(c.r * (0.85 + 0.3 * up), c.g * (0.85 + 0.3 * up), c.b, 1.0);
        broad_leaf(broad, (at, yaw), shape, size * 0.1, 4, false, c);
    }
}

/// A flower facing `n`: petals round a heart.
fn flower(mb: &mut MeshBuilder, at: Vec3, n: Vec3, r: f32, petals: Color, heart: Color) {
    disc_facing(mb, at, n, r, 6, petals);
    disc_facing(mb, at + n * 0.004, n, r * 0.35, 5, heart);
}

/// A tall stem with a few leaves and a spike of flowers (a canna).
fn canna(broad: &mut MeshBuilder, plain: &mut MeshBuilder, at: Vec3, seed: usize, bloom: Color) {
    let h = 0.75 + 0.35 * rnd(seed, 15);
    for k in 0..4 {
        let yaw = k as f32 * 1.7 + rnd(seed + k, 16) * 0.6;
        let base = at + Vec3::Y * (0.08 + k as f32 * 0.12);
        let len = 0.5 + 0.1 * rnd(seed + k, 17);
        let c = Color::new(0.3, 0.52, 0.22, 1.0);
        broad_leaf(broad, (base, yaw), (len * 0.6, len * 0.9, len * 0.5), 0.085, 4, true, c);
    }
    tube(plain, at, at + Vec3::Y * h, 0.008, 4, rgb(96, 130, 60));
    for k in 0..5 {
        let a = k as f32 * 2.1;
        let root = at + Vec3::Y * (h - 0.03 + k as f32 * 0.035);
        let out = vec3(a.cos(), 0.6, a.sin()) * 0.11;
        let half = vec3(-a.sin(), 0.0, a.cos()) * 0.04;
        blade(plain, root, half, root + out, bloom, tone([bloom.r, bloom.g, bloom.b], 1.25));
    }
}

/// An orchid in a small pot: strap leaves and an arching spray of flowers.
fn orchid(plain: &mut MeshBuilder, at: Vec3, yaw: f32, petals: Color) {
    pot(plain, at, 0.065, 0.11, 10);
    let top = at + Vec3::Y * 0.1;
    let dir = vec3(yaw.cos(), 0.0, yaw.sin());
    let side = vec3(-dir.z, 0.0, dir.x);
    let green = [0.16, 0.36, 0.14];
    for (k, a) in [0.3f32, 1.9, 3.4, 4.9].into_iter().enumerate() {
        let d = vec3((yaw + a).cos(), 0.25, (yaw + a).sin());
        let half = vec3(-d.z, 0.0, d.x) * 0.022;
        let l = 0.16 + 0.03 * k as f32;
        blade(plain, top, half, top + d * l, tone(green, 0.8), tone(green, 1.2));
    }
    // The spray: a thin stem bending over, a flower at each joint.
    let stem = |t: f32| top + Vec3::Y * (0.5 * t - 0.2 * t * t) + dir * (0.26 * t * t);
    for k in 0..5 {
        let (t0, t1) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
        tube(plain, stem(t0), stem(t1), 0.003, 3, rgb(86, 120, 60));
        if k >= 1 {
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            let c = stem(t1) + side * (s * 0.02) - Vec3::Y * 0.012;
            let n = (dir + side * (s * 0.7) + Vec3::Y * 0.2).normalize_or_zero();
            flower(plain, c, n, 0.034, petals, rgb(190, 40, 110));
        }
    }
}

/// A terracotta pot of radius `r` with its soil.
fn pot(mb: &mut MeshBuilder, at: Vec3, r: f32, h: f32, segs: u32) {
    let profile = [
        (0.0, 0.0),
        (0.0, r * 0.64),
        (h * 0.84, r * 0.94),
        (h * 0.84, r * 1.08),
        (h, r * 1.1),
        (h, r * 0.92),
        (h * 0.92, r * 0.9),
    ];
    mb.lathe(at, &profile, segs, TERRACOTTA);
    mb.disc(at + Vec3::Y * h * 0.93, r * 0.9, segs, SOIL);
}

/// A square planter of painted boards with a ball on each corner post, as
/// orange trees are grown in, and its soil.
fn planter(mb: &mut MeshBuilder, at: Vec3, s: f32) {
    let paint = rgb(232, 234, 224);
    mb.cuboid(at + Vec3::Y * (s * 0.5 + 0.04), vec3(s, s, s), 0.0, paint, 1.0);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let c = at + vec3(sx * s * 0.5, 0.0, sz * s * 0.5);
        mb.cuboid(c + Vec3::Y * (s * 0.5 + 0.05), vec3(0.07, s + 0.1, 0.07), 0.0, paint, 1.0);
        ball(mb, c + Vec3::Y * (s + 0.14), 0.045, 8, paint);
    }
    // Rails round the top and the bottom of each side.
    for y in [0.1, s] {
        mb.cuboid(at + Vec3::Y * y, vec3(s + 0.03, 0.05, s + 0.03), 0.0, rgb(214, 218, 206), 1.0);
    }
    mb.disc(at + Vec3::Y * (s + 0.03), s * 0.46, 8, SOIL);
}

/// A clipped orange tree: a slim trunk and a round head of leaves and fruit.
fn orange_tree(plain: &mut MeshBuilder, leaves: &mut MeshBuilder, at: Vec3, n: usize, seed: usize) {
    let c = at + Vec3::Y * 1.0;
    let r = 0.4;
    tube(plain, at, c, 0.028, 7, rgb(96, 74, 52));
    // A dark heart, so the head is not seen through.
    ball(leaves, c, r * 0.8, 10, rgb(22, 52, 22));
    let green = [0.16, 0.4, 0.14];
    for k in 0..n {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
        let ring = (1.0 - y * y).sqrt();
        let a = k as f32 * 2.399_963;
        let d = vec3(a.cos() * ring, y, a.sin() * ring);
        let across = d.cross(Vec3::Y + Vec3::X * 0.3).normalize_or_zero();
        let lean = across * (rnd(seed + k, 18) - 0.5) + d.cross(across) * (rnd(seed + k, 19) - 0.5);
        let root = c + d * (r * 0.74);
        let h = rnd(seed + k, 20);
        blade(
            leaves,
            root,
            across * 0.05,
            root + (d + lean * 1.2).normalize_or_zero() * 0.17,
            tone(green, 0.7 + 0.3 * h),
            tone(green, 1.1 + 0.5 * h),
        );
        if k % 11 == 5 {
            ball(plain, c + d * (r * 0.95), 0.04, 8, rgb(240, 140, 30));
        }
    }
}

/// A basket of ferns and trailing ivy hanging on chains from the roof.
fn basket(plain: &mut MeshBuilder, leaves: &mut MeshBuilder, at: Vec3, seed: usize, rich: bool) {
    let moss = rgb(92, 78, 44);
    plain.lathe(at, &[(0.0, 0.0), (0.02, 0.1), (0.09, 0.18), (0.17, 0.21), (0.18, 0.2)], 12, moss);
    plain.disc(at + Vec3::Y * 0.165, 0.2, 12, SOIL);
    // Three chains to a ring, and a rod up to the roof.
    let hook = at + Vec3::Y * 0.5;
    let chain = rgb(60, 62, 58);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        tube(plain, at + vec3(a.cos() * 0.2, 0.17, a.sin() * 0.2), hook, 0.004, 3, chain);
    }
    tube(plain, hook, vec3(at.x, roof_y(at.z) - 0.06, at.z), 0.005, 4, chain);
    fern(
        leaves,
        at + Vec3::Y * 0.2,
        0.42,
        if rich { 8 } else { 6 },
        if rich { 5 } else { 4 },
        seed,
    );
    // Ivy trailing over the rim, with a few flowers.
    let strings = if rich { 7 } else { 4 };
    let ivy = [0.14, 0.34, 0.16];
    for s in 0..strings {
        let a = s as f32 / strings as f32 * TAU + rnd(seed + s, 21);
        let out = vec3(a.cos(), 0.0, a.sin());
        let across = vec3(-out.z, 0.0, out.x);
        let len = 0.25 + 0.3 * rnd(seed + s, 22);
        let joints = (len / 0.075) as usize;
        let p = |k: usize| {
            let t = k as f32 / joints as f32;
            at + out * (0.2 + 0.05 * (t * 2.5).min(1.0))
                + Vec3::Y * (0.17 - len * t)
                + across * ((t * 9.0 + a).sin() * 0.025)
        };
        for k in 0..joints {
            let s2 = if k % 2 == 0 { 1.0 } else { -1.0 };
            let h = rnd(seed * 5 + s * 17 + k, 23);
            let tip = p(k) + across * (s2 * 0.065) + out * 0.03 - Vec3::Y * 0.035;
            let (dark, pale) = (tone(ivy, 0.8 + 0.3 * h), tone(ivy, 1.2 + 0.5 * h));
            blade(leaves, p(k), Vec3::Y * 0.03, tip, dark, pale);
            if k % 4 == 3 {
                let bloom = [rgb(226, 60, 110), rgb(250, 240, 250)][(s + k) % 2];
                blade(plain, p(k), across * 0.02, p(k) + out * 0.04 - Vec3::Y * 0.06, bloom, bloom);
            }
        }
    }
}

// --- Furniture -----------------------------------------------------------------

/// A garden bench: cast-iron ends with scrolled arms, teak slats.
/// `yaw` 0 faces +Z.
fn bench(iron: &mut MeshBuilder, wood: &mut MeshBuilder, at: Vec3, yaw: f32, width: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let (right, front) = (rot * Vec3::X, rot * Vec3::Z);
    let teak = rgb(168, 118, 70);
    for sx in [-1.0f32, 1.0] {
        let x = sx * (width / 2.0 - 0.03);
        // The legs and the back's upright, in one sweep.
        tube(iron, p(x, 0.0, 0.26), p(x, 0.42, 0.22), 0.016, 6, GREEN_IRON);
        tube(iron, p(x, 0.0, -0.24), p(x, 0.42, -0.2), 0.016, 6, GREEN_IRON);
        tube(iron, p(x, 0.42, -0.2), p(x, 0.92, -0.3), 0.016, 6, GREEN_IRON);
        tube(iron, p(x, 0.4, 0.22), p(x, 0.4, -0.2), 0.014, 6, GREEN_IRON);
        // The arm, ending in a scroll, on an S of strap iron.
        tube(iron, p(x, 0.66, -0.25), p(x, 0.66, 0.2), 0.014, 6, GREEN_IRON);
        flat_arc(
            iron,
            p(x, 0.6, 0.2),
            (front, Vec3::Y),
            (0.04, 0.062),
            (0.0, TAU),
            10,
            (right * sx, GREEN_IRON),
        );
        flat_arc(
            iron,
            p(x, 0.53, 0.02),
            (front, Vec3::Y),
            (0.09, 0.11),
            (0.0, TAU),
            12,
            (right * sx, GREEN_IRON),
        );
        flat_arc(
            iron,
            p(x, 0.2, 0.01),
            (front, Vec3::Y),
            (0.13, 0.15),
            (0.0, TAU),
            12,
            (right * sx, GREEN_IRON),
        );
    }
    // The slats of the seat and of the back.
    for k in 0..6 {
        let z = -0.17 + k as f32 * 0.078;
        wood.cuboid(p(0.0, 0.43, z), vec3(width, 0.022, 0.062), yaw, teak, 1.0);
    }
    for k in 0..4 {
        let t = k as f32 / 3.0;
        let c = p(0.0, 0.56 + t * 0.32, -0.215 - t * 0.068);
        wood.cuboid(c, vec3(width, 0.066, 0.02), yaw, teak, 1.0);
    }
}

/// A bistro chair of bent iron rod. `yaw` 0 faces +Z.
fn bistro_chair(mb: &mut MeshBuilder, at: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let c = GREEN_IRON;
    mb.lathe(at + Vec3::Y * 0.44, &[(0.0, 0.17), (0.012, 0.185), (0.024, 0.175)], 14, c);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        tube(mb, p(sx * 0.12, 0.44, sz * 0.12), p(sx * 0.19, 0.0, sz * 0.19), 0.009, 5, c);
    }
    // The back: a hoop of rod, a heart of strap iron in it.
    let arch = |t: f32| {
        let a = t * PI;
        p(-0.16 * a.cos(), 0.45 + 0.45 * a.sin(), -0.15 - 0.05 * a.sin())
    };
    for k in 0..8 {
        tube(mb, arch(k as f32 / 8.0), arch((k + 1) as f32 / 8.0), 0.009, 5, c);
    }
    for sx in [-1.0f32, 1.0] {
        flat_arc(
            mb,
            p(sx * 0.052, 0.7, -0.19),
            (rot * Vec3::X, Vec3::Y),
            (0.04, 0.054),
            (0.0, TAU),
            10,
            (rot * Vec3::Z, c),
        );
    }
    tube(mb, p(0.0, 0.46, -0.15), p(0.0, 0.66, -0.185), 0.007, 4, c);
}

/// A zinc watering can. `yaw` 0 points its spout along +X.
fn watering_can(mb: &mut MeshBuilder, at: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let zinc = rgb(168, 176, 174);
    mb.lathe(
        at,
        &[(0.0, 0.0), (0.0, 0.1), (0.01, 0.105), (0.22, 0.095), (0.23, 0.1), (0.23, 0.086)],
        14,
        zinc,
    );
    mb.disc(at + Vec3::Y * 0.2, 0.09, 14, rgb(40, 46, 48));
    // The spout and its rose.
    let (from, to) = (p(0.08, 0.05, 0.0), p(0.34, 0.27, 0.0));
    tube(mb, from, to, 0.016, 6, zinc);
    let d = (to - from).normalize_or_zero();
    tube(mb, to, to + d * 0.045, 0.036, 8, zinc);
    disc_facing(mb, to + d * 0.046, d, 0.036, 8, rgb(120, 128, 126));
    // The handle over the top and the one at the back.
    for k in 0..6 {
        let a = |k: usize| k as f32 / 6.0 * PI;
        let q = |k: usize| p(0.09 * a(k).cos(), 0.23 + 0.09 * a(k).sin(), 0.0);
        tube(mb, q(k), q(k + 1), 0.007, 4, zinc);
        let b = |k: usize| k as f32 / 6.0 * PI - PI / 2.0;
        let r = |k: usize| p(-0.1 - 0.08 * b(k).cos(), 0.13 + 0.08 * b(k).sin(), 0.0);
        tube(mb, r(k), r(k + 1), 0.007, 4, zinc);
    }
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((tiles_px, garden_px), (brick_px, sky_px)) =
        both(|| both(tiles, garden), || both(brick, sky));
    let tiles_tex = Some(kit.texture(tiles_px, true));
    let garden_tex = Some(kit.texture(garden_px, true));
    let brick_tex = Some(kit.texture(brick_px, true));
    let sky_tex = Some(kit.texture(sky_px, false));
    let leaf_tex = Some(kit.texture(leaf(), true));
    let quarry_tex = Some(kit.texture(quarry(), true));

    // Daylight: the sun over the front wall, the blue of the sky from the
    // other sides, and the lamps over the table.
    let mut lights = table_lights(vec3(1.0, 0.93, 0.8), table);
    lights.push(light(-SUN * 10.0, vec3(1.0, 0.93, 0.76), 46.0, false));
    for x in [-3.2f32, 0.0, 3.2] {
        lights.push(light(vec3(x, 2.2, -HZ - 1.6), vec3(0.6, 0.76, 0.98), 0.8, false));
    }
    lights.push(light(vec3(HX + 1.6, 2.0, 0.0), vec3(0.66, 0.8, 0.98), 0.9, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.56, 0.62, 0.64), table, 1.5);
    let cell = cell(quality);
    // The planting beds, the bench and the potting bench cast shadows.
    for sx in [-1.0f32, 1.0] {
        lit.occlude_box(vec3(sx * 3.4, BED / 2.0, -HZ + 0.4), vec3(4.2, BED, 0.8));
    }
    lit.occlude_box(vec3(2.6, 0.45, HZ - 0.38), vec3(1.8, 0.9, 0.6));

    // The floor: plain quarry tiles laid on the diagonal round the table,
    // inside a dark border; patterned encaustic tiles from there to the
    // walls.
    const FIELD: Vec2 = vec2(3.2, 2.4);
    let patch = |mb: &mut MeshBuilder, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, c: Color| {
        let (nx, nz) = (((x1 - x0) / cell).ceil() as u32, ((z1 - z0) / cell).ceil() as u32);
        let first = mb.len();
        mb.grid(vec3(x0, y, z1), vec3(x1 - x0, 0.0, 0.0), vec3(0.0, 0.0, z0 - z1), nx, nz, c, 1.0);
        for v in &mut mb.vertices[first..] {
            v.uv = vec2(v.position.x, v.position.z);
        }
    };
    let mut floor = MeshBuilder::default();
    patch(&mut floor, -HX, HX, FIELD.y, HZ, 0.0, WHITE);
    patch(&mut floor, -HX, HX, -HZ, -FIELD.y, 0.0, WHITE);
    patch(&mut floor, -HX, -FIELD.x, -FIELD.y, FIELD.y, 0.0, WHITE);
    patch(&mut floor, FIELD.x, HX, -FIELD.y, FIELD.y, 0.0, WHITE);
    for v in &mut floor.vertices {
        v.uv *= 0.8;
    }
    lit.floor(kit, floor, tiles_tex, 0.1, (0.3, 50.0, 0.2));
    let mut field = MeshBuilder::default();
    patch(&mut field, -FIELD.x, FIELD.x, -FIELD.y, FIELD.y, 0.0, WHITE);
    for v in &mut field.vertices {
        v.uv /= 0.8;
    }
    lit.floor(kit, field, quarry_tex, 0.1, (0.3, 50.0, 0.2));
    let mut border = MeshBuilder::default();
    let dark = rgb(52, 50, 54);
    let (bx, bz, bw) = (FIELD.x, FIELD.y, 0.1);
    patch(&mut border, -bx, bx, bz - bw, bz, 0.002, dark);
    patch(&mut border, -bx, bx, -bz, -bz + bw, 0.002, dark);
    patch(&mut border, -bx, -bx + bw, -bz + bw, bz - bw, 0.002, dark);
    patch(&mut border, bx - bw, bx, -bz + bw, bz - bw, 0.002, dark);
    lit.add(kit, border, None);

    let mut brickwork = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut leaves = MeshBuilder::default();
    let mut broad = MeshBuilder::default();
    let mut water = MeshBuilder::default();
    let mut view = MeshBuilder::default();
    let mut above = MeshBuilder::default();
    let mut panes = MeshBuilder::default();
    let mut sunlight = MeshBuilder::default();
    let walls = walls();
    let glass = Color::new(0.82, 0.93, 1.0, 0.07);
    const BRICK_UV: f32 = 1.0 / 0.62;

    // Three walls of glass on a brick plinth: a mullion every metre, slim
    // glazing bars between, an arched light over each bay.
    for (i, w) in walls.iter().enumerate() {
        let wide = w.length + 2.0 * 2.2 + 2.0;
        backdrop(&mut view, w, 2.2, -1.5, 6.5, i == 1, wide / 8.0);
        if i == 2 {
            continue;
        }
        // (The garden is beyond every wall: the sky shows over the house too.)
        // The doors to the garden are in the middle of the right-hand wall.
        let door = (i == 3).then_some((HZ - 1.0, HZ + 1.0));
        match door {
            Some((a, b)) => {
                band(&mut brickwork, w, 0.0, a, 0.0, PLINTH, cell, WHITE, BRICK_UV);
                band(&mut brickwork, w, b, w.length, 0.0, PLINTH, cell, WHITE, BRICK_UV);
                for (from, to) in [(0.0, a), (b, w.length)] {
                    let mid = (from + to) / 2.0;
                    let size = vec3(to - from, 0.05, 0.22);
                    wall_box(&mut plain, w, mid, PLINTH + 0.025, 0.07, size, STONE);
                }
            }
            None => {
                band(&mut brickwork, w, 0.0, w.length, 0.0, PLINTH, cell, WHITE, BRICK_UV);
                let size = vec3(w.length, 0.05, 0.22);
                wall_box(&mut plain, w, w.length / 2.0, PLINTH + 0.025, 0.07, size, STONE);
            }
        }
        let bays = w.length.round() as usize;
        let tall = EAVES - PLINTH;
        for k in 0..bays {
            let a = k as f32;
            let in_door = door.is_some_and(|(from, to)| a + 0.5 > from && a + 0.5 < to);
            if k > 0 && !door.is_some_and(|(from, to)| a > from && a < to) {
                let size = vec3(0.07, tall, 0.09);
                wall_box(&mut iron, w, a, PLINTH + tall / 2.0, 0.03, size, WHITE_IRON);
            }
            // The arch over the bay, and the bar under its crown.
            if medium {
                let c = w.start + w.along * (a + 0.5) + Vec3::Y * TRANSOM + w.inward * 0.02;
                flat_arc(
                    &mut iron,
                    c,
                    (w.along, Vec3::Y),
                    (0.43, 0.47),
                    (0.0, PI),
                    if detailed { 10 } else { 6 },
                    (w.inward, WHITE_IRON),
                );
            }
            if in_door {
                continue;
            }
            let bars: &[f32] = if medium { &[1.0 / 3.0, 2.0 / 3.0] } else { &[0.5] };
            for f in bars {
                let size = vec3(0.022, TRANSOM - PLINTH, 0.035);
                let y = (PLINTH + TRANSOM) / 2.0;
                wall_box(&mut iron, w, a + f, y, 0.012, size, WHITE_IRON);
            }
        }
        // The rails: over the tall lights and under the roof.
        let mid = w.length / 2.0;
        wall_box(&mut iron, w, mid, TRANSOM, 0.025, vec3(w.length, 0.05, 0.07), WHITE_IRON);
        wall_box(&mut iron, w, mid, EAVES - 0.05, 0.05, vec3(w.length, 0.12, 0.13), WHITE_IRON);
        // A faint sheen on the glass.
        let first = panes.len();
        band(&mut panes, w, 0.0, w.length, PLINTH, EAVES, 1.0, glass, 1.0);
        for v in &mut panes.vertices[first..] {
            v.position -= w.inward * 0.01;
        }
    }
    // The corner posts.
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let c = vec3(sx * (HX - 0.05), EAVES / 2.0, sz * (HZ - 0.05));
        iron.cuboid(c, vec3(0.13, EAVES, 0.13), 0.0, WHITE_IRON, 1.0);
    }

    // The double doors: iron frames, a kick panel, brass handles, a step.
    {
        let w = &walls[3];
        let paint = rgb(226, 230, 220);
        for (k, a) in [HZ - 1.0, HZ - 0.03, HZ + 0.03, HZ + 1.0].into_iter().enumerate() {
            let wide = if k == 0 || k == 3 { 0.09 } else { 0.06 };
            let size = vec3(wide, TRANSOM, 0.08);
            wall_box(&mut iron, w, a, TRANSOM / 2.0, 0.03, size, WHITE_IRON);
        }
        for s in [-1.0f32, 1.0] {
            let mid = HZ + s * 0.5;
            wall_box(&mut iron, w, mid, 0.2, 0.02, vec3(0.92, 0.4, 0.05), paint);
            wall_box(&mut iron, w, mid, 0.2, 0.05, vec3(0.7, 0.24, 0.012), WHITE_IRON);
            wall_box(&mut iron, w, mid, 1.05, 0.02, vec3(0.92, 0.05, 0.05), WHITE_IRON);
            let size = vec3(0.022, TRANSOM - 0.4, 0.035);
            wall_box(&mut iron, w, mid, 0.4 + (TRANSOM - 0.4) / 2.0, 0.012, size, WHITE_IRON);
            // The handle: a brass lever on a long plate.
            let at = w.start + w.along * (HZ + s * 0.1) + Vec3::Y * 1.05 + w.inward * 0.075;
            metal.cuboid(at, vec3(0.012, 0.2, 0.035), 0.0, rgb(214, 170, 84), 1.0);
            let lever = at + w.inward * 0.04;
            tube(&mut metal, at, lever, 0.008, 6, rgb(214, 170, 84));
            tube(&mut metal, lever, lever + w.along * (s * 0.1), 0.008, 6, rgb(214, 170, 84));
        }
        wall_box(&mut plain, w, HZ, 0.02, 0.12, vec3(2.1, 0.04, 0.3), STONE);
        let first = panes.len();
        band(&mut panes, w, HZ - 1.0, HZ + 1.0, 0.4, PLINTH, 1.0, glass, 1.0);
        for v in &mut panes.vertices[first..] {
            v.position -= w.inward * 0.01;
        }
    }

    // The brick wall of the house on the left, to the top of its gable.
    {
        let w = &walls[2];
        band(&mut brickwork, w, 0.0, w.length, 0.0, EAVES, cell, WHITE, BRICK_UV);
        let rows = 5;
        for j in 0..rows {
            let (y0, y1) = (
                EAVES + (RIDGE - EAVES) * j as f32 / rows as f32,
                EAVES + (RIDGE - EAVES) * (j + 1) as f32 / rows as f32,
            );
            let half = |y: f32| HZ * (RIDGE - y) / (RIDGE - EAVES);
            let cols = 8;
            for k in 0..cols {
                let (f0, f1) = (k as f32 / cols as f32, (k + 1) as f32 / cols as f32);
                let p = |f: f32, y: f32| vec3(-HX, y, half(y) * (1.0 - 2.0 * f));
                let uv = |q: Vec3| vec2((HZ - q.z) * BRICK_UV, -q.y * BRICK_UV);
                let q = [p(f0, y0), p(f1, y0), p(f1, y1), p(f0, y1)];
                brickwork.quad(q, q.map(uv), WHITE);
            }
        }
        // A stone string course at the eaves, and a skirting.
        wall_box(&mut plain, w, HZ, EAVES, 0.04, vec3(2.0 * HZ, 0.12, 0.1), STONE);
        wall_box(&mut plain, w, HZ, 0.09, 0.025, vec3(2.0 * HZ, 0.18, 0.05), STONE);
        // A round window high in the gable.
        let c = vec3(-HX + 0.012, EAVES + 0.52, 0.0);
        disc_facing(&mut above, c, Vec3::X, 0.34, 20, Color::new(0.8, 0.86, 0.95, 1.0));
        let frame = (Vec3::Z, Vec3::Y);
        flat_arc(&mut plain, c, frame, (0.33, 0.43), (0.0, TAU), 20, (Vec3::X, STONE));
        for a in [0.0f32, PI / 2.0] {
            let d = (Vec3::Z * a.cos() + Vec3::Y * a.sin()) * 0.34;
            bar(&mut iron, c - d + Vec3::X * 0.01, c + d + Vec3::X * 0.01, 0.025, 0.02, WHITE_IRON);
        }
    }

    // The glazed roof: a rafter on every mullion, slim bars between, two
    // purlins and the ridge; every second pair of rafters is a truss with
    // an arched rib on columns and rings in its spandrels.
    let truss = |x: f32| ((x.abs() - 1.5) % 2.0).abs() < 0.01 && x.abs() < HX - 0.5;
    for k in 0..=11 {
        let x = -HX + k as f32;
        let heavy = truss(x);
        let (bw, bh) = if heavy { (0.07, 0.12) } else { (0.05, 0.08) };
        for sz in [-1.0f32, 1.0] {
            let foot = vec3(x, EAVES - bh / 2.0, sz * HZ);
            let head = vec3(x, RIDGE - bh / 2.0, 0.0);
            bar(&mut iron, foot, head, bw, bh, WHITE_IRON);
            if medium && k < 11 {
                for f in [1.0f32 / 3.0, 2.0 / 3.0] {
                    let o = vec3(f, 0.01, 0.0);
                    bar(&mut iron, foot + o, head + o, 0.022, 0.035, WHITE_IRON);
                }
            }
        }
        if !heavy {
            continue;
        }
        let rib_y = |z: f32| 3.6 - 1.5 * (z / HZ) * (z / HZ);
        let steps = if detailed { 12 } else { 8 };
        for s in 0..steps {
            let z = |s: i32| -3.92 + 7.84 * s as f32 / steps as f32;
            let (z0, z1) = (z(s), z(s + 1));
            bar(&mut iron, vec3(x, rib_y(z0), z0), vec3(x, rib_y(z1), z1), 0.05, 0.06, WHITE_IRON);
        }
        for sz in [-1.0f32, 1.0] {
            // Rings in the spandrel, smaller towards the ridge.
            if medium {
                for z in [3.35f32, 2.72, 2.2] {
                    let (lo, hi) = (rib_y(z) + 0.03, roof_y(z) - 0.12);
                    let r = (hi - lo) / 2.0;
                    let c = vec3(x, (lo + hi) / 2.0, sz * z);
                    let plane = (Vec3::Z, Vec3::Y);
                    flat_arc(
                        &mut iron,
                        c,
                        plane,
                        (r - 0.022, r),
                        (0.0, TAU),
                        10,
                        (Vec3::X, WHITE_IRON),
                    );
                }
            }
            // The column the truss stands on, with a capital and a foot.
            let c = vec3(x, PLINTH + 0.05, sz * (HZ - 0.1));
            let segs = if detailed { 10 } else { 6 };
            let profile = [
                (0.0, 0.07),
                (0.06, 0.07),
                (0.09, 0.042),
                (1.22, 0.036),
                (1.25, 0.05),
                (1.27, 0.036),
                (1.33, 0.075),
                (1.37, 0.075),
            ];
            iron.lathe(c, &profile, segs, WHITE_IRON);
        }
    }
    for sz in [-1.0f32, 1.0] {
        for f in [1.0f32 / 3.0, 2.0 / 3.0] {
            let z = sz * HZ * f;
            let y = roof_y(z) - 0.13;
            bar(&mut iron, vec3(-HX, y, z), vec3(HX, y, z), 0.05, 0.06, WHITE_IRON);
        }
    }
    bar(&mut iron, vec3(-HX, RIDGE - 0.1, 0.0), vec3(HX, RIDGE - 0.1, 0.0), 0.1, 0.14, WHITE_IRON);
    // The glass gable over the doors: bars fanning out like a sunrise.
    {
        let c = vec3(HX - 0.03, EAVES, 0.0);
        for k in 1..8 {
            let a = k as f32 / 8.0 * PI;
            let d = vec3(0.0, a.sin(), a.cos());
            // To where the ray meets the rafters.
            let reach = (RIDGE - EAVES) / (d.y + (RIDGE - EAVES) / HZ * d.z.abs());
            bar(&mut iron, c + d * 0.42, c + d * (reach - 0.04), 0.03, 0.03, WHITE_IRON);
        }
        flat_arc(
            &mut iron,
            c,
            (Vec3::Z, Vec3::Y),
            (0.38, 0.44),
            (0.0, PI),
            12,
            (-Vec3::X, WHITE_IRON),
        );
        let n = panes.push(vec3(HX + 0.01, RIDGE, 0.0), Vec2::ZERO, -Vec3::X, glass);
        let a = panes.push(vec3(HX + 0.01, EAVES, -HZ), Vec2::ZERO, -Vec3::X, glass);
        let b = panes.push(vec3(HX + 0.01, EAVES, HZ), Vec2::ZERO, -Vec3::X, glass);
        panes.indices.extend_from_slice(&[n, a, b]);
    }
    for sz in [-1.0f32, 1.0] {
        let (e, r) = (vec3(0.0, EAVES + 0.02, sz * HZ), vec3(0.0, RIDGE + 0.02, 0.0));
        let x = Vec3::X * HX;
        panes.quad([e - x, e + x, r + x, r - x], [Vec2::ZERO; 4], glass);
    }
    // The sky over the roof.
    above.quad(
        [vec3(-8.8, 6.5, 7.3), vec3(8.8, 6.5, 7.3), vec3(8.8, 6.5, -7.3), vec3(-8.8, 6.5, -7.3)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );

    // The raised beds along the back wall, either side of the bench.
    for sx in [-1.0f32, 1.0] {
        let (x0, x1) = (sx * 1.25, sx * (HX - 0.02));
        let c = vec3((x0 + x1) / 2.0, BED / 2.0, -HZ + 0.4);
        let size = vec3((x1 - x0).abs(), BED, 0.76);
        brickwork.cuboid(c, size, 0.0, WHITE, BRICK_UV);
        let cope = vec3(size.x + 0.06, 0.05, 0.1);
        plain.cuboid(c + vec3(0.0, BED / 2.0 + 0.025, 0.36), cope, 0.0, STONE, 1.0);
        let end = vec3(0.1, 0.05, 0.82);
        plain.cuboid(vec3(x0, BED + 0.025, -HZ + 0.4), end, 0.0, STONE, 1.0);
        plain.cuboid(c + Vec3::Y * (BED / 2.0 + 0.012), size * vec3(1.0, 0.0, 1.0), 0.0, SOIL, 1.0);
    }
    let soil = |x: f32, z: f32| vec3(x, BED + 0.02, z);
    let (fronds, pairs) = match quality {
        Quality::Low => (7, 7),
        Quality::Medium => (9, 9),
        _ => (12, 10),
    };
    let (fern_fronds, fern_pairs) = match quality {
        Quality::Low => (6, 4),
        Quality::Medium => (8, 5),
        _ => (9, 7),
    };
    // Left bed: a tall palm in the corner, a banana, ferns and cannas.
    palm(&mut plain, &mut leaves, soil(-4.75, -3.55), 1.75, (fronds, pairs), 1.5, 1);
    banana(&mut plain, &mut broad, soil(-3.2, -3.6), 0.85, if medium { 8 } else { 6 }, 2);
    fern(&mut leaves, soil(-2.0, -3.55), 0.62, fern_fronds, fern_pairs, 3);
    fern(&mut leaves, soil(-4.0, -3.4), 0.55, fern_fronds, fern_pairs, 4);
    // Right bed: a fan palm, a cycad-like low palm, ferns and cannas.
    fan_palm(&mut plain, &mut leaves, soil(4.7, -3.55), 1.45, if medium { 11 } else { 8 }, 15, 5);
    palm(&mut plain, &mut leaves, soil(3.1, -3.6), 0.4, (fronds, pairs), 1.05, 6);
    fern(&mut leaves, soil(1.9, -3.55), 0.6, fern_fronds, fern_pairs, 7);
    if medium {
        rosette(&mut broad, soil(-2.6, -3.35), 0.5, 10, 8, Color::new(0.3, 0.56, 0.24, 1.0));
        rosette(&mut broad, soil(3.95, -3.4), 0.55, 10, 9, Color::new(0.36, 0.6, 0.3, 1.0));
        for (k, (x, z)) in [(-1.6f32, -3.75f32), (-3.75, -3.78), (2.5, -3.78), (4.2, -3.75)]
            .into_iter()
            .enumerate()
        {
            let bloom = [rgb(226, 52, 40), rgb(250, 170, 40)][k % 2];
            canna(&mut broad, &mut plain, soil(x, z), 20 + k, bloom);
        }
    }

    if detailed {
        for (k, (x, z)) in
            [(-4.6f32, -3.3f32), (-1.55, -3.4), (2.6, -3.38), (4.55, -3.3)].into_iter().enumerate()
        {
            fern(&mut leaves, soil(x, z), 0.4, 7, 5, 90 + k);
        }
    }

    // The bench between the beds, with a pot of ferns either side.
    bench(&mut iron, &mut plain, vec3(0.0, 0.0, -HZ + 0.52), 0.0, 1.5);
    for sx in [-1.0f32, 1.0] {
        let at = vec3(sx * 0.98, 0.0, -HZ + 0.42);
        pot(&mut plain, at, 0.16, 0.3, 14);
        fern(&mut leaves, at + Vec3::Y * 0.28, 0.42, fern_fronds, fern_pairs, 30 + sx as usize);
    }

    // Along the front wall: orange trees in planters, a potting bench.
    for (k, x) in [-3.55f32, -2.15, -0.75].into_iter().enumerate() {
        let at = vec3(x, 0.0, HZ - 0.5);
        planter(&mut plain, at, 0.5);
        let leafage = match quality {
            Quality::Low => 60,
            Quality::Medium => 100,
            _ => 130,
        };
        orange_tree(&mut plain, &mut leaves, at + Vec3::Y * 0.53, leafage, 40 + k * 200);
    }
    {
        // The potting bench: a board on trestle legs, a shelf below and a
        // back with a shelf above.
        let pine = rgb(186, 156, 112);
        let (cx, cz) = (2.6, HZ - 0.4);
        plain.cuboid(vec3(cx, 0.86, cz), vec3(1.8, 0.045, 0.58), 0.0, pine, 1.0);
        plain.cuboid(vec3(cx, 0.26, cz), vec3(1.66, 0.03, 0.46), 0.0, rgb(160, 132, 94), 1.0);
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let c = vec3(cx + sx * 0.84, 0.42, cz + sz * 0.24);
            plain.cuboid(c, vec3(0.06, 0.84, 0.06), 0.0, rgb(150, 122, 86), 1.0);
        }
        plain.cuboid(vec3(cx, 0.8, cz), vec3(1.7, 0.08, 0.5), 0.0, rgb(150, 122, 86), 1.0);
        for sx in [-1.0f32, 1.0] {
            let c = vec3(cx + sx * 0.86, 1.2, cz + 0.25);
            plain.cuboid(c, vec3(0.05, 0.66, 0.05), 0.0, rgb(150, 122, 86), 1.0);
        }
        plain.cuboid(vec3(cx, 1.5, cz + 0.2), vec3(1.8, 0.03, 0.2), 0.0, pine, 1.0);
        // Pots stacked and standing, a tray of seedlings, tools.
        let top = |x: f32, z: f32| vec3(cx + x, 0.883, cz + z);
        for k in 0..3 {
            pot(&mut plain, top(-0.7, 0.05) + Vec3::Y * (k as f32 * 0.05), 0.085, 0.14, 12);
        }
        pot(&mut plain, top(-0.45, -0.08), 0.07, 0.12, 12);
        pot(&mut plain, top(0.72, 0.02), 0.11, 0.2, 12);
        fern(&mut leaves, top(0.72, 0.02) + Vec3::Y * 0.18, 0.3, fern_fronds, fern_pairs, 50);
        if medium {
            plain.cuboid(top(0.1, -0.02) + Vec3::Y * 0.03, vec3(0.5, 0.06, 0.3), 0.0, pine, 1.0);
            plain.cuboid(top(0.1, -0.02) + Vec3::Y * 0.052, vec3(0.46, 0.02, 0.26), 0.0, SOIL, 1.0);
            for k in 0..24 {
                let at = top(-0.1 + (k % 6) as f32 * 0.08, -0.11 + (k / 6) as f32 * 0.06);
                let a = k as f32 * 1.3;
                let out = vec3(a.cos() * 0.025, 0.05, a.sin() * 0.025);
                let half = vec3(-a.sin(), 0.0, a.cos()) * 0.012;
                let c = [0.3, 0.62, 0.2];
                blade(
                    &mut leaves,
                    at + Vec3::Y * 0.062,
                    half,
                    at + out,
                    tone(c, 0.8),
                    tone(c, 1.2),
                );
            }
            // A trowel lying on the bench.
            let t = top(-0.25, 0.14) + Vec3::Y * 0.012;
            tube(&mut plain, t, t + vec3(0.11, 0.0, 0.02), 0.012, 6, rgb(120, 70, 36));
            let blade_at = t + vec3(0.19, -0.004, 0.035);
            metal.cuboid(blade_at, vec3(0.13, 0.004, 0.06), 0.18, rgb(150, 156, 158), 1.0);
            // Orchids on the shelf above.
            for (k, x) in [-0.6f32, 0.0, 0.55].into_iter().enumerate() {
                let c = [rgb(250, 246, 250), rgb(236, 130, 190), rgb(250, 226, 120)][k];
                orchid(&mut plain, vec3(cx + x, 1.515, cz + 0.2), 4.4 + k as f32 * 0.5, c);
            }
            // Under the bench: a crate, sacks of pots.
            plain.cuboid(vec3(cx - 0.4, 0.42, cz), vec3(0.5, 0.28, 0.36), 0.0, pine, 1.0);
            for k in 0..4 {
                pot(&mut plain, vec3(cx + 0.2 + k as f32 * 0.17, 0.275, cz), 0.07, 0.13, 10);
            }
        }
        watering_can(&mut metal, vec3(cx + 1.3, 0.0, cz - 0.05), 2.5);
    }

    // Tall palms in great pots in the two front corners.
    for (k, x) in [-4.85f32, 4.85].into_iter().enumerate() {
        let at = vec3(x, 0.0, HZ - 0.6);
        pot(&mut plain, at, 0.3, 0.52, if detailed { 20 } else { 12 });
        if k == 0 {
            palm(&mut plain, &mut leaves, at + Vec3::Y * 0.48, 1.55, (fronds, pairs), 1.4, 60);
        } else {
            let fans = if medium { 10 } else { 7 };
            fan_palm(&mut plain, &mut leaves, at + Vec3::Y * 0.48, 1.3, fans, 15, 61);
        }
    }
    // By the doors: a bistro table and two chairs, a potted fern.
    {
        let at = vec3(HX - 1.0, 0.0, -2.3);
        iron.lathe(
            at,
            &[(0.0, 0.21), (0.02, 0.21), (0.045, 0.05), (0.1, 0.024), (0.66, 0.02), (0.7, 0.07)],
            if detailed { 16 } else { 10 },
            GREEN_IRON,
        );
        let marble = rgb(236, 232, 224);
        plain.lathe(
            at + Vec3::Y * 0.7,
            &[(0.0, 0.3), (0.006, 0.31), (0.022, 0.31), (0.028, 0.3)],
            if detailed { 24 } else { 14 },
            marble,
        );
        bistro_chair(&mut iron, at + vec3(-0.3, 0.0, -0.52), 0.5);
        bistro_chair(&mut iron, at + vec3(-0.42, 0.0, 0.5), 2.5);
        if medium {
            orchid(&mut plain, at + vec3(0.05, 0.728, 0.04), 1.0, rgb(250, 246, 250));
            // Two cups on saucers.
            for (x, z) in [(-0.14f32, -0.12f32), (-0.12, 0.16)] {
                let c = at + vec3(x, 0.73, z);
                plain.lathe(c, &[(0.0, 0.03), (0.005, 0.055), (0.008, 0.055)], 10, WHITE);
                plain.lathe(c, &[(0.006, 0.02), (0.05, 0.034), (0.05, 0.028)], 10, WHITE);
                plain.disc(c + Vec3::Y * 0.042, 0.03, 10, rgb(96, 56, 30));
            }
        }
        let at = vec3(HX - 0.5, 0.0, 1.9);
        pot(&mut plain, at, 0.22, 0.4, 14);
        fern(&mut leaves, at + Vec3::Y * 0.37, 0.6, fern_fronds, fern_pairs, 70);
        let at = vec3(HX - 0.45, 0.0, -1.35);
        pot(&mut plain, at, 0.17, 0.32, 14);
        rosette(&mut broad, at + Vec3::Y * 0.3, 0.5, 9, 71, Color::new(0.3, 0.56, 0.26, 1.0));
    }

    // Baskets of ferns hanging from the purlins.
    if medium {
        let xs: &[f32] = if detailed { &[-3.5, -1.2, 1.2, 3.5] } else { &[-3.0, 0.0, 3.0] };
        for (k, x) in xs.iter().enumerate() {
            for sz in [-1.0f32, 1.0] {
                let z = sz * HZ * 2.0 / 3.0;
                let at = vec3(*x, roof_y(z) - 0.74 - 0.06 * (k % 2) as f32, z);
                basket(&mut plain, &mut leaves, at, 80 + k * 20 + (sz > 0.0) as usize, detailed);
            }
        }
    }

    // The fountain on the house wall: a stone panel with an arched head, a
    // bronze spout, a bowl, and a round pond of water lilies below.
    let mut streams = MeshBuilder::default();
    {
        let x = -HX;
        let dark_stone = rgb(176, 168, 150);
        plain.cuboid(vec3(x + 0.07, 1.0, 0.0), vec3(0.14, 2.0, 1.4), 0.0, STONE, 1.0);
        // The arched head: a half disc and its rim.
        let c = vec3(x + 0.14, 2.0, 0.0);
        let centre = plain.push(c, Vec2::ZERO, Vec3::X, STONE);
        let segs = if detailed { 16 } else { 8 };
        let rim = |k: u32| {
            let a = k as f32 / segs as f32 * PI;
            c + vec3(0.0, a.sin(), a.cos()) * 0.7
        };
        for k in 0..segs {
            let a = plain.push(rim(k), Vec2::ZERO, Vec3::X, STONE);
            let b = plain.push(rim(k + 1), Vec2::ZERO, Vec3::X, STONE);
            plain.indices.extend_from_slice(&[centre, a, b]);
            let back = Vec3::X * -0.14;
            let out = (rim(k) + rim(k + 1)) / 2.0 - c;
            face(&mut plain, [rim(k), rim(k + 1), rim(k + 1) + back, rim(k) + back], out, STONE);
        }
        // A niche of blue-green tiles set into the panel.
        let tile = rgb(52, 120, 124);
        plain.cuboid(vec3(x + 0.142, 1.3, 0.0), vec3(0.006, 1.4, 0.9), 0.0, tile, 1.0);
        disc_facing(&mut plain, vec3(x + 0.146, 2.0, 0.0), Vec3::X, 0.45, 18, tile);
        flat_arc(
            &mut plain,
            vec3(x + 0.15, 2.0, 0.0),
            (Vec3::Z, Vec3::Y),
            (0.45, 0.52),
            (0.0, PI),
            segs,
            (Vec3::X, dark_stone),
        );
        for sz in [-1.0f32, 1.0] {
            let c = vec3(x + 0.16, 1.3, sz * 0.485);
            plain.cuboid(c, vec3(0.04, 1.4, 0.07), 0.0, dark_stone, 1.0);
        }
        plain.cuboid(vec3(x + 0.17, 0.57, 0.0), vec3(0.08, 0.08, 1.5), 0.0, dark_stone, 1.0);
        // The spout: a bronze rosette and a short pipe.
        let bronze = rgb(150, 110, 60);
        let at = vec3(x + 0.15, 1.72, 0.0);
        metal.lathe(at - Vec3::Y * 0.1, &[(0.0, 0.0), (0.0, 0.0)], 3, bronze);
        disc_facing(&mut metal, at, Vec3::X, 0.11, 14, bronze);
        flat_arc(
            &mut metal,
            at + Vec3::X * 0.012,
            (Vec3::Z, Vec3::Y),
            (0.06, 0.085),
            (0.0, TAU),
            14,
            (Vec3::X, rgb(186, 140, 74)),
        );
        tube(&mut metal, at, at + vec3(0.12, -0.01, 0.0), 0.022, 8, bronze);
        // The bowl on its bracket.
        let bowl = vec3(x + 0.2, 0.86, 0.0);
        let segs = if detailed { 20 } else { 12 };
        plain.lathe(
            bowl,
            &[
                (-0.26, 0.05),
                (-0.1, 0.07),
                (0.0, 0.16),
                (0.08, 0.3),
                (0.14, 0.36),
                (0.17, 0.37),
                (0.17, 0.33),
                (0.1, 0.27),
            ],
            segs,
            STONE,
        );
        water.disc(bowl + Vec3::Y * 0.13, 0.31, segs, rgb(70, 130, 130));
        // The pond: a low round wall, half of it in the room.
        let pond = vec3(x + 0.1, 0.0, 0.0);
        let segs = if detailed { 36 } else { 20 };
        plain.lathe(
            pond,
            &[(0.0, 1.14), (0.34, 1.14), (0.36, 1.17), (0.4, 1.17), (0.4, 0.98), (0.2, 0.96)],
            segs,
            STONE,
        );
        brickwork.lathe(pond, &[(0.03, 1.145), (0.33, 1.145)], segs, WHITE);
        water.disc(pond + Vec3::Y * 0.3, 0.97, segs, rgb(38, 84, 80));
        // Lily pads and lilies.
        let pads = if detailed { 11 } else { 6 };
        for k in 0..pads {
            let a = (k as f32 + 0.5) / pads as f32 * PI - PI / 2.0;
            let r = 0.3 + 0.55 * rnd(k, 24);
            let c = pond + vec3(a.cos() * r + 0.05, 0.305, a.sin() * r);
            let green = tone([0.2, 0.46, 0.2], 0.8 + 0.5 * rnd(k, 25));
            disc_facing(&mut plain, c, Vec3::Y, 0.07 + 0.05 * rnd(k, 26), 9, green);
            if medium && k % 3 == 1 {
                let c = c + vec3(0.03, 0.01, 0.06);
                for p in 0..8 {
                    let a = p as f32 / 8.0 * TAU;
                    let out = vec3(a.cos(), 0.0, a.sin());
                    let half = vec3(-out.z, 0.0, out.x) * 0.022;
                    let tip = c + out * 0.075 + Vec3::Y * 0.05;
                    blade(&mut plain, c, half, tip, rgb(240, 150, 190), rgb(255, 236, 244));
                }
                ball(&mut plain, c + Vec3::Y * 0.02, 0.018, 6, rgb(250, 200, 60));
            }
        }
        // The water: from the spout to the bowl, and over its lip.
        let white = Color::new(0.9, 0.97, 1.0, 0.5);
        let jet = at + vec3(0.13, -0.01, 0.0);
        for (dx, dz) in [(0.012f32, 0.0f32), (0.0, 0.012)] {
            let w = vec3(dx, 0.0, dz);
            let land = vec3(jet.x + 0.06, bowl.y + 0.13, 0.0);
            streams.quad([jet - w, jet + w, land + w, land - w], [Vec2::ZERO; 4], white);
        }
        for dz in [-0.16f32, 0.0, 0.16] {
            let lip = bowl + vec3((0.36f32 * 0.36 - dz * dz).sqrt(), 0.165, dz);
            let w = Vec3::Z * 0.02;
            let land = vec3(lip.x + 0.03, 0.31, dz);
            streams.quad([lip - w, lip + w, land + w, land - w], [Vec2::ZERO; 4], white);
        }
    }

    // Trellises on the house wall with a climber in flower on each.
    for (t, sz) in [-1.0f32, 1.0].into_iter().enumerate() {
        let w = &walls[2];
        let (a0, a1, y0, y1) = (HZ + sz * 2.25 - 1.0, HZ + sz * 2.25 + 1.0, 0.3, 2.5);
        let at = |a: f32, y: f32, out: f32| w.start + w.along * a + Vec3::Y * y + w.inward * out;
        let lath = rgb(226, 228, 214);
        // The laths, on the diagonal both ways.
        let step = if detailed { 0.22 } else { 0.44 };
        let n = ((a1 - a0 + y1 - y0) / step) as i32;
        for k in 1..n {
            let c = k as f32 * step;
            for flip in [false, true] {
                // The line a + y = c (or its mirror), cut to the frame.
                let (lo, hi) = ((c - (y1 - y0)).max(0.0), c.min(a1 - a0));
                let p = |d: f32| {
                    let a = if flip { a1 - d } else { a0 + d };
                    at(a, y0 + c - d, 0.02)
                };
                let side = (p(hi) - p(lo)).normalize_or_zero().cross(w.inward) * 0.012;
                face(
                    &mut plain,
                    [p(lo) - side, p(lo) + side, p(hi) + side, p(hi) - side],
                    w.inward,
                    lath,
                );
            }
        }
        let (mid_a, mid_y) = ((a0 + a1) / 2.0, (y0 + y1) / 2.0);
        for y in [y0, y1] {
            wall_box(&mut plain, w, mid_a, y, 0.02, vec3(a1 - a0 + 0.04, 0.04, 0.03), lath);
        }
        for a in [a0, a1] {
            wall_box(&mut plain, w, a, mid_y, 0.02, vec3(0.04, y1 - y0, 0.03), lath);
        }
        // The climber: stems wandering up from a pot, leaves, flowers.
        let foot = at(mid_a, 0.0, 0.2);
        pot(&mut plain, foot, 0.17, 0.3, 12);
        let stems = if medium { 4 } else { 3 };
        let vine = [0.16, 0.38, 0.14];
        for s in 0..stems {
            let lean = (s as f32 / (stems - 1) as f32 - 0.5) * 1.7;
            let joints = if detailed { 22 } else { 14 };
            let p = |k: usize| {
                let u = k as f32 / joints as f32;
                let a = mid_a + lean * u.powf(0.8) + ((u * 7.0 + s as f32 * 2.0).sin() * 0.12) * u;
                at(a, 0.28 + (y1 + 0.1 - 0.28) * u, 0.045)
            };
            for k in 0..joints {
                let across = w.along * 0.007;
                face(
                    &mut plain,
                    [p(k) - across, p(k) + across, p(k + 1) + across, p(k + 1) - across],
                    w.inward,
                    rgb(84, 62, 40),
                );
                let seed = t * 1000 + s * 100 + k;
                for l in 0..(if detailed { 3 } else { 2 }) {
                    let a = rnd(seed, 27 + l as u32) * TAU;
                    let out = (w.along * a.cos() + Vec3::Y * a.sin() - Vec3::Y * 0.3) * 0.11
                        + w.inward * 0.03;
                    let half = (w.along * -a.sin() + Vec3::Y * a.cos()) * 0.04;
                    let h = rnd(seed, 31 + l as u32);
                    let root = p(k) + w.inward * 0.01;
                    blade(
                        &mut leaves,
                        root,
                        half,
                        root + out,
                        tone(vine, 0.7 + 0.3 * h),
                        tone(vine, 1.1 + 0.6 * h),
                    );
                }
                if k > joints / 3 && rnd(seed, 35) > 0.55 {
                    let c = p(k) + w.along * ((rnd(seed, 36) - 0.5) * 0.2) + w.inward * 0.05;
                    let bloom = [rgb(214, 50, 130), rgb(236, 90, 160)][k % 2];
                    for f in 0..3 {
                        let a = f as f32 * 2.1 + rnd(seed, 37) * 2.0;
                        let out = (w.along * a.cos() + Vec3::Y * a.sin()) * 0.05 + w.inward * 0.02;
                        let half = (w.along * -a.sin() + Vec3::Y * a.cos()) * 0.028;
                        blade(&mut plain, c, half, c + out, bloom, rgb(250, 150, 200));
                    }
                }
            }
        }
    }

    // Keep the foliage inside the glass: a frond that reaches a wall or the
    // roof bends along it, as in every crowded glasshouse.
    for v in leaves.vertices.iter_mut().chain(broad.vertices.iter_mut()) {
        v.position.x = v.position.x.clamp(-HX + 0.07, HX - 0.07);
        v.position.z = v.position.z.clamp(-HZ + 0.07, HZ - 0.07);
        v.position.y = v.position.y.min(roof_y(v.position.z) - 0.16);
    }

    lit.add(kit, brickwork, brick_tex);
    lit.shiny(kit, iron, None, SATIN);
    lit.add(kit, plain, None);
    lit.add(kit, lively::stir(leaves, 0.02), None);
    lit.add(kit, lively::stir(broad, 0.022), leaf_tex);
    lit.shiny(kit, metal, None, BRASS);
    if kit.alive {
        let pond = Water {
            ripple: 0.12,
            horizon: vec3(0.75, 0.85, 0.9),
            zenith: vec3(0.6, 0.72, 0.85),
            glitter: vec3(0.8, 0.8, 0.7),
            light: vec3(1.0, 8.0, 5.0),
            caustics: 0.0,
            ..Water::POOL
        };
        kit.live(Kind::Water, water, None, pond.params(), Surface::UNLIT);
    } else {
        lit.shiny(kit, water, None, GLASS);
    }
    add_glow(kit, view, garden_tex);
    add_view(kit, above, sky_tex, View { drift: 0.03, ..View::STILL });
    kit.add(panes, None, Surface::baked(1.0, 200.0, 0.6), Layer::Blended);

    // Sunlight: bright panes on the floor under the front wall, the bars'
    // shadows between them, and shafts in the air.
    if medium {
        let sun = Color::new(1.0, 0.95, 0.76, 0.3);
        let land = |p: Vec3| {
            let t = p.y / -SUN.y;
            vec3(p.x + SUN.x * t, 0.006, p.z + SUN.z * t)
        };
        let mut shafts = MeshBuilder::default();
        for k in 0..11 {
            let x0 = -HX + k as f32;
            for third in 0..3 {
                let (a, b) = (x0 + third as f32 / 3.0 + 0.03, x0 + (third + 1) as f32 / 3.0 - 0.03);
                let pane = |y0: f32, y1: f32| {
                    [vec3(a, y0, HZ), vec3(b, y0, HZ), vec3(b, y1, HZ), vec3(a, y1, HZ)]
                };
                let tall = pane(PLINTH + 0.06, TRANSOM - 0.04).map(land);
                sunlight.quad([tall[3], tall[2], tall[1], tall[0]], [Vec2::ZERO; 4], sun);
            }
            let (a, b) = (x0 + 0.06, x0 + 0.94);
            let arch = [
                vec3(a, TRANSOM + 0.04, HZ),
                vec3(b, TRANSOM + 0.04, HZ),
                vec3(b, EAVES - 0.2, HZ),
                vec3(a, EAVES - 0.2, HZ),
            ];
            let on_floor = arch.map(land);
            sunlight.quad(
                [on_floor[3], on_floor[2], on_floor[1], on_floor[0]],
                [Vec2::ZERO; 4],
                sun,
            );
            if detailed && k % 2 == 1 {
                shaft(&mut shafts, arch, on_floor, Color::new(1.0, 0.96, 0.8, 0.05));
            }
        }
        // The shadows of the roof's rafters and purlins across the floor.
        let shadow = Color::new(0.1, 0.08, 0.12, 0.13);
        let on_roof = |x: f32, z: f32| land(vec3(x, roof_y(z), z));
        for k in 0..=12 {
            let x = -HX + k as f32;
            let (a, b) = (on_roof(x, HZ), on_roof(x, 0.0));
            let w = Vec3::X * 0.04;
            sunlight.quad([a - w, a + w, b + w, b - w], [Vec2::ZERO; 4], shadow);
        }
        for f in [1.0f32 / 3.0, 2.0 / 3.0] {
            let (a, b) = (on_roof(-HX, HZ * f), on_roof(HX + 1.5, HZ * f));
            let w = Vec3::Z * 0.04;
            sunlight.quad([a + w, b + w, b - w, a - w], [Vec2::ZERO; 4], shadow);
        }
        for v in &mut sunlight.vertices {
            v.position.x = v.position.x.clamp(-HX, HX);
        }
        kit.add(sunlight, None, Surface::UNLIT, Layer::Blended);
        kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    }
    if kit.alive {
        // From the spout to the bowl, and over its lip into the pond.
        let light = vec3(0.85, 0.95, 1.0);
        let x = -HX;
        let jet = vec3(x + 0.28, 1.7, 0.0);
        let arc: Vec<(Vec3, f32)> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                (jet + vec3(0.07 * t, -0.71 * t * t, 0.0), 0.024 + 0.012 * t)
            })
            .collect();
        kit.float(living::stream(&arc, Vec3::ZERO, 0.35, light));
        let mut lands = vec![jet + vec3(0.07, -0.7, 0.0)];
        for dz in [-0.16f32, 0.0, 0.16] {
            let lip = vec3(x + 0.2 + (0.36f32 * 0.36 - dz * dz).sqrt(), 1.025, dz);
            let fall: Vec<(Vec3, f32)> = (0..=8)
                .map(|k| {
                    let t = k as f32 / 8.0;
                    (lip + vec3(0.05 * t, -0.72 * t * t, 0.0), 0.05 - 0.016 * t)
                })
                .collect();
            lands.push(fall[8].0);
            kit.float(living::stream(&fall, Vec3::Z, 0.55, light));
        }
        kit.float(living::spray(&lands, 14, 0.9));
    } else {
        kit.add(streams, None, Surface::UNLIT, Layer::Blended);
    }
}

/// The lamp over the table: three six-sided lanterns of iron and opal
/// glass on a rod with scrolls, hung from the ridge of the roof.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let mut iron = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let c = rgb(24, 50, 38);
    let opal = rgb(255, 244, 214);
    let rod_y = LAMP_Y + 0.52;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // The glass: six panes leaning in towards the top.
        glass.lathe(at, &[(0.0, 0.15), (0.2, 0.098)], 6, opal);
        glass.disc(at + Vec3::Y * 0.004, 0.15, 6, rgb(255, 250, 232));
        let corner = |k: u32, y: f32, r: f32| {
            let a = k as f32 / 6.0 * TAU;
            at + vec3(a.cos() * r, y, a.sin() * r)
        };
        for k in 0..6 {
            tube(&mut iron, corner(k, 0.0, 0.153), corner(k, 0.2, 0.1), 0.007, 5, c);
            tube(&mut iron, corner(k, 0.0, 0.153), corner(k + 1, 0.0, 0.153), 0.008, 5, c);
            tube(&mut iron, corner(k, 0.2, 0.1), corner(k + 1, 0.2, 0.1), 0.007, 5, c);
        }
        // The roof of the lantern, its finial, and the rod it hangs on.
        iron.lathe(
            at + Vec3::Y * 0.2,
            &[(0.0, 0.125), (0.012, 0.125), (0.075, 0.04), (0.1, 0.03), (0.115, 0.012)],
            6,
            c,
        );
        ball(&mut iron, at + Vec3::Y * 0.335, 0.022, 8, c);
        tube(&mut iron, at + Vec3::Y * 0.35, vec3(x, rod_y, 0.0), 0.006, 6, c);
    }
    // The rod, with a scroll each side of every lantern's hanger.
    let half = 0.62 + grow;
    tube(&mut iron, vec3(-half, rod_y, 0.0), vec3(half, rod_y, 0.0), 0.012, 8, c);
    for sx in [-1.0f32, 1.0] {
        ball(&mut iron, vec3(sx * half, rod_y, 0.0), 0.024, 8, c);
    }
    if quality >= Quality::Medium {
        for x in lamp_xs(reach) {
            for sx in [-1.0f32, 1.0] {
                let at = vec3(x + sx * 0.062, rod_y - 0.062, 0.0);
                ring_tube(&mut iron, at, (Vec3::X, Vec3::Y), 0.05, 0.005, 8, c);
            }
        }
    }
    // Two rods up to the ridge, each with a ball and a rose.
    for sx in [-1.0f32, 1.0] {
        let x = sx * (0.4 + grow);
        tube(&mut iron, vec3(x, rod_y, 0.0), vec3(x, RIDGE - 0.17, 0.0), 0.006, 6, c);
        ball(&mut iron, vec3(x, rod_y + 0.35, 0.0), 0.02, 8, c);
        iron.lathe(vec3(x, RIDGE - 0.2, 0.0), &[(0.0, 0.01), (0.02, 0.05), (0.03, 0.05)], 8, c);
    }
    kit.add(iron, None, Surface::lit(0.5, 40.0, 0.15, 0.2), Layer::Lamp);
    kit.add(glass, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Encaustic tiles: two patterns laid chequerwise (a star and a
/// quatrefoil) in terracotta, cream, slate blue, black and ochre
/// (tileable; four tiles each way).
fn tiles() -> Pixels {
    const TERRA: [f32; 3] = [0.58, 0.27, 0.17];
    const CREAM: [f32; 3] = [0.87, 0.8, 0.65];
    const BLUE: [f32; 3] = [0.26, 0.35, 0.43];
    const BLACK: [f32; 3] = [0.13, 0.12, 0.12];
    const OCHRE: [f32; 3] = [0.74, 0.54, 0.24];
    tx::image_wh_smooth(512, 512, |u, v| {
        let (gx, gy) = (u * 4.0, v * 4.0);
        let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
        // Every tile is the same in its four quarters.
        let (x, y) = ((gx.fract() * 2.0 - 1.0).abs(), (gy.fract() * 2.0 - 1.0).abs());
        let (square, diamond, r) = (x.max(y), x + y, (x * x + y * y).sqrt());
        let corner = ((1.0 - x).powi(2) + (1.0 - y).powi(2)).sqrt();
        let mut c = if (ix + iy) % 2 == 0 {
            if r < 0.13 {
                OCHRE
            } else if square < 0.27 || diamond < 0.38 {
                BLUE
            } else if square < 0.33 || diamond < 0.46 {
                BLACK
            } else if square < 0.52 || diamond < 0.73 {
                CREAM
            } else if corner < 0.36 {
                BLACK
            } else if corner < 0.45 {
                CREAM
            } else {
                TERRA
            }
        } else {
            // A plain tile with a small flower in the middle and a line
            // round it.
            let lobe = ((x - 0.17).powi(2) + y * y).sqrt().min((x * x + (y - 0.17).powi(2)).sqrt());
            if diamond < 0.09 {
                OCHRE
            } else if lobe < 0.12 {
                BLUE
            } else if (0.8..0.86).contains(&square) {
                TERRA
            } else if corner < 0.36 {
                BLACK
            } else if corner < 0.45 {
                TERRA
            } else {
                CREAM
            }
        };
        // Each tile fired a little differently; worn where it is walked on.
        let fired = 0.93 + 0.12 * hash(ix, iy, 741);
        let wear = fbm(u * 6.0, v * 6.0, 6, 743, 4);
        let grain = noise(u * 128.0, v * 128.0, 128, 745);
        c = c.map(|k| k * fired * (0.86 + 0.2 * wear) * (0.96 + 0.08 * grain));
        if square > 0.975 {
            c = tx::mix(c, [0.36, 0.34, 0.31], 0.8);
        }
        tx::to8(c)
    })
}

/// Plain quarry tiles laid on the diagonal, cream with a small slate
/// square where four corners meet (tileable; two tiles each way).
fn quarry() -> Pixels {
    tx::image_wh_smooth(256, 256, |u, v| {
        // Turned 45 degrees: the tiles' edges run along u + v and u - v.
        let (a, b) = ((u + v) * 2.0, (u - v) * 2.0);
        let (ia, ib) = (a.floor() as i32, b.floor() as i32);
        let (x, y) = ((a.rem_euclid(1.0) * 2.0 - 1.0).abs(), (b.rem_euclid(1.0) * 2.0 - 1.0).abs());
        let fired = 0.975 + 0.05 * hash(ia.rem_euclid(4), ib.rem_euclid(4), 795);
        let wear = fbm(u * 5.0, v * 5.0, 5, 797, 4);
        let grain = noise(u * 128.0, v * 128.0, 128, 799);
        let mut c =
            [0.84, 0.76, 0.6].map(|k| k * fired * (0.88 + 0.18 * wear) * (0.96 + 0.08 * grain));
        if x > 0.8 && y > 0.8 {
            c = [0.3, 0.36, 0.42].map(|k| k * (0.9 + 0.2 * wear));
        }
        let joint = x.max(y) > 0.975 || ((x > 0.78 && y > 0.78) && (x < 0.82 || y < 0.82));
        if joint {
            c = tx::mix(c, [0.4, 0.37, 0.33], 0.7);
        }
        tx::to8(c)
    })
}

/// Soft red garden brick in a running bond with pale lime mortar
/// (tileable; 8 courses).
fn brick() -> Pixels {
    textures::image(256, |u, v| {
        let courses = 8.0;
        let row = (v * courses).floor();
        let within_y = v * courses - row;
        let shift = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let x = u * 4.0 + shift;
        let col = x.floor();
        let within_x = x - col;
        let id = row as i32 * 17 + (col as i32).rem_euclid(4);
        if within_y < 0.1 || within_x < 0.035 {
            let t = noise(u * 128.0, v * 128.0, 128, 751);
            return textures::lerp3([0.8, 0.76, 0.68], [0.62, 0.58, 0.52], t);
        }
        let kind = hash(id, 0, 753);
        let base = if kind > 0.82 {
            [0.5, 0.25, 0.18]
        } else if kind > 0.2 {
            [0.68, 0.36, 0.25]
        } else {
            [0.76, 0.48, 0.33]
        };
        let spots = fbm(u * 32.0, v * 32.0, 32, 755, 3);
        let weather = fbm(u * 3.0, v * 3.0, 3, 757, 3);
        let edge =
            tx::smooth(0.0, 0.1, within_y - 0.1).min(tx::smooth(0.0, 0.04, within_x - 0.035));
        tx::to8(
            base.map(|c| c * (0.8 + spots * 0.35) * (0.88 + weather * 0.2) * (0.82 + edge * 0.18)),
        )
    })
}

/// The garden outside on a summer's day (tileable across): a blue sky
/// with clouds, far woods, trees, a clipped hedge with yews, a border in
/// flower, a lawn and a gravel path.
fn garden() -> Pixels {
    tx::image_wh(512, 512, |u, v| {
        // The sky, paler towards the horizon, with clouds.
        let mut c = tx::mix(ZENITH, [0.7, 0.84, 0.96], tx::smooth(0.0, 0.62, v).powf(1.2));
        let n = fbm(u * 4.0, v * 7.0, 4, 761, 5);
        let cover = tx::smooth(0.5, 0.68, n) * tx::smooth(0.03, 0.2, v);
        let shade = fbm(u * 8.0 + 0.3, v * 14.0 + 0.2, 8, 763, 3);
        let cloud = tx::mix([1.0, 1.0, 1.0], [0.74, 0.79, 0.88], shade * tx::smooth(0.5, 0.8, n));
        c = tx::mix(c, cloud, cover * 0.95);
        // Woods far off, blue with distance.
        let far = 0.55 - 0.04 * fbm(u * 6.0, 0.3, 6, 765, 4);
        if v > far {
            let t = fbm(u * 48.0, v * 48.0, 48, 767, 3);
            c = tx::mix([0.52, 0.68, 0.7], [0.42, 0.6, 0.56], t);
        }
        // Two rows of trees: round crowns of leafy clumps, sunlit from the
        // upper right, the far row paler.
        for (row, (count, base, amp)) in
            [(9.0f32, 0.6f32, 0.15f32), (7.0, 0.635, 0.13)].into_iter().enumerate()
        {
            let x = u * count + row as f32 * 0.37;
            let i = (x.floor() as i32).rem_euclid(count as i32);
            let f = x.fract() - 0.5;
            let h = hash(i, row as i32, 769);
            let lumps = fbm(u * count * 6.0, 0.7 + row as f32, (count * 6.0) as i32, 771, 3);
            let crown = (1.0 - (f * 2.0).powi(2)).max(0.0).sqrt();
            let top = base - amp * (0.35 + 0.65 * h) * crown - 0.035 * lumps;
            if v > top {
                let depth = tx::smooth(0.0, 0.1, v - top);
                let clump = fbm(u * 40.0, v * 40.0, 40, 773 + row as u32, 4);
                let fine = noise(u * 256.0, v * 256.0, 256, 775);
                let sun = (0.55 + f * 0.8).clamp(0.0, 1.0) * (1.0 - depth * 0.8);
                let light = sun * 0.45 + tx::smooth(0.35, 0.65, clump) * 0.5 + fine * 0.12;
                c = tx::mix([0.1, 0.25, 0.11], [0.5, 0.66, 0.24], light);
                if row == 0 {
                    c = tx::mix(c, [0.5, 0.66, 0.66], 0.38);
                }
            }
        }
        // Dark cypresses standing among them.
        for k in 0..3 {
            let at = (k as f32 + 0.2 + 0.6 * hash(k, 3, 769)) / 3.0;
            let d = ((u - at + 0.5).rem_euclid(1.0) - 0.5).abs();
            let top = 0.4 + 0.05 * hash(k, 4, 769);
            let t = (v - top) / (0.64 - top);
            if (0.0..1.0).contains(&t) && d < 0.019 * (t * 4.0).min(1.0).powf(0.6) * (1.2 - 0.3 * t)
            {
                let leaf = fbm(u * 128.0, v * 64.0, 128, 787, 3);
                c = tx::mix([0.06, 0.17, 0.1], [0.2, 0.36, 0.16], leaf);
            }
        }
        // The hedge, clipped square, with a yew cone and ball by turns.
        const HEDGE: f32 = 0.628;
        let x = u * 6.0;
        let (i, f) = ((x.floor() as i32).rem_euclid(6), x.fract() - 0.5);
        let mut top = HEDGE;
        if i % 2 == 0 {
            top = top.min(HEDGE - (0.07 - f.abs() * 0.75).max(0.0));
        } else if f.abs() < 0.07 {
            top = top.min(HEDGE - 0.01 - (0.07f32.powi(2) - f * f).sqrt() * 0.75);
        }
        if v > top {
            let leaf = fbm(u * 128.0, v * 128.0, 128, 777, 3);
            let lit = 1.0 - tx::smooth(0.0, 0.015, v - top);
            c = tx::mix([0.06, 0.19, 0.09], [0.2, 0.42, 0.15], leaf * 0.6 + lit * 0.5);
        }
        // The lawn, mown in stripes, and the gravel path across it.
        if v > 0.7 {
            let stripe = if ((u * 24.0).floor() as i32) % 2 == 0 { 1.0 } else { 0.9 };
            let blades = noise(u * 256.0, v * 256.0, 256, 779);
            let near = tx::smooth(0.7, 1.0, v);
            c = tx::mix([0.5, 0.72, 0.26], [0.36, 0.6, 0.2], near)
                .map(|k| k * stripe * (0.92 + 0.14 * blades));
            if (0.745..0.79).contains(&v) {
                let grit = noise(u * 256.0, v * 256.0, 256, 781);
                c = [0.84, 0.78, 0.66].map(|k| k * (0.9 + 0.15 * grit));
            }
        }
        // The border in flower at the hedge's foot.
        if (0.668..0.708).contains(&v) {
            let (cx, cy) = (u * 80.0, v * 80.0);
            let id = (cx.floor() as i32, cy.floor() as i32);
            let d = ((cx.fract() - 0.5).powi(2) + (cy.fract() - 0.5).powi(2)).sqrt();
            let kind = hash(id.0, id.1, 783);
            let leafy = fbm(u * 64.0, v * 64.0, 64, 785, 3);
            c = tx::mix([0.14, 0.34, 0.12], [0.3, 0.52, 0.18], leafy);
            if d < 0.2 + 0.2 * hash(id.1, id.0, 791) && kind > 0.3 {
                let colors = [
                    [0.95, 0.4, 0.6],
                    [0.98, 0.92, 0.95],
                    [0.98, 0.82, 0.25],
                    [0.62, 0.4, 0.85],
                    [0.92, 0.25, 0.22],
                ];
                c = colors[((kind * 97.0) as usize) % colors.len()];
            }
        }
        tx::to8(c)
    })
}

/// The sky overhead, seen through the roof: clouds that thin out towards
/// the edges, where it meets the sky of [`garden`].
fn sky() -> Pixels {
    textures::image(256, |u, v| {
        let n = fbm(u * 4.0 + 0.5, v * 4.0, 4, 787, 5);
        let edge = (u - 0.5).abs().max((v - 0.5).abs()) * 2.0;
        let cover = tx::smooth(0.5, 0.7, n) * (1.0 - tx::smooth(0.55, 0.95, edge));
        let shade = fbm(u * 9.0, v * 9.0, 9, 789, 3);
        let cloud = tx::mix([1.0, 1.0, 1.0], [0.78, 0.82, 0.9], shade * tx::smooth(0.5, 0.85, n));
        tx::to8(tx::mix(ZENITH, cloud, cover * 0.95))
    })
}

/// The veins of a broad leaf: a pale midrib down the middle (u = 0.5),
/// veins slanting out from it (tileable along v).
fn leaf() -> Pixels {
    textures::image(64, |u, v| {
        let x = (u - 0.5).abs() * 2.0;
        let vein = (v * 8.0 + x * 1.2).fract();
        let mut k = 0.86 + 0.14 * tx::smooth(0.0, 0.3, vein.min(1.0 - vein));
        k *= 1.0 - 0.2 * tx::smooth(0.8, 1.0, x);
        if x < 0.09 {
            return tx::to8([0.98, 1.0, 0.8]);
        }
        tx::to8([k, k, k * 0.94])
    })
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The sky and the garden through the glass.
    gradient(wall, rgb(70, 130, 220), rgb(190, 222, 246), 6);
    for (x, y, r) in
        [(0.2f32, 0.2f32, 0.07f32), (0.3, 0.24, 0.05), (0.72, 0.14, 0.06), (0.8, 0.18, 0.045)]
    {
        draw_ellipse(
            wall.x + wall.w * x,
            wall.y + wall.h * y,
            wall.w * r,
            wall.h * r * 0.9,
            0.0,
            WHITE,
        );
    }
    for k in 0..9 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 9.0;
        let r = wall.h * (0.13 + ((k * 5) % 3) as f32 * 0.03);
        draw_circle(x, wall.y + wall.h * 0.66, r, rgb(52, 110, 50));
        draw_circle(x + r * 0.3, wall.y + wall.h * 0.63, r * 0.6, rgb(96, 150, 62));
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.68, wall.w, wall.h * 0.2, rgb(28, 74, 36));
    // The roof's rafters, the mullions and the arch over each bay.
    let iron = rgb(240, 242, 234);
    let eaves = wall.y + wall.h * 0.3;
    let plinth = wall.y + wall.h * 0.86;
    let ridge = vec2(wall.x + wall.w / 2.0, wall.y - wall.h * 0.25);
    let bays = 8;
    for k in 0..=bays {
        let x = wall.x + wall.w * k as f32 / bays as f32;
        draw_line(x, eaves, x, plinth, 2.0, iron);
        draw_line(x, eaves, ridge.x + (x - ridge.x) * 0.45, wall.y, 1.5, iron);
        if k < bays {
            let (c, r) = (x + wall.w / bays as f32 / 2.0, wall.w / bays as f32 * 0.42);
            for s in 0..8 {
                let a = |s: i32| s as f32 / 8.0 * PI;
                let p = |s: i32| vec2(c - r * a(s).cos(), eaves + r * 1.15 - r * a(s).sin());
                draw_line(p(s).x, p(s).y, p(s + 1).x, p(s + 1).y, 1.0, iron);
            }
        }
    }
    draw_line(wall.x, eaves, wall.x + wall.w, eaves, 2.5, iron);
    draw_line(wall.x, wall.y + wall.h * 0.13, wall.x + wall.w, wall.y + wall.h * 0.13, 1.0, iron);
    // The brick plinth.
    draw_rectangle(wall.x, plinth, wall.w, wall.y + wall.h - plinth, rgb(170, 92, 64));
    draw_line(wall.x, plinth, wall.x + wall.w, plinth, 1.5, rgb(214, 204, 184));
    // The tiles: a chequer of terracotta and cream, narrowing with distance.
    draw_rectangle(floor.x, floor.y, floor.w, floor.h, rgb(214, 196, 160));
    let n = 12;
    for j in 0..4 {
        for i in 0..n {
            if (i + j) % 2 == 0 {
                let y0 = floor.y + floor.h * j as f32 / 4.0;
                let y1 = floor.y + floor.h * (j + 1) as f32 / 4.0;
                let spread = |y: f32| 0.7 + (y - floor.y) / floor.h * 0.3;
                let x = |k: usize, y: f32| {
                    table_c.x + (k as f32 / n as f32 - 0.5) * floor.w * spread(y)
                };
                let c = if j % 2 == 0 { rgb(160, 80, 52) } else { rgb(74, 96, 116) };
                quad(
                    vec2(x(i, y0), y0),
                    vec2(x(i + 1, y0), y0),
                    vec2(x(i + 1, y1), y1),
                    vec2(x(i, y1), y1),
                    c,
                );
            }
        }
    }
    // Sunlight across the floor.
    quad(
        vec2(floor.x + floor.w * 0.55, floor.y),
        vec2(floor.x + floor.w * 0.8, floor.y),
        vec2(floor.x + floor.w * 0.62, floor.y + floor.h),
        vec2(floor.x + floor.w * 0.3, floor.y + floor.h),
        rgba(255, 244, 200, 0.22),
    );
    // A palm each side, in terracotta pots.
    for (sx, lean) in [(0.1f32, 1.0f32), (0.9, -1.0)] {
        let foot = vec2(wall.x + wall.w * sx, floor.y + floor.h * 0.2);
        let top = vec2(foot.x + lean * 2.0, wall.y + wall.h * 0.3);
        quad(
            vec2(foot.x - 4.5, foot.y - 9.0),
            vec2(foot.x + 4.5, foot.y - 9.0),
            vec2(foot.x + 3.0, foot.y),
            vec2(foot.x - 3.0, foot.y),
            rgb(196, 106, 66),
        );
        draw_line(foot.x, foot.y - 9.0, top.x, top.y, 2.5, rgb(120, 96, 70));
        for k in 0..9 {
            let a = PI * (0.08 + k as f32 / 8.0 * 0.84);
            let len = wall.h * 0.34;
            let mid = top + vec2(a.cos() * len * 0.55, -a.sin() * len * 0.5);
            let tip = top + vec2(a.cos() * len, -a.sin() * len * 0.35 + len * 0.3);
            let green = if k % 2 == 0 { rgb(40, 120, 48) } else { rgb(70, 150, 60) };
            draw_line(top.x, top.y, mid.x, mid.y, 2.2, green);
            draw_line(mid.x, mid.y, tip.x, tip.y, 1.8, green);
        }
    }
    // The lanterns over the table.
    let y = wall.y + wall.h * 0.36;
    draw_line(
        table_c.x - table_w * 0.3,
        y - 7.0,
        table_c.x + table_w * 0.3,
        y - 7.0,
        1.2,
        rgb(24, 50, 38),
    );
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        let s = table_w * 0.07;
        draw_line(x, wall.y, x, y, 1.0, rgb(24, 50, 38));
        quad(
            vec2(x - s * 0.6, y - s * 1.2),
            vec2(x + s * 0.6, y - s * 1.2),
            vec2(x + s, y),
            vec2(x - s, y),
            rgb(255, 244, 214),
        );
        quad(
            vec2(x - s * 0.75, y - s * 1.2),
            vec2(x + s * 0.75, y - s * 1.2),
            vec2(x + s * 0.2, y - s * 1.9),
            vec2(x - s * 0.2, y - s * 1.9),
            rgb(24, 50, 38),
        );
    }
}
