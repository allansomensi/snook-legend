//! Olympus: a temple open to the sky on a mountain top at sunrise. Rows of
//! fluted marble columns with gilded capitals carry a gilded frieze and a
//! coffered roof open over the table; beyond them a sea of clouds lit pink
//! and gold, peaks piercing it, a far temple on a crag. A polished floor
//! inlaid with a golden sunburst and a laurel wreath, statues, a throne, an
//! altar fire, a fountain, tripods, laurel trees and banners.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices. The cameras' room is the same size as the
//! others; the temple's platform and roof reach beyond it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::add_view;
use crate::halls::{Lighting, add_glow, cell, lamp_xs, light, rgb, smooth, table_lights};
use crate::living::{self, Kind, View, Water};
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.5;

/// How far the columns' axes stand outside the cameras' room.
const OUT: f32 = 0.45;
/// How far the platform reaches beyond the room.
const EDGE: f32 = 1.35;
/// The top of the columns, of the architrave, of the frieze, and the
/// coffered ceiling.
const CAP: f32 = 4.7;
const ARCHITRAVE: f32 = 5.05;
const FRIEZE: f32 = 5.5;
const ROOF: f32 = 5.64;
/// Half the opening in the roof, over the table.
const OPEN: Vec2 = vec2(3.4, 2.0);
/// The sea of clouds lies this far below the floor, and the sky is this
/// far away.
const SEA: f32 = -3.0;
const SKY: f32 = 30.0;
/// Half the square of inlaid floor under the table.
const INLAY: f32 = 2.8;

const GOLD: Color = Color::new(0.96, 0.74, 0.28, 1.0);
const GOLD_DEEP: Color = Color::new(0.8, 0.56, 0.18, 1.0);
const WHITE_MARBLE: Color = Color::new(0.97, 0.96, 0.94, 1.0);
const LAPIS: Color = Color::new(0.14, 0.24, 0.56, 1.0);

/// Gilding, polished marble and water: (specular, shininess, coat).
const GILT: (f32, f32, f32) = (1.7, 90.0, 0.65);
const POLISH: (f32, f32, f32) = (0.5, 70.0, 0.3);
const WATER: (f32, f32, f32) = (2.0, 160.0, 0.8);

/// Where the sun rises: over the right-hand end of the temple.
fn sun_dir() -> Vec3 {
    vec3(24.0, 5.4, -6.0).normalize()
}

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.15, 0.13, 0.14)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.2, Color::new(1.0, 0.9, 0.68, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The hall's light for a temple with no walls and a high roof:
/// [`Lighting::at`] darkens what is near the usual walls and ceiling, which
/// here are open air, so that share is taken out again.
struct Bake<'a> {
    lit: &'a Lighting,
    gloss: bool,
    ultra: bool,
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
        let new = 0.62 + 0.38 * smooth(0.0, 0.4, p.y).min(smooth(0.0, 0.5, ROOF - p.y));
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

    /// The polished floor: laid a little see-through over its own
    /// reflection on Ultra (`reflect`: how much of it shows).
    fn floor(&self, kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>, reflect: f32) {
        let alpha = ((1.0 - reflect) * 255.0).round() as u8;
        for v in &mut mb.vertices {
            v.color[3] = alpha;
        }
        mb.bake(|p, n| self.at(p, n));
        let surface = if self.ultra { Surface::baked(0.6, 70.0, 0.3) } else { Surface::UNLIT };
        kit.add(mb, tex, surface, Layer::Floor);
    }
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

fn color3(c: Vec3) -> Color {
    Color::new(c.x.clamp(0.0, 1.0), c.y.clamp(0.0, 1.0), c.z.clamp(0.0, 1.0), 1.0)
}

/// A place and the way a thing stands there: its own +Z is its front.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec3,
    yaw: f32,
    scale: f32,
}

impl Spot {
    fn new(at: Vec3, yaw: f32) -> Spot {
        Spot { at, yaw, scale: 1.0 }
    }

    /// A direction of the thing, in the room.
    fn dir(&self, local: Vec3) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * local
    }

    /// A point of the thing, in the room.
    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.at + self.dir(vec3(x, y, z)) * self.scale
    }

    /// A box of the thing.
    fn cube(&self, mb: &mut MeshBuilder, c: Vec3, size: Vec3, color: Color) {
        mb.cuboid(self.p(c.x, c.y, c.z), size * self.scale, self.yaw, color, 1.0);
    }
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad(p, [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)], color);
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
            let n = (d / r).normalize_or_zero();
            mb.push(c + d * r, vec2(k as f32 / segs as f32, j as f32 / rings as f32), n, color);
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

/// A shape turned round any axis from `at`: `profile` is (distance along
/// the axis, radius) pairs. Its texture coordinates go round it (u) and
/// along the axis in metres (v). Its ends stay open.
fn spun(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
) {
    let axis = axis.normalize_or_zero();
    let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(side).normalize_or_zero();
    let v = axis.cross(u);
    let n = profile.len();
    let first = mb.len() as u16;
    for k in 0..=segs {
        let a = k as f32 / segs as f32 * TAU;
        let radial = u * a.cos() + v * a.sin();
        for i in 0..n {
            let (p0, p1) = (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)]);
            let slope = vec2(p1.0 - p0.0, p0.1 - p1.1).normalize_or_zero();
            let normal = (radial * slope.x + axis * slope.y).normalize_or_zero();
            let uv = vec2(k as f32 / segs as f32, profile[i].0);
            mb.push(at + axis * profile[i].0 + radial * profile[i].1, uv, normal, color);
        }
    }
    let stride = n as u16;
    for k in 0..segs as u16 {
        for i in 0..stride - 1 {
            let a = first + k * stride + i;
            let b = a + stride;
            mb.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
}

/// A round rod from `a` to `b`.
fn tube(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color) {
    spun(mb, a, b - a, &[(0.0, r), ((b - a).length(), r)], segs, color);
}

/// A limb: a round rod from `a` to `b`, `ra` and `rb` thick, with a ball
/// at each joint.
fn limb(mb: &mut MeshBuilder, a: Vec3, b: Vec3, (ra, rb): (f32, f32), segs: u32, color: Color) {
    let len = (b - a).length();
    spun(mb, a, b - a, &[(0.0, ra), (len, rb)], segs, color);
    ball(mb, a, Vec3::splat(ra), 6, color);
    ball(mb, b, Vec3::splat(rb), 6, color);
}

/// Part of a ring of round rod in the plane of `u` and `v` (`turns`: from
/// where to where round it).
#[derive(Clone, Copy)]
struct Arc {
    c: Vec3,
    u: Vec3,
    v: Vec3,
    turns: (f32, f32),
}

impl Arc {
    fn at(&self, t: f32) -> Vec3 {
        let a = (self.turns.0 + (self.turns.1 - self.turns.0) * t) * TAU;
        self.c + self.u * a.cos() + self.v * a.sin()
    }
}

fn arc(mb: &mut MeshBuilder, arc: Arc, r: f32, steps: u32, color: Color) {
    const SIDES: u32 = 5;
    let first = mb.len() as u16;
    let normal = arc.u.cross(arc.v).normalize_or_zero();
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let p = arc.at(t);
        let along = (arc.at(t + 0.01) - arc.at(t - 0.01)).normalize_or_zero();
        let out = along.cross(normal).normalize_or_zero();
        for j in 0..=SIDES {
            let a = j as f32 / SIDES as f32 * TAU;
            let n = out * a.cos() + normal * a.sin();
            mb.push(p + n * r, Vec2::ZERO, n, color);
        }
    }
    let row = SIDES as u16 + 1;
    for k in 0..steps as u16 {
        for j in 0..SIDES as u16 {
            let a = first + k * row + j;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A flame of several tongues at `at`, `h` high.
fn flame(mb: &mut MeshBuilder, at: Vec3, h: f32, segs: u32) {
    let from = mb.indices.len();
    for (k, (dx, dz, s)) in
        [(0.0f32, 0.0f32, 1.0f32), (0.35, 0.1, 0.62), (-0.25, 0.3, 0.7), (-0.1, -0.36, 0.55)]
            .into_iter()
            .enumerate()
    {
        let first = mb.len();
        let hh = h * s;
        let base = at + vec3(dx, 0.0, dz) * h * 0.5;
        let profile = [
            (0.0, 0.0),
            (0.1 * hh, 0.2 * hh),
            (0.3 * hh, 0.24 * hh),
            (0.6 * hh, 0.13 * hh),
            (0.84 * hh, 0.05 * hh),
            (hh, 0.0),
        ];
        mb.lathe(base, &profile, segs, WHITE);
        let lean = vec3((k as f32 * 2.1).sin(), 0.0, (k as f32 * 1.3).cos()) * 0.12 * hh;
        for v in &mut mb.vertices[first..] {
            let t = ((v.position.y - base.y) / hh).clamp(0.0, 1.0);
            v.position += lean * t * t;
            let c = vec3(1.0, 0.95, 0.66).lerp(vec3(1.0, 0.45, 0.1), smooth(0.05, 0.9, t));
            v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
        }
    }
    mb.burns_round(from, at, h * 0.42, h * 1.15);
}

/// The meshes the temple's things are made in.
#[derive(Default)]
struct Parts {
    /// Polished marble (the marble texture).
    marble: MeshBuilder,
    /// Fluted marble: the columns' shafts, the statues' gowns.
    fluted: MeshBuilder,
    /// Gilding.
    gold: MeshBuilder,
    /// The carved and painted ornaments (the ornament texture).
    ornament: MeshBuilder,
    /// Leaves.
    green: MeshBuilder,
    /// Flames.
    glow: MeshBuilder,
    /// Water.
    water: MeshBuilder,
}

/// A column: a plinth and a moulded base, a fluted shaft that narrows
/// upwards, a gilded capital of leaves under a square abacus.
fn column(parts: &mut Parts, at: Vec3, segs: u32, leaves: bool) {
    let marble = &mut parts.marble;
    marble.cuboid(at + Vec3::Y * 0.06, vec3(0.9, 0.12, 0.9), 0.0, WHITE_MARBLE, 1.0);
    let base: &[(f32, f32)] = if segs > 10 {
        &[
            (0.12, 0.41),
            (0.16, 0.43),
            (0.2, 0.41),
            (0.22, 0.355),
            (0.27, 0.36),
            (0.31, 0.385),
            (0.36, 0.33),
        ]
    } else {
        &[(0.12, 0.42), (0.2, 0.42), (0.24, 0.35), (0.3, 0.385), (0.36, 0.33)]
    };
    let first = marble.len();
    spun(marble, at, Vec3::Y, base, segs, WHITE_MARBLE);
    for v in &mut marble.vertices[first..] {
        v.uv.x *= 2.0;
    }
    // The shaft, with twenty flutes.
    let first = parts.fluted.len();
    let shaft = [(0.36, 0.312), (1.6, 0.307), (2.9, 0.29), (4.16, 0.262)];
    spun(&mut parts.fluted, at, Vec3::Y, &shaft, segs, WHITE_MARBLE);
    for v in &mut parts.fluted.vertices[first..] {
        v.uv = vec2(v.uv.x * 20.0, v.uv.y * 0.5);
    }
    // The capital.
    let gold = &mut parts.gold;
    let bell = [(4.14, 0.285), (4.17, 0.3), (4.2, 0.275), (4.42, 0.32), (4.58, 0.43)];
    spun(gold, at, Vec3::Y, &bell, segs, GOLD);
    if leaves {
        // Two rows of leaves curling out from the bell.
        for (row, (y, h, n)) in [(4.2f32, 0.2f32, 8), (4.33, 0.22, 8)].into_iter().enumerate() {
            for k in 0..n {
                let a = (k as f32 + row as f32 * 0.5) / n as f32 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let side = vec3(-d.z, 0.0, d.x);
                let r = 0.285 + row as f32 * 0.03;
                let foot = at + d * r + Vec3::Y * y;
                let mid = at + d * (r + 0.05) + Vec3::Y * (y + h * 0.7);
                let tip = at + d * (r + 0.13) + Vec3::Y * (y + h);
                let w = 0.085;
                let c = tone(GOLD, 1.06);
                face(
                    gold,
                    [foot - side * w, foot + side * w, mid + side * w, mid - side * w],
                    d,
                    c,
                );
                face(
                    gold,
                    [mid - side * w, mid + side * w, tip + side * w * 0.4, tip - side * w * 0.4],
                    d + Vec3::Y,
                    c,
                );
            }
        }
    }
    parts.marble.cuboid(
        at + Vec3::Y * (CAP - 0.06),
        vec3(0.92, 0.12, 0.92),
        0.0,
        WHITE_MARBLE,
        1.0,
    );
    parts.gold.cuboid(at + Vec3::Y * (CAP - 0.135), vec3(0.86, 0.03, 0.86), 0.0, GOLD, 1.0);
}

/// A pedestal `h` high and `w` wide at `at`, with gilded fillets.
fn pedestal(parts: &mut Parts, at: Vec3, h: f32, w: f32) {
    let m = &mut parts.marble;
    m.cuboid(at + Vec3::Y * 0.07, vec3(w + 0.2, 0.14, w + 0.2), 0.0, WHITE_MARBLE, 1.0);
    m.cuboid(at + Vec3::Y * (h / 2.0), vec3(w, h - 0.28, w), 0.0, WHITE_MARBLE, 1.0);
    m.cuboid(at + Vec3::Y * (h - 0.07), vec3(w + 0.16, 0.14, w + 0.16), 0.0, WHITE_MARBLE, 1.0);
    for y in [0.155, h - 0.155] {
        parts.gold.cuboid(at + Vec3::Y * y, vec3(w + 0.06, 0.03, w + 0.06), 0.0, GOLD, 1.0);
    }
}

/// What a statue does.
#[derive(Clone, Copy, PartialEq)]
enum Pose {
    /// Draws a golden bow.
    Archer,
    /// Plays a golden lyre.
    Lyre,
    /// Winged, holds a wreath up to the sky.
    Winged,
}

/// A statue of white marble, half as tall again as a person: a figure in
/// a long pleated gown, its hair bound with a golden band, with golden
/// things in its hands.
fn statue(parts: &mut Parts, s: Spot, pose: Pose, segs: u32) {
    let k = s.scale;
    let m = WHITE_MARBLE;
    // The gown, in pleats to the feet, and its fold over the belt.
    let scaled = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> {
        profile.iter().map(|p| (p.0 * k, p.1 * k)).collect()
    };
    let first = parts.fluted.len();
    let gown = scaled(&[(0.0, 0.28), (0.04, 0.285), (0.45, 0.215), (0.9, 0.22), (1.12, 0.17)]);
    spun(&mut parts.fluted, s.at, Vec3::Y, &gown, segs, m);
    let fold = scaled(&[(1.0, 0.245), (1.03, 0.25), (1.18, 0.19), (1.23, 0.172)]);
    spun(&mut parts.fluted, s.at, Vec3::Y, &fold, segs, m);
    // The bodice, pleated too, flatter from front to back.
    let bodice = parts.fluted.len();
    let chest = scaled(&[
        (1.2, 0.168),
        (1.32, 0.19),
        (1.46, 0.205),
        (1.56, 0.19),
        (1.62, 0.12),
        (1.65, 0.06),
    ]);
    spun(&mut parts.fluted, s.at, Vec3::Y, &chest, segs, m);
    let front = s.dir(Vec3::Z);
    for v in &mut parts.fluted.vertices[bodice..] {
        let depth = (v.position - s.at).dot(front);
        v.position -= front * depth * 0.36;
    }
    for v in &mut parts.fluted.vertices[first..] {
        v.uv = vec2(v.uv.x * 14.0, v.uv.y * 0.6);
    }
    let belt = Arc {
        c: s.p(0.0, 1.225, 0.0),
        u: Vec3::X * 0.176 * k,
        v: Vec3::Z * 0.176 * k,
        turns: (0.0, 1.0),
    };
    arc(&mut parts.gold, belt, 0.014 * k, segs, GOLD);
    // The body and the head.
    let marble = &mut parts.marble;
    ball(marble, s.p(0.0, 1.6, 0.0), vec3(0.225, 0.075, 0.105) * k, segs, m);
    limb(marble, s.p(0.0, 1.64, 0.0), s.p(0.0, 1.78, 0.012), (0.058 * k, 0.05 * k), 8, m);
    ball(marble, s.p(0.0, 1.885, 0.018), vec3(0.096, 0.125, 0.108) * k, segs, m);
    // The hair, gilded: a cap, a knot behind.
    ball(&mut parts.gold, s.p(0.0, 1.915, -0.028), vec3(0.106, 0.112, 0.112) * k, segs, GOLD_DEEP);
    ball(&mut parts.gold, s.p(0.0, 1.9, -0.15), Vec3::splat(0.058 * k), 8, GOLD_DEEP);
    let band = Arc {
        c: s.p(0.0, 1.94, -0.01),
        u: s.dir(Vec3::X) * 0.108 * k,
        v: s.dir(vec3(0.0, 0.25, 1.0).normalize()) * 0.113 * k,
        turns: (0.0, 1.0),
    };
    arc(&mut parts.gold, band, 0.012 * k, segs.min(12), GOLD);
    // The arms.
    let arm = (0.047 * k, 0.038 * k);
    let fore = (0.038 * k, 0.03 * k);
    let arms = |marble: &mut MeshBuilder, sx: f32, elbow: Vec3, hand: Vec3| {
        let shoulder = s.p(sx * 0.215, 1.6, 0.0);
        limb(marble, shoulder, elbow, arm, 8, m);
        limb(marble, elbow, hand, fore, 8, m);
        ball(marble, hand, vec3(0.04, 0.05, 0.04) * k, 8, m);
    };
    let gold = &mut parts.gold;
    match pose {
        Pose::Archer => {
            let hand = s.p(0.8, 1.64, 0.1);
            let draw = s.p(-0.04, 1.6, 0.14);
            arms(marble, 1.0, s.p(0.5, 1.62, 0.05), hand);
            arms(marble, -1.0, s.p(-0.44, 1.63, -0.06), draw);
            // The bow, its string drawn back, and the arrow.
            let bow = Arc {
                c: hand - s.dir(Vec3::X) * 0.4 * k,
                u: s.dir(Vec3::X) * 0.4 * k,
                v: Vec3::Y * 0.66 * k,
                turns: (-0.17, 0.17),
            };
            arc(gold, bow, 0.016 * k, 12, GOLD);
            tube(gold, bow.at(0.0), draw, 0.004 * k, 4, GOLD);
            tube(gold, bow.at(1.0), draw, 0.004 * k, 4, GOLD);
            tube(gold, draw, hand + s.dir(Vec3::X) * 0.2 * k, 0.008 * k, 5, GOLD);
            let tip = hand + s.dir(Vec3::X) * 0.2 * k;
            spun(gold, tip, s.dir(Vec3::X), &[(0.0, 0.03 * k), (0.09 * k, 0.0)], 6, GOLD);
        }
        Pose::Lyre => {
            arms(marble, 1.0, s.p(0.36, 1.34, 0.02), s.p(0.31, 1.27, 0.16));
            arms(marble, -1.0, s.p(-0.29, 1.33, 0.1), s.p(0.1, 1.44, 0.22));
            // The lyre: a sound box, two horns, a yoke and its strings.
            let l = |x: f32, y: f32| s.p(0.28 + x, 1.38 + y, 0.2);
            ball(gold, l(0.0, -0.1), vec3(0.1, 0.075, 0.04) * k, 10, GOLD);
            for sx in [-1.0f32, 1.0] {
                let pts = [
                    l(sx * 0.07, -0.08),
                    l(sx * 0.16, 0.08),
                    l(sx * 0.15, 0.22),
                    l(sx * 0.1, 0.34),
                ];
                for w in pts.windows(2) {
                    tube(gold, w[0], w[1], 0.014 * k, 6, GOLD);
                }
            }
            tube(gold, l(-0.15, 0.29), l(0.15, 0.29), 0.012 * k, 6, GOLD);
            for i in 0..5 {
                let x = -0.06 + i as f32 * 0.03;
                tube(gold, l(x, 0.29), l(x * 0.7, -0.06), 0.003 * k, 4, tone(GOLD, 1.1));
            }
        }
        Pose::Winged => {
            arms(marble, 1.0, s.p(0.33, 1.72, 0.2), s.p(0.17, 1.98, 0.4));
            arms(marble, -1.0, s.p(-0.33, 1.72, 0.2), s.p(-0.17, 1.98, 0.4));
            // The wreath held out, and the wings raised: long feathers
            // tipped with gold.
            let wreath = Arc {
                c: s.p(0.0, 2.02, 0.42),
                u: s.dir(Vec3::X) * 0.19 * k,
                v: s.dir(vec3(0.0, 0.8, 0.6).normalize()) * 0.19 * k,
                turns: (0.0, 1.0),
            };
            arc(gold, wreath, 0.022 * k, 14, GOLD);
            for sx in [-1.0f32, 1.0] {
                let root = s.p(sx * 0.09, 1.6, -0.12);
                let n = 9;
                let bone = s.dir(vec3(sx * 0.62, 0.74, -0.25).normalize());
                for i in 0..n {
                    let t = i as f32 / (n - 1) as f32;
                    // From the long feathers at the tip to the short ones
                    // by the body.
                    let a = 1.2 - t * 1.75;
                    let len = (1.05 - t * 0.5) * k;
                    let d = s.dir(vec3(sx * a.cos(), a.sin(), -0.2).normalize());
                    let across = d.cross(s.dir(Vec3::Z)).normalize() * 0.085 * k;
                    let from = root + bone * (1.0 - t) * 0.8 * k - s.dir(Vec3::Z) * t * 0.03 * k;
                    let tip = from + d * len;
                    let mid = from.lerp(tip, 0.74);
                    let front = s.dir(Vec3::Z);
                    face(
                        marble,
                        [from - across * 0.7, from + across * 0.7, mid + across, mid - across],
                        front,
                        m,
                    );
                    face(
                        gold,
                        [mid - across, mid + across, tip + across * 0.25, tip - across * 0.25],
                        front,
                        GOLD,
                    );
                }
                // The wing's bony edge.
                limb(marble, root, root + bone * 0.82 * k, (0.055 * k, 0.03 * k), 6, m);
            }
        }
    }
}

/// A golden tripod with a bowl of fire; returns where the fire burns.
fn tripod(parts: &mut Parts, at: Vec3, segs: u32) -> Vec3 {
    let gold = &mut parts.gold;
    let top = 1.05;
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        let d = vec3(a.cos(), 0.0, a.sin());
        // A leg curving in to the bowl, on a lion's paw.
        let pts = [at + d * 0.3, at + d * 0.2 + Vec3::Y * 0.45, at + d * 0.24 + Vec3::Y * top];
        tube(gold, pts[0], pts[1], 0.02, 6, GOLD);
        tube(gold, pts[1], pts[2], 0.018, 6, GOLD);
        ball(gold, pts[0] + Vec3::Y * 0.02, vec3(0.045, 0.03, 0.045), 6, GOLD_DEEP);
        if segs > 10 {
            ball(gold, pts[1], Vec3::splat(0.03), 6, GOLD);
        }
    }
    for (y, r) in [(0.45f32, 0.2f32), (0.82, 0.225)] {
        let hoop = Arc { c: at + Vec3::Y * y, u: Vec3::X * r, v: Vec3::Z * r, turns: (0.0, 1.0) };
        arc(gold, hoop, 0.012, segs, GOLD);
    }
    let bowl = [(0.0, 0.03), (0.03, 0.16), (0.1, 0.27), (0.17, 0.31), (0.19, 0.325), (0.2, 0.3)];
    spun(gold, at + Vec3::Y * (top - 0.1), Vec3::Y, &bowl[..5], segs, GOLD);
    let fire = at + Vec3::Y * (top + 0.08);
    parts.glow.disc(fire, 0.29, segs, rgb(255, 150, 50));
    flame(&mut parts.glow, fire, 0.42, if segs > 10 { 8 } else { 6 });
    fire
}

/// A great urn with two handles and gilded bands.
fn urn(parts: &mut Parts, at: Vec3, h: f32, segs: u32) {
    let profile: Vec<(f32, f32)> = [
        (0.0, 0.16),
        (0.03, 0.17),
        (0.06, 0.1),
        (0.12, 0.09),
        (0.2, 0.2),
        (0.38, 0.31),
        (0.55, 0.33),
        (0.68, 0.27),
        (0.78, 0.14),
        (0.9, 0.12),
        (0.97, 0.19),
        (1.0, 0.2),
    ]
    .iter()
    .map(|p| (p.0 * h, p.1 * h))
    .collect();
    let first = parts.marble.len();
    spun(&mut parts.marble, at, Vec3::Y, &profile, segs, WHITE_MARBLE);
    parts.green.disc(at + Vec3::Y * 0.96 * h, 0.17 * h, segs, rgb(40, 36, 44));
    for v in &mut parts.marble.vertices[first..] {
        v.uv.x *= 2.0;
    }
    for (y, r) in [(0.55f32, 0.335f32), (0.78, 0.145), (0.985, 0.2)] {
        let hoop = Arc {
            c: at + Vec3::Y * y * h,
            u: Vec3::X * r * h,
            v: Vec3::Z * r * h,
            turns: (0.0, 1.0),
        };
        arc(&mut parts.gold, hoop, 0.012 * h, segs, GOLD);
    }
    for sx in [-1.0f32, 1.0] {
        let handle = Arc {
            c: at + vec3(sx * 0.2 * h, 0.8 * h, 0.0),
            u: Vec3::X * sx * 0.15 * h,
            v: Vec3::Y * 0.14 * h,
            turns: (-0.28, 0.3),
        };
        arc(&mut parts.gold, handle, 0.016 * h, 8, GOLD);
    }
}

/// A clipped laurel tree in a marble tub.
fn laurel(parts: &mut Parts, at: Vec3, segs: u32, seed: i32) {
    parts.marble.cuboid(at + Vec3::Y * 0.24, vec3(0.5, 0.48, 0.5), 0.0, WHITE_MARBLE, 1.0);
    parts.marble.cuboid(at + Vec3::Y * 0.5, vec3(0.58, 0.06, 0.58), 0.0, WHITE_MARBLE, 1.0);
    parts.gold.cuboid(at + Vec3::Y * 0.455, vec3(0.52, 0.03, 0.52), 0.0, GOLD, 1.0);
    parts.green.cuboid(at + Vec3::Y * 0.525, vec3(0.46, 0.02, 0.46), 0.0, rgb(66, 48, 34), 1.0);
    tube(&mut parts.green, at + Vec3::Y * 0.5, at + Vec3::Y * 1.35, 0.03, 6, rgb(96, 72, 50));
    // The head: a ball of leaves, lighter and darker, with sprigs.
    let c = at + Vec3::Y * 1.72;
    let first = parts.green.len();
    ball(&mut parts.green, c, vec3(0.46, 0.5, 0.46), segs, WHITE);
    for (i, v) in parts.green.vertices[first..].iter_mut().enumerate() {
        let h = hash(i as i32, seed, 31);
        let d = (v.position - c).normalize_or_zero();
        v.position += d * (h - 0.5) * 0.09;
        let g = 0.75 + h * 0.5;
        v.color = [(46.0 * g) as u8, (104.0 * g) as u8, (48.0 * g) as u8, 255];
    }
    for i in 0..26 {
        let (a, e) = (hash(i, seed, 33) * TAU, hash(i, seed, 35) * 2.4 - 0.9);
        let d = vec3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        let side = d.cross(Vec3::Y).normalize_or_zero() * 0.05;
        let from = c + d * vec3(0.4, 0.44, 0.4);
        let tip = from + d * 0.1 + Vec3::Y * 0.03;
        let leaf = rgb(70, 132, 62);
        face(
            &mut parts.green,
            [from - side, from + side, tip + side * 0.2, tip - side * 0.2],
            Vec3::Y + d,
            leaf,
        );
    }
}

/// A white dove, perched.
fn dove(marble: &mut MeshBuilder, s: Spot) {
    let c = rgb(250, 250, 250);
    ball(marble, s.p(0.0, 0.07, 0.0), vec3(0.05, 0.055, 0.095), 8, c);
    ball(marble, s.p(0.0, 0.14, 0.07), Vec3::splat(0.034), 8, c);
    let tail = [
        s.p(-0.03, 0.07, -0.07),
        s.p(0.03, 0.07, -0.07),
        s.p(0.045, 0.05, -0.2),
        s.p(-0.045, 0.05, -0.2),
    ];
    face(marble, tail, Vec3::Y, c);
    for sx in [-1.0f32, 1.0] {
        let wing = [
            s.p(sx * 0.052, 0.1, 0.05),
            s.p(sx * 0.056, 0.05, 0.03),
            s.p(sx * 0.04, 0.05, -0.14),
            s.p(sx * 0.05, 0.09, -0.06),
        ];
        face(marble, wing, s.dir(Vec3::X * sx), tone(c, 0.93));
    }
    let beak = [(0.0, 0.01), (0.03, 0.0)];
    spun(marble, s.p(0.0, 0.138, 0.1), s.dir(Vec3::Z), &beak, 5, rgb(230, 170, 70));
}

/// A banner of white and gold hanging from a rod: `right` across it.
fn banner(parts: &mut Parts, top: Vec3, right: Vec3, out: Vec3, (w, h): (f32, f32), seed: f32) {
    tube(
        &mut parts.gold,
        top - right * (w / 2.0 + 0.06),
        top + right * (w / 2.0 + 0.06),
        0.014,
        6,
        GOLD,
    );
    for s in [-1.0f32, 1.0] {
        ball(&mut parts.gold, top + right * s * (w / 2.0 + 0.07), Vec3::splat(0.028), 6, GOLD);
    }
    let (nu, nv) = (4u32, 9u32);
    let mb = &mut parts.ornament;
    let first = mb.len() as u16;
    for j in 0..=nv {
        for i in 0..=nu {
            let (fu, fv) = (i as f32 / nu as f32, j as f32 / nv as f32);
            // The cloth stirs: more towards its foot, which is cut in a V.
            let wave = (fv * 5.0 + fu * 2.0 + seed).sin() * 0.05 * fv
                + (fv * 2.3 + seed).sin() * 0.04 * fv;
            let notch = if j == nv { (1.0 - (fu - 0.5).abs() * 2.0) * 0.22 } else { 0.0 };
            let p = top + right * (fu - 0.5) * w - Vec3::Y * (fv * h - notch) + out * (0.02 + wave);
            let n = (out + Vec3::Y * (fv * 5.0 + seed).cos() * 0.2 * fv).normalize();
            let uv = vec2(0.5 + 0.004 + fu * 0.242, 0.25 + 0.004 + (fv - notch / h) * 0.492);
            mb.push(p, uv, n, WHITE);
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

/// A peak rising out of the clouds at `at`: spurs and gullies round a
/// summit, violet rock below, snow above, lit rose by the sun on one
/// side and blue on the other. `flat`: the radius of a level top.
fn peak(mb: &mut MeshBuilder, at: Vec3, height: f32, radius: f32, seed: u32, flat: f32) {
    let (sides, rings) = (16u32, 6u32);
    let sun = sun_dir();
    let point = |ring: u32, side: u32| {
        let t = ring as f32 / rings as f32;
        let turn = (side % sides) as f32 / sides as f32;
        let a = turn * TAU;
        // Spurs reach out, gullies cut in; finer ones roughen the flanks.
        let spur = 0.5 + 0.95 * noise(turn * 5.0, 0.3, 5, seed);
        let rough = noise(turn * 16.0, t * 3.0 + 0.5, 16, seed + 1) - 0.5;
        let r = (radius * spur * t.powf(0.85) * (1.0 + rough * 0.3)).max(flat * (1.0 - t));
        let y = height * ((1.0 - t).powf(1.3) + rough * 0.1 * (t * PI).sin());
        at + vec3(a.cos() * r, y, a.sin() * r)
    };
    let first = mb.len() as u16;
    for ring in 0..=rings {
        for side in 0..=sides {
            let p = point(ring, side);
            let round = point(ring, side + 1) - point(ring, side + sides - 1);
            let down = point((ring + 1).min(rings), side) - point(ring.saturating_sub(1), side);
            let mut n = round.cross(down).normalize_or_zero();
            if n.y < 0.0 {
                n = -n;
            }
            let shine = smooth(-0.25, 0.7, n.dot(sun));
            let t = (p.y - at.y) / height;
            let line = 0.56 + (noise(side as f32 * 0.9, 0.2, 64, seed + 2) - 0.5) * 0.3;
            let snow = smooth(line - 0.07, line + 0.07, t) * smooth(0.25, 0.5, n.y + 0.2);
            let rock = vec3(0.2, 0.19, 0.38).lerp(vec3(0.66, 0.44, 0.5), shine);
            let white = vec3(0.6, 0.64, 0.9).lerp(vec3(1.0, 0.9, 0.84), shine);
            // The haze of the morning lightens what is low.
            let c3 =
                rock.lerp(white, snow).lerp(vec3(0.9, 0.8, 0.88), 0.06 + 0.42 * (1.0 - t).powi(2));
            mb.push(p, Vec2::ZERO, n, color3(c3));
        }
    }
    let row = sides as u16 + 1;
    for ring in 0..rings as u16 {
        for side in 0..sides as u16 {
            let a = first + ring * row + side;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A cloud near the temple: a heap of soft balls, lit by the sun.
fn puff(mb: &mut MeshBuilder, at: Vec3, size: f32, seed: i32, segs: u32) {
    let sun = sun_dir();
    for k in 0..4 {
        let h = |j: i32| hash(k, j, seed as u32);
        let c = at + vec3((h(0) - 0.5) * 1.6, (h(1) - 0.3) * 0.35, (h(2) - 0.5) * 1.6) * size;
        let r = vec3(0.7 + h(3) * 0.5, 0.36 + h(4) * 0.2, 0.7 + h(5) * 0.5) * size;
        let first = mb.len();
        ball(mb, c, r, segs, WHITE);
        for v in &mut mb.vertices[first..] {
            let n = v.normal.truncate();
            let shine = (n.dot(sun) * 0.6 + 0.4).clamp(0.0, 1.0);
            let up = n.y * 0.5 + 0.5;
            let c3 = vec3(0.66, 0.64, 0.84)
                .lerp(vec3(1.0, 0.86, 0.8), shine)
                .lerp(vec3(1.0, 0.97, 0.93), up * up * 0.6);
            v.color = [(c3.x * 255.0) as u8, (c3.y * 255.0) as u8, (c3.z * 255.0) as u8, 255];
        }
    }
}

/// The colour of the haze on the horizon, `az` round from +X: gold where
/// the sun rises, lilac behind.
fn horizon(az: f32) -> [f32; 3] {
    let sun = sun_dir();
    let t = (0.5 + 0.5 * (az - sun.z.atan2(sun.x)).cos()).powf(1.6);
    mix([0.74, 0.7, 0.9], [1.0, 0.82, 0.6], t)
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 16 } else { 10 };
    let ((sky_px, sea_px), (floor_px, inlay_px)) =
        both(|| both(sky, cloud_sea), || both(slabs, inlay));
    let sky_tex = Some(kit.texture(sky_px, true));
    let sea_tex = Some(kit.texture(sea_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let inlay_tex = Some(kit.texture(inlay_px, false));
    let ((marble_px, flute_px), ornament_px) = both(|| both(marble, flutes), ornaments);
    let marble_tex = Some(kit.texture(marble_px, true));
    let flute_tex = Some(kit.texture(flute_px, true));
    let ornament_tex = Some(kit.texture(ornament_px, true));

    let c = cell(quality);
    let sun = sun_dir();

    // Where things stand.
    let (cx, cz) = (HX + OUT, HZ + OUT);
    let mut columns: Vec<Vec3> = Vec::new();
    for i in 0..=8 {
        let x = -cx + 2.0 * cx * i as f32 / 8.0;
        columns.push(vec3(x, 0.0, -cz));
        columns.push(vec3(x, 0.0, cz));
    }
    for i in 1..6 {
        let z = -cz + 2.0 * cz * i as f32 / 6.0;
        columns.push(vec3(-cx, 0.0, z));
        columns.push(vec3(cx, 0.0, z));
    }
    let tripods =
        [vec3(-4.1, 0.0, -3.4), vec3(4.1, 0.0, -3.4), vec3(-4.1, 0.0, 3.4), vec3(4.1, 0.0, 3.4)];
    let altar = vec3(4.7, 0.0, 0.0);
    let altar_fire = altar + Vec3::Y * 1.5;

    // The light: the rising sun, low and warm, the blue of the sky all
    // round, the fires, and the lamp over the table.
    let mut lights = table_lights(vec3(1.0, 0.9, 0.7), table);
    lights.push(light(sun * 26.0, vec3(1.0, 0.7, 0.48), 520.0, false));
    lights.push(light(vec3(-9.0, 5.0, 6.0), vec3(0.5, 0.56, 0.9), 30.0, false));
    lights.push(light(vec3(0.0, 9.0, 0.0), vec3(0.62, 0.7, 0.95), 16.0, false));
    for p in tripods {
        lights.push(light(p + Vec3::Y * 1.35, vec3(1.0, 0.6, 0.25), 0.55, false));
    }
    lights.push(light(altar_fire + Vec3::Y * 0.3, vec3(1.0, 0.6, 0.25), 0.9, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.46, 0.47, 0.56), table, 1.25);
    for &p in &columns {
        lit.occlude_box(p + Vec3::Y * 2.4, vec3(0.5, 4.8, 0.5));
    }
    lit.occlude_box(vec3(-4.75, 0.5, 0.0), vec3(1.0, 1.0, 1.0));
    lit.occlude_box(vec3(0.0, 0.3, -3.5), vec3(1.2, 0.6, 1.2));
    let bake = Bake { lit: &lit, gloss: detailed, ultra: quality == Quality::Ultra };

    let mut parts = Parts::default();

    // --- The floor: slabs of white marble with golden joints out to the
    // platform's edge, and the inlaid square under the table.
    let (px, pz) = (HX + EDGE, HZ + EDGE);
    let patch = |mb: &mut MeshBuilder, x: (f32, f32), z: (f32, f32)| {
        let (nx, nz) = (((x.1 - x.0) / c).ceil() as u32, ((z.1 - z.0) / c).ceil() as u32);
        let first = mb.len();
        let (u, v) = (vec3(x.1 - x.0, 0.0, 0.0), vec3(0.0, 0.0, z.0 - z.1));
        mb.grid(vec3(x.0, 0.0, z.1), u, v, nx.max(1), nz.max(1), WHITE, 1.0);
        for v in &mut mb.vertices[first..] {
            v.uv = vec2(v.position.x, v.position.z) / 2.0 + vec2(0.25, 0.25);
        }
    };
    let mut floor = MeshBuilder::default();
    patch(&mut floor, (-px, px), (INLAY, pz));
    patch(&mut floor, (-px, px), (-pz, -INLAY));
    patch(&mut floor, (-px, -INLAY), (-INLAY, INLAY));
    patch(&mut floor, (INLAY, px), (-INLAY, INLAY));
    bake.floor(kit, floor, floor_tex, 0.3);
    let mut middle = MeshBuilder::default();
    patch(&mut middle, (-INLAY, INLAY), (-INLAY, INLAY));
    for v in &mut middle.vertices {
        // (A quarter of the pattern, mirrored four ways.)
        v.uv = vec2(v.position.x.abs(), v.position.z.abs()) / INLAY * 0.998;
    }
    bake.floor(kit, middle, inlay_tex, 0.3);

    // --- The colonnade.
    for &p in &columns {
        column(&mut parts, p, if detailed { 14 } else { 8 }, detailed);
    }

    // --- The entablature: an architrave in three bands, the gilded frieze,
    // a cornice on its dentils, all round over the columns.
    {
        let m = &mut parts.marble;
        let (ix, iz) = (cx - 0.36, cz - 0.36);
        for (y0, y1, grow) in [
            (CAP, CAP + 0.12, 0.0f32),
            (CAP + 0.12, CAP + 0.24, 0.02),
            (CAP + 0.24, ARCHITRAVE, 0.04),
        ] {
            let (h, y) = (y1 - y0, (y0 + y1) / 2.0);
            let t = 0.72 + 2.0 * grow;
            for sz in [-1.0f32, 1.0] {
                m.cuboid(vec3(0.0, y, sz * cz), vec3(2.0 * cx + t, h, t), 0.0, WHITE_MARBLE, 1.0);
            }
            for sx in [-1.0f32, 1.0] {
                m.cuboid(vec3(sx * cx, y, 0.0), vec3(t, h, 2.0 * cz - t), 0.0, WHITE_MARBLE, 1.0);
            }
        }
        // The frieze's core, and the cornice.
        for sz in [-1.0f32, 1.0] {
            m.cuboid(
                vec3(0.0, (ARCHITRAVE + FRIEZE) / 2.0, sz * cz),
                vec3(2.0 * cx + 0.7, FRIEZE - ARCHITRAVE, 0.7),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
            m.cuboid(
                vec3(0.0, (FRIEZE + ROOF) / 2.0 + 0.03, sz * cz),
                vec3(2.0 * cx + 1.0, ROOF - FRIEZE - 0.06, 1.0),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
        }
        for sx in [-1.0f32, 1.0] {
            m.cuboid(
                vec3(sx * cx, (ARCHITRAVE + FRIEZE) / 2.0, 0.0),
                vec3(0.7, FRIEZE - ARCHITRAVE, 2.0 * cz - 0.7),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
            m.cuboid(
                vec3(sx * cx, (FRIEZE + ROOF) / 2.0 + 0.03, 0.0),
                vec3(1.0, ROOF - FRIEZE - 0.06, 2.0 * cz - 1.0),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
        }
        // The gilded frieze and the dentils on its inner faces, and a
        // gilded bead under them.
        let o = &mut parts.ornament;
        let mut run = |a: Vec3, b: Vec3, inward: Vec3| {
            let len = (b - a).length();
            let n = (len / 0.8).ceil() as u32;
            for (y0, y1, v0, v1, out) in [
                (ARCHITRAVE, FRIEZE, 0.25 - 0.004, 0.004, 0.008f32),
                (FRIEZE, FRIEZE + 0.07, 0.875 - 0.004, 0.75 + 0.004, 0.09),
            ] {
                let first = o.len();
                let from = a + inward * out + Vec3::Y * y0;
                o.grid(from, b - a, Vec3::Y * (y1 - y0), n, 1, WHITE, 1.0);
                let period = if out < 0.05 { 1.8 } else { 0.9 };
                for (i, p) in o.vertices[first..].iter_mut().enumerate() {
                    let t = (i as u32 % (n + 1)) as f32 / n as f32;
                    p.uv = vec2(t * len / period, if i as u32 > n { v1 } else { v0 });
                    p.normal = inward.extend(0.0);
                }
            }
        };
        run(vec3(-ix, 0.0, -iz), vec3(ix, 0.0, -iz), Vec3::Z);
        run(vec3(ix, 0.0, iz), vec3(-ix, 0.0, iz), -Vec3::Z);
        run(vec3(-ix, 0.0, iz), vec3(-ix, 0.0, -iz), Vec3::X);
        run(vec3(ix, 0.0, -iz), vec3(ix, 0.0, iz), -Vec3::X);
        let g = &mut parts.gold;
        for sz in [-1.0f32, 1.0] {
            g.cuboid(
                vec3(0.0, ARCHITRAVE, sz * (iz - 0.025)),
                vec3(2.0 * ix, 0.035, 0.03),
                0.0,
                GOLD,
                1.0,
            );
            g.cuboid(
                vec3(0.0, FRIEZE + 0.09, sz * (iz - 0.1)),
                vec3(2.0 * ix - 0.2, 0.035, 0.04),
                0.0,
                GOLD,
                1.0,
            );
        }
        for sx in [-1.0f32, 1.0] {
            g.cuboid(
                vec3(sx * (ix - 0.025), ARCHITRAVE, 0.0),
                vec3(0.03, 0.035, 2.0 * iz),
                0.0,
                GOLD,
                1.0,
            );
            g.cuboid(
                vec3(sx * (ix - 0.1), FRIEZE + 0.09, 0.0),
                vec3(0.04, 0.035, 2.0 * iz - 0.2),
                0.0,
                GOLD,
                1.0,
            );
        }
    }

    // --- The roof: coffers of marble with a gilded flower in each, round
    // an opening on the sky edged with a gilded beam.
    {
        let (ix, iz) = (cx - 0.5, cz - 0.5);
        let o = &mut parts.ornament;
        let mut coffers = |x: (f32, f32), z: (f32, f32)| {
            let (nx, nz) = (
                ((x.1 - x.0) / 1.02).round().max(1.0) as u32,
                ((z.1 - z.0) / 1.02).round().max(1.0) as u32,
            );
            for i in 0..nx {
                for j in 0..nz {
                    let (x0, x1) = (
                        x.0 + (x.1 - x.0) * i as f32 / nx as f32,
                        x.0 + (x.1 - x.0) * (i + 1) as f32 / nx as f32,
                    );
                    let (z0, z1) = (
                        z.0 + (z.1 - z.0) * j as f32 / nz as f32,
                        z.0 + (z.1 - z.0) * (j + 1) as f32 / nz as f32,
                    );
                    let q = [
                        vec3(x0, ROOF, z0),
                        vec3(x1, ROOF, z0),
                        vec3(x1, ROOF, z1),
                        vec3(x0, ROOF, z1),
                    ];
                    let (a, b) = (0.004, 0.496);
                    o.quad(
                        q,
                        [
                            vec2(a, 0.25 + a),
                            vec2(b, 0.25 + a),
                            vec2(b, 0.25 + b),
                            vec2(a, 0.25 + b),
                        ],
                        WHITE,
                    );
                }
            }
        };
        coffers((-ix, ix), (OPEN.y, iz));
        coffers((-ix, ix), (-iz, -OPEN.y));
        coffers((-ix, -OPEN.x), (-OPEN.y, OPEN.y));
        coffers((OPEN.x, ix), (-OPEN.y, OPEN.y));
        // The beam round the opening.
        let m = &mut parts.marble;
        let (t, y0, y1) = (0.26, ROOF - 0.3, ROOF + 0.3);
        for sz in [-1.0f32, 1.0] {
            m.cuboid(
                vec3(0.0, (y0 + y1) / 2.0, sz * (OPEN.y + t / 2.0)),
                vec3(2.0 * OPEN.x + 2.0 * t, y1 - y0, t),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
            parts.gold.cuboid(
                vec3(0.0, y0 + 0.09, sz * (OPEN.y - 0.012)),
                vec3(2.0 * OPEN.x, 0.05, 0.03),
                0.0,
                GOLD,
                1.0,
            );
            parts.gold.cuboid(
                vec3(0.0, y1, sz * (OPEN.y + t / 2.0)),
                vec3(2.0 * OPEN.x + 2.0 * t + 0.06, 0.04, t + 0.06),
                0.0,
                GOLD,
                1.0,
            );
        }
        for sx in [-1.0f32, 1.0] {
            m.cuboid(
                vec3(sx * (OPEN.x + t / 2.0), (y0 + y1) / 2.0, 0.0),
                vec3(t, y1 - y0, 2.0 * OPEN.y),
                0.0,
                WHITE_MARBLE,
                1.0,
            );
            parts.gold.cuboid(
                vec3(sx * (OPEN.x - 0.012), y0 + 0.09, 0.0),
                vec3(0.03, 0.05, 2.0 * OPEN.y),
                0.0,
                GOLD,
                1.0,
            );
            parts.gold.cuboid(
                vec3(sx * (OPEN.x + t / 2.0), y1, 0.0),
                vec3(t + 0.06, 0.04, 2.0 * OPEN.y),
                0.0,
                GOLD,
                1.0,
            );
        }
    }

    // --- The right-hand end, where the sun rises: the altar and its fire
    // between two great urns.
    {
        let m = &mut parts.marble;
        for (k, r) in [1.15f32, 0.92, 0.7].into_iter().enumerate() {
            let y = k as f32 * 0.14;
            let first = m.len();
            spun(m, altar + Vec3::Y * y, Vec3::Y, &[(0.0, r), (0.14, r)], segs * 2, WHITE_MARBLE);
            m.disc(altar + Vec3::Y * (y + 0.14), r, segs * 2, WHITE_MARBLE);
            for v in &mut m.vertices[first..] {
                v.uv.x *= 6.0;
            }
        }
        // A fluted drum carries a wide golden bowl.
        let first = parts.fluted.len();
        let drum = [(0.42, 0.36), (0.46, 0.33), (1.02, 0.31), (1.06, 0.35)];
        spun(&mut parts.fluted, altar, Vec3::Y, &drum, segs, WHITE_MARBLE);
        for v in &mut parts.fluted.vertices[first..] {
            v.uv = vec2(v.uv.x * 16.0, v.uv.y * 0.5);
        }
        let bowl =
            [(1.06, 0.1), (1.1, 0.3), (1.18, 0.46), (1.28, 0.55), (1.31, 0.57), (1.33, 0.53)];
        spun(&mut parts.gold, altar, Vec3::Y, &bowl[..5], segs * 2, GOLD);
        for y in [0.44f32, 1.04] {
            let hoop = Arc {
                c: altar + Vec3::Y * y,
                u: Vec3::X * 0.365,
                v: Vec3::Z * 0.365,
                turns: (0.0, 1.0),
            };
            arc(&mut parts.gold, hoop, 0.016, segs, GOLD);
        }
        parts.glow.disc(altar + Vec3::Y * 1.3, 0.52, segs, rgb(255, 150, 50));
        flame(&mut parts.glow, altar + Vec3::Y * 1.3, 0.75, 10);
        if detailed {
            kit.glow(altar_fire, 0.9, Color::new(1.0, 0.7, 0.35, 0.45), false);
        }
        for sz in [-1.0f32, 1.0] {
            let at = vec3(4.85, 0.0, sz * 2.15);
            pedestal(&mut parts, at, 0.5, 0.6);
            urn(&mut parts, at + Vec3::Y * 0.5, 1.25, segs);
        }
    }

    // --- The left-hand end: the throne on its steps, between the archer
    // and the player of the lyre.
    {
        let s = Spot::new(vec3(-4.72, 0.0, 0.0), FRAC_PI_2);
        let m = WHITE_MARBLE;
        s.cube(&mut parts.marble, vec3(0.0, 0.08, -0.05), vec3(2.3, 0.16, 1.5), m);
        s.cube(&mut parts.marble, vec3(0.0, 0.24, -0.15), vec3(1.9, 0.16, 1.2), m);
        s.cube(&mut parts.gold, vec3(0.0, 0.165, -0.05), vec3(2.32, 0.02, 1.52), GOLD);
        // The seat, its arms on balls of gold, the tall back.
        s.cube(&mut parts.marble, vec3(0.0, 0.57, -0.2), vec3(0.96, 0.5, 0.8), m);
        s.cube(&mut parts.green, vec3(0.0, 0.86, -0.14), vec3(0.72, 0.09, 0.62), LAPIS);
        for sx in [-1.0f32, 1.0] {
            s.cube(&mut parts.marble, vec3(sx * 0.56, 0.72, -0.2), vec3(0.18, 0.8, 0.84), m);
            s.cube(&mut parts.gold, vec3(sx * 0.56, 1.135, -0.2), vec3(0.2, 0.03, 0.86), GOLD);
            ball(&mut parts.gold, s.p(sx * 0.56, 1.22, 0.2), Vec3::splat(0.085), 12, GOLD);
            let finial = [(0.0, 0.07), (0.1, 0.05), (0.16, 0.085), (0.26, 0.0)];
            spun(&mut parts.gold, s.p(sx * 0.42, 2.62, -0.62), Vec3::Y, &finial, 10, GOLD);
        }
        s.cube(&mut parts.marble, vec3(0.0, 1.5, -0.62), vec3(1.14, 2.26, 0.16), m);
        s.cube(&mut parts.gold, vec3(0.0, 2.64, -0.62), vec3(1.2, 0.04, 0.2), GOLD);
        s.cube(&mut parts.green, vec3(0.0, 1.5, -0.535), vec3(0.74, 1.1, 0.02), LAPIS);
        // A golden sun on the back.
        let sun_at = s.p(0.0, 2.2, -0.53);
        let front = s.dir(Vec3::Z);
        disc_facing(&mut parts.gold, sun_at, front, 0.17, 20, GOLD);
        for k in 0..16 {
            let a = k as f32 / 16.0 * TAU;
            let d = s.dir(Vec3::X) * a.cos() + Vec3::Y * a.sin();
            let side = front.cross(d) * 0.03;
            let (r0, r1) = (0.2, if k % 2 == 0 { 0.36 } else { 0.29 });
            let q =
                [sun_at + d * r0 - side, sun_at + d * r0 + side, sun_at + d * r1, sun_at + d * r1];
            face(&mut parts.gold, q, front, GOLD);
        }
        for (sz, pose, yaw) in [(-1.0f32, Pose::Archer, 0.0), (1.0, Pose::Lyre, FRAC_PI_2 + 0.35)] {
            // (In the gaps between the columns, clear of the cameras.)
            let at = vec3(-HX - 0.2, 0.0, sz * 2.22);
            pedestal(&mut parts, at, 0.95, 0.72);
            let st = Spot { at: at + Vec3::Y * 0.95, yaw, scale: 1.28 };
            statue(&mut parts, st, pose, if detailed { 10 } else { 6 });
            lit.occlude_box(at + Vec3::Y * 0.5, vec3(0.8, 1.0, 0.8));
        }
    }

    // --- The far long side: the fountain between laurels and tripods.
    let mut living_water = MeshBuilder::default();
    {
        let at = vec3(0.0, 0.0, -3.5);
        let m = &mut parts.marble;
        let first = m.len();
        let basin = [
            (0.0, 0.78),
            (0.06, 0.8),
            (0.1, 0.74),
            (0.34, 0.7),
            (0.42, 0.78),
            (0.46, 0.79),
            (0.48, 0.76),
            (0.44, 0.7),
        ];
        spun(m, at, Vec3::Y, &basin[..7], segs * 2, WHITE_MARBLE);
        spun(
            m,
            at,
            Vec3::Y,
            &[(0.4, 0.14), (0.6, 0.1), (0.9, 0.09), (0.98, 0.16)],
            segs,
            WHITE_MARBLE,
        );
        let bowl = [(0.98, 0.1), (1.02, 0.3), (1.08, 0.42), (1.11, 0.44), (1.12, 0.42)];
        spun(m, at, Vec3::Y, &bowl[..4], segs * 2, WHITE_MARBLE);
        for v in &mut m.vertices[first..] {
            v.uv.x *= 4.0;
        }
        let pool = if kit.alive { &mut living_water } else { &mut parts.water };
        pool.disc(at + Vec3::Y * 0.42, 0.74, segs * 2, rgb(96, 150, 196));
        pool.disc(at + Vec3::Y * 1.09, 0.42, segs * 2, rgb(110, 164, 204));
        let hoop =
            Arc { c: at + Vec3::Y * 0.47, u: Vec3::X * 0.79, v: Vec3::Z * 0.79, turns: (0.0, 1.0) };
        arc(&mut parts.gold, hoop, 0.014, segs * 2, GOLD);
        // The gilded spout: a bud on a stem.
        let spout =
            [(1.05, 0.05), (1.25, 0.03), (1.3, 0.07), (1.4, 0.09), (1.5, 0.04), (1.56, 0.0)];
        spun(&mut parts.gold, at, Vec3::Y, &spout, 12, GOLD);
        // Water spills from the bowl in thin streams.
        if medium {
            for k in 0..6 {
                let a = (k as f32 + 0.5) / 6.0 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let fall = Arc {
                    c: at + d * 0.43 + Vec3::Y * 0.43,
                    u: d * 0.17,
                    v: Vec3::Y * 0.67,
                    turns: (0.25, 0.0),
                };
                if kit.alive {
                    let path: Vec<(Vec3, f32)> = (0..=8)
                        .map(|k| {
                            let t = k as f32 / 8.0;
                            (at + d * (0.43 + 0.16 * t) + Vec3::Y * (1.1 - 0.68 * t * t), 0.05)
                        })
                        .collect();
                    kit.float(living::stream(
                        &path,
                        vec3(-d.z, 0.0, d.x),
                        0.5,
                        vec3(1.0, 0.96, 0.92),
                    ));
                    kit.float(living::spray(&[path[8].0], 12, 0.8));
                } else {
                    arc(&mut parts.water, fall, 0.012, 6, rgb(206, 228, 246));
                }
            }
        }
        if medium {
            for (k, a) in [0.6f32, 2.5, 4.4].into_iter().enumerate() {
                let s = Spot::new(at + vec3(a.cos() * 0.77, 0.47, a.sin() * 0.77), a + k as f32);
                dove(&mut parts.marble, s);
            }
        }
        for sx in [-1.0f32, 1.0] {
            laurel(&mut parts, vec3(sx * 2.75, 0.0, -3.5), segs, 3 + sx as i32);
            laurel(&mut parts, vec3(sx * 2.75, 0.0, 3.5), segs, 8 + sx as i32);
        }
    }
    for p in tripods {
        let fire = tripod(&mut parts, p, segs);
        if detailed {
            kit.glow(fire + Vec3::Y * 0.2, 0.55, Color::new(1.0, 0.7, 0.35, 0.45), false);
        }
    }

    // --- The near long side: the winged figure with her wreath.
    {
        let at = vec3(0.0, 0.0, 3.56);
        pedestal(&mut parts, at, 0.95, 0.72);
        let st = Spot { at: at + Vec3::Y * 0.95, yaw: PI, scale: 1.28 };
        statue(&mut parts, st, Pose::Winged, if detailed { 10 } else { 6 });
        lit.occlude_box(at + Vec3::Y * 0.5, vec3(0.8, 1.0, 0.8));
        if medium {
            dove(&mut parts.marble, Spot::new(vec3(-4.72 + 0.1, 2.66, 0.3), 1.2));
            dove(&mut parts.marble, Spot::new(vec3(4.85, 0.5 + 1.25, 2.15 - 0.19), -2.0));
        }
    }

    // --- Banners on rods from the architrave, before every other column.
    let mut k = 0.0f32;
    for i in [1, 3, 5, 7] {
        let x = -cx + 2.0 * cx * i as f32 / 8.0;
        for sz in [-1.0f32, 1.0] {
            k += 1.7;
            banner(
                &mut parts,
                vec3(x, CAP - 0.3, sz * (cz - 0.5)),
                Vec3::X * -sz,
                Vec3::Z * -sz,
                (0.58, 2.3),
                k,
            );
        }
    }
    for i in [2, 4] {
        let z = -cz + 2.0 * cz * i as f32 / 6.0;
        for sx in [-1.0f32, 1.0] {
            k += 1.7;
            banner(
                &mut parts,
                vec3(sx * (cx - 0.5), CAP - 0.3, z),
                Vec3::Z * sx,
                Vec3::X * -sx,
                (0.58, 2.3),
                k,
            );
        }
    }

    let bake = Bake { lit: &lit, gloss: detailed, ultra: quality == Quality::Ultra };
    bake.put(kit, parts.marble, marble_tex, Some(POLISH));
    bake.put(kit, parts.fluted, flute_tex, Some(POLISH));
    bake.put(kit, parts.gold, None, Some(GILT));
    bake.put(kit, parts.ornament, ornament_tex, None);
    bake.put(kit, lively::stir(parts.green, 0.03), None, None);
    bake.put(kit, parts.water, None, Some(WATER));
    let sunrise = Water {
        ripple: 0.14,
        horizon: vec3(1.0, 0.72, 0.55),
        zenith: vec3(0.5, 0.56, 0.78),
        glitter: vec3(1.0, 0.85, 0.6),
        light: vec3(-8.0, 5.0, -2.0),
        caustics: 0.8,
        ..Water::POOL
    };
    kit.live(Kind::Water, living_water, None, sunrise.params(), Surface::UNLIT);
    add_glow(kit, parts.glow, None);

    // --- All round: the sky, the sea of clouds, the peaks.
    // The sky is a dome; what of it lies under the floor's level is a
    // separate band (so the floor's reflection never shows through it).
    let around = if detailed { 48 } else { 32 };
    let elevation = |v: f32| ((1.0 - v).powf(1.0 / 0.6) * 98.0 - 8.0).to_radians();
    let dome = |mb: &mut MeshBuilder, vs: &[f32], radius: f32| {
        let first = mb.len() as u16;
        for &v in vs {
            let e = elevation(v);
            for k in 0..=around {
                let a = k as f32 / around as f32 * TAU;
                let d = vec3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
                mb.push(d * radius, vec2(k as f32 / around as f32, v), -d, WHITE);
            }
        }
        let row = around as u16 + 1;
        for j in 0..vs.len() as u16 - 1 {
            for k in 0..around as u16 {
                let a = first + j * row + k;
                mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
    };
    let level = 1.0 - (8.0f32 / 98.0).powf(0.6);
    let mut above = MeshBuilder::default();
    dome(&mut above, &[0.004, 0.12, 0.25, 0.38, 0.5, 0.6, 0.68, 0.73, level], SKY);
    add_view(kit, above, sky_tex, View { drift: 0.006, clouds: (0.05, 0.9), ..View::STILL });
    let mut below = MeshBuilder::default();
    dome(&mut below, &[level - 0.014, 0.9, 0.996], SKY - 1.5);
    kit.add(below, sky_tex, Surface::UNLIT, Layer::Blended);

    // The sea of clouds: rings out to the sky, fading into its haze.
    let mut sea = MeshBuilder::default();
    let radii = [4.5f32, 8.0, 11.0, 14.5, 18.5, 23.0, SKY + 0.5];
    let first = sea.len() as u16;
    for &r in &radii {
        for k in 0..=around {
            let a = k as f32 / around as f32 * TAU;
            let p = vec3(a.cos() * r, SEA, a.sin() * r);
            let far = smooth(13.0, SKY - 1.0, r);
            let lit_side = 0.5 + 0.5 * (a - sun.z.atan2(sun.x)).cos();
            let near = mix([0.9, 0.86, 0.96], [1.0, 0.93, 0.86], lit_side);
            let h = horizon(a);
            let c3 = mix(near, [h[0] * 1.02, h[1] * 1.02, h[2] * 1.02], far);
            sea.push(
                p,
                vec2(p.x, p.z) / 9.0,
                Vec3::Y,
                Color::new(c3[0].min(1.0), c3[1].min(1.0), c3[2].min(1.0), 1.0),
            );
        }
    }
    let row = around as u16 + 1;
    for j in 0..radii.len() as u16 - 1 {
        for k in 0..around as u16 {
            let a = first + j * row + k;
            sea.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    if quality >= Quality::High {
        // (It drifts by, slowly, and its billows churn.)
        let adrift = View { scroll: vec2(0.0035, 0.0016), waver: 0.4, ..View::STILL };
        add_view(kit, sea, sea_tex, adrift);
    } else {
        kit.add(sea, sea_tex, Surface::UNLIT, Layer::Blended);
    }

    // The platform's sides, the peaks, the far temple, the nearer clouds.
    let mut far = MeshBuilder::default();
    let side = rgb(206, 200, 208);
    let corners = [vec3(-px, 0.0, -pz), vec3(px, 0.0, -pz), vec3(px, 0.0, pz), vec3(-px, 0.0, pz)];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let down = Vec3::Y * (SEA - 0.5);
        face(&mut far, [a, b, b + down, a + down], (a + b) / 2.0, side);
    }
    let crag = vec3(19.0, SEA, 11.5);
    for (k, (az, dist, h, r)) in [
        (150.0f32, 22.0f32, 8.0f32, 5.0f32),
        (172.0, 25.0, 10.5, 6.0),
        (196.0, 25.0, 9.0, 5.5),
        (215.0, 23.0, 7.0, 4.5),
        (243.0, 21.5, 7.5, 4.5),
        (268.0, 25.0, 9.0, 5.0),
        (292.0, 24.0, 8.5, 5.0),
        (318.0, 25.0, 7.0, 4.5),
        (338.0, 25.5, 6.5, 4.5),
        (66.0, 25.0, 8.5, 5.0),
        (108.0, 24.0, 7.5, 5.0),
        (128.0, 25.5, 9.5, 5.5),
    ]
    .into_iter()
    .enumerate()
    {
        let a = az.to_radians();
        peak(
            &mut far,
            vec3(a.cos() * dist, SEA - 0.5, a.sin() * dist),
            h + 0.5,
            r * 1.25,
            k as u32 * 7 + 1,
            0.0,
        );
    }
    // The crag with the far temple: a platform, columns, a roof.
    peak(&mut far, crag - Vec3::Y * 0.5, 6.6, 5.4, 55, 2.3);
    {
        let base = crag + Vec3::Y * 6.0;
        let lit_c = rgb(255, 226, 200);
        let shade = rgb(168, 160, 206);
        far.cuboid(base + Vec3::Y * 0.15, vec3(3.6, 0.3, 2.4), 0.5, lit_c, 1.0);
        let rot = Quat::from_rotation_y(0.5);
        for i in 0..6 {
            for sz in [-1.0f32, 1.0] {
                let p = base + rot * vec3(-1.5 + i as f32 * 0.6, 0.3, sz * 0.95);
                far.cuboid(
                    p + Vec3::Y * 0.8,
                    vec3(0.2, 1.6, 0.2),
                    0.5,
                    if sz > 0.0 { shade } else { lit_c },
                    1.0,
                );
            }
        }
        far.cuboid(base + Vec3::Y * 2.05, vec3(3.6, 0.3, 2.4), 0.5, lit_c, 1.0);
        // The roof: two slopes.
        let (e, r) = (rot * vec3(1.8, 0.0, 0.0), rot * vec3(0.0, 0.0, 1.2));
        let (eaves, ridge) = (base + Vec3::Y * 2.2, base + Vec3::Y * 2.85);
        face(
            &mut far,
            [eaves - e - r, eaves + e - r, ridge + e, ridge - e],
            -r + Vec3::Y,
            rgb(255, 214, 150),
        );
        face(
            &mut far,
            [eaves - e + r, eaves + e + r, ridge + e, ridge - e],
            r + Vec3::Y,
            rgb(196, 160, 150),
        );
        for s in [-1.0f32, 1.0] {
            let q = [eaves + e * s - r, eaves + e * s + r, ridge + e * s, ridge + e * s];
            face(&mut far, q, e * s, lit_c);
        }
    }
    let puffs = if detailed { 12 } else { 7 };
    for k in 0..puffs {
        let a = (k as f32 + hash(k, 0, 71) * 0.6) / puffs as f32 * TAU;
        let d = 10.5 + hash(k, 1, 71) * 7.5;
        let size = 1.5 + hash(k, 2, 71) * 1.6;
        let at = vec3(a.cos() * d, SEA + 0.1 + size * 0.1, a.sin() * d * 0.9);
        puff(&mut far, at, size, k, 8);
    }
    kit.add(far, None, Surface::UNLIT, Layer::Blended);

    // The sun's halo, and its light slanting in between the columns.
    if detailed {
        kit.glow(sun * (SKY - 2.5), 5.0, Color::new(1.0, 0.86, 0.6, 0.5), false);
        let mut shafts = MeshBuilder::default();
        let warm = Color::new(1.0, 0.82, 0.56, 0.085);
        let fade = Color::new(1.0, 0.82, 0.56, 0.0);
        let reach = -sun * 7.5;
        for i in 0..6 {
            let z0 = -cz + 2.0 * cz * i as f32 / 6.0 + 0.36;
            let z1 = z0 + 2.0 * cz / 6.0 - 0.72;
            let corner = |z: f32, y: f32| vec3(cx, y, z);
            for (a, b) in [
                (corner(z0, 0.4), corner(z0, CAP - 0.3)),
                (corner(z1, 0.4), corner(z1, CAP - 0.3)),
                (corner(z0, CAP - 0.3), corner(z1, CAP - 0.3)),
            ] {
                let i = [
                    shafts.push(a, Vec2::ZERO, Vec3::Y, warm),
                    shafts.push(b, Vec2::ZERO, Vec3::Y, warm),
                    shafts.push(b + reach, Vec2::ZERO, Vec3::Y, fade),
                    shafts.push(a + reach, Vec2::ZERO, Vec3::Y, fade),
                ];
                shafts.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
        // (With the haze: it writes no depth, so it never hides a ball.)
        kit.add(shafts, None, Surface::UNLIT, Layer::Haze);
    }
}

/// The lamp over the table: a great wreath of golden laurel hung on
/// chains from a gilded beam across the opening in the roof, three
/// golden bowls of light under it.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let detailed = quality >= Quality::High;
    let segs = if quality != Quality::Low { 28 } else { 16 };
    let mut gold = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let (rx, rz) = (reach + 0.34, 0.4);
    let ring_y = LAMP_Y + 0.3;
    let steps = if detailed { 40 } else { 20 };
    let ring =
        Arc { c: vec3(0.0, ring_y, 0.0), u: Vec3::X * rx, v: Vec3::Z * rz, turns: (0.0, 1.0) };
    arc(&mut gold, ring, 0.02, steps, GOLD);
    // The laurel: pairs of leaves all along the ring, turned one way on
    // each half so they meet at the ends.
    let leaves = if detailed { 34 } else { 20 };
    for k in 0..leaves {
        let t = (k as f32 + 0.5) / leaves as f32;
        let p = ring.at(t);
        let mut along = (ring.at(t + 0.01) - ring.at(t - 0.01)).normalize_or_zero();
        if t > 0.5 {
            along = -along;
        }
        let out = vec3(p.x / rx, 0.0, p.z / rz).normalize_or_zero();
        for s in [-1.0f32, 1.0] {
            let d = (along * 0.9 + out * s * 0.5 + Vec3::Y * 0.12).normalize();
            // (Tilted, so a leaf is never seen as a mere line.)
            let flat = d.cross(Vec3::Y).normalize_or_zero();
            let side = (flat * 0.75 + Vec3::Y * 0.66 * s) * 0.042;
            let (near, mid, tip) = (p + d * 0.035, p + d * 0.09, p + d * 0.17);
            let c =
                if (k + (s > 0.0) as usize).is_multiple_of(2) { GOLD } else { tone(GOLD, 0.88) };
            let up = out * s * 0.5 - Vec3::Y * 0.4 + Vec3::Y * 0.9 * (s * 0.5 + 0.5);
            face(&mut gold, [p, near - side * 0.8, mid - side, tip], up, c);
            face(&mut gold, [p, tip, mid + side, near + side * 0.8], up, tone(c, 0.93));
        }
    }
    // The bowls of light: gold without, glowing within, on three rods each.
    let bowl = [
        (0.0, 0.2),
        (0.012, 0.196),
        (0.05, 0.17),
        (0.1, 0.11),
        (0.13, 0.05),
        (0.15, 0.03),
        (0.2, 0.022),
    ];
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        gold.lathe(at, &bowl, segs, GOLD);
        glow.frustum_at(at, 0.004, 0.19, 0.08, 0.11, segs, rgb(255, 244, 214));
        glow.disc(at + Vec3::Y * 0.08, 0.11, segs, rgb(255, 238, 200));
        ball(&mut glow, at + Vec3::Y * 0.05, Vec3::splat(0.045), 10, rgb(255, 252, 236));
        ball(&mut gold, at + Vec3::Y * 0.215, Vec3::splat(0.03), 8, GOLD);
        for sz in [-1.0f32, 1.0] {
            let z = sz * rz * (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
            tube(&mut gold, at + Vec3::Y * 0.2, vec3(x, ring_y, z), 0.007, 5, GOLD);
        }
    }
    // Four chains to a golden boss, one more to the beam.
    let boss = vec3(0.0, ring_y + 1.25, 0.0);
    for t in [0.07f32, 0.43, 0.57, 0.93] {
        let from = ring.at(t);
        tube(&mut gold, from, boss, 0.006, 5, GOLD_DEEP);
        if detailed {
            // Links, as beads along it.
            let n = ((boss - from).length() / 0.07) as u32;
            for k in 0..n {
                let p = from.lerp(boss, (k as f32 + 0.5) / n as f32);
                ball(&mut gold, p, vec3(0.014, 0.022, 0.014), 6, GOLD);
            }
        }
    }
    let knob = [(-0.1, 0.0), (-0.06, 0.07), (0.0, 0.09), (0.05, 0.05), (0.09, 0.02)];
    spun(&mut gold, boss, Vec3::Y, &knob, 12, GOLD);
    let beam_y = ROOF + 0.12;
    tube(&mut gold, boss, vec3(0.0, beam_y, 0.0), 0.012, 6, GOLD);
    gold.cuboid(vec3(0.0, beam_y, 0.0), vec3(0.16, 0.2, 2.0 * OPEN.y), 0.0, GOLD, 1.0);
    for z in [-OPEN.y * 0.5, 0.0, OPEN.y * 0.5] {
        ball(&mut gold, vec3(0.0, beam_y - 0.1, z), Vec3::splat(0.06), 10, GOLD);
    }
    // The gold glows in the morning: lit by the sky all round and by the
    // sun, not only by its own bowls.
    let sun = sun_dir();
    gold.bake(|_, n| Vec3::splat(0.6 + 0.16 * n.y.abs() + 0.3 * n.dot(sun).max(0.0)));
    kit.add(gold, None, Surface::baked(GILT.0, GILT.1, GILT.2), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The distance from (`x`, `y`) to the segment `a`-`b`.
fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    ((x - a.0 - dx * t).powi(2) + (y - a.1 - dy * t).powi(2)).sqrt()
}

/// White marble at (`x`, `y`) (tiles every `period`): soft clouds of grey
/// and a few thin veins, some of them golden.
fn veined(x: f32, y: f32, period: i32, seed: u32) -> [f32; 3] {
    let warp = fbm(x * 2.0, y * 2.0, period * 2, seed, 4) - 0.5;
    let mut c = mix([0.99, 0.985, 0.97], [0.9, 0.9, 0.92], fbm(x, y, period, seed + 1, 4));
    let vein = (fbm(x + warp * 1.6, y - warp * 1.2, period, seed + 2, 3) - 0.5).abs();
    c = mix(c, [0.62, 0.63, 0.7], smooth(0.035, 0.0, vein) * 0.55);
    let gilt = (fbm(x * 0.7 + 3.0 - warp, y * 0.7 + warp * 2.0, period, seed + 3, 3) - 0.5).abs();
    mix(c, [0.86, 0.7, 0.42], smooth(0.012, 0.0, gilt) * 0.5)
}

const GILT_INLAY: [f32; 3] = [0.93, 0.72, 0.3];
const BLUE_INLAY: [f32; 3] = [0.13, 0.22, 0.52];

/// Gold as it is inlaid in the floor: a little brighter and darker.
fn gilt(x: f32, y: f32) -> [f32; 3] {
    let k = 0.88 + fbm(x * 9.0, y * 9.0, 64, 17, 3) * 0.26;
    GILT_INLAY.map(|c| (c * k).min(1.0))
}

/// The floor's slabs (tileable, two by two a tile): white marble, a
/// line of gold in every joint, a little square of blue stone where
/// four slabs meet.
fn slabs() -> Pixels {
    image(512, |u, v| {
        let (sx, sy) = ((u * 2.0).floor(), (v * 2.0).floor());
        let (fx, fy) = ((u * 2.0).fract(), (v * 2.0).fract());
        let id = hash(sx as i32, sy as i32, 5);
        let mut c = veined(u * 6.0 + id * 7.0, v * 6.0 + id * 3.0, 6, 3 + (id * 4.0) as u32);
        let k = 0.96 + id * 0.05;
        c = c.map(|x| x * k);
        let (jx, jy) = (fx.min(1.0 - fx), fy.min(1.0 - fy));
        let joint = jx.min(jy);
        if joint < 0.011 {
            c = gilt(u * 4.0, v * 4.0);
        } else if joint < 0.015 {
            c = c.map(|x| x * 0.82);
        }
        if jx + jy < 0.07 {
            c = if jx + jy < 0.052 { BLUE_INLAY } else { gilt(u * 4.0, v * 4.0) };
        }
        to8(c)
    })
}

/// A quarter of the square inlaid under the table (u, v: 0 at its
/// middle, 1 at its edges): a golden sunburst, a band of blue stone with a
/// running wave of gold, a laurel wreath, in a square of gold lines.
fn inlay() -> Pixels {
    image(512, |u, v| {
        let (x, y) = (u * INLAY, v * INLAY);
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let mut c = veined(u * 5.0 + 1.3, v * 5.0 + 0.4, 64, 23);
        let gold = gilt(u * 6.0, v * 6.0);
        if r < 1.76 {
            // The sunburst: long and short rays, and a boss in the middle.
            let rays = 16.0;
            let t = (a / TAU * rays * 4.0 + 0.5).rem_euclid(1.0) - 0.5;
            let long = ((a / TAU * rays * 4.0 + 0.5).floor() as i32).rem_euclid(2) == 0;
            let (from, to) = (0.34, if long { 1.7 } else { 1.22 });
            let width = 0.42 * (1.0 - (r - from) / (to - from));
            if r > from && r < to && t.abs() < width {
                c = if t > 0.0 { gold } else { gold.map(|k| k * 0.84) };
            }
            if r < 0.34 {
                c = if r < 0.3 { BLUE_INLAY } else { gold };
                let petal = (a * 8.0).cos().abs();
                if r < 0.06 + 0.2 * petal {
                    c = gold;
                }
            }
        }
        // A band of blue stone with a running wave and dots of gold.
        if (1.8..2.02).contains(&r) {
            c = BLUE_INLAY.map(|k| k * (0.85 + fbm(u * 30.0, v * 30.0, 64, 29, 3) * 0.4));
            let (t, w) = (a / TAU * 72.0, (r - 1.91) / 0.11);
            let wave = (w - 0.5 * (t * TAU).sin()).abs();
            if wave < 0.2 {
                c = gold;
            }
            let dot = (((t + 0.25).fract() - 0.5) * 0.9).powi(2) + (w.abs() - 0.62).powi(2) * 0.5;
            if dot < 0.012 {
                c = gold;
            }
            if (r - 1.8) < 0.018 || (2.02 - r) < 0.018 {
                c = gold;
            }
        }
        // The laurel wreath: pairs of leaves along a stem, growing from
        // each axis towards the diagonal.
        if (2.06..2.5).contains(&r) {
            let count = 11.0;
            let t = a / FRAC_PI_2 * 2.0;
            let (half, way) = if t < 1.0 { (t, 1.0) } else { (2.0 - t, -1.0) };
            let s = half * count;
            let f = s.fract();
            let w = r - 2.28;
            if w.abs() < 0.014 {
                c = gold;
            }
            // A leaf each side, leaning forward.
            let along = (f - 0.5) * (FRAC_PI_2 / 2.0 / count) * 2.28;
            for side in [-1.0f32, 1.0] {
                let (lx, ly) = (along - 0.01, w * side - 0.085);
                let (ax, ay) = (lx * 0.8 + ly * 0.6, -lx * 0.6 + ly * 0.8);
                let d = (ax / 0.105).powi(2) + (ay / 0.036).powi(2);
                if d < 1.0 {
                    c = if (ay > 0.0) == (side * way > 0.0) { gold } else { gold.map(|k| k * 0.8) };
                }
            }
            if half > 0.965 {
                // A berry where the two branches meet.
                if (w * w + ((1.0 - half) * 2.28 * 0.785).powi(2)).sqrt() < 0.05 {
                    c = gold;
                }
            }
        }
        // The square frame, and a palmette in the corner.
        let edge = INLAY - x.max(y);
        if (0.05..0.085).contains(&edge) || (0.13..0.145).contains(&edge) {
            c = gold;
        }
        if edge < 0.05 {
            c = BLUE_INLAY;
        }
        if edge >= 0.145 && r > 2.56 {
            let (dx, dy) = (INLAY - 0.2 - x, INLAY - 0.2 - y);
            let d = (dx * dx + dy * dy).sqrt();
            let b = dy.atan2(dx);
            let lobe = 0.26 + 0.3 * ((b - PI / 4.0) * 5.0).cos().max(0.0);
            if d < lobe && d > 0.05 && (0.0..FRAC_PI_2).contains(&b) {
                c = if ((b - PI / 4.0) * 5.0).cos() > 0.25 { gold } else { c };
            }
            if d < 0.09 {
                c = gold;
            }
        }
        to8(c)
    })
}

/// Plain white marble for the stonework and the statues (tileable).
fn marble() -> Pixels {
    image(256, |u, v| to8(veined(u * 4.0, v * 4.0, 4, 41)))
}

/// A flute of a column or a pleat of a gown: a shadowed hollow between
/// two lit edges (tileable both ways).
fn flutes() -> Pixels {
    image(64, |u, v| {
        let x = (u - 0.5).abs() * 2.0;
        let hollow = 1.0 - (1.0 - x * x).max(0.0).sqrt();
        let mut k = 0.72 + 0.28 * smooth(0.0, 0.7, hollow) + 0.04 * (u - 0.5);
        if x > 0.88 {
            k = 1.0;
        }
        k += (noise(u * 8.0, v * 8.0, 8, 47) - 0.5) * 0.03;
        to8([k, k * 0.995, k * 0.985])
    })
}

/// The carved and painted ornaments in one picture: the gilded frieze
/// (tiles along u), a coffer of the roof, a banner, the cornice's dentils.
fn ornaments() -> Pixels {
    image(512, |u, v| {
        let gold = |k: f32| GILT_INLAY.map(|c| (c * k).min(1.0));
        if v < 0.25 {
            // The frieze: on blue, a wave that breaks in a curl, four to
            // a tile, between beaded lines of gold.
            let y = v / 0.25;
            let x = (u * 4.0).fract();
            let mut c = BLUE_INLAY.map(|k| k * (0.9 + fbm(u * 40.0, v * 40.0, 40, 51, 3) * 0.3));
            let shade = 0.86 + 0.2 * smooth(0.9, 0.1, y);
            if !(0.1..0.9).contains(&y) {
                c = gold(shade);
                if !(0.035..0.965).contains(&y) {
                    c = [0.96, 0.95, 0.93];
                }
                if (0.055..0.085).contains(&y) || (0.915..0.945).contains(&y) {
                    let bead = ((u * 64.0).fract() - 0.5).abs();
                    c = gold(if bead < 0.3 { 1.08 } else { 0.7 });
                }
            } else {
                let (px, py) = (x, (y - 0.5) / 0.8 * 0.8 + 0.5);
                // The swell, the curl at its crest, the bud under it.
                let swell = 0.68 - 0.3 * (px * TAU).sin();
                let line = (py - swell).abs() < 0.055;
                let (cx, cy) = (0.3, 0.43);
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let b = (py - cy).atan2(px - cx);
                let spiral = (d - 0.05 - (b + PI) / TAU * 0.11).abs() < 0.03 && d < 0.2;
                let bud = ((px - 0.78).powi(2) * 3.0 + (py - 0.3).powi(2)).sqrt() < 0.09;
                let leaf = seg(px, py, (0.78, 0.36), (0.78, 0.55)) < 0.025;
                if line || spiral || bud || leaf {
                    c = gold(shade + if spiral { 0.08 } else { 0.0 });
                }
            }
            return to8(c);
        }
        if v < 0.75 && u < 0.5 {
            // A coffer: steps of marble down to a blue field, a gilded
            // flower of eight petals, a beaded edge.
            let (x, y) = (u / 0.5 * 2.0 - 1.0, (v - 0.25) / 0.5 * 2.0 - 1.0);
            let e = x.abs().max(y.abs());
            let lit = if y.abs() > x.abs() {
                if y < 0.0 { 0.82 } else { 1.0 }
            } else if x < 0.0 {
                0.88
            } else {
                0.95
            };
            let mut c = veined(u * 8.0, v * 8.0, 64, 61);
            if e > 0.9 {
                c = c.map(|k| k * 0.97);
            } else if e > 0.86 {
                c = gold(0.95);
            } else if e > 0.72 {
                c = c.map(|k| k * lit * 0.92);
            } else if e > 0.58 {
                c = c.map(|k| k * lit * 0.8);
            } else if e > 0.54 {
                c = gold(lit);
            } else {
                c = BLUE_INLAY.map(|k| k * 0.9);
                let r = (x * x + y * y).sqrt();
                let a = y.atan2(x);
                let petal = 0.14 + 0.3 * (a * 4.0).cos().abs().powf(0.7);
                if r < petal {
                    c = gold(0.8 + 0.3 * (1.0 - r / petal));
                }
                if r < 0.09 {
                    c = gold(1.1);
                }
                if e > 0.44
                    && ((x * 6.0).fract().abs() - 0.5).abs() < 0.2
                    && ((y * 6.0).fract().abs() - 0.5).abs() < 0.2
                {
                    c = gold(0.9);
                }
            }
            return to8(c);
        }
        if v < 0.75 && u < 0.75 {
            // A banner: white silk, a border of gold and blue, a sun over
            // two sprigs of laurel, a row of bars at the foot.
            let (x, y) = ((u - 0.5) / 0.25, (v - 0.25) / 0.5);
            let silk = 0.94 + 0.05 * (x * 40.0).sin() * (y * 3.0).cos();
            let mut c = [silk, silk * 0.985, silk * 0.95];
            let e = x.min(1.0 - x);
            if e < 0.14 {
                c = gold(0.95);
            }
            if (0.045..0.085).contains(&e) {
                c = BLUE_INLAY;
            }
            let (px, py) = ((x - 0.5) * 0.58, (y - 0.3) * 2.3);
            let r = (px * px + py * py).sqrt();
            let a = py.atan2(px);
            if r < 0.085 || (r < 0.11 + 0.07 * (a * 6.0).cos().max(0.0).powf(2.0) && r > 0.1) {
                c = gold(1.0);
            }
            if (0.14..0.165).contains(&r) {
                c = gold(0.9);
            }
            for side in [-1.0f32, 1.0] {
                for k in 0..5 {
                    let t = k as f32 / 4.0;
                    let (lx, ly) = (side * (0.05 + t * 0.1), 0.75 - t * 0.42 - t * t * 0.1);
                    let (qx, qy) = (px - lx, py - ly);
                    let (ax, ay) = (qx * 0.6 + qy * side * 0.8, -qx * side * 0.8 + qy * 0.6);
                    if (ax / 0.03).powi(2) + (ay / 0.075).powi(2) < 1.0 {
                        c = gold(0.95);
                    }
                }
            }
            if (0.88..0.93).contains(&y) && e > 0.14 {
                c = BLUE_INLAY;
            }
            return to8(c);
        }
        if (0.75..0.875).contains(&v) {
            // Dentils: eight blocks a tile, dark between them.
            let y = (v - 0.75) / 0.125;
            let x = (u * 8.0).fract();
            let mut k = if x < 0.62 { 0.97 } else { 0.5 };
            if y < 0.16 {
                k = 0.7;
            }
            if x < 0.62 && x > 0.54 {
                k = 0.82;
            }
            return to8([k, k * 0.99, k * 0.98]);
        }
        [255, 255, 255]
    })
}

/// The sea of clouds from above (tileable): billows lit rose and gold on
/// the side of the sun, lilac in their hollows.
fn cloud_sea() -> Pixels {
    image(512, |u, v| {
        let h = |x: f32, y: f32| {
            let w = fbm(x * 3.0, y * 3.0, 3, 73, 3) - 0.5;
            let b = fbm(x * 5.0 + w * 1.4, y * 5.0 - w * 1.4, 5, 71, 5);
            // Round tops: billows.
            1.0 - (1.0 - smooth(0.25, 0.8, b)).powi(2)
        };
        let here = h(u, v);
        let slope = h(u + 0.012, v - 0.003) - here;
        let shine = (0.5 + slope * 7.0).clamp(0.0, 1.0);
        let mut c = mix([0.5, 0.5, 0.8], [1.0, 0.95, 0.9], smooth(0.1, 0.75, here));
        c = mix(c, [0.46, 0.46, 0.76], (1.0 - shine) * 0.6);
        c = mix(c, [1.0, 0.84, 0.72], shine * shine * 0.6 * here);
        to8(c)
    })
}

/// The sky all round (u: round from +X; v: from the zenith down to a
/// little under the horizon, the horizon's part stretched): deep blue
/// overhead, rose and gold where the sun rises with its rays, lilac
/// behind, feathers of cloud, a pale moon, banks of cloud on the horizon.
fn sky() -> Pixels {
    let sun = sun_dir();
    let sun_az = sun.z.atan2(sun.x);
    image_wh(1024, 512, move |u, v| {
        let az = u * TAU;
        let el = ((1.0 - v).powf(1.0 / 0.6) * 98.0 - 8.0).to_radians();
        let deg = el.to_degrees();
        let d = vec3(az.cos() * el.cos(), el.sin(), az.sin() * el.cos());
        let toward = d.dot(sun).clamp(-1.0, 1.0).acos();
        let near = 0.5 + 0.5 * (az - sun_az).cos();
        let hz = horizon(az);
        // The gradient from the zenith to the horizon.
        let mut c = mix([0.16, 0.3, 0.68], [0.4, 0.56, 0.9], smooth(90.0, 28.0, deg));
        let low = mix([0.74, 0.7, 0.94], [1.0, 0.74, 0.7], near.powf(1.3));
        c = mix(c, low, smooth(34.0, 7.0, deg));
        c = mix(c, hz, smooth(12.0, 0.5, deg));
        // The sun's glow, its rays, its disc.
        c = mix(c, [1.0, 0.86, 0.6], smooth(1.0, 0.0, toward) * 0.75);
        let round = (d - sun * d.dot(sun)).normalize_or_zero();
        let up = (Vec3::Y - sun * sun.y).normalize_or_zero();
        let ray_a = round.dot(up).acos() * if round.cross(up).dot(sun) < 0.0 { -1.0 } else { 1.0 };
        let ray = fbm(ray_a * 5.0 + 20.0, 0.5, 64, 81, 3);
        c = mix(c, [1.0, 0.92, 0.7], smooth(0.5, 0.72, ray) * smooth(0.9, 0.08, toward) * 0.3);
        // Feathers of cloud high up, lit from below.
        let cirrus = fbm(u * 10.0 + deg * 0.02, deg * 0.16, 10, 83, 5);
        let cover = smooth(0.52, 0.74, cirrus) * smooth(9.0, 22.0, deg) * smooth(75.0, 50.0, deg);
        let lit_c = mix([0.92, 0.84, 0.96], [1.0, 0.8, 0.66], near.powf(1.5));
        c = mix(c, lit_c, cover * 0.75);
        // The moon, pale, behind.
        let moon = vec3((sun_az + 2.5).cos() * 0.82, 0.57, (sun_az + 2.5).sin() * 0.82);
        let md = d.dot(moon).clamp(-1.0, 1.0).acos();
        if md < 0.035 {
            let bite = d.dot((moon + vec3(0.02, 0.012, 0.0)).normalize()).clamp(-1.0, 1.0).acos();
            if bite > 0.03 {
                c = mix(c, [0.98, 0.97, 1.0], 0.75);
            }
        }
        if toward < 0.042 {
            c = [1.0, 0.98, 0.86];
        } else if toward < 0.06 {
            c = mix([1.0, 0.95, 0.76], c, (toward - 0.042) / 0.018);
        }
        // Far ranges, faint, and the banks of cloud on the horizon.
        let range = 1.2
            + 4.2 * fbm(u * 9.0, 0.2, 9, 85, 4) * smooth(0.25, 0.6, fbm(u * 3.0, 0.7, 3, 86, 2));
        if deg < range {
            c = mix(c, mix([0.56, 0.5, 0.76], hz, 0.45), 0.7);
        }
        let bank = -0.4 + 3.4 * fbm(u * 16.0, 0.4, 16, 87, 4) + 1.2 * fbm(u * 48.0, 0.1, 48, 88, 2);
        if deg < bank {
            let t = smooth(bank, bank - 2.0, deg);
            let top = mix([0.86, 0.8, 0.96], [1.0, 0.92, 0.8], near);
            c = mix(top, hz.map(|k| (k * 1.02).min(1.0)), t);
        }
        to8(c)
    })
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The sky at sunrise, the sun on the right, its glow.
    gradient(wall, rgb(64, 110, 200), rgb(255, 196, 150), 8);
    let (sx, sy) = (wall.x + wall.w * 0.78, wall.y + wall.h * 0.7);
    draw_circle(sx, sy, wall.h * 0.3, rgba(255, 226, 170, 0.35));
    draw_circle(sx, sy, wall.h * 0.18, rgba(255, 236, 190, 0.55));
    draw_circle(sx, sy, wall.h * 0.09, rgb(255, 250, 226));
    // Peaks, and the sea of clouds.
    for (x, w, h, c) in [
        (0.18f32, 0.2f32, 0.36f32, rgb(150, 140, 196)),
        (0.4, 0.16, 0.26, rgb(176, 160, 206)),
        (0.6, 0.12, 0.2, rgb(214, 176, 196)),
    ] {
        let (px, base) = (wall.x + wall.w * x, wall.y + wall.h * 0.9);
        crate::paint::draw_triangle(
            vec2(px - wall.w * w, base),
            vec2(px, base - wall.h * h),
            vec2(px + wall.w * w, base),
            c,
        );
        crate::paint::draw_triangle(
            vec2(px - wall.w * w * 0.3, base - wall.h * h * 0.7),
            vec2(px, base - wall.h * h),
            vec2(px + wall.w * w * 0.3, base - wall.h * h * 0.7),
            rgb(255, 236, 232),
        );
    }
    for k in 0..9 {
        let x = wall.x + wall.w * (0.09 + 0.82 * k as f32 / 8.0);
        let r = wall.h * (0.08 + (k % 3) as f32 * 0.025);
        draw_ellipse(x, wall.y + wall.h * 0.93, wall.w * 0.075, r, rgb(255, 232, 226));
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.94, wall.w, wall.h * 0.06, rgb(255, 232, 226));
    // The entablature with its gilded frieze, and the columns.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.14, rgb(244, 240, 234));
    draw_rectangle(wall.x, wall.y + wall.h * 0.05, wall.w, wall.h * 0.05, rgb(36, 60, 140));
    for k in 0..24 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 24.0;
        draw_circle(x, wall.y + wall.h * 0.075, 1.0, rgb(240, 190, 80));
    }
    draw_line(
        wall.x,
        wall.y + wall.h * 0.14,
        wall.x + wall.w,
        wall.y + wall.h * 0.14,
        1.2,
        rgb(240, 190, 80),
    );
    for k in 0..6 {
        let x = wall.x + wall.w * (0.04 + k as f32 * 0.184);
        let (w, top, bottom) = (wall.w * 0.04, wall.y + wall.h * 0.14, wall.y + wall.h);
        draw_rectangle(x - w / 2.0, top, w, bottom - top, rgb(250, 247, 240));
        draw_rectangle(x - w / 2.0, top, w * 0.3, bottom - top, rgb(222, 216, 226));
        draw_line(x, top + 3.0, x, bottom, 0.6, rgb(206, 200, 214));
        draw_rectangle(x - w * 0.75, top, w * 1.5, wall.h * 0.05, rgb(240, 190, 80));
        draw_rectangle(
            x - w * 0.7,
            bottom - wall.h * 0.04,
            w * 1.4,
            wall.h * 0.04,
            rgb(236, 232, 226),
        );
    }
    // The floor: white marble, golden rays, a wreath.
    gradient(floor, rgb(250, 240, 232), rgb(214, 204, 214), 4);
    for k in 0..9 {
        let t = (k as f32 - 4.0) / 4.0;
        let far = table_c.x + t * floor.w * 0.1;
        let near = (table_c.x + t * floor.w * 0.6).clamp(floor.x + 3.0, floor.x + floor.w - 3.0);
        quad(
            vec2(far, floor.y + floor.h * 0.35),
            vec2(far + 2.0, floor.y + floor.h * 0.35),
            vec2(near + 3.0, floor.y + floor.h),
            vec2(near - 3.0, floor.y + floor.h),
            rgb(236, 190, 90),
        );
    }
    draw_line(
        floor.x,
        floor.y + floor.h * 0.18,
        floor.x + floor.w,
        floor.y + floor.h * 0.18,
        1.6,
        rgb(36, 60, 140),
    );
    draw_line(
        floor.x,
        floor.y + floor.h * 0.3,
        floor.x + floor.w,
        floor.y + floor.h * 0.3,
        1.0,
        rgb(236, 190, 90),
    );
    // A tripod's fire each side.
    for s in [-1.0f32, 1.0] {
        let (x, y) = (table_c.x + s * table_w * 0.78, floor.y + floor.h * 0.1);
        draw_line(x - 3.0, y, x, y - wall.h * 0.2, 1.0, rgb(214, 160, 60));
        draw_line(x + 3.0, y, x, y - wall.h * 0.2, 1.0, rgb(214, 160, 60));
        draw_ellipse(x, y - wall.h * 0.2, 4.5, 1.8, rgb(240, 190, 80));
        draw_ellipse(x, y - wall.h * 0.27, 2.6, 4.6, rgb(255, 150, 50));
        draw_ellipse(x, y - wall.h * 0.25, 1.4, 2.6, rgb(255, 236, 150));
    }
    // The lamp: a golden wreath and three bowls of light.
    let ly = wall.y + wall.h * 0.42;
    for s in [-1.0f32, 1.0] {
        draw_line(
            table_c.x,
            wall.y + wall.h * 0.14,
            table_c.x + s * table_w * 0.3,
            ly,
            0.8,
            rgb(226, 176, 70),
        );
    }
    draw_ellipse(table_c.x, ly, table_w * 0.36, 2.4, rgb(240, 190, 80));
    draw_ellipse(table_c.x, ly, table_w * 0.3, 1.2, rgb(255, 196, 150));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        quad(
            vec2(x - 2.0, ly + 2.0),
            vec2(x + 2.0, ly + 2.0),
            vec2(x + table_w * 0.07, ly + 7.0),
            vec2(x - table_w * 0.07, ly + 7.0),
            rgb(240, 190, 80),
        );
        draw_ellipse(x, ly + 7.5, table_w * 0.06, 1.3, rgb(255, 246, 214));
    }
}
