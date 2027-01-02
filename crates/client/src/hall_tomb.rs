//! Pharaoh's tomb: a pharaoh's tomb: sandstone, painted columns, walls of hieroglyphs, braziers, gold.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! A colonnade of painted columns runs along each long wall under stone
//! beams and a ceiling of gold stars. The walls are painted plaster over a
//! sandstone dado: processions and columns of signs (all invented). At one
//! end a golden coffin stands in a niche; at the other the stair to the
//! daylight, between two seated statues. Bronze braziers burn by the walls.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::{
    BRASS, Lighting, SATIN, Wall, add_glow, band, cell, floor_and_ceiling, lamp_xs, light, pool,
    rgb, shaft, table_lights, walls,
};
use crate::living::Fire;
use crate::more_halls::{both, fire, wall_box};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.0;

/// The top of the sandstone dado.
const DADO: f32 = 0.85;
/// Where the painted wall ends and the cornice begins.
const CORNICE: f32 = 2.92;
/// The width of a bay of the colonnade, and of one painted scene.
const BAY: f32 = 2.8;
/// How far the columns stand from the middle of the room.
const AISLE: f32 = 3.45;
/// The underside of the stone beams the columns carry.
const BEAM: f32 = 2.86;

const GOLD: Color = Color::new(0.95, 0.72, 0.26, 1.0);
const BRONZE: Color = Color::new(0.5, 0.34, 0.16, 1.0);
const LAPIS: Color = Color::new(0.1, 0.2, 0.5, 1.0);
const SAND: Color = Color::new(0.8, 0.66, 0.44, 1.0);
const GRANITE: Color = Color::new(0.4, 0.36, 0.34, 1.0);
const ALABASTER: Color = Color::new(0.9, 0.85, 0.74, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.13, 0.085, 0.04)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.8, 0.5, 1.0))
}

/// A number in 0..1 that is always the same for the same thing.
fn rnd(i: usize, j: u32) -> f32 {
    hash(i as i32, j as i32, 911)
}

/// A flat face of four corners whose normal is made to point along `out`,
/// with texture coordinates in metres × `uv`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color, uv: f32) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, uv);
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
        tube(mb, p(k), p(k + 1), r, 6, color);
    }
}

/// A ball, `squash` times as tall as wide.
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

/// A small flame: two crossed tongues.
fn flame(mb: &mut MeshBuilder, at: Vec3, h: f32) {
    let from = mb.indices.len();
    for (k, across) in [Vec3::X, Vec3::Z].into_iter().enumerate() {
        let w = across * h * 0.28;
        let tip = at + Vec3::Y * h;
        let c = [rgb(255, 170, 50), rgb(255, 214, 110)][k];
        mb.quad([at - w, at + w, tip + w * 0.1, tip - w * 0.1], [Vec2::ZERO; 4], c);
    }
    let fire = if h > 0.12 { Fire::torch(at, h * 1.3, h * 0.45) } else { Fire::candle(at) };
    mb.burns(from, fire);
}

// --- Props ---------------------------------------------------------------------

/// A painted column: a stone foot, a shaft swelling above it, a flared
/// bell of a capital and the block that carries the beam.
fn column(stone: &mut MeshBuilder, painted: &mut MeshBuilder, at: Vec3, segs: u32) {
    stone.lathe(at, &[(0.0, 0.33), (0.09, 0.33), (0.12, 0.29)], segs, WHITE);
    let top = BEAM - 0.1;
    let profile = [
        (0.12, 0.2),
        (0.3, 0.232),
        (0.6, 0.24),
        (1.4, 0.225),
        (top - 0.52, 0.2),
        (top - 0.4, 0.225),
        (top - 0.2, 0.32),
        (top - 0.05, 0.44),
        (top, 0.45),
    ];
    let first = painted.len();
    painted.lathe(at, &profile, segs, WHITE);
    // The paint goes four times round and once from top to bottom.
    for v in &mut painted.vertices[first..] {
        v.uv = vec2(v.uv.x * 4.0, 1.0 - (v.position.y - at.y) / top);
    }
    stone.cuboid(at + Vec3::Y * (BEAM - 0.05), vec3(0.56, 0.1, 0.56), 0.0, WHITE, 1.0 / 1.6);
}

/// A bronze brazier on three legs, burning; returns where its flames are.
fn brazier(
    metal: &mut MeshBuilder,
    dark: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    at: Vec3,
    segs: u32,
) -> Vec3 {
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        tube(metal, at + d * 0.27, at + d * 0.07 + Vec3::Y * 0.74, 0.016, 6, BRONZE);
        ball(metal, at + d * 0.27 + Vec3::Y * 0.02, 0.03, 0.8, 6, BRONZE);
    }
    ring_tube(
        metal,
        at + Vec3::Y * 0.36,
        (Vec3::X, Vec3::Z),
        0.17,
        0.01,
        segs.min(12) / 2 + 2,
        BRONZE,
    );
    metal.lathe(
        at + Vec3::Y * 0.7,
        &[
            (0.0, 0.04),
            (0.04, 0.1),
            (0.07, 0.2),
            (0.16, 0.28),
            (0.2, 0.3),
            (0.215, 0.31),
            (0.215, 0.27),
            (0.15, 0.24),
        ],
        segs,
        BRONZE,
    );
    dark.disc(at + Vec3::Y * 0.852, 0.25, segs, rgb(30, 20, 14));
    let hearth = at + Vec3::Y * 0.8;
    fire(dark, flames, hearth, Vec3::Z, 0.34);
    if segs > 10 {
        fire(dark, flames, hearth + vec3(0.0, 0.02, -0.04), Vec3::X, 0.3);
    }
    hearth + Vec3::Y * 0.3
}

/// The golden coffin standing in its niche, facing +X: the shape of a
/// wrapped body under a striped headcloth, arms crossed, bands of lapis.
fn coffin(gold: &mut MeshBuilder, paint: &mut MeshBuilder, at: Vec3, segs: u32) {
    // Turned on a lathe, then pressed flat from front to back.
    let mut g = MeshBuilder::default();
    let mut p = MeshBuilder::default();
    let body = [
        (0.0, 0.2),
        (0.02, 0.225),
        (0.12, 0.225),
        (0.14, 0.19),
        (0.5, 0.215),
        (0.9, 0.25),
        (1.2, 0.3),
        (1.36, 0.335),
        (1.44, 0.32),
        (1.5, 0.22),
        (1.56, 0.14),
    ];
    g.lathe(Vec3::ZERO, &body, segs, GOLD);
    // Bands round the legs, and the broad collar on the chest.
    for (k, y) in [0.3f32, 0.56, 0.82].into_iter().enumerate() {
        let r = |y: f32| 0.19 + (y - 0.14) / 0.76 * 0.06 + 0.006;
        let c = if k % 2 == 0 { LAPIS } else { rgb(150, 40, 30) };
        p.lathe(Vec3::ZERO, &[(y, r(y)), (y + 0.035, r(y + 0.035))], segs, c);
    }
    for k in 0..4 {
        let y = 1.14 + k as f32 * 0.05;
        let r = |y: f32| 0.25 + (y - 0.9) / 0.46 * 0.085 + 0.006;
        let c = [LAPIS, rgb(40, 130, 120), rgb(150, 40, 30), LAPIS][k];
        p.lathe(Vec3::ZERO, &[(y, r(y)), (y + 0.035, r(y + 0.035))], segs, c);
    }
    // The headcloth, striped, spreading on to the shoulders.
    let cloth = [(1.4, 0.33), (1.52, 0.31), (1.64, 0.3), (1.76, 0.27), (1.88, 0.2), (1.95, 0.1)];
    for (k, s) in cloth.windows(2).enumerate() {
        let steps = 3;
        for j in 0..steps {
            let (t0, t1) = (j as f32 / steps as f32, (j + 1) as f32 / steps as f32);
            let at = |t: f32| (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
            let c = if (k * steps + j) % 2 == 0 { GOLD } else { LAPIS };
            let m = if (k * steps + j) % 2 == 0 { &mut g } else { &mut p };
            m.lathe(Vec3::ZERO, &[at(t0), at(t1)], segs, c);
        }
    }
    g.lathe(Vec3::ZERO, &[(1.95, 0.1), (1.975, 0.0)], segs, GOLD);
    pressed(gold, g, 0.62, at);
    pressed(paint, p, 0.62, at);
    // The face, calm, with long dark eyes.
    let face_at = at + vec3(0.1, 1.69, 0.0);
    ball(gold, face_at, 0.125, 1.25, segs.min(14), GOLD);
    for sz in [-1.0f32, 1.0] {
        let eye = face_at + vec3(0.118, 0.035, sz * 0.05);
        let w = vec3(0.0, 0.0, 0.034);
        let h = vec3(0.0, 0.011, 0.0);
        let q = [eye - w - h, eye + w - h, eye + w + h, eye - w + h];
        paint.quad(q, [Vec2::ZERO; 4], rgb(16, 14, 20));
        let brow = eye + vec3(-0.004, 0.03, 0.0);
        let h = vec3(0.0, 0.006, 0.0);
        let w = vec3(0.0, 0.0, 0.042);
        let q = [brow - w - h, brow + w - h, brow + w + h, brow - w + h];
        paint.quad(q, [Vec2::ZERO; 4], LAPIS);
    }
    // The arms crossed on the chest, each hand holding a short rod.
    for sz in [-1.0f32, 1.0] {
        let elbow = at + vec3(0.17, 1.2, sz * 0.25);
        let hand = at + vec3(0.21, 1.36, -sz * 0.09);
        tube(gold, elbow, hand, 0.04, 8, GOLD);
        ball(gold, hand, 0.048, 1.0, 8, GOLD);
        tube(paint, hand - Vec3::Y * 0.06, hand + vec3(0.0, 0.2, -sz * 0.08), 0.012, 6, LAPIS);
    }
}

/// Adds `part` (made round the origin) to `mb`, pressed flat from front
/// to back (`squash` along x) and moved to `at`.
fn pressed(mb: &mut MeshBuilder, mut part: MeshBuilder, squash: f32, at: Vec3) {
    for v in &mut part.vertices {
        v.position.x *= squash;
        v.position += at;
    }
    let offset = mb.vertices.len() as u16;
    mb.vertices.extend(part.vertices);
    mb.indices.extend(part.indices.iter().map(|i| i + offset));
}

/// A seated statue of dark stone with gold ornaments, facing -X: a king
/// on a block throne, hands on his knees, under a broad headcloth.
fn statue(stone: &mut MeshBuilder, gold: &mut MeshBuilder, at: Vec3, segs: u32) {
    // (forward, up, sideways).
    let p = |f: f32, y: f32, s: f32| at + vec3(-f, y, s);
    let g = GRANITE;
    stone.cuboid(p(0.0, 0.14, 0.0), vec3(1.3, 0.28, 0.9), 0.0, g, 1.0);
    stone.cuboid(p(-0.22, 0.58, 0.0), vec3(0.7, 0.6, 0.72), 0.0, g, 1.0);
    stone.cuboid(p(-0.5, 1.08, 0.0), vec3(0.14, 0.44, 0.72), 0.0, g, 1.0);
    stone.cuboid(p(0.06, 0.99, 0.0), vec3(0.46, 0.2, 0.3), 0.0, g, 1.0);
    for s in [-1.0f32, 1.0] {
        // The legs, the feet side by side on the plinth.
        let knee = p(0.3, 1.0, s * 0.16);
        tube(stone, p(-0.15, 1.0, s * 0.16), knee, 0.105, segs, g);
        ball(stone, knee, 0.105, 1.0, segs, g);
        tube(stone, knee, p(0.32, 0.34, s * 0.16), 0.085, segs, g);
        stone.cuboid(p(0.42, 0.325, s * 0.16), vec3(0.36, 0.09, 0.17), 0.0, g, 1.0);
        // The arms: down from the shoulder, forward along the thigh.
        let (shoulder, elbow) = (p(-0.18, 1.62, s * 0.31), p(-0.12, 1.2, s * 0.33));
        let hand = p(0.22, 1.13, s * 0.3);
        ball(stone, shoulder, 0.085, 1.0, segs, g);
        tube(stone, shoulder, elbow, 0.07, segs, g);
        ball(stone, elbow, 0.07, 1.0, segs, g);
        tube(stone, elbow, hand, 0.06, segs, g);
        ball(stone, hand, 0.07, 0.6, segs, g);
        let band = shoulder.lerp(elbow, 0.4);
        tube(gold, band, shoulder.lerp(elbow, 0.55), 0.076, segs, GOLD);
        tube(gold, elbow.lerp(hand, 0.72), elbow.lerp(hand, 0.84), 0.066, segs, GOLD);
    }
    // The body, the neck, the head and the headcloth on the shoulders.
    let mut body = MeshBuilder::default();
    body.lathe(
        Vec3::ZERO,
        &[(0.95, 0.2), (1.15, 0.19), (1.45, 0.25), (1.62, 0.29), (1.7, 0.27), (1.76, 0.1)],
        segs,
        g,
    );
    pressed(stone, body, 0.62, p(-0.18, 0.0, 0.0));
    let mut collar = MeshBuilder::default();
    collar.lathe(Vec3::ZERO, &[(1.6, 0.295), (1.69, 0.29), (1.73, 0.2)], segs, GOLD);
    pressed(gold, collar, 0.64, p(-0.18, 0.0, 0.0));
    tube(stone, p(-0.18, 1.7, 0.0), p(-0.17, 1.88, 0.0), 0.07, segs, g);
    ball(stone, p(-0.15, 1.97, 0.0), 0.15, 1.15, segs, g);
    let mut cloth = MeshBuilder::default();
    cloth.lathe(
        Vec3::ZERO,
        &[(1.7, 0.31), (1.8, 0.28), (1.95, 0.21), (2.08, 0.19), (2.17, 0.12), (2.2, 0.0)],
        segs,
        g,
    );
    pressed(stone, cloth, 0.72, p(-0.27, 0.0, 0.0));
    let mut band = MeshBuilder::default();
    band.lathe(Vec3::ZERO, &[(2.06, 0.196), (2.1, 0.185)], segs, GOLD);
    pressed(gold, band, 0.74, p(-0.265, 0.0, 0.0));
    // A gold panel on the kilt, gold edges on the throne.
    gold.cuboid(p(0.3, 0.99, 0.0), vec3(0.02, 0.18, 0.14), 0.0, GOLD, 1.0);
    for s in [-1.0f32, 1.0] {
        gold.cuboid(p(-0.22, 0.86, s * 0.362), vec3(0.7, 0.03, 0.006), 0.0, GOLD, 1.0);
        gold.cuboid(p(-0.22, 0.32, s * 0.362), vec3(0.7, 0.03, 0.006), 0.0, GOLD, 1.0);
    }
}

/// A turned vessel from a profile of (height, radius) as fractions of its
/// height `h` and its widest radius `r`.
fn vessel(mb: &mut MeshBuilder, at: Vec3, h: f32, r: f32, shape: &[(f32, f32)], color: Color) {
    let profile: Vec<(f32, f32)> = shape.iter().map(|(y, k)| (y * h, k * r)).collect();
    mb.lathe(at, &profile, 10, color);
}

/// A tall jar with a narrow neck.
const JAR: [(f32, f32); 8] = [
    (0.0, 0.0),
    (0.0, 0.4),
    (0.25, 0.85),
    (0.5, 1.0),
    (0.72, 0.7),
    (0.84, 0.36),
    (0.97, 0.34),
    (1.0, 0.48),
];
/// A vase with a foot and a flaring lip.
const VASE: [(f32, f32); 8] = [
    (0.0, 0.0),
    (0.0, 0.55),
    (0.06, 0.5),
    (0.12, 0.3),
    (0.4, 0.95),
    (0.62, 1.0),
    (0.85, 0.5),
    (1.0, 0.8),
];

/// A chest of dark wood bound with gold, its lid thrown back when `open`,
/// heaped with gold.
fn chest(wood: &mut MeshBuilder, gold: &mut MeshBuilder, at: Vec3, yaw: f32, s: Vec3, open: bool) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let c = rgb(84, 50, 28);
    wood.cuboid(p(0.0, s.y / 2.0, 0.0), s, yaw, c, 1.0);
    for sx in [-1.0f32, 1.0] {
        let band = vec3(0.05, s.y + 0.012, s.z + 0.012);
        gold.cuboid(p(sx * (s.x / 2.0 - 0.09), s.y / 2.0, 0.0), band, yaw, GOLD, 1.0);
    }
    gold.cuboid(p(0.0, s.y * 0.72, s.z / 2.0), vec3(0.08, 0.1, 0.014), yaw, GOLD, 1.0);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let foot = p(sx * (s.x / 2.0 - 0.04), -0.0, sz * (s.z / 2.0 - 0.04));
        wood.cuboid(foot + Vec3::Y * 0.02, vec3(0.07, 0.04, 0.07), yaw, c, 1.0);
    }
    if open {
        // The lid stands open behind; gold to the brim.
        wood.cuboid(
            p(0.0, s.y + s.z * 0.42, -s.z / 2.0 - 0.05),
            vec3(s.x, s.z * 0.9, 0.05),
            yaw,
            c,
            1.0,
        );
        for sx in [-1.0f32, 1.0] {
            let band = vec3(0.05, s.z * 0.9 + 0.012, 0.062);
            gold.cuboid(
                p(sx * (s.x / 2.0 - 0.09), s.y + s.z * 0.42, -s.z / 2.0 - 0.05),
                band,
                yaw,
                GOLD,
                1.0,
            );
        }
        ball(gold, p(0.0, s.y - 0.02, 0.0), s.z * 0.44, 0.5, 12, GOLD);
        for k in 0..7 {
            let a = k as f32 * 2.4;
            let at =
                p(a.cos() * s.x * 0.3, s.y + 0.03 + 0.02 * (k % 3) as f32, a.sin() * s.z * 0.25);
            ball(gold, at, 0.035 + 0.01 * (k % 2) as f32, 0.6, 6, GOLD);
        }
    } else {
        wood.cuboid(p(0.0, s.y + 0.03, 0.0), vec3(s.x + 0.03, 0.06, s.z + 0.03), yaw, c, 1.0);
        gold.cuboid(p(0.0, s.y + 0.062, 0.0), vec3(s.x * 0.6, 0.006, s.z * 0.5), yaw, GOLD, 1.0);
    }
}

// --- The room ------------------------------------------------------------------

/// A stretch of painted wall from `a` to `b` along it, showing the mural
/// from `u0` to `u1` (one scene is 0..1; it can run backwards).
fn painted(mb: &mut MeshBuilder, w: &Wall, (a, b): (f32, f32), (u0, u1): (f32, f32), cell: f32) {
    let first = mb.len();
    band(mb, w, a, b, DADO, CORNICE, cell, WHITE, 1.0);
    for v in &mut mb.vertices[first..] {
        let t = ((v.position - w.start).dot(w.along) - a) / (b - a);
        let down = (CORNICE - v.position.y) / (CORNICE - DADO);
        v.uv = vec2(u0 + (u1 - u0) * t, 0.08 + 0.92 * down);
    }
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((mural_px, flags_px), (stone_px, (stars_px, column_px))) =
        both(|| both(mural, flags), || both(sandstone, || both(stars, column_paint)));
    let mural_tex = Some(kit.texture(mural_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let stone_tex = Some(kit.texture(stone_px, true));
    let stars_tex = Some(kit.texture(stars_px, true));
    let column_tex = Some(kit.texture(column_px, true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // Firelight: six braziers by the walls and the lamps in the niche;
    // daylight down the stair at the far end.
    let braziers = [
        vec3(-HX + 0.62, 0.0, -1.72),
        vec3(-HX + 0.62, 0.0, 1.72),
        vec3(-2.2, 0.0, -3.1),
        vec3(2.2, 0.0, -3.1),
        vec3(-2.2, 0.0, 3.1),
        vec3(2.2, 0.0, 3.1),
    ];
    let mut lights = table_lights(vec3(1.0, 0.8, 0.52), table);
    for b in braziers {
        lights.push(light(b + Vec3::Y * 1.2, vec3(1.0, 0.5, 0.17), 1.25, false));
    }
    lights.push(light(vec3(-HX - 0.1, 0.35, 0.0), vec3(1.0, 0.72, 0.3), 0.9, false));
    lights.push(light(vec3(HX + 0.3, 1.9, 0.0), vec3(0.75, 0.86, 1.0), 1.0, false));
    lights.push(light(vec3(HX + 1.9, 2.1, 0.0), vec3(0.9, 0.95, 1.0), 1.6, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.12, 0.095, 0.075), table, 3.1);
    let cell = cell(quality);
    // The statues and the columns cast shadows.
    for sz in [-1.0f32, 1.0] {
        lit.occlude_box(vec3(HX - 0.75, 1.1, sz * 1.8), vec3(1.1, 2.2, 0.8));
        for x in [-4.2f32, -1.4, 1.4, 4.2] {
            lit.occlude_box(vec3(x, 1.4, sz * AISLE), vec3(0.4, 2.8, 0.4));
        }
    }

    // The floor of worn flags and the ceiling of stars.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    floor_and_ceiling(&mut floor, &mut ceiling, cell, 1.0 / 3.2, 1.0 / 1.5, WHITE);
    lit.floor(kit, floor, flags_tex, 0.0, (0.1, 12.0, 0.0));

    let mut stone = MeshBuilder::default();
    let mut walls_m = MeshBuilder::default();
    let mut columns = MeshBuilder::default();
    let mut gold = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let mut flames = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    let walls = walls();
    const STONE_UV: f32 = 1.0 / 1.6;
    // The niche of the coffin (left wall) and the doorway (right wall):
    // (from, to, top) along each wall.
    let niche = (HZ - 1.05, HZ + 1.05, 2.6);
    let door = (HZ - 0.75, HZ + 0.75, 2.3);

    for (i, w) in walls.iter().enumerate() {
        let opening = match i {
            2 => Some(niche),
            3 => Some(door),
            _ => None,
        };
        // The dado of sandstone blocks, the painted wall above it.
        let end = 1.0 - (w.length / 2.0 - BAY * 1.5) / BAY;
        match opening {
            Some((a, b, top)) => {
                band(&mut stone, w, 0.0, a, 0.0, DADO, cell, WHITE, STONE_UV);
                band(&mut stone, w, b, w.length, 0.0, DADO, cell, WHITE, STONE_UV);
                band(&mut stone, w, a, b, top, CORNICE, cell, WHITE, STONE_UV);
                painted(&mut walls_m, w, (0.0, a), (1.0 - a / BAY, 1.0), cell);
                painted(&mut walls_m, w, (b, w.length), (1.0, 1.0 - a / BAY), cell);
            }
            None => {
                band(&mut stone, w, 0.0, w.length, 0.0, DADO, cell, WHITE, STONE_UV);
                let mid = w.length / 2.0;
                let edges =
                    [0.0, mid - BAY * 1.5, mid - BAY * 0.5, mid + BAY * 0.5, mid + BAY * 1.5];
                painted(&mut walls_m, w, (edges[0], edges[1]), (end, 1.0), cell);
                painted(&mut walls_m, w, (edges[1], edges[2]), (0.0, 1.0), cell);
                painted(&mut walls_m, w, (edges[2], edges[3]), (1.0, 0.0), cell);
                painted(&mut walls_m, w, (edges[3], edges[4]), (0.0, 1.0), cell);
                painted(&mut walls_m, w, (edges[4], w.length), (1.0, end), cell);
            }
        }
        // The cornice: a hollow curve painted in stripes, over a gold roll.
        let steps = (w.length / (cell * 2.0)).ceil() as usize;
        let curve = [(0.0f32, CORNICE), (0.025, 3.03), (0.08, 3.13), (0.17, HEIGHT)];
        for k in 0..steps {
            let (a0, a1) =
                (w.length * k as f32 / steps as f32, w.length * (k + 1) as f32 / steps as f32);
            for (j, c) in curve.windows(2).enumerate() {
                let p = |a: f32, (out, y): (f32, f32)| {
                    w.start + w.along * a + w.inward * out + Vec3::Y * y
                };
                let v = |j: usize| 0.074 - 0.07 * j as f32 / 3.0;
                walls_m.quad(
                    [p(a0, c[0]), p(a1, c[0]), p(a1, c[1]), p(a0, c[1])],
                    [
                        vec2(a0 / BAY, v(j)),
                        vec2(a1 / BAY, v(j)),
                        vec2(a1 / BAY, v(j + 1)),
                        vec2(a0 / BAY, v(j + 1)),
                    ],
                    WHITE,
                );
            }
        }
        let roll = w.start + w.inward * 0.02 + Vec3::Y * (CORNICE - 0.01);
        tube(&mut gold, roll, roll + w.along * w.length, 0.035, 8, GOLD);
        // The rail on the dado and a dark skirting.
        let mid = w.length / 2.0;
        match opening {
            Some((a, b, _)) => {
                for (from, to) in [(0.0, a), (b, w.length)] {
                    let (c, len) = ((from + to) / 2.0, to - from);
                    wall_box(&mut stone, w, c, DADO, 0.03, vec3(len, 0.09, 0.08), WHITE);
                    wall_box(&mut dark, w, c, 0.07, 0.012, vec3(len, 0.14, 0.03), rgb(40, 30, 24));
                }
            }
            None => {
                wall_box(&mut stone, w, mid, DADO, 0.03, vec3(w.length, 0.09, 0.08), WHITE);
                wall_box(
                    &mut dark,
                    w,
                    mid,
                    0.07,
                    0.012,
                    vec3(w.length, 0.14, 0.03),
                    rgb(40, 30, 24),
                );
            }
        }
    }

    // The colonnades: four columns a side, a beam along each row and
    // beams across the room from column to column.
    let segs = match quality {
        Quality::Low => 10,
        Quality::Medium => 14,
        _ => 20,
    };
    for sz in [-1.0f32, 1.0] {
        for x in [-4.2f32, -1.4, 1.4, 4.2] {
            column(&mut stone, &mut columns, vec3(x, 0.0, sz * AISLE), segs);
        }
        let c = vec3(0.0, (BEAM + HEIGHT) / 2.0, sz * AISLE);
        stone.cuboid(c, vec3(2.0 * HX, HEIGHT - BEAM, 0.5), 0.0, WHITE, STONE_UV);
        // A painted band along the beam's face.
        let y = BEAM + 0.12;
        let z = sz * (AISLE - 0.253);
        let q = [vec3(-HX, y, z), vec3(HX, y, z), vec3(HX, y + 0.1, z), vec3(-HX, y + 0.1, z)];
        face(&mut plain, q, -Vec3::Z * sz, rgb(40, 70, 130), 1.0);
        let q = q.map(|p| p + vec3(0.0, 0.1, -sz * 0.001));
        face(
            &mut gold,
            [q[0], q[1], q[1] + Vec3::Y * 0.025, q[0] + Vec3::Y * 0.025],
            -Vec3::Z * sz,
            GOLD,
            1.0,
        );
    }
    for x in [-4.2f32, -1.4, 1.4, 4.2] {
        let c = vec3(x, (BEAM + 0.06 + HEIGHT) / 2.0, 0.0);
        let len = 2.0 * AISLE - 0.5;
        stone.cuboid(c, vec3(0.42, HEIGHT - BEAM - 0.06, len), 0.0, rgb(240, 236, 228), STONE_UV);
    }
    lit.add(kit, ceiling, stars_tex);

    // The niche in the left wall: stepped jambs, a lintel with a gold
    // disc, a back painted with stars, and the coffin on a stone block.
    let mut niche_back = MeshBuilder::default();
    {
        let w = &walls[2];
        let (x0, x1) = (-HX - 0.72, -HX);
        let (hz, top) = (1.05, niche.2);
        niche_back.grid(
            vec3(x0, 0.0, hz),
            vec3(0.0, 0.0, -2.0 * hz),
            vec3(0.0, top, 0.0),
            6,
            8,
            WHITE,
            1.0 / 1.5,
        );
        for sz in [-1.0f32, 1.0] {
            let z = sz * hz;
            let q = [vec3(x0, 0.0, z), vec3(x1, 0.0, z), vec3(x1, top, z), vec3(x0, top, z)];
            face(&mut stone, q, -Vec3::Z * sz, rgb(250, 232, 200), STONE_UV);
        }
        let q = [vec3(x0, top, -hz), vec3(x1, top, -hz), vec3(x1, top, hz), vec3(x0, top, hz)];
        face(&mut stone, q, -Vec3::Y, WHITE, STONE_UV);
        let q = q.map(|p| vec3(p.x, 0.001, p.z));
        face(&mut stone, q, Vec3::Y, WHITE, STONE_UV);
        // The frame: two steps of stone, a fillet of gold inside them.
        for s in [-1.0f32, 1.0] {
            wall_box(&mut stone, w, HZ + s * 1.27, 1.42, 0.07, vec3(0.44, 2.84, 0.14), WHITE);
            wall_box(&mut stone, w, HZ + s * 1.17, 1.36, 0.1, vec3(0.2, 2.72, 0.2), WHITE);
            wall_box(&mut gold, w, HZ + s * 1.06, 1.3, 0.09, vec3(0.035, 2.6, 0.19), GOLD);
        }
        wall_box(&mut stone, w, HZ, 2.75, 0.1, vec3(2.98, 0.3, 0.2), WHITE);
        wall_box(&mut stone, w, HZ, 2.89, 0.13, vec3(3.1, 0.06, 0.26), WHITE);
        wall_box(&mut gold, w, HZ, 2.6, 0.09, vec3(2.1, 0.035, 0.19), GOLD);
        // The disc on the lintel, bars of gold and lapis either side.
        let c = vec3(-HX + 0.202, 2.75, 0.0);
        disc_facing(&mut gold, c, Vec3::X, 0.115, 20, GOLD);
        disc_facing(&mut plain, c + Vec3::X * 0.002, Vec3::X, 0.07, 16, rgb(170, 50, 30));
        for s in [-1.0f32, 1.0] {
            for k in 0..3 {
                let len = 0.9 - k as f32 * 0.2;
                let at = c + vec3(0.0, 0.07 - k as f32 * 0.07, s * (0.16 + len / 2.0));
                let m = if k == 1 { &mut plain } else { &mut gold };
                m.cuboid(at, vec3(0.008, 0.045, len), 0.0, if k == 1 { LAPIS } else { GOLD }, 1.0);
            }
        }
        // The coffin on its block, a small lamp burning either side.
        let block = vec3(-HX - 0.32, 0.0, 0.0);
        stone.cuboid(block + Vec3::Y * 0.11, vec3(0.62, 0.22, 1.0), 0.0, WHITE, STONE_UV);
        coffin(&mut gold, &mut plain, block + Vec3::Y * 0.22, if detailed { 20 } else { 12 });
        for sz in [-1.0f32, 1.0] {
            let at = vec3(-HX - 0.2, 0.0, sz * 0.72);
            vessel(
                &mut metal,
                at,
                0.3,
                0.11,
                &[(0.0, 0.0), (0.0, 0.8), (0.08, 0.3), (0.7, 0.3), (0.85, 1.0), (1.0, 1.0)],
                BRONZE,
            );
            flame(&mut flames, at + Vec3::Y * 0.3, 0.14);
            halos.push((at + Vec3::Y * 0.38, 0.22, Color::new(1.0, 0.62, 0.22, 0.5)));
        }
    }
    lit.add(kit, niche_back, stars_tex);

    // The doorway in the right wall: a stair climbing to the daylight.
    {
        let w = &walls[3];
        let (x0, x1) = (HX, HX + 2.4);
        let (hz, top) = (0.75, door.2);
        for sz in [-1.0f32, 1.0] {
            let z = sz * hz;
            for k in 0..4 {
                let (a, b) =
                    (x0 + (x1 - x0) * k as f32 / 4.0, x0 + (x1 - x0) * (k + 1) as f32 / 4.0);
                let q = [vec3(a, 0.0, z), vec3(b, 0.0, z), vec3(b, top, z), vec3(a, top, z)];
                face(&mut stone, q, -Vec3::Z * sz, WHITE, STONE_UV);
            }
        }
        let q = [vec3(x0, top, -hz), vec3(x1, top, -hz), vec3(x1, top, hz), vec3(x0, top, hz)];
        face(&mut stone, q, -Vec3::Y, WHITE, STONE_UV);
        for k in 0..5 {
            let from = x0 + 0.3 + k as f32 * 0.42;
            let h = 0.24 * (k + 1) as f32;
            let c = vec3((from + x1) / 2.0, h / 2.0, 0.0);
            stone.cuboid(c, vec3(x1 - from, h, 2.0 * hz), 0.0, WHITE, STONE_UV);
        }
        let q =
            [vec3(x0, 0.001, -hz), vec3(x1, 0.001, -hz), vec3(x1, 0.001, hz), vec3(x0, 0.001, hz)];
        face(&mut stone, q, Vec3::Y, WHITE, STONE_UV);
        // The sky at the top of the stair, and a dune in the sun under it.
        let mut sky = |y: f32, c: Color| {
            [
                glow.push(vec3(x1, y, hz), Vec2::ZERO, -Vec3::X, c),
                glow.push(vec3(x1, y, -hz), Vec2::ZERO, -Vec3::X, c),
            ]
        };
        let rows = [
            sky(1.2, rgb(255, 226, 170)),
            sky(1.62, rgb(255, 238, 200)),
            sky(1.63, rgb(226, 238, 255)),
            sky(top, rgb(150, 196, 250)),
        ];
        for r in rows.windows(2) {
            glow.indices.extend_from_slice(&[r[0][0], r[0][1], r[1][1], r[0][0], r[1][1], r[1][0]]);
        }
        halos.push((vec3(x1 - 0.2, 1.8, 0.0), 0.9, Color::new(0.8, 0.88, 1.0, 0.3)));
        // The frame of the door.
        for s in [-1.0f32, 1.0] {
            wall_box(&mut stone, w, HZ + s * 0.92, 1.25, 0.07, vec3(0.34, 2.5, 0.14), WHITE);
            wall_box(&mut gold, w, HZ + s * 0.76, 1.15, 0.08, vec3(0.03, 2.3, 0.16), GOLD);
        }
        wall_box(&mut stone, w, HZ, 2.47, 0.09, vec3(2.4, 0.34, 0.18), WHITE);
        wall_box(&mut stone, w, HZ, 2.67, 0.12, vec3(2.52, 0.06, 0.24), WHITE);
        wall_box(&mut gold, w, HZ, 2.3, 0.08, vec3(1.5, 0.03, 0.16), GOLD);
    }
    // The two statues that guard it.
    for sz in [-1.0f32, 1.0] {
        statue(
            &mut dark,
            &mut gold,
            vec3(HX - 0.72, 0.0, sz * 1.82),
            match quality {
                Quality::Low => 6,
                Quality::Medium => 8,
                _ => 14,
            },
        );
    }

    // The braziers.
    for b in braziers {
        let at = brazier(&mut metal, &mut dark, &mut flames, b, if detailed { 18 } else { 10 });
        halos.push((at, 0.5, Color::new(1.0, 0.5, 0.18, 0.42)));
    }

    // The treasure against the front wall, between the middle columns.
    {
        let z = HZ - 0.42;
        chest(&mut plain, &mut gold, vec3(-0.35, 0.0, z), PI + 0.08, vec3(0.95, 0.5, 0.5), true);
        if medium {
            chest(
                &mut plain,
                &mut gold,
                vec3(0.75, 0.0, z - 0.1),
                PI - 0.3,
                vec3(0.6, 0.34, 0.38),
                false,
            );
        }
        // A heap of gold on the floor, vases standing in it.
        ball(&mut gold, vec3(-1.05, 0.0, z - 0.02), 0.42, 0.42, 14, GOLD);
        vessel(&mut gold, vec3(-1.2, 0.1, z + 0.05), 0.5, 0.13, &VASE, GOLD);
        vessel(&mut gold, vec3(-0.86, 0.12, z - 0.12), 0.34, 0.1, &JAR, GOLD);
        vessel(&mut plain, vec3(0.3, 0.0, z - 0.42), 0.42, 0.13, &JAR, ALABASTER);
        if medium {
            vessel(&mut gold, vec3(0.82, 0.41, z - 0.1), 0.3, 0.09, &VASE, GOLD);
            vessel(&mut plain, vec3(-0.6, 0.0, z - 0.52), 0.3, 0.1, &VASE, LAPIS);
            // Coins and cups spilt on the floor.
            for k in 0..14 {
                let a = k as f32 * 2.4;
                let r = 0.48 + 0.2 * rnd(k, 1);
                let at = vec3(-1.05 + a.cos() * r, 0.008, z - 0.05 - a.sin().abs() * r * 0.8);
                gold.disc(at, 0.03, 8, GOLD);
            }
        }
        // A chariot wheel leaning on the wall, and two standards.
        let c = vec3(1.0, 0.5, HZ - 0.16);
        let plane = (Vec3::X, vec3(0.0, 0.97, 0.24));
        let wheel = rgb(120, 78, 40);
        ring_tube(&mut plain, c, plane, 0.47, 0.028, if detailed { 20 } else { 12 }, wheel);
        ring_tube(&mut gold, c, plane, 0.5, 0.012, if detailed { 20 } else { 12 }, GOLD);
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.3;
            let d = plane.0 * a.cos() + plane.1 * a.sin();
            tube(&mut plain, c, c + d * 0.46, 0.018, 6, wheel);
        }
        let axle = plane.0.cross(plane.1);
        tube(&mut gold, c - axle * 0.05, c + axle * 0.07, 0.06, 10, GOLD);
        disc_facing(&mut gold, c + axle * 0.071, axle, 0.06, 10, GOLD);
        if medium {
            for (k, x) in [-1.28f32, -1.14].into_iter().enumerate() {
                let foot = vec3(x - 0.3, 0.0, HZ - 0.3);
                let head = vec3(x, 2.1 - 0.2 * k as f32, HZ - 0.06);
                tube(&mut plain, foot, head, 0.014, 6, rgb(70, 44, 26));
                // A fan of gold at the head of each.
                let d = (head - foot).normalize_or_zero();
                let side = Vec3::X;
                for j in 0..7 {
                    let a = (j as f32 / 6.0 - 0.5) * 2.2;
                    let tip = head + (d * a.cos() + side * a.sin()) * 0.24;
                    let half = (side * a.cos() - d * a.sin()) * 0.03;
                    let n = -Vec3::Z;
                    let i = [
                        gold.push(head - half * 0.3, Vec2::ZERO, n, GOLD),
                        gold.push(tip - half, Vec2::ZERO, n, GOLD),
                        gold.push(tip + half, Vec2::ZERO, n, GOLD),
                        gold.push(head + half * 0.3, Vec2::ZERO, n, GOLD),
                    ];
                    gold.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                }
            }
        }
    }

    // Front wall, left bay: a stone shelf of four jars with painted lids,
    // big storage jars below. Right bay: tall jars on wooden stands.
    {
        let z = HZ - 0.2;
        stone.cuboid(vec3(-3.35, 1.0, z), vec3(1.3, 0.07, 0.36), 0.0, WHITE, STONE_UV);
        for x in [-3.85f32, -2.85] {
            stone.cuboid(vec3(x, 0.89, z + 0.04), vec3(0.1, 0.16, 0.26), 0.0, WHITE, STONE_UV);
        }
        let lids = [rgb(150, 40, 30), LAPIS, rgb(40, 120, 110), rgb(200, 150, 50)];
        for (k, lid) in lids.into_iter().enumerate() {
            let at = vec3(-3.8 + k as f32 * 0.3, 1.035, z);
            let body = [(0.0, 0.0), (0.0, 0.6), (0.3, 0.92), (0.62, 1.0), (0.8, 0.8), (0.84, 0.7)];
            vessel(&mut plain, at, 0.4, 0.105, &body, ALABASTER);
            // Each lid a different plain shape.
            let top = at + Vec3::Y * 0.336;
            match k {
                0 => ball(&mut plain, top + Vec3::Y * 0.05, 0.075, 0.8, 10, lid),
                1 => plain.lathe(top, &[(0.0, 0.075), (0.03, 0.078), (0.14, 0.0)], 10, lid),
                2 => plain.lathe(
                    top,
                    &[(0.0, 0.075), (0.05, 0.07), (0.07, 0.03), (0.12, 0.045), (0.13, 0.0)],
                    10,
                    lid,
                ),
                _ => plain.lathe(
                    top,
                    &[(0.0, 0.078), (0.045, 0.06), (0.1, 0.06), (0.12, 0.0)],
                    10,
                    lid,
                ),
            }
            if detailed {
                plain.lathe(at + Vec3::Y * 0.18, &[(0.0, 0.103), (0.03, 0.106)], 12, lid);
            }
        }
        if medium {
            for (k, x) in [-3.75f32, -3.3, -2.85].into_iter().enumerate() {
                let h = 0.6 + 0.08 * (k % 2) as f32;
                vessel(&mut plain, vec3(x, 0.0, z - 0.12), h, 0.18, &JAR, rgb(170, 104, 62));
            }
        }
        for (k, x) in [2.85f32, 3.25, 3.65].into_iter().enumerate() {
            let at = vec3(x, 0.0, z - 0.05 - 0.1 * (k % 2) as f32);
            // A stand of four legs and a ring.
            for j in 0..4 {
                let a = j as f32 / 4.0 * TAU + 0.6;
                let d = vec3(a.cos(), 0.0, a.sin());
                tube(
                    &mut plain,
                    at + d * 0.17,
                    at + d * 0.11 + Vec3::Y * 0.36,
                    0.014,
                    5,
                    rgb(90, 56, 30),
                );
            }
            ring_tube(
                &mut plain,
                at + Vec3::Y * 0.36,
                (Vec3::X, Vec3::Z),
                0.11,
                0.014,
                8,
                rgb(90, 56, 30),
            );
            let c = [rgb(170, 104, 62), ALABASTER, rgb(60, 90, 140)][k];
            let pointed = [
                (0.0, 0.08),
                (0.2, 0.6),
                (0.5, 1.0),
                (0.7, 0.8),
                (0.82, 0.38),
                (0.96, 0.36),
                (1.0, 0.5),
            ];
            vessel(&mut plain, at + Vec3::Y * 0.2, 0.95, 0.19, &pointed, c);
        }
    }

    // Back wall, middle bay: a stone offering table laid with bread, fruit
    // and jars. Left bay: a board game on a low table, two stools. Right
    // bay: a harp and a basket of scrolls.
    {
        let z = -HZ + 0.36;
        stone.cuboid(vec3(0.0, 0.4, z), vec3(1.5, 0.8, 0.55), 0.0, WHITE, STONE_UV);
        stone.cuboid(vec3(0.0, 0.84, z), vec3(1.66, 0.08, 0.66), 0.0, WHITE, STONE_UV);
        gold.cuboid(vec3(0.0, 0.7, z + 0.276), vec3(1.5, 0.04, 0.006), 0.0, GOLD, 1.0);
        let top = |x: f32, dz: f32| vec3(x, 0.88, z + dz);
        vessel(&mut plain, top(-0.6, -0.05), 0.46, 0.11, &JAR, rgb(60, 90, 140));
        vessel(&mut gold, top(0.62, 0.0), 0.3, 0.1, &VASE, GOLD);
        vessel(
            &mut plain,
            top(0.0, 0.0),
            0.1,
            0.24,
            &[(0.0, 0.0), (0.0, 0.4), (0.4, 0.5), (1.0, 1.0)],
            ALABASTER,
        );
        if medium {
            for k in 0..7 {
                let a = k as f32 * 0.9;
                let c = top(a.cos() * 0.1, a.sin() * 0.1) + Vec3::Y * (0.1 + 0.02 * (k % 2) as f32);
                let fruit = [rgb(150, 30, 40), rgb(200, 150, 40), rgb(90, 120, 40)][k % 3];
                ball(&mut plain, c, 0.045, 1.0, 8, fruit);
            }
            for (x, dz) in [(-0.3f32, 0.1f32), (0.32, -0.08), (0.36, 0.14)] {
                ball(&mut plain, top(x, dz) + Vec3::Y * 0.035, 0.09, 0.45, 10, rgb(190, 140, 80));
            }
        }
        // The game: a box on legs, a board of thirty squares, pieces.
        let g = vec3(3.4, 0.0, -HZ + 0.62);
        let wood = rgb(110, 68, 36);
        plain.cuboid(g + Vec3::Y * 0.4, vec3(0.9, 0.12, 0.36), 0.0, wood, 1.0);
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let c = g + vec3(sx * 0.4, 0.17, sz * 0.14);
            plain.cuboid(c, vec3(0.05, 0.34, 0.05), 0.0, wood, 1.0);
        }
        if medium {
            for k in 0..30 {
                let (col, row) = (k % 10, k / 10);
                let c = g + vec3(-0.36 + col as f32 * 0.08, 0.4605, -0.08 + row as f32 * 0.08);
                let ivory = (col + row) % 2 == 0;
                let m = if ivory { &mut plain } else { &mut gold };
                m.cuboid(
                    c,
                    vec3(0.07, 0.003, 0.07),
                    0.0,
                    if ivory { ALABASTER } else { GOLD },
                    1.0,
                );
            }
            for k in 0..8 {
                let c = g + vec3(
                    -0.36 + (k * 3 % 10) as f32 * 0.08,
                    0.462,
                    -0.08 + (k % 3) as f32 * 0.08,
                );
                let piece = if k % 2 == 0 { LAPIS } else { rgb(150, 40, 30) };
                plain.lathe(
                    c,
                    &[(0.0, 0.022), (0.02, 0.012), (0.05, 0.016), (0.06, 0.0)],
                    8,
                    piece,
                );
            }
        }
        for sx in [0.25f32] {
            let s = g + vec3(sx * 0.8, 0.0, 0.62);
            plain.cuboid(s + Vec3::Y * 0.36, vec3(0.38, 0.05, 0.34), 0.0, rgb(196, 170, 120), 1.0);
            for (dx, dz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let c = s + vec3(dx * 0.15, 0.17, dz * 0.13);
                plain.cuboid(c, vec3(0.04, 0.34, 0.04), 0.0, wood, 1.0);
            }
        }
        // The harp: a bowed neck rising from a gilded sound box, strings.
        let h = vec3(-3.15, 0.0, -HZ + 0.5);
        ball(&mut gold, h + vec3(0.0, 0.2, 0.0), 0.2, 0.8, 12, GOLD);
        plain.cuboid(h + Vec3::Y * 0.02, vec3(0.3, 0.04, 0.24), 0.0, wood, 1.0);
        let neck = |t: f32| h + vec3(-0.14 + 0.5 * t * t, 0.3 + 1.25 * t, 0.0);
        let steps = if detailed { 10 } else { 6 };
        for k in 0..steps {
            let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
            tube(&mut plain, neck(t0), neck(t1), 0.03 - 0.012 * t0, 8, wood);
        }
        ball(&mut gold, neck(1.0), 0.045, 1.0, 8, GOLD);
        if medium {
            for k in 0..7 {
                let t = 0.4 + 0.085 * k as f32;
                let foot = h + vec3(0.02 + 0.022 * k as f32, 0.34, 0.0);
                tube(&mut gold, foot, neck(t), 0.0025, 3, rgb(230, 210, 160));
            }
            // A basket of scrolls beside it.
            let b = vec3(-3.85, 0.0, -HZ + 0.9);
            vessel(
                &mut plain,
                b,
                0.4,
                0.22,
                &[(0.0, 0.0), (0.0, 0.8), (0.5, 0.95), (1.0, 1.0), (1.0, 0.9), (0.2, 0.8)],
                rgb(150, 112, 60),
            );
            for k in 0..5 {
                let a = k as f32 * 1.3;
                let foot = b + vec3(a.cos() * 0.08, 0.1, a.sin() * 0.08);
                let head = foot + vec3(a.cos() * 0.1, 0.5 + 0.06 * (k % 2) as f32, a.sin() * 0.1);
                tube(&mut plain, foot, head, 0.028, 7, rgb(222, 204, 160));
            }
        }
    }

    // Sand drifted into the corners.
    for (k, (sx, sz)) in
        [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate()
    {
        let c = vec3(sx * HX, 0.0, sz * HZ);
        let r = 1.0 + 0.3 * rnd(k, 2);
        plain.lathe(
            c,
            &[
                (0.0, r),
                (0.02, r * 0.78),
                (0.07, r * 0.5),
                (0.15, r * 0.26),
                (0.24, r * 0.1),
                (0.28, 0.0),
            ],
            if detailed { 28 } else { 16 },
            SAND,
        );
    }

    lit.add(kit, stone, stone_tex);
    lit.add(kit, walls_m, mural_tex);
    lit.add(kit, columns, column_tex);
    lit.shiny(kit, gold, None, BRASS);
    lit.shiny(kit, metal, None, (0.9, 50.0, 0.3));
    lit.add(kit, plain, None);
    lit.shiny(kit, dark, None, SATIN);
    add_glow(kit, flames, None);
    add_glow(kit, glow, None);

    // Light in the air and on the stone: the daylight down the stair, the
    // glow of each brazier on the wall and the floor, the gold of the niche.
    if medium {
        let mut pools = MeshBuilder::default();
        let mut shafts = MeshBuilder::default();
        let day = Color::new(0.82, 0.9, 1.0, 0.07);
        let (top, hz) = (door.2, 0.72);
        shaft(
            &mut shafts,
            [vec3(HX, top, -hz), vec3(HX, top, hz), vec3(HX, 1.0, hz), vec3(HX, 1.0, -hz)],
            [
                vec3(3.2, 0.01, -0.95),
                vec3(3.2, 0.01, 0.95),
                vec3(5.3, 0.01, 0.8),
                vec3(5.3, 0.01, -0.8),
            ],
            day,
        );
        let flat = |c: Vec3, half: Vec2, color: Color, m: &mut MeshBuilder| {
            m.quad(
                [
                    c + vec3(-half.x, 0.0, half.y),
                    c + vec3(half.x, 0.0, half.y),
                    c + vec3(half.x, 0.0, -half.y),
                    c + vec3(-half.x, 0.0, -half.y),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        };
        flat(vec3(4.2, 0.006, 0.0), vec2(1.5, 1.3), Color::new(0.8, 0.9, 1.0, 0.2), &mut pools);
        for b in braziers {
            flat(b + Vec3::Y * 0.006, vec2(1.3, 1.3), Color::new(1.0, 0.5, 0.18, 0.16), &mut pools);
            // On the wall behind it.
            let (c, n) = if b.x < -HX + 1.0 {
                (vec3(-HX, 1.5, b.z), Vec3::X)
            } else {
                (vec3(b.x, 1.6, b.z.signum() * HZ), -Vec3::Z * b.z.signum())
            };
            pool(&mut pools, c, n, 2.6, 2.6, Color::new(1.0, 0.55, 0.2, 0.13));
        }
        pool(
            &mut pools,
            vec3(-HX - 0.71, 1.1, 0.0),
            Vec3::X,
            2.0,
            2.4,
            Color::new(1.0, 0.75, 0.3, 0.2),
        );
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
        kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: three bronze bells on chains under a gilded
/// beam banded with lapis, a small flame burning at each of its ends.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 28 } else { 16 };
    let mut bronze = MeshBuilder::default();
    let mut gilt = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let beam_y = LAMP_Y + 0.5;
    let shell = rgb(128, 86, 40);
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        bronze.lathe(
            at,
            &[
                (0.0, 0.17),
                (0.012, 0.174),
                (0.03, 0.166),
                (0.09, 0.13),
                (0.15, 0.075),
                (0.19, 0.04),
                (0.21, 0.035),
            ],
            segs,
            shell,
        );
        gilt.frustum_at(at + Vec3::Y * 0.03, 0.0, 0.168, 0.016, 0.16, segs, GOLD);
        gilt.frustum_at(at + Vec3::Y * 0.15, 0.0, 0.077, 0.012, 0.068, segs, GOLD);
        glow.frustum_at(at, 0.002, 0.165, 0.09, 0.11, segs, rgb(255, 196, 110));
        glow.disc(at + Vec3::Y * 0.09, 0.11, segs, rgb(255, 196, 110));
        glow.disc(at + Vec3::Y * 0.05, 0.04, 14, rgb(255, 244, 214));
        // Three chains from the bell's shoulder to a ring under the beam.
        let ring = vec3(x, beam_y - 0.07, 0.0);
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU + 0.5;
            let from = at + vec3(a.cos() * 0.125, 0.095, a.sin() * 0.125);
            tube(&mut gilt, from, ring, 0.004, 4, GOLD);
        }
        ball(&mut gilt, at + Vec3::Y * 0.225, 0.028, 1.0, 8, GOLD);
        ring_tube(&mut gilt, ring + Vec3::Y * 0.025, (Vec3::X, Vec3::Y), 0.025, 0.005, 8, GOLD);
    }
    // The beam: gilded wood, bands of lapis, a flared end like a bud.
    let half = 0.72 + grow;
    gilt.cuboid(vec3(0.0, beam_y, 0.0), vec3(2.0 * half, 0.07, 0.085), 0.0, GOLD, 1.0);
    for sx in [-1.0f32, 1.0] {
        for k in 0..3 {
            let x = sx * (half - 0.12 - 0.19 * k as f32);
            paint.cuboid(vec3(x, beam_y, 0.0), vec3(0.05, 0.076, 0.091), 0.0, LAPIS, 1.0);
        }
        let end = vec3(sx * half, beam_y, 0.0);
        tube(&mut gilt, end, end + Vec3::X * sx * 0.03, 0.035, 10, GOLD);
        tube(&mut gilt, end + Vec3::X * sx * 0.03, end + Vec3::X * sx * 0.1, 0.06, 10, GOLD);
        disc_facing(&mut paint, end + Vec3::X * sx * 0.101, Vec3::X * sx, 0.06, 10, LAPIS);
        // The chain to the ceiling, with a gold ball half-way.
        let x = sx * (half - 0.3);
        tube(&mut gilt, vec3(x, beam_y, 0.0), vec3(x, HEIGHT, 0.0), 0.005, 5, GOLD);
        ball(&mut gilt, vec3(x, (beam_y + HEIGHT) / 2.0, 0.0), 0.024, 1.0, 8, GOLD);
        if quality >= Quality::Medium {
            // A small bowl with a flame on the beam.
            let at = vec3(sx * (half - 0.06), beam_y + 0.035, 0.0);
            bronze.lathe(at, &[(0.0, 0.02), (0.012, 0.05), (0.03, 0.06), (0.03, 0.05)], 10, shell);
            flame(&mut glow, at + Vec3::Y * 0.03, 0.09);
            kit.glow(at + Vec3::Y * 0.07, 0.12, Color::new(1.0, 0.6, 0.2, 0.45), true);
        }
    }
    kit.add(bronze, None, Surface::lit(1.2, 60.0, 0.15, 0.5), Layer::Lamp);
    kit.add(gilt, None, Surface::lit(1.8, 100.0, 0.15, 0.8), Layer::Lamp);
    kit.add(paint, None, Surface::lit(0.5, 40.0, 0.1, 0.3), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The paints of the tomb's walls and columns.
const P_RED: [f32; 3] = [0.62, 0.22, 0.12];
const P_BLUE: [f32; 3] = [0.12, 0.28, 0.52];
const P_GREEN: [f32; 3] = [0.18, 0.46, 0.4];
const P_GOLD: [f32; 3] = [0.9, 0.66, 0.2];
const P_BLACK: [f32; 3] = [0.1, 0.08, 0.07];
const P_WHITE: [f32; 3] = [0.95, 0.92, 0.84];
const P_SKIN: [f32; 3] = [0.6, 0.3, 0.16];

/// The distance from a point to a segment.
fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * t).length()
}

/// One of sixteen invented signs, drawn in a square (-1..1, y up).
fn sign(kind: u32, x: f32, y: f32) -> bool {
    let p = vec2(x, y);
    let r = p.length();
    match kind % 16 {
        0 => (r - 0.6).abs() < 0.15,
        1 => r < 0.28 || (r - 0.72).abs() < 0.1,
        2 => {
            let wave = |y0: f32| {
                (y - y0 - 0.22 * ((x * 2.0).rem_euclid(1.0) * 2.0 - 1.0).abs()).abs() < 0.11
            };
            x.abs() < 0.85 && (wave(0.2) || wave(-0.5))
        }
        3 => {
            y > -0.7
                && y < 0.75
                && x.abs() < (0.75 - y) * 0.55
                && !(y > -0.45 && x.abs() < (0.35 - y) * 0.4)
        }
        4 => {
            (x.abs() < 0.8 && (-0.8..-0.55).contains(&y))
                || ((-0.8..0.7).contains(&y)
                    && [-0.62f32, 0.0, 0.62].iter().any(|c| (x - c).abs() < 0.12))
        }
        5 => r < 0.78 && (p - vec2(0.32, 0.1)).length() > 0.62,
        6 => {
            y.abs() < 0.85
                && ((x.abs() - 0.5).abs() < 0.1
                    || (x.abs() < 0.5 && ((y * 1.8).rem_euclid(1.0) - 0.5).abs() < 0.14))
        }
        7 => y.abs() < 0.85 && (x - 0.42 * (y * 3.4).sin()).abs() < 0.15,
        8 => {
            let m = x.abs().max(y.abs());
            (0.56..0.76).contains(&m) || (m < 0.56 && (x.abs() < 0.08 || y.abs() < 0.08))
        }
        9 => (x / 0.42).powi(2) + (y / 0.85).powi(2) < 1.0 && x.abs() > 0.06,
        10 => {
            let a = (y.atan2(x) / TAU * 8.0).rem_euclid(1.0);
            r < 0.26 || ((0.4..0.85).contains(&r) && (a - 0.5).abs() < 0.16)
        }
        11 => x.abs() < 0.9 && y > -0.8 && y + 0.8 < 0.4 * (((x + 0.9) / 0.45).floor() + 1.0),
        12 => {
            ((x + 0.25).abs() < 0.11 && (-0.8..0.45).contains(&y))
                || (y > 0.45 && ((p - vec2(0.1, 0.45)).length() - 0.35).abs() < 0.11)
        }
        13 => (x.abs() < 0.75 && ((y - 0.5).abs() < 0.11 || (y + 0.5).abs() < 0.11)) || r < 0.18,
        14 => (0.6..0.86).contains(&(x.abs() + y.abs())),
        _ => x.abs() < 0.75 && [0.55f32, -0.05].iter().any(|c| (x.abs() + y - c).abs() < 0.11),
    }
}

/// A sign in the cell (`col`, `row`) of a grid, at (`fx`, `fy`) in the
/// cell (0..1): its paint, if the point is on it.
fn sign_in_cell(col: i32, row: i32, fx: f32, fy: f32, seed: u32) -> Option<[f32; 3]> {
    let kind = (hash(col, row, seed) * 16.0) as u32;
    let (x, y) = ((fx - 0.5) * 2.5, (0.5 - fy) * 2.5);
    if x.abs() > 1.0 || y.abs() > 1.0 || !sign(kind, x, y) {
        return None;
    }
    let paints = [P_BLACK, P_RED, P_BLUE, P_GREEN, P_BLACK];
    Some(paints[(hash(col, row, seed + 1) * 5.0) as usize % 5])
}

/// A walking figure in profile, in a square where its feet are at y = 0 and
/// the top of its head at y = 1, facing +x: what is painted at (x, y).
fn figure(x: f32, y: f32, kind: u32) -> Option<[f32; 3]> {
    let p = vec2(x, y);
    let long = kind % 3 == 2;
    // What the figure carries: a bowl of fruit, a tall staff, a jar.
    match kind % 3 {
        0 => {
            let c = vec2(0.37, 0.8);
            for (k, dx) in [-0.035f32, 0.0, 0.035].into_iter().enumerate() {
                if (p - (c + vec2(dx, 0.035))).length() < 0.022 {
                    return Some([P_RED, P_GREEN, P_GOLD][k]);
                }
            }
            if (p - c).length() < 0.062 && y < c.y {
                return Some(P_GOLD);
            }
        }
        1 => {
            if seg(p, vec2(0.34, 0.0), vec2(0.34, 0.97)) < 0.009 {
                return Some(P_BLACK);
            }
            let d = p - vec2(0.34, 0.97);
            if d.length() < 0.07 && d.y > d.x.abs() * 0.5 {
                return Some(P_GOLD);
            }
        }
        _ => {
            let d = p - vec2(0.37, 0.86);
            if (d.x / 0.045).powi(2) + (d.y / 0.085).powi(2) < 1.0 {
                return Some(P_BLUE);
            }
            if d.x.abs() < 0.02 && (0.08..0.12).contains(&d.y) {
                return Some(P_GOLD);
            }
        }
    }
    // The head: black hair to the shoulder, a gold band, the face, an eye.
    let head = vec2(0.02, 0.9);
    if (p - vec2(0.05, 0.905)).length() < 0.011 {
        return Some(P_BLACK);
    }
    let hair = (p - vec2(0.0, 0.91)).length() < 0.072 && (x < 0.025 || y > 0.925);
    let lappet = (-0.072..-0.012).contains(&x) && (0.79..0.91).contains(&y);
    if hair || lappet {
        return Some(if (0.925..0.94).contains(&y) { P_GOLD } else { P_BLACK });
    }
    if (p - head).length() < 0.058 {
        return Some(P_SKIN);
    }
    // The collar, the arms, the body, the kilt and the legs.
    let chest = 0.065 + ((y - 0.56) / 0.24).clamp(0.0, 1.0) * 0.07;
    if (0.765..0.805).contains(&y) && x.abs() < chest {
        return Some(if (0.777..0.793).contains(&y) { P_GOLD } else { P_GREEN });
    }
    let arm = seg(p, vec2(0.11, 0.78), vec2(0.21, 0.65)) < 0.024
        || seg(p, vec2(0.21, 0.65), vec2(0.33, 0.74)) < 0.02
        || seg(p, vec2(-0.11, 0.78), vec2(-0.16, 0.6)) < 0.024
        || seg(p, vec2(-0.16, 0.6), vec2(-0.1, 0.47)) < 0.02;
    let hem = if long { 0.13 } else { 0.36 };
    if (hem..0.56).contains(&y)
        && (x - 0.01).abs() < 0.075 + (0.56 - y) * if long { 0.14 } else { 0.4 }
    {
        if (0.54..0.56).contains(&y) || (long && (hem..hem + 0.02).contains(&y)) {
            return Some(P_GOLD);
        }
        return Some(P_WHITE);
    }
    if arm || ((0.56..0.8).contains(&y) && x.abs() < chest) {
        return Some(P_SKIN);
    }
    if (0.8..0.85).contains(&y) && (x - 0.01).abs() < 0.026 {
        return Some(P_SKIN);
    }
    let legs = seg(p, vec2(-0.02, 0.46), vec2(-0.13, 0.03)) < 0.032
        || seg(p, vec2(0.03, 0.46), vec2(0.14, 0.03)) < 0.032
        || seg(p, vec2(-0.13, 0.018), vec2(-0.04, 0.018)) < 0.018
        || seg(p, vec2(0.14, 0.018), vec2(0.24, 0.018)) < 0.018;
    legs.then_some(P_SKIN)
}

/// What is painted on the wall at (`x`, `y`) metres from the top left of a
/// scene [`BAY`] wide and 2.07 m tall: a frieze of pointed leaves, a
/// procession towards a stand of offerings under a rayed disc, columns
/// of signs, bands of colour.
fn scene(x: f32, y: f32) -> Option<[f32; 3]> {
    let p = vec2(x, y);
    // The frieze.
    if y < 0.02 {
        return Some(P_GOLD);
    }
    if y < 0.17 {
        let cellx = x / 0.14;
        let (i, f) = (cellx.floor() as i32, cellx.fract() - 0.5);
        let t = (y - 0.02) / 0.15;
        let half = 0.42 * t.powf(0.7);
        if f.abs() < half {
            if f.abs() > half - 0.07 {
                return Some(P_BLACK);
            }
            return Some([P_RED, P_BLUE, P_GREEN][i.rem_euclid(3) as usize]);
        }
        if ((0.5 - f.abs()).powi(2) + ((t - 0.3) * 1.07).powi(2)).sqrt() < 0.13 {
            return Some(P_GOLD);
        }
        return None;
    }
    for (to, paint) in
        [(0.19, Some(P_RED)), (0.2, None), (0.225, Some(P_BLUE)), (0.238, Some(P_GOLD))]
    {
        if y < to {
            return paint;
        }
    }
    // The procession.
    if y < 1.25 {
        // Signs over the figures' heads and in three columns behind them.
        if (0.26..0.33).contains(&y) && (0.62..2.2).contains(&x) {
            let c = (x - 0.62) / 0.075;
            return sign_in_cell(c.floor() as i32, 40, c.fract(), (y - 0.26) / 0.07, 921);
        }
        if (0.1..0.52).contains(&x) && (0.27..1.22).contains(&y) {
            let (c, r) = ((x - 0.1) / 0.14, (y - 0.27) / 0.136);
            if (c.fract() - 0.02).abs() < 0.02 {
                return Some(P_RED);
            }
            return sign_in_cell(c.floor() as i32, r.floor() as i32, c.fract(), r.fract(), 923);
        }
        for (k, at) in [0.86f32, 1.4, 1.94].into_iter().enumerate() {
            let (fx, fy) = ((x - at) / 0.88, (1.25 - y) / 0.88);
            if (-0.3..0.45).contains(&fx)
                && let Some(c) = figure(fx, fy, k as u32)
            {
                return Some(c);
            }
        }
        // The stand, three jars on it, the disc and its rays above.
        let cx = 2.5;
        let d = p - vec2(cx, 0.48);
        if d.length() < 0.095 {
            return Some(P_GOLD);
        }
        if d.length() < 0.112 {
            return Some(P_RED);
        }
        for k in -3..=3 {
            let a = k as f32 * 0.2;
            let dir = vec2(a.sin(), a.cos());
            if seg(p, vec2(cx, 0.48) + dir * 0.15, vec2(cx, 0.48) + dir * 0.31) < 0.007 {
                return Some(P_GOLD);
            }
        }
        for (k, dx) in [-0.12f32, 0.0, 0.12].into_iter().enumerate() {
            let j = p - vec2(cx + dx, 0.89 - 0.02 * (k % 2) as f32);
            if (j.x / 0.042).powi(2) + (j.y / 0.1).powi(2) < 1.0 {
                return Some([P_BLUE, P_RED, P_GREEN][k]);
            }
            if j.x.abs() < 0.018 && (-0.13..-0.09).contains(&j.y) {
                return Some(P_GOLD);
            }
        }
        if (0.99..1.02).contains(&y) && (x - cx).abs() < 0.22 {
            return Some(P_BLACK);
        }
        if (1.02..1.25).contains(&y) && (x - cx).abs() < 0.025 + (y - 1.02) * 0.3 {
            return Some(P_RED);
        }
        return None;
    }
    for (to, paint) in [(1.27, P_BLACK), (1.3, P_GOLD), (1.32, P_BLACK)] {
        if y < to {
            return Some(paint);
        }
    }
    // The columns of signs.
    if y < 1.92 {
        let (c, r) = (x / 0.14, (y - 1.335) / 0.145);
        if (c.fract() - 0.5).abs() > 0.47 {
            return Some(P_RED);
        }
        if !(0.0..4.0).contains(&r) {
            return None;
        }
        return sign_in_cell(c.floor() as i32, r.floor() as i32, c.fract(), r.fract(), 925);
    }
    for (to, paint) in [(1.94, P_BLACK), (1.99, P_RED), (2.01, P_GOLD), (2.05, P_BLUE)] {
        if y < to {
            return Some(paint);
        }
    }
    Some(P_BLACK)
}

/// The painted plaster of the walls (tileable across; one scene of a bay):
/// the top strip is the cornice's stripes, the rest [`scene`], worn and
/// flaked with age.
fn mural() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let mottle = fbm(u * 6.0, v * 6.0, 6, 931, 4);
        let grain = noise(u * 256.0, v * 256.0, 256, 933);
        let ground = [0.84, 0.73, 0.52].map(|k| k * (0.86 + 0.2 * mottle) * (0.96 + 0.08 * grain));
        let paint = if v < 0.08 {
            let stripe = (u * 40.0).floor() as i32;
            let f = (u * 40.0).fract();
            if !(0.08..0.92).contains(&f) || v > 0.072 {
                Some(P_GOLD)
            } else {
                Some([P_RED, P_BLUE, P_GREEN, P_BLUE][stripe.rem_euclid(4) as usize])
            }
        } else {
            scene(u * BAY, (v - 0.08) / 0.92 * 2.07)
        };
        let mut c = ground;
        if let Some(p) = paint {
            // Thin in places, and flaked away where the plaster has failed.
            let flakes = fbm(u * 14.0, v * 14.0, 14, 935, 4);
            let kept = 0.94 * (0.82 + 0.18 * grain) * (1.0 - tx::smooth(0.66, 0.74, flakes));
            c = tx::mix(ground, p, kept);
        }
        // Cracks, and soot towards the top.
        let crack = (fbm(u * 3.0, v * 3.0, 3, 937, 5) - 0.5).abs();
        if crack < 0.004 {
            c = c.map(|k| k * 0.62);
        }
        tx::to8(c.map(|k| k * (0.9 + 0.1 * tx::smooth(0.0, 0.3, v))))
    })
}

/// Sandstone in courses of big blocks (tileable; four courses, 1.6 m).
fn sandstone() -> Pixels {
    textures::image(256, |u, v| {
        let row = (v * 4.0).floor();
        let x = u * 2.0 + if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let (wx, wy) = (x.fract(), v * 4.0 - row);
        let id = row as i32 * 7 + (x.floor() as i32).rem_euclid(2);
        let tone = 0.9 + 0.16 * hash(id, 0, 941);
        // Beds of sand laid down in the stone, pits, the marks of chisels.
        let strata = fbm(u * 3.0, v * 24.0, 24, 943, 3);
        let pits = noise(u * 128.0, v * 128.0, 128, 945);
        let marks = fbm(u * 48.0 + v * 20.0, v * 12.0, 4, 947, 2);
        let mut c = [0.8, 0.64, 0.42].map(|k| {
            k * tone * (0.84 + 0.2 * strata) * (0.94 + 0.1 * pits) * (0.95 + 0.08 * marks)
        });
        let edge = (wx.min(1.0 - wx) * 2.0).min(wy.min(1.0 - wy));
        let joint = 1.0 - tx::smooth(0.0, 0.035, edge);
        c = tx::mix(c, [0.3, 0.22, 0.14], joint * 0.85);
        tx::to8(c)
    })
}

/// The floor: big flags of stone, worn smooth, sand in their joints and
/// drifted over them (tileable; 3.2 m).
fn flags() -> Pixels {
    textures::image(512, |u, v| {
        let row = (v * 4.0).floor() as i32;
        let wy = v * 4.0 - row as f32;
        // Three flags in each row, of uneven lengths.
        let cut = |j: i32| (j as f32 + 0.25 + 0.5 * hash(row, j.rem_euclid(3), 951)) / 3.0;
        let shifted = (u + row as f32 * 0.29).rem_euclid(1.0);
        let mut j = (shifted * 3.0).floor() as i32;
        if shifted < cut(j) {
            j -= 1;
        }
        let (a, b) = (cut(j), cut(j + 1) + if cut(j + 1) < cut(j) { 1.0 } else { 0.0 });
        let wx = (shifted - a).rem_euclid(1.0).min((b - shifted).rem_euclid(1.0));
        let id = row * 5 + j.rem_euclid(3);
        let tone = 0.86 + 0.22 * hash(id, 1, 953);
        let mottle = fbm(u * 8.0, v * 8.0, 8, 955, 4);
        let pits = noise(u * 200.0, v * 200.0, 200, 957);
        let mut c =
            [0.6, 0.48, 0.34].map(|k| k * tone * (0.8 + 0.3 * mottle) * (0.94 + 0.1 * pits));
        let edge = (wx * 4.0).min(wy.min(1.0 - wy));
        c = tx::mix(c, [0.26, 0.19, 0.13], (1.0 - tx::smooth(0.0, 0.03, edge)) * 0.9);
        // Sand: in the joints and in drifts.
        let drift = fbm(u * 3.0, v * 3.0, 3, 959, 4);
        let sand = tx::smooth(0.5, 0.75, drift) * 0.5 + (1.0 - tx::smooth(0.02, 0.08, edge)) * 0.35;
        tx::to8(tx::mix(c, [0.8, 0.66, 0.44], sand))
    })
}

/// The ceiling: deep blue, sown with five-armed gold stars (tileable;
/// six stars each way).
fn stars() -> Pixels {
    tx::image_wh_smooth(256, 256, |u, v| {
        let row = (v * 6.0).floor() as i32;
        let x = u * 6.0 + if row % 2 == 0 { 0.0 } else { 0.5 };
        let p = vec2(x.fract() - 0.5, v * 6.0 - row as f32 - 0.5);
        let wash = fbm(u * 5.0, v * 5.0, 5, 961, 4);
        let mut c = [0.04, 0.09, 0.27].map(|k| k * (0.75 + 0.5 * wash));
        let arm = (0..5).any(|k| {
            let a = k as f32 / 5.0 * TAU - PI / 2.0;
            seg(p, Vec2::ZERO, vec2(a.cos(), a.sin()) * 0.3) < 0.035
        });
        if arm || p.length() < 0.07 {
            c = tx::mix(c, [0.92, 0.7, 0.24], 0.9);
        }
        tx::to8(c)
    })
}

/// The paint of a column, from the capital (top) to the foot: petals on
/// the bell, rings under it, a strip of signs down the shaft, pointed
/// leaves round the foot (tileable round the column).
fn column_paint() -> Pixels {
    tx::image_wh_smooth(128, 256, |u, v| {
        let f = (u.fract() * 4.0).fract();
        let cellf = ((u * 4.0).floor() as i32).rem_euclid(4);
        let d = (f - 0.5).abs() * 2.0;
        let rings = [
            (0.2, P_GOLD),
            (0.225, P_BLUE),
            (0.24, P_GOLD),
            (0.265, P_RED),
            (0.28, P_GOLD),
            (0.305, P_BLUE),
            (0.32, P_GOLD),
        ];
        let mut c = if v < 0.02 {
            P_GOLD
        } else if v < 0.18 {
            // Petals standing round the bell.
            let t = (v - 0.02) / 0.16;
            if d > 0.92 - 0.5 * (1.0 - t).powi(3) {
                P_GOLD
            } else if d < 0.25 {
                P_RED
            } else if cellf % 2 == 0 {
                P_BLUE
            } else {
                P_GREEN
            }
        } else if let Some((_, paint)) = rings.iter().find(|(to, _)| v < *to) {
            *paint
        } else if v < 0.82 {
            let x = (u.fract() - 0.5).abs();
            if x < 0.13 {
                let (cx, r) = ((u.fract() - 0.37) / 0.26, (v - 0.33) / 0.049);
                let sign = sign_in_cell(3, r.floor() as i32, cx, r.fract(), 927);
                if x > 0.115 { P_BLUE } else { sign.unwrap_or(P_WHITE) }
            } else {
                [0.86, 0.68, 0.36]
            }
        } else if v < 0.84 {
            P_GOLD
        } else {
            let t = (v - 0.84) / 0.16;
            if d < t * 0.9 {
                if d > t * 0.9 - 0.12 {
                    P_GOLD
                } else if cellf % 2 == 0 {
                    P_RED
                } else {
                    P_BLUE
                }
            } else {
                [0.8, 0.6, 0.3]
            }
        };
        let wear = fbm(u * 8.0, v * 16.0, 8, 963, 3);
        c = c.map(|k| k * (0.82 + 0.26 * wear));
        tx::to8(c)
    })
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba};
    gradient(wall, rgb(150, 104, 58), rgb(92, 56, 30), 6);
    // The ceiling of stars and the striped cornice.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(14, 26, 70));
    for k in 0..16 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 16.0;
        draw_circle(x, wall.y + wall.h * (0.03 + 0.04 * (k % 2) as f32), 1.0, rgb(240, 190, 80));
    }
    for k in 0..40 {
        let c = [rgb(160, 50, 30), rgb(30, 60, 130), rgb(40, 110, 100), rgb(224, 170, 60)][k % 4];
        let x = wall.x + wall.w * k as f32 / 40.0;
        draw_rectangle(x, wall.y + wall.h * 0.1, wall.w / 40.0 + 0.5, wall.h * 0.05, c);
    }
    // Rows of signs on the painted wall, a dado of stone below.
    for row in 0..5 {
        let y = wall.y + wall.h * (0.2 + row as f32 * 0.1);
        for k in 0..30 {
            let x = wall.x + wall.w * (k as f32 + 0.5) / 30.0;
            let c = [rgb(60, 30, 18), rgb(140, 44, 26), rgb(30, 60, 120)][(k * 7 + row * 3) % 3];
            match (k + row * 2) % 4 {
                0 => draw_rectangle(x - 1.5, y, 3.0, 4.0, c),
                1 => draw_circle(x, y + 2.0, 1.8, c),
                2 => draw_line(x - 2.0, y + 4.0, x + 2.0, y, 1.2, c),
                _ => draw_rectangle(x - 2.0, y + 1.0, 4.0, 1.5, c),
            }
        }
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.74, wall.w, wall.h * 0.26, rgb(120, 86, 50));
    draw_line(
        wall.x,
        wall.y + wall.h * 0.74,
        wall.x + wall.w,
        wall.y + wall.h * 0.74,
        1.5,
        rgb(224, 170, 60),
    );
    // The niche and the golden coffin in it.
    let n = Rect::new(wall.x + wall.w * 0.12, wall.y + wall.h * 0.28, wall.w * 0.16, wall.h * 0.72);
    draw_rectangle(n.x - 3.0, n.y - 3.0, n.w + 6.0, n.h + 3.0, rgb(196, 150, 90));
    draw_rectangle(n.x, n.y, n.w, n.h, rgb(12, 18, 44));
    let c = vec2(n.x + n.w / 2.0, n.y + n.h * 0.2);
    quad(
        vec2(c.x - n.w * 0.3, n.y + n.h * 0.34),
        vec2(c.x + n.w * 0.3, n.y + n.h * 0.34),
        vec2(c.x + n.w * 0.2, n.y + n.h),
        vec2(c.x - n.w * 0.2, n.y + n.h),
        rgb(232, 176, 60),
    );
    draw_circle(c.x, c.y + n.h * 0.04, n.w * 0.3, rgb(30, 60, 130));
    draw_circle(c.x, c.y + n.h * 0.06, n.w * 0.19, rgb(240, 190, 80));
    for k in 0..3 {
        let y = n.y + n.h * (0.5 + k as f32 * 0.15);
        draw_line(c.x - n.w * 0.26, y, c.x + n.w * 0.26, y, 1.5, rgb(30, 60, 130));
    }
    // Two painted columns with flared capitals.
    for sx in [0.34f32, 0.93] {
        let x = wall.x + wall.w * sx;
        let (top, w) = (wall.y + wall.h * 0.15, wall.w * 0.035);
        draw_rectangle(x - w / 2.0, top, w, wall.y + wall.h - top, rgb(214, 170, 96));
        quad(
            vec2(x - w, top),
            vec2(x + w, top),
            vec2(x + w / 2.0, top + wall.h * 0.14),
            vec2(x - w / 2.0, top + wall.h * 0.14),
            rgb(40, 110, 100),
        );
        for (k, c) in
            [rgb(160, 50, 30), rgb(30, 60, 130), rgb(224, 170, 60)].into_iter().enumerate()
        {
            draw_rectangle(
                x - w / 2.0,
                top + wall.h * (0.15 + 0.03 * k as f32),
                w,
                wall.h * 0.02,
                c,
            );
        }
    }
    // A brazier burning, its light on the wall.
    let b = vec2(wall.x + wall.w * 0.7, wall.y + wall.h * 0.78);
    draw_circle(b.x, b.y - 6.0, wall.h * 0.3, rgba(255, 150, 50, 0.16));
    draw_circle(b.x, b.y - 6.0, wall.h * 0.16, rgba(255, 170, 60, 0.2));
    draw_line(b.x - 4.0, b.y + wall.h * 0.22, b.x, b.y, 1.5, rgb(110, 76, 36));
    draw_line(b.x + 4.0, b.y + wall.h * 0.22, b.x, b.y, 1.5, rgb(110, 76, 36));
    quad(
        vec2(b.x - 7.0, b.y - 3.0),
        vec2(b.x + 7.0, b.y - 3.0),
        vec2(b.x + 3.0, b.y + 2.0),
        vec2(b.x - 3.0, b.y + 2.0),
        rgb(140, 96, 44),
    );
    draw_ellipse(b.x, b.y - 8.0, 4.5, 7.0, 0.0, rgb(255, 140, 40));
    draw_ellipse(b.x, b.y - 6.5, 2.5, 4.5, 0.0, rgb(255, 220, 120));
    // The floor of flags.
    gradient(floor, rgb(120, 92, 60), rgb(70, 50, 32), 4);
    for k in 1..4 {
        let y = floor.y + floor.h * k as f32 / 4.0;
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(40, 26, 14, 0.6));
        for j in 0..6 {
            let x = floor.x + floor.w * (j as f32 + 0.3 + 0.4 * (k % 2) as f32) / 6.0;
            draw_line(x, y - floor.h / 4.0, x, y, 1.0, rgba(40, 26, 14, 0.5));
        }
    }
    // The gilded beam and its bronze bells.
    let y = wall.y + wall.h * 0.36;
    draw_rectangle(table_c.x - table_w * 0.36, y - 9.0, table_w * 0.72, 3.0, rgb(232, 176, 60));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        let s = table_w * 0.08;
        draw_line(x, y - 6.0, x, y - s * 0.7, 1.0, rgb(232, 176, 60));
        quad(
            vec2(x - s * 0.3, y - s * 0.7),
            vec2(x + s * 0.3, y - s * 0.7),
            vec2(x + s, y),
            vec2(x - s, y),
            rgb(128, 86, 40),
        );
        draw_ellipse(x, y + 1.0, s * 0.9, s * 0.25, 0.0, rgb(255, 210, 130));
    }
    for sx in [-1.0f32, 1.0] {
        let x = table_c.x + sx * table_w * 0.26;
        draw_line(x, wall.y, x, y - 9.0, 1.0, rgb(232, 176, 60));
    }
}
