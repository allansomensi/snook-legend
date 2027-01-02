//! Opera house: the stage of an opera house: red velvet curtains, gilded
//! boxes, rows of seats in the dark, footlights.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The table stands on the stage. One long side is the proscenium opening:
//! past the footlights and the orchestra pit lies the house, built for
//! real (rows of seats, three tiers of boxes round a horseshoe, a painted
//! ceiling and a chandelier) and lit by its own dim light. The other three
//! sides are the stage house, higher than the other halls: a painted drop
//! of a palace garden, wing flats, a fly gallery with its ropes and
//! sandbags, battens of lanterns under the grid.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::{
    BRASS, Lighting, SATIN, VARNISH, cell, cushion, lamp_xs, light, rgb, smooth, table_lights,
    walls,
};
use crate::living::Fire;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect). The pit and the stalls lie below the
/// stage, so its boards do not mirror.
pub const MIRROR_FADE: f32 = 0.0;

/// The grid over the stage (the hall's ceiling).
const CEIL: f32 = 6.4;
/// The proscenium opening: its half width and its height.
const OPEN: f32 = 4.3;
const OPEN_TOP: f32 = 4.3;
/// How thick the proscenium wall is.
const WALL_T: f32 = 0.45;
/// The front edge of the stage, and the far side of the orchestra pit.
const EDGE: f32 = -HZ - 1.15;
const PIT_FAR: f32 = EDGE - 2.3;
/// The floor of the pit and of the first row of the stalls.
const PIT_Y: f32 = -1.1;
/// The horseshoe of the house: its radius and the centre of its curve.
const HOUSE_R: f32 = 6.4;
const HOUSE_ZC: f32 = -12.6;
/// The tiers of boxes: the foot of the first parapet, the pitch of the
/// tiers, the height of a parapet and of the band under each tier.
const TIER0: f32 = 1.6;
const TIER_PITCH: f32 = 2.6;
const PARAPET: f32 = 0.85;
const SOFFIT: f32 = 0.3;
/// The ceiling of the house.
const HOUSE_CEIL: f32 = 9.5;
/// The fly gallery's deck.
const GALLERY: f32 = 3.6;

const GOLD: Color = Color::new(0.88, 0.67, 0.27, 1.0);
const GOLD_DARK: Color = Color::new(0.56, 0.4, 0.14, 1.0);
const IRON: Color = Color::new(0.1, 0.1, 0.11, 1.0);
const RED: Color = Color::new(0.95, 0.9, 0.9, 1.0);
const WOOD: Color = Color::new(0.8, 0.72, 0.64, 1.0);
const ROPE: Color = Color::new(0.62, 0.52, 0.36, 1.0);
const CANVAS: Color = Color::new(0.46, 0.4, 0.31, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.11, 0.06, 0.05)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.1, Color::new(1.0, 0.88, 0.66, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The stage's light for a room higher than the others: [`Lighting::at`]
/// darkens everything near the usual ceiling's height, which here is the
/// middle of the walls, so that share is taken out and put back under the
/// grid.
struct Bake<'a> {
    lit: &'a Lighting,
    gloss: bool,
}

impl Bake<'_> {
    fn at(&self, p: Vec3, n: Vec3) -> Vec3 {
        let l = self.lit.at(p, n);
        let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
        // The apron lies beyond the proscenium wall: it is no corner.
        let to_wall = if p.z < -HZ + 0.6 && p.x.abs() < OPEN { 0.5 } else { to_wall };
        let low = smooth(0.0, 0.45, p.y);
        let old = 0.55
            + 0.45
                * low.min(smooth(0.0, 0.5, (HX - p.x.abs()).min(HZ - p.z.abs()))).min(smooth(
                    0.0,
                    0.35,
                    HEIGHT - p.y,
                ));
        let new =
            0.55 + 0.45 * low.min(smooth(0.0, 0.5, to_wall)).min(smooth(0.0, 0.5, CEIL - p.y));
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

/// The dim light of the house: what spills from the stage (stronger near
/// it, and on what faces it), the glow of the chandelier under the
/// ceiling, and a little everywhere. `gain` brightens what has its own
/// lamps (the fronts of the boxes).
fn house_light(p: Vec3, n: Vec3, gain: f32) -> Vec3 {
    let spill = (-(EDGE - p.z).max(0.0) / 6.5).exp() * (0.55 + 0.45 * n.z.max(0.0));
    let chandelier = vec3(0.0, 7.6, HOUSE_ZC + 1.2);
    let d = (chandelier - p).length();
    let high = 0.5 / (1.0 + d * d * 0.06);
    let k = (0.15 + 0.6 * spill + high) * gain * (0.8 + 0.2 * n.y);
    vec3(k, k * 0.86, k * 0.72)
}

/// Bakes the house's light into `mb` and adds it.
fn put_house(kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>, gain: f32) {
    mb.bake(|p, n| house_light(p, n, gain));
    kit.add(mb, tex, Surface::UNLIT, Layer::Solid);
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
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
    // A wire is drawn with three sides, a rope or a rod with four.
    let sides = if r < 0.006 { 3 } else { 4 };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, sides, color);
    }
}

/// A sheet of cloth: `f(u, v)` gives its points (0..1 both ways), `uv`
/// their texture coordinates; the normals follow its folds and are turned
/// towards `toward`.
fn sheet(
    mb: &mut MeshBuilder,
    (nu, nv): (u32, u32),
    f: impl Fn(f32, f32) -> Vec3,
    uv: impl Fn(Vec3) -> Vec2,
    toward: Vec3,
    color: Color,
) {
    let first = mb.len() as u16;
    let e = 0.004;
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let p = f(u, v);
            let du = f((u + e).min(1.0), v) - f((u - e).max(0.0), v);
            let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
            let mut n = du.cross(dv).normalize_or_zero();
            if n.dot(toward) < 0.0 {
                n = -n;
            }
            mb.push(p, uv(p), n, color);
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

/// A strip of gold fringe hanging `drop` under the line through `points`.
fn fringe(mb: &mut MeshBuilder, points: &[Vec3], drop: f32, toward: Vec3) {
    for w in points.windows(2) {
        let d = Vec3::Y * drop;
        face(
            mb,
            [w[0] - d, w[1] - d, w[1], w[0]],
            [Vec2::ZERO; 4],
            toward,
            if (w[0].x * 23.0 + w[0].y * 31.0).sin() > 0.0 { GOLD } else { tone(GOLD, 0.82) },
        );
    }
}

/// A tassel hanging from `at` (its top).
fn tassel(mb: &mut MeshBuilder, at: Vec3, size: f32, segs: u32) {
    let s = size;
    mb.lathe(
        at - Vec3::Y * s,
        &[
            (0.0, 0.2 * s),
            (0.5 * s, 0.14 * s),
            (0.58 * s, 0.2 * s),
            (0.7 * s, 0.16 * s),
            (0.78 * s, 0.06 * s),
            (s, 0.03 * s),
        ],
        segs,
        GOLD,
    );
}

/// A point of the horseshoe of the house (on the floor plan) and the
/// direction from it towards the middle of the house.
struct Node {
    p: Vec2,
    inward: Vec2,
}

/// The horseshoe, from the proscenium on the right round the back to the
/// proscenium on the left, in steps of half a box.
fn horseshoe() -> Vec<Node> {
    let (arm, arc) = (9, 22);
    let half = 0.9;
    let mut nodes = Vec::new();
    for k in 0..arm {
        nodes.push(Node {
            p: vec2(HOUSE_R, HOUSE_ZC + (arm - k) as f32 * half),
            inward: vec2(-1.0, 0.0),
        });
    }
    for k in 0..=arc {
        let a = PI * k as f32 / arc as f32;
        nodes.push(Node {
            p: vec2(HOUSE_R * a.cos(), HOUSE_ZC - HOUSE_R * a.sin()),
            inward: vec2(-a.cos(), a.sin()),
        });
    }
    for k in 1..=arm {
        nodes.push(Node { p: vec2(-HOUSE_R, HOUSE_ZC + k as f32 * half), inward: vec2(1.0, 0.0) });
    }
    nodes
}

/// A band round the horseshoe between two heights, `out` metres behind
/// its line, wearing the rows `v0..v1` of the house's texture (one box a
/// tile).
fn ribbon(mb: &mut MeshBuilder, nodes: &[Node], (y0, y1): (f32, f32), out: f32, v: (f32, f32)) {
    for (i, w) in nodes.windows(2).enumerate() {
        let at = |n: &Node, y: f32| {
            let p = n.p - n.inward * out;
            vec3(p.x, y, p.y)
        };
        let (u0, u1) = (i as f32 / 2.0, (i + 1) as f32 / 2.0);
        let inward = w[0].inward + w[1].inward;
        face(
            mb,
            [at(&w[0], y0), at(&w[1], y0), at(&w[1], y1), at(&w[0], y1)],
            [vec2(u0, v.1), vec2(u1, v.1), vec2(u1, v.0), vec2(u0, v.0)],
            vec3(inward.x, 0.0, inward.y),
            WHITE,
        );
    }
}

/// A flat band round the horseshoe at height `y`, from its line to `out`
/// metres behind it, facing up or down.
fn ledge(mb: &mut MeshBuilder, nodes: &[Node], y: f32, out: f32, up: bool, color: Color) {
    for w in nodes.windows(2) {
        let at = |n: &Node, o: f32| {
            let p = n.p - n.inward * o;
            vec3(p.x, y, p.y)
        };
        face(
            mb,
            [at(&w[0], 0.0), at(&w[1], 0.0), at(&w[1], out), at(&w[0], out)],
            [Vec2::ZERO; 4],
            if up { Vec3::Y } else { -Vec3::Y },
            color,
        );
    }
}

/// A stage lantern: a can from `at` (the yoke's pivot, in its middle)
/// pointing along `dir`, with its lens, its barn doors and its yoke up to
/// `hang` above it.
struct Lantern {
    at: Vec3,
    dir: Vec3,
    gel: Color,
    hang: f32,
}

fn lantern(iron: &mut MeshBuilder, glow: &mut MeshBuilder, l: &Lantern, segs: u32) -> Vec3 {
    let d = l.dir.normalize_or_zero();
    let (r, len) = (0.095, 0.3);
    let (back, front) = (l.at - d * len * 0.5, l.at + d * len * 0.5);
    tube(iron, back, front + d * 0.035, r, segs, tone(IRON, 1.3));
    disc_facing(iron, back, -d, r, segs, tone(IRON, 1.6));
    disc_facing(glow, front + d * 0.02, d, r * 0.92, segs, l.gel);
    disc_facing(glow, front + d * 0.024, d, r * 0.45, 6, tone(l.gel, 1.6));
    if segs < 8 {
        return front + d * 0.04;
    }
    // The barn doors: four flaps splayed round the lens.
    let side = if d.y.abs() > 0.95 { Vec3::X } else { d.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(d);
    for (a, b) in [(side, up), (up, -side), (-side, -up), (-up, side)] {
        let root = front + d * 0.035 + a * r * 1.05;
        let tip = root + d * 0.12 + a * 0.07;
        face(
            iron,
            [root - b * r * 0.8, root + b * r * 0.8, tip + b * r * 0.95, tip - b * r * 0.95],
            [Vec2::ZERO; 4],
            -a,
            tone(IRON, 0.8),
        );
    }
    // The yoke: a strap on each side up to the clamp.
    let top = l.at + Vec3::Y * l.hang;
    let across = if d.y.abs() > 0.95 { Vec3::Z } else { side };
    for s in [-1.0f32, 1.0] {
        let a = l.at + across * s * (r + 0.012);
        tube(iron, a, top, 0.008, 3, tone(IRON, 1.4));
    }
    front + d * 0.04
}

/// A stool or a small seat: a cushion on four turned legs.
fn stool(wood: &mut MeshBuilder, velvet: &mut MeshBuilder, at: Vec3, color: Color) {
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        wood.lathe(
            at + vec3(sx * 0.15, 0.0, sz * 0.15),
            &[(0.0, 0.016), (0.2, 0.024), (0.36, 0.016), (0.42, 0.024)],
            6,
            tone(GOLD, 0.8),
        );
    }
    cushion(velvet, at + Vec3::Y * 0.47, vec3(0.42, 0.1, 0.42), 0.0, color);
}

/// A gown on a hanger under a rail at `top`, hanging along `axis`: a
/// flared body pressed flat, with bands of trim.
fn gown(mb: &mut MeshBuilder, gold: &mut MeshBuilder, top: Vec3, axis: Vec3, k: usize, segs: u32) {
    let colors = [
        rgb(150, 20, 34),
        rgb(214, 170, 70),
        rgb(24, 98, 70),
        rgb(40, 50, 140),
        rgb(104, 40, 128),
        rgb(226, 214, 190),
        rgb(30, 28, 34),
        rgb(190, 84, 30),
    ];
    let color = colors[k % colors.len()];
    let len = 1.2 + (k % 3) as f32 * 0.1;
    let foot = top - Vec3::Y * (len + 0.12);
    let flare = 0.2 + (k % 2) as f32 * 0.07;
    let profile = [
        (0.0, flare + 0.02),
        (0.03, flare + 0.03),
        (len * 0.5, 0.16),
        (len * 0.68, 0.11),
        (len * 0.82, 0.16),
        (len * 0.95, 0.19),
        (len, 0.05),
    ];
    let first = mb.len();
    mb.lathe(foot, &profile, segs, color);
    let trim = gold.len();
    gold.lathe(foot, &[(0.03, flare + 0.035), (0.1, flare + 0.02)], segs, GOLD);
    gold.lathe(foot + Vec3::Y * len * 0.66, &[(0.0, 0.115), (0.05, 0.115)], segs, GOLD);
    // Pressed flat along the rail, so the gowns hang side by side.
    let flat = Vec3::ONE - axis.abs() * 0.62;
    for v in mb.vertices[first..].iter_mut().chain(gold.vertices[trim..].iter_mut()) {
        v.position = foot + (v.position - foot) * flat;
    }
    // The hanger's hook.
    tube(gold, top - Vec3::Y * 0.12, top, 0.006, 4, tone(IRON, 2.5));
}

/// A mask on a little stand at `at`, facing `facing`: a shell with dark
/// eyes and a mouth, smiling or not.
fn mask(mb: &mut MeshBuilder, dark: &mut MeshBuilder, at: Vec3, facing: Vec3, glad: bool) {
    let side = Vec3::Y.cross(facing).normalize_or_zero();
    let c = at + Vec3::Y * 0.2;
    tube(dark, at, c, 0.008, 4, IRON);
    let first = mb.len();
    mb.dome(c, 0.1, side, Vec3::Y, facing, 12, 4, if glad { GOLD } else { rgb(232, 226, 210) });
    for v in &mut mb.vertices[first..] {
        let d = v.position - c;
        v.position =
            c + side * d.dot(side) * 0.8 + Vec3::Y * d.y * 1.15 + facing * d.dot(facing) * 0.5;
    }
    let black = rgb(14, 10, 10);
    for s in [-1.0f32, 1.0] {
        let eye = c + side * s * 0.032 + Vec3::Y * 0.03 + facing * 0.047;
        let tilt = if glad { -s } else { s } * 0.012;
        let (a, b) = (eye - side * 0.02 + Vec3::Y * tilt, eye + side * 0.02 - Vec3::Y * tilt);
        face(
            dark,
            [a - Vec3::Y * 0.01, b - Vec3::Y * 0.01, b + Vec3::Y * 0.01, a + Vec3::Y * 0.01],
            [Vec2::ZERO; 4],
            facing,
            black,
        );
    }
    // The mouth: an arc of three strokes, up or down at its ends.
    let bend = if glad { 1.0 } else { -1.0 };
    let m = |t: f32| {
        c + side * t * 0.045 - Vec3::Y * (0.055 - bend * t * t * 0.022)
            + facing * (0.046 - t * t * 0.01)
    };
    for k in 0..4 {
        let (a, b) = (m(-1.0 + k as f32 * 0.5), m(-0.5 + k as f32 * 0.5));
        face(
            dark,
            [a - Vec3::Y * 0.009, b - Vec3::Y * 0.009, b + Vec3::Y * 0.009, a + Vec3::Y * 0.009],
            [Vec2::ZERO; 4],
            facing,
            black,
        );
    }
}

/// A candle with its flame; returns where the flame is.
fn candle(wax: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, h: f32) -> Vec3 {
    wax.lathe(at, &[(0.0, 0.011), (h, 0.011), (h + 0.004, 0.0)], 6, rgb(236, 226, 196));
    let f = at + Vec3::Y * (h + 0.028);
    let from = glow.indices.len();
    ball(glow, f, vec3(0.009, 0.024, 0.009), 6, rgb(255, 206, 110));
    glow.burns(from, Fire::candle(at + Vec3::Y * (h + 0.004)));
    f
}

/// A double bass leaning at `foot` towards `lean` (its top is `lean` away
/// from over its foot), its front facing `facing`.
fn double_bass(mb: &mut MeshBuilder, dark: &mut MeshBuilder, foot: Vec3, lean: Vec3, facing: Vec3) {
    let up = (Vec3::Y * 1.85 + lean).normalize_or_zero();
    let wood = rgb(150, 78, 30);
    let at = |h: f32| foot + up * h;
    let first = mb.len();
    ball(mb, at(0.42), vec3(0.34, 0.4, 0.34), 12, wood);
    ball(mb, at(0.86), vec3(0.24, 0.24, 0.24), 12, wood);
    ball(mb, at(1.08), vec3(0.27, 0.26, 0.27), 12, wood);
    // Pressed flat from front to back.
    for v in &mut mb.vertices[first..] {
        let d = v.position - foot;
        v.position -= facing * d.dot(facing) * 0.7;
    }
    tube(dark, at(1.2), at(1.78), 0.028, 6, rgb(30, 20, 14));
    ball(mb, at(1.84), vec3(0.05, 0.07, 0.05), 8, wood);
    tube(dark, at(0.0), at(0.1), 0.01, 4, IRON);
    // The fingerboard and the strings' line down the front.
    let f = facing * 0.11;
    tube(dark, at(0.75) + f, at(1.6) + f * 0.5, 0.022, 4, rgb(20, 16, 14));
    tube(dark, at(0.3) + f, at(0.75) + f * 1.2, 0.006, 4, rgb(200, 190, 170));
}

/// A concert harp standing at `at`, its column towards -x.
fn harp(gold: &mut MeshBuilder, strings: &mut MeshBuilder, at: Vec3, segs: u32) {
    let column = at + vec3(-0.42, 0.0, 0.0);
    gold.lathe(
        column,
        &[
            (0.0, 0.07),
            (0.06, 0.07),
            (0.1, 0.03),
            (1.6, 0.026),
            (1.66, 0.05),
            (1.78, 0.045),
            (1.82, 0.0),
        ],
        segs,
        GOLD,
    );
    // The soundboard, slanting up from the foot, and the curved neck.
    let (low, high) = (at + vec3(0.34, 0.06, 0.0), at + vec3(-0.12, 1.36, 0.0));
    tube(gold, low, high, 0.06, 6, tone(GOLD, 0.8));
    tube(gold, at + vec3(-0.42, 0.04, 0.0), low, 0.05, 6, GOLD);
    let neck = |t: f32| {
        vec3(-0.42, 1.66, 0.0).lerp(vec3(-0.12, 1.36, 0.0), t)
            + Vec3::Y * (0.16 * (t * PI).sin() * (1.0 - t * 1.5))
            + at
    };
    for k in 0..8 {
        tube(gold, neck(k as f32 / 8.0), neck((k + 1) as f32 / 8.0), 0.03, 6, GOLD);
    }
    for k in 1..14 {
        let t = k as f32 / 14.0;
        let (a, b) = (neck(t * 0.94), low.lerp(high, 1.0 - t * 0.96));
        let w = Vec3::Z * 0.0035;
        strings.quad([a - w, a + w, b + w, b - w], [Vec2::ZERO; 4], rgb(226, 214, 180));
    }
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 14 } else { 8 };
    let ((boards_px, drop_px), (house_px, (scenery_px, brick_px))) =
        both(|| both(boards, drop), || both(house, || both(scenery, brick)));
    let boards_tex = Some(kit.texture(boards_px, true));
    let drop_tex = Some(kit.texture(drop_px, false));
    let house_tex = Some(kit.texture(house_px, true));
    let scenery_tex = Some(kit.texture(scenery_px, false));
    let brick_tex = Some(kit.texture(brick_px, true));
    let velvet_tex = Some(kit.texture(velvet(), true));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.5, 0.36, 0.22], [0.25, 0.16, 0.09], 517), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let ws = walls();
    let c = cell(quality);

    // Where the lights are.
    let foot_count = if detailed { 14 } else { 8 };
    let foots: Vec<Vec3> = (0..foot_count)
        .map(|k| {
            let half = foot_count / 2;
            let s = if k < half { -1.0 } else { 1.0 };
            let j = (k % half) as f32;
            vec3(s * (0.85 + j * (3.2 / (half - 1) as f32)), 0.0, EDGE + 0.24)
        })
        .collect();
    let stand_lamps = [
        (vec3(-5.08, 2.96, -3.62), vec3(-3.6, 0.6, 3.0), Color::new(1.0, 0.72, 0.3, 1.0)),
        (vec3(5.08, 2.96, -3.62), vec3(3.6, 0.6, 3.0), Color::new(0.42, 0.56, 1.0, 1.0)),
    ];
    let ghost = vec3(2.95, 1.52, 2.85);
    let mirror = vec3(-HX + 0.06, 1.5, 2.55);
    let prop_table = vec3(HX - 0.5, 0.8, 0.4);
    let throne = vec3(-2.9, 0.0, 3.05);
    let blues = [vec3(-HX + 0.12, 3.05, -2.9), vec3(HX - 0.12, 3.05, 3.3)];
    // The battens: (z, height, the lanterns' gels and where they point).
    let amber = Color::new(1.0, 0.7, 0.3, 1.0);
    let rose = Color::new(1.0, 0.45, 0.6, 1.0);
    let steel = Color::new(0.4, 0.58, 1.0, 1.0);
    let lavender = Color::new(0.72, 0.56, 1.0, 1.0);
    let straw = Color::new(1.0, 0.92, 0.66, 1.0);
    let battens: [(f32, f32, &[Color], Vec3); 3] = [
        (-2.75, 4.75, &[amber, straw, rose, lavender, amber], vec3(0.0, -1.0, 0.45)),
        (-0.5, 5.25, &[steel, lavender, rose, steel], vec3(0.0, -1.0, 0.25)),
        (2.2, 4.95, &[steel, straw, rose, straw, steel], vec3(0.0, -0.75, 1.0)),
    ];

    let mut lights = table_lights(vec3(1.0, 0.9, 0.74), table);
    for x in [-3.4f32, -1.7, 0.0, 1.7, 3.4] {
        lights.push(light(vec3(x, 0.3, EDGE + 0.3), vec3(1.0, 0.72, 0.42), 0.62, false));
    }
    lights.push(light(vec3(-2.6, 4.6, -2.6), vec3(1.0, 0.72, 0.4), 1.5, false));
    lights.push(light(vec3(2.6, 4.6, -2.6), vec3(0.9, 0.55, 0.9), 1.4, false));
    lights.push(light(vec3(-2.4, 4.5, 2.2), vec3(0.62, 0.8, 1.0), 2.0, false));
    lights.push(light(vec3(2.4, 4.5, 2.2), vec3(0.7, 0.8, 1.0), 2.0, false));
    for x in [-2.6f32, 0.0, 2.6] {
        lights.push(light(vec3(x, 0.3, HZ - 0.62), vec3(1.0, 0.78, 0.55), 0.55, false));
    }
    lights.push(light(vec3(-4.2, 2.2, -1.9), vec3(1.0, 0.7, 0.3), 1.1, false));
    lights.push(light(vec3(4.2, 2.2, -1.9), vec3(0.4, 0.55, 1.0), 1.3, false));
    lights.push(light(ghost, vec3(1.0, 0.86, 0.6), 0.6, false));
    lights.push(light(mirror + vec3(0.4, 0.0, 0.0), vec3(1.0, 0.82, 0.56), 0.7, false));
    lights.push(light(prop_table + vec3(-0.2, 0.5, 0.45), vec3(1.0, 0.7, 0.36), 0.3, false));
    for p in blues {
        lights.push(light(p, vec3(0.3, 0.45, 1.0), 0.5, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.165, 0.17), table, 3.1);
    // The fly gallery keeps the light from what is under it.
    lit.occlude(vec3(HX - 0.95, GALLERY - 0.12, -HZ), vec3(HX, GALLERY, 2.5));
    let bake = Bake { lit: &lit, gloss: detailed };

    let mut gold = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut velvet_mb = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut satin = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut scenery_mb = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // The stage: boards running up and down stage, out to its front edge.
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
        v.uv = vec2(v.position.x, v.position.z) * 0.5;
    }
    lit.floor(kit, floor, boards_tex, 0.0, (0.25, 30.0, 0.1));
    let mut apron = MeshBuilder::default();
    apron.grid(
        vec3(-OPEN, 0.0, -HZ),
        vec3(2.0 * OPEN, 0.0, 0.0),
        vec3(0.0, 0.0, EDGE + HZ),
        (2.0 * OPEN / c) as u32,
        3,
        WHITE,
        1.0,
    );
    for v in &mut apron.vertices {
        v.uv = vec2(v.position.x, v.position.z) * 0.5;
    }
    bake.put(kit, apron, boards_tex, None);

    // The marks on the boards: tape at the table's legs, a centre line,
    // crosses where things stand, and the trapdoor.
    let mut marks = MeshBuilder::default();
    let tape = |mb: &mut MeshBuilder, a: Vec2, b: Vec2, color: Color| {
        let d = (b - a).normalize_or_zero();
        let s = vec2(-d.y, d.x) * 0.022;
        let p = |q: Vec2| vec3(q.x, 0.003, q.y);
        face(mb, [p(a - s), p(b - s), p(b + s), p(a + s)], [Vec2::ZERO; 4], Vec3::Y, color);
    };
    let white = rgb(226, 222, 206);
    let yellow = rgb(236, 196, 60);
    let redtape = rgb(206, 50, 40);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let corner = vec2(sx * (table.x + 0.14), sz * (table.y + 0.14));
        tape(&mut marks, corner, corner - vec2(sx * 0.3, 0.0), white);
        tape(&mut marks, corner, corner - vec2(0.0, sz * 0.3), white);
    }
    for k in 0..5 {
        let z = -3.6 + k as f32 * 0.42;
        if k != 2 {
            tape(&mut marks, vec2(0.0, z), vec2(0.0, z + 0.22), white);
        }
    }
    tape(&mut marks, vec2(-0.2, -2.76), vec2(0.2, -2.76), white);
    for (at, color) in [
        (vec2(-2.9, 2.2), yellow),
        (vec2(2.95, 2.2), redtape),
        (vec2(-3.6, -2.3), redtape),
        (vec2(3.5, -2.5), yellow),
        (vec2(1.9, 2.5), white),
    ] {
        tape(&mut marks, at - vec2(0.12, 0.12), at + vec2(0.12, 0.12), color);
        tape(&mut marks, at - vec2(0.12, -0.12), at + vec2(0.12, -0.12), color);
    }
    for x in [-3.9f32, 3.9] {
        tape(&mut marks, vec2(x, -2.0), vec2(x, 0.4), yellow);
    }
    // The trapdoor: its joint, two hinges and a ring let into the boards.
    let trap = vec2(-3.45, 0.15);
    let dark = rgb(12, 10, 9);
    for (a, b) in [
        (vec2(-0.5, -0.5), vec2(0.5, -0.5)),
        (vec2(0.5, -0.5), vec2(0.5, 0.5)),
        (vec2(0.5, 0.5), vec2(-0.5, 0.5)),
        (vec2(-0.5, 0.5), vec2(-0.5, -0.5)),
    ] {
        let d = (b - a).normalize_or_zero();
        let s = vec2(-d.y, d.x) * 0.009;
        let p = |q: Vec2| vec3(trap.x + q.x, 0.002, trap.y + q.y);
        face(&mut marks, [p(a - s), p(b - s), p(b + s), p(a + s)], [Vec2::ZERO; 4], Vec3::Y, dark);
    }
    for z in [-0.3f32, 0.3] {
        iron.cuboid(vec3(trap.x - 0.5, 0.004, trap.y + z), vec3(0.2, 0.008, 0.06), 0.0, IRON, 1.0);
    }
    ring(&mut iron, vec3(trap.x + 0.36, 0.008, trap.y), (Vec3::X, Vec3::Z), 0.05, 0.007, 10, IRON);
    bake.put(kit, marks, None, None);

    // The walls: sooty brick, painted dark to shoulder height, a pale line
    // over the paint.
    let mut brick_mb = MeshBuilder::default();
    let dado = Color::new(0.42, 0.42, 0.46, 1.0);
    let hole = [(HX - OPEN, HX + OPEN, 0.0, OPEN_TOP)];
    for (k, w) in ws.iter().enumerate() {
        let holes: &[(f32, f32, f32, f32)] = if k == 0 { &hole } else { &[] };
        crate::more_halls::wall_with_holes(&mut brick_mb, w, holes, 0.0, 1.3, c, dado, 0.625);
        crate::more_halls::wall_with_holes(
            &mut brick_mb,
            w,
            holes,
            1.3,
            3.5,
            c * 1.5,
            WHITE,
            0.625,
        );
        crate::more_halls::wall_with_holes(
            &mut brick_mb,
            w,
            holes,
            3.5,
            CEIL,
            c * 2.0,
            WHITE,
            0.625,
        );
        if k != 0 {
            crate::more_halls::wall_box(
                &mut plain,
                w,
                w.length / 2.0,
                1.32,
                0.004,
                vec3(w.length, 0.05, 0.008),
                rgb(170, 160, 140),
            );
        }
    }
    bake.put(kit, brick_mb, brick_tex, None);

    // The grid: dark slats on heavy beams, far above.
    let mut grid = MeshBuilder::default();
    grid.grid(
        vec3(-HX, CEIL, -HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, 2.0 * HZ),
        (HX / c) as u32,
        (HZ / c) as u32,
        Color::new(0.34, 0.32, 0.32, 1.0),
        2.0,
    );
    for k in 0..6 {
        let x = -HX + (k as f32 + 0.5) * 2.0 * HX / 6.0;
        grid.cuboid(
            vec3(x, CEIL - 0.11, 0.0),
            vec3(0.16, 0.22, 2.0 * HZ),
            0.0,
            tone(WOOD, 0.5),
            1.0,
        );
    }
    for z in [-2.9f32, 0.0, 2.9] {
        grid.cuboid(
            vec3(0.0, CEIL - 0.26, z),
            vec3(2.0 * HX, 0.12, 0.2),
            0.0,
            tone(WOOD, 0.45),
            1.0,
        );
    }
    bake.put(kit, grid, wood_tex, None);

    // The proscenium: its gilded reveals and the moulding round the
    // opening.
    let cream = rgb(214, 196, 150);
    for s in [-1.0f32, 1.0] {
        let x = s * OPEN;
        let mut jamb = MeshBuilder::default();
        jamb.grid(
            vec3(x, 0.0, -HZ - WALL_T),
            vec3(0.0, 0.0, WALL_T),
            vec3(0.0, OPEN_TOP, 0.0),
            2,
            (OPEN_TOP / c) as u32,
            cream,
            1.0,
        );
        plain.vertices.extend(jamb.vertices.iter().map(|v| {
            let mut v = *v;
            v.normal = vec4(-s, 0.0, 0.0, 0.0);
            v
        }));
        let first = (plain.vertices.len() - jamb.vertices.len()) as u16;
        plain.indices.extend(jamb.indices.iter().map(|i| i + first));
        for (z, w) in [(-HZ - 0.03, 0.1), (-HZ - WALL_T + 0.05, 0.1), (-HZ - WALL_T / 2.0, 0.05)] {
            gold.cuboid(
                vec3(x - s * 0.02, OPEN_TOP / 2.0, z),
                vec3(0.05, OPEN_TOP, w),
                0.0,
                GOLD,
                1.0,
            );
        }
        // A gilt pilaster on the wall each side of the opening.
        gold.cuboid(
            vec3(x + s * 0.09, OPEN_TOP / 2.0, -HZ + 0.03),
            vec3(0.18, OPEN_TOP, 0.06),
            0.0,
            GOLD,
            1.0,
        );
        gold.cuboid(
            vec3(x + s * 0.09, OPEN_TOP + 0.08, -HZ + 0.05),
            vec3(0.3, 0.16, 0.1),
            0.0,
            GOLD,
            1.0,
        );
    }
    face(
        &mut plain,
        [
            vec3(-OPEN, OPEN_TOP, -HZ - WALL_T),
            vec3(OPEN, OPEN_TOP, -HZ - WALL_T),
            vec3(OPEN, OPEN_TOP, -HZ),
            vec3(-OPEN, OPEN_TOP, -HZ),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Y,
        cream,
    );
    gold.cuboid(
        vec3(0.0, OPEN_TOP + 0.02, -HZ - 0.03),
        vec3(2.0 * OPEN, 0.05, 0.1),
        0.0,
        GOLD,
        1.0,
    );

    // The house curtain: gathered up to each side and tied back, under a
    // valance of five swags, all fringed with gold.
    let cz = -HZ + 0.2;
    let top = OPEN_TOP + 0.02;
    let velvet_uv = |p: Vec3| vec2(p.x * 0.9, -p.y * 0.45);
    let (cu, cv) = if detailed {
        (26, 18)
    } else if medium {
        (18, 12)
    } else {
        (12, 8)
    };
    for s in [-1.0f32, 1.0] {
        let (tie, vt) = (1.85, 0.56);
        let f = |u: f32, v: f32| {
            let (xo, xi, y, pinch) = if v < vt {
                let t = v / vt;
                (
                    5.44 - 0.1 * t,
                    3.25 + 1.4 * t.powf(2.2),
                    top + (tie - top) * t - 0.5 * u * (t * PI).sin() * (1.0 - t),
                    1.0 - 0.55 * t * t,
                )
            } else {
                let t = (v - vt) / (1.0 - vt);
                (
                    5.34 + 0.1 * smooth(0.0, 0.5, t),
                    4.65 - 0.25 * smooth(0.0, 0.6, t),
                    tie + (0.02 - tie) * t,
                    0.45 + 0.4 * smooth(0.0, 0.5, t),
                )
            };
            let fold = (u * TAU * 6.5 + 0.8).sin() * 0.075 * pinch
                + (u * TAU * 2.3 + v * 3.0).sin() * 0.02;
            vec3(s * (xo + (xi - xo) * u), y, cz + fold + 0.02 * u)
        };
        sheet(&mut velvet_mb, (cu, cv), f, velvet_uv, Vec3::Z, RED);
        // The fringe down the leading edge and along the hem.
        let n = cv * 2;
        let edge: Vec<Vec3> = (0..=n)
            .map(|k| f(1.0, vt * k as f32 / n as f32) + vec3(-s * 0.01, 0.0, 0.012))
            .collect();
        for w in edge.windows(2) {
            let d = vec3(-s * 0.05, -0.085, 0.0);
            face(&mut gold, [w[0], w[1], w[1] + d, w[0] + d], [Vec2::ZERO; 4], Vec3::Z, GOLD);
        }
        let hem: Vec<Vec3> =
            (0..=cu).map(|k| f(k as f32 / cu as f32, 1.0) + vec3(0.0, 0.09, 0.012)).collect();
        fringe(&mut gold, &hem, 0.085, Vec3::Z);
        // The tie-back: a gold rope round the gathered cloth, two tassels.
        let (a, b) = (vec3(s * 5.4, tie + 0.1, cz + 0.07), vec3(s * 4.52, tie - 0.06, cz + 0.11));
        for k in 0..6 {
            let p = |t: f32| {
                a.lerp(b, t) + Vec3::Z * 0.05 * (t * PI).sin() - Vec3::Y * 0.05 * (t * PI).sin()
            };
            tube(&mut gold, p(k as f32 / 6.0), p((k + 1) as f32 / 6.0), 0.022, 6, GOLD);
        }
        for (dx, len) in [(0.0f32, 0.42f32), (0.09, 0.56)] {
            let knot = b + vec3(s * dx, -0.02, 0.03);
            tube(&mut gold, knot, knot - Vec3::Y * len, 0.008, 3, GOLD);
            tassel(&mut gold, knot - Vec3::Y * len, 0.24, 6);
        }
    }
    let swags = 5.0;
    let span = OPEN + 0.2;
    let valance = |u: f32, v: f32| {
        let fl = (u * swags).fract();
        let bow = (fl * PI).sin().max(0.0);
        let depth = 0.42 + 0.5 * bow.powf(0.8);
        let fold = (v * TAU * 2.4).sin() * 0.05 * bow + 0.05 * (1.0 - bow) * (v * 6.0).min(1.0);
        vec3(-span + 2.0 * span * u, top + 0.2 - v * depth, cz + 0.16 + fold + 0.05 * v)
    };
    let vu = if detailed {
        60
    } else if medium {
        40
    } else {
        25
    };
    sheet(&mut velvet_mb, (vu, 5), valance, velvet_uv, Vec3::Z, tone(RED, 0.92));
    let hem: Vec<Vec3> =
        (0..=vu).map(|k| valance(k as f32 / vu as f32, 1.0) + vec3(0.0, 0.03, 0.01)).collect();
    fringe(&mut gold, &hem, 0.1, Vec3::Z);
    for k in 0..=5 {
        let p = valance((k as f32 / swags).clamp(0.002, 0.998), 0.0) + vec3(0.0, -0.1, 0.1);
        ball(&mut gold, p + Vec3::Y * 0.02, Vec3::splat(0.07), 6, GOLD);
        tube(&mut gold, p, p - Vec3::Y * 0.5, 0.01, 3, GOLD);
        tassel(&mut gold, p - Vec3::Y * 0.5, 0.3, 6);
    }
    // The pelmet over the valance: a gilt cornice with rosettes.
    gold.cuboid(
        vec3(0.0, top + 0.27, cz + 0.08),
        vec3(2.0 * span + 0.3, 0.16, 0.3),
        0.0,
        GOLD,
        1.0,
    );
    gold.cuboid(
        vec3(0.0, top + 0.38, cz + 0.1),
        vec3(2.0 * span + 0.5, 0.07, 0.38),
        0.0,
        tone(GOLD, 0.85),
        1.0,
    );
    if medium {
        for k in 0..12 {
            let x = -span + 2.0 * span * (k as f32 + 0.5) / 12.0;
            ball(
                &mut gold,
                vec3(x, top + 0.27, cz + 0.23),
                vec3(0.06, 0.06, 0.03),
                6,
                tone(GOLD, 1.1),
            );
        }
    }

    // The footlights: a row of brass shells along the stage's edge, and
    // the prompter's box in the middle.
    wood.cuboid(
        vec3(0.0, 0.03, EDGE + 0.06),
        vec3(2.0 * OPEN, 0.06, 0.12),
        0.0,
        tone(WOOD, 0.6),
        1.0,
    );
    for &p in &foots {
        let first = gold.len();
        gold.dome(p + Vec3::Y * 0.02, 0.12, Vec3::X, Vec3::Y, -Vec3::Z, segs.min(10), 3, GOLD);
        for v in &mut gold.vertices[first..] {
            v.position.z = p.z + (v.position.z - p.z) * 0.7;
        }
        ball(&mut glow, p + vec3(0.0, 0.07, -0.01), Vec3::splat(0.04), 6, rgb(255, 226, 160));
        disc_facing(&mut glow, p + vec3(0.0, 0.065, -0.05), Vec3::Z, 0.085, 10, rgb(214, 150, 70));
        halos.push((p + vec3(0.0, 0.08, 0.02), 0.2, Color::new(1.0, 0.78, 0.45, 0.4)));
    }
    let hood = vec3(0.0, 0.0, EDGE + 0.5);
    let first = wood.len();
    wood.dome(hood, 0.62, Vec3::X, Vec3::Y, -Vec3::Z, 16, 5, tone(WOOD, 0.75));
    for v in &mut wood.vertices[first..] {
        v.position.y *= 0.7;
        v.position.z = hood.z + (v.position.z - hood.z) * 0.72;
    }
    disc_facing(&mut glow, hood + vec3(0.0, 0.12, -0.3), Vec3::Z, 0.09, 10, rgb(255, 214, 140));
    face(
        &mut glow,
        [
            hood + vec3(-0.2, 0.01, -0.3),
            hood + vec3(0.2, 0.01, -0.3),
            hood + vec3(0.2, 0.2, -0.38),
            hood + vec3(-0.2, 0.2, -0.38),
        ],
        [Vec2::ZERO; 4],
        Vec3::Z,
        rgb(190, 176, 140),
    );

    // The scenery: the painted drop on its battens before the back wall,
    // and a ground row of balustrade standing in front of it.
    let dz = HZ - 0.42;
    let (dw, d0, d1) = (4.05, 0.14, 4.72);
    let mut drop_mb = MeshBuilder::default();
    let wave = |u: f32, v: f32| {
        vec3(
            -dw + 2.0 * dw * u,
            d1 + (d0 - d1) * v,
            dz + 0.012 * (u * 23.0).sin() * (0.3 + v) + 0.01 * (u * 7.0 + 1.0).sin(),
        )
    };
    sheet(
        &mut drop_mb,
        (if detailed { 40 } else { 20 }, if detailed { 22 } else { 12 }),
        wave,
        |p| vec2(1.0 - (p.x + dw) / (2.0 * dw), (d1 - p.y) / (d1 - d0)),
        -Vec3::Z,
        WHITE,
    );
    bake.put(kit, drop_mb, drop_tex, None);
    for y in [d0 - 0.02, d1 + 0.03] {
        tube(&mut iron, vec3(-dw - 0.2, y, dz), vec3(dw + 0.2, y, dz), 0.028, 6, tone(IRON, 1.6));
    }
    for x in [-3.6f32, -1.2, 1.2, 3.6] {
        tube(&mut wood, vec3(x, d1 + 0.03, dz), vec3(x, CEIL, dz), 0.008, 4, ROPE);
    }
    let gz = HZ - 0.82;
    for k in 0..8 {
        let (x0, x1) = (-3.2 + k as f32 * 0.8, -2.4 + k as f32 * 0.8);
        face(
            &mut scenery_mb,
            [vec3(x0, 0.0, gz), vec3(x1, 0.0, gz), vec3(x1, 0.86, gz), vec3(x0, 0.86, gz)],
            [vec2(0.502, 0.998), vec2(0.998, 0.998), vec2(0.998, 0.502), vec2(0.502, 0.502)],
            -Vec3::Z,
            Color::new(0.8, 0.78, 0.8, 1.0),
        );
        if k % 3 == 0 {
            tube(
                &mut wood,
                vec3(x0 + 0.4, 0.8, gz + 0.02),
                vec3(x0 + 0.4, 0.0, gz + 0.34),
                0.014,
                4,
                WOOD,
            );
        }
    }
    // The lights of the ground row: a trough behind the balustrade.
    iron.cuboid(vec3(0.0, 0.05, gz + 0.2), vec3(6.2, 0.1, 0.14), 0.0, tone(IRON, 1.3), 1.0);
    face(
        &mut glow,
        [
            vec3(-3.0, 0.102, gz + 0.14),
            vec3(3.0, 0.102, gz + 0.14),
            vec3(3.0, 0.102, gz + 0.26),
            vec3(-3.0, 0.102, gz + 0.26),
        ],
        [Vec2::ZERO; 4],
        Vec3::Y,
        rgb(255, 214, 150),
    );

    // The wing flats: painted canvas on timber frames, braced from behind.
    for s in [-1.0f32, 1.0] {
        for z0 in [-0.9f32, 1.5] {
            let (outer, inner) = (vec3(s * 5.2, 0.0, z0 + 0.22), vec3(s * 3.98, 0.0, z0 - 0.2));
            let along = inner - outer;
            let n = vec3(-along.z, 0.0, along.x).normalize_or_zero();
            let n = if n.z > 0.0 { -n } else { n };
            let h = 3.75;
            let (nu, nv) = (if medium { 3 } else { 2 }, if detailed { 9 } else { 4 });
            for j in 0..nv {
                for i in 0..nu {
                    let (u0, u1) = (i as f32 / nu as f32, (i + 1) as f32 / nu as f32);
                    let (v0, v1) = (j as f32 / nv as f32, (j + 1) as f32 / nv as f32);
                    let p = |u: f32, v: f32| outer + along * u + Vec3::Y * h * (1.0 - v);
                    let t = |u: f32, v: f32| vec2(0.004 + 0.492 * u, 0.004 + 0.992 * v);
                    face(
                        &mut scenery_mb,
                        [p(u0, v1), p(u1, v1), p(u1, v0), p(u0, v0)],
                        [t(u0, v1), t(u1, v1), t(u1, v0), t(u0, v0)],
                        n,
                        WHITE,
                    );
                    let q = |u: f32, v: f32| p(u, v) - n * 0.03;
                    face(
                        &mut plain,
                        [q(u0, v1), q(u1, v1), q(u1, v0), q(u0, v0)],
                        [Vec2::ZERO; 4],
                        -n,
                        CANVAS,
                    );
                }
            }
            // The frame on the back: stiles, rails, a brace and its weight.
            let back = -n * 0.05;
            let d = along.normalize_or_zero();
            let len = along.length();
            for u in [0.03f32, 0.97] {
                let p = outer + along * u + back;
                tube(&mut wood, p, p + Vec3::Y * h, 0.028, 4, WOOD);
            }
            let rails: &[f32] =
                if medium { &[0.04, 1.3, 2.5, h - 0.04] } else { &[0.04, h - 0.04] };
            for &y in rails {
                tube(
                    &mut wood,
                    outer + back + Vec3::Y * y,
                    inner + back + Vec3::Y * y,
                    0.026,
                    4,
                    WOOD,
                );
            }
            tube(
                &mut wood,
                outer + back + d * 0.05 + Vec3::Y * 2.5,
                outer + back + d * (len * 0.5) + Vec3::Y * 1.3,
                0.02,
                4,
                WOOD,
            );
            let foot = outer + along * 0.5 - n * 0.85;
            tube(
                &mut wood,
                outer + along * 0.5 + back + Vec3::Y * 2.3,
                foot,
                0.02,
                5,
                tone(WOOD, 0.85),
            );
            iron.cuboid(foot + Vec3::Y * 0.05, vec3(0.2, 0.1, 0.14), 0.4, tone(IRON, 1.4), 1.0);
        }
    }
    bake.put(kit, scenery_mb, scenery_tex, None);

    // Under the grid: battens of lanterns, their ropes, two borders of
    // dark cloth and a drop rolled up on its batten.
    for (z, y, gels, dir) in battens {
        tube(&mut iron, vec3(-4.7, y, z), vec3(4.7, y, z), 0.03, 6, tone(IRON, 1.5));
        for x in [-3.8f32, 0.0, 3.8] {
            tube(&mut wood, vec3(x, y, z), vec3(x, CEIL, z), 0.008, 4, ROPE);
        }
        let n = gels.len();
        for (k, &gel) in gels.iter().enumerate() {
            if !medium && k % 2 == 1 {
                continue;
            }
            let x = -3.3 + 6.6 * k as f32 / (n - 1) as f32;
            let aim = (dir + vec3(-x * 0.06, 0.0, 0.0)).normalize_or_zero();
            let l = Lantern { at: vec3(x, y - 0.3, z), dir: aim, gel, hang: 0.3 };
            let lens = lantern(&mut iron, &mut glow, &l, if detailed { 8 } else { 6 });
            halos.push((lens, 0.2, Color::new(gel.r, gel.g, gel.b, 0.5)));
        }
    }
    for (z, drop) in [(-1.55f32, 0.95f32), (1.25, 1.2)] {
        let border = |u: f32, v: f32| {
            vec3(
                -HX + 0.05 + (2.0 * HX - 0.1) * u,
                CEIL - 0.3 - drop * v,
                z + 0.05 * (u * 60.0).sin(),
            )
        };
        sheet(
            &mut velvet_mb,
            (if detailed { 44 } else { 22 }, 2),
            border,
            velvet_uv,
            -Vec3::Z,
            Color::new(0.28, 0.24, 0.26, 1.0),
        );
        tube(
            &mut iron,
            vec3(-4.9, CEIL - 0.3, z),
            vec3(4.9, CEIL - 0.3, z),
            0.025,
            5,
            tone(IRON, 1.5),
        );
    }
    tube(&mut plain, vec3(-4.3, 5.55, 3.05), vec3(4.3, 5.55, 3.05), 0.12, 10, CANVAS);
    for x in [-3.9f32, 0.0, 3.9] {
        tube(&mut wood, vec3(x, 5.55, 3.05), vec3(x, CEIL, 3.05), 0.008, 4, ROPE);
        ring(&mut wood, vec3(x, 5.55, 3.05), (Vec3::Y, Vec3::Z), 0.125, 0.008, 8, ROPE);
    }

    // The fly gallery along the right wall: a deck on brackets, the pin
    // rail with its lines up to the grid, coils of rope, sandbags.
    let (gx, g0, g1) = (HX - 0.95, -HZ + 0.02, 2.5);
    wood.cuboid(
        vec3((gx + HX) / 2.0, GALLERY - 0.06, (g0 + g1) / 2.0),
        vec3(HX - gx, 0.12, g1 - g0),
        0.0,
        WOOD,
        1.0,
    );
    wood.cuboid(
        vec3(gx + 0.04, GALLERY - 0.16, (g0 + g1) / 2.0),
        vec3(0.08, 0.2, g1 - g0),
        0.0,
        tone(WOOD, 0.8),
        1.0,
    );
    for k in 0..5 {
        let z = g0 + 0.3 + k as f32 * (g1 - g0 - 0.6) / 4.0;
        tube(
            &mut iron,
            vec3(HX - 0.02, GALLERY - 0.85, z),
            vec3(gx + 0.1, GALLERY - 0.14, z),
            0.02,
            5,
            tone(IRON, 1.6),
        );
        tube(
            &mut wood,
            vec3(gx + 0.05, GALLERY, z),
            vec3(gx + 0.05, GALLERY + 1.0, z),
            0.035,
            5,
            WOOD,
        );
    }
    wood.cuboid(
        vec3(gx + 0.05, GALLERY + 1.0, (g0 + g1) / 2.0),
        vec3(0.14, 0.09, g1 - g0),
        0.0,
        WOOD,
        1.0,
    );
    tube(
        &mut wood,
        vec3(gx + 0.05, GALLERY + 0.5, g0),
        vec3(gx + 0.05, GALLERY + 0.5, g1),
        0.02,
        5,
        WOOD,
    );
    let lines = if detailed {
        18
    } else if medium {
        14
    } else {
        7
    };
    for k in 0..lines {
        let z = g0 + 0.25 + k as f32 * (g1 - g0 - 0.5) / (lines - 1) as f32;
        let pin = vec3(gx + 0.05, GALLERY + 1.0, z);
        tube(&mut wood, pin - Vec3::Y * 0.1, pin + Vec3::Y * 0.12, 0.012, 3, tone(WOOD, 1.15));
        let lean = (hash(k, 3, 77) - 0.5) * 0.5;
        tube(&mut wood, pin, vec3(gx - 0.1 - hash(k, 1, 77) * 0.5, CEIL, z + lean), 0.007, 3, ROPE);
        if k % 3 == 1 && medium {
            ring(
                &mut wood,
                pin + vec3(-0.085, -0.2, 0.0),
                (Vec3::Y, Vec3::Z),
                0.13,
                0.016,
                8,
                ROPE,
            );
        }
        if k % 4 == 2 && medium {
            // A sandbag on its line, hanging beside the gallery.
            let x = gx - 0.3 - hash(k, 5, 77) * 0.25;
            let y = 2.95 + hash(k, 6, 77) * 0.5;
            tube(&mut wood, vec3(x, y + 0.3, z), vec3(x, CEIL, z), 0.007, 4, ROPE);
            plain.lathe(
                vec3(x, y, z),
                &[
                    (0.0, 0.02),
                    (0.03, 0.08),
                    (0.14, 0.1),
                    (0.24, 0.07),
                    (0.28, 0.025),
                    (0.3, 0.035),
                    (0.33, 0.012),
                ],
                segs.min(10),
                Color::new(0.3, 0.25, 0.18, 1.0),
            );
        }
    }

    // The steep stair up to the gallery, against the wall in the corner.
    let (sx, s0, s1) = (HX - 0.34, HZ - 0.2, g1 - 0.05);
    let steps = if detailed { 15 } else { 10 };
    for dx in [-0.27f32, 0.27] {
        let (a, b) = (vec3(sx + dx, 0.0, s0), vec3(sx + dx, GALLERY, s1));
        for k in 0..4 {
            let (p, q) = (a.lerp(b, k as f32 / 4.0), a.lerp(b, (k + 1) as f32 / 4.0));
            let up = vec3(0.0, 0.07, 0.03);
            let w = Vec3::X * 0.022;
            for (o, n) in [(w, Vec3::X), (-w, -Vec3::X)] {
                face(
                    &mut wood,
                    [p - up + o, q - up + o, q + up + o, p + up + o],
                    [Vec2::ZERO; 4],
                    n,
                    WOOD,
                );
            }
            face(
                &mut wood,
                [p - up - w, q - up - w, q - up + w, p - up + w],
                [Vec2::ZERO; 4],
                -Vec3::Y,
                tone(WOOD, 0.7),
            );
            face(
                &mut wood,
                [p + up - w, q + up - w, q + up + w, p + up + w],
                [Vec2::ZERO; 4],
                Vec3::Y,
                WOOD,
            );
        }
        if dx < 0.0 {
            // The handrail on the open side.
            let lift = Vec3::Y * 0.9;
            tube(&mut iron, a + lift, b + lift, 0.016, 5, tone(IRON, 1.8));
            for k in 0..=4 {
                let p = a.lerp(b, k as f32 / 4.0);
                tube(&mut iron, p, p + lift, 0.01, 4, tone(IRON, 1.8));
            }
        }
    }
    for k in 1..steps {
        let t = k as f32 / steps as f32;
        let p = vec3(sx, GALLERY * t, s0 + (s1 - s0) * t);
        wood.cuboid(p, vec3(0.52, 0.03, 0.2), 0.0, WOOD, 1.0);
    }

    // The two lamps on stands in the downstage corners, each throwing its
    // colour along its side of the stage.
    let mut cones = MeshBuilder::default();
    for (at, aim, gel) in stand_lamps {
        let foot = vec3(at.x, 0.0, at.z);
        for k in 0..3 {
            let a = k as f32 * TAU / 3.0 + 0.5;
            tube(
                &mut iron,
                foot + vec3(a.cos() * 0.3, 0.0, a.sin() * 0.3),
                foot + Vec3::Y * 0.8,
                0.014,
                5,
                tone(IRON, 1.6),
            );
        }
        tube(&mut iron, foot + Vec3::Y * 0.6, at - Vec3::Y * 0.02, 0.018, 6, tone(IRON, 1.8));
        let dir = (aim - at).normalize_or_zero();
        let l = Lantern { at: at + Vec3::Y * 0.02, dir, gel, hang: -0.14 };
        let lens = lantern(&mut iron, &mut glow, &l, segs.min(12));
        halos.push((lens, 0.3, Color::new(gel.r, gel.g, gel.b, 0.6)));
        if detailed {
            // The beam: a cone of coloured haze, fading along its length.
            let side = dir.cross(Vec3::Y).normalize_or_zero();
            let up = side.cross(dir);
            let n = 14;
            for k in 0..n {
                let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
                let p = |a: f32, t: f32| {
                    lens + dir * 2.6 * t + (side * a.cos() + up * a.sin()) * (0.09 + 0.55 * t)
                };
                let near = Color::new(gel.r, gel.g, gel.b, 0.11);
                let far = Color::new(gel.r, gel.g, gel.b, 0.0);
                let nm = |a: f32| side * a.cos() + up * a.sin();
                let i = [
                    cones.push(p(a0, 0.0), Vec2::ZERO, nm(a0), near),
                    cones.push(p(a1, 0.0), Vec2::ZERO, nm(a1), near),
                    cones.push(p(a1, 1.0), Vec2::ZERO, nm(a1), far),
                    cones.push(p(a0, 1.0), Vec2::ZERO, nm(a0), far),
                ];
                cones.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
    }
    kit.add(cones, None, Surface::haze(1.5), Layer::Blended);

    // The throne on its dais, before the drop.
    let t = throne;
    velvet_mb.cuboid(t + vec3(0.0, 0.09, -0.1), vec3(1.7, 0.18, 1.3), 0.0, tone(RED, 0.8), 1.0);
    velvet_mb.cuboid(t + vec3(0.0, 0.27, 0.05), vec3(1.25, 0.18, 0.95), 0.0, tone(RED, 0.9), 1.0);
    gold.cuboid(t + vec3(0.0, 0.18, -0.755), vec3(1.72, 0.03, 0.02), 0.0, GOLD, 1.0);
    gold.cuboid(t + vec3(0.0, 0.36, -0.43), vec3(1.27, 0.03, 0.02), 0.0, GOLD, 1.0);
    let seat = t + vec3(0.0, 0.36, 0.1);
    gold.cuboid(seat + vec3(0.0, 0.2, 0.0), vec3(0.72, 0.4, 0.62), 0.0, GOLD, 1.0);
    cushion(&mut velvet_mb, seat + vec3(0.0, 0.45, -0.02), vec3(0.6, 0.12, 0.54), 0.0, RED);
    gold.cuboid(seat + vec3(0.0, 1.0, 0.29), vec3(0.72, 2.0, 0.1), 0.0, GOLD, 1.0);
    velvet_mb.cuboid(seat + vec3(0.0, 1.12, 0.235), vec3(0.52, 1.2, 0.02), 0.0, RED, 1.0);
    // The back's crest: a carved arch with a sunburst, between finials.
    ball(&mut gold, seat + vec3(0.0, 2.0, 0.29), vec3(0.36, 0.34, 0.055), segs.min(10), GOLD);
    ball(
        &mut gold,
        seat + vec3(0.0, 2.02, 0.245),
        vec3(0.2, 0.2, 0.03),
        segs.min(10),
        tone(GOLD, 1.12),
    );
    for k in 0..9 {
        let a = PI * (k as f32 + 0.5) / 9.0;
        let d = vec3(a.cos(), a.sin(), 0.0);
        tube(
            &mut gold,
            seat + vec3(0.0, 2.02, 0.24) + d * 0.2,
            seat + vec3(0.0, 2.02, 0.25) + d * 0.31,
            0.012,
            4,
            GOLD_DARK,
        );
    }
    // Buttons in the velvet of the back, a gilt border round it.
    for (dx, dy, w, h) in [
        (0.0f32, 0.5f32, 0.56f32, 0.03f32),
        (0.0, 1.74, 0.56, 0.03),
        (-0.275, 1.12, 0.03, 1.27),
        (0.275, 1.12, 0.03, 1.27),
    ] {
        gold.cuboid(seat + vec3(dx, dy, 0.228), vec3(w, h, 0.02), 0.0, GOLD_DARK, 1.0);
    }
    if medium {
        for j in 0..5 {
            for i in 0..3 {
                let x = (i as f32 - 1.0) * 0.15 + if j % 2 == 0 { 0.0 } else { 0.075 };
                if x.abs() < 0.22 {
                    ball(
                        &mut gold,
                        seat + vec3(x, 0.68 + j as f32 * 0.22, 0.222),
                        Vec3::splat(0.016),
                        6,
                        GOLD,
                    );
                }
            }
        }
    }
    ball(&mut gold, seat + vec3(0.0, 2.42, 0.29), Vec3::splat(0.07), 8, GOLD);
    for dx in [-0.34f32, 0.34] {
        gold.cuboid(seat + vec3(dx, 1.0, 0.29), vec3(0.08, 2.04, 0.12), 0.0, GOLD_DARK, 1.0);
    }
    gold.cuboid(seat + vec3(0.0, 0.03, -0.31), vec3(0.74, 0.06, 0.02), 0.0, GOLD_DARK, 1.0);
    gold.cuboid(seat + vec3(0.0, 0.37, -0.31), vec3(0.74, 0.06, 0.02), 0.0, GOLD_DARK, 1.0);
    for s in [-1.0f32, 1.0] {
        ball(&mut gold, seat + vec3(s * 0.33, 2.08, 0.29), Vec3::splat(0.06), 8, GOLD);
        gold.cuboid(seat + vec3(s * 0.33, 0.6, -0.02), vec3(0.09, 0.4, 0.56), 0.0, GOLD, 1.0);
        velvet_mb.cuboid(
            seat + vec3(s * 0.33, 0.815, -0.02),
            vec3(0.11, 0.035, 0.5),
            0.0,
            RED,
            1.0,
        );
        ball(&mut gold, seat + vec3(s * 0.33, 0.8, -0.32), Vec3::splat(0.065), 8, GOLD);
    }
    if medium {
        // Jewels on the crest.
        for (dx, dy, color) in [
            (0.0f32, 2.02f32, rgb(210, 30, 50)),
            (-0.26, 1.92, rgb(40, 90, 220)),
            (0.26, 1.92, rgb(30, 170, 90)),
        ] {
            ball(&mut glow, seat + vec3(dx, dy, 0.215), Vec3::splat(0.028), 8, color);
        }
    }

    // The ghost light: a bare bulb in a cage on a pole, left burning.
    let foot = vec3(ghost.x, 0.0, ghost.z);
    iron.lathe(
        foot,
        &[(0.0, 0.2), (0.025, 0.2), (0.05, 0.03), (1.4, 0.016)],
        segs,
        tone(IRON, 1.6),
    );
    ball(&mut glow, ghost, vec3(0.05, 0.065, 0.05), 10, rgb(255, 240, 200));
    iron.lathe(ghost - Vec3::Y * 0.13, &[(0.0, 0.025), (0.06, 0.03)], 8, GOLD_DARK);
    for k in 0..3 {
        let a = k as f32 * PI / 3.0;
        ring(
            &mut iron,
            ghost,
            (vec3(a.cos(), 0.0, a.sin()), Vec3::Y),
            0.1,
            0.004,
            8,
            tone(IRON, 2.0),
        );
    }
    halos.push((ghost, 0.5, Color::new(1.0, 0.88, 0.62, 0.5)));

    // The prop table under the gallery: masks, a crown on its cushion, a
    // candelabrum, a goblet, a sword against the wall.
    let pt = prop_table;
    wood.cuboid(pt, vec3(0.62, 0.05, 1.7), 0.0, WOOD, 1.0);
    for (dx, dz) in [(-0.25f32, -0.75f32), (0.25, -0.75), (-0.25, 0.75), (0.25, 0.75)] {
        wood.cuboid(pt + vec3(dx, -0.4, dz), vec3(0.06, 0.78, 0.06), 0.0, tone(WOOD, 0.85), 1.0);
    }
    wood.cuboid(pt + vec3(0.0, -0.55, 0.0), vec3(0.04, 0.05, 1.5), 0.0, tone(WOOD, 0.85), 1.0);
    let on = pt + Vec3::Y * 0.025;
    mask(&mut gold, &mut iron, on + vec3(0.0, 0.0, -0.62), -Vec3::X, true);
    mask(
        &mut plain,
        &mut iron,
        on + vec3(0.05, 0.0, -0.36),
        vec3(-1.0, 0.0, 0.25).normalize(),
        false,
    );
    cushion(&mut velvet_mb, on + vec3(-0.02, 0.05, -0.02), vec3(0.34, 0.1, 0.34), 0.3, RED);
    let crown = on + vec3(-0.02, 0.1, -0.02);
    gold.lathe(crown, &[(0.0, 0.1), (0.02, 0.105), (0.07, 0.1), (0.075, 0.094)], segs, GOLD);
    for k in 0..8 {
        let a = k as f32 * TAU / 8.0;
        let p = crown + vec3(a.cos() * 0.098, 0.07, a.sin() * 0.098);
        gold.lathe(p, &[(0.0, 0.022), (0.07, 0.0)], 5, GOLD);
        ball(&mut glow, p + Vec3::Y * 0.078, Vec3::splat(0.011), 6, rgb(236, 230, 214));
        if k % 2 == 0 {
            let j = crown + vec3(a.cos() * 0.106, 0.04, a.sin() * 0.106);
            ball(
                &mut glow,
                j,
                Vec3::splat(0.014),
                6,
                if k % 4 == 0 { rgb(200, 30, 50) } else { rgb(40, 80, 200) },
            );
        }
    }
    let cand = on + vec3(0.02, 0.0, 0.45);
    gold.lathe(
        cand,
        &[
            (0.0, 0.09),
            (0.015, 0.09),
            (0.04, 0.03),
            (0.14, 0.018),
            (0.17, 0.035),
            (0.2, 0.018),
            (0.34, 0.014),
            (0.36, 0.03),
        ],
        segs.min(12),
        GOLD,
    );
    let mut flames = Vec::new();
    for (dz, rise) in [(-0.16f32, 0.0f32), (0.0, 0.07), (0.16, 0.0)] {
        let cup = cand + vec3(0.0, 0.36 + rise, dz);
        if dz != 0.0 {
            for k in 0..5 {
                let p = |t: f32| cand + vec3(0.0, 0.3 + 0.06 * t - 0.05 * (t * PI).sin(), dz * t);
                tube(&mut gold, p(k as f32 / 5.0), p((k + 1) as f32 / 5.0), 0.009, 5, GOLD);
            }
        }
        gold.lathe(cup - Vec3::Y * 0.02, &[(0.0, 0.012), (0.02, 0.028), (0.025, 0.02)], 8, GOLD);
        flames.push(candle(&mut plain, &mut glow, cup, 0.16));
    }
    halos.push((flames[1], 0.22, Color::new(1.0, 0.76, 0.4, 0.5)));
    gold.lathe(
        on + vec3(-0.12, 0.0, 0.7),
        &[(0.0, 0.04), (0.01, 0.04), (0.02, 0.01), (0.09, 0.01), (0.11, 0.04), (0.19, 0.045)],
        10,
        tone(GOLD, 0.9),
    );
    // The sword: leaning on the wall beside the table.
    let (tip, hilt) = (vec3(HX - 0.32, 0.0, pt.z + 1.05), vec3(HX - 0.05, 1.05, pt.z + 1.1));
    let w = vec3(0.0, 0.0, 0.022);
    face(&mut satin, [tip, tip, hilt + w, hilt - w], [Vec2::ZERO; 4], -Vec3::X, rgb(200, 204, 214));
    let up = (hilt - tip).normalize_or_zero();
    tube(&mut gold, hilt - Vec3::Z * 0.11, hilt + Vec3::Z * 0.11, 0.012, 5, GOLD);
    tube(&mut iron, hilt, hilt + up * 0.17, 0.014, 5, rgb(60, 24, 20));
    ball(&mut gold, hilt + up * 0.19, Vec3::splat(0.025), 8, GOLD);

    // The costume rail on the left: gowns of every colour.
    let rail = (vec3(-HX + 0.55, 1.78, -0.4), vec3(-HX + 0.55, 1.78, 1.3));
    tube(&mut iron, rail.0, rail.1, 0.016, 6, tone(GOLD, 0.7));
    for end in [rail.0, rail.1] {
        for dx in [-0.25f32, 0.25] {
            tube(&mut iron, end, vec3(end.x + dx, 0.0, end.z), 0.014, 5, tone(GOLD, 0.7));
        }
        tube(
            &mut iron,
            vec3(end.x - 0.17, 0.55, end.z),
            vec3(end.x + 0.17, 0.55, end.z),
            0.01,
            4,
            tone(GOLD, 0.7),
        );
    }
    let gowns = if medium { 8 } else { 5 };
    for k in 0..gowns {
        let z = rail.0.z + 0.14 + k as f32 * (rail.1.z - rail.0.z - 0.28) / (gowns - 1) as f32;
        gown(&mut satin, &mut gold, vec3(rail.0.x, 1.78, z), Vec3::Z, k, segs.min(10));
    }
    // Hat boxes under the rail.
    if medium {
        plain.lathe(
            vec3(-HX + 0.5, 0.0, -1.6),
            &[(0.0, 0.2), (0.2, 0.2), (0.2, 0.21), (0.25, 0.21)],
            segs,
            rgb(170, 60, 70),
        );
        plain.lathe(
            vec3(-HX + 0.5, 0.25, -1.58),
            &[(0.0, 0.15), (0.14, 0.15), (0.14, 0.16), (0.18, 0.16)],
            segs,
            rgb(60, 80, 130),
        );
    }

    // The dressing table: a mirror framed with bulbs, a stool, a wig on
    // its block, pots and brushes.
    let m = mirror;
    wood.cuboid(vec3(-HX + 0.3, 0.76, m.z), vec3(0.56, 0.05, 1.2), 0.0, WOOD, 1.0);
    for dz in [-0.55f32, 0.55] {
        wood.cuboid(
            vec3(-HX + 0.3, 0.37, m.z + dz),
            vec3(0.5, 0.74, 0.05),
            0.0,
            tone(WOOD, 0.85),
            1.0,
        );
    }
    wood.cuboid(vec3(-HX + 0.035, 1.5, m.z), vec3(0.05, 1.0, 1.2), 0.0, tone(WOOD, 0.9), 1.0);
    let mut glass = MeshBuilder::default();
    // The glass: the dim room in it, a streak of light across.
    let mp = |z: f32, y: f32| vec3(-HX + 0.064, y, m.z + z);
    let (lo, hi) = (rgb(44, 40, 52), rgb(120, 110, 112));
    for (z0, z1, k) in [(-0.48f32, -0.1f32, 1.0f32), (-0.1, 0.1, 1.5), (0.1, 0.48, 0.9)] {
        let i = [
            glass.push(mp(z0, 1.1), Vec2::ZERO, Vec3::X, tone(lo, k)),
            glass.push(mp(z1 - 0.12, 1.1), Vec2::ZERO, Vec3::X, tone(lo, k)),
            glass.push(mp(z1, 1.9), Vec2::ZERO, Vec3::X, tone(hi, k)),
            glass.push(mp(z0 + 0.12, 1.9), Vec2::ZERO, Vec3::X, tone(hi, k)),
        ];
        glass.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    face(
        &mut glass,
        [mp(-0.48, 1.1), mp(0.48, 1.1), mp(0.48, 1.9), mp(-0.48, 1.9)].map(|p| p - Vec3::X * 0.003),
        [Vec2::ZERO; 4],
        Vec3::X,
        rgb(70, 64, 72),
    );
    bake.put(kit, glass, None, Some(crate::halls::GLASS));
    let bulbs = if detailed { 5 } else { 3 };
    for k in 0..bulbs {
        let t = k as f32 / (bulbs - 1) as f32;
        for p in [
            vec3(-HX + 0.08, 1.96, m.z - 0.5 + t),
            vec3(-HX + 0.08, 1.06 + 0.9 * t, m.z - 0.55),
            vec3(-HX + 0.08, 1.06 + 0.9 * t, m.z + 0.55),
        ] {
            ball(&mut glow, p, Vec3::splat(0.035), 6, rgb(255, 236, 190));
            if k % 2 == 0 {
                halos.push((p, 0.14, Color::new(1.0, 0.84, 0.56, 0.4)));
            }
        }
    }
    stool(&mut gold, &mut velvet_mb, vec3(-HX + 0.95, 0.0, m.z), RED);
    let dt = vec3(-HX + 0.3, 0.785, m.z);
    plain.lathe(
        dt + vec3(0.0, 0.0, 0.36),
        &[
            (0.0, 0.05),
            (0.02, 0.03),
            (0.14, 0.03),
            (0.18, 0.07),
            (0.27, 0.085),
            (0.34, 0.05),
            (0.36, 0.0),
        ],
        10,
        rgb(214, 196, 160),
    );
    ball(&mut plain, dt + vec3(0.0, 0.3, 0.36), vec3(0.11, 0.1, 0.11), 10, rgb(240, 236, 226));
    if medium {
        for (k, dz) in [-0.4f32, -0.28, -0.16].into_iter().enumerate() {
            let colors = [rgb(190, 60, 80), rgb(226, 214, 190), rgb(80, 120, 170)];
            plain.lathe(
                dt + vec3(0.06 - k as f32 * 0.05, 0.0, dz),
                &[(0.0, 0.03), (0.05 + k as f32 * 0.02, 0.03), (0.06 + k as f32 * 0.02, 0.015)],
                8,
                colors[k],
            );
        }
    }

    // A wicker hamper in the corner, its lid thrown back, cloth spilling.
    let hp = vec3(-HX + 0.55, 0.0, HZ - 0.5);
    plain.cuboid(hp + Vec3::Y * 0.26, vec3(0.8, 0.52, 0.55), 0.0, rgb(150, 110, 60), 1.0);
    face(
        &mut plain,
        [
            hp + vec3(-0.4, 0.52, 0.28),
            hp + vec3(0.4, 0.52, 0.28),
            hp + vec3(0.4, 1.02, 0.4),
            hp + vec3(-0.4, 1.02, 0.4),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Z,
        rgb(130, 94, 50),
    );
    for y in [0.1f32, 0.42] {
        plain.cuboid(hp + vec3(0.0, y, 0.0), vec3(0.82, 0.04, 0.57), 0.0, rgb(96, 62, 34), 1.0);
    }
    cushion(
        &mut satin,
        hp + vec3(-0.12, 0.54, -0.02),
        vec3(0.5, 0.12, 0.42),
        0.2,
        rgb(40, 60, 150),
    );
    cushion(
        &mut satin,
        hp + vec3(0.2, 0.58, 0.02),
        vec3(0.34, 0.14, 0.36),
        -0.3,
        rgb(214, 170, 70),
    );
    sheet(
        &mut satin,
        (4, 4),
        |u, v| {
            hp + vec3(
                -0.3 + 0.4 * u,
                0.6 - 0.5 * v * v,
                -0.2 - 0.16 * v.sqrt() - 0.02 * (u * 9.0).sin(),
            )
        },
        |_| Vec2::ZERO,
        -Vec3::Z,
        rgb(150, 20, 34),
    );

    // An iron ladder up the left wall to the grid, and the blue working
    // lights of backstage.
    for dz in [-0.2f32, 0.2] {
        tube(
            &mut iron,
            vec3(-HX + 0.1, 0.0, -3.5 + dz),
            vec3(-HX + 0.1, CEIL, -3.5 + dz),
            0.018,
            5,
            tone(IRON, 1.7),
        );
    }
    let rungs = if detailed { 14 } else { 7 };
    for k in 0..rungs {
        let y = 0.3 + k as f32 * (CEIL - 0.5) / rungs as f32;
        tube(
            &mut iron,
            vec3(-HX + 0.1, y, -3.7),
            vec3(-HX + 0.1, y, -3.3),
            0.012,
            3,
            tone(IRON, 1.7),
        );
    }
    for p in blues {
        let out = Vec3::X * -p.x.signum();
        iron.cuboid(p - out * 0.07, vec3(0.1, 0.14, 0.14), 0.0, tone(IRON, 1.5), 1.0);
        ball(&mut glow, p + out * 0.03, vec3(0.05, 0.07, 0.05), 8, rgb(90, 130, 255));
        for k in 0..2 {
            ring(
                &mut iron,
                p + out * 0.03,
                (if k == 0 { out } else { Vec3::Z }, Vec3::Y),
                0.085,
                0.004,
                8,
                tone(IRON, 2.0),
            );
        }
        halos.push((p + out * 0.05, 0.3, Color::new(0.35, 0.5, 1.0, 0.5)));
    }

    // Flown pieces waiting on their lines against the left wall: a gilt
    // crescent moon and two stars.
    let moon = vec3(-HX + 0.16, 3.55, -0.2);
    let steps = if detailed { 20 } else { 10 };
    for k in 0..steps {
        let a = |j: i32| (-0.62 + 1.24 * j as f32 / steps as f32) * PI;
        let outer = |t: f32| moon + vec3(0.0, t.sin(), -t.cos()) * 0.62;
        let inner = |t: f32| moon + vec3(0.0, t.sin() * 0.62, -t.cos() * 0.47 - 0.26);
        let (a0, a1) = (a(k), a(k + 1));
        face(
            &mut gold,
            [outer(a0), outer(a1), inner(a1), inner(a0)],
            [Vec2::ZERO; 4],
            Vec3::X,
            if k % 2 == 0 { GOLD } else { tone(GOLD, 0.9) },
        );
    }
    for (c, r) in [(vec3(-HX + 0.14, 4.25, 1.05), 0.26f32), (vec3(-HX + 0.14, 3.2, 1.5), 0.19)] {
        for k in 0..10 {
            let p = |j: i32| {
                let a = j as f32 * TAU / 10.0 + PI / 2.0;
                c + vec3(0.0, a.sin(), a.cos()) * if j % 2 == 0 { r } else { r * 0.42 }
            };
            let i = [
                gold.push(c, Vec2::ZERO, Vec3::X, GOLD),
                gold.push(p(k), Vec2::ZERO, Vec3::X, tone(GOLD, 0.85)),
                gold.push(p(k + 1), Vec2::ZERO, Vec3::X, tone(GOLD, 0.85)),
            ];
            gold.indices.extend_from_slice(&i);
        }
        tube(&mut wood, c + Vec3::Y * r * 0.9, vec3(c.x, CEIL, c.z), 0.006, 4, ROPE);
    }
    for dz in [-0.2f32, 0.25] {
        tube(
            &mut wood,
            moon + vec3(0.0, 0.55, dz - 0.4),
            vec3(moon.x, CEIL, moon.z + dz - 0.4),
            0.006,
            4,
            ROPE,
        );
    }

    // Pools of light on the boards before the footlights and the drop.
    if medium {
        let mut pools = MeshBuilder::default();
        for (p, w, h, color) in [
            (vec3(0.0, 0.006, -3.3), 8.0, 2.0, Color::new(1.0, 0.7, 0.36, 0.2)),
            (vec3(0.0, 0.006, 2.9), 7.6, 1.6, Color::new(0.6, 0.78, 1.0, 0.14)),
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

    bake.put(kit, velvet_mb, velvet_tex, Some(SATIN));
    bake.put(kit, wood, wood_tex, Some(VARNISH));
    bake.put(kit, gold, None, Some(BRASS));
    bake.put(kit, iron, None, Some(SATIN));
    bake.put(kit, plain, None, None);
    bake.put(kit, satin, None, Some(SATIN));
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);

    auditorium(kit, quality, house_tex, scenery_tex, &mut halos);

    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The house beyond the proscenium: the orchestra pit, the stalls, three
/// tiers of boxes round the horseshoe, the painted ceiling and the
/// chandelier, in their own dim light.
fn auditorium(
    kit: &mut Kit,
    quality: Quality,
    house_tex: Option<usize>,
    scenery_tex: Option<usize>,
    halos: &mut Vec<(Vec3, f32, Color)>,
) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 12 } else { 8 };
    let mut dark = MeshBuilder::default();
    let mut bright = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let carpet = rgb(120, 26, 30);
    let panel = rgb(96, 26, 28);

    // The front of the stage and the pit: its floor, its rail towards the
    // stalls.
    let pit_wood = rgb(110, 70, 40);
    face(
        &mut dark,
        [
            vec3(-OPEN, PIT_Y, EDGE),
            vec3(OPEN, PIT_Y, EDGE),
            vec3(OPEN, 0.0, EDGE),
            vec3(-OPEN, 0.0, EDGE),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Z,
        pit_wood,
    );
    face(
        &mut dark,
        [
            vec3(-7.5, PIT_Y - 0.02, -20.0),
            vec3(7.5, PIT_Y - 0.02, -20.0),
            vec3(7.5, PIT_Y - 0.02, -HZ - WALL_T),
            vec3(-7.5, PIT_Y - 0.02, -HZ - WALL_T),
        ],
        [Vec2::ZERO; 4],
        Vec3::Y,
        rgb(70, 40, 30),
    );
    // The house's side of the proscenium wall, seen askew past the reveals.
    for s in [-1.0f32, 1.0] {
        face(
            &mut dark,
            [
                vec3(s * OPEN, PIT_Y, -HZ - WALL_T),
                vec3(s * 7.5, PIT_Y, -HZ - WALL_T),
                vec3(s * 7.5, HOUSE_CEIL, -HZ - WALL_T),
                vec3(s * OPEN, HOUSE_CEIL, -HZ - WALL_T),
            ],
            [Vec2::ZERO; 4],
            -Vec3::Z,
            panel,
        );
        face(
            &mut dark,
            [
                vec3(s * OPEN, PIT_Y, EDGE),
                vec3(s * OPEN, PIT_Y, -HZ - WALL_T),
                vec3(s * OPEN, 0.0, -HZ - WALL_T),
                vec3(s * OPEN, 0.0, EDGE),
            ],
            [Vec2::ZERO; 4],
            Vec3::X * s,
            pit_wood,
        );
    }
    dark.cuboid(
        vec3(0.0, PIT_Y / 2.0 + 0.02, PIT_FAR),
        vec3(2.0 * OPEN + 0.6, -PIT_Y + 0.04, 0.16),
        0.0,
        pit_wood,
        1.0,
    );
    dark.cuboid(
        vec3(0.0, 0.06, PIT_FAR),
        vec3(2.0 * OPEN + 0.6, 0.06, 0.24),
        0.0,
        rgb(150, 24, 30),
        1.0,
    );
    tube(
        &mut bright,
        vec3(-OPEN - 0.3, 0.2, PIT_FAR),
        vec3(OPEN + 0.3, 0.2, PIT_FAR),
        0.02,
        6,
        GOLD,
    );
    for k in 0..=8 {
        let x = -OPEN - 0.3 + k as f32 * (2.0 * OPEN + 0.6) / 8.0;
        tube(&mut bright, vec3(x, 0.08, PIT_FAR), vec3(x, 0.2, PIT_FAR), 0.014, 5, GOLD);
    }

    // The orchestra: music stands with their little lamps, the
    // conductor's podium, a harp, kettledrums, two double basses.
    let rows: &[(f32, i32)] =
        if medium { &[(EDGE - 0.75, 7), (EDGE - 1.5, 6)] } else { &[(EDGE - 0.9, 5)] };
    for &(z, count) in rows {
        for k in 0..count {
            let x = (k as f32 - (count - 1) as f32 / 2.0) * 0.95;
            if x.abs() < 0.3 && z < EDGE - 1.0 {
                continue;
            }
            let foot = vec3(x, PIT_Y, z);
            let desk = foot + Vec3::Y * 1.08;
            tube(&mut dark, foot, desk, 0.012, 4, rgb(60, 60, 64));
            let (w, h, t) = (0.25, 0.3, vec3(0.0, 0.0, -0.1));
            face(
                &mut glow,
                [
                    desk + vec3(-w, 0.0, 0.0),
                    desk + vec3(w, 0.0, 0.0),
                    desk + vec3(w, h, 0.0) + t,
                    desk + vec3(-w, h, 0.0) + t,
                ],
                [Vec2::ZERO; 4],
                Vec3::Z,
                rgb(226, 206, 160),
            );
            // The two pages and the lamp over them.
            face(
                &mut glow,
                [
                    desk + vec3(-0.008, 0.02, 0.002),
                    desk + vec3(0.008, 0.02, 0.002),
                    desk + vec3(0.008, h - 0.02, 0.002) + t,
                    desk + vec3(-0.008, h - 0.02, 0.002) + t,
                ],
                [Vec2::ZERO; 4],
                Vec3::Z,
                rgb(150, 130, 100),
            );
            tube(
                &mut bright,
                desk + vec3(-0.16, h + 0.03, 0.0) + t,
                desk + vec3(0.16, h + 0.03, 0.0) + t,
                0.016,
                5,
                GOLD,
            );
            if (k + count) % 2 == 0 {
                halos.push((desk + vec3(0.0, h * 0.7, 0.03), 0.22, Color::new(1.0, 0.8, 0.5, 0.3)));
            }
        }
    }
    let podium = vec3(0.0, PIT_Y, PIT_FAR + 0.62);
    dark.cuboid(podium + Vec3::Y * 0.2, vec3(1.1, 0.4, 0.9), 0.0, carpet, 1.0);
    for s in [-1.0f32, 1.0] {
        tube(
            &mut bright,
            podium + vec3(s * 0.5, 0.4, -0.4),
            podium + vec3(s * 0.5, 1.35, -0.4),
            0.016,
            5,
            GOLD,
        );
    }
    tube(
        &mut bright,
        podium + vec3(-0.5, 1.35, -0.4),
        podium + vec3(0.5, 1.35, -0.4),
        0.02,
        5,
        GOLD,
    );
    let score = podium + vec3(0.0, 1.5, 0.4);
    tube(&mut dark, podium + vec3(0.0, 0.4, 0.4), score, 0.014, 4, rgb(60, 60, 64));
    face(
        &mut dark,
        [
            score + vec3(-0.3, 0.0, 0.0),
            score + vec3(0.3, 0.0, 0.0),
            score + vec3(0.3, 0.3, 0.14),
            score + vec3(-0.3, 0.3, 0.14),
        ],
        [Vec2::ZERO; 4],
        Vec3::Z,
        rgb(50, 44, 40),
    );
    halos.push((score + vec3(0.0, 0.2, -0.1), 0.3, Color::new(1.0, 0.82, 0.5, 0.3)));
    if medium {
        harp(&mut bright, &mut glow, vec3(-3.0, PIT_Y, EDGE - 1.25), segs);
        for (k, x) in [2.2f32, 2.95, 3.65].into_iter().enumerate() {
            let at = vec3(x, PIT_Y, PIT_FAR + 0.6 + (k % 2) as f32 * 0.35);
            bright.lathe(
                at + Vec3::Y * 0.42,
                &[(0.0, 0.05), (0.08, 0.2), (0.25, 0.3), (0.42, 0.33), (0.44, 0.34)],
                segs,
                rgb(196, 110, 60),
            );
            glow.disc(at + Vec3::Y * 0.865, 0.33, segs, rgb(170, 160, 136));
            for j in 0..3 {
                let a = j as f32 * TAU / 3.0;
                tube(
                    &mut dark,
                    at + vec3(a.cos() * 0.3, 0.0, a.sin() * 0.3),
                    at + vec3(a.cos() * 0.2, 0.6, a.sin() * 0.2),
                    0.012,
                    4,
                    rgb(70, 70, 76),
                );
            }
        }
        double_bass(
            &mut bright,
            &mut dark,
            vec3(-3.95, PIT_Y, EDGE - 0.5),
            vec3(-0.2, 0.0, 0.3),
            -Vec3::Z,
        );
        double_bass(
            &mut bright,
            &mut dark,
            vec3(3.95, PIT_Y, EDGE - 0.45),
            vec3(0.22, 0.0, 0.3),
            vec3(-0.3, 0.0, -1.0).normalize(),
        );
    }

    // The stalls: rows of red velvet seats on a raked floor, an aisle up
    // the middle.
    let mut seats = MeshBuilder::default();
    let rows = 12;
    for k in 0..rows {
        let z = PIT_FAR - 0.95 - k as f32 * 0.95;
        let y = PIT_Y + 0.1 + k as f32 * 0.1;
        // The rows are shorter where the horseshoe closes in.
        let reach = if z > HOUSE_ZC {
            HOUSE_R - 0.5
        } else {
            (HOUSE_R * HOUSE_R - (z - HOUSE_ZC).powi(2)).max(0.0).sqrt() - 0.5
        };
        let count = ((reach - 0.6) / 0.56).floor();
        if count < 1.0 {
            continue;
        }
        for s in [-1.0f32, 1.0] {
            let (x0, x1) = (s * 0.6, s * (0.6 + count * 0.56));
            let (u0, u1) = (0.0, count / 3.0);
            face(
                &mut seats,
                [vec3(x0, y, z), vec3(x1, y, z), vec3(x1, y + 0.95, z), vec3(x0, y + 0.95, z)],
                [vec2(u0, 0.246), vec2(u1, 0.246), vec2(u1, 0.004), vec2(u0, 0.004)],
                Vec3::Z,
                WHITE,
            );
            face(
                &mut dark,
                [
                    vec3(x0, y + 0.95, z),
                    vec3(x1, y + 0.95, z),
                    vec3(x1, y + 0.95, z - 0.1),
                    vec3(x0, y + 0.95, z - 0.1),
                ],
                [Vec2::ZERO; 4],
                Vec3::Y,
                rgb(150, 30, 36),
            );
        }
        face(
            &mut dark,
            [
                vec3(-7.0, y, z + 0.95),
                vec3(7.0, y, z + 0.95),
                vec3(7.0, y, z - 0.01),
                vec3(-7.0, y, z - 0.01),
            ],
            [Vec2::ZERO; 4],
            Vec3::Y,
            carpet,
        );
        face(
            &mut dark,
            [
                vec3(-0.6, y - 0.1, z + 0.95),
                vec3(0.6, y - 0.1, z + 0.95),
                vec3(0.6, y, z + 0.95),
                vec3(-0.6, y, z + 0.95),
            ],
            [Vec2::ZERO; 4],
            Vec3::Z,
            tone(carpet, 0.7),
        );
    }
    put_house(kit, seats, house_tex, 1.25);

    // The tiers: a gilded parapet, the boxes behind it between slim gilt
    // columns, a lamp on every column.
    let nodes = horseshoe();
    let mut fronts = MeshBuilder::default();
    let mut boxes = MeshBuilder::default();
    let ivory = rgb(214, 194, 150);
    // The wall round the stalls, under the first tier.
    for w in nodes.windows(2) {
        let at = |n: &Node, y: f32| vec3(n.p.x, y, n.p.y);
        let inward = w[0].inward + w[1].inward;
        face(
            &mut dark,
            [at(&w[0], PIT_Y), at(&w[1], PIT_Y), at(&w[1], TIER0), at(&w[0], TIER0)],
            [Vec2::ZERO; 4],
            vec3(inward.x, 0.0, inward.y),
            panel,
        );
    }
    for t in 0..3 {
        let y = TIER0 + t as f32 * TIER_PITCH;
        let open = (y + PARAPET, y + TIER_PITCH - SOFFIT);
        ribbon(&mut fronts, &nodes, (y, y + PARAPET), 0.0, (0.254, 0.496));
        ribbon(&mut boxes, &nodes, open, 0.7, (0.504, 0.996));
        ledge(&mut dark, &nodes, y + PARAPET, 0.7, true, rgb(140, 28, 34));
        ledge(&mut dark, &nodes, open.1, 0.7, false, rgb(90, 60, 44));
        // The band under the next tier (or the cove under the ceiling).
        for w in nodes.windows(2) {
            let at = |n: &Node, yy: f32| vec3(n.p.x, yy, n.p.y);
            let inward = w[0].inward + w[1].inward;
            let top = if t == 2 { HOUSE_CEIL } else { y + TIER_PITCH };
            face(
                &mut bright,
                [at(&w[0], open.1), at(&w[1], open.1), at(&w[1], top), at(&w[0], top)],
                [Vec2::ZERO; 4],
                vec3(inward.x, 0.0, inward.y),
                if t == 2 { ivory } else { tone(GOLD, 0.9) },
            );
        }
        for (i, n) in nodes.iter().enumerate().step_by(2) {
            let foot = vec3(n.p.x, open.0, n.p.y);
            tube(
                &mut bright,
                foot,
                vec3(foot.x, open.1, foot.z),
                0.06,
                if detailed { 5 } else { 3 },
                GOLD,
            );
            if !medium && i % 4 == 2 {
                continue;
            }
            let inward = vec3(n.inward.x, 0.0, n.inward.y);
            let lamp = foot + inward * 0.16 + Vec3::Y * 0.42;
            if medium {
                tube(&mut bright, foot + Vec3::Y * 0.3, lamp - Vec3::Y * 0.06, 0.014, 3, GOLD);
            }
            ball(
                &mut glow,
                lamp,
                Vec3::splat(0.075),
                if detailed { 6 } else { 4 },
                rgb(255, 222, 150),
            );
            halos.push((lamp, 0.32, Color::new(1.0, 0.78, 0.44, 0.36)));
        }
    }
    put_house(kit, fronts, house_tex, 2.3);
    put_house(kit, boxes, house_tex, 1.35);

    // The ceiling: a painted sky in a gilt ring, the chandelier under it.
    let mut ceiling = MeshBuilder::default();
    face(
        &mut dark,
        [
            vec3(-7.5, HOUSE_CEIL, -20.0),
            vec3(7.5, HOUSE_CEIL, -20.0),
            vec3(7.5, HOUSE_CEIL, -HZ - WALL_T),
            vec3(-7.5, HOUSE_CEIL, -HZ - WALL_T),
        ],
        [Vec2::ZERO; 4],
        -Vec3::Y,
        ivory,
    );
    let (cc, cr) = (vec3(0.0, HOUSE_CEIL - 0.02, HOUSE_ZC + 1.2), 5.6);
    face(
        &mut ceiling,
        [
            cc + vec3(-cr, 0.0, -cr),
            cc + vec3(cr, 0.0, -cr),
            cc + vec3(cr, 0.0, cr),
            cc + vec3(-cr, 0.0, cr),
        ],
        [vec2(0.502, 0.002), vec2(0.998, 0.002), vec2(0.998, 0.498), vec2(0.502, 0.498)],
        -Vec3::Y,
        WHITE,
    );
    put_house(kit, ceiling, scenery_tex, 2.6);
    let ch = cc - Vec3::Y * 2.4;
    tube(&mut bright, ch + Vec3::Y * 1.0, cc, 0.03, 5, GOLD);
    bright.lathe(
        ch,
        &[
            (0.0, 0.0),
            (0.1, 0.18),
            (0.3, 0.1),
            (0.45, 0.4),
            (0.55, 0.42),
            (0.7, 0.16),
            (0.9, 0.22),
            (1.0, 0.06),
        ],
        segs,
        GOLD,
    );
    for (r, y, count) in [(1.15f32, 0.5f32, 14), (0.7, 0.85, 8)] {
        ring(
            &mut bright,
            ch + Vec3::Y * (y - 0.08),
            (Vec3::X, Vec3::Z),
            r,
            0.025,
            if detailed { 16 } else { 8 },
            GOLD,
        );
        let count = if medium { count } else { count / 2 };
        for k in 0..count {
            let a = k as f32 * TAU / count as f32;
            let p = ch + vec3(a.cos() * r, y, a.sin() * r);
            ball(&mut glow, p, Vec3::splat(0.07), 6, rgb(255, 226, 160));
            tube(
                &mut bright,
                ch + vec3(a.cos() * 0.3, y - 0.2, a.sin() * 0.3),
                p - Vec3::Y * 0.08,
                0.014,
                3,
                GOLD,
            );
            if k % 2 == 0 {
                // Drops of crystal under the arms.
                ball(&mut glow, p - Vec3::Y * 0.26, vec3(0.03, 0.07, 0.03), 5, rgb(214, 196, 160));
            }
        }
    }
    halos.push((ch + Vec3::Y * 0.6, 1.6, Color::new(1.0, 0.8, 0.5, 0.42)));

    put_house(kit, dark, None, 1.0);
    put_house(kit, bright, None, 1.8);
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three stage lanterns on a short batten, hung
/// on chains from the grid.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High { 20 } else { 10 };
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let bar = LAMP_Y + 0.52;
    let half = reach + 0.3;
    tube(&mut iron, vec3(-half, bar, 0.0), vec3(half, bar, 0.0), 0.024, 8, tone(IRON, 1.6));
    for s in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(s * half, bar, 0.0), Vec3::splat(0.034), 8, GOLD);
    }
    for x in lamp_xs(reach) {
        let (r, y0, y1) = (0.098, LAMP_Y + 0.02, LAMP_Y + 0.26);
        // The can: its body with cooling ribs, the cap behind, the rim.
        iron.lathe(
            vec3(x, y0, 0.0),
            &[
                (0.0, r),
                (0.02, r),
                (0.022, r * 0.93),
                (y1 - y0 - 0.06, r * 0.93),
                (y1 - y0 - 0.055, r),
                (y1 - y0 - 0.04, r),
                (y1 - y0 - 0.035, r * 0.9),
                (y1 - y0, r * 0.55),
                (y1 - y0 + 0.02, 0.0),
            ],
            segs,
            tone(IRON, 2.2),
        );
        for k in 0..3 {
            let y = y0 + 0.06 + k as f32 * 0.04;
            iron.lathe(
                vec3(x, y, 0.0),
                &[(0.0, r * 0.93), (0.008, r * 1.0), (0.016, r * 0.93)],
                segs,
                tone(IRON, 3.0),
            );
        }
        brass.lathe(
            vec3(x, y0 - 0.004, 0.0),
            &[(0.0, r * 1.02), (0.012, r * 1.02)],
            segs,
            GOLD_DARK,
        );
        glow.disc(vec3(x, y0 + 0.05, 0.0), r * 0.92, segs, rgb(255, 228, 170));
        for v in glow.vertices.iter_mut().rev().take(segs as usize * 2 + 1) {
            v.normal = vec4(0.0, -1.0, 0.0, 0.0);
        }
        ball(&mut glow, vec3(x, y0 + 0.045, 0.0), Vec3::splat(0.04), 10, rgb(255, 252, 236));
        // The barn doors: four flaps hinged round the rim, splayed out.
        for (a, b) in
            [(Vec3::X, Vec3::Z), (Vec3::Z, -Vec3::X), (-Vec3::X, -Vec3::Z), (-Vec3::Z, Vec3::X)]
        {
            let root = vec3(x, y0, 0.0) + a * r * 1.02;
            let tip = root + a * 0.07 - Vec3::Y * 0.085;
            let w = if a.x.abs() > 0.5 { 0.8 } else { 1.0 };
            face(
                &mut iron,
                [root - b * r * w, root + b * r * w, tip + b * r * w * 0.8, tip - b * r * w * 0.8],
                [Vec2::ZERO; 4],
                a - Vec3::Y,
                tone(IRON, 1.8),
            );
        }
        // The yoke and its clamp on the batten.
        for s in [-1.0f32, 1.0] {
            let a = vec3(x, y0 + 0.17, s * (r + 0.012));
            let b = vec3(x, bar - 0.07, s * (r + 0.012));
            tube(&mut iron, a, b, 0.009, 5, tone(IRON, 1.8));
            tube(&mut iron, b, vec3(x, bar - 0.07, 0.0), 0.009, 5, tone(IRON, 1.8));
            ball(&mut brass, a, Vec3::splat(0.018), 6, GOLD);
        }
        tube(&mut iron, vec3(x, bar - 0.07, 0.0), vec3(x, bar, 0.0), 0.016, 6, tone(IRON, 1.8));
        iron.cuboid(vec3(x, bar, 0.0), vec3(0.06, 0.075, 0.075), 0.0, tone(IRON, 1.4), 1.0);
    }
    // The chains up to the grid.
    for s in [-1.0f32, 1.0] {
        let x = s * half * 0.72;
        tube(&mut iron, vec3(x, bar, 0.0), vec3(x, CEIL - 0.3, 0.0), 0.006, 5, tone(IRON, 2.0));
        let links = if quality >= Quality::High { 14 } else { 0 };
        for k in 0..links {
            let y = bar + 0.06 + k as f32 * (CEIL - 0.4 - bar) / links as f32;
            ball(&mut iron, vec3(x, y, 0.0), vec3(0.012, 0.022, 0.012), 5, tone(IRON, 2.2));
        }
    }
    kit.add(iron, None, Surface::lit(0.5, 30.0, 0.1, 0.2), Layer::Lamp);
    kit.add(brass, None, Surface::lit(1.3, 80.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The stage's boards: black paint worn through to the wood where the
/// scenery and the feet pass, scratched, with dark joints. Tileable.
fn boards() -> Pixels {
    image(512, |u, v| {
        let n = 12.0;
        let k = (u * n).floor();
        let fx = u * n - k;
        let ki = k as i32;
        // Each board is two tiles long: one end joint a tile.
        let joint = hash(ki, 0, 31);
        let fv = (v - joint).rem_euclid(1.0);
        let board = hash(ki, (v - joint).floor() as i32 & 1, 32);
        let grain = fbm(u * 96.0, v * 8.0, 8, 33, 4);
        let fine = noise(u * 384.0, v * 64.0, 64, 34);
        let wear = fbm(u * 8.0, v * 4.0, 4, 35, 3) * 0.75 + grain * 0.25 + (board - 0.5) * 0.16;
        let bare = smooth(0.42, 0.62, wear);
        let wood = mix([0.47, 0.33, 0.2], [0.3, 0.19, 0.11], grain * 0.8 + fine * 0.3);
        let wood = wood.map(|c| c * (0.82 + 0.3 * board));
        let paint = mix([0.12, 0.105, 0.1], [0.17, 0.15, 0.14], fine * 0.6 + grain * 0.4);
        let mut c = mix(paint, wood, bare * 0.6 + 0.3);
        // Scratches: thin pale lines dragged along the boards.
        let sc = noise(u * 256.0, v * 4.0, 4, 36);
        if sc > 0.8 && noise(u * 16.0, v * 16.0, 16, 37) > 0.55 {
            c = mix(c, [0.5, 0.4, 0.3], 0.35);
        }
        let gap = smooth(0.035, 0.0, fx.min(1.0 - fx));
        let end = smooth(0.006, 0.0, fv.min(1.0 - fv));
        c = mix(c, [0.03, 0.025, 0.02], gap.max(end) * 0.9);
        // Two nails at each end joint.
        for nx in [0.25f32, 0.75] {
            let d = ((fx - nx) / n * 512.0).hypot((fv.min(1.0 - fv) - 0.02) * 512.0);
            c = mix(c, [0.05, 0.05, 0.05], smooth(2.2, 1.0, d) * 0.8);
        }
        to8(c)
    })
}

/// Red velvet: a deep pile with soft streaks down it. Tileable.
fn velvet() -> Pixels {
    image(256, |u, v| {
        let streak = fbm(u * 32.0, v * 4.0, 4, 41, 3);
        let nap = noise(u * 128.0, v * 128.0, 128, 42);
        let k = 0.74 + 0.3 * streak + 0.1 * nap;
        to8([0.66 * k, 0.07 * k, 0.1 * k])
    })
}

/// The walls of the stage house: old brick, sooty, in lime mortar.
/// Tileable (20 courses).
fn brick() -> Pixels {
    image(512, |u, v| {
        let rows = 20.0;
        let row = (v * rows).floor();
        let fy = v * rows - row;
        let x = u * 6.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let col = x.floor();
        let fx = x - col;
        let id = hash(col as i32 % 6, row as i32, 51);
        let soot = fbm(u * 8.0, v * 8.0, 8, 52, 4);
        let grit = noise(u * 256.0, v * 256.0, 256, 53);
        let base = mix([0.36, 0.2, 0.15], [0.24, 0.15, 0.13], id);
        let base = mix(base, [0.14, 0.12, 0.12], soot * 0.75);
        let mut c = base.map(|b| b * (0.85 + 0.3 * grit));
        let edge = (fx.min(1.0 - fx) * 3.6).min(fy.min(1.0 - fy));
        let mortar = smooth(0.1, 0.04, edge);
        c = mix(c, [0.3, 0.28, 0.26].map(|m| m * (0.7 + 0.4 * soot)), mortar);
        to8(c)
    })
}

/// The house's texture, in three bands that tile across: a row of seats
/// (three a tile), the gilded front of a box, and a box seen from the
/// front, its drapes drawn back.
fn house() -> Pixels {
    image(512, |u, v| {
        let velvet = [0.7, 0.08, 0.1];
        let gold = [0.92, 0.72, 0.3];
        if v < 0.25 {
            // A seat from the front: its back, its seat tipped up, its arms.
            let (su, sv) = ((u * 3.0).fract(), v / 0.25);
            let x = (su - 0.5).abs();
            let mut c = [0.035, 0.02, 0.02];
            let round = sv < 0.2 && x > 0.28 && (x - 0.28).hypot((0.2 - sv) * 0.75) > 0.14;
            if x < 0.42 && (0.05..0.6).contains(&sv) && !round {
                let inner = x < 0.37
                    && sv > 0.1
                    && !(sv < 0.22 && x > 0.26 && (x - 0.26).hypot((0.22 - sv) * 0.75) > 0.11);
                if inner {
                    let k = 0.62 + 0.45 * (1.0 - (x / 0.37).powi(2)) - 0.25 * sv;
                    c = velvet.map(|b| b * k);
                    for (bx, by) in [(0.12f32, 0.25f32), (0.12, 0.45), (0.0, 0.35), (0.25, 0.35)] {
                        if (x - bx).hypot((sv - by) * 0.75) < 0.02 {
                            c = velvet.map(|b| b * 0.4);
                        }
                    }
                } else {
                    c = gold.map(|b| b * 0.8);
                }
            } else if x < 0.36 && (0.63..0.88).contains(&sv) {
                let k = 0.5 + 0.5 * ((sv - 0.63) / 0.25 * PI).sin();
                c = velvet.map(|b| b * (0.35 + 0.45 * k));
            } else if x > 0.43 && (0.5..0.92).contains(&sv) {
                c = if sv < 0.55 { gold.map(|b| b * 0.7) } else { [0.2, 0.1, 0.06] };
            }
            to8(c)
        } else if v < 0.5 {
            // The front of a box: ivory, swelling out, with gilt mouldings,
            // two garlands and a medallion; a velvet rail on top.
            let (pu, pv) = (u.fract(), (v - 0.25) / 0.25);
            let swell = 0.62 + 0.42 * (pv * PI).sin();
            let mut c = [0.84, 0.76, 0.58].map(|b| b * swell);
            let leaf = 0.75 + 0.25 * (pu * TAU * 40.0).sin();
            let garland = 0.3 + 0.3 * ((pu * 2.0).fract() * PI).sin();
            if (pv - garland).abs() < 0.045 {
                c = gold.map(|b| b * leaf * 0.95);
            }
            for k in [0.25f32, 0.75] {
                // A bow where each garland hangs lowest.
                if (pu - k).hypot((pv - 0.66) * 0.45) < 0.022 {
                    c = gold;
                }
            }
            let m = ((pu - 0.5) / 0.06).hypot((pv - 0.5) / 0.3);
            if m < 1.0 {
                c = if m > 0.72 { gold } else { velvet.map(|b| b * (1.1 - 0.4 * m)) };
            }
            if pu.min(1.0 - pu) < 0.035 {
                c = gold.map(|b| b * (0.6 + 0.4 * (pu.min(1.0 - pu) / 0.035)));
            }
            if (0.1..0.18).contains(&pv) || (0.86..0.95).contains(&pv) {
                c = gold.map(|b| b * (0.7 + 0.3 * (pu * TAU * 28.0).sin().abs()));
            }
            if pv < 0.1 {
                c = velvet.map(|b| b * (0.6 + 4.0 * pv));
            }
            if pv > 0.95 {
                c = [0.3, 0.22, 0.12];
            }
            to8(c)
        } else {
            // A box: its dark red wall, a door ajar at the back, drapes
            // drawn to the sides under a fringed swag, two chairs.
            let (bu, bv) = (u.fract(), (v - 0.5) / 0.5);
            let x = (bu - 0.5).abs();
            let damask = ((bu * 22.0 * PI).sin() * (bv * 14.0 * PI).sin()).max(0.0);
            let mut c = mix([0.2, 0.05, 0.06], [0.07, 0.02, 0.025], bv * 0.7 + x);
            c = c.map(|b| b * (1.0 + 0.35 * damask));
            if x < 0.085 && (0.3..0.9).contains(&bv) {
                c = mix([0.34, 0.2, 0.1], [0.14, 0.07, 0.04], (bv - 0.3) / 0.6 + x * 3.0);
                if (bu - 0.5) > 0.045 {
                    c = [0.62, 0.42, 0.2];
                }
            }
            for cx in [0.3f32, 0.7] {
                let d = ((bu - cx) / 0.075).hypot((bv - 0.9) / 0.12);
                if d < 1.0 && bv > 0.8 {
                    c = if d > 0.78 { gold.map(|b| b * 0.6) } else { velvet.map(|b| b * 0.5) };
                }
            }
            let side = 0.1 + 0.09 * bv * bv + 0.02 * (bv * 9.0).sin();
            if x > 0.5 - side {
                let fold = 0.5 + 0.5 * ((0.5 - x) * 110.0).sin();
                c = velvet.map(|b| b * (0.45 + 0.6 * fold));
                if x < 0.5 - side + 0.012 {
                    c = gold.map(|b| b * 0.8);
                }
            }
            let swag = 0.2 - 0.11 * (bu * PI).sin().powf(0.7);
            if bv < swag {
                let fold = 0.5 + 0.5 * (bu * 60.0 + bv * 40.0).sin();
                c = velvet.map(|b| b * (0.5 + 0.5 * fold));
                if bv > swag - 0.022 {
                    c = gold.map(|b| b * (0.7 + 0.3 * (bu * 300.0).sin()));
                }
            }
            to8(c)
        }
    })
}

/// A cypress on the painted scenery: how much of it covers (`du`, `dv`)
/// from its foot, for a tree `w` wide and `h` high.
fn cypress(du: f32, dv: f32, w: f32, h: f32) -> bool {
    let t = -dv / h;
    (0.0..1.0).contains(&t) && du.abs() < w * (t * 1.4).min(1.0).sqrt() * (1.0 - t).powf(0.6)
}

/// The painted drop: a palace garden at dusk. A long pool runs between
/// two rows of cypresses to a domed palace under a rose and gold sky;
/// a terrace with a balustrade, urns and roses lies in front. Painted
/// broadly, as scenery is, on a canvas whose weave shows.
fn drop() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let horizon = 0.56;
        let brush = fbm(u * 24.0, v * 12.0, 256, 61, 4);
        // The sky, with a glow where the sun went down behind the palace.
        let sky = if v < 0.3 {
            mix([0.2, 0.22, 0.46], [0.55, 0.4, 0.6], v / 0.3)
        } else {
            mix([0.55, 0.4, 0.6], [1.0, 0.72, 0.42], (v - 0.3) / (horizon - 0.3))
        };
        let sun = (-(((u - 0.5) * 2.0).powi(2) + (v - horizon).powi(2) * 6.0) * 5.0).exp();
        let mut c = mix(sky, [1.0, 0.9, 0.62], sun * 0.75);
        let cloud = fbm(u * 6.0 + 3.0, v * 14.0, 256, 62, 5);
        let cl = smooth(0.52, 0.72, cloud) * smooth(horizon, 0.1, v);
        c = mix(c, mix([0.95, 0.6, 0.5], [0.5, 0.36, 0.52], v * 1.6), cl * 0.8);
        // Far hills in the haze.
        let ridge = horizon - 0.07 - 0.05 * fbm(u * 5.0, 0.3, 256, 63, 4) + 0.03 * (u * 5.0).sin();
        if v > ridge {
            c = mix([0.42, 0.4, 0.6], [0.6, 0.48, 0.56], smooth(ridge, horizon, v));
        }
        // The palace: wings with lit windows, a colonnade, a dome.
        let (pu, pv) = ((u - 0.5).abs(), v);
        let stone = mix([0.92, 0.8, 0.7], [0.74, 0.6, 0.62], (horizon - v) * 5.0);
        let dome = (pu / 0.055).hypot((pv - 0.43) / 0.075);
        if dome < 1.0 && pv < 0.43 {
            c = mix(
                [0.5, 0.62, 0.62],
                [0.82, 0.8, 0.7],
                smooth(1.0, 0.2, dome) * (0.5 + pu * 6.0).min(1.0),
            );
        }
        if pu < 0.006 && (0.325..0.36).contains(&pv) {
            c = [0.95, 0.8, 0.4];
        }
        if (pu < 0.075 && (0.43..horizon).contains(&pv))
            || (pu < 0.2 && (0.47..horizon).contains(&pv))
        {
            c = stone;
            let col = (pu * 140.0).fract();
            if pu < 0.075 && pv > 0.445 {
                c = if col < 0.5 { stone } else { stone.map(|b| b * 0.62) };
            } else if pv > 0.485
                && pv < 0.545
                && (pu * 90.0).fract() < 0.4
                && (pv * 60.0).fract() < 0.6
            {
                c = [1.0, 0.86, 0.5];
            }
            if (pv - 0.47).abs() < 0.004 || (pv - 0.43).abs() < 0.004 && pu < 0.075 {
                c = stone.map(|b| b * 1.08);
            }
        }
        if v > horizon {
            // Lawns, darker towards the terrace, in clipped beds.
            let d = (v - horizon) / (1.0 - horizon);
            let lawn = mix([0.36, 0.5, 0.3], [0.1, 0.24, 0.16], d.powf(0.6));
            c = lawn.map(|b| b * (0.85 + 0.3 * brush));
            let w = 0.035 + d * 0.34;
            let bed = ((u - 0.5).abs() - w) / (0.02 + d * 0.5);
            if bed > 0.0 && bed.fract() < 0.12 && bed < 3.0 {
                c = [0.08, 0.2, 0.14];
            }
            // The long pool: the sky lies in it, with ripples.
            if (u - 0.5).abs() < w && d < 0.62 {
                let mirror = mix([1.0, 0.76, 0.5], [0.4, 0.36, 0.6], d * 1.5);
                let ripple = ((v * 400.0 / (0.3 + d)).sin() * 0.5 + 0.5) * 0.14;
                c = mirror.map(|b| b * (0.8 + ripple));
                if (u - 0.5).abs() > w - 0.006 - d * 0.012 {
                    c = [0.86, 0.78, 0.68];
                }
            }
            // A fountain at the near end of the pool.
            let jet = ((u - 0.5) / 0.012).hypot((v - 0.72) / 0.11);
            if jet < 1.0 && v < 0.78 {
                c = mix(c, [1.0, 0.96, 0.9], 0.75 * (1.0 - jet));
            }
            if ((u - 0.5) / 0.06).hypot((v - 0.795) / 0.02) < 1.0 {
                c = [0.8, 0.74, 0.68];
            }
        }
        // The cypresses, smaller and paler with distance.
        for k in 0..6 {
            let t = (k as f32 + 0.6) / 6.0;
            let t = t * t;
            let off = 0.065 + 0.36 * t;
            let foot = horizon + 0.03 + 0.34 * t;
            let (w, h) = (0.012 + 0.04 * t, 0.1 + 0.52 * t);
            for s in [-1.0f32, 1.0] {
                let du = u - (0.5 + s * off);
                if cypress(du + 0.004 * (v * 90.0).sin(), v - foot, w, h) {
                    let shade = 0.75 + 0.5 * brush + if du * s < 0.0 { 0.2 } else { 0.0 };
                    let far = mix([0.2, 0.34, 0.34], [0.06, 0.16, 0.1], t.sqrt());
                    c = far.map(|b| b * shade);
                }
            }
        }
        // The terrace: flagstones, a balustrade, two urns of roses.
        if v > 0.9 {
            let flag = ((u * 24.0).fract() - 0.5).abs().min(((v - 0.9) * 40.0).fract()) < 0.03;
            c = if flag {
                [0.42, 0.36, 0.36]
            } else {
                [0.66, 0.58, 0.54].map(|b| b * (0.85 + 0.3 * brush))
            };
        }
        if (0.8..0.9).contains(&v) {
            let bv = (v - 0.8) / 0.1;
            let fu = (u * 44.0).fract() - 0.5;
            let belly = 0.14 + 0.2 * ((bv - 0.2) * 3.6).sin().max(0.0);
            let stone = [0.86, 0.78, 0.72];
            if !(0.14..=0.88).contains(&bv) {
                c = stone.map(|b| b * if bv < 0.14 { 1.0 } else { 0.85 });
            } else if fu.abs() < belly {
                c = stone.map(|b| b * (1.0 - fu.abs() * 2.0));
            }
        }
        for s in [-1.0f32, 1.0] {
            let (du, dv) = (u - (0.5 + s * 0.3), v - 0.79);
            let urn = du.abs() < 0.012 + 0.016 * ((-dv / 0.07) * PI).sin().max(0.0)
                && (-0.07..0.0).contains(&dv);
            if urn {
                c = [0.9, 0.82, 0.74].map(|b| b * (1.0 - (du * 30.0).abs() * 0.5));
            }
            let bush = (du / 0.04).hypot((dv + 0.095) / 0.045);
            if bush < 1.0 + 0.3 * (brush - 0.5) {
                c = [0.14, 0.32, 0.18].map(|b| b * (0.7 + 0.6 * brush));
                if hash((u * 260.0) as i32, (v * 130.0) as i32, 64) > 0.8 {
                    c = [0.95, 0.45, 0.55];
                }
            }
        }
        // Boughs painted across the top corners frame the view.
        let bough = fbm(u * 10.0, v * 10.0, 256, 65, 4);
        let reach = 0.2 * smooth(0.22, 0.5, (u - 0.5).abs()) + 0.1 * (bough - 0.5);
        if v < reach {
            c = [0.07, 0.17, 0.12].map(|b| b * (0.6 + 0.9 * bough));
        }
        // Broad brushwork, and the canvas's weave.
        let weave = 0.96 + 0.04 * ((u * 1024.0 * PI * 0.5).sin() * (v * 512.0 * PI * 0.5).sin());
        to8(c.map(|b| b * (0.88 + 0.24 * brush) * weave))
    })
}

/// The painted scenery, three pictures on one sheet: on the left half a
/// wing flat (a marble column wound with roses before a cypress); top
/// right the house's ceiling (a sky in a gilt ring); bottom right a
/// length of balustrade for the ground row.
fn scenery() -> Pixels {
    image(512, |u, v| {
        let brush = fbm(u * 16.0, v * 16.0, 16, 71, 4);
        if u < 0.5 {
            let (fu, fv) = (u * 2.0, v);
            // A thicket in the dusk, the sky showing through its top.
            let leaves = fbm(fu * 8.0, fv * 16.0, 16, 72, 4);
            let mut c = mix([0.07, 0.2, 0.15], [0.2, 0.4, 0.2], leaves * (1.2 - fv * 0.6));
            if leaves < 0.42 && fv < 0.4 - 0.5 * (0.42 - leaves) {
                c = mix([0.5, 0.4, 0.62], [1.0, 0.72, 0.5], fv * 2.5);
            }
            // The column: fluted marble, a capital, a base.
            let x = (fu - 0.66) / 0.13;
            let wide = if !(0.15..=0.93).contains(&fv) {
                1.35
            } else if !(0.17..=0.91).contains(&fv) {
                1.15
            } else {
                1.0
            };
            if x.abs() < wide && fv > 0.12 {
                let round = (1.0 - (x / wide).powi(2)).max(0.0).sqrt();
                let flute = 0.9 + 0.1 * (x * 14.0).cos();
                let k = (0.45 + 0.6 * round) * flute * (1.0 - 0.25 * (x / wide).max(0.0));
                c = [0.94, 0.9, 0.84].map(|b| b * k);
                // The rose winding round it.
                let wind = ((fv * 5.0 + x * 0.35).fract() - 0.5).abs();
                if wind < 0.06 + 0.04 * leaves && (0.2..0.9).contains(&fv) {
                    c = mix([0.1, 0.3, 0.14], [0.2, 0.42, 0.2], leaves);
                    if hash((fu * 90.0) as i32, (fv * 180.0) as i32, 73) > 0.78 {
                        c = [0.92, 0.36, 0.48];
                    }
                }
            }
            if fv > 0.94 {
                c = mix(c, [0.1, 0.22, 0.14], 0.8 * (1.0 - smooth(-1.2, -0.8, -x.abs())));
            }
            to8(c.map(|b| b * (0.85 + 0.3 * brush)))
        } else if v < 0.5 {
            // The ceiling: clouds in a blue and rose sky, a gilt ring round
            // them, a rosette in the middle.
            let (du, dv) = ((u - 0.75) / 0.25, (v - 0.25) / 0.25);
            let r = du.hypot(dv);
            let a = dv.atan2(du);
            let ivory = [0.84, 0.76, 0.6];
            let gold = [0.95, 0.74, 0.3];
            let c = if r < 0.1 {
                gold.map(|b| b * (0.6 + 0.4 * (a * 8.0).cos().abs()))
            } else if r < 0.8 {
                let cloud = smooth(0.42, 0.7, fbm(u * 32.0, v * 32.0, 16, 74, 4));
                let sky = mix([0.5, 0.66, 0.86], [0.95, 0.74, 0.62], r);
                mix(sky, [1.0, 0.94, 0.86], cloud * 0.8)
            } else if r < 0.87 {
                gold.map(|b| b * (0.65 + 0.35 * (a * 36.0).cos().abs()))
            } else if r < 1.0
                && ((a * 12.0 / TAU).fract() - 0.5).abs() < 0.3
                && (r - 0.935).abs() < 0.035
            {
                gold.map(|b| b * 0.8)
            } else {
                ivory
            };
            to8(c)
        } else {
            // The balustrade: a rail, a plinth, four balusters; the dusk
            // of the garden between them.
            let (bu, bv) = ((u - 0.5) * 2.0, (v - 0.5) * 2.0);
            let stone = [0.9, 0.84, 0.78];
            let fu = (bu * 4.0).fract() - 0.5;
            let t = (bv - 0.16) / 0.7;
            let belly =
                0.13 + 0.22 * (t * 2.6 + 0.2).sin().max(0.0).powf(1.5) * smooth(1.0, 0.8, t);
            let c = if bv < 0.16 {
                stone.map(|b| b * (1.0 - bv * 1.5))
            } else if bv > 0.86 {
                stone.map(|b| b * (0.9 - (bv - 0.86)))
            } else if fu.abs() < belly {
                stone.map(|b| {
                    b * (1.0 - (fu / belly).abs().powi(2) * 0.5) * (0.8 + 0.2 * (fu + 0.5))
                })
            } else {
                mix([0.16, 0.26, 0.24], [0.06, 0.14, 0.1], bv)
            };
            to8(c)
        }
    })
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The house seen from the stage: dark, with three gilded tiers.
    gradient(wall, rgb(40, 14, 16), rgb(22, 8, 10), 5);
    let cx = wall.x + wall.w / 2.0;
    for t in 0..3 {
        let y = wall.y + wall.h * (0.2 + t as f32 * 0.2);
        let (rw, rh) = (wall.w * (0.44 - t as f32 * 0.02), wall.h * 0.1);
        draw_ellipse(cx, y, rw, rh, rgb(206, 160, 70));
        draw_ellipse(cx, y - wall.h * 0.035, rw, rh, rgb(226, 204, 150));
        draw_ellipse(cx, y - wall.h * 0.075, rw * 0.99, rh, rgb(50, 14, 18));
        for k in 0..13 {
            let a = (k as f32 + 0.5) / 13.0 * std::f32::consts::PI;
            let p = vec2(cx - a.cos() * rw, y - wall.h * 0.045 + a.sin() * rh);
            draw_circle(p.x, p.y, 1.5, rgba(255, 220, 140, 0.95));
        }
    }
    // The stalls: rows of red seats.
    for k in 0..4 {
        let y = wall.y + wall.h * (0.74 + k as f32 * 0.06);
        draw_rectangle(wall.x, y, wall.w, wall.h * 0.04, rgb(120 + k * 12, 22, 28));
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.93, wall.w, wall.h * 0.07, rgb(34, 22, 16));
    // The chandelier.
    draw_line(cx, wall.y, cx, wall.y + wall.h * 0.09, 1.0, rgb(206, 160, 70));
    draw_circle(cx, wall.y + wall.h * 0.1, 5.0, rgba(255, 214, 130, 0.35));
    draw_ellipse(cx, wall.y + wall.h * 0.1, 5.0, 2.2, rgb(255, 226, 160));
    // The house curtain: a swagged valance, a drape tied back each side.
    let red = rgb(150, 20, 30);
    let deep = rgb(104, 12, 22);
    let gold = rgb(226, 178, 80);
    for s in [-1.0f32, 1.0] {
        let edge = cx + s * wall.w / 2.0;
        let tie = wall.y + wall.h * 0.6;
        quad(
            vec2(edge, wall.y),
            vec2(edge - s * wall.w * 0.24, wall.y),
            vec2(edge - s * wall.w * 0.07, tie),
            vec2(edge, tie),
            red,
        );
        quad(
            vec2(edge, tie),
            vec2(edge - s * wall.w * 0.07, tie),
            vec2(edge - s * wall.w * 0.1, wall.y + wall.h),
            vec2(edge, wall.y + wall.h),
            deep,
        );
        for k in 1..4 {
            let x0 = edge - s * wall.w * 0.24 * k as f32 / 4.0;
            let x1 = edge - s * wall.w * 0.07 * k as f32 / 4.0;
            draw_line(x0, wall.y, x1, tie, 1.0, deep);
        }
        draw_line(edge - s * wall.w * 0.24, wall.y, edge - s * wall.w * 0.07, tie, 1.4, gold);
        draw_line(edge, tie, edge - s * wall.w * 0.075, tie, 2.0, gold);
    }
    for k in 0..5 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 5.0;
        draw_ellipse(x, wall.y, wall.w * 0.105, wall.h * 0.17, gold);
        draw_ellipse(x, wall.y, wall.w * 0.1, wall.h * 0.15, if k % 2 == 0 { red } else { deep });
    }
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.035, gold);
    // The stage: dark boards, the footlights along its edge.
    gradient(floor, rgb(74, 52, 36), rgb(34, 24, 18), 5);
    for k in 1..12 {
        let t = k as f32 / 12.0;
        draw_line(
            floor.x + floor.w * (0.5 + (t - 0.5) * 0.8),
            floor.y,
            floor.x + floor.w * (0.5 + (t - 0.5) * 1.5),
            floor.y + floor.h,
            1.0,
            rgba(12, 8, 6, 0.5),
        );
    }
    for k in 0..9 {
        let x = wall.x + wall.w * (0.14 + 0.72 * k as f32 / 8.0);
        if k == 4 {
            continue;
        }
        draw_circle(x, floor.y, 3.2, rgba(255, 200, 110, 0.35));
        draw_circle(x, floor.y, 1.6, rgb(255, 232, 170));
    }
    draw_ellipse(cx, floor.y, 5.0, 2.6, rgb(70, 44, 26));
    // Tape marks on the boards.
    let mark = rgb(226, 222, 206);
    for s in [-1.0f32, 1.0] {
        let p = vec2(table_c.x + s * table_w * 0.62, floor.y + floor.h * 0.78);
        draw_line(p.x, p.y, p.x - s * 5.0, p.y, 1.2, mark);
        draw_line(p.x, p.y, p.x - s * 1.5, p.y - 4.0, 1.2, mark);
    }
    // The batten of three lanterns over the table.
    let ly = wall.y + wall.h * 0.4;
    draw_line(
        table_c.x - table_w * 0.36,
        ly - 5.0,
        table_c.x + table_w * 0.36,
        ly - 5.0,
        1.6,
        rgb(60, 60, 64),
    );
    for s in [-1.0f32, 1.0] {
        let x = table_c.x + s * table_w * 0.25;
        draw_line(x, wall.y, x, ly - 5.0, 1.0, rgba(60, 60, 64, 0.9));
    }
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.24;
        draw_rectangle(x - 2.6, ly - 4.0, 5.2, 6.0, rgb(30, 30, 34));
        quad(
            vec2(x - 2.6, ly + 2.0),
            vec2(x + 2.6, ly + 2.0),
            vec2(x + 4.2, ly + 4.4),
            vec2(x - 4.2, ly + 4.4),
            rgb(46, 46, 50),
        );
        draw_ellipse(x, ly + 2.6, 2.4, 1.0, rgb(255, 232, 180));
    }
}
