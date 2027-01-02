//! Castle keep: the great hall of a castle: stone walls, banners, torches, stained glass, suits of armour.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::{
    Lighting, Wall, add_glow, cell, cushion, floor_and_ceiling, lamp_xs, light, pool, rgb, rug,
    shaft, table_lights, walls,
};
use crate::living::Fire;
use crate::more_halls::{both, fire, hoop_facing, wall_box, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, hoop, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.5;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.10, 0.075, 0.07)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.82, 0.55, 1.0))
}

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

/// A triangle facing `n`, with texture coordinates in metres × `uv` on the
/// plane spanned by `right` and +Y.
fn tri(mb: &mut MeshBuilder, p: [Vec3; 3], n: Vec3, right: Vec3, color: Color, uv: f32) {
    let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
    let p = if flip { [p[0], p[2], p[1]] } else { p };
    let i = p.map(|q| mb.push(q, vec2(q.dot(right), -q.y) * uv, n, color));
    mb.indices.extend_from_slice(&i);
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

/// A turned shape flattened front to back by `depth` (a breastplate, a
/// skirt of plates).
fn lathe_flat(
    mb: &mut MeshBuilder,
    at: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
    depth: f32,
) {
    let first = mb.len();
    mb.lathe(at, profile, segs, color);
    for v in &mut mb.vertices[first..] {
        v.position.z = at.z + (v.position.z - at.z) * depth;
        let n = vec3(v.normal.x, v.normal.y, v.normal.z / depth).normalize_or_zero();
        v.normal = n.extend(0.0);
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

/// A flame: a bright drop inside a deeper one, `h` tall.
fn flame(mb: &mut MeshBuilder, at: Vec3, h: f32, segs: u32) {
    let (first, from) = (mb.len(), mb.indices.len());
    mb.lathe(
        at,
        &[
            (0.0, 0.0),
            (0.1 * h, 0.17 * h),
            (0.3 * h, 0.22 * h),
            (0.6 * h, 0.12 * h),
            (0.82 * h, 0.045 * h),
            (h, 0.0),
        ],
        segs,
        WHITE,
    );
    // Pale at the wick, deep orange at the tip.
    for v in &mut mb.vertices[first..] {
        let t = ((v.position.y - at.y) / h).clamp(0.0, 1.0);
        let c = vec3(1.0, 0.93, 0.6).lerp(vec3(1.0, 0.42, 0.1), tx::smooth(0.05, 0.85, t));
        v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
    }
    mb.burns(from, Fire::torch(at, h * 1.25, h * 0.4));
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

// --- Openings with pointed arches ------------------------------------------------

/// An opening with a pointed arch in a wall: a window or a door.
struct Opening {
    /// Its middle along the wall.
    c: f32,
    w: f32,
    sill: f32,
    /// Where the arch springs from.
    spring: f32,
}

impl Opening {
    /// The top of the arch (an equilateral one: each side is struck from
    /// the foot of the other).
    fn apex(&self) -> f32 {
        self.spring + self.w * 0.866
    }

    fn hole(&self) -> (f32, f32, f32, f32) {
        (self.c - self.w / 2.0, self.c + self.w / 2.0, self.sill, self.apex())
    }

    /// The outline (along, up) from the left foot over the arch to the
    /// right foot, `n` steps to each side of the arch.
    fn outline(&self, n: usize) -> Vec<Vec2> {
        let h = self.w / 2.0;
        let mut pts = vec![vec2(self.c - h, self.sill)];
        for k in 0..=n {
            let a = std::f32::consts::PI * (1.0 - k as f32 / n as f32 / 3.0);
            pts.push(vec2(self.c + h + self.w * a.cos(), self.spring + self.w * a.sin()));
        }
        for k in (0..n).rev() {
            let a = std::f32::consts::PI * (1.0 - k as f32 / n as f32 / 3.0);
            pts.push(vec2(self.c - h - self.w * a.cos(), self.spring + self.w * a.sin()));
        }
        pts.push(vec2(self.c + h, self.sill));
        pts
    }
}

/// The stonework of an opening cut square in the wall `w`: the spandrels
/// that make its arch, the reveal `depth` deep and a moulding round it.
/// Returns its outline.
fn opening(stone: &mut MeshBuilder, w: &Wall, o: &Opening, depth: f32, n: usize) -> Vec<Vec2> {
    let pts = o.outline(n);
    let (a, b, _, apex) = o.hole();
    let at = |p: Vec2, out: f32| wp(w, p.x, p.y, out);
    let grey = rgb(226, 222, 216);
    let pale = rgb(255, 250, 240);
    // The spandrels, a hair proud of the wall so no crack shows.
    let top = n + 1;
    for (corner, range) in
        [(vec2(a - 0.01, apex + 0.01), 1..top), (vec2(b + 0.01, apex + 0.01), top..2 * n + 1)]
    {
        for k in range {
            tri(
                stone,
                [at(corner, 0.002), at(pts[k], 0.002), at(pts[k + 1], 0.002)],
                w.inward,
                w.along,
                grey,
                UV_WALL,
            );
        }
    }
    // The reveal and the moulding: a band round the opening.
    let mid = vec2(o.c, (o.sill + o.spring) / 2.0 + o.w * 0.3);
    let normal = |k: usize| {
        let t = pts[(k + 1).min(pts.len() - 1)] - pts[k.saturating_sub(1)];
        let nn = vec2(-t.y, t.x).normalize_or_zero();
        if nn.dot(pts[k] - mid) < 0.0 { -nn } else { nn }
    };
    const BAND: f32 = 0.1;
    const PROUD: f32 = 0.04;
    for k in 0..pts.len() - 1 {
        let (p, q) = (pts[k], pts[k + 1]);
        let (np, nq) = (normal(k), normal(k + 1));
        let inside = (mid - (p + q) / 2.0).extend(0.0);
        let inside = w.along * inside.x + Vec3::Y * inside.y;
        face(
            stone,
            [at(p, PROUD), at(q, PROUD), at(q, -depth), at(p, -depth)],
            inside,
            grey,
            UV_WALL,
        );
        let (po, qo) = (p + np * BAND, q + nq * BAND);
        face(
            stone,
            [at(p, PROUD), at(q, PROUD), at(qo, PROUD), at(po, PROUD)],
            w.inward,
            pale,
            UV_WALL,
        );
        face(
            stone,
            [at(po, PROUD), at(qo, PROUD), at(qo, 0.0), at(po, 0.0)],
            -inside,
            pale,
            UV_WALL,
        );
    }
    pts
}

/// What fills an opening (glass, a door): its outline as a fan, `depth`
/// behind the wall's face, with the part of a texture from `uv0` (top
/// left) to `uv1`.
fn fill(
    mb: &mut MeshBuilder,
    w: &Wall,
    o: &Opening,
    pts: &[Vec2],
    depth: f32,
    uv0: Vec2,
    uv1: Vec2,
) {
    let (a, b, lo, hi) = o.hole();
    let put = |mb: &mut MeshBuilder, p: Vec2| {
        let t = vec2((p.x - a) / (b - a), (hi - p.y) / (hi - lo));
        mb.push(wp(w, p.x, p.y, -depth), uv0 + (uv1 - uv0) * t, w.inward, WHITE)
    };
    let first = put(mb, vec2(o.c, o.sill));
    let mut prev = put(mb, pts[0]);
    for p in &pts[1..] {
        let cur = put(mb, *p);
        mb.indices.extend_from_slice(&[first, cur, prev]);
        prev = cur;
    }
}

// --- Textures ------------------------------------------------------------------

/// How many times a metre the stone texture repeats on the walls.
const UV_WALL: f32 = 1.0 / 1.4;

/// Dressed stone: courses of grey blocks of uneven length, tooled faces,
/// pale mortar, the odd warmer block.
fn ashlar() -> Pixels {
    image(256, |u, v| {
        let r = ((v * 4.0).floor() as i32).rem_euclid(4);
        let y = v * 4.0 - (v * 4.0).floor();
        let n = [2.0, 3.0, 2.0, 3.0][r as usize];
        let xs = (u + hash(r, 7, 301)).fract() * n;
        let (b, x) = (xs.floor() as i32, xs.fract());
        let id = r * 5 + b;
        let d = (x.min(1.0 - x) / n).min(y.min(1.0 - y) / 4.0);
        let mut c = tx::mix([0.60, 0.59, 0.57], [0.43, 0.43, 0.45], hash(id, 1, 303));
        c = tx::mix(c, [0.60, 0.53, 0.43], hash(id, 2, 303) * 0.35);
        let rough = fbm(u * 16.0, v * 16.0, 16, 305, 4);
        let tooling = noise((u + v) * 64.0, (u - v) * 8.0, 8, 307) - 0.5;
        let stain = fbm(u * 3.0, v * 3.0, 3, 309, 3);
        let mut k = (0.72 + rough * 0.42 + tooling * 0.1) * (0.82 + stain * 0.36);
        // Each block's edges are worn round: dark into the joint, a light
        // arris on top.
        k *= 0.72 + 0.28 * tx::smooth(0.006, 0.03, d);
        if y < 0.1 && d > 0.008 {
            k *= 1.0 + 0.12 * (1.0 - y / 0.1);
        }
        let mut c = c.map(|x| x * k);
        if d < 0.008 {
            let t = noise(u * 100.0, v * 100.0, 100, 311);
            c = tx::mix([0.34, 0.33, 0.31], [0.22, 0.21, 0.2], t);
        }
        tx::to8(c)
    })
}

/// Flagstones: big worn slabs of grey and buff stone in courses, dark
/// joints, a few cracks.
fn flagstones(size: u16) -> Pixels {
    image(size, |u, v| {
        let r = ((v * 3.0).floor() as i32).rem_euclid(3);
        let y = v * 3.0 - (v * 3.0).floor();
        let n = [2.0, 3.0, 2.0][r as usize];
        let xs = (u + hash(r, 3, 321) * 0.8).fract() * n;
        let (b, x) = (xs.floor() as i32, xs.fract());
        let id = r * 7 + b;
        let d = (x.min(1.0 - x) / n).min(y.min(1.0 - y) / 3.0);
        let mut c = tx::mix([0.50, 0.48, 0.45], [0.33, 0.33, 0.35], hash(id, 1, 323));
        c = tx::mix(c, [0.52, 0.44, 0.33], hash(id, 2, 323) * 0.4);
        let rough = fbm(u * 12.0, v * 12.0, 12, 325, 4);
        let worn = fbm(u * 4.0, v * 4.0, 4, 327, 3);
        let pits = noise(u * 70.0, v * 70.0, 70, 329);
        let mut k = 0.7 + rough * 0.35 + worn * 0.25;
        if pits > 0.82 {
            k *= 0.86;
        }
        // A crack wandering across some slabs.
        if hash(id, 4, 323) > 0.6 {
            let wander = noise(y * 5.0 + id as f32, 0.5, 64, 331) * 0.3 + 0.35;
            if (x - wander - (y - 0.5) * 0.25).abs() < 0.012 {
                k *= 0.6;
            }
        }
        k *= 0.7 + 0.3 * tx::smooth(0.004, 0.022, d);
        let mut c = c.map(|x| x * k);
        if d < 0.006 {
            c = [0.13, 0.12, 0.11];
        }
        tx::to8(c)
    })
}

/// The ceiling's oak boards, dark with age, running along the hall.
fn boards() -> Pixels {
    image(256, |u, v| {
        let k = (v * 6.0).floor();
        let y = v * 6.0 - k;
        let tone = (hash(k as i32, 1, 341) - 0.5) * 0.3;
        let grain = fbm(u * 2.0, y * 3.0 + k, 2, 343, 4) - 0.5;
        let streak = noise(u * 4.0, y * 14.0 + k * 5.0, 256, 345) - 0.5;
        let knot = {
            let (kx, ky) = (hash(k as i32, 2, 341), 0.3 + hash(k as i32, 3, 341) * 0.4);
            let d = ((u - kx) * 6.0).hypot(y - ky);
            tx::smooth(0.16, 0.04, d) * (hash(k as i32, 4, 341) > 0.5) as u8 as f32
        };
        let mut t = 0.35 + tone + grain * 0.5 + streak * 0.25 + knot * 0.5;
        if !(0.03..=0.97).contains(&y) {
            t = 1.3;
        }
        textures::lerp3([0.46, 0.31, 0.18], [0.14, 0.08, 0.04], t)
    })
}

/// The width of a stained glass window, its height from the sill to where
/// the arch springs, and the depth of its reveal.
const GLASS_W: f32 = 1.1;
const GLASS_SILL: f32 = 0.85;
const GLASS_SPRING: f32 = 1.9;
const REVEAL: f32 = 0.24;

/// A stained glass window at (`x` across from its middle, `y` up from its
/// sill), in metres: a border of ruby and gold, two lights of pale
/// quarries with a shield each under a band of colour, a rose in the
/// head, all in black leads. `k`: which of the two designs.
fn stained(x: f32, y: f32, k: u32) -> [f32; 3] {
    const LEAD: [f32; 3] = [0.03, 0.03, 0.035];
    let ruby = [0.86, 0.09, 0.10];
    let cobalt = [0.10, 0.22, 0.86];
    let emerald = [0.08, 0.62, 0.30];
    let gold = [1.0, 0.74, 0.16];
    let violet = [0.52, 0.18, 0.72];
    let (w, spring) = (GLASS_W, GLASS_SPRING - GLASS_SILL);
    let ax = x.abs();
    // How far inside the opening's edge.
    let edge =
        if y < spring { (w / 2.0 - ax).min(y) } else { w - (ax + w / 2.0).hypot(y - spring) };
    if edge < 0.012 {
        return LEAD;
    }
    // Hand-made glass: every piece its own depth of colour, streaks.
    let piece = |c: [f32; 3], id: i32| {
        let tone = 0.72 + hash(id, k as i32, 351) * 0.4;
        let streak = noise(x * 40.0, y * 9.0, 64, 353 + k) * 0.18;
        c.map(|v| (v * (tone + streak)).min(1.0))
    };
    if edge < 0.085 {
        // The border: blocks of ruby and gold (design 0), cobalt and gold.
        if edge > 0.073 {
            return LEAD;
        }
        let t = y / 0.11;
        if t.fract() < 0.09 {
            return LEAD;
        }
        let c = if t as i32 % 2 == 0 {
            gold
        } else if k == 0 {
            ruby
        } else {
            cobalt
        };
        return piece(c, t as i32 + if x < 0.0 { 40 } else { 0 });
    }
    // The rose in the head: petals round a gold eye.
    let rose = vec2(0.0, spring + 0.33);
    let (dx, dy) = (x - rose.x, y - rose.y);
    let (rr, ra) = (dx.hypot(dy), dy.atan2(dx));
    if rr < 0.24 {
        if rr > 0.225 {
            return LEAD;
        }
        if rr < 0.05 {
            return if rr > 0.042 { LEAD } else { piece(gold, 90) };
        }
        let petals = 6.0;
        let lobe = ((ra / std::f32::consts::TAU * petals).fract() + 1.0).fract();
        let across = (lobe - 0.5).abs() * 2.0;
        let reach = 0.2 * (1.0 - across * across * 0.75);
        if (rr - reach).abs() < 0.008 || across > 0.955 && rr < reach {
            return LEAD;
        }
        let n = (ra / std::f32::consts::TAU * petals).floor() as i32;
        return if rr < reach {
            piece(
                if (n + 60) % 2 == 0 {
                    [ruby, violet][k as usize]
                } else {
                    [cobalt, emerald][k as usize]
                },
                91 + n,
            )
        } else {
            piece([emerald, cobalt][k as usize], 100 + n)
        };
    }
    // The two lights, each with its own pointed head, a mullion between.
    let (lw, lc, ls) = (0.215, 0.26, spring - 0.12);
    let lx = ax - lc;
    let inside = if y < ls { lw - lx.abs() } else { 2.0 * lw - (lx.abs() + lw).hypot(y - ls) };
    if inside < 0.0 {
        // The tracery between the lights and the rose: small eyes of
        // deep glass in the stone.
        let eye = (ax - 0.36).hypot(y - spring - 0.2);
        if eye < 0.05 {
            return piece([cobalt, ruby][k as usize], 110);
        }
        return [0.07, 0.065, 0.06];
    }
    if inside < 0.012 {
        return LEAD;
    }
    let side = if x < 0.0 { 0 } else { 1 };
    // A band of colour across the foot and under the head of each light.
    for (at, id) in [(0.16, 0), (ls - 0.02, 1)] {
        let t = y - at;
        if t.abs() < 0.055 {
            if t.abs() > 0.045 || ((lx + 1.0) / 0.072).fract() < 0.12 {
                return LEAD;
            }
            let n = ((lx + 1.0) / 0.072) as i32;
            let c = [[cobalt, gold, ruby], [violet, gold, emerald]][k as usize][(n % 3) as usize];
            return piece(c, 120 + n + id * 10 + side * 20);
        }
    }
    // The shield in the middle of each light, with a plain charge.
    let (sx, sy) = (lx, y - 0.62);
    let half = if sy > 0.0 { 0.125 } else { 0.125 * (1.0 - (sy / 0.2).powi(2)).max(0.0).sqrt() };
    if sy < 0.14 && sy > -0.2 && sx.abs() < half {
        if sy > 0.128 || half - sx.abs() < 0.012 {
            return LEAD;
        }
        let (field, charge) = match (k, side) {
            (0, 0) => (ruby, gold),
            (0, 1) => (cobalt, [0.95, 0.95, 0.9]),
            (1, 0) => (emerald, gold),
            _ => (violet, gold),
        };
        let on = match (k, side) {
            // A chevron, a roundel, a pale, a saltire.
            (0, 0) => (sy + 0.02 + sx.abs() * 0.9 - 0.07).abs() < 0.028,
            (0, 1) => sx.hypot(sy + 0.02) < 0.055,
            (1, 0) => sx.abs() < 0.03,
            _ => (sx.abs() - (sy + 0.03).abs()).abs() < 0.026,
        };
        return piece(if on { charge } else { field }, 140 + side + on as i32 * 2);
    }
    // Quarries: diamonds of pale glass in a lattice of leads.
    let (qa, qb) = ((x * 1.25 + y) / 0.105 + 20.0, (x * 1.25 - y) / 0.105 + 40.0);
    if qa.fract() < 0.075 || qb.fract() < 0.075 {
        return LEAD;
    }
    let id = qa as i32 * 31 + qb as i32;
    let pale = [
        [[0.72, 0.86, 0.95], [0.86, 0.92, 0.80], [0.95, 0.88, 0.66]],
        [[0.80, 0.95, 0.84], [0.95, 0.82, 0.84], [0.95, 0.92, 0.70]],
    ][k as usize][(hash(id, 5, 355) * 3.0) as usize % 3];
    piece(pale, id)
}

/// The two stained glass windows side by side.
fn glass_atlas() -> Pixels {
    let rise = GLASS_W * 0.866;
    let tall = GLASS_SPRING - GLASS_SILL + rise;
    tx::image_wh_smooth(512, 512, move |u, v| {
        let k = (u * 2.0) as u32;
        let x = ((u * 2.0).fract() - 0.5) * GLASS_W;
        let c = stained(x, (1.0 - v) * tall, k.min(1));
        // Brighter in the middle, where the sky is behind it.
        let glow = 0.82 + 0.3 * (1.0 - (x / GLASS_W * 2.0).powi(2)) * (1.0 - (v - 0.45).abs());
        tx::to8(c.map(|c| c * glow))
    })
}

/// Four hanging banners side by side, each with its colours and a plain
/// device of its own.
fn banners() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let k = ((u * 4.0) as i32).min(3);
        // Metres across from the middle and down from the rod.
        let (x, y) = (((u * 4.0).fract() - 0.5) * 0.6, v * 1.8);
        let ax = x.abs();
        let gold = [0.80, 0.60, 0.20];
        let silver = [0.78, 0.78, 0.76];
        let (field, trim) = match k {
            0 => ([0.52, 0.06, 0.07], gold),
            1 => ([0.08, 0.14, 0.46], silver),
            2 => (if x < 0.0 { [0.07, 0.30, 0.14] } else { [0.72, 0.55, 0.16] }, gold),
            _ => ([0.30, 0.09, 0.36], gold),
        };
        let mut c = field;
        let ring = |cx: f32, cy: f32, r0: f32, r1: f32| {
            let d = (x - cx).hypot(y - cy);
            d >= r0 && d < r1
        };
        let on = match k {
            // A sun: a disc, a ring and eight rays.
            0 => {
                let (d, a) = (x.hypot(y - 0.62), (y - 0.62).atan2(x));
                let ray = ((a / std::f32::consts::TAU * 8.0).fract() + 1.0).fract();
                d < 0.06
                    || ring(0.0, 0.62, 0.085, 0.105)
                    || (0.12..0.2).contains(&d) && (ray - 0.5).abs() < 0.16 * (0.2 - d) / 0.08
                    || (y - 1.15).abs() + ax < 0.05
                    || (y - 1.32).abs() + ax < 0.035
            }
            // Three chevrons under a roundel.
            1 => {
                let chevron = |top: f32| {
                    let t = y - top - ax * 0.8;
                    (0.0..0.07).contains(&t) && ax < 0.21
                };
                ring(0.0, 0.3, 0.0, 0.07) || chevron(0.5) || chevron(0.72) || chevron(0.94)
            }
            // A tower with three merlons and a dark doorway.
            2 => {
                let body = ax < 0.1 && (0.5..0.95).contains(&y);
                let top = ax < 0.13 && (0.42..0.5).contains(&y);
                let merlon =
                    ax < 0.13 && (0.36..0.42).contains(&y) && ((x + 0.13) / 0.052) as i32 % 2 == 0;
                let door = ax < 0.035 && y > 0.78 - (0.035 - ax) && y < 0.95;
                (body || top || merlon) && !door
            }
            // A star of six points over a crescent.
            _ => {
                let (d, a) = (x.hypot(y - 0.55), (y - 0.55).atan2(x));
                let point = ((a / std::f32::consts::TAU * 6.0 + 0.25).fract() + 1.0).fract();
                d < 0.065 + 0.075 * (1.0 - (point - 0.5).abs() * 2.0).powf(1.5)
                    || ring(0.0, 0.98, 0.0, 0.1) && !ring(0.0, 0.94, 0.0, 0.09)
            }
        };
        if on {
            c = if k == 2 { [0.08, 0.07, 0.08] } else { trim };
        }
        // A border and a bar across the top and the foot.
        if (ax - 0.265).abs() < 0.012 || y < 0.07 || (y - 0.14).abs() < 0.01 {
            c = trim;
        }
        if k == 3 && y < 0.07 && ((x + 0.3) / 0.05) as i32 % 2 == 0 {
            c = [0.07, 0.06, 0.08];
        }
        // Heavy cloth: the weave, and folds down its length.
        let weave = noise(u * 300.0, v * 260.0, 300, 361) - 0.5;
        let fold = ((u * 4.0).fract() * std::f32::consts::TAU * 2.5 + y * 0.8).sin();
        let worn = fbm(u * 8.0, v * 8.0, 8, 363, 3);
        tx::to8(c.map(|c| c * (0.86 + weave * 0.14 + fold * 0.07 + worn * 0.16)))
    })
}

/// The carpet under the table: a red field of gold lattice in borders of
/// navy and gold, a medallion in the middle (2:1).
fn carpet(u: f32, v: f32) -> [f32; 3] {
    let red = [0.40, 0.055, 0.065];
    let deep = [0.25, 0.03, 0.05];
    let gold = [0.72, 0.54, 0.20];
    let navy = [0.06, 0.08, 0.20];
    let (x, y) = (u * 2.0, v);
    let (ex, ey) = (x.min(2.0 - x), y.min(1.0 - y));
    let edge = ex.min(ey);
    if edge < 0.012 {
        return gold;
    }
    if edge < 0.04 {
        return navy;
    }
    if edge < 0.115 {
        // The border: a chain of gold lozenges with navy hearts.
        if !(0.048..0.107).contains(&edge) {
            return gold;
        }
        let along = if ex < ey { y } else { x };
        let (s, t) = (((along * 12.0).fract() - 0.5).abs(), ((edge - 0.0775) / 0.06).abs());
        return if s + t < 0.16 {
            navy
        } else if s + t < 0.4 {
            gold
        } else {
            red
        };
    }
    if edge < 0.127 {
        return navy;
    }
    // The medallion: a star of eight points in a ring.
    let (mx, my) = ((x - 1.0) / 1.25, y - 0.5);
    let (r, a) = (mx.hypot(my), my.atan2(mx));
    if r < 0.3 {
        let point = 0.15 + 0.09 * (a * 4.0).cos().abs();
        return if r > 0.28 {
            gold
        } else if r < 0.06 {
            red
        } else if r < point {
            gold
        } else {
            navy
        };
    }
    // The field: a lattice with a gold flower at every crossing.
    let (a, b) = ((x + y) * 5.0, (x - y) * 5.0 + 10.0);
    let (fa, fb) = ((a.fract() - 0.5).abs(), (b.fract() - 0.5).abs());
    if fa.hypot(fb) < 0.13 {
        return gold;
    }
    if fa > 0.46 || fb > 0.46 {
        return deep;
    }
    red
}

/// The tapestry over the high table: a castle on a hill under a pale sun,
/// woods and a winding road, in a border of lozenges (2:1), faded.
fn tapestry(u: f32, v: f32) -> [f32; 3] {
    let ochre = [0.66, 0.52, 0.26];
    let madder = [0.50, 0.16, 0.12];
    let (x, y) = (u * 2.0, v);
    let edge = x.min(2.0 - x).min(y.min(1.0 - y));
    if edge < 0.09 {
        if edge < 0.012 || edge > 0.078 {
            return [0.20, 0.13, 0.08];
        }
        let along = if x.min(2.0 - x) < y.min(1.0 - y) { y } else { x };
        let s = ((along * 9.0).fract() - 0.5).abs() + ((edge - 0.045) / 0.07).abs();
        return if s < 0.3 { madder } else { ochre };
    }
    // The sky, the sun and its rays.
    let mut c = tx::mix([0.42, 0.50, 0.50], [0.72, 0.66, 0.46], tx::smooth(0.1, 0.6, y));
    let sun = (x - 1.55).hypot(y - 0.27);
    if sun < 0.07 {
        c = [0.86, 0.70, 0.30];
    } else if sun < 0.16 && ((y - 0.27).atan2(x - 1.55) * 5.0).sin() > 0.3 {
        c = [0.80, 0.68, 0.38];
    }
    // Far hills, then the castle's hill.
    let far = 0.58 - 0.08 * (x * 4.0 + 1.0).sin() - 0.04 * (x * 9.0).sin();
    if y > far {
        c = [0.34, 0.44, 0.36];
    }
    let hill = 0.62 + 0.9 * (x - 0.72).powi(2).min(0.2);
    // The castle: a keep between two towers with red roofs.
    let stone = [0.74, 0.70, 0.60];
    for (cx, half, top, roof) in
        [(0.5, 0.055, 0.36, true), (0.72, 0.1, 0.44, false), (0.94, 0.055, 0.33, true)]
    {
        let dx = (x - cx).abs();
        if roof && y > top - 0.11 && y <= top && dx < (y - top + 0.11) * 0.62 {
            c = madder;
        }
        let merlon = y > top - 0.025 && ((x - cx + 1.0) / 0.028) as i32 % 2 == 0;
        if dx < half && y > top && y < 0.72 || !roof && dx < half && merlon && y <= top {
            c = stone;
            if dx < 0.012 && (y - top - 0.07).abs() < 0.03 {
                c = [0.16, 0.13, 0.12];
            }
        }
    }
    if y > hill {
        c = [0.30, 0.38, 0.22];
        // The road down from the gate.
        let road = 0.72 + (y - hill) * 0.9 + 0.06 * ((y - hill) * 20.0).sin();
        if (x - road).abs() < 0.02 + (y - hill) * 0.1 {
            c = [0.62, 0.52, 0.34];
        }
    }
    // Woods: round trees in rows on the right, flowers in the grass.
    for row in 0..3 {
        let (gy, gx) = (0.66 + row as f32 * 0.07, x * 11.0 + row as f32 * 0.5);
        let tx_ = (gx.fract() - 0.5) / 11.0;
        if x > 1.12 && tx_.hypot((y - gy) * 0.8) < 0.034 {
            c = [[0.16, 0.30, 0.18], [0.22, 0.36, 0.18], [0.14, 0.26, 0.2]][gx as usize % 3];
        }
    }
    if y > 0.8 {
        let (fx, fy) =
            ((x * 16.0).fract() - 0.5, ((y + (x * 16.0).floor() * 0.37) * 16.0).fract() - 0.5);
        if fx.hypot(fy) < 0.14 {
            c = [madder, ochre, [0.78, 0.74, 0.62]][(x * 16.0) as usize % 3];
        }
    }
    c
}

/// The carpet (top half) and the tapestry (bottom half) in one texture.
fn weave_atlas() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let c = if v < 0.5 { carpet(u, v * 2.0) } else { tapestry(u, v * 2.0 - 1.0) };
        // Wool: a rib across, and the pile's unevenness.
        let rib = ((v * 512.0) as i32 % 2) as f32 * 0.06;
        let wool = fbm(u * 64.0, v * 64.0, 64, 371, 2) - 0.5;
        let fade = if v < 0.5 { 1.0 } else { 0.86 };
        tx::to8(c.map(|c| c * fade * (0.94 + wool * 0.3 - rib)))
    })
}

// --- Things of the hall ----------------------------------------------------------

const STEEL: Color = Color::new(0.3, 0.32, 0.36, 1.0);
const GILT: Color = Color::new(0.74, 0.54, 0.2, 1.0);
const IRON: Color = Color::new(0.13, 0.12, 0.115, 1.0);

/// A banner hanging on the wall `w` from an iron rod, with a swallow tail.
/// `k`: which of the four of [`banners`].
#[allow(clippy::too_many_arguments)]
fn banner(
    cloth: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    w: &Wall,
    a: f32,
    top: f32,
    (wide, long): (f32, f32),
    k: usize,
    tail: f32,
) {
    let (cols, rows) = (6u16, 7u16);
    let first = cloth.len() as u16;
    for j in 0..=rows {
        for i in 0..=cols {
            let (s, t) = (i as f32 / cols as f32, j as f32 / rows as f32);
            // The foot is cut in a swallow tail; the cloth hangs in folds.
            let foot = long - tail * (1.0 - (2.0 * s - 1.0).abs());
            let y = top - foot * t;
            let out = 0.07 + 0.022 * (s * 9.0 + k as f32).sin() * (0.3 + t) + 0.01 * t;
            let slope = (s * 9.0 + k as f32).cos();
            let n = (w.inward - w.along * slope * 0.25).normalize_or_zero();
            let uv = vec2((k as f32 + 0.02 + s * 0.96) / 4.0, (top - y) / 1.8);
            cloth.push(wp(w, a + (s - 0.5) * wide, y, out), uv, n, WHITE);
        }
    }
    for j in 0..rows {
        for i in 0..cols {
            let p = first + j * (cols + 1) + i;
            let q = p + cols + 1;
            cloth.indices.extend_from_slice(&[p, q, q + 1, p, q + 1, p + 1]);
        }
    }
    // The rod on two brackets, a knob at each end.
    let (l, r) =
        (wp(w, a - wide / 2.0 - 0.07, top, 0.075), wp(w, a + wide / 2.0 + 0.07, top, 0.075));
    tube(iron, l, r, 0.014, 6, IRON);
    for (p, s) in [(l, -1.0f32), (r, 1.0)] {
        blob(iron, p, Vec3::splat(0.028), 6, IRON);
        let at = p - w.along * s * 0.05;
        tube(iron, at, at - w.inward * 0.075, 0.009, 4, IRON);
    }
}

/// A sword standing point down at the origin (it faces +Z), 1.05 m long.
fn sword(steel: &mut MeshBuilder, gilt: &mut MeshBuilder, dark: &mut MeshBuilder) {
    let blade =
        [vec2(0.0, 0.0), vec2(0.026, 0.1), vec2(0.03, 0.8), vec2(-0.03, 0.8), vec2(-0.026, 0.1)];
    slab(steel, &blade, -0.004, 0.004, STEEL);
    // The fuller down the blade catches the light.
    plate(
        steel,
        &[vec2(-0.006, 0.16), vec2(0.006, 0.16), vec2(0.006, 0.78), vec2(-0.006, 0.78)],
        0.0045,
        rgb(130, 135, 148),
    );
    gilt.cuboid(vec3(0.0, 0.81, 0.0), vec3(0.24, 0.026, 0.028), 0.0, GILT, 1.0);
    tube(dark, vec3(0.0, 0.82, 0.0), vec3(0.0, 0.99, 0.0), 0.014, 8, rgb(70, 30, 24));
    blob(gilt, vec3(0.0, 1.01, 0.0), Vec3::splat(0.03), 8, GILT);
}

/// A heater shield at the origin, facing +Z, parted down the middle in two
/// colours with a gold chevron or bar; `k` picks the device.
fn shield(
    steel: &mut MeshBuilder,
    paint: &mut MeshBuilder,
    gilt: &mut MeshBuilder,
    s: f32,
    k: usize,
) {
    let half =
        [vec2(0.0, 0.3), vec2(0.0, -0.36), vec2(0.19, -0.2), vec2(0.27, -0.02), vec2(0.27, 0.3)];
    let full: Vec<Vec2> = [
        vec2(-0.27, 0.3),
        vec2(-0.27, -0.02),
        vec2(-0.19, -0.2),
        vec2(0.0, -0.36),
        vec2(0.19, -0.2),
        vec2(0.27, -0.02),
        vec2(0.27, 0.3),
    ]
    .iter()
    .map(|p| *p * s * 1.06)
    .collect();
    slab(steel, &full, 0.0, 0.03, STEEL);
    let (left, right) = [
        (rgb(150, 24, 26), rgb(28, 44, 130)),
        (rgb(24, 96, 50), rgb(210, 200, 180)),
        (rgb(28, 44, 130), rgb(200, 160, 60)),
    ][k % 3];
    let right_half: Vec<Vec2> = half.iter().map(|p| *p * s).collect();
    let left_half: Vec<Vec2> = half.iter().rev().map(|p| vec2(-p.x, p.y) * s).collect();
    plate(paint, &right_half, 0.032, right);
    plate(paint, &left_half, 0.032, left);
    // The device, a boss in the middle and a gilt rim along the top.
    if k.is_multiple_of(2) {
        for sx in [-1.0f32, 1.0] {
            let pts =
                [vec2(0.0, 0.1), vec2(0.0, 0.02), vec2(sx * 0.2, -0.14), vec2(sx * 0.2, -0.06)];
            let pts: Vec<Vec2> = if sx > 0.0 {
                pts.iter().map(|p| *p * s).collect()
            } else {
                pts.iter().rev().map(|p| *p * s).collect()
            };
            plate(gilt, &pts, 0.034, GILT);
        }
    } else {
        let pts = [vec2(-0.26, 0.04), vec2(0.26, 0.04), vec2(0.26, 0.13), vec2(-0.26, 0.13)]
            .map(|p| p * s);
        plate(gilt, &pts, 0.034, GILT);
    }
    blob(gilt, vec3(0.0, 0.0, 0.034), vec3(0.05, 0.05, 0.03) * s, 10, GILT);
    gilt.cuboid(vec3(0.0, 0.305 * s, 0.018), vec3(0.58 * s, 0.022, 0.04), 0.0, GILT, 1.0);
}

/// A shield over two crossed swords, on a wall facing `rot` × +Z at `at`.
#[allow(clippy::too_many_arguments)]
fn arms(
    steel: &mut MeshBuilder,
    paint: &mut MeshBuilder,
    gilt: &mut MeshBuilder,
    at: Vec3,
    rot: Quat,
    s: f32,
    k: usize,
    swords: bool,
) {
    let (mut st, mut pa, mut gi) =
        (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
    shield(&mut st, &mut pa, &mut gi, s, k);
    for (src, dst) in [(&st, &mut *steel), (&pa, &mut *paint), (&gi, &mut *gilt)] {
        place(dst, src, at + rot * Vec3::Z * 0.03, rot);
    }
    if swords {
        let (mut st, mut da, mut gi) =
            (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
        sword(&mut st, &mut gi, &mut da);
        for turn in [-0.72f32, 0.72] {
            let r = rot * Quat::from_rotation_z(turn);
            let p = at + r * vec3(0.0, -0.52, 0.012);
            place(steel, &st, p, r);
            place(paint, &da, p, r);
            place(gilt, &gi, p, r);
        }
    }
}

/// A suit of plate armour standing at the origin, facing +Z, a halberd in
/// its right hand and its left on the pommel of a sword. `plume`: the
/// colour of the feathers on its helmet.
fn armour(
    steel: &mut MeshBuilder,
    gilt: &mut MeshBuilder,
    dark: &mut MeshBuilder,
    segs: u32,
    plume: Color,
) {
    let shade = rgb(44, 47, 56);
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.1;
        // Sabaton, greave, knee, cuisse.
        blob(steel, vec3(x, 0.045, 0.055), vec3(0.055, 0.045, 0.125), segs, STEEL);
        steel.lathe(
            vec3(x, 0.05, 0.0),
            &[(0.0, 0.05), (0.1, 0.058), (0.28, 0.072), (0.4, 0.056)],
            segs,
            STEEL,
        );
        blob(steel, vec3(x, 0.5, 0.012), vec3(0.068, 0.07, 0.078), segs, STEEL);
        blob(gilt, vec3(x + sx * 0.06, 0.5, 0.0), vec3(0.02, 0.045, 0.045), segs, GILT);
        steel.lathe(vec3(x, 0.52, 0.0), &[(0.0, 0.066), (0.2, 0.086), (0.36, 0.092)], segs, STEEL);
    }
    // The skirt of lames, the belt, the breastplate with its ridge.
    lathe_flat(
        steel,
        vec3(0.0, 0.84, 0.0),
        &[
            (0.0, 0.225),
            (0.055, 0.218),
            (0.055, 0.205),
            (0.11, 0.198),
            (0.11, 0.186),
            (0.17, 0.172),
        ],
        segs + 4,
        STEEL,
        0.72,
    );
    lathe_flat(gilt, vec3(0.0, 0.995, 0.0), &[(0.0, 0.176), (0.035, 0.178)], segs + 4, GILT, 0.74);
    lathe_flat(
        steel,
        vec3(0.0, 1.0, 0.0),
        &[(0.0, 0.166), (0.08, 0.172), (0.24, 0.212), (0.36, 0.205), (0.43, 0.14), (0.47, 0.085)],
        segs + 4,
        STEEL,
        0.78,
    );
    lathe_flat(gilt, vec3(0.0, 0.836, 0.0), &[(0.0, 0.229), (0.014, 0.229)], segs + 4, GILT, 0.72);
    gilt.lathe(vec3(0.0, 1.446, 0.0), &[(0.0, 0.104), (0.014, 0.1)], segs, GILT);
    blob(steel, vec3(0.0, 1.24, 0.13), vec3(0.03, 0.17, 0.045), segs, rgb(104, 108, 120));
    steel.lathe(vec3(0.0, 1.45, 0.0), &[(0.0, 0.1), (0.04, 0.078), (0.085, 0.07)], segs, shade);
    // The helmet: a round skull, a visor with a sight and breaths, a comb
    // and a plume.
    blob(steel, vec3(0.0, 1.655, -0.005), vec3(0.105, 0.13, 0.122), segs + 2, STEEL);
    let visor = (vec3(0.0, 1.625, 0.06), vec3(0.088, 0.082, 0.1));
    blob(steel, visor.0, visor.1, segs + 2, rgb(62, 66, 76));
    let on_visor = |x: f32, y: f32| {
        let k = 1.0 - (x / visor.1.x).powi(2) - ((y - visor.0.y) / visor.1.y).powi(2);
        vec3(x, y, visor.0.z + visor.1.z * k.max(0.0).sqrt())
    };
    for k in -2i32..=2 {
        let x = k as f32 * 0.022;
        let yaw = -x * 9.0;
        dark.cuboid(on_visor(x, 1.668), vec3(0.022, 0.011, 0.008), -yaw, rgb(8, 8, 10), 1.0);
        if k != 0 {
            dark.cuboid(on_visor(x, 1.6), vec3(0.006, 0.035, 0.008), -yaw, rgb(8, 8, 10), 1.0);
        }
    }
    blob(steel, vec3(0.0, 1.77, -0.02), vec3(0.012, 0.03, 0.1), segs, shade);
    blob(dark, vec3(0.0, 1.86, -0.05), vec3(0.03, 0.085, 0.075), segs, plume);
    blob(dark, vec3(0.0, 1.83, -0.14), vec3(0.035, 0.1, 0.06), segs, plume);
    // The arms: pauldrons, the upper arm, the elbow, the forearm, a
    // gauntlet. The right hand holds the halberd, the left the sword.
    let hands = [vec3(0.31, 1.04, 0.25), vec3(-0.19, 1.02, 0.2)];
    let elbows = [vec3(0.32, 1.09, 0.02), vec3(-0.33, 1.1, 0.0)];
    for (k, sx) in [1.0f32, -1.0].into_iter().enumerate() {
        let shoulder = vec3(sx * 0.255, 1.39, 0.0);
        blob(steel, shoulder, vec3(0.105, 0.085, 0.112), segs + 2, STEEL);
        blob(steel, shoulder + vec3(sx * 0.03, -0.075, 0.0), vec3(0.082, 0.07, 0.092), segs, shade);
        blob(
            gilt,
            shoulder + vec3(-sx * 0.035, -0.035, 0.1),
            vec3(0.034, 0.034, 0.014),
            segs,
            GILT,
        );
        tube(steel, shoulder + vec3(sx * 0.03, -0.08, 0.0), elbows[k], 0.05, segs, STEEL);
        blob(steel, elbows[k], Vec3::splat(0.06), segs, rgb(104, 108, 120));
        tube(steel, elbows[k], hands[k], 0.043, segs, STEEL);
        let cuff = elbows[k].lerp(hands[k], 0.72);
        blob(steel, cuff, Vec3::splat(0.054), segs, shade);
        blob(steel, hands[k], vec3(0.048, 0.05, 0.055), segs, STEEL);
    }
    // The halberd: an ash pole, a socket, an axe blade, a fluke and a spike.
    let px = hands[0].x;
    let pz = hands[0].z;
    tube(dark, vec3(px, 0.0, pz), vec3(px, 2.12, pz), 0.017, 8, rgb(96, 62, 36));
    steel.lathe(
        vec3(px, 2.02, pz),
        &[(0.0, 0.024), (0.03, 0.028), (0.3, 0.02), (0.32, 0.03), (0.34, 0.012), (0.62, 0.0)],
        8,
        STEEL,
    );
    let axe =
        [vec2(0.015, 0.08), vec2(0.15, 0.0), vec2(0.185, 0.14), vec2(0.15, 0.28), vec2(0.015, 0.2)];
    let fluke = [vec2(-0.015, 0.1), vec2(-0.015, 0.18), vec2(-0.13, 0.12)];
    let mut head = MeshBuilder::default();
    slab(&mut head, &axe, -0.004, 0.004, rgb(110, 114, 126));
    slab(&mut head, &fluke, -0.004, 0.004, rgb(110, 114, 126));
    place(steel, &head, vec3(px, 2.04, pz), Quat::IDENTITY);
    // The sword, point on the ground before the left foot.
    let (mut st, mut gi, mut da) =
        (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
    sword(&mut st, &mut gi, &mut da);
    let at = vec3(hands[1].x, 0.0, hands[1].z);
    let turn = Quat::from_rotation_y(0.5);
    place(steel, &st, at, turn);
    place(gilt, &gi, at, turn);
    place(dark, &da, at, turn);
}

/// A torch in an iron bracket on the wall `w`; returns where it burns.
fn torch(
    iron: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    w: &Wall,
    a: f32,
    y: f32,
    segs: u32,
) -> Vec3 {
    wall_box(iron, w, a, y - 0.11, 0.01, vec3(0.06, 0.24, 0.02), IRON);
    let foot = wp(w, a, y - 0.2, 0.02);
    let head = wp(w, a, y, 0.24);
    tube(iron, foot, wp(w, a, y - 0.22, 0.2), 0.011, 5, IRON);
    tube(iron, wp(w, a, y - 0.02, 0.02), wp(w, a, y - 0.06, 0.2), 0.011, 5, IRON);
    // The torch: a shaft in a ring, its head bound with pitch-soaked rag.
    let lean = (head - wp(w, a, y - 0.45, 0.16)).normalize_or_zero();
    tube(iron, head - lean * 0.42, head - lean * 0.06, 0.02, segs.min(8), rgb(84, 54, 32));
    iron.lathe(head - Vec3::Y * 0.26, &[(0.0, 0.028), (0.03, 0.03)], segs.min(8), IRON);
    iron.lathe(
        head - Vec3::Y * 0.09,
        &[(0.0, 0.022), (0.03, 0.04), (0.1, 0.045), (0.12, 0.03)],
        segs.min(8),
        rgb(40, 30, 24),
    );
    flame(flames, head + Vec3::Y * 0.02, 0.26, segs.min(10));
    head + Vec3::Y * 0.14
}

/// A chain hanging from `top` down to `foot` (links on High, a rod below).
fn chain(iron: &mut MeshBuilder, top: Vec3, foot: Vec3, links: bool) {
    if !links {
        tube(iron, top, foot, 0.006, 5, IRON);
        return;
    }
    let n = ((top - foot).length() / 0.055).ceil().max(1.0) as usize;
    let d = (foot - top) / n as f32;
    let side = d.cross(Vec3::X).normalize_or_zero();
    let other = d.cross(side).normalize_or_zero();
    for k in 0..n {
        let (a, b) = (top + d * (k as f32 - 0.1), top + d * (k as f32 + 1.1));
        let s = if k % 2 == 0 { side } else { other };
        bar(iron, a, b, s, 0.03, 0.007, IRON, 1.0);
    }
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let big = quality == Quality::Ultra;
    let segs: u32 = if detailed { 12 } else { 8 };
    let ((stone_px, flags_px), (glass_px, (cloth_px, weave_px))) = both(
        || both(ashlar, move || flagstones(if big { 512 } else { 256 })),
        || both(glass_atlas, || both(banners, weave_atlas)),
    );
    let stone_tex = Some(kit.texture(stone_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let glass_tex = Some(kit.texture(glass_px, false));
    let cloth_tex = Some(kit.texture(cloth_px, false));
    let weave_tex = Some(kit.texture(weave_px, false));
    let boards_tex = Some(kit.texture(boards(), true));
    let oak_tex =
        Some(kit.texture(textures::fine_wood([0.46, 0.30, 0.16], [0.20, 0.11, 0.05], 381), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    // Where things stand along the walls.
    let back_windows = [-4.125f32, -1.375, 1.375, 4.125];
    let side_windows = [-2.0f32, 2.0];
    let beams = [-2.75f32, 0.0, 2.75];
    let fx = -HX;
    let fire_at = vec3(fx + 0.34, 0.1, 0.0);
    // (wall, along, height) of every torch.
    let torches: Vec<(usize, f32, f32)> = vec![
        (0, HX - 2.75, 1.62),
        (0, HX + 2.75, 1.62),
        (1, HX - 2.75, 1.62),
        (1, HX + 2.75, 1.62),
        (2, HZ - 1.85, 1.75),
        (2, HZ + 1.85, 1.75),
    ];
    let chandelier = vec3(1.375, 2.2, HZ - 0.95);

    // The lamps over the table, the fire, the torches, the candles and
    // the coloured light of the windows.
    let mut lights = table_lights(vec3(1.0, 0.8, 0.56), table);
    lights.push(light(fire_at + vec3(0.6, 0.4, 0.0), vec3(1.0, 0.46, 0.15), 2.0, false));
    for &(wi, a, y) in &torches {
        lights.push(light(wp(&walls[wi], a, y + 0.2, 0.35), vec3(1.0, 0.6, 0.27), 0.55, false));
    }
    lights.push(light(chandelier, vec3(1.0, 0.72, 0.4), 0.6, false));
    for z in [-1.15f32, 1.15] {
        lights.push(light(vec3(HX - 0.6, 1.75, z), vec3(1.0, 0.72, 0.4), 0.3, false));
    }
    for (k, x) in back_windows.iter().enumerate() {
        let c = [vec3(0.55, 0.6, 1.0), vec3(0.75, 0.6, 0.95)][k % 2];
        lights.push(light(vec3(*x, 1.7, -HZ + 0.5), c, 0.42, false));
    }
    if medium {
        for z in side_windows {
            lights.push(light(vec3(HX - 0.5, 1.7, z), vec3(0.6, 0.62, 1.0), 0.36, false));
        }
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.17, 0.17, 0.22), table, 3.0);
    let cell = cell(quality);
    // The fireplace's jambs, the dais and the high table cast shadows.
    lit.occlude_box(vec3(fx + 0.3, 0.8, -1.0), vec3(0.6, 1.6, 0.5));
    lit.occlude_box(vec3(fx + 0.3, 0.8, 1.0), vec3(0.6, 1.6, 0.5));
    lit.occlude_box(vec3(HX - 0.6, 0.14, 0.0), vec3(1.2, 0.28, 2.0));
    lit.occlude_box(vec3(1.375, 0.4, HZ - 0.75), vec3(2.8, 0.8, 0.85));

    // The flagstone floor and the ceiling of oak boards.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    floor_and_ceiling(&mut floor, &mut ceiling, cell, 1.0 / 1.8, 1.0 / 1.2, WHITE);
    lit.floor(kit, floor, flags_tex, 0.07, (0.3, 30.0, 0.15));
    lit.add(kit, ceiling, boards_tex);

    // The walls of dressed stone, with their windows and the door.
    let mut stone = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut timber = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let arch_steps = if detailed { 8 } else { 5 };
    let window = |c: f32| Opening { c, w: GLASS_W, sill: GLASS_SILL, spring: GLASS_SPRING };
    let door = Opening { c: HX + 4.125, w: 1.3, sill: 0.0, spring: 1.3 };
    let mut openings: Vec<(usize, Opening, usize)> =
        back_windows.iter().enumerate().map(|(k, x)| (0, window(x + HX), k % 2)).collect();
    if medium {
        openings.extend(side_windows.iter().map(|z| (3, window(z + HZ), 1)));
    }
    for (i, w) in walls.iter().enumerate() {
        let mut holes: Vec<(f32, f32, f32, f32)> =
            openings.iter().filter(|o| o.0 == i).map(|o| o.1.hole()).collect();
        if i == 1 {
            holes.push(door.hole());
        }
        wall_with_holes(&mut stone, w, &holes, 0.0, HEIGHT, cell, WHITE, UV_WALL);
    }
    let mut shafts = MeshBuilder::default();
    let mut patches = MeshBuilder::default();
    for (i, o, k) in &openings {
        let w = &walls[*i];
        let pts = opening(&mut stone, w, o, REVEAL, arch_steps);
        let u0 = *k as f32 * 0.5;
        fill(&mut glass, w, o, &pts, REVEAL, vec2(u0 + 0.004, 0.0), vec2(u0 + 0.496, 1.0));
        // The sill: a sloping slab of pale stone.
        wall_box(
            &mut stone,
            w,
            o.c,
            o.sill - 0.05,
            -REVEAL / 2.0 + 0.04,
            vec3(o.w + 0.3, 0.1, REVEAL + 0.1),
            rgb(255, 250, 240),
        );
        // The window's colours lie on the floor, and the air is lit.
        if medium {
            let (a, b, lo, hi) = o.hole();
            let near = [wp(w, a - 0.1, 0.012, 0.35), wp(w, b + 0.1, 0.012, 0.35)];
            let far = [wp(w, a - 0.35, 0.012, 1.75), wp(w, b + 0.35, 0.012, 1.75)];
            let tints = [
                [vec3(1.0, 0.2, 0.2), vec3(1.0, 0.75, 0.25), vec3(0.3, 0.45, 1.0)],
                [vec3(0.25, 0.9, 0.45), vec3(1.0, 0.75, 0.25), vec3(0.7, 0.35, 1.0)],
            ][*k];
            for (j, t) in tints.into_iter().enumerate() {
                let side = [-0.22f32, 0.2, -0.05][j];
                let c = wp(w, o.c + side, 0.012, 0.6 + j as f32 * 0.42);
                floor_pool(&mut patches, c, 0.8, 0.62, Color::new(t.x, t.y, t.z, 0.34));
            }
            if detailed {
                let c = [Color::new(0.6, 0.7, 1.0, 0.05), Color::new(0.85, 0.65, 1.0, 0.05)][*k];
                shaft(
                    &mut shafts,
                    [
                        wp(w, a, lo, 0.0),
                        wp(w, b, lo, 0.0),
                        wp(w, b, hi - 0.4, 0.0),
                        wp(w, a, hi - 0.4, 0.0),
                    ],
                    [near[0], near[1], far[1], far[0]],
                    c,
                );
            }
        }
    }
    // The door: oak planks under iron straps in its own arch.
    {
        let w = &walls[1];
        let pts = opening(&mut stone, w, &door, 0.16, arch_steps);
        let first = timber.len();
        fill(&mut timber, w, &door, &pts, 0.16, Vec2::ZERO, Vec2::ONE);
        for v in &mut timber.vertices[first..] {
            v.uv = vec2(v.position.y, v.position.x * 1.0);
            v.color = [200, 190, 180, 255];
        }
        let (a, b, _, apex) = door.hole();
        for k in 1..6 {
            let x = a + (b - a) * k as f32 / 6.0;
            let top = pts.iter().filter(|p| (p.x - x).abs() < 0.12).fold(apex, |m, p| m.min(p.y));
            wall_box(&mut iron, w, x, top / 2.0, -0.155, vec3(0.012, top, 0.01), rgb(20, 14, 10));
        }
        for y in [0.45f32, 1.25, 1.95] {
            let half = if y > 1.5 { 0.42 } else { 0.6 };
            wall_box(&mut iron, w, door.c, y, -0.145, vec3(2.0 * half, 0.07, 0.016), IRON);
            if detailed {
                for k in 0..6 {
                    let x = door.c - half + 0.08 + k as f32 * (2.0 * half - 0.16) / 5.0;
                    blob(&mut iron, wp(w, x, y, -0.135), Vec3::splat(0.016), 6, rgb(60, 58, 56));
                }
            }
        }
        hoop_facing(&mut iron, wp(w, door.c - 0.4, 1.02, -0.12), w.inward, 0.07, 0.01);
        let n = iron.len();
        for v in &mut iron.vertices[n - 32 * 24..] {
            v.color = [70, 66, 62, 255];
        }
        // A worn step before it.
        wall_box(&mut stone, w, door.c, 0.03, 0.2, vec3(1.7, 0.06, 0.5), rgb(235, 230, 222));
    }

    // A plinth course along the foot of the walls and a round shaft in
    // every corner, with a base and a cap.
    let pale = rgb(250, 246, 238);
    for (i, w) in walls.iter().enumerate() {
        let spans: &[(f32, f32)] = match i {
            1 => &[(0.0, HX + 3.35), (HX + 4.9, 2.0 * HX)],
            2 => &[(0.0, HZ - 1.3), (HZ + 1.3, 2.0 * HZ)],
            _ => &[(0.0, w.length)],
        };
        for &(a, b) in spans {
            wall_box(&mut stone, w, (a + b) / 2.0, 0.13, 0.03, vec3(b - a, 0.26, 0.06), pale);
            wall_box(&mut stone, w, (a + b) / 2.0, 0.28, 0.015, vec3(b - a, 0.05, 0.03), pale);
        }
        let corner = wp(w, 0.0, 0.0, 0.0) + (w.inward + w.along) * 0.1;
        stone.lathe(
            corner,
            &[
                (0.0, 0.24),
                (0.26, 0.24),
                (0.32, 0.17),
                (0.36, 0.15),
                (2.1, 0.15),
                (2.14, 0.18),
                (2.2, 0.18),
                (2.34, 0.26),
                (2.42, 0.26),
            ],
            segs + 4,
            pale,
        );
    }

    // The roof: tie beams across the hall on arched braces that stand on
    // stone corbels, purlins along it and a plate on top of every wall.
    let oak = rgb(210, 200, 190);
    for x in beams {
        timber.cuboid(vec3(x, HEIGHT - 0.16, 0.0), vec3(0.26, 0.32, 2.0 * HZ), 0.0, oak, 1.0);
        for (wi, sz) in [(0usize, -1.0f32), (1, 1.0)] {
            let w = &walls[wi];
            let a = if wi == 0 { x + HX } else { HX - x };
            // The brace: a quarter of an arch from the corbel to the beam.
            let steps = if detailed { 6 } else { 3 };
            let at = |k: usize| {
                let t = k as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
                vec3(x, 2.16 + 0.72 * t.sin(), sz * (HZ - 0.1 - 1.0 * (1.0 - t.cos())))
            };
            for k in 0..steps {
                bar(&mut timber, at(k), at(k + 1), Vec3::X, 0.16, 0.13, oak, 1.0);
            }
            // A post against the wall, from the corbel up to the beam.
            wall_box(&mut timber, w, a, 2.52, 0.07, vec3(0.16, 0.76, 0.14), oak);
            wall_box(&mut stone, w, a, 2.07, 0.11, vec3(0.3, 0.16, 0.22), pale);
            wall_box(&mut stone, w, a, 1.94, 0.07, vec3(0.22, 0.12, 0.14), pale);
            wall_box(&mut stone, w, a, 1.85, 0.04, vec3(0.14, 0.08, 0.08), pale);
        }
    }
    for z in [-1.55f32, 1.55] {
        timber.cuboid(vec3(0.0, HEIGHT - 0.08, z), vec3(2.0 * HX, 0.16, 0.16), 0.0, oak, 1.0);
    }
    for w in &walls {
        wall_box(
            &mut timber,
            w,
            w.length / 2.0,
            HEIGHT - 0.09,
            0.06,
            vec3(w.length, 0.18, 0.12),
            oak,
        );
    }

    // The great fireplace on the left wall: stone jambs, a deep lintel, a
    // moulded shelf and a hood that narrows to the roof.
    let mut dark = MeshBuilder::default();
    let mut flames = MeshBuilder::default();
    let grey = rgb(236, 230, 222);
    for sz in [-1.0f32, 1.0] {
        stone.cuboid(vec3(fx + 0.32, 0.7, sz * 1.0), vec3(0.64, 1.4, 0.5), 0.0, grey, UV_WALL);
        // A corbel under each end of the lintel, and a base.
        stone.cuboid(vec3(fx + 0.32, 1.3, sz * 0.66), vec3(0.6, 0.2, 0.2), 0.0, pale, UV_WALL);
        stone.cuboid(vec3(fx + 0.34, 0.09, sz * 1.0), vec3(0.72, 0.18, 0.58), 0.0, pale, UV_WALL);
    }
    stone.cuboid(vec3(fx + 0.33, 1.56, 0.0), vec3(0.66, 0.32, 2.5), 0.0, grey, UV_WALL);
    stone.cuboid(vec3(fx + 0.38, 1.76, 0.0), vec3(0.8, 0.09, 2.74), 0.0, pale, UV_WALL);
    stone.cuboid(vec3(fx + 0.35, 1.69, 0.0), vec3(0.72, 0.06, 2.62), 0.0, pale, UV_WALL);
    // The hood: three sloping faces.
    let (hood_y, hood_d0, hood_d1, hood_w0, hood_w1) = (1.8f32, 0.6f32, 0.3f32, 1.2f32, 0.8f32);
    {
        let p = |top: bool, sz: f32, front: bool| {
            let (d, hw, y) =
                if top { (hood_d1, hood_w1, HEIGHT) } else { (hood_d0, hood_w0, hood_y) };
            vec3(fx + if front { d } else { 0.0 }, y, sz * hw)
        };
        face(
            &mut stone,
            [p(false, 1.0, true), p(false, -1.0, true), p(true, -1.0, true), p(true, 1.0, true)],
            Vec3::X,
            grey,
            UV_WALL,
        );
        for sz in [-1.0f32, 1.0] {
            face(
                &mut stone,
                [p(false, sz, false), p(false, sz, true), p(true, sz, true), p(true, sz, false)],
                Vec3::Z * sz,
                grey,
                UV_WALL,
            );
        }
    }
    // The hearth, the firebox black with soot, the fire on its dogs.
    stone.cuboid(
        vec3(fx + 0.62, 0.05, 0.0),
        vec3(1.24, 0.1, 1.5),
        0.0,
        rgb(200, 194, 186),
        UV_WALL,
    );
    dark.cuboid(vec3(fx + 0.02, 0.75, 0.0), vec3(0.04, 1.3, 1.5), 0.0, rgb(20, 15, 12), 1.0);
    dark.cuboid(vec3(fx + 0.3, 1.397, 0.0), vec3(0.6, 0.006, 1.5), 0.0, rgb(20, 15, 12), 1.0);
    for sz in [-1.0f32, 1.0] {
        dark.cuboid(
            vec3(fx + 0.3, 0.75, sz * 0.748),
            vec3(0.6, 1.3, 0.006),
            0.0,
            rgb(34, 25, 18),
            1.0,
        );
        // A fire dog: a bar on two feet with a tall front post and a knob.
        let z = sz * 0.42;
        iron.cuboid(vec3(fx + 0.36, 0.2, z), vec3(0.5, 0.025, 0.03), 0.0, IRON, 1.0);
        iron.cuboid(vec3(fx + 0.6, 0.32, z), vec3(0.03, 0.44, 0.03), 0.0, IRON, 1.0);
        iron.cuboid(vec3(fx + 0.14, 0.15, z), vec3(0.03, 0.1, 0.03), 0.0, IRON, 1.0);
        blob(&mut iron, vec3(fx + 0.6, 0.57, z), Vec3::splat(0.035), 8, rgb(60, 56, 52));
    }
    fire(&mut dark, &mut flames, fire_at + Vec3::Y * 0.06, Vec3::X, 1.0);
    let mut halos: Vec<(Vec3, f32, Color)> =
        vec![(fire_at + vec3(0.25, 0.3, 0.0), 0.75, Color::new(1.0, 0.5, 0.18, 0.5))];

    // Over the fire: a shield on two crossed swords, leaning with the hood.
    let mut steel = MeshBuilder::default();
    let mut gilt = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    {
        let slope = ((hood_d0 - hood_d1) / (HEIGHT - hood_y)).atan();
        let y = 2.5;
        let d = hood_d0 - (hood_d0 - hood_d1) * (y - hood_y) / (HEIGHT - hood_y);
        let rot =
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-slope);
        arms(&mut steel, &mut paint, &mut gilt, vec3(fx + d + 0.01, y, 0.0), rot, 1.0, 0, true);
    }

    // The suits of armour on their plinths, either side of the fire.
    for (k, z) in [-2.75f32, 2.75].into_iter().enumerate() {
        let at = vec3(fx + 0.55, 0.0, z);
        stone.cuboid(at + Vec3::Y * 0.04, vec3(0.76, 0.08, 0.76), 0.0, pale, UV_WALL);
        stone.cuboid(at + Vec3::Y * 0.19, vec3(0.64, 0.22, 0.64), 0.0, grey, UV_WALL);
        stone.cuboid(at + Vec3::Y * 0.32, vec3(0.7, 0.04, 0.7), 0.0, pale, UV_WALL);
        let (mut st, mut gi, mut da) =
            (MeshBuilder::default(), MeshBuilder::default(), MeshBuilder::default());
        let plume = [rgb(170, 28, 30), rgb(36, 60, 170)][k];
        armour(&mut st, &mut gi, &mut da, segs, plume);
        // They face the room, turned a little towards the table.
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + [0.3, -0.3][k]);
        let foot = at + Vec3::Y * 0.34;
        place(&mut steel, &st, foot, rot);
        place(&mut gilt, &gi, foot, rot);
        place(&mut paint, &da, foot, rot);
        lit.occlude_box(at + Vec3::Y * 0.17, vec3(0.64, 0.34, 0.64));
    }

    // Torches in iron brackets, each with a pool of its light on the wall.
    let mut pools = MeshBuilder::default();
    for &(wi, a, y) in &torches {
        let w = &walls[wi];
        let at = torch(&mut iron, &mut flames, w, a, y, segs);
        halos.push((at, 0.3, Color::new(1.0, 0.62, 0.26, 0.55)));
        pool(
            &mut pools,
            wp(w, a, y + 0.35, 0.0),
            w.inward,
            1.7,
            2.0,
            Color::new(1.0, 0.6, 0.25, 0.22),
        );
    }

    // Banners: on the back wall under the middle beam and at its ends, on
    // the front wall, and either side of the throne.
    let mut cloth = MeshBuilder::default();
    for (wi, a, top, size, k) in [
        (0usize, HX, 1.78, (0.62, 1.2), 0usize),
        (1, HX - 4.3, 2.75, (0.75, 2.0), 1),
        (1, HX, 1.78, (0.62, 1.2), 3),
        (3, HZ - 3.3, 2.75, (0.7, 1.9), 2),
        (3, HZ + 3.3, 2.75, (0.7, 1.9), 3),
        (2, HZ - 3.62, 2.75, (0.5, 1.6), 1),
        (2, HZ + 3.62, 2.75, (0.5, 1.6), 0),
    ] {
        banner(&mut cloth, &mut iron, &walls[wi], a, top, size, k, 0.22);
    }
    // The cloth of estate behind the throne.
    banner(&mut cloth, &mut iron, &walls[3], HZ, 3.0, (1.3, 2.3), 0, 0.0);

    // The dais and the throne on the right wall, a candle stand at each
    // end of it.
    let mut wax = MeshBuilder::default();
    let mut soft = MeshBuilder::default();
    stone.cuboid(vec3(HX - 0.8, 0.07, 0.0), vec3(1.6, 0.14, 2.9), 0.0, grey, UV_WALL);
    stone.cuboid(vec3(HX - 0.62, 0.21, 0.0), vec3(1.24, 0.14, 2.3), 0.0, pale, UV_WALL);
    {
        let mut t = MeshBuilder::default();
        let mut g = MeshBuilder::default();
        let mut s = MeshBuilder::default();
        let wood = rgb(190, 170, 150);
        t.cuboid(vec3(0.0, 0.25, 0.0), vec3(0.72, 0.5, 0.6), 0.0, wood, 1.0);
        t.cuboid(vec3(0.0, 1.12, -0.27), vec3(0.72, 1.66, 0.08), 0.0, wood, 1.0);
        slab(&mut t, &[vec2(-0.36, 1.95), vec2(0.36, 1.95), vec2(0.0, 2.3)], -0.31, -0.23, wood);
        for sx in [-1.0f32, 1.0] {
            t.cuboid(vec3(sx * 0.4, 1.1, -0.27), vec3(0.1, 2.2, 0.1), 0.0, wood, 1.0);
            blob(&mut g, vec3(sx * 0.4, 2.26, -0.27), Vec3::splat(0.065), segs, GILT);
            t.cuboid(vec3(sx * 0.4, 0.74, 0.02), vec3(0.1, 0.08, 0.62), 0.0, wood, 1.0);
            t.cuboid(vec3(sx * 0.4, 0.37, 0.28), vec3(0.1, 0.74, 0.1), 0.0, wood, 1.0);
            blob(&mut g, vec3(sx * 0.4, 0.8, 0.31), Vec3::splat(0.055), segs, GILT);
        }
        // Gilt studs round the back, a sun in the gable.
        disc_facing(&mut g, vec3(0.0, 2.07, -0.228), Vec3::Z, 0.075, 12, GILT);
        g.cuboid(vec3(0.0, 1.9, -0.225), vec3(0.72, 0.03, 0.02), 0.0, GILT, 1.0);
        g.cuboid(vec3(0.0, 0.5, 0.3), vec3(0.72, 0.03, 0.02), 0.0, GILT, 1.0);
        cushion(&mut s, vec3(0.0, 0.54, 0.02), vec3(0.6, 0.09, 0.52), 0.0, rgb(140, 22, 28));
        s.cuboid(vec3(0.0, 1.2, -0.222), vec3(0.54, 1.2, 0.02), 0.0, rgb(128, 20, 26), 1.0);
        let rot = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        let at = vec3(HX - 0.5, 0.28, 0.0);
        place(&mut timber, &t, at, rot);
        place(&mut gilt, &g, at, rot);
        place(&mut soft, &s, at, rot);
    }
    for z in [-1.15f32, 1.15] {
        let at = vec3(HX - 0.6, 0.14, z);
        iron.lathe(
            at,
            &[
                (0.0, 0.16),
                (0.03, 0.15),
                (0.06, 0.03),
                (0.7, 0.022),
                (0.74, 0.05),
                (0.78, 0.022),
                (1.4, 0.02),
                (1.42, 0.09),
                (1.45, 0.1),
            ],
            segs,
            IRON,
        );
        let stubs = [
            (0.0f32, 0.0f32, 0.2f32),
            (0.065, 0.0, 0.14),
            (-0.065, 0.0, 0.14),
            (0.0, 0.065, 0.12),
            (0.0, -0.065, 0.12),
        ];
        for (dx, dz, h) in stubs.into_iter().take(if medium { 5 } else { 1 }) {
            candle(&mut wax, &mut flames, at + vec3(dx, 1.45, dz), h, 6);
        }
        halos.push((at + Vec3::Y * 1.68, 0.26, Color::new(1.0, 0.74, 0.4, 0.5)));
    }

    // The high table by the front wall: oak on trestles, a bench, and
    // what was left on it; the tapestry over it; a ring of candles above.
    {
        let c = vec3(1.375, 0.0, HZ - 0.75);
        let wood = rgb(205, 190, 172);
        timber.cuboid(c + Vec3::Y * 0.78, vec3(2.8, 0.07, 0.85), 0.0, wood, 1.0);
        for sx in [-1.0f32, 1.0] {
            let x = c.x + sx * 1.05;
            timber.cuboid(vec3(x, 0.71, c.z), vec3(0.1, 0.08, 0.7), 0.0, wood, 1.0);
            timber.cuboid(vec3(x, 0.03, c.z), vec3(0.12, 0.06, 0.74), 0.0, wood, 1.0);
            for dz in [-0.22f32, 0.22] {
                bar(
                    &mut timber,
                    vec3(x, 0.06, c.z + dz * 1.4),
                    vec3(x, 0.68, c.z + dz * 0.5),
                    Vec3::X,
                    0.09,
                    0.09,
                    wood,
                    1.0,
                );
            }
        }
        timber.cuboid(vec3(c.x, 0.36, c.z), vec3(2.1, 0.1, 0.05), 0.0, wood, 1.0);
        // The bench on the room's side.
        let bz = c.z - 0.72;
        timber.cuboid(vec3(c.x, 0.44, bz), vec3(2.5, 0.05, 0.32), 0.0, wood, 1.0);
        for sx in [-1.0f32, 1.0] {
            timber.cuboid(vec3(c.x + sx * 1.0, 0.21, bz), vec3(0.06, 0.42, 0.28), 0.0, wood, 1.0);
        }
        let top = c + Vec3::Y * 0.815;
        if medium {
            // Candlesticks, goblets, plates, a jug, a bowl of fruit, bread.
            for dx in [-0.75f32, 0.75] {
                let at = top + vec3(dx, 0.0, 0.05);
                gilt.lathe(
                    at,
                    &[
                        (0.0, 0.07),
                        (0.015, 0.065),
                        (0.03, 0.018),
                        (0.12, 0.014),
                        (0.14, 0.028),
                        (0.16, 0.014),
                        (0.26, 0.012),
                        (0.27, 0.04),
                        (0.285, 0.045),
                    ],
                    segs,
                    GILT,
                );
                candle(&mut wax, &mut flames, at + Vec3::Y * 0.28, 0.16, 6);
                halos.push((at + Vec3::Y * 0.5, 0.14, Color::new(1.0, 0.74, 0.4, 0.45)));
            }
            for (dx, dz) in
                [(-1.1f32, -0.2f32), (-0.4, -0.22), (0.35, -0.18), (1.05, -0.24), (0.1, 0.2)]
            {
                gilt.lathe(
                    top + vec3(dx, 0.0, dz),
                    &[
                        (0.0, 0.034),
                        (0.008, 0.03),
                        (0.016, 0.008),
                        (0.07, 0.008),
                        (0.085, 0.03),
                        (0.15, 0.04),
                        (0.155, 0.038),
                    ],
                    segs,
                    GILT,
                );
            }
            for (dx, dz) in [(-0.95f32, 0.02f32), (-0.2, -0.05), (0.55, 0.0), (1.1, 0.05)] {
                steel.lathe(
                    top + vec3(dx, 0.0, dz),
                    &[(0.0, 0.07), (0.008, 0.085), (0.02, 0.13), (0.024, 0.13)],
                    segs + 2,
                    rgb(84, 84, 90),
                );
            }
        }
        if detailed {
            steel.lathe(
                top + vec3(-0.55, 0.0, 0.18),
                &[
                    (0.0, 0.05),
                    (0.02, 0.075),
                    (0.12, 0.085),
                    (0.2, 0.05),
                    (0.26, 0.045),
                    (0.28, 0.058),
                ],
                segs,
                rgb(90, 90, 98),
            );
            let bowl = top + vec3(0.3, 0.0, 0.18);
            timber.lathe(
                bowl,
                &[(0.0, 0.06), (0.02, 0.1), (0.07, 0.15), (0.075, 0.14)],
                segs,
                wood,
            );
            for (k, (dx, dz)) in
                [(0.0f32, 0.0f32), (0.07, 0.03), (-0.06, 0.04), (0.02, -0.07), (-0.04, -0.05)]
                    .into_iter()
                    .enumerate()
            {
                let c = [rgb(170, 30, 28), rgb(190, 150, 40), rgb(96, 140, 40)][k % 3];
                blob(
                    &mut soft,
                    bowl + vec3(dx, 0.085 + (k == 0) as u8 as f32 * 0.04, dz),
                    Vec3::splat(0.04),
                    8,
                    c,
                );
            }
            blob(
                &mut soft,
                top + vec3(0.85, 0.035, 0.2),
                vec3(0.13, 0.05, 0.08),
                8,
                rgb(150, 100, 52),
            );
        }
        // The tapestry, hung from a rod.
        let w = &walls[1];
        let mut hang = MeshBuilder::default();
        let at = wp(w, HX - c.x, 1.72, 0.03);
        hang.quad(
            [
                at + vec3(1.15, -0.6, 0.0),
                at + vec3(-1.15, -0.6, 0.0),
                at + vec3(-1.15, 0.6, 0.0),
                at + vec3(1.15, 0.6, 0.0),
            ],
            [vec2(0.0, 0.998), vec2(1.0, 0.998), vec2(1.0, 0.502), vec2(0.0, 0.502)],
            WHITE,
        );
        tube(&mut iron, at + vec3(1.25, 0.62, 0.01), at + vec3(-1.25, 0.62, 0.01), 0.014, 6, IRON);
        // The carpet under the table, from the same loom.
        let first = hang.len();
        rug(&mut hang, (table.x + 1.25).min(3.1), (table.y + 0.95).min(2.1));
        for v in &mut hang.vertices[first..] {
            v.uv = vec2(v.uv.x, 0.002 + v.uv.y * 0.496);
        }
        lit.add(kit, hang, weave_tex);

        // The ring of candles: an iron hoop on chains.
        hoop(&mut iron, chandelier, 0.5, 0.016, if detailed { 24 } else { 12 }, IRON);
        hoop(
            &mut iron,
            chandelier - Vec3::Y * 0.06,
            0.46,
            0.008,
            if detailed { 24 } else { 12 },
            IRON,
        );
        let hub = chandelier + Vec3::Y * 0.62;
        let n = if medium { 8 } else { 4 };
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let p = chandelier + vec3(a.cos(), 0.0, a.sin()) * 0.5;
            iron.lathe(p, &[(0.0, 0.012), (0.02, 0.035), (0.03, 0.035)], 6, IRON);
            candle(&mut wax, &mut flames, p + Vec3::Y * 0.02, 0.1, 6);
            if k % 2 == 0 {
                chain(&mut iron, hub, p, false);
                tube(&mut iron, p, chandelier - vec3(a.cos(), 0.0, a.sin()) * 0.5, 0.007, 4, IRON);
            }
        }
        chain(&mut iron, vec3(chandelier.x, HEIGHT - 0.01, chandelier.z), hub, detailed);
        halos.push((chandelier + Vec3::Y * 0.16, 0.5, Color::new(1.0, 0.74, 0.4, 0.4)));
    }

    // In the corners and along the walls: an iron-bound chest, barrels,
    // spears in a rack, shields.
    if medium {
        // The chest by the door.
        let c = vec3(-2.3, 0.0, HZ - 0.4);
        let wood = rgb(170, 150, 130);
        timber.cuboid(c + Vec3::Y * 0.24, vec3(0.95, 0.44, 0.5), 0.0, wood, 1.0);
        let lid: Vec<Vec2> = (0..=6)
            .map(|k| {
                let a = k as f32 / 6.0 * std::f32::consts::PI;
                vec2(a.cos() * 0.25, a.sin() * 0.17)
            })
            .collect();
        let mut l = MeshBuilder::default();
        slab(&mut l, &lid, -0.475, 0.475, wood);
        place(
            &mut timber,
            &l,
            c + Vec3::Y * 0.46,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        );
        for dx in [-0.36f32, 0.0, 0.36] {
            iron.cuboid(c + vec3(dx, 0.24, 0.0), vec3(0.05, 0.46, 0.52), 0.0, IRON, 1.0);
            let band: Vec<Vec2> = lid.iter().map(|p| *p * 1.04).collect();
            let mut b = MeshBuilder::default();
            slab(&mut b, &band, -0.025, 0.025, IRON);
            place(
                &mut iron,
                &b,
                c + vec3(dx, 0.46, 0.0),
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            );
        }
        gilt.cuboid(c + vec3(0.0, 0.4, -0.26), vec3(0.09, 0.12, 0.02), 0.0, GILT, 1.0);
        // Shields either side of it on the front wall.
        let rot = Quat::from_rotation_y(std::f32::consts::PI);
        arms(&mut steel, &mut paint, &mut gilt, vec3(-1.375, 1.75, HZ - 0.01), rot, 0.9, 1, true);
        // Barrels in the back corner by the armour.
        for (x, z, h) in [(-HX + 0.85, -HZ + 0.45, 0.0f32), (-HX + 1.5, -HZ + 0.42, 0.0)] {
            let at = vec3(x, h, z);
            timber.lathe(
                at,
                &[(0.0, 0.2), (0.18, 0.255), (0.36, 0.27), (0.54, 0.255), (0.72, 0.2), (0.7, 0.18)],
                segs + 2,
                rgb(180, 160, 140),
            );
            timber.disc(at + Vec3::Y * 0.7, 0.185, segs + 2, rgb(150, 130, 112));
            for y in [0.07f32, 0.24, 0.48, 0.65] {
                let r = 0.2 + 0.07 * (1.0 - ((y - 0.36) / 0.36).powi(2)) + 0.004;
                iron.lathe(at + Vec3::Y * (y - 0.02), &[(0.0, r), (0.04, r)], segs + 2, IRON);
            }
        }
        // Spears in a rack in the other back corner.
        let w = &walls[0];
        let a = 2.0 * HX - 0.75;
        wall_box(&mut timber, w, a, 1.2, 0.06, vec3(0.9, 0.08, 0.12), rgb(190, 170, 150));
        wall_box(&mut timber, w, a, 0.12, 0.1, vec3(0.9, 0.1, 0.2), rgb(190, 170, 150));
        for k in 0..5 {
            let x = a - 0.32 + k as f32 * 0.16;
            let (foot, head) = (wp(w, x, 0.17, 0.12), wp(w, x, 2.05, 0.1));
            tube(&mut paint, foot, head, 0.015, 6, rgb(110, 74, 44));
            steel.lathe(head, &[(0.0, 0.016), (0.04, 0.02), (0.07, 0.035), (0.3, 0.0)], 6, STEEL);
        }
    }
    if detailed {
        // Round shields high on the left wall, over the banners' rods.
        for (z, k) in [(-2.2f32, 2usize), (2.2, 1)] {
            let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            arms(&mut steel, &mut paint, &mut gilt, vec3(fx + 0.01, 2.62, z), rot, 0.62, k, false);
        }
    }

    lit.add(kit, stone, stone_tex);
    lit.shiny(kit, timber, oak_tex, (0.2, 24.0, 0.1));
    lit.add(kit, iron, None);
    lit.add(kit, dark, None);
    lit.add(kit, paint, None);
    lit.add(kit, soft, None);
    lit.add(kit, wax, None);
    lit.add(kit, cloth, cloth_tex);
    lit.shiny(kit, steel, None, (1.6, 60.0, 0.22));
    lit.shiny(kit, gilt, None, (1.4, 70.0, 0.3));
    add_glow(kit, glass, glass_tex);
    add_glow(kit, flames, None);
    kit.add(patches, glow_tex, Surface::UNLIT, Layer::Blended);
    kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    if medium {
        // The fire's glow on the hearth and the floor before it.
        floor_pool(
            &mut pools,
            vec3(fx + 1.5, 0.014, 0.0),
            1.2,
            1.8,
            Color::new(1.0, 0.5, 0.2, 0.26),
        );
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: three iron hoods, each crowned with a ring of
/// candles, under an oak beam that hangs on chains.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 32 } else { 18 };
    let detailed = quality >= Quality::High;
    let mut iron = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut wax = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let beam_y = LAMP_Y + 0.36;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        iron.lathe(
            at,
            &[
                (0.0, 0.17),
                (0.012, 0.172),
                (0.024, 0.162),
                (0.09, 0.1),
                (0.15, 0.055),
                (0.19, 0.04),
                (0.21, 0.05),
                (0.22, 0.02),
            ],
            segs,
            rgb(44, 40, 38),
        );
        glow.frustum_at(at, 0.002, 0.165, 0.08, 0.11, segs, rgb(255, 206, 140));
        glow.disc(at + Vec3::Y * 0.08, 0.11, segs, rgb(255, 206, 140));
        glow.disc(at + Vec3::Y * 0.05, 0.035, 16, rgb(255, 250, 232));
        // The crown: a band round the hood with candles on it.
        let n = if quality == Quality::Low { 4 } else { 6 };
        hoop(
            &mut iron,
            at + Vec3::Y * 0.03,
            0.2,
            0.008,
            if detailed { 24 } else { 12 },
            rgb(44, 40, 38),
        );
        for k in 0..n {
            let a = (k as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
            let p = at + vec3(a.cos() * 0.2, 0.03, a.sin() * 0.2);
            tube(
                &mut iron,
                at + vec3(a.cos() * 0.15, 0.03, a.sin() * 0.15),
                p,
                0.005,
                4,
                rgb(44, 40, 38),
            );
            iron.lathe(p, &[(0.0, 0.008), (0.012, 0.02), (0.018, 0.02)], 6, rgb(44, 40, 38));
            let f = candle(&mut wax, &mut glow, p + Vec3::Y * 0.012, 0.06, 6);
            if k == 0 {
                kit.glow(f, 0.07, Color::new(1.0, 0.76, 0.42, 0.4), true);
            }
        }
        chain(&mut iron, vec3(x, beam_y - 0.04, 0.0), at + Vec3::Y * 0.22, false);
    }
    // The beam, bound with iron, on two chains from the roof.
    let half = 0.72 + grow;
    wood.cuboid(vec3(0.0, beam_y, 0.0), vec3(2.0 * half, 0.1, 0.12), 0.0, rgb(112, 74, 42), 1.0);
    for x in [-half + 0.06, -reach, 0.0, reach, half - 0.06] {
        iron.cuboid(vec3(x, beam_y, 0.0), vec3(0.05, 0.112, 0.132), 0.0, rgb(40, 37, 35), 1.0);
    }
    for x in [-0.55 - grow, 0.55 + grow] {
        chain(&mut iron, vec3(x, HEIGHT, 0.0), vec3(x, beam_y + 0.04, 0.0), detailed);
    }
    kit.add(iron, None, Surface::lit(0.45, 28.0, 0.12, 0.18), Layer::Lamp);
    kit.add(wood, None, Surface::lit(0.25, 20.0, 0.05, 0.1), Layer::Lamp);
    kit.add(wax, None, Surface::lit(0.1, 10.0, 0.3, 0.0), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    // Grey stone in courses.
    gradient(wall, rgb(86, 84, 88), rgb(58, 56, 60), 6);
    for j in 0..7 {
        let y = wall.y + wall.h * j as f32 / 7.0;
        draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgba(26, 24, 26, 0.6));
        for k in 0..9 {
            let x = wall.x + wall.w * (k as f32 + (j % 2) as f32 * 0.5) / 8.0;
            if x < wall.x + wall.w {
                draw_line(x, y, x, y + wall.h / 7.0, 1.0, rgba(26, 24, 26, 0.45));
            }
        }
    }
    // Three pointed windows of stained glass.
    let glass = [
        [rgb(200, 40, 40), rgb(240, 180, 50), rgb(50, 80, 210)],
        [rgb(40, 150, 90), rgb(240, 180, 50), rgb(130, 60, 180)],
    ];
    for (k, cx) in [0.2f32, 0.5, 0.8].into_iter().enumerate() {
        let (x, w) = (wall.x + wall.w * cx, wall.w * 0.075);
        let (top, spring, sill) =
            (wall.y + wall.h * 0.1, wall.y + wall.h * 0.3, wall.y + wall.h * 0.74);
        draw_circle(x, (top + sill) / 2.0, wall.h * 0.34, rgba(120, 130, 255, 0.07));
        quad(
            vec2(x, top - 2.0),
            vec2(x, top - 2.0),
            vec2(x + w + 2.0, spring),
            vec2(x - w - 2.0, spring),
            rgb(20, 18, 20),
        );
        draw_rectangle(x - w - 2.0, spring, 2.0 * w + 4.0, sill - spring + 2.0, rgb(20, 18, 20));
        let c = glass[k % 2];
        quad(vec2(x, top), vec2(x, top), vec2(x + w, spring), vec2(x - w, spring), c[2]);
        let rows = 5;
        for j in 0..rows {
            let y = spring + (sill - spring) * j as f32 / rows as f32;
            let h = (sill - spring) / rows as f32 - 1.0;
            draw_rectangle(x - w, y, w - 0.5, h, c[(j + k) % 3]);
            draw_rectangle(x + 0.5, y, w - 0.5, h, c[(j + k + 1) % 3]);
        }
        draw_circle(x, spring - 1.0, w * 0.42, c[1]);
    }
    // Banners between them, and torches.
    for (k, cx) in [0.35f32, 0.65].into_iter().enumerate() {
        let (x, w) = (wall.x + wall.w * cx, wall.w * 0.035);
        let (top, foot) = (wall.y + wall.h * 0.34, wall.y + wall.h * 0.82);
        let c = [rgb(150, 24, 28), rgb(30, 50, 140)][k];
        draw_rectangle(x - w, top, 2.0 * w, foot - top, c);
        quad(vec2(x - w, foot), vec2(x, foot), vec2(x, foot), vec2(x - w, foot + w * 1.2), c);
        quad(vec2(x, foot), vec2(x + w, foot), vec2(x + w, foot + w * 1.2), vec2(x, foot), c);
        draw_circle(x, top + (foot - top) * 0.35, w * 0.5, rgb(220, 176, 70));
        draw_line(x - w - 2.0, top, x + w + 2.0, top, 1.5, rgb(24, 22, 22));
    }
    for cx in [0.06f32, 0.94] {
        let (x, y) = (wall.x + wall.w * cx, wall.y + wall.h * 0.45);
        draw_circle(x, y, wall.w * 0.045, rgba(255, 150, 50, 0.22));
        draw_line(x, y + 2.0, x, y + wall.h * 0.16, 2.0, rgb(30, 24, 20));
        draw_ellipse(x, y, 2.6, 4.5, rgb(255, 150, 40));
        draw_ellipse(x, y + 1.0, 1.4, 2.6, rgb(255, 226, 130));
    }
    // A beam under the roof and the plinth course.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.06, rgb(52, 32, 18));
    draw_rectangle(wall.x, wall.y + wall.h * 0.93, wall.w, wall.h * 0.07, rgb(100, 98, 100));
    // Flagstones and the red carpet.
    gradient(floor, rgb(70, 68, 68), rgb(36, 34, 36), 5);
    for k in 1..4 {
        let y = floor.y + floor.h * (k as f32 / 4.0).powf(1.4);
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(16, 14, 14, 0.6));
    }
    for k in 0..9 {
        let x = floor.x + floor.w * k as f32 / 8.0;
        let far = floor.x + floor.w * (0.5 + (k as f32 / 8.0 - 0.5) * 0.7);
        draw_line(far, floor.y, x, floor.y + floor.h, 1.0, rgba(16, 14, 14, 0.4));
    }
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.85,
        floor.h * 0.3,
        rgb(120, 20, 24),
    );
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.7,
        floor.h * 0.22,
        rgb(200, 156, 60),
    );
    draw_ellipse(
        table_c.x,
        table_c.y + floor.h * 0.35,
        table_w * 0.66,
        floor.h * 0.2,
        rgb(120, 20, 24),
    );
    shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(34, 32, 32), wall.y);
}
