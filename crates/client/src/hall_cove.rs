//! Smugglers' cove: a sea cave: a ship at anchor in the turquoise water,
//! chests of treasure, barrels, torches, the mouth of the cave on the sunset.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The table stands on a timber quay inside a great sea cave whose rock
//! goes far beyond the usual walls: on one long side the quay drops to
//! glowing water where a sloop lies moored under the high roof, at one end
//! the cave opens on the sea at sunset, and the landward side is sand piled
//! with the smugglers' store, a tunnel going up into the rock and a ledge
//! with a winch. Nothing lies below the floor inside the room itself, but
//! the water does outside it, so the floor is not a mirror.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, add_glow, cell, lamp_xs, light, rgb, smooth, table_lights,
};
use crate::living::Fire;
use crate::living::{Kind, View, Water};
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, detailed, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.0;

/// The level of the water under the quay.
const WATER: f32 = -0.7;
/// Where the quay ends over the water (the ship's side) and where its
/// boards give way to sand (the landward side).
const EDGE: f32 = 3.0;
const SAND: f32 = -1.75;
/// The cave runs from beyond its mouth to its inner end.
const X0: f32 = -7.2;
const X1: f32 = 6.7;
/// The rock ring of the mouth, the inner end wall, the painted sunset.
const MOUTH: f32 = -6.55;
const END: f32 = 5.95;
const FAR: f32 = -17.0;
/// Where the lanterns stand on their posts along the quay's edge.
const QUAY_LANTERNS: [f32; 2] = [-5.15, 5.15];
/// The ship's middle line.
const SHIP_Z: f32 = 5.05;

const TAR: Color = Color::new(0.22, 0.19, 0.17, 1.0);
const OAK: Color = Color::new(0.74, 0.62, 0.5, 1.0);
const OAK_DARK: Color = Color::new(0.46, 0.37, 0.3, 1.0);
const IRON: Color = Color::new(0.09, 0.085, 0.08, 1.0);
const GOLD: Color = Color::new(0.95, 0.72, 0.22, 1.0);
const HEMP: Color = Color::new(0.62, 0.5, 0.32, 1.0);
const CANVAS: Color = Color::new(0.9, 0.84, 0.7, 1.0);
const BRASS_C: Color = Color::new(0.8, 0.6, 0.26, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.1, 0.09, 0.07)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.12, Color::new(1.0, 0.82, 0.55, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The hall's light for a cave larger than the room: [`Lighting::at`]
/// darkens everything near the usual walls and ceiling, which here are
/// open air, so that share is taken out and only the dark of the ground
/// (the quay, the sand or the water) is put back.
struct Bake<'a> {
    lit: &'a Lighting,
    gloss: bool,
}

impl Bake<'_> {
    fn at(&self, p: Vec3, n: Vec3) -> Vec3 {
        let l = self.lit.at(p, n);
        let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
        let old = 0.55
            + 0.45
                * smooth(0.0, 0.45, p.y).min(smooth(0.0, 0.5, to_wall)).min(smooth(
                    0.0,
                    0.35,
                    HEIGHT - p.y,
                ));
        let ground = if p.z > EDGE || p.x < -HX { WATER } else { 0.0 };
        let new = 0.6 + 0.4 * smooth(0.0, 0.5, p.y - ground);
        // The light is tone mapped (1 - exp(-c)): scale `c`, not the result.
        let k = new / old;
        vec3(1.0 - (1.0 - l.x).powf(k), 1.0 - (1.0 - l.y).powf(k), 1.0 - (1.0 - l.z).powf(k))
    }

    /// Bakes the light into `mb` and adds it, glossy (High, Ultra) if
    /// `gloss` is given.
    fn put(
        &self,
        kit: &mut Kit,
        mut mb: MeshBuilder,
        tex: Option<usize>,
        gloss: Option<(f32, f32, f32)>,
    ) {
        mb.bake(|p, n| self.at(p, n));
        let surface = match gloss {
            Some((specular, shininess, coat)) if self.gloss => {
                Surface::baked(specular, shininess, coat)
            }
            _ => Surface::UNLIT,
        };
        kit.add_baked(mb, tex, surface, Layer::Solid);
    }
}

// --- The cave's shape ----------------------------------------------------------

/// The cave's cross-section, the same all along it: (z, y) from the foot
/// of the landward wall, over the roof, down the far wall into the water.
const SECTION: [(f32, f32); 11] = [
    (-4.25, -0.15),
    (-4.38, 1.5),
    (-4.05, 2.95),
    (-2.6, 3.95),
    (0.0, 4.95),
    (2.8, 6.4),
    (5.2, 7.3),
    (7.6, 6.7),
    (9.2, 4.7),
    (9.9, 1.9),
    (9.8, -1.1),
];

/// A smooth curve through `points`, `t` going 0..1 along it.
fn curve(points: &[(f32, f32)], t: f32) -> Vec2 {
    let n = points.len() as i32;
    let f = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (f.floor() as i32).min(n - 2);
    let u = f - i as f32;
    let p = |k: i32| {
        let (x, y) = points[k.clamp(0, n - 1) as usize];
        vec2(x, y)
    };
    let (p0, p1, p2, p3) = (p(i - 1), p(i), p(i + 1), p(i + 2));
    0.5 * (2.0 * p1
        + (p2 - p0) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u * u
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u * u * u)
}

/// The tunnel's opening in the landward wall: from, to along the cave,
/// and its height.
const TUNNEL: (f32, f32, f32) = (-3.45, -2.1, 2.15);

/// A point of the cave's rock: `x` along it, `t` round its section (0..1).
/// The rock swells and hollows; it is kept smooth round the tunnel.
fn cave(x: f32, t: f32) -> Vec3 {
    relief(x, t).0
}

/// [`cave`], and how far the rock stands in (1) or lies back (0) there.
fn relief(x: f32, t: f32) -> (Vec3, f32) {
    let p = curve(&SECTION, t);
    let d = curve(&SECTION, t + 0.004) - curve(&SECTION, t - 0.004);
    let inward = vec2(d.y, -d.x).normalize_or_zero();
    let big = fbm(x * 0.42 + 9.0, t * 7.0, 64, 701, 3) - 0.5;
    let mid = fbm(x * 1.05 + 3.0, t * 17.0, 64, 727, 3) - 0.5;
    let small = fbm(x * 2.2, t * 40.0, 64, 709, 2) - 0.5;
    let near = vec2((TUNNEL.0 - x).max(x - TUNNEL.1).max(0.0), (p.y - TUNNEL.2).max(0.0));
    let calm = if t < 0.3 { smooth(0.0, 0.9, near.length()) } else { 1.0 };
    let q = p + inward * (big * 1.1 + mid * 0.75 + small * 0.2) * calm;
    let at = vec3(x + (noise(x * 0.9, t * 12.0, 64, 719) - 0.5) * 0.3 * calm, q.y, q.x);
    (at, (0.5 + big * 0.9 + mid * 1.6 + small * 0.8).clamp(0.0, 1.0))
}

/// Where the section passes the height `y` on the landward wall.
fn wall_t(y: f32) -> f32 {
    let mut t = 0.0;
    while t < 0.3 && curve(&SECTION, t).y < y {
        t += 0.002;
    }
    t
}

/// The point of the roof over (`x`, `z`).
fn roof(x: f32, z: f32) -> Vec3 {
    let mut best = (f32::MAX, 0.5);
    for k in 0..=160 {
        let t = 0.18 + 0.72 * k as f32 / 160.0;
        let d = (cave(x, t).z - z).abs();
        if d < best.0 {
            best = (d, t);
        }
    }
    cave(x, best.1)
}

/// The height of the plain section over `z` (the end walls fill it).
fn section_height(z: f32) -> f32 {
    let mut y = WATER;
    for k in 0..=200 {
        let p = curve(&SECTION, k as f32 / 200.0);
        if (p.x - z).abs() < 0.12 {
            y = y.max(p.y);
        }
    }
    y
}

/// The ground under `z`: the quay and the sand, or the bed under the water.
fn ground(z: f32) -> f32 {
    if z > EDGE { WATER - 0.4 } else { 0.0 }
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// The meshes the cove is made of, one for each texture and finish.
#[derive(Default)]
struct Parts {
    /// Weathered boards.
    timber: MeshBuilder,
    rock: MeshBuilder,
    /// The atlas: canvas, the chart, the flag, the marks on the crates.
    cloth: MeshBuilder,
    plain: MeshBuilder,
    iron: MeshBuilder,
    gold: MeshBuilder,
    gems: MeshBuilder,
    glow: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
}

/// How much detail the quality allows.
#[derive(Clone, Copy)]
struct Detail {
    round: u32,
    medium: bool,
    high: bool,
}

/// A ball with one texture coordinate for all of it.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color, uv: Vec2) {
    let rings = (segs / 2).max(2);
    let first = mb.len() as u16;
    for j in 0..=rings {
        let (sp, cp) = (j as f32 / rings as f32 * PI).sin_cos();
        for k in 0..=segs {
            let (sa, ca) = (k as f32 / segs as f32 * TAU).sin_cos();
            let n = vec3(sp * ca, cp, sp * sa);
            mb.push(c + n * r, uv, n, color);
        }
    }
    let row = segs as u16 + 1;
    for j in 0..rings as u16 {
        for k in 0..segs as u16 {
            let a = first + j * row + k;
            mb.indices.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
}

/// A turned shape along any axis: from `a` along `dir`, `profile` being
/// (distance, radius) pairs; closed with flat ends. Its texture runs
/// along it (the grain of a spar, the staves of a barrel).
fn spindle(
    mb: &mut MeshBuilder,
    a: Vec3,
    dir: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
) {
    let dir = dir.normalize_or_zero();
    let side = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = dir.cross(side).normalize_or_zero();
    let v = dir.cross(u);
    let n = profile.len();
    let slope = |i: usize| {
        let (p, q) = (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)]);
        vec2(q.0 - p.0, p.1 - q.1).normalize_or_zero()
    };
    let first = mb.len() as u16;
    for k in 0..=segs {
        let (sin, cos) = (k as f32 / segs as f32 * TAU).sin_cos();
        let out = u * cos + v * sin;
        for (i, &(t, r)) in profile.iter().enumerate() {
            let s = slope(i);
            let normal = (out * s.x + dir * s.y).normalize_or_zero();
            mb.push(a + dir * t + out * r, vec2(t, k as f32 / segs as f32 * 2.0), normal, color);
        }
    }
    let stride = n as u16;
    for k in 0..segs as u16 {
        for i in 0..stride - 1 {
            let p = first + k * stride + i;
            let q = p + stride;
            mb.indices.extend_from_slice(&[p, p + 1, q + 1, p, q + 1, q]);
        }
    }
    let (t0, r0) = profile[0];
    let (t1, r1) = profile[n - 1];
    if r0 > 1e-4 {
        disc_facing(mb, a + dir * t0, -dir, r0, segs, color);
    }
    if r1 > 1e-4 {
        disc_facing(mb, a + dir * t1, dir, r1, segs, color);
    }
}

/// A round timber between two points, its texture taken along the middle
/// of a board (a plain [`tube`] would take one dark point of a gap).
fn log(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color) {
    let first = mb.len();
    tube(mb, a, b, r, segs, color);
    for v in &mut mb.vertices[first..] {
        let p = v.position;
        v.uv = vec2((p.x + p.y + p.z) * 0.4, 0.085);
    }
}

/// A turn of rope (or a thin ring) lying flat round `c`.
fn coil(mb: &mut MeshBuilder, c: Vec3, radius: f32, r: f32, segs: u32, color: Color) {
    let at = |k: u32| {
        let a = k as f32 / segs as f32 * TAU;
        c + vec3(a.cos(), 0.0, a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, at(k), at(k + 1), r, 4, color);
    }
}

/// A rope hanging between two points, sagging `sag` in the middle.
fn rope(mb: &mut MeshBuilder, a: Vec3, b: Vec3, sag: f32, r: f32, steps: u32, color: Color) {
    let at = |k: u32| {
        let t = k as f32 / steps as f32;
        a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t)
    };
    for k in 0..steps {
        tube(mb, at(k), at(k + 1), r, 4, color);
    }
}

/// A flame: three crossed tongues, yellow at the root and red at the tip.
fn flame(mb: &mut MeshBuilder, at: Vec3, h: f32, w: f32) {
    let from = mb.indices.len();
    for k in 0..3 {
        let a = k as f32 * 1.05;
        let across = vec3(a.cos(), 0.0, a.sin()) * w;
        let lean = vec3((a * 2.3).sin(), 0.0, (a * 1.7).cos()) * w * 0.3;
        let tall = h * (1.0 - k as f32 * 0.16);
        let low = rgb(255, 214, 110);
        let mid = rgb(255, 150, 40);
        let tip = rgb(240, 84, 24);
        let p = [
            (at - across * 0.6, low),
            (at + across * 0.6, low),
            (at + across + Vec3::Y * tall * 0.35, mid),
            (at - across + Vec3::Y * tall * 0.35, mid),
            (at + lean + across * 0.3 + Vec3::Y * tall * 0.75, mid),
            (at + lean - across * 0.3 + Vec3::Y * tall * 0.75, mid),
            (at + lean * 2.0 + Vec3::Y * tall, tip),
        ];
        let i: Vec<u16> = p.iter().map(|(q, c)| mb.push(*q, Vec2::ZERO, Vec3::Y, *c)).collect();
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        mb.indices.extend_from_slice(&[i[3], i[2], i[4], i[3], i[4], i[5], i[5], i[4], i[6]]);
    }
    let fire = if h > 0.1 { Fire::torch(at, h * 1.3, w * 1.9) } else { Fire::candle(at) };
    mb.burns(from, fire);
}

/// An iron torch on the rock at `at`, standing out along `n`: a bracket, a
/// basket and its flame. Returns where the flame burns.
fn torch(parts: &mut Parts, at: Vec3, n: Vec3) -> Vec3 {
    let head = at + n * 0.34 + Vec3::Y * 0.2;
    tube(&mut parts.iron, at - n * 0.25, at + n * 0.3, 0.016, 5, IRON);
    tube(&mut parts.iron, at + n * 0.3, head - Vec3::Y * 0.16, 0.016, 5, IRON);
    tube(&mut parts.iron, at - n * 0.25 - Vec3::Y * 0.3, at + n * 0.22, 0.012, 4, IRON);
    parts.iron.lathe(
        head - Vec3::Y * 0.17,
        &[(0.0, 0.02), (0.05, 0.045), (0.2, 0.085), (0.21, 0.07)],
        8,
        tone(IRON, 1.4),
    );
    parts.plain.lathe(head, &[(0.0, 0.065), (0.04, 0.05), (0.06, 0.0)], 8, rgb(60, 30, 14));
    flame(&mut parts.glow, head + Vec3::Y * 0.02, 0.36, 0.075);
    let from = parts.glow.indices.len();
    ball(
        &mut parts.glow,
        head + Vec3::Y * 0.07,
        vec3(0.045, 0.075, 0.045),
        6,
        rgb(255, 236, 160),
        Vec2::ZERO,
    );
    // (The heart of the still flame goes with it.)
    parts.glow.burns(from, Fire::torch(head + Vec3::Y * 0.02, 0.26, 0.1));
    parts.halos.push((head + Vec3::Y * 0.16, 0.5, Color::new(1.0, 0.55, 0.2, 0.55)));
    head + Vec3::Y * 0.16
}

/// A ship's lantern: a brass cage round a glass that glows, hung at `top`.
fn lantern(parts: &mut Parts, top: Vec3, size: f32, segs: u32) -> Vec3 {
    let s = size;
    let c = top - Vec3::Y * s * 1.5;
    parts.gold.lathe(
        top - Vec3::Y * s * 0.9,
        &[(0.0, s * 0.62), (s * 0.12, s * 0.5), (s * 0.5, s * 0.16), (s * 0.62, s * 0.2)],
        segs,
        BRASS_C,
    );
    coil(
        &mut parts.gold,
        top - Vec3::Y * s * 0.3 + Vec3::Y * s * 0.3,
        s * 0.16,
        s * 0.04,
        8,
        BRASS_C,
    );
    parts.gold.lathe(
        top - Vec3::Y * s * 2.25,
        &[(0.0, s * 0.3), (s * 0.06, s * 0.6), (s * 0.16, s * 0.6)],
        segs,
        BRASS_C,
    );
    parts.glow.lathe(
        top - Vec3::Y * s * 2.1,
        &[(0.0, s * 0.42), (s * 0.6, s * 0.5), (s * 1.2, s * 0.42)],
        segs,
        rgb(255, 206, 120),
    );
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let out = vec3(a.cos(), 0.0, a.sin()) * s * 0.56;
        tube(
            &mut parts.gold,
            top - Vec3::Y * s * 2.1 + out,
            top - Vec3::Y * s * 0.9 + out,
            s * 0.035,
            4,
            BRASS_C,
        );
    }
    parts.halos.push((c, size * 3.2, Color::new(1.0, 0.72, 0.36, 0.5)));
    c
}

/// A barrel standing at `at` (or lying along `dir`): staves, a bulge, hoops.
fn barrel(parts: &mut Parts, at: Vec3, dir: Vec3, (r, h): (f32, f32), segs: u32, color: Color) {
    let profile = [
        (0.0, r * 0.8),
        (h * 0.02, r * 0.84),
        (h * 0.25, r * 0.97),
        (h * 0.5, r),
        (h * 0.75, r * 0.97),
        (h * 0.98, r * 0.84),
        (h, r * 0.8),
    ];
    spindle(&mut parts.timber, at, dir, &profile, segs, color);
    let dir = dir.normalize_or_zero();
    // The heads sit a little inside the chime.
    for t in [0.12f32, 0.3, 0.7, 0.88] {
        let k = r * (0.84 + 0.16 * (1.0 - (2.0 * t - 1.0).powi(2))) + 0.004;
        spindle(
            &mut parts.iron,
            at + dir * (h * t - 0.02),
            dir,
            &[(0.0, k), (0.04, k)],
            segs,
            IRON,
        );
    }
}

/// A crate of boards with battens on its edges; `mark` paints the
/// smugglers' mark on the side facing +Z (before the turn `yaw`).
fn crate_box(parts: &mut Parts, at: Vec3, size: Vec3, yaw: f32, color: Color, mark: bool) {
    let c = at + Vec3::Y * size.y / 2.0;
    parts.timber.cuboid(c, size, yaw, color, 0.9);
    let rot = Quat::from_rotation_y(yaw);
    let dark = tone(color, 0.72);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let p = c + rot * vec3(sx * (size.x / 2.0 - 0.02), 0.0, sz * (size.z / 2.0 - 0.02));
            parts.timber.cuboid(p, vec3(0.06, size.y + 0.012, 0.06), yaw, dark, 0.9);
        }
    }
    for sy in [-1.0f32, 1.0] {
        let p = c + Vec3::Y * sy * (size.y / 2.0 - 0.025);
        parts.timber.cuboid(p, vec3(size.x + 0.014, 0.05, size.z + 0.014), yaw, dark, 0.9);
    }
    if mark {
        let k = size.x.min(size.y) * 0.56;
        let first = parts.cloth.len();
        board(
            &mut parts.cloth,
            c + rot * vec3(0.0, 0.0, size.z / 2.0 + 0.009),
            rot * Vec3::X,
            Vec3::Y,
            k,
            k,
            WHITE,
        );
        remap(&mut parts.cloth, first, MARK);
    }
}

/// A part of the atlas: (u0, v0, u1, v1).
type Part = (f32, f32, f32, f32);
const CHART: Part = (0.0, 0.0, 0.5, 0.5);
const FLAG: Part = (0.5, 0.0, 1.0, 0.25);
const MARK: Part = (0.5, 0.25, 0.75, 0.5);
const WEAVE: Part = (0.02, 0.52, 0.98, 0.98);

/// Moves the texture coordinates (0..1) of the vertices from `first` on
/// into the part `part` of the atlas.
fn remap(mb: &mut MeshBuilder, first: usize, part: Part) {
    for v in &mut mb.vertices[first..] {
        v.uv = vec2(
            part.0 + (part.2 - part.0) * v.uv.x.clamp(0.0, 1.0),
            part.1 + (part.3 - part.1) * v.uv.y.clamp(0.0, 1.0),
        );
    }
}

/// A point of the canvas weave for plain cloth (sails, sacks, hammocks).
fn weave(k: f32, j: f32) -> Vec2 {
    vec2(
        WEAVE.0 + (WEAVE.2 - WEAVE.0) * k.rem_euclid(1.0),
        WEAVE.1 + (WEAVE.3 - WEAVE.1) * j.rem_euclid(1.0),
    )
}

/// A boulder: a ball of rock pushed in and out.
fn boulder(mb: &mut MeshBuilder, c: Vec3, r: Vec3, seed: u32, segs: u32, color: Color) {
    let first = mb.len();
    ball(mb, c, r, segs, color, Vec2::ZERO);
    for v in &mut mb.vertices[first..] {
        let n = v.normal.truncate();
        let k = 0.78 + 0.5 * fbm(n.x * 1.7 + 5.0, n.y * 1.7 + n.z * 1.3 + 5.0, 64, seed, 3);
        v.position = c + n * r * k;
        v.uv = vec2(v.position.x + v.position.z, v.position.y) * 0.4;
    }
}

/// A chest: iron-bound oak with a round lid, open on its gold or shut.
fn chest(parts: &mut Parts, at: Vec3, yaw: f32, size: Vec3, open: bool, seed: i32, d: Detail) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x * size.x, y * size.y, z * size.z);
    let wood = rgb(150, 96, 52);
    parts.timber.cuboid(p(0.0, 0.5, 0.0), size, yaw, wood, 1.2);
    // The lid: half a barrel along the chest, hinged at the back.
    let lid = |parts: &mut Parts, hinge: Vec3, lift: f32| {
        let n = if d.high { 8 } else { 5 };
        let along = rot * Vec3::X * size.x;
        let tilt = Quat::from_axis_angle(rot * Vec3::X, -lift);
        let first = parts.timber.len() as u16;
        for k in 0..=n {
            let a = k as f32 / n as f32 * PI;
            let out =
                rot * (tilt * vec3(0.0, a.sin() * size.z * 0.42, size.z * (0.5 - 0.5 * a.cos())));
            let normal = rot * (tilt * vec3(0.0, a.sin(), -a.cos()));
            for s in [-0.5f32, 0.5] {
                let uv = vec2(s * size.x * 1.2, k as f32 * 0.12);
                parts.timber.push(hinge + along * s + out, uv, normal, wood);
            }
        }
        for k in 0..n as u16 {
            let i = first + k * 2;
            parts.timber.indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
        }
        // Its ends, and the iron straps over it.
        for s in [-0.5f32, 0.5] {
            let c = parts.timber.push(
                hinge + along * s + rot * (tilt * vec3(0.0, 0.0, size.z * 0.5)),
                Vec2::ZERO,
                rot * Vec3::X * s * 2.0,
                tone(wood, 0.8),
            );
            for k in 0..n as u16 {
                let i = first + k * 2 + if s > 0.0 { 1 } else { 0 };
                parts.timber.indices.extend_from_slice(&[c, i, i + 2]);
            }
        }
        for s in [-0.3f32, 0.3] {
            let mut prev = None;
            for k in 0..=n {
                let a = k as f32 / n as f32 * PI;
                let out = rot
                    * (tilt
                        * vec3(0.0, a.sin() * size.z * 0.435, size.z * (0.5 - 0.515 * a.cos())));
                let q = hinge + along * s + out;
                if let Some(pq) = prev {
                    tube(&mut parts.iron, pq, q, 0.014, 4, IRON);
                }
                prev = Some(q);
            }
        }
    };
    let hinge = p(0.0, 1.0, -0.5);
    lid(parts, hinge, if open { 1.9 } else { 0.0 });
    // Iron straps round the body, corner plates, a lock and handles.
    for x in [-0.3f32, 0.3] {
        parts.iron.cuboid(
            p(x, 0.5, 0.0),
            vec3(0.035, size.y + 0.01, size.z + 0.014),
            yaw,
            IRON,
            1.0,
        );
    }
    parts.iron.cuboid(
        p(0.0, 0.04, 0.0),
        vec3(size.x + 0.014, 0.06, size.z + 0.014),
        yaw,
        IRON,
        1.0,
    );
    parts.gold.cuboid(
        p(0.0, 0.8, 0.5) + rot * Vec3::Z * 0.012,
        vec3(0.08, 0.1, 0.02),
        yaw,
        BRASS_C,
        1.0,
    );
    for s in [-1.0f32, 1.0] {
        let c = p(s * 0.5, 0.6, 0.0) + rot * Vec3::X * s * 0.02;
        hoop_side(&mut parts.iron, c, rot * Vec3::X, 0.05);
    }
    if !open {
        return;
    }
    // The gold: a heap of coins to the brim, loose coins, cups and jewels.
    let top = p(0.0, 0.93, 0.0);
    let first = parts.gold.len();
    ball(
        &mut parts.gold,
        top,
        vec3(size.x * 0.46, size.y * 0.3, size.z * 0.44),
        d.round.max(10),
        GOLD,
        Vec2::ZERO,
    );
    for v in &mut parts.gold.vertices[first..] {
        let q = v.position;
        let bump = noise(q.x * 30.0, q.z * 30.0, 64, 733 + seed as u32);
        v.position.y += (bump - 0.5) * 0.03;
        // The heap is dull under the bright coins that lie on it.
        let k = 0.5 + 0.35 * bump;
        v.color = [(205.0 * k) as u8, (128.0 * k) as u8, (30.0 * k) as u8, 255];
    }
    if !d.medium {
        return;
    }
    let coins = if d.high { 60 } else { 24 };
    for k in 0..coins {
        let (a, r) = (hash(k, seed, 739) * TAU, hash(k, seed, 743).sqrt());
        let h = size.y * 0.3 * (1.0 - r * r).max(0.0).sqrt();
        let c =
            top + rot * vec3(a.cos() * r * size.x * 0.44, h + 0.012, a.sin() * r * size.z * 0.42);
        let tilt = vec3(hash(k, seed, 751) - 0.5, 1.0, hash(k, seed, 757) - 0.5).normalize();
        disc_facing(
            &mut parts.gold,
            c,
            tilt,
            0.026,
            8,
            tone(GOLD, 0.75 + 0.4 * hash(k, seed, 761)),
        );
    }
    // Coins spilt on the sand before the chest.
    for k in 0..coins / 4 {
        let c = p(hash(k, seed, 769) * 1.4 - 0.7, 0.0, 0.58 + hash(k, seed, 773) * 0.3)
            + Vec3::Y * 0.006;
        disc_facing(&mut parts.gold, c, Vec3::Y, 0.022, 8, GOLD);
    }
    let jewels = [
        rgb(220, 30, 50),
        rgb(30, 150, 240),
        rgb(40, 210, 110),
        rgb(200, 80, 230),
        rgb(240, 240, 250),
    ];
    for k in 0..if d.high { 9 } else { 4 } {
        let (a, r) = (hash(k, seed, 787) * TAU, hash(k, seed, 797).sqrt() * 0.8);
        let h = size.y * 0.3 * (1.0 - r * r).max(0.0).sqrt();
        let c =
            top + rot * vec3(a.cos() * r * size.x * 0.44, h + 0.02, a.sin() * r * size.z * 0.42);
        ball(
            &mut parts.gems,
            c,
            Vec3::splat(0.022),
            4,
            jewels[k as usize % jewels.len()],
            Vec2::ZERO,
        );
    }
    // A goblet standing in the gold, and a string of pearls over the rim.
    parts.gold.lathe(
        top + rot * vec3(size.x * 0.22, size.y * 0.2, -size.z * 0.12),
        &[(0.0, 0.04), (0.012, 0.04), (0.02, 0.012), (0.08, 0.012), (0.1, 0.04), (0.17, 0.052)],
        10,
        tone(GOLD, 1.1),
    );
    if d.high {
        for k in 0..12 {
            let t = k as f32 / 11.0;
            let c = p(-0.28 + t * 0.2, 1.0 - (t * 0.5).powi(2), 0.5 + 0.02 + t * 0.03);
            ball(
                &mut parts.gems,
                c - Vec3::Y * t * 0.16,
                Vec3::splat(0.012),
                4,
                rgb(240, 236, 226),
                Vec2::ZERO,
            );
        }
    }
}

/// A ring standing out from a face whose normal is `n` (a handle).
fn hoop_side(mb: &mut MeshBuilder, c: Vec3, n: Vec3, r: f32) {
    let side = n.cross(Vec3::Y).normalize_or_zero();
    let at = |k: u32| {
        let a = k as f32 / 8.0 * TAU;
        c + side * a.cos() * r + Vec3::Y * (a.sin() * r - r)
    };
    for k in 0..8 {
        tube(mb, at(k), at(k + 1), 0.008, 4, IRON);
    }
}

// --- The ship ------------------------------------------------------------------

/// A hull: a shape lofted from its stern to its stem.
struct Hull {
    /// The middle of the stern at the waterline, and the way to the bow.
    stern: Vec3,
    fwd: Vec3,
    len: f32,
    /// Half its breadth amidships.
    beam: f32,
    /// The gunwale above the water amidships, and how much more at the
    /// stern and at the bow.
    free: f32,
    rise: (f32, f32),
    /// Its depth under the water.
    depth: f32,
    /// The stern's breadth, as a share of the beam.
    transom: f32,
}

impl Hull {
    fn side(&self) -> Vec3 {
        Vec3::Y.cross(self.fwd).normalize_or_zero()
    }

    fn breadth(&self, s: f32) -> f32 {
        let m = 0.42;
        if s < m {
            self.beam * (self.transom + (1.0 - self.transom) * (FRAC_PI_2 * s / m).sin())
        } else {
            self.beam * (FRAC_PI_2 * (s - m) / (1.0 - m)).cos().max(0.0).powf(0.75)
        }
    }

    /// The gunwale's height over the water at `s` (0 the stern, 1 the bow).
    fn gunwale(&self, s: f32) -> f32 {
        self.free
            + self.rise.0 * ((0.35 - s) / 0.35).max(0.0).powi(2)
            + self.rise.1 * ((s - 0.5) / 0.5).max(0.0).powi(2)
    }

    /// A point of the shell: `v` from the gunwale (0) down to the keel (1)
    /// on the side `side` (-1 or 1).
    fn point(&self, s: f32, v: f32, side: f32) -> Vec3 {
        let g = self.gunwale(s);
        let y = g - (g + self.depth) * v;
        let b = self.breadth(s) * (1.0 - v.powf(2.4)).max(0.0).powf(0.55);
        let rake = (1.0 - s).powi(4) * v * 0.06 - s.powi(4) * v * 0.16;
        self.stern + self.fwd * self.len * (s + rake) + Vec3::Y * y + self.side() * side * b
    }

    /// A point of the deck, `drop` under the gunwale: `w` from one side
    /// (-1) to the other (1).
    fn deck(&self, s: f32, drop: f32, w: f32) -> Vec3 {
        let g = self.gunwale(s);
        let v = drop / (g + self.depth);
        let (a, b) = (self.point(s, v, -1.0), self.point(s, v, 1.0));
        a.lerp(b, w * 0.5 + 0.5)
    }

    /// The shell, both sides, painted by `paint(height over the water)`.
    fn shell(&self, mb: &mut MeshBuilder, (ns, nv): (u32, u32), paint: impl Fn(f32, f32) -> Color) {
        // Rows close under the gunwale, so the strakes painted there
        // have sharp edges; `nv` more rows from there down to the keel.
        let band = [0.0f32, 0.1, 0.105, 0.3, 0.305];
        let rows: Vec<f32> = band
            .iter()
            .map(|d| d / (self.free + self.depth))
            .chain((1..=nv).map(|j| 0.12 + 0.88 * j as f32 / nv as f32))
            .collect();
        let nv = rows.len() as u32 - 1;
        for side in [-1.0f32, 1.0] {
            let first = mb.len() as u16;
            for i in 0..=ns {
                let s = i as f32 / ns as f32;
                for (j, &v) in rows.iter().enumerate() {
                    let p = self.point(s, v, side);
                    let e = 0.01;
                    let ds = self.point((s + e).min(1.0), v, side)
                        - self.point((s - e).max(0.0), v, side);
                    let dv = self.point(s, (v + e).min(1.0), side)
                        - self.point(s, (v - e).max(0.0), side);
                    let mut n = ds.cross(dv).normalize_or_zero();
                    if n.dot(self.side() * side) < 0.0 {
                        n = -n;
                    }
                    let h = p.y - self.stern.y;
                    let uv = vec2(s * self.len * 0.6, h * 0.9);
                    let under = band.get(j).map_or(1.0, |d| d * self.gunwale(s) / self.free);
                    mb.push(p, uv, n, paint(h, under - if j % 2 == 1 { 0.01 } else { 0.0 }));
                }
            }
            let row = nv as u16 + 1;
            for i in 0..ns as u16 {
                for j in 0..nv as u16 {
                    let a = first + i * row + j;
                    mb.indices.extend_from_slice(&[a, a + row, a + row + 1, a, a + row + 1, a + 1]);
                }
            }
        }
    }

    /// The flat stern between the two sides, `back` behind the shell.
    fn stern_at(&self, v: f32, w: f32, back: f32) -> Vec3 {
        let (a, b) = (self.point(0.0, v, -1.0), self.point(0.0, v, 1.0));
        a.lerp(b, w * 0.5 + 0.5) - self.fwd * back
    }
}

/// The sloop moored along the quay: a black hull with an ochre strake, a
/// deck with a cabin and a hatch, a mast with its furled sails and rigging,
/// a bowsprit, stern windows and lanterns, the flag at the masthead.
fn ship(parts: &mut Parts, d: Detail) -> Vec<Vec3> {
    let hull = Hull {
        stern: vec3(4.45, WATER, SHIP_Z),
        fwd: -Vec3::X,
        len: 8.2,
        beam: 1.28,
        free: 1.65,
        rise: (0.6, 0.5),
        depth: 0.5,
        transom: 0.7,
    };
    let (ns, nv) = if d.high {
        (26, 7)
    } else if d.medium {
        (16, 5)
    } else {
        (12, 4)
    };
    hull.shell(&mut parts.timber, (ns, nv), |h, under| {
        if under < 0.1 {
            tone(OAK, 0.9)
        } else if under < 0.3 {
            rgb(206, 150, 56)
        } else if h < 0.28 {
            // The weed and the copper at the waterline.
            rgb(70, 110, 92)
        } else {
            TAR
        }
    });
    let drop = 0.48;
    // The deck, the cap rail on the bulwarks and the stern.
    for i in 0..ns {
        let (s0, s1) = (i as f32 / ns as f32, (i + 1) as f32 / ns as f32);
        let q = [
            hull.deck(s0, drop, -1.0),
            hull.deck(s0, drop, 1.0),
            hull.deck(s1, drop, 1.0),
            hull.deck(s1, drop, -1.0),
        ];
        let ids =
            q.map(|p| parts.timber.push(p, vec2(p.x, p.z) * 0.9, Vec3::Y, rgb(214, 190, 150)));
        parts.timber.indices.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
        for side in [-1.0f32, 1.0] {
            let (a, b) = (hull.point(s0, 0.0, side), hull.point(s1, 0.0, side));
            log(&mut parts.timber, a, b, 0.045, 5, tone(OAK, 0.8));
            // The inside of the bulwark, from the rail down to the deck.
            let inset = -Vec3::Z * side * 0.03;
            let q = [
                a + inset,
                b + inset,
                hull.deck(s1, drop, side) + inset,
                hull.deck(s0, drop, side) + inset,
            ];
            let ids = q.map(|p| {
                parts.timber.push(p, vec2(p.x, p.y) * 0.9, -Vec3::Z * side, tone(OAK, 0.75))
            });
            parts
                .timber
                .indices
                .extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
        }
    }
    let rows = 5;
    for j in 0..rows {
        let (v0, v1) = (j as f32 / rows as f32 * 0.82, (j + 1) as f32 / rows as f32 * 0.82);
        let q = [
            hull.stern_at(v0, -1.0, 0.0),
            hull.stern_at(v0, 1.0, 0.0),
            hull.stern_at(v1, 1.0, 0.0),
            hull.stern_at(v1, -1.0, 0.0),
        ];
        let color = if j == 0 { rgb(196, 140, 52) } else { TAR };
        let ids = q.map(|p| parts.timber.push(p, vec2(p.z, p.y) * 0.9, -hull.fwd, color));
        parts.timber.indices.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
    }
    // The stern windows, lit from the cabin, in a carved frame.
    let mut lights = Vec::new();
    for k in -1..=1 {
        let w = k as f32 * 0.5;
        let q = [
            hull.stern_at(0.32, w - 0.19, 0.02),
            hull.stern_at(0.32, w + 0.19, 0.02),
            hull.stern_at(0.17, w + 0.19, 0.02),
            hull.stern_at(0.17, w - 0.19, 0.02),
        ];
        let ids = [rgb(230, 150, 60), rgb(230, 150, 60), rgb(255, 214, 130), rgb(255, 214, 130)];
        let ids: Vec<u16> =
            q.iter().zip(ids).map(|(p, c)| parts.glow.push(*p, Vec2::ZERO, -hull.fwd, c)).collect();
        parts.glow.indices.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
        tube(
            &mut parts.gold,
            hull.stern_at(0.245, w - 0.19, 0.03),
            hull.stern_at(0.245, w + 0.19, 0.03),
            0.012,
            4,
            BRASS_C,
        );
        tube(
            &mut parts.gold,
            hull.stern_at(0.17, w, 0.03),
            hull.stern_at(0.32, w, 0.03),
            0.012,
            4,
            BRASS_C,
        );
    }
    for v in [0.15f32, 0.34] {
        tube(
            &mut parts.gold,
            hull.stern_at(v, -0.86, 0.03),
            hull.stern_at(v, 0.86, 0.03),
            0.022,
            5,
            BRASS_C,
        );
    }
    parts.halos.push((hull.stern_at(0.25, 0.0, 0.1), 0.7, Color::new(1.0, 0.7, 0.3, 0.3)));
    lights.push(hull.stern_at(0.25, 0.0, 0.5));
    // The rudder and the tiller.
    let post = hull.stern_at(0.5, 0.0, 0.05);
    parts.timber.cuboid(
        vec3(post.x + 0.16, WATER + 0.25, SHIP_Z),
        vec3(0.4, 1.5, 0.07),
        0.0,
        tone(OAK_DARK, 0.7),
        0.9,
    );
    let head = hull.stern_at(0.0, 0.0, 0.0) + Vec3::Y * 0.1;
    log(&mut parts.timber, head, head + hull.fwd * 1.1 + Vec3::Y * 0.28, 0.035, 6, OAK);

    // The stern lanterns on their irons.
    for w in [-0.8f32, 0.8] {
        let foot = hull.stern_at(0.0, w, 0.0);
        let top = foot + vec3(0.22, 0.75, 0.0);
        tube(&mut parts.iron, foot, top - Vec3::Y * 0.1, 0.014, 5, IRON);
        tube(&mut parts.iron, top - Vec3::Y * 0.1, top + vec3(0.12, 0.0, 0.0), 0.012, 5, IRON);
        lights.push(lantern(parts, top + vec3(0.12, 0.0, 0.0), 0.11, d.round.min(12)));
    }

    // The cabin on the after deck: a low house with a sliding hatch and
    // round lights that glow, and the main hatch with its grating.
    let at = |s: f32, up: f32, w: f32| hull.deck(s, drop, 0.0) + Vec3::Y * up + Vec3::Z * w;
    let house = at(0.2, 0.3, 0.0);
    parts.timber.cuboid(house, vec3(1.7, 0.6, 1.3), 0.0, OAK, 0.9);
    parts.timber.cuboid(house + Vec3::Y * 0.33, vec3(1.82, 0.06, 1.42), 0.0, OAK_DARK, 0.9);
    parts.timber.cuboid(house + vec3(-0.5, 0.39, 0.0), vec3(0.6, 0.06, 0.6), 0.0, OAK, 0.9);
    for x in [-0.45f32, 0.15, 0.6] {
        let c = house + vec3(x, 0.05, -0.655);
        disc_facing(&mut parts.glow, c, -Vec3::Z, 0.09, 10, rgb(255, 200, 110));
        if d.medium {
            ring_facing(&mut parts.gold, c, Vec3::Z, 0.095, 0.014, 10);
        }
    }
    let hatch = at(0.62, 0.08, 0.0);
    parts.timber.cuboid(hatch, vec3(1.0, 0.16, 0.9), 0.0, OAK_DARK, 0.9);
    parts.plain.cuboid(hatch + Vec3::Y * 0.082, vec3(0.86, 0.004, 0.76), 0.0, rgb(30, 22, 16), 1.0);
    if d.high {
        for k in 0..5 {
            let x = -0.36 + k as f32 * 0.18;
            parts.timber.cuboid(hatch + vec3(x, 0.09, 0.0), vec3(0.04, 0.02, 0.8), 0.0, OAK, 0.9);
            parts.timber.cuboid(
                hatch + vec3(0.0, 0.09, x * 0.9),
                vec3(0.9, 0.02, 0.04),
                0.0,
                OAK,
                0.9,
            );
        }
    }
    if d.medium {
        barrel(parts, at(0.36, 0.0, 0.75), Vec3::Y, (0.2, 0.52), 10, OAK);
        crate_box(parts, at(0.76, 0.0, -0.5), vec3(0.5, 0.4, 0.4), 0.3, OAK, false);
        // The windlass in the bows.
        let c = at(0.86, 0.22, 0.0);
        spindle(
            &mut parts.timber,
            c - Vec3::Z * 0.4,
            Vec3::Z,
            &[(0.0, 0.07), (0.1, 0.1), (0.7, 0.1), (0.8, 0.07)],
            8,
            OAK_DARK,
        );
        for z in [-0.42f32, 0.42] {
            parts.timber.cuboid(c + vec3(0.0, -0.06, z), vec3(0.12, 0.36, 0.08), 0.0, OAK, 0.9);
        }
    }

    // The mast, stepped a little forward of the middle.
    let s_mast = 0.45;
    let foot = at(s_mast, 0.0, 0.0);
    let truck = vec3(foot.x, 6.35, SHIP_Z);
    let wood = rgb(206, 160, 104);
    spindle(
        &mut parts.timber,
        foot,
        Vec3::Y,
        &[
            (0.0, 0.13),
            (0.5, 0.12),
            (4.6, 0.085),
            (4.62, 0.11),
            (4.8, 0.11),
            (4.82, 0.065),
            (truck.y - foot.y, 0.04),
        ],
        d.round.min(12),
        wood,
    );
    parts.gold.lathe(truck, &[(0.0, 0.05), (0.03, 0.06), (0.06, 0.0)], 8, GOLD);
    // The boom and the gaff with the mainsail furled between them.
    let gooseneck = foot + vec3(0.14, 1.05, 0.0);
    let boom_end = gooseneck + vec3(3.55, 0.3, 0.0);
    let along = (boom_end - gooseneck).normalize();
    spindle(
        &mut parts.timber,
        gooseneck,
        along,
        &[(0.0, 0.06), (1.8, 0.07), (3.57, 0.05)],
        8,
        wood,
    );
    furl(parts, gooseneck + Vec3::Y * 0.2 + along * 0.1, along, 3.2, 0.17, d);
    spindle(
        &mut parts.timber,
        gooseneck + Vec3::Y * 0.42,
        (along + Vec3::Y * 0.06).normalize(),
        &[(0.0, 0.05), (3.0, 0.04)],
        8,
        wood,
    );
    // The yard with the topsail furled on it.
    let yard = vec3(foot.x - 0.13, 4.95, SHIP_Z);
    spindle(
        &mut parts.timber,
        yard - Vec3::Z * 1.9,
        Vec3::Z,
        &[(0.0, 0.035), (1.9, 0.065), (3.8, 0.035)],
        8,
        wood,
    );
    furl(parts, yard + vec3(-0.02, 0.1, -1.6), Vec3::Z, 3.2, 0.11, d);
    // The bowsprit and the jib furled on its stay.
    let stem = hull.point(0.985, 0.0, 1.0) + Vec3::Y * 0.02;
    let sprit = stem + vec3(-1.95, 0.62, 0.0);
    let heel = stem + vec3(1.1, -0.3, 0.0);
    spindle(
        &mut parts.timber,
        heel,
        sprit - heel,
        &[(0.0, 0.09), (1.2, 0.085), ((sprit - heel).length(), 0.045)],
        8,
        wood,
    );
    let hounds = vec3(foot.x, 5.55, SHIP_Z);
    let stay_r = 0.012;
    tube(&mut parts.plain, sprit, hounds, stay_r, 4, TAR);
    let stay = (hounds - sprit).normalize();
    furl(parts, sprit + stay * 0.4 + Vec3::Y * 0.02, stay, 2.2, 0.085, d);
    tube(&mut parts.plain, stem + vec3(-0.9, 0.3, 0.0), vec3(foot.x, 4.75, SHIP_Z), stay_r, 4, TAR);
    tube(
        &mut parts.plain,
        sprit,
        hull.point(0.93, 0.55, 1.0) * vec3(1.0, 1.0, 0.0) + Vec3::Z * SHIP_Z,
        stay_r,
        4,
        TAR,
    );
    // The shrouds each side with their ratlines, and the backstays.
    for side in [-1.0f32, 1.0] {
        let mut feet = Vec::new();
        for k in -1..=1 {
            let s = s_mast - 0.035 - k as f32 * 0.045;
            let chain = hull.point(s, 0.0, side);
            tube(&mut parts.plain, chain, hounds, stay_r, 4, TAR);
            feet.push(chain);
            if d.medium {
                spindle(
                    &mut parts.timber,
                    chain + Vec3::Y * 0.12,
                    Vec3::Y,
                    &[(0.0, 0.04), (0.05, 0.04)],
                    6,
                    OAK_DARK,
                );
            }
        }
        if d.high {
            for j in 1..10 {
                let t = j as f32 / 11.0;
                tube(
                    &mut parts.plain,
                    feet[0].lerp(hounds, t),
                    feet[2].lerp(hounds, t),
                    0.007,
                    3,
                    TAR,
                );
            }
        }
        tube(&mut parts.plain, hull.point(0.1, 0.0, side), hounds + Vec3::Y * 0.6, stay_r, 4, TAR);
        // The braces of the yard down to the rail.
        if d.medium {
            tube(
                &mut parts.plain,
                yard + Vec3::Z * side * 1.85,
                hull.point(0.16, 0.0, side),
                0.007,
                3,
                HEMP,
            );
        }
    }
    // The lantern at the mast and the one in the bows.
    let arm = foot + vec3(-0.3, 2.25, -0.25);
    tube(&mut parts.iron, foot + Vec3::Y * 2.3, arm, 0.012, 4, IRON);
    lights.push(lantern(parts, arm, 0.1, d.round.min(12)));
    if d.medium {
        let bow = stem + vec3(0.5, 0.55, -0.1);
        tube(&mut parts.iron, bow - Vec3::Y * 0.6, bow, 0.012, 4, IRON);
        lights.push(lantern(parts, bow + vec3(-0.12, 0.0, 0.0), 0.085, 8));
        tube(&mut parts.iron, bow, bow + vec3(-0.12, 0.0, 0.0), 0.012, 4, IRON);
    }
    // The flag at the masthead, lifting in the draught of the cave.
    let (nx, ny) = (6u32, 3u32);
    let first = parts.cloth.len();
    let start = parts.cloth.len() as u16;
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let wave = (u * 7.0).sin() * 0.07 * u;
            let p = truck + vec3(0.05 + u * 0.95, -0.08 - v * 0.52 - u * 0.2, wave + u * 0.25);
            parts.cloth.push(p, vec2(u, v), vec3(0.0, 0.0, -1.0), WHITE);
        }
    }
    for j in 0..ny as u16 {
        for i in 0..nx as u16 {
            let a = start + j * (nx as u16 + 1) + i;
            let b = a + nx as u16 + 1;
            parts.cloth.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    remap(&mut parts.cloth, first, FLAG);
    // An anchor catted at the bow, and fenders of old rope along the side.
    if d.medium {
        anchor(
            &mut parts.iron,
            hull.point(0.86, 0.3, -1.0) - Vec3::Z * 0.1,
            vec3(0.3, -1.0, 0.0),
            0.7,
        );
        for s in [0.25f32, 0.5, 0.72] {
            let top = hull.point(s, 0.0, -1.0);
            let c = hull.point(s, 0.42, -1.0) - Vec3::Z * 0.1;
            tube(&mut parts.plain, top, c, 0.012, 4, HEMP);
            ball(&mut parts.plain, c, vec3(0.11, 0.17, 0.11), 8, tone(HEMP, 0.8), Vec2::ZERO);
        }
    }
    // The mooring lines to the posts of the quay.
    for (s, x) in [(0.9f32, -4.3f32), (0.5, 0.2), (0.08, 4.4)] {
        let cleat = hull.point(s, 0.0, -1.0);
        rope(&mut parts.plain, cleat, vec3(x, 0.42, EDGE - 0.16), 0.22, 0.018, 6, HEMP);
    }
    lights
}

/// A ring of brass round `c` in the plane across `n`.
fn ring_facing(mb: &mut MeshBuilder, c: Vec3, n: Vec3, radius: f32, r: f32, segs: u32) {
    let side = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = n.cross(side).normalize_or_zero();
    let v = n.cross(u);
    let p = |k: u32| {
        let a = k as f32 / segs as f32 * TAU;
        c + (u * a.cos() + v * a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, 4, BRASS_C);
    }
}

/// A sail furled along a spar: a lumpy roll of canvas tied with gaskets.
fn furl(parts: &mut Parts, a: Vec3, dir: Vec3, len: f32, r: f32, d: Detail) {
    let n = if d.high { 12 } else { 6 };
    let profile: Vec<(f32, f32)> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let lump = 0.82 + 0.3 * hash(k, (len * 100.0) as i32, 809);
            (t * len, r * lump * (0.35 + 0.65 * (t * PI).sin().powf(0.4)))
        })
        .collect();
    let first = parts.cloth.len();
    spindle(&mut parts.cloth, a, dir, &profile, 8, CANVAS);
    for v in &mut parts.cloth.vertices[first..] {
        v.uv = weave(v.uv.x * 0.6, v.uv.y * 0.5);
    }
    if d.medium {
        let dir = dir.normalize_or_zero();
        let ties = (len / 0.55) as u32;
        for k in 0..ties {
            let t = (k as f32 + 0.6) / ties as f32 * len;
            spindle(
                &mut parts.plain,
                a + dir * t,
                dir,
                &[(0.0, r * 1.08), (0.03, r * 1.08)],
                8,
                tone(HEMP, 0.7),
            );
        }
    }
}

/// An anchor: a shank along `dir` from its ring at `at`, a stock across
/// its head and two arms with flukes.
fn anchor(iron: &mut MeshBuilder, at: Vec3, dir: Vec3, len: f32) {
    let dir = dir.normalize_or_zero();
    let across = dir.cross(Vec3::Z).normalize_or_zero();
    let crown = at + dir * len;
    tube(iron, at, crown, len * 0.035, 6, IRON);
    tube(
        iron,
        at + dir * len * 0.12 - Vec3::Z * len * 0.3,
        at + dir * len * 0.12 + Vec3::Z * len * 0.3,
        len * 0.03,
        5,
        tone(IRON, 1.5),
    );
    let ring = at - dir * len * 0.07;
    for k in 0..8 {
        let p = |k: i32| {
            let a = k as f32 / 8.0 * TAU;
            ring + (dir * a.cos() + across * a.sin()) * len * 0.07
        };
        tube(iron, p(k), p(k + 1), len * 0.015, 4, IRON);
    }
    for s in [-1.0f32, 1.0] {
        let mut prev = crown;
        for k in 1..=4 {
            let a = k as f32 / 4.0 * 1.25;
            let p = crown + across * s * a.sin() * len * 0.42 - dir * (1.0 - a.cos()) * len * 0.42;
            tube(iron, prev, p, len * 0.032, 5, IRON);
            prev = p;
        }
        let n = Vec3::Z;
        let tip = prev - dir * len * 0.12 + across * s * len * 0.03;
        let wide = across * len * 0.08;
        let i =
            [prev - wide, prev + wide, tip].map(|p| iron.push(p, Vec2::ZERO, n, tone(IRON, 1.4)));
        iron.indices.extend_from_slice(&[i[0], i[1], i[2]]);
    }
}

/// The rowing boat tied at the end of the quay: its shell, thwarts, oars.
fn rowing_boat(parts: &mut Parts, d: Detail) {
    let hull = Hull {
        stern: vec3(-6.25, WATER, 2.45),
        fwd: vec3(-0.12, 0.0, -1.0).normalize(),
        len: 3.0,
        beam: 0.62,
        free: 0.42,
        rise: (0.04, 0.16),
        depth: 0.14,
        transom: 0.62,
    };
    let n = if d.high { (12, 5) } else { (8, 3) };
    hull.shell(&mut parts.timber, n, |_, under| {
        if under < 0.1 { rgb(180, 60, 40) } else { rgb(210, 200, 176) }
    });
    for j in 0..3 {
        let (v0, v1) = (j as f32 / 3.0 * 0.9, (j + 1) as f32 / 3.0 * 0.9);
        let q = [
            hull.stern_at(v0, -1.0, 0.0),
            hull.stern_at(v0, 1.0, 0.0),
            hull.stern_at(v1, 1.0, 0.0),
            hull.stern_at(v1, -1.0, 0.0),
        ];
        let ids = q.map(|p| parts.timber.push(p, vec2(p.x, p.y), -hull.fwd, rgb(210, 200, 176)));
        parts.timber.indices.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
    }
    // The bottom boards, the thwarts and a pair of oars shipped inboard.
    let n = 6;
    for i in 0..n {
        let (s0, s1) = (0.02 + 0.9 * i as f32 / n as f32, 0.02 + 0.9 * (i + 1) as f32 / n as f32);
        let q = [
            hull.deck(s0, 0.36, -1.0),
            hull.deck(s0, 0.36, 1.0),
            hull.deck(s1, 0.36, 1.0),
            hull.deck(s1, 0.36, -1.0),
        ];
        let ids = q.map(|p| parts.timber.push(p, vec2(p.x, p.z), Vec3::Y, tone(OAK, 0.8)));
        parts.timber.indices.extend_from_slice(&[ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
    }
    for s in [0.2f32, 0.48, 0.74] {
        let (a, b) = (hull.deck(s, 0.14, -1.0), hull.deck(s, 0.14, 1.0));
        let c = (a + b) / 2.0;
        let yaw = hull.fwd.x.atan2(hull.fwd.z);
        parts.timber.cuboid(c, vec3((b - a).length(), 0.03, 0.2), yaw, OAK, 0.9);
    }
    if d.medium {
        for w in [-0.35f32, 0.3] {
            let a = hull.deck(0.16, 0.12, w);
            let b = hull.deck(0.86, 0.02, w * 0.5) + Vec3::Y * 0.06;
            spindle(
                &mut parts.timber,
                a,
                b - a,
                &[(0.0, 0.02), (1.4, 0.022), (1.45, 0.012), ((b - a).length(), 0.012)],
                6,
                OAK,
            );
            let blade = a.lerp(b, 0.9);
            parts.timber.cuboid(
                blade,
                vec3(0.13, 0.015, 0.5),
                hull.fwd.x.atan2(hull.fwd.z),
                OAK,
                0.9,
            );
        }
    }
    // Its painter, made fast to a pile of the quay.
    rope(
        &mut parts.plain,
        hull.point(0.98, 0.0, 1.0),
        vec3(-HX + 0.02, 0.3, 0.1),
        0.3,
        0.014,
        6,
        HEMP,
    );
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let d = Detail {
        round: match quality {
            Quality::Low => 8,
            Quality::Medium => 12,
            _ => 18,
        },
        medium: quality >= Quality::Medium,
        high: quality >= Quality::High,
    };
    let ((rock_px, timber_px), (sky_px, atlas_px)) =
        both(|| both(rock_face, boards), || both(sunset, atlas));
    let rock_tex = Some(kit.texture(rock_px, true));
    let timber_tex = Some(kit.texture(timber_px, true));
    let sky_tex = Some(kit.texture(sky_px, false));
    let atlas_tex = Some(kit.texture(atlas_px, false));
    let (sand_px, water_px) = both(sand, ripples);
    let sand_tex = Some(kit.texture(sand_px, true));
    let water_tex = Some(kit.texture(water_px, true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let mut parts = Parts::default();

    // Where the torches burn: on the landward wall and on the end wall.
    let torch_t = wall_t(2.0);
    let wall_torches: Vec<Vec3> =
        [-4.75f32, -1.45, 1.75].iter().map(|x| cave(*x, torch_t) + Vec3::Z * 0.02).collect();
    let end_torches = [vec3(END - 0.25, 2.05, -2.6), vec3(END - 0.25, 2.1, 2.35)];

    // The lamps over the table, the torches, the ship's lanterns, the
    // glow of the water and the last of the sun through the mouth.
    let mut lights = table_lights(vec3(1.0, 0.82, 0.56), table);
    let fire = vec3(1.0, 0.5, 0.17);
    for p in &wall_torches {
        lights.push(light(*p + vec3(0.0, 0.3, 0.4), fire, 1.5, false));
    }
    for p in &end_torches {
        lights.push(light(*p + vec3(-0.45, 0.3, 0.0), fire, 1.5, false));
    }
    let ship_lights = ship(&mut parts, d);
    for p in &ship_lights {
        lights.push(light(*p, vec3(1.0, 0.7, 0.36), 1.3, false));
    }
    for x in QUAY_LANTERNS {
        lights.push(light(vec3(x, 1.8, EDGE - 0.5), vec3(1.0, 0.7, 0.36), 1.0, false));
    }
    // The water's lights lie under it, so they reach the rock, the roof
    // and the ship's side but not the top of the quay.
    let sea = vec3(0.12, 0.8, 0.74);
    for (x, z, power) in [
        (-3.4f32, 3.5f32, 2.6f32),
        (0.6, 3.5, 2.6),
        (4.4, 3.5, 2.2),
        (-2.5, 7.6, 7.0),
        (3.0, 7.4, 7.0),
        (0.5, 5.0, 5.0),
    ] {
        lights.push(light(vec3(x, WATER - 0.9, z), sea, power, false));
    }
    lights.push(light(vec3(-9.5, 1.4, 3.2), vec3(1.0, 0.5, 0.2), 9.0, false));
    lights.push(light(vec3(-7.5, 2.4, -1.0), vec3(1.0, 0.45, 0.25), 3.0, false));
    // The torch round the bend of the tunnel, and the candle on the table.
    let tunnel_x = (TUNNEL.0 + TUNNEL.1) / 2.0;
    lights.push(light(vec3(tunnel_x, 2.6, -6.3), fire, 1.4, false));
    let candle = vec3(3.55, 1.0, -3.3);
    lights.push(light(candle, vec3(1.0, 0.62, 0.26), 0.5, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.2, 0.21), table, 3.0);
    let cell = cell(quality);
    // The heap of the store casts shadows.
    lit.occlude_box(vec3(0.0, 0.45, -3.4), vec3(2.6, 0.9, 1.0));
    let bake = Bake { lit: &lit, gloss: d.high };

    // The quay: boards across it from the sand to the water.
    let mut quay = MeshBuilder::default();
    let (nx, nz) = (((HX + 6.7) / cell) as u32, ((EDGE - SAND) / cell) as u32);
    quay.grid(
        vec3(-HX, 0.0, SAND),
        vec3(0.0, 0.0, EDGE - SAND),
        vec3(HX + 6.7, 0.0, 0.0),
        nz,
        nx,
        WHITE,
        1.0 / 1.3,
    );
    lit.floor(kit, quay, timber_tex, 0.0, (0.0, 1.0, 0.0));
    // The sand, drifted up against the rock.
    let mut beach = MeshBuilder::default();
    let (nx, nz) = (((HX + 6.7) / cell) as u32, ((SAND + 4.5) / cell) as u32);
    beach.grid(
        vec3(-HX, 0.0, SAND),
        vec3(HX + 6.7, 0.0, 0.0),
        vec3(0.0, 0.0, -4.5 - SAND),
        nx,
        nz,
        WHITE,
        1.0 / 1.5,
    );
    for v in &mut beach.vertices {
        let p = v.position;
        let drift = smooth(-3.3, -4.4, p.z) * (0.18 + 0.2 * noise(p.x * 0.8, 3.0, 64, 811));
        v.position.y = drift * smooth(0.0, 0.7, (TUNNEL.0 - p.x).max(p.x - TUNNEL.1).max(0.0));
        let damp = 0.86 + 0.14 * noise(p.x * 1.3, p.z * 1.3, 64, 821);
        v.color = [(255.0 * damp) as u8, (246.0 * damp) as u8, (226.0 * damp) as u8, 255];
    }
    lit.floor(kit, beach, sand_tex, 0.0, (0.0, 1.0, 0.0));

    // The quay's faces over the water, its piles, the beam along its edge
    // and the mooring posts.
    let face = tone(OAK_DARK, 0.75);
    let mut side = |a: Vec3, b: Vec3, n: Vec3| {
        let steps = ((b - a).length() / 0.6).ceil() as u32;
        for k in 0..steps {
            let (p, q) =
                (a.lerp(b, k as f32 / steps as f32), a.lerp(b, (k + 1) as f32 / steps as f32));
            let down = Vec3::Y * (WATER - 0.1);
            let uv = |p: Vec3| vec2(p.y, p.x + p.z) * 0.8;
            let i = [p + down, q + down, q, p].map(|c| {
                parts.timber.push(c, uv(c), n, if c.y < -0.3 { tone(face, 0.6) } else { face })
            });
            parts.timber.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    };
    side(vec3(-HX, 0.0, EDGE), vec3(5.6, 0.0, EDGE), Vec3::Z);
    side(vec3(-HX, 0.0, SAND), vec3(-HX, 0.0, EDGE), -Vec3::X);
    parts.timber.cuboid(
        vec3(0.05, 0.035, EDGE - 0.09),
        vec3(2.0 * HX + 0.1, 0.07, 0.18),
        0.0,
        OAK_DARK,
        0.9,
    );
    parts.timber.cuboid(
        vec3(-HX + 0.09, 0.035, (SAND + EDGE) / 2.0),
        vec3(0.18, 0.07, EDGE - SAND),
        0.0,
        OAK_DARK,
        0.9,
    );
    parts.timber.cuboid(
        vec3(0.05, 0.03, SAND),
        vec3(2.0 * HX + 0.1, 0.06, 0.16),
        0.0,
        OAK_DARK,
        0.9,
    );
    let pile = [(0.0, 0.11), (0.5, 0.115), (WATER.abs() + 0.12, 0.105)];
    let mut x = -HX + 0.1;
    while x < 5.5 {
        spindle(&mut parts.timber, vec3(x, WATER - 0.1, EDGE + 0.1), Vec3::Y, &pile, 8, OAK_DARK);
        x += 1.55;
    }
    for z in [SAND + 0.3, 0.1, 1.6] {
        spindle(&mut parts.timber, vec3(-HX - 0.1, WATER - 0.1, z), Vec3::Y, &pile, 8, OAK_DARK);
    }
    for x in [-4.3f32, 0.2, 4.4] {
        let at = vec3(x, 0.0, EDGE - 0.16);
        spindle(
            &mut parts.timber,
            at,
            Vec3::Y,
            &[(0.0, 0.1), (0.36, 0.095), (0.4, 0.13), (0.5, 0.13), (0.54, 0.08)],
            d.round.min(12),
            OAK,
        );
        // A few turns of the mooring line round it.
        for k in 0..3 {
            coil(
                &mut parts.plain,
                at + Vec3::Y * (0.38 - k as f32 * 0.035),
                0.115,
                0.018,
                10,
                HEMP,
            );
        }
    }

    // The rock: the cave from the landward wall over the roof to the far
    // wall, with the tunnel's opening left out of it.
    let (nx, nt) = if d.high {
        (44u32, 62u32)
    } else if d.medium {
        (30, 44)
    } else {
        (24, 34)
    };
    let dx = (X1 - X0) / nx as f32;
    let hole = (
        ((TUNNEL.0 - X0) / dx).round() as u32,
        ((TUNNEL.1 - X0) / dx).round() as u32,
        (wall_t(TUNNEL.2) * nt as f32).round() as u32,
    );
    let portal = (
        X0 + hole.0 as f32 * dx,
        X0 + hole.1 as f32 * dx,
        curve(&SECTION, hole.2 as f32 / nt as f32).y,
    );
    let first = parts.rock.len() as u16;
    for j in 0..=nt {
        let t = j as f32 / nt as f32;
        for i in 0..=nx {
            let x = X0 + i as f32 * dx;
            let (p, stand) = relief(x, t);
            let (pt, px) =
                (cave(x, t + 0.006) - cave(x, t - 0.006), cave(x + 0.05, t) - cave(x - 0.05, t));
            let mut n = pt.cross(px).normalize_or_zero();
            let s = curve(&SECTION, t + 0.004) - curve(&SECTION, t - 0.004);
            if n.dot(vec3(0.0, -s.x, s.y)) < 0.0 {
                n = -n;
            }
            parts.rock.push(p, vec2(x * 0.3, t * 7.0), n, tone(rock_color(p), 0.5 + 0.62 * stand));
        }
    }
    let row = nx as u16 + 1;
    for j in 0..nt {
        for i in 0..nx {
            if i >= hole.0 && i < hole.1 && j < hole.2 {
                continue;
            }
            let a = first + j as u16 * row + i as u16;
            parts.rock.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    // The inner end of the cave: a wall of rock that fills the section.
    let (nz, ny) = if d.high { (40u32, 14u32) } else { (22, 8) };
    let first = parts.rock.len() as u16;
    let end_at = |z: f32, f: f32| {
        let y = ground(z) + (section_height(z) + 1.0 - ground(z)) * f;
        let bulge = fbm(z * 0.45, y * 0.45, 64, 823, 3) - 0.5
            + (fbm(z * 1.2, y * 1.2, 64, 825, 3) - 0.5) * 0.6;
        vec3(END + bulge * 1.0 + 0.25 * (1.0 - (f * 2.0 - 1.0).abs()), y, z)
    };
    for j in 0..=ny {
        for i in 0..=nz {
            let z = -5.0 + 15.5 * i as f32 / nz as f32;
            let f = j as f32 / ny as f32;
            let p = end_at(z, f);
            let (pz, py) = (
                end_at(z + 0.1, f) - end_at(z - 0.1, f),
                end_at(z, f + 0.02) - end_at(z, f - 0.02),
            );
            let mut n = pz.cross(py).normalize_or_zero();
            if n.x > 0.0 {
                n = -n;
            }
            let stand = (0.5 - (p.x - END - 0.12) * 1.3).clamp(0.0, 1.0);
            parts.rock.push(p, vec2(z, p.y) * 0.3, n, tone(rock_color(p), 0.5 + 0.62 * stand));
        }
    }
    let row = nz as u16 + 1;
    for j in 0..ny as u16 {
        for i in 0..nz as u16 {
            let a = first + j * row + i;
            parts.rock.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    // The mouth: a ragged ring of rock between the cave and the opening.
    const OPENING: [(f32, f32); 9] = [
        (-2.5, -1.2),
        (-2.2, 1.2),
        (-1.2, 2.9),
        (1.4, 4.1),
        (4.4, 5.1),
        (7.0, 4.5),
        (8.5, 2.6),
        (8.9, 0.6),
        (9.0, -1.2),
    ];
    let (nt2, nr) = if d.high { (44u32, 5u32) } else { (24, 3) };
    let first = parts.rock.len() as u16;
    for j in 0..=nr {
        let f = j as f32 / nr as f32;
        for i in 0..=nt2 {
            let t = i as f32 / nt2 as f32;
            let rock = cave(MOUTH, t);
            let plain = curve(&SECTION, t);
            let outer = plain + (vec2(rock.z, rock.y) - plain) * 1.0
                - (curve(&OPENING, t) - plain).normalize_or_zero() * 0.7;
            let inner = curve(&OPENING, t);
            let jag = (fbm(t * 14.0, f * 2.0, 64, 827, 3) - 0.5) * 1.1 * f;
            let q = outer.lerp(inner, f) + (inner - outer).normalize_or_zero() * jag;
            let x = MOUTH + (fbm(t * 9.0, f * 3.0, 64, 829, 3) - 0.5) * 1.2 - 0.35 * f;
            let p = vec3(x, q.y, q.x);
            let n = vec3(1.0, 0.0, 0.0)
                .lerp(
                    (vec3(0.0, inner.y - outer.y, inner.x - outer.x)).normalize_or_zero(),
                    0.35 * f,
                )
                .normalize();
            parts.rock.push(p, vec2(q.x, q.y) * 0.3, n, tone(rock_color(p), 0.85));
        }
    }
    let row = nt2 as u16 + 1;
    for j in 0..nr as u16 {
        for i in 0..nt2 as u16 {
            let a = first + j * row + i;
            parts.rock.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }

    // Stalactites, away from the table: over the water and by the walls.
    let hang: &[(f32, f32, f32, f32)] = &[
        (-4.6, 4.2, 1.3, 0.2),
        (-2.4, 7.4, 1.7, 0.24),
        (-0.4, 3.9, 0.9, 0.15),
        (2.9, 7.9, 1.5, 0.22),
        (4.9, 3.4, 1.1, 0.18),
        (5.2, -1.2, 0.9, 0.16),
        (-5.0, -2.6, 0.8, 0.15),
        (0.6, 8.6, 1.2, 0.2),
        (-4.2, 6.6, 1.0, 0.16),
        (3.4, -3.3, 0.6, 0.13),
        (-1.2, -3.2, 0.55, 0.12),
        (5.6, 6.4, 1.6, 0.24),
        (-5.9, 1.4, 0.8, 0.15),
        (1.6, 5.9, 0.7, 0.12),
    ];
    let count = if d.high {
        hang.len()
    } else if d.medium {
        9
    } else {
        5
    };
    for &(x, z, len, r) in &hang[..count] {
        let root = roof(x, z) + Vec3::Y * 0.3;
        let first = parts.rock.len();
        spindle(
            &mut parts.rock,
            root,
            -Vec3::Y,
            &[(0.0, r * 1.7), (0.3, r), (0.3 + len * 0.5, r * 0.5), (0.3 + len, 0.0)],
            7,
            rgb(214, 204, 190),
        );
        for v in &mut parts.rock.vertices[first..] {
            v.uv = vec2(v.uv.y * 0.5, v.uv.x * 0.4);
        }
    }
    // Boulders: at the mouth, at the end of the sand and in the water.
    let rocks: &[(Vec3, Vec3)] = &[
        (vec3(-5.9, -0.3, -2.9), vec3(0.9, 0.8, 1.0)),
        (vec3(-5.6, 0.1, -3.9), vec3(0.8, 1.0, 0.7)),
        (vec3(-6.9, -0.7, -1.0), vec3(1.1, 0.7, 0.9)),
        (vec3(-8.6, -0.8, 7.4), vec3(1.3, 1.1, 1.0)),
        (vec3(-7.3, -0.8, 8.4), vec3(1.0, 1.5, 0.9)),
        (vec3(-9.8, -0.8, -1.6), vec3(1.4, 0.8, 1.2)),
        (vec3(5.3, -0.7, 8.6), vec3(1.0, 0.7, 1.0)),
        (vec3(-3.0, -0.8, 9.2), vec3(1.2, 0.6, 0.8)),
    ];
    for (k, &(c, r)) in rocks.iter().enumerate() {
        if k < 4 || d.medium {
            boulder(
                &mut parts.rock,
                c,
                r,
                839 + k as u32,
                if d.high { 12 } else { 8 },
                tone(rock_color(c + Vec3::Y * 0.6), 0.9),
            );
        }
    }

    // The tunnel going up into the rock: steps, walls, a roof, a glow.
    tunnel(&mut parts, portal, d);

    // The sunset beyond the mouth and the water, which shine by themselves.
    let mut sky = MeshBuilder::default();
    board(&mut sky, vec3(FAR, 5.0, 4.0), -Vec3::Z, Vec3::Y, 40.0, 17.8, WHITE);
    // (The painted sea is under the real one's edge.)
    let view = View { drift: 0.012, clouds: (0.0, 0.5), wide: 2.2, ..View::STILL };
    add_view(kit, sky, sky_tex, view);
    let mut water = MeshBuilder::default();
    let mut sheet = |from: Vec2, to: Vec2, step: f32| {
        let (nu, nv) =
            (((to.x - from.x) / step).ceil() as u32, ((to.y - from.y) / step).ceil() as u32);
        let first = water.len();
        water.grid(
            vec3(from.x, WATER, to.y),
            vec3(to.x - from.x, 0.0, 0.0),
            vec3(0.0, 0.0, from.y - to.y),
            nu,
            nv,
            WHITE,
            1.0,
        );
        for v in &mut water.vertices[first..] {
            let p = v.position;
            v.uv = vec2(p.x, p.z) / 2.6;
            let c = water_color(p.x, p.z);
            v.color = [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255];
        }
    };
    let fine = if d.high { 0.5 } else { 0.9 };
    sheet(vec2(-HX, EDGE - 0.05), vec2(X1, 10.4), fine);
    sheet(vec2(-9.5, -6.0), vec2(-HX, 12.0), fine * 1.4);
    sheet(vec2(FAR, -18.0), vec2(-9.5, 26.0), 2.6);
    let sea = Water {
        swell: 0.05,
        ripple: 0.2,
        scale: 1.0,
        horizon: vec3(0.95, 0.6, 0.36),
        zenith: vec3(0.16, 0.17, 0.22),
        mirror: 0.85,
        glitter: vec3(1.0, 0.68, 0.36),
        light: vec3(FAR, 1.4, 4.0),
        caustics: 0.6,
        ..Water::SEA
    };
    kit.live(Kind::Water, water, water_tex, sea.params(), Surface::UNLIT);

    rowing_boat(&mut parts, d);
    store(&mut parts, d);
    ledge(&mut parts, d, candle);
    end_wall(&mut parts, d);

    // The torches.
    for p in &wall_torches {
        torch(&mut parts, *p, Vec3::Z);
    }
    for p in &end_torches {
        let at = end_at(p.z, (p.y - ground(p.z)) / (section_height(p.z) + 1.0 - ground(p.z)));
        torch(&mut parts, at, -Vec3::X);
    }
    // Lanterns on posts at the two ends of the quay's edge.
    for x in QUAY_LANTERNS {
        let at = vec3(x, 0.0, EDGE - 0.2);
        spindle(&mut parts.timber, at, Vec3::Y, &[(0.0, 0.06), (2.1, 0.045)], 6, OAK_DARK);
        tube(&mut parts.iron, at + Vec3::Y * 2.05, at + vec3(0.0, 2.05, -0.3), 0.012, 4, IRON);
        lantern(&mut parts, at + vec3(0.0, 2.05, -0.3), 0.1, d.round.min(12));
    }

    let Parts { timber, rock, cloth, plain, iron, gold, gems, glow, halos } = parts;
    bake.put(kit, rock, rock_tex, None);
    bake.put(kit, timber, timber_tex, None);
    bake.put(kit, lively::stir(cloth, 0.02), atlas_tex, None);
    bake.put(kit, plain, None, None);
    bake.put(kit, iron, None, Some(SATIN));
    bake.put(kit, gold, None, Some(BRASS));
    bake.put(kit, gems, None, Some(GLASS));
    add_glow(kit, glow, None);

    // The torches' light on the sand, the sun's on the end of the quay.
    if d.medium {
        let mut pools = MeshBuilder::default();
        let mut pool = |c: Vec3, (w, l): (f32, f32), color: Color| {
            pools.quad(
                [
                    c + vec3(-w, 0.0, l),
                    c + vec3(w, 0.0, l),
                    c + vec3(w, 0.0, -l),
                    c + vec3(-w, 0.0, -l),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        };
        for p in &wall_torches {
            pool(vec3(p.x, 0.012, -3.2), (1.3, 1.0), Color::new(1.0, 0.5, 0.18, 0.16));
        }
        pool(vec3(-4.6, 0.012, 1.4), (1.3, 1.9), Color::new(1.0, 0.5, 0.2, 0.14));
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The rock's colour at a point: dark and green where the sea wets it,
/// paler and warmer up in the dry.
fn rock_color(p: Vec3) -> Color {
    let wet = 1.0 - smooth(WATER, WATER + 1.5, p.y);
    let sea = if p.z > EDGE - 0.5 || p.x < -HX { wet } else { 0.0 };
    let c = mix([0.86, 0.8, 0.74], [0.4, 0.52, 0.48], sea * 0.8);
    Color::new(c[0], c[1], c[2], 1.0)
}

/// The water's colour: turquoise that glows from below inside the cave,
/// deeper towards the far wall, and the sunset's gold out by the mouth.
fn water_color(x: f32, z: f32) -> [f32; 3] {
    let glow = 0.55 + 0.45 * fbm(x * 0.35 + 3.0, z * 0.35, 64, 853, 3);
    let deep = smooth(5.5, 10.0, z);
    let mut c = mix([0.1, 0.86, 0.8], [0.02, 0.3, 0.36], deep * 0.85 + (1.0 - glow) * 0.5);
    // Outside the cave the glow gives way to the evening sea.
    let out = smooth(-4.5, -9.5, x);
    c = mix(c, [0.1, 0.24, 0.3], out);
    // Far out it takes the colour of the painted sea it runs into.
    c = mix(c, [0.78, 0.54, 0.38], smooth(-9.0, FAR, x));
    // The sun's road on the water, widening towards the cave.
    let road = (-((z - 4.0) / (1.0 + (x - FAR) * 0.14)).powi(2)).exp() * smooth(1.5, -6.0, x);
    mix(c, [1.0, 0.62, 0.26], road * 0.8)
}

/// The tunnel behind the opening `portal` (from, to, height): a timber
/// frame, steps going up and rock that darkens towards a far torch.
fn tunnel(parts: &mut Parts, portal: (f32, f32, f32), d: Detail) {
    let (x0, x1, top) = portal;
    let front = -4.2;
    let steps = 7;
    let (rise, going) = (0.19, 0.36);
    let dim = |z: f32| tone(rgb(200, 186, 170), 1.0 - 0.6 * smooth(front, front - 2.6, z));
    // The steps, each a tread and a riser.
    for k in 0..steps {
        let (z, y) = (front - 0.25 - k as f32 * going, k as f32 * rise);
        let tread = [
            vec3(x0, y + rise, z),
            vec3(x1, y + rise, z),
            vec3(x1, y + rise, z - going),
            vec3(x0, y + rise, z - going),
        ];
        let riser = [vec3(x0, y, z), vec3(x1, y, z), vec3(x1, y + rise, z), vec3(x0, y + rise, z)];
        for (q, n) in [(tread, Vec3::Y), (riser, Vec3::Z)] {
            let i = q.map(|p| parts.rock.push(p, vec2(p.x, p.z + p.y) * 0.5, n, dim(p.z)));
            parts.rock.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
    let floor = [
        vec3(x0, 0.0, front + 0.3),
        vec3(x1, 0.0, front + 0.3),
        vec3(x1, 0.0, front - 0.25),
        vec3(x0, 0.0, front - 0.25),
    ];
    let i = floor.map(|p| parts.rock.push(p, vec2(p.x, p.z) * 0.5, Vec3::Y, rgb(190, 176, 150)));
    parts.rock.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    // The walls and the roof climb with the steps.
    let back = front - 0.25 - steps as f32 * going;
    let climb = steps as f32 * rise;
    let n = 4;
    for k in 0..n {
        let (f0, f1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let (z0, z1) =
            (front + 0.1 + (back - front - 0.1) * f0, front + 0.1 + (back - front - 0.1) * f1);
        let (y0, y1) = (climb * f0, climb * f1);
        for (x, normal) in [(x0, Vec3::X), (x1, -Vec3::X)] {
            let q = [
                vec3(x, y0 - 0.2, z0),
                vec3(x, y1 - 0.2, z1),
                vec3(x, y1 + top + 0.1, z1),
                vec3(x, y0 + top + 0.1, z0),
            ];
            let i = q.map(|p| parts.rock.push(p, vec2(p.z, p.y) * 0.4, normal, dim(p.z)));
            parts.rock.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        let q = [
            vec3(x0, y0 + top + 0.1, z0),
            vec3(x1, y0 + top + 0.1, z0),
            vec3(x1, y1 + top + 0.1, z1),
            vec3(x0, y1 + top + 0.1, z1),
        ];
        let i = q.map(|p| parts.rock.push(p, vec2(p.x, p.z) * 0.4, -Vec3::Y, dim(p.z)));
        parts.rock.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    // The end of the stair: the light of a torch round the bend.
    let q = [
        vec3(x0, climb - 0.2, back),
        vec3(x1, climb - 0.2, back),
        vec3(x1, climb + top + 0.1, back),
        vec3(x0, climb + top + 0.1, back),
    ];
    let colors = [rgb(150, 70, 24), rgb(60, 26, 10), rgb(30, 14, 8), rgb(110, 50, 18)];
    let i: Vec<u16> =
        q.iter().zip(colors).map(|(p, c)| parts.glow.push(*p, Vec2::ZERO, Vec3::Z, c)).collect();
    parts.glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    parts.halos.push((
        vec3((x0 + x1) / 2.0, climb + 1.0, back + 0.4),
        0.8,
        Color::new(1.0, 0.5, 0.2, 0.25),
    ));
    // The frame: two props and a cap of rough timber, with wedges.
    for x in [x0 + 0.02, x1 - 0.02] {
        spindle(
            &mut parts.timber,
            vec3(x, 0.0, front + 0.12),
            Vec3::Y,
            &[(0.0, 0.1), (top + 0.05, 0.09)],
            8,
            OAK,
        );
    }
    spindle(
        &mut parts.timber,
        vec3(x0 - 0.3, top + 0.14, front + 0.12),
        Vec3::X,
        &[(0.0, 0.11), (x1 - x0 + 0.6, 0.1)],
        8,
        OAK,
    );
    if d.medium {
        // A lantern hung on the cap.
        lantern(parts, vec3(x0 + 0.3, top + 0.04, front + 0.25), 0.075, 8);
    }
}

/// The smugglers' store on the sand along the landward wall: chests of
/// gold, barrels, crates, bolts of cloth, rope, a net with its floats, an
/// anchor and lobster pots.
fn store(parts: &mut Parts, d: Detail) {
    // The treasure, in the torchlight between the tunnel and the ledge.
    chest(parts, vec3(-0.1, 0.0, -2.95), 0.12, vec3(1.05, 0.5, 0.62), true, 1, d);
    chest(parts, vec3(1.2, 0.0, -3.2), -0.35, vec3(0.8, 0.42, 0.5), false, 2, d);
    if d.medium {
        chest(parts, vec3(-1.05, 0.0, -2.75), 0.5, vec3(0.6, 0.32, 0.4), true, 3, d);
    }
    // Barrels behind them, one lying on its side, and stacked crates.
    for (k, &(x, z, r, h)) in [
        (-0.65f32, -3.75f32, 0.3f32, 0.82f32),
        (0.05, -3.85, 0.32, 0.86),
        (0.75, -3.8, 0.3, 0.82),
        (-1.35, -3.7, 0.27, 0.74),
    ]
    .iter()
    .enumerate()
    {
        if k < 3 || d.medium {
            barrel(
                parts,
                vec3(x, 0.0, z),
                Vec3::Y,
                (r, h),
                d.round.min(14),
                tone(OAK, 0.85 + 0.1 * k as f32),
            );
        }
    }
    if d.medium {
        barrel(parts, vec3(-0.25, 0.86 + 0.02, -3.83), Vec3::Y, (0.24, 0.62), d.round.min(14), OAK);
        barrel(
            parts,
            vec3(1.75, 0.27, -2.7),
            vec3(0.9, 0.0, 0.5),
            (0.27, 0.74),
            d.round.min(14),
            OAK,
        );
    }
    crate_box(parts, vec3(1.85, 0.0, -3.7), vec3(0.8, 0.62, 0.62), 0.08, rgb(200, 164, 120), true);
    if d.medium {
        crate_box(
            parts,
            vec3(1.8, 0.63, -3.72),
            vec3(0.6, 0.46, 0.5),
            -0.2,
            rgb(186, 150, 104),
            true,
        );
        crate_box(
            parts,
            vec3(-1.9, 0.0, -3.5),
            vec3(0.56, 0.5, 0.56),
            0.4,
            rgb(196, 160, 112),
            true,
        );
    }
    // Bolts of cloth leaning on a crate, and coils of rope.
    if d.medium {
        for (k, c) in [rgb(130, 34, 40), rgb(36, 70, 110), rgb(180, 140, 60), rgb(44, 96, 76)]
            .iter()
            .enumerate()
        {
            let foot = vec3(2.2 + k as f32 * 0.17, 0.05, -3.2 + (k % 2) as f32 * 0.1);
            let first = parts.cloth.len();
            spindle(
                &mut parts.cloth,
                foot,
                vec3(0.1, 1.0, -0.42),
                &[(0.0, 0.075), (1.15, 0.075)],
                8,
                *c,
            );
            for v in &mut parts.cloth.vertices[first..] {
                v.uv = weave(v.uv.x * 0.5, v.uv.y);
            }
        }
        for (c, n) in [(vec3(-1.8, 0.0, -2.85), 4), (vec3(0.72, 0.0, -2.7), 3)] {
            for k in 0..n {
                coil(
                    &mut parts.plain,
                    c + Vec3::Y * (0.035 + k as f32 * 0.062),
                    0.2 - k as f32 * 0.01,
                    0.034,
                    d.round.min(12),
                    HEMP,
                );
            }
        }
    }
    // Sacks slumped against the barrels.
    for (k, c) in [vec3(0.95, 0.17, -3.35), vec3(-1.5, 0.16, -3.15), vec3(1.15, 0.45, -3.75)]
        .iter()
        .enumerate()
    {
        if k == 0 || d.medium {
            let first = parts.cloth.len();
            ball(&mut parts.cloth, *c, vec3(0.3, 0.19, 0.22), 8, rgb(196, 170, 120), Vec2::ZERO);
            for v in &mut parts.cloth.vertices[first..] {
                v.uv = weave(v.position.x * 0.9, v.position.y * 0.9 + v.position.z * 0.5);
            }
        }
    }

    // By the mouth: the anchor against the rock, lobster pots, and the
    // net hung up to dry with its glass floats.
    let t = wall_t(1.0);
    let wall = |x: f32| cave(x, t).z;
    anchor(&mut parts.iron, vec3(-4.1, 1.5, wall(-4.1) + 0.15), vec3(0.14, -1.0, 0.24), 1.45);
    if d.medium {
        for (k, &(x, z)) in [(-4.9f32, -2.6f32), (-4.3, -2.35), (-4.65, -2.55)].iter().enumerate() {
            lobster_pot(parts, vec3(x, if k == 2 { 0.4 } else { 0.0 }, z), 0.3 * k as f32, d);
        }
    }
    let (a, b) = (-5.25f32, -3.65f32);
    let top = wall_t(2.55);
    let net = |u: f32, v: f32| {
        let x = a + (b - a) * u;
        let y = 2.5 - v * 1.35 - 0.25 * (u * PI).sin() * (1.0 - v * 0.5);
        let rock = cave(x, wall_t(y));
        vec3(x, y, rock.z + 0.12 + 0.1 * (1.0 - v))
    };
    let _ = top;
    let (nu, nv) = if d.high { (8, 5) } else { (5, 3) };
    for i in 0..=nu {
        for j in 0..nv {
            let (u, v0, v1) =
                (i as f32 / nu as f32, j as f32 / nv as f32, (j + 1) as f32 / nv as f32);
            tube(&mut parts.plain, net(u, v0), net(u, v1), 0.006, 3, tone(HEMP, 0.7));
        }
    }
    for j in 0..=nv {
        for i in 0..nu {
            let (v, u0, u1) =
                (j as f32 / nv as f32, i as f32 / nu as f32, (i + 1) as f32 / nu as f32);
            tube(
                &mut parts.plain,
                net(u0, v),
                net(u1, v),
                if j == 0 { 0.014 } else { 0.006 },
                3,
                tone(HEMP, 0.7),
            );
        }
    }
    if d.medium {
        for (k, u) in [0.12f32, 0.36, 0.62, 0.88].iter().enumerate() {
            let c = net(*u, 0.98) - Vec3::Y * 0.09 + Vec3::Z * 0.04;
            let glass =
                [rgb(40, 150, 120), rgb(60, 130, 170), rgb(90, 160, 90), rgb(40, 150, 120)][k];
            ball(&mut parts.gems, c, Vec3::splat(0.1), d.round.min(12), glass, Vec2::ZERO);
        }
    }
}

/// A lobster pot: a half barrel of withies on a board, with a net funnel.
fn lobster_pot(parts: &mut Parts, at: Vec3, yaw: f32, d: Detail) {
    let rot = Quat::from_rotation_y(yaw);
    let (len, r) = (0.62, 0.21);
    let cane = rgb(150, 110, 60);
    parts.timber.cuboid(at + Vec3::Y * 0.015, vec3(len, 0.03, 2.0 * r), yaw, OAK_DARK, 0.9);
    let hoops = 4;
    let ribs = if d.high { 5 } else { 4 };
    let arc = |x: f32, k: i32| {
        let a = k as f32 / ribs as f32 * PI;
        at + rot * vec3(x, a.sin() * r * 1.15 + 0.03, a.cos() * r)
    };
    for h in 0..hoops {
        let x = -len / 2.0 + len * h as f32 / (hoops - 1) as f32;
        for k in 0..ribs {
            tube(&mut parts.plain, arc(x, k), arc(x, k + 1), 0.01, 3, cane);
        }
    }
    for k in 0..=ribs {
        tube(&mut parts.plain, arc(-len / 2.0, k), arc(len / 2.0, k), 0.007, 3, cane);
    }
}

/// The ledge in the corner: a platform of boards on props against the
/// rock, a ladder up to it, the winch and its jib with a crate on the
/// hook; under it the table with the chart, a bottle and a candle.
fn ledge(parts: &mut Parts, d: Detail, candle: Vec3) {
    let (x0, x1, z0, z1, y) = (2.75f32, 5.75f32, -4.45f32, -3.2f32, 2.3f32);
    let mid = vec3((x0 + x1) / 2.0, y, (z0 + z1) / 2.0);
    parts.timber.cuboid(mid - Vec3::Y * 0.03, vec3(x1 - x0, 0.06, z1 - z0), 0.0, OAK, 0.9);
    for x in [x0 + 0.1, mid.x, x1 - 0.3] {
        parts.timber.cuboid(
            vec3(x, y - 0.13, mid.z),
            vec3(0.12, 0.14, z1 - z0),
            0.0,
            OAK_DARK,
            0.9,
        );
    }
    parts.timber.cuboid(
        vec3(mid.x, y - 0.13, z1 - 0.06),
        vec3(x1 - x0, 0.16, 0.12),
        0.0,
        OAK_DARK,
        0.9,
    );
    for x in [x0 + 0.1, x1 - 0.5] {
        spindle(
            &mut parts.timber,
            vec3(x, 0.0, z1 - 0.08),
            Vec3::Y,
            &[(0.0, 0.085), (y - 0.2, 0.075)],
            8,
            OAK_DARK,
        );
        // A brace from the prop up to the beam.
        let s = if x < mid.x { 1.0 } else { -1.0 };
        log(
            &mut parts.timber,
            vec3(x, y - 0.75, z1 - 0.08),
            vec3(x + s * 0.55, y - 0.2, z1 - 0.08),
            0.045,
            5,
            OAK_DARK,
        );
    }
    // The ladder.
    let (foot, head) = (vec3(x0 + 0.42, 0.0, z1 + 0.62), vec3(x0 + 0.42, y + 0.45, z1 + 0.02));
    for s in [-0.22f32, 0.22] {
        log(&mut parts.timber, foot + Vec3::X * s, head + Vec3::X * s, 0.03, 5, OAK);
    }
    let rungs = if d.medium { 8 } else { 5 };
    for k in 0..rungs {
        let p = foot.lerp(head, (k as f32 + 0.7) / (rungs as f32 + 0.6));
        log(&mut parts.timber, p - Vec3::X * 0.22, p + Vec3::X * 0.22, 0.02, 4, OAK_DARK);
    }
    // The winch: a drum between two cheeks, a crank, and the jib that
    // carries the rope out over the edge.
    let w = vec3(4.6, y, -3.85);
    for s in [-0.36f32, 0.36] {
        parts.timber.cuboid(w + vec3(s, 0.3, 0.0), vec3(0.08, 0.6, 0.34), 0.0, OAK_DARK, 0.9);
    }
    spindle(
        &mut parts.timber,
        w + vec3(-0.32, 0.4, 0.0),
        Vec3::X,
        &[(0.0, 0.1), (0.64, 0.1)],
        10,
        OAK,
    );
    spindle(
        &mut parts.plain,
        w + vec3(-0.2, 0.4, 0.0),
        Vec3::X,
        &[(0.0, 0.125), (0.4, 0.125)],
        10,
        HEMP,
    );
    tube(&mut parts.iron, w + vec3(0.4, 0.4, 0.0), w + vec3(0.52, 0.4, 0.0), 0.014, 4, IRON);
    tube(&mut parts.iron, w + vec3(0.52, 0.4, 0.0), w + vec3(0.52, 0.62, 0.1), 0.014, 4, IRON);
    tube(&mut parts.iron, w + vec3(0.52, 0.62, 0.1), w + vec3(0.68, 0.62, 0.1), 0.016, 4, IRON);
    let tip = vec3(4.6, y + 1.05, -2.72);
    spindle(
        &mut parts.timber,
        w + vec3(0.0, 0.05, -0.35),
        tip - (w + vec3(0.0, 0.05, -0.35)),
        &[(0.0, 0.07), (1.75, 0.055)],
        8,
        OAK,
    );
    log(
        &mut parts.timber,
        w + vec3(0.0, 0.05, 0.5),
        tip - vec3(0.0, 0.25, 0.3),
        0.035,
        5,
        OAK_DARK,
    );
    spindle(
        &mut parts.iron,
        tip + vec3(-0.03, -0.1, 0.0),
        Vec3::X,
        &[(0.0, 0.06), (0.06, 0.06)],
        8,
        IRON,
    );
    tube(&mut parts.plain, w + vec3(0.0, 0.5, 0.05), tip - Vec3::Y * 0.05, 0.012, 4, HEMP);
    let hook = vec3(tip.x, 1.95, tip.z);
    tube(&mut parts.plain, tip - Vec3::Y * 0.1, hook, 0.012, 4, HEMP);
    // The crate in its sling.
    crate_box(parts, hook - Vec3::Y * 0.72, vec3(0.5, 0.42, 0.5), 0.5, rgb(196, 160, 112), true);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let rot = Quat::from_rotation_y(0.5);
        tube(
            &mut parts.plain,
            hook,
            hook - Vec3::Y * 0.3 + rot * vec3(sx * 0.25, 0.0, sz * 0.25),
            0.009,
            3,
            HEMP,
        );
    }
    // Barrels and a sack up on the ledge.
    barrel(parts, vec3(3.5, y, -4.0), Vec3::Y, (0.24, 0.66), d.round.min(12), OAK);
    if d.medium {
        barrel(parts, vec3(5.25, y, -3.75), Vec3::Y, (0.26, 0.7), d.round.min(12), tone(OAK, 0.9));
        let first = parts.cloth.len();
        ball(
            &mut parts.cloth,
            vec3(3.95, y + 0.15, -3.75),
            vec3(0.26, 0.17, 0.2),
            8,
            rgb(196, 170, 120),
            Vec2::ZERO,
        );
        for v in &mut parts.cloth.vertices[first..] {
            v.uv = weave(v.position.x, v.position.y + v.position.z);
        }
    }

    // Under the ledge: the table with the chart.
    let t = vec3(3.95, 0.0, -3.62);
    parts.timber.cuboid(t + Vec3::Y * 0.76, vec3(1.3, 0.05, 0.72), 0.0, OAK, 0.9);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        parts.timber.cuboid(
            t + vec3(sx * 0.57, 0.37, sz * 0.29),
            vec3(0.07, 0.74, 0.07),
            0.0,
            OAK_DARK,
            0.9,
        );
    }
    let first = parts.cloth.len();
    board(
        &mut parts.cloth,
        t + vec3(0.12, 0.789, 0.02),
        vec3(0.98, 0.0, -0.17).normalize(),
        vec3(0.17, 0.0, 0.98).normalize() * -1.0,
        0.86,
        0.6,
        WHITE,
    );
    remap(&mut parts.cloth, first, CHART);
    // The candle in its dish, the bottle, a mug and a knife in the chart.
    let c = vec3(candle.x, 0.785, candle.z);
    parts.gold.lathe(c, &[(0.0, 0.06), (0.012, 0.07), (0.02, 0.02)], 10, BRASS_C);
    parts.plain.lathe(c + Vec3::Y * 0.02, &[(0.0, 0.016), (0.13, 0.015)], 6, rgb(232, 222, 190));
    flame(&mut parts.glow, c + Vec3::Y * 0.15, 0.07, 0.012);
    parts.halos.push((candle, 0.22, Color::new(1.0, 0.7, 0.3, 0.5)));
    parts.gems.lathe(
        t + vec3(0.5, 0.785, 0.2),
        &[(0.0, 0.05), (0.15, 0.05), (0.2, 0.018), (0.29, 0.016), (0.3, 0.02)],
        10,
        rgb(30, 80, 50),
    );
    if d.medium {
        parts.gold.lathe(
            t + vec3(-0.5, 0.785, 0.22),
            &[(0.0, 0.04), (0.1, 0.045), (0.1, 0.035), (0.01, 0.03)],
            10,
            rgb(150, 150, 156),
        );
        tube(
            &mut parts.iron,
            t + vec3(0.2, 0.79, -0.1),
            t + vec3(0.23, 0.93, -0.07),
            0.008,
            4,
            tone(IRON, 3.0),
        );
        log(
            &mut parts.timber,
            t + vec3(0.23, 0.93, -0.07),
            t + vec3(0.245, 1.0, -0.055),
            0.014,
            5,
            OAK_DARK,
        );
        // A stool: a small keg.
        barrel(parts, vec3(3.6, 0.0, -2.85), Vec3::Y, (0.19, 0.44), 10, OAK);
    }
}

/// The inner end of the cave: hammocks slung between posts, sea chests
/// and oars against the rock.
fn end_wall(parts: &mut Parts, d: Detail) {
    let x = 5.05;
    let posts = [-1.45f32, 1.35];
    for z in posts {
        spindle(
            &mut parts.timber,
            vec3(x, 0.0, z),
            Vec3::Y,
            &[(0.0, 0.08), (2.2, 0.065)],
            8,
            OAK_DARK,
        );
    }
    // The hammock: canvas that sags between its two rings.
    let (a, b) = (vec3(x, 1.7, posts[0] + 0.07), vec3(x, 1.7, posts[1] - 0.07));
    let (nu, nv) = if d.high { (10u32, 5u32) } else { (6, 3) };
    let at = |u: f32, v: f32| {
        let spread = (u * PI).sin().powf(0.6) * 0.36;
        let sag = 0.62 * 4.0 * u * (1.0 - u);
        let w = (v - 0.5) * 2.0;
        a.lerp(b, 0.12 + 0.76 * u) + vec3(w * spread, -sag + w * w * spread * 0.55, 0.0)
    };
    let first = parts.cloth.len() as u16;
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let stripe = if (v * 5.0) as i32 % 2 == 0 { CANVAS } else { rgb(170, 60, 50) };
            parts.cloth.push(at(u, v), weave(u * 1.5, v), vec3(-0.5, 0.86, 0.0), stripe);
        }
    }
    for j in 0..nv as u16 {
        for i in 0..nu as u16 {
            let p = first + j * (nu as u16 + 1) + i;
            let q = p + nu as u16 + 1;
            parts.cloth.indices.extend_from_slice(&[p, p + 1, q + 1, p, q + 1, q]);
        }
    }
    for (end, u) in [(a, 0.0f32), (b, 1.0)] {
        for j in 0..=nv {
            tube(&mut parts.plain, end, at(u, j as f32 / nv as f32), 0.006, 3, HEMP);
        }
    }
    // A sea chest and a keg under it; oars and a boat hook by the rock.
    crate_box(parts, vec3(5.2, 0.0, 0.1), vec3(0.5, 0.42, 0.9), 0.05, rgb(120, 84, 56), false);
    if d.medium {
        barrel(parts, vec3(5.15, 0.0, 2.3), Vec3::Y, (0.28, 0.78), d.round.min(12), OAK);
        barrel(parts, vec3(4.7, 0.0, 2.55), Vec3::Y, (0.22, 0.6), d.round.min(12), tone(OAK, 0.85));
        for k in 0..3 {
            let foot = vec3(5.25, 0.0, -2.2 - k as f32 * 0.16);
            let top = foot + vec3(0.42, 2.5 - k as f32 * 0.2, -0.1);
            spindle(
                &mut parts.timber,
                foot,
                top - foot,
                &[(0.0, 0.02), (1.7, 0.024), ((top - foot).length(), 0.02)],
                6,
                OAK,
            );
            if k < 2 {
                parts.timber.cuboid(foot.lerp(top, 0.88), vec3(0.03, 0.6, 0.14), 0.0, OAK, 0.9);
            }
        }
        // Coils of line on the hammock's post.
        for k in 0..3 {
            hoop_x_small(
                &mut parts.plain,
                vec3(x - 0.09, 1.25 - k as f32 * 0.02, posts[0]),
                0.16 - k as f32 * 0.015,
            );
        }
    }
}

/// A coil of line hanging flat against a post (in the plane across X).
fn hoop_x_small(mb: &mut MeshBuilder, c: Vec3, radius: f32) {
    let at = |k: u32| {
        let a = k as f32 / 10.0 * TAU;
        c + vec3(0.0, a.cos() * radius - radius, a.sin() * radius * 0.6)
    };
    for k in 0..10 {
        tube(mb, at(k), at(k + 1), 0.016, 4, HEMP);
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: a ship's spar slung on ropes from the roof,
/// three brass lanterns hanging under it.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality != Quality::Low { 16 } else { 10 };
    let mut wood = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut ropes = MeshBuilder::default();
    let y = LAMP_Y + 0.52;
    let half = reach + 0.42;
    spindle(
        &mut wood,
        vec3(-half, y, 0.0),
        Vec3::X,
        &[(0.0, 0.03), (0.04, 0.045), (half, 0.06), (2.0 * half - 0.04, 0.045), (2.0 * half, 0.03)],
        segs.min(12),
        rgb(170, 124, 76),
    );
    for x in lamp_xs(reach) {
        // The lantern: a cap, four bars round the glass, a base with a rim.
        let top = vec3(x, LAMP_Y + 0.33, 0.0);
        brass.lathe(
            top - Vec3::Y * 0.1,
            &[(0.0, 0.105), (0.015, 0.085), (0.07, 0.035), (0.09, 0.04), (0.1, 0.0)],
            segs,
            BRASS_C,
        );
        brass.lathe(
            vec3(x, LAMP_Y, 0.0),
            &[(0.0, 0.07), (0.012, 0.11), (0.035, 0.11), (0.04, 0.09)],
            segs,
            BRASS_C,
        );
        glow.lathe(
            vec3(x, LAMP_Y + 0.04, 0.0),
            &[(0.0, 0.07), (0.1, 0.085), (0.19, 0.07)],
            segs,
            rgb(255, 214, 140),
        );
        glow.disc(vec3(x, LAMP_Y + 0.002, 0.0), 0.068, segs, rgb(255, 232, 180));
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.78;
            let out = vec3(a.cos(), 0.0, a.sin()) * 0.098;
            tube(
                &mut brass,
                vec3(x, LAMP_Y + 0.035, 0.0) + out,
                top - Vec3::Y * 0.1 + out * 0.95,
                0.006,
                4,
                BRASS_C,
            );
        }
        // Its ring and the lashing round the spar.
        ring_facing(&mut brass, top + Vec3::Y * 0.025, Vec3::X, 0.03, 0.006, 8);
        tube(&mut ropes, top + Vec3::Y * 0.05, vec3(x, y - 0.05, 0.0), 0.008, 4, HEMP);
        spindle(
            &mut ropes,
            vec3(x - 0.035, y, 0.0),
            Vec3::X,
            &[(0.0, 0.066), (0.07, 0.066)],
            8,
            HEMP,
        );
    }
    // The slings: two ropes from each end of the spar up to the roof.
    for s in [-1.0f32, 1.0] {
        let at = vec3(s * (half - 0.14), y, 0.0);
        spindle(&mut ropes, at - Vec3::X * 0.04, Vec3::X, &[(0.0, 0.062), (0.08, 0.062)], 8, HEMP);
        for z in [-0.5f32, 0.5] {
            let up = roof(at.x + s * 0.3, z * 1.6) + Vec3::Y * 0.3;
            tube(&mut ropes, at + Vec3::Y * 0.05, up, 0.011, 4, HEMP);
        }
    }
    kit.add(wood, None, Surface::lit(0.2, 16.0, 0.05, 0.08), Layer::Lamp);
    kit.add(ropes, None, Surface::lit(0.05, 8.0, 0.0, 0.0), Layer::Lamp);
    kit.add(brass, None, Surface::lit(1.0, 60.0, 0.2, 0.45), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The rock of the cave: bedded, cracked and pitted. Tileable.
fn rock_face() -> Pixels {
    image(512, |u, v| {
        let warp = fbm(u * 3.0, v * 3.0, 3, 857, 4);
        let blotch = fbm(u * 5.0 + 3.0, v * 5.0, 5, 859, 4);
        // Faint beds that dip and waver.
        let bed = v * 7.0 + warp * 3.0 + (u * TAU).sin() * 0.4;
        let layer = hash(bed.floor() as i32, 0, 859);
        let seam = 1.0 - smooth(0.0, 0.07, bed.fract().min(1.0 - bed.fract()));
        let grain = fbm(u * 28.0, v * 28.0, 28, 863, 4);
        let pits = fbm(u * 70.0, v * 70.0, 70, 877, 2);
        // Cracks: thin dark lines where a ridged noise crosses its middle,
        // only here and there.
        let ridge = (fbm(u * 6.0 + 2.0, v * 6.0, 6, 881, 4) - 0.5).abs();
        let here = smooth(0.45, 0.6, fbm(u * 2.0, v * 2.0 + 5.0, 2, 883, 2));
        let crack = (1.0 - smooth(0.0, 0.01, ridge)) * here;
        let mut c =
            mix([0.42, 0.39, 0.37], [0.64, 0.59, 0.53], layer * 0.2 + grain * 0.5 + blotch * 0.5);
        c = mix(c, [0.56, 0.45, 0.34], smooth(0.45, 0.75, warp) * 0.45);
        c = mix(c, [0.36, 0.4, 0.36], smooth(0.55, 0.8, blotch) * 0.35);
        let k = 1.0 - seam * 0.12 - crack * 0.5 - smooth(0.6, 0.8, pits) * 0.22
            + smooth(0.6, 0.9, grain) * 0.12;
        to8([c[0] * k, c[1] * k, c[2] * k])
    })
}

/// Weathered boards, six to a tile, running along `u`: grey-brown oak with
/// open grain, dark gaps, butt joints and nail heads. Tileable.
fn boards() -> Pixels {
    image(512, |u, v| {
        const N: f32 = 6.0;
        let row = (v * N).floor();
        let across = (v * N).fract();
        let shift = hash(row as i32, 1, 883);
        let along = (u + shift).fract();
        let piece = (along * 2.0).floor();
        let tone = hash(row as i32, piece as i32, 887);
        let grain = noise(u * 6.0 + tone * 7.0, v * 170.0, 170, 907) * 0.6
            + noise(u * 3.0, v * 60.0 + tone * 3.0, 60, 911) * 0.4;
        let figure = fbm(u * 3.0 + tone, v * 12.0, 12, 919, 3);
        let mut c = mix([0.62, 0.52, 0.42], [0.3, 0.24, 0.19], grain * 0.6 + figure * 0.3);
        let k = 0.78 + 0.4 * tone;
        c = [c[0] * k, c[1] * k, c[2] * k];
        // The gaps between boards and the joints at their ends.
        let gap = 1.0 - smooth(0.0, 0.06, across.min(1.0 - across));
        let end = (along * 2.0).fract();
        let joint = 1.0 - smooth(0.0, 0.006, end.min(1.0 - end));
        c = mix(c, [0.05, 0.04, 0.035], (gap * 0.9).max(joint * 0.8));
        // Nail heads near every joint.
        let nail = vec2(
            (end.min(1.0 - end) - 0.02) * 6.0,
            (across - 0.25).abs().min((across - 0.75).abs()),
        );
        if nail.length() < 0.045 {
            c = [0.12, 0.1, 0.09];
        }
        to8(c)
    })
}

/// Sand: fine grains, faint ripples, a few pebbles and bits of shell.
fn sand() -> Pixels {
    image(256, |u, v| {
        let grain = hash((u * 256.0) as i32, (v * 256.0) as i32, 929);
        let soft = fbm(u * 6.0, v * 6.0, 6, 937, 3);
        let ripple = ((v * 14.0 + fbm(u * 3.0, v * 3.0, 3, 941, 2) * 2.0) * TAU).sin() * 0.5 + 0.5;
        let mut c =
            mix([0.7, 0.6, 0.44], [0.86, 0.78, 0.6], soft * 0.6 + ripple * 0.25 + grain * 0.25);
        let (cx, cy) = ((u * 12.0).floor() as i32, (v * 12.0).floor() as i32);
        let at = vec2(hash(cx, cy, 947), hash(cx, cy, 953)) * 0.6 + Vec2::splat(0.2);
        let dist = (vec2((u * 12.0).fract(), (v * 12.0).fract()) - at).length();
        let kind = hash(cx, cy, 967);
        if kind > 0.7 && dist < 0.05 + 0.08 * hash(cx, cy, 971) {
            c = if kind > 0.9 {
                [0.92, 0.88, 0.8]
            } else {
                mix([0.4, 0.38, 0.36], [0.6, 0.56, 0.5], dist * 8.0)
            };
        }
        to8(c)
    })
}

/// The water's face: a net of bright ripples over a mid tone. Tileable.
fn ripples() -> Pixels {
    image(256, |u, v| {
        let wx = fbm(u * 4.0, v * 4.0, 4, 977, 3) * 0.9;
        let wy = fbm(u * 4.0 + 1.7, v * 4.0, 4, 983, 3) * 0.9;
        let a = (fbm(u * 5.0 + wx, v * 5.0 + wy, 5, 991, 3) - 0.5).abs();
        let b = (fbm(u * 9.0 + wy, v * 9.0 + wx, 9, 997, 2) - 0.5).abs();
        let web = (1.0 - smooth(0.0, 0.06, a)) * 0.7 + (1.0 - smooth(0.0, 0.05, b)) * 0.35;
        let k = 0.62 + 0.38 * web.min(1.0);
        to8([k, k, k])
    })
}

/// The sunset beyond the mouth of the cave: the sun on the horizon, lit
/// clouds, headlands and sea stacks, gulls, the sun's road on the sea.
fn sunset() -> Pixels {
    image_wh(1024, 512, |u, v| {
        // In metres on the backdrop: across it, and over the horizon.
        let x = (u - 0.5) * 40.0;
        let y = (0.76 - v) * 17.8;
        let sun = vec2(x, y - 0.35);
        let r = sun.length();
        if y > 0.0 {
            let t = (y / 13.0).clamp(0.0, 1.0);
            let mut c = if t < 0.12 {
                mix([1.0, 0.74, 0.34], [0.98, 0.48, 0.2], t / 0.12)
            } else if t < 0.4 {
                mix([0.98, 0.48, 0.2], [0.62, 0.26, 0.36], (t - 0.12) / 0.28)
            } else {
                mix([0.62, 0.26, 0.36], [0.1, 0.12, 0.3], (t - 0.4) / 0.6)
            };
            // The sun's glow, and the sun.
            let halo = (-r * r / 30.0).exp();
            c = mix(c, [1.0, 0.82, 0.45], halo * 0.7);
            // Bars of cloud, lit from under.
            let band = fbm(u * 5.0, v * 26.0, 64, 1009, 4);
            let cloud =
                smooth(0.52, 0.7, band) * smooth(0.6, 2.2, y) * (1.0 - smooth(8.0, 12.0, y));
            let under = fbm(u * 5.0, (v + 0.012) * 26.0, 64, 1009, 4);
            let lit = smooth(0.0, 0.12, band - under);
            let col = mix([0.3, 0.14, 0.26], [1.0, 0.56, 0.3], lit * (1.0 - t) + halo * 0.5);
            c = mix(c, col, cloud * 0.85);
            if r < 1.25 {
                c = mix([1.0, 0.95, 0.7], [1.0, 0.78, 0.36], r / 1.25);
            }
            // Headlands, far and hazy to one side, a near stack to the other.
            let far = 2.4 * fbm(u * 6.0, 0.3, 64, 1013, 3) * smooth(-4.5, -9.0, x)
                + 0.9 * smooth(-12.0, -17.0, x);
            if y < far {
                c = mix([0.42, 0.22, 0.3], [0.3, 0.16, 0.26], y / far.max(0.1));
            }
            // A crag: steep sides, a broken top.
            let crag = |cx: f32, w: f32, h: f32, seed: u32| {
                let d = ((x - cx) / w).abs();
                let top = 0.62 + 0.38 * fbm(x * 0.9 + 3.0, 0.5, 64, seed, 4);
                let lean = 1.0 - smooth(0.25, 1.0, d).powf(1.6);
                h * top * lean.max(0.0)
            };
            let near = crag(14.2, 4.4, 8.0, 1019).max(crag(9.2, 1.3, 3.4, 1021));
            if y < near {
                let rough = fbm(u * 40.0, v * 40.0, 64, 1021, 3);
                let lit = smooth(0.5, 0.0, near - y) * 0.5 + rough * 0.5;
                c = mix([0.1, 0.06, 0.1], [0.36, 0.17, 0.15], lit * 0.7);
            }
            let stack = crag(-5.4, 0.9, 2.3, 1023).max(crag(-6.6, 0.6, 1.1, 1027));
            if y < stack {
                c = mix([0.2, 0.1, 0.14], [0.4, 0.2, 0.2], smooth(0.4, 0.0, stack - y) * 0.6);
            }
            // Gulls: small dark strokes with bent wings.
            for (gx, gy, s) in [
                (-3.0f32, 5.2f32, 0.5f32),
                (-1.4, 6.1, 0.38),
                (3.4, 4.3, 0.44),
                (5.6, 6.6, 0.3),
                (-6.5, 7.4, 0.34),
            ] {
                let (dx, dy) = ((x - gx) / s, (y - gy) / s);
                if dx.abs() < 1.0 && (dy - 0.45 * (1.0 - (dx.abs() - 0.5).abs() * 2.0)).abs() < 0.13
                {
                    c = mix(c, [0.08, 0.05, 0.1], 0.85);
                }
            }
            to8(c)
        } else {
            // The sea: the sky's gold near the horizon, dark near by, and
            // the sun's road in broken bars of light.
            let d = (-y / 4.2).clamp(0.0, 1.0);
            let mut c = mix([0.9, 0.5, 0.26], [0.1, 0.24, 0.3], smooth(0.0, 0.55, d));
            let wave = noise(u * 90.0, v * 900.0 / (1.0 + d * 6.0), 1024, 1031);
            let road = (-(x / (0.9 + d * 4.0)).powi(2)).exp();
            let glint = smooth(0.42 - road * 0.25, 0.75, wave);
            c = mix(c, [1.0, 0.8, 0.42], (glint * (0.25 + road * 0.75)).min(1.0) * (1.0 - d * 0.4));
            to8(c)
        }
    })
}

/// A canvas the atlas is drawn on, in 0..1 coordinates.
struct Canvas {
    n: usize,
    px: Vec<[f32; 3]>,
}

impl Canvas {
    /// Paints the rectangle `r` (x0, y0, x1, y1) with `f(u, v)`, `u` and
    /// `v` going 0..1 across it.
    fn fill(&mut self, r: Part, f: impl Fn(f32, f32) -> [f32; 3]) {
        let n = self.n as f32;
        let (x0, x1) = ((r.0 * n) as usize, ((r.2 * n) as usize).min(self.n));
        let (y0, y1) = ((r.1 * n) as usize, ((r.3 * n) as usize).min(self.n));
        for y in y0..y1 {
            for x in x0..x1 {
                let (u, v) = ((x as f32 + 0.5) / n, (y as f32 + 0.5) / n);
                self.px[y * self.n + x] = f((u - r.0) / (r.2 - r.0), (v - r.1) / (r.3 - r.1));
            }
        }
    }

    /// Blends `color` over what lies within `w / 2` of the segment `a b`.
    fn line(&mut self, a: Vec2, b: Vec2, w: f32, color: [f32; 3], alpha: f32) {
        let n = self.n as f32;
        let pad = w / 2.0 + 1.0 / n;
        let lo = (a.min(b) - Vec2::splat(pad)).max(Vec2::ZERO) * n;
        let hi = ((a.max(b) + Vec2::splat(pad)) * n).min(Vec2::splat(n - 1.0));
        let d = b - a;
        let len2 = d.length_squared().max(1e-12);
        for y in lo.y as usize..=hi.y.max(0.0) as usize {
            for x in lo.x as usize..=hi.x.max(0.0) as usize {
                let p = vec2((x as f32 + 0.5) / n, (y as f32 + 0.5) / n);
                let t = ((p - a).dot(d) / len2).clamp(0.0, 1.0);
                let dist = (p - a - d * t).length();
                let k = ((w / 2.0 - dist) * n + 0.5).clamp(0.0, 1.0) * alpha;
                if k > 0.0 {
                    let c = &mut self.px[y * self.n + x];
                    *c = mix(*c, color, k);
                }
            }
        }
    }

    fn pixels(self) -> Pixels {
        let mut rgba = Vec::with_capacity(self.n * self.n * 4);
        for c in &self.px {
            let c = to8(*c);
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        Pixels { width: self.n as u16, height: self.n as u16, rgba }
    }
}

/// The atlas: the chart of a coast, the ship's flag, the mark stencilled
/// on the crates, and plain canvas.
fn atlas() -> Pixels {
    let n = detailed(512) as usize;
    let mut c = Canvas { n, px: vec![[0.0; 3]; n * n] };
    let ink = [0.2, 0.13, 0.08];
    // The chart: parchment with a coast, islands and soundings.
    c.fill(CHART, |u, v| {
        let grain = fbm(u * 5.0, v * 5.0, 5, 1033, 4);
        let edge = (u.min(1.0 - u).min(v).min(1.0 - v) * 10.0).min(1.0);
        let paper = mix([0.86, 0.76, 0.54], [0.7, 0.58, 0.38], grain * 0.8);
        // The land: where a slow noise is high; a darker line on its shore.
        let land = fbm(u * 2.6 + 4.0, v * 2.6, 16, 1039, 4) + (u - 0.5) * 0.5;
        let mut col = if land > 0.62 {
            mix(paper, [0.56, 0.5, 0.3], 0.55)
        } else {
            mix(paper, [0.5, 0.66, 0.62], 0.25 * smooth(0.62, 0.45, land))
        };
        col = mix(col, ink, (1.0 - smooth(0.0, 0.012, (land - 0.62).abs())) * 0.85);
        mix([0.42, 0.3, 0.16], col, 0.5 + 0.5 * edge)
    });
    let at =
        |x: f32, y: f32| vec2(CHART.0 + (CHART.2 - CHART.0) * x, CHART.1 + (CHART.3 - CHART.1) * y);
    // The compass rose with its lines of bearing.
    let rose = (0.24, 0.7);
    for k in 0..16 {
        let d = Vec2::from_angle(k as f32 / 16.0 * TAU);
        let len = if k % 4 == 0 {
            0.13
        } else if k % 2 == 0 {
            0.09
        } else {
            0.06
        };
        c.line(at(rose.0, rose.1), at(rose.0 + d.x * len, rose.1 + d.y * len), 0.0022, ink, 0.9);
        c.line(at(rose.0, rose.1), at(rose.0 + d.x * 0.9, rose.1 + d.y * 0.9), 0.0007, ink, 0.25);
    }
    for k in 0..24 {
        let p = |k: i32| {
            let d = Vec2::from_angle(k as f32 / 24.0 * TAU) * 0.075;
            at(rose.0 + d.x, rose.1 + d.y)
        };
        c.line(p(k), p(k + 1), 0.0014, ink, 0.8);
    }
    c.line(at(rose.0, rose.1 - 0.13), at(rose.0, rose.1 - 0.17), 0.004, [0.6, 0.14, 0.1], 0.9);
    // The course in dashes round the cape to a cross in a cove.
    let course = [(0.1, 0.3), (0.26, 0.4), (0.4, 0.36), (0.5, 0.5), (0.62, 0.58), (0.7, 0.52)];
    for w in course.windows(2) {
        for k in 0..5 {
            let (a, b) = (k as f32 / 5.0, (k as f32 + 0.55) / 5.0);
            let p = |t: f32| at(w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
            c.line(p(a), p(b), 0.0022, [0.6, 0.14, 0.1], 0.9);
        }
    }
    for s in [-1.0f32, 1.0] {
        c.line(
            at(0.7 - 0.03, 0.52 - 0.03 * s),
            at(0.7 + 0.03, 0.52 + 0.03 * s),
            0.004,
            [0.6, 0.14, 0.1],
            1.0,
        );
    }
    c.line(at(0.04, 0.04), at(0.96, 0.04), 0.002, ink, 0.8);
    c.line(at(0.04, 0.96), at(0.96, 0.96), 0.002, ink, 0.8);
    c.line(at(0.04, 0.04), at(0.04, 0.96), 0.002, ink, 0.8);
    c.line(at(0.96, 0.04), at(0.96, 0.96), 0.002, ink, 0.8);

    // The flag: teal and cream bands, a rust lozenge with a ring in it.
    c.fill(FLAG, |u, v| {
        let cloth = 0.9 + 0.1 * noise(u * 120.0, v * 60.0, 120, 1049);
        let p = vec2((u - 0.42) * 2.0, v - 0.5);
        let lozenge = p.x.abs() * 0.75 + p.y.abs();
        let base = if (v - 0.5).abs() < 0.17 { [0.9, 0.84, 0.66] } else { [0.08, 0.38, 0.4] };
        let col = if lozenge < 0.3 {
            if (p.length() - 0.14).abs() < 0.035 { [0.92, 0.86, 0.68] } else { [0.7, 0.24, 0.12] }
        } else if lozenge < 0.34 {
            [0.1, 0.08, 0.08]
        } else {
            base
        };
        [col[0] * cloth, col[1] * cloth, col[2] * cloth]
    });
    // The mark on the crates: a stencil of waves under a ring, in a square
    // of pale paint on the boards.
    c.fill(MARK, |u, v| {
        let wood = mix([0.62, 0.5, 0.36], [0.44, 0.34, 0.24], noise(u * 3.0, v * 40.0, 64, 1051));
        let worn = fbm(u * 9.0, v * 9.0, 9, 1061, 3);
        let p = vec2(u - 0.5, v - 0.5);
        let e = u.min(1.0 - u).min(v).min(1.0 - v);
        let ring = ((p - vec2(0.0, -0.1)).length() - 0.17).abs() < 0.035;
        let wave = v > 0.62
            && v < 0.86
            && ((v - 0.68 - 0.03 * (u * 24.0).sin()).abs() < 0.022
                || (v - 0.8 - 0.03 * (u * 24.0).sin()).abs() < 0.022)
            && u > 0.16
            && u < 0.84;
        let bar = (p.x.abs() < 0.03) && v > 0.2 && v < 0.6;
        let paint =
            if e > 0.06 && e < 0.1 || ring || wave || bar { [0.12, 0.1, 0.1] } else { wood };
        mix(paint, wood, smooth(0.45, 0.75, worn) * 0.7)
    });
    // Plain canvas: a coarse weave with a seam.
    c.fill((0.0, 0.5, 1.0, 1.0), |u, v| {
        let warp = noise(u * 160.0, v * 3.0, 160, 1063);
        let weft = noise(u * 3.0, v * 90.0, 90, 1069);
        let stain = fbm(u * 4.0, v * 3.0, 4, 1087, 3);
        let k = 0.78 + 0.12 * warp + 0.1 * weft - 0.14 * smooth(0.5, 0.8, stain);
        let seam = if (u - 0.5).abs() < 0.004 { 0.8 } else { 1.0 };
        [k * seam, k * seam, k * seam]
    });
    c.pixels()
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The rock of the cave, dark, and its mouth open on the sunset.
    gradient(wall, rgb(40, 34, 36), rgb(64, 50, 42), 5);
    let mouth =
        Rect::new(wall.x + wall.w * 0.04, wall.y + wall.h * 0.2, wall.w * 0.5, wall.h * 0.8);
    let sea = mouth.y + mouth.h * 0.62;
    gradient(
        Rect::new(mouth.x, mouth.y, mouth.w, sea - mouth.y),
        rgb(70, 50, 110),
        rgb(250, 150, 70),
        6,
    );
    gradient(
        Rect::new(mouth.x, sea, mouth.w, mouth.y + mouth.h - sea),
        rgb(230, 130, 70),
        rgb(20, 120, 130),
        4,
    );
    let sun = vec2(mouth.x + mouth.w * 0.3, sea);
    draw_circle(sun.x, sun.y - 1.0, 5.0, rgba(255, 220, 140, 0.5));
    draw_circle(sun.x, sun.y - 1.0, 3.2, rgb(255, 236, 170));
    draw_rectangle(mouth.x, sea, mouth.w, mouth.y + mouth.h - sea, rgba(20, 110, 120, 0.35));
    for k in 0..4 {
        let w = 3.0 + k as f32 * 2.5;
        draw_line(
            sun.x - w,
            sea + 2.0 + k as f32 * 2.2,
            sun.x + w,
            sea + 2.0 + k as f32 * 2.2,
            1.0,
            rgba(255, 200, 120, 0.8),
        );
    }
    // The ragged edge of the mouth: rock biting into the sky.
    let rock = rgb(34, 28, 30);
    for k in 0..9 {
        let t = k as f32 / 8.0;
        let x = mouth.x + mouth.w * t;
        let drop =
            wall.h * (0.06 + 0.16 * (t * 2.0 - 1.0).powi(2) + 0.05 * ((k * 7 % 5) as f32 / 5.0));
        draw_triangle(
            vec2(x - 6.0, mouth.y - 1.0),
            vec2(x + 6.0, mouth.y - 1.0),
            vec2(x + 1.0, mouth.y + drop),
            rock,
        );
    }
    quad(
        vec2(mouth.x, mouth.y),
        vec2(mouth.x + mouth.w * 0.1, mouth.y),
        vec2(mouth.x + mouth.w * 0.03, mouth.y + mouth.h),
        vec2(mouth.x, mouth.y + mouth.h),
        rock,
    );
    quad(
        vec2(mouth.x + mouth.w * 0.9, mouth.y),
        vec2(mouth.x + mouth.w + 1.0, mouth.y),
        vec2(mouth.x + mouth.w + 1.0, mouth.y + mouth.h),
        vec2(mouth.x + mouth.w * 0.97, mouth.y + mouth.h),
        rock,
    );
    // The ship in the mouth: hull, mast, furled sail, flag and lantern.
    let (sx, sy) = (mouth.x + mouth.w * 0.66, sea + 3.0);
    quad(
        vec2(sx - 14.0, sy - 4.0),
        vec2(sx + 13.0, sy - 5.0),
        vec2(sx + 10.0, sy + 2.0),
        vec2(sx - 10.0, sy + 2.0),
        rgb(26, 20, 20),
    );
    draw_line(sx - 13.0, sy - 3.4, sx + 12.5, sy - 4.2, 1.0, rgb(200, 140, 50));
    draw_line(sx, sy - 4.0, sx, wall.y + wall.h * 0.24, 1.4, rgb(60, 40, 28));
    draw_line(
        sx - 7.0,
        wall.y + wall.h * 0.4,
        sx + 7.0,
        wall.y + wall.h * 0.4,
        2.2,
        rgb(220, 204, 170),
    );
    draw_line(sx, sy - 9.0, sx + 11.0, sy - 9.5, 2.2, rgb(220, 204, 170));
    draw_line(sx - 14.0, sy - 5.0, sx - 22.0, sy - 8.0, 1.0, rgb(60, 40, 28));
    draw_line(sx - 22.0, sy - 8.0, sx, wall.y + wall.h * 0.3, 0.6, rgba(20, 16, 16, 0.9));
    draw_line(sx + 12.0, sy - 5.0, sx, wall.y + wall.h * 0.3, 0.6, rgba(20, 16, 16, 0.9));
    quad(
        vec2(sx, wall.y + wall.h * 0.24),
        vec2(sx + 6.0, wall.y + wall.h * 0.26),
        vec2(sx + 6.0, wall.y + wall.h * 0.31),
        vec2(sx, wall.y + wall.h * 0.3),
        rgb(20, 110, 110),
    );
    draw_circle(sx + 13.5, sy - 7.0, 2.2, rgba(255, 200, 110, 0.45));
    draw_circle(sx + 13.5, sy - 7.0, 1.1, rgb(255, 224, 150));
    // A torch on the rock, and the store under it: barrels and a chest.
    let tx = wall.x + wall.w * 0.76;
    let ty = wall.y + wall.h * 0.46;
    draw_circle(tx, ty - 2.0, 9.0, rgba(255, 140, 50, 0.16));
    draw_circle(tx, ty - 2.0, 5.0, rgba(255, 160, 60, 0.3));
    draw_line(tx, ty + 6.0, tx, ty, 1.4, rgb(16, 14, 14));
    draw_triangle(
        vec2(tx - 2.2, ty),
        vec2(tx + 2.2, ty),
        vec2(tx + 0.4, ty - 6.5),
        rgb(255, 170, 60),
    );
    draw_triangle(vec2(tx - 1.2, ty), vec2(tx + 1.2, ty), vec2(tx, ty - 3.6), rgb(255, 236, 150));
    // The quay's boards and the sand.
    gradient(floor, rgb(120, 96, 70), rgb(70, 54, 40), 5);
    for k in 0..9 {
        let x = floor.x + floor.w * k as f32 / 8.0;
        draw_line(
            x,
            floor.y,
            floor.x + floor.w * 0.5 + (x - floor.x - floor.w * 0.5) * 1.5,
            floor.y + floor.h,
            1.0,
            rgba(30, 22, 16, 0.6),
        );
    }
    draw_rectangle(floor.x, floor.y, floor.w, 2.0, rgb(52, 40, 30));
    let by = floor.y + 1.0;
    for (dx, h, w) in [(wall.w * 0.84, 13.0f32, 8.0f32), (wall.w * 0.93, 11.0, 7.0)] {
        let x = wall.x + dx;
        draw_rectangle(x - w / 2.0, by - h, w, h, rgb(126, 86, 48));
        draw_ellipse(x, by - h, w / 2.0, 1.4, rgb(150, 106, 62));
        for f in [0.25f32, 0.75] {
            draw_line(x - w / 2.0, by - h * f, x + w / 2.0, by - h * f, 1.0, rgb(30, 26, 24));
        }
    }
    let (cx, cy) = (wall.x + wall.w * 0.68, by + 3.0);
    draw_rectangle(cx - 8.0, cy - 7.0, 16.0, 8.0, rgb(110, 68, 34));
    draw_rectangle(cx - 8.0, cy - 12.5, 16.0, 3.0, rgb(92, 56, 28));
    draw_ellipse(cx, cy - 7.5, 7.0, 3.0, rgb(250, 200, 70));
    draw_circle(cx - 3.0, cy - 9.0, 0.9, rgb(255, 240, 170));
    draw_circle(cx + 2.5, cy - 8.0, 0.9, rgb(230, 50, 60));
    for x in [cx - 4.5, cx + 4.5] {
        draw_line(x, cy - 7.0, x, cy + 1.0, 1.2, rgb(26, 22, 22));
    }
    // The lamp: lanterns under a spar on ropes.
    let ly = wall.y + wall.h * 0.42;
    draw_line(
        table_c.x - table_w * 0.36,
        ly - 4.0,
        table_c.x + table_w * 0.36,
        ly - 4.0,
        2.2,
        rgb(150, 106, 62),
    );
    for s in [-1.0f32, 1.0] {
        draw_line(
            table_c.x + s * table_w * 0.3,
            ly - 4.0,
            table_c.x + s * table_w * 0.22,
            wall.y,
            0.8,
            rgb(170, 140, 90),
        );
    }
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        draw_line(x, ly - 4.0, x, ly - 1.0, 0.8, rgb(170, 140, 90));
        draw_circle(x, ly + 1.5, 3.0, rgba(255, 200, 110, 0.35));
        draw_rectangle(x - 1.5, ly - 1.0, 3.0, 4.6, rgb(255, 222, 150));
        draw_rectangle(x - 2.0, ly - 1.6, 4.0, 1.0, rgb(190, 140, 60));
        draw_rectangle(x - 2.0, ly + 3.4, 4.0, 1.0, rgb(190, 140, 60));
    }
}
