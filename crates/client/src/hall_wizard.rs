//! Wizard's tower: a wizard's tower: shelves of potions, a great book on a
//! lectern, a crystal ball, floating candles, a starry window.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The study at the top of a tower: eight walls of rough stone (the
//! corners of the room are cut off) under a pointed timber roof open to
//! its rafters. A tall pointed window looks on a great crescent moon over
//! the mountains; opposite, a cauldron simmers in the hearth. A circle of
//! signs glows on the flagstones round the table, and candles float in
//! the air.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, VARNISH, Wall, band, cell, cushion, lamp_xs, light, rgb, shaft,
    smooth, table_lights,
};
use crate::living::Fire;
use crate::living::{self, Motes, View};
use crate::more_halls::{both, fire, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.5;

/// The top of the stone walls, where the roof springs.
const WALL_TOP: f32 = 3.5;
/// The point of the roof.
const APEX: f32 = 7.2;
/// How much of each corner of the room is cut off.
const CUT: f32 = 1.0;
/// The window: its half width, its sill, where its arch springs, and how
/// far the centres of its two arcs lie beyond the middle.
const WIN: f32 = 1.1;
const SILL: f32 = 0.7;
const SPRING: f32 = 1.9;
const ARC: f32 = 0.4057;
/// How thick the walls are (the depth of the window's reveal).
const THICK: f32 = 0.55;
/// The hearth: the half width of its chimney breast and of its opening,
/// the height of the opening, how far the breast stands out.
const BREAST: f32 = 1.5;
const FIRE_W: f32 = 0.92;
const FIRE_H: f32 = 1.45;
const BREAST_OUT: f32 = 0.36;

const IRON: Color = Color::new(0.12, 0.12, 0.14, 1.0);
const OAK: Color = Color::new(0.78, 0.68, 0.58, 1.0);
const OAK_DARK: Color = Color::new(0.5, 0.42, 0.36, 1.0);
const BRASS_C: Color = Color::new(0.84, 0.64, 0.28, 1.0);
const STONE: Color = Color::new(0.86, 0.84, 0.86, 1.0);
const WAX: Color = Color::new(0.93, 0.89, 0.76, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.08, 0.06, 0.12)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.1, Color::new(1.0, 0.92, 0.76, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The tower's light: [`Lighting::at`] darkens everything near the usual
/// ceiling's height, which here is only the top of the walls under an open
/// roof, so that share is taken out again.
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
        let new = 0.55 + 0.45 * low.min(smooth(0.0, 0.6, APEX + 0.3 - p.y));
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

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A colour with the opacity `a`.
fn fade(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

/// A flat face of four corners (with their texture coordinates) whose
/// normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], uv: [Vec2; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    if n.dot(out) < 0.0 {
        mb.quad([p[0], p[3], p[2], p[1]], [uv[0], uv[3], uv[2], uv[1]], color);
    } else {
        mb.quad(p, uv, color);
    }
}

/// A face of stone or wood: its texture laid in metres along the wall.
fn slab(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, 0.5);
}

/// A board from `a` to `b`, `depth` wide (a vector) and `t` thick: a
/// shelf, a table top, a book lying open.
fn plank(mb: &mut MeshBuilder, a: Vec3, b: Vec3, depth: Vec3, t: f32, color: Color) {
    let up = (b - a).cross(depth).normalize_or_zero() * t;
    let up = if up.y < 0.0 { -up } else { up };
    let c = |i: usize| {
        let base = if i & 1 == 0 { a } else { b };
        base + if i & 2 == 0 { Vec3::ZERO } else { depth }
            + if i & 4 == 0 { Vec3::ZERO } else { up }
    };
    let mid = (a + b + depth + up) / 2.0;
    for q in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
        let p = q.map(c);
        let centre = (p[0] + p[1] + p[2] + p[3]) / 4.0;
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let p = if n.dot(centre - mid) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
        mb.quad_world_uv(p, color, 1.0);
    }
}

/// A ball of radii `r` (an ellipsoid).
pub(crate) fn ball(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color) {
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

/// A ring of round rod in the plane of `u` and `v`.
fn ring(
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
    // A wire is drawn with three sides, a rod with four.
    let sides = if r < 0.008 { 3 } else { 4 };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, sides, color);
    }
}

/// A rod bent through `points`.
fn bent(mb: &mut MeshBuilder, points: &[Vec3], r: f32, sides: u32, color: Color) {
    for w in points.windows(2) {
        tube(mb, w[0], w[1], r, sides, color);
    }
}

/// A sheet of cloth: `f(u, v)` gives its points (0..1 both ways); the
/// normals follow its folds and are turned towards `toward`. The texture
/// lies once over it.
fn sheet(
    mb: &mut MeshBuilder,
    (nu, nv): (u32, u32),
    f: impl Fn(f32, f32) -> Vec3,
    toward: Vec3,
    color: Color,
) {
    let first = mb.len() as u16;
    let e = 0.004;
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let du = f((u + e).min(1.0), v) - f((u - e).max(0.0), v);
            let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
            let mut n = du.cross(dv).normalize_or_zero();
            if n.dot(toward) < 0.0 {
                n = -n;
            }
            mb.push(f(u, v), vec2(u, v), n, color);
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

/// The eight walls of the tower, in order round the room: the window's
/// wall (-Z), a cut corner, the right wall (+X), a cut corner, the
/// hearth's wall (+Z), a cut corner, the left wall (-X), a cut corner.
fn tower_walls() -> Vec<Wall> {
    let corners = [
        vec2(-HX + CUT, -HZ),
        vec2(HX - CUT, -HZ),
        vec2(HX, -HZ + CUT),
        vec2(HX, HZ - CUT),
        vec2(HX - CUT, HZ),
        vec2(-HX + CUT, HZ),
        vec2(-HX, HZ - CUT),
        vec2(-HX, -HZ + CUT),
    ];
    (0..8)
        .map(|k| {
            let (a, b) = (corners[k], corners[(k + 1) % 8]);
            let along = vec3(b.x - a.x, 0.0, b.y - a.y);
            let length = along.length();
            let along = along / length;
            Wall { start: vec3(a.x, 0.0, a.y), along, length, inward: along.cross(Vec3::Y) }
        })
        .collect()
}

/// The outline of the window's pointed arch above its spring: the
/// distance from the middle at height `y` (0 above its point).
fn arch_half(y: f32) -> f32 {
    if y <= SPRING {
        return WIN;
    }
    let r = WIN + ARC;
    ((r * r - (y - SPRING).powi(2)).max(0.0).sqrt() - ARC).max(0.0)
}

/// The point of the window's arch.
fn arch_top() -> f32 {
    SPRING + ((WIN + ARC).powi(2) - ARC * ARC).sqrt()
}

/// The glowing liquids of the potions.
const POTIONS: [Color; 6] = [
    Color::new(0.2, 1.0, 0.45, 1.0),
    Color::new(0.72, 0.36, 1.0, 1.0),
    Color::new(0.3, 0.62, 1.0, 1.0),
    Color::new(1.0, 0.7, 0.2, 1.0),
    Color::new(1.0, 0.36, 0.62, 1.0),
    Color::new(0.3, 0.95, 0.9, 1.0),
];

/// A potion standing at `at`: a bottle of one of five shapes, the liquid
/// in it glowing, a cork in its neck. Returns its colour.
fn potion(glow: &mut MeshBuilder, corks: &mut MeshBuilder, at: Vec3, k: usize, segs: u32) -> Color {
    let shapes: [&[(f32, f32)]; 5] = [
        &[
            (0.0, 0.02),
            (0.01, 0.05),
            (0.05, 0.075),
            (0.1, 0.07),
            (0.14, 0.03),
            (0.2, 0.022),
            (0.21, 0.03),
        ],
        &[(0.0, 0.03), (0.01, 0.035), (0.2, 0.035), (0.24, 0.015), (0.3, 0.015), (0.31, 0.022)],
        &[(0.0, 0.06), (0.01, 0.07), (0.11, 0.07), (0.13, 0.05), (0.15, 0.05), (0.16, 0.056)],
        &[(0.0, 0.07), (0.01, 0.075), (0.14, 0.02), (0.2, 0.02), (0.21, 0.028)],
        &[
            (0.0, 0.015),
            (0.03, 0.05),
            (0.08, 0.065),
            (0.14, 0.04),
            (0.2, 0.015),
            (0.25, 0.012),
            (0.26, 0.02),
        ],
    ];
    let shape = shapes[(k * 3 + k / 5) % shapes.len()];
    let color = POTIONS[(k * 5 + k / 3) % POTIONS.len()];
    let (h, neck) = shape[shape.len() - 1];
    let first = glow.len();
    glow.lathe(at, shape, segs, color);
    // The liquid glows brightest low in the bottle; the glass above it is
    // dim.
    let fill = 0.5 + hash(k as i32, 1, 91) * 0.2;
    for v in &mut glow.vertices[first..] {
        let t = ((v.position.y - at.y) / h).clamp(0.0, 1.0);
        let c = if t < fill {
            tone(color, 0.55 + 0.6 * (1.0 - t / fill))
        } else {
            Color::new(0.16 + color.r * 0.2, 0.17 + color.g * 0.2, 0.2 + color.b * 0.2, 1.0)
        };
        v.color = [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255];
    }
    corks.lathe(
        at + Vec3::Y * (h - 0.005),
        &[(0.0, neck * 0.7), (0.03, neck * 0.8), (0.032, 0.0)],
        6,
        rgb(150, 110, 70),
    );
    color
}

/// A candle standing (or floating) at `at`, `h` tall: its wax, a drip, its
/// flame. Returns where the flame is.
fn candle(wax: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, h: f32, r: f32) -> Vec3 {
    wax.lathe(
        at,
        &[(0.0, r * 0.9), (0.01, r), (h - 0.01, r), (h, r * 0.7), (h + 0.001, 0.0)],
        8,
        WAX,
    );
    tube(wax, at + vec3(r, h * 0.55, 0.0), at + vec3(r, h, 0.0), r * 0.3, 3, WAX);
    let f = at + Vec3::Y * (h + r * 1.6);
    let from = glow.indices.len();
    ball(glow, f, vec3(r * 0.5, r * 1.5, r * 0.5), 6, rgb(255, 196, 96));
    ball(glow, f - Vec3::Y * r * 0.3, vec3(r * 0.28, r * 0.7, r * 0.28), 6, rgb(255, 244, 200));
    glow.burns(from, Fire::candle(at + Vec3::Y * (h + r * 0.1)));
    f
}

/// A book standing on a shelf at `at`, its spine towards `out`, leaning
/// by `lean`.
fn book(
    mb: &mut MeshBuilder,
    at: Vec3,
    along: Vec3,
    out: Vec3,
    size: Vec3,
    lean: f32,
    color: Color,
) {
    let up = (Vec3::Y + along * lean).normalize_or_zero() * size.y;
    let (a, b) = (at, at + along * size.x);
    let c = |i: usize| {
        (if i & 1 == 0 { a } else { b })
            + if i & 2 == 0 { Vec3::ZERO } else { up }
            + if i & 4 == 0 { Vec3::ZERO } else { out * size.z }
    };
    // The spine, the top and the two covers.
    for (q, n, k) in [
        ([4, 5, 7, 6], out, 1.0),
        ([2, 3, 7, 6], Vec3::Y, 1.5),
        ([0, 2, 6, 4], -along, 0.7),
        ([1, 3, 7, 5], along, 0.7),
    ] {
        face(mb, q.map(c), [Vec2::ZERO; 4], n, tone(color, k));
    }
    // A gilt band across the spine.
    let band =
        |y: f32| [c(4) + up * y, c(5) + up * y, c(5) + up * (y + 0.06), c(4) + up * (y + 0.06)];
    face(mb, band(0.72).map(|p| p + out * 0.002), [Vec2::ZERO; 4], out, rgb(214, 170, 80));
}

/// A row of books and scrolls on a shelf from `at` along `along`, `len`
/// long; their spines face `out`.
fn bookshelf_row(mb: &mut MeshBuilder, at: Vec3, along: Vec3, out: Vec3, len: f32, seed: i32) {
    let colors = [
        rgb(110, 30, 34),
        rgb(40, 54, 110),
        rgb(36, 86, 60),
        rgb(96, 60, 120),
        rgb(140, 100, 50),
        rgb(60, 40, 30),
        rgb(170, 150, 110),
    ];
    let mut x = 0.0;
    let mut k = 0;
    while x < len - 0.07 {
        let h = |j: i32| hash(seed, k * 7 + j, 93);
        let w = 0.035 + h(0) * 0.04;
        if h(1) > 0.9 {
            // A gap, with a scroll lying in it.
            let p = at + along * (x + 0.06) + Vec3::Y * 0.035 + out * 0.02;
            tube(mb, p, p + out * 0.2, 0.03, 6, rgb(222, 206, 166));
            tube(mb, p + out * 0.09, p + out * 0.11, 0.032, 6, rgb(150, 30, 40));
            x += 0.13;
        } else {
            let size = vec3(w, 0.2 + h(2) * 0.1, 0.16 + h(3) * 0.05);
            let lean = if h(4) > 0.82 { 0.25 } else { 0.0 };
            book(mb, at + along * x, along, out, size, lean, colors[(h(5) * 7.0) as usize % 7]);
            x += w + 0.004 + lean * 0.1;
        }
        k += 1;
    }
}

/// An owl on a perch: `at` is the top of the perch, the owl looks along
/// `facing`.
fn owl(mb: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, facing: Vec3, segs: u32) {
    let side = Vec3::Y.cross(facing).normalize_or_zero();
    let brown = rgb(120, 92, 66);
    let pale = rgb(200, 180, 150);
    let body = at + Vec3::Y * 0.17;
    ball(mb, body, vec3(0.105, 0.16, 0.105), segs, brown);
    ball(mb, body + facing * 0.03 - Vec3::Y * 0.01, vec3(0.085, 0.13, 0.085), segs, pale);
    for s in [-1.0f32, 1.0] {
        let wing = side.abs() * 0.035 + facing.abs() * 0.075 + Vec3::Y * 0.13;
        ball(mb, body + side * s * 0.09 - facing * 0.015, wing, 8, tone(brown, 0.75));
    }
    let head = body + Vec3::Y * 0.19;
    ball(mb, head, vec3(0.095, 0.08, 0.09), segs, brown);
    // The face: two pale discs with amber eyes, a beak, two tufts.
    for s in [-1.0f32, 1.0] {
        let eye = head + side * s * 0.04 + facing * 0.075 + Vec3::Y * 0.008;
        disc_facing(mb, eye, facing, 0.038, 10, pale);
        disc_facing(glow, eye + facing * 0.004, facing, 0.022, 10, rgb(255, 190, 40));
        disc_facing(glow, eye + facing * 0.007, facing, 0.011, 8, rgb(10, 8, 8));
        let tuft = head + side * s * 0.06 + Vec3::Y * 0.06;
        tube(mb, tuft, tuft + side * s * 0.02 + Vec3::Y * 0.055, 0.016, 4, tone(brown, 0.8));
    }
    let beak = head + facing * 0.085 - Vec3::Y * 0.02;
    tube(mb, beak, beak + facing * 0.012 - Vec3::Y * 0.03, 0.01, 4, rgb(226, 176, 60));
    for s in [-1.0f32, 1.0] {
        tube(
            mb,
            at + side * s * 0.035 + facing * 0.03,
            at + side * s * 0.035 - facing * 0.01,
            0.014,
            4,
            rgb(226, 176, 60),
        );
    }
    tube(
        mb,
        body - facing * 0.07 - Vec3::Y * 0.1,
        body - facing * 0.11 - Vec3::Y * 0.24,
        0.035,
        5,
        tone(brown, 0.7),
    );
}

/// A cat sitting at `at`, looking along `facing`: all but a shadow, two
/// green eyes.
fn cat(mb: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, facing: Vec3, segs: u32) {
    let side = Vec3::Y.cross(facing).normalize_or_zero();
    let black = rgb(22, 20, 28);
    ball(mb, at + Vec3::Y * 0.12, vec3(0.12, 0.13, 0.12) + facing.abs() * 0.03, segs, black);
    ball(mb, at + Vec3::Y * 0.26 + facing * 0.04, vec3(0.085, 0.12, 0.085), segs, black);
    let head = at + Vec3::Y * 0.42 + facing * 0.06;
    ball(mb, head, vec3(0.078, 0.07, 0.078), segs, black);
    for s in [-1.0f32, 1.0] {
        let ear = head + side * s * 0.045 + Vec3::Y * 0.045;
        mb.lathe(ear, &[(0.0, 0.03), (0.07, 0.0)], 4, black);
        disc_facing(
            glow,
            head + side * s * 0.03 + facing * 0.072 + Vec3::Y * 0.012,
            facing,
            0.011,
            8,
            rgb(120, 255, 120),
        );
        tube(
            mb,
            at + side * s * 0.05 + facing * 0.1,
            at + side * s * 0.05 + facing * 0.1 + Vec3::Y * 0.2,
            0.025,
            5,
            black,
        );
    }
    // The tail, curled round its feet.
    let tail: Vec<Vec3> = (0..=8)
        .map(|k| {
            let a = k as f32 / 8.0 * PI * 1.3 + PI * 0.6;
            at + (facing * a.cos() + side * a.sin()) * 0.16 + Vec3::Y * 0.03
        })
        .collect();
    bent(mb, &tail, 0.022, 5, black);
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 14 } else { 8 };
    let ((stone_px, flags_px), (night_px, (planks_px, circle_px))) =
        both(|| both(stone, flags), || both(night, || both(planks, circle)));
    let stone_tex = Some(kit.texture(stone_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let night_tex = Some(kit.texture(night_px, false));
    let planks_tex = Some(kit.texture(planks_px, true));
    let circle_tex = Some(kit.texture(circle_px, false));
    let rug_tex = Some(kit.texture(star_rug(), false));
    let runes_tex = Some(kit.texture(runes(), false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let ws = tower_walls();
    let c = cell(quality);

    // Where things stand, and the lights they give.
    let lectern = vec3(-HX + 0.5, 0.0, 0.0);
    let orb = vec3(HX - 0.52, 1.14, 1.75);
    let bench = (vec3(HX - 0.36, 0.86, -1.1), 1.35);
    let cauldron = vec3(0.0, 0.62, HZ + 0.12);
    let orrery = vec3(3.1, 4.25, 0.1);
    let candles: Vec<Vec3> = (0..12)
        .map(|k| {
            let a = (k as f32 + 0.5) / 12.0 * TAU;
            let h = |j: i32| hash(k, j, 95);
            vec3(a.cos() * (3.7 + h(0) * 0.5), 2.3 + h(1) * 0.85, a.sin() * (2.55 + h(2) * 0.45))
        })
        .collect();
    let mut lights = table_lights(vec3(1.0, 0.93, 0.8), table);
    lights.push(light(vec3(0.0, 2.5, -HZ - 0.7), vec3(0.42, 0.55, 1.0), 2.2, false));
    lights.push(light(vec3(0.0, 1.6, -HZ + 1.2), vec3(0.42, 0.55, 1.0), 0.5, false));
    lights.push(light(vec3(0.0, 0.45, HZ - 0.3), vec3(1.0, 0.5, 0.2), 1.0, false));
    lights.push(light(cauldron + vec3(0.0, 0.7, -0.6), vec3(0.3, 1.0, 0.45), 0.9, false));
    lights.push(light(vec3(-2.9, 1.6, -HZ + 0.5), vec3(0.72, 0.42, 1.0), 0.55, false));
    lights.push(light(vec3(2.9, 1.6, -HZ + 0.5), vec3(0.35, 0.9, 0.6), 0.5, false));
    lights.push(light(orb + vec3(-0.25, 0.1, 0.0), vec3(0.5, 0.45, 1.0), 0.75, false));
    lights.push(light(bench.0 + vec3(-0.3, 0.35, 0.0), vec3(0.3, 1.0, 0.6), 0.5, false));
    lights.push(light(lectern + vec3(0.3, 1.7, 0.0), vec3(1.0, 0.85, 0.4), 0.65, false));
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        lights.push(light(vec3(sx * 3.7, 2.7, sz * 2.6), vec3(1.0, 0.74, 0.4), 0.6, false));
    }
    lights.push(light(orrery, vec3(1.0, 0.8, 0.5), 1.3, false));
    lights.push(light(vec3(-2.8, 4.6, 0.0), vec3(0.6, 0.45, 1.0), 1.0, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.17, 0.27), table, 3.0);
    lit.occlude(vec3(-BREAST, 0.0, HZ - BREAST_OUT), vec3(-FIRE_W, WALL_TOP, HZ));
    lit.occlude(vec3(FIRE_W, 0.0, HZ - BREAST_OUT), vec3(BREAST, WALL_TOP, HZ));
    let bake = Bake { lit: &lit, gloss: detailed };

    let mut stone_mb = MeshBuilder::default();
    let mut timber = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut cloth = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // The floor: worn flagstones.
    let mut floor = MeshBuilder::default();
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        (2.0 * HX / c) as u32,
        (2.0 * HZ / c) as u32,
        WHITE,
        1.0,
    );
    for v in &mut floor.vertices {
        v.uv = vec2(v.position.x, v.position.z) / 3.0;
    }
    lit.floor(kit, floor, flags_tex, 0.08, (0.3, 40.0, 0.15));

    // The circle of signs let into the floor round the table: it glows.
    let mut signs = MeshBuilder::default();
    let r = 2.62;
    signs.quad(
        [vec3(-r, 0.004, r), vec3(r, 0.004, r), vec3(r, 0.004, -r), vec3(-r, 0.004, -r)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        Color::new(0.72, 0.5, 1.0, 0.32),
    );
    kit.add(
        lively::lit_by(signs, lively::Light::Twinkle(2)),
        circle_tex,
        Surface::UNLIT,
        Layer::Blended,
    );

    // The walls: rough stone, with the window in the first and the
    // hearth's opening in the fifth.
    let top = arch_top();
    for (k, w) in ws.iter().enumerate() {
        let mid = w.length / 2.0;
        let holes: Vec<(f32, f32, f32, f32)> = match k {
            0 => vec![(mid - WIN, mid + WIN, SILL, top)],
            4 => vec![(mid - BREAST, mid + BREAST, 0.0, WALL_TOP)],
            _ => Vec::new(),
        };
        wall_with_holes(&mut stone_mb, w, &holes, 0.0, WALL_TOP, c, STONE, 0.5);
    }
    // The stone between the window's arch and the square hole left for it.
    let steps = if detailed { 12 } else { 6 };
    for s in [-1.0f32, 1.0] {
        for j in 0..steps {
            let (y0, y1) = (
                SPRING + (top - SPRING) * j as f32 / steps as f32,
                SPRING + (top - SPRING) * (j + 1) as f32 / steps as f32,
            );
            let p = |x: f32, y: f32| vec3(s * x, y, -HZ);
            let uv = |x: f32, y: f32| vec2((s * x + HX - CUT) * 0.5, -y * 0.5);
            let (x0, x1) = (arch_half(y0), arch_half(y1));
            face(
                &mut stone_mb,
                [p(x0, y0), p(WIN, y0), p(WIN, y1), p(x1, y1)],
                [uv(x0, y0), uv(WIN, y0), uv(WIN, y1), uv(x1, y1)],
                Vec3::Z,
                STONE,
            );
            // The reveal: the arch's soffit through the wall, in dressed
            // stone.
            let q = |x: f32, y: f32, z: f32| vec3(s * x, y, -HZ - z);
            slab(
                &mut stone_mb,
                [q(x0, y0, 0.0), q(x1, y1, 0.0), q(x1, y1, THICK), q(x0, y0, THICK)],
                vec3(-s, -0.5, 0.0),
                tone(STONE, 1.1),
            );
        }
        // The jambs, and a moulding round the opening.
        let q = |y: f32, z: f32| vec3(s * WIN, y, -HZ - z);
        slab(
            &mut stone_mb,
            [q(SILL, 0.0), q(SILL, THICK), q(SPRING, THICK), q(SPRING, 0.0)],
            vec3(-s, 0.0, 0.0),
            tone(STONE, 1.1),
        );
        let mould: Vec<Vec3> = (0..=steps * 2)
            .map(|j| {
                let y = SILL + (top - 0.004 - SILL) * j as f32 / (steps * 2) as f32;
                vec3(s * (arch_half(y) + 0.05), y, -HZ + 0.02)
            })
            .collect();
        bent(&mut plain, &mould, 0.05, 4, rgb(150, 146, 156));
    }
    // The sill: a stone seat in the depth of the wall.
    stone_mb.cuboid(
        vec3(0.0, SILL - 0.06, -HZ - THICK / 2.0 + 0.06),
        vec3(2.0 * WIN + 0.3, 0.12, THICK + 0.12),
        0.0,
        tone(STONE, 1.15),
        0.5,
    );
    bake.put(kit, stone_mb, stone_tex, None);
    let mut stone_mb = MeshBuilder::default();

    // The leaded panes: a lattice of lead across the window, a stone
    // mullion up its middle.
    let lead = rgb(40, 42, 52);
    let lz = -HZ - THICK + 0.1;
    let inside = |x: f32, y: f32| y > SILL && y < top && x.abs() < arch_half(y);
    let pitch = if detailed { 0.2 } else { 0.4 };
    let n = ((2.0 * WIN + top - SILL) / pitch) as i32;
    for k in -n..=n {
        for slope in [-1.0f32, 1.0] {
            // The line x = k * pitch + slope * (y - SILL), cut to the arch.
            let at = |y: f32| vec2(k as f32 * pitch + slope * (y - SILL), y);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for j in 0..=60 {
                let p = at(SILL + (top - SILL) * j as f32 / 60.0);
                if inside(p.x, p.y + 1e-3) || inside(p.x, p.y - 1e-3) {
                    lo = lo.min(p.y);
                    hi = hi.max(p.y);
                }
            }
            if hi - lo > 0.08 {
                let (a, b) = (at(lo), at(hi));
                tube(&mut iron, vec3(a.x, a.y, lz), vec3(b.x, b.y, lz), 0.007, 3, lead);
            }
        }
    }
    plain.cuboid(
        vec3(0.0, (SILL + top) / 2.0, lz),
        vec3(0.07, top - SILL, 0.09),
        0.0,
        rgb(150, 146, 156),
        1.0,
    );

    // The night beyond the window.
    let mut view = MeshBuilder::default();
    let vz = -HZ - 3.6;
    view.quad(
        [vec3(-5.0, -0.2, vz), vec3(5.0, -0.2, vz), vec3(5.0, 4.8, vz), vec3(-5.0, 4.8, vz)],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );
    add_view(kit, view, night_tex, View { twinkle: 0.7, drift: 0.01, ..View::STILL });

    // The roof: eight slopes of boards up to the point, a rafter up every
    // hip and between, a ring of purlins half way, a carved boss.
    let mut roof = MeshBuilder::default();
    let apex = vec3(0.0, APEX, 0.0);
    let rows = if detailed { 6 } else { 3 };
    let beam = tone(OAK_DARK, 0.8);
    for w in &ws {
        let (a, b) =
            (w.start + Vec3::Y * WALL_TOP, w.start + w.along * w.length + Vec3::Y * WALL_TOP);
        let mid = (a + b) / 2.0;
        let n = (b - a).cross(apex - a).normalize_or_zero();
        let n = if n.y > 0.0 { -n } else { n };
        let slope = (apex - mid).length();
        let first = roof.len() as u16;
        for j in 0..=rows {
            let t = j as f32 / rows as f32;
            for i in 0..=(rows - j) {
                let s = if rows == j { 0.5 } else { i as f32 / (rows - j) as f32 };
                let p = a.lerp(apex, t).lerp(b.lerp(apex, t), s);
                let along = (p - a).dot(w.along);
                roof.push(
                    p,
                    vec2(along / 1.6, t * slope / 1.6),
                    n,
                    Color::new(0.62, 0.58, 0.6, 1.0),
                );
            }
        }
        let mut row0 = first;
        for j in 0..rows {
            let len = rows - j;
            let row1 = row0 + len as u16 + 1;
            for i in 0..len as u16 {
                roof.indices.extend_from_slice(&[row0 + i, row0 + i + 1, row1 + i]);
                if i + 1 < len as u16 {
                    roof.indices.extend_from_slice(&[row0 + i + 1, row1 + i + 1, row1 + i]);
                }
            }
            row0 = row1;
        }
        // The rafters lie just under the boards.
        let count = (w.length / 1.5).round().max(1.0) as i32;
        for i in 0..count {
            let foot = a.lerp(b, i as f32 / count as f32);
            let r = if i == 0 { 0.075 } else { 0.05 };
            tube(&mut timber, foot - Vec3::Y * 0.02, apex - Vec3::Y * (0.1 + r), r, 4, beam);
        }
        // The wall plate and the purlin.
        timber.cuboid(
            mid + Vec3::Y * 0.02 + w.inward * 0.02,
            vec3(w.length + 0.2, 0.2, 0.24),
            (-w.along.z).atan2(w.along.x),
            beam,
            1.0,
        );
        let (pa, pb) = (a.lerp(apex, 0.5), b.lerp(apex, 0.5));
        tube(&mut timber, pa - Vec3::Y * 0.12, pb - Vec3::Y * 0.12, 0.06, 4, beam);
    }
    bake.put(kit, roof, planks_tex, None);
    timber.lathe(
        apex - Vec3::Y * 0.75,
        &[(0.0, 0.0), (0.06, 0.09), (0.14, 0.05), (0.22, 0.13), (0.4, 0.16), (0.75, 0.1)],
        8,
        beam,
    );
    // Two tie beams across the room, clear of the table, on stone corbels,
    // each with a king post and two struts up to the roof.
    for x in [-3.45f32, 3.45] {
        timber.cuboid(vec3(x, WALL_TOP - 0.02, 0.0), vec3(0.24, 0.26, 2.0 * HZ), 0.0, beam, 1.0);
        let up = WALL_TOP + (APEX - WALL_TOP) * (1.0 - x.abs() / HX) - 0.15;
        timber.cuboid(
            vec3(x, (WALL_TOP + up) / 2.0, 0.0),
            vec3(0.16, up - WALL_TOP, 0.16),
            0.0,
            beam,
            1.0,
        );
        for s in [-1.0f32, 1.0] {
            tube(
                &mut timber,
                vec3(x, WALL_TOP + 0.1, s * 0.9),
                vec3(x, up - 0.25, s * 0.08),
                0.06,
                4,
                beam,
            );
            stone_mb.cuboid(
                vec3(x, WALL_TOP - 0.3, s * (HZ - 0.13)),
                vec3(0.3, 0.3, 0.26),
                0.0,
                tone(STONE, 1.1),
                0.5,
            );
        }
    }

    // Bundles of herbs drying under the left beam.
    let bundles = if medium { 9 } else { 5 };
    for k in 0..bundles {
        let z = -3.0 + 6.0 * k as f32 / (bundles - 1) as f32;
        if z.abs() < 0.3 {
            continue;
        }
        let len = 0.32 + hash(k, 0, 96) * 0.2;
        let top_at = vec3(-3.45, WALL_TOP - 0.15, z);
        tube(&mut plain, top_at, top_at - Vec3::Y * 0.12, 0.005, 3, rgb(160, 140, 100));
        let colors = [
            rgb(86, 120, 60),
            rgb(130, 110, 160),
            rgb(150, 130, 60),
            rgb(70, 100, 70),
            rgb(160, 90, 70),
        ];
        plain.lathe(
            top_at - Vec3::Y * (0.12 + len),
            &[
                (0.0, 0.03),
                (0.03, 0.12),
                (len * 0.35, 0.1),
                (len * 0.75, 0.035),
                (len * 0.8, 0.02),
                (len * 0.86, 0.03),
                (len, 0.045),
            ],
            7,
            colors[k as usize % 5],
        );
        // Sprigs sticking out of the bunch.
        for j in 0..4 {
            let a = j as f32 * 1.6 + k as f32;
            let from = top_at - Vec3::Y * (0.14 + len * 0.6);
            let to = top_at + vec3(a.cos() * 0.13, -(0.16 + len), a.sin() * 0.13);
            tube(&mut plain, from, to, 0.012, 3, tone(colors[(k as usize + 1) % 5], 1.2));
        }
    }

    // The model of the planets under the roof: brass rings round a glowing
    // sun, a little world on each.
    tube(
        &mut iron,
        orrery + Vec3::Y * 0.1,
        vec3(orrery.x, APEX - (APEX - WALL_TOP) * orrery.x / HX - 0.1, orrery.z),
        0.008,
        4,
        IRON,
    );
    ball(&mut glow, orrery, Vec3::splat(0.15), 12, rgb(255, 214, 130));
    halos.push((orrery, 0.6, Color::new(1.0, 0.8, 0.45, 0.5)));
    let worlds = [
        (0.36f32, 0.05f32, rgb(190, 110, 70), 0.3f32),
        (0.58, 0.07, rgb(70, 130, 200), -0.22),
        (0.82, 0.1, rgb(214, 170, 110), 0.16),
        (1.06, 0.065, rgb(110, 200, 170), -0.12),
    ];
    for (k, (radius, size, color, tilt)) in worlds.into_iter().enumerate() {
        let u = vec3(tilt.cos(), tilt.sin(), 0.0);
        let v = Vec3::Z;
        ring(&mut brass, orrery, (u, v), radius, 0.007, if detailed { 24 } else { 12 }, BRASS_C);
        let a = k as f32 * 2.3 + 0.6;
        let at = orrery + (u * a.cos() + v * a.sin()) * radius;
        ball(&mut plain, at, Vec3::splat(size), 10, color);
        if k == 2 {
            ring(
                &mut brass,
                at,
                (Vec3::X, vec3(0.0, 0.3, 1.0).normalize()),
                size * 1.7,
                0.006,
                12,
                rgb(226, 200, 150),
            );
        }
    }

    // The potions: three crooked shelves each side of the window, crowded
    // with bottles.
    for s in [-1.0f32, 1.0] {
        for (j, y) in [0.95f32, 1.55, 2.15].into_iter().enumerate() {
            let tilt = (hash(j as i32, s as i32, 97) - 0.5) * 0.09;
            let (x0, x1) = (s * 1.75, s * (4.2 - j as f32 * 0.15));
            let (a, b) = (vec3(x0, y + tilt, -HZ + 0.02), vec3(x1, y - tilt, -HZ + 0.02));
            plank(&mut timber, a, b, Vec3::Z * 0.3, 0.035, OAK);
            for t in [0.12f32, 0.88] {
                let p = a.lerp(b, t);
                tube(
                    &mut iron,
                    p + vec3(0.0, -0.26, 0.01),
                    p + vec3(0.0, -0.01, 0.26),
                    0.012,
                    4,
                    IRON,
                );
            }
            let count = if detailed {
                9
            } else if medium {
                7
            } else {
                5
            } - j;
            for k in 0..count {
                let t = (k as f32 + 0.5) / count as f32;
                let id = k + j * 11 + if s > 0.0 { 40 } else { 0 };
                let wob = hash(id as i32, 2, 97);
                let at = a.lerp(b, 0.06 + 0.88 * t) + vec3(0.0, 0.036, 0.1 + wob * 0.12);
                if s > 0.0 && j == 1 && k % 3 == 2 {
                    // A jar of something pale, among the potions.
                    plain.lathe(
                        at,
                        &[(0.0, 0.06), (0.16, 0.06), (0.17, 0.045), (0.19, 0.05)],
                        segs.min(10),
                        rgb(150, 170, 150),
                    );
                    plain.lathe(
                        at + Vec3::Y * 0.19,
                        &[(0.0, 0.055), (0.02, 0.055), (0.025, 0.0)],
                        segs.min(10),
                        rgb(110, 80, 50),
                    );
                    continue;
                }
                let color = potion(&mut glow, &mut plain, at, id, segs.min(10));
                if k % 2 == 0 {
                    halos.push((at + Vec3::Y * 0.07, 0.16, fade(color, 0.42)));
                }
            }
        }
        // A barrel under the shelves on one side, a chest on the other.
        if s < 0.0 {
            let at = vec3(-3.3, 0.0, -HZ + 0.42);
            timber.lathe(
                at,
                &[(0.0, 0.26), (0.2, 0.32), (0.45, 0.34), (0.7, 0.32), (0.9, 0.26)],
                segs,
                OAK,
            );
            for y in [0.12f32, 0.45, 0.78] {
                let r = 0.3 + 0.045 * (1.0 - ((y - 0.45) / 0.33).powi(2));
                iron.lathe(at + Vec3::Y * (y - 0.02), &[(0.0, r), (0.04, r)], segs, IRON);
            }
            let color = potion(&mut glow, &mut plain, at + vec3(0.05, 0.9, 0.0), 3, segs.min(10));
            halos.push((at + vec3(0.05, 0.98, 0.0), 0.2, fade(color, 0.45)));
        } else {
            let at = vec3(3.1, 0.0, -HZ + 0.4);
            timber.cuboid(at + Vec3::Y * 0.25, vec3(1.0, 0.5, 0.55), 0.0, OAK_DARK, 1.0);
            let first = timber.len();
            tube(
                &mut timber,
                at + vec3(-0.5, 0.5, 0.0),
                at + vec3(0.5, 0.5, 0.0),
                0.275,
                10,
                OAK_DARK,
            );
            for v in &mut timber.vertices[first..] {
                v.position.y = 0.5 + (v.position.y - 0.5).max(0.0) * 0.6;
            }
            for dx in [-0.5f32, -0.3, 0.3, 0.5] {
                iron.cuboid(at + vec3(dx, 0.26, 0.0), vec3(0.05, 0.53, 0.57), 0.0, IRON, 1.0);
            }
            brass.cuboid(at + vec3(0.0, 0.44, 0.285), vec3(0.1, 0.12, 0.02), 0.0, BRASS_C, 1.0);
        }
    }

    // The cat on the window seat, on its cushion, watching the room.
    let seat = vec3(0.55, SILL, -HZ - 0.22);
    cushion(&mut cloth, seat + Vec3::Y * 0.04, vec3(0.5, 0.08, 0.36), 0.0, rgb(120, 40, 130));
    cat(&mut plain, &mut glow, seat + Vec3::Y * 0.08, Vec3::Z, segs.min(10));
    // A candle and two books at the other end of the seat.
    let f = candle(&mut plain, &mut glow, vec3(-0.75, SILL, -HZ - 0.15), 0.16, 0.022);
    halos.push((f, 0.2, Color::new(1.0, 0.75, 0.4, 0.5)));
    plank(
        &mut plain,
        vec3(-0.6, SILL, -HZ - 0.35),
        vec3(-0.3, SILL, -HZ - 0.3),
        Vec3::Z * 0.22,
        0.05,
        rgb(60, 80, 130),
    );
    plank(
        &mut plain,
        vec3(-0.57, SILL + 0.05, -HZ - 0.33),
        vec3(-0.31, SILL + 0.05, -HZ - 0.33),
        Vec3::Z * 0.2,
        0.04,
        rgb(130, 40, 44),
    );

    // The hearth: a chimney breast of stone, a deep firebox, an oak
    // mantel, the cauldron hanging over the fire.
    let fz = HZ - BREAST_OUT;
    for (x0, x1, y0, y1) in [
        (-BREAST, -FIRE_W, 0.0, WALL_TOP),
        (FIRE_W, BREAST, 0.0, WALL_TOP),
        (-FIRE_W, FIRE_W, FIRE_H, WALL_TOP),
    ] {
        let first = stone_mb.len();
        stone_mb.grid(
            vec3(x1, y0, fz),
            vec3(x0 - x1, 0.0, 0.0),
            vec3(0.0, y1 - y0, 0.0),
            ((x1 - x0) / c).ceil() as u32,
            ((y1 - y0) / c).ceil() as u32,
            tone(STONE, 1.08),
            0.5,
        );
        for v in &mut stone_mb.vertices[first..] {
            v.uv = vec2(v.position.x + 0.37, -v.position.y) * 0.5;
        }
    }
    for s in [-1.0f32, 1.0] {
        let p = |y: f32, z: f32| vec3(s * BREAST, y, z);
        for j in 0..4 {
            let (y0, y1) = (WALL_TOP * j as f32 / 4.0, WALL_TOP * (j + 1) as f32 / 4.0);
            slab(&mut stone_mb, [p(y0, fz), p(y0, HZ), p(y1, HZ), p(y1, fz)], Vec3::X * s, STONE);
        }
        // The firebox's cheeks, black with soot.
        let q = |y: f32, z: f32| vec3(s * FIRE_W, y, z);
        face(
            &mut plain,
            [q(0.0, fz), q(0.0, HZ + 0.7), q(FIRE_H, HZ + 0.7), q(FIRE_H, fz)],
            [Vec2::ZERO; 4],
            -Vec3::X * s,
            rgb(52, 44, 44),
        );
    }
    let soot = rgb(40, 34, 36);
    face(
        &mut plain,
        [
            vec3(-FIRE_W, 0.0, HZ + 0.7),
            vec3(FIRE_W, 0.0, HZ + 0.7),
            vec3(FIRE_W, FIRE_H, HZ + 0.7),
            vec3(-FIRE_W, FIRE_H, HZ + 0.7),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Z,
        soot,
    );
    face(
        &mut plain,
        [
            vec3(-FIRE_W, FIRE_H, fz),
            vec3(FIRE_W, FIRE_H, fz),
            vec3(FIRE_W, FIRE_H, HZ + 0.7),
            vec3(-FIRE_W, FIRE_H, HZ + 0.7),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Y,
        soot,
    );
    face(
        &mut plain,
        [
            vec3(-FIRE_W, 0.012, fz - 0.3),
            vec3(FIRE_W, 0.012, fz - 0.3),
            vec3(FIRE_W, 0.012, HZ + 0.7),
            vec3(-FIRE_W, 0.012, HZ + 0.7),
        ],
        [Vec2::ZERO; 4],
        Vec3::Y,
        rgb(70, 64, 70),
    );
    // The lintel's keystone and the mantel on its corbels.
    stone_mb.cuboid(
        vec3(0.0, FIRE_H + 0.12, fz - 0.02),
        vec3(2.0 * FIRE_W + 0.5, 0.24, 0.06),
        0.0,
        tone(STONE, 1.2),
        0.5,
    );
    stone_mb.cuboid(
        vec3(0.0, FIRE_H + 0.14, fz - 0.05),
        vec3(0.3, 0.32, 0.08),
        0.0,
        tone(STONE, 1.25),
        0.5,
    );
    let mantel = FIRE_H + 0.42;
    timber.cuboid(
        vec3(0.0, mantel - 0.07, fz - 0.14),
        vec3(2.0 * BREAST + 0.3, 0.14, 0.4),
        0.0,
        OAK,
        1.0,
    );
    for s in [-1.0f32, 1.0] {
        stone_mb.cuboid(
            vec3(s * (BREAST - 0.2), mantel - 0.25, fz - 0.09),
            vec3(0.2, 0.22, 0.18),
            0.0,
            tone(STONE, 1.15),
            0.5,
        );
    }
    // The fire, the bar across the firebox, the chain and the cauldron.
    let mut flames = MeshBuilder::default();
    fire(&mut plain, &mut flames, vec3(0.0, 0.02, HZ + 0.15), -Vec3::Z, 0.9);
    halos.push((vec3(0.0, 0.3, HZ - 0.1), 0.6, Color::new(1.0, 0.5, 0.15, 0.4)));
    tube(
        &mut iron,
        vec3(-FIRE_W, FIRE_H - 0.12, cauldron.z),
        vec3(FIRE_W, FIRE_H - 0.12, cauldron.z),
        0.02,
        5,
        IRON,
    );
    tube(
        &mut iron,
        cauldron + Vec3::Y * 0.52,
        vec3(cauldron.x, FIRE_H - 0.12, cauldron.z),
        0.012,
        4,
        IRON,
    );
    iron.lathe(
        cauldron - Vec3::Y * 0.26,
        &[
            (0.0, 0.0),
            (0.02, 0.2),
            (0.1, 0.33),
            (0.24, 0.38),
            (0.38, 0.35),
            (0.45, 0.3),
            (0.47, 0.33),
            (0.5, 0.33),
            (0.5, 0.29),
        ],
        segs.max(12),
        rgb(46, 46, 54),
    );
    ring(&mut iron, cauldron + Vec3::Y * 0.24, (Vec3::X, Vec3::Y), 0.3, 0.012, 12, IRON);
    let brew = cauldron + Vec3::Y * 0.2;
    let fumes = Motes {
        motion: 1.0,
        velocity: vec3(0.0, 0.26, -0.03),
        life: 4.5,
        swirl: 0.22,
        rate: 1.2,
        growth: 2.2,
        ..Motes::DRIFT
    };
    let green = [Color::new(0.25, 1.0, 0.45, 0.06)];
    kit.float(living::motes_from(fumes, &[brew], 34, (0.07, 0.14), &green));
    let boil = Motes { shape: 1.0, velocity: vec3(0.0, 0.3, 0.0), life: 0.9, growth: 1.2, ..fumes };
    let pale = [Color::new(0.5, 1.0, 0.6, 0.8)];
    kit.float(living::motes_from(boil, &[brew], 12, (0.008, 0.02), &pale));
    glow.disc(brew, 0.3, segs.max(12), rgb(70, 240, 120));
    for k in 0..7 {
        let a = k as f32 * 2.4;
        let d = 0.07 + 0.2 * hash(k, 0, 98);
        let size = 0.02 + 0.03 * hash(k, 1, 98);
        ball(
            &mut glow,
            brew + vec3(a.cos() * d, 0.0, a.sin() * d),
            Vec3::splat(size),
            6,
            rgb(170, 255, 190),
        );
    }
    halos.push((brew + vec3(0.0, 0.1, -0.2), 0.55, Color::new(0.3, 1.0, 0.45, 0.5)));
    // Steam: green at the brew, violet as it rises out into the room.
    let mut steam = MeshBuilder::default();
    for k in 0..if medium { 7 } else { 4 } {
        let t = k as f32 / 6.0;
        let at = brew
            + vec3((k as f32 * 1.9).sin() * 0.12 * (0.4 + t), 0.12 + t * 0.95, -0.12 - t * 0.5);
        let size = 0.2 + t * 0.3;
        let color =
            Color::new(0.3 + 0.45 * t, 1.0 - 0.6 * t, 0.5 + 0.5 * t, 0.34 * (1.0 - t * 0.75));
        steam.quad(
            [
                at + vec3(-size, -size, 0.0),
                at + vec3(size, -size, 0.0),
                at + vec3(size, size, 0.0),
                at + vec3(-size, size, 0.0),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            color,
        );
    }
    kit.add(flames, None, Surface::UNLIT, Layer::Solid);
    // On the mantel: candles, an hourglass, a little pile of books, a
    // potion; over it, a brass dial of the moon's faces.
    for (k, x) in [-1.5f32, -1.32, 1.25, 1.45, 1.6].into_iter().enumerate() {
        let f = candle(
            &mut plain,
            &mut glow,
            vec3(x, mantel, fz - 0.14 + (k % 2) as f32 * 0.06),
            0.12 + (k % 3) as f32 * 0.07,
            0.024,
        );
        if k % 2 == 0 {
            halos.push((f, 0.2, Color::new(1.0, 0.75, 0.4, 0.5)));
        }
    }
    let hg = vec3(-0.75, mantel, fz - 0.14);
    for y in [0.0f32, 0.26] {
        timber.lathe(hg + Vec3::Y * y, &[(0.0, 0.07), (0.02, 0.07)], 10, OAK_DARK);
    }
    glass.lathe(
        hg + Vec3::Y * 0.02,
        &[(0.0, 0.055), (0.07, 0.05), (0.12, 0.008), (0.17, 0.05), (0.24, 0.055)],
        10,
        rgb(170, 190, 200),
    );
    glow.lathe(
        hg + Vec3::Y * 0.021,
        &[(0.0, 0.05), (0.05, 0.045), (0.06, 0.0)],
        8,
        rgb(226, 190, 110),
    );
    for a in [0.5f32, 2.6, 4.7] {
        tube(
            &mut timber,
            hg + vec3(a.cos() * 0.06, 0.02, a.sin() * 0.06),
            hg + vec3(a.cos() * 0.06, 0.26, a.sin() * 0.06),
            0.006,
            3,
            OAK_DARK,
        );
    }
    plank(
        &mut plain,
        vec3(0.5, mantel, fz - 0.26),
        vec3(0.82, mantel, fz - 0.22),
        Vec3::Z * 0.22,
        0.05,
        rgb(40, 90, 70),
    );
    plank(
        &mut plain,
        vec3(0.53, mantel + 0.05, fz - 0.25),
        vec3(0.8, mantel + 0.05, fz - 0.26),
        Vec3::Z * 0.2,
        0.04,
        rgb(100, 60, 120),
    );
    let color =
        potion(&mut glow, &mut plain, vec3(0.66, mantel + 0.09, fz - 0.15), 7, segs.min(10));
    halos.push((vec3(0.66, mantel + 0.18, fz - 0.15), 0.18, fade(color, 0.45)));
    let dial = vec3(0.0, 2.72, fz - 0.03);
    disc_facing(&mut brass, dial, -Vec3::Z, 0.48, 24, BRASS_C);
    disc_facing(&mut plain, dial - Vec3::Z * 0.006, -Vec3::Z, 0.42, 24, rgb(24, 26, 60));
    disc_facing(&mut glow, dial - Vec3::Z * 0.012, -Vec3::Z, 0.1, 16, rgb(255, 236, 170));
    for k in 0..8 {
        // The moon waxing and waning round the dial.
        let a = k as f32 * TAU / 8.0 + PI / 2.0;
        let at = dial + vec3(a.cos(), a.sin(), 0.0) * 0.29 - Vec3::Z * 0.012;
        disc_facing(&mut glow, at, -Vec3::Z, 0.06, 12, rgb(226, 226, 240));
        let phase = (k as f32 / 4.0 - 1.0) * 0.1;
        if k != 0 {
            let shade = if k == 4 { 0.062 } else { 0.058 };
            disc_facing(
                &mut plain,
                at + vec3(phase.signum() * (0.1 - phase.abs()) * 0.8, 0.0, -0.004),
                -Vec3::Z,
                shade,
                12,
                rgb(24, 26, 60),
            );
        }
    }
    ring(
        &mut brass,
        dial - Vec3::Z * 0.01,
        (Vec3::X, Vec3::Y),
        0.45,
        0.014,
        24,
        tone(BRASS_C, 1.15),
    );
    tube(
        &mut brass,
        dial - Vec3::Z * 0.02,
        dial + vec3(0.14, 0.2, -0.02),
        0.008,
        4,
        tone(BRASS_C, 1.2),
    );

    // Beside the hearth: a tall case of books and scrolls on one side,
    // the wood pile and the broom on the other.
    let (bx0, bx1) = (1.95, 4.15);
    let bz = HZ - 0.34;
    for x in [bx0, bx1] {
        timber.cuboid(vec3(x, 1.2, bz + 0.15), vec3(0.06, 2.4, 0.38), 0.0, OAK_DARK, 1.0);
    }
    timber.cuboid(
        vec3((bx0 + bx1) / 2.0, 1.2, HZ - 0.02),
        vec3(bx1 - bx0, 2.4, 0.03),
        0.0,
        tone(OAK_DARK, 0.6),
        1.0,
    );
    timber.cuboid(
        vec3((bx0 + bx1) / 2.0, 2.45, bz + 0.13),
        vec3(bx1 - bx0 + 0.16, 0.1, 0.44),
        0.0,
        OAK_DARK,
        1.0,
    );
    let shelves = if medium { 5 } else { 4 };
    let mut books = MeshBuilder::default();
    for j in 0..shelves {
        let y = 0.08 + j as f32 * 2.3 / shelves as f32;
        timber.cuboid(
            vec3((bx0 + bx1) / 2.0, y - 0.02, bz + 0.15),
            vec3(bx1 - bx0, 0.04, 0.36),
            0.0,
            OAK,
            1.0,
        );
        bookshelf_row(
            &mut books,
            vec3(bx1 - 0.04, y, bz + 0.3),
            -Vec3::X,
            -Vec3::Z,
            bx1 - bx0 - 0.5 - (j % 2) as f32 * 0.3,
            j,
        );
        if j % 2 == 1 {
            let at = vec3(bx0 + 0.25, y, bz + 0.12);
            let color = potion(&mut glow, &mut plain, at, j as usize + 20, segs.min(10));
            halos.push((at + Vec3::Y * 0.08, 0.16, fade(color, 0.42)));
        }
    }
    bake.put(kit, books, None, Some(SATIN));
    for k in 0..if medium { 9 } else { 5 } {
        let row = k / 4;
        let x = -3.6 + (k % 4) as f32 * 0.2 + row as f32 * 0.1;
        let y = 0.09 + row as f32 * 0.17;
        let log = rgb(110, 76, 50);
        tube(&mut plain, vec3(x, y, HZ - 0.08), vec3(x, y, HZ - 0.58), 0.09, 7, log);
        disc_facing(&mut plain, vec3(x, y, HZ - 0.581), -Vec3::Z, 0.088, 7, rgb(190, 150, 100));
    }
    // The broom: a rough handle, a bundle of twigs bound with cord.
    let (foot, head) = (vec3(-2.3, 0.0, HZ - 0.5), vec3(-2.05, 1.75, HZ - 0.08));
    let dir = (head - foot).normalize_or_zero();
    tube(&mut timber, foot + dir * 0.4, head, 0.018, 5, OAK);
    let first = plain.len();
    plain.lathe(
        Vec3::ZERO,
        &[(0.0, 0.14), (0.3, 0.07), (0.42, 0.035), (0.5, 0.03)],
        8,
        rgb(176, 140, 80),
    );
    let rot = Quat::from_rotation_arc(Vec3::Y, dir);
    for v in &mut plain.vertices[first..] {
        v.position = foot + rot * v.position;
        let n = rot * v.normal.truncate();
        v.normal = n.extend(0.0);
    }
    ring(
        &mut plain,
        foot + dir * 0.4,
        (rot * Vec3::X, rot * Vec3::Z),
        0.042,
        0.008,
        8,
        rgb(90, 60, 40),
    );

    // The great book on its lectern by the left wall, signs of light
    // rising from its pages.
    let lc = lectern;
    timber.cuboid(lc + Vec3::Y * 0.05, vec3(0.6, 0.1, 0.7), 0.0, OAK_DARK, 1.0);
    timber.cuboid(lc + Vec3::Y * 0.13, vec3(0.44, 0.06, 0.52), 0.0, OAK, 1.0);
    timber.lathe(
        lc + Vec3::Y * 0.16,
        &[
            (0.0, 0.14),
            (0.06, 0.1),
            (0.14, 0.075),
            (0.45, 0.06),
            (0.52, 0.1),
            (0.6, 0.075),
            (0.88, 0.065),
            (0.96, 0.13),
            (1.0, 0.13),
        ],
        8,
        OAK,
    );
    let desk = lc + vec3(0.0, 1.2, 0.0);
    let slope = vec3(0.5, -0.24, 0.0);
    plank(
        &mut timber,
        desk + vec3(-0.25, 0.12, -0.45),
        desk + vec3(-0.25, 0.12, 0.45),
        slope,
        0.05,
        OAK,
    );
    timber.cuboid(desk + vec3(0.25, -0.09, 0.0), vec3(0.04, 0.07, 0.9), 0.0, OAK_DARK, 1.0);
    let up = vec3(0.24, 0.5, 0.0).normalize();
    let page = |z0: f32, z1: f32, lift: f32, color: Color, mb: &mut MeshBuilder| {
        plank(
            mb,
            desk + vec3(-0.2, 0.15, z0) + up * lift,
            desk + vec3(-0.2, 0.15, z1) + up * lift,
            slope * 0.8,
            0.02,
            color,
        );
    };
    page(-0.36, 0.36, 0.0, rgb(110, 30, 40), &mut plain);
    page(-0.34, -0.005, 0.02, rgb(226, 212, 176), &mut plain);
    page(0.005, 0.34, 0.02, rgb(232, 218, 182), &mut plain);
    // Lines of writing that glow on the pages.
    let mut runes_mb = MeshBuilder::default();
    let on_page = |x: f32, z: f32| desk + vec3(-0.2, 0.15, z) + slope * 0.8 * x + up * 0.05;
    for side in [-1.0f32, 1.0] {
        for k in 0..5 {
            let x = 0.14 + k as f32 * 0.16;
            let (z0, z1) = (side * 0.04, side * (0.3 - (k % 2) as f32 * 0.06));
            face(
                &mut glow,
                [on_page(x, z0), on_page(x, z1), on_page(x + 0.05, z1), on_page(x + 0.05, z0)],
                [Vec2::ZERO; 4],
                up,
                rgb(255, 214, 110),
            );
        }
    }
    halos.push((desk + vec3(0.05, 0.3, 0.0), 0.5, Color::new(1.0, 0.85, 0.4, 0.4)));
    let risen = if medium { 9 } else { 5 };
    for k in 0..risen {
        let t = k as f32 / (risen - 1) as f32;
        let a = k as f32 * 1.7;
        let at = desk
            + vec3(
                0.02 + 0.1 * a.cos() * (0.4 + t),
                0.34 + t * 1.25,
                0.26 * a.sin() * (0.5 + t * 0.5),
            );
        let size = 0.075 + 0.03 * (1.0 - t);
        let cell_uv = vec2((k % 4) as f32, ((k * 3 + 1) % 4) as f32) * 0.25;
        let color = Color::new(1.0, 0.86 - 0.2 * t, 0.42 + 0.3 * t, 0.95 - 0.7 * t);
        runes_mb.quad(
            [
                at + vec3(0.0, -size, -size),
                at + vec3(0.0, -size, size),
                at + vec3(0.0, size, size),
                at + vec3(0.0, size, -size),
            ],
            [
                cell_uv + vec2(0.0, 0.25),
                cell_uv + vec2(0.25, 0.25),
                cell_uv + vec2(0.25, 0.0),
                cell_uv,
            ],
            color,
        );
    }
    // A tall iron candle stand each side of the lectern.
    for s in [-1.0f32, 1.0] {
        let at = vec3(-HX + 0.3, 0.0, s * 0.95);
        iron.lathe(
            at,
            &[
                (0.0, 0.16),
                (0.02, 0.16),
                (0.05, 0.03),
                (0.6, 0.016),
                (0.64, 0.035),
                (0.68, 0.016),
                (1.3, 0.014),
                (1.32, 0.08),
                (1.34, 0.085),
            ],
            10,
            IRON,
        );
        let f = candle(&mut plain, &mut glow, at + Vec3::Y * 1.34, 0.22, 0.03);
        halos.push((f, 0.24, Color::new(1.0, 0.75, 0.4, 0.5)));
    }
    // The rug before it: midnight blue, sewn with stars.
    let mut rug = MeshBuilder::default();
    let (rx0, rx1, rz) = (-HX + 0.25, -3.25, 1.75);
    rug.grid(
        vec3(rx0, 0.006, rz),
        vec3(rx1 - rx0, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * rz),
        6,
        10,
        WHITE,
        1.0,
    );
    for v in &mut rug.vertices {
        v.uv = vec2((v.position.z + rz) / (2.0 * rz), (v.position.x - rx0) / (rx1 - rx0));
    }
    bake.put(kit, rug, rug_tex, None);

    // The hat and the cloak on their peg, the staff leaning by them.
    let peg = vec3(-HX + 0.05, 1.86, -2.25);
    tube(&mut timber, peg, peg + Vec3::X * 0.2, 0.02, 5, OAK_DARK);
    let violet = rgb(70, 40, 120);
    sheet(
        &mut cloth,
        (if detailed { 12 } else { 6 }, if detailed { 8 } else { 4 }),
        |u, v| {
            let spread = 0.1 + 0.34 * v.powf(0.7);
            peg + vec3(
                0.13 + 0.05 * (u * TAU * 2.5).sin() * v + 0.05 * v,
                -0.06 - 1.5 * v,
                (u - 0.5) * 2.0 * spread,
            )
        },
        Vec3::X,
        violet,
    );
    let hat = peg + vec3(0.17, 0.0, 0.0);
    let first = cloth.len();
    cloth.lathe(
        hat,
        &[
            (0.0, 0.3),
            (0.012, 0.31),
            (0.02, 0.17),
            (0.12, 0.14),
            (0.3, 0.09),
            (0.48, 0.045),
            (0.62, 0.0),
        ],
        segs,
        tone(violet, 1.25),
    );
    for v in &mut cloth.vertices[first..] {
        // The point flops over, and the whole hat tips on its peg.
        let h = (v.position.y - hat.y).max(0.0);
        v.position.z += 0.55 * h * h;
        v.position.x += 0.22 * h - 0.05;
        v.position.y -= (v.position.x - hat.x).max(0.0) * 0.35;
    }
    brass.lathe(hat + vec3(-0.045, 0.03, 0.001), &[(0.0, 0.172), (0.05, 0.162)], segs, BRASS_C);
    let (foot, tip) = (vec3(-HX + 0.42, 0.0, -1.6), vec3(-HX + 0.08, 1.95, -1.72));
    let staff: Vec<Vec3> = (0..=6)
        .map(|k| {
            let t = k as f32 / 6.0;
            foot.lerp(tip, t) + vec3(0.0, 0.0, 0.025 * (t * 9.0).sin())
        })
        .collect();
    bent(&mut timber, &staff, 0.022, 6, OAK);
    let gem = tip + vec3(-0.01, 0.1, 0.0);
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0;
        let out = vec3(a.cos() * 0.6, 0.0, a.sin()) * 0.06;
        bent(
            &mut timber,
            &[tip - Vec3::Y * 0.03, tip + out + Vec3::Y * 0.06, gem + out * 0.6 + Vec3::Y * 0.06],
            0.009,
            4,
            OAK,
        );
    }
    glow.lathe(
        gem - Vec3::Y * 0.075,
        &[(0.0, 0.0), (0.06, 0.04), (0.15, 0.0)],
        6,
        rgb(130, 230, 255),
    );
    halos.push((gem, 0.3, Color::new(0.4, 0.8, 1.0, 0.55)));

    // The alchemist's bench by the right wall.
    let (bc, bh) = bench;
    plank(
        &mut timber,
        bc + vec3(-0.34, -0.06, -bh),
        bc + vec3(-0.34, -0.06, bh),
        Vec3::X * 0.68,
        0.06,
        OAK,
    );
    for (dx, dz) in [(-0.26f32, -1.0f32), (0.26, -1.0), (-0.26, 1.0), (0.26, 1.0)] {
        timber.cuboid(
            vec3(bc.x + dx, bc.y / 2.0 - 0.03, bc.z + dz * (bh - 0.12)),
            vec3(0.09, bc.y - 0.06, 0.09),
            0.0,
            OAK_DARK,
            1.0,
        );
    }
    timber.cuboid(vec3(bc.x, 0.2, bc.z), vec3(0.05, 0.06, 2.0 * bh - 0.3), 0.0, OAK_DARK, 1.0);
    let glassy = rgb(160, 190, 200);
    // A retort on a ring over a spirit flame, its beak dripping into a
    // flask.
    let rt = bc + vec3(0.0, 0.3, -1.0);
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0;
        tube(
            &mut iron,
            rt + vec3(a.cos() * 0.09, -0.06, a.sin() * 0.09),
            bc + vec3(a.cos() * 0.13, 0.0, -1.0 + a.sin() * 0.13),
            0.007,
            3,
            IRON,
        );
    }
    ring(&mut iron, rt - Vec3::Y * 0.06, (Vec3::X, Vec3::Z), 0.09, 0.007, 8, IRON);
    ball(&mut glass, rt + Vec3::Y * 0.03, Vec3::splat(0.1), 10, glassy);
    ball(&mut glow, rt, vec3(0.085, 0.06, 0.085), 8, POTIONS[1]);
    bent(
        &mut glass,
        &[
            rt + vec3(0.0, 0.11, 0.0),
            rt + vec3(0.0, 0.17, 0.05),
            rt + vec3(0.0, 0.12, 0.2),
            rt + vec3(0.0, -0.08, 0.42),
        ],
        0.02,
        6,
        glassy,
    );
    brass.lathe(
        bc + vec3(0.0, 0.0, -1.0),
        &[(0.0, 0.05), (0.05, 0.05), (0.07, 0.015), (0.1, 0.015)],
        8,
        BRASS_C,
    );
    ball(&mut glow, bc + vec3(0.0, 0.15, -1.0), vec3(0.02, 0.05, 0.02), 6, rgb(110, 170, 255));
    let color = potion(&mut glow, &mut plain, bc + vec3(0.0, 0.0, -0.56), 10, segs.min(10));
    halos.push((bc + vec3(0.0, 0.1, -0.56), 0.2, fade(color, 0.45)));
    // A coil of glass with a green liquor running through it, between two
    // flasks.
    let coil: Vec<Vec3> = (0..=if detailed { 40 } else { 20 })
        .map(|k| {
            let t = k as f32 / if detailed { 40.0 } else { 20.0 };
            let a = t * TAU * 5.0;
            bc + vec3(0.02 + a.cos() * 0.07, 0.12 + 0.36 * t, -0.1 + a.sin() * 0.07)
        })
        .collect();
    bent(&mut glow, &coil, 0.011, 4, POTIONS[0]);
    tube(&mut iron, bc + vec3(0.02, 0.0, -0.1), bc + vec3(0.02, 0.56, -0.1), 0.008, 4, IRON);
    brass.lathe(
        bc + vec3(0.02, 0.0, -0.1),
        &[(0.0, 0.09), (0.015, 0.09), (0.03, 0.02)],
        10,
        BRASS_C,
    );
    bent(
        &mut glow,
        &[coil[coil.len() - 1], bc + vec3(0.02, 0.52, 0.06), bc + vec3(0.02, 0.36, 0.24)],
        0.011,
        4,
        POTIONS[0],
    );
    let big = bc + vec3(0.02, 0.0, 0.28);
    glass.lathe(
        big,
        &[
            (0.0, 0.05),
            (0.02, 0.1),
            (0.1, 0.14),
            (0.2, 0.11),
            (0.27, 0.035),
            (0.4, 0.03),
            (0.41, 0.04),
        ],
        segs.min(12),
        glassy,
    );
    glow.lathe(
        big + Vec3::Y * 0.004,
        &[(0.0, 0.045), (0.02, 0.092), (0.1, 0.132), (0.15, 0.125), (0.151, 0.0)],
        segs.min(12),
        POTIONS[0],
    );
    halos.push((big + Vec3::Y * 0.1, 0.3, fade(POTIONS[0], 0.5)));
    // A copper alembic, a rack of phials, a mortar, scales.
    let al = bc + vec3(0.06, 0.0, 0.82);
    let copper = rgb(200, 112, 64);
    brass.lathe(
        al,
        &[
            (0.0, 0.1),
            (0.03, 0.13),
            (0.16, 0.13),
            (0.2, 0.08),
            (0.24, 0.1),
            (0.3, 0.09),
            (0.36, 0.03),
            (0.38, 0.0),
        ],
        segs.min(12),
        copper,
    );
    bent(
        &mut brass,
        &[al + vec3(0.0, 0.3, -0.08), al + vec3(-0.02, 0.33, -0.2), al + vec3(-0.06, 0.1, -0.33)],
        0.014,
        5,
        copper,
    );
    if medium {
        let rack = bc + vec3(-0.2, 0.0, -0.3);
        plank(
            &mut timber,
            rack + vec3(-0.04, 0.09, -0.2),
            rack + vec3(-0.04, 0.09, 0.2),
            Vec3::X * 0.08,
            0.015,
            OAK,
        );
        for s in [-0.2f32, 0.2] {
            timber.cuboid(rack + vec3(0.0, 0.05, s), vec3(0.08, 0.1, 0.015), 0.0, OAK_DARK, 1.0);
        }
        for k in 0..5 {
            let at = rack + vec3(0.0, 0.02, -0.15 + k as f32 * 0.075);
            glow.lathe(at, &[(0.0, 0.0), (0.012, 0.014), (0.1, 0.014)], 6, POTIONS[(k + 1) % 6]);
            glass.lathe(
                at + Vec3::Y * 0.1,
                &[(0.0, 0.014), (0.05, 0.014), (0.052, 0.017)],
                6,
                glassy,
            );
        }
        let mortar = bc + vec3(-0.18, 0.0, 0.62);
        plain.lathe(
            mortar,
            &[(0.0, 0.05), (0.02, 0.05), (0.09, 0.08), (0.1, 0.07), (0.04, 0.03)],
            10,
            rgb(190, 186, 180),
        );
        tube(
            &mut plain,
            mortar + vec3(0.0, 0.05, 0.0),
            mortar + vec3(0.06, 0.17, 0.05),
            0.014,
            5,
            rgb(214, 210, 200),
        );
        let sc = bc + vec3(-0.16, 0.0, 1.08);
        brass.lathe(
            sc,
            &[(0.0, 0.07), (0.015, 0.07), (0.03, 0.012), (0.3, 0.01), (0.32, 0.02)],
            8,
            BRASS_C,
        );
        tube(&mut brass, sc + vec3(0.0, 0.3, -0.16), sc + vec3(0.0, 0.3, 0.16), 0.006, 4, BRASS_C);
        for (dz, drop) in [(-0.16f32, 0.17f32), (0.16, 0.2)] {
            let pan = sc + vec3(0.0, 0.3 - drop, dz);
            brass.lathe(pan, &[(0.0, 0.0), (0.01, 0.045), (0.02, 0.055)], 8, BRASS_C);
            for a in [0.0f32, 2.1, 4.2] {
                tube(
                    &mut brass,
                    pan + vec3(a.cos() * 0.05, 0.02, a.sin() * 0.05),
                    sc + vec3(0.0, 0.3, dz),
                    0.002,
                    3,
                    BRASS_C,
                );
            }
        }
    }
    // A shelf of jars over the bench.
    let sy = 1.95;
    plank(
        &mut timber,
        vec3(HX - 0.3, sy, bc.z - 1.2),
        vec3(HX - 0.3, sy, bc.z + 1.2),
        Vec3::X * 0.29,
        0.035,
        OAK,
    );
    for z in [bc.z - 0.95, bc.z + 0.95] {
        tube(
            &mut iron,
            vec3(HX - 0.02, sy - 0.26, z),
            vec3(HX - 0.28, sy - 0.01, z),
            0.012,
            4,
            IRON,
        );
    }
    let jars = if medium { 8 } else { 5 };
    for k in 0..jars {
        let at = vec3(HX - 0.16, sy + 0.036, bc.z - 1.05 + 2.1 * k as f32 / (jars - 1) as f32);
        if k % 3 == 1 {
            let color = potion(&mut glow, &mut plain, at, k as usize + 30, segs.min(10));
            halos.push((at + Vec3::Y * 0.08, 0.16, fade(color, 0.42)));
        } else {
            let h = 0.16 + (k % 2) as f32 * 0.06;
            let jar = [rgb(150, 170, 150), rgb(170, 150, 120), rgb(130, 150, 170)][k as usize % 3];
            plain.lathe(
                at,
                &[(0.0, 0.055), (h, 0.055), (h + 0.01, 0.04), (h + 0.03, 0.045)],
                segs.min(10),
                jar,
            );
            plain.lathe(
                at + Vec3::Y * (h + 0.03),
                &[(0.0, 0.05), (0.02, 0.05), (0.024, 0.0)],
                segs.min(10),
                rgb(110, 80, 50),
            );
            face(
                &mut plain,
                [
                    at + vec3(-0.057, h * 0.3, -0.03),
                    at + vec3(-0.057, h * 0.3, 0.03),
                    at + vec3(-0.057, h * 0.7, 0.03),
                    at + vec3(-0.057, h * 0.7, -0.03),
                ],
                [Vec2::ZERO; 4],
                -Vec3::X,
                rgb(226, 214, 180),
            );
        }
    }

    // The crystal ball on its clawed stand, on a little table under a
    // star-sewn cloth; the owl on its perch beside it.
    let tb = vec3(orb.x, 0.0, orb.z);
    cloth.lathe(
        tb,
        &[(0.12, 0.5), (0.4, 0.46), (0.8, 0.44), (0.84, 0.42), (0.85, 0.0)],
        segs.max(12),
        rgb(60, 36, 110),
    );
    brass.lathe(tb + Vec3::Y * 0.1, &[(0.0, 0.505), (0.03, 0.505)], segs.max(12), BRASS_C);
    timber.lathe(tb, &[(0.0, 0.2), (0.04, 0.2), (0.08, 0.05), (0.2, 0.05)], 8, OAK_DARK);
    let base = tb + Vec3::Y * 0.85;
    brass.lathe(
        base,
        &[(0.0, 0.13), (0.02, 0.13), (0.04, 0.06), (0.07, 0.05), (0.09, 0.08)],
        segs,
        BRASS_C,
    );
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        bent(
            &mut brass,
            &[
                base + d * 0.07 + Vec3::Y * 0.08,
                base + d * 0.17 + Vec3::Y * 0.16,
                base + d * 0.185 + Vec3::Y * 0.3,
                base + d * 0.14 + Vec3::Y * 0.4,
            ],
            0.012,
            5,
            BRASS_C,
        );
    }
    let first = glow.len();
    ball(&mut glow, orb, Vec3::splat(0.17), if detailed { 20 } else { 12 }, WHITE);
    for v in &mut glow.vertices[first..] {
        // Mist turning in the glass: violet, blue and white.
        let d = (v.position - orb) / 0.17;
        let swirl = fbm((d.x + d.y * 0.6) * 2.0 + 4.0, (d.z - d.y * 0.8) * 2.0 + 4.0, 64, 99, 3);
        let m = mix([0.3, 0.16, 0.75], [0.62, 0.86, 1.0], smooth(0.35, 0.7, swirl));
        let rim = 0.7 + 0.3 * d.x.min(0.0).abs();
        v.color =
            [(m[0] * rim * 255.0) as u8, (m[1] * rim * 255.0) as u8, (m[2] * 255.0) as u8, 255];
    }
    halos.push((orb, 0.55, Color::new(0.55, 0.5, 1.0, 0.55)));
    let perch = vec3(HX - 0.42, 1.55, 2.72);
    iron.lathe(
        vec3(perch.x, 0.0, perch.z),
        &[(0.0, 0.18), (0.02, 0.18), (0.05, 0.03), (1.52, 0.018)],
        10,
        IRON,
    );
    tube(&mut timber, perch - Vec3::Z * 0.2, perch + Vec3::Z * 0.2, 0.022, 6, OAK);
    owl(
        &mut plain,
        &mut glow,
        perch + Vec3::Y * 0.022,
        vec3(-1.0, 0.0, -0.3).normalize(),
        segs.min(12),
    );

    // The cut corners: a hanging sewn with stars in two of them, a
    // studded oak door in the third, a slit of a window in the fourth.
    let mut hangings = MeshBuilder::default();
    for (k, tint) in [(1usize, Color::new(1.0, 0.8, 0.9, 1.0)), (7, Color::new(0.8, 1.0, 0.9, 1.0))]
    {
        let w = &ws[k];
        let mid = w.start + w.along * w.length / 2.0 + w.inward * 0.03;
        let half = 0.5;
        sheet(
            &mut hangings,
            (4, 6),
            |u, v| {
                mid + w.along * (u - 0.5) * 2.0 * half
                    + Vec3::Y * (2.95 - 2.1 * v)
                    + w.inward * 0.015 * (u * 9.0 + v * 3.0).sin()
            },
            w.inward,
            tint,
        );
        let rod = mid + Vec3::Y * 2.97 + w.inward * 0.03;
        tube(
            &mut brass,
            rod - w.along * (half + 0.1),
            rod + w.along * (half + 0.1),
            0.016,
            5,
            BRASS_C,
        );
        for s in [-1.0f32, 1.0] {
            ball(&mut brass, rod + w.along * s * (half + 0.1), Vec3::splat(0.03), 6, BRASS_C);
        }
    }
    bake.put(kit, hangings, rug_tex, None);
    let w = &ws[3];
    let mid = w.start + w.along * w.length / 2.0 + w.inward * 0.03;
    let mut door = MeshBuilder::default();
    let (dw, dh) = (0.46, 1.6);
    let fan = if detailed { 10 } else { 5 };
    let dp = |x: f32, y: f32| mid + w.along * x + Vec3::Y * y;
    let duv = |x: f32, y: f32| vec2(x / 1.6 + 0.5, y / 1.6);
    door.quad(
        [dp(-dw, 0.0), dp(dw, 0.0), dp(dw, dh), dp(-dw, dh)],
        [duv(-dw, 0.0), duv(dw, 0.0), duv(dw, dh), duv(-dw, dh)],
        OAK,
    );
    for j in 0..fan {
        let (a0, a1) = (PI * j as f32 / fan as f32, PI * (j + 1) as f32 / fan as f32);
        let arc = |a: f32| (a.cos() * dw, dh + a.sin() * dw * 1.2);
        let ((x0, y0), (x1, y1)) = (arc(a0), arc(a1));
        let i = [
            door.push(dp(0.0, dh), duv(0.0, dh), w.inward, OAK),
            door.push(dp(x0, y0), duv(x0, y0), w.inward, OAK),
            door.push(dp(x1, y1), duv(x1, y1), w.inward, OAK),
        ];
        door.indices.extend_from_slice(&i);
        // The arch of dressed stones round the door's head.
        let o =
            |a: f32, r: f32| dp(a.cos() * dw * r, dh + a.sin() * dw * 1.2 * r) + w.inward * 0.03;
        slab(
            &mut stone_mb,
            [o(a0, 1.0), o(a1, 1.0), o(a1, 1.4), o(a0, 1.4)],
            w.inward,
            tone(STONE, if j % 2 == 0 { 1.2 } else { 1.05 }),
        );
    }
    for s in [-1.0f32, 1.0] {
        slab(
            &mut stone_mb,
            [dp(s * dw, 0.0), dp(s * dw * 1.4, 0.0), dp(s * dw * 1.4, dh), dp(s * dw, dh)]
                .map(|p| p + w.inward * 0.03),
            w.inward,
            tone(STONE, 1.15),
        );
    }
    bake.put(kit, door, planks_tex, Some(VARNISH));
    for y in [0.4f32, 1.35] {
        let hinge = dp(-dw + 0.02, y) + w.inward * 0.012;
        plank(
            &mut iron,
            hinge - Vec3::Y * 0.03,
            hinge + w.along * 0.6 - Vec3::Y * 0.015,
            Vec3::Y * 0.06,
            0.012,
            IRON,
        );
    }
    ring(
        &mut iron,
        dp(dw - 0.13, 0.95) + w.inward * 0.03,
        (w.along, Vec3::Y),
        0.06,
        0.009,
        10,
        IRON,
    );
    if medium {
        for j in 0..4 {
            for i in 0..3 {
                let at = dp(-0.28 + i as f32 * 0.28, 0.2 + j as f32 * 0.45) + w.inward * 0.004;
                ball(&mut iron, at, Vec3::splat(0.016), 6, IRON);
            }
        }
    }
    let w = &ws[5];
    let mid = w.start + w.along * w.length / 2.0;
    let slit = |x: f32, y: f32, out: f32| mid + w.along * x + Vec3::Y * y + w.inward * out;
    let mut sky = MeshBuilder::default();
    sky.quad(
        [
            slit(-0.11, 1.2, 0.012),
            slit(0.11, 1.2, 0.012),
            slit(0.11, 2.5, 0.012),
            slit(-0.11, 2.5, 0.012),
        ],
        [vec2(0.1, 0.5), vec2(0.13, 0.5), vec2(0.13, 0.05), vec2(0.1, 0.05)],
        WHITE,
    );
    kit.add(sky, night_tex, Surface::UNLIT, Layer::Solid);
    for (x, wide) in [(-0.2f32, 0.18f32), (0.2, 0.18)] {
        slab(
            &mut stone_mb,
            [
                slit(x - wide / 2.0, 1.1, 0.03),
                slit(x + wide / 2.0, 1.1, 0.03),
                slit(x + wide / 2.0, 2.62, 0.03),
                slit(x - wide / 2.0, 2.62, 0.03),
            ],
            w.inward,
            tone(STONE, 1.15),
        );
    }
    for y in [1.14f32, 2.56] {
        slab(
            &mut stone_mb,
            [
                slit(-0.29, y - 0.07, 0.035),
                slit(0.29, y - 0.07, 0.035),
                slit(0.29, y + 0.07, 0.035),
                slit(-0.29, y + 0.07, 0.035),
            ],
            w.inward,
            tone(STONE, 1.2),
        );
    }

    // The candles floating in the air, each with its flame.
    for (k, &at) in candles.iter().enumerate() {
        if !medium && k % 2 == 1 {
            continue;
        }
        let f = candle(&mut plain, &mut glow, at, 0.2 + (k % 3) as f32 * 0.05, 0.026);
        halos.push((f, 0.26, Color::new(1.0, 0.76, 0.4, 0.55)));
    }

    // Moonlight through the window: a shaft and its pool on the floor.
    if medium {
        let mut beams = MeshBuilder::default();
        let moon = Color::new(0.5, 0.62, 1.0, 0.1);
        shaft(
            &mut beams,
            [
                vec3(-WIN, SILL, -HZ),
                vec3(WIN, SILL, -HZ),
                vec3(WIN * 0.5, top - 0.4, -HZ),
                vec3(-WIN * 0.5, top - 0.4, -HZ),
            ],
            [
                vec3(-1.5, 0.01, -3.5),
                vec3(1.5, 0.01, -3.5),
                vec3(1.3, 0.01, -2.0),
                vec3(-1.3, 0.01, -2.0),
            ],
            moon,
        );
        kit.add(beams, None, Surface::UNLIT, Layer::Blended);
        let mut pools = MeshBuilder::default();
        for (p, w, h, color) in [
            (vec3(0.0, 0.007, -2.9), 3.6, 2.4, Color::new(0.5, 0.62, 1.0, 0.3)),
            (vec3(0.0, 0.007, HZ - 1.0), 3.4, 2.2, Color::new(0.4, 1.0, 0.5, 0.2)),
        ] {
            pools.quad(
                [
                    p + vec3(-w / 2.0, 0.0, h / 2.0),
                    p + vec3(w / 2.0, 0.0, h / 2.0),
                    p + vec3(w / 2.0, 0.0, -h / 2.0),
                    p + vec3(-w / 2.0, 0.0, -h / 2.0),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        }
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }

    bake.put(kit, stone_mb, stone_tex, None);
    bake.put(kit, timber, planks_tex, Some(VARNISH));
    bake.put(kit, iron, None, Some(SATIN));
    bake.put(kit, brass, None, Some(BRASS));
    bake.put(kit, plain, None, None);
    bake.put(kit, cloth, None, Some(SATIN));
    bake.put(kit, glass, None, Some(GLASS));
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);
    kit.add(steam, glow_tex, Surface::UNLIT, Layer::Blended);
    kit.add(runes_mb, runes_tex, Surface::UNLIT, Layer::Blended);
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
    // `band` keeps the walls' texture in step with the pieces added by hand.
    let _ = band;
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three orbs of crystal glowing in cages of
/// wrought iron, on a scrolled bar hung by chains from the roof's point.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let detailed = quality >= Quality::High;
    let segs = if detailed { 20 } else { 10 };
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let black = tone(IRON, 1.5);
    let bar = LAMP_Y + 0.4;
    let half = reach + 0.34;
    iron.cuboid(vec3(0.0, bar, 0.0), vec3(2.0 * half, 0.022, 0.035), 0.0, black, 1.0);
    let (r, cy) = (0.095, LAMP_Y + 0.098);
    for x in lamp_xs(reach) {
        let c = vec3(x, cy, 0.0);
        let first = glow.len();
        ball(&mut glow, c, Vec3::splat(r), segs, WHITE);
        for v in &mut glow.vertices[first..] {
            // Brightest underneath, a little amber on top.
            let t = (v.position.y - cy) / r * 0.5 + 0.5;
            v.color = [255, (250.0 - 40.0 * t) as u8, (236.0 - 96.0 * t) as u8, 255];
        }
        // The cage: a band round the orb, four claws from the collar down
        // to it, a twisted stem up to the bar.
        ring(&mut iron, c + Vec3::Y * 0.012, (Vec3::X, Vec3::Z), r + 0.006, 0.008, segs, black);
        let collar = c + Vec3::Y * (r + 0.05);
        for k in 0..4 {
            let a = k as f32 * TAU / 4.0 + PI / 4.0;
            let d = vec3(a.cos(), 0.0, a.sin());
            let claw: Vec<Vec3> = (0..=4)
                .map(|j| {
                    let t = j as f32 / 4.0 * PI * 0.5;
                    c + d * (r + 0.008) * t.sin().max(0.2)
                        + Vec3::Y * ((r + 0.012) * t.cos() + 0.012 * t.sin())
                })
                .collect();
            bent(&mut iron, &claw, 0.007, 4, black);
            // A curl of iron standing out from the collar.
            let curl: Vec<Vec3> = (0..=5)
                .map(|j| {
                    let t = j as f32 / 5.0 * PI * 1.5;
                    collar
                        + d * (0.03 + 0.035 * (1.0 - t.cos()))
                        + Vec3::Y * (0.035 * t.sin() + 0.02)
                })
                .collect();
            if detailed {
                bent(&mut iron, &curl, 0.005, 3, black);
            }
        }
        iron.lathe(
            collar - Vec3::Y * 0.05,
            &[(0.0, 0.03), (0.02, 0.04), (0.05, 0.016), (0.07, 0.024), (0.09, 0.01)],
            8,
            black,
        );
        tube(&mut iron, collar + Vec3::Y * 0.03, vec3(x, bar, 0.0), 0.008, 5, black);
        ball(
            &mut iron,
            vec3(x, (collar.y + bar) / 2.0 + 0.02, 0.0),
            vec3(0.016, 0.03, 0.016),
            6,
            black,
        );
    }
    // Scrolls of iron along the bar between the orbs and at its ends.
    let coils = if detailed { 12 } else { 6 };
    for s in [-1.0f32, 1.0] {
        for (x, radius) in [(s * reach * 0.5, 0.06), (s * (half + 0.01), 0.05)] {
            for (dx, up) in [(-1.0f32, 1.0f32), (1.0, -1.0)] {
                let c = vec3(x + dx * radius * 0.9, bar + up * (radius + 0.011), 0.0);
                ring(&mut iron, c, (Vec3::X, Vec3::Y), radius, 0.007, coils, black);
            }
        }
    }
    // Two chains from the bar up to the point of the roof.
    for s in [-1.0f32, 1.0] {
        let (a, b) = (vec3(s * half * 0.7, bar, 0.0), vec3(0.0, APEX - 0.8, 0.0));
        tube(&mut iron, a, b, 0.005, 4, black);
        let links = if detailed { 30 } else { 0 };
        for k in 0..links {
            let p = a.lerp(b, (k as f32 + 0.5) / links as f32);
            ball(&mut iron, p, vec3(0.011, 0.02, 0.011), 5, black);
        }
    }
    kit.add(iron, None, Surface::lit(0.5, 30.0, 0.1, 0.2), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The walls: rough blocks of grey stone of every length in courses of
/// two heights, weathered, with moss in a joint here and there. Tileable.
fn stone() -> Pixels {
    image(512, |u, v| {
        // Eight courses: tall and low ones in turn.
        let y = v * 8.0;
        let course = y.floor();
        let ci = course as i32;
        let fy = y - course;
        let count = 3 + (hash(ci, 0, 11) * 2.99) as i32;
        let x = u * count as f32 + hash(ci, 1, 11);
        let col = x.floor();
        let fx = x - col;
        let id = hash((col as i32).rem_euclid(count), ci, 12);
        let rough = fbm(u * 16.0, v * 16.0, 16, 13, 5);
        let grit = noise(u * 128.0, v * 128.0, 128, 14);
        let base = mix([0.4, 0.38, 0.42], [0.56, 0.52, 0.52], id);
        let base = mix(base, [0.3, 0.28, 0.36], rough * 0.7);
        let mut c = base.map(|b| b * (0.8 + 0.3 * grit));
        // The blocks' faces are cushioned: lit above, shaded below.
        let ex = fx.min(1.0 - fx) * (512.0 / count as f32) / 64.0;
        let edge = ex.min(fy.min(1.0 - fy));
        c = c.map(|b| b * (0.86 + 0.2 * smooth(0.0, 0.2, edge) + 0.08 * (0.5 - fy)));
        let joint = smooth(0.07 + 0.03 * rough, 0.02, edge);
        let moss = smooth(0.62, 0.78, fbm(u * 8.0 + 3.0, v * 8.0, 8, 15, 4));
        let mortar = mix([0.16, 0.15, 0.2], [0.18, 0.28, 0.16], moss);
        to8(mix(c, mortar, joint))
    })
}

/// The floor: big worn flagstones of several sizes, their edges chipped.
/// Tileable.
fn flags() -> Pixels {
    image(512, |u, v| {
        // Four rows; in each, flags of two or three widths.
        let y = v * 4.0;
        let row = y.floor();
        let ri = row as i32;
        let fy = y - row;
        let count = 2 + (hash(ri, 0, 21) * 1.99) as i32;
        let x = u * count as f32 + hash(ri, 1, 21) * 0.7;
        let col = x.floor();
        let fx = x - col;
        let id = hash((col as i32).rem_euclid(count), ri, 22);
        let cloud = fbm(u * 8.0, v * 8.0, 8, 23, 5);
        let grit = noise(u * 128.0, v * 128.0, 128, 24);
        let base = mix([0.36, 0.34, 0.37], [0.5, 0.46, 0.45], id);
        let base = mix(base, [0.3, 0.3, 0.38], cloud * 0.6);
        let mut c = base.map(|b| b * (0.84 + 0.24 * grit));
        let chip = 0.012 * fbm(u * 32.0, v * 32.0, 32, 25, 3);
        let edge = (fx.min(1.0 - fx) / count as f32 * 4.0).min(fy.min(1.0 - fy)) / 4.0;
        let joint = smooth(0.006 + chip, 0.002, edge);
        c = c.map(|b| b * (0.9 + 0.1 * smooth(0.0, 0.03, edge)));
        // Fine cracks across a few flags.
        let crack = (fbm(u * 4.0, v * 4.0, 4, 26, 4) - 0.5).abs();
        if crack < 0.006 && id > 0.6 {
            c = c.map(|b| b * 0.6);
        }
        to8(mix(c, [0.1, 0.1, 0.13], joint))
    })
}

/// Dark boards, for the roof and the furniture: eight boards a tile with
/// grain and knots. Tileable.
fn planks() -> Pixels {
    image(256, |u, v| {
        let n = 8.0;
        let k = (u * n).floor();
        let fx = u * n - k;
        let ki = k as i32;
        let tone = 0.8 + 0.35 * hash(ki, 0, 31);
        let grain = fbm(u * 64.0, v * 4.0 + hash(ki, 1, 31) * 4.0, 4, 32, 4);
        let fine = noise(u * 256.0, v * 16.0, 16, 33);
        let knot = ((fx - 0.5).hypot((v - hash(ki, 2, 31)) * 4.0) * 5.0).min(1.0);
        let c = mix([0.5, 0.36, 0.24], [0.26, 0.17, 0.11], grain * 0.7 + fine * 0.3);
        let c = c.map(|b| b * tone * (0.55 + 0.45 * knot));
        let gap = smooth(0.05, 0.0, fx.min(1.0 - fx));
        to8(mix(c, [0.04, 0.03, 0.03], gap * 0.9))
    })
}

/// The night beyond the window: a great crescent moon and a comet in a
/// sky full of stars, over ranges of mountains with snow on the nearest,
/// mist in the valley and the tops of pines below.
fn night() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let x = u * 2.0;
        // The sky: deep violet above, paling towards the mountains.
        let mut c = mix([0.035, 0.03, 0.12], [0.16, 0.2, 0.42], v.powf(1.4) * 1.5);
        let neb = fbm(x * 3.0 + 1.0, v * 3.0, 256, 41, 5);
        c = mix(c, [0.26, 0.14, 0.42], smooth(0.5, 0.8, neb) * 0.4 * (1.0 - v));
        // Stars, some of them large.
        let (sx, sy) = ((x * 90.0).floor(), (v * 90.0).floor());
        let h = hash(sx as i32, sy as i32, 42);
        if h > 0.93 {
            let (px, py) = (hash(sx as i32, sy as i32, 43), hash(sx as i32, sy as i32, 44));
            let d = (x * 90.0 - sx - px).hypot(v * 90.0 - sy - py);
            let size = 0.1 + (h - 0.93) * 6.0;
            let star = smooth(size, 0.0, d);
            c = mix(c, [1.0, 0.96, 0.86], star);
        }
        // The moon: a wide crescent, with a halo.
        let (mx, my) = (x - 1.0, v - 0.3);
        let d = mx.hypot(my);
        let halo = (-d * 5.0).exp() * 0.5;
        c = mix(c, [0.62, 0.72, 1.0], halo);
        let shadow = (mx - 0.07).hypot(my + 0.035);
        if d < 0.17 {
            let lit = smooth(0.17, 0.165, d) * smooth(0.168, 0.176, shadow);
            let craters = 0.88 + 0.12 * fbm(x * 30.0, v * 30.0, 256, 45, 3);
            c = mix(mix(c, [0.12, 0.13, 0.28], 0.75), [1.0, 0.97, 0.84].map(|b| b * craters), lit);
        }
        // The comet: a bright head, a long tail fanning out behind it.
        let (hx, hy) = (0.48, 0.2);
        let (ax, ay) = (x - hx, v - hy);
        let (tx, ty) = (-0.93, -0.36);
        let along = ax * tx + ay * ty;
        let across = (ax * ty - ay * tx).abs();
        if along > 0.0 && along < 0.36 {
            let wide = 0.004 + along * 0.11;
            let tail = smooth(wide, 0.0, across) * (1.0 - along / 0.36).powf(1.5);
            c = mix(c, [0.7, 0.9, 1.0], tail * 0.75);
        }
        c = mix(c, [1.0, 1.0, 0.95], smooth(0.014, 0.004, ax.hypot(ay)));
        // Three ranges of mountains, nearer and darker.
        for (k, (base, amp, color)) in [
            (0.66, 0.26, [0.3, 0.35, 0.6]),
            (0.74, 0.2, [0.15, 0.18, 0.38]),
            (0.83, 0.13, [0.06, 0.07, 0.16]),
        ]
        .into_iter()
        .enumerate()
        {
            // Sharp peaks: the noise folded about its middle.
            let fold = |f: f32, seed: u32| {
                1.0 - (2.0 * fbm(x * f + k as f32 * 7.0, 0.5, 256, seed, 5) - 1.0).abs()
            };
            let ridge = base
                - amp
                    * (0.75 * fold(3.5 + 1.5 * k as f32, 46 + k as u32).powf(1.6)
                        + 0.25 * fold(11.0, 52 + k as u32));
            if v > ridge {
                let depth = v - ridge;
                c = color;
                // Snow on the heights, lit by the moon from one side.
                let rock = fbm(x * 40.0, v * 40.0, 256, 49, 3);
                let snow = smooth(0.075, 0.0, depth + 0.05 * rock)
                    * smooth(base - amp * 0.15, base - amp * 0.5, ridge);
                if k < 2 {
                    c = mix(c, [0.8, 0.86, 1.0], snow * (0.95 - 0.3 * k as f32));
                }
                // Slopes facing the moon are paler than those turned away.
                c = c.map(|b| b * (0.85 + 0.4 * rock));
                c = mix(c, [0.2, 0.24, 0.42], smooth(0.02, 0.14, depth) * 0.35);
            }
        }
        // Mist in the valley and the pines' tops in front.
        let mist = smooth(0.76, 0.92, v) * (0.4 + 0.5 * fbm(x * 4.0, v * 8.0, 256, 50, 4));
        c = mix(c, [0.3, 0.34, 0.55], mist * 0.6);
        let px = x * 26.0;
        let tree = (px.fract() - 0.5).abs();
        let height = 0.87 + 0.07 * hash(px.floor() as i32, 0, 51);
        if v > height + tree * 0.22 + 0.01 * ((v * 300.0).sin()) {
            c = [0.02, 0.03, 0.07];
        }
        to8(c)
    })
}

/// The distance from (`x`, `y`) to the stroke from `a` to `b`.
fn stroke(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py, dx, dy) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t)
}

/// The distance from (`x`, `y`) (within -1..1) to the sign number `id`:
/// an invented sign of four strokes between the points of a small grid,
/// with a ring or a dot.
fn sign(id: i32, x: f32, y: f32) -> f32 {
    let point = |k: i32| {
        let j = (hash(id, k, 61) * 8.99) as i32;
        ((j % 3 - 1) as f32 * 0.62, (j / 3 - 1) as f32 * 0.72)
    };
    let mut d = f32::MAX;
    let mut from = point(0);
    for k in 1..5 {
        let to = point(k);
        // A stroke never doubles back on itself: skip the empty ones.
        if to != from {
            d = d.min(stroke(x, y, from, to));
        }
        from = to;
    }
    let c = point(7);
    let r = if hash(id, 9, 61) > 0.5 { 0.24 } else { 0.0 };
    d.min(((x - c.0).hypot(y - c.1) - r).abs())
}

/// A picture with see-through parts: white, its opacity given by `f`.
fn white_alpha(size: u16, f: impl Fn(f32, f32) -> f32) -> Pixels {
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let a = f((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
            rgba.extend_from_slice(&[255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    Pixels { width: size, height: size, rgba }
}

/// The circle on the floor: two rings with a band of signs between them,
/// an eight-pointed star drawn in one line inside, a small ring at each
/// of its points; every line with a soft glow round it.
fn circle() -> Pixels {
    white_alpha(512, |u, v| {
        let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        let r = x.hypot(y);
        if r > 1.0 {
            return 0.0;
        }
        let a = y.atan2(x);
        let mut d = (r - 0.95).abs().min((r - 0.915).abs() * 1.6).min((r - 0.775).abs());
        // The signs round the band.
        let count = 30.0;
        let cellf = (a / TAU + 0.5) * count;
        let id = cellf.floor() as i32;
        let (gx, gy) = ((cellf.fract() - 0.5) * (TAU * 0.845 / count) / 0.05, (r - 0.845) / 0.05);
        d = d.min(sign(id, gx, gy) * 0.05 * 0.8);
        // The star: each point joined to the third from it.
        let point = |k: i32| {
            let t = k as f32 * TAU / 8.0 + TAU / 16.0;
            (t.cos() * 0.775, t.sin() * 0.775)
        };
        for k in 0..8 {
            d = d.min(stroke(x, y, point(k), point(k + 3)) * 1.3);
            let p = point(k);
            let dot = (x - p.0).hypot(y - p.1);
            d = d.min((dot - 0.05).abs()).min(dot * 0.7 + 0.004);
        }
        d = d.min((r - 0.6).abs() * 1.8);
        smooth(0.008, 0.003, d) + 0.32 * (-d * 45.0).exp()
    })
}

/// Sixteen signs in a square, for the writing that rises from the book.
fn runes() -> Pixels {
    white_alpha(256, |u, v| {
        let (cx, cy) = ((u * 4.0).floor(), (v * 4.0).floor());
        let (x, y) = ((u * 4.0 - cx) * 2.0 - 1.0, (v * 4.0 - cy) * 2.0 - 1.0);
        if x.abs() > 0.92 || y.abs() > 0.92 {
            return 0.0;
        }
        let d = sign(100 + (cx + cy * 4.0) as i32, x * 1.25, y * 1.25);
        let edge = smooth(0.92, 0.7, x.abs().max(y.abs()));
        (smooth(0.13, 0.07, d) + 0.45 * (-d * 5.0).exp()) * edge
    })
}

/// The rug and the hangings: midnight blue sewn with gold stars of two
/// sizes and a crescent, a border of gold and violet.
fn star_rug() -> Pixels {
    image(256, |u, v| {
        let edge = u.min(1.0 - u).min(v.min(1.0 - v) * 1.0);
        let weave = 0.92 + 0.08 * noise(u * 128.0, v * 128.0, 128, 71);
        let gold = [0.9, 0.72, 0.3];
        let mut c = mix([0.07, 0.08, 0.3], [0.12, 0.1, 0.36], fbm(u * 8.0, v * 8.0, 8, 72, 3));
        if edge < 0.035 {
            c = [0.3, 0.12, 0.42];
        } else if edge < 0.05 || (0.075..0.085).contains(&edge) {
            c = gold;
        } else {
            // Stars on a grid, each a little off its place.
            let (gx, gy) = ((u * 6.0).floor(), (v * 6.0).floor());
            let h = |k: u32| hash(gx as i32, gy as i32, 73 + k);
            let (px, py) =
                ((u * 6.0 - gx - 0.3 - 0.4 * h(0)) * 2.0, (v * 6.0 - gy - 0.3 - 0.4 * h(1)) * 2.0);
            let d = px.hypot(py);
            let a = py.atan2(px) + h(2) * 3.0;
            let points = if h(3) > 0.5 { 5.0 } else { 4.0 };
            let size = 0.2 + 0.3 * h(4);
            let star = size * (0.45 + 0.55 * ((a * points).cos() * 0.5 + 0.5).powf(2.5));
            if d < star {
                c = gold;
            }
            // A crescent in the middle.
            let (mx, my) = (u - 0.5, v - 0.5);
            if mx.hypot(my) < 0.1 {
                c = if (mx - 0.035).hypot(my) > 0.085 { gold } else { [0.07, 0.08, 0.3] };
            }
        }
        to8(c.map(|b| b * weave))
    })
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // Stone walls in a violet dusk, under dark rafters.
    gradient(wall, rgb(58, 52, 78), rgb(42, 38, 60), 5);
    for j in 0..5 {
        let y = wall.y + wall.h * (0.16 + j as f32 * 0.17);
        draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgba(24, 22, 36, 0.6));
        for k in 0..7 {
            let x = wall.x + wall.w * ((k as f32 + if j % 2 == 0 { 0.2 } else { 0.7 }) / 7.0);
            draw_line(x, y, x, y + wall.h * 0.17, 1.0, rgba(24, 22, 36, 0.6));
        }
    }
    let cx = wall.x + wall.w / 2.0;
    quad(
        vec2(wall.x, wall.y),
        vec2(wall.x + wall.w, wall.y),
        vec2(wall.x + wall.w, wall.y + wall.h * 0.1),
        vec2(wall.x, wall.y + wall.h * 0.1),
        rgb(40, 28, 22),
    );
    for k in 0..9 {
        let x = wall.x + wall.w * k as f32 / 8.0;
        draw_line(x, wall.y + wall.h * 0.1, cx + (x - cx) * 0.6, wall.y, 2.0, rgb(70, 48, 34));
    }
    // The pointed window: the moon, stars and mountains in it.
    let (ww, w0, w1) = (wall.h * 0.2, wall.y + wall.h * 0.42, wall.y + wall.h * 0.88);
    let sky = rgb(20, 24, 70);
    draw_rectangle(cx - ww, w0, 2.0 * ww, w1 - w0, sky);
    quad(vec2(cx - ww, w0), vec2(cx, w0 - ww * 1.3), vec2(cx + ww, w0), vec2(cx, w0), sky);
    quad(
        vec2(cx - ww, w1),
        vec2(cx - ww * 0.3, w1 - ww * 0.9),
        vec2(cx + ww * 0.4, w1 - ww * 0.5),
        vec2(cx + ww, w1),
        rgb(54, 60, 110),
    );
    draw_circle(cx + ww * 0.15, w0 + ww * 0.5, ww * 0.52, rgb(255, 244, 206));
    draw_circle(cx + ww * 0.38, w0 + ww * 0.38, ww * 0.46, sky);
    for (dx, dy) in [(-0.6f32, -0.2f32), (-0.4, 0.9), (0.6, 1.3), (-0.7, 1.6), (0.1, -0.8)] {
        draw_circle(cx + dx * ww, w0 + dy * ww, 0.9, rgb(255, 250, 230));
    }
    draw_line(cx, w0 - ww * 1.3, cx, w1, 1.0, rgb(30, 30, 40));
    for (a, b) in [((-1.0f32, 0.0f32), (0.0f32, -1.3f32)), ((0.0, -1.3), (1.0, 0.0))] {
        draw_line(
            cx + a.0 * ww,
            w0 + a.1 * ww,
            cx + b.0 * ww,
            w0 + b.1 * ww,
            2.0,
            rgb(120, 116, 130),
        );
    }
    for s in [-1.0f32, 1.0] {
        draw_line(cx + s * ww, w0, cx + s * ww, w1, 2.0, rgb(120, 116, 130));
    }
    draw_line(cx - ww * 1.15, w1, cx + ww * 1.15, w1, 2.4, rgb(130, 126, 140));
    // Shelves of potions each side, glowing.
    let colors = [
        rgb(70, 250, 130),
        rgb(190, 110, 255),
        rgb(90, 170, 255),
        rgb(255, 190, 70),
        rgb(255, 110, 170),
    ];
    for s in [-1.0f32, 1.0] {
        for j in 0..3 {
            let y = wall.y + wall.h * (0.42 + j as f32 * 0.17) + s * (j as f32 - 1.0);
            let (x0, x1) = (cx + s * wall.w * 0.17, cx + s * wall.w * 0.44);
            draw_line(x0, y, x1, y - s * 1.5, 2.0, rgb(96, 64, 40));
            for k in 0..5 {
                let x = x0 + (x1 - x0) * (k as f32 + 0.5) / 5.0;
                let c = colors[(k + j * 2 + if s > 0.0 { 1 } else { 0 }) % colors.len()];
                let h = 4.0 + ((k + j) % 3) as f32 * 1.5;
                draw_circle(x, y - h * 0.5 - 1.0, 4.2, Color::new(c.r, c.g, c.b, 0.22));
                draw_rectangle(x - 1.5, y - h - 1.0, 3.0, h, c);
                draw_rectangle(x - 0.7, y - h - 3.0, 1.4, 2.0, rgb(200, 210, 220));
            }
        }
    }
    // Candles floating in the air.
    for (k, (dx, dy)) in
        [(-0.4f32, 0.22f32), (-0.27, 0.3), (0.3, 0.2), (0.42, 0.3), (-0.14, 0.17), (0.17, 0.27)]
            .into_iter()
            .enumerate()
    {
        let (x, y) = (cx + dx * wall.w, wall.y + dy * wall.h + (k % 2) as f32 * 2.0);
        draw_circle(x, y - 1.5, 3.4, rgba(255, 200, 110, 0.3));
        draw_rectangle(x - 0.9, y, 1.8, 4.5, rgb(236, 226, 196));
        draw_ellipse(x, y - 1.6, 1.0, 1.8, rgb(255, 214, 120));
    }
    // The flagstones, and the circle of signs glowing round the table.
    gradient(floor, rgb(70, 66, 82), rgb(40, 38, 52), 5);
    for k in 1..7 {
        let t = k as f32 / 7.0;
        draw_line(
            floor.x + floor.w * (0.5 + (t - 0.5) * 0.9),
            floor.y,
            floor.x + floor.w * (0.5 + (t - 0.5) * 1.6),
            floor.y + floor.h,
            1.0,
            rgba(20, 18, 30, 0.6),
        );
    }
    draw_line(
        floor.x,
        floor.y + floor.h * 0.4,
        floor.x + floor.w,
        floor.y + floor.h * 0.4,
        1.0,
        rgba(20, 18, 30, 0.6),
    );
    let ring = vec2(table_c.x, floor.y + floor.h * 0.62);
    for (grow, a) in [(1.0f32, 0.9f32), (0.9, 0.6)] {
        for k in 0..40 {
            let (a0, a1) = (
                k as f32 / 40.0 * std::f32::consts::TAU,
                (k + 1) as f32 / 40.0 * std::f32::consts::TAU,
            );
            let p = |t: f32| ring + vec2(t.cos() * table_w * 0.78, t.sin() * floor.h * 0.52) * grow;
            draw_line(p(a0).x, p(a0).y, p(a1).x, p(a1).y, 1.3, rgba(190, 130, 255, a));
        }
    }
    draw_ellipse(ring.x, ring.y, table_w * 0.8, floor.h * 0.54, rgba(170, 110, 255, 0.12));
    // The three orbs in their iron over the table.
    let ly = wall.y + wall.h * 0.42;
    draw_line(
        table_c.x - table_w * 0.36,
        ly - 6.0,
        table_c.x + table_w * 0.36,
        ly - 6.0,
        1.6,
        rgb(20, 20, 26),
    );
    for s in [-1.0f32, 1.0] {
        draw_line(
            table_c.x + s * table_w * 0.26,
            ly - 6.0,
            table_c.x,
            wall.y,
            1.0,
            rgba(20, 20, 26, 0.9),
        );
    }
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.24;
        draw_line(x, ly - 6.0, x, ly - 3.0, 1.2, rgb(20, 20, 26));
        draw_circle(x, ly, 5.0, rgba(255, 236, 190, 0.3));
        draw_circle(x, ly, 2.8, rgb(255, 246, 220));
        draw_circle_lines(x, ly, 3.0, 1.0, rgb(20, 20, 26));
    }
}
