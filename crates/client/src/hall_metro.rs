//! Metro station: an old metro station: glazed tiles, a vaulted platform, a
//! train at rest, the dark tunnel, enamel signs.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//! The table stands on the platform. The long wall at -Z is open: beyond
//! the platform's edge lie the track and a train at rest, under one barrel
//! vault of white tiles that spans the platform and the track.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{mix, smooth, to8};
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, VARNISH, cell, lamp_xs, light, rgb, table_lights,
};
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.3;

/// The platform's edge (z): the track lies beyond it.
const EDGE: f32 = -3.75;
/// The height of the track bed (the platform is at 0).
const PIT: f32 = -1.05;
/// The wall beyond the track (z).
const FAR: f32 = -6.95;
/// Where the vault springs from the walls, and how high it rises from there.
const SPRING: f32 = 2.2;
const RISE: f32 = 2.1;
/// The middle of the vault (z) and half its span.
const VC: f32 = (HZ + FAR) / 2.0;
const VS: f32 = (HZ - FAR) / 2.0;
/// The middle of the track (z).
const TRACK: f32 = -5.2;
/// The train: its side towards the platform (z), its front and its back
/// (x; the back is inside the tunnel), the top of its sides.
const SIDE: f32 = -3.9;
const FRONT: f32 = 2.6;
const BACK: f32 = -8.2;
const CANT: f32 = 2.05;
/// The train's waist (under the windows) and the top of its windows.
const WAIST: f32 = 0.98;
const HEAD: f32 = 1.86;
/// The tunnel's mouth: from, to (z), where its arch springs.
const MOUTH: (f32, f32) = (-6.85, -3.8);
const MOUTH_SPRING: f32 = 1.75;
/// The stair in the right-hand wall: from, to (z) and the opening's height.
const STAIR: (f32, f32) = (1.1, 3.1);
const STAIR_H: f32 = 2.45;
/// Tiles: the texture covers 0.8 m.
const TILE: f32 = 1.0 / 0.8;
/// Where the lamps over the platform's edge hang (x), under the ribs.
const EDGE_LAMPS: [f32; 3] = [-2.75, 0.0, 2.75];

const GREEN: Color = Color::new(0.1, 0.36, 0.27, 1.0);
const OCHRE: Color = Color::new(0.86, 0.6, 0.2, 1.0);
const OXBLOOD: Color = Color::new(0.5, 0.08, 0.07, 1.0);
const IRON: Color = Color::new(0.07, 0.15, 0.12, 1.0);
const BRASS_C: Color = Color::new(0.86, 0.66, 0.28, 1.0);
const OAK: Color = Color::new(0.5, 0.31, 0.16, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.11, 0.1, 0.075)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.2, Color::new(1.0, 0.9, 0.68, 1.0))
}

/// The height of the vault over a point `z` across the station.
fn vault_y(z: f32) -> f32 {
    let t = ((z - VC) / VS).clamp(-1.0, 1.0);
    SPRING + RISE * (1.0 - t * t).sqrt()
}

/// The height of the tunnel mouth's arch at `z`.
fn mouth_y(z: f32) -> f32 {
    let (c, r) = ((MOUTH.0 + MOUTH.1) / 2.0, (MOUTH.1 - MOUTH.0) / 2.0);
    MOUTH_SPRING + (r * r - (z - c) * (z - c)).max(0.0).sqrt()
}

/// The height of the train's roof at `z`.
fn roof_y(z: f32) -> f32 {
    let t = ((z - TRACK) / 1.3).clamp(-1.0, 1.0);
    CANT + 0.45 * (1.0 - t * t).sqrt()
}

/// A colour `k` times as bright.
fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

// --- The bake ------------------------------------------------------------------

/// The framework's own darkening of corners (see `Lighting::at`): it takes
/// the room for a box 3.2 m high, which this station is not.
fn box_ao(p: Vec3) -> f32 {
    let to_wall = (HX - p.x.abs()).min(HZ - p.z.abs());
    0.55 + 0.45
        * smooth(0.0, 0.45, p.y).min(smooth(0.0, 0.5, to_wall)).min(smooth(0.0, 0.35, HEIGHT - p.y))
}

/// The station's darkening: by the platform and the track bed, in the
/// corners of the walls it really has, and into the tunnels.
fn station_ao(p: Vec3) -> f32 {
    let ground = if p.z < EDGE { p.y - PIT } else { p.y };
    let mut walls = HZ - p.z;
    if p.z > EDGE && p.x.abs() < HX {
        walls = walls.min(HX - p.x.abs());
    }
    let mut ao = 0.6 + 0.4 * smooth(0.0, 0.45, ground).min(smooth(0.0, 0.5, walls));
    if p.z < EDGE && p.x.abs() > HX {
        ao *= 0.7 - smooth(0.0, 4.0, p.x.abs() - HX) * 0.68;
    }
    ao
}

/// Light baked with the station's own corners instead of the box's.
struct Bake {
    lit: Lighting,
    gloss: bool,
    mirror: bool,
    ao: fn(Vec3) -> f32,
}

impl Bake {
    fn light(&self, p: Vec3, n: Vec3) -> Vec3 {
        let t = self.lit.at(p, n);
        // The framework's light is 1 - exp(-c * ao): put our own ao in.
        let k = (self.ao)(p) / box_ao(p);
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

    /// A part of the floor, `reflect` of it a mirror on Ultra.
    fn floor(&self, kit: &mut Kit, mut mb: MeshBuilder, tex: Option<usize>, reflect: f32) {
        mb.bake(|p, n| self.light(p, n));
        let alpha = ((1.0 - reflect) * 255.0).round() as u8;
        for v in &mut mb.vertices {
            v.color[3] = alpha;
        }
        let surface = if self.mirror { Surface::baked(0.3, 50.0, 0.2) } else { Surface::UNLIT };
        kit.add(mb, tex, surface, Layer::Floor);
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

/// A straight bar between two points, `w` wide and `h` deep.
fn bar(mb: &mut MeshBuilder, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let side = if axis.y.abs() > 0.99 { Vec3::X } else { axis.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(axis);
    let (s, u) = (side * w / 2.0, up * h / 2.0);
    face(mb, [a - s + u, a + s + u, b + s + u, b - s + u], up, color);
    face(mb, [a - s - u, a + s - u, b + s - u, b - s - u], -up, color);
    face(mb, [a + s - u, a + s + u, b + s + u, b + s - u], side, color);
    face(mb, [a - s - u, a - s + u, b - s + u, b - s - u], -side, color);
    face(mb, [a - s - u, a + s - u, a + s + u, a - s + u], -axis, color);
    face(mb, [b - s - u, b + s - u, b + s + u, b - s + u], axis, color);
}

/// A box (plain colour).
fn boxy(mb: &mut MeshBuilder, center: Vec3, size: Vec3, color: Color) {
    mb.cuboid(center, size, 0.0, color, 1.0);
}

/// A ball.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * PI;
            (r - r * a.cos(), r * a.sin())
        })
        .collect();
    mb.lathe(c - Vec3::Y * r, &profile, segs, color);
}

/// A ring of tube round `c`, facing `n`.
fn ring(mb: &mut MeshBuilder, c: Vec3, n: Vec3, radius: f32, r: f32, segs: u32, color: Color) {
    let side = if n.y.abs() < 0.9 { Vec3::Y.cross(n).normalize_or_zero() } else { Vec3::X };
    let up = n.cross(side);
    let p = |k: u32| {
        let a = k as f32 / segs as f32 * TAU;
        c + (side * a.cos() + up * a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, 4, color);
    }
}

/// A part of the signs' texture (in its pixels: x, y, width, height) on a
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

/// A framed sign or poster on a wall: `c` on the wall's face, `n` into
/// the room.
#[allow(clippy::too_many_arguments)]
fn framed(
    frame: &mut MeshBuilder,
    signs: &mut MeshBuilder,
    c: Vec3,
    n: Vec3,
    w: f32,
    h: f32,
    part: [f32; 4],
    color: Color,
) {
    let right = Vec3::Y.cross(n).abs();
    boxy(frame, c + n * 0.02, right * (w + 0.1) + Vec3::Y * (h + 0.1) + n.abs() * 0.04, color);
    decal(signs, c + n * 0.043, n, w, h, part, WHITE);
}

/// A globe lamp on a scrolled iron arm: `c` is the globe's middle, `from`
/// where the arm leaves the wall or the column.
fn globe_lamp(
    iron: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    from: Vec3,
    c: Vec3,
    segs: u32,
) {
    const R: f32 = 0.115;
    let top = c + Vec3::Y * (R + 0.13);
    let out = (c - from) * vec3(1.0, 0.0, 1.0);
    // The arm: out from the wall, up and over to the globe's stem.
    let n = (segs / 4).max(3);
    let mut prev = from;
    for k in 1..=n {
        let t = k as f32 / n as f32;
        let a = t * PI / 2.0;
        let p = from + out * a.sin() + Vec3::Y * (top.y - from.y) * (1.0 - a.cos());
        tube(iron, prev, p, 0.014, 5, IRON);
        prev = p;
    }
    // A scroll under the arm.
    let mut prev = from - Vec3::Y * 0.22;
    for k in 1..=n {
        let a = k as f32 / n as f32 * PI * 0.5;
        let p = from - Vec3::Y * 0.22 * a.cos() + out * 0.62 * a.sin() + Vec3::Y * 0.1 * a.sin();
        tube(iron, prev, p, 0.009, 4, IRON);
        prev = p;
    }
    boxy(iron, from - Vec3::Y * 0.1, vec3(0.05, 0.34, 0.05), IRON);
    tube(brass, top, c + Vec3::Y * R, 0.012, 6, BRASS_C);
    brass.lathe(
        c + Vec3::Y * (R - 0.03),
        &[(0.0, 0.07), (0.04, 0.05), (0.07, 0.02)],
        segs,
        BRASS_C,
    );
    // Opal glass: brightest low down, where the mantle is.
    let first = glow.len();
    ball(glow, c, R, segs, WHITE);
    for v in &mut glow.vertices[first..] {
        let t = ((v.position.y - c.y) / R * 0.5 + 0.5).clamp(0.0, 1.0);
        v.color = [255, (250.0 - 34.0 * t) as u8, (226.0 - 80.0 * t) as u8, 255];
    }
}

/// A slatted bench on cast-iron ends against a wall: `at` on the floor at
/// the wall, facing `n`.
fn bench(wood: &mut MeshBuilder, iron: &mut MeshBuilder, at: Vec3, n: Vec3, width: f32) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    let p = |x: f32, y: f32, out: f32| at + right * x + Vec3::Y * y + n * out;
    let h = width / 2.0;
    for k in 0..5 {
        let out = 0.14 + k as f32 * 0.085;
        bar(
            wood,
            p(-h, 0.44, out),
            p(h, 0.44, out),
            0.07,
            0.028,
            shade(OAK, 1.0 + k as f32 * 0.04),
        );
    }
    for k in 0..4 {
        let y = 0.56 + k as f32 * 0.1;
        let out = 0.1 - k as f32 * 0.016;
        bar(wood, p(-h, y, out), p(h, y, out), 0.028, 0.075, shade(OAK, 1.1));
    }
    for sx in [-1.0f32, 0.0, 1.0] {
        let x = sx * (h - 0.06);
        bar(iron, p(x, 0.0, 0.5), p(x, 0.42, 0.46), 0.035, 0.05, IRON);
        bar(iron, p(x, 0.0, 0.06), p(x, 0.93, 0.03), 0.035, 0.05, IRON);
        bar(iron, p(x, 0.41, 0.06), p(x, 0.41, 0.5), 0.035, 0.035, IRON);
        if sx != 0.0 {
            // The arm, and its scroll.
            bar(iron, p(x, 0.66, 0.05), p(x, 0.66, 0.5), 0.04, 0.03, IRON);
            bar(iron, p(x, 0.42, 0.47), p(x, 0.66, 0.5), 0.035, 0.035, IRON);
        }
    }
}

/// A cast-iron column: a moulded base, a slender shaft, a flared capital.
fn column(mb: &mut MeshBuilder, at: Vec3, height: f32, segs: u32) {
    let h = height;
    mb.lathe(
        at,
        &[
            (0.0, 0.15),
            (0.1, 0.15),
            (0.13, 0.12),
            (0.4, 0.115),
            (0.44, 0.1),
            (0.48, 0.115),
            (0.52, 0.09),
            (1.2, 0.082),
            (1.23, 0.095),
            (1.26, 0.082),
            (h - 0.42, 0.072),
            (h - 0.39, 0.09),
            (h - 0.36, 0.072),
            (h - 0.2, 0.08),
            (h - 0.08, 0.15),
            (h - 0.05, 0.17),
            (h, 0.17),
        ],
        segs,
        IRON,
    );
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 16 } else { 10 };
    let ((tiles_px, floor_px), (signs_px, gravel_px)) =
        both(|| both(tiles, slabs), || both(signs, gravel));
    let tiles_tex = Some(kit.texture(tiles_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let signs_tex = Some(kit.texture(signs_px, false));
    let gravel_tex = Some(kit.texture(gravel_px, true));
    let panel_tex = Some(kit.texture(panels(), true));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.6, 0.4, 0.22], [0.34, 0.2, 0.1], 611), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // The lamps: the three over the table, globes on the walls, the
    // train's windows and headlamps, daylight down the stair, the signals.
    let warm = vec3(1.0, 0.8, 0.52);
    let globes_wall: [f32; 5] = [-5.05, -2.75, 0.0, 2.75, 5.05];
    let globes_far: [f32; 3] = [-3.4, 0.6, 4.1];
    let mut lights = table_lights(vec3(1.0, 0.9, 0.72), table);
    for x in globes_wall {
        lights.push(light(vec3(x, 2.42, HZ - 0.5), warm, 0.5, false));
    }
    for x in globes_far {
        lights.push(light(vec3(x, 2.75, FAR + 0.4), warm, 0.75, false));
    }
    for sx in [-1.0f32, 1.0] {
        lights.push(light(vec3(sx * (HX - 0.45), 2.5, -1.4), warm, 0.42, false));
    }
    for x in EDGE_LAMPS {
        lights.push(light(vec3(x, 2.9, EDGE + 0.75), warm, 0.7, false));
    }
    for x in [-4.2f32, -1.6, 0.9] {
        lights.push(light(vec3(x, 1.5, SIDE + 0.25), vec3(1.0, 0.84, 0.55), 0.3, false));
    }
    lights.push(light(vec3(FRONT + 0.7, 0.3, TRACK), vec3(1.0, 0.92, 0.7), 1.3, false));
    lights.push(light(vec3(HX + 2.6, 3.3, 2.1), vec3(0.62, 0.8, 1.0), 4.2, false));
    lights.push(light(vec3(-HX + 0.9, 1.5, 0.5), warm, 0.4, false));
    lights.push(light(vec3(-4.1, 1.6, HZ - 0.7), warm, 0.4, false));
    lights.push(light(vec3(HX - 0.4, 2.1, EDGE + 0.25), vec3(1.0, 0.1, 0.05), 0.2, false));
    lights.push(light(vec3(-HX + 0.4, 2.1, EDGE + 0.25), vec3(0.1, 1.0, 0.45), 0.16, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.2, 0.19, 0.175), table, 2.7);
    // The ticket office, the kiosk and the benches cast shadows.
    lit.occlude_box(vec3(-HX + 0.33, 1.2, 0.5), vec3(0.66, 2.4, 2.4));
    lit.occlude_box(vec3(-4.1, 1.2, HZ - 0.25), vec3(2.0, 2.4, 0.5));
    lit.occlude_box(vec3(-1.375, 0.25, HZ - 0.3), vec3(1.8, 0.5, 0.5));
    let bake = Bake { lit, gloss: detailed, mirror: quality == Quality::Ultra, ao: station_ao };
    let cell = cell(quality);
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    let mut tiled = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut joinery = MeshBuilder::default();
    let mut enamel = MeshBuilder::default();
    let mut signs_m = MeshBuilder::default();
    let mut signs_lit = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut glass = MeshBuilder::default();

    // The platform: stone slabs, a yellow strip along the edge and the
    // pale coping stones.
    let mut floor = MeshBuilder::default();
    let z0 = EDGE + 0.62;
    sheet(
        &mut floor,
        vec3(-HX, 0.0, HZ),
        Vec3::X * 2.0 * HX,
        Vec3::Z * (z0 - HZ),
        cell,
        rgb(236, 230, 220),
        1.0 / 2.0,
    );
    sheet(
        &mut floor,
        vec3(-HX, 0.0, z0 - 0.34),
        Vec3::X * 2.0 * HX,
        Vec3::Z * -0.36,
        cell,
        WHITE,
        1.0 / 3.0,
    );
    bake.floor(kit, floor, floor_tex, 0.1);
    // (Yellow glazed tiles, small ones.)
    let mut warning = MeshBuilder::default();
    sheet(
        &mut warning,
        vec3(-HX, 0.0, z0),
        Vec3::X * 2.0 * HX,
        Vec3::Z * -0.34,
        cell,
        rgb(255, 206, 40),
        TILE * 2.0,
    );
    bake.floor(kit, warning, tiles_tex, 0.1);
    let mut strip = MeshBuilder::default();
    // The edge's face, the wall under the platform and the track bed.
    sheet(
        &mut strip,
        vec3(-HX, -0.09, EDGE - 0.08),
        Vec3::X * 2.0 * HX,
        Vec3::Y * 0.09,
        cell,
        rgb(214, 208, 192),
        0.5,
    );
    bake.floor(kit, strip, gravel_tex, 0.0);
    let mut bed = MeshBuilder::default();
    sheet(
        &mut bed,
        vec3(-HX, PIT, EDGE),
        Vec3::X * 2.0 * HX,
        Vec3::Y * (-0.09 - PIT),
        cell,
        rgb(120, 96, 84),
        2.0,
    );
    for (x0, x1, c) in [(-HX - 7.0, -HX, 1.6), (-HX, HX, cell), (HX, HX + 7.0, 1.6)] {
        sheet(
            &mut bed,
            vec3(x0, PIT, EDGE),
            Vec3::X * (x1 - x0),
            Vec3::Z * (FAR - EDGE),
            c,
            rgb(200, 190, 178),
            1.0,
        );
    }
    bake.add(kit, bed, gravel_tex);

    // The vault: one barrel of white tiles over the platform and the
    // track, and the wall of the platform under it.
    {
        let nt = (13.6 / cell).ceil() as u32;
        let nx = (2.0 * HX / cell).ceil() as u32;
        let first = tiled.len() as u16;
        let mut s = 0.0;
        let mut prev = vec2(HZ, SPRING);
        for j in 0..=nt {
            let a = j as f32 / nt as f32 * PI;
            let (z, y) = (VC + VS * a.cos(), SPRING + RISE * a.sin());
            s += (vec2(z, y) - prev).length();
            prev = vec2(z, y);
            let n = -vec3(0.0, a.sin() / RISE, a.cos() / VS).normalize_or_zero();
            for i in 0..=nx {
                let x = -HX + 2.0 * HX * i as f32 / nx as f32;
                tiled.push(vec3(x, y, z), vec2(x, s) * TILE, n, WHITE);
            }
        }
        let row = nx as u16 + 1;
        for j in 0..nt as u16 {
            for i in 0..nx as u16 {
                let k = first + j * row + i;
                tiled.indices.extend_from_slice(&[k, k + 1, k + row + 1, k, k + row + 1, k + row]);
            }
        }
    }
    // Its ribs: bands of green tiles between ochre beads.
    {
        let nt = if detailed { 22 } else { 10 };
        for k in -2..=2 {
            let x = k as f32 * 2.75;
            for (dx, w, lift, c) in [
                (0.0f32, 0.3f32, 0.035f32, GREEN),
                (-0.18, 0.06, 0.055, OCHRE),
                (0.18, 0.06, 0.055, OCHRE),
            ] {
                let (xa, xb) = ((x + dx - w / 2.0).max(-HX), (x + dx + w / 2.0).min(HX));
                if xb <= xa {
                    continue;
                }
                for j in 0..nt {
                    let p = |j: u32, x: f32, lift: f32| {
                        let a = j as f32 / nt as f32 * PI;
                        let n = -vec3(0.0, a.sin() / RISE, a.cos() / VS).normalize_or_zero();
                        vec3(x, SPRING + RISE * a.sin(), VC + VS * a.cos()) + n * lift
                    };
                    let q =
                        [p(j, xa, lift), p(j, xb, lift), p(j + 1, xb, lift), p(j + 1, xa, lift)];
                    let uv = |v: Vec3| vec2(v.x, v.z + v.y) * TILE;
                    tiled.quad(q, [uv(q[0]), uv(q[1]), uv(q[2]), uv(q[3])], c);
                    // The band's two edges.
                    for xe in [xa, xb] {
                        if dx * (xe - x - dx) < 0.0 || (dx == 0.0 && lift < 0.05) {
                            continue;
                        }
                        face(
                            &mut plain,
                            [p(j, xe, 0.0), p(j, xe, lift), p(j + 1, xe, lift), p(j + 1, xe, 0.0)],
                            Vec3::X * (xe - x - dx),
                            shade(c, 0.7),
                        );
                    }
                }
            }
        }
    }
    // The platform's wall: a green dado, an ochre rail, white tiles above.
    sheet(&mut tiled, vec3(HX, 0.0, HZ), -Vec3::X * 2.0 * HX, Vec3::Y * 1.05, cell, GREEN, TILE);
    sheet(
        &mut tiled,
        vec3(HX, 1.05, HZ),
        -Vec3::X * 2.0 * HX,
        Vec3::Y * (SPRING - 1.05),
        cell,
        WHITE,
        TILE,
    );
    boxy(&mut plain, vec3(0.0, 1.07, HZ - 0.02), vec3(2.0 * HX, 0.07, 0.04), OCHRE);
    boxy(&mut plain, vec3(0.0, 0.06, HZ - 0.015), vec3(2.0 * HX, 0.12, 0.03), shade(GREEN, 0.6));
    boxy(&mut plain, vec3(0.0, SPRING, HZ - 0.02), vec3(2.0 * HX, 0.08, 0.04), OCHRE);
    boxy(&mut plain, vec3(0.0, SPRING + 0.1, HZ - 0.012), vec3(2.0 * HX, 0.12, 0.024), GREEN);
    // The wall beyond the track.
    sheet(
        &mut tiled,
        vec3(-HX, PIT, FAR),
        Vec3::X * 2.0 * HX,
        Vec3::Y * 1.3,
        cell * 2.0,
        shade(GREEN, 0.8),
        TILE,
    );
    sheet(
        &mut tiled,
        vec3(-HX, PIT + 1.3, FAR),
        Vec3::X * 2.0 * HX,
        Vec3::Y * (SPRING - PIT - 1.3),
        cell * 2.0,
        WHITE,
        TILE,
    );
    boxy(&mut plain, vec3(0.0, SPRING, FAR + 0.02), vec3(2.0 * HX, 0.08, 0.04), OCHRE);
    boxy(&mut plain, vec3(0.0, PIT + 1.32, FAR + 0.02), vec3(2.0 * HX, 0.07, 0.04), OCHRE);
    for (k, y) in [0.55f32, 0.67, 0.79].into_iter().enumerate() {
        let c = [rgb(30, 30, 34), rgb(60, 40, 30), rgb(30, 30, 34)][k];
        tube(&mut iron, vec3(-HX, PIT + y, FAR + 0.05), vec3(HX, PIT + y, FAR + 0.05), 0.022, 5, c);
    }

    // The end walls under the vault: tiled, with the tunnel's mouth beyond
    // the platform's edge, and the stair in the right-hand one.
    for sx in [-1.0f32, 1.0] {
        let x = sx * HX;
        let mut stops: Vec<f32> = vec![FAR, MOUTH.0, MOUTH.1, EDGE, HZ];
        if sx > 0.0 {
            stops.extend([STAIR.0, STAIR.1]);
        }
        stops.sort_by(f32::total_cmp);
        for pair in stops.windows(2) {
            let n = ((pair[1] - pair[0]) / (cell * 2.0)).ceil().max(1.0) as u32;
            for i in 0..n {
                let za = pair[0] + (pair[1] - pair[0]) * i as f32 / n as f32;
                let zb = pair[0] + (pair[1] - pair[0]) * (i + 1) as f32 / n as f32;
                let mid = (za + zb) / 2.0;
                // Where the wall starts at `z`: over an opening, or at the ground.
                let base = |z: f32| {
                    if mid > MOUTH.0 && mid < MOUTH.1 {
                        mouth_y(z)
                    } else if sx > 0.0 && mid > STAIR.0 && mid < STAIR.1 {
                        STAIR_H
                    } else if mid < EDGE {
                        PIT
                    } else {
                        0.0
                    }
                };
                // The dado is green, the rest white.
                let dado = if mid < EDGE { PIT + 1.3 } else { 1.05 };
                let low = base(mid) < dado;
                let mut bands: Vec<(bool, u32, Color)> = Vec::new();
                if low {
                    bands.push((true, 2, GREEN));
                }
                let from = if low { dado } else { base(mid) };
                let rows = ((vault_y(mid) - from) / (cell * 2.0)).ceil().max(1.0) as u32;
                bands.push((false, rows, WHITE));
                for (lower, rows, color) in bands {
                    let y = |z: f32, j: u32| {
                        let (lo, hi) = if lower {
                            (base(z), dado)
                        } else if low {
                            (dado, vault_y(z))
                        } else {
                            (base(z), vault_y(z))
                        };
                        lo + (hi - lo) * j as f32 / rows as f32
                    };
                    for j in 0..rows {
                        let q = [
                            vec3(x, y(za, j), za),
                            vec3(x, y(zb, j), zb),
                            vec3(x, y(zb, j + 1), zb),
                            vec3(x, y(za, j + 1), za),
                        ];
                        let i: Vec<u16> = q
                            .iter()
                            .map(|p| tiled.push(*p, vec2(p.z, p.y) * TILE, -Vec3::X * sx, color))
                            .collect();
                        tiled.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                    }
                }
            }
        }
        // The rails of the dado go on round the end walls.
        for (za, zb) in [(EDGE, if sx > 0.0 { STAIR.0 - 0.16 } else { HZ }), (STAIR.1 + 0.16, HZ)] {
            if sx < 0.0 && za > EDGE {
                continue;
            }
            let mid = vec3(x - sx * 0.02, 1.07, (za + zb) / 2.0);
            boxy(&mut plain, mid, vec3(0.04, 0.07, zb - za), OCHRE);
            boxy(
                &mut plain,
                vec3(x - sx * 0.015, 0.06, (za + zb) / 2.0),
                vec3(0.03, 0.12, zb - za),
                shade(GREEN, 0.6),
            );
        }

        // The tunnel's mouth: a ring of dark green and ochre tiles, and
        // the tunnel itself going off into the dark.
        let (c, r) = ((MOUTH.0 + MOUTH.1) / 2.0, (MOUTH.1 - MOUTH.0) / 2.0);
        let n_arc = if detailed { 20 } else { 10 };
        let mut path: Vec<Vec3> = vec![vec3(0.0, PIT, MOUTH.1), vec3(0.0, MOUTH_SPRING, MOUTH.1)];
        for k in 1..n_arc {
            let a = k as f32 / n_arc as f32 * PI;
            path.push(vec3(0.0, MOUTH_SPRING + r * a.sin(), c + r * a.cos()));
        }
        path.extend([vec3(0.0, MOUTH_SPRING, MOUTH.0), vec3(0.0, PIT, MOUTH.0)]);
        let middle = vec3(0.0, MOUTH_SPRING, c);
        for (k, pair) in path.windows(2).enumerate() {
            // The ring of the arch, standing a little proud of the wall.
            let out = |p: Vec3, by: f32| {
                let d = (p - middle).normalize_or_zero();
                let d = if p.y < MOUTH_SPRING { vec3(0.0, 0.0, d.z.signum()) } else { d };
                p + d * by + Vec3::X * (x - sx * 0.035)
            };
            {
                let color = if k % 2 == 0 { shade(GREEN, 0.75) } else { OCHRE };
                let q =
                    [out(pair[0], 0.0), out(pair[1], 0.0), out(pair[1], 0.24), out(pair[0], 0.24)];
                let uv = |v: Vec3| vec2(v.z, v.y) * TILE;
                let i: Vec<u16> =
                    q.iter().map(|p| tiled.push(*p, uv(*p), -Vec3::X * sx, color)).collect();
                tiled.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
            // The tunnel's lining: sooty brick, darker with every metre.
            let stations = [0.0f32, 0.6, 1.6, 3.2, 6.0];
            for s in stations.windows(2) {
                let at = |p: Vec3, d: f32| p + Vec3::X * (x + sx * d);
                let q =
                    [at(pair[0], s[0]), at(pair[1], s[0]), at(pair[1], s[1]), at(pair[0], s[1])];
                let nrm = (middle - (pair[0] + pair[1]) / 2.0) * vec3(0.0, 1.0, 1.0);
                let nrm = if pair[0].y < MOUTH_SPRING + 0.01 && pair[1].y < MOUTH_SPRING + 0.01 {
                    vec3(0.0, 0.0, nrm.z).normalize_or_zero()
                } else {
                    nrm.normalize_or_zero()
                };
                let uv = |v: Vec3| vec2(v.x, v.y + v.z) * 1.5;
                let i: Vec<u16> =
                    q.iter().map(|p| tiled.push(*p, uv(*p), nrm, rgb(84, 72, 64))).collect();
                tiled.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
        // The dark at its end.
        face(
            &mut glow,
            [
                vec3(x + sx * 6.0, PIT, MOUTH.0),
                vec3(x + sx * 6.0, PIT, MOUTH.1),
                vec3(x + sx * 6.0, 3.4, MOUTH.1),
                vec3(x + sx * 6.0, 3.4, MOUTH.0),
            ],
            -Vec3::X * sx,
            rgb(3, 3, 4),
        );

        // A signal at the platform's end: two lamps in a black case with
        // hoods, on an iron post.
        let post = vec3(sx * (HX - 0.22), 0.0, EDGE + 0.2);
        tube(&mut iron, post, post + Vec3::Y * 2.05, 0.03, 8, rgb(26, 26, 28));
        iron.lathe(post, &[(0.0, 0.08), (0.05, 0.08), (0.09, 0.03)], 8, rgb(26, 26, 28));
        let head = post + vec3(-sx * 0.02, 2.12, 0.0);
        boxy(&mut iron, head, vec3(0.16, 0.52, 0.22), rgb(16, 16, 18));
        let lit_red = sx > 0.0;
        for (dy, on, hue) in
            [(0.12f32, lit_red, rgb(255, 60, 40)), (-0.12, !lit_red, rgb(70, 255, 150))]
        {
            let at = head + vec3(-sx * 0.082, dy, 0.0);
            let color = if on { hue } else { shade(hue, 0.12) };
            disc_facing(&mut glow, at, -Vec3::X * sx, 0.07, segs, color);
            boxy(
                &mut iron,
                at + vec3(-sx * 0.05, 0.075, 0.0),
                vec3(0.1, 0.012, 0.17),
                rgb(16, 16, 18),
            );
            if on {
                halos.push((at - Vec3::X * sx * 0.03, 0.3, Color::new(hue.r, hue.g, hue.b, 0.55)));
            }
        }
    }
    // A far lamp in the tunnel ahead of the train.
    disc_facing(
        &mut glow,
        vec3(HX + 5.2, 0.9, MOUTH.1 - 0.25),
        -Vec3::X,
        0.05,
        8,
        rgb(255, 170, 60),
    );

    // The track: sleepers on the ballast, two running rails and the
    // conductor rail on its insulators.
    let steel = rgb(96, 92, 90);
    let mut rails = MeshBuilder::default();
    for dz in [-0.72f32, 0.72] {
        for (x0, x1) in [(-HX - 6.0, -HX), (-HX, FRONT), (FRONT, HX), (HX, HX + 6.0)] {
            let z = TRACK + dz;
            bar(&mut rails, vec3(x0, PIT + 0.1, z), vec3(x1, PIT + 0.1, z), 0.07, 0.14, steel);
            bar(
                &mut rails,
                vec3(x0, PIT + 0.175, z),
                vec3(x1, PIT + 0.175, z),
                0.06,
                0.012,
                rgb(190, 196, 204),
            );
        }
    }
    for (x0, x1) in [(-HX, FRONT), (FRONT, HX), (HX, HX + 6.0)] {
        let z = TRACK - 1.12;
        bar(
            &mut rails,
            vec3(x0, PIT + 0.2, z),
            vec3(x1, PIT + 0.2, z),
            0.08,
            0.07,
            rgb(70, 62, 56),
        );
    }
    let n_sleepers = if medium { 17 } else { 9 };
    for k in 0..n_sleepers {
        let x = FRONT - 0.5 + (HX + 3.5 - FRONT) * k as f32 / (n_sleepers - 1) as f32;
        boxy(&mut wood, vec3(x, PIT + 0.03, TRACK), vec3(0.24, 0.1, 2.5), rgb(66, 50, 40));
        if k % 2 == 0 {
            boxy(
                &mut plain,
                vec3(x, PIT + 0.11, TRACK - 1.12),
                vec3(0.1, 0.12, 0.1),
                rgb(170, 160, 140),
            );
        }
    }
    bake.shiny(kit, rails, None, SATIN);

    train(kit, quality, &bake, panel_tex, signs_tex, &mut halos);

    // --- The platform's wall (+Z) -------------------------------------------

    // Cast-iron columns under the ribs carry globe lamps; two more globes
    // on arms towards the ends.
    for x in globes_wall {
        let c = vec3(x, 2.42, HZ - 0.5);
        if x.abs() < 3.0 {
            let foot = vec3(x, 0.0, HZ - 0.24);
            column(&mut iron, foot, vault_y(HZ - 0.24) - 0.02, segs);
            globe_lamp(&mut iron, &mut glow, &mut brass, foot + Vec3::Y * 2.2, c, segs);
        } else {
            boxy(&mut iron, vec3(x, 2.2, HZ - 0.02), vec3(0.12, 0.5, 0.04), IRON);
            globe_lamp(&mut iron, &mut glow, &mut brass, vec3(x, 2.2, HZ - 0.04), c, segs);
        }
        halos.push((c, 0.34, Color::new(1.0, 0.82, 0.5, 0.5)));
    }
    for x in globes_far {
        let c = vec3(x, 2.66, FAR + 0.34);
        globe_lamp(&mut iron, &mut glow, &mut brass, vec3(x, 2.5, FAR + 0.04), c, 10);
        halos.push((c, 0.3, Color::new(1.0, 0.82, 0.5, 0.4)));
    }
    for sx in [-1.0f32, 1.0] {
        let c = vec3(sx * (HX - 0.42), 2.5, -1.4);
        globe_lamp(&mut iron, &mut glow, &mut brass, vec3(sx * (HX - 0.04), 2.3, -1.4), c, segs);
        boxy(&mut iron, vec3(sx * (HX - 0.02), 2.3, -1.4), vec3(0.04, 0.5, 0.12), IRON);
        halos.push((c, 0.34, Color::new(1.0, 0.82, 0.5, 0.5)));
    }

    // Enamel shades hung from the ribs over the platform's edge.
    for x in EDGE_LAMPS {
        let z = EDGE + 0.75;
        let c = vec3(x, 2.92, z);
        tube(&mut iron, c + Vec3::Y * 0.14, vec3(x, vault_y(z) - 0.03, z), 0.008, 5, IRON);
        enamel.lathe(
            c,
            &[(0.0, 0.19), (0.01, 0.19), (0.05, 0.12), (0.09, 0.05), (0.14, 0.04), (0.15, 0.02)],
            segs,
            rgb(22, 92, 66),
        );
        glow.frustum_at(c, 0.003, 0.185, 0.05, 0.11, segs, rgb(255, 236, 196));
        glow.disc(c + Vec3::Y * 0.05, 0.11, segs, rgb(255, 228, 180));
        ball(&mut glow, c + Vec3::Y * 0.01, 0.04, 8, rgb(255, 250, 232));
        halos.push((c, 0.3, Color::new(1.0, 0.85, 0.55, 0.45)));
    }

    // The station's name in tiles, a bench under it.
    let wall_n = -Vec3::Z;
    let on_wall = |x: f32, y: f32| vec3(x, y, HZ);
    framed(&mut tiled, &mut signs_m, on_wall(-1.375, 1.78), wall_n, 2.2, 0.447, NAME, OCHRE);
    bench(&mut wood, &mut iron, on_wall(-1.375, 0.0), wall_n, 1.8);
    // Two posters, the weighing machine between them.
    framed(&mut joinery, &mut signs_m, on_wall(0.72, 1.72), wall_n, 0.78, 1.13, POSTERS[0], OAK);
    framed(&mut joinery, &mut signs_m, on_wall(2.03, 1.72), wall_n, 0.78, 1.13, POSTERS[1], OAK);
    if medium {
        weighing_machine(&mut enamel, &mut brass, &mut signs_m, vec3(1.375, 0.0, HZ - 0.3), segs);
    }
    // The map of the lines, a chocolate machine, a porter's trolley.
    framed(&mut joinery, &mut signs_m, on_wall(3.75, 1.7), wall_n, 1.3, 0.88, MAP, OAK);
    if medium {
        vending_machine(&mut enamel, &mut brass, &mut glow, vec3(4.85, 0.0, HZ - 0.2));
    }
    if detailed {
        luggage(&mut wood, &mut iron, &mut brass, vec3(3.6, 0.0, HZ - 0.42));
    }
    // The newsstand.
    kiosk(
        &mut joinery,
        &mut wood,
        &mut signs_m,
        &mut signs_lit,
        &mut glow,
        &mut brass,
        vec3(-4.1, 0.0, HZ),
        medium,
    );
    halos.push((vec3(-4.1, 1.95, HZ - 0.35), 0.22, Color::new(1.0, 0.8, 0.45, 0.45)));

    // --- The left wall: the ticket office --------------------------------------

    booth(&mut joinery, &mut wood, &mut brass, &mut signs_lit, &mut glow, &mut glass, detailed);
    halos.push((vec3(-HX + 0.62, 1.55, 0.5), 0.3, Color::new(1.0, 0.8, 0.45, 0.35)));
    // The staff's door beside it.
    let left_n = Vec3::X;
    let dz = 2.85;
    boxy(&mut plain, vec3(-HX + 0.03, 1.08, dz), vec3(0.06, 2.16, 1.14), GREEN);
    joinery.cuboid(vec3(-HX + 0.05, 1.02, dz), vec3(0.06, 2.04, 0.94), 0.0, shade(OAK, 0.9), 2.0);
    for (y, h) in [(0.5f32, 0.7f32), (1.45, 0.9)] {
        for z in [-0.22f32, 0.22] {
            boxy(&mut wood, vec3(-HX + 0.085, y, dz + z), vec3(0.012, h, 0.34), shade(OAK, 0.72));
        }
    }
    ball(&mut brass, vec3(-HX + 0.13, 1.02, dz - 0.36), 0.03, 8, BRASS_C);
    decal(&mut signs_m, vec3(-HX + 0.093, 1.62, dz), left_n, 0.5, 0.062, STRIP, WHITE);
    // A poster and the fire buckets towards the track.
    framed(
        &mut joinery,
        &mut signs_m,
        vec3(-HX, 1.72, -1.62 - 1.0),
        left_n,
        0.78,
        1.13,
        POSTERS[2],
        OAK,
    );
    if medium {
        let rail_y = 1.3;
        bar(
            &mut iron,
            vec3(-HX + 0.06, rail_y, -1.1),
            vec3(-HX + 0.06, rail_y, -2.0),
            0.03,
            0.05,
            IRON,
        );
        for k in 0..3 {
            let at = vec3(-HX + 0.19, rail_y - 0.36, -1.25 - k as f32 * 0.3);
            enamel.lathe(
                at,
                &[
                    (0.0, 0.0),
                    (0.0, 0.085),
                    (0.26, 0.125),
                    (0.27, 0.13),
                    (0.26, 0.118),
                    (0.02, 0.078),
                ],
                segs.min(12),
                rgb(190, 30, 24),
            );
            bar(
                &mut iron,
                at + vec3(-0.13, 0.36, 0.0),
                at + vec3(0.0, 0.36, 0.0),
                0.012,
                0.012,
                IRON,
            );
            tube(&mut iron, at + vec3(0.0, 0.36, 0.0), at + vec3(0.0, 0.27, 0.11), 0.005, 4, IRON);
            tube(&mut iron, at + vec3(0.0, 0.36, 0.0), at + vec3(0.0, 0.27, -0.11), 0.005, 4, IRON);
        }
    }

    // --- The right wall: the stair up to the street ------------------------------

    stair(kit, &bake, tiles_tex, &mut plain, &mut brass, &mut signs_lit, &mut glow, cell, detailed);
    let right_n = -Vec3::X;
    // The name again, a bench under it, and a poster.
    framed(&mut tiled, &mut signs_m, vec3(HX, 1.78, -2.05), right_n, 2.2, 0.447, NAME, OCHRE);
    bench(&mut wood, &mut iron, vec3(HX, 0.0, -2.05), right_n, 1.7);
    framed(&mut joinery, &mut signs_m, vec3(HX, 1.72, 0.22), right_n, 0.78, 1.13, POSTERS[3], OAK);
    // The name once more across the track, where the train does not hide it.
    framed(&mut tiled, &mut signs_m, vec3(4.0, 1.25, FAR), Vec3::Z, 2.2, 0.447, NAME, OCHRE);

    // The clock, hung from the vault over the platform's edge.
    {
        let c = vec3(-3.3, 3.02, -2.0);
        let top = vault_y(c.z);
        tube(&mut iron, c + Vec3::Y * 0.3, vec3(c.x, top, c.z), 0.018, 6, IRON);
        for sz in [-1.0f32, 1.0] {
            let mut prev = c + vec3(0.0, 0.33, sz * 0.2);
            for k in 1..=6 {
                let a = k as f32 / 6.0 * PI * 0.5;
                let p = c + vec3(0.0, 0.33 + 0.4 * a.sin(), sz * 0.2 * a.cos());
                tube(&mut iron, prev, p, 0.01, 5, IRON);
                prev = p;
            }
        }
        let n_seg = if detailed { 24 } else { 14 };
        tube(&mut iron, c - Vec3::X * 0.1, c + Vec3::X * 0.1, 0.33, n_seg, IRON);
        for sx in [-1.0f32, 1.0] {
            let n = Vec3::X * sx;
            let f = c + n * 0.101;
            let first = signs_lit.len();
            disc_facing(&mut signs_lit, f, n, 0.3, n_seg, WHITE);
            for v in &mut signs_lit.vertices[first..] {
                v.uv = (vec2(CLOCK[0], CLOCK[1]) + v.uv * vec2(CLOCK[2], CLOCK[3])) / 512.0;
            }
            ring(&mut brass, f, n, 0.31, 0.02, n_seg, BRASS_C);
            // Ten past ten.
            for (a, len, w) in [(PI / 3.0, 0.15f32, 0.028f32), (-PI / 3.0, 0.23, 0.02)] {
                let d = vec3(0.0, a.cos(), -sx * a.sin());
                bar(&mut iron, f + n * 0.006, f + n * 0.006 + d * len, 0.004, w, rgb(14, 14, 16));
            }
            halos.push((f + n * 0.05, 0.42, Color::new(1.0, 0.95, 0.8, 0.22)));
        }
    }

    bake.add(kit, tiled, tiles_tex);
    bake.add(kit, plain, None);
    bake.shiny(kit, iron, None, SATIN);
    bake.shiny(kit, brass, None, BRASS);
    bake.shiny(kit, wood, None, SATIN);
    bake.shiny(kit, joinery, wood_tex, VARNISH);
    bake.shiny(kit, enamel, None, VARNISH);
    bake.add(kit, signs_m, signs_tex);
    kit.add(signs_lit, signs_tex, Surface::UNLIT, Layer::Solid);
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);
    kit.add(glass, None, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Blended);

    // Pools of light: daylight at the foot of the stair, the lamps of the
    // kiosk and the ticket office, the headlamps on the track.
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
        pool(vec3(HX - 1.1, 0.006, 2.1), 1.5, 1.5, Color::new(0.62, 0.8, 1.0, 0.2));
        pool(vec3(-HX + 1.3, 0.006, 0.5), 0.9, 1.3, Color::new(1.0, 0.74, 0.4, 0.14));
        pool(vec3(FRONT + 1.5, PIT + 0.2, TRACK), 1.9, 1.3, Color::new(1.0, 0.9, 0.62, 0.3));
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The train at rest along the platform: riveted sides of oxblood and
/// cream, lit windows on the seats and the poles inside, sliding doors,
/// the cab's front with its headlamps past the middle of the platform.
fn train(
    kit: &mut Kit,
    quality: Quality,
    bake: &Bake,
    panel_tex: Option<usize>,
    signs_tex: Option<usize>,
    halos: &mut Vec<(Vec3, f32, Color)>,
) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let mut body = MeshBuilder::default();
    let mut trim = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut blind = MeshBuilder::default();
    const UV: f32 = 1.0 / 0.8;
    let lake = OXBLOOD;
    let cream = rgb(240, 226, 186);

    // The openings of the side, from the back: (from, to, a door?).
    let mut openings: Vec<(f32, f32, bool)> = Vec::new();
    let mut x = 1.42;
    while x > BACK + 2.0 {
        openings.push((x - 0.8, x, false));
        openings.push((x - 1.72, x - 0.92, false));
        openings.push((x - 3.09, x - 1.84, true));
        x -= 3.21;
    }
    // The cab's own door.
    openings.push((1.72, 2.32, true));
    openings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let door_top = HEAD + 0.08;
    let mut stops: Vec<f32> = vec![BACK, FRONT];
    for o in &openings {
        stops.extend([o.0, o.1]);
    }
    stops.sort_by(f32::total_cmp);
    let side_sheet =
        |mb: &mut MeshBuilder, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, c: Color| {
            let first = mb.len();
            let nx = ((x1 - x0) / 0.7).ceil().max(1.0) as u32;
            mb.grid(vec3(x0, y0, z), Vec3::X * (x1 - x0), Vec3::Y * (y1 - y0), nx, 1, c, 1.0);
            for v in &mut mb.vertices[first..] {
                v.uv = vec2(v.position.x, -v.position.y) * UV;
            }
        };
    for pair in stops.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        if x1 - x0 < 0.01 {
            continue;
        }
        let mid = (x0 + x1) / 2.0;
        let hole = openings.iter().find(|o| mid > o.0 && mid < o.1);
        let door = hole.is_some_and(|o| o.2);
        if !door {
            side_sheet(&mut body, x0, x1, 0.0, WAIST, SIDE, lake);
            // A gold line under the windows.
            side_sheet(
                &mut trim,
                x0,
                x1,
                WAIST - 0.05,
                WAIST - 0.03,
                SIDE + 0.004,
                rgb(226, 186, 90),
            );
            side_sheet(&mut body, x0, x1, HEAD, door_top, SIDE, cream);
        }
        if hole.is_none() {
            side_sheet(&mut body, x0, x1, WAIST, HEAD, SIDE, cream);
        }
        side_sheet(&mut body, x0, x1, door_top, CANT, SIDE, lake);
    }
    // The sole bar under the body and the rain strip over the doors.
    bar(
        &mut trim,
        vec3(BACK, -0.09, SIDE - 0.02),
        vec3(FRONT, -0.09, SIDE - 0.02),
        0.06,
        0.16,
        rgb(24, 22, 22),
    );
    bar(
        &mut trim,
        vec3(BACK, CANT, SIDE + 0.012),
        vec3(FRONT, CANT, SIDE + 0.012),
        0.03,
        0.03,
        rgb(40, 16, 14),
    );

    for &(x0, x1, door) in &openings {
        if x1 < -HX - 0.6 {
            continue;
        }
        if door {
            // Sliding leaves set back in the side, a window in each.
            let z = SIDE - 0.05;
            let leaves: &[(f32, f32)] = if x1 - x0 > 1.0 {
                &[(x0, (x0 + x1) / 2.0), ((x0 + x1) / 2.0, x1)]
            } else {
                &[(x0, x1)]
            };
            for &(a, b) in leaves {
                let (wa, wb) = (a + 0.1, b - 0.1);
                side_sheet(&mut body, a, b, 0.0, 0.92, z, shade(lake, 0.92));
                side_sheet(&mut body, a, b, 1.78, door_top, z, shade(lake, 0.92));
                side_sheet(&mut body, a, wa, 0.92, 1.78, z, shade(lake, 0.92));
                side_sheet(&mut body, wb, b, 0.92, 1.78, z, shade(lake, 0.92));
                side_sheet(
                    &mut glass,
                    wa,
                    wb,
                    0.92,
                    1.78,
                    z - 0.01,
                    Color::new(0.8, 0.9, 1.0, 0.12),
                );
                for (ya, yb) in [(0.92f32, 0.94f32), (1.76, 1.78)] {
                    side_sheet(&mut brass, wa, wb, ya, yb, z + 0.003, BRASS_C);
                }
                if detailed {
                    let hx = if (a - x0).abs() < 0.01 { b - 0.05 } else { a + 0.05 };
                    let hx = if leaves.len() == 1 { a + 0.06 } else { hx };
                    tube(
                        &mut brass,
                        vec3(hx, 0.95, z + 0.03),
                        vec3(hx, 1.3, z + 0.03),
                        0.01,
                        5,
                        BRASS_C,
                    );
                }
                bar(
                    &mut trim,
                    vec3(b, 0.0, z + 0.004),
                    vec3(b, door_top, z + 0.004),
                    0.004,
                    0.016,
                    rgb(16, 14, 14),
                );
            }
            // The reveals of the doorway.
            for xe in [x0, x1] {
                face(
                    &mut trim,
                    [
                        vec3(xe, 0.0, SIDE),
                        vec3(xe, 0.0, z),
                        vec3(xe, door_top, z),
                        vec3(xe, door_top, SIDE),
                    ],
                    Vec3::X * ((x0 + x1) / 2.0 - xe),
                    shade(lake, 0.6),
                );
            }
            face(
                &mut trim,
                [
                    vec3(x0, door_top, SIDE),
                    vec3(x1, door_top, SIDE),
                    vec3(x1, door_top, z),
                    vec3(x0, door_top, z),
                ],
                -Vec3::Y,
                shade(lake, 0.5),
            );
            // The step.
            bar(
                &mut brass,
                vec3(x0, 0.0, SIDE + 0.03),
                vec3(x1, 0.0, SIDE + 0.03),
                0.07,
                0.02,
                shade(BRASS_C, 0.8),
            );
        } else {
            // A window: a varnished frame and the glass.
            side_sheet(
                &mut glass,
                x0,
                x1,
                WAIST,
                HEAD,
                SIDE - 0.02,
                Color::new(0.8, 0.9, 1.0, 0.1),
            );
            let wood = rgb(120, 70, 34);
            for (ya, yb) in
                [(WAIST, WAIST + 0.035), (HEAD - 0.035, HEAD), (HEAD - 0.26, HEAD - 0.235)]
            {
                side_sheet(&mut trim, x0, x1, ya, yb, SIDE - 0.012, wood);
            }
            for (xa, xb) in [(x0, x0 + 0.035), (x1 - 0.035, x1)] {
                side_sheet(&mut trim, xa, xb, WAIST, HEAD, SIDE - 0.012, wood);
            }
        }
    }

    // The roof: a low arch of grey canvas with a raised deck along it.
    let n_arc = if detailed { 12 } else { 6 };
    let roof_c = rgb(92, 90, 86);
    let xs: Vec<f32> = {
        let n = ((FRONT - BACK) / 1.4).ceil() as u32;
        (0..=n).map(|k| BACK + (FRONT - BACK) * k as f32 / n as f32).collect()
    };
    let first = body.len() as u16;
    for &x in &xs {
        for j in 0..=n_arc {
            let a = j as f32 / n_arc as f32 * PI;
            let n = vec3(0.0, a.sin() / 0.45, a.cos() / 1.3).normalize_or_zero();
            let p = vec3(x, CANT + 0.45 * a.sin(), TRACK + 1.3 * a.cos());
            body.push(p, vec2(x, j as f32 * 0.3) * UV, n, roof_c);
        }
    }
    let row = n_arc as u16 + 1;
    for i in 0..xs.len() as u16 - 1 {
        for j in 0..n_arc as u16 {
            let k = first + i * row + j;
            body.indices.extend_from_slice(&[k, k + row, k + row + 1, k, k + row + 1, k + 1]);
        }
    }
    bar(
        &mut trim,
        vec3(BACK, CANT + 0.46, TRACK),
        vec3(FRONT - 0.5, CANT + 0.46, TRACK),
        0.7,
        0.1,
        rgb(74, 72, 70),
    );
    if medium {
        // Ventilators along the deck.
        let mut x = FRONT - 1.2;
        while x > -HX - 0.5 {
            for dz in [-0.36f32, 0.36] {
                boxy(
                    &mut trim,
                    vec3(x, CANT + 0.46, TRACK + dz),
                    vec3(0.4, 0.06, 0.03),
                    rgb(40, 38, 38),
                );
            }
            x -= 1.07;
        }
    }

    // The front: the cab's two windows either side of a narrow door, the
    // blind with the destination over it, two headlamps, buffers.
    {
        let x = FRONT;
        let zs = [-1.3f32, -1.06, -0.42, -0.3, 0.3, 0.42, 1.06, 1.3];
        for (k, pair) in zs.windows(2).enumerate() {
            let n = if k == 0 || k == 6 { 3 } else { 1 };
            for i in 0..n {
                let za = TRACK + pair[0] + (pair[1] - pair[0]) * i as f32 / n as f32;
                let zb = TRACK + pair[0] + (pair[1] - pair[0]) * (i + 1) as f32 / n as f32;
                let window = k == 1 || k == 5;
                let mut bands: Vec<(f32, f32, f32, f32, Color)> =
                    vec![(0.0, 0.0, WAIST, WAIST, lake)];
                if !window {
                    bands.push((WAIST, WAIST, HEAD, HEAD, cream));
                }
                bands.push((HEAD, HEAD, roof_y(za), roof_y(zb), cream));
                for (a0, b0, a1, b1, c) in bands {
                    let q = [vec3(x, b0, zb), vec3(x, a0, za), vec3(x, a1, za), vec3(x, b1, zb)];
                    let uv = |v: Vec3| vec2(v.z, -v.y) * UV;
                    let i: Vec<u16> = q.iter().map(|p| body.push(*p, uv(*p), Vec3::X, c)).collect();
                    body.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                }
                if window {
                    let dark = rgb(22, 26, 30);
                    face(
                        &mut trim,
                        [
                            vec3(x - 0.02, WAIST, za),
                            vec3(x - 0.02, WAIST, zb),
                            vec3(x - 0.02, HEAD, zb),
                            vec3(x - 0.02, HEAD, za),
                        ],
                        Vec3::X,
                        dark,
                    );
                }
            }
        }
        // The door between the windows, a gold line, the frames.
        for z in [-0.3f32, 0.3] {
            bar(
                &mut trim,
                vec3(x + 0.004, 0.0, TRACK + z),
                vec3(x + 0.004, 1.95, TRACK + z),
                0.014,
                0.006,
                rgb(40, 14, 12),
            );
        }
        bar(
            &mut trim,
            vec3(x + 0.004, 1.95, TRACK - 0.3),
            vec3(x + 0.004, 1.95, TRACK + 0.3),
            0.006,
            0.014,
            rgb(40, 14, 12),
        );
        bar(
            &mut trim,
            vec3(x + 0.004, WAIST - 0.04, TRACK - 1.3),
            vec3(x + 0.004, WAIST - 0.04, TRACK + 1.3),
            0.004,
            0.02,
            rgb(226, 186, 90),
        );
        for zc in [-0.74f32, 0.74] {
            for (dy, dz, h, w) in [
                (WAIST, 0.0f32, 0.03f32, 0.67f32),
                (HEAD, 0.0, 0.03, 0.67),
                ((WAIST + HEAD) / 2.0, -0.32, HEAD - WAIST, 0.03),
                ((WAIST + HEAD) / 2.0, 0.32, HEAD - WAIST, 0.03),
            ] {
                boxy(
                    &mut trim,
                    vec3(x + 0.006, dy, TRACK + zc + dz),
                    vec3(0.012, h, w),
                    rgb(120, 70, 34),
                );
            }
        }
        boxy(&mut trim, vec3(x + 0.03, 2.13, TRACK), vec3(0.06, 0.22, 0.96), rgb(30, 14, 12));
        decal(
            &mut blind,
            vec3(x + 0.062, 2.13, TRACK),
            Vec3::X,
            0.88,
            0.11,
            STRIP,
            rgb(255, 236, 190),
        );
        for sz in [-1.0f32, 1.0] {
            let c = vec3(x + 0.05, 0.6, TRACK + sz * 0.82);
            tube(&mut brass, c - Vec3::X * 0.06, c + Vec3::X * 0.05, 0.13, 14, BRASS_C);
            disc_facing(&mut glow, c + Vec3::X * 0.052, Vec3::X, 0.115, 14, rgb(255, 246, 214));
            halos.push((c + Vec3::X * 0.1, 0.5, Color::new(1.0, 0.92, 0.7, 0.6)));
            // A buffer under each lamp.
            let b = vec3(x, -0.2, TRACK + sz * 0.82);
            tube(&mut trim, b, b + Vec3::X * 0.3, 0.06, 8, rgb(30, 28, 28));
            tube(&mut trim, b + Vec3::X * 0.3, b + Vec3::X * 0.34, 0.17, 12, rgb(44, 42, 42));
            disc_facing(&mut trim, b + Vec3::X * 0.34, Vec3::X, 0.17, 12, rgb(70, 68, 66));
        }
        boxy(&mut trim, vec3(x - 0.02, -0.2, TRACK), vec3(0.2, 0.26, 2.56), rgb(120, 20, 16));
        boxy(&mut trim, vec3(x + 0.18, -0.26, TRACK), vec3(0.3, 0.14, 0.2), rgb(26, 24, 24));
        // The leading bogie: its frame and wheels.
        if medium {
            let wheel_y = PIT + 0.18 + 0.4;
            for ax in [0.55f32, 1.95] {
                for dz in [-0.72f32, 0.72] {
                    let c = vec3(x - ax, wheel_y, TRACK + dz);
                    tube(
                        &mut trim,
                        c - Vec3::Z * 0.06,
                        c + Vec3::Z * 0.06,
                        0.4,
                        16,
                        rgb(40, 38, 38),
                    );
                    for s in [-1.0f32, 1.0] {
                        disc_facing(
                            &mut trim,
                            c + Vec3::Z * 0.06 * s,
                            Vec3::Z * s,
                            0.4,
                            16,
                            rgb(56, 52, 50),
                        );
                    }
                }
            }
            for dz in [-0.86f32, 0.86] {
                bar(
                    &mut trim,
                    vec3(x - 2.4, wheel_y + 0.05, TRACK + dz),
                    vec3(x - 0.1, wheel_y + 0.05, TRACK + dz),
                    0.05,
                    0.2,
                    rgb(26, 24, 24),
                );
            }
        }
    }
    bake.shiny(kit, body, panel_tex, (0.6, 50.0, 0.3));
    bake.shiny(kit, trim, None, SATIN);
    bake.shiny(kit, brass, None, BRASS);
    kit.add(blind, signs_tex, Surface::UNLIT, Layer::Solid);
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);

    // Inside: lit by its own row of lamps under the roof.
    let lamp_xs: Vec<f32> = (0..7).map(|k| 0.9 - k as f32 * 1.35).collect();
    let lights = lamp_xs
        .iter()
        .map(|&x| light(vec3(x, 2.2, TRACK), vec3(1.0, 0.86, 0.6), 1.5, false))
        .collect();
    let lit = Lighting::new(quality, lights, vec3(0.4, 0.34, 0.26), vec2(0.5, 0.3), 2.3);
    let car = Bake { lit, gloss: detailed, mirror: false, ao: |_| 0.9 };
    let mut inside = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut lamps = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let far = SIDE - 2.54;
    let end = -HX - 1.0;
    let cab = 1.5;
    // The floor, the far side, the ceiling, the cab's partition.
    sheet(
        &mut inside,
        vec3(end, 0.03, SIDE - 0.03),
        Vec3::X * (cab - end),
        Vec3::Z * (far - SIDE + 0.03),
        1.2,
        rgb(110, 70, 44),
        1.0,
    );
    sheet(
        &mut inside,
        vec3(end, 0.03, far),
        Vec3::X * (cab - end),
        Vec3::Y * (WAIST - 0.03),
        1.2,
        rgb(130, 78, 40),
        1.0,
    );
    sheet(
        &mut inside,
        vec3(end, WAIST, far),
        Vec3::X * (cab - end),
        Vec3::Y * (CANT - WAIST),
        1.2,
        rgb(236, 224, 190),
        1.0,
    );
    for pair in [end, -3.5, -1.0, cab].windows(2) {
        let n_in = 6;
        for j in 0..n_in {
            let p = |x: f32, j: u32| {
                let a = j as f32 / n_in as f32 * PI;
                vec3(x, CANT + 0.38 * a.sin(), TRACK + 1.27 * a.cos())
            };
            face(
                &mut inside,
                [p(pair[0], j), p(pair[1], j), p(pair[1], j + 1), p(pair[0], j + 1)],
                -Vec3::Y,
                rgb(240, 232, 206),
            );
        }
    }
    face(
        &mut inside,
        [vec3(cab, 0.03, SIDE), vec3(cab, 0.03, far), vec3(cab, CANT, far), vec3(cab, CANT, SIDE)],
        -Vec3::X,
        rgb(150, 92, 48),
    );
    boxy(&mut inside, vec3(cab - 0.01, 1.42, TRACK), vec3(0.01, 0.7, 0.5), rgb(30, 30, 34));
    // The cab is dark behind its windows.
    let unlit = rgb(16, 15, 15);
    face(
        &mut dark,
        [
            vec3(cab + 0.02, 0.03, SIDE - 0.03),
            vec3(cab + 0.02, 0.03, far),
            vec3(cab + 0.02, CANT, far),
            vec3(cab + 0.02, CANT, SIDE - 0.03),
        ],
        Vec3::X,
        unlit,
    );
    face(
        &mut dark,
        [
            vec3(cab, 0.03, SIDE - 0.03),
            vec3(FRONT, 0.03, SIDE - 0.03),
            vec3(FRONT, 0.03, far),
            vec3(cab, 0.03, far),
        ],
        Vec3::Y,
        unlit,
    );
    for &(x0, x1, door) in &openings {
        if x1 < end {
            continue;
        }
        if door {
            if x1 - x0 < 1.0 {
                continue;
            }
            // The far doors, shut, and a pole each side of the doorway.
            boxy(
                &mut inside,
                vec3((x0 + x1) / 2.0, 1.0, far + 0.012),
                vec3(x1 - x0, 1.9, 0.02),
                rgb(92, 50, 26),
            );
            for xw in [x0 + 0.32, x1 - 0.32] {
                boxy(
                    &mut inside,
                    vec3(xw, 1.35, far + 0.026),
                    vec3(0.4, 0.82, 0.01),
                    rgb(14, 16, 20),
                );
            }
            for xp in [x0 - 0.04, x1 + 0.04] {
                for z in [SIDE - 0.5, far + 0.5] {
                    tube(&mut metal, vec3(xp, 0.03, z), vec3(xp, 2.28, z), 0.017, 6, BRASS_C);
                }
            }
        } else {
            // The far window, black with the tunnel's wall.
            boxy(
                &mut inside,
                vec3((x0 + x1) / 2.0, (WAIST + HEAD) / 2.0, far + 0.012),
                vec3(x1 - x0, HEAD - WAIST, 0.02),
                rgb(14, 16, 20),
            );
            boxy(
                &mut inside,
                vec3((x0 + x1) / 2.0, WAIST - 0.01, far + 0.02),
                vec3(x1 - x0 + 0.06, 0.03, 0.04),
                rgb(120, 70, 34),
            );
        }
    }
    // Seats along both sides between the doors, in green moquette.
    let moquette = rgb(40, 96, 70);
    let mut x = 1.42;
    while x > end {
        let (x1, x0) = (x, (x - 1.72).max(end));
        let mid = (x0 + x1) / 2.0;
        for (z, s) in [(far, 1.0f32), (SIDE - 0.03, -1.0)] {
            boxy(
                &mut inside,
                vec3(mid, 0.24, z + s * 0.24),
                vec3(x1 - x0, 0.42, 0.48),
                rgb(96, 58, 30),
            );
            boxy(
                &mut inside,
                vec3(mid, 0.49, z + s * 0.26),
                vec3(x1 - x0 - 0.04, 0.09, 0.46),
                moquette,
            );
            if s > 0.0 {
                boxy(
                    &mut inside,
                    vec3(mid, 0.76, z + 0.05),
                    vec3(x1 - x0 - 0.04, 0.44, 0.09),
                    moquette,
                );
            }
            for xe in [x0 + 0.015, x1 - 0.015] {
                boxy(
                    &mut inside,
                    vec3(xe, 0.5, z + s * 0.24),
                    vec3(0.03, 0.56, 0.48),
                    rgb(120, 70, 34),
                );
            }
        }
        x -= 3.21;
    }
    // The rails overhead with their straps, and the lamps.
    for z in [TRACK - 0.62, TRACK + 0.62] {
        tube(&mut metal, vec3(end, 1.98, z), vec3(cab, 1.98, z), 0.014, 5, BRASS_C);
        if detailed {
            let mut x = cab - 0.4;
            while x > -HX {
                boxy(&mut inside, vec3(x, 1.86, z), vec3(0.02, 0.22, 0.012), rgb(70, 44, 26));
                boxy(&mut inside, vec3(x, 1.73, z), vec3(0.08, 0.06, 0.014), rgb(70, 44, 26));
                x -= 0.42;
            }
        }
    }
    for &x in &lamp_xs {
        ball(&mut lamps, vec3(x, CANT + 0.3, TRACK), 0.06, 8, rgb(255, 236, 190));
        if x > -HX {
            metal.lathe(
                vec3(x, CANT + 0.33, TRACK),
                &[(0.0, 0.05), (0.03, 0.02), (0.05, 0.015)],
                8,
                BRASS_C,
            );
        }
    }
    car.add(kit, inside, None);
    car.shiny(kit, metal, None, BRASS);
    kit.add(lamps, None, Surface::UNLIT, Layer::Solid);
    kit.add(dark, None, Surface::UNLIT, Layer::Solid);
    kit.add(glass, None, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Blended);
}

/// The stair up to the street in the right-hand wall: stone steps between
/// tiled walls, brass handrails, daylight at the top.
#[allow(clippy::too_many_arguments)]
fn stair(
    kit: &mut Kit,
    bake: &Bake,
    tiles_tex: Option<usize>,
    plain: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    signs_lit: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    cell: f32,
    detailed: bool,
) {
    const STEPS: usize = 13;
    const RISER: f32 = 0.165;
    const TREAD: f32 = 0.29;
    let (za, zb) = STAIR;
    let foot = HX + 0.35;
    let top_x = foot + STEPS as f32 * TREAD;
    let top_y = STEPS as f32 * RISER;
    let far = top_x + 0.9;
    let mut walls = MeshBuilder::default();
    // The daylight is at the top: the stair is lit by its own bake, with
    // no darkening for being outside the room.
    let lit_stair = |mb: &mut MeshBuilder| {
        mb.bake(|p, n| {
            let t = bake.lit.at(p, n);
            let up = smooth(HX, far, p.x);
            let k = (0.8 + 1.6 * up) / box_ao(p);
            let f = |t: f32| 1.0 - (1.0 - t.min(0.9995)).powf(k);
            vec3(f(t.x), f(t.y), f(t.z)) + Vec3::splat(0.22 * up * up)
        });
    };
    let stone = rgb(206, 198, 180);
    let mut steps = MeshBuilder::default();
    sheet(
        &mut steps,
        vec3(HX, 0.001, zb),
        Vec3::X * (foot - HX),
        Vec3::Z * (za - zb),
        1.0,
        stone,
        1.0,
    );
    for k in 0..STEPS {
        let (x, y) = (foot + k as f32 * TREAD, k as f32 * RISER);
        face(
            &mut steps,
            [vec3(x, y, za), vec3(x, y, zb), vec3(x, y + RISER, zb), vec3(x, y + RISER, za)],
            -Vec3::X,
            shade(stone, 0.8),
        );
        face(
            &mut steps,
            [
                vec3(x, y + RISER, za),
                vec3(x, y + RISER, zb),
                vec3(x + TREAD, y + RISER, zb),
                vec3(x + TREAD, y + RISER, za),
            ],
            Vec3::Y,
            stone,
        );
        // A brass nosing on each step.
        face(
            &mut steps,
            [
                vec3(x - 0.004, y + RISER - 0.03, za),
                vec3(x - 0.004, y + RISER - 0.03, zb),
                vec3(x - 0.004, y + RISER + 0.002, zb),
                vec3(x - 0.004, y + RISER + 0.002, za),
            ],
            -Vec3::X,
            shade(BRASS_C, 0.85),
        );
    }
    sheet(
        &mut steps,
        vec3(top_x, top_y, zb),
        Vec3::X * (far - top_x),
        Vec3::Z * (za - zb),
        1.0,
        stone,
        1.0,
    );
    lit_stair(&mut steps);
    kit.add(steps, None, Surface::UNLIT, Layer::Solid);
    // The walls (a green dado climbing with the steps) and the ceiling.
    let slope = RISER / TREAD;
    for (z, n) in [(za, Vec3::Z), (zb, -Vec3::Z)] {
        let nx = ((far - HX) / (cell * 1.5)).ceil() as u32;
        for i in 0..nx {
            let x0 = HX + (far - HX) * i as f32 / nx as f32;
            let x1 = HX + (far - HX) * (i + 1) as f32 / nx as f32;
            let ground = |x: f32| ((x - foot) * slope).clamp(0.0, top_y);
            let roof = |x: f32| STAIR_H + ((x - HX) * slope).min(top_y + 0.4);
            for (lo, hi, c) in [(0.0f32, 1.05f32, GREEN), (1.05, 1.12, OCHRE), (1.12, 9.0, WHITE)] {
                let y = |x: f32, v: f32| (ground(x) + v).min(roof(x));
                let q = [
                    vec3(x0, y(x0, lo), z),
                    vec3(x1, y(x1, lo), z),
                    vec3(x1, y(x1, hi), z),
                    vec3(x0, y(x0, hi), z),
                ];
                let i: Vec<u16> =
                    q.iter().map(|p| walls.push(*p, vec2(p.x, p.y) * TILE, n, c)).collect();
                walls.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
            let q = [
                vec3(x0, roof(x0), za),
                vec3(x1, roof(x1), za),
                vec3(x1, roof(x1), zb),
                vec3(x0, roof(x0), zb),
            ];
            let n = vec3(slope, -1.0, 0.0).normalize();
            let i: Vec<u16> =
                q.iter().map(|p| walls.push(*p, vec2(p.x, p.z) * TILE, n, WHITE)).collect();
            walls.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        // The handrail on its brackets.
        let rail = |x: f32| vec3(x, (x - foot) * slope + 0.95, z + n.z * 0.07);
        tube(brass, rail(foot - 0.2), rail(top_x), 0.02, 8, BRASS_C);
        for k in 0..4 {
            let x = foot + 0.2 + k as f32 * 1.05;
            tube(brass, rail(x), rail(x) - n * 0.07 - Vec3::Y * 0.05, 0.008, 5, BRASS_C);
        }
    }
    lit_stair(&mut walls);
    kit.add(walls, tiles_tex, Surface::UNLIT, Layer::Solid);
    // The street's daylight over the top step.
    let (lo, hi) = (rgb(255, 250, 232), rgb(170, 208, 255));
    let first = glow.len();
    glow.quad(
        [
            vec3(far, top_y, zb),
            vec3(far, top_y, za),
            vec3(far, top_y + 3.2, za),
            vec3(far, top_y + 3.2, zb),
        ],
        [Vec2::ZERO; 4],
        lo,
    );
    for v in &mut glow.vertices[first + 2..] {
        v.color = [(hi.r * 255.0) as u8, (hi.g * 255.0) as u8, (hi.b * 255.0) as u8, 255];
    }
    // The opening's frame of green tiles, and the lit sign over it.
    let x = HX - 0.03;
    for z in [za - 0.08, zb + 0.08] {
        boxy(plain, vec3(x, STAIR_H / 2.0, z), vec3(0.06, STAIR_H, 0.16), GREEN);
    }
    boxy(plain, vec3(x, STAIR_H + 0.08, (za + zb) / 2.0), vec3(0.06, 0.16, zb - za + 0.32), GREEN);
    boxy(
        plain,
        vec3(x - 0.01, STAIR_H + 0.19, (za + zb) / 2.0),
        vec3(0.08, 0.06, zb - za + 0.4),
        OCHRE,
    );
    let sign = vec3(HX - 0.05, STAIR_H + 0.47, (za + zb) / 2.0);
    boxy(plain, sign, vec3(0.1, 0.34, 1.56), rgb(20, 30, 26));
    decal(signs_lit, sign - Vec3::X * 0.052, -Vec3::X, 1.47, 0.279, ARROW, rgb(255, 244, 220));
    if detailed {
        for dz in [-0.6f32, 0.6] {
            tube(
                brass,
                sign + vec3(-0.02, 0.17, dz),
                sign + vec3(-0.02, 0.3, dz),
                0.008,
                5,
                BRASS_C,
            );
        }
    }
}

/// The ticket office against the left wall: panelled oak, a counter, a
/// brass grille between two lit panes, a sign board under a cornice.
#[allow(clippy::too_many_arguments)]
fn booth(
    joinery: &mut MeshBuilder,
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    signs_lit: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    glass: &mut MeshBuilder,
    detailed: bool,
) {
    let (zc, half, deep) = (0.5f32, 1.2f32, 0.64f32);
    let front = -HX + deep;
    let at = |out: f32, y: f32, z: f32| vec3(-HX + out, y, zc + z);
    // The base, panelled, and the counter on it.
    joinery.cuboid(at(deep / 2.0, 0.5, 0.0), vec3(deep, 1.0, 2.0 * half), 0.0, OAK, 2.0);
    for k in 0..4 {
        let z = -0.9 + k as f32 * 0.6;
        boxy(wood, at(deep + 0.006, 0.52, z), vec3(0.012, 0.66, 0.46), shade(OAK, 0.7));
        boxy(wood, at(deep + 0.012, 0.52, z), vec3(0.012, 0.5, 0.3), shade(OAK, 0.92));
    }
    boxy(wood, at(deep + 0.01, 0.06, 0.0), vec3(0.03, 0.12, 2.0 * half + 0.04), shade(OAK, 0.55));
    joinery.cuboid(
        at(deep / 2.0 + 0.06, 1.025, 0.0),
        vec3(deep + 0.12, 0.05, 2.0 * half + 0.1),
        0.0,
        shade(OAK, 1.15),
        2.0,
    );
    bar(
        brass,
        at(deep + 0.125, 1.03, -half - 0.05),
        at(deep + 0.125, 1.03, half + 0.05),
        0.012,
        0.03,
        BRASS_C,
    );
    // The posts, the head and the cornice.
    for z in [-half + 0.05, -0.42, 0.42, half - 0.05] {
        joinery.cuboid(at(deep - 0.05, 1.6, z), vec3(0.1, 1.1, 0.1), 0.0, OAK, 2.0);
    }
    for sz in [-1.0f32, 1.0] {
        joinery.cuboid(
            at(deep / 2.0, 1.6, sz * (half - 0.02)),
            vec3(deep, 1.1, 0.04),
            0.0,
            OAK,
            2.0,
        );
    }
    joinery.cuboid(
        at(deep / 2.0, 2.3, 0.0),
        vec3(deep, 0.34, 2.0 * half),
        0.0,
        shade(OAK, 0.9),
        2.0,
    );
    joinery.cuboid(
        at(deep / 2.0 + 0.04, 2.5, 0.0),
        vec3(deep + 0.08, 0.07, 2.0 * half + 0.16),
        0.0,
        shade(OAK, 1.1),
        2.0,
    );
    joinery.cuboid(
        at(deep / 2.0 + 0.02, 2.56, 0.0),
        vec3(deep + 0.04, 0.05, 2.0 * half + 0.08),
        0.0,
        OAK,
        2.0,
    );
    decal(signs_lit, vec3(front + 0.004, 2.3, zc), Vec3::X, 1.9, 0.237, STRIP, rgb(255, 240, 210));
    // Inside: a warm back wall with racks of tickets, a desk lamp.
    face(
        glow,
        [at(0.02, 1.05, -half), at(0.02, 1.05, half), at(0.02, 2.14, half), at(0.02, 2.14, -half)],
        Vec3::X,
        rgb(150, 104, 56),
    );
    if detailed {
        for row in 0..3 {
            for k in 0..9 {
                let c = [
                    rgb(214, 190, 120),
                    rgb(170, 200, 160),
                    rgb(220, 150, 120),
                    rgb(160, 180, 214),
                ][(k + row * 3) % 4];
                let z = -0.36 + k as f32 * 0.09;
                boxy(glow, at(0.03, 1.5 + row as f32 * 0.16, z), vec3(0.02, 0.12, 0.07), c);
            }
        }
    }
    glow.lathe(
        at(0.3, 1.18, -0.25),
        &[(0.0, 0.11), (0.06, 0.06), (0.08, 0.02)],
        10,
        rgb(60, 190, 120),
    );
    tube(brass, at(0.3, 1.05, -0.25), at(0.3, 1.2, -0.25), 0.008, 5, BRASS_C);
    // The two side panes, frosted and lit from within.
    for sz in [-1.0f32, 1.0] {
        let z = sz * 0.78;
        let first = glow.len();
        face(
            glow,
            [
                at(deep - 0.05, 1.07, z - 0.3),
                at(deep - 0.05, 1.07, z + 0.3),
                at(deep - 0.05, 2.12, z + 0.3),
                at(deep - 0.05, 2.12, z - 0.3),
            ],
            Vec3::X,
            rgb(255, 214, 140),
        );
        for v in &mut glow.vertices[first..] {
            if v.position.y < 1.5 {
                v.color = [226, 170, 96, 255];
            }
        }
        // Glazing bars over them.
        boxy(wood, at(deep - 0.04, 1.6, z), vec3(0.02, 1.06, 0.025), OAK);
        for y in [1.42f32, 1.78] {
            boxy(wood, at(deep - 0.04, y, z), vec3(0.02, 0.025, 0.6), OAK);
        }
    }
    // The grille: brass bars over an arched hatch.
    let bars = if detailed { 13 } else { 7 };
    for k in 0..bars {
        let z = -0.34 + 0.68 * k as f32 / (bars - 1) as f32;
        let hatch = 1.07 + (0.2 * 0.2 - z * z).max(0.0).sqrt() * 1.1;
        tube(brass, at(deep - 0.05, hatch, z), at(deep - 0.05, 2.12, z), 0.008, 5, BRASS_C);
    }
    for y in [1.5f32, 1.82, 2.1] {
        bar(brass, at(deep - 0.05, y, -0.37), at(deep - 0.05, y, 0.37), 0.012, 0.016, BRASS_C);
    }
    let mut prev = at(deep - 0.05, 1.07, -0.2);
    for k in 1..=8 {
        let a = k as f32 / 8.0 * PI;
        let p = at(deep - 0.05, 1.07 + 0.22 * a.sin(), -0.2 * a.cos());
        tube(brass, prev, p, 0.01, 5, BRASS_C);
        prev = p;
    }
    face(
        glass,
        [
            at(deep - 0.07, 1.07, -0.37),
            at(deep - 0.07, 1.07, 0.37),
            at(deep - 0.07, 2.12, 0.37),
            at(deep - 0.07, 2.12, -0.37),
        ],
        Vec3::X,
        Color::new(0.9, 0.95, 1.0, 0.08),
    );
    // A little brass plate on the counter and the sign's lamp.
    boxy(brass, at(deep + 0.02, 1.06, 0.0), vec3(0.16, 0.012, 0.3), shade(BRASS_C, 0.9));
}

/// The newsstand against the platform's wall: an oak cabinet with papers
/// on its counter, magazines on its racks, a striped pelmet.
#[allow(clippy::too_many_arguments)]
fn kiosk(
    joinery: &mut MeshBuilder,
    wood: &mut MeshBuilder,
    signs: &mut MeshBuilder,
    signs_lit: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    at: Vec3,
    medium: bool,
) {
    let (half, deep) = (1.0f32, 0.5f32);
    let p = |x: f32, y: f32, out: f32| at + vec3(x, y, -out);
    // The base and its counter, the sides, the back, the roof.
    joinery.cuboid(p(0.0, 0.46, deep / 2.0), vec3(2.0 * half, 0.92, deep), 0.0, OAK, 2.0);
    joinery.cuboid(
        p(0.0, 0.94, deep / 2.0 + 0.04),
        vec3(2.0 * half + 0.06, 0.04, deep + 0.08),
        0.0,
        shade(OAK, 1.15),
        2.0,
    );
    for sx in [-1.0f32, 1.0] {
        joinery.cuboid(
            p(sx * (half - 0.03), 1.6, deep / 2.0),
            vec3(0.06, 1.3, deep),
            0.0,
            OAK,
            2.0,
        );
    }
    face(
        glow,
        [p(half, 0.96, 0.03), p(-half, 0.96, 0.03), p(-half, 2.2, 0.03), p(half, 2.2, 0.03)],
        -Vec3::Z,
        rgb(120, 82, 46),
    );
    joinery.cuboid(
        p(0.0, 2.33, deep / 2.0),
        vec3(2.0 * half, 0.26, deep),
        0.0,
        shade(OAK, 0.9),
        2.0,
    );
    joinery.cuboid(
        p(0.0, 2.49, deep / 2.0 + 0.03),
        vec3(2.0 * half + 0.12, 0.06, deep + 0.1),
        0.0,
        shade(OAK, 1.1),
        2.0,
    );
    decal(signs_lit, p(0.0, 2.34, deep + 0.004), -Vec3::Z, 1.7, 0.212, STRIP, rgb(255, 240, 210));
    // The pelmet: scallops of green and cream canvas.
    let n = 10;
    for k in 0..n {
        let x0 = -half + 2.0 * half * k as f32 / n as f32;
        let x1 = -half + 2.0 * half * (k + 1) as f32 / n as f32;
        let c = if k % 2 == 0 { rgb(30, 110, 80) } else { rgb(240, 230, 200) };
        let (yt, yb, o) = (2.2, 2.04, deep + 0.012);
        let q = [p(x1, yb + 0.03, o), p(x0, yb + 0.03, o), p(x0, yt, o), p(x1, yt, o)];
        face(wood, q, -Vec3::Z, c);
        let tip = p((x0 + x1) / 2.0, yb - 0.03, o);
        let i = [
            wood.push(p(x1, yb + 0.03, o), Vec2::ZERO, -Vec3::Z, c),
            wood.push(p(x0, yb + 0.03, o), Vec2::ZERO, -Vec3::Z, c),
            wood.push(tip, Vec2::ZERO, -Vec3::Z, c),
        ];
        wood.indices.extend_from_slice(&i);
    }
    // Magazines on the back wall and on the rack under the counter.
    for (y, h) in [(1.22f32, 0.4f32), (1.72, 0.4)] {
        decal(
            signs_lit,
            p(0.0, y, 0.05),
            -Vec3::Z,
            1.8,
            h,
            [MAGS[0], MAGS[1] + (y - 1.22) * 172.0, MAGS[2], 86.0],
            rgb(255, 232, 196),
        );
        boxy(wood, p(0.0, y - h / 2.0 - 0.015, 0.07), vec3(1.84, 0.02, 0.06), OAK);
    }
    let lean = vec3(0.0, 0.0, 0.1);
    let c = p(0.0, 0.5, deep + 0.06);
    let (r, u) = (Vec3::X * 0.9, (Vec3::Y * 0.3 + lean).normalize() * 0.3);
    signs.quad(
        [c + r - u, c - r - u, c - r + u, c + r + u],
        {
            let (u0, u1) = (MAGS[0] / 512.0, (MAGS[0] + MAGS[2]) / 512.0);
            let (v0, v1) = (MAGS[1] / 512.0, (MAGS[1] + 86.0) / 512.0);
            [vec2(u0, v1), vec2(u1, v1), vec2(u1, v0), vec2(u0, v0)]
        },
        WHITE,
    );
    boxy(wood, p(0.0, 0.2, deep + 0.1), vec3(1.86, 0.03, 0.08), shade(OAK, 0.8));
    // Piles of newspapers on the counter, a brass bowl for the coins.
    if medium {
        for (x, n) in [(-0.7f32, 5), (-0.36, 3), (0.5, 6), (0.8, 2)] {
            for k in 0..n {
                let tone = 0.86 + 0.1 * hash(k, (x * 10.0) as i32, 5);
                let c = Color::new(tone, tone * 0.97, tone * 0.88, 1.0);
                let dx = (hash(k, 3, 9) - 0.5) * 0.02;
                boxy(
                    wood,
                    p(x + dx, 0.972 + k as f32 * 0.022, deep - 0.18),
                    vec3(0.28, 0.02, 0.36),
                    c,
                );
            }
        }
        brass.lathe(
            p(0.08, 0.96, deep - 0.14),
            &[(0.0, 0.04), (0.012, 0.075), (0.04, 0.095), (0.045, 0.09), (0.016, 0.07)],
            12,
            BRASS_C,
        );
    }
    // Its lamp.
    tube(brass, p(0.0, 2.2, deep - 0.15), p(0.0, 2.04, deep - 0.15), 0.006, 5, BRASS_C);
    ball(glow, p(0.0, 1.97, deep - 0.15), 0.07, 10, rgb(255, 232, 180));
}

/// A penny weighing machine: a red iron pillar on a foot plate, a dial.
fn weighing_machine(
    enamel: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    signs: &mut MeshBuilder,
    at: Vec3,
    segs: u32,
) {
    let red = rgb(150, 24, 22);
    boxy(enamel, at + vec3(0.0, 0.05, -0.12), vec3(0.42, 0.1, 0.62), rgb(36, 34, 34));
    boxy(brass, at + vec3(0.0, 0.105, -0.2), vec3(0.36, 0.012, 0.4), shade(BRASS_C, 0.8));
    enamel.lathe(
        at + vec3(0.0, 0.1, 0.12),
        &[(0.0, 0.13), (0.05, 0.13), (0.1, 0.08), (0.9, 0.065), (0.95, 0.1), (1.0, 0.07)],
        segs,
        red,
    );
    let head = at + vec3(0.0, 1.38, 0.12);
    tube(enamel, head - Vec3::Z * 0.09, head + Vec3::Z * 0.09, 0.25, segs + 8, red);
    let first = signs.len();
    disc_facing(signs, head - Vec3::Z * 0.091, -Vec3::Z, 0.21, segs + 8, WHITE);
    for v in &mut signs.vertices[first..] {
        v.uv = (vec2(CLOCK[0], CLOCK[1]) + v.uv * vec2(CLOCK[2], CLOCK[3])) / 512.0;
    }
    ring(brass, head - Vec3::Z * 0.09, -Vec3::Z, 0.225, 0.02, segs + 8, BRASS_C);
    let needle = head - Vec3::Z * 0.097;
    bar(enamel, needle, needle + vec3(-0.11, 0.13, 0.0), 0.004, 0.014, rgb(170, 20, 16));
    // The coin slot.
    boxy(brass, at + vec3(0.0, 1.02, 0.045), vec3(0.08, 0.1, 0.02), BRASS_C);
}

/// A chocolate machine: a tall green iron case on legs, glass columns of
/// bars, brass drawers.
fn vending_machine(
    enamel: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    at: Vec3,
) {
    let green = rgb(22, 84, 62);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        boxy(enamel, at + vec3(sx * 0.2, 0.22, sz * 0.12), vec3(0.04, 0.44, 0.04), rgb(24, 22, 22));
    }
    boxy(enamel, at + vec3(0.0, 1.06, 0.0), vec3(0.5, 1.24, 0.32), green);
    boxy(enamel, at + vec3(0.0, 1.72, 0.0), vec3(0.56, 0.08, 0.36), shade(green, 0.8));
    enamel.lathe(
        at + vec3(0.0, 1.76, 0.0),
        &[(0.0, 0.2), (0.05, 0.16), (0.1, 0.05), (0.14, 0.03), (0.16, 0.0)],
        4,
        green,
    );
    // Three glass columns with bars of chocolate in coloured wrappers.
    for k in 0..3 {
        let x = -0.15 + k as f32 * 0.15;
        boxy(glow, at + vec3(x, 1.28, -0.161), vec3(0.11, 0.6, 0.004), rgb(250, 236, 200));
        for j in 0..7 {
            let c = [rgb(170, 40, 36), rgb(60, 80, 150), rgb(214, 160, 60)][(k + j / 3) % 3];
            boxy(glow, at + vec3(x, 1.02 + j as f32 * 0.08, -0.165), vec3(0.09, 0.06, 0.004), c);
        }
        boxy(brass, at + vec3(x, 0.82, -0.17), vec3(0.11, 0.09, 0.03), BRASS_C);
        ball(brass, at + vec3(x, 0.82, -0.19), 0.016, 6, BRASS_C);
    }
    boxy(brass, at + vec3(0.0, 1.63, -0.165), vec3(0.4, 0.05, 0.006), BRASS_C);
}

/// A porter's trolley with two trunks and a hat box.
fn luggage(wood: &mut MeshBuilder, iron: &mut MeshBuilder, brass: &mut MeshBuilder, at: Vec3) {
    let trunk =
        |wood: &mut MeshBuilder, brass: &mut MeshBuilder, c: Vec3, s: Vec3, color: Color| {
            boxy(wood, c, s, color);
            for dx in [-0.3f32, 0.3] {
                boxy(
                    wood,
                    c + Vec3::X * dx * s.x,
                    s * vec3(0.0, 1.0, 1.0) + vec3(0.05, 0.012, 0.012),
                    shade(color, 0.55),
                );
            }
            boxy(brass, c - Vec3::Z * (s.z / 2.0 + 0.004), vec3(0.06, 0.05, 0.008), BRASS_C);
        };
    // The trolley: a flat bed on two wheels, its handle against the wall.
    bar(iron, at + vec3(-0.5, 0.2, 0.0), at + vec3(0.5, 0.2, 0.0), 0.5, 0.03, rgb(60, 44, 30));
    for sz in [-1.0f32, 1.0] {
        let c = at + vec3(0.3, 0.14, sz * 0.27);
        tube(iron, c - Vec3::Z * 0.02, c + Vec3::Z * 0.02, 0.14, 12, rgb(30, 28, 28));
        disc_facing(iron, c + Vec3::Z * 0.02 * sz, Vec3::Z * sz, 0.14, 12, rgb(50, 46, 44));
        bar(
            iron,
            at + vec3(-0.5, 0.2, sz * 0.2),
            at + vec3(-0.62, 0.95, sz * 0.2),
            0.03,
            0.03,
            rgb(30, 28, 28),
        );
    }
    bar(
        iron,
        at + vec3(-0.62, 0.95, -0.2),
        at + vec3(-0.62, 0.95, 0.2),
        0.03,
        0.03,
        rgb(30, 28, 28),
    );
    bar(iron, at + vec3(-0.44, 0.0, 0.0), at + vec3(-0.44, 0.2, 0.0), 0.04, 0.3, rgb(30, 28, 28));
    trunk(wood, brass, at + vec3(0.02, 0.4, 0.0), vec3(0.86, 0.36, 0.46), rgb(110, 70, 40));
    trunk(wood, brass, at + vec3(-0.06, 0.71, 0.01), vec3(0.62, 0.26, 0.4), rgb(54, 84, 70));
    wood.lathe(
        at + vec3(0.16, 0.84, 0.0),
        &[(0.0, 0.15), (0.2, 0.15), (0.21, 0.16), (0.24, 0.16)],
        12,
        rgb(150, 54, 44),
    );
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three shades of green enamel, white inside,
/// on a gas pipe hung from the vault by scrolled iron rods.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality != Quality::Low { 32 } else { 18 };
    let grow = reach - 0.45;
    let pipe_y = LAMP_Y + 0.46;
    let mut shades = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let enamel = rgb(22, 92, 66);
    let iron = rgb(26, 30, 28);
    let profile = [
        (0.0, 0.2),
        (0.012, 0.202),
        (0.03, 0.18),
        (0.07, 0.12),
        (0.1, 0.075),
        (0.115, 0.055),
        (0.19, 0.05),
        (0.2, 0.03),
    ];
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        shades.lathe(at, &profile, segs, enamel);
        // White enamel inside, and the bulb.
        glow.frustum_at(at, 0.004, 0.195, 0.09, 0.09, segs, rgb(255, 240, 206));
        glow.disc(at + Vec3::Y * 0.09, 0.09, segs, rgb(255, 232, 186));
        glow.disc(at + Vec3::Y * 0.05, 0.036, 16, rgb(255, 253, 242));
        brass.lathe(
            at + Vec3::Y * 0.2,
            &[(0.0, 0.032), (0.04, 0.036), (0.06, 0.02), (0.07, 0.012)],
            12,
            BRASS_C,
        );
        tube(&mut metal, at + Vec3::Y * 0.26, vec3(x, pipe_y, 0.0), 0.009, 6, iron);
        if quality >= Quality::Medium {
            crate::room::hoop(&mut brass, vec3(x, pipe_y - 0.05, 0.0), 0.014, 0.006, 8, BRASS_C);
        }
    }
    // The pipe, with a brass ball at each end.
    let half = 0.66 + grow;
    tube(&mut metal, vec3(-half, pipe_y, 0.0), vec3(half, pipe_y, 0.0), 0.016, 10, iron);
    for sx in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(sx * (half + 0.02), pipe_y, 0.0), 0.03, 10, BRASS_C);
    }
    // Two rods up to the vault, a scroll each side of them.
    let top = vault_y(0.0);
    for sx in [-1.0f32, 1.0] {
        let x = sx * (0.225 + grow / 2.0);
        tube(&mut metal, vec3(x, pipe_y, 0.0), vec3(x, top, 0.0), 0.008, 6, iron);
        brass.lathe(
            vec3(x, top - 0.06, 0.0),
            &[(0.0, 0.02), (0.03, 0.05), (0.06, 0.06)],
            10,
            BRASS_C,
        );
        if quality >= Quality::Medium {
            for side in [-1.0f32, 1.0] {
                let mut prev = vec3(x, pipe_y + 0.3, 0.0);
                for k in 1..=8 {
                    let a = k as f32 / 8.0 * PI * 1.25;
                    let p = vec3(
                        x + side * 0.09 * (1.0 - a.cos()),
                        pipe_y + 0.3 - 0.3 * (a / (PI * 1.25)) + 0.05 * a.sin(),
                        0.0,
                    );
                    tube(&mut metal, prev, p, 0.005, 5, iron);
                    prev = p;
                }
            }
        }
    }
    kit.add(shades, None, Surface::lit(0.9, 60.0, 0.2, 0.35), Layer::Lamp);
    kit.add(metal, None, Surface::lit(0.4, 20.0, 0.05, 0.1), Layer::Lamp);
    kit.add(brass, None, Surface::lit(1.2, 80.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// White glazed tiles with bevelled edges, laid like bricks: four across
/// and eight up. Tinted by the mesh for the green and ochre ones. Tileable.
fn tiles() -> Pixels {
    image(512, |u, v| {
        let row = (v * 8.0).floor();
        let fy = (v * 8.0).fract();
        let ux = u * 4.0 + if row as i32 % 2 == 1 { 0.5 } else { 0.0 };
        let col = ux.floor().rem_euclid(4.0);
        let fx = ux.fract();
        // Distances to the tile's edges, in tile heights.
        let (dx, dy) = (fx.min(1.0 - fx) * 2.0, fy.min(1.0 - fy));
        let d = dx.min(dy);
        let tone = 0.9 + 0.08 * hash(col as i32, row as i32, 31);
        let warm = hash(col as i32, row as i32, 37);
        let mut c = [0.95 * tone, (0.94 - 0.02 * warm) * tone, (0.88 - 0.05 * warm) * tone];
        // The glaze: a soft sheen across each tile, fine crazing.
        let sheen = 1.0 + 0.05 * ((fx * 0.8 + fy * 0.6) * PI).sin();
        let craze = fbm(u * 64.0, v * 64.0, 64, 41, 2) - 0.5;
        c = c.map(|x| x * (sheen + craze * 0.035));
        if d < 0.16 {
            // The bevel: light from above on the top and left edges.
            let k = if dy < dx {
                if fy < 0.5 { 1.1 } else { 0.8 }
            } else if fx < 0.5 {
                1.04
            } else {
                0.88
            };
            c = c.map(|x| x * k);
        }
        let grout = smooth(0.045, 0.02, d);
        to8(mix(c, [0.36, 0.34, 0.3], grout))
    })
}

/// The platform's paving: buff stone slabs in courses, worn smooth.
/// Tileable (2 m).
fn slabs() -> Pixels {
    image(512, |u, v| {
        let row = (v * 4.0).floor();
        let fy = (v * 4.0).fract();
        let wide = if row as i32 % 2 == 0 { 3.0 } else { 2.0 };
        let ux = u * wide + hash(row as i32, 0, 3) * 0.5;
        let col = ux.floor().rem_euclid(wide);
        let fx = ux.fract();
        let d = (fx.min(1.0 - fx) * 4.0 / wide).min(fy.min(1.0 - fy));
        let tone = 0.9 + 0.1 * hash(col as i32, row as i32, 17);
        let hue = hash(col as i32, row as i32, 19);
        let base = mix([0.8, 0.72, 0.58], [0.74, 0.71, 0.64], hue);
        let cloud = fbm(u * 8.0, v * 8.0, 8, 23, 4);
        let grit = noise(u * 128.0, v * 128.0, 128, 29) - 0.5;
        let speck =
            if hash((u * 256.0) as i32, (v * 256.0) as i32, 27) > 0.97 { -0.08 } else { 0.0 };
        let k = tone * (0.86 + 0.2 * cloud) + grit * 0.05 + speck;
        let wear = smooth(0.0, 0.1, d) * 0.08 + 0.92;
        let c = base.map(|x| x * k * wear);
        to8(mix(c, [0.3, 0.26, 0.22], smooth(0.02, 0.006, d)))
    })
}

/// Ballast: sharp grey stones. Tileable.
fn gravel() -> Pixels {
    image(256, |u, v| {
        let (x, y) = (u * 24.0, v * 24.0);
        // The nearest of the stones scattered one a cell.
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let mut best = (9.0f32, 0.0f32);
        for j in -1..=1 {
            for i in -1..=1 {
                let (gx, gy) = ((cx + i).rem_euclid(24), (cy + j).rem_euclid(24));
                let px = (cx + i) as f32 + hash(gx, gy, 51);
                let py = (cy + j) as f32 + hash(gx, gy, 53);
                let d = (px - x).hypot(py - y);
                if d < best.0 {
                    best = (d, hash(gx, gy, 57));
                }
            }
        }
        let k = (0.5 + 0.5 * best.1) * (1.0 - smooth(0.25, 0.7, best.0) * 0.7);
        let dust = fbm(u * 6.0, v * 6.0, 6, 59, 3);
        to8(mix([0.5, 0.46, 0.42], [0.66, 0.62, 0.58], dust).map(|c| c * (0.45 + 0.7 * k)))
    })
}

/// The train's panels: paint with a seam and lines of rivets. Tinted by
/// the mesh. Tileable (0.8 m).
fn panels() -> Pixels {
    image(256, |u, v| {
        let streak = fbm(u * 24.0, v * 3.0, 3, 61, 3) - 0.5;
        let cloud = fbm(u * 4.0, v * 4.0, 4, 67, 3) - 0.5;
        let mut k = 0.9 + streak * 0.07 + cloud * 0.08;
        // A seam down the panel's edge.
        let seam = (u - 0.5).abs();
        k *= 1.0 - smooth(0.012, 0.0, seam) * 0.45;
        // Rivets either side of the seam and along the top and bottom.
        let mut rivet = |cx: f32, cy: f32| {
            let (dx, dy) = (u - cx, v - cy);
            let d = dx.hypot(dy);
            if d < 0.016 {
                k *= 1.0 + 0.5 * (-(dx + dy) / 0.016).clamp(-1.0, 1.0) * 0.5 + 0.08;
            } else if d < 0.022 {
                k *= 0.8;
            }
        };
        let ry = ((v * 8.0).floor() + 0.5) / 8.0;
        rivet(0.47, ry);
        rivet(0.53, ry);
        to8([k, k, k])
    })
}

/// The parts of the signs' texture, in its pixels: (x, y, width, height).
const NAME: [f32; 4] = [0.0, 0.0, 512.0, 104.0];
const POSTERS: [[f32; 4]; 4] = [
    [2.0, 110.0, 124.0, 180.0],
    [130.0, 110.0, 124.0, 180.0],
    [258.0, 110.0, 124.0, 180.0],
    [386.0, 110.0, 124.0, 180.0],
];
const MAP: [f32; 4] = [2.0, 296.0, 252.0, 170.0];
const CLOCK: [f32; 4] = [258.0, 296.0, 172.0, 172.0];
const MAGS: [f32; 4] = [434.0, 296.0, 76.0, 172.0];
const ARROW: [f32; 4] = [2.0, 472.0, 200.0, 38.0];
const STRIP: [f32; 4] = [206.0, 472.0, 304.0, 38.0];

/// The distance from (`x`, `y`) to the segment `a`-`b`.
fn to_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t)
}

/// A letter of an alphabet that does not exist, in a unit square: an arc,
/// a dot and a stroke or two, chosen by the letter's number.
fn glyph(k: u32, x: f32, y: f32) -> bool {
    let h = |i: i32| hash(k as i32, i, 91);
    let t = 0.085;
    // A half ring, open to one of four sides.
    let turn = (h(0) * 4.0) as i32;
    let c = (0.5, [0.4, 0.6, 0.5, 0.5][turn as usize % 4]);
    let (dx, dy) = (x - c.0, y - c.1);
    let open = match turn % 4 {
        0 => dy > 0.08,
        1 => dy < -0.08,
        2 => dx > 0.08,
        _ => dx < -0.08,
    };
    let mut on = (dx.hypot(dy) - 0.28).abs() < t && !open;
    // A dot.
    let dot = [(0.5, 0.86), (0.5, 0.14), (0.84, 0.5), (0.5, 0.5)][(h(1) * 4.0) as usize % 4];
    on |= (x - dot.0).hypot(y - dot.1) < 0.1;
    if h(2) < 0.5 {
        on |= to_segment(x, y, (0.16, 0.1), (0.16, 0.9)) < t;
    }
    if h(3) < 0.4 {
        on |= to_segment(x, y, (0.2, 0.9), (0.84, 0.12)) < t;
    }
    if h(4) < 0.35 {
        on |= to_segment(x, y, (0.3, 0.1), (0.84, 0.1)) < t;
    }
    on
}

/// A line of invented letters across a band: is (`x`, `y`) (0..1 each)
/// on a letter? `n` letters, of the word `word`.
fn lettering(word: u32, n: u32, x: f32, y: f32) -> bool {
    if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
        return false;
    }
    let k = (x * n as f32).floor();
    let fx = (x * n as f32).fract();
    // A gap between the letters.
    let gx = (fx - 0.12) / 0.76;
    (0.0..1.0).contains(&gx) && glyph(word * 16 + k as u32, gx, y)
}

/// Every sign of the station in one texture: the name in tiles, four
/// posters, the map of the lines, a clock face, magazine covers, the
/// way out and a strip of enamel lettering.
fn signs() -> Pixels {
    image(512, |u, v| {
        let (x, y) = (u * 512.0, v * 512.0);
        let within = |r: [f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        let local = |r: [f32; 4]| ((x - r[0]) / r[2], (y - r[1]) / r[3]);
        if within(NAME) {
            let (px, py) = local(NAME);
            // Little square tiles: an ochre and green border, the name
            // in cobalt on white.
            let (tx, ty) = ((px * 64.0).fract(), (py * 13.0).fract());
            let (ix, iy) = ((px * 64.0).floor() as i32, (py * 13.0).floor() as i32);
            let edge = ix.min(63 - ix).min(iy).min(12 - iy);
            let mut c = match edge {
                0 => [0.82, 0.56, 0.18],
                1 => [0.1, 0.36, 0.27],
                _ => [0.93, 0.91, 0.84],
            };
            let gx = (ix as f32 + 0.5 - 8.0) / 48.0;
            let gy = (iy as f32 + 0.5 - 3.0) / 7.0;
            if lettering(1, 7, gx, gy) {
                c = [0.1, 0.16, 0.42];
            }
            let tone = 0.92 + 0.08 * hash(ix, iy, 71);
            let joint = smooth(0.1, 0.02, tx.min(1.0 - tx).min(ty.min(1.0 - ty)));
            return to8(mix(c.map(|k| k * tone), [0.4, 0.38, 0.34], joint * 0.8));
        }
        for (k, r) in POSTERS.iter().enumerate() {
            if within(*r) {
                let (px, py) = local(*r);
                return to8(poster(k, px, py));
            }
        }
        if within(MAP) {
            let (px, py) = local(MAP);
            return to8(line_map(px, py));
        }
        if within(CLOCK) {
            let (px, py) = local(CLOCK);
            let (dx, dy) = (px - 0.5, py - 0.5);
            let (r, a) = (dx.hypot(dy) * 2.0, dy.atan2(dx));
            let mut c = [0.96, 0.95, 0.9];
            // Twelve marks, the quarters heavier, and a fine ring.
            let turn = (a / TAU * 12.0 + 12.0).fract();
            let hour = ((a / TAU * 12.0 + 12.5).floor() as i32) % 3 == 0;
            let across = turn.min(1.0 - turn) * TAU / 12.0 * r;
            let (from, w) = if hour { (0.68, 0.035) } else { (0.76, 0.018) };
            if r > from && r < 0.9 && across < w {
                c = [0.08, 0.08, 0.09];
            }
            if (r - 0.94).abs() < 0.012 || r < 0.05 {
                c = [0.08, 0.08, 0.09];
            }
            return to8(c);
        }
        if within(MAGS) {
            let (px, py) = local(MAGS);
            let (ix, iy) = ((px * 5.0).floor() as i32, (py * 2.0).floor() as i32);
            let (fx, fy) = ((px * 5.0).fract(), (py * 2.0).fract());
            if !(0.08..0.92).contains(&fx) || !(0.06..0.94).contains(&fy) {
                return to8([0.3, 0.2, 0.12]);
            }
            let hue = hash(ix, iy, 77);
            let base =
                [0.35 + 0.6 * hash(ix, iy, 78), 0.3 + 0.5 * hue, 0.25 + 0.55 * hash(ix, iy, 79)];
            let mut c = base;
            if fy < 0.26 {
                c = [0.94, 0.9, 0.8];
                if fy > 0.1 && fy < 0.2 && fx > 0.18 && fx < 0.82 && (fx * 9.0).fract() < 0.6 {
                    c = [0.14, 0.12, 0.12];
                }
            } else if (fx - 0.5).hypot((fy - 0.62) * 0.7) < 0.2 + 0.08 * hue {
                c = base.map(|k| (k * 1.5).min(0.96));
            }
            return to8(c);
        }
        for (r, word, n, ground) in
            [(ARROW, 2u32, 3u32, [0.07, 0.3, 0.22]), (STRIP, 3, 8, [0.08, 0.12, 0.34])]
        {
            if within(r) {
                let (px, py) = local(r);
                let aspect = r[2] / r[3];
                let border = (px.min(1.0 - px) * aspect).min(py.min(1.0 - py));
                let ink = [0.96, 0.94, 0.86];
                if border < 0.05 {
                    return to8([0.02, 0.03, 0.03]);
                }
                if border < 0.13 && border > 0.085 {
                    return to8(ink);
                }
                let mut on = false;
                let mut from = 0.08;
                if word == 2 {
                    // An arrow to the right and up, and three steps.
                    let (ax, ay) = (px * aspect, py);
                    on |= to_segment(ax, ay, (0.5, 0.66), (1.1, 0.34)) < 0.06;
                    on |= to_segment(ax, ay, (1.1, 0.34), (0.86, 0.3)) < 0.055;
                    on |= to_segment(ax, ay, (1.1, 0.34), (1.0, 0.56)) < 0.055;
                    for s in 0..3 {
                        let sx = 1.5 + s as f32 * 0.22;
                        let sy = 0.72 - s as f32 * 0.16;
                        on |= to_segment(ax, ay, (sx, sy), (sx + 0.22, sy)) < 0.035;
                        on |= to_segment(ax, ay, (sx + 0.22, sy), (sx + 0.22, sy - 0.16)) < 0.035;
                    }
                    from = 0.5;
                }
                let gx = (px - from) / (0.92 - from);
                on |= lettering(word, n, gx, (py - 0.26) / 0.48);
                return to8(if on { ink } else { ground });
            }
        }
        [40, 36, 30]
    })
}

/// One of the four posters (0..1 each way): flat colours and long curves,
/// in the manner of 1900.
fn poster(k: usize, x: f32, y: f32) -> [f32; 3] {
    let border = x.min(1.0 - x).min((y.min(1.0 - y)) * 1.45);
    let cream = [0.93, 0.88, 0.72];
    if border < 0.035 {
        return cream;
    }
    if border < 0.05 {
        return [0.12, 0.1, 0.1];
    }
    // A line of lettering in a band at the foot.
    if y > 0.84 {
        let on = lettering(8 + k as u32, 6, (x - 0.12) / 0.76, (y - 0.865) / 0.07);
        return if on { cream } else { [0.12, 0.1, 0.1] };
    }
    let (dx, dy) = (x - 0.5, y - 0.4);
    match k {
        0 => {
            // A sun rising over long waves.
            let sky = mix([0.1, 0.36, 0.4], [0.96, 0.8, 0.5], smooth(0.0, 0.62, y));
            let r = dx.hypot(dy * 0.69);
            let ray = ((dy.atan2(dx) / TAU * 24.0).fract() - 0.5).abs() < 0.25;
            let mut c = if r < 0.2 {
                [0.93, 0.42, 0.14]
            } else if r < 0.23 {
                [0.98, 0.86, 0.5]
            } else if ray && r < 0.5 {
                mix(sky, [0.98, 0.86, 0.5], 0.45)
            } else {
                sky
            };
            for j in 0..5 {
                let top = 0.56 + j as f32 * 0.06 + 0.02 * ((x * 3.0 + j as f32 * 0.37) * TAU).sin();
                if y > top {
                    c = mix([0.1, 0.34, 0.42], [0.05, 0.14, 0.26], j as f32 / 4.0);
                    if y < top + 0.012 {
                        c = cream;
                    }
                }
            }
            c
        }
        1 => {
            // A fan of feathers: rings of blue, gold and green with eyes.
            let (fx, fy) = (x - 0.5, (0.86 - y) * 0.69);
            let (r, a) = (fx.hypot(fy), fx.atan2(fy));
            let ring = (r * 9.0).floor() as i32;
            let mut c =
                [[0.07, 0.16, 0.36], [0.82, 0.62, 0.2], [0.1, 0.4, 0.32]][ring as usize % 3];
            let spoke = (a / PI * 9.0 + 0.5 * (ring % 2) as f32).fract();
            let eye = (spoke - 0.5).hypot(((r * 9.0).fract() - 0.5) * 0.8);
            if eye < 0.2 {
                c = cream;
            }
            if eye < 0.11 {
                c = [0.62, 0.14, 0.12];
            }
            if a.abs() > 1.2 || r > 0.56 {
                c = [0.05, 0.1, 0.2];
            }
            c
        }
        2 => {
            // An iris on a long stem with whiplash leaves.
            let mut c = mix([0.5, 0.36, 0.52], [0.84, 0.7, 0.6], smooth(0.0, 0.84, y));
            let stem = 0.5 + 0.06 * ((y - 0.3) * 5.0).sin();
            for (side, len) in [(-1.0f32, 0.3f32), (1.0, 0.24), (-1.0, 0.16)] {
                let t = ((0.84 - y) / (len * 1.9)).clamp(0.0, 1.0);
                let leaf = stem + side * (0.3 * len / 0.3) * (t * PI * 0.5).sin();
                if y > 0.84 - len * 1.9 && (x - leaf).abs() < 0.045 * (1.0 - t) + 0.006 {
                    c = [0.14, 0.4, 0.26];
                }
            }
            if y > 0.3 && (x - stem).abs() < 0.014 {
                c = [0.1, 0.3, 0.2];
            }
            for (px, py, r, col) in [
                (0.5f32, 0.22f32, 0.085f32, [0.36, 0.2, 0.6]),
                (0.38, 0.3, 0.075, [0.46, 0.28, 0.7]),
                (0.62, 0.3, 0.075, [0.46, 0.28, 0.7]),
                (0.5, 0.31, 0.05, [0.95, 0.78, 0.3]),
            ] {
                if (x - px).hypot((y - py) * 0.69) < r {
                    c = col;
                }
            }
            c
        }
        _ => {
            // Arch within arch down a lit tunnel, two rails running in.
            let (fx, fy) = (dx, (y - 0.5) * 0.69);
            let d = if fy < 0.0 { fx.hypot(fy) } else { fx.abs().max(fy * 0.6) };
            let ring = (d.powf(0.6) * 7.0).floor();
            let mut c = mix([0.98, 0.9, 0.6], [0.5, 0.12, 0.1], (ring / 4.0).min(1.0));
            if ring as i32 % 2 == 1 {
                c = mix(c, [0.16, 0.08, 0.1], 0.45);
            }
            if y > 0.5 {
                let spread = (y - 0.5) * 0.9;
                if ((x - 0.5).abs() - spread).abs() < 0.012 + spread * 0.06 {
                    c = [0.93, 0.88, 0.72];
                }
            }
            c
        }
    }
}

/// The map of the lines: three coloured lines and their stations on
/// cream enamel, a river across it. No real network.
fn line_map(x: f32, y: f32) -> [f32; 3] {
    let border = (x.min(1.0 - x) * 1.48).min(y.min(1.0 - y));
    if border < 0.03 {
        return [0.1, 0.16, 0.3];
    }
    let mut c = [0.95, 0.92, 0.82];
    let river = 0.62 + 0.1 * (x * 5.0).sin() + 0.04 * (x * 13.0).sin();
    if (y - river).abs() < 0.035 {
        c = [0.66, 0.8, 0.88];
    }
    let (ax, ay) = (x * 1.48, y);
    type Line = (&'static [(f32, f32)], [f32; 3]);
    let lines: [Line; 3] = [
        (&[(0.1, 0.3), (0.5, 0.3), (0.74, 0.5), (1.38, 0.5)], [0.78, 0.14, 0.12]),
        (&[(0.2, 0.86), (0.5, 0.6), (0.9, 0.6), (1.2, 0.2)], [0.1, 0.42, 0.3]),
        (&[(0.74, 0.1), (0.74, 0.74), (1.0, 0.86), (1.36, 0.86)], [0.1, 0.2, 0.5]),
    ];
    for (path, color) in lines {
        for s in path.windows(2) {
            if to_segment(ax, ay, s[0], s[1]) < 0.022 {
                c = color;
            }
        }
    }
    for (path, _) in lines {
        for s in path.windows(2) {
            for k in 0..=3 {
                let t = k as f32 / 3.0;
                let p = (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
                let d = (ax - p.0).hypot(ay - p.1);
                if d < 0.036 {
                    c = if d < 0.02 { [0.98, 0.97, 0.94] } else { [0.08, 0.08, 0.1] };
                }
            }
        }
    }
    c
}

// --- The shop's picture ----------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The vault of white tiles, its green ribs, the dado.
    gradient(wall, rgb(214, 208, 186), rgb(238, 230, 204), 6);
    let (cx, base) = (wall.x + wall.w * 0.5, wall.y + wall.h);
    for k in 0..5 {
        let x = wall.x + wall.w * (0.1 + k as f32 * 0.2);
        let top = cx + (x - cx) * 0.55;
        quad(
            vec2(x - 3.0, base),
            vec2(x + 3.0, base),
            vec2(top + 2.0, wall.y),
            vec2(top - 2.0, wall.y),
            rgb(30, 100, 76),
        );
        draw_line(x + 3.0, base, top + 2.0, wall.y, 1.0, rgb(214, 150, 50));
    }
    for j in 1..5 {
        let y = wall.y + wall.h * j as f32 * 0.13;
        draw_line(wall.x, y, wall.x + wall.w, y, 0.6, rgba(120, 112, 96, 0.5));
    }
    let dado = wall.y + wall.h * 0.72;
    draw_rectangle(wall.x, dado, wall.w, base - dado, rgb(26, 92, 70));
    draw_line(wall.x, dado, wall.x + wall.w, dado, 1.6, rgb(220, 154, 52));
    // The tunnel's mouth and the train coming out of it.
    let r = wall.w * 0.1;
    draw_circle(wall.x + r, wall.y + wall.h * 0.36, r + 2.0, rgb(214, 150, 50));
    draw_circle(wall.x + r, wall.y + wall.h * 0.36, r, rgb(8, 8, 10));
    draw_rectangle(wall.x, wall.y + wall.h * 0.36, 2.0 * r, wall.h * 0.64, rgb(8, 8, 10));
    let car = Rect::new(wall.x, wall.y + wall.h * 0.36, wall.w * 0.46, wall.h * 0.6);
    draw_rectangle(car.x, car.y, car.w, car.h, rgb(128, 22, 20));
    draw_rectangle(car.x, car.y - car.h * 0.1, car.w - 2.0, car.h * 0.12, rgb(84, 82, 78));
    draw_rectangle(car.x, car.y + car.h * 0.14, car.w, car.h * 0.4, rgb(236, 222, 180));
    for k in 0..4 {
        let x = car.x + car.w * (0.04 + k as f32 * 0.24);
        let door = k == 2;
        let (w, h) = if door { (car.w * 0.16, car.h * 0.7) } else { (car.w * 0.18, car.h * 0.3) };
        if door {
            draw_rectangle(x, car.y + car.h * 0.14, w, h, rgb(112, 18, 16));
            draw_rectangle(x + 1.5, car.y + car.h * 0.2, w - 3.0, h * 0.42, rgb(255, 214, 130));
            draw_line(
                x + w / 2.0,
                car.y + car.h * 0.14,
                x + w / 2.0,
                car.y + car.h * 0.84,
                1.0,
                rgb(30, 8, 8),
            );
        } else {
            draw_rectangle(x, car.y + car.h * 0.19, w, h, rgb(255, 214, 130));
        }
    }
    draw_line(
        car.x,
        car.y + car.h * 0.58,
        car.x + car.w,
        car.y + car.h * 0.58,
        1.0,
        rgb(226, 186, 90),
    );
    draw_circle(car.x + car.w - 3.0, car.y + car.h * 0.74, 2.6, rgb(255, 246, 210));
    draw_circle(car.x + car.w - 3.0, car.y + car.h * 0.74, 5.0, rgba(255, 240, 190, 0.3));
    // The station's name in tiles, a poster, a globe lamp, the signal.
    let name =
        Rect::new(wall.x + wall.w * 0.56, wall.y + wall.h * 0.42, wall.w * 0.3, wall.h * 0.14);
    draw_rectangle(name.x - 1.5, name.y - 1.5, name.w + 3.0, name.h + 3.0, rgb(214, 150, 50));
    draw_rectangle(name.x, name.y, name.w, name.h, rgb(240, 236, 220));
    for k in 0..6 {
        let x = name.x + name.w * (0.1 + k as f32 * 0.14);
        draw_rectangle(x, name.y + name.h * 0.25, name.w * 0.03, name.h * 0.5, rgb(26, 40, 108));
        draw_circle(
            x + name.w * 0.06,
            name.y + name.h * (0.35 + 0.3 * (k % 2) as f32),
            name.h * 0.12,
            rgb(26, 40, 108),
        );
    }
    let post =
        Rect::new(wall.x + wall.w * 0.9, wall.y + wall.h * 0.3, wall.w * 0.07, wall.h * 0.34);
    draw_rectangle(post.x - 1.0, post.y - 1.0, post.w + 2.0, post.h + 2.0, rgb(110, 68, 34));
    gradient(post, rgb(30, 96, 104), rgb(246, 206, 130), 4);
    draw_circle(post.x + post.w / 2.0, post.y + post.h * 0.5, post.w * 0.3, rgb(236, 110, 40));
    for x in [0.52f32, 0.88] {
        let c = vec2(wall.x + wall.w * x, wall.y + wall.h * 0.22);
        draw_line(c.x, c.y, c.x + 4.0, c.y - 5.0, 1.0, rgb(18, 40, 32));
        draw_circle(c.x, c.y, 6.0, rgba(255, 220, 150, 0.3));
        draw_circle(c.x, c.y, 3.0, rgb(255, 242, 206));
    }
    let sig = vec2(wall.x + wall.w * 0.485, wall.y + wall.h * 0.5);
    draw_line(sig.x, sig.y, sig.x, base, 1.2, rgb(20, 20, 22));
    draw_rectangle(sig.x - 2.5, sig.y - 7.0, 5.0, 10.0, rgb(14, 14, 16));
    draw_circle(sig.x, sig.y - 4.5, 1.6, rgb(255, 70, 50));
    draw_circle(sig.x, sig.y - 4.5, 4.0, rgba(255, 60, 40, 0.3));
    // The platform: slabs, the yellow strip along the edge by the train.
    gradient(floor, rgb(150, 138, 116), rgb(104, 96, 82), 5);
    for j in 1..4 {
        let y = floor.y + floor.h * (j as f32 / 4.0).powf(1.4);
        draw_line(floor.x, y, floor.x + floor.w, y, 0.8, rgba(40, 34, 28, 0.6));
    }
    for k in 0..9 {
        let x0 = table_c.x + (k as f32 / 8.0 - 0.5) * floor.w * 0.9;
        let x1 = table_c.x + (k as f32 / 8.0 - 0.5) * floor.w * 1.5;
        draw_line(x0, floor.y, x1, floor.y + floor.h, 0.8, rgba(40, 34, 28, 0.5));
    }
    quad(
        vec2(floor.x, floor.y),
        vec2(floor.x + floor.w * 0.47, floor.y),
        vec2(floor.x + floor.w * 0.2, floor.y + floor.h * 0.5),
        vec2(floor.x, floor.y + floor.h * 0.5),
        rgb(236, 230, 212),
    );
    quad(
        vec2(floor.x + floor.w * 0.4, floor.y),
        vec2(floor.x + floor.w * 0.47, floor.y),
        vec2(floor.x + floor.w * 0.2, floor.y + floor.h * 0.5),
        vec2(floor.x + floor.w * 0.08, floor.y + floor.h * 0.5),
        rgb(250, 204, 60),
    );
    // The enamel shades over the table.
    let y = wall.y + wall.h * 0.34;
    draw_line(
        table_c.x - table_w * 0.3,
        y - 8.0,
        table_c.x + table_w * 0.3,
        y - 8.0,
        1.4,
        rgb(20, 26, 24),
    );
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        let s = table_w * 0.09;
        draw_line(x, y - 8.0, x, y - s * 0.5, 1.0, rgb(20, 26, 24));
        quad(
            vec2(x - s * 0.3, y - s * 0.6),
            vec2(x + s * 0.3, y - s * 0.6),
            vec2(x + s, y),
            vec2(x - s, y),
            rgb(24, 104, 76),
        );
        draw_ellipse(x, y + 1.0, s * 0.9, s * 0.25, 0.0, rgb(255, 240, 200));
    }
}
