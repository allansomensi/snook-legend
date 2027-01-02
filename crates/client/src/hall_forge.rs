//! Volcano forge: a forge inside a volcano: black basalt, rivers of lava, a
//! great anvil, chains, glowing steel.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The walls and the roof are rough rock (their grids are pushed in and out
//! by noise). Lava falls down the left wall into a pool and runs away in
//! channels along the walls; the right wall has the forge's hearth under an
//! iron hood, with the anvil before it; the back wall opens on the crater's
//! lake of lava, and the roof on its red sky.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    Lighting, SATIN, Wall, add_glow, cell, lamp_xs, light, rgb, smooth, table_lights, walls,
};
use crate::living::{self, Kind, View};
use crate::more_halls::{both, wall_box};
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.5;

/// The opening in the roof over the table: its half sizes, and how high
/// the shaft above it goes.
const CRATER: Vec2 = vec2(2.55, 1.6);
const SHAFT: f32 = 5.6;
/// The mouth of the cave in the back wall: its half width, where its arch
/// springs and how much the arch rises.
const MOUTH: f32 = 1.6;
const MOUTH_SPRING: f32 = 1.45;
const MOUTH_RISE: f32 = 1.05;
/// The lava channels: how far their middle is from the walls, their half
/// width, and how far along the back and front walls they run.
const CHANNEL: f32 = 0.62;
const CHANNEL_HALF: f32 = 0.2;
const CHANNEL_END: f32 = -2.75;
/// The radius of the pool under the lava fall.
const POOL: f32 = 1.2;

const IRON: Color = Color::new(0.14, 0.14, 0.15, 1.0);
const IRON_DARK: Color = Color::new(0.08, 0.08, 0.09, 1.0);
const STEEL: Color = Color::new(0.62, 0.64, 0.68, 1.0);
const WOOD: Color = Color::new(0.36, 0.23, 0.13, 1.0);
const WOOD_DARK: Color = Color::new(0.22, 0.14, 0.08, 1.0);
const LEATHER_C: Color = Color::new(0.46, 0.25, 0.13, 1.0);
const KERB: Color = Color::new(0.74, 0.72, 0.72, 1.0);
const HOT: Color = Color::new(1.0, 0.86, 0.45, 1.0);
const EMBER: Color = Color::new(1.0, 0.42, 0.1, 1.0);
const DULL: Color = Color::new(0.62, 0.12, 0.04, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.12, 0.065, 0.045)
}

/// The haze under the lamp: its shade's radius and its colour. (The halo
/// under each bell is drawn 1.08 radii towards the camera: it must clear
/// the bell's rim, or the bell cuts a piece out of it.)
pub fn haze() -> (f32, Color) {
    (0.2, Color::new(1.0, 0.88, 0.7, 1.0))
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, 0.5);
}

/// A ball of radii `r` (an ellipsoid).
fn ball(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let first = mb.len() as u16;
    for j in 0..=rings {
        let a = j as f32 / rings as f32 * PI;
        for k in 0..=segs {
            let b = k as f32 / segs as f32 * TAU;
            let d = vec3(a.sin() * b.cos(), a.cos(), a.sin() * b.sin());
            let p = c + d * r;
            mb.push(p, vec2(p.x + p.z, p.y) * 0.5, (d / r).normalize_or_zero(), color);
        }
    }
    let row = segs as u16 + 1;
    for j in 0..rings as u16 {
        for k in 0..segs as u16 {
            let a = first + j * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A round bar from `a` (radius `ra`) to `b` (radius `rb`), with flat ends.
fn cone(mb: &mut MeshBuilder, a: Vec3, b: Vec3, ra: f32, rb: f32, segs: u32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(side).normalize_or_zero();
    let v = axis.cross(u);
    let slope = (ra - rb) / (b - a).length().max(1e-4);
    for k in 0..segs {
        let (t0, t1) = (k as f32 / segs as f32 * TAU, (k + 1) as f32 / segs as f32 * TAU);
        let (d0, d1) = (u * t0.cos() + v * t0.sin(), u * t1.cos() + v * t1.sin());
        let (n0, n1) =
            ((d0 + axis * slope).normalize_or_zero(), (d1 + axis * slope).normalize_or_zero());
        let i = [
            mb.push(a + d0 * ra, vec2(t0, 0.0), n0, color),
            mb.push(a + d1 * ra, vec2(t1, 0.0), n1, color),
            mb.push(b + d1 * rb, vec2(t1, 1.0), n1, color),
            mb.push(b + d0 * rb, vec2(t0, 1.0), n0, color),
        ];
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    if ra > 1e-3 {
        disc_facing(mb, a, -axis, ra, segs, color);
    }
    if rb > 1e-3 {
        disc_facing(mb, b, axis, rb, segs, color);
    }
}

/// A six-sided column of basalt standing at `at`, `r` to its corners and
/// `h` high, turned by `turn`; its top is a little lighter.
fn column(mb: &mut MeshBuilder, at: Vec3, r: f32, h: f32, turn: f32, color: Color) {
    let corner = |k: i32| {
        let a = turn + k as f32 / 6.0 * TAU;
        at + vec3(a.cos() * r, 0.0, a.sin() * r)
    };
    let shift = hash((at.x * 31.0) as i32, (at.z * 31.0) as i32, 501);
    for k in 0..6 {
        let (p0, p1) = (corner(k), corner(k + 1));
        let n = (p0 + p1 - 2.0 * at).normalize_or_zero();
        let (u0, u1) = (shift + k as f32 * 0.11, shift + (k + 1) as f32 * 0.11);
        let i = [
            mb.push(p1, vec2(u1, 0.0), n, color),
            mb.push(p0, vec2(u0, 0.0), n, color),
            mb.push(p0 + Vec3::Y * h, vec2(u0, -h * 0.45), n, color),
            mb.push(p1 + Vec3::Y * h, vec2(u1, -h * 0.45), n, color),
        ];
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    let top = tone(color, 1.25);
    let c = mb.push(at + Vec3::Y * h, vec2(shift, shift), Vec3::Y, tone(color, 1.05));
    for k in 0..6 {
        let (p0, p1) = (corner(k) + Vec3::Y * h, corner(k + 1) + Vec3::Y * h);
        let i0 = mb.push(p0, vec2(p0.x, p0.z) * 0.45, Vec3::Y, top);
        let i1 = mb.push(p1, vec2(p1.x, p1.z) * 0.45, Vec3::Y, top);
        mb.indices.extend_from_slice(&[c, i1, i0]);
    }
}

/// A column of basalt hanging `len` down from the roof at `top`.
fn hanging(mb: &mut MeshBuilder, top: Vec3, r: f32, len: f32, color: Color) {
    let at = top - Vec3::Y * len;
    column(mb, at, r, len, 0.3, color);
    // Its broken lower end.
    let dark = tone(color, 0.7);
    let c = mb.push(at - Vec3::Y * 0.04, vec2(at.x, at.z) * 0.45, -Vec3::Y, dark);
    for k in 0..6 {
        let p = |k: i32| {
            let a = 0.3 + k as f32 / 6.0 * TAU;
            at + vec3(a.cos() * r, 0.0, a.sin() * r)
        };
        let (p0, p1) = (p(k), p(k + 1));
        let n = (p0 + p1 - 2.0 * at).normalize_or_zero() * 0.5 - Vec3::Y;
        let i0 = mb.push(p0, vec2(p0.x, p0.z) * 0.45, n, dark);
        let i1 = mb.push(p1, vec2(p1.x, p1.z) * 0.45, n, dark);
        mb.indices.extend_from_slice(&[c, i0, i1]);
    }
}

/// A stand of basalt columns packed like a honeycomb round `at`: the ones
/// nearest `back` (a point by the wall) are the highest, up to `high`.
fn columns(mb: &mut MeshBuilder, at: Vec3, back: Vec3, reach: i32, high: f32, seed: u32) {
    let r = 0.2;
    for i in -reach..=reach {
        for j in -reach..=reach {
            let p =
                at + vec3(i as f32 * 1.5 * r, 0.0, (j as f32 + (i & 1) as f32 * 0.5) * 1.732 * r);
            if p.x.abs() > HX + 0.1 || p.z.abs() > HZ + 0.1 {
                continue;
            }
            let from = (p - at).length() / (reach as f32 * 1.6 * r);
            let near = ((p - back).length() / 1.6).min(1.0);
            if from > 1.0 || hash(i, j, seed) < from * 0.5 {
                continue;
            }
            let h = (high * (1.0 - 0.78 * near) + (hash(i, j, seed + 1) - 0.5) * 0.5).max(0.18);
            let shade = 0.56 + 0.3 * hash(i, j, seed + 2);
            column(
                mb,
                p,
                r * 1.01,
                h.min(HEIGHT),
                0.0,
                Color::new(shade, shade, shade * 1.03, 1.0),
            );
        }
    }
}

/// A chain hanging from `top`, `len` long: flat links, every other one
/// turned. Returns its lower end.
fn chain(mb: &mut MeshBuilder, top: Vec3, len: f32, fine: bool) -> Vec3 {
    if !fine {
        tube(mb, top, top - Vec3::Y * len, 0.014, 4, IRON);
        return top - Vec3::Y * len;
    }
    let pitch = 0.075;
    let n = (len / pitch).round().max(1.0) as i32;
    for k in 0..n {
        let c = top - Vec3::Y * (k as f32 + 0.5) * len / n as f32;
        let size = if k % 2 == 0 { vec3(0.044, 0.092, 0.012) } else { vec3(0.012, 0.092, 0.044) };
        mb.cuboid(c, size, 0.6, IRON, 1.0);
    }
    top - Vec3::Y * len
}

/// A hook at the end of a chain.
fn hook(mb: &mut MeshBuilder, at: Vec3) {
    tube(mb, at, at - Vec3::Y * 0.1, 0.014, 5, IRON);
    let c = at - Vec3::Y * 0.17;
    for k in 0..6 {
        let (a0, a1) = (k as f32 * 0.6 - 0.2, (k + 1) as f32 * 0.6 - 0.2);
        let p = |a: f32| c + vec3(-a.sin() * 0.07, a.cos() * 0.07, 0.0);
        tube(mb, p(a0 + PI * 0.06), p(a1 + PI * 0.06), 0.014 - k as f32 * 0.0015, 5, IRON);
    }
}

/// Tongues of flame standing on a patch `width` wide across `side` at
/// `at`: crossed blades, white-hot at the foot, red at the tip.
fn flames(mb: &mut MeshBuilder, at: Vec3, side: Vec3, width: f32, height: f32, seed: i32) {
    let out = Vec3::Y.cross(side).normalize_or_zero();
    let n = ((width / 0.07) as i32).max(2);
    let from = mb.indices.len();
    for k in 0..n {
        let s = (k as f32 + 0.5) / n as f32 - 0.5;
        let h = height * (0.55 + 0.6 * hash(k, seed, 521) - s.abs() * 0.7);
        let base = at + side * s * width + out * (hash(k, seed, 522) - 0.5) * 0.08;
        let tip = base + Vec3::Y * h + side * (hash(k, seed, 523) - 0.5) * 0.06;
        for across in [side, out] {
            let i = [
                mb.push(base - across * 0.05, Vec2::ZERO, Vec3::Y, HOT),
                mb.push(base + across * 0.05, Vec2::ZERO, Vec3::Y, HOT),
                mb.push(base + Vec3::Y * h * 0.5 + across * 0.035, Vec2::ZERO, Vec3::Y, EMBER),
                mb.push(tip, Vec2::ZERO, Vec3::Y, Color::new(0.9, 0.2, 0.04, 1.0)),
                mb.push(base + Vec3::Y * h * 0.5 - across * 0.035, Vec2::ZERO, Vec3::Y, EMBER),
            ];
            mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[4], i[4], i[2], i[3]]);
        }
    }
    mb.burns_wide(from, at, side * width, height * 1.25);
}

/// A sword standing point down at `at`: a steel blade, a guard, a bound
/// grip and a pommel. `across` is the way its guard lies.
fn sword(steel: &mut MeshBuilder, iron: &mut MeshBuilder, at: Vec3, across: Vec3, len: f32) {
    let thin = Vec3::Y.cross(across).normalize_or_zero();
    let size = |w: f32, h: f32, t: f32| across.abs() * w + Vec3::Y * h + thin.abs() * t;
    steel.cuboid(at + Vec3::Y * (0.1 + len / 2.0), size(0.055, len - 0.1, 0.01), 0.0, STEEL, 1.0);
    // The point.
    let tip = [at, at + Vec3::Y * 0.1 + across * 0.0275, at + Vec3::Y * 0.1 - across * 0.0275];
    for s in [-1.0f32, 1.0] {
        let n = thin * s;
        let i = tip.map(|p| steel.push(p + n * 0.005, Vec2::ZERO, n, STEEL));
        steel.indices.extend_from_slice(&i);
    }
    let top = at + Vec3::Y * len;
    iron.cuboid(top + Vec3::Y * 0.012, size(0.2, 0.026, 0.03), 0.0, IRON, 1.0);
    tube(iron, top + Vec3::Y * 0.02, top + Vec3::Y * 0.17, 0.015, 6, LEATHER_C);
    ball(iron, top + Vec3::Y * 0.19, Vec3::splat(0.026), 8, IRON);
}

/// A round shield hung flat on a wall at `c`, facing `n` (an axis of the
/// room): planks, an iron rim and a boss.
fn shield(wood: &mut MeshBuilder, iron: &mut MeshBuilder, c: Vec3, n: Vec3, r: f32, color: Color) {
    disc_facing(wood, c, n, r, 20, color);
    let (u, v) = if n.x.abs() > 0.5 { (Vec3::Z, Vec3::Y) } else { (Vec3::X, Vec3::Y) };
    for k in 0..20 {
        let p = |k: i32| {
            let a = k as f32 / 20.0 * TAU;
            c + (u * a.cos() + v * a.sin()) * r + n * 0.004
        };
        tube(iron, p(k), p(k + 1), 0.016, 5, IRON);
    }
    ball(iron, c + n * 0.005, Vec3::splat(r * 0.3) - n.abs() * r * 0.14, 10, tone(STEEL, 0.7));
}

// --- Rock ----------------------------------------------------------------------

/// How far the rock stands out from the wall `k` at a point of it (metres
/// along it, height).
fn bulge(k: usize, a: f32, y: f32) -> f32 {
    let f = fbm(a * 0.85 + k as f32 * 9.7, y * 0.85 + 3.1, 256, 511, 3);
    let rough = noise(a * 3.1 + k as f32 * 5.3, y * 3.1, 256, 512);
    0.34 * smooth(0.28, 0.8, f) + 0.09 * rough
}

/// A point of the rock of the wall `k`, `lift` off its face.
fn on_rock(w: &Wall, k: usize, a: f32, y: f32, lift: f32) -> Vec3 {
    w.start + w.along * a + Vec3::Y * y + w.inward * (bulge(k, a, y) + lift)
}

/// A wall of rough rock: a grid whose points are pushed into the room by
/// [`bulge`], without the cells whose middle is in `hole`.
fn rock_wall(mb: &mut MeshBuilder, w: &Wall, k: usize, cell: f32, hole: impl Fn(f32, f32) -> bool) {
    let (nu, nv) = ((w.length / cell).ceil() as u32, (HEIGHT / cell).ceil() as u32);
    let first = mb.len() as u16;
    for j in 0..=nv {
        for i in 0..=nu {
            let (a, y) = (w.length * i as f32 / nu as f32, HEIGHT * j as f32 / nv as f32);
            let b = bulge(k, a, y);
            let (da, dy) = ((bulge(k, a + 0.06, y) - b) / 0.06, (bulge(k, a, y + 0.06) - b) / 0.06);
            let n = (w.inward - w.along * da - Vec3::Y * dy).normalize_or_zero();
            let shade = 0.5 + 0.8 * b;
            mb.push(
                on_rock(w, k, a, y, 0.0),
                vec2(a, -y) * 0.45,
                n,
                Color::new(shade, shade, shade, 1.0),
            );
        }
    }
    let row = nu as u16 + 1;
    for j in 0..nv as u16 {
        for i in 0..nu as u16 {
            let (a, y) =
                (w.length * (i as f32 + 0.5) / nu as f32, HEIGHT * (j as f32 + 0.5) / nv as f32);
            if hole(a, y) {
                continue;
            }
            let p = first + j * row + i;
            mb.indices.extend_from_slice(&[p, p + 1, p + row + 1, p, p + row + 1, p + row]);
        }
    }
}

/// A glowing crack in the rock of the wall `k`: it wanders from (`a`, `y`)
/// for `len` metres, white-hot in the middle, red at its edges, thinner
/// towards its end.
fn crack(
    mb: &mut MeshBuilder,
    w: &Wall,
    k: usize,
    (a, y): (f32, f32),
    len: f32,
    heading: f32,
    seed: i32,
) {
    let steps = (len / 0.11).ceil() as i32;
    let (mut a, mut y, mut dir) = (a, y, heading);
    let mut last: Option<[u16; 3]> = None;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let width = 0.02 * (1.0 - t).powf(0.7) + 0.003;
        let (da, dy) = (dir.cos(), dir.sin());
        let p = |side: f32| {
            let (pa, py) = (
                (a - dy * side * width).clamp(0.02, w.length - 0.02),
                (y + da * side * width).clamp(0.02, HEIGHT - 0.02),
            );
            on_rock(w, k, pa, py, 0.035)
        };
        let edge = Color::new(0.75, 0.13, 0.03, 1.0);
        let core = if t < 0.6 { HOT } else { EMBER };
        let row = [
            mb.push(p(-1.0), Vec2::ZERO, w.inward, edge),
            mb.push(p(0.0), Vec2::ZERO, w.inward, core),
            mb.push(p(1.0), Vec2::ZERO, w.inward, edge),
        ];
        if let Some(l) = last {
            mb.indices.extend_from_slice(&[l[0], row[0], row[1], l[0], row[1], l[1]]);
            mb.indices.extend_from_slice(&[l[1], row[1], row[2], l[1], row[2], l[2]]);
        }
        last = Some(row);
        dir = heading + (hash(seed, s, 531) - 0.5) * 1.7;
        a += dir.cos() * len / steps as f32;
        y += dir.sin() * len / steps as f32;
    }
}

/// A stretch of lava channel from `a` to `b` (its middle line on the
/// floor): the lava between two kerbs of stone.
fn channel(lava: &mut MeshBuilder, stone: &mut MeshBuilder, a: Vec3, b: Vec3) {
    let along = (b - a).normalize_or_zero();
    let side = vec3(-along.z, 0.0, along.x);
    let steps = ((b - a).length() / 0.8).ceil() as i32;
    for k in 0..steps {
        let (p, q) = (a.lerp(b, k as f32 / steps as f32), a.lerp(b, (k + 1) as f32 / steps as f32));
        let y = Vec3::Y * 0.09;
        let h = side * CHANNEL_HALF;
        let uv = |v: Vec3| vec2(v.x, v.z) * 0.9;
        let c = [p - h + y, p + h + y, q + h + y, q - h + y];
        let c = if (c[1] - c[0]).cross(c[2] - c[0]).y < 0.0 { [c[0], c[3], c[2], c[1]] } else { c };
        lava.quad(c, c.map(uv), WHITE);
        for s in [-1.0f32, 1.0] {
            let m = (p + q) / 2.0 + side * s * (CHANNEL_HALF + 0.07) + Vec3::Y * 0.085;
            let size = along.abs() * (q - p).length() + Vec3::Y * 0.17 + side.abs() * 0.14;
            stone.cuboid(m, size, 0.0, KERB, 0.5);
        }
    }
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 16 } else { 10 };
    let ((rock_px, floor_px), (lake_px, lava_px)) =
        both(|| both(basalt, paving), || both(lake, molten));
    let rock_tex = Some(kit.texture(rock_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let lake_tex = Some(kit.texture(lake_px, false));
    let lava_tex = Some(kit.texture(lava_px, true));
    let sky_tex = Some(kit.texture(red_sky(), false));
    let fall_tex = Some(kit.texture(cascade(), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let ws = walls();
    let c = cell(quality);
    let lava_light = vec3(1.0, 0.4, 0.12);

    // The fire baskets on the walls where no lava runs.
    let cressets: [(usize, f32); 4] = [(0, HX + 2.35), (0, HX + 4.7), (1, 1.1), (1, HX + 2.6)];
    let hearth = vec3(HX - 0.6, 1.0, 0.0);
    let pour = vec3(-0.7, 0.0, HZ - 1.05);

    let mut lights = table_lights(vec3(1.0, 0.93, 0.8), table);
    // The fall, its pool and the channels.
    lights.push(light(vec3(-HX + 0.9, 2.1, 0.0), lava_light, 2.2, false));
    lights.push(light(vec3(-HX + 1.2, 0.6, 0.0), lava_light, 2.6, false));
    for (x, z) in [
        (-HX + CHANNEL, 2.4f32),
        (-HX + CHANNEL, -2.4),
        (-3.7, HZ - CHANNEL),
        (-3.7, -HZ + CHANNEL),
    ] {
        lights.push(light(vec3(x, 0.45, z), lava_light, 1.1, false));
    }
    lights.push(light(hearth + vec3(-0.9, 0.5, 0.0), vec3(1.0, 0.5, 0.18), 3.6, false));
    lights.push(light(vec3(0.0, 1.3, -HZ + 0.3), vec3(1.0, 0.36, 0.14), 2.0, false));
    lights.push(light(vec3(0.0, 4.4, 0.0), vec3(1.0, 0.3, 0.14), 1.0, false));
    lights.push(light(pour + vec3(0.0, 1.0, -0.3), lava_light, 0.5, false));
    for &(wi, along) in &cressets {
        let w = &ws[wi];
        lights.push(light(
            w.start + w.along * along + w.inward * 0.6 + Vec3::Y * 2.0,
            vec3(1.0, 0.56, 0.22),
            1.1,
            false,
        ));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.17, 0.13, 0.135), table, 3.8);
    lit.occlude_box(vec3(HX - 0.5, 0.45, 0.0), vec3(1.0, 0.9, 2.6));

    let mut rock = MeshBuilder::default();
    let mut stone = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut steel = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut lava = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut pools = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // The floor: the worn tops of basalt columns, six-sided.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / c) as u32, (2.0 * HZ / c) as u32);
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
        v.uv = vec2(v.position.x / 1.8, v.position.z / 1.559);
    }
    lit.floor(kit, floor, floor_tex, 0.1, (0.5, 60.0, 0.2));

    // --- The rock: four walls, the roof and its crater ---------------------------
    let mouth = |a: f32, y: f32| {
        let x = (a - HX).abs() / MOUTH;
        x < 1.0 && (y < MOUTH_SPRING || x * x + ((y - MOUTH_SPRING) / MOUTH_RISE).powi(2) < 1.0)
    };
    for (k, w) in ws.iter().enumerate() {
        rock_wall(&mut rock, w, k, c, |a, y| k == 0 && mouth(a, y));
    }
    // The roof, bulging down, open over the table.
    {
        let first = rock.len() as u16;
        let (nu, nv) = ((2.0 * HX / c).ceil() as u32, (2.0 * HZ / c).ceil() as u32);
        for j in 0..=nv {
            for i in 0..=nu {
                let (x, z) =
                    (-HX + 2.0 * HX * i as f32 / nu as f32, -HZ + 2.0 * HZ * j as f32 / nv as f32);
                let b = bulge(5, x, z);
                let (dx, dz) =
                    ((bulge(5, x + 0.06, z) - b) / 0.06, (bulge(5, x, z + 0.06) - b) / 0.06);
                let n = vec3(dx, -1.0, dz).normalize_or_zero();
                let shade = 0.46 + 0.7 * b;
                rock.push(
                    vec3(x, HEIGHT - b * 0.8, z),
                    vec2(x, z) * 0.45,
                    n,
                    Color::new(shade, shade, shade, 1.0),
                );
            }
        }
        let row = nu as u16 + 1;
        for j in 0..nv as u16 {
            for i in 0..nu as u16 {
                let x = -HX + 2.0 * HX * (i as f32 + 0.5) / nu as f32;
                let z = -HZ + 2.0 * HZ * (j as f32 + 0.5) / nv as f32;
                if (x / CRATER.x).powi(2) + (z / CRATER.y).powi(2) < 1.0 {
                    continue;
                }
                let p = first + j * row + i;
                mb_quad(&mut rock, [p, p + row, p + row + 1, p + 1]);
            }
        }
    }
    // The crater: a lip of rock under the roof, the shaft above it lit by
    // the sky, and the sky.
    {
        let n = if detailed { 28 } else { 14 };
        let mut shaft = MeshBuilder::default();
        // (height, scale of the opening, brightness).
        let lip = [
            (HEIGHT - 0.1, 1.34),
            (HEIGHT - 0.34, 1.12),
            (HEIGHT - 0.3, 0.98),
            (HEIGHT + 0.25, 0.95),
        ];
        let up = [(HEIGHT + 0.25, 0.95, 0.5), (4.0, 0.9, 0.9), (4.8, 0.8, 1.4), (SHAFT, 0.74, 2.0)];
        let at = |k: i32, y: f32, s: f32| {
            let a = k as f32 / n as f32 * TAU;
            let rough = 1.0 + 0.1 * (hash(k.rem_euclid(n), (y * 7.0) as i32, 541) - 0.5);
            vec3(a.cos() * CRATER.x * s * rough, y, a.sin() * CRATER.y * s * rough)
        };
        for k in 0..n {
            for pair in lip.windows(2) {
                let ((y0, s0), (y1, s1)) = (pair[0], pair[1]);
                let q = [at(k, y0, s0), at(k + 1, y0, s0), at(k + 1, y1, s1), at(k, y1, s1)];
                let mid = (q[0] + q[2]) / 2.0;
                face(&mut rock, q, vec3(-mid.x, -1.5, -mid.z), Color::new(0.6, 0.6, 0.6, 1.0));
            }
            for pair in up.windows(2) {
                let ((y0, s0, b0), (y1, s1, b1)) = (pair[0], pair[1]);
                let q = [at(k, y0, s0), at(k + 1, y0, s0), at(k + 1, y1, s1), at(k, y1, s1)];
                let col =
                    |b: f32| Color::new(b.min(1.0), (b * 0.5).min(1.0), (b * 0.26).min(1.0), 1.0);
                let uv = |p: Vec3, k: i32| vec2(k as f32 / n as f32 * 4.0, -p.y * 0.45);
                let nrm = vec3(-q[0].x, 0.0, -q[0].z).normalize_or_zero();
                let i = [
                    shaft.push(q[0], uv(q[0], k), nrm, col(b0)),
                    shaft.push(q[1], uv(q[1], k + 1), nrm, col(b0)),
                    shaft.push(q[2], uv(q[2], k + 1), nrm, col(b1)),
                    shaft.push(q[3], uv(q[3], k), nrm, col(b1)),
                ];
                shaft.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
        add_glow(kit, shaft, rock_tex);
        let mut sky = MeshBuilder::default();
        board(
            &mut sky,
            vec3(0.0, SHAFT - 0.02, 0.0),
            Vec3::X,
            Vec3::Z,
            CRATER.x * 1.8,
            CRATER.y * 1.8,
            WHITE,
        );
        let smoke = View { drift: 0.05, ..View::STILL };
        add_view(kit, sky, sky_tex, smoke);
        // Sparks drifting up the shaft.
        if detailed {
            for k in 0..14 {
                let a = hash(k, 1, 542) * TAU;
                let r = hash(k, 2, 542).sqrt();
                let p = vec3(
                    a.cos() * CRATER.x * 0.7 * r,
                    3.3 + hash(k, 3, 542) * 1.9,
                    a.sin() * CRATER.y * 0.7 * r,
                );
                halos.push((p, 0.03 + 0.03 * hash(k, 4, 542), Color::new(1.0, 0.6, 0.2, 0.9)));
            }
        }
    }

    // The mouth of the cave: a collar of rock, the tunnel behind it, its
    // floor, and the crater's lake beyond.
    {
        let w = &ws[0];
        let n = if detailed { 26 } else { 14 };
        // Round the opening from the floor at its left to the floor at its
        // right; `s` scales it about its middle.
        let outline = |k: i32, s: f32| {
            let t = k as f32 / n as f32;
            let (x, y) = if t < 0.22 {
                (-1.0, t / 0.22 * MOUTH_SPRING)
            } else if t > 0.78 {
                (1.0, (1.0 - t) / 0.22 * MOUTH_SPRING)
            } else {
                let a = PI - (t - 0.22) / 0.56 * PI;
                (a.cos(), MOUTH_SPRING + a.sin() * MOUTH_RISE)
            };
            let rough = 1.0 + 0.07 * (hash(k, (s * 10.0) as i32, 543) - 0.5);
            (
                HX + x * MOUTH * s * rough,
                (y * if y > 0.01 { 0.5 + 0.5 * s * rough } else { 1.0 }).max(0.0),
            )
        };
        let rings = [(1.3, 0.05), (1.12, 0.3), (0.98, 0.22), (0.92, -0.25), (0.86, -1.0)];
        for k in 0..n {
            for pair in rings.windows(2) {
                let ((s0, o0), (s1, o1)) = (pair[0], pair[1]);
                let p = |k: i32, s: f32, o: f32| {
                    let (a, y) = outline(k, s);
                    w.start + w.along * a + Vec3::Y * y + w.inward * o
                };
                let q = [p(k, s0, o0), p(k + 1, s0, o0), p(k + 1, s1, o1), p(k, s1, o1)];
                let middle = w.start + w.along * HX + Vec3::Y * 1.2;
                let out = (middle - (q[0] + q[2]) / 2.0).normalize_or_zero() + w.inward * 0.6;
                let shade = if o1 < 0.0 { 0.45 } else { 0.64 };
                face(&mut rock, q, out, Color::new(shade, shade, shade, 1.0));
            }
        }
        face(
            &mut rock,
            [
                vec3(-MOUTH, 0.0, -HZ + 0.3),
                vec3(MOUTH, 0.0, -HZ + 0.3),
                vec3(MOUTH, 0.0, -HZ - 1.0),
                vec3(-MOUTH, 0.0, -HZ - 1.0),
            ],
            Vec3::Y,
            Color::new(0.45, 0.45, 0.45, 1.0),
        );
        let mut view = MeshBuilder::default();
        board(&mut view, vec3(0.0, 1.3, -HZ - 1.7), Vec3::X, Vec3::Y, 10.0, 5.0, WHITE);
        let lake = View {
            horizon: 0.56,
            sea: 0.55,
            drift: 0.02,
            clouds: (0.0, 0.3),
            heat: 2.0,
            wide: 2.0,
            ..View::STILL
        };
        add_view(kit, view, lake_tex, lake);
        halos.push((vec3(0.0, 1.2, -HZ - 0.4), 1.3, Color::new(1.0, 0.36, 0.12, 0.2)));
    }

    // Stands of basalt columns: in the corners, at either side of the
    // cave's mouth and of the lava fall.
    for (sx, sz, seed) in
        [(1.0f32, -1.0f32, 551u32), (1.0, 1.0, 553), (-1.0, -1.0, 555), (-1.0, 1.0, 557)]
    {
        let corner = vec3(sx * HX, 0.0, sz * HZ);
        let reach = if sx > 0.0 { 3 } else { 2 };
        columns(&mut rock, corner - vec3(sx, 0.0, sz) * 0.25, corner, reach, 3.3, seed);
    }
    for (s, seed) in [(-1.0f32, 559u32), (1.0, 561)] {
        let at = vec3(s * (MOUTH + 0.55), 0.0, -HZ + 0.15);
        columns(&mut rock, at, at - Vec3::Z * 0.2, 2, 2.9, seed);
        let at = vec3(-HX + 0.12, 0.0, s * 1.75);
        columns(&mut rock, at, at - Vec3::X * 0.2, 2, 3.3, seed + 20);
    }

    // A fringe of columns hangs from the roof along the walls, like the
    // pipes of an organ.
    if medium {
        for (k, w) in ws.iter().enumerate() {
            let count = (w.length / 0.31) as i32;
            for i in 0..count {
                let along = (i as f32 + 0.5) * w.length / count as f32;
                let mid = (along - w.length / 2.0).abs();
                // Not over the cave's mouth, the lava fall or the hood.
                if (k == 0 && mid < MOUTH + 0.9) || (k == 2 && mid < 1.0) || (k == 3 && mid < 1.7) {
                    continue;
                }
                for row in 0..2 {
                    if hash(i, row + 10 * k as i32, 563) < 0.25 || (row == 1 && !detailed) {
                        continue;
                    }
                    let len = 0.2
                        + 0.75 * hash(i, row + 10 * k as i32, 564).powi(2)
                        + 0.2 * (1 - row) as f32;
                    let out = bulge(k, along, HEIGHT - 0.3) + 0.06 + row as f32 * 0.33;
                    let top = w.start
                        + w.along * (along + row as f32 * 0.15)
                        + w.inward * out
                        + Vec3::Y * HEIGHT;
                    let shade = 0.5 + 0.3 * hash(i, row, 565);
                    hanging(&mut rock, top, 0.19, len, Color::new(shade, shade, shade * 1.03, 1.0));
                }
            }
        }
    }

    // --- Lava --------------------------------------------------------------------
    // The fall down the left wall, from a spout of columns into the pool.
    {
        let x = -HX + 0.42;
        let rows = if detailed { 8 } else { 4 };
        let mut fall = MeshBuilder::default();
        for j in 0..=rows {
            let t = j as f32 / rows as f32;
            let y = 0.12 + (HEIGHT - 0.25) * t;
            let half = 0.62 - 0.16 * t;
            // It leaves the rock at the top and falls clear of it.
            let out = x + 0.25 * (1.0 - t).powf(0.5) - 0.2;
            for (s, shade) in [(-1.0f32, 0.55f32), (-0.45, 1.0), (0.45, 1.0), (1.0, 0.55)] {
                let wob = 0.05 * (hash(j, 0, 571) - 0.5);
                fall.push(
                    vec3(out + 0.06 * (1.0 - s * s), y, s * half + wob),
                    vec2(0.5 + s * 0.2, -y * 0.3),
                    Vec3::X,
                    Color::new(shade, shade, shade, 1.0),
                );
            }
        }
        for j in 0..rows as u16 {
            for i in 0..3u16 {
                let p = j * 4 + i;
                mb_quad(&mut fall, [p, p + 1, p + 5, p + 4]);
            }
        }
        let run = living::lava(0.05, vec2(0.0, -1.0), 0.6, 1.0, 0.15);
        kit.live(Kind::Lava, fall, fall_tex, run, Surface::UNLIT);
        // The spout: a ledge of short columns the lava runs over.
        for k in -2i32..=2 {
            let z = k as f32 * 0.3;
            column(
                &mut rock,
                vec3(-HX + 0.2, HEIGHT - 0.5 - (k.abs() as f32) * 0.02, z),
                0.2,
                0.3,
                0.5,
                Color::new(0.7, 0.7, 0.7, 1.0),
            );
        }
        halos.push((vec3(x + 0.3, 0.35, 0.0), 0.8, Color::new(1.0, 0.5, 0.15, 0.22)));
    }
    // The pool: half a disc of lava in a kerb of stone.
    {
        let at = vec3(-HX + 0.25, 0.2, 0.0);
        let n = if detailed { 16 } else { 8 };
        let p = |k: i32, r: f32, y: f32| {
            let a = -PI / 2.0 + k as f32 / n as f32 * PI;
            vec3(at.x + a.cos() * r, y, at.z + a.sin() * r)
        };
        for k in 0..n {
            let (a, b) = (p(k, POOL, at.y), p(k + 1, POOL, at.y));
            let uv = |v: Vec3| vec2(v.x, v.z) * 0.9;
            let i = [
                lava.push(at, uv(at), Vec3::Y, WHITE),
                lava.push(b, uv(b), Vec3::Y, WHITE),
                lava.push(a, uv(a), Vec3::Y, WHITE),
            ];
            lava.indices.extend_from_slice(&i);
            let (r0, r1, top) = (POOL - 0.02, POOL + 0.2, 0.3);
            face(
                &mut stone,
                [p(k, r0, top), p(k + 1, r0, top), p(k + 1, r1, top), p(k, r1, top)],
                Vec3::Y,
                KERB,
            );
            face(
                &mut stone,
                [p(k, r1, 0.0), p(k + 1, r1, 0.0), p(k + 1, r1, top), p(k, r1, top)],
                p(k, 1.0, 0.0) - at,
                KERB,
            );
            face(
                &mut stone,
                [p(k, r0, 0.1), p(k + 1, r0, 0.1), p(k + 1, r0, top), p(k, r0, top)],
                at - p(k, 1.0, 0.0),
                tone(KERB, 0.8),
            );
        }
    }
    // The channels: along the left wall from the pool to both corners,
    // then along the back and the front walls to a grated sump each.
    {
        let (x, z) = (-HX + CHANNEL, HZ - CHANNEL);
        for s in [-1.0f32, 1.0] {
            channel(
                &mut lava,
                &mut stone,
                vec3(x, 0.0, s * (POOL + 0.2)),
                vec3(x, 0.0, s * (z + CHANNEL_HALF)),
            );
            channel(
                &mut lava,
                &mut stone,
                vec3(x + CHANNEL_HALF, 0.0, s * z),
                vec3(CHANNEL_END, 0.0, s * z),
            );
            // The sump: a kerb across the end, an iron grate over it.
            let end = vec3(CHANNEL_END + 0.07, 0.085, s * z);
            stone.cuboid(end, vec3(0.14, 0.17, 2.0 * CHANNEL_HALF + 0.28), 0.0, KERB, 0.5);
            let bars = if medium { 7 } else { 4 };
            for k in 0..bars {
                let bx = CHANNEL_END - 0.08 - k as f32 * 0.55 / bars as f32;
                iron.cuboid(
                    vec3(bx, 0.185, s * z),
                    vec3(0.03, 0.03, 2.0 * CHANNEL_HALF + 0.3),
                    0.0,
                    IRON,
                    1.0,
                );
            }
            for dz in [-1.0f32, 1.0] {
                iron.cuboid(
                    vec3(CHANNEL_END - 0.3, 0.2, s * z + dz * (CHANNEL_HALF + 0.12)),
                    vec3(0.66, 0.03, 0.04),
                    0.0,
                    IRON,
                    1.0,
                );
            }
            // The light of the lava on the floor beside it.
            for (c, w, h) in [
                (vec3(x + 0.5, 0.012, s * 2.5), 1.7, 2.6),
                (vec3(-3.9, 0.012, s * (z - 0.5)), 2.8, 1.7),
            ] {
                pools.quad(
                    [
                        c + vec3(-w / 2.0, 0.0, h / 2.0),
                        c + vec3(w / 2.0, 0.0, h / 2.0),
                        c + vec3(w / 2.0, 0.0, -h / 2.0),
                        c + vec3(-w / 2.0, 0.0, -h / 2.0),
                    ],
                    [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                    Color::new(1.0, 0.42, 0.12, 0.22),
                );
            }
        }
        let c = vec3(-HX + 1.4, 0.012, 0.0);
        pools.quad(
            [
                c + vec3(-1.6, 0.0, 2.2),
                c + vec3(1.6, 0.0, 2.2),
                c + vec3(1.6, 0.0, -2.2),
                c + vec3(-1.6, 0.0, -2.2),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(1.0, 0.45, 0.14, 0.32),
        );
    }
    // Glowing cracks in the rock of every wall.
    if medium {
        let mut cracks = MeshBuilder::default();
        let list: [(usize, f32, f32, f32, f32); 14] = [
            (0, 1.2, 0.3, 1.6, 1.2),
            (0, 2.6, 1.9, 1.2, 0.5),
            (0, 8.6, 2.9, 1.5, -1.9),
            (0, 9.9, 0.9, 1.3, 1.9),
            (1, 2.3, 0.4, 1.5, 1.4),
            (1, 4.6, 3.0, 1.4, -1.3),
            (1, 7.6, 0.5, 1.7, 1.8),
            (1, 9.6, 2.9, 1.3, -1.6),
            (2, 1.1, 0.6, 1.5, 1.3),
            (2, 2.2, 3.0, 1.4, -1.9),
            (2, 5.8, 3.0, 1.4, -1.2),
            (2, 6.9, 0.6, 1.5, 1.8),
            (3, 0.9, 2.9, 1.4, -1.3),
            (3, 7.2, 2.8, 1.3, -1.8),
        ];
        for (k, &(wi, a, y, len, heading)) in list.iter().enumerate() {
            crack(&mut cracks, &ws[wi], wi, (a, y), len, heading, k as i32);
            if detailed {
                // A branch half way along.
                let (ba, by) = (a + heading.cos() * len * 0.4, y + heading.sin() * len * 0.4);
                crack(&mut cracks, &ws[wi], wi, (ba, by), len * 0.5, heading + 0.9, k as i32 + 40);
            }
        }
        add_glow(kit, lively::lit_by(cracks, lively::Light::Fire(0.9)), None);
    }

    // --- The hearth on the right wall --------------------------------------------
    {
        let x = HX;
        let block = Color::new(0.82, 0.8, 0.8, 1.0);
        // The bed of stone with its trough of coals, the back, two piers.
        stone.cuboid(vec3(x - 0.5, 0.4, 0.0), vec3(1.0, 0.8, 2.6), 0.0, block, 0.5);
        stone.cuboid(vec3(x - 0.52, 0.84, 0.0), vec3(1.06, 0.08, 2.7), 0.0, tone(block, 1.1), 0.5);
        stone.cuboid(vec3(x - 0.1, 1.5, 0.0), vec3(0.2, 1.3, 2.6), 0.0, tone(block, 0.7), 0.5);
        for s in [-1.0f32, 1.0] {
            stone.cuboid(vec3(x - 0.42, 1.4, s * 1.18), vec3(0.84, 1.1, 0.26), 0.0, block, 0.5);
        }
        // The coals: a glowing bed, darker lumps on it, flames.
        let bed = vec3(x - 0.52, 0.885, 0.0);
        let q = [
            bed + vec3(-0.34, 0.0, 0.85),
            bed + vec3(0.3, 0.0, 0.85),
            bed + vec3(0.3, 0.0, -0.85),
            bed + vec3(-0.34, 0.0, -0.85),
        ];
        lava.quad(q, q.map(|p| vec2(p.x, p.z) * 1.7), Color::new(1.0, 0.86, 0.7, 1.0));
        iron.cuboid(bed + vec3(-0.37, 0.0, 0.0), vec3(0.05, 0.07, 1.8), 0.0, IRON, 1.0);
        if medium {
            for k in 0..9 {
                let p = bed + vec3(-0.25 + hash(k, 0, 581) * 0.5, 0.03, -0.75 + k as f32 * 0.18);
                let hot = hash(k, 1, 581) > 0.45;
                let lump = Vec3::splat(0.05 + 0.03 * hash(k, 2, 581));
                ball(
                    if hot { &mut glow } else { &mut iron },
                    p,
                    lump,
                    6,
                    if hot { EMBER } else { IRON_DARK },
                );
            }
        }
        flames(&mut glow, bed + vec3(0.02, 0.02, 0.0), Vec3::Z, 1.5, 0.55, 3);
        halos.push((bed + vec3(-0.1, 0.25, 0.0), 0.9, Color::new(1.0, 0.5, 0.16, 0.4)));
        // The hood: black iron plates narrowing to a flue, riveted bands.
        let (y0, y1, y2) = (2.05, 2.9, HEIGHT);
        let ring = |y: f32, hx: f32, hz: f32| {
            [vec3(x - 2.0 * hx, y, hz), vec3(x - 2.0 * hx, y, -hz), vec3(x, y, -hz), vec3(x, y, hz)]
        };
        let (a, b, t) = (ring(y0, 0.56, 1.36), ring(y1, 0.22, 0.42), ring(y2, 0.22, 0.42));
        for k in 0..3 {
            let out = [-Vec3::X, -Vec3::Z, Vec3::Z][k] + Vec3::Y * 0.4;
            let (i, j) = [(0, 1), (1, 2), (3, 0)][k];
            face(&mut iron, [a[i], a[j], b[j], b[i]], out, IRON);
            face(&mut iron, [b[i], b[j], t[j], t[i]], out, IRON);
            // The skirt round the hood's rim.
            let down = Vec3::Y * 0.14;
            face(&mut iron, [a[i] - down, a[j] - down, a[j], a[i]], out, IRON_DARK);
        }
        if medium {
            for k in 0..9 {
                let z = -1.2 + k as f32 * 0.3;
                ball(
                    &mut iron,
                    vec3(x - 1.125, y0 - 0.07, z),
                    Vec3::splat(0.022),
                    6,
                    tone(IRON, 1.5),
                );
            }
        }
        // Two chains hold the hood's corners to the roof.
        for s in [-1.0f32, 1.0] {
            chain(&mut iron, vec3(x - 1.05, HEIGHT - 0.1, s * 1.3), HEIGHT - 0.1 - y0, detailed);
        }

        // The bellows beside the hearth: two boards, pleated leather, a
        // nozzle into the fire, a pole to work them.
        let at = vec3(x - 0.55, 1.0, 1.55);
        let board_at = |lift: f32| {
            [
                at + vec3(-0.07, 0.0, 0.0),
                at + vec3(0.07, 0.0, 0.0),
                at + vec3(0.4, lift, 1.15),
                at + vec3(-0.4, lift, 1.15),
            ]
        };
        let (lower, upper) = (board_at(-0.02), board_at(0.5));
        face(&mut wood, upper, Vec3::Y, WOOD);
        face(&mut wood, upper.map(|p| p - Vec3::Y * 0.03), -Vec3::Y, WOOD_DARK);
        face(&mut wood, lower, -Vec3::Y, WOOD_DARK);
        face(&mut wood, lower.map(|p| p + Vec3::Y * 0.03), Vec3::Y, WOOD);
        for (i, j, out) in [(1usize, 2usize, Vec3::X), (3, 0, -Vec3::X), (2, 3, Vec3::Z)] {
            // Each side in three pleats: six strips that fold in and out.
            let fold = |p: Vec3, q: Vec3, k: i32| {
                p.lerp(q, k as f32 / 6.0) - out * if k % 2 == 1 { 0.07 } else { 0.0 }
            };
            for k in 0..6 {
                let q = [
                    fold(lower[i], upper[i], k),
                    fold(lower[j], upper[j], k),
                    fold(lower[j], upper[j], k + 1),
                    fold(lower[i], upper[i], k + 1),
                ];
                let (up, shade) = if k % 2 == 0 { (-0.6, 0.7) } else { (0.6, 1.25) };
                face(&mut wood, q, out + Vec3::Y * up, tone(LEATHER_C, shade));
            }
        }
        // Iron straps and studs along the upper board.
        for t in [0.25f32, 0.6, 0.92] {
            let (l, r) = (upper[0].lerp(upper[3], t), upper[1].lerp(upper[2], t));
            iron.cuboid(
                (l + r) / 2.0 + Vec3::Y * 0.006,
                vec3((r - l).length(), 0.012, 0.035),
                0.0,
                IRON,
                1.0,
            );
        }
        cone(
            &mut iron,
            at + vec3(0.0, 0.0, 0.02),
            at + vec3(0.0, -0.04, -0.4),
            0.06,
            0.03,
            8,
            IRON,
        );
        for (dx, dz) in [(-0.3f32, 0.3f32), (0.3, 0.3), (-0.34, 1.1), (0.34, 1.1)] {
            wood.cuboid(
                vec3(at.x + dx, 0.5, at.z + dz),
                vec3(0.08, 1.0, 0.08),
                0.0,
                WOOD_DARK,
                1.0,
            );
        }
        wood.cuboid(vec3(at.x, 0.94, at.z + 0.7), vec3(0.78, 0.06, 0.9), 0.0, WOOD_DARK, 1.0);
        tube(&mut wood, at + vec3(0.0, 0.5, 1.25), at + vec3(-0.5, 1.0, -0.1), 0.025, 6, WOOD);
        chain(&mut iron, at + vec3(0.0, 0.5, 1.25), 0.1, false);
    }

    // The great anvil on its stump before the hearth, a hammer and a blade
    // still glowing on it.
    {
        let at = vec3(3.55, 0.0, 0.3);
        cone(&mut wood, at, at + Vec3::Y * 0.5, 0.36, 0.33, segs, WOOD);
        for y in [0.1f32, 0.4] {
            cone(&mut iron, at + Vec3::Y * y, at + Vec3::Y * (y + 0.05), 0.365, 0.36, segs, IRON);
        }
        let dark = tone(IRON, 1.25);
        iron.cuboid(at + Vec3::Y * 0.56, vec3(0.3, 0.12, 0.5), 0.0, dark, 1.0);
        iron.cuboid(at + Vec3::Y * 0.7, vec3(0.2, 0.18, 0.32), 0.0, dark, 1.0);
        iron.cuboid(at + Vec3::Y * 0.86, vec3(0.26, 0.16, 0.66), 0.0, dark, 1.0);
        // Its face, worn bright; the horn; the heel.
        steel.cuboid(at + Vec3::Y * 0.945, vec3(0.262, 0.012, 0.662), 0.0, tone(STEEL, 0.85), 1.0);
        cone(
            &mut iron,
            at + vec3(0.0, 0.87, -0.33),
            at + vec3(0.0, 0.92, -0.78),
            0.085,
            0.012,
            12,
            dark,
        );
        iron.cuboid(at + vec3(0.0, 0.9, 0.4), vec3(0.2, 0.08, 0.16), 0.0, dark, 1.0);
        // The blade: white-hot at its point, dull red at the tang.
        let y = at.y + 0.96;
        let blade = |z: f32, half: f32| {
            [vec3(at.x - 0.03 - half, y, at.z + z), vec3(at.x - 0.03 + half, y, at.z + z)]
        };
        let stops = [
            (-0.62, 0.0, HOT),
            (-0.5, 0.032, HOT),
            (-0.1, 0.034, EMBER),
            (0.22, 0.03, DULL),
            (0.4, 0.012, Color::new(0.3, 0.1, 0.08, 1.0)),
        ];
        for pair in stops.windows(2) {
            let ((z0, h0, c0), (z1, h1, c1)) = (pair[0], pair[1]);
            let (p, q) = (blade(z0, h0), blade(z1, h1));
            let i = [
                glow.push(p[0], Vec2::ZERO, Vec3::Y, c0),
                glow.push(q[0], Vec2::ZERO, Vec3::Y, c1),
                glow.push(q[1], Vec2::ZERO, Vec3::Y, c1),
                glow.push(p[1], Vec2::ZERO, Vec3::Y, c0),
            ];
            glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        halos.push((vec3(at.x, y + 0.03, at.z - 0.3), 0.22, Color::new(1.0, 0.6, 0.2, 0.5)));
        // The hammer, lying across the face.
        let head = at + vec3(0.06, 0.99, 0.22);
        steel.cuboid(head, vec3(0.16, 0.07, 0.07), 0.5, tone(STEEL, 0.6), 1.0);
        let dir = Quat::from_rotation_y(0.5) * Vec3::Z;
        tube(&mut wood, head - dir * 0.04, head + dir * 0.36 - Vec3::Y * 0.02, 0.016, 6, WOOD);
    }

    // The quenching trough, and the rack of tongs and hammers over it.
    {
        let at = vec3(HX - 0.75, 0.0, -2.25);
        for (dx, dz, sx, sz) in [
            (0.0f32, 0.56f32, 0.56f32, 0.08f32),
            (0.0, -0.56, 0.56, 0.08),
            (0.24, 0.0, 0.08, 1.04),
            (-0.24, 0.0, 0.08, 1.04),
        ] {
            stone.cuboid(at + vec3(dx, 0.28, dz), vec3(sx, 0.56, sz), 0.0, KERB, 0.5);
        }
        let water = [
            at + vec3(-0.2, 0.46, 0.52),
            at + vec3(0.2, 0.46, 0.52),
            at + vec3(0.2, 0.46, -0.52),
            at + vec3(-0.2, 0.46, -0.52),
        ];
        face(&mut steel, water, Vec3::Y, Color::new(0.1, 0.14, 0.18, 1.0));
        // A blade cooling in it.
        sword(&mut steel, &mut iron, at + vec3(0.02, 0.36, 0.2), Vec3::Z, 0.85);
        let w = &ws[3];
        let along = at.z + HZ;
        wall_box(&mut iron, w, along, 1.75, 0.42, vec3(1.3, 0.035, 0.035), IRON);
        for s in [-1.0f32, 1.0] {
            wall_box(&mut iron, w, along + s * 0.62, 1.75, 0.2, vec3(0.035, 0.035, 0.44), IRON);
        }
        if medium {
            for k in 0..5 {
                let top = w.start
                    + w.along * (along - 0.5 + k as f32 * 0.25)
                    + w.inward * 0.44
                    + Vec3::Y * 1.73;
                if k % 2 == 0 {
                    // Tongs: two bars crossing at a rivet.
                    for s in [-1.0f32, 1.0] {
                        tube(
                            &mut iron,
                            top + w.along * s * 0.03,
                            top - Vec3::Y * 0.5 - w.along * s * 0.025,
                            0.009,
                            5,
                            IRON,
                        );
                        tube(
                            &mut iron,
                            top - Vec3::Y * 0.5 - w.along * s * 0.025,
                            top - Vec3::Y * 0.7 + w.along * s * 0.03,
                            0.009,
                            5,
                            IRON,
                        );
                    }
                } else {
                    tube(&mut wood, top, top - Vec3::Y * 0.55, 0.014, 6, WOOD);
                    iron.cuboid(
                        top - Vec3::Y * 0.6,
                        w.along.abs() * 0.16 + vec3(0.06, 0.07, 0.06),
                        0.0,
                        IRON_DARK,
                        1.0,
                    );
                }
            }
        }
    }

    // --- The back wall: the armourer's racks -------------------------------------
    {
        let w = &ws[0];
        let mid = HX + 3.45;
        for y in [0.42f32, 1.12] {
            wall_box(&mut wood, w, mid, y, 0.5, vec3(1.9, 0.07, 0.1), WOOD);
        }
        for s in [-1.0f32, 1.0] {
            wall_box(&mut wood, w, mid + s * 0.9, 0.62, 0.5, vec3(0.09, 1.24, 0.12), WOOD_DARK);
            wall_box(&mut wood, w, mid + s * 0.9, 0.42, 0.3, vec3(0.07, 0.07, 0.4), WOOD_DARK);
        }
        let blades = if medium { 7 } else { 4 };
        for k in 0..blades {
            let along = mid - 0.72 + k as f32 * 1.44 / (blades - 1) as f32;
            let at = w.start + w.along * along + w.inward * 0.58 + Vec3::Y * 0.2;
            sword(&mut steel, &mut iron, at, Vec3::X, 1.0 + 0.12 * hash(k, 0, 591));
        }
        // Shields on the rock above: one finished, one still bare iron.
        if medium {
            let looks = [
                (mid - 0.45, 2.2, 0.37, rgb(120, 30, 24)),
                (mid + 0.42, 2.3, 0.4, tone(STEEL, 0.45)),
            ];
            for (along, y, r, color) in looks {
                let lift = bulge(0, along, y) + 0.1;
                let c = w.start + w.along * along + Vec3::Y * y + w.inward * lift;
                shield(&mut wood, &mut iron, c, w.inward, r, color);
            }
        }
    }

    // --- The front wall: the crucible, the bench, the grindstone -----------------
    {
        // The crane: a post by the wall, a jib, a chain, the crucible
        // pouring into a mould on a block of stone.
        let post = vec3(pour.x, 0.0, HZ - 0.3);
        wood.cuboid(post + Vec3::Y * 1.45, vec3(0.16, 2.9, 0.16), 0.0, WOOD_DARK, 1.0);
        wood.cuboid(post + vec3(0.0, 2.6, -0.4), vec3(0.13, 0.13, 0.9), 0.0, WOOD, 1.0);
        tube(&mut wood, post + Vec3::Y * 1.8, post + vec3(0.0, 2.55, -0.6), 0.04, 6, WOOD_DARK);
        for y in [0.5f32, 2.0] {
            iron.cuboid(post + Vec3::Y * y, vec3(0.18, 0.05, 0.18), 0.0, IRON, 1.0);
        }
        let hang = post + vec3(0.0, 2.53, -0.7);
        let low = chain(&mut iron, hang, 0.75, detailed);
        // The bail and the pot.
        let pot = low - Vec3::Y * 0.5;
        for s in [-1.0f32, 1.0] {
            tube(&mut iron, low, pot + vec3(s * 0.21, 0.26, 0.0), 0.012, 5, IRON);
        }
        iron.lathe(
            pot,
            &[
                (0.0, 0.0),
                (0.0, 0.13),
                (0.06, 0.19),
                (0.26, 0.22),
                (0.3, 0.24),
                (0.31, 0.2),
                (0.27, 0.18),
            ],
            segs,
            tone(IRON, 1.3),
        );
        let mut melt = MeshBuilder::default();
        melt.disc(pot + Vec3::Y * 0.275, 0.185, segs, HOT);
        // The stream from its lip down into the mould.
        let lip = pot + vec3(0.0, 0.29, -0.2);
        let fall = [
            lip,
            lip + vec3(0.0, -0.05, -0.1),
            lip + vec3(0.0, -0.3, -0.19),
            lip + vec3(0.0, -0.78, -0.22),
        ];
        for pair in fall.windows(2) {
            cone(&mut melt, pair[0], pair[1], 0.02, 0.016, 6, HOT);
        }
        add_glow(kit, melt, None);
        halos.push((pot + Vec3::Y * 0.3, 0.4, Color::new(1.0, 0.62, 0.2, 0.5)));
        let block = vec3(pour.x, 0.0, lip.z - 0.22);
        stone.cuboid(block + Vec3::Y * 0.25, vec3(1.1, 0.5, 0.6), 0.0, KERB, 0.5);
        iron.cuboid(block + Vec3::Y * 0.53, vec3(0.9, 0.06, 0.42), 0.0, IRON, 1.0);
        for k in 0..4 {
            // Four bars in the mould: the one being poured is brightest.
            let x = block.x - 0.33 + k as f32 * 0.22;
            let c = [DULL, EMBER, HOT, DULL][k];
            glow.cuboid(vec3(x, 0.555, block.z), vec3(0.14, 0.02, 0.32), 0.0, c, 1.0);
        }
        if medium {
            // Bars already cast, stacked beside the block.
            for k in 0..5 {
                let (row, col) = (k / 3, k % 3);
                let p = vec3(
                    block.x - 0.85 - col as f32 * 0.17 - row as f32 * 0.085,
                    0.04 + row as f32 * 0.08,
                    block.z,
                );
                iron.cuboid(p, vec3(0.14, 0.075, 0.36), 0.0, tone(STEEL, 0.5), 1.0);
            }
        }

        // The bench: heavy timber, a vice, tools, a helm half made.
        let w = &ws[1];
        let along = HX - 1.75;
        wall_box(&mut wood, w, along, 0.86, 0.55, vec3(1.9, 0.09, 0.75), WOOD);
        for s in [-1.0f32, 1.0] {
            for out in [0.25f32, 0.85] {
                wall_box(
                    &mut wood,
                    w,
                    along + s * 0.82,
                    0.41,
                    out,
                    vec3(0.11, 0.82, 0.11),
                    WOOD_DARK,
                );
            }
        }
        wall_box(&mut wood, w, along, 0.25, 0.55, vec3(1.7, 0.05, 0.6), WOOD_DARK);
        let on = |da: f32, out: f32, y: f32| {
            w.start + w.along * (along + da) + w.inward * out + Vec3::Y * (0.905 + y)
        };
        iron.cuboid(on(-0.7, 0.82, 0.08), vec3(0.16, 0.16, 0.12), 0.0, IRON, 1.0);
        iron.cuboid(on(-0.7, 0.93, 0.1), vec3(0.16, 0.12, 0.04), 0.0, tone(IRON, 1.3), 1.0);
        tube(&mut iron, on(-0.7, 0.96, 0.08), on(-0.7, 1.08, 0.08), 0.012, 5, STEEL);
        if medium {
            ball(&mut steel, on(0.1, 0.5, 0.11), vec3(0.12, 0.13, 0.14), 12, tone(STEEL, 0.5));
            steel.cuboid(on(0.1, 0.62, 0.06), vec3(0.03, 0.14, 0.02), 0.0, tone(STEEL, 0.7), 1.0);
            steel.cuboid(on(0.55, 0.45, 0.03), vec3(0.16, 0.06, 0.06), 0.3, tone(STEEL, 0.6), 1.0);
            tube(&mut wood, on(0.55, 0.45, 0.03), on(0.75, 0.75, 0.02), 0.015, 6, WOOD);
            // A shield waiting for its boss, leaning on the bench's leg.
            let lean = w.start + w.along * (along + 1.2) + w.inward * 0.32 + Vec3::Y * 0.4;
            shield(&mut wood, &mut iron, lean, w.inward, 0.4, rgb(96, 70, 40));
        }

        // The grindstone in its frame, a crank at its side.
        let at = vec3(-2.3, 0.0, HZ - 0.8);
        cone(
            &mut stone,
            at + vec3(-0.06, 0.62, 0.0),
            at + vec3(0.06, 0.62, 0.0),
            0.34,
            0.34,
            segs + 4,
            tone(KERB, 1.1),
        );
        tube(&mut iron, at + vec3(-0.22, 0.62, 0.0), at + vec3(0.3, 0.62, 0.0), 0.018, 6, IRON);
        tube(&mut iron, at + vec3(0.3, 0.62, 0.0), at + vec3(0.3, 0.46, 0.06), 0.014, 5, IRON);
        tube(&mut wood, at + vec3(0.28, 0.46, 0.06), at + vec3(0.42, 0.46, 0.06), 0.02, 6, WOOD);
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                tube(
                    &mut wood,
                    at + vec3(sx * 0.18, 0.0, sz * 0.36),
                    at + vec3(sx * 0.18, 0.64, sz * 0.05),
                    0.035,
                    6,
                    WOOD_DARK,
                );
            }
            wood.cuboid(at + vec3(sx * 0.18, 0.64, 0.0), vec3(0.07, 0.07, 0.3), 0.0, WOOD, 1.0);
        }
    }

    // A heap of coal, a shovel and two barrels in the corner by the hearth.
    {
        let at = vec3(HX - 1.0, 0.0, HZ - 1.15);
        ball(&mut iron, at, vec3(0.6, 0.32, 0.5), segs, IRON_DARK);
        if medium {
            for k in 0..10 {
                let a = k as f32 * 2.4;
                let r = 0.15 + 0.38 * hash(k, 0, 601);
                let p = at + vec3(a.cos() * r, 0.3 - r * 0.42, a.sin() * r * 0.8);
                iron.cuboid(
                    p,
                    Vec3::splat(0.09 + 0.05 * hash(k, 1, 601)),
                    a,
                    tone(IRON_DARK, 0.9 + 0.6 * hash(k, 2, 601)),
                    1.0,
                );
            }
            tube(
                &mut wood,
                at + vec3(-0.5, 0.12, -0.35),
                at + vec3(-0.95, 1.1, -0.1),
                0.018,
                6,
                WOOD,
            );
            iron.cuboid(
                at + vec3(-0.47, 0.08, -0.37),
                vec3(0.2, 0.02, 0.26),
                0.4,
                tone(IRON, 1.2),
                1.0,
            );
        }
        for (dx, dz) in [(-0.95f32, 0.62f32), (-1.42, 0.4)] {
            let b = at + vec3(dx, 0.0, dz);
            wood.lathe(
                b,
                &[
                    (0.0, 0.0),
                    (0.0, 0.24),
                    (0.2, 0.29),
                    (0.45, 0.31),
                    (0.7, 0.29),
                    (0.9, 0.24),
                    (0.9, 0.0),
                ],
                segs,
                WOOD,
            );
            for y in [0.12f32, 0.45, 0.78] {
                let r = 0.3 - (y - 0.45).abs() * 0.12;
                cone(
                    &mut iron,
                    b + Vec3::Y * (y - 0.02),
                    b + Vec3::Y * (y + 0.02),
                    r,
                    r,
                    segs,
                    IRON,
                );
            }
        }
    }

    // The fire baskets: an iron arm from the rock, a cage of coals, flames.
    for (k, &(wi, along)) in cressets.iter().enumerate() {
        let w = &ws[wi];
        let at = w.start + w.along * along + w.inward * 0.55 + Vec3::Y * 1.85;
        tube(&mut iron, at - w.inward * 0.5 - Vec3::Y * 0.25, at - Vec3::Y * 0.02, 0.016, 5, IRON);
        tube(&mut iron, at - w.inward * 0.5 + Vec3::Y * 0.02, at - Vec3::Y * 0.02, 0.012, 5, IRON);
        iron.lathe(at - Vec3::Y * 0.04, &[(0.0, 0.0), (0.0, 0.09), (0.02, 0.1)], 8, IRON);
        let bars = if medium { 8 } else { 5 };
        for j in 0..bars {
            let a = j as f32 / bars as f32 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            tube(&mut iron, at + d * 0.095, at + d * 0.15 + Vec3::Y * 0.2, 0.008, 4, IRON);
        }
        for y in [0.1f32, 0.2] {
            let r = 0.095 + y * 0.275;
            for j in 0..8 {
                let p = |j: i32| {
                    let a = j as f32 / 8.0 * TAU;
                    at + vec3(a.cos() * r, y, a.sin() * r)
                };
                tube(&mut iron, p(j), p(j + 1), 0.008, 4, IRON);
            }
        }
        ball(&mut glow, at + Vec3::Y * 0.1, vec3(0.1, 0.08, 0.1), 8, EMBER);
        flames(&mut glow, at + Vec3::Y * 0.14, w.along, 0.2, 0.34, 20 + k as i32);
        halos.push((at + Vec3::Y * 0.28, 0.45, Color::new(1.0, 0.56, 0.2, 0.45)));
    }

    // Heavy chains with hooks hang from the roof round the room.
    for (k, (x, z, len)) in [
        (-3.3f32, -2.7f32, 1.0f32),
        (-3.6, 2.6, 0.8),
        (3.3, -1.7, 0.75),
        (2.2, 3.2, 0.7),
        (4.3, 1.2, 0.6),
        (-1.2, -3.3, 0.6),
    ]
    .into_iter()
    .enumerate()
    {
        if k > 3 && !medium {
            continue;
        }
        let top = vec3(x, HEIGHT - bulge(5, x, z) * 0.8, z);
        let end = chain(&mut iron, top, len, detailed);
        hook(&mut iron, end);
    }

    lit.add(kit, rock, rock_tex);
    lit.add(kit, stone, rock_tex);
    lit.shiny(kit, iron, None, (0.5, 30.0, 0.12));
    lit.shiny(kit, steel, None, (1.4, 80.0, 0.5));
    lit.shiny(kit, wood, None, SATIN);
    let run = living::lava(0.02, vec2(0.7, 0.7), 1.0, 1.0, 0.45);
    kit.live(Kind::Lava, lava, lava_tex, run, Surface::UNLIT);
    add_glow(kit, glow, None);
    kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// Adds the two triangles of the quad of four vertices already in `mb`.
fn mb_quad(mb: &mut MeshBuilder, i: [u16; 4]) {
    mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
}

/// The lamp over the table: a beam of black iron on chains, three iron
/// bells with white-hot glass under them and a basket of coals on each.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let fine = quality >= Quality::High;
    let segs = if quality != Quality::Low { 24 } else { 14 };
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut bells = MeshBuilder::default();
    let beam_y = LAMP_Y + 0.5;
    let half = reach + 0.34;
    // The beam, with a strap and a ring where each chain takes it.
    iron.cuboid(vec3(0.0, beam_y, 0.0), vec3(2.0 * half, 0.07, 0.09), 0.0, IRON, 1.0);
    for x in [-half + 0.12, half - 0.12] {
        iron.cuboid(vec3(x, beam_y, 0.0), vec3(0.06, 0.09, 0.11), 0.0, IRON_DARK, 1.0);
        // Up to a bar across the crater's opening.
        chain(&mut iron, vec3(x, HEIGHT + 0.5, 0.0), HEIGHT + 0.5 - beam_y - 0.04, fine);
    }
    iron.cuboid(
        vec3(0.0, HEIGHT + 0.52, 0.0),
        vec3(0.1, 0.1, 2.0 * CRATER.y + 0.5),
        0.0,
        IRON_DARK,
        1.0,
    );
    for x in [-half + 0.12, half - 0.12] {
        iron.cuboid(
            vec3(x, HEIGHT + 0.52, 0.0),
            vec3(0.1, 0.1, 2.0 * CRATER.y + 0.5),
            0.0,
            IRON_DARK,
            1.0,
        );
    }
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // The bell: hammered iron, a band round its rim. Its own shading
        // (the glow of the table on its rim, the dark of its crown), so
        // the three lamps beside it do not cut it into lit and unlit.
        let first = bells.len();
        bells.lathe(
            at,
            &[
                (0.0, 0.185),
                (0.012, 0.19),
                (0.03, 0.185),
                (0.09, 0.152),
                (0.16, 0.094),
                (0.2, 0.06),
                (0.22, 0.06),
            ],
            segs,
            WHITE,
        );
        for v in &mut bells.vertices[first..] {
            let t = ((v.position.y - LAMP_Y) / 0.22).clamp(0.0, 1.0);
            let k = 1.0 - smooth(0.0, 0.5, t);
            let facet =
                0.9 + 0.2 * hash((v.position.x * 90.0) as i32, (v.position.z * 90.0) as i32, 661);
            let c = [0.085 + 0.16 * k, 0.085 + 0.12 * k, 0.095 + 0.08 * k]
                .map(|c| (c * facet * 255.0) as u8);
            v.color = [c[0], c[1], c[2], 255];
        }
        glow.frustum_at(at, 0.003, 0.176, 0.09, 0.13, segs, Color::new(1.0, 0.9, 0.7, 1.0));
        glow.disc(at + Vec3::Y * 0.09, 0.13, segs, Color::new(1.0, 0.86, 0.62, 1.0));
        ball(&mut glow, at + Vec3::Y * 0.05, Vec3::splat(0.04), 10, rgb(255, 250, 236));
        // The basket of coals on the bell's crown, between four straps
        // that hold the bell to the beam.
        let top = at + Vec3::Y * 0.22;
        ball(&mut glow, top + Vec3::Y * 0.03, vec3(0.05, 0.04, 0.05), 8, EMBER);
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.785;
            let d = vec3(a.cos(), 0.0, a.sin());
            tube(&mut iron, top + d * 0.058, top + d * 0.075 + Vec3::Y * 0.12, 0.007, 4, IRON);
            tube(
                &mut iron,
                top + d * 0.075 + Vec3::Y * 0.12,
                vec3(x, beam_y - 0.03, 0.0),
                0.007,
                4,
                IRON,
            );
        }
        if quality != Quality::Low {
            flames(&mut glow, top + Vec3::Y * 0.04, Vec3::X, 0.09, 0.12, x as i32 + 7);
        }
    }
    kit.add(iron, None, Surface::lit(0.45, 28.0, 0.12, 0.15), Layer::Lamp);
    kit.add(bells, None, Surface::baked(0.5, 30.0, 0.12), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Black basalt in columns, as it cools: upright prisms of every width,
/// each with a lit and a shaded face, broken across here and there, with
/// rust and ash in the joints. Tileable.
fn basalt() -> Pixels {
    const COLUMNS: usize = 11;
    let mut bounds = vec![0.0f32];
    for k in 0..COLUMNS {
        bounds.push(bounds[k] + 0.6 + 0.9 * hash(k as i32, 0, 611));
    }
    let total = bounds[COLUMNS];
    for b in &mut bounds {
        *b /= total;
    }
    image(512, move |u, v| {
        // The joints wander a little on their way up.
        let x = (u + 0.008 * (noise(v * 6.0, u * 3.0, 6, 612) - 0.5)).rem_euclid(1.0);
        let k = (0..COLUMNS).find(|&k| x < bounds[k + 1]).unwrap_or(COLUMNS - 1);
        let (b0, b1) = (bounds[k], bounds[k + 1]);
        let fx = (x - b0) / (b1 - b0);
        let id = hash(k as i32, 1, 613);
        // Each column is broken into a few lengths, each of its own tone.
        let count = 2 + (id * 3.0) as i32;
        let piece = v * count as f32 + id;
        let tone = hash(k as i32, (piece.floor() as i32).rem_euclid(count), 614);
        let facet = if fx < 0.32 {
            1.22
        } else if fx > 0.7 {
            0.66
        } else {
            0.95
        };
        let grain = fbm(u * 32.0, v * 32.0, 32, 615, 3);
        let mut t = (0.3 + 0.22 * (id - 0.5) + 0.2 * (tone - 0.5) + 0.34 * (grain - 0.5)) * facet;
        let joint = fx.min(1.0 - fx) * (b1 - b0);
        let split = piece.fract().min(1.0 - piece.fract()) / count as f32;
        t *= 0.25 + 0.75 * smooth(0.0, 0.007, joint) * (0.4 + 0.6 * smooth(0.0, 0.005, split));
        let c = mix([0.05, 0.05, 0.062], [0.62, 0.6, 0.65], t);
        let stain = smooth(0.58, 0.82, fbm(u * 6.0 + 5.0, v * 6.0, 6, 616, 3)) * 0.22;
        to8(mix(c, [0.3, 0.16, 0.1], stain))
    })
}

/// The six-sided cell of the paving a point is in: the number of the cell
/// and how near the point is to its edge (0 at the edge, 1 in the middle).
fn hex(x: f32, y: f32) -> ((i32, i32), f32) {
    let mut best = ((0, 0), f32::MAX);
    let mut second = f32::MAX;
    let (ci, cj) = ((x / 1.5).round() as i32, (y / 1.732).round() as i32);
    for i in ci - 1..=ci + 1 {
        for j in cj - 1..=cj + 1 {
            let c = vec2(i as f32 * 1.5, (j as f32 + (i & 1) as f32 * 0.5) * 1.732);
            let d = (vec2(x, y) - c).length();
            if d < best.1 {
                second = best.1;
                best = ((i, j), d);
            } else if d < second {
                second = d;
            }
        }
    }
    (best.0, ((second - best.1) / 0.9).min(1.0))
}

/// The floor: the tops of basalt columns worn flat, each a little
/// different, the joints between them dark, a few still glowing. Tileable
/// (four cells by three).
fn paving() -> Pixels {
    image(512, |u, v| {
        let (x, y) = (u * 6.0, v * 1.732 * 3.0);
        let ((i, j), edge) = hex(x, y);
        let id = |s: u32| hash(i.rem_euclid(4), j.rem_euclid(3), s);
        let grain = fbm(u * 20.0, v * 20.0, 20, 621, 4);
        let pit = smooth(0.62, 0.8, fbm(u * 40.0, v * 40.0, 40, 622, 2));
        let t = 0.3 + 0.38 * id(623) + 0.34 * (grain - 0.5) - 0.22 * pit;
        // Every top is a little dished: lighter towards one side.
        let tilt =
            0.06 * ((u * 6.0 * 2.1 + id(624) * 6.0).sin() + (v * 5.2 * 2.1 + id(625) * 6.0).cos());
        let mut c = mix([0.16, 0.16, 0.18], [0.44, 0.42, 0.44], t + tilt);
        let seam = smooth(0.0, 0.07, edge);
        c = mix([0.045, 0.04, 0.045], c, seam);
        if id(626) > 0.8 {
            // Fire still shows in the joints round this column.
            c = mix([1.0, 0.45, 0.1], c, smooth(0.0, 0.06, edge).max(0.12));
        }
        to8(c)
    })
}

/// Lava: a dark crust broken into plates, bright in the cracks between
/// them. Tileable.
fn molten() -> Pixels {
    image(256, |u, v| {
        let warp = fbm(u * 3.0, v * 3.0, 3, 631, 3);
        let f = fbm(u * 5.0 + warp * 1.2, v * 5.0 + warp * 0.8, 5, 632, 4);
        // Bright where the noise crosses its middle: a net of cracks.
        let heat = (1.0 - (f - 0.5).abs() * 5.5).clamp(0.0, 1.0);
        let heat = (heat * heat + 0.3 * fbm(u * 2.0, v * 2.0, 2, 633, 2)).min(1.0);
        let c = if heat > 0.75 {
            mix([1.0, 0.62, 0.12], [1.0, 0.95, 0.6], (heat - 0.75) / 0.25)
        } else if heat > 0.45 {
            mix([0.86, 0.2, 0.03], [1.0, 0.62, 0.12], (heat - 0.45) / 0.3)
        } else {
            mix([0.2, 0.035, 0.02], [0.86, 0.2, 0.03], heat / 0.45)
        };
        to8(c)
    })
}

/// Falling lava: threads of fire of every heat running down, white where
/// they are hottest, with flecks of crust carried along. Tileable upwards.
fn cascade() -> Pixels {
    // The heat of one thread, at a height.
    let thread = |i: i32, v: f32, n: f32, seed: u32| {
        noise(hash(i, 0, seed) * 40.0, v * n + hash(i, 1, seed) * n, n as i32, seed + 2)
    };
    // Threads side by side, blended into each other.
    let layer = move |u: f32, v: f32, columns: f32, n: f32, seed: u32| {
        let x = u * columns;
        let (i, f) = (x.floor() as i32, x.fract());
        let f = f * f * (3.0 - 2.0 * f);
        thread(i, v, n, seed) * (1.0 - f) + thread(i + 1, v, n, seed) * f
    };
    image_wh(128, 256, move |u, v| {
        let heat = 0.55 * layer(u, v, 18.0, 3.0, 671) + 0.45 * layer(u, v, 44.0, 6.0, 681);
        let heat = smooth(0.25, 0.78, heat);
        let c = if heat > 0.72 {
            mix([1.0, 0.72, 0.2], [1.0, 0.97, 0.72], (heat - 0.72) / 0.28)
        } else if heat > 0.35 {
            mix([1.0, 0.36, 0.05], [1.0, 0.72, 0.2], (heat - 0.35) / 0.37)
        } else {
            mix([0.42, 0.07, 0.03], [1.0, 0.36, 0.05], heat / 0.35)
        };
        to8(c)
    })
}

/// The view from the cave's mouth: the crater's lake of lava under a sky
/// of red smoke, its far wall with lava running down it.
fn lake() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let horizon = 0.56;
        // The far wall of the crater: a jagged rim, higher at the sides.
        let rim = 0.3 + 0.12 * (u - 0.5).abs() - 0.11 * fbm(u * 7.0, 0.3, 64, 641, 4)
            + 0.03 * noise(u * 40.0, 0.0, 64, 642);
        let smoke = fbm(u * 4.0, v * 7.0, 64, 643, 4);
        let mut c = if v < rim {
            // The sky: black smoke lit red from below.
            let glow = smooth(0.0, rim, v);
            let base = mix([0.1, 0.02, 0.03], [0.8, 0.22, 0.06], glow.powf(1.6));
            mix(base, [0.06, 0.03, 0.04], smooth(0.45, 0.75, smoke) * 0.8)
        } else if v < horizon {
            // The wall, with falls of lava down its gullies.
            let t = (v - rim) / (horizon - rim);
            let rock = fbm(u * 30.0, v * 30.0, 64, 644, 3);
            let mut c = mix([0.05, 0.03, 0.035], [0.26, 0.1, 0.06], rock * (0.4 + 0.8 * t));
            for k in 0..5 {
                let x = 0.1 + 0.2 * k as f32 + 0.06 * hash(k, 0, 645);
                let bend = 0.012 * (v * 40.0 + k as f32).sin();
                let top = rim + 0.03 + 0.08 * hash(k, 1, 645);
                let d = (u - x - bend).abs();
                if v > top {
                    let w = 0.004 + 0.006 * t;
                    c = mix(c, [1.0, 0.75, 0.25], (1.0 - d / w).max(0.0));
                    c = mix(c, [0.9, 0.25, 0.05], (1.0 - d / (w * 5.0)).max(0.0) * 0.5);
                }
            }
            c
        } else {
            // The lake: plates of crust drifting on the fire, seen flat.
            let t = (v - horizon) / (1.0 - horizon);
            let depth = 1.0 / (t + 0.06);
            let (lx, ly) = ((u - 0.5) * depth * 3.0, depth * 2.2);
            let f = fbm(lx + 20.0, ly, 64, 646, 4);
            let heat = (1.0 - (f - 0.5).abs() * (3.0 + 4.0 * t)).clamp(0.0, 1.0);
            let c = mix([0.25, 0.05, 0.03], [1.0, 0.5, 0.1], heat);
            mix(c, [1.0, 0.9, 0.5], smooth(0.8, 1.0, heat))
        };
        // Spires of rock standing in the lake, black against the fire.
        for k in 0..5 {
            let x = 0.08 + 0.21 * k as f32 + 0.08 * hash(k, 2, 645);
            let base = horizon + 0.02 + 0.07 * hash(k, 3, 645);
            let (h, w) = (0.1 + 0.16 * hash(k, 4, 645), 0.012 + 0.02 * hash(k, 5, 645));
            let up = (base - v) / h;
            let rough = 0.006 * (noise(v * 60.0, k as f32, 64, 648) - 0.5);
            if (0.0..1.0).contains(&up) && (u - x + rough).abs() < w * (1.0 - up).powf(0.7) {
                c = mix(
                    [0.05, 0.03, 0.035],
                    [0.3, 0.1, 0.05],
                    (1.0 - up) * 0.5 * ((u - x) / w + 0.5),
                );
            }
        }
        // The glare over the lake, and embers in the air.
        let haze = (1.0 - (v - horizon).abs() / 0.18).max(0.0);
        c = mix(c, [1.0, 0.45, 0.12], haze * 0.45);
        let (gx, gy) = ((u * 90.0).floor() as i32, (v * 45.0).floor() as i32);
        if hash(gx, gy, 647) > 0.985 && v < 0.75 {
            let d = (vec2((u * 90.0).fract(), (v * 45.0).fract()) - Vec2::splat(0.5)).length();
            c = mix(c, [1.0, 0.8, 0.35], (1.0 - d / 0.35).max(0.0));
        }
        to8(c)
    })
}

/// The sky over the crater: smoke lit from below, red, with sparks.
fn red_sky() -> Pixels {
    image(256, |u, v| {
        let d = (vec2(u, v) - Vec2::splat(0.5)).length() * 2.0;
        let smoke = fbm(u * 4.0, v * 4.0, 64, 651, 4);
        let swirl = fbm(u * 9.0 + smoke * 2.0, v * 9.0, 64, 652, 3);
        let mut c = mix([0.95, 0.36, 0.1], [0.3, 0.05, 0.05], smooth(0.35, 0.7, smoke));
        c = mix(c, [0.08, 0.03, 0.04], smooth(0.5, 0.8, swirl) * 0.7);
        c = mix(c, [1.0, 0.6, 0.2], (1.0 - d).max(0.0).powi(2) * 0.4);
        let (gx, gy) = ((u * 40.0).floor() as i32, (v * 40.0).floor() as i32);
        if hash(gx, gy, 653) > 0.97 {
            let s = (vec2((u * 40.0).fract(), (v * 40.0).fract()) - Vec2::splat(0.5)).length();
            c = mix(c, [1.0, 0.85, 0.4], (1.0 - s / 0.3).max(0.0));
        }
        to8(c)
    })
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    gradient(wall, rgb(26, 20, 22), rgb(44, 26, 24), 6);
    // The cave's mouth on the lake of lava.
    let (mx, mw) = (wall.x + wall.w * 0.67, wall.w * 0.27);
    let (top, bottom) = (wall.y + wall.h * 0.4, wall.y + wall.h);
    draw_circle(mx, top + mw * 0.3, mw / 2.0, rgb(96, 24, 16));
    let sky = Rect::new(mx - mw / 2.0, top + mw * 0.3, mw, wall.h * 0.22);
    gradient(sky, rgb(96, 24, 16), rgb(214, 84, 24), 4);
    // The far wall of the crater, a fall of lava down it, and the lake.
    let far = sky.y + sky.h;
    draw_rectangle(sky.x, far - wall.h * 0.07, mw, wall.h * 0.07, rgb(34, 16, 16));
    draw_triangle(
        vec2(sky.x, far),
        vec2(sky.x, far - wall.h * 0.2),
        vec2(sky.x + mw * 0.4, far),
        rgb(34, 16, 16),
    );
    draw_line(mx + mw * 0.2, far - wall.h * 0.07, mx + mw * 0.22, far, 1.2, rgb(255, 170, 60));
    gradient(Rect::new(sky.x, far, mw, bottom - far), rgb(255, 176, 60), rgb(226, 92, 22), 4);
    for k in 0..4 {
        let y = far + (bottom - far) * (k as f32 + 0.5) / 4.0;
        let x = sky.x + mw * (0.1 + ((k * 37) % 50) as f32 / 100.0);
        draw_line(x, y, x + mw * 0.3, y, 1.0, rgba(120, 30, 14, 0.7));
    }
    // Basalt columns in steps at both ends of the wall (fewer by the mouth).
    for k in 0..7 {
        let h = wall.h * (0.95 - k as f32 * 0.11);
        let w = wall.w * 0.05;
        for s in [-1.0f32, 1.0] {
            if s > 0.0 && k > 2 {
                continue;
            }
            let x =
                if s < 0.0 { wall.x + k as f32 * w } else { wall.x + wall.w - (k + 1) as f32 * w };
            let shade = 34 + ((k * 3) % 4) as u8 * 6;
            draw_rectangle(x, wall.y + wall.h - h, w - 0.8, h, rgb(shade, shade, shade + 4));
            draw_rectangle(
                x,
                wall.y + wall.h - h,
                w - 0.8,
                1.2,
                rgb(shade + 30, shade + 28, shade + 30),
            );
        }
    }
    // The lava fall and the glowing cracks in the rock.
    let fx = wall.x + wall.w * 0.19;
    draw_rectangle(fx - 6.0, wall.y, 12.0, wall.h, rgba(255, 90, 20, 0.25));
    quad(
        vec2(fx - 2.0, wall.y),
        vec2(fx + 2.0, wall.y),
        vec2(fx + 3.5, wall.y + wall.h),
        vec2(fx - 3.5, wall.y + wall.h),
        rgb(255, 130, 30),
    );
    draw_line(fx, wall.y, fx, wall.y + wall.h, 1.4, rgb(255, 226, 130));
    for (x, y, dx, dy) in
        [(0.28f32, 0.2f32, 0.05f32, 0.2f32), (0.72, 0.1, -0.04, 0.2), (0.5, 0.12, 0.04, 0.22)]
    {
        let (a, b) = (
            vec2(wall.x + wall.w * x, wall.y + wall.h * y),
            vec2(wall.x + wall.w * (x + dx), wall.y + wall.h * (y + dy)),
        );
        let m = (a + b) / 2.0 + vec2(3.0, 0.0);
        draw_line(a.x, a.y, m.x, m.y, 1.2, rgb(255, 120, 30));
        draw_line(m.x, m.y, b.x, b.y, 1.0, rgb(230, 70, 20));
    }
    // The anvil before the fire.
    let (ax, ay) = (wall.x + wall.w * 0.4, wall.y + wall.h);
    draw_circle(ax, ay - wall.h * 0.2, wall.h * 0.24, rgba(255, 110, 30, 0.22));
    draw_rectangle(ax - 5.0, ay - 5.0, 10.0, 5.0, rgb(70, 44, 26));
    draw_rectangle(ax - 3.0, ay - 8.0, 6.0, 3.0, rgb(16, 16, 18));
    quad(
        vec2(ax - 11.0, ay - 11.5),
        vec2(ax + 7.0, ay - 11.5),
        vec2(ax + 6.0, ay - 8.0),
        vec2(ax - 5.0, ay - 8.0),
        rgb(22, 22, 26),
    );
    draw_line(ax - 6.0, ay - 12.2, ax + 5.0, ay - 12.2, 1.4, rgb(255, 190, 80));
    // The floor of basalt, a channel of lava along the wall.
    gradient(floor, rgb(50, 44, 46), rgb(24, 22, 24), 5);
    draw_rectangle(floor.x, floor.y + 1.0, floor.w, 3.0, rgb(255, 120, 30));
    draw_rectangle(floor.x, floor.y + 2.0, floor.w, 1.0, rgb(255, 220, 120));
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.8,
        floor.h * 0.3,
        rgba(255, 110, 40, 0.12),
    );
    // The lamp: three iron bells on a beam, on chains.
    let ly = wall.y + wall.h * 0.34;
    for s in [-1.0f32, 1.0] {
        draw_line(
            table_c.x + s * table_w * 0.3,
            wall.y,
            table_c.x + s * table_w * 0.3,
            ly - 5.0,
            1.2,
            rgb(12, 12, 14),
        );
    }
    draw_rectangle(table_c.x - table_w * 0.34, ly - 6.0, table_w * 0.68, 2.0, rgb(12, 12, 14));
    crate::theme_art::shades(vec2(table_c.x, ly + 2.0), table_w, rgb(18, 18, 20), ly - 5.0);
}
