//! Crystal mine: a chamber deep in the rock. Rough walls under a rough
//! vault held by heavy timber sets, a tunnel with rails and an ore cart
//! heaped with gold, a lift cage in its shaft beside a winch, a boarded
//! gallery where something glows, veins of gold in the rock, and great
//! crystals of violet, cyan and amber growing from the walls and round a
//! still pool: the warm light of miners' lanterns against their cold glow.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{mix, smooth, to8};
use crate::halls::{
    BRASS, Lighting, SATIN, Wall, add_glow, cell, lamp_xs, light, rgb, table_lights, walls,
};
use crate::living::{self, Kind, Motes, Water};
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.0;

/// The middle of the track, along the back wall.
const TRACK_Z: f32 = -2.93;
/// Where the track ends, at a buffer.
const TRACK_END: f32 = 3.3;
/// The tunnel of the track in the left wall: from, to (along the wall)
/// and its height.
const TUNNEL: (f32, f32, f32) = (HZ + 2.15, HZ + 3.7, 2.15);
/// The boarded gallery in the front wall.
const GALLERY: (f32, f32, f32) = (HX + 2.0, HX + 3.6, 2.1);
/// The lift's shaft in the right wall.
const SHAFT: (f32, f32, f32) = (HZ - 1.0, HZ + 0.8, 2.55);
/// Where the timber sets stand along the room, and how far from the
/// middle their posts are.
const SETS: [f32; 4] = [-4.1, -1.4, 1.4, 4.1];
const POST_Z: f32 = HZ - 0.5;
/// The underside of the caps of the sets.
const CAP: f32 = 2.84;

const VIOLET: Color = Color::new(0.66, 0.4, 1.0, 1.0);
const CYAN: Color = Color::new(0.3, 0.9, 1.0, 1.0);
const AMBER: Color = Color::new(1.0, 0.66, 0.2, 1.0);
const NUGGET: Color = Color::new(0.82, 0.6, 0.18, 1.0);
const IRON: Color = Color::new(0.16, 0.15, 0.15, 1.0);
const RUST: Color = Color::new(0.36, 0.2, 0.13, 1.0);
const TIMBER: Color = Color::new(0.86, 0.78, 0.7, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.08, 0.07, 0.09)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.165, Color::new(1.0, 0.8, 0.5, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// The rock: broken faces of grey-brown stone in beds that dip across it,
/// a few cracks, darker in the joints (tileable).
fn rock() -> Pixels {
    image(512, |u, v| {
        let wx = fbm(u * 4.0, v * 4.0, 4, 811, 3) - 0.5;
        let wy = fbm(u * 4.0 + 2.0, v * 4.0 + 2.0, 4, 812, 3) - 0.5;
        let (uu, vv) = (u + wx * 0.1, v + wy * 0.1);
        // Broken faces: the nearest of a scatter of points, each its tone.
        let n = 5.0;
        let (gx, gy) = ((uu * n).floor() as i32, (vv * n).floor() as i32);
        let (mut near, mut next, mut tone) = (9.0f32, 9.0f32, 0.0f32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (cx, cy) = ((gx + dx).rem_euclid(n as i32), (gy + dy).rem_euclid(n as i32));
                let at = vec2(
                    (gx + dx) as f32 + hash(cx, cy, 813),
                    (gy + dy) as f32 + hash(cx, cy, 814),
                );
                let dist = (vec2(uu * n, vv * n) - at).length();
                if dist < near {
                    next = near;
                    near = dist;
                    tone = hash(cx, cy, 815);
                } else if dist < next {
                    next = dist;
                }
            }
        }
        let joint = (1.0 - smooth(0.0, 0.07, next - near))
            * smooth(0.35, 0.6, fbm(u * 5.0, v * 5.0, 5, 820, 3));
        // Beds: bands that dip one way.
        let bed = (vv * 5.0 + uu * 1.0).fract();
        let seam = 1.0 - smooth(0.0, 0.05, bed.min(1.0 - bed));
        let mottle = fbm(u * 6.0, v * 6.0, 6, 816, 5);
        let grain = fbm(u * 48.0, v * 48.0, 48, 817, 3);
        let crack = (fbm(uu * 3.0, vv * 3.0, 3, 818, 4) - 0.5).abs();
        let crack = (1.0 - smooth(0.0, 0.01, crack)) * smooth(0.4, 0.6, mottle);
        let mut c = mix([0.31, 0.28, 0.27], [0.47, 0.42, 0.37], tone * 0.3 + mottle * 0.7);
        c = mix(c, [0.4, 0.31, 0.25], smooth(0.5, 0.8, fbm(u * 3.0, v * 3.0, 3, 819, 3)) * 0.45);
        c = mix(c, [0.13, 0.12, 0.12], joint * 0.24 + seam * 0.2 + crack * 0.32);
        // Each face is lit a little from above.
        let k = 0.78 + grain * 0.3 + (near - 0.4) * 0.16;
        to8([c[0] * k, c[1] * k, c[2] * k])
    })
}

/// The floor: trodden earth and grit, a few stones bedded in it, damp in
/// places (tileable).
fn ground() -> Pixels {
    image(512, |u, v| {
        let cloud = fbm(u * 4.0, v * 4.0, 4, 831, 5);
        let grit = fbm(u * 64.0, v * 64.0, 64, 833, 3);
        let mut c = mix([0.2, 0.165, 0.135], [0.35, 0.29, 0.24], cloud * 0.65 + grit * 0.35);
        // Gravel: small pale and dark specks.
        let speck = hash((u * 200.0) as i32, (v * 200.0) as i32, 834);
        if speck > 0.93 {
            let pale = hash((u * 200.0) as i32, (v * 200.0) as i32, 836) > 0.5;
            c = mix(c, if pale { [0.5, 0.45, 0.4] } else { [0.1, 0.09, 0.08] }, 0.45);
        }
        // Stones: one in some cells of a grid, half sunk in the earth.
        let n = 7.0;
        let (gx, gy) = ((u * n).floor() as i32, (v * n).floor() as i32);
        let mut best = (9.0f32, 0.0f32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (cx, cy) = ((gx + dx).rem_euclid(n as i32), (gy + dy).rem_euclid(n as i32));
                let size = hash(cx, cy, 835);
                if size < 0.62 {
                    continue;
                }
                let at = vec2(
                    (gx + dx) as f32 + 0.25 + hash(cx, cy, 837) * 0.5,
                    (gy + dy) as f32 + 0.25 + hash(cx, cy, 839) * 0.5,
                );
                let dv = vec2(u * n, v * n) - at;
                let turn = hash(cx, cy, 841) * PI;
                let dv = vec2(
                    dv.x * turn.cos() + dv.y * turn.sin(),
                    dv.y * turn.cos() - dv.x * turn.sin(),
                );
                let lump = 1.0 + 0.3 * (noise(u * 40.0, v * 40.0, 40, 842) - 0.5);
                let dist =
                    (dv.x * dv.x * 0.5 + dv.y * dv.y * 1.6).sqrt() / ((size - 0.5) * 0.55) * lump;
                if dist < best.0 {
                    best = (dist, hash(cx, cy, 843));
                }
            }
        }
        if best.0 < 1.0 {
            let stone = mix([0.3, 0.28, 0.27], [0.42, 0.39, 0.35], best.1);
            let round = (1.0 - best.0 * best.0).sqrt();
            let lit = 0.7 + 0.3 * round + (grit - 0.5) * 0.3;
            c = mix(
                c,
                [stone[0] * lit, stone[1] * lit, stone[2] * lit],
                smooth(1.0, 0.8, best.0) * 0.85,
            );
        } else if best.0 < 1.3 {
            c = mix(c, [0.1, 0.085, 0.07], 0.4 * (1.0 - smooth(1.0, 1.3, best.0)));
        }
        // Damp patches.
        let damp = smooth(0.58, 0.72, fbm(u * 3.0 + 5.0, v * 3.0, 3, 845, 3));
        to8(mix(c, [c[0] * 0.62, c[1] * 0.64, c[2] * 0.7], damp))
    })
}

/// Rough sawn timber, its grain running along the texture: checks, knots
/// and the marks of the saw (tileable; three baulks up the texture).
fn timber_px() -> Pixels {
    image(256, |u, v| {
        let baulks = 3.0;
        let y = v * baulks;
        let baulk = y.floor() as i32;
        let fy = y - y.floor();
        let shift = hash(baulk, 0, 851) * 7.0;
        let grain = fbm(u * 4.0 + shift, v * 48.0, 4, 853 + baulk as u32, 4);
        let saw = 0.5 + 0.5 * ((u * 64.0 + fy * 3.0) * TAU).sin();
        // A knot in each baulk.
        let knot = vec2(hash(baulk, 1, 855), 0.3 + hash(baulk, 2, 857) * 0.4);
        let du = ((u - knot.x + 0.5).rem_euclid(1.0) - 0.5) * 3.0;
        let dk = (du * du + (fy - knot.y) * (fy - knot.y) * 6.0).sqrt();
        let ring = (0.5 + 0.5 * (dk * 60.0).sin()) * (1.0 - smooth(0.0, 0.3, dk));
        let check = (fbm(u * 2.0 + shift, v * 30.0, 2, 859, 3) - 0.5).abs();
        let check = 1.0 - smooth(0.0, 0.02, check);
        let mut c = mix([0.3, 0.2, 0.12], [0.58, 0.42, 0.26], grain * 0.8 + saw * 0.08);
        c = mix(c, [0.2, 0.12, 0.07], ring * 0.7 + (1.0 - smooth(0.0, 0.08, dk)) * 0.6);
        c = mix(c, [0.1, 0.07, 0.05], check * 0.55);
        let edge = 1.0 - smooth(0.0, 0.05, fy.min(1.0 - fy));
        to8(mix(c, [0.09, 0.06, 0.04], edge * 0.8))
    })
}

/// How far a point is from a segment.
fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * t).length()
}

/// The side of a crate: boards, with the mine's mark burnt into them: a
/// lozenge with a spark in it over three bars (no words).
fn mark() -> Pixels {
    image(128, |u, v| {
        let board = (v * 4.0).floor() as i32;
        let fy = (v * 4.0).fract();
        let grain = fbm(u * 3.0 + board as f32 * 5.0, v * 40.0, 3, 861, 3);
        let mut c = mix([0.46, 0.33, 0.2], [0.66, 0.5, 0.32], grain);
        c = mix(c, [0.12, 0.08, 0.05], 1.0 - smooth(0.0, 0.06, fy.min(1.0 - fy)));
        let p = vec2(u, v);
        let lozenge = (u - 0.5).abs() / 0.3 + (v - 0.4).abs() / 0.24;
        let burnt = [0.6, 0.1, 0.06];
        if (lozenge - 1.0).abs() < 0.11 {
            c = mix(c, burnt, 0.85);
        }
        // The spark: a star of four rays.
        let star =
            seg(p, vec2(0.5, 0.26), vec2(0.5, 0.54)).min(seg(p, vec2(0.38, 0.4), vec2(0.62, 0.4)));
        let small = seg(p, vec2(0.44, 0.34), vec2(0.56, 0.46)).min(seg(
            p,
            vec2(0.56, 0.34),
            vec2(0.44, 0.46),
        ));
        if star < 0.022 || small < 0.014 {
            c = mix(c, burnt, 0.85);
        }
        for k in 0..3 {
            let x = 0.3 + k as f32 * 0.2;
            if seg(p, vec2(x - 0.06, 0.8), vec2(x + 0.06, 0.8)) < 0.03 {
                c = mix(c, [0.1, 0.08, 0.07], 0.8);
            }
        }
        to8(c)
    })
}

// --- Shapes --------------------------------------------------------------------

fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

fn rnd(i: usize, j: u32) -> f32 {
    hash(i as i32, j as i32, 877)
}

/// A point on a wall: `s` metres along it, `y` up, `out` into the room.
fn on_wall(w: &Wall, s: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * s + Vec3::Y * y + w.inward * out
}

/// Adds `part` to `mb`.
fn append(mb: &mut MeshBuilder, part: MeshBuilder) {
    let base = mb.len() as u16;
    mb.vertices.extend(part.vertices);
    mb.indices.extend(part.indices.iter().map(|i| i + base));
}

/// Adds `part`, made about the origin, moved and turned by `m`.
fn placed(mb: &mut MeshBuilder, mut part: MeshBuilder, m: Mat4) {
    for v in &mut part.vertices {
        v.position = m.transform_point3(v.position);
        v.normal = m.transform_vector3(v.normal.truncate()).normalize_or_zero().extend(0.0);
    }
    append(mb, part);
}

/// A turned shape (see [`MeshBuilder::lathe`]) about any axis.
fn turned(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
) {
    let mut part = MeshBuilder::default();
    part.lathe(Vec3::ZERO, profile, segs, color);
    let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or_zero());
    placed(mb, part, Mat4::from_rotation_translation(turn, at));
}

/// A quad with its own texture coordinates, lit on the side facing `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], uv: [Vec2; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    if n.dot(out) < 0.0 {
        mb.quad([p[3], p[2], p[1], p[0]], [uv[3], uv[2], uv[1], uv[0]], color);
    } else {
        mb.quad(p, uv, color);
    }
}

/// A baulk of timber from `a` to `b`, `w` wide and `h` deep, the grain of
/// its texture along it.
fn baulk(mb: &mut MeshBuilder, a: Vec3, b: Vec3, (w, h): (f32, f32), color: Color) {
    let len = (b - a).length();
    let axis = (b - a) / len.max(1e-4);
    let side = if axis.y.abs() > 0.95 { Vec3::X } else { axis.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(axis);
    let (s, u) = (side * w / 2.0, up * h / 2.0);
    // Each baulk starts somewhere else along the texture.
    let u0 = (a.x * 0.37 + a.y * 0.61 + a.z * 0.83).fract();
    for (k, (o, t, wide)) in
        [(s, u, h), (u, -s, w), (-s, -u, h), (-u, s, w)].into_iter().enumerate()
    {
        let v0 = (k as f32 + (u0 * 3.0).floor()) / 3.0;
        let v1 = v0 + (wide / 0.26).min(1.0) / 3.0;
        face(
            mb,
            [a + o - t, b + o - t, b + o + t, a + o + t],
            [vec2(u0, v0), vec2(u0 + len * 0.5, v0), vec2(u0 + len * 0.5, v1), vec2(u0, v1)],
            o,
            color,
        );
    }
    for (c, out) in [(a, -axis), (b, axis)] {
        let end = shade(color, 0.8);
        let uv = [vec2(0.0, 0.0), vec2(0.06, 0.0), vec2(0.06, 0.3), vec2(0.0, 0.3)];
        face(mb, [c - s - u, c + s - u, c + s + u, c - s + u], uv, out, end);
    }
}

/// A curved sheet of `nu` × `nv` cells: `f(s, t)` (both 0..1) gives each
/// point, its texture coordinates and its colour. Its normals follow the
/// curve and face the way `toward` says for each point.
fn sheet(
    mb: &mut MeshBuilder,
    (nu, nv): (u32, u32),
    toward: impl Fn(Vec3) -> Vec3,
    f: impl Fn(f32, f32) -> (Vec3, Vec2, Color),
) {
    let first = mb.len() as u16;
    let e = 0.004;
    for j in 0..=nv {
        for i in 0..=nu {
            let (s, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let (p, uv, c) = f(s, t);
            let du = f((s + e).min(1.0), t).0 - f((s - e).max(0.0), t).0;
            let dv = f(s, (t + e).min(1.0)).0 - f(s, (t - e).max(0.0)).0;
            let out = toward(p);
            let mut n = du.cross(dv).normalize_or_zero();
            if n.length_squared() < 0.5 {
                n = out.normalize_or_zero();
            }
            if n.dot(out) < 0.0 {
                n = -n;
            }
            mb.push(p, uv, n, c);
        }
    }
    let row = nu as u16 + 1;
    for j in 0..nv as u16 {
        for i in 0..nu as u16 {
            let a = first + j * row + i;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A round pipe through `pts`, `r` thick: rope, wire, the bail of a lantern.
fn pipe(mb: &mut MeshBuilder, pts: &[Vec3], r: f32, segs: u32, color: Color) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let tangent =
        |i: usize| (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
    let mut before = tangent(0);
    let side = if before.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let mut u = before.cross(side).normalize_or_zero();
    let first = mb.len() as u16;
    for (i, p) in pts.iter().enumerate() {
        let t = tangent(i);
        // Carried along the pipe, so it does not twist.
        u = Quat::from_rotation_arc(before, t) * u;
        u = (u - t * u.dot(t)).normalize_or_zero();
        let v = t.cross(u);
        for k in 0..=segs {
            let a = k as f32 / segs as f32 * TAU;
            let d = u * a.cos() + v * a.sin();
            mb.push(*p + d * r, Vec2::ZERO, d, color);
        }
        before = t;
    }
    let row = segs as u16 + 1;
    for i in 0..n as u16 - 1 {
        for k in 0..segs as u16 {
            let a = first + i * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A ring of pipe round `center`, across `normal`.
fn ring(
    mb: &mut MeshBuilder,
    center: Vec3,
    normal: Vec3,
    radius: f32,
    r: f32,
    n: u32,
    color: Color,
) {
    let side = if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = side.cross(normal).normalize_or_zero();
    let v = normal.cross(u);
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * TAU;
            center + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    pipe(mb, &pts, r, 5, color);
}

/// A lump of rock about `c`, `r` in size each way, no two alike.
fn boulder(mb: &mut MeshBuilder, c: Vec3, r: Vec3, seed: f32, n: u32, color: Color) {
    sheet(
        mb,
        (n, (n * 2 / 3).max(3)),
        |p| p - c,
        |s, t| {
            let (a, b) = (s * TAU, t * PI);
            let dir = vec3(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
            let k = 0.72
                + 0.3 * noise(dir.x * 1.6 + seed, dir.z * 1.6 + seed * 1.7, 64, 881)
                + 0.26 * noise(dir.y * 2.3 + seed * 2.1, dir.x * 2.3 - seed, 64, 883);
            let p = c + dir * r * k;
            (p, vec2(s * 1.5 + seed, t * 0.9) * (r.x * 2.5).max(0.4), shade(color, 0.8 + 0.3 * k))
        },
    );
}

/// A crystal: a six-sided shaft from `base` along `axis`, ending in a
/// point. It shines by itself, brighter towards its tip, each side its
/// own shade.
fn crystal(mb: &mut MeshBuilder, base: Vec3, axis: Vec3, len: f32, r: f32, color: Color) {
    let axis = axis.normalize_or_zero();
    let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(side).normalize_or_zero();
    let v = axis.cross(u);
    let sun = vec3(0.35, 0.5, 0.8).normalize();
    let tip = base + axis * len;
    let white = |c: Color, t: f32| {
        Color::new(c.r + (1.0 - c.r) * t, c.g + (1.0 - c.g) * t, c.b + (1.0 - c.b) * t, 1.0)
    };
    for k in 0..6 {
        let (a0, a1) = (k as f32 / 6.0 * TAU, (k + 1) as f32 / 6.0 * TAU);
        let (d0, d1) = (u * a0.cos() + v * a0.sin(), u * a1.cos() + v * a1.sin());
        let n = (d0 + d1).normalize_or_zero();
        let f = 0.5 + 0.5 * (n.dot(sun) * 0.5 + 0.5) + if k % 2 == 0 { 0.08 } else { 0.0 };
        let (low, high) = (shade(color, 0.3 * f), white(shade(color, f), 0.22));
        let shoulder = base + axis * len * 0.8;
        let i = [
            mb.push(base + d0 * r * 0.8, Vec2::ZERO, n, low),
            mb.push(base + d1 * r * 0.8, Vec2::ZERO, n, low),
            mb.push(shoulder + d1 * r, Vec2::ZERO, n, high),
            mb.push(shoulder + d0 * r, Vec2::ZERO, n, high),
        ];
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        let nt = (n + axis * 0.6).normalize_or_zero();
        let j = [
            mb.push(shoulder + d0 * r, Vec2::ZERO, nt, high),
            mb.push(shoulder + d1 * r, Vec2::ZERO, nt, high),
            mb.push(tip, Vec2::ZERO, nt, white(shade(color, f), 0.6)),
        ];
        mb.indices.extend_from_slice(&[j[0], j[1], j[2]]);
    }
}

/// A cluster of `count` crystals growing from `at` along `lean`, the
/// tallest `size` long.
fn cluster(p: &mut Parts, at: Vec3, lean: Vec3, size: f32, color: Color, count: usize, seed: u32) {
    let lean = lean.normalize_or_zero();
    let side = if lean.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = lean.cross(side).normalize_or_zero();
    let v = lean.cross(u);
    for k in 0..count {
        let a = rnd(k, seed) * TAU;
        // The first stands in the middle; the others lean away round it.
        let spread = if k == 0 { 0.0 } else { 0.25 + rnd(k, seed + 1) * 0.75 };
        let dir = u * a.cos() + v * a.sin();
        let axis = lean + dir * spread * 0.85;
        let len = size * (1.0 - spread * 0.6) * (0.75 + rnd(k, seed + 2) * 0.25);
        let base = at + dir * spread * size * 0.3 - lean * size * 0.12;
        let tone = 0.85 + rnd(k, seed + 3) * 0.3;
        crystal(
            &mut p.crystal,
            base,
            axis,
            len,
            len * (0.1 + rnd(k, seed + 4) * 0.05),
            shade(color, tone),
        );
    }
    p.halos.push((at + lean * size * 0.45, size * 0.9, Color::new(color.r, color.g, color.b, 0.3)));
}

/// A miner's oil lantern hanging from `hook`: a wire bail, a vented cap,
/// a glass round the flame, a tank; returns where its flame is.
fn lantern(p: &mut Parts, hook: Vec3, segs: u32) -> Vec3 {
    let top = hook - Vec3::Y * 0.12;
    let bail: Vec<Vec3> = (0..=6)
        .map(|k| {
            let a = k as f32 / 6.0 * PI;
            top + vec3(0.0, -0.1 + a.sin() * 0.1 + 0.0, a.cos() * 0.065) + Vec3::Y * 0.02
        })
        .collect();
    pipe(&mut p.iron, &bail, 0.004, 4, IRON);
    tube(&mut p.iron, hook, top + Vec3::Y * 0.02, 0.004, 4, IRON);
    let base = top - Vec3::Y * 0.36;
    p.iron.lathe(
        base,
        &[(0.0, 0.0), (0.0, 0.07), (0.05, 0.075), (0.07, 0.05), (0.08, 0.048)],
        segs,
        RUST,
    );
    p.glow.lathe(
        base + Vec3::Y * 0.08,
        &[(0.0, 0.045), (0.05, 0.06), (0.1, 0.055), (0.14, 0.04)],
        segs,
        rgb(255, 190, 96),
    );
    p.glow.lathe(
        base + Vec3::Y * 0.085,
        &[(0.0, 0.0), (0.0, 0.014), (0.03, 0.02), (0.085, 0.0)],
        6,
        rgb(255, 240, 190),
    );
    p.iron.lathe(
        base + Vec3::Y * 0.22,
        &[(0.0, 0.042), (0.015, 0.06), (0.03, 0.034), (0.06, 0.03), (0.065, 0.045), (0.08, 0.0)],
        segs,
        RUST,
    );
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin()) * 0.066;
        tube(
            &mut p.iron,
            base + d + Vec3::Y * 0.07,
            base + d * 0.9 + Vec3::Y * 0.23,
            0.003,
            3,
            IRON,
        );
    }
    let flame = base + Vec3::Y * 0.14;
    p.halos.push((flame, 0.3, Color::new(1.0, 0.62, 0.28, 0.6)));
    flame
}

/// A crate of boards, the mine's mark on its front (`yaw` 0 faces +Z).
fn crate_box(p: &mut Parts, at: Vec3, size: Vec3, yaw: f32) {
    let c = at + Vec3::Y * size.y / 2.0;
    p.timber.cuboid(c, size, yaw, shade(TIMBER, 0.95), 1.6);
    let turn = Quat::from_rotation_y(yaw);
    let s = size.x.min(size.y) * 0.8;
    board(
        &mut p.marks,
        c + turn * vec3(0.0, 0.0, size.z / 2.0 + 0.004),
        turn * Vec3::X,
        Vec3::Y,
        s,
        s,
        WHITE,
    );
    // Battens at its corners.
    for sx in [-1.0f32, 1.0] {
        let e = c + turn * vec3(sx * (size.x / 2.0 - 0.025), 0.0, size.z / 2.0 + 0.008);
        p.timber.cuboid(e, vec3(0.05, size.y, 0.016), yaw, shade(TIMBER, 0.7), 1.6);
    }
}

/// A barrel with iron hoops.
fn barrel(p: &mut Parts, at: Vec3, segs: u32) {
    let wood = rgb(122, 84, 50);
    p.plain.lathe(
        at,
        &[
            (0.0, 0.0),
            (0.0, 0.25),
            (0.2, 0.31),
            (0.42, 0.33),
            (0.64, 0.31),
            (0.84, 0.25),
            (0.82, 0.22),
            (0.8, 0.0),
        ],
        segs,
        wood,
    );
    for (y, r) in [(0.08, 0.277), (0.3, 0.327), (0.54, 0.327), (0.76, 0.277)] {
        p.iron.lathe(
            at + Vec3::Y * y,
            &[(0.0, r), (0.035, r + 0.003 * if y < 0.42 { 1.0 } else { -1.0 })],
            segs,
            IRON,
        );
    }
}

/// A pickaxe leaning with its head at `head`, its handle down to `foot`.
fn pickaxe(p: &mut Parts, foot: Vec3, head: Vec3, across: Vec3) {
    tube(&mut p.plain, foot, head, 0.02, 6, rgb(150, 110, 66));
    let up = (head - foot).normalize_or_zero();
    let pts: Vec<Vec3> = (-4..=4)
        .map(|k| {
            let t = k as f32 / 4.0;
            head + across * t * 0.36 - up * t * t * 0.1
        })
        .collect();
    for k in 0..pts.len() - 1 {
        let t = ((k as f32 + 0.5) / 4.0 - 1.0).abs();
        tube(&mut p.iron, pts[k], pts[k + 1], 0.024 - t * 0.014, 5, rgb(70, 66, 64));
    }
}

/// A shovel leaning with its blade on the floor at `foot`.
fn shovel(p: &mut Parts, foot: Vec3, top: Vec3, across: Vec3) {
    let up = (top - foot).normalize_or_zero();
    let neck = foot + up * 0.3;
    tube(&mut p.plain, neck, top, 0.018, 6, rgb(150, 110, 66));
    let out = across.cross(up);
    let steel = rgb(96, 92, 90);
    let q = [
        foot - across * 0.1,
        foot + across * 0.1,
        neck + across * 0.11 + out * 0.02,
        neck - across * 0.11 + out * 0.02,
    ];
    p.iron.quad(q, [Vec2::ZERO; 4], steel);
    p.iron.quad(
        [q[3] + out * 0.004, q[2] + out * 0.004, q[1] + out * 0.004, q[0] + out * 0.004],
        [Vec2::ZERO; 4],
        steel,
    );
    tube(&mut p.plain, top - across * 0.06, top + across * 0.06, 0.016, 6, rgb(150, 110, 66));
}

/// The meshes of the mine, by what they are made of.
#[derive(Default)]
struct Parts {
    /// The living rock, boulders and rubble.
    rock: MeshBuilder,
    /// Sawn timber.
    timber: MeshBuilder,
    /// Plain wood, rope, cloth: anything dull.
    plain: MeshBuilder,
    /// Iron and steel.
    iron: MeshBuilder,
    /// Gold.
    gold: MeshBuilder,
    /// The marks on the crates.
    marks: MeshBuilder,
    /// The crystals.
    crystal: MeshBuilder,
    /// Flames, lamp glasses, glints.
    glow: MeshBuilder,
    /// Pools of light on the floor.
    pools: MeshBuilder,
    /// The still pool, where the scenery lives.
    pool: MeshBuilder,
    alive: bool,
    /// Light lying on the water.
    shine: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
}

/// How many sides a round thing gets at each quality.
#[derive(Clone, Copy)]
struct Detail {
    medium: bool,
    high: bool,
    cell: f32,
}

impl Detail {
    fn segs(self, n: u32) -> u32 {
        if self.high {
            n
        } else if self.medium {
            (n * 2 / 3).max(6)
        } else {
            (n / 2).max(5)
        }
    }

    fn cells(self, len: f32) -> u32 {
        (len / self.cell).ceil().max(1.0) as u32
    }
}

/// How far the rock of wall `i` stands in from its plane, `s` along the
/// wall and `y` up: swells and hollows, and a lean inwards under the roof.
fn bulge(i: usize, s: f32, y: f32) -> f32 {
    let o = i as f32 * 17.0;
    let big = fbm(s * 0.5 + o, y * 0.5 + o, 64, 891, 3);
    let small = fbm(s * 2.3 + o, y * 2.3, 64, 893, 2);
    // Sharp crests where the rock broke away.
    let crest = 1.0 - (fbm(s * 1.1 + o, y * 1.1 + 5.0, 64, 894, 2) - 0.5).abs() * 2.0;
    let swell = 0.3 * smooth(0.3, 0.72, big) + 0.2 * crest * crest * crest + 0.1 * small;
    // The back wall stands clear of the tunnel in its corner.
    // It also stands back round the openings, behind their frames.
    let clear = match i {
        0 => 0.3 + 0.7 * smooth(0.3, 1.8, s),
        1 => near_opening(s, GALLERY),
        2 => near_opening(s, TUNNEL),
        _ => near_opening(s, SHAFT),
    };
    (0.02 + (swell + 0.22 * smooth(1.8, 3.1, y).powi(2)) * clear).min(0.5)
}

/// How much of its swell the rock keeps at `s` along a wall with an
/// opening `(from, to, height)`: less beside the opening.
fn near_opening(s: f32, (a, b, _): (f32, f32, f32)) -> f32 {
    let away = (a - s).max(s - b).max(0.0);
    0.4 + 0.6 * smooth(0.15, 1.0, away)
}

/// The height of the roof over a point of the floor: a rough vault that
/// comes down to meet the walls.
fn roof(x: f32, z: f32) -> f32 {
    let to_wall = (HX - x.abs()).min(HZ - z.abs()).max(0.0);
    let big = fbm(x * 0.45 + 31.0, z * 0.45 + 17.0, 64, 895, 3);
    let small = fbm(x * 1.7 + 9.0, z * 1.7 + 5.0, 64, 897, 3);
    3.1 + 0.5 * big + 0.12 * small - 0.6 * (1.0 - smooth(0.0, 0.85, to_wall))
}

/// The point of wall `i` at `s` along it and `y` up, on the rock's face
/// (or `off` out from it).
fn rock_at(w: &Wall, i: usize, s: f32, y: f32, off: f32) -> Vec3 {
    on_wall(w, s, y, bulge(i, s, y) + off)
}

/// A stretch of rock wall.
fn rock_wall(
    mb: &mut MeshBuilder,
    w: &Wall,
    i: usize,
    d: Detail,
    (s0, s1): (f32, f32),
    (y0, y1): (f32, f32),
) {
    let inward = w.inward;
    sheet(
        mb,
        // Finer than the light needs on weak phones, so the veins lie on it.
        (
            d.cells((s1 - s0) * d.cell / d.cell.min(0.26)),
            d.cells((y1 - y0) * d.cell / d.cell.min(0.26)),
        ),
        |_| inward,
        |a, b| {
            let (s, y) = (s0 + (s1 - s0) * a, y0 + (y1 - y0) * b);
            // Darker in the hollows, paler on what stands out.
            let k = 0.62 + 1.1 * bulge(i, s, y.min(1.7));
            (rock_at(w, i, s, y, 0.0), vec2(s, -y) * 0.5, shade(WHITE, k))
        },
    );
}

/// A way off into the rock behind an opening `(from, to, height)` of wall
/// `w`: its sides, its roof and its end, darker the deeper they go.
fn gallery(
    p: &mut Parts,
    floor: &mut MeshBuilder,
    w: &Wall,
    d: Detail,
    (a, b, top): (f32, f32, f32),
    deep: f32,
    seed: f32,
) {
    let front = 0.42;
    let fade = |out: f32| 1.0 - 0.8 * smooth(0.5, deep, -out);
    let rough = |x: f32, y: f32| fbm(x * 1.3 + seed, y * 1.3 + seed, 64, 899, 3) - 0.5;
    let n = d.cells(deep + front).min(24);
    let rows = d.cells(top).min(10);
    for (s, sign) in [(a, 1.0f32), (b, -1.0)] {
        let toward = w.along * sign;
        sheet(
            &mut p.rock,
            (n, rows),
            |_| toward,
            |u, v| {
                let (out, y) = (front - (deep + front) * u, (top + 0.3) * v);
                let s = s - sign * (0.05 + 0.3 * rough(out, y + sign));
                (on_wall(w, s, y, out), vec2(out, -y) * 0.5, shade(WHITE, fade(out)))
            },
        );
    }
    sheet(
        &mut p.rock,
        (n, d.cells(b - a).min(8)),
        |_| -Vec3::Y,
        |u, v| {
            let (out, s) = (front - (deep + front) * u, a - 0.2 + (b - a + 0.4) * v);
            let y = top + 0.04 + 0.2 * (v * PI).sin() + 0.25 * rough(out, s);
            (on_wall(w, s, y, out), vec2(out, s) * 0.5, shade(WHITE, fade(out)))
        },
    );
    sheet(
        &mut p.rock,
        (4, 4),
        |_| w.inward,
        |u, v| {
            let (s, y) = (a - 0.3 + (b - a + 0.6) * u, (top + 0.4) * v);
            (on_wall(w, s, y, -deep), vec2(s, -y) * 0.5, shade(WHITE, 0.08))
        },
    );
    sheet(
        floor,
        (n, 3),
        |_| Vec3::Y,
        |u, v| {
            let (out, s) = (-(deep + 0.02) * u, a - 0.3 + (b - a + 0.6) * v);
            let at = on_wall(w, s, 0.0, out);
            (at, vec2(at.x, -at.z) * 0.4, shade(WHITE, fade(out)))
        },
    );
}

/// A vein of gold in wall `i`: a ribbon that wanders across the rock from
/// one end to the other (along, up), swelling and pinching, with glints along it.
fn vein(
    p: &mut Parts,
    w: &Wall,
    i: usize,
    d: Detail,
    (from, to): (Vec2, Vec2),
    wide: f32,
    seed: f32,
) {
    let n = ((to - from).length() * if d.medium { 7.0 } else { 4.0 }) as u32 + 2;
    let across = (to - from).perp().normalize_or_zero();
    let path = |t: f32| {
        let wob = (fbm(t * 7.0 + seed, seed, 64, 901, 3) - 0.5) * 0.8 * (t * PI).sin();
        from.lerp(to, t) + across * wob
    };
    let inward = w.inward;
    sheet(
        &mut p.gold,
        (n, 2),
        |_| inward,
        |t, v| {
            let c = path(t);
            let swell = (0.35 + noise(t * 9.0 + seed, 3.0, 64, 903)) * (t * PI).sin().powf(0.4);
            let q = c + across * (v - 0.5) * wide * swell;
            let lift = if d.high { 0.0 } else { 0.02 };
            let rise = lift + if (v - 0.5).abs() < 0.1 { 0.016 } else { 0.004 };
            let tone = 0.55 + 0.6 * noise(t * 30.0 + seed, v * 3.0, 64, 905);
            (rock_at(w, i, q.x, q.y, rise), Vec2::ZERO, shade(NUGGET, tone))
        },
    );
    if d.high {
        let glints = (n / 3) as usize;
        for k in 0..glints {
            let t = 0.06 + 0.88 * rnd(k, seed as u32 + 2);
            let c = path(t) + across * (rnd(k, seed as u32) - 0.5) * wide * 0.5;
            let at = rock_at(w, i, c.x, c.y, 0.022);
            let r = 0.006 + rnd(k, seed as u32 + 1) * 0.01;
            let (u, v) = (w.along * r, Vec3::Y * r);
            p.glow.quad([at - u, at - v, at + u, at + v], [Vec2::ZERO; 4], rgb(255, 232, 150));
        }
    }
}

/// Where the lanterns hang: on the posts of the timber sets.
fn lantern_hooks() -> Vec<Vec3> {
    let mut hooks = Vec::new();
    for (k, x) in SETS.into_iter().enumerate() {
        for sz in [-1.0f32, 1.0] {
            // Not every post has one.
            if (k == 0 && sz > 0.0) || (k == 3 && sz < 0.0) {
                continue;
            }
            hooks.push(vec3(x, 2.38, sz * (POST_Z - 0.4)));
        }
    }
    hooks
}

/// The clusters of crystals: where each grows, which way, how big, its
/// colour, how many, and how strong its light is.
const CLUSTERS: [(Vec3, Vec3, f32, Color, usize, f32); 9] = [
    (vec3(-HX + 0.5, 0.25, 1.15), vec3(1.0, 1.1, 0.0), 1.50, VIOLET, 11, 0.95),
    (vec3(-HX + 0.42, 1.5, -0.4), vec3(1.0, 0.25, 0.3), 0.72, VIOLET, 6, 0.3),
    (vec3(HX - 0.6, 0.15, -HZ + 0.6), vec3(-0.6, 1.0, 0.6), 1.32, CYAN, 10, 0.85),
    (vec3(HX - 0.5, 0.1, HZ - 0.75), vec3(-0.7, 1.0, -0.4), 1.14, CYAN, 9, 0.7),
    (vec3(3.55, 0.05, HZ - 0.5), vec3(0.2, 1.0, -0.6), 0.84, VIOLET, 7, 0.45),
    (vec3(2.3, 0.35, HZ - 0.45), vec3(-0.1, 1.0, -0.8), 0.66, AMBER, 6, 0.4),
    (vec3(0.4, 0.2, -HZ + 0.42), vec3(0.2, 1.0, 0.9), 0.72, AMBER, 6, 0.35),
    (vec3(-2.75, 2.05, -HZ + 0.5), vec3(0.1, -0.5, 1.0), 0.60, CYAN, 5, 0.3),
    (vec3(-HX + 0.55, 0.1, HZ - 0.6), vec3(0.8, 1.0, -0.7), 0.72, CYAN, 6, 0.35),
];

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let d = Detail {
        medium: quality >= Quality::Medium,
        high: quality >= Quality::High,
        cell: cell(quality),
    };
    let ((rock_px, ground_px), (timber_px, mark_px)) =
        both(|| both(rock, ground), || both(timber_px, mark));
    let rock_tex = Some(kit.texture(rock_px, true));
    let ground_tex = Some(kit.texture(ground_px, true));
    let timber_tex = Some(kit.texture(timber_px, true));
    let mark_tex = Some(kit.texture(mark_px, false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // The lanterns over the table and on the posts, in the tunnel and in
    // the lift; the cold light of the crystals.
    let warm = vec3(1.0, 0.62, 0.3);
    let mut lights = table_lights(vec3(1.0, 0.8, 0.52), table);
    for hook in lantern_hooks() {
        lights.push(light(hook - Vec3::Y * 0.34, warm, 0.62, false));
    }
    lights.push(light(vec3(-HX - 2.5, 1.6, TRACK_Z + 0.4), warm, 0.7, false));
    lights.push(light(vec3(HX + 0.75, 1.85, -0.1), warm, 0.5, false));
    for (at, lean, size, c, _, power) in CLUSTERS {
        let from = at + lean.normalize() * size * 0.6;
        lights.push(light(from, vec3(c.r, c.g, c.b), power, false));
    }
    lights.push(light(vec3(-2.8, 0.8, HZ + 2.3), vec3(0.62, 0.36, 1.0), 0.9, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.105, 0.1, 0.125), table, 3.3);
    // The cart, the winch and the stacked crates cast shadows.
    lit.occlude(vec3(-3.35, 0.3, TRACK_Z - 0.4), vec3(-2.15, 0.95, TRACK_Z + 0.4));
    lit.occlude(vec3(4.05, 0.0, -2.35), vec3(4.95, 0.9, -1.45));
    lit.occlude(vec3(-5.1, 0.0, 2.7), vec3(-4.2, 0.9, 3.5));

    let mut p = Parts { alive: kit.alive, ..Parts::default() };
    let walls = walls();

    // The floor of trodden earth.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / d.cell) as u32, (2.0 * HZ / d.cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        0.4,
    );

    // The walls of rock, open where the ways lead off; the roof.
    let high = HEIGHT + 0.25;
    for (i, w) in walls.iter().enumerate() {
        let hole = match i {
            1 => Some(GALLERY),
            2 => Some(TUNNEL),
            3 => Some(SHAFT),
            _ => None,
        };
        if let Some((a, b, top)) = hole {
            rock_wall(&mut p.rock, w, i, d, (0.0, a), (0.0, high));
            rock_wall(&mut p.rock, w, i, d, (a, b), (top, high));
            rock_wall(&mut p.rock, w, i, d, (b, w.length), (0.0, high));
        } else {
            rock_wall(&mut p.rock, w, i, d, (0.0, w.length), (0.0, high));
        }
    }
    sheet(
        &mut p.rock,
        (d.cells(2.0 * HX), d.cells(2.0 * HZ)),
        |_| -Vec3::Y,
        |a, b| {
            let (x, z) = (-HX + 2.0 * HX * a, -HZ + 2.0 * HZ * b);
            let y = roof(x, z);
            (vec3(x, y, z), vec2(x, z) * 0.5, shade(WHITE, 0.62 + 0.12 * (y - 2.6)))
        },
    );
    gallery(&mut p, &mut floor, &walls[2], d, TUNNEL, 4.6, 3.0);
    gallery(&mut p, &mut floor, &walls[1], d, GALLERY, 3.4, 11.0);
    tunnel_sets(&mut p, d);

    timbering(&mut p, d, &walls);
    track(&mut p, d);
    cart(&mut p, d);
    lift(&mut p, d, &walls[3]);
    winch(&mut p, d);
    boarded(&mut p, d, &walls[1]);
    riches(&mut p, d, &walls);
    pond(&mut p, d);
    stores(&mut p, d);

    // The lanterns on their hooks.
    for hook in lantern_hooks() {
        let post = vec3(hook.x, hook.y + 0.04, hook.z.signum() * (POST_Z - 0.13));
        tube(&mut p.iron, post, hook + Vec3::Y * 0.04, 0.008, 4, IRON);
        tube(&mut p.iron, post - Vec3::Y * 0.2, hook + Vec3::Y * 0.04, 0.006, 4, IRON);
        let flame = lantern(&mut p, hook, d.segs(10));
        // Its light on the floor.
        let c = vec3(flame.x, 0.008, flame.z);
        p.pools.quad(
            [
                c + vec3(-1.1, 0.0, 1.1),
                c + vec3(1.1, 0.0, 1.1),
                c + vec3(1.1, 0.0, -1.1),
                c + vec3(-1.1, 0.0, -1.1),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(1.0, 0.6, 0.26, 0.09),
        );
    }

    lit.floor(kit, floor, ground_tex, 0.0, (0.1, 12.0, 0.0));
    lit.add(kit, p.rock, rock_tex);
    lit.add(kit, p.timber, timber_tex);
    lit.add(kit, p.plain, None);
    lit.shiny(kit, p.iron, None, SATIN);
    lit.shiny(kit, p.gold, None, BRASS);
    lit.add(kit, p.marks, mark_tex);
    kit.add(
        p.crystal,
        None,
        if d.high { Surface::baked(1.6, 120.0, 0.5) } else { Surface::UNLIT },
        Layer::Solid,
    );
    add_glow(kit, p.glow, None);
    if d.medium {
        kit.add(p.pools, glow_tex, Surface::UNLIT, Layer::Blended);
        kit.add(p.shine, None, Surface::UNLIT, Layer::Blended);
    }
    if kit.alive {
        // Drops from the roof keep it from ever lying quite still.
        let black = Water {
            ripple: 0.07,
            scale: 0.4,
            speed: 0.5,
            horizon: vec3(0.1, 0.5, 0.62),
            zenith: vec3(0.08, 0.09, 0.16),
            mirror: 1.3,
            glitter: vec3(0.4, 0.95, 1.0),
            light: vec3(5.2, 1.0, 3.7),
            caustics: 0.0,
            ..Water::POOL
        };
        kit.live(Kind::Water, p.pool, None, black.params(), Surface::UNLIT);
        let drip = Motes {
            motion: 2.0,
            streak: 0.02,
            velocity: vec3(0.0, 0.0, 0.0),
            life: 0.75,
            swirl: 0.0,
            ..Motes::DRIFT
        };
        let from = [vec3(4.2, 2.75, 2.9), vec3(4.7, 2.75, 2.4)];
        let water = [Color::new(0.7, 0.95, 1.0, 0.9)];
        kit.float(living::motes_from(drip, &from, 1, (0.004, 0.005), &water));
    }
    for (at, size, color) in p.halos {
        kit.glow(at, size, color, false);
    }
}

/// The timber sets that hold the roof: a post at each side and a cap
/// across, braced at the corners; boards between the caps, wedges over
/// them; and the frames of the three openings.
fn timbering(p: &mut Parts, d: Detail, walls: &[Wall; 4]) {
    let post = (0.26, 0.26);
    for x in SETS {
        for sz in [-1.0f32, 1.0] {
            let z = sz * POST_Z;
            baulk(&mut p.timber, vec3(x, 0.0, z), vec3(x, CAP, z), post, TIMBER);
            // A brace from the post to the cap.
            baulk(
                &mut p.timber,
                vec3(x, CAP - 0.75, z - sz * 0.1),
                vec3(x, CAP + 0.02, z - sz * 0.85),
                (0.14, 0.14),
                shade(TIMBER, 0.9),
            );
            if d.medium {
                // A stone under its foot.
                boulder(
                    &mut p.rock,
                    vec3(x, 0.0, z),
                    vec3(0.3, 0.09, 0.3),
                    x + sz,
                    8,
                    shade(WHITE, 0.9),
                );
            }
        }
        baulk(
            &mut p.timber,
            vec3(x, CAP + 0.14, -HZ + 0.1),
            vec3(x, CAP + 0.14, HZ - 0.1),
            (0.28, 0.28),
            TIMBER,
        );
        if d.medium {
            // Wedges between the cap and the rock.
            for k in 0..5 {
                let z = -2.6 + k as f32 * 1.3 + (rnd(k, 7) - 0.5) * 0.5;
                let top = roof(x, z) + 0.05;
                if top > CAP + 0.3 {
                    baulk(
                        &mut p.timber,
                        vec3(x, CAP + 0.26, z),
                        vec3(x, top, z),
                        (0.2, 0.16),
                        shade(TIMBER, 0.82),
                    );
                }
            }
        }
    }
    // Boards laid over the caps along the sides of the room.
    let rows: &[f32] = if d.high { &[-3.05, -2.55, 2.55, 3.05] } else { &[-2.9, 2.9] };
    for (k, z) in rows.iter().enumerate() {
        for bay in 0..3 {
            if (k + bay) % 4 == 3 {
                continue;
            }
            let (a, b) = (SETS[bay] - 0.3, SETS[bay + 1] + 0.3);
            let y = CAP + 0.3 + (k % 2) as f32 * 0.012;
            baulk(&mut p.timber, vec3(a, y, *z), vec3(b, y, *z), (0.3, 0.04), shade(TIMBER, 0.86));
        }
    }
    // The frames of the openings: two posts and a heavy lintel each.
    for (wi, (a, b, top)) in [(2usize, TUNNEL), (1, GALLERY), (3, SHAFT)] {
        let w = &walls[wi];
        let out = 0.36;
        for (s, lean) in [(a - 0.06, 0.05f32), (b + 0.06, -0.05)] {
            baulk(
                &mut p.timber,
                on_wall(w, s - lean, 0.0, out),
                on_wall(w, s + lean, top + 0.02, out),
                (0.26, 0.26),
                TIMBER,
            );
        }
        baulk(
            &mut p.timber,
            on_wall(w, a - 0.4, top + 0.15, out),
            on_wall(w, b + 0.4, top + 0.15, out),
            (0.3, 0.3),
            TIMBER,
        );
        if d.medium {
            // Blocks packed over the lintel.
            for k in 0..3 {
                let s = a + (b - a) * (k as f32 + 0.5) / 3.0;
                baulk(
                    &mut p.timber,
                    on_wall(w, s, top + 0.3, out - 0.02),
                    on_wall(w, s, top + 0.52, out - 0.06),
                    (0.22, 0.2),
                    shade(TIMBER, 0.85),
                );
            }
        }
    }
}

/// Timber sets down the tunnel of the track, a lantern on the second.
fn tunnel_sets(p: &mut Parts, d: Detail) {
    let (a, b, top) = TUNNEL;
    let (z0, z1) = (HZ - a + 0.04, HZ - b - 0.04);
    for k in 0..3 {
        let x = -HX - 1.2 - k as f32 * 1.35;
        let dim = shade(TIMBER, 0.85 - k as f32 * 0.24);
        for z in [z0, z1] {
            baulk(&mut p.timber, vec3(x, 0.0, z), vec3(x, top - 0.1, z), (0.2, 0.2), dim);
        }
        baulk(&mut p.timber, vec3(x, top, z0 + 0.2), vec3(x, top, z1 - 0.2), (0.22, 0.22), dim);
    }
    let flame = lantern(p, vec3(-HX - 2.5, top - 0.12, TRACK_Z + 0.45), d.segs(10));
    p.halos.push((flame, 0.5, Color::new(1.0, 0.55, 0.22, 0.3)));
}

/// The track: two rails on sleepers from deep in the tunnel to a buffer.
fn track(p: &mut Parts, d: Detail) {
    let (from, to) = (-HX - 4.4, TRACK_END);
    let step = if d.medium { 0.55 } else { 0.8 };
    let n = ((to - from) / step) as usize;
    for k in 0..n {
        let x = from + 0.3 + k as f32 * step;
        // Fewer deep in the tunnel, where they fade into the dark.
        if x < -HX - 2.5 && k % 2 == 1 {
            continue;
        }
        let skew = (rnd(k, 21) - 0.5) * 0.08;
        let fade = 1.0 - 0.85 * smooth(-HX, -HX - 4.0, x);
        baulk(
            &mut p.timber,
            vec3(x + skew, 0.035, TRACK_Z - 0.4),
            vec3(x - skew, 0.035, TRACK_Z + 0.4),
            (0.17, 0.07),
            shade(TIMBER, 0.72 * fade),
        );
    }
    for sz in [-1.0f32, 1.0] {
        let z = TRACK_Z + sz * 0.3;
        // In lengths, so the light varies along them.
        let lengths = d.cells(to - from).min(30);
        for k in 0..lengths {
            let (x0, x1) = (
                from + (to - from) * k as f32 / lengths as f32,
                from + (to - from) * (k + 1) as f32 / lengths as f32,
            );
            let fade = 1.0 - 0.85 * smooth(-HX, -HX - 4.0, x0);
            p.iron.cuboid(
                vec3((x0 + x1) / 2.0, 0.1, z),
                vec3(x1 - x0, 0.06, 0.045),
                0.0,
                shade(rgb(120, 104, 96), fade),
                1.0,
            );
        }
    }
    // The buffer: two posts, a cross beam and braces.
    let x = TRACK_END + 0.1;
    for sz in [-1.0f32, 1.0] {
        let z = TRACK_Z + sz * 0.3;
        baulk(&mut p.timber, vec3(x, 0.0, z), vec3(x, 0.62, z), (0.16, 0.16), TIMBER);
        baulk(
            &mut p.timber,
            vec3(x + 0.55, 0.0, z),
            vec3(x + 0.05, 0.5, z),
            (0.12, 0.12),
            shade(TIMBER, 0.85),
        );
    }
    baulk(
        &mut p.timber,
        vec3(x - 0.1, 0.48, TRACK_Z - 0.5),
        vec3(x - 0.1, 0.48, TRACK_Z + 0.5),
        (0.18, 0.2),
        TIMBER,
    );
}

/// The ore cart on the track: an iron tub on four flanged wheels, heaped
/// with ore in which gold and small crystals show.
fn cart(p: &mut Parts, d: Detail) {
    let at = vec3(-2.75, 0.0, TRACK_Z);
    let segs = d.segs(16);
    // The wheels and their axles.
    for sx in [-1.0f32, 1.0] {
        let x = at.x + sx * 0.36;
        tube(&mut p.iron, vec3(x, 0.3, at.z - 0.36), vec3(x, 0.3, at.z + 0.36), 0.025, 6, IRON);
        for sz in [-1.0f32, 1.0] {
            let c = vec3(x, 0.3, at.z + sz * 0.3);
            turned(
                &mut p.iron,
                c - Vec3::Z * sz * 0.03,
                Vec3::Z * sz,
                &[
                    (0.0, 0.0),
                    (0.0, 0.2),
                    (0.012, 0.2),
                    (0.014, 0.17),
                    (0.06, 0.165),
                    (0.065, 0.05),
                    (0.08, 0.04),
                    (0.08, 0.0),
                ],
                segs,
                rgb(74, 62, 56),
            );
        }
    }
    // The frame and the tub: narrow below, wide at its rim.
    for sz in [-1.0f32, 1.0] {
        baulk(
            &mut p.timber,
            at + vec3(-0.62, 0.4, sz * 0.2),
            at + vec3(0.62, 0.4, sz * 0.2),
            (0.1, 0.12),
            shade(TIMBER, 0.7),
        );
    }
    let (y0, y1) = (0.46, 1.02);
    let (lo, hi) = (vec2(0.46, 0.26), vec2(0.62, 0.4));
    let corner = |k: usize, top: bool| {
        let (sx, sz) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
        let h = if top { hi } else { lo };
        at + vec3(sx * h.x, if top { y1 } else { y0 }, sz * h.y)
    };
    let plate = rgb(96, 60, 44);
    for k in 0..4 {
        let q = [corner(k, false), corner(k + 1, false), corner(k + 1, true), corner(k, true)];
        let out = (q[0] + q[1]) / 2.0 - at;
        let out = vec3(out.x, 0.0, out.z);
        // In two heights, so the light varies; rust darker low down.
        let mid = [q[0].lerp(q[3], 0.5), q[1].lerp(q[2], 0.5)];
        face(&mut p.iron, [q[0], q[1], mid[1], mid[0]], [Vec2::ZERO; 4], out, shade(plate, 0.8));
        face(&mut p.iron, [mid[0], mid[1], q[2], q[3]], [Vec2::ZERO; 4], out, plate);
        // The inside, a band round the rim and straps down the sides.
        let inset = out.normalize() * -0.012;
        face(
            &mut p.iron,
            [q[0] + inset, q[1] + inset, q[2] + inset, q[3] + inset],
            [Vec2::ZERO; 4],
            -out,
            shade(plate, 0.5),
        );
        tube(&mut p.iron, q[3], q[2], 0.022, 5, rgb(60, 52, 48));
        tube(&mut p.iron, q[0], q[3], 0.018, 5, rgb(60, 52, 48));
        if d.medium {
            let n = if k % 2 == 0 { 3 } else { 2 };
            for j in 0..n {
                let t = (j as f32 + 0.5) / n as f32;
                let (a, b) = (q[0].lerp(q[1], t), q[3].lerp(q[2], t));
                let o = out.normalize() * 0.006;
                let w = (q[1] - q[0]).normalize() * 0.025;
                face(
                    &mut p.iron,
                    [a - w + o, a + w + o, b + w + o, b - w + o],
                    [Vec2::ZERO; 4],
                    out,
                    rgb(60, 52, 48),
                );
            }
        }
    }
    face(
        &mut p.iron,
        [corner(0, false), corner(1, false), corner(2, false), corner(3, false)],
        [Vec2::ZERO; 4],
        -Vec3::Y,
        shade(plate, 0.5),
    );
    // A coupling hook at each end.
    for sx in [-1.0f32, 1.0] {
        tube(
            &mut p.iron,
            at + vec3(sx * 0.46, 0.5, 0.0),
            at + vec3(sx * 0.74, 0.5, 0.0),
            0.016,
            5,
            IRON,
        );
        ring(&mut p.iron, at + vec3(sx * 0.78, 0.5, 0.0), Vec3::Y, 0.04, 0.01, 8, IRON);
    }
    // The ore: a heap of broken rock, nuggets of gold, splinters of crystal.
    let heap = at + Vec3::Y * (y1 - 0.06);
    let lumps = if d.high {
        16
    } else if d.medium {
        10
    } else {
        6
    };
    for k in 0..lumps {
        let (rx, rz) = (rnd(k, 31) - 0.5, rnd(k, 32) - 0.5);
        let rise = 0.2 * (1.0 - (rx * rx + rz * rz) * 2.6).max(0.0);
        let c = heap + vec3(rx * 1.0, rise + 0.02, rz * 0.62);
        let r = 0.1 + rnd(k, 33) * 0.08;
        if k % 4 == 1 {
            boulder(
                &mut p.gold,
                c + Vec3::Y * 0.04,
                Vec3::splat(r * 0.7),
                k as f32 * 3.1,
                6,
                NUGGET,
            );
        } else {
            boulder(
                &mut p.rock,
                c,
                vec3(r * 1.3, r, r * 1.2),
                k as f32 * 3.1,
                7,
                shade(WHITE, 0.95),
            );
        }
    }
    boulder(&mut p.rock, heap, vec3(0.58, 0.14, 0.38), 5.0, 8, shade(WHITE, 0.8));
    if d.medium {
        for (k, c) in [VIOLET, CYAN, VIOLET, AMBER].into_iter().enumerate() {
            let base = heap + vec3(-0.36 + k as f32 * 0.24, 0.14, (rnd(k, 35) - 0.5) * 0.4);
            let axis = vec3(rnd(k, 36) - 0.5, 1.0, rnd(k, 37) - 0.5);
            crystal(&mut p.crystal, base, axis, 0.2 + rnd(k, 38) * 0.08, 0.03, c);
        }
        p.halos.push((heap + Vec3::Y * 0.25, 0.5, Color::new(0.7, 0.6, 1.0, 0.16)));
    }
}

/// The lift: a shaft cut up into the rock behind the right wall, and in
/// it a cage of timber on a rope, a gate across its front, a lantern
/// inside.
fn lift(p: &mut Parts, d: Detail, w: &Wall) {
    let (a, b, top) = SHAFT;
    let deep = 1.75;
    let fade = |y: f32, out: f32| {
        (1.0 - 0.75 * smooth(1.6, 4.4, y)) * (1.0 - 0.3 * smooth(0.0, deep, -out))
    };
    let rough = |x: f32, y: f32| fbm(x * 1.2 + 40.0, y * 1.2, 64, 911, 3) - 0.5;
    // The shaft: its sides, its back, and the dark far above.
    let rows = d.cells(4.6).min(14);
    for (s, sign) in [(a, 1.0f32), (b, -1.0)] {
        let toward = w.along * sign;
        sheet(
            &mut p.rock,
            (d.cells(deep).min(8), rows),
            |_| toward,
            |u, v| {
                let (out, y) = (0.42 - (deep + 0.42) * u, 4.6 * v);
                let s = s - sign * (0.04 + 0.25 * rough(out + sign * 3.0, y));
                (on_wall(w, s, y, out), vec2(out, -y) * 0.5, shade(WHITE, fade(y, out)))
            },
        );
    }
    sheet(
        &mut p.rock,
        (d.cells(b - a).min(8), rows),
        |_| w.inward,
        |u, v| {
            let (s, y) = (a - 0.3 + (b - a + 0.6) * u, 4.6 * v);
            let out = -deep + 0.25 * rough(s, y + 9.0);
            (on_wall(w, s, y, out), vec2(s, -y) * 0.5, shade(WHITE, fade(y, out) * 0.8))
        },
    );
    // The wall over the opening goes on up inside the shaft.
    sheet(
        &mut p.rock,
        (4, 4),
        |_| -w.inward,
        |u, v| {
            let (s, y) = (a - 0.3 + (b - a + 0.6) * u, top + (4.6 - top) * v);
            (on_wall(w, s, y, 0.02), vec2(s, -y) * 0.5, shade(WHITE, fade(y, 0.0) * 0.5))
        },
    );
    let mid = (a + b) / 2.0;
    let at = |s: f32, y: f32, out: f32| on_wall(w, mid + s, y, out);
    p.plain.quad(
        [at(-1.2, 0.006, 0.4), at(1.2, 0.006, 0.4), at(1.2, 0.006, -deep), at(-1.2, 0.006, -deep)],
        [Vec2::ZERO; 4],
        rgb(20, 18, 17),
    );
    // Guides down the shaft's back.
    for s in [-0.62f32, 0.62] {
        baulk(&mut p.timber, at(s, 0.0, -1.5), at(s, 4.4, -1.5), (0.12, 0.12), shade(TIMBER, 0.6));
    }
    // The cage: a floor, four posts, rails round the top, braces at the
    // sides and the back.
    let (hw, front, back) = (0.66, -0.2, -1.36);
    let (floor_y, roof_y) = (0.1, 2.15);
    let wood = shade(TIMBER, 0.95);
    for k in 0..5 {
        let s = -hw + 0.13 + k as f32 * (2.0 * hw - 0.26) / 4.0;
        baulk(
            &mut p.timber,
            at(s, floor_y, front + 0.02),
            at(s, floor_y, back - 0.02),
            (0.25, 0.06),
            shade(wood, 0.85),
        );
    }
    for s in [-hw, hw] {
        for o in [front, back] {
            baulk(&mut p.timber, at(s, 0.0, o), at(s, roof_y + 0.08, o), (0.1, 0.1), wood);
        }
        baulk(
            &mut p.timber,
            at(s, roof_y, front + 0.06),
            at(s, roof_y, back - 0.06),
            (0.09, 0.1),
            wood,
        );
        baulk(&mut p.timber, at(s, 1.0, front), at(s, 1.0, back), (0.07, 0.08), wood);
        baulk(
            &mut p.timber,
            at(s, 0.16, front),
            at(s, 0.98, back),
            (0.05, 0.07),
            shade(wood, 0.85),
        );
        baulk(
            &mut p.timber,
            at(s, 1.04, back),
            at(s, roof_y - 0.06, front),
            (0.05, 0.07),
            shade(wood, 0.85),
        );
    }
    for o in [front, back] {
        baulk(&mut p.timber, at(-hw - 0.06, roof_y, o), at(hw + 0.06, roof_y, o), (0.1, 0.1), wood);
    }
    baulk(&mut p.timber, at(-hw, 1.0, back), at(hw, 1.0, back), (0.07, 0.08), wood);
    baulk(&mut p.timber, at(-hw, 0.16, back), at(hw, 0.98, back), (0.05, 0.07), shade(wood, 0.85));
    baulk(
        &mut p.timber,
        at(hw, 1.04, back),
        at(-hw, roof_y - 0.06, back),
        (0.05, 0.07),
        shade(wood, 0.85),
    );
    // Boards over its head, a gap between them.
    for k in 0..4 {
        let s = -hw + 0.17 + k as f32 * (2.0 * hw - 0.34) / 3.0;
        baulk(
            &mut p.timber,
            at(s, roof_y + 0.07, front),
            at(s, roof_y + 0.07, back),
            (0.28, 0.03),
            shade(wood, 0.8),
        );
    }
    // The gate: iron bars that fold, half drawn.
    let bars = if d.medium { 7 } else { 4 };
    for k in 0..bars {
        let s = -hw + 0.08 + k as f32 * 0.1;
        tube(&mut p.iron, at(s, 0.14, front + 0.06), at(s, 1.16, front + 0.06), 0.009, 4, IRON);
        if k > 0 && d.medium {
            let up = if k % 2 == 0 { 1.0 } else { -1.0 };
            tube(
                &mut p.iron,
                at(s - 0.1, 0.65 - up * 0.3, front + 0.06),
                at(s, 0.65 + up * 0.3, front + 0.06),
                0.006,
                3,
                IRON,
            );
        }
    }
    // The yoke over the cage and the rope up into the dark.
    for s in [-hw, hw] {
        tube(
            &mut p.iron,
            at(s, roof_y + 0.08, (front + back) / 2.0),
            at(0.0, roof_y + 0.6, (front + back) / 2.0),
            0.014,
            5,
            IRON,
        );
    }
    tube(
        &mut p.plain,
        at(0.0, roof_y + 0.6, (front + back) / 2.0),
        at(0.0, 4.5, (front + back) / 2.0),
        0.02,
        6,
        rgb(120, 100, 70),
    );
    let flame = lantern(p, at(0.3, roof_y - 0.05, -0.75), d.segs(10));
    p.pools.quad(
        [
            flame + vec3(-0.6, -1.4, 0.6),
            flame + vec3(0.6, -1.4, 0.6),
            flame + vec3(0.6, -1.4, -0.6),
            flame + vec3(-0.6, -1.4, -0.6),
        ],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        Color::new(1.0, 0.6, 0.26, 0.12),
    );
}

/// The winch beside the lift: a drum of rope between two timber frames,
/// a crank wheel on its axle, the rope up to a sheave on the lintel.
fn winch(p: &mut Parts, d: Detail) {
    let at = vec3(4.5, 0.0, -1.9);
    let segs = d.segs(16);
    let axle = 0.72;
    for sx in [-1.0f32, 1.0] {
        let x = at.x + sx * 0.38;
        // An A-frame at each end of the drum.
        for sz in [-1.0f32, 1.0] {
            baulk(
                &mut p.timber,
                vec3(x, 0.0, at.z + sz * 0.42),
                vec3(x, axle + 0.14, at.z + sz * 0.04),
                (0.1, 0.12),
                TIMBER,
            );
        }
        baulk(
            &mut p.timber,
            vec3(x, 0.06, at.z - 0.5),
            vec3(x, 0.06, at.z + 0.5),
            (0.12, 0.12),
            shade(TIMBER, 0.85),
        );
        baulk(
            &mut p.timber,
            vec3(x, 0.4, at.z - 0.2),
            vec3(x, 0.4, at.z + 0.2),
            (0.06, 0.1),
            shade(TIMBER, 0.85),
        );
    }
    for sz in [-1.0f32, 1.0] {
        baulk(
            &mut p.timber,
            vec3(at.x - 0.46, 0.06, at.z + sz * 0.44),
            vec3(at.x + 0.46, 0.06, at.z + sz * 0.44),
            (0.1, 0.1),
            shade(TIMBER, 0.8),
        );
    }
    // The drum, wound with rope.
    let from = vec3(at.x - 0.3, axle, at.z);
    turned(
        &mut p.plain,
        from,
        Vec3::X,
        &[(0.0, 0.0), (0.0, 0.26), (0.03, 0.26), (0.03, 0.15)],
        segs,
        rgb(110, 76, 46),
    );
    turned(
        &mut p.plain,
        from + Vec3::X * 0.57,
        Vec3::X,
        &[(0.0, 0.15), (0.0, 0.26), (0.03, 0.26), (0.03, 0.0)],
        segs,
        rgb(110, 76, 46),
    );
    let turns = if d.high { 12 } else { 6 };
    let rope = rgb(170, 140, 92);
    for k in 0..turns {
        let x = from.x + 0.05 + 0.5 * (k as f32 + 0.5) / turns as f32;
        let r = 0.17 + if k % 2 == 0 { 0.006 } else { 0.0 };
        turned(
            &mut p.plain,
            vec3(x - 0.02, axle, at.z),
            Vec3::X,
            &[(0.0, r - 0.015), (0.02, r), (0.04, r - 0.015)],
            segs,
            shade(rope, 0.85 + 0.2 * rnd(k, 41)),
        );
    }
    tube(&mut p.iron, vec3(at.x - 0.5, axle, at.z), vec3(at.x + 0.62, axle, at.z), 0.022, 6, IRON);
    // The crank: a wheel with spokes and a handle.
    let hub = vec3(at.x - 0.5, axle, at.z);
    ring(&mut p.iron, hub, Vec3::X, 0.3, 0.014, d.segs(18), IRON);
    for k in 0..4 {
        let a = k as f32 / 4.0 * PI + 0.3;
        let arm = vec3(0.0, a.sin(), a.cos()) * 0.3;
        tube(&mut p.iron, hub - arm, hub + arm, 0.009, 4, IRON);
    }
    let grip = hub + vec3(0.0, 0.3 * 0.3f32.sin(), 0.3 * 0.3f32.cos());
    tube(&mut p.plain, grip, grip - Vec3::X * 0.16, 0.018, 6, rgb(150, 110, 66));
    // The rope: off the drum, over a sheave under the cap, into the shaft.
    let sheave = vec3(HX - 0.5, 2.6, -1.25);
    let line = [
        vec3(at.x + 0.1, axle + 0.17, at.z),
        sheave + vec3(-0.02, 0.1, 0.0),
        vec3(HX + 0.2, 2.72, -0.6),
        vec3(HX + 0.6, 3.6, -0.2),
    ];
    pipe(&mut p.plain, &line, 0.012, 5, rope);
    turned(
        &mut p.iron,
        sheave - Vec3::Z * 0.02,
        Vec3::Z,
        &[(0.0, 0.0), (0.0, 0.1), (0.015, 0.08), (0.03, 0.1), (0.03, 0.0)],
        d.segs(12),
        IRON,
    );
    tube(&mut p.iron, sheave, sheave + Vec3::Y * 0.36, 0.012, 4, IRON);
}

/// The boarded gallery: planks nailed across its frame, a warning board
/// with the mine's mark, and far inside crystals that light the rock.
fn boarded(p: &mut Parts, d: Detail, w: &Wall) {
    let (a, b, top) = GALLERY;
    let out = 0.5;
    let wood = shade(TIMBER, 0.9);
    let at = |s: f32, y: f32| on_wall(w, s, y, out);
    baulk(&mut p.timber, at(a - 0.2, 0.5), at(b + 0.2, 0.62), (0.03, 0.2), wood);
    baulk(&mut p.timber, at(a - 0.2, 1.25), at(b + 0.2, 1.1), (0.03, 0.22), shade(wood, 0.9));
    baulk(
        &mut p.timber,
        at(a - 0.15, top - 0.2),
        at(b + 0.15, 0.2) + w.inward * 0.03,
        (0.03, 0.2),
        shade(wood, 0.85),
    );
    if d.medium {
        baulk(
            &mut p.timber,
            at(a - 0.15, 0.25),
            at(b + 0.15, top - 0.35) + w.inward * 0.05,
            (0.03, 0.18),
            shade(wood, 0.95),
        );
    }
    let sign = on_wall(w, (a + b) / 2.0, 1.2, out + 0.075);
    p.timber.cuboid(sign, vec3(0.5, 0.42, 0.03), 0.0, shade(TIMBER, 0.9), 1.6);
    board(&mut p.marks, sign + w.inward * 0.017, w.along, Vec3::Y, 0.44, 0.4, WHITE);
    // Inside: crystals on the floor and the side, where the gallery bends.
    let inside = |s: f32, y: f32, back: f32| on_wall(w, (a + b) / 2.0 + s, y, -back);
    for (k, (s, y, back, size)) in
        [(0.3f32, 0.0f32, 2.2f32, 0.8f32), (-0.5, 0.0, 2.7, 0.6), (0.62, 1.0, 1.7, 0.4)]
            .into_iter()
            .enumerate()
    {
        let lean = if y > 0.5 { vec3(1.0, 0.3, -0.3) } else { vec3(0.1 * s, 1.0, -0.2) };
        cluster(
            p,
            inside(s, y, back),
            lean,
            size,
            VIOLET,
            if d.medium { 7 } else { 4 },
            60 + k as u32 * 9,
        );
    }
}

/// The riches of the rock: veins of gold across the walls and the
/// clusters of crystals that grow from them.
fn riches(p: &mut Parts, d: Detail, walls: &[Wall; 4]) {
    // The great vein of the back wall, with its branches.
    let back = &walls[0];
    vein(p, back, 0, d, (vec2(1.3, 0.5), vec2(5.6, 2.3)), 0.128, 1.0);
    vein(p, back, 0, d, (vec2(5.4, 2.2), vec2(8.6, 1.5)), 0.104, 2.0);
    vein(p, back, 0, d, (vec2(3.4, 1.4), vec2(4.6, 0.3)), 0.064, 3.0);
    vein(p, back, 0, d, (vec2(6.9, 1.9), vec2(7.6, 2.9)), 0.057, 4.0);
    if d.medium {
        vein(p, back, 0, d, (vec2(8.9, 0.4), vec2(10.4, 1.9)), 0.072, 5.0);
        // The left wall, by the violet crystals; the front and the right.
        vein(p, &walls[2], 2, d, (vec2(0.6, 2.4), vec2(3.4, 1.2)), 0.080, 6.0);
        vein(p, &walls[2], 2, d, (vec2(3.2, 1.3), vec2(5.4, 2.0)), 0.057, 7.0);
        vein(p, &walls[1], 1, d, (vec2(3.6, 2.2), vec2(6.4, 1.3)), 0.080, 8.0);
        vein(p, &walls[1], 1, d, (vec2(9.4, 0.6), vec2(10.6, 2.2)), 0.064, 9.0);
        vein(p, &walls[3], 3, d, (vec2(5.3, 1.0), vec2(7.4, 2.4)), 0.080, 10.0);
        vein(p, &walls[3], 3, d, (vec2(0.5, 2.3), vec2(2.5, 1.3)), 0.064, 11.0);
    }
    // Smaller crystals high in the corners and under the roof by the walls.
    if d.medium {
        let high = [
            (vec3(-HX + 0.5, 2.55, 2.9), vec3(1.0, -0.8, -0.5), 0.5, VIOLET),
            (vec3(-3.0, 2.75, -HZ + 0.45), vec3(0.2, -1.0, 0.6), 0.45, CYAN),
            (vec3(HX - 0.5, 2.5, 2.0), vec3(-1.0, -0.7, 0.2), 0.5, CYAN),
            (vec3(2.9, 2.7, HZ - 0.45), vec3(-0.2, -1.0, -0.7), 0.42, AMBER),
            (vec3(HX - 0.45, 2.45, -2.9), vec3(-1.0, -0.6, 0.5), 0.45, VIOLET),
            (vec3(-0.2, 2.72, HZ - 0.42), vec3(0.1, -1.0, -0.6), 0.4, VIOLET),
        ];
        for (k, (at, lean, size, c)) in high.into_iter().enumerate() {
            cluster(p, at, lean, size, c, if d.high { 6 } else { 4 }, 200 + k as u32 * 7);
        }
    }
    for (k, (at, lean, size, c, count, _)) in CLUSTERS.into_iter().enumerate() {
        let count = if d.high {
            count
        } else if d.medium {
            count * 2 / 3
        } else {
            count / 2
        };
        cluster(p, at, lean, size, c, count.max(3), 100 + k as u32 * 13);
        // Broken rock round the foot of those on the floor, and their
        // light on it.
        if at.y < 0.5 {
            if d.medium {
                for j in 0..4 {
                    let a = j as f32 * 1.7 + k as f32;
                    let c0 = vec3(at.x + a.cos() * size * 0.42, 0.02, at.z + a.sin() * size * 0.42);
                    boulder(
                        &mut p.rock,
                        c0,
                        vec3(0.2, 0.13, 0.17) * (0.7 + rnd(j, k as u32) * 0.7),
                        a,
                        7,
                        WHITE,
                    );
                }
            }
            let c0 = vec3(at.x, 0.01, at.z) + vec3(lean.x, 0.0, lean.z).normalize_or_zero() * 0.5;
            let r = size * 1.5;
            p.pools.quad(
                [
                    c0 + vec3(-r, 0.0, r),
                    c0 + vec3(r, 0.0, r),
                    c0 + vec3(r, 0.0, -r),
                    c0 + vec3(-r, 0.0, -r),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                Color::new(c.r, c.g, c.b, 0.13),
            );
        }
    }
}

/// The pool in the corner by the lift: still black water in a ring of
/// stones, the crystals over it mirrored on its face.
fn pond(p: &mut Parts, d: Detail) {
    let c = vec3(4.35, 0.014, 2.75);
    let n = d.segs(20);
    let edge = |k: u32| {
        let a = k as f32 / n as f32 * TAU;
        let r = 1.0 + 0.3 * noise(a.cos() * 1.5 + 4.0, a.sin() * 1.5 + 4.0, 64, 921);
        (a, vec3(c.x + a.cos() * r * 1.05, c.y, c.z + a.sin() * r * 0.9))
    };
    // The water: black, with the glow of the crystals lying on it.
    let black = if p.alive { &mut p.pool } else { &mut p.crystal };
    let ci = black.push(c, Vec2::ZERO, Vec3::Y, rgb(6, 20, 32));
    let first = black.len() as u16;
    for k in 0..n {
        let (a, at) = edge(k);
        // Brighter towards the corner, where the crystals stand.
        let toward = (0.5 + 0.5 * (a - 0.75).cos()).powi(2);
        let tone = mix([0.015, 0.03, 0.05], [0.08, 0.36, 0.5], toward * 0.85);
        black.push(at, Vec2::ZERO, Vec3::Y, Color::new(tone[0], tone[1], tone[2], 1.0));
    }
    for k in 0..n as u16 {
        black.indices.extend_from_slice(&[ci, first + (k + 1) % n as u16, first + k]);
    }
    // Their reflections: streaks of light on the water.
    for (k, (dx, dz, len, col)) in [
        (0.5f32, 0.45f32, 0.6f32, CYAN),
        (0.62, 0.2, 0.45, CYAN),
        (0.2, 0.62, 0.5, VIOLET),
        (0.36, 0.5, 0.4, CYAN),
        (-0.25, 0.7, 0.4, VIOLET),
    ]
    .into_iter()
    .enumerate()
    {
        let from = c + vec3(dx, 0.012 + k as f32 * 0.001, dz);
        let to = from - vec3(dx, 0.0, dz).normalize() * len * 1.9;
        let side = vec3(-dz, 0.0, dx).normalize() * 0.1;
        let clear = Color::new(col.r, col.g, col.b, 0.0);
        let i = [
            p.shine.push(
                from - side,
                vec2(0.5, 0.5),
                Vec3::Y,
                Color::new(col.r, col.g, col.b, 0.75),
            ),
            p.shine.push(
                from + side,
                vec2(0.5, 0.5),
                Vec3::Y,
                Color::new(col.r, col.g, col.b, 0.75),
            ),
            p.shine.push(to + side * 0.4, vec2(0.5, 0.5), Vec3::Y, clear),
            p.shine.push(to - side * 0.4, vec2(0.5, 0.5), Vec3::Y, clear),
        ];
        p.shine.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    // Rings spreading from the crystal that stands in the water.
    for (k, r) in [0.16f32, 0.3, 0.46].into_iter().enumerate() {
        let at = c + vec3(0.3, 0.01, 0.25);
        p.shine.soft_ring(at, r, 0.012, 0.03, n, Color::new(0.6, 0.95, 1.0, 0.3 - k as f32 * 0.08));
    }
    // The stones round it.
    let stones = if d.high {
        15
    } else if d.medium {
        11
    } else {
        7
    };
    for k in 0..stones {
        let (_, at) = edge((k as u32 * n) / stones as u32);
        let out = (at - c).normalize_or_zero();
        let r = 0.14 + rnd(k, 51) * 0.1;
        boulder(
            &mut p.rock,
            at + out * 0.05 + Vec3::Y * 0.02,
            vec3(r * 1.2, r * 0.7, r),
            k as f32 * 2.3,
            7,
            WHITE,
        );
    }
    // A crystal standing in the water.
    crystal(&mut p.crystal, c + vec3(0.3, -0.05, 0.25), vec3(-0.2, 1.0, 0.1), 0.42, 0.05, CYAN);
    crystal(&mut p.crystal, c + vec3(0.42, -0.05, 0.12), vec3(0.4, 1.0, -0.2), 0.26, 0.035, CYAN);
}

/// The miners' stores: crates of blasting sticks, barrels, rope, tools,
/// a helmet with its lamp, and a ladder against the wall.
fn stores(p: &mut Parts, d: Detail) {
    // By the gallery, in the corner of the left wall: crates, one open
    // with its sticks showing, and a helmet on another.
    crate_box(p, vec3(-4.65, 0.0, 3.05), vec3(0.8, 0.5, 0.56), PI + 0.25);
    crate_box(p, vec3(-4.62, 0.5, 3.08), vec3(0.62, 0.4, 0.46), PI - 0.1);
    let open = vec3(-3.95, 0.0, 2.7);
    let turn = Quat::from_rotation_y(0.6);
    for (o, size) in [
        (vec3(0.0, 0.02, 0.0), vec3(0.62, 0.04, 0.42)),
        (vec3(0.0, 0.17, 0.2), vec3(0.62, 0.34, 0.03)),
        (vec3(0.0, 0.17, -0.2), vec3(0.62, 0.34, 0.03)),
        (vec3(0.3, 0.17, 0.0), vec3(0.03, 0.34, 0.42)),
        (vec3(-0.3, 0.17, 0.0), vec3(0.03, 0.34, 0.42)),
    ] {
        p.timber.cuboid(open + turn * o, size, 0.6, shade(TIMBER, 0.9), 1.6);
    }
    board(
        &mut p.marks,
        open + turn * vec3(0.0, 0.17, 0.217),
        turn * Vec3::X,
        Vec3::Y,
        0.3,
        0.3,
        WHITE,
    );
    let sticks = if d.medium { 7 } else { 4 };
    for k in 0..sticks {
        let x = -0.24 + 0.48 * k as f32 / (sticks - 1) as f32;
        let (a, b) = (open + turn * vec3(x, 0.3, -0.17), open + turn * vec3(x, 0.33, 0.17));
        tube(&mut p.plain, a, b, 0.03, 6, rgb(170, 44, 34));
        disc_facing(&mut p.plain, b, (b - a).normalize(), 0.03, 6, rgb(150, 120, 90));
        if d.high {
            pipe(
                &mut p.plain,
                &[b, b + turn * vec3(0.01, 0.05, 0.05), b + turn * vec3(0.03, 0.02, 0.1)],
                0.004,
                3,
                rgb(60, 54, 48),
            );
        }
    }
    // The helmet: a crown, a brim and a lamp on its front.
    let hat = vec3(-4.6, 0.9, 3.1);
    let crown: Vec<(f32, f32)> = (0..=5)
        .map(|k| {
            ((k as f32 / 5.0 * FRAC_PI_2).sin() * 0.13, (k as f32 / 5.0 * FRAC_PI_2).cos() * 0.13)
        })
        .collect();
    p.iron.lathe(hat, &crown, d.segs(14), rgb(150, 120, 50));
    p.iron.lathe(hat, &[(0.0, 0.18), (0.012, 0.13)], d.segs(14), rgb(130, 104, 44));
    let lamp = hat + vec3(0.1, 0.07, -0.07);
    let aim = vec3(1.0, 0.1, -0.7).normalize();
    turned(&mut p.iron, lamp, aim, &[(0.0, 0.02), (0.03, 0.035)], 8, rgb(190, 170, 110));
    disc_facing(&mut p.glow, lamp + aim * 0.028, aim, 0.03, 8, rgb(255, 236, 170));
    p.halos.push((lamp + aim * 0.05, 0.14, Color::new(1.0, 0.8, 0.45, 0.5)));

    // Along the front wall: barrels, a coil of rope, the ladder, tools.
    barrel(p, vec3(-1.45, 0.0, 3.3), d.segs(16));
    barrel(p, vec3(-0.85, 0.0, 3.38), d.segs(16));
    if d.medium {
        // A third lies on its side.
        let mut lying = Parts::default();
        barrel(&mut lying, Vec3::ZERO, d.segs(16));
        let m = Mat4::from_translation(vec3(-1.5, 0.33, 2.62))
            * Mat4::from_rotation_y(0.3)
            * Mat4::from_rotation_z(FRAC_PI_2);
        placed(&mut p.plain, lying.plain, m);
        placed(&mut p.iron, lying.iron, m);
    }
    let rope = rgb(176, 146, 96);
    let coil = vec3(-0.85, 0.84, 3.38);
    for k in 0..4 {
        ring(
            &mut p.plain,
            coil + Vec3::Y * (0.02 + k as f32 * 0.036),
            Vec3::Y,
            0.2 - (k % 2) as f32 * 0.015,
            0.02,
            d.segs(14),
            shade(rope, 0.9 + 0.1 * (k % 2) as f32),
        );
    }
    // The ladder, its head against the rock.
    let (foot, head) = (vec3(0.35, 0.0, 2.75), vec3(0.35, 2.75, 3.55));
    for sx in [-1.0f32, 1.0] {
        baulk(
            &mut p.timber,
            foot + Vec3::X * sx * 0.24,
            head + Vec3::X * sx * 0.24,
            (0.06, 0.08),
            TIMBER,
        );
    }
    let rungs = if d.medium { 8 } else { 5 };
    for k in 0..rungs {
        let c = foot.lerp(head, (k as f32 + 0.7) / (rungs as f32 + 0.4));
        tube(&mut p.plain, c - Vec3::X * 0.24, c + Vec3::X * 0.24, 0.02, 5, rgb(150, 110, 66));
    }
    pickaxe(p, vec3(1.15, 0.0, 3.1), vec3(1.2, 0.95, 3.55), Vec3::X);
    shovel(p, vec3(1.7, 0.0, 3.2), vec3(1.62, 1.3, 3.58), Vec3::X);
    if d.medium {
        pickaxe(p, vec3(0.0, 0.0, -3.3), vec3(-0.12, 0.92, -3.62), Vec3::X);
        // A wheel-less trough of ore by the buffer, and loose nuggets.
        for k in 0..5 {
            let c = vec3(3.55 + rnd(k, 71) * 0.7, 0.04, -3.3 + rnd(k, 72) * 0.5);
            if k % 2 == 0 {
                boulder(&mut p.gold, c, Vec3::splat(0.06 + rnd(k, 73) * 0.03), k as f32, 6, NUGGET);
            } else {
                boulder(&mut p.rock, c, vec3(0.16, 0.1, 0.13), k as f32, 7, WHITE);
            }
        }
    }
    // Rubble along the foot of the walls.
    let lumps = if d.high {
        26
    } else if d.medium {
        16
    } else {
        8
    };
    for k in 0..lumps {
        let t = k as f32 / lumps as f32;
        let (x, z) = if k % 2 == 0 {
            (-HX + 0.5 + t * (2.0 * HX - 1.0), if k % 4 == 0 { -HZ + 0.4 } else { HZ - 0.4 })
        } else {
            (if k % 4 == 1 { -HX + 0.42 } else { HX - 0.42 }, -HZ + 0.5 + t * (2.0 * HZ - 1.0))
        };
        // Not on the track, nor before the openings.
        let blocked = (x < -HX + 1.0 && z < -1.7 && z > -3.7)
            || (z > HZ - 1.0 && x > -3.8 && x < -1.8)
            || (x > HX - 1.0 && z > -1.2 && z < 1.0);
        if blocked {
            continue;
        }
        let r = 0.14 + rnd(k, 81) * 0.16;
        boulder(
            &mut p.rock,
            vec3(x, r * 0.3, z),
            vec3(r * 1.3, r * 0.8, r),
            k as f32 * 1.9,
            7,
            WHITE,
        );
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: a baulk of timber hung on chains, and under
/// it three miners' lamps, each a flame in a glass under a tin hood.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High {
        28
    } else if quality == Quality::Medium {
        20
    } else {
        14
    };
    let mut wood = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let beam_y = LAMP_Y + 0.5;
    let half = reach + 0.34;
    baulk(
        &mut wood,
        vec3(-half, beam_y, 0.0),
        vec3(half, beam_y, 0.0),
        (0.13, 0.13),
        rgb(150, 108, 66),
    );
    let dark = rgb(52, 46, 42);
    let tin = rgb(104, 92, 80);
    // Iron straps round the beam, and the chains up to the roof.
    for sx in [-1.0f32, 1.0] {
        let x = sx * (half - 0.14);
        iron.cuboid(vec3(x, beam_y, 0.0), vec3(0.05, 0.142, 0.142), 0.0, dark, 1.0);
        let links = if quality >= Quality::Medium { 9 } else { 4 };
        let top = HEIGHT + 0.25;
        for k in 0..links {
            let (y0, y1) = (
                beam_y + 0.07 + (top - beam_y - 0.07) * k as f32 / links as f32,
                beam_y + 0.07 + (top - beam_y - 0.07) * (k + 1) as f32 / links as f32,
            );
            let turn = if k % 2 == 0 { Vec3::X } else { Vec3::Z };
            let (c, r) = (vec3(x, (y0 + y1) / 2.0, 0.0), (y1 - y0) * 0.58);
            let side = Vec3::Y.cross(turn);
            let pts: Vec<Vec3> = (0..=8)
                .map(|j| {
                    let a = j as f32 / 8.0 * TAU;
                    c + Vec3::Y * a.cos() * r + side * a.sin() * r * 0.45
                })
                .collect();
            pipe(&mut iron, &pts, 0.008, 4, dark);
        }
    }
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // The hood: a cone of tin with a rolled rim and a vented chimney.
        iron.lathe(
            at,
            &[
                (0.0, 0.165),
                (0.008, 0.168),
                (0.016, 0.162),
                (0.07, 0.1),
                (0.11, 0.05),
                (0.15, 0.04),
                (0.16, 0.06),
                (0.175, 0.06),
                (0.2, 0.02),
                (0.21, 0.0),
            ],
            segs,
            tin,
        );
        // Inside it: bright tin, the glass and the flame.
        glow.lathe(
            at + Vec3::Y * 0.004,
            &[(0.1, 0.05), (0.064, 0.1), (0.012, 0.156)],
            segs,
            rgb(255, 206, 130),
        );
        glow.lathe(
            at + Vec3::Y * 0.01,
            &[(0.0, 0.03), (0.02, 0.046), (0.07, 0.046), (0.095, 0.03)],
            segs / 2,
            rgb(255, 232, 170),
        );
        iron.lathe(
            at - Vec3::Y * 0.03,
            &[(0.0, 0.0), (0.0, 0.036), (0.035, 0.04), (0.04, 0.03)],
            segs / 2,
            dark,
        );
        // A wire guard, and the hook to the beam.
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.6;
            let dir = vec3(a.cos(), 0.0, a.sin());
            tube(
                &mut iron,
                at + dir * 0.16 + Vec3::Y * 0.01,
                at + dir * 0.04 - Vec3::Y * 0.02,
                0.003,
                3,
                dark,
            );
        }
        let hook: Vec<Vec3> = (0..=6)
            .map(|k| {
                let a = k as f32 / 6.0 * PI;
                at + vec3(0.0, 0.21 + 0.05 * a.sin() * 1.4, 0.0) + Vec3::Z * (a.cos() * 0.03)
            })
            .collect();
        pipe(&mut iron, &hook, 0.005, 4, dark);
        tube(&mut iron, at + Vec3::Y * 0.27, vec3(x, beam_y - 0.065, 0.0), 0.005, 4, dark);
    }
    let timber_tex = kit.texture(timber_px(), true);
    kit.add(wood, Some(timber_tex), Surface::lit(0.1, 10.0, 0.0, 0.0), Layer::Lamp);
    kit.add(iron, None, Surface::lit(0.5, 30.0, 0.1, 0.15), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The picture in the shop ---------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    let (x0, y0, w, h) = (wall.x, wall.y, wall.w, wall.h);
    let base = y0 + h;
    // The rock, in beds that dip, darker under the roof.
    gradient(wall, rgb(30, 27, 30), rgb(74, 64, 58), 6);
    for k in 0..7 {
        let y = y0 + h * (k as f32 + 0.3) / 7.0;
        draw_line(x0, y, x0 + w, y + h * 0.12, 1.0, rgba(20, 18, 18, 0.45));
    }
    for k in 0..9 {
        let x = x0 + w * (k as f32 + 0.5) / 9.0;
        let y = y0 + h * (0.2 + 0.6 * ((k * 5) % 7) as f32 / 7.0);
        draw_ellipse(x, y, w * 0.05, h * 0.05, rgba(96, 84, 74, 0.35));
    }
    // The tunnel mouth, its light far inside, the rails coming out of it.
    let (tx, tw, ty) = (x0 + w * 0.2, w * 0.2, y0 + h * 0.34);
    draw_rectangle(tx - tw / 2.0, ty, tw, base - ty, rgb(8, 7, 8));
    draw_ellipse(tx, ty, tw / 2.0, h * 0.07, rgb(8, 7, 8));
    draw_circle(tx, ty + h * 0.34, h * 0.14, rgba(255, 150, 60, 0.14));
    draw_circle(tx, ty + h * 0.34, 1.6, rgb(255, 210, 130));
    draw_line(tx - tw * 0.1, ty + h * 0.5, tx - tw * 0.3, base, 1.0, rgb(120, 104, 96));
    draw_line(tx + tw * 0.1, ty + h * 0.5, tx + tw * 0.3, base, 1.0, rgb(120, 104, 96));
    // Its frame of timber.
    let wood = rgb(140, 100, 60);
    for sx in [-1.0f32, 1.0] {
        draw_rectangle(tx + sx * tw / 2.0 - 2.0, ty - h * 0.02, 4.0, base - ty + h * 0.02, wood);
    }
    draw_rectangle(tx - tw / 2.0 - 5.0, ty - h * 0.07, tw + 10.0, 4.5, rgb(160, 116, 70));
    // A vein of gold across the rock.
    let vein =
        [vec2(0.36, 0.72), vec2(0.46, 0.5), vec2(0.56, 0.44), vec2(0.66, 0.26), vec2(0.8, 0.2)];
    for k in 0..vein.len() - 1 {
        let (a, b) = (vein[k], vein[k + 1]);
        draw_line(x0 + w * a.x, y0 + h * a.y, x0 + w * b.x, y0 + h * b.y, 2.2, rgb(214, 160, 50));
        draw_line(
            x0 + w * a.x,
            y0 + h * a.y - 0.6,
            x0 + w * b.x,
            y0 + h * b.y - 0.6,
            0.8,
            rgb(255, 226, 130),
        );
    }
    draw_line(x0 + w * 0.56, y0 + h * 0.44, x0 + w * 0.62, y0 + h * 0.62, 1.4, rgb(214, 160, 50));
    // Crystals: violet on the right, cyan beside them, amber low down.
    let spike = |cx: f32, by: f32, lean: f32, tall: f32, wide: f32, c: Color, light: Color| {
        let tip = vec2(cx + lean * tall, by - tall);
        draw_triangle(vec2(cx - wide, by), vec2(cx, by), tip, c);
        draw_triangle(vec2(cx, by), vec2(cx + wide, by), tip, light);
    };
    let (cx, cy) = (x0 + w * 0.84, base);
    draw_circle(cx, cy - h * 0.2, h * 0.34, rgba(150, 90, 255, 0.13));
    for (dx, lean, tall, wide) in [
        (-0.07, -0.35, 0.3, 0.022),
        (0.0, 0.05, 0.46, 0.03),
        (0.06, 0.3, 0.34, 0.024),
        (-0.03, -0.12, 0.22, 0.018),
        (0.1, 0.5, 0.2, 0.018),
    ] {
        spike(cx + w * dx, cy, lean, h * tall, w * wide, rgb(120, 70, 220), rgb(190, 150, 255));
    }
    let cx = x0 + w * 0.58;
    draw_circle(cx, cy - h * 0.1, h * 0.2, rgba(60, 200, 255, 0.12));
    for (dx, lean, tall, wide) in
        [(-0.03, -0.3, 0.18, 0.016), (0.0, 0.1, 0.27, 0.02), (0.035, 0.4, 0.16, 0.015)]
    {
        spike(cx + w * dx, cy, lean, h * tall, w * wide, rgb(40, 150, 200), rgb(150, 236, 255));
    }
    // A lantern on a post.
    let px = x0 + w * 0.335;
    draw_rectangle(px - 2.0, y0, 4.0, h, rgb(120, 86, 52));
    draw_rectangle(x0, y0, w, 4.0, rgb(140, 100, 60));
    let (lx, ly) = (px + 7.0, y0 + h * 0.3);
    draw_line(px, ly - 6.0, lx, ly - 6.0, 1.0, rgb(30, 28, 27));
    draw_circle(lx, ly, h * 0.2, rgba(255, 150, 60, 0.13));
    draw_circle(lx, ly, h * 0.1, rgba(255, 170, 80, 0.18));
    draw_rectangle(lx - 2.0, ly - 4.0, 4.0, 6.0, rgb(255, 206, 120));
    draw_rectangle(lx - 2.5, ly - 5.5, 5.0, 1.5, rgb(60, 40, 30));
    draw_rectangle(lx - 2.5, ly + 2.0, 5.0, 1.5, rgb(60, 40, 30));

    // The floor of earth, the track across it and the cart of ore.
    gradient(floor, rgb(66, 54, 44), rgb(30, 25, 22), 4);
    let ry = floor.y + floor.h * 0.2;
    for k in 0..12 {
        let x = floor.x + floor.w * (k as f32 + 0.5) / 12.0;
        draw_line(x - 1.5, ry - 2.5, x + 1.5, ry + 3.5, 1.6, rgb(90, 64, 40));
    }
    draw_line(floor.x, ry - 1.5, floor.x + floor.w, ry - 1.5, 1.0, rgb(130, 114, 106));
    draw_line(floor.x, ry + 2.5, floor.x + floor.w, ry + 2.5, 1.0, rgb(130, 114, 106));
    let (kx, kw) = (floor.x + floor.w * 0.13, floor.w * 0.15);
    quad(
        vec2(kx - kw * 0.5, ry - floor.h * 0.62),
        vec2(kx + kw * 0.5, ry - floor.h * 0.62),
        vec2(kx + kw * 0.36, ry - floor.h * 0.1),
        vec2(kx - kw * 0.36, ry - floor.h * 0.1),
        rgb(98, 58, 40),
    );
    draw_ellipse(kx, ry - floor.h * 0.64, kw * 0.44, floor.h * 0.16, rgb(84, 76, 70));
    draw_circle(kx - kw * 0.15, ry - floor.h * 0.72, 1.8, rgb(240, 190, 70));
    draw_circle(kx + kw * 0.18, ry - floor.h * 0.68, 1.5, rgb(240, 190, 70));
    for sx in [-1.0f32, 1.0] {
        draw_circle(kx + sx * kw * 0.26, ry, 2.6, rgb(40, 36, 34));
    }
    // The lamp over the table: a beam and three hooded lanterns.
    let ly = wall.y + wall.h * 0.3;
    draw_rectangle(table_c.x - table_w * 0.33, ly - 9.0, table_w * 0.66, 3.0, rgb(140, 100, 60));
    for sx in [-1.0f32, 1.0] {
        draw_line(
            table_c.x + sx * table_w * 0.28,
            wall.y,
            table_c.x + sx * table_w * 0.28,
            ly - 9.0,
            1.0,
            rgb(30, 28, 27),
        );
    }
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        draw_line(x, ly - 6.0, x, ly - 3.0, 1.0, rgb(30, 28, 27));
        draw_triangle(
            vec2(x, ly - 5.0),
            vec2(x - table_w * 0.07, ly),
            vec2(x + table_w * 0.07, ly),
            rgb(96, 84, 74),
        );
        draw_ellipse(x, ly + 0.8, table_w * 0.05, 1.4, rgb(255, 214, 140));
    }
    quad(
        vec2(table_c.x - table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.36, table_c.y + floor.h * 0.2),
        vec2(table_c.x - table_w * 0.36, table_c.y + floor.h * 0.2),
        rgba(255, 170, 80, 0.07),
    );
}
