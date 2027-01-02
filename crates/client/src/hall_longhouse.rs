//! Viking longhouse: a Viking longhouse: carved posts and dragon heads, round
//! shields, furs, fire baskets, the fjord through the great door.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//! The roof is open to the rafters: the walls stop at the eaves and the
//! thatch climbs steeply to a ridge high over the table.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{Lighting, SATIN, cell, lamp_xs, light, rgb, table_lights};
use crate::living::Fire;
use crate::living::View;
use crate::more_halls::{both, fire};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.0;

/// The top of the walls, where the roof starts, and its ridge.
const EAVES: f32 = 2.75;
const RIDGE: f32 = 5.5;
/// The raised floors along the long walls: where they start (|z|) and
/// their height.
const SET: f32 = 2.55;
const SET_H: f32 = 0.14;
/// The two rows of posts: how far from the middle (|z|), where along the
/// hall, their height.
const POST_Z: f32 = 3.5;
const POSTS: [f32; 5] = [-4.4, -2.2, 0.0, 2.2, 4.4];
const POST_H: f32 = 2.94;
/// The tie beams across the hall (their middle's height).
const TIE: f32 = 3.15;
/// The rail between the staves and the wattle.
const RAIL: f32 = 1.88;
/// The great door in the left gable: half its width, its height.
const DOOR: (f32, f32) = (1.25, 2.5);
/// The dais of the high seat at the right gable: its front (x), half its
/// width, its height.
const DAIS: (f32, f32, f32) = (4.1, 1.75, 0.22);
/// Where the fire baskets stand.
const FIRES: [(f32, f32); 4] = [(-4.5, -2.25), (-4.5, 2.25), (4.55, -2.3), (4.55, 2.3)];

const DARK_OAK: Color = Color::new(0.3, 0.19, 0.11, 1.0);
const OAK: Color = Color::new(0.46, 0.3, 0.17, 1.0);
const PINE: Color = Color::new(0.62, 0.44, 0.26, 1.0);
const IRON: Color = Color::new(0.1, 0.095, 0.09, 1.0);
const BRONZE: Color = Color::new(0.74, 0.52, 0.22, 1.0);
const HORN: Color = Color::new(0.86, 0.8, 0.66, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.12, 0.07, 0.04)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.19, Color::new(1.0, 0.78, 0.48, 1.0))
}

/// The height of the roof over a point `z` across the hall.
fn roof_y(z: f32) -> f32 {
    EAVES + (RIDGE - EAVES) * (1.0 - z.abs() / HZ)
}

/// A colour `k` times as bright.
fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

// --- The bake ------------------------------------------------------------------

/// The framework's own darkening of corners (see `Lighting::at`): it takes
/// the room for a box 3.2 m high, which this hall is not.
fn box_ao(p: Vec3) -> f32 {
    let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
    0.55 + 0.45
        * smooth(0.0, 0.45, p.y).min(smooth(0.0, 0.5, to_wall)).min(smooth(0.0, 0.35, HEIGHT - p.y))
}

/// The longhouse's darkening: by the floor, in the corners of the walls
/// and up under the ridge, where the smoke has blackened the thatch.
fn hall_ao(p: Vec3) -> f32 {
    let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
    let soot = 1.0 - 0.3 * smooth(3.4, RIDGE, p.y);
    (0.6 + 0.4 * smooth(0.0, 0.45, p.y).min(smooth(0.0, 0.5, to_wall))) * soot
}

/// Light baked with the hall's own corners instead of the box's.
struct Bake {
    lit: Lighting,
    gloss: bool,
}

impl Bake {
    fn light(&self, p: Vec3, n: Vec3) -> Vec3 {
        let t = self.lit.at(p, n);
        // The framework's light is 1 - exp(-c * ao): put our own ao in.
        let k = hall_ao(p) / box_ao(p);
        let f = |t: f32| 1.0 - (1.0 - t.min(0.9995)).powf(k);
        vec3(f(t.x), f(t.y), f(t.z))
    }

    fn add(&self, kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>) {
        mb.bake(|p, n| self.light(p, n));
        kit.add(mb, tex, Surface::UNLIT, Layer::Solid);
    }

    /// A glossy part (High, Ultra): (specular, shininess, coat).
    fn shiny(&self, kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>, g: (f32, f32, f32)) {
        mb.bake(|p, n| self.light(p, n));
        let surface = if self.gloss { Surface::baked(g.0, g.1, g.2) } else { Surface::UNLIT };
        kit.add(mb, tex, surface, Layer::Solid);
    }

    fn floor(&self, kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>) {
        mb.bake(|p, n| self.light(p, n));
        kit.add(mb, tex, Surface::UNLIT, Layer::Floor);
    }
}

// --- Shapes --------------------------------------------------------------------

/// A flat panel from `o` spanning `u` and `v` (its normal is `u × v`), cut
/// in cells for the bake, textured in metres × `uv`.
fn sheet(mb: &mut MeshBuilder, o: Vec3, u: Vec3, v: Vec3, cell: f32, color: Color, uv: f32) {
    let nu = (u.length() / cell).ceil().max(1.0) as u32;
    let nv = (v.length() / cell).ceil().max(1.0) as u32;
    mb.grid(o, u, v, nu, nv, color, uv);
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad(p, [Vec2::ZERO; 4], color);
}

/// A bar from `a` to `b` whose section goes from `sa` to `sb` (width,
/// depth): a beam, a horn, a dragon's snout. `up` gives the way its depth
/// lies.
fn taper(
    mb: &mut MeshBuilder,
    a: Vec3,
    b: Vec3,
    sa: (f32, f32),
    sb: (f32, f32),
    up: Vec3,
    c: Color,
) {
    let axis = (b - a).normalize_or_zero();
    let side = axis.cross(up).normalize_or_zero();
    let up = side.cross(axis);
    let corner =
        |p: Vec3, s: (f32, f32), i: f32, j: f32| p + side * s.0 / 2.0 * i + up * s.1 / 2.0 * j;
    let ring = |p: Vec3, s: (f32, f32)| {
        [
            corner(p, s, -1.0, -1.0),
            corner(p, s, 1.0, -1.0),
            corner(p, s, 1.0, 1.0),
            corner(p, s, -1.0, 1.0),
        ]
    };
    let (ra, rb) = (ring(a, sa), ring(b, sb));
    let outs = [-up, side, up, -side];
    for k in 0..4 {
        let j = (k + 1) % 4;
        face(mb, [ra[k], ra[j], rb[j], rb[k]], outs[k], c);
    }
    face(mb, ra, -axis, c);
    face(mb, rb, axis, c);
}

/// A straight bar between two points, `w` wide and `h` deep.
fn bar(mb: &mut MeshBuilder, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let up = if (b - a).normalize_or_zero().y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    taper(mb, a, b, (w, h), (w, h), up, color);
}

/// A box (plain colour).
fn boxy(mb: &mut MeshBuilder, center: Vec3, size: Vec3, color: Color) {
    mb.cuboid(center, size, 0.0, color, 1.0);
}

/// A ball, `squash` times as high as it is wide.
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

/// A part of a texture 512 pixels wide (x, y, width, height) on a
/// rectangle `w` by `h` at `c`, facing `n`.
fn decal(mb: &mut MeshBuilder, c: Vec3, n: Vec3, w: f32, h: f32, part: [f32; 4], color: Color) {
    let right = Vec3::Y.cross(n).normalize_or_zero() * (w / 2.0);
    let up = Vec3::Y * (h / 2.0);
    let (u0, v0) = (part[0] / 512.0, part[1] / 512.0);
    let (u1, v1) = ((part[0] + part[2]) / 512.0, (part[1] + part[3]) / 512.0);
    mb.quad(
        [c - right - up, c + right - up, c + right + up, c - right + up],
        [vec2(u0, v1), vec2(u1, v1), vec2(u1, v0), vec2(u0, v0)],
        color,
    );
}

/// A round post carved with knotwork from `y0` to `y1`.
fn carved_post(mb: &mut MeshBuilder, at: Vec3, r: f32, y0: f32, y1: f32, segs: u32) {
    let first = mb.len() as u16;
    let rings = ((y1 - y0) / 0.45).ceil() as u32;
    // The knotwork goes twice round the post.
    let scale = 2.0 / (TAU * r);
    for k in 0..=segs {
        let a = k as f32 / segs as f32 * TAU;
        let n = vec3(a.cos(), 0.0, a.sin());
        for j in 0..=rings {
            let y = y0 + (y1 - y0) * j as f32 / rings as f32;
            mb.push(
                at + n * r + Vec3::Y * y,
                vec2(k as f32 / segs as f32 * 2.0, -y * scale),
                n,
                WHITE,
            );
        }
    }
    let row = rings as u16 + 1;
    for k in 0..segs as u16 {
        for j in 0..rings as u16 {
            let i = first + k * row + j;
            mb.indices.extend_from_slice(&[i, i + 1, i + row + 1, i, i + row + 1, i + row]);
        }
    }
}

/// A dragon's head carved on the end of a beam: from the neck at `at`
/// looking along `dir`, `s` times life size (about half a metre).
fn dragon_head(
    mb: &mut MeshBuilder,
    paint: &mut MeshBuilder,
    at: Vec3,
    dir: Vec3,
    s: f32,
    c: Color,
    fine: bool,
) {
    let f = dir.normalize_or_zero();
    let side = Vec3::Y.cross(f).normalize_or_zero();
    let up = f.cross(side);
    let p = |x: f32, y: f32, z: f32| at + (f * x + up * y + side * z) * s;
    // The neck, the skull narrowing to the snout, the open jaw.
    taper(
        mb,
        p(0.0, 0.0, 0.0),
        p(0.24, 0.04, 0.0),
        (0.15 * s, 0.18 * s),
        (0.15 * s, 0.17 * s),
        up,
        c,
    );
    taper(
        mb,
        p(0.22, 0.05, 0.0),
        p(0.56, -0.02, 0.0),
        (0.16 * s, 0.15 * s),
        (0.08 * s, 0.07 * s),
        up,
        c,
    );
    taper(
        mb,
        p(0.2, -0.06, 0.0),
        p(0.5, -0.17, 0.0),
        (0.12 * s, 0.05 * s),
        (0.06 * s, 0.03 * s),
        up,
        shade(c, 0.85),
    );
    // The snout curls up; a tongue, two fangs.
    let curl = [(0.56, -0.01), (0.62, 0.03), (0.63, 0.09), (0.59, 0.12), (0.56, 0.09)];
    for w in curl.windows(2).take(if fine { 4 } else { 2 }) {
        taper(
            mb,
            p(w[0].0, w[0].1, 0.0),
            p(w[1].0, w[1].1, 0.0),
            (0.06 * s, 0.035 * s),
            (0.05 * s, 0.03 * s),
            side,
            c,
        );
    }
    taper(
        paint,
        p(0.26, -0.05, 0.0),
        p(0.56, -0.1, 0.0),
        (0.05 * s, 0.02 * s),
        (0.02 * s, 0.01 * s),
        up,
        rgb(170, 34, 26),
    );
    for z in [-0.03f32, 0.03].into_iter().take(if fine { 2 } else { 0 }) {
        taper(
            paint,
            p(0.48, -0.04, z),
            p(0.49, -0.1, z),
            (0.02 * s, 0.02 * s),
            (0.003 * s, 0.003 * s),
            f,
            HORN,
        );
    }
    // The eyes, the horns swept back, a crest down the neck.
    for z in [-1.0f32, 1.0] {
        let eye = p(0.3, 0.07, z * 0.076);
        disc_facing(paint, eye, side * z, 0.026 * s, 8, rgb(240, 200, 90));
        disc_facing(paint, eye + side * z * 0.002, side * z, 0.011 * s, 6, rgb(20, 12, 8));
        taper(
            mb,
            p(0.24, 0.1, z * 0.05),
            p(0.04, 0.24, z * 0.07),
            (0.04 * s, 0.04 * s),
            (0.008 * s, 0.008 * s),
            up,
            c,
        );
    }
    for k in 0..3 {
        let x = 0.02 + k as f32 * 0.075;
        let i = [
            mb.push(p(x, 0.09, 0.0), Vec2::ZERO, up, shade(c, 0.9)),
            mb.push(p(x + 0.07, 0.1, 0.0), Vec2::ZERO, up, shade(c, 0.9)),
            mb.push(p(x + 0.01, 0.18, 0.0), Vec2::ZERO, up, shade(c, 1.1)),
        ];
        mb.indices.extend_from_slice(&i);
    }
}

/// A round shield on a wall at `c`, facing `n`: painted boards (one of
/// the nine patterns), an iron boss.
fn shield(
    painted: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    c: Vec3,
    n: Vec3,
    r: f32,
    k: usize,
    segs: u32,
) {
    let first = painted.len();
    disc_facing(painted, c + n * 0.05, n, r, segs, WHITE);
    let cell = vec2((k % 3) as f32, (k / 3 % 3) as f32);
    for v in &mut painted.vertices[first..] {
        v.uv = (cell + vec2(0.5, 0.5) + (v.uv - vec2(0.5, 0.5)) * 0.96) / 3.0;
    }
    // Its edge, and the boss over the grip.
    let side = Vec3::Y.cross(n).normalize_or_zero();
    for j in 0..segs {
        let at = |j: u32| {
            let a = j as f32 / segs as f32 * TAU;
            c + (side * a.cos() + Vec3::Y * a.sin()) * r
        };
        let (a, b) = (at(j), at(j + 1));
        let out = ((a + b) / 2.0 - c).normalize_or_zero();
        face(iron, [a, b, b + n * 0.05, a + n * 0.05], out, rgb(60, 44, 30));
    }
    let boss = segs.min(8);
    for j in 0..boss {
        let ring = |j: u32, t: f32| {
            let a = j as f32 / boss as f32 * TAU;
            let (rr, h) = (0.085 * r / 0.4 * (t * PI / 2.0).cos(), 0.07 * (t * PI / 2.0).sin());
            (
                c + n * (0.05 + h) + (side * a.cos() + Vec3::Y * a.sin()) * rr,
                (side * a.cos() + Vec3::Y * a.sin()) * (1.0 - t) + n * (t + 0.2),
            )
        };
        for (t0, t1) in [(0.0f32, 0.55f32), (0.55, 1.0)] {
            let q = [ring(j, t0), ring(j + 1, t0), ring(j + 1, t1), ring(j, t1)];
            let i: Vec<u16> = q
                .iter()
                .map(|(p, nn)| {
                    iron.push(*p, Vec2::ZERO, nn.normalize_or_zero(), rgb(120, 118, 116))
                })
                .collect();
            iron.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
}

/// A fur or a blanket thrown over a bench: `at` the middle of the seat's
/// front edge, `n` the way the bench faces; it lies `deep` back on the
/// seat and hangs `drop` down the front. `part`: its part of the cloths'
/// texture.
#[allow(clippy::too_many_arguments)]
fn throw(
    mb: &mut MeshBuilder,
    at: Vec3,
    n: Vec3,
    w: f32,
    deep: f32,
    drop: f32,
    part: [f32; 4],
    c: Color,
    seed: i32,
) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    // A strip over the seat and down: its path, front to back.
    let path = [
        (n * 0.035 - Vec3::Y * drop, n),
        (n * 0.03 + Vec3::Y * 0.012, (n + Vec3::Y).normalize()),
        (-n * deep * 0.5 + Vec3::Y * 0.02, Vec3::Y),
        (-n * deep + Vec3::Y * 0.012, Vec3::Y),
    ];
    let cols = 6;
    let first = mb.len() as u16;
    for (j, (off, normal)) in path.iter().enumerate() {
        for i in 0..=cols {
            let t = i as f32 / cols as f32;
            // A ragged edge, and the hide's own uneven outline.
            let ragged = (hash(i, j as i32, seed as u32) - 0.5) * 0.05;
            let mut p = at + right * (t - 0.5) * w + *off;
            if j == 0 {
                p.y += ragged.abs() + 0.06 * (t - 0.5).abs() * 2.0;
            }
            if j == 3 {
                p -= n * ragged;
            }
            let uv = vec2(part[0] + part[2] * t, part[1] + part[3] * j as f32 / 3.0) / 512.0;
            mb.push(p, uv, *normal, c);
        }
    }
    let row = cols as u16 + 1;
    for j in 0..3u16 {
        for i in 0..cols as u16 {
            let k = first + j * row + i;
            mb.indices.extend_from_slice(&[k, k + 1, k + row + 1, k, k + row + 1, k + row]);
        }
    }
}

/// A barrel standing at `at`: oak staves bound with hoops.
fn barrel(wood: &mut MeshBuilder, iron: &mut MeshBuilder, at: Vec3, r: f32, h: f32, segs: u32) {
    let profile: Vec<(f32, f32)> = (0..=6)
        .map(|k| {
            let t = k as f32 / 6.0;
            (t * h, r * (0.84 + 0.16 * (t * PI).sin()))
        })
        .collect();
    wood.lathe(at, &profile, segs, OAK);
    wood.disc(at + Vec3::Y * (h - 0.02), r * 0.82, segs, shade(OAK, 0.8));
    for t in [0.06f32, 0.3, 0.7, 0.94] {
        let rr = r * (0.84 + 0.16 * (t * PI).sin()) + 0.004;
        iron.lathe(at + Vec3::Y * (t * h - 0.02), &[(0.0, rr), (0.04, rr)], segs, rgb(44, 40, 38));
    }
}

/// A chest with a lid, iron straps and a lock plate, facing `n`.
fn chest(wood: &mut MeshBuilder, iron: &mut MeshBuilder, at: Vec3, n: Vec3, w: f32) {
    let right = Vec3::Y.cross(n).abs();
    let size = |a: f32, y: f32, o: f32| right * a + Vec3::Y * y + n.abs() * o;
    boxy(wood, at + Vec3::Y * 0.2, size(w, 0.4, 0.46), OAK);
    boxy(wood, at + Vec3::Y * 0.43, size(w + 0.03, 0.07, 0.49), shade(OAK, 1.15));
    boxy(wood, at + Vec3::Y * 0.48, size(w - 0.05, 0.04, 0.38), shade(OAK, 1.05));
    for dx in [-0.3f32, 0.3] {
        boxy(iron, at + Vec3::Y * 0.24 + right * dx * w, size(0.05, 0.5, 0.5), rgb(40, 38, 36));
    }
    boxy(iron, at + Vec3::Y * 0.3 + n * 0.24, size(0.09, 0.11, 0.012), rgb(60, 56, 52));
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 16 } else { 10 };
    let ((staves_px, flags_px), ((fjord_px, weave_px), (shields_px, cloths_px))) =
        both(|| both(staves, flags), || both(|| both(fjord, weave), || both(shields, cloths)));
    let staves_tex = Some(kit.texture(staves_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let fjord_tex = Some(kit.texture(fjord_px, false));
    let weave_tex = Some(kit.texture(weave_px, true));
    let shields_tex = Some(kit.texture(shields_px, false));
    let cloths_tex = Some(kit.texture(cloths_px, false));
    let boards_tex = Some(kit.texture(boards(), true));
    let knot_tex = Some(kit.texture(knotwork(), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // Firelight: the lamps over the table, four fire baskets, torches by
    // the high seat; and the cold of the dusk at the door and the smoke
    // hole.
    let fire_c = vec3(1.0, 0.5, 0.17);
    let mut lights = table_lights(vec3(1.0, 0.8, 0.52), table);
    for (x, z) in FIRES {
        lights.push(light(vec3(x, 1.35, z), fire_c, 1.25, false));
    }
    for sz in [-1.0f32, 1.0] {
        lights.push(light(vec3(HX - 0.3, 2.1, sz * 2.45), fire_c, 0.55, false));
    }
    lights.push(light(vec3(-HX - 0.9, 1.7, 0.0), vec3(0.4, 0.56, 1.0), 2.4, false));
    lights.push(light(vec3(0.0, RIDGE - 0.7, 0.0), vec3(0.42, 0.55, 0.95), 1.3, false));
    lights.push(light(vec3(-0.4, 1.25, 3.0), vec3(1.0, 0.66, 0.3), 0.3, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.3, 0.225, 0.17), table, 3.0);
    // The feasting table, the high seat and the benches cast shadows.
    lit.occlude_box(vec3(-0.2, 0.45, 3.0), vec3(3.6, 0.9, 0.7));
    lit.occlude_box(vec3(4.95, 0.7, 0.0), vec3(0.7, 1.4, 0.9));
    let bake = Bake { lit, gloss: detailed };
    let cell = cell(quality);
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    let mut stave = MeshBuilder::default();
    let mut timber = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut carved = MeshBuilder::default();
    let mut weaving = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut painted = MeshBuilder::default();
    let mut cloth = MeshBuilder::default();
    let mut stone = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut flames = MeshBuilder::default();
    const BOARD: f32 = 1.0 / 1.1;

    // The floor: flagstones down the middle, raised floors of boards along
    // the long walls, the dais of the high seat.
    let mut floor = MeshBuilder::default();
    sheet(
        &mut floor,
        vec3(-HX, 0.0, SET),
        Vec3::X * 2.0 * HX,
        Vec3::Z * -2.0 * SET,
        cell,
        WHITE,
        1.0 / 2.6,
    );
    bake.floor(kit, floor, flags_tex);
    for sz in [-1.0f32, 1.0] {
        let o = vec3(-HX, SET_H, sz * HZ);
        let (u, v) = (Vec3::X * 2.0 * HX, Vec3::Z * sz * (SET - HZ));
        let (u, v) = if sz > 0.0 { (u, v) } else { (v, u) };
        sheet(&mut timber, o, u, v, cell, shade(PINE, 1.25), BOARD);
        let o = vec3(-HX, 0.0, sz * SET);
        let (u, v) = (Vec3::X * 2.0 * HX, Vec3::Y * SET_H);
        let (u, v) = if sz < 0.0 { (u, v) } else { (v, u) };
        sheet(&mut timber, o, u, v, cell * 2.0, shade(OAK, 1.2), BOARD);
    }
    timber.cuboid(
        vec3((DAIS.0 + HX) / 2.0, DAIS.2 / 2.0, 0.0),
        vec3(HX - DAIS.0, DAIS.2, 2.0 * DAIS.1),
        0.0,
        shade(PINE, 1.2),
        BOARD,
    );

    // The long walls: upright split logs, a rail, wattle up to the eaves.
    for sz in [-1.0f32, 1.0] {
        let z = sz * HZ;
        let o = vec3(-sz * HX, 0.0, z);
        let u = Vec3::X * sz * 2.0 * HX;
        sheet(&mut stave, o, u, Vec3::Y * RAIL, cell, WHITE, 1.0 / 1.6);
        let first = weaving.len();
        sheet(&mut weaving, o + Vec3::Y * RAIL, u, Vec3::Y * (EAVES - RAIL), cell, WHITE, 1.0);
        for v in &mut weaving.vertices[first..] {
            let t = (v.position.y - RAIL) / (EAVES - RAIL);
            v.uv = vec2(v.position.x / 1.3, 0.47 - 0.44 * t);
        }
        timber.cuboid(vec3(0.0, RAIL, z - sz * 0.05), vec3(2.0 * HX, 0.13, 0.1), 0.0, OAK, BOARD);
        timber.cuboid(
            vec3(0.0, EAVES - 0.02, z - sz * 0.09),
            vec3(2.0 * HX, 0.18, 0.18),
            0.0,
            OAK,
            BOARD,
        );
    }
    // The gables: the same, and boards up to the ridge. The great door is
    // in the left one.
    for sx in [-1.0f32, 1.0] {
        let x = sx * HX;
        let n = -Vec3::X * sx;
        let spans: Vec<(f32, f32)> =
            if sx < 0.0 { vec![(-HZ, -DOOR.0), (DOOR.0, HZ)] } else { vec![(-HZ, HZ)] };
        for (za, zb) in spans {
            let (o, u) = if sx < 0.0 {
                (vec3(x, 0.0, zb), Vec3::Z * (za - zb))
            } else {
                (vec3(x, 0.0, za), Vec3::Z * (zb - za))
            };
            sheet(&mut stave, o, u, Vec3::Y * RAIL, cell, WHITE, 1.0 / 1.6);
            let first = weaving.len();
            sheet(&mut weaving, o + Vec3::Y * RAIL, u, Vec3::Y * (EAVES - RAIL), cell, WHITE, 1.0);
            for v in &mut weaving.vertices[first..] {
                let t = (v.position.y - RAIL) / (EAVES - RAIL);
                v.uv = vec2(v.position.z / 1.3, 0.47 - 0.44 * t);
            }
            timber.cuboid(
                vec3(x - sx * 0.05, RAIL, (za + zb) / 2.0),
                vec3(0.1, 0.13, zb - za),
                0.0,
                OAK,
                BOARD,
            );
        }
        if sx < 0.0 {
            // Over the door.
            let first = weaving.len();
            sheet(
                &mut weaving,
                vec3(x, DOOR.1, DOOR.0),
                -Vec3::Z * 2.0 * DOOR.0,
                Vec3::Y * (EAVES - DOOR.1),
                cell,
                WHITE,
                1.0,
            );
            for v in &mut weaving.vertices[first..] {
                v.uv =
                    vec2(v.position.z / 1.3, 0.47 - 0.44 * (v.position.y - RAIL) / (EAVES - RAIL));
            }
        }
        timber.cuboid(vec3(x - sx * 0.08, EAVES, 0.0), vec3(0.16, 0.2, 2.0 * HZ), 0.0, OAK, BOARD);
        // The gable's boards, upright.
        let nz = (2.0 * HZ / cell).ceil() as u32;
        for i in 0..nz {
            let za = -HZ + 2.0 * HZ * i as f32 / nz as f32;
            let zb = -HZ + 2.0 * HZ * (i + 1) as f32 / nz as f32;
            let rows = ((roof_y((za + zb) / 2.0) - EAVES) / cell).ceil().max(1.0) as u32;
            for j in 0..rows {
                let y = |z: f32, j: u32| EAVES + (roof_y(z) - EAVES) * j as f32 / rows as f32;
                let q = [
                    vec3(x, y(za, j), za),
                    vec3(x, y(zb, j), zb),
                    vec3(x, y(zb, j + 1), zb),
                    vec3(x, y(za, j + 1), za),
                ];
                let i: Vec<u16> = q
                    .iter()
                    .map(|p| timber.push(*p, vec2(p.y, p.z) * BOARD, n, shade(OAK, 0.95)))
                    .collect();
                timber.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
    }

    // The roof: thatch between the purlins, black with smoke at the top.
    {
        let bays = 4;
        let nx = (2.0 * HX / cell).ceil() as u32;
        let nv = ((HZ / bays as f32) / cell).ceil().max(1.0) as u32;
        let slope = vec3(0.0, RIDGE - EAVES, HZ).normalize();
        for sz in [-1.0f32, 1.0] {
            let n = vec3(0.0, -slope.z, -sz * slope.y);
            for b in 0..bays {
                let first = weaving.len() as u16;
                for j in 0..=nv {
                    let t = (b as f32 + j as f32 / nv as f32) / bays as f32;
                    let z = sz * HZ * (1.0 - t);
                    for i in 0..=nx {
                        let x = -HX + 2.0 * HX * i as f32 / nx as f32;
                        let uv = vec2(x / 1.5, 0.53 + 0.44 * j as f32 / nv as f32);
                        weaving.push(vec3(x, roof_y(z), z), uv, n, WHITE);
                    }
                }
                let row = nx as u16 + 1;
                for j in 0..nv as u16 {
                    for i in 0..nx as u16 {
                        let k = first + j * row + i;
                        weaving.indices.extend_from_slice(&[
                            k,
                            k + 1,
                            k + row + 1,
                            k,
                            k + row + 1,
                            k + row,
                        ]);
                    }
                }
            }
            // The purlins under it.
            for b in 1..bays {
                let z = sz * HZ * (1.0 - b as f32 / bays as f32);
                let y = roof_y(z) - 0.09;
                tube(&mut wood, vec3(-HX, y, z), vec3(HX, y, z), 0.075, 8, OAK);
            }
        }
        tube(&mut wood, vec3(-HX, RIDGE - 0.14, 0.0), vec3(HX, RIDGE - 0.14, 0.0), 0.11, 10, OAK);
        // The smoke hole at the ridge: the dusk sky through it.
        let (hx, t0) = (0.75f32, 0.87f32);
        for sz in [-1.0f32, 1.0] {
            let z0 = sz * HZ * (1.0 - t0);
            let q = [
                vec3(-hx, roof_y(z0) - 0.03, z0),
                vec3(hx, roof_y(z0) - 0.03, z0),
                vec3(hx, RIDGE - 0.03, 0.0),
                vec3(-hx, RIDGE - 0.03, 0.0),
            ];
            let first = glow.len();
            glow.quad(q, [Vec2::ZERO; 4], rgb(70, 100, 170));
            for v in &mut glow.vertices[first + 2..] {
                v.color = [150, 176, 226, 255];
            }
            bar(&mut wood, q[0] - Vec3::Y * 0.03, q[1] - Vec3::Y * 0.03, 0.09, 0.09, DARK_OAK);
            for x in [-hx, hx] {
                bar(
                    &mut wood,
                    vec3(x, q[0].y - 0.03, z0),
                    vec3(x, RIDGE - 0.08, 0.0),
                    0.09,
                    0.09,
                    DARK_OAK,
                );
            }
        }
        halos.push((vec3(0.0, RIDGE - 0.2, 0.0), 0.9, Color::new(0.5, 0.65, 1.0, 0.22)));
    }

    // The frame: two rows of carved posts on stone pads, a plate along
    // each row, a tie beam across at every pair, rafters and a king post.
    let n_post = if detailed { 16 } else { 10 };
    for sz in [-1.0f32, 1.0] {
        let z = sz * POST_Z;
        for x in POSTS {
            let at = vec3(x, SET_H, z);
            stone.lathe(at, &[(0.0, 0.26), (0.05, 0.25), (0.07, 0.2)], n_post, rgb(150, 144, 136));
            wood.lathe(
                at,
                &[(0.07, 0.19), (0.34, 0.185), (0.36, 0.2), (0.4, 0.2), (0.42, 0.165)],
                n_post,
                DARK_OAK,
            );
            carved_post(&mut carved, at, 0.165, 0.42, 2.36, n_post);
            wood.lathe(
                at,
                &[
                    (2.36, 0.165),
                    (2.38, 0.2),
                    (2.44, 0.2),
                    (2.46, 0.17),
                    (2.66, 0.17),
                    (2.7, 0.22),
                    (POST_H - SET_H - 0.08, 0.24),
                ],
                n_post,
                DARK_OAK,
            );
        }
        timber.cuboid(vec3(0.0, POST_H + 0.02, z), vec3(2.0 * HX, 0.2, 0.24), 0.0, OAK, BOARD);
    }
    for x in POSTS {
        timber.cuboid(vec3(x, TIE, 0.0), vec3(0.2, 0.22, 2.0 * POST_Z + 0.1), 0.0, OAK, BOARD);
        bar(&mut wood, vec3(x, TIE + 0.1, 0.0), vec3(x, RIDGE - 0.2, 0.0), 0.16, 0.16, OAK);
        for sz in [-1.0f32, 1.0] {
            // The rafter, and a strut from the king post to it.
            let foot = vec3(x, roof_y(POST_Z) - 0.14, sz * POST_Z);
            bar(&mut wood, foot, vec3(x, RIDGE - 0.22, 0.0), 0.13, 0.17, OAK);
            if medium {
                let mid = vec3(x, roof_y(1.5) - 0.2, sz * 1.5);
                bar(&mut wood, vec3(x, TIE + 0.2, sz * 0.06), mid, 0.1, 0.1, shade(OAK, 0.9));
            }
            // A dragon's head under each end of the tie beam, looking in
            // over the hall.
            let neck = vec3(x, TIE - 0.2, sz * (POST_Z - 0.2));
            dragon_head(
                &mut wood,
                &mut paint,
                neck,
                vec3(0.0, -0.08, -sz),
                1.0,
                shade(OAK, 1.1),
                medium,
            );
        }
    }

    // --- The great door and the fjord -------------------------------------------

    {
        let x = -HX;
        // The fjord at dusk, and the ground down to the shore.
        let mut view = MeshBuilder::default();
        let far = x - 4.2;
        view.quad(
            [
                vec3(far, -0.7, -6.6),
                vec3(far, -0.7, 6.6),
                vec3(far, 5.9, 6.6),
                vec3(far, 5.9, -6.6),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            WHITE,
        );
        let fjord = View {
            horizon: 0.64,
            sea: 0.7,
            drift: 0.012,
            clouds: (0.0, 0.3),
            twinkle: 0.4,
            wide: 2.0,
            ..View::STILL
        };
        add_view(kit, view, fjord_tex, fjord);
        let mut ground = MeshBuilder::default();
        ground.quad(
            [vec3(far, -0.42, -6.0), vec3(far, -0.42, 6.0), vec3(x, 0.0, 6.0), vec3(x, 0.0, -6.0)],
            [vec2(0.0, 0.0), vec2(4.0, 0.0), vec2(4.0, 1.5), vec2(0.0, 1.5)],
            rgb(40, 50, 76),
        );
        for v in &mut ground.vertices[..2] {
            v.color = [16, 20, 34, 255];
        }
        kit.add(ground, flags_tex, Surface::UNLIT, Layer::Solid);
        // The threshold, the carved jambs and the lintel with a dragon's
        // head at each end.
        stone.cuboid(
            vec3(x - 0.1, 0.02, 0.0),
            vec3(0.5, 0.06, 2.0 * DOOR.0 + 0.3),
            0.0,
            rgb(150, 146, 140),
            1.0,
        );
        for sz in [-1.0f32, 1.0] {
            let z = sz * (DOOR.0 + 0.13);
            let first = carved.len();
            carved.cuboid(
                vec3(x + 0.06, DOOR.1 / 2.0, z),
                vec3(0.14, DOOR.1, 0.3),
                0.0,
                WHITE,
                1.0,
            );
            for v in &mut carved.vertices[first..] {
                v.uv = vec2(
                    if v.normal.x.abs() > 0.5 { v.position.z } else { v.position.x },
                    -v.position.y,
                ) / 0.3;
            }
            boxy(
                &mut wood,
                vec3(x - 0.12, DOOR.1 / 2.0, sz * (DOOR.0 + 0.02)),
                vec3(0.24, DOOR.1, 0.06),
                DARK_OAK,
            );
            let neck = vec3(x + 0.09, DOOR.1 + 0.2, sz * (DOOR.0 + 0.36));
            dragon_head(
                &mut wood,
                &mut paint,
                neck,
                vec3(0.0, 0.55, sz),
                1.15,
                shade(OAK, 1.1),
                medium,
            );
            // The doors stand open, outside.
            let leaf = vec3(x - 0.62 - 0.25, DOOR.1 / 2.0, sz * (DOOR.0 + 0.36));
            timber.cuboid(leaf, vec3(1.24, DOOR.1 - 0.06, 0.08), 0.0, shade(OAK, 0.8), 1.0 / 0.5);
        }
        let first = carved.len();
        carved.cuboid(
            vec3(x + 0.07, DOOR.1 + 0.16, 0.0),
            vec3(0.16, 0.32, 2.0 * DOOR.0 + 0.9),
            0.0,
            WHITE,
            1.0,
        );
        for v in &mut carved.vertices[first..] {
            v.uv = vec2(v.position.z, -v.position.y) / 0.32;
        }
        boxy(
            &mut wood,
            vec3(x + 0.08, DOOR.1 + 0.34, 0.0),
            vec3(0.2, 0.05, 2.0 * DOOR.0 + 1.0),
            DARK_OAK,
        );
        // A shield over the door, spears crossed behind it.
        shield(&mut painted, &mut iron, vec3(x + 0.02, 3.55, 0.0), Vec3::X, 0.46, 4, segs + 8);
        for sz in [-1.0f32, 1.0] {
            let (a, b) = (vec3(x + 0.05, 2.95, -sz * 1.25), vec3(x + 0.05, 4.2, sz * 1.25));
            tube(&mut wood, a, b, 0.018, 6, PINE);
            taper(
                &mut iron,
                b,
                b + (b - a).normalize() * 0.3,
                (0.07, 0.014),
                (0.004, 0.006),
                Vec3::X,
                rgb(150, 150, 156),
            );
        }
    }

    // --- The high seat --------------------------------------------------------------

    {
        let top = DAIS.2;
        let seat = vec3(HX - 0.62, top, 0.0);
        // The chair: a boxed seat, a tall carved back between two posts
        // that end in beasts' heads, arms.
        boxy(&mut wood, seat + vec3(0.0, 0.24, 0.0), vec3(0.6, 0.48, 0.82), OAK);
        boxy(&mut wood, seat + vec3(-0.02, 0.5, 0.0), vec3(0.66, 0.05, 0.9), shade(OAK, 1.2));
        let first = carved.len();
        carved.cuboid(seat + vec3(0.3, 1.12, 0.0), vec3(0.07, 1.3, 0.74), 0.0, WHITE, 1.0);
        for v in &mut carved.vertices[first..] {
            v.uv = vec2(v.position.z, -v.position.y) / 0.37;
        }
        for sz in [-1.0f32, 1.0] {
            let p = seat + vec3(0.3, 0.0, sz * 0.42);
            bar(&mut wood, p, p + Vec3::Y * 1.95, 0.11, 0.11, DARK_OAK);
            dragon_head(
                &mut wood,
                &mut paint,
                p + Vec3::Y * 1.9,
                vec3(-0.5, 0.75, 0.0),
                0.62,
                OAK,
                medium,
            );
            let a = seat + vec3(-0.28, 0.0, sz * 0.42);
            bar(&mut wood, a, a + Vec3::Y * 0.8, 0.09, 0.09, DARK_OAK);
            bar(&mut wood, a + Vec3::Y * 0.78, p + Vec3::Y * 0.78, 0.08, 0.07, OAK);
            ball(&mut wood, a + Vec3::Y * 0.85, 0.06, 1.0, 8, OAK);
        }
        throw(
            &mut cloth,
            seat + vec3(-0.31, 0.53, 0.0),
            -Vec3::X,
            0.8,
            0.56,
            0.34,
            FUR,
            rgb(236, 226, 204),
            3,
        );
        boxy(&mut wood, seat + vec3(-0.62, 0.07, 0.0), vec3(0.34, 0.14, 0.6), OAK);
        // A woven hanging behind it, on a pole.
        decal(&mut cloth, vec3(HX - 0.04, 2.22, 0.0), -Vec3::X, 3.3, 1.2, HANGING, WHITE);
        tube(
            &mut wood,
            vec3(HX - 0.06, 2.84, -1.8),
            vec3(HX - 0.06, 2.84, 1.8),
            0.025,
            6,
            DARK_OAK,
        );
        // Two standards beside the seat.
        for sz in [-1.0f32, 1.0] {
            let foot = vec3(HX - 0.4, top, sz * 1.2);
            tube(&mut wood, foot, foot + Vec3::Y * 2.75, 0.024, 8, PINE);
            wood.lathe(foot, &[(0.0, 0.12), (0.05, 0.1), (0.08, 0.03)], 8, DARK_OAK);
            taper(
                &mut iron,
                foot + Vec3::Y * 2.75,
                foot + Vec3::Y * 3.05,
                (0.09, 0.016),
                (0.004, 0.006),
                Vec3::X,
                BRONZE,
            );
            let yard = foot + Vec3::Y * 2.62;
            tube(
                &mut wood,
                yard + vec3(-0.03, 0.0, -0.3),
                yard + vec3(-0.03, 0.0, 0.3),
                0.014,
                6,
                DARK_OAK,
            );
            decal(&mut cloth, yard + vec3(-0.035, -0.4, 0.0), -Vec3::X, 0.54, 0.8, BANNER, WHITE);
        }
        // Torches on the gable, and crossed axes over shields either side.
        for sz in [-1.0f32, 1.0] {
            let at = vec3(HX - 0.2, 2.02, sz * 2.45);
            bar(&mut iron, vec3(HX, 1.86, at.z), at - Vec3::Y * 0.16, 0.025, 0.025, IRON);
            iron.lathe(
                at - Vec3::Y * 0.18,
                &[(0.0, 0.02), (0.1, 0.035), (0.18, 0.06), (0.19, 0.05)],
                8,
                IRON,
            );
            flame(&mut flames, at, 0.07, 0.22);
            halos.push((at + Vec3::Y * 0.1, 0.34, Color::new(1.0, 0.6, 0.22, 0.5)));
            if medium {
                let c = vec3(HX - 0.02, 1.2, sz * 2.9);
                shield(
                    &mut painted,
                    &mut iron,
                    c,
                    -Vec3::X,
                    0.34,
                    if sz > 0.0 { 6 } else { 2 },
                    segs,
                );
                for s in [-1.0f32, 1.0] {
                    let (a, b) = (c + vec3(-0.03, -0.5, -s * 0.3), c + vec3(-0.03, 0.56, s * 0.3));
                    tube(&mut wood, a, b, 0.016, 6, PINE);
                    axe_head(&mut iron, b - (b - a).normalize() * 0.08, (b - a).normalize(), s);
                }
            }
        }
    }

    // --- Along the long walls ---------------------------------------------------------

    // Rows of painted shields over the benches.
    let n_shield = if detailed { 20 } else { 12 };
    let mut k = 0;
    for sz in [-1.0f32, 1.0] {
        for (bay, post) in POSTS.iter().enumerate().take(4) {
            for dx in [-0.52f32, 0.52] {
                let x = post + 1.1 + dx;
                k += 1;
                // The loom stands in one bay.
                if sz < 0.0 && bay == 1 {
                    continue;
                }
                let c = vec3(x, 1.38, sz * (HZ - 0.03));
                shield(&mut painted, &mut iron, c, -Vec3::Z * sz, 0.4, k * 4 % 9, n_shield);
            }
        }
    }
    // Benches against the walls, furs and blankets thrown over them.
    let mut seed = 0;
    for (sz, bay, throws) in [
        (1.0f32, 1usize, &[(0.0f32, 1.5f32, FUR, 0usize)][..]),
        (1.0, 2, &[(0.0, 1.5, BLANKET, 3)][..]),
        (1.0, 3, &[(-0.45, 0.8, FUR, 1), (0.5, 0.7, BLANKET, 3)][..]),
        (-1.0, 0, &[(-0.4, 0.8, BLANKET, 3), (0.5, 0.75, FUR, 2)][..]),
        (-1.0, 2, &[(0.4, 0.9, FUR, 0)][..]),
        (-1.0, 3, &[][..]),
    ] {
        let x = POSTS[bay] + 1.1;
        let z = sz * (HZ - 0.24);
        let n = -Vec3::Z * sz;
        timber.cuboid(
            vec3(x, SET_H + 0.42, z),
            vec3(1.84, 0.06, 0.46),
            0.0,
            shade(PINE, 1.1),
            BOARD,
        );
        for dx in [-0.8f32, 0.8] {
            boxy(&mut wood, vec3(x + dx, SET_H + 0.2, z), vec3(0.06, 0.4, 0.42), OAK);
        }
        boxy(&mut wood, vec3(x, SET_H + 0.3, z + n.z * 0.2), vec3(1.6, 0.1, 0.03), OAK);
        if !medium {
            continue;
        }
        for &(dx, w, part, tone) in throws {
            let c = [rgb(170, 150, 124), rgb(236, 228, 210), rgb(120, 96, 76), WHITE][tone];
            seed += 1;
            throw(
                &mut cloth,
                vec3(x + dx, SET_H + 0.45, z + n.z * 0.23),
                n,
                w,
                0.44,
                0.3,
                part,
                c,
                seed,
            );
        }
    }

    // The feasting table before the benches of the far side.
    feast(&mut timber, &mut wood, &mut iron, &mut paint, &mut flames, &mut halos, quality);
    // Barrels by the door.
    {
        let n = if detailed { 16 } else { 10 };
        barrel(&mut wood, &mut iron, vec3(-5.05, SET_H, 3.45), 0.3, 0.86, n);
        barrel(&mut wood, &mut iron, vec3(-4.9, SET_H, 2.88), 0.26, 0.74, n);
        if medium {
            barrel(&mut wood, &mut iron, vec3(-5.1, SET_H, -3.5), 0.29, 0.84, n);
            // A bucket on the barrel's head, a ladle in it.
            wood.lathe(
                vec3(-5.1, SET_H + 0.84, -3.5),
                &[(0.0, 0.1), (0.2, 0.13), (0.2, 0.115), (0.02, 0.09)],
                n,
                PINE,
            );
            tube(
                &mut wood,
                vec3(-5.1, SET_H + 0.9, -3.5),
                vec3(-4.96, SET_H + 1.2, -3.42),
                0.01,
                5,
                DARK_OAK,
            );
        }
    }
    // The loom against the near wall: two uprights, the cloth beam, the
    // weaving above, the warp hanging below with its stone weights.
    {
        let (x, z) = (POSTS[1] + 1.1, -HZ + 0.1);
        for dx in [-0.75f32, 0.75] {
            bar(&mut wood, vec3(x + dx, SET_H, z + 0.5), vec3(x + dx, 2.0, z), 0.07, 0.09, OAK);
            bar(
                &mut wood,
                vec3(x + dx, 1.86, z - 0.02),
                vec3(x + dx, 2.0, z + 0.14),
                0.05,
                0.05,
                OAK,
            );
        }
        tube(
            &mut wood,
            vec3(x - 0.86, 1.93, z + 0.07),
            vec3(x + 0.86, 1.93, z + 0.07),
            0.045,
            8,
            PINE,
        );
        tube(&mut wood, vec3(x - 0.8, 1.0, z + 0.36), vec3(x + 0.8, 1.0, z + 0.36), 0.02, 6, PINE);
        let lean = |y: f32| z + 0.07 + (1.93 - y) / 1.8 * 0.34;
        let (u0, v0, u1, v1) = (
            BLANKET[0] / 512.0,
            BLANKET[1] / 512.0,
            (BLANKET[0] + BLANKET[2]) / 512.0,
            (BLANKET[1] + BLANKET[3]) / 512.0,
        );
        cloth.quad(
            [
                vec3(x - 0.62, 1.2, lean(1.2)),
                vec3(x + 0.62, 1.2, lean(1.2)),
                vec3(x + 0.62, 1.9, lean(1.9)),
                vec3(x - 0.62, 1.9, lean(1.9)),
            ],
            [vec2(u0, v1), vec2(u1, v1), vec2(u1, v0), vec2(u0, v0)],
            WHITE,
        );
        let n_warp = if detailed { 16 } else { 8 };
        for k in 0..n_warp {
            let wx = x - 0.6 + 1.2 * k as f32 / (n_warp - 1) as f32;
            let foot = vec3(wx, 0.5 + 0.05 * (k % 2) as f32, lean(0.5) + 0.02 * (k % 2) as f32);
            bar(&mut paint, vec3(wx, 1.2, lean(1.2)), foot, 0.012, 0.004, rgb(226, 214, 186));
            if k % 2 == 0 {
                ball(&mut stone, foot - Vec3::Y * 0.04, 0.045, 0.8, 6, rgb(150, 146, 138));
            }
        }
    }
    // Chests, a lyre and a stack of hides by the high seat's end.
    chest(&mut wood, &mut iron, vec3(POSTS[3] + 0.75, SET_H, -HZ + 0.3), Vec3::Z, 0.9);
    if medium {
        chest(&mut wood, &mut iron, vec3(4.95, SET_H, HZ - 0.3), -Vec3::Z, 0.8);
        lyre(&mut wood, &mut paint, vec3(POSTS[3] + 1.6, SET_H, -HZ + 0.16));
        for k in 0..4 {
            let c =
                [rgb(150, 124, 96), rgb(226, 216, 196), rgb(110, 90, 72), rgb(180, 160, 130)][k];
            boxy(
                &mut wood,
                vec3(4.95, SET_H + 0.03 + k as f32 * 0.055, -HZ + 0.4),
                vec3(0.8 - k as f32 * 0.04, 0.055, 0.55),
                c,
            );
        }
        // Spears leaning in the corners.
        for (x, z, lean) in [(-5.3f32, -2.7f32, 0.25f32), (-5.36, -2.95, 0.2), (5.3, 3.35, -0.2)] {
            let (a, b) = (vec3(x, SET_H, z), vec3(x - lean.signum() * 0.1, 2.3, z - lean));
            tube(&mut wood, a, b, 0.016, 6, PINE);
            taper(
                &mut iron,
                b,
                b + (b - a).normalize() * 0.32,
                (0.07, 0.014),
                (0.004, 0.006),
                Vec3::X,
                rgb(150, 150, 156),
            );
        }
    }

    // A bear's hide on the flagstones before the high seat.
    if medium {
        let c = vec3(3.42, 0.012, 0.0);
        let n = 24;
        let first = cloth.len() as u16;
        let uv = |d: Vec2| {
            (vec2(FUR[0], FUR[1]) + (d * 0.36 + vec2(0.5, 0.5)) * vec2(FUR[2], FUR[3])) / 512.0
        };
        cloth.push(c, uv(Vec2::ZERO), Vec3::Y, rgb(170, 130, 96));
        for k in 0..=n {
            let a = k as f32 / n as f32 * TAU;
            // Four legs, a head and a stub of a tail on an oval.
            let legs = (2.0 * a).sin().abs().powi(4) * 0.5;
            let head =
                (-(a * a) / 0.05).exp() * 0.3 + (-((a - TAU) * (a - TAU)) / 0.05).exp() * 0.3;
            let r = 0.62 + legs + head + (-((a - PI) * (a - PI)) / 0.02).exp() * 0.12;
            let d = vec2(a.sin() * 0.76, a.cos() * 0.94) * r;
            cloth.push(c + vec3(d.x, 0.0, d.y), uv(d), Vec3::Y, rgb(134, 100, 74));
        }
        for k in 0..n as u16 {
            cloth.indices.extend_from_slice(&[first, first + k + 2, first + k + 1]);
        }
    }

    // The fire baskets: iron cages on three legs, logs burning in them.
    let mut logs = MeshBuilder::default();
    for (x, z) in FIRES {
        let at = vec3(x, 0.0, z);
        let n = if detailed { 16 } else { 8 };
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU + 0.5;
            let d = vec3(a.cos(), 0.0, a.sin());
            bar(&mut iron, at + d * 0.34, at + d * 0.16 + Vec3::Y * 0.78, 0.03, 0.03, IRON);
        }
        for (y, r, w) in [(0.4f32, 0.24f32, 0.025f32), (0.77, 0.195, 0.035), (1.04, 0.305, 0.04)] {
            iron.lathe(
                at + Vec3::Y * y,
                &[(0.0, r), (w, r), (w, r - 0.012), (0.0, r - 0.012), (0.0, r)],
                n,
                IRON,
            );
        }
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            bar(
                &mut iron,
                at + d * 0.19 + Vec3::Y * 0.78,
                at + d * 0.3 + Vec3::Y * 1.06,
                0.022,
                0.01,
                IRON,
            );
        }
        iron.disc(at + Vec3::Y * 0.79, 0.19, n, rgb(30, 22, 18));
        fire(&mut logs, &mut flames, at + Vec3::Y * 0.8, Vec3::X, 0.46);
        fire(&mut logs, &mut flames, at + Vec3::Y * 0.84, Vec3::Z, 0.4);
        flame(&mut flames, at + Vec3::Y * 0.92, 0.1, 0.5);
        halos.push((at + Vec3::Y * 1.15, 0.6, Color::new(1.0, 0.52, 0.18, 0.5)));
    }

    bake.add(kit, stave, staves_tex);
    bake.add(kit, timber, boards_tex);
    bake.shiny(kit, wood, None, SATIN);
    bake.add(kit, carved, knot_tex);
    bake.add(kit, weaving, weave_tex);
    bake.shiny(kit, iron, None, (0.5, 30.0, 0.1));
    bake.add(kit, paint, None);
    bake.add(kit, painted, shields_tex);
    bake.add(kit, cloth, cloths_tex);
    bake.add(kit, stone, None);
    bake.add(kit, logs, None);
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);
    kit.add(flames, None, Surface::UNLIT, Layer::Solid);

    // Pools of light on the floor: the fires' glow, the dusk at the door.
    if medium {
        let mut pools = MeshBuilder::default();
        let mut pool = |c: Vec3, rx: f32, rz: f32, color: Color| {
            pools.quad(
                [
                    c + vec3(-rx, 0.0, rz),
                    c + vec3(rx, 0.0, rz),
                    c + vec3(rx, 0.0, -rz),
                    c + vec3(-rx, 0.0, -rz),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        };
        for (x, z) in FIRES {
            pool(vec3(x, 0.006, z * 0.86), 1.0, 0.95, Color::new(1.0, 0.5, 0.18, 0.2));
        }
        pool(vec3(-HX + 1.5, 0.007, 0.0), 1.7, 1.5, Color::new(0.42, 0.6, 1.0, 0.24));
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// A flame: a teardrop of fire with a bright heart.
fn flame(mb: &mut MeshBuilder, at: Vec3, r: f32, h: f32) {
    let from = mb.indices.len();
    mb.lathe(
        at,
        &[(0.0, r * 0.5), (h * 0.2, r), (h * 0.55, r * 0.6), (h, 0.0)],
        8,
        rgb(255, 150, 40),
    );
    mb.lathe(
        at + Vec3::Y * h * 0.05,
        &[(0.0, r * 0.3), (h * 0.2, r * 0.55), (h * 0.6, 0.0)],
        6,
        rgb(255, 226, 130),
    );
    let fire = if h > 0.15 { Fire::torch(at, h * 1.3, r * 1.9) } else { Fire::candle(at) };
    mb.burns(from, fire);
}

/// An axe's head on a haft that runs along `along` at `at`, its edge
/// turned to `side` (-1, 1) across the wall.
fn axe_head(iron: &mut MeshBuilder, at: Vec3, along: Vec3, side: f32) {
    let out = along.cross(Vec3::X).normalize_or_zero() * side;
    let steel = rgb(150, 150, 156);
    taper(iron, at, at + out * 0.2, (0.03, 0.09), (0.008, 0.22), along, steel);
    taper(iron, at - out * 0.04, at, (0.035, 0.07), (0.03, 0.09), along, shade(steel, 0.7));
}

/// A lyre leaning against the wall at `at`: a long sound box, two arms, a
/// yoke, six strings.
fn lyre(wood: &mut MeshBuilder, paint: &mut MeshBuilder, at: Vec3) {
    let p = |x: f32, y: f32| at + vec3(x, y, 0.1 - y * 0.1);
    let maple = rgb(170, 120, 66);
    taper(wood, p(0.0, 0.0), p(0.0, 0.42), (0.2, 0.05), (0.24, 0.05), Vec3::Z, maple);
    for sx in [-1.0f32, 1.0] {
        taper(
            wood,
            p(sx * 0.095, 0.42),
            p(sx * 0.1, 0.72),
            (0.045, 0.045),
            (0.04, 0.04),
            Vec3::Z,
            maple,
        );
    }
    taper(
        wood,
        p(-0.13, 0.72),
        p(0.13, 0.72),
        (0.05, 0.045),
        (0.05, 0.045),
        Vec3::Y,
        shade(maple, 0.85),
    );
    for k in 0..6 {
        let t = (k as f32 - 2.5) / 2.5;
        let (a, b) = (p(t * 0.05, 0.1) + Vec3::Z * 0.035, p(t * 0.07, 0.72) + Vec3::Z * 0.03);
        bar(paint, a, b, 0.004, 0.004, HORN);
    }
    boxy(paint, p(0.0, 0.1) + Vec3::Z * 0.035, vec3(0.13, 0.012, 0.012), DARK_OAK);
}

/// The feasting table on its trestles along the far wall: a roast,
/// loaves, bowls, drinking horns on their stands, a jug, two oil lamps.
fn feast(
    timber: &mut MeshBuilder,
    wood: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    paint: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    halos: &mut Vec<(Vec3, f32, Color)>,
    quality: Quality,
) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 14 } else { 8 };
    let (cx, cz, half) = (-0.2f32, 3.0f32, 1.75f32);
    let top = SET_H + 0.76;
    timber.cuboid(
        vec3(cx, top - 0.03, cz),
        vec3(2.0 * half, 0.06, 0.72),
        0.0,
        shade(PINE, 1.2),
        1.0 / 0.7,
    );
    for dx in [-1.0f32, 0.0, 1.0] {
        let x = cx + dx * (half - 0.3);
        for s in [-1.0f32, 1.0] {
            bar(
                wood,
                vec3(x, SET_H, cz + s * 0.32),
                vec3(x, top - 0.06, cz + s * 0.12),
                0.08,
                0.06,
                OAK,
            );
        }
        bar(
            wood,
            vec3(x, SET_H + 0.3, cz - 0.24),
            vec3(x, SET_H + 0.3, cz + 0.24),
            0.05,
            0.05,
            OAK,
        );
    }
    bar(
        wood,
        vec3(cx - half + 0.3, SET_H + 0.3, cz),
        vec3(cx + half - 0.3, SET_H + 0.3, cz),
        0.06,
        0.05,
        OAK,
    );
    let on = |x: f32, z: f32| vec3(cx + x, top, cz + z);
    // The roast on its board, a knife beside it.
    boxy(wood, on(0.0, 0.0) + Vec3::Y * 0.012, vec3(0.62, 0.024, 0.4), shade(OAK, 1.2));
    ball(paint, on(0.0, 0.0) + Vec3::Y * 0.12, 0.17, 0.62, segs, rgb(150, 76, 36));
    ball(paint, on(0.2, 0.02) + Vec3::Y * 0.1, 0.1, 0.7, segs, rgb(164, 88, 40));
    tube(paint, on(0.26, 0.03) + Vec3::Y * 0.11, on(0.4, 0.06) + Vec3::Y * 0.15, 0.014, 6, HORN);
    ball(paint, on(0.41, 0.062) + Vec3::Y * 0.153, 0.024, 1.0, 6, HORN);
    if medium {
        taper(
            iron,
            on(-0.2, -0.15) + Vec3::Y * 0.03,
            on(-0.02, -0.17) + Vec3::Y * 0.03,
            (0.03, 0.004),
            (0.006, 0.003),
            Vec3::Y,
            rgb(170, 170, 176),
        );
        tube(
            wood,
            on(-0.3, -0.14) + Vec3::Y * 0.03,
            on(-0.2, -0.15) + Vec3::Y * 0.03,
            0.012,
            5,
            DARK_OAK,
        );
    }
    // Loaves, bowls (one of apples), a jug.
    for (x, z, r) in [(-0.62f32, 0.1f32, 0.12f32), (-0.84, -0.08, 0.1), (0.7, 0.14, 0.115)] {
        ball(paint, on(x, z) + Vec3::Y * r * 0.5, r, 0.5, segs, rgb(190, 136, 70));
    }
    let bowl =
        [(0.0, 0.035), (0.012, 0.06), (0.05, 0.095), (0.062, 0.1), (0.056, 0.088), (0.02, 0.05)];
    let bowls: &[(f32, f32)] = if medium {
        &[(-1.2, 0.05), (-1.42, -0.18), (0.98, -0.1), (1.3, 0.12), (0.5, -0.2), (-0.5, -0.22)]
    } else {
        &[(-1.2, 0.05), (0.98, -0.1)]
    };
    for (k, &(x, z)) in bowls.iter().enumerate() {
        wood.lathe(on(x, z), &bowl, segs, [PINE, shade(OAK, 1.2)][k % 2]);
        if k == 0 && medium {
            for (dx, dz, c) in [
                (0.0f32, 0.0f32, rgb(180, 40, 30)),
                (0.045, 0.02, rgb(200, 150, 40)),
                (-0.03, 0.04, rgb(170, 50, 30)),
                (-0.02, -0.045, rgb(150, 170, 50)),
            ] {
                ball(paint, on(x + dx, z + dz) + Vec3::Y * 0.07, 0.032, 0.9, 6, c);
            }
        }
    }
    wood.lathe(
        on(1.52, -0.05),
        &[(0.0, 0.07), (0.03, 0.1), (0.12, 0.11), (0.2, 0.07), (0.26, 0.06), (0.28, 0.075)],
        segs,
        rgb(150, 100, 60),
    );
    // Drinking horns on little iron stands.
    let horns: &[(f32, f32, f32)] = if medium {
        &[(-1.0, -0.2, 1.0), (-0.36, 0.16, -1.0), (0.42, 0.2, 1.0), (1.16, -0.2, -1.0)]
    } else {
        &[]
    };
    for &(x, z, s) in horns {
        let base = on(x, z);
        for d in [-0.05f32, 0.05] {
            tube(
                iron,
                base + vec3(s * d, 0.0, -0.04),
                base + vec3(s * d, 0.1, 0.0),
                0.005,
                4,
                IRON,
            );
            tube(iron, base + vec3(s * d, 0.0, 0.04), base + vec3(s * d, 0.1, 0.0), 0.005, 4, IRON);
        }
        // The horn: a curve of narrowing pieces, a bronze rim at its mouth.
        let n = 5;
        let pt = |k: u32| {
            let t = k as f32 / n as f32;
            (
                base + vec3(s * (0.13 - 0.3 * t), 0.2 - 0.22 * t + 0.16 * t * t, 0.0),
                0.036 * (1.0 - t) + 0.004,
            )
        };
        for k in 0..n {
            let ((a, ra), (b, rb)) = (pt(k), pt(k + 1));
            taper(
                paint,
                a,
                b,
                (ra * 2.0, ra * 2.0),
                (rb * 2.0, rb * 2.0),
                Vec3::Y,
                if k < 3 { HORN } else { rgb(90, 70, 50) },
            );
        }
        let (m, r) = pt(0);
        taper(
            iron,
            m + vec3(s * 0.012, 0.01, 0.0),
            m,
            (r * 2.2, r * 2.2),
            (r * 2.2, r * 2.2),
            Vec3::Y,
            BRONZE,
        );
    }
    // Two soapstone lamps, a flame in each.
    for x in [-1.62f32, 0.26] {
        let at = on(x, 0.2);
        paint.lathe(
            at,
            &[(0.0, 0.03), (0.02, 0.05), (0.05, 0.062), (0.05, 0.05), (0.03, 0.04)],
            segs,
            rgb(110, 108, 104),
        );
        flame(flames, at + Vec3::Y * 0.045, 0.02, 0.085);
        halos.push((at + Vec3::Y * 0.09, 0.16, Color::new(1.0, 0.66, 0.3, 0.45)));
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: a carved beam like a ship's keel, a dragon's
/// head at each end, hung by chains from the tie beam; under it three
/// hammered iron hoods, an oil flame in a bowl below each.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality != Quality::Low { 28 } else { 16 };
    let grow = reach - 0.45;
    let half = 0.74 + grow;
    let beam_y = LAMP_Y + 0.5;
    let mut woodwork = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let oak = rgb(172, 112, 60);
    let iron = rgb(34, 31, 29);
    // The beam, rising a little to each end.
    let curve = |x: f32| vec3(x, beam_y + 0.1 * (x / half) * (x / half), 0.0);
    let n = 6;
    for k in 0..n {
        let (a, b) = (
            -half + 2.0 * half * k as f32 / n as f32,
            -half + 2.0 * half * (k + 1) as f32 / n as f32,
        );
        taper(&mut woodwork, curve(a), curve(b), (0.1, 0.13), (0.1, 0.13), Vec3::Y, oak);
    }
    for sx in [-1.0f32, 1.0] {
        dragon_head(
            &mut woodwork,
            &mut paint,
            curve(sx * half) - Vec3::X * sx * 0.02,
            vec3(sx, 0.45, 0.0),
            0.72,
            oak,
            true,
        );
        // The chains up to the tie beam.
        let from = curve(sx * half * 0.72) + Vec3::Y * 0.06;
        let to = vec3(sx * 0.06, TIE - 0.11, 0.0);
        tube(&mut metal, from, to, 0.007, 5, iron);
        boxy(&mut metal, from - Vec3::Y * 0.06, vec3(0.035, 0.15, 0.12), iron);
    }
    let hood = [
        (0.0, 0.19),
        (0.012, 0.192),
        (0.05, 0.14),
        (0.1, 0.085),
        (0.15, 0.045),
        (0.18, 0.03),
        (0.2, 0.012),
    ];
    for x in lamp_xs(reach) {
        let rim = vec3(x, LAMP_Y + 0.07, 0.0);
        metal.lathe(rim, &hood, segs, iron);
        tube(&mut metal, rim + Vec3::Y * 0.2, curve(x), 0.008, 5, iron);
        // The firelit inside of the hood.
        glow.frustum_at(rim, 0.004, 0.184, 0.1, 0.085, segs, rgb(255, 196, 110));
        glow.disc(rim + Vec3::Y * 0.1, 0.085, segs, rgb(255, 170, 80));
        // The bowl under it on three rods, and its flame.
        let bowl = vec3(x, LAMP_Y - 0.012, 0.0);
        metal.lathe(
            bowl,
            &[(0.0, 0.02), (0.012, 0.045), (0.035, 0.066), (0.04, 0.062), (0.022, 0.04)],
            12,
            iron,
        );
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU + 0.4;
            let d = vec3(a.cos(), 0.0, a.sin());
            tube(
                &mut metal,
                bowl + d * 0.062 + Vec3::Y * 0.035,
                rim + d * 0.15 + Vec3::Y * 0.04,
                0.004,
                4,
                iron,
            );
        }
        flame(&mut glow, bowl + Vec3::Y * 0.03, 0.026, 0.1);
        if quality >= Quality::Medium {
            // A ring of rivets round the hood's rim.
            for k in 0..12 {
                let a = k as f32 / 12.0 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                ball(&mut metal, rim + d * 0.186 + Vec3::Y * 0.016, 0.007, 1.0, 4, rgb(70, 64, 58));
            }
        }
    }
    kit.add(woodwork, None, Surface::lit(0.3, 24.0, 0.1, 0.15), Layer::Lamp);
    kit.add(paint, None, Surface::lit(0.3, 24.0, 0.1, 0.1), Layer::Lamp);
    kit.add(metal, None, Surface::lit(0.5, 30.0, 0.1, 0.15), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Upright split logs set side by side: eight across 1.6 m. Tileable.
fn staves() -> Pixels {
    image(512, |u, v| {
        let k = (u * 8.0).floor();
        let fx = (u * 8.0).fract();
        // Each log is a little rounded and has its own tone and grain.
        let round = (fx * PI).sin().powf(0.45);
        let tone = 0.72 + 0.28 * hash(k as i32, 0, 211);
        let warp = fbm(v * 3.0, k * 7.3, 3, 213, 2) * 0.6;
        let grain = fbm((fx + warp) * 14.0 + k * 31.0, v * 2.0, 2, 217, 4);
        let fine = noise((fx + warp) * 90.0 + k * 5.0, v * 8.0, 8, 219) - 0.5;
        // Knots, a few.
        let (kx, ky) = (0.3 + 0.4 * hash(k as i32, 1, 223), hash(k as i32, 2, 223));
        let (dx, dy) = ((fx - kx) * 3.0, (v - ky + 0.5).rem_euclid(1.0) - 0.5);
        let knot = smooth(0.06, 0.0, (dx * dx + dy * dy * 6.0).sqrt() * 0.4);
        let base = mix([0.36, 0.22, 0.12], [0.74, 0.5, 0.29], grain * 0.8 + 0.1);
        let c = base
            .map(|x| x * tone * (0.42 + 0.58 * round) * (1.0 + fine * 0.2) * (1.0 - 0.6 * knot));
        // A long crack down some.
        let crack = (fx - 0.5 - 0.06 * (v * TAU * 2.0 + k).sin()).abs();
        let split =
            if hash(k as i32, 3, 227) > 0.5 { smooth(0.012, 0.0, crack) * 0.6 } else { 0.0 };
        to8(c.map(|x| x * (1.0 - split)))
    })
}

/// Hewn boards with the marks of the adze, the grain along `u`, four
/// boards up the tile. Tileable.
fn boards() -> Pixels {
    image(512, |u, v| {
        let k = (v * 4.0).floor();
        let fy = (v * 4.0).fract();
        let tone = 0.78 + 0.22 * hash(k as i32, 0, 231);
        let shift = hash(k as i32, 1, 231) * 7.0;
        let grain = fbm(u * 4.0 + shift, (fy + k) * 9.0, 4, 233, 4);
        let fine = noise(u * 16.0 + shift, v * 180.0, 16, 237) - 0.5;
        // Scallops where the adze bit.
        let adze = ((u * 16.0 + shift * 3.0 + 0.3 * (fy * 5.0).sin()).fract() - 0.5).abs();
        let bite = 1.0 - 0.08 * smooth(0.36, 0.5, adze);
        let base = mix([0.3, 0.19, 0.11], [0.6, 0.42, 0.25], grain);
        let gap = smooth(0.035, 0.008, fy.min(1.0 - fy));
        let edge = 1.0 - 0.2 * smooth(0.12, 0.02, fy.min(1.0 - fy));
        let c = base.map(|x| x * tone * bite * edge * (1.0 + fine * 0.16));
        to8(mix(c, [0.05, 0.035, 0.025], gap))
    })
}

/// Two weaves in one texture, each tileable along `u` only: the upper
/// half is wattle (hazel rods woven round stakes and daubed), the lower
/// half thatch seen from below (bundles of reed on laths).
fn weave() -> Pixels {
    image(512, |u, v| {
        if v < 0.5 {
            let y = v / 0.5;
            // Rods over and under the stakes, 22 courses, 6 stakes.
            let row = (y * 22.0).floor();
            let fy = (y * 22.0).fract();
            let phase = u * 6.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
            let wave = (phase * TAU).cos();
            let round = (fy * PI).sin().powf(0.6);
            let tone = 0.75 + 0.25 * hash(row as i32, (phase.floor() as i32).rem_euclid(6), 241);
            let streak = noise(u * 60.0, y * 22.0, 60, 243) - 0.5;
            let rod = mix([0.3, 0.2, 0.12], [0.62, 0.47, 0.3], 0.5 + 0.5 * wave);
            let mut c = rod.map(|x| x * tone * (0.3 + 0.7 * round) * (1.0 + streak * 0.2));
            // The stake shows where the rod passes behind it.
            let stake = ((phase + 0.5).fract() - 0.5).abs();
            if stake < 0.07 && wave < -0.4 {
                c = [0.34, 0.24, 0.15].map(|x| x * (1.0 - stake * 6.0) * (0.8 + streak * 0.3));
            }
            // Daub in patches.
            let daub = smooth(0.6, 0.72, fbm(u * 5.0, y * 3.0, 5, 245, 3));
            to8(mix(c, [0.52, 0.44, 0.33].map(|x| x * (0.9 + streak * 0.2)), daub * 0.75))
        } else {
            let y = (v - 0.5) / 0.5;
            // Reeds running up the slope, tied to four laths.
            let reed = fbm(u * 90.0, y * 2.0, 90, 251, 3);
            let fine = noise(u * 256.0, y * 6.0, 256, 253) - 0.5;
            let bundle = ((u * 16.0).fract() * PI).sin().powf(0.5);
            let c = mix([0.2, 0.15, 0.08], [0.6, 0.48, 0.26], reed);
            let mut c = c.map(|x| x * (0.5 + 0.5 * bundle) * (1.0 + fine * 0.3));
            let lath = ((y * 4.0).fract() - 0.5).abs();
            if lath < 0.07 {
                let k = 0.6 + 0.4 * (1.0 - lath / 0.07);
                c = [0.36 * k, 0.25 * k, 0.15 * k];
            }
            let dirt = fbm(u * 6.0, y * 3.0, 6, 255, 3);
            to8(c.map(|x| x * (0.65 + 0.5 * dirt)))
        }
    })
}

/// Knotwork carved in oak: three bands plaited over and under each other,
/// between two beaded borders. Tileable.
fn knotwork() -> Pixels {
    image(256, |u, v| {
        let grain = fbm(u * 3.0, v * 24.0, 3, 261, 3);
        let ground = mix([0.13, 0.075, 0.045], [0.2, 0.12, 0.07], grain);
        // Borders with a row of beads.
        let edge = u.min(1.0 - u);
        if edge < 0.1 {
            let bead = ((v * 16.0).fract() - 0.5).hypot((edge - 0.05) * 16.0);
            let k = if bead < 0.32 {
                1.25 - bead
            } else if edge > 0.085 || edge < 0.012 {
                0.5
            } else {
                0.72
            };
            return to8(mix([0.36, 0.22, 0.12], [0.62, 0.42, 0.22], grain).map(|x| x * k));
        }
        // Three strands across the panel: sine waves a third of a turn
        // apart, each passing over the next where they cross.
        let x = (u - 0.1) / 0.8;
        let t = v * TAU * 2.0;
        let mut best: Option<(f32, f32, usize)> = None;
        for s in 0..3 {
            let phase = t + s as f32 * TAU / 3.0;
            let centre = 0.5 + 0.36 * phase.sin();
            let d = (x - centre).abs();
            // Its height where it is: up over one crossing, down under the next.
            let height = (phase * 1.5 + s as f32 * PI).cos();
            if d < 0.1 && best.is_none_or(|b| height > b.1) {
                best = Some((d, height, s));
            }
        }
        match best {
            Some((d, height, s)) => {
                let round = (1.0 - (d / 0.1) * (d / 0.1)).sqrt();
                let line = if (d - 0.045).abs() < 0.012 { 0.72 } else { 1.0 };
                let tone = [[0.66, 0.44, 0.22], [0.6, 0.36, 0.18], [0.7, 0.5, 0.26]][s];
                to8(tone.map(|c| {
                    c * (0.45 + 0.55 * round) * line * (0.86 + 0.14 * height) * (0.85 + 0.3 * grain)
                }))
            }
            None => to8(ground),
        }
    })
}

/// Flagstones of slate fitted together, earth in the joints. Tileable
/// (2.6 m).
fn flags() -> Pixels {
    image(512, |u, v| {
        const N: i32 = 5;
        let (x, y) = (u * N as f32, v * N as f32);
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        // The two nearest of the stones' middles, one a cell.
        let mut near = [(9.0f32, 0i32, 0i32), (9.0, 0, 0)];
        for j in -1..=1 {
            for i in -1..=1 {
                let (gx, gy) = ((cx + i).rem_euclid(N), (cy + j).rem_euclid(N));
                let px = (cx + i) as f32 + 0.2 + 0.6 * hash(gx, gy, 271);
                let py = (cy + j) as f32 + 0.2 + 0.6 * hash(gx, gy, 273);
                // (Squarer than round: stones that were split, not found.)
                let d = (px - x).abs().max((py - y).abs()) * 0.7 + (px - x).hypot(py - y) * 0.3;
                if d < near[0].0 {
                    near[1] = near[0];
                    near[0] = (d, gx, gy);
                } else if d < near[1].0 {
                    near[1] = (d, gx, gy);
                }
            }
        }
        let edge = near[1].0 - near[0].0;
        let (gx, gy) = (near[0].1, near[0].2);
        let tone = 0.74 + 0.26 * hash(gx, gy, 277);
        let hue = hash(gx, gy, 279);
        let base = mix([0.4, 0.38, 0.36], [0.46, 0.39, 0.31], hue);
        let cloud = fbm(u * 10.0, v * 10.0, 10, 281, 4);
        let layer = noise(u * 40.0 + cloud * 6.0, v * 40.0, 40, 283) - 0.5;
        let grit = noise(u * 160.0, v * 160.0, 160, 285) - 0.5;
        let c = base.map(|k| k * tone * (0.78 + 0.36 * cloud + layer * 0.12 + grit * 0.08));
        let worn = 0.86 + 0.14 * smooth(0.0, 0.16, edge);
        let earth = [0.13, 0.095, 0.065].map(|k| k * (0.8 + grit * 0.5));
        to8(mix(c.map(|k| k * worn), earth, smooth(0.04, 0.014, edge)))
    })
}

/// Nine painted shields, three by three: boards under the paint, a rim of
/// hide, each its own pattern.
fn shields() -> Pixels {
    image(512, |u, v| {
        let (cx, cy) = ((u * 3.0).floor(), (v * 3.0).floor());
        let (x, y) = ((u * 3.0).fract() * 2.0 - 1.0, (v * 3.0).fract() * 2.0 - 1.0);
        let k = (cy * 3.0 + cx) as usize;
        let (r, a) = (x.hypot(y), y.atan2(x));
        let red = [0.6, 0.1, 0.07];
        let cream = [0.88, 0.8, 0.6];
        let blue = [0.1, 0.2, 0.42];
        let black = [0.07, 0.06, 0.06];
        let ochre = [0.82, 0.58, 0.16];
        let green = [0.12, 0.34, 0.2];
        let turn = a / TAU + 0.5;
        let c = match k {
            // Quarters.
            0 => {
                if (x > 0.0) == (y > 0.0) {
                    red
                } else {
                    cream
                }
            }
            // A whirl of six arms.
            1 => {
                if ((turn + r * 0.45) * 6.0).fract() < 0.5 {
                    blue
                } else {
                    cream
                }
            }
            // Rings.
            2 => {
                if ((r * 3.4).floor() as i32) % 2 == 0 {
                    ochre
                } else {
                    black
                }
            }
            // A wheel: a cross in a ring.
            3 => {
                if (r - 0.62).abs() < 0.08 || ((x.abs() < 0.09 || y.abs() < 0.09) && r < 0.62) {
                    cream
                } else {
                    green
                }
            }
            // Eight rays.
            4 => {
                if (turn * 8.0).fract() < 0.5 {
                    red
                } else {
                    black
                }
            }
            // Halves, a row of dots down each.
            5 => {
                let dot =
                    (x.abs() - 0.45).hypot((y * 2.5 + 0.5).fract() - 0.5) < 0.16 && y.abs() < 0.7;
                if (x > 0.0) != dot { blue } else { ochre }
            }
            // Chevrons.
            6 => {
                if ((y + x.abs() * 0.8) * 3.0 + 9.0).fract() < 0.5 {
                    cream
                } else {
                    red
                }
            }
            // Two arms winding round each other.
            7 => {
                if ((turn + r * 0.8) * 2.0).fract() < 0.5 {
                    black
                } else {
                    ochre
                }
            }
            // A wavy ring on a plain field.
            _ => {
                if (r - 0.6 - 0.07 * (a * 9.0).sin()).abs() < 0.06 {
                    cream
                } else {
                    blue
                }
            }
        };
        // The boards under the paint, wear, the rim and its nails.
        let board = ((x * 3.5).fract().abs() - 0.5).abs();
        let wear = fbm(u * 48.0, v * 48.0, 48, 291, 3);
        let mut c = c.map(|q| q * (0.74 + 0.36 * wear) * (1.0 - 0.3 * smooth(0.47, 0.5, board)));
        if r > 0.88 {
            c = [0.3, 0.2, 0.12].map(|q| q * (0.7 + 0.5 * wear));
            if ((turn * 16.0).fract() - 0.5).hypot((r - 0.94) * 6.0) < 0.14 {
                c = [0.62, 0.6, 0.56];
            }
        }
        to8(c)
    })
}

/// The parts of the cloths' texture, in its pixels: (x, y, width, height).
const HANGING: [f32; 4] = [0.0, 0.0, 512.0, 186.0];
const BANNER: [f32; 4] = [2.0, 192.0, 144.0, 214.0];
const BLANKET: [f32; 4] = [152.0, 192.0, 176.0, 176.0];
const FUR: [f32; 4] = [334.0, 192.0, 176.0, 176.0];

/// The woven things in one texture: the hanging behind the high seat, a
/// standard, a striped blanket and a fur.
fn cloths() -> Pixels {
    image(512, |u, v| {
        let (x, y) = (u * 512.0, v * 512.0);
        let within = |r: [f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        let local = |r: [f32; 4]| ((x - r[0]) / r[2], (y - r[1]) / r[3]);
        let thread = 0.86 + 0.14 * noise(x * 0.9, y * 0.9, 512, 301);
        let red = [0.58, 0.12, 0.09];
        let cream = [0.88, 0.8, 0.62];
        let blue = [0.11, 0.2, 0.4];
        let ochre = [0.8, 0.56, 0.18];
        let dark = [0.1, 0.08, 0.08];
        if within(HANGING) {
            let (px, py) = local(HANGING);
            // Woven: everything in little squares.
            let (ix, iy) = ((px * 172.0).floor(), (py * 62.0).floor());
            let (gx, gy) = (ix / 172.0, iy / 62.0);
            let mut c = red;
            // Borders of steps, top and bottom.
            let edge = gy.min(1.0 - gy);
            if edge < 0.2 {
                let step = ((ix as i32) / 3 + (iy as i32) / 2) % 4;
                c = [blue, cream, ochre, cream][step as usize % 4];
                if edge < 0.035 || (edge > 0.165) {
                    c = dark;
                }
            } else {
                // Ships under sail on a line of waves, a wheel between each.
                let cell = (gx * 5.0).floor();
                let fx = (gx * 5.0).fract() - 0.5;
                let fy = (gy - 0.2) / 0.6;
                let wave = 0.86 + 0.03 * ((gx * 60.0).floor() * 0.9).sin();
                if fy > wave {
                    c = blue;
                } else if cell as i32 % 2 == 0 {
                    let hull = fy > 0.66 + 1.1 * fx * fx && fy < 0.82 && fx.abs() < 0.34;
                    let prow = (fx.abs() - 0.34).abs() < 0.035 && fy > 0.5 && fy < 0.8;
                    let mast = fx.abs() < 0.015 && fy > 0.12 && fy < 0.7;
                    let sail = fx.abs() < 0.24 && fy > 0.18 && fy < 0.56;
                    if sail {
                        c = if ((fx + 0.24) * 12.0).floor() as i32 % 2 == 0 {
                            cream
                        } else {
                            ochre
                        };
                    }
                    if hull || prow || mast {
                        c = dark;
                    }
                    if hull && fy < 0.72 && ((fx + 0.34) * 16.0).fract() < 0.5 {
                        c = cream;
                    }
                } else {
                    let (dx, dy) = (fx * 1.1, (fy - 0.45) * 0.9);
                    let r = dx.hypot(dy);
                    let spoke = ((dy.atan2(dx) / TAU * 8.0).fract() - 0.5).abs() > 0.3;
                    if (r - 0.26).abs() < 0.05 || (r < 0.26 && spoke) || r < 0.07 {
                        c = ochre;
                    }
                }
            }
            return to8(c.map(|k| k * thread));
        }
        if within(BANNER) {
            let (px, py) = local(BANNER);
            let edge = px.min(1.0 - px).min((py.min(1.0 - py)) * 1.48);
            let mut c = if edge < 0.07 { ochre } else { red };
            // Three rings linked in a knot.
            let (dx, dy) = (px - 0.5, (py - 0.45) * 1.48);
            for k in 0..3 {
                let a = k as f32 / 3.0 * TAU - PI / 2.0;
                let d = (dx - 0.13 * a.cos()).hypot(dy - 0.13 * a.sin());
                if (d - 0.2).abs() < 0.03 {
                    c = cream;
                }
            }
            // A zigzag along the foot.
            let zig = ((px * 6.0).fract() - 0.5).abs() * 0.1;
            if py > 0.86 + zig && py < 0.9 + zig {
                c = cream;
            }
            return to8(c.map(|k| k * thread));
        }
        if within(BLANKET) {
            let (px, py) = local(BLANKET);
            // Broad stripes, a row of lozenges down the middle one.
            let band = (px * 7.0).floor() as i32;
            let mut c = [red, cream, blue, cream, ochre, cream, red][band.rem_euclid(7) as usize];
            let fx = (px * 7.0).fract() - 0.5;
            if band == 2 || band == 4 {
                let fy = (py * 10.0).fract() - 0.5;
                if fx.abs() + fy.abs() < 0.3 {
                    c = cream;
                }
            }
            let twill = if ((x + y) as i32) % 3 == 0 { 0.88 } else { 1.0 };
            return to8(c.map(|k| k * thread * twill));
        }
        if within(FUR) {
            let (px, py) = local(FUR);
            // Long hairs lying one way, thick and thin.
            let lie = fbm(px * 6.0, py * 3.0, 6, 311, 3);
            let hair = noise(px * 70.0 + lie * 8.0, py * 9.0, 70, 313);
            let tuft = fbm(px * 14.0, py * 10.0, 14, 315, 3);
            let k = 0.5 + 0.38 * hair + 0.3 * (tuft - 0.5);
            return to8([0.9 * k, 0.86 * k, 0.8 * k]);
        }
        [70, 30, 24]
    })
}

/// The fjord at dusk through the great door: the last light behind the
/// mountains, the northern lights over them, still water, a longship
/// under a striped sail drawn up on the shore.
fn fjord() -> Pixels {
    const HORIZON: f32 = 0.64;
    // How high the ridge of mountain layer `l` stands at `u` (0..1 of the
    // picture's height above the horizon): the fjord opens in the middle.
    let ridge = |l: usize, u: f32| {
        let open = [0.02f32, 0.05, 0.1, 0.17][l];
        let away = (u - 0.5 + [0.012f32, -0.008, 0.008, -0.012][l]).abs() * 2.3;
        let rise = smooth(open, open + [0.3, 0.3, 0.32, 0.36][l], away);
        let rough = fbm(u * [5.0, 7.0, 9.0, 12.0][l], l as f32 * 3.1, 64, 321 + l as u32, 5);
        let jag = fbm(u * 40.0, l as f32 * 1.7, 256, 331, 3) - 0.5;
        ([0.1f32, 0.17, 0.27, 0.42][l] * rise * (0.45 + 0.9 * rough) + 0.012 * jag * rise).max(0.0)
    };
    // The sky at (`u`, `v`): `v` 0 at the top.
    let sky = |u: f32, v: f32| {
        let t = (v / HORIZON).clamp(0.0, 1.0);
        let mut c = mix([0.03, 0.05, 0.16], [0.12, 0.26, 0.46], smooth(0.0, 0.7, t));
        c = mix(
            c,
            [0.95, 0.6, 0.42],
            smooth(0.55, 1.0, t) * (1.0 - 1.4 * (u - 0.5).abs()).clamp(0.25, 1.0),
        );
        c = mix(c, [1.0, 0.86, 0.6], smooth(0.86, 1.0, t) * (1.0 - 3.0 * (u - 0.5).abs()).max(0.0));
        // The northern lights: two curtains.
        for (base, amp, f, seed) in [(0.2f32, 0.05f32, 9.0f32, 341u32), (0.4, 0.035, 17.0, 343)] {
            let line = base + amp * (u * f + seed as f32).sin() + 0.02 * (u * f * 2.7).sin();
            let d = v - line;
            let ray = 0.4 + 0.6 * fbm(u * 60.0, 0.5, 64, seed, 3);
            let glow = if d < 0.0 { (-(d * d) / 0.004).exp() } else { (-(d * d) / 0.0004).exp() };
            c = mix(c, [0.3, 0.95, 0.62], (glow * ray * 0.5).min(1.0));
        }
        c
    };
    image_wh(1024, 512, move |u, v| {
        let grain = hash((u * 1024.0) as i32, (v * 512.0) as i32, 351);
        // Above the horizon, or its reflection in the water below it.
        let water = v > HORIZON;
        let ripple =
            if water { 0.0015 * ((v - HORIZON) * 300.0).sin() * (v - HORIZON) * 8.0 } else { 0.0 };
        let (su, sv) = if water { (u + ripple, 2.0 * HORIZON - v) } else { (u, v) };
        let mut c = sky(su, sv);
        if !water && sv < 0.55 && hash((u * 512.0) as i32, (v * 256.0) as i32, 353) > 0.996 {
            c = mix(c, [1.0, 1.0, 0.95], 0.7 * (1.0 - sv / 0.55));
        }
        let up = HORIZON - sv;
        for l in 0..4 {
            let h = ridge(l, su);
            if up < h {
                // Far mountains pale in the haze, near ones dark; snow on
                // the heights.
                let rock = mix([0.3, 0.34, 0.52], [0.035, 0.05, 0.1], l as f32 / 3.0);
                let snowline = [0.03f32, 0.07, 0.13, 0.22][l];
                let streak = fbm(su * 90.0, up * 40.0, 128, 355 + l as u32, 3);
                let snow = smooth(snowline, snowline + 0.06, up + 0.05 * (streak - 0.5))
                    * smooth(0.0, 0.03, h - up + 0.02 * streak);
                let lit = mix([0.5, 0.56, 0.74], [0.32, 0.4, 0.62], l as f32 / 3.0);
                c = mix(rock, lit, snow * 0.9);
                c = c.map(|k| k * (0.85 + 0.3 * streak));
            }
        }
        if water {
            let depth = (v - HORIZON) / (1.0 - HORIZON);
            c = mix(c, [0.03, 0.06, 0.13], 0.25 + 0.35 * depth);
            // The last light lies in a path down the middle.
            let glint = ((v * 420.0).sin() * 0.5 + 0.5)
                * smooth(0.12, 0.0, (u - 0.5).abs())
                * (1.0 - depth);
            c = mix(c, [1.0, 0.8, 0.56], glint * 0.3);
        }
        // The shore: dark shingle, wet at the water's edge.
        let shore = 0.9 + 0.025 * (u * 9.0).sin() + 0.012 * (u * 31.0).sin();
        if v > shore {
            let pebbles = fbm(u * 200.0, v * 100.0, 256, 361, 3);
            let k = 0.5 + 0.8 * pebbles;
            c = mix([0.09 * k, 0.1 * k, 0.13 * k], c, smooth(0.012, 0.0, v - shore) * 0.6);
        }
        // The longship, drawn up with her prow to the right. Its own
        // frame: `x` along her, `y` up from her keel, in picture heights.
        let (x, y) = ((u - 0.548) * 4.4, (0.912 - v) * 2.2);
        let sheer = 0.035 + 0.55 * x * x + 2.4 * x.abs().powi(4);
        let keel = 0.5 * x * x;
        if x.abs() < 0.3 {
            // The mast, the yard, the sail in stripes, the stays.
            let mast = x.abs() < 0.004 && y > 0.03 && y < 0.36;
            let belly = 0.012 * ((y - 0.12) / 0.2 * PI).sin();
            let sail = (x - belly).abs() < 0.115 && y > 0.12 && y < 0.32;
            if sail {
                let stripe = (((x - belly) + 0.115) / 0.23 * 7.0).floor() as i32 % 2 == 0;
                let fold = 0.8 + 0.2 * (((x - belly) * 70.0).sin() * 0.5 + 0.5);
                c = if stripe {
                    [0.6 * fold, 0.13 * fold, 0.1 * fold]
                } else {
                    [0.8 * fold, 0.74 * fold, 0.6 * fold]
                };
            }
            let stay = (y - 0.36 + (x.abs() / 0.26) * 0.3).abs() < 0.0025 && y > sheer;
            if mast || stay || ((y - 0.325).abs() < 0.005 && x.abs() < 0.125) {
                c = [0.06, 0.05, 0.05];
            }
            // The stem and stern posts curling over, a head on the prow.
            let post =
                (x.abs() - 0.262).abs() < 0.009 + 0.02 * (y - 0.1).max(0.0) && y > keel && y < 0.2;
            let head = (x - 0.285).hypot(y - 0.2) < 0.022 || (x + 0.275).hypot(y - 0.2) < 0.016;
            if post || head {
                c = [0.07, 0.05, 0.04];
            }
            // The hull: strakes, a row of shields along the rail.
            if y > keel && y < sheer && x.abs() < 0.27 {
                let strake = ((y - keel) / (sheer - keel) * 5.0).fract();
                let k = if strake < 0.14 { 0.5 } else { 1.0 };
                c = [0.16 * k, 0.1 * k, 0.06 * k];
                let n = (x * 26.0).floor();
                let (dx, dy) = ((x * 26.0).fract() - 0.5, (y - sheer + 0.014) * 26.0);
                if dx.hypot(dy) < 0.4 && x.abs() < 0.23 {
                    c = [
                        [0.6, 0.13, 0.1],
                        [0.8, 0.72, 0.5],
                        [0.12, 0.22, 0.42],
                        [0.76, 0.54, 0.16],
                    ][n.rem_euclid(4.0) as usize];
                    if dx.hypot(dy) < 0.12 {
                        c = [0.5, 0.5, 0.5];
                    }
                }
            }
        }
        to8(c.map(|k| k + (grain - 0.5) * 0.012))
    })
}

// --- The shop's picture ----------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The gable: dark staves, the rafters meeting at the ridge.
    gradient(wall, rgb(40, 24, 14), rgb(86, 54, 30), 6);
    let base = wall.y + wall.h;
    for k in 0..22 {
        let x = wall.x + wall.w * k as f32 / 22.0;
        draw_line(x, wall.y + wall.h * 0.3, x, base, 1.0, rgba(20, 12, 8, 0.55));
    }
    let ridge = vec2(wall.x + wall.w * 0.5, wall.y - wall.h * 0.1);
    for k in 0..=6 {
        let x = wall.x + wall.w * k as f32 / 6.0;
        draw_line(
            x,
            wall.y + wall.h * 0.3,
            ridge.x + (x - ridge.x) * 0.3,
            wall.y,
            2.5,
            rgb(26, 16, 10),
        );
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.27, wall.w, wall.h * 0.06, rgb(30, 18, 11));
    // The great door on the fjord: the dusk, mountains, the water, a
    // longship under a striped sail.
    let door = Rect::new(wall.x + wall.w * 0.1, wall.y + wall.h * 0.4, wall.w * 0.26, wall.h * 0.6);
    draw_rectangle(door.x - 3.0, door.y - 3.0, door.w + 6.0, door.h + 3.0, rgb(150, 100, 52));
    gradient(
        Rect::new(door.x, door.y, door.w, door.h * 0.62),
        rgb(20, 34, 84),
        rgb(244, 160, 110),
        7,
    );
    draw_line(
        door.x + door.w * 0.1,
        door.y + door.h * 0.14,
        door.x + door.w * 0.9,
        door.y + door.h * 0.1,
        1.6,
        rgba(90, 240, 160, 0.55),
    );
    gradient(
        Rect::new(door.x, door.y + door.h * 0.62, door.w, door.h * 0.38),
        rgb(150, 110, 110),
        rgb(14, 24, 50),
        4,
    );
    for (x0, x1, peak, c) in [
        (0.0f32, 0.45f32, 0.2f32, rgb(52, 62, 100)),
        (0.6, 1.0, 0.26, rgb(52, 62, 100)),
        (0.0, 0.3, 0.3, rgb(16, 22, 42)),
        (0.74, 1.0, 0.34, rgb(16, 22, 42)),
    ] {
        let side = if x0 == 0.0 { x0 } else { x1 };
        draw_triangle(
            vec2(door.x + door.w * x0, door.y + door.h * 0.62),
            vec2(door.x + door.w * x1, door.y + door.h * 0.62),
            vec2(door.x + door.w * side, door.y + door.h * peak),
            c,
        );
    }
    let ship = vec2(door.x + door.w * 0.55, door.y + door.h * 0.8);
    draw_rectangle(ship.x - 4.0, ship.y - 9.0, 8.0, 6.5, rgb(214, 196, 150));
    for k in 0..2 {
        draw_rectangle(ship.x - 4.0 + k as f32 * 4.0, ship.y - 9.0, 2.0, 6.5, rgb(160, 34, 26));
    }
    draw_line(ship.x, ship.y - 10.0, ship.x, ship.y, 1.0, rgb(14, 10, 8));
    quad(
        vec2(ship.x - 8.0, ship.y - 3.0),
        vec2(ship.x + 8.0, ship.y - 3.0),
        vec2(ship.x + 5.0, ship.y + 1.0),
        vec2(ship.x - 5.0, ship.y + 1.0),
        rgb(30, 18, 12),
    );
    draw_line(ship.x + 7.0, ship.y - 2.0, ship.x + 9.0, ship.y - 7.0, 1.4, rgb(30, 18, 12));
    quad(
        vec2(door.x, base),
        vec2(door.x + door.w, base),
        vec2(door.x + door.w * 1.5, floor.y + floor.h * 0.5),
        vec2(door.x - door.w * 0.2, floor.y + floor.h * 0.5),
        rgba(90, 130, 220, 0.16),
    );
    // Carved posts, a dragon's head on the beam between them.
    for x in [0.44f32, 0.97] {
        let px = wall.x + wall.w * x;
        draw_rectangle(px - 3.5, wall.y + wall.h * 0.3, 7.0, wall.h * 0.7, rgb(112, 70, 36));
        for j in 0..7 {
            let y = wall.y + wall.h * (0.36 + j as f32 * 0.09);
            draw_line(px - 3.0, y, px + 3.0, y + wall.h * 0.05, 1.0, rgb(196, 140, 70));
            draw_line(px + 3.0, y, px - 3.0, y + wall.h * 0.05, 1.0, rgb(60, 34, 18));
        }
    }
    let neck = vec2(wall.x + wall.w * 0.44, wall.y + wall.h * 0.34);
    quad(
        neck,
        vec2(neck.x + 13.0, neck.y + 1.0),
        vec2(neck.x + 12.0, neck.y + 5.0),
        vec2(neck.x, neck.y + 6.0),
        rgb(140, 90, 46),
    );
    draw_line(neck.x + 12.0, neck.y + 1.0, neck.x + 15.0, neck.y - 2.5, 1.6, rgb(140, 90, 46));
    draw_circle(neck.x + 7.0, neck.y + 2.2, 1.0, rgb(250, 210, 90));
    // Round shields along the wall.
    for k in 0..5 {
        let c = vec2(wall.x + wall.w * (0.53 + k as f32 * 0.085), wall.y + wall.h * 0.62);
        let (a, b) = [
            (rgb(160, 34, 26), rgb(226, 206, 156)),
            (rgb(28, 54, 110), rgb(226, 206, 156)),
            (rgb(210, 150, 44), rgb(24, 20, 18)),
            (rgb(32, 90, 54), rgb(226, 206, 156)),
            (rgb(160, 34, 26), rgb(24, 20, 18)),
        ][k];
        let r = wall.h * 0.105;
        draw_circle(c.x, c.y, r, rgb(70, 46, 28));
        draw_circle(c.x, c.y, r * 0.86, a);
        if k % 2 == 0 {
            draw_rectangle(c.x - r * 0.8, c.y - r * 0.12, r * 1.6, r * 0.24, b);
            draw_rectangle(c.x - r * 0.12, c.y - r * 0.8, r * 0.24, r * 1.6, b);
        } else {
            draw_circle(c.x, c.y, r * 0.55, b);
            draw_circle(c.x, c.y, r * 0.36, a);
        }
        draw_circle(c.x, c.y, r * 0.2, rgb(150, 148, 144));
    }
    // The floor of flagstones in the firelight.
    gradient(floor, rgb(74, 58, 44), rgb(40, 30, 24), 5);
    for j in 1..4 {
        let y = floor.y + floor.h * (j as f32 / 4.0).powf(1.3);
        draw_line(floor.x, y, floor.x + floor.w, y, 0.8, rgba(16, 10, 8, 0.6));
    }
    for k in 0..8 {
        let x0 = table_c.x + (k as f32 / 7.0 - 0.5) * floor.w * 0.95;
        let x1 = table_c.x + (k as f32 / 7.0 - 0.5) * floor.w * 1.5;
        draw_line(x0, floor.y, x1, floor.y + floor.h, 0.8, rgba(16, 10, 8, 0.5));
    }
    // A fire basket.
    let fire = vec2(wall.x + wall.w * 0.9, floor.y + floor.h * 0.12);
    draw_circle(fire.x, fire.y - 12.0, 15.0, rgba(255, 130, 40, 0.16));
    draw_ellipse(fire.x, fire.y + 2.0, 16.0, 4.0, 0.0, rgba(255, 130, 40, 0.2));
    for dx in [-4.0f32, 0.0, 4.0] {
        draw_line(
            fire.x + dx * 1.2,
            fire.y + 2.0,
            fire.x + dx * 0.5,
            fire.y - 8.0,
            1.2,
            rgb(16, 14, 12),
        );
    }
    quad(
        vec2(fire.x - 5.5, fire.y - 13.0),
        vec2(fire.x + 5.5, fire.y - 13.0),
        vec2(fire.x + 3.5, fire.y - 8.0),
        vec2(fire.x - 3.5, fire.y - 8.0),
        rgb(22, 18, 16),
    );
    for (dx, h, c) in [
        (-3.0f32, 8.0f32, rgb(255, 120, 30)),
        (0.0, 12.0, rgb(255, 170, 50)),
        (3.0, 7.0, rgb(255, 120, 30)),
        (0.5, 7.0, rgb(255, 226, 120)),
    ] {
        draw_triangle(
            vec2(fire.x + dx - 2.4, fire.y - 13.0),
            vec2(fire.x + dx + 2.4, fire.y - 13.0),
            vec2(fire.x + dx, fire.y - 13.0 - h),
            c,
        );
    }
    // The lamp: a carved beam, three iron hoods with a flame under each.
    let y = wall.y + wall.h * 0.36;
    let (l, r) = (table_c.x - table_w * 0.34, table_c.x + table_w * 0.34);
    draw_line(l, y - 9.0, r, y - 9.0, 2.6, rgb(120, 76, 40));
    draw_line(l, y - 9.0, l - 4.0, y - 13.0, 2.0, rgb(120, 76, 40));
    draw_line(r, y - 9.0, r + 4.0, y - 13.0, 2.0, rgb(120, 76, 40));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        let s = table_w * 0.085;
        draw_line(x, y - 9.0, x, y - s * 0.5, 1.0, rgb(20, 18, 16));
        quad(
            vec2(x - s * 0.2, y - s * 0.7),
            vec2(x + s * 0.2, y - s * 0.7),
            vec2(x + s, y),
            vec2(x - s, y),
            rgb(30, 27, 25),
        );
        draw_ellipse(x, y + 1.0, s * 0.8, s * 0.22, 0.0, rgb(255, 190, 100));
        draw_circle(x, y + 2.5, 1.6, rgb(255, 230, 150));
    }
}
