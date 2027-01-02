//! Neon alley: a city alley on a rainy night: wet paving, neon signs, food
//! stalls with paper lanterns, steam, towers above.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The room is a small square where alleys meet, open to the sky: its four
//! walls are the fronts of buildings that rise far above the cameras, with a
//! painted view straight up between the towers for a lid. A noodle stall, a
//! bar's door and two vending machines line the back; a shuttered shop, a
//! mural and a stack of balconies the front; a market's window closes one
//! end and an alley strung with lanterns leads away from the other.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, image_wh_smooth, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    Light, Lighting, Wall, add_glow, band, cell, lamp_xs, light, rgb, smooth, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the wet ground reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.42;

/// How high the buildings' fronts are built: the painted sky lies on them.
const TOP: f32 = 10.0;
/// Where the detailed ground floors end and the fronts of lit windows begin.
const BASE: f32 = 3.4;
/// Half the width of the alley that leads away at +X, and how far it runs.
const GAP: f32 = 1.3;
const RUN: f32 = 9.0;

const PINK: [f32; 3] = [1.0, 0.2, 0.58];
const CYAN: [f32; 3] = [0.15, 0.92, 1.0];
const YELLOW: [f32; 3] = [1.0, 0.82, 0.2];
const GREEN: [f32; 3] = [0.3, 1.0, 0.42];
const LANTERN: [f32; 3] = [1.0, 0.36, 0.16];

const STEEL: Color = Color::new(0.5, 0.52, 0.56, 1.0);
const DARK: Color = Color::new(0.07, 0.07, 0.085, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.09, 0.05, 0.11)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.18, Color::new(1.0, 0.9, 0.74, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The hall's light for a place without a ceiling: [`Lighting::at`] darkens
/// everything near the usual ceiling's height, which here is open air, so
/// that share is taken out again.
struct Bake<'a> {
    lit: &'a Lighting,
    gloss: bool,
}

impl Bake<'_> {
    fn at(&self, p: Vec3, n: Vec3) -> Vec3 {
        let l = self.lit.at(p, n);
        let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
        let low = smooth(0.0, 0.45, p.y).min(smooth(0.0, 0.5, to_wall));
        let old = 0.55 + 0.45 * low.min(smooth(0.0, 0.35, HEIGHT - p.y));
        let new = 0.55 + 0.45 * low;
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

/// What the quality preset allows.
#[derive(Clone, Copy)]
struct Detail {
    /// Segments round a turned shape.
    segs: u32,
    medium: bool,
    high: bool,
}

/// The meshes the square is gathered in, by texture and finish, and the
/// lights its glowing things give.
#[derive(Default)]
struct Parts {
    /// Stained plaster (the plaster texture), tinted building by building.
    plaster: MeshBuilder,
    /// The upper fronts with their lit windows (they shine by themselves).
    upper: MeshBuilder,
    /// Painted and plain things, without a texture.
    plain: MeshBuilder,
    /// Steel, enamel, wet plastic: glossy.
    metal: MeshBuilder,
    /// Pictures of the atlas lit by the square, and those that glow.
    painted: MeshBuilder,
    screens: MeshBuilder,
    /// Neon tubes, lanterns, bulbs.
    glow: MeshBuilder,
    /// The far alley's ground.
    ground: MeshBuilder,
    /// Light lying on the wet ground and steam (the glow texture).
    streaks: MeshBuilder,
    lights: Vec<Light>,
    /// Halos round the lights: where, half width, colour.
    halos: Vec<(Vec3, f32, Color)>,
}

impl Parts {
    /// A glowing thing at `at` facing `n`: its light on the square, its
    /// halo, and its long reflection on the wet ground, `wide` across.
    fn glare(&mut self, at: Vec3, n: Vec3, c: [f32; 3], power: f32, wide: f32) {
        self.lights.push(light(at + n * 0.45, vec3(c[0], c[1], c[2]), power, false));
        self.halos.push((at + n * 0.1, 0.5 + wide * 0.35, Color::new(c[0], c[1], c[2], 0.2)));
        if wide <= 0.0 {
            return;
        }
        let side = Vec3::Y.cross(n).normalize_or_zero() * wide / 2.0;
        let foot = vec3(at.x, 0.007, at.z) + n * 0.25;
        let reach = n * (2.2 + at.y * 0.35);
        let color = Color::new(c[0], c[1], c[2], 0.5);
        self.streaks.quad(
            [foot - side, foot + side, foot + side * 0.8 + reach, foot - side * 0.8 + reach],
            [vec2(0.0, 0.5), vec2(1.0, 0.5), vec2(1.0, 1.0), vec2(0.0, 1.0)],
            color,
        );
    }
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// The colour of a neon tube: its gas, with a white-hot core.
fn tube(c: [f32; 3]) -> Color {
    Color::new(c[0] * 0.62 + 0.38, c[1] * 0.62 + 0.38, c[2] * 0.62 + 0.38, 1.0)
}

/// A number in 0..1 for the `i`th thing of a kind.
fn rnd(i: usize, seed: u32) -> f32 {
    hash(i as i32, 17, seed)
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color, uv: f32) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, uv);
}

/// A box of half axes `ax`, `ay`, `az` round `c` (at any angle).
fn obox(mb: &mut MeshBuilder, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, color: Color) {
    for (n, u, v) in [(ax, ay, az), (ay, az, ax), (az, ax, ay)] {
        for s in [-1.0f32, 1.0] {
            let o = c + n * s;
            face(mb, [o - u - v, o + u - v, o + u + v, o - u + v], n * s, color, 0.5);
        }
    }
}

/// A box on a wall: from `a.0` to `a.1` along it, `y.0` to `y.1` up, `d.0`
/// to `d.1` out of it into the square.
fn wbox(mb: &mut MeshBuilder, w: &Wall, a: (f32, f32), y: (f32, f32), d: (f32, f32), color: Color) {
    let p0 = w.start + w.along * a.0 + Vec3::Y * y.0 + w.inward * d.0;
    let p1 = w.start + w.along * a.1 + Vec3::Y * y.1 + w.inward * d.1;
    mb.cuboid((p0 + p1) / 2.0, (p1 - p0).abs(), 0.0, color, 0.5);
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

/// Turns the vertices from `first` on about `pivot`.
fn turn(mb: &mut MeshBuilder, first: usize, pivot: Vec3, q: Quat) {
    for v in &mut mb.vertices[first..] {
        v.position = pivot + q * (v.position - pivot);
        let n = q * v.normal.truncate();
        v.normal = n.extend(0.0);
    }
}

/// A round rod along a path, `radii` thick at each point (0 closes it to a
/// tip).
fn sweep(mb: &mut MeshBuilder, pts: &[Vec3], radii: &[f32], segs: u32, color: Color) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let first = mb.len() as u16;
    let mut u = Vec3::ZERO;
    for i in 0..n {
        let t = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
        if i == 0 {
            let side = if t.z.abs() < 0.9 { Vec3::Z } else { Vec3::Y };
            u = t.cross(side).normalize_or_zero();
        } else {
            // Carried along the path, so the rod does not twist.
            u = (u - t * u.dot(t)).normalize_or_zero();
        }
        let v = t.cross(u);
        for k in 0..=segs {
            let a = k as f32 / segs as f32 * TAU;
            let normal = u * a.cos() + v * a.sin();
            mb.push(pts[i] + normal * radii[i], Vec2::ZERO, normal, color);
        }
    }
    let row = segs as u16 + 1;
    for i in 0..n as u16 - 1 {
        for k in 0..segs as u16 {
            let a = first + i * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A straight rod.
fn rod(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color) {
    sweep(mb, &[a, b], &[r, r], segs, color);
}

/// A ring of round rod in the plane of `u` and `v`.
fn ring(mb: &mut MeshBuilder, c: Vec3, (u, v): (Vec3, Vec3), radius: f32, r: f32, color: Color) {
    let n = 16;
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * TAU;
            c + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    sweep(mb, &pts, &vec![r; pts.len()], 5, color);
}

/// A cable sagging between two points.
fn cable(mb: &mut MeshBuilder, a: Vec3, b: Vec3, sag: f32, r: f32, color: Color) {
    let n = 8;
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t)
        })
        .collect();
    sweep(mb, &pts, &vec![r; pts.len()], 4, color);
}

/// A picture of the atlas (`uv`: its left, top, width and height there),
/// `w` by `h`, centred on `c` and facing `n`.
fn pic(mb: &mut MeshBuilder, c: Vec3, n: Vec3, (w, h): (f32, f32), uv: Rect) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    let (r, u) = (right * w / 2.0, Vec3::Y * h / 2.0);
    mb.quad(
        [c - r - u, c + r - u, c + r + u, c - r + u],
        [
            vec2(uv.x, uv.y + uv.h),
            vec2(uv.x + uv.w, uv.y + uv.h),
            vec2(uv.x + uv.w, uv.y),
            vec2(uv.x, uv.y),
        ],
        WHITE,
    );
}

/// Where the pictures of the atlas are (see [`atlas`]).
const SHUTTER: Rect = Rect { x: 0.0, y: 0.0, w: 0.5, h: 0.375 };
const VENDING_A: Rect = Rect { x: 0.5, y: 0.0, w: 0.25, h: 0.5 };
const VENDING_B: Rect = Rect { x: 0.75, y: 0.0, w: 0.25, h: 0.5 };
const MENU: Rect = Rect { x: 0.0, y: 0.375, w: 0.5, h: 0.125 };
const DOOR: Rect = Rect { x: 0.0, y: 0.5, w: 0.25, h: 0.5 };
const SHOP: Rect = Rect { x: 0.25, y: 0.5, w: 0.5, h: 0.25 };
const POSTERS: Rect = Rect { x: 0.25, y: 0.75, w: 0.5, h: 0.25 };
const MURAL: Rect = Rect { x: 0.75, y: 0.5, w: 0.25, h: 0.5 };

/// A flat place to draw neon on: a point of a wall, the way it faces, and
/// the size of one unit of the drawing.
struct Board {
    o: Vec3,
    right: Vec3,
    n: Vec3,
    s: f32,
}

impl Board {
    fn new(o: Vec3, n: Vec3, s: f32) -> Board {
        Board { o, right: Vec3::Y.cross(n).normalize_or_zero(), n, s }
    }

    fn at(&self, x: f32, y: f32) -> Vec3 {
        self.o + (self.right * x + Vec3::Y * y) * self.s + self.n * 0.045
    }

    /// A neon tube through the points.
    fn stroke(&self, mb: &mut MeshBuilder, pts: &[(f32, f32)], c: [f32; 3]) {
        let pts: Vec<Vec3> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        sweep(mb, &pts, &vec![0.018; pts.len()], 5, tube(c));
        // The little stand-offs that hold it off the wall.
        for q in [pts[0], pts[pts.len() - 1]] {
            mb.cuboid(q - self.n * 0.025, Vec3::splat(0.022), 0.0, rgb(40, 40, 46), 1.0);
        }
    }

    /// A neon tube bent to an arc round `c`, from angle `a0` to `a1`.
    fn arc(
        &self,
        mb: &mut MeshBuilder,
        c: (f32, f32),
        r: f32,
        (a0, a1): (f32, f32),
        col: [f32; 3],
    ) {
        let n = ((a1 - a0).abs() / 0.35).ceil().max(3.0) as usize;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|k| {
                let a = a0 + (a1 - a0) * k as f32 / n as f32;
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect();
        self.stroke(mb, &pts, col);
    }

    /// One of six invented marks, in a square of side `size` whose lower
    /// left corner is at (`x`, `y`).
    fn glyph(&self, mb: &mut MeshBuilder, k: usize, (x, y): (f32, f32), size: f32, c: [f32; 3]) {
        let line = |mb: &mut MeshBuilder, pts: &[(f32, f32)]| {
            let pts: Vec<(f32, f32)> =
                pts.iter().map(|&(a, b)| (x + a * size, y + b * size)).collect();
            self.stroke(mb, &pts, c);
        };
        let ring = |mb: &mut MeshBuilder, (a, b): (f32, f32), r: f32| {
            self.arc(mb, (x + a * size, y + b * size), r * size, (0.0, TAU), c);
        };
        match k % 6 {
            0 => line(mb, &[(0.0, 0.0), (0.0, 1.0), (1.0, 0.6), (0.35, 0.42)]),
            1 => line(
                mb,
                &[
                    (0.5, 0.5),
                    (0.5, 0.75),
                    (0.2, 0.75),
                    (0.2, 0.2),
                    (0.85, 0.2),
                    (0.85, 1.0),
                    (0.0, 1.0),
                ],
            ),
            2 => {
                line(mb, &[(0.0, 0.0), (0.6, 1.0)]);
                line(mb, &[(0.4, 0.0), (1.0, 1.0)]);
                ring(mb, (0.85, 0.15), 0.13);
            }
            3 => {
                line(mb, &[(0.1, 0.0), (0.5, 0.3), (0.9, 0.0)]);
                line(mb, &[(0.2, 0.4), (0.5, 0.65), (0.8, 0.4)]);
                ring(mb, (0.5, 0.88), 0.11);
            }
            4 => {
                line(mb, &[(0.5, 0.05), (0.9, 0.45), (0.5, 0.85), (0.1, 0.45), (0.5, 0.05)]);
                line(mb, &[(0.15, 1.0), (0.32, 0.82)]);
                line(mb, &[(0.85, 1.0), (0.68, 0.82)]);
            }
            _ => {
                line(mb, &[(0.0, 0.9), (1.0, 0.9)]);
                line(mb, &[(0.15, 0.9), (0.15, 0.35)]);
                line(mb, &[(0.5, 0.9), (0.5, 0.0), (0.9, 0.15)]);
                line(mb, &[(0.85, 0.9), (0.85, 0.5)]);
            }
        }
    }
}

/// The dark sheet a neon sign is mounted on: `w` by `h` round `c`.
fn backing(p: &mut Parts, c: Vec3, n: Vec3, w: f32, h: f32) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    obox(
        &mut p.plain,
        c + n * 0.012,
        right * w / 2.0,
        Vec3::Y * h / 2.0,
        n * 0.012,
        rgb(22, 22, 28),
    );
    for s in [-1.0f32, 1.0] {
        obox(
            &mut p.metal,
            c + Vec3::Y * s * h / 2.0 + n * 0.02,
            right * (w / 2.0 + 0.02),
            Vec3::Y * 0.02,
            n * 0.02,
            tone(STEEL, 0.5),
        );
        obox(
            &mut p.metal,
            c + right * s * w / 2.0 + n * 0.02,
            right * 0.02,
            Vec3::Y * h / 2.0,
            n * 0.02,
            tone(STEEL, 0.5),
        );
    }
}

/// A round paper lantern hanging at `at` (its top), glowing `c`.
fn lantern(p: &mut Parts, at: Vec3, r: f32, c: [f32; 3], d: Detail) {
    let mid = at - Vec3::Y * (r * 1.15 + 0.03);
    let first = p.glow.len();
    ball(&mut p.glow, mid, vec3(r, r * 1.15, r), d.segs, Color::new(c[0], c[1], c[2], 1.0));
    // Brighter round the bulb in its middle, ribbed like paper on bamboo.
    for (k, v) in p.glow.vertices[first..].iter_mut().enumerate() {
        let h = ((v.position.y - mid.y) / (r * 1.15)).abs();
        let rib = if (k / (d.segs as usize + 1)).is_multiple_of(2) { 1.0 } else { 0.86 };
        let k = (1.0 - 0.45 * h * h) * rib;
        for (ch, base) in v.color.iter_mut().zip(c) {
            *ch = ((base * 0.75 + 0.25) * k * 255.0).min(255.0) as u8;
        }
    }
    for s in [-1.0f32, 1.0] {
        let cap = mid + Vec3::Y * s * r * 1.12;
        p.plain.lathe(
            cap - Vec3::Y * 0.02,
            &[(0.0, r * 0.42), (0.04, r * 0.42)],
            8,
            rgb(20, 16, 14),
        );
    }
    rod(&mut p.plain, at, at + Vec3::Y * 0.12, 0.004, 3, rgb(20, 16, 14));
    if d.medium {
        rod(
            &mut p.plain,
            mid - Vec3::Y * r * 1.15,
            mid - Vec3::Y * (r * 1.15 + 0.14),
            0.008,
            4,
            rgb(150, 30, 26),
        );
    }
}

/// Steam rising from `at`: a few soft sheets, `tall` high.
fn steam(p: &mut Parts, at: Vec3, wide: f32, tall: f32) {
    for k in 0..3 {
        let a = k as f32 * PI / 3.0 + 0.3;
        let side = vec3(a.cos(), 0.0, a.sin()) * wide;
        let top = at + vec3(0.12 * (k as f32 - 1.0), tall, 0.05);
        p.streaks.quad(
            [at - side * 0.5, at + side * 0.5, top + side, top - side],
            [vec2(0.0, 0.5), vec2(1.0, 0.5), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(0.85, 0.88, 0.95, 0.2),
        );
    }
}

// --- The square ----------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let d = Detail {
        segs: match quality {
            Quality::Low => 8,
            Quality::Medium => 10,
            _ => 14,
        },
        medium: quality >= Quality::Medium,
        high: quality >= Quality::High,
    };
    let ((plaster_px, ground_px), ((windows_px, atlas_px), (sky_px, street_px))) = both(
        || both(plaster, paving),
        || both(|| both(windows, atlas), || both(sky_lid, far_street)),
    );
    let plaster_tex = Some(kit.texture(plaster_px, true));
    let ground_tex = Some(kit.texture(ground_px, true));
    let windows_tex = Some(kit.texture(windows_px, true));
    let atlas_tex = Some(kit.texture(atlas_px, false));
    let sky_tex = Some(kit.texture(sky_px, false));
    let street_tex = Some(kit.texture(street_px, false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let ws = walls();
    let c = cell(quality);
    let mut p = Parts::default();
    let (mut sky, mut street) = (MeshBuilder::default(), MeshBuilder::default());

    shell(&mut p, &ws, c, d);
    noodle_stall(&mut p, d);
    bar_door(&mut p, d);
    vending(&mut p, d);
    market(&mut p, d);
    front(&mut p, &ws[1], d);
    side_alley(&mut p, &mut street, d);
    street_things(&mut p, d);
    overhead(&mut p, d);

    // The view straight up between the towers.
    sky.quad(
        [vec3(-HX, TOP, HZ), vec3(HX, TOP, HZ), vec3(HX, TOP, -HZ), vec3(-HX, TOP, -HZ)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );

    let mut lights = table_lights(vec3(1.0, 0.95, 0.84), table);
    lights.append(&mut p.lights);
    let mut lit = Lighting::new(quality, lights, vec3(0.075, 0.07, 0.13), table, 2.5);
    // The stall's counter, the vending machines, the bins.
    lit.occlude(vec3(-1.9, 0.0, -3.3), vec3(1.5, 1.0, -2.8));
    lit.occlude(vec3(2.95, 0.0, -HZ), vec3(4.55, 1.85, -3.3));
    lit.occlude(vec3(-5.25, 0.0, 3.25), vec3(-3.9, 1.05, 3.95));
    let bake = Bake { lit: &lit, gloss: d.high };

    // The ground: wet paving that mirrors the square.
    let mut floor = MeshBuilder::default();
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        (2.0 * HX / c) as u32,
        (2.0 * HZ / c) as u32,
        WHITE,
        0.5,
    );
    for v in &mut floor.vertices {
        v.uv = vec2(v.position.x, v.position.z) * 0.5;
    }
    lit.floor(kit, floor, ground_tex, 0.5, (1.0, 70.0, 0.5));

    bake.put(kit, p.plaster, plaster_tex, None);
    bake.put(kit, p.ground, ground_tex, Some((1.0, 70.0, 0.5)));
    add_view(kit, p.upper, windows_tex, View { twinkle: 0.35, ..View::STILL });
    add_view(kit, sky, sky_tex, View { drift: 0.02, twinkle: 0.3, ..View::STILL });
    add_glow(kit, street, street_tex);
    bake.put(kit, p.plain, None, Some((0.25, 24.0, 0.1)));
    bake.put(kit, p.metal, None, Some((0.9, 60.0, 0.4)));
    bake.put(kit, p.painted, atlas_tex, None);
    add_glow(kit, p.screens, atlas_tex);
    add_glow(kit, p.glow, None);
    kit.add(p.streaks, glow_tex, Surface::UNLIT, Layer::Blended);
    if d.high && !kit.alive {
        let mut sheets = MeshBuilder::default();
        rain(&mut sheets);
        let rain_tex = Some(kit.texture(rain_streaks(), true));
        kit.add(sheets, rain_tex, Surface::UNLIT, Layer::Blended);
    }
    if d.high {
        for (at, size, color) in p.halos {
            kit.glow(at, size, color, false);
        }
    }
}

/// The buildings' fronts: stained ground floors, each its own colour, a
/// ledge, and the lit windows of the floors above.
fn shell(p: &mut Parts, ws: &[Wall; 4], c: f32, d: Detail) {
    // Each wall's buildings: (from, to along it, colour).
    let fronts: [&[(f32, f32, Color)]; 4] = [
        &[
            (0.0, 3.3, Color::new(0.42, 0.56, 0.62, 1.0)),
            (3.3, 7.7, Color::new(0.86, 0.66, 0.46, 1.0)),
            (7.7, 11.0, Color::new(0.64, 0.6, 0.74, 1.0)),
        ],
        &[
            (0.0, 3.2, Color::new(0.5, 0.58, 0.7, 1.0)),
            (3.2, 7.0, Color::new(0.7, 0.62, 0.52, 1.0)),
            (7.0, 11.0, Color::new(0.58, 0.58, 0.64, 1.0)),
        ],
        &[(0.0, 8.0, Color::new(0.74, 0.46, 0.4, 1.0))],
        &[
            (0.0, HZ - GAP, Color::new(0.64, 0.6, 0.74, 1.0)),
            (HZ + GAP, 8.0, Color::new(0.5, 0.58, 0.7, 1.0)),
        ],
    ];
    for (wi, w) in ws.iter().enumerate() {
        for (k, &(a0, a1, color)) in fronts[wi].iter().enumerate() {
            band(&mut p.plaster, w, a0, a1, 0.0, BASE, c, color, 0.5);
            // A dark plinth, the ledge over the ground floor, a downpipe
            // where two buildings meet.
            wbox(&mut p.plaster, w, (a0, a1), (0.0, 0.42), (0.0, 0.04), tone(color, 0.5));
            wbox(
                &mut p.plaster,
                w,
                (a0, a1),
                (BASE - 0.16, BASE + 0.06),
                (0.0, 0.16),
                tone(color, 0.75),
            );
            if k > 0 || wi == 3 {
                let a = if wi == 3 && k == 0 { a1 - 0.12 } else { a0 + 0.1 };
                let at = |y: f32| w.start + w.along * a + w.inward * 0.07 + Vec3::Y * y;
                rod(&mut p.metal, at(0.0), at(TOP), 0.045, 6, rgb(58, 62, 70));
                if d.medium {
                    for y in [0.9f32, 2.4, 4.6, 7.0] {
                        wbox(
                            &mut p.metal,
                            w,
                            (a - 0.07, a + 0.07),
                            (y, y + 0.05),
                            (0.0, 0.13),
                            rgb(40, 42, 48),
                        );
                    }
                }
            }
            // The floors above, with a different run of windows each.
            let first = p.upper.len();
            let shade = 0.75 + 0.25 * rnd(wi * 4 + k, 3);
            band(&mut p.upper, w, a0, a1, BASE, TOP, 3.3, tone(color, 1.3 * shade), 1.0 / 6.0);
            for v in &mut p.upper.vertices[first..] {
                v.uv = vec2(v.uv.x * 0.5 + 0.31 * (wi * 3 + k) as f32, v.uv.y + 0.5 * k as f32);
            }
        }
    }
}

/// The noodle stall under its striped awning: a counter with stools, the
/// stove with its steaming pots, a lit menu of pictures, paper lanterns.
fn noodle_stall(p: &mut Parts, d: Detail) {
    let (x0, x1) = (-1.9f32, 1.5f32);
    let mid = (x0 + x1) / 2.0;
    let red = rgb(150, 30, 26);
    let cream = rgb(224, 212, 180);
    // The counter: a lacquered front with cream panels, a steel top.
    p.plain.cuboid(vec3(mid, 0.5, -3.05), vec3(x1 - x0, 1.0, 0.5), 0.0, red, 1.0);
    for k in 0..4 {
        let x = x0 + (k as f32 + 0.5) * (x1 - x0) / 4.0;
        p.plain.cuboid(vec3(x, 0.52, -2.79), vec3(0.66, 0.6, 0.02), 0.0, cream, 1.0);
        p.plain.cuboid(vec3(x, 0.52, -2.772), vec3(0.5, 0.44, 0.02), 0.0, red, 1.0);
    }
    p.metal.cuboid(vec3(mid, 1.02, -3.0), vec3(x1 - x0 + 0.1, 0.04, 0.66), 0.0, STEEL, 1.0);
    // The stove against the wall, and the tiled wall behind it.
    p.metal.cuboid(
        vec3(mid, 0.45, -3.72),
        vec3(x1 - x0 - 0.2, 0.9, 0.5),
        0.0,
        tone(STEEL, 0.8),
        1.0,
    );
    p.plain.grid(
        vec3(x0, 0.9, -HZ + 0.012),
        vec3(x1 - x0, 0.0, 0.0),
        vec3(0.0, 0.8, 0.0),
        8,
        2,
        rgb(196, 204, 196),
        1.0,
    );
    // Two great pots, a stack of bamboo steamers, all steaming.
    for (k, x) in [x0 + 0.5, x0 + 1.2].into_iter().enumerate() {
        let at = vec3(x, 0.9, -3.7);
        p.metal.lathe(
            at,
            &[(0.0, 0.22), (0.02, 0.24), (0.34, 0.24), (0.35, 0.26), (0.36, 0.24)],
            d.segs,
            STEEL,
        );
        p.plain.disc(at + Vec3::Y * 0.33, 0.235, d.segs, rgb(150, 110, 60));
        for s in [-1.0f32, 1.0] {
            p.metal.cuboid(at + vec3(s * 0.27, 0.3, 0.0), vec3(0.07, 0.02, 0.1), 0.0, STEEL, 1.0);
        }
        steam(p, at + Vec3::Y * 0.36, 0.34, 1.0 + 0.2 * k as f32);
        p.glow.cuboid(
            at + vec3(0.0, -0.03, 0.24),
            vec3(0.3, 0.03, 0.02),
            0.0,
            rgb(255, 120, 40),
            1.0,
        );
    }
    let bamboo = rgb(196, 160, 100);
    for k in 0..3 {
        let at = vec3(x0 + 2.05, 0.9 + k as f32 * 0.11, -3.7);
        p.plain.lathe(
            at,
            &[(0.0, 0.2), (0.1, 0.2), (0.1, 0.19)],
            d.segs,
            tone(bamboo, 1.0 - 0.08 * k as f32),
        );
    }
    p.plain.lathe(
        vec3(x0 + 2.05, 1.23, -3.7),
        &[(0.0, 0.2), (0.03, 0.17), (0.05, 0.04), (0.07, 0.04)],
        d.segs,
        bamboo,
    );
    steam(p, vec3(x0 + 2.05, 1.3, -3.7), 0.3, 0.8);
    // A ladle rail and a shelf of jars on the wall.
    if d.medium {
        rod(&mut p.metal, vec3(x1 - 0.85, 1.5, -3.9), vec3(x1 - 0.15, 1.5, -3.9), 0.012, 5, STEEL);
        for k in 0..3 {
            let top = vec3(x1 - 0.75 + k as f32 * 0.24, 1.5, -3.9);
            rod(&mut p.metal, top, top - Vec3::Y * 0.3, 0.007, 4, STEEL);
            ball(&mut p.metal, top - Vec3::Y * 0.34, vec3(0.05, 0.035, 0.05), 8, STEEL);
        }
        // On the counter: stacks of bowls, bottles of sauce, chopsticks.
        for (k, x) in [x0 + 0.3, x0 + 0.55, x1 - 0.4].into_iter().enumerate() {
            for j in 0..(3 + k % 2) {
                let at = vec3(x, 1.04 + j as f32 * 0.035, -3.05);
                p.plain.lathe(
                    at,
                    &[(0.0, 0.05), (0.06, 0.1), (0.065, 0.1)],
                    10,
                    rgb(232, 236, 240),
                );
            }
        }
        crate::halls::bottles(&mut p.metal, vec3(x0 + 1.2, 1.04, -3.15), Vec3::X, 4, 8);
        p.plain.lathe(
            vec3(x0 + 1.9, 1.04, -3.1),
            &[(0.0, 0.045), (0.12, 0.05), (0.12, 0.04)],
            8,
            rgb(60, 40, 30),
        );
        for k in 0..5 {
            let a = k as f32 * 1.3;
            let foot = vec3(x0 + 1.9, 1.1, -3.1);
            rod(
                &mut p.plain,
                foot,
                foot + vec3(a.cos() * 0.035, 0.16, a.sin() * 0.035),
                0.004,
                3,
                bamboo,
            );
        }
    }
    // The menu: pictures of the dishes, lit from behind.
    pic(&mut p.screens, vec3(mid, 2.12, -HZ + 0.05), Vec3::Z, (3.2, 0.8), MENU);
    p.metal.cuboid(vec3(mid, 2.12, -HZ + 0.02), vec3(3.3, 0.9, 0.05), 0.0, rgb(30, 26, 26), 1.0);
    p.lights.push(light(vec3(mid, 2.1, -3.4), vec3(1.0, 0.8, 0.5), 0.85, false));
    // The awning: red and cream stripes from the wall down over the
    // counter, on two poles, with a hanging edge.
    let stripes = 12;
    let (ax0, ax1) = (x0 - 0.3, x1 + 0.3);
    let (back, edge) = (vec3(0.0, 3.05, -HZ + 0.02), vec3(0.0, 2.55, -2.62));
    for k in 0..stripes {
        let (xa, xb) = (
            ax0 + (ax1 - ax0) * k as f32 / stripes as f32,
            ax0 + (ax1 - ax0) * (k + 1) as f32 / stripes as f32,
        );
        let color = if k % 2 == 0 { rgb(176, 34, 30) } else { rgb(226, 214, 184) };
        let q = [
            vec3(xa, edge.y, edge.z),
            vec3(xb, edge.y, edge.z),
            vec3(xb, back.y, back.z),
            vec3(xa, back.y, back.z),
        ];
        // Seen from below only: the cameras never rise above it.
        face(&mut p.plain, q, -Vec3::Y, tone(color, 0.85), 1.0);
        // The hanging edge, cut in points.
        let (lo, mid_x, z) = (edge.y - 0.2, (xa + xb) / 2.0, edge.z);
        face(
            &mut p.plain,
            [vec3(xa, lo, z), vec3(xb, lo, z), vec3(xb, edge.y, z), vec3(xa, edge.y, z)],
            Vec3::Z,
            color,
            1.0,
        );
        let tip = [vec3(xa, lo, z), vec3(mid_x, lo - 0.09, z), vec3(xb, lo, z), vec3(mid_x, lo, z)];
        face(&mut p.plain, tip, Vec3::Z, color, 1.0);
    }
    rod(
        &mut p.metal,
        vec3(ax0, edge.y, edge.z),
        vec3(ax1, edge.y, edge.z),
        0.018,
        5,
        rgb(40, 40, 44),
    );
    for x in [ax0 + 0.05, ax1 - 0.05] {
        rod(&mut p.metal, vec3(x, 0.0, edge.z), vec3(x, edge.y, edge.z), 0.025, 6, rgb(40, 40, 44));
        rod(
            &mut p.metal,
            vec3(x, edge.y, edge.z),
            vec3(x, back.y, back.z),
            0.014,
            5,
            rgb(40, 40, 44),
        );
    }
    // Paper lanterns under its edge.
    let count = 5;
    for k in 0..count {
        let x = ax0 + 0.5 + k as f32 * (ax1 - ax0 - 1.0) / (count - 1) as f32;
        lantern(p, vec3(x, 2.32, -2.68), 0.13, LANTERN, d);
        if k % 2 == 0 {
            p.glare(vec3(x, 2.0, -2.68), Vec3::Z, LANTERN, 0.42, 0.7);
        }
    }
    // Stools along the counter.
    for k in 0..4 {
        let at = vec3(x0 + 0.45 + k as f32 * 0.82, 0.0, -2.48);
        p.metal.lathe(
            at,
            &[(0.0, 0.16), (0.02, 0.16), (0.04, 0.03), (0.6, 0.03)],
            d.segs.min(10),
            STEEL,
        );
        p.plain.lathe(
            at + Vec3::Y * 0.6,
            &[(0.0, 0.15), (0.02, 0.18), (0.06, 0.18), (0.08, 0.14)],
            d.segs,
            red,
        );
        if d.medium {
            ring(&mut p.metal, at + Vec3::Y * 0.22, (Vec3::X, Vec3::Z), 0.13, 0.01, STEEL);
        }
    }
    // The neon bowl over it all.
    let c = vec3(mid, 3.95, -HZ);
    backing(p, c, Vec3::Z, 1.7, 1.4);
    let b = Board::new(c - Vec3::Y * 0.1, Vec3::Z, 1.0);
    b.stroke(&mut p.glow, &[(-0.52, 0.0), (0.52, 0.0)], YELLOW);
    b.arc(&mut p.glow, (0.0, 0.0), 0.46, (PI, TAU), YELLOW);
    b.stroke(&mut p.glow, &[(-0.16, -0.5), (0.16, -0.5)], YELLOW);
    for x in [-0.24f32, 0.0, 0.24] {
        b.stroke(
            &mut p.glow,
            &[(x, 0.1), (x + 0.07, 0.22), (x - 0.07, 0.36), (x + 0.05, 0.5)],
            PINK,
        );
    }
    b.stroke(&mut p.glow, &[(0.12, 0.03), (0.66, 0.5)], CYAN);
    b.stroke(&mut p.glow, &[(0.24, 0.03), (0.74, 0.42)], CYAN);
    p.glare(c, Vec3::Z, YELLOW, 0.7, 1.4);
    // Gas bottles in the corner beside it.
    for (k, x) in [-5.15f32, -4.82].into_iter().enumerate() {
        let at = vec3(x, 0.0, -3.6 + 0.12 * k as f32);
        p.metal.lathe(
            at,
            &[(0.0, 0.13), (0.03, 0.15), (0.6, 0.15), (0.7, 0.09), (0.72, 0.04), (0.8, 0.04)],
            d.segs.min(10),
            if k == 0 { rgb(190, 90, 30) } else { rgb(70, 110, 130) },
        );
    }
}

/// The bar: a small dark door with a round glowing window under a caged
/// lamp, a neon cat, an arrow and a moon.
fn bar_door(p: &mut Parts, d: Detail) {
    let x = -3.7f32;
    let tile = rgb(30, 34, 44);
    for s in [-1.0f32, 1.0] {
        p.metal.cuboid(vec3(x + s * 0.64, 1.3, -HZ + 0.07), vec3(0.2, 2.6, 0.14), 0.0, tile, 1.0);
    }
    p.metal.cuboid(vec3(x, 2.5, -HZ + 0.07), vec3(1.48, 0.26, 0.14), 0.0, tile, 1.0);
    p.plain.cuboid(vec3(x, 0.05, -HZ + 0.2), vec3(1.4, 0.1, 0.4), 0.0, rgb(70, 70, 76), 1.0);
    pic(&mut p.screens, vec3(x, 1.22, -HZ + 0.03), Vec3::Z, (1.08, 2.24), DOOR);
    p.glare(vec3(x, 1.75, -HZ + 0.05), Vec3::Z, [1.0, 0.62, 0.22], 0.5, 0.8);
    // The caged lamp over the door.
    let lamp = vec3(x, 2.84, -HZ + 0.2);
    rod(&mut p.metal, vec3(x, 2.9, -HZ), lamp + Vec3::Y * 0.06, 0.012, 5, DARK);
    ball(&mut p.glow, lamp, vec3(0.06, 0.08, 0.06), 8, rgb(255, 214, 150));
    if d.medium {
        for k in 0..4 {
            let a = k as f32 * PI / 4.0;
            ring(&mut p.metal, lamp, (vec3(a.cos(), 0.0, a.sin()), Vec3::Y), 0.085, 0.004, DARK);
        }
    }
    p.halos.push((lamp, 0.3, Color::new(1.0, 0.8, 0.5, 0.3)));
    // The cat: a round head, two ears, slanted eyes, whiskers.
    let c = vec3(x, 3.75, -HZ);
    backing(p, c, Vec3::Z, 1.3, 1.2);
    let b = Board::new(c - Vec3::Y * 0.08, Vec3::Z, 1.0);
    b.arc(&mut p.glow, (0.0, 0.0), 0.36, (0.0, TAU), GREEN);
    for s in [-1.0f32, 1.0] {
        b.stroke(&mut p.glow, &[(s * 0.33, 0.16), (s * 0.36, 0.56), (s * 0.12, 0.35)], GREEN);
        b.stroke(&mut p.glow, &[(s * 0.2, 0.04), (s * 0.08, 0.1)], YELLOW);
        b.stroke(&mut p.glow, &[(s * 0.1, -0.1), (s * 0.52, -0.04)], PINK);
        b.stroke(&mut p.glow, &[(s * 0.1, -0.15), (s * 0.5, -0.24)], PINK);
    }
    b.stroke(&mut p.glow, &[(-0.04, -0.06), (0.04, -0.06), (0.0, -0.12), (-0.04, -0.06)], PINK);
    p.glare(c, Vec3::Z, GREEN, 0.6, 1.1);
    // The arrow that points at the door, and a crescent moon.
    let c = vec3(x + 1.25, 2.2, -HZ);
    backing(p, c, Vec3::Z, 0.9, 0.5);
    let b = Board::new(c, Vec3::Z, 1.0);
    b.stroke(&mut p.glow, &[(0.34, 0.0), (-0.3, 0.0)], PINK);
    b.stroke(&mut p.glow, &[(-0.12, 0.16), (-0.32, 0.0), (-0.12, -0.16)], PINK);
    p.glare(c, Vec3::Z, PINK, 0.4, 0.7);
    let c = vec3(x - 1.05, 3.1, -HZ);
    let b = Board::new(c, Vec3::Z, 1.0);
    b.arc(&mut p.glow, (0.0, 0.0), 0.24, (0.9, TAU - 0.9), YELLOW);
    b.arc(&mut p.glow, (0.17, 0.0), 0.2, (1.25, TAU - 1.25), YELLOW);
    p.halos.push((c, 0.4, Color::new(1.0, 0.82, 0.2, 0.2)));
    // Posters pasted on the wall between the stall and the door.
    pic(&mut p.painted, vec3(2.36, 1.5, -HZ + 0.012), Vec3::Z, (1.1, 0.55), POSTERS);
    // A paper umbrella left open against the wall to dry.
    let first = (p.plain.len(), p.metal.len());
    let hub = vec3(-2.75, 0.5, -3.5);
    let ribs = if d.high { 16 } else { 10 };
    p.plain.lathe(
        hub - Vec3::Y * 0.2,
        &[(0.0, 0.46), (0.012, 0.44), (0.1, 0.3), (0.16, 0.1), (0.17, 0.0)],
        ribs,
        rgb(196, 120, 50),
    );
    for v in &mut p.plain.vertices[first.0..] {
        // A dark band round its edge.
        let r = vec2(v.position.x - hub.x, v.position.z - hub.z).length();
        if r > 0.4 {
            v.color = [70, 24, 18, 255];
        }
    }
    rod(&mut p.metal, hub + Vec3::Y * 0.02, hub - Vec3::Y * 0.6, 0.011, 5, rgb(60, 40, 26));
    for (mb, start) in [(&mut p.plain, first.0), (&mut p.metal, first.1)] {
        turn(mb, start, hub, Quat::from_rotation_x(1.05) * Quat::from_rotation_z(-0.25));
    }
}

/// Two vending machines glowing side by side, and a bin.
fn vending(p: &mut Parts, d: Detail) {
    for (k, (x, body, front)) in
        [(3.35f32, rgb(30, 110, 120), VENDING_A), (4.15, rgb(150, 34, 40), VENDING_B)]
            .into_iter()
            .enumerate()
    {
        p.metal.cuboid(vec3(x, 0.94, -3.65), vec3(0.76, 1.82, 0.68), 0.0, body, 1.0);
        p.plain.cuboid(vec3(x, 0.03, -3.65), vec3(0.7, 0.06, 0.6), 0.0, DARK, 1.0);
        pic(&mut p.screens, vec3(x, 0.98, -3.305), Vec3::Z, (0.7, 1.7), front);
        p.metal.cuboid(vec3(x, 1.88, -3.6), vec3(0.8, 0.05, 0.8), 0.0, tone(body, 0.7), 1.0);
        let c = if k == 0 { [0.6, 0.9, 1.0] } else { [1.0, 0.85, 0.6] };
        p.glare(vec3(x, 1.25, -3.3), Vec3::Z, c, 0.5, 0.7);
    }
    // A bin of wire mesh with a bag in it.
    let at = vec3(4.98, 0.0, -3.5);
    p.metal.lathe(
        at,
        &[(0.0, 0.2), (0.7, 0.25), (0.72, 0.27), (0.74, 0.25)],
        d.segs.min(10),
        rgb(50, 70, 60),
    );
    p.plain.disc(at + Vec3::Y * 0.66, 0.235, 10, rgb(20, 20, 24));
}

/// The end of the square at -X: a market's wide lit window over green
/// tiles, under a canopy and a great neon fish.
fn market(p: &mut Parts, d: Detail) {
    let x = -HX;
    p.metal.cuboid(vec3(x + 0.03, 0.45, 0.0), vec3(0.06, 0.9, 4.6), 0.0, rgb(24, 90, 84), 1.0);
    p.metal.cuboid(vec3(x + 0.05, 0.92, 0.0), vec3(0.1, 0.05, 4.7), 0.0, rgb(200, 200, 190), 1.0);
    pic(&mut p.screens, vec3(x + 0.03, 1.72, 0.0), Vec3::X, (3.3, 1.5), SHOP);
    for s in [-1.0f32, 1.0] {
        p.metal.cuboid(vec3(x + 0.05, 1.72, s * 1.7), vec3(0.1, 1.6, 0.1), 0.0, DARK, 1.0);
    }
    p.glare(vec3(x + 0.1, 1.7, 0.0), Vec3::X, [1.0, 0.76, 0.4], 1.0, 2.6);
    // The canopy, with a row of bulbs under its edge.
    p.metal.cuboid(vec3(x + 0.3, 2.66, 0.0), vec3(0.6, 0.16, 4.5), 0.0, rgb(44, 40, 52), 1.0);
    let bulbs = if d.medium { 9 } else { 5 };
    for k in 0..bulbs {
        let z = -2.0 + 4.0 * k as f32 / (bulbs - 1) as f32;
        ball(&mut p.glow, vec3(x + 0.55, 2.55, z), Vec3::splat(0.03), 6, rgb(255, 226, 160));
    }
    // The fish: a long body, a forked tail, an eye, bubbles.
    let c = vec3(x, 3.5, 0.1);
    backing(p, c, Vec3::X, 2.9, 1.3);
    let b = Board::new(c, Vec3::X, 1.0);
    let n = 9;
    for s in [-1.0f32, 1.0] {
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                (-1.05 + 1.5 * t, s * 0.36 * (t * PI).sin().powf(0.8))
            })
            .collect();
        b.stroke(&mut p.glow, &pts, CYAN);
    }
    b.stroke(
        &mut p.glow,
        &[(0.45, 0.0), (0.95, 0.36), (0.8, 0.0), (0.95, -0.36), (0.45, 0.0)],
        CYAN,
    );
    b.arc(&mut p.glow, (-0.7, 0.08), 0.07, (0.0, TAU), PINK);
    b.arc(&mut p.glow, (-0.28, 0.0), 0.22, (-1.1, 1.1), PINK);
    b.arc(&mut p.glow, (-1.22, 0.3), 0.06, (0.0, TAU), YELLOW);
    b.arc(&mut p.glow, (-1.3, 0.5), 0.09, (0.0, TAU), YELLOW);
    p.glare(c, Vec3::X, CYAN, 0.8, 2.2);
    // Crates of empties stacked by the window.
    for (k, (z, y)) in
        [(2.7f32, 0.0f32), (2.72, 0.32), (3.3, 0.0), (2.68, 0.64)].into_iter().enumerate()
    {
        crate_box(
            p,
            vec3(x + 0.34, y, z),
            0.1 * k as f32,
            [rgb(190, 150, 40), rgb(40, 100, 170), rgb(170, 50, 40)][k % 3],
            d,
        );
    }
}

/// A plastic crate standing at `at`, turned by `yaw`.
fn crate_box(p: &mut Parts, at: Vec3, yaw: f32, color: Color, d: Detail) {
    let c = at + Vec3::Y * 0.16;
    p.plain.cuboid(c, vec3(0.5, 0.3, 0.36), yaw, color, 1.0);
    p.plain.cuboid(c + Vec3::Y * 0.152, vec3(0.44, 0.004, 0.3), yaw, tone(color, 0.3), 1.0);
    if d.high {
        let q = Quat::from_rotation_y(yaw);
        for s in [-1.0f32, 1.0] {
            let n = q * Vec3::Z * s;
            p.plain.cuboid(
                c + n * 0.182 + Vec3::Y * 0.06,
                vec3(0.2, 0.06, 0.006),
                yaw,
                tone(color, 0.35),
                1.0,
            );
        }
    }
}

/// The front wall: a stack of balconies with laundry and air conditioners
/// over a steel door, a shop behind a painted shutter under neon shapes,
/// and a mural with a sign of stacked marks standing out from it.
fn front(p: &mut Parts, w: &Wall, d: Detail) {
    let z = HZ;
    let n = -Vec3::Z;
    // The steel door, its little roof and the meters beside it.
    p.metal.cuboid(vec3(4.4, 1.03, z - 0.03), vec3(0.92, 2.06, 0.06), 0.0, rgb(40, 74, 66), 1.0);
    for y in [0.55f32, 1.5] {
        p.metal.cuboid(vec3(4.4, y, z - 0.065), vec3(0.7, 0.7, 0.012), 0.0, rgb(34, 62, 56), 1.0);
    }
    ball(&mut p.metal, vec3(4.08, 1.05, z - 0.09), Vec3::splat(0.03), 8, STEEL);
    p.plaster.cuboid(vec3(4.4, 2.24, z - 0.25), vec3(1.2, 0.08, 0.5), 0.0, rgb(150, 150, 160), 0.5);
    p.metal.cuboid(vec3(3.2, 1.35, z - 0.09), vec3(0.62, 0.8, 0.18), 0.0, rgb(120, 124, 130), 1.0);
    if d.medium {
        for k in 0..2 {
            let c = vec3(3.05 + 0.3 * k as f32, 1.45, z - 0.185);
            disc_facing(&mut p.plain, c, n, 0.09, 12, rgb(214, 214, 206));
            rod(&mut p.metal, vec3(c.x, 1.75, z - 0.05), vec3(c.x, BASE, z - 0.05), 0.014, 4, DARK);
        }
    }
    // A wall lamp over the door.
    ball(&mut p.glow, vec3(4.4, 2.5, z - 0.12), vec3(0.09, 0.06, 0.07), 8, rgb(210, 236, 255));
    p.glare(vec3(4.4, 2.45, z - 0.12), n, [0.6, 0.8, 1.0], 0.4, 0.0);
    // The balconies: a slab, a railing of bars, washing on a line.
    for (k, y) in [BASE + 0.05, 6.5].into_iter().enumerate() {
        let (x0, x1) = (2.7f32, 5.2f32);
        p.plaster.cuboid(
            vec3((x0 + x1) / 2.0, y, z - 0.42),
            vec3(x1 - x0, 0.14, 0.84),
            0.0,
            rgb(150, 150, 160),
            0.5,
        );
        let rail = rgb(26, 30, 36);
        for (a, b) in [
            (vec3(x0, y + 1.0, z - 0.8), vec3(x1, y + 1.0, z - 0.8)),
            (vec3(x0, y + 1.0, z - 0.8), vec3(x0, y + 1.0, z)),
            (vec3(x1, y + 1.0, z - 0.8), vec3(x1, y + 1.0, z)),
        ] {
            rod(&mut p.metal, a, b, 0.02, 4, rail);
        }
        let bars = if d.medium { 13 } else { 7 };
        for i in 0..bars {
            let x = x0 + (x1 - x0) * i as f32 / (bars - 1) as f32;
            rod(&mut p.metal, vec3(x, y, z - 0.8), vec3(x, y + 1.0, z - 0.8), 0.009, 3, rail);
        }
        // A lit window behind it.
        let lit = if k == 0 { [1.0, 0.78, 0.44] } else { [0.55, 0.8, 1.0] };
        p.glow.cuboid(
            vec3(3.9, y + 1.25, z - 0.012),
            vec3(1.5, 1.5, 0.02),
            0.0,
            Color::new(lit[0], lit[1], lit[2], 1.0),
            1.0,
        );
        p.metal.cuboid(vec3(3.9, y + 1.25, z - 0.03), vec3(0.05, 1.5, 0.03), 0.0, DARK, 1.0);
        p.metal.cuboid(vec3(3.9, y + 1.4, z - 0.03), vec3(1.5, 0.05, 0.03), 0.0, DARK, 1.0);
        p.lights.push(light(vec3(3.9, y + 1.3, z - 0.6), vec3(lit[0], lit[1], lit[2]), 0.5, false));
        if d.medium {
            // The washing.
            let line = y + 1.75;
            rod(
                &mut p.metal,
                vec3(x0, line, z - 0.72),
                vec3(x1, line, z - 0.72),
                0.004,
                3,
                rgb(200, 200, 200),
            );
            let cloths = [
                rgb(220, 220, 226),
                rgb(190, 60, 70),
                rgb(60, 110, 170),
                rgb(226, 190, 80),
                rgb(90, 150, 110),
            ];
            for i in 0..5 {
                let x = x0 + 0.3 + i as f32 * 0.46;
                let (wide, long) = (0.15 + 0.06 * rnd(i + k * 5, 1), 0.4 + 0.3 * rnd(i + k * 5, 2));
                let c = vec3(x, line - long / 2.0, z - 0.72);
                face(
                    &mut p.plain,
                    [
                        c + vec3(-wide, -long / 2.0, 0.0),
                        c + vec3(wide, -long / 2.0, 0.0),
                        c + vec3(wide * 0.9, long / 2.0, 0.0),
                        c + vec3(-wide * 0.9, long / 2.0, 0.0),
                    ],
                    n,
                    cloths[(i + k * 2) % 5],
                    1.0,
                );
            }
        }
    }
    // Air conditioners on brackets, each with its fan and its drip pipe.
    for (x, y) in [(2.62f32, 2.55f32), (5.0, 5.05), (2.0, 5.5), (-2.0, 5.3), (-1.1, 6.6)] {
        let c = vec3(x, y, z - 0.2);
        p.metal.cuboid(c, vec3(0.78, 0.52, 0.32), 0.0, rgb(170, 172, 168), 1.0);
        disc_facing(&mut p.plain, c + vec3(-0.12, 0.0, -0.162), n, 0.2, 12, rgb(30, 32, 36));
        ring(
            &mut p.metal,
            c + vec3(-0.12, 0.0, -0.165),
            (Vec3::X, Vec3::Y),
            0.2,
            0.012,
            rgb(120, 122, 120),
        );
        p.metal.cuboid(c - Vec3::Y * 0.3, vec3(0.7, 0.03, 0.36), 0.0, DARK, 1.0);
        if d.medium {
            rod(
                &mut p.metal,
                c + vec3(0.3, -0.26, 0.1),
                vec3(x + 0.3, y - 1.6, z - 0.03),
                0.01,
                3,
                rgb(190, 190, 180),
            );
        }
    }
    // The shuttered shop: a roller door painted all over, its box above.
    let sx = 0.4f32;
    pic(&mut p.painted, vec3(sx, 1.2, z - 0.03), n, (3.2, 2.4), SHUTTER);
    for s in [-1.0f32, 1.0] {
        p.metal.cuboid(
            vec3(sx + s * 1.68, 1.3, z - 0.06),
            vec3(0.16, 2.6, 0.12),
            0.0,
            rgb(60, 62, 70),
            1.0,
        );
    }
    p.metal.cuboid(vec3(sx, 2.56, z - 0.11), vec3(3.52, 0.34, 0.22), 0.0, rgb(74, 76, 84), 1.0);
    // The neon shapes above it: a ring, a triangle, a square.
    let c = vec3(sx, 3.95, z);
    backing(p, c, n, 2.5, 0.9);
    let b = Board::new(c, n, 1.0);
    b.arc(&mut p.glow, (-0.8, 0.0), 0.27, (0.0, TAU), YELLOW);
    b.stroke(&mut p.glow, &[(-0.3, -0.25), (0.3, -0.25), (0.0, 0.29), (-0.3, -0.25)], GREEN);
    b.stroke(
        &mut p.glow,
        &[(0.54, -0.26), (1.06, -0.26), (1.06, 0.26), (0.54, 0.26), (0.54, -0.26)],
        CYAN,
    );
    p.glare(c - Vec3::X * 0.5, n, YELLOW, 0.5, 1.0);
    p.glare(c + Vec3::X * 0.6, n, CYAN, 0.5, 1.0);
    // The mural, and the pipes that cross it.
    pic(&mut p.painted, vec3(-2.75, 1.82, z - 0.012), n, (1.6, 3.1), MURAL);
    wbox(&mut p.metal, w, (9.3, 9.36), (0.0, BASE), (0.03, 0.09), rgb(96, 60, 40));
    // The sign of stacked marks, standing out from the wall on brackets.
    let blade = vec3(-4.35, 4.3, z - 0.62);
    p.metal.cuboid(blade, vec3(0.1, 2.9, 0.7), 0.0, rgb(22, 22, 28), 1.0);
    for y in [-1.3f32, 1.3] {
        rod(&mut p.metal, blade + vec3(0.0, y, 0.3), vec3(blade.x, blade.y + y, z), 0.015, 4, DARK);
    }
    for (side, col) in [(Vec3::X, PINK), (-Vec3::X, PINK)] {
        let b = Board::new(blade + side * 0.05, side, 1.0);
        for k in 0..4 {
            b.glyph(
                &mut p.glow,
                k + if side.x > 0.0 { 0 } else { 2 },
                (-0.22, 0.72 - 0.66 * k as f32),
                0.44,
                col,
            );
        }
    }
    p.glare(blade + Vec3::X * 0.1, Vec3::X, PINK, 0.55, 0.0);
    p.glare(blade - Vec3::X * 0.1, -Vec3::X, PINK, 0.4, 0.0);
    p.glare(vec3(blade.x, 2.4, blade.z), n, PINK, 0.3, 1.2);
    // Two wheeled bins under it.
    for (k, x) in [-4.92f32, -4.24].into_iter().enumerate() {
        let c = vec3(x, 0.0, z - 0.4);
        let color = if k == 0 { rgb(34, 84, 60) } else { rgb(40, 56, 100) };
        p.metal.cuboid(c + Vec3::Y * 0.55, vec3(0.58, 0.9, 0.62), 0.0, color, 1.0);
        let first = p.metal.len();
        p.metal.cuboid(
            c + vec3(0.0, 1.03, 0.0),
            vec3(0.62, 0.06, 0.68),
            0.0,
            tone(color, 0.8),
            1.0,
        );
        turn(&mut p.metal, first, c + vec3(0.0, 1.0, 0.31), Quat::from_rotation_x(0.12 * k as f32));
        for s in [-1.0f32, 1.0] {
            let hub = c + vec3(s * 0.26, 0.1, 0.24);
            sweep(
                &mut p.plain,
                &[hub - Vec3::X * 0.025, hub + Vec3::X * 0.025],
                &[0.1, 0.1],
                8,
                DARK,
            );
        }
    }
    // A cat on the little roof over the door, watching the table.
    if d.medium {
        cat(p, vec3(4.1, 2.28, z - 0.3));
    }
}

/// A cat sitting: a dark shape with two bright eyes.
fn cat(p: &mut Parts, at: Vec3) {
    let fur = rgb(34, 32, 38);
    ball(&mut p.plain, at + Vec3::Y * 0.13, vec3(0.1, 0.14, 0.13), 8, fur);
    ball(&mut p.plain, at + vec3(0.0, 0.2, -0.05), vec3(0.085, 0.13, 0.09), 8, fur);
    let head = at + vec3(0.0, 0.37, -0.09);
    ball(&mut p.plain, head, vec3(0.075, 0.07, 0.07), 8, fur);
    for s in [-1.0f32, 1.0] {
        sweep(
            &mut p.plain,
            &[head + vec3(s * 0.045, 0.04, 0.0), head + vec3(s * 0.055, 0.12, 0.0)],
            &[0.028, 0.0],
            4,
            fur,
        );
        ball(
            &mut p.glow,
            head + vec3(s * 0.03, 0.01, -0.066),
            vec3(0.012, 0.014, 0.006),
            6,
            rgb(220, 255, 120),
        );
    }
    sweep(
        &mut p.plain,
        &[
            at + vec3(0.05, 0.04, 0.1),
            at + vec3(0.2, 0.03, 0.08),
            at + vec3(0.3, 0.02, -0.04),
            at + vec3(0.32, -0.08, -0.12),
        ],
        &[0.025, 0.022, 0.02, 0.012],
        5,
        fur,
    );
}

/// The alley that leads away at +X: its walls and wet ground, lanterns
/// strung across it, a covered bridge, and the street it comes out on.
fn side_alley(p: &mut Parts, street: &mut MeshBuilder, d: Detail) {
    let (x0, x1) = (HX, HX + RUN);
    let steps = if d.high { 9 } else { 4 };
    p.ground.grid(
        vec3(x0, 0.0, GAP),
        vec3(RUN, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * GAP),
        steps,
        2,
        WHITE,
        0.5,
    );
    for v in &mut p.ground.vertices {
        v.uv = vec2(v.position.x, v.position.z) * 0.5;
    }
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let w = Wall {
            start: vec3(if s < 0.0 { x0 } else { x1 }, 0.0, s * GAP),
            along: Vec3::X * -s,
            length: RUN,
            inward: Vec3::Z * -s,
        };
        let color =
            if k == 0 { Color::new(0.6, 0.56, 0.7, 1.0) } else { Color::new(0.5, 0.56, 0.66, 1.0) };
        band(&mut p.plaster, &w, 0.0, RUN, 0.0, BASE, 1.0, color, 0.5);
        wbox(
            &mut p.plaster,
            &w,
            (0.0, RUN),
            (BASE - 0.16, BASE + 0.06),
            (0.0, 0.1),
            tone(color, 0.75),
        );
        let first = p.upper.len();
        band(&mut p.upper, &w, 0.0, RUN, BASE, TOP, 3.3, tone(color, 1.2), 1.0 / 6.0);
        for v in &mut p.upper.vertices[first..] {
            v.uv = vec2(v.uv.x * 0.5 + 0.4 * k as f32, v.uv.y + 0.5 * k as f32);
        }
        // Small signs and doors of light down its length.
        let signs =
            [(1.4f32, 2.3f32, PINK), (3.3, 1.9, CYAN), (5.4, 2.5, YELLOW), (7.2, 2.0, GREEN)];
        for (i, &(along, y, _)) in signs.iter().enumerate() {
            let at = vec3(x0 + along + 0.8 * k as f32, y, s * (GAP - 0.03));
            let c = signs[(i + k) % 4].2.map(|v| (v * 0.8 + 0.2).min(1.0));
            p.glow.cuboid(at, vec3(0.5, 0.26, 0.04), 0.0, Color::new(c[0], c[1], c[2], 1.0), 1.0);
            if i < 2 {
                p.lights.push(light(at - Vec3::Z * s * 0.5, vec3(c[0], c[1], c[2]), 0.45, false));
            }
        }
    }
    // Lanterns strung across it, smaller and smaller.
    for k in 0..4 {
        let x = x0 + 1.2 + k as f32 * 2.0;
        let y = 3.0 + 0.12 * k as f32;
        cable(&mut p.plain, vec3(x, y + 0.2, -GAP), vec3(x, y + 0.2, GAP), 0.18, 0.006, DARK);
        for z in [-0.5f32, 0.5] {
            lantern(p, vec3(x, y + 0.06, z), 0.12, LANTERN, d);
        }
        if k < 2 {
            p.lights.push(light(
                vec3(x, y - 0.3, 0.0),
                vec3(LANTERN[0], LANTERN[1], LANTERN[2]),
                0.7,
                false,
            ));
        }
        p.halos.push((vec3(x, y - 0.1, 0.0), 0.7, Color::new(1.0, 0.4, 0.2, 0.16)));
    }
    // A covered bridge between the buildings, its windows lit.
    let bridge = vec3(x0 + 4.6, 5.5, 0.0);
    p.metal.cuboid(bridge, vec3(1.5, 1.9, 2.0 * GAP), 0.0, rgb(40, 42, 54), 1.0);
    p.glow.cuboid(
        bridge + vec3(-0.76, 0.15, 0.0),
        vec3(0.02, 0.8, 2.0 * GAP - 0.5),
        0.0,
        rgb(140, 220, 235),
        1.0,
    );
    for z in [-0.45f32, 0.45] {
        p.metal.cuboid(bridge + vec3(-0.78, 0.15, z), vec3(0.03, 0.8, 0.05), 0.0, DARK, 1.0);
    }
    // The sky over it.
    street.quad(
        [vec3(x0, TOP, GAP), vec3(x1, TOP, GAP), vec3(x1, TOP, -GAP), vec3(x0, TOP, -GAP)],
        [vec2(0.5, 0.02); 4],
        Color::new(0.5, 0.3, 0.45, 1.0),
    );
    // The street beyond, and the ground's shine under it.
    street.quad(
        [vec3(x1, 0.0, GAP), vec3(x1, 0.0, -GAP), vec3(x1, TOP, -GAP), vec3(x1, TOP, GAP)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );
    p.streaks.quad(
        [
            vec3(x1, 0.008, -0.9),
            vec3(x1, 0.008, 0.9),
            vec3(x0 - 0.6, 0.008, 0.7),
            vec3(x0 - 0.6, 0.008, -0.7),
        ],
        [vec2(0.0, 0.5), vec2(1.0, 0.5), vec2(1.0, 1.0), vec2(0.0, 1.0)],
        Color::new(1.0, 0.4, 0.5, 0.3),
    );
    // Bollards across its mouth.
    for z in [-0.82f32, 0.0, 0.82] {
        let at = vec3(HX - 0.75, 0.0, z);
        p.metal.lathe(
            at,
            &[(0.0, 0.08), (0.78, 0.07), (0.82, 0.05), (0.84, 0.0)],
            d.segs.min(10),
            rgb(50, 52, 58),
        );
        p.glow.lathe(
            at + Vec3::Y * 0.6,
            &[(0.0, 0.074), (0.07, 0.073)],
            d.segs.min(10),
            rgb(230, 200, 60),
        );
    }
    // On the corner at its left: a sign of marks flat on the wall, and
    // crates. At its right: posters, and a bicycle against the wall.
    let c = vec3(HX, 2.6, -2.75);
    backing(p, c, -Vec3::X, 0.7, 2.1);
    let b = Board::new(c, -Vec3::X, 1.0);
    for k in 0..3 {
        b.glyph(&mut p.glow, k + 3, (-0.22, 0.48 - 0.68 * k as f32), 0.44, CYAN);
    }
    p.glare(c, -Vec3::X, CYAN, 0.6, 0.9);
    for (k, (z, y)) in [(-2.2f32, 0.0f32), (-2.15, 0.32), (-1.72, 0.0)].into_iter().enumerate() {
        crate_box(
            p,
            vec3(HX - 0.3, y, z),
            PI / 2.0 + 0.12 * k as f32,
            [rgb(60, 120, 80), rgb(190, 150, 40), rgb(170, 50, 40)][k],
            d,
        );
    }
    pic(&mut p.painted, vec3(HX - 0.012, 1.6, 2.7), -Vec3::X, (1.5, 0.75), POSTERS);
    bicycle(p, vec3(HX - 0.32, 0.0, 2.65), d);
}

/// A bicycle leaning against the +X wall.
fn bicycle(p: &mut Parts, at: Vec3, d: Detail) {
    let first = (p.metal.len(), p.plain.len());
    let frame = rgb(200, 60, 50);
    let (r, half) = (0.33f32, 0.52f32);
    let (back, fore) = (at + vec3(0.0, r, -half), at + vec3(0.0, r, half));
    for hub in [back, fore] {
        ring(&mut p.plain, hub, (Vec3::Z, Vec3::Y), r, 0.018, rgb(20, 20, 22));
        if d.medium {
            for k in 0..6 {
                let a = k as f32 * PI / 6.0;
                let spoke = (Vec3::Z * a.cos() + Vec3::Y * a.sin()) * (r - 0.015);
                rod(&mut p.metal, hub - spoke, hub + spoke, 0.003, 3, STEEL);
            }
        }
    }
    let seat = back + vec3(0.0, 0.52, 0.2);
    let crank = at + vec3(0.0, r - 0.04, -0.05);
    let head = fore + vec3(0.0, 0.55, -0.16);
    for (a, b) in [
        (back, crank),
        (back, seat),
        (crank, seat),
        (crank, head),
        (seat + vec3(0.0, -0.06, 0.02), head),
        (head, fore),
    ] {
        rod(&mut p.metal, a, b, 0.016, 5, frame);
    }
    rod(&mut p.metal, seat, seat + vec3(0.0, 0.12, -0.03), 0.012, 4, STEEL);
    ball(&mut p.plain, seat + vec3(0.0, 0.14, -0.03), vec3(0.06, 0.025, 0.13), 8, DARK);
    rod(&mut p.metal, head, head + vec3(0.0, 0.12, -0.02), 0.012, 4, STEEL);
    rod(
        &mut p.metal,
        head + vec3(-0.24, 0.12, -0.02),
        head + vec3(0.24, 0.12, -0.02),
        0.012,
        4,
        STEEL,
    );
    // A basket on the handlebars.
    p.plain.cuboid(head + vec3(0.0, 0.0, 0.2), vec3(0.34, 0.22, 0.24), 0.0, rgb(120, 90, 50), 1.0);
    let q = Quat::from_rotation_z(-0.2);
    turn(&mut p.metal, first.0, at, q);
    turn(&mut p.plain, first.1, at, q);
}

/// Things standing about the square: a delivery scooter, covers in the
/// ground, one of them steaming.
fn street_things(p: &mut Parts, d: Detail) {
    // The scooter, parked along the market's wall.
    let at = vec3(-4.72, 0.0, 2.3);
    let first = (p.metal.len(), p.plain.len(), p.glow.len());
    let paint = rgb(120, 200, 180);
    let (r, half) = (0.2f32, 0.6f32);
    for z in [-half, half] {
        let hub = at + vec3(0.0, r, z);
        sweep(
            &mut p.plain,
            &[hub - Vec3::X * 0.05, hub + Vec3::X * 0.05],
            &[r, r],
            d.segs,
            rgb(18, 18, 20),
        );
        for s in [-1.0f32, 1.0] {
            disc_facing(&mut p.metal, hub + Vec3::X * s * 0.051, Vec3::X * s, r * 0.55, 10, STEEL);
            disc_facing(
                &mut p.plain,
                hub + Vec3::X * s * 0.05,
                Vec3::X * s,
                r,
                d.segs,
                rgb(18, 18, 20),
            );
        }
    }
    // The floor board, the body under the seat, the leg shield.
    p.metal.cuboid(at + vec3(0.0, 0.26, 0.05), vec3(0.3, 0.07, 0.6), 0.0, paint, 1.0);
    ball(&mut p.metal, at + vec3(0.0, 0.46, -0.42), vec3(0.19, 0.24, 0.42), d.segs, paint);
    ball(
        &mut p.plain,
        at + vec3(0.0, 0.72, -0.36),
        vec3(0.15, 0.06, 0.34),
        d.segs,
        rgb(40, 30, 26),
    );
    obox(
        &mut p.metal,
        at + vec3(0.0, 0.58, 0.42),
        Vec3::X * 0.19,
        vec3(0.0, 0.34, 0.1),
        vec3(0.0, -0.01, 0.03),
        paint,
    );
    rod(&mut p.metal, at + vec3(0.0, 0.3, 0.56), at + vec3(0.0, 1.0, 0.36), 0.025, 6, STEEL);
    rod(&mut p.metal, at + vec3(-0.28, 1.0, 0.36), at + vec3(0.28, 1.0, 0.36), 0.016, 5, DARK);
    ball(&mut p.metal, at + vec3(0.0, 0.92, 0.42), vec3(0.1, 0.09, 0.08), 8, paint);
    disc_facing(&mut p.glow, at + vec3(0.0, 0.92, 0.501), Vec3::Z, 0.06, 10, rgb(255, 244, 200));
    ball(&mut p.metal, at + vec3(0.0, 0.42, 0.6), vec3(0.08, 0.06, 0.22), 8, paint);
    disc_facing(&mut p.glow, at + vec3(0.0, 0.5, -0.84), -Vec3::Z, 0.035, 8, rgb(255, 40, 30));
    // The delivery box behind the seat, with a band of its own colours.
    p.plain.cuboid(at + vec3(0.0, 0.98, -0.62), vec3(0.4, 0.4, 0.4), 0.0, rgb(226, 222, 210), 1.0);
    p.plain.cuboid(at + vec3(0.0, 0.98, -0.62), vec3(0.41, 0.1, 0.41), 0.0, rgb(230, 80, 60), 1.0);
    p.metal.cuboid(at + vec3(0.0, 0.76, -0.6), vec3(0.3, 0.03, 0.36), 0.0, DARK, 1.0);
    // Leaning on its stand.
    let q = Quat::from_rotation_z(0.14) * Quat::from_rotation_y(0.12);
    turn(&mut p.metal, first.0, at, q);
    turn(&mut p.plain, first.1, at, q);
    turn(&mut p.glow, first.2, at, q);

    // Covers in the ground, and the steam of the one over the hot pipes.
    for (k, c) in [vec3(3.75, 0.0, 1.9), vec3(-3.5, 0.0, -1.3)].into_iter().enumerate() {
        p.metal.lathe(
            c + Vec3::Y * 0.002,
            &[(0.0, 0.36), (0.006, 0.36), (0.006, 0.31), (0.003, 0.3), (0.003, 0.0)],
            d.segs + 4,
            rgb(52, 50, 48),
        );
        if d.medium {
            for i in -2..=2 {
                let z = i as f32 * 0.1;
                let half = (0.28f32 * 0.28 - z * z).sqrt();
                p.metal.cuboid(
                    c + vec3(0.0, 0.006, z),
                    vec3(2.0 * half, 0.004, 0.03),
                    0.0,
                    rgb(74, 72, 68),
                    1.0,
                );
            }
        }
        if k == 0 {
            steam(p, c + Vec3::Y * 0.02, 0.5, 1.7);
        }
    }
    // A drain along the foot of the front wall.
    p.metal.cuboid(vec3(0.4, 0.004, HZ - 0.5), vec3(4.0, 0.006, 0.16), 0.0, rgb(40, 40, 44), 1.0);
}

/// What hangs over the square, above the cameras: cables from wall to
/// wall, and a second sign high on the back wall.
fn overhead(p: &mut Parts, d: Detail) {
    if d.medium {
        let wire = rgb(14, 14, 18);
        for (a, b, sag) in [
            (vec3(-HX, 5.2, -2.4), vec3(HX, 6.0, 3.2), 0.7f32),
            (vec3(-HX, 6.4, 1.0), vec3(HX, 5.6, -3.0), 0.9),
            (vec3(-3.2, 7.2, -HZ), vec3(-1.4, 6.6, HZ), 0.6),
            (vec3(2.6, 6.2, -HZ), vec3(3.4, 7.4, HZ), 0.8),
            (vec3(-HX, 4.6, 2.9), vec3(-1.0, 4.9, HZ), 0.3),
            (vec3(1.2, 4.7, -HZ), vec3(HX, 4.4, -1.9), 0.4),
        ] {
            cable(&mut p.plain, a, b, sag, 0.012, wire);
        }
    }
    // A tall sign of marks high on the back wall, over the vending machines.
    let c = vec3(3.75, 4.7, -HZ);
    backing(p, c, Vec3::Z, 0.74, 2.2);
    let b = Board::new(c, Vec3::Z, 1.0);
    for k in 0..3 {
        b.glyph(&mut p.glow, k * 2 + 1, (-0.22, 0.5 - 0.7 * k as f32), 0.44, PINK);
    }
    p.glare(c, Vec3::Z, PINK, 0.7, 1.0);
    // Air conditioners and pipes on the other fronts.
    for (c, n) in [
        (vec3(-2.4, 4.9, -HZ + 0.2), Vec3::Z),
        (vec3(1.9, 5.6, -HZ + 0.2), Vec3::Z),
        (vec3(-HX + 0.2, 5.0, -2.2), Vec3::X),
        (vec3(-HX + 0.2, 6.2, 2.0), Vec3::X),
    ] {
        let side = Vec3::Y.cross(n);
        obox(&mut p.metal, c, side * 0.39, Vec3::Y * 0.26, n * 0.16, rgb(170, 172, 168));
        disc_facing(&mut p.plain, c + n * 0.162 - side * 0.12, n, 0.2, 12, rgb(30, 32, 36));
        obox(&mut p.metal, c - Vec3::Y * 0.3, side * 0.35, Vec3::Y * 0.015, n * 0.18, DARK);
    }
}

/// Sheets of rain before the walls and across the alley's mouth.
fn rain(mb: &mut MeshBuilder) {
    let color = Color::new(0.7, 0.8, 1.0, 0.5);
    let mut sheet = |a: Vec3, b: Vec3, shift: f32| {
        let len = (b - a).length();
        mb.quad(
            [a, b, b + Vec3::Y * 7.0, a + Vec3::Y * 7.0],
            [
                vec2(shift, 5.0),
                vec2(shift + len / 1.4, 5.0),
                vec2(shift + len / 1.4, 0.0),
                vec2(shift, 0.0),
            ],
            color,
        );
    };
    sheet(vec3(-HX, 0.0, -3.7), vec3(HX, 0.0, -3.7), 0.0);
    sheet(vec3(-HX, 0.0, 3.72), vec3(HX, 0.0, 3.72), 0.37);
    sheet(vec3(-5.2, 0.0, -HZ), vec3(-5.2, 0.0, HZ), 0.61);
    sheet(vec3(5.22, 0.0, -HZ), vec3(5.22, 0.0, HZ), 0.83);
    sheet(vec3(HX + 2.0, 0.0, -GAP), vec3(HX + 2.0, 0.0, GAP), 0.2);
    sheet(vec3(HX + 5.0, 0.0, -GAP), vec3(HX + 5.0, 0.0, GAP), 0.5);
}

/// The lamp over the table: three round paper lanterns on a cable strung
/// across the square, with small bulbs between them.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High { 20 } else { 10 };
    let mut dark = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let r = 0.17f32;
    let tall = r * 0.92;
    // The cable, sagging from the walls to just over the lanterns.
    let low = LAMP_Y + 2.0 * tall + 0.2;
    let line = |x: f32| low + 2.3 * (x / HX).powi(2);
    let n = 24;
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let x = -HX + 2.0 * HX * k as f32 / n as f32;
            vec3(x, line(x), 0.0)
        })
        .collect();
    sweep(&mut dark, &pts, &vec![0.008; pts.len()], 5, rgb(16, 16, 20));
    for x in lamp_xs(reach) {
        let mid = vec3(x, LAMP_Y + tall, 0.0);
        let first = glow.len();
        ball(&mut glow, mid, vec3(r, tall, r), segs, WHITE);
        // Warm white paper on fine ribs, brightest low down where the bulb
        // shows through.
        for (k, v) in glow.vertices[first..].iter_mut().enumerate() {
            let h = (v.position.y - mid.y) / tall;
            let rib = if (k / (segs as usize + 1)).is_multiple_of(2) { 1.0 } else { 0.9 };
            let k = (0.86 - 0.16 * h) * rib;
            v.color = [(255.0 * k) as u8, (240.0 * k) as u8, (205.0 * k) as u8, 255];
        }
        for s in [-1.0f32, 1.0] {
            let cap = mid + Vec3::Y * s * tall * 0.97;
            dark.lathe(
                cap - Vec3::Y * 0.015,
                &[(0.0, r * 0.4), (0.03, r * 0.4)],
                12,
                rgb(24, 18, 14),
            );
        }
        // The open bottom shows the bulb.
        glow.disc(mid - Vec3::Y * (tall * 0.97 + 0.016), r * 0.36, 12, rgb(255, 250, 235));
        rod(&mut dark, mid + Vec3::Y * tall, vec3(x, line(x), 0.0), 0.005, 4, rgb(16, 16, 20));
        // A red tassel knot at the top.
        ball(&mut dark, mid + Vec3::Y * (tall + 0.05), Vec3::splat(0.022), 8, rgb(170, 34, 30));
    }
    // Small bulbs along the cable.
    let bulbs = if quality >= Quality::Medium { 14 } else { 8 };
    for k in 0..bulbs {
        let x = (k as f32 + 0.5) / bulbs as f32 * 2.0 * (reach + 1.5) - (reach + 1.5);
        if lamp_xs(reach).iter().any(|l| (l - x).abs() < 0.12) {
            continue;
        }
        let at = vec3(x, line(x) - 0.05, 0.0);
        rod(&mut dark, at + Vec3::Y * 0.05, at + Vec3::Y * 0.02, 0.006, 4, rgb(16, 16, 20));
        let c = [rgb(255, 214, 140), rgb(255, 150, 190), rgb(150, 230, 255)][k % 3];
        ball(&mut glow, at, vec3(0.022, 0.03, 0.022), 6, c);
    }
    kit.add(dark, None, Surface::lit(0.3, 30.0, 0.05, 0.1), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Wet paving: dark slabs laid in staggered rows, their joints full of
/// water, puddles where the ground dips. Tileable.
fn paving() -> Pixels {
    image(512, |u, v| {
        let row = (v * 4.0).floor();
        let fv = v * 4.0 - row;
        let x = u * 2.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let col = x.floor();
        let fu = x - col;
        let edge = (fu.min(1.0 - fu) / 2.0).min(fv.min(1.0 - fv) / 4.0);
        let joint = smooth(0.0, 0.006, edge);
        let slab = hash((col as i32).rem_euclid(2), row as i32, 7);
        let cloud = fbm(u * 4.0, v * 4.0, 4, 11, 4);
        let grit = fbm(u * 64.0, v * 64.0, 64, 13, 2);
        let k = 0.8 + 0.25 * slab + 0.3 * (cloud - 0.5) + 0.3 * (grit - 0.5);
        let stone = [0.2 * k, 0.21 * k, 0.25 * k];
        // Puddles: smooth, darker, with a paler rim where the water thins.
        let dip = fbm(u * 3.0 + 5.0, v * 3.0, 3, 19, 3);
        let pool = smooth(0.54, 0.6, dip);
        let rim = smooth(0.5, 0.56, dip) - pool;
        let mut c = mix(stone, [0.1, 0.115, 0.16], pool * 0.6);
        c = mix(c, [0.3, 0.33, 0.4], rim * 0.12);
        let wet = mix([0.05, 0.06, 0.09], c, joint);
        // Chips of something bright trodden into the joints.
        let speck = (hash((u * 256.0) as i32, (v * 256.0) as i32, 23) > 0.996) as u8 as f32;
        to8(mix(wet, [0.5, 0.52, 0.56], speck * 0.5))
    })
}

/// Stained plaster: pale, mottled, streaked by rain from above, with the
/// lines of old repairs. Tileable; the buildings tint it.
fn plaster() -> Pixels {
    image(512, |u, v| {
        let cloud = fbm(u * 5.0, v * 5.0, 5, 31, 4);
        let grain = fbm(u * 40.0, v * 40.0, 40, 37, 2);
        // Runs of dirt: narrow in u, long in v.
        let runs = fbm(u * 28.0, v * 2.0, 2, 41, 3);
        let streak = smooth(0.55, 0.8, runs) * 0.3;
        let mut k = 0.78 + 0.22 * (cloud - 0.5) + 0.1 * (grain - 0.5) - streak;
        // Courses of blocks showing through the render.
        let fv = (v * 8.0).fract();
        let row = (v * 8.0).floor();
        let fu = (u * 4.0 + 0.5 * (row as i32 % 2) as f32).fract();
        let line = smooth(0.03, 0.0, fv.min(1.0 - fv)).max(smooth(0.012, 0.0, fu.min(1.0 - fu)));
        k -= 0.07 * line;
        // A patch of newer render, a crack.
        let patch = smooth(0.62, 0.66, fbm(u * 3.0 + 9.0, v * 3.0, 3, 43, 2));
        k += 0.08 * patch;
        let crack = (v - 0.3 - 0.1 * noise(u * 9.0, 0.5, 9, 47)).abs();
        if crack < 0.0035 && u > 0.2 && u < 0.7 {
            k -= 0.25;
        }
        to8([k, k * 0.99, k * 0.97])
    })
}

/// What shows at a point of a building's front, `a` metres along it and
/// `h` up: the wall, or a window, dark or lit, with its curtains, blinds
/// and the things on its sill. `i`, `j`: which window, for its chances;
/// `grime`: the wall's stains there (0..1).
fn front_at(a: f32, h: f32, (i, j): (i32, i32), grime: f32, seed: u32) -> [f32; 3] {
    let (fa, fh) = ((a / 1.5).rem_euclid(1.0), (h / 3.0).rem_euclid(1.0));
    let k = 0.7 + 0.7 * grime;
    let mut c = [0.085 * k, 0.09 * k, 0.125 * k];
    if fh < 0.07 {
        // The edge of the floor's slab.
        c = [0.12 * k, 0.125 * k, 0.16 * k];
    }
    let pick = |n: u32| hash(i, j, seed + n);
    // Rain marks under the sill.
    if fh < 0.3 && (0.2..0.8).contains(&fa) {
        let run = ((fa * 23.0 + pick(9) * 6.0).sin() * 0.5 + 0.5) * smooth(0.0, 0.3, fh);
        c = mix(c, [0.03, 0.035, 0.05], run * 0.5);
    }
    // An air conditioner under some windows.
    if pick(6) < 0.3 && (0.56..0.8).contains(&fa) && (0.13..0.27).contains(&fh) {
        let (x, y) = ((fa - 0.64) / 0.07, (fh - 0.2) / 0.06);
        c = if x * x + y * y < 1.0 { [0.05, 0.05, 0.06] } else { [0.2, 0.21, 0.22] };
    }
    let (w0, w1, h0, h1) = (0.16, 0.84, 0.32, 0.82);
    if fa > w0 && fa < w1 && fh > h0 && fh < h1 {
        let (x, y) = ((fa - w0) / (w1 - w0), (fh - h0) / (h1 - h0));
        let frame = x.min(1.0 - x).min((y.min(1.0 - y)) * 0.75) < 0.035 || (x - 0.5).abs() < 0.02;
        if pick(1) < 0.42 {
            // Dark glass, with a little of the sky's glow in it.
            c = mix([0.025, 0.035, 0.06], [0.12, 0.08, 0.16], y * 0.5);
        } else {
            let lights = [
                [1.0, 0.72, 0.36],
                [0.9, 0.55, 0.26],
                [0.5, 0.78, 1.0],
                [1.0, 0.86, 0.6],
                [0.95, 0.36, 0.6],
                [0.66, 0.95, 0.74],
            ];
            let base = lights[(pick(2) * 6.0) as usize % 6];
            let level = 0.5 + 0.5 * pick(3);
            // Brighter near the lamp inside.
            let lamp = 1.0 - 0.35 * ((x - pick(4)).abs() + (1.0 - y) * 0.5);
            let mut l = level * lamp;
            if pick(5) < 0.45 {
                // A curtain drawn part of the way.
                let drawn = 0.25 + 0.4 * pick(7);
                if x < drawn {
                    l *= 0.5 + 0.12 * ((x * 60.0).sin());
                }
            } else if pick(5) < 0.7 {
                // Blinds.
                l *= 0.62 + 0.38 * (((y * 14.0).fract() > 0.35) as u8 as f32);
            }
            c = [base[0] * l, base[1] * l, base[2] * l];
            // Things on the sill: a pot, a bottle, somebody's head.
            let thing = (x - 0.2 - 0.6 * pick(8)).abs();
            let tall = 0.12 + 0.22 * pick(10);
            if y < tall && thing < 0.07 * (1.0 + (1.0 - y / tall)) * 0.6 {
                c = [c[0] * 0.18, c[1] * 0.18, c[2] * 0.18];
            }
        }
        if frame {
            c = [0.03, 0.03, 0.04];
        }
    }
    c
}

/// The upper floors of the buildings: eight windows by two floors, some
/// of them lit. Tileable (12 m by 6 m); it shines by itself.
fn windows() -> Pixels {
    image(512, |u, v| {
        let (a, h) = (u * 12.0, (1.0 - v) * 6.0);
        let grime = fbm(u * 8.0, v * 8.0, 8, 53, 4);
        let ij =
            (((a / 1.5).floor() as i32).rem_euclid(8), ((h / 3.0).floor() as i32).rem_euclid(2));
        to8(front_at(a, h, ij, grime, 61))
    })
}

/// The view straight up from the square: the buildings round it running
/// up to their roofs, higher towers behind them with red lights on top,
/// and low cloud lit pink and blue by the city.
fn sky_lid() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let (px, pz) = ((u - 0.5) * 2.0 * HX, (v - 0.5) * 2.0 * HZ);
        let eye = 1.6;
        let rise = TOP - eye;
        // Low cloud, lit from below.
        let cloud = fbm(u * 6.0 + 2.0, v * 3.0, 64, 71, 5);
        let hue = fbm(u * 3.0, v * 1.5 + 4.0, 64, 73, 3);
        let glow = mix([0.5, 0.1, 0.38], [0.08, 0.36, 0.5], smooth(0.35, 0.65, hue));
        let mut c = mix([0.035, 0.03, 0.075], glow, smooth(0.35, 0.8, cloud) * 0.75);
        // The towers: the ray from the eye through this point of the lid
        // meets the planes of their fronts at some height.
        for (layer, (far, seed)) in [(2.7f32, 83u32), (1.0, 89)].into_iter().enumerate() {
            let (dx, dz) = (HX * far, HZ * far);
            let (tx, tz) = (dx / px.abs().max(1e-3), dz / pz.abs().max(1e-3));
            let t = tx.min(tz);
            let h = eye + rise * t;
            // Which front, and how far along it.
            let (wall, along) = if tx < tz {
                (if px > 0.0 { 0 } else { 1 }, pz * t)
            } else {
                (if pz > 0.0 { 2 } else { 3 }, px * t)
            };
            let block = if layer == 0 { 7.0 } else { 3.7 };
            let lot = (along / block + 40.0).floor() as i32;
            let roof = if layer == 0 {
                45.0 + 75.0 * hash(lot, wall, seed)
            } else {
                15.0 + 19.0 * hash(lot, wall, seed)
            };
            // The alley's gap in the near fronts.
            let gap = layer == 1 && wall == 0 && along.abs() < GAP;
            if h > roof || gap {
                continue;
            }
            if layer == 0 {
                // Far towers: hazy, with rows of small windows.
                let (i, j) = ((along / 2.2).floor() as i32, (h / 3.4).floor() as i32);
                let lit = hash(i + wall * 31, j, seed + 1) > 0.72;
                let (fa, fh) = ((along / 2.2).rem_euclid(1.0), (h / 3.4).rem_euclid(1.0));
                let haze = smooth(120.0, 30.0, h);
                c = mix(c, [0.045, 0.04, 0.09], 0.55 + 0.4 * haze);
                if lit && (0.25..0.75).contains(&fa) && (0.3..0.7).contains(&fh) {
                    c = mix(c, [0.9, 0.75, 0.5], 0.5);
                }
                // A red light on the roof.
                let mid = ((along / block + 40.0).fract() - 0.5).abs() * block;
                if roof - h < 2.5 && mid < 1.2 {
                    c = [1.0, 0.16, 0.1];
                }
            } else {
                let grime = fbm(along * 0.3 + 9.0, h * 0.3, 64, 97, 3);
                let ij = ((along / 1.5).floor() as i32 + wall * 57, (h / 3.0).floor() as i32);
                c = front_at(along + 300.0, h, ij, grime, 61 + wall as u32);
                // A line of light along some roofs.
                if roof - h < 0.5 && hash(lot, wall, seed + 2) > 0.5 {
                    c = if hash(lot, wall, seed + 3) > 0.5 {
                        [1.0, 0.3, 0.65]
                    } else {
                        [0.3, 0.9, 1.0]
                    };
                }
            }
        }
        to8(c)
    })
}

/// The street the far alley comes out on: towers, signs and lanterns
/// drawing away under a glowing sky, and their shine on the wet road.
fn far_street() -> Pixels {
    image_wh(256, 512, |u, v| {
        let horizon = 0.8;
        // Below the horizon the road mirrors what is above it, darker.
        let (y, wet) = if v > horizon { (2.0 * horizon - v, true) } else { (v, false) };
        let depth = ((u - 0.5).abs() * 2.0).max((horizon - y) / horizon * 0.9);
        let sky = mix([0.42, 0.1, 0.36], [0.06, 0.05, 0.14], smooth(0.5, 0.0, y));
        let mut c = mix([0.6, 0.3, 0.5], sky, smooth(0.0, 0.5, depth));
        // The buildings each side, nearer and darker towards the edges.
        let side = (u - 0.5).abs() * 2.0;
        let lot = (side * 5.0).floor();
        let roof = 0.62 - 0.55 * hash(lot as i32, (u > 0.5) as i32, 101) * (0.3 + side);
        if side > 0.16 && y > roof.max(0.02) {
            let fog = smooth(1.0, 0.1, side);
            c = mix([0.035, 0.035, 0.07], [0.3, 0.16, 0.3], fog * 0.6);
            let (i, j) = ((side * 40.0).floor() as i32, (y * 60.0).floor() as i32);
            let (fa, fh) = ((side * 40.0).fract(), (y * 60.0).fract());
            if hash(i, j, 103) > 0.7 && fa > 0.25 && fa < 0.8 && fh > 0.3 && fh < 0.8 {
                let warm = hash(i, j, 105) > 0.4;
                c = mix(
                    c,
                    if warm { [1.0, 0.75, 0.4] } else { [0.5, 0.85, 1.0] },
                    0.75 - 0.5 * fog,
                );
            }
        }
        // Signs hanging over the street, and two rows of lanterns.
        for k in 0..9 {
            let s = 0.25 + 0.75 * hash(k, 1, 107);
            let (sx, sy) = (
                0.5 + (hash(k, 2, 107) - 0.5) * 1.1 * s,
                horizon - (0.12 + 0.55 * hash(k, 3, 107)) * s,
            );
            let (w, h) = (0.035 * s + 0.01, (0.03 + 0.07 * hash(k, 4, 107)) * s);
            let col = [PINK, CYAN, YELLOW, GREEN][k as usize % 4];
            let dx = ((u - sx).abs() / w).max((y - sy).abs() / h);
            c = mix(c, col, smooth(1.0, 0.8, dx));
            c = mix(c, col, smooth(3.0, 1.0, dx) * 0.22);
        }
        for k in 1..9 {
            let s = 1.0 / k as f32;
            for sx in [0.5 - 0.42 * s, 0.5 + 0.42 * s] {
                let dist =
                    (((u - sx) * 2.0).powi(2) + ((y - (horizon - 0.34 * s)) * 1.0).powi(2)).sqrt();
                c = mix(c, [1.0, 0.45, 0.2], smooth(0.03 * s + 0.004, 0.012 * s, dist));
                c = mix(c, [1.0, 0.4, 0.2], smooth(0.12 * s, 0.0, dist) * 0.3);
            }
        }
        if wet {
            let ripple = 0.8 + 0.2 * (v * 140.0 + (u * 30.0).sin()).sin();
            let k = 0.55 * ripple * smooth(1.0, horizon, v).max(0.25);
            c = [c[0] * k, c[1] * k, c[2] * k + 0.02];
        }
        to8(c)
    })
}

/// Rain: thin bright streaks of every length on nothing (see-through).
/// Tileable.
fn rain_streaks() -> Pixels {
    let size = 256usize;
    let mut rgba = vec![0u8; size * size * 4];
    for px in rgba.chunks_mut(4) {
        px.copy_from_slice(&[255, 255, 255, 0]);
    }
    for k in 0..150 {
        let x = (hash(k, 1, 211) * size as f32) as usize % size;
        let y0 = (hash(k, 2, 211) * size as f32) as usize;
        let long = 10 + (hash(k, 3, 211) * 34.0) as usize;
        let bright = 40.0 + 110.0 * hash(k, 4, 211);
        for i in 0..long {
            let y = (y0 + i) % size;
            let fade = (i as f32 / long as f32 * PI).sin();
            let a = &mut rgba[(y * size + x) * 4 + 3];
            *a = (*a).max((bright * fade) as u8);
        }
    }
    Pixels { width: size as u16, height: size as u16, rgba }
}

/// The atlas of pictures: the painted shutter, two vending machines' fronts
/// and the stall's menu on top; the bar's door, the market's window, a wall
/// of posters and the mural under them (see the `Rect`s by their names).
fn atlas() -> Pixels {
    image_wh_smooth(512, 512, |u, v| {
        let c = if v < 0.375 && u < 0.5 {
            shutter(u * 2.0, v / 0.375)
        } else if v < 0.5 && u < 0.5 {
            menu(u * 2.0, (v - 0.375) / 0.125)
        } else if v < 0.5 {
            let k = (u >= 0.75) as u32;
            machine((u - 0.5 - 0.25 * k as f32) * 4.0, v * 2.0, k)
        } else if u < 0.25 {
            door(u * 4.0, (v - 0.5) * 2.0)
        } else if u >= 0.75 {
            mural((u - 0.75) * 4.0, (v - 0.5) * 2.0)
        } else if v < 0.75 {
            shop_window((u - 0.25) * 2.0, (v - 0.5) * 4.0)
        } else {
            posters((u - 0.25) * 2.0, (v - 0.75) * 4.0)
        };
        to8(c)
    })
}

/// A roller shutter of steel slats, painted over with big bright shapes.
fn shutter(u: f32, v: f32) -> [f32; 3] {
    let slat = (v * 26.0).fract();
    let shade = 0.72 + 0.28 * (slat * PI).sin() - 0.25 * smooth(0.9, 1.0, slat);
    let mut c = [0.33, 0.35, 0.39];
    let (x, y) = (u * 4.0 / 3.0, v);
    let paint = fbm(u * 7.0, v * 7.0, 64, 121, 3);
    // A big sun with a ring, a band of zigzags, drops, a field of dots.
    let sun = ((x - 0.42).powi(2) + (y - 0.52).powi(2)).sqrt();
    if y > 0.18 {
        c = mix(c, [0.12, 0.2, 0.5], smooth(0.3, 0.45, paint + 0.4 * y));
    }
    let wave = (y - 0.72 - 0.07 * (x * 9.0).sin() - 0.05 * (x * 23.0).sin()).abs();
    if wave < 0.06 {
        c = [0.1, 0.8, 0.85];
    } else if wave < 0.075 {
        c = [0.95, 0.95, 0.9];
    }
    if sun < 0.2 {
        c = [1.0, 0.3, 0.55];
    } else if (0.24..0.275).contains(&sun) {
        c = [1.0, 0.82, 0.2];
    }
    let zig = ((x * 5.0).fract() - 0.5).abs() * 0.24;
    if x > 0.72 && (y - 0.32 - zig).abs() < 0.03 {
        c = [1.0, 0.82, 0.2];
    }
    if x > 0.72 && (y - 0.46 - zig).abs() < 0.03 {
        c = [0.4, 1.0, 0.5];
    }
    let (gx, gy) = ((x * 12.0).fract() - 0.5, (y * 9.0).fract() - 0.5);
    if x > 0.75 && y > 0.6 && gx * gx + gy * gy < 0.07 {
        c = [0.95, 0.95, 0.9];
    }
    // Runs of paint under the sun.
    for k in 0..5 {
        let dx = (x - 0.3 - 0.06 * k as f32).abs();
        let long = 0.72 + 0.1 * hash(k, 3, 127);
        if dx < 0.008 && y > 0.6 && y < long + 0.1 {
            c = [1.0, 0.3, 0.55];
        }
    }
    if v > 0.955 {
        c = [0.2, 0.2, 0.23];
    }
    [c[0] * shade, c[1] * shade, c[2] * shade]
}

/// The lit front of a vending machine: shelves of bottles and cans behind
/// glass, lights for prices, a hatch below.
fn machine(u: f32, v: f32, k: u32) -> [f32; 3] {
    let body = if k == 0 { [0.1, 0.4, 0.44] } else { [0.55, 0.12, 0.14] };
    let mut c = body;
    let glass = u > 0.08 && u < 0.92 && v > 0.05 && v < 0.64;
    if glass {
        let (x, y) = ((u - 0.08) / 0.84, (v - 0.05) / 0.59);
        let back = if k == 0 { [0.8, 0.95, 1.0] } else { [1.0, 0.9, 0.7] };
        c = mix(back, [back[0] * 0.75, back[1] * 0.75, back[2] * 0.75], y);
        let (cols, rows) = (5.0, 4.0);
        let (i, j) = ((x * cols).floor(), (y * rows).floor());
        let (fx, fy) = ((x * cols).fract(), (y * rows).fract());
        let h = hash(i as i32, j as i32, 131 + k);
        let hue = [
            [0.9, 0.2, 0.2],
            [0.2, 0.6, 0.9],
            [0.95, 0.75, 0.15],
            [0.25, 0.75, 0.4],
            [0.6, 0.3, 0.8],
            [0.95, 0.5, 0.15],
        ][(h * 6.0) as usize % 6];
        // A bottle with a neck, or a can.
        let bottle = hash(i as i32, j as i32, 137 + k) > 0.5;
        let half = if bottle && fy < 0.34 { 0.1 } else { 0.24 };
        let top = if bottle { 0.12 } else { 0.3 };
        if (fx - 0.5).abs() < half && fy > top && fy < 0.8 {
            c = hue;
            if (0.46..0.62).contains(&fy) {
                c = mix(hue, [1.0, 1.0, 1.0], 0.75);
            }
            if (fx - 0.5).abs() > half - 0.05 {
                c = [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7];
            }
        }
        if fy > 0.84 {
            // The shelf's edge with a price light.
            c = [0.16, 0.17, 0.2];
            if (fx - 0.5).abs() < 0.14 && fy > 0.88 && fy < 0.97 {
                c = if h > 0.8 { [1.0, 0.25, 0.2] } else { [0.3, 1.0, 0.5] };
            }
        }
    } else if v > 0.68 && v < 0.78 {
        // A band of the machine's own colours, coin slot and buttons.
        let stripe = ((u * 8.0 + v * 6.0).fract() > 0.5) as u8 as f32;
        c = mix(body, [0.95, 0.95, 0.9], 0.25 + 0.5 * stripe);
        if u > 0.7 && u < 0.9 {
            c = [0.08, 0.08, 0.1];
            if (u - 0.8).abs() < 0.05 && (v - 0.73).abs() < 0.012 {
                c = [1.0, 0.8, 0.3];
            }
        }
    } else if v > 0.82 && v < 0.94 && u > 0.14 && u < 0.86 {
        c = [0.03, 0.03, 0.04];
    }
    if u < 0.03 || u > 0.97 || v < 0.015 || v > 0.985 {
        c = [body[0] * 0.5, body[1] * 0.5, body[2] * 0.5];
    }
    c
}

/// The stall's menu: five lit panels, each a dish drawn in a few shapes
/// with a row of dots for its price.
fn menu(u: f32, v: f32) -> [f32; 3] {
    let n = 5.0;
    let k = (u * n).floor();
    let (x, y) = (((u * n).fract() - 0.5) * 2.0, (v - 0.45) * 2.0);
    let paper = 0.92 + 0.08 * fbm(u * 20.0, v * 5.0, 64, 141, 2);
    let mut c = [1.0 * paper, 0.86 * paper, 0.56 * paper];
    let ink = [0.5, 0.08, 0.06];
    let dist = (x * x + y * y).sqrt();
    let drawn = match k as i32 {
        // A bowl with steam.
        0 => {
            (y > 0.0 && dist < 0.55 && dist > 0.0)
                || (y < -0.1
                    && y > -0.6
                    && ((x.abs() - 0.2).abs() < 0.04 + 0.03 * (y * 14.0).sin()))
        }
        // A fish.
        1 => {
            (x / 0.6).powi(2) + (y / 0.3).powi(2) < 1.0
                && ((x + 0.35).powi(2) + (y + 0.05).powi(2)) > 0.004
                || (x > 0.5 && x < 0.85 && y.abs() < (x - 0.5) * 0.9)
        }
        // Three balls on a skewer.
        2 => {
            (y.abs() < 0.03 && x.abs() < 0.8)
                || [-0.4f32, 0.0, 0.4].iter().any(|cx| ((x - cx).powi(2) + y * y) < 0.03)
        }
        // A cup with a handle.
        3 => {
            (x.abs() < 0.3 && y.abs() < 0.42)
                || (((x - 0.4).powi(2) + y * y).sqrt() - 0.2).abs() < 0.05 && x > 0.3
        }
        // Dumplings.
        _ => [-0.4f32, 0.05, 0.5]
            .iter()
            .any(|cx| y < 0.3 && ((x - cx) / 0.24).powi(2) + ((y - 0.3) / 0.5).powi(2) < 1.0),
    };
    if drawn {
        c = ink;
    }
    // The price: a row of dots, a different number each.
    let dots = 2 + (k as i32 * 2 + 1) % 4;
    for i in 0..dots {
        let cx = -0.5 + 0.25 * i as f32;
        if (x - cx).powi(2) + ((v - 0.9) * 2.0).powi(2) < 0.006 {
            c = ink;
        }
    }
    if x.abs() > 0.94 || !(0.04..=0.96).contains(&v) {
        c = [0.14, 0.08, 0.06];
    }
    c
}

/// The bar's door: dark red, studded, with a round window of amber light.
fn door(u: f32, v: f32) -> [f32; 3] {
    let grain = 0.85 + 0.3 * fbm(u * 3.0, v * 40.0, 64, 151, 3);
    let mut c = [0.3 * grain, 0.05 * grain, 0.07 * grain];
    let (x, y) = (u - 0.5, (v - 0.28) * 2.0);
    let r = (x * x + y * y).sqrt();
    if r < 0.27 {
        let k = 1.0 - 0.5 * (r / 0.27).powi(2);
        c = [1.0 * k, 0.66 * k, 0.2 * k];
        // Bars across it, and shapes moving behind the glass.
        if x.abs() < 0.018 || y.abs() < 0.018 {
            c = [0.12, 0.07, 0.04];
        }
        let shade = fbm(u * 6.0, v * 9.0, 64, 157, 2);
        if shade > 0.6 {
            c = [c[0] * 0.6, c[1] * 0.6, c[2] * 0.6];
        }
    } else if r < 0.31 {
        c = [0.7, 0.52, 0.2];
    }
    // Studs round the edge, a long handle, a kick plate.
    let (gx, gy) = ((u * 8.0).fract() - 0.5, (v * 16.0).fract() - 0.5);
    let border = u.min(1.0 - u) < 0.125 || v.min(1.0 - v) < 0.0625;
    if border && gx * gx + gy * gy < 0.03 {
        c = [0.75, 0.56, 0.22];
    }
    if (u - 0.84).abs() < 0.025 && v > 0.42 && v < 0.62 {
        c = [0.8, 0.62, 0.26];
    }
    if v > 0.9 {
        c = [0.5 * grain, 0.38 * grain, 0.16 * grain];
    }
    if u < 0.02 || u > 0.98 || v < 0.01 {
        c = [0.05, 0.03, 0.03];
    }
    c
}

/// The market's window: warm frosted panes with the shapes of the shelves
/// behind them, jars and baskets and things hung on strings.
fn shop_window(u: f32, v: f32) -> [f32; 3] {
    let frost = 0.85 + 0.2 * fbm(u * 9.0, v * 5.0, 64, 161, 3);
    let k = frost * (0.75 + 0.3 * v);
    let mut c = [1.0 * k, 0.78 * k, 0.42 * k];
    let shape = [0.42, 0.24, 0.1];
    // Three shelves of jars and boxes.
    for (j, sy) in [0.52f32, 0.74, 0.96].into_iter().enumerate() {
        if (v - sy).abs() < 0.012 {
            c = shape;
        }
        let i = (u * 22.0).floor();
        let fx = (u * 22.0).fract();
        let h = hash(i as i32, j as i32, 163);
        let tall = 0.05 + 0.12 * h;
        if h > 0.25
            && v < sy
            && v > sy - tall
            && (fx - 0.5).abs() < 0.2 + 0.2 * hash(i as i32, j as i32, 167)
        {
            c = mix(c, shape, 0.8);
        }
    }
    // Things hanging from the top on strings.
    for i in 0..9 {
        let cx = 0.06 + 0.11 * i as f32;
        let drop = 0.1 + 0.16 * hash(i, 5, 169);
        if (u - cx).abs() < 0.003 && v < drop {
            c = shape;
        }
        let (dx, dy) = ((u - cx) * 2.2, v - drop - 0.05);
        if (dx / 0.07).powi(2) + (dy / 0.06).powi(2) < 1.0 {
            c = mix(c, [0.5, 0.16, 0.1], 0.85);
        }
    }
    // The glazing bars.
    let bar = ((u * 4.0).fract() - 0.5).abs() > 0.485 || (v - 0.33).abs() < 0.012;
    if bar || u < 0.012 || u > 0.988 || v < 0.02 || v > 0.98 {
        c = [0.06, 0.05, 0.06];
    }
    c
}

/// A wall of pasted posters: faded sheets one over another, each with a
/// few bold shapes and rows of marks, torn at the edges.
fn posters(u: f32, v: f32) -> [f32; 3] {
    let mut c = [0.2, 0.2, 0.24];
    for k in 0..9 {
        let (cx, cy) =
            (0.08 + 0.105 * k as f32 + 0.03 * hash(k, 1, 171), 0.3 + 0.4 * hash(k, 2, 171));
        let (w, h) = (0.075 + 0.02 * hash(k, 3, 171), 0.24 + 0.08 * hash(k, 4, 171));
        let torn = 0.012 * fbm(u * 40.0, v * 20.0, 64, 173 + k as u32, 2);
        let (x, y) = ((u - cx) / w, (v - cy) / h);
        if x.abs() < 1.0 - torn * 14.0 && y.abs() < 1.0 - torn * 5.0 {
            let ground = [
                [0.85, 0.8, 0.62],
                [0.8, 0.3, 0.3],
                [0.25, 0.55, 0.7],
                [0.9, 0.75, 0.25],
                [0.75, 0.75, 0.78],
            ][(hash(k, 5, 171) * 5.0) as usize % 5];
            let ink = if hash(k, 6, 171) > 0.5 { [0.1, 0.1, 0.14] } else { [0.6, 0.1, 0.12] };
            let fade = 0.7 + 0.2 * fbm(u * 12.0, v * 6.0, 64, 179, 2);
            c = [ground[0] * fade, ground[1] * fade, ground[2] * fade];
            // One big shape, and lines of marks under it.
            let big = match k % 3 {
                0 => (x * x + (y + 0.3).powi(2) * 0.5) < 0.3,
                1 => (x.abs() + (y + 0.3).abs() * 0.7) < 0.55,
                _ => x.abs() < 0.6 && (y + 0.3).abs() < 0.4 && ((x * 4.0 + y * 3.0).fract() > 0.5),
            };
            let marks = y > 0.35
                && y < 0.85
                && ((y * 8.0).fract() < 0.5)
                && x.abs() < 0.75
                && hash((x * 9.0).floor() as i32, (y * 8.0).floor() as i32, 181 + k as u32) > 0.3;
            if big || marks {
                c = [ink[0] * fade, ink[1] * fade, ink[2] * fade];
            }
        }
    }
    c
}

/// The mural: a tall painting of waves under a great disc, in flat
/// colours with white lines.
fn mural(u: f32, v: f32) -> [f32; 3] {
    let wear = 0.82 + 0.25 * fbm(u * 6.0, v * 12.0, 64, 191, 3);
    let mut c = mix([0.08, 0.1, 0.3], [0.3, 0.1, 0.36], v);
    let (x, y) = (u - 0.5, (v - 0.3) * 2.0);
    let r = (x * x + y * y).sqrt();
    // The disc and its rings.
    if r < 0.3 {
        c = mix([1.0, 0.55, 0.15], [1.0, 0.25, 0.45], smooth(-0.3, 0.3, y));
    } else if ((r - 0.3) * 14.0).fract() < 0.22 && r < 0.6 && y < 0.25 {
        c = [0.95, 0.92, 0.82];
    }
    // Waves: rows of arcs, bluer and larger towards the bottom.
    for k in 0..6 {
        let base = 0.52 + 0.085 * k as f32;
        let size = 0.1 + 0.02 * k as f32;
        let phase = 0.5 * (k % 2) as f32;
        let cx = ((u / size + phase).fract() - 0.5) * size;
        let crest = base - (size * size * 0.3 - cx * cx).max(0.0).sqrt() * 0.9;
        if v > crest {
            let t = k as f32 / 5.0;
            c = mix([0.1, 0.62, 0.66], [0.05, 0.22, 0.5], t);
            if v < crest + 0.012 {
                c = [0.95, 0.95, 0.9];
            }
        }
    }
    // A border of triangles.
    let edge = u.min(1.0 - u) * 2.0;
    if edge < 0.09 || v.min(1.0 - v) < 0.045 {
        let t = if edge < 0.09 { (v * 24.0).fract() } else { (u * 12.0).fract() };
        c = if t > 0.5 { [1.0, 0.82, 0.2] } else { [0.1, 0.1, 0.14] };
    }
    [c[0] * wear, c[1] * wear, c[2] * wear]
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    gradient(wall, rgb(30, 18, 52), rgb(24, 22, 40), 4);
    let at = |fx: f32, fy: f32| vec2(wall.x + wall.w * fx, wall.y + wall.h * fy);
    // The buildings' upper floors, with their lit windows.
    let lights = [rgb(255, 190, 96), rgb(120, 200, 255), rgb(240, 100, 160), rgb(170, 240, 190)];
    for row in 0..2 {
        for col in 0..11 {
            let k = row * 11 + col;
            let p = at((col as f32 + 0.25) / 11.0, 0.05 + 0.2 * row as f32);
            let lit = (k * 7 + col / 3) % 5 < 2;
            let color = if lit { lights[(k * 3) % 4] } else { rgb(14, 16, 30) };
            draw_rectangle(p.x, p.y, wall.w * 0.05, wall.h * 0.13, color);
        }
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.44, wall.w, wall.h * 0.03, rgb(52, 50, 70));
    // The alley that leads away, glowing pink, with its lanterns.
    let gap = Rect::new(wall.x + wall.w * 0.74, wall.y, wall.w * 0.09, wall.h);
    gradient(gap, rgb(90, 30, 100), rgb(230, 90, 150), 5);
    for k in 0..3 {
        let y = wall.y + wall.h * (0.5 + 0.13 * k as f32);
        draw_circle(
            gap.x + gap.w * (0.35 + 0.15 * k as f32),
            y,
            1.6 - 0.3 * k as f32,
            rgb(255, 120, 60),
        );
    }
    draw_rectangle(gap.x, wall.y + wall.h * 0.2, gap.w, wall.h * 0.1, rgb(30, 30, 44));
    // The ground floors: the stall under its striped awning, the bar's
    // door, a vending machine.
    let ground = Rect::new(wall.x, wall.y + wall.h * 0.47, wall.w, wall.h * 0.53);
    draw_rectangle(ground.x, ground.y, wall.w * 0.74, ground.h, rgb(52, 44, 58));
    draw_rectangle(gap.x + gap.w, ground.y, wall.w * 0.17, ground.h, rgb(44, 46, 62));
    let stall =
        Rect::new(wall.x + wall.w * 0.04, wall.y + wall.h * 0.62, wall.w * 0.27, wall.h * 0.38);
    draw_rectangle(stall.x, stall.y, stall.w, stall.h * 0.5, rgb(255, 214, 140));
    draw_rectangle(stall.x, stall.y + stall.h * 0.55, stall.w, stall.h * 0.45, rgb(150, 30, 26));
    draw_rectangle(stall.x, stall.y + stall.h * 0.5, stall.w, stall.h * 0.08, rgb(170, 174, 184));
    for k in 0..8 {
        let x = stall.x - 3.0 + (stall.w + 6.0) * k as f32 / 8.0;
        let w = (stall.w + 6.0) / 8.0;
        let color = if k % 2 == 0 { rgb(190, 40, 34) } else { rgb(232, 220, 190) };
        quad(
            vec2(x + 2.0, stall.y - wall.h * 0.1),
            vec2(x + w + 2.0, stall.y - wall.h * 0.1),
            vec2(x + w, stall.y),
            vec2(x, stall.y),
            color,
        );
    }
    for k in 0..4 {
        let x = stall.x + stall.w * (0.14 + 0.24 * k as f32);
        draw_circle(x, stall.y + 3.0, 2.0, rgb(255, 110, 60));
    }
    let door = at(0.9, 0.62);
    draw_rectangle(door.x, door.y, wall.w * 0.06, wall.h * 0.38, rgb(110, 22, 28));
    draw_circle(door.x + wall.w * 0.03, door.y + wall.h * 0.12, 2.2, rgb(255, 180, 70));
    let machine = at(0.64, 0.64);
    draw_rectangle(machine.x, machine.y, wall.w * 0.055, wall.h * 0.36, rgb(30, 110, 120));
    draw_rectangle(
        machine.x + 1.0,
        machine.y + 1.5,
        wall.w * 0.055 - 2.0,
        wall.h * 0.2,
        rgb(210, 244, 255),
    );
    // The neon: a bowl over the stall, a cat over the door, a fish, marks.
    let bowl = at(0.175, 0.3);
    draw_rectangle(bowl.x - 8.0, bowl.y - 6.5, 16.0, 12.5, rgb(16, 14, 24));
    draw_line(bowl.x - 6.0, bowl.y, bowl.x + 6.0, bowl.y, 1.2, rgb(255, 220, 90));
    draw_line(bowl.x - 6.0, bowl.y, bowl.x - 3.0, bowl.y + 4.5, 1.2, rgb(255, 220, 90));
    draw_line(bowl.x + 6.0, bowl.y, bowl.x + 3.0, bowl.y + 4.5, 1.2, rgb(255, 220, 90));
    draw_line(bowl.x - 3.0, bowl.y + 4.5, bowl.x + 3.0, bowl.y + 4.5, 1.2, rgb(255, 220, 90));
    for dx in [-2.5f32, 0.0, 2.5] {
        draw_line(
            bowl.x + dx,
            bowl.y - 1.5,
            bowl.x + dx + 1.0,
            bowl.y - 5.0,
            1.0,
            rgb(255, 90, 170),
        );
    }
    let cat = at(0.93, 0.42);
    draw_circle_lines(cat.x, cat.y, 3.6, 1.1, rgb(110, 255, 140));
    for s in [-1.0f32, 1.0] {
        draw_line(
            cat.x + s * 3.2,
            cat.y - 1.8,
            cat.x + s * 3.4,
            cat.y - 5.6,
            1.1,
            rgb(110, 255, 140),
        );
        draw_line(
            cat.x + s * 3.4,
            cat.y - 5.6,
            cat.x + s * 1.0,
            cat.y - 3.4,
            1.1,
            rgb(110, 255, 140),
        );
    }
    let fish = at(0.5, 0.2);
    draw_rectangle(fish.x - 9.0, fish.y - 4.5, 19.0, 9.0, rgb(16, 14, 24));
    draw_ellipse(fish.x - 1.0, fish.y, 5.0, 2.6, rgba(60, 230, 255, 0.95));
    draw_ellipse(fish.x - 1.0, fish.y, 3.8, 1.5, rgb(16, 14, 24));
    draw_line(fish.x + 4.0, fish.y, fish.x + 7.0, fish.y - 2.5, 1.1, rgb(60, 230, 255));
    draw_line(fish.x + 4.0, fish.y, fish.x + 7.0, fish.y + 2.5, 1.1, rgb(60, 230, 255));
    let sign = at(0.675, 0.1);
    draw_rectangle(sign.x - 2.5, sign.y, 5.0, wall.h * 0.4, rgb(16, 14, 24));
    for k in 0..3 {
        let y = sign.y + 3.0 + k as f32 * wall.h * 0.12;
        draw_line(sign.x - 1.5, y, sign.x + 1.5, y, 1.0, rgb(255, 90, 170));
        draw_line(sign.x + (k as f32 - 1.0), y, sign.x, y + 3.0, 1.0, rgb(255, 90, 170));
    }
    // The wet ground, with the long reflections of the lights.
    gradient(floor, rgb(34, 36, 50), rgb(16, 17, 26), 4);
    for (fx, color) in [
        (0.08, rgba(255, 120, 60, 0.36)),
        (0.175, rgba(255, 220, 90, 0.34)),
        (0.27, rgba(255, 120, 60, 0.36)),
        (0.5, rgba(60, 230, 255, 0.26)),
        (0.665, rgba(170, 236, 255, 0.34)),
        (0.785, rgba(240, 100, 160, 0.4)),
        (0.93, rgba(110, 255, 140, 0.3)),
    ] {
        let x = floor.x + floor.w * fx;
        quad(
            vec2(x - 3.0, floor.y),
            vec2(x + 3.0, floor.y),
            vec2(x + 5.0, floor.y + floor.h * 0.8),
            vec2(x - 5.0, floor.y + floor.h * 0.8),
            color,
        );
    }
    // Rain.
    for k in 0..22 {
        let p = at((k as f32 * 0.618).fract(), (k as f32 * 0.377).fract() * 0.9);
        draw_line(p.x, p.y, p.x - 0.6, p.y + 4.0, 0.6, rgba(200, 220, 255, 0.32));
    }
    // The three paper lanterns over the table, on their cable.
    let ly = wall.y + wall.h * 0.5;
    draw_line(wall.x, wall.y + wall.h * 0.36, table_c.x, ly, 0.8, rgb(10, 10, 14));
    draw_line(table_c.x, ly, wall.x + wall.w, wall.y + wall.h * 0.36, 0.8, rgb(10, 10, 14));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.26;
        let r = table_w * 0.06;
        draw_circle(x, ly + r + 2.0, r * 1.7, rgba(255, 236, 190, 0.16));
        draw_circle(x, ly + r + 2.0, r, rgb(255, 244, 214));
        draw_rectangle(x - r * 0.4, ly + 1.0, r * 0.8, 1.4, rgb(24, 18, 14));
    }
}
