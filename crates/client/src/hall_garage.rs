//! Motor garage: a clean enthusiast's workshop at dusk. A red single-seat
//! racing car of the sixties on a scissor lift, red tool chests, a workbench
//! under a board of tools, tyres, drums, a compressor, an engine on a stand,
//! enamel signs, strip lights, and a roller door half open on the forecourt.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    Lighting, SATIN, Wall, add_glow, cell, lamp_xs, light, rgb, smooth, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::{both, wall_box, wall_with_holes, window_frame};
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.3;

const RED: Color = Color::new(0.78, 0.11, 0.1, 1.0);
const RED_DARK: Color = Color::new(0.5, 0.07, 0.07, 1.0);
const CREAM: Color = Color::new(0.93, 0.88, 0.76, 1.0);
const STEEL: Color = Color::new(0.56, 0.59, 0.63, 1.0);
const IRON: Color = Color::new(0.2, 0.21, 0.23, 1.0);
const CHROME: Color = Color::new(0.86, 0.87, 0.9, 1.0);
const RUBBER: Color = Color::new(0.1, 0.1, 0.11, 1.0);
const YELLOW: Color = Color::new(0.93, 0.72, 0.14, 1.0);
const WOOD: Color = Color::new(0.72, 0.53, 0.33, 1.0);
const LIFT_BLUE: Color = Color::new(0.2, 0.33, 0.5, 1.0);

/// Glossy finishes: enamel paint, and polished metal.
const ENAMEL: (f32, f32, f32) = (0.8, 70.0, 0.35);
const POLISHED: (f32, f32, f32) = (1.7, 110.0, 0.7);

/// How high the lift holds the car's wheels off the floor.
const LIFT: f32 = 0.5;
/// The car's centre on the floor (it stands along the back wall, its nose
/// to the right).
const CAR: Vec3 = vec3(0.1, LIFT, -3.02);
/// The car's body from tail to nose along its length.
const BODY: (f32, f32) = (-1.7, 1.9);
/// The roller door in the right-hand wall: its half width, the height of
/// the opening and how far down the curtain hangs.
const DOOR_HALF: f32 = 1.75;
const DOOR_TOP: f32 = 2.85;
const CURTAIN: f32 = 1.95;
/// The painted bay round the table (half size) and its chequered border.
const BAY: Vec2 = vec2(3.1, 2.12);
const CHECK: f32 = 0.16;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.1, 0.085, 0.08)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.21, Color::new(1.0, 0.93, 0.78, 1.0))
}

// --- The atlas -----------------------------------------------------------------

/// A part of the atlas texture (see [`atlas`]): u0, v0, u1, v1.
type Cell = (f32, f32, f32, f32);

const LIVERY: Cell = (0.0, 0.0, 1.0, 0.375);
const WHEEL: Cell = (0.0, 0.375, 0.25, 0.625);
const SIGNS: [Cell; 3] =
    [(0.25, 0.375, 0.5, 0.625), (0.5, 0.375, 0.75, 0.625), (0.75, 0.375, 1.0, 0.625)];
const PLATES_V: (f32, f32) = (0.625, 0.71875);
const LABELS_V: (f32, f32) = (0.71875, 0.8125);
const CHECKS_V: (f32, f32) = (0.8125, 0.875);
const HAZARD_V: (f32, f32) = (0.875, 0.9375);
const GAUGE: Cell = (0.0, 0.9375, 0.0625, 1.0);

/// A cell a little smaller, so its neighbours never bleed into it.
fn inset(c: Cell) -> Cell {
    let m = 1.5 / 512.0;
    (c.0 + m, c.1 + m, c.2 - m, c.3 - m)
}

/// Moves the 0..1 texture coordinates of the vertices from `first` on
/// into a cell of the atlas.
fn into_cell(mb: &mut MeshBuilder, first: usize, cell: Cell) {
    let c = inset(cell);
    for v in &mut mb.vertices[first..] {
        v.uv = vec2(c.0 + (c.2 - c.0) * v.uv.x, c.1 + (c.3 - c.1) * v.uv.y);
    }
}

/// A round sign from the atlas on a wall, facing `out`.
fn round_sign(mb: &mut MeshBuilder, c: Vec3, out: Vec3, radius: f32, cell: Cell) {
    let first = mb.len();
    disc_facing(mb, c, out, radius, 28, WHITE);
    into_cell(mb, first, cell);
}

/// A flat picture from the atlas, facing `right × up`.
fn plate(mb: &mut MeshBuilder, c: Vec3, right: Vec3, up: Vec3, size: Vec2, cell: Cell) {
    let first = mb.len();
    crate::room::picture(mb, c, right, up, size.x, size.y, WHITE);
    into_cell(mb, first, cell);
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A place in the room and the way a thing stands there: its own +Z is
/// its front.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec3,
    yaw: f32,
}

impl Spot {
    fn new(at: Vec3, yaw: f32) -> Spot {
        Spot { at, yaw }
    }

    /// A direction of the thing, in the room.
    fn dir(&self, local: Vec3) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * local
    }

    /// A point of the thing, in the room.
    fn p(&self, local: Vec3) -> Vec3 {
        self.at + self.dir(local)
    }

    /// A box of the thing.
    fn cube(&self, mb: &mut MeshBuilder, c: Vec3, size: Vec3, color: Color) {
        mb.cuboid(self.p(c), size, self.yaw, color, 1.0);
    }

    /// A rod of the thing.
    fn rod(&self, mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color) {
        tube(mb, self.p(a), self.p(b), r, segs, color);
    }
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad(p, [Vec2::ZERO; 4], color);
}

/// A box standing any way: its centre and its three half sizes.
fn obox(mb: &mut MeshBuilder, c: Vec3, x: Vec3, y: Vec3, z: Vec3, color: Color) {
    for (n, a, b) in [(x, y, z), (y, z, x), (z, x, y)] {
        for s in [-1.0f32, 1.0] {
            let m = c + n * s;
            face(mb, [m - a - b, m + a - b, m + a + b, m - a + b], n * s, color);
        }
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

/// A shape turned round any axis from `at`: `profile` is (distance along
/// the axis, radius) pairs. Its texture coordinates go round it (u) and
/// along the profile (v). `caps`: flat ends where it stays open.
fn spun(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
    caps: bool,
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
            let uv = vec2(k as f32 / segs as f32, i as f32 / (n - 1) as f32);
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
    if caps {
        for (end, way) in [(profile[0], -1.0f32), (profile[n - 1], 1.0)] {
            if end.1 > 1e-4 {
                disc_facing(mb, at + axis * end.0, axis * way, end.1, segs, color);
            }
        }
    }
}

/// A ring of round rod in the plane of `u` and `v` (from angle `a0` to
/// `a1`, in turns).
#[derive(Clone, Copy)]
struct Arc {
    c: Vec3,
    u: Vec3,
    v: Vec3,
    turns: (f32, f32),
}

fn arc(mb: &mut MeshBuilder, arc: Arc, r: f32, steps: u32, color: Color) {
    let p = |k: u32| {
        let t = arc.turns.0 + (arc.turns.1 - arc.turns.0) * k as f32 / steps as f32;
        arc.c + arc.u * (t * TAU).cos() + arc.v * (t * TAU).sin()
    };
    for k in 0..steps {
        tube(mb, p(k), p(k + 1), r, 6, color);
    }
}

/// A tyre round `axis` at `c`: `radius` to the tread, `width` across.
fn tyre(mb: &mut MeshBuilder, c: Vec3, axis: Vec3, radius: f32, width: f32, segs: u32) {
    let (h, rim) = (width / 2.0, radius * 0.62);
    let profile = [
        (-h + 0.02, rim),
        (-h, rim + 0.025),
        (-h, radius - 0.04),
        (-h + 0.04, radius),
        (h - 0.04, radius),
        (h, radius - 0.04),
        (h, rim + 0.025),
        (h - 0.02, rim),
        (-h + 0.02, rim),
    ];
    spun(mb, c, axis, &profile, segs, RUBBER, false);
}

/// A wheel of the car: its tyre, the wire wheel painted on a disc each
/// side, and the eared nut that holds it.
fn wheel(
    rubber: &mut MeshBuilder,
    decal: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    c: Vec3,
    out: Vec3,
    (radius, width): (f32, f32),
    segs: u32,
) {
    tyre(rubber, c, out, radius, width, segs);
    for s in [-1.0f32, 1.0] {
        let first = decal.len();
        let at = c + out * s * (width / 2.0 - 0.035);
        disc_facing(decal, at, out * s, radius * 0.66, segs, WHITE);
        into_cell(decal, first, WHEEL);
    }
    // The hub and its eared nut.
    let hub = [(0.0, 0.05), (0.03, 0.045), (0.05, 0.028), (0.075, 0.022), (0.085, 0.0)];
    spun(metal, c + out * (width / 2.0 - 0.04), out, &hub, 10, CHROME, false);
    let side = if out.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = out.cross(side).normalize_or_zero();
    let v = out.cross(u);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.4;
        let d = u * a.cos() + v * a.sin();
        let at = c + out * (width / 2.0 + 0.02);
        obox(metal, at + d * 0.04, d * 0.035, out.cross(d) * 0.012, out * 0.008, CHROME);
    }
}

/// The shape of the car's body `x` metres from its middle: the height of
/// its axis and its half height and half width there.
fn car_section(x: f32) -> (f32, f32, f32) {
    let nose = ((x - 0.6) / 1.3).clamp(0.0, 1.0);
    let tail = ((-0.6 - x) / 1.1).clamp(0.0, 1.0);
    let s = 1.0 - 0.55 * nose.powf(1.8) - 0.5 * tail.powf(1.6);
    (0.4 - 0.03 * nose + 0.04 * tail, 0.27 * s, 0.37 * s)
}

/// The height of the top of the car's body at (`x`, `z`).
fn car_top(x: f32, z: f32) -> f32 {
    let (yc, ry, rz) = car_section(x);
    yc + ry * (1.0 - (z / rz).powi(2)).max(0.0).sqrt()
}

/// The racing car at `at` (the ground under its middle), its nose to +X:
/// a cigar of a body with an oval intake, a cockpit behind a wrap-round
/// screen, the engine's trumpets and long exhausts, wire wheels on
/// wishbones.
struct CarParts<'a> {
    /// The painted body (the atlas, glossy).
    body: &'a mut MeshBuilder,
    /// Flat things from the atlas.
    decal: &'a mut MeshBuilder,
    /// Polished metal.
    metal: &'a mut MeshBuilder,
    /// Rubber, leather, black paint.
    dark: &'a mut MeshBuilder,
    /// The windscreen.
    glass: &'a mut MeshBuilder,
}

fn car(parts: CarParts, at: Vec3, detailed: bool) {
    let CarParts { body, decal, metal, dark, glass } = parts;
    let segs: u32 = if detailed { 24 } else { 14 };
    let p = |x: f32, y: f32, z: f32| at + vec3(x, y, z);

    // The body: rings from the tail to the nose, closed behind, open in
    // front on the dark of the intake.
    let step = if detailed { 0.1 } else { 0.2 };
    let mut rings: Vec<(f32, f32, f32)> = Vec::new();
    for (dx, k) in [(-0.12, 0.05), (-0.1, 0.5), (-0.05, 0.82)] {
        rings.push((BODY.0 + dx, k, 1.0));
    }
    let n = ((BODY.1 - BODY.0) / step).round() as u32;
    for i in 0..=n {
        rings.push((BODY.0 + (BODY.1 - BODY.0) * i as f32 / n as f32, 1.0, 1.0));
    }
    for (dx, k, shade) in
        [(0.03, 0.93, 1.0), (0.0, 0.8, 0.06), (-0.2, 0.7, 0.04), (-0.2, 0.02, 0.04)]
    {
        rings.push((BODY.1 + dx, k, shade));
    }
    let point = |ring: (f32, f32, f32), k: u32| {
        let (yc, ry, rz) = car_section(ring.0.clamp(BODY.0, BODY.1));
        let a = k as f32 / segs as f32 * TAU;
        vec3(ring.0, yc - a.cos() * ry * ring.1, a.sin() * rz * ring.1)
    };
    let first = body.len() as u16;
    let last = rings.len() - 1;
    for (j, &ring) in rings.iter().enumerate() {
        let (yc, _, _) = car_section(ring.0.clamp(BODY.0, BODY.1));
        for k in 0..=segs {
            let here = point(ring, k);
            let round = point(ring, (k + 1) % segs) - point(ring, (k + segs - 1) % segs);
            let along = point(rings[(j + 1).min(last)], k) - point(rings[j.saturating_sub(1)], k);
            let mut normal = round.cross(along).normalize_or_zero();
            if normal.dot(here - vec3(ring.0, yc, 0.0)) < 0.0 {
                normal = -normal;
            }
            let u = ((ring.0 - BODY.0) / (BODY.1 - BODY.0)).clamp(0.004, 0.996);
            let uv = vec2(u, k as f32 / segs as f32);
            body.push(at + here, uv, normal, Color::new(ring.2, ring.2, ring.2, 1.0));
        }
    }
    let row = segs as u16 + 1;
    for j in 0..last as u16 {
        for k in 0..segs as u16 {
            let a = first + j * row + k;
            body.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    into_cell(body, first as usize, LIVERY);

    // The wheels on their wishbones, springs and shafts.
    let rod = 5;
    for sz in [-1.0f32, 1.0] {
        let out = Vec3::Z * sz;
        // In front.
        let (x, r, w) = (1.28, 0.29, 0.19);
        wheel(dark, decal, metal, p(x, r, sz * 0.72), out, (r, w), segs);
        for dx in [-0.16f32, 0.16] {
            tube(metal, p(x + dx, 0.5, sz * 0.2), p(x, 0.43, sz * 0.61), 0.011, rod, CHROME);
            tube(metal, p(x + dx, 0.24, sz * 0.2), p(x, 0.17, sz * 0.62), 0.012, rod, CHROME);
        }
        tube(metal, p(x, 0.15, sz * 0.62), p(x, 0.45, sz * 0.61), 0.02, 6, STEEL);
        tube(metal, p(x + 0.13, 0.32, sz * 0.15), p(x + 0.1, 0.3, sz * 0.6), 0.008, rod, CHROME);
        tube(dark, p(x, 0.2, sz * 0.52), p(x, 0.5, sz * 0.25), 0.026, 6, RED);
        tube(metal, p(x, 0.17, sz * 0.55), p(x, 0.53, sz * 0.22), 0.012, rod, CHROME);
        // Behind: an upper link, a lower wishbone, two long radius rods
        // from the cockpit's bulkhead, the drive shaft.
        let (x, r, w) = (-1.12, 0.33, 0.27);
        wheel(dark, decal, metal, p(x, r, sz * 0.76), out, (r, w), segs);
        tube(metal, p(x, 0.53, sz * 0.15), p(x, 0.5, sz * 0.62), 0.011, rod, CHROME);
        for dx in [-0.15f32, 0.15] {
            tube(metal, p(x + dx, 0.2, sz * 0.15), p(x, 0.18, sz * 0.63), 0.012, rod, CHROME);
        }
        tube(metal, p(-0.3, 0.5, sz * 0.34), p(x, 0.5, sz * 0.61), 0.011, rod, CHROME);
        tube(metal, p(-0.3, 0.22, sz * 0.33), p(x, 0.19, sz * 0.61), 0.011, rod, CHROME);
        tube(metal, p(x, 0.16, sz * 0.62), p(x, 0.52, sz * 0.62), 0.022, 6, STEEL);
        tube(metal, p(x, 0.33, sz * 0.1), p(x, 0.33, sz * 0.62), 0.024, 6, STEEL);
        tube(dark, p(x - 0.07, 0.22, sz * 0.54), p(x - 0.07, 0.58, sz * 0.24), 0.028, 6, RED);
        tube(metal, p(x - 0.07, 0.19, sz * 0.57), p(x - 0.07, 0.61, sz * 0.21), 0.012, rod, CHROME);

        // The exhaust: four pipes into one long megaphone each side.
        let (y, z) = (0.36, sz * 0.36);
        for k in 0..4 {
            let x = -0.72 - k as f32 * 0.14;
            let from = p(x, car_section(x).0 - 0.02, sz * 0.2);
            tube(metal, from, p(x - 0.12, y, z), 0.019, 6, CHROME);
        }
        tube(metal, p(-0.82, y, z), p(-1.55, y + 0.05, z * 0.92), 0.03, 8, CHROME);
        let pipe = [(0.0, 0.03), (0.5, 0.055), (0.5, 0.048), (0.3, 0.03)];
        let back = vec3(-1.0, 0.1, 0.0);
        spun(metal, p(-1.55, y + 0.05, z * 0.92), back, &pipe, 10, CHROME, false);
        // A mirror on a stalk.
        let m = p(0.34, car_top(0.34, 0.3) + 0.1, sz * 0.36);
        tube(metal, p(0.34, car_top(0.34, 0.3) - 0.03, sz * 0.3), m, 0.006, 4, CHROME);
        let cup = [(0.0, 0.0), (0.02, 0.04), (0.05, 0.05)];
        spun(metal, m + Vec3::X * 0.03, -Vec3::X, &cup, 10, CHROME, true);
    }

    // The engine's eight trumpets, in two rows behind the roll bar.
    for sz in [-1.0f32, 1.0] {
        for k in 0..4 {
            let x = -0.76 - k as f32 * 0.14;
            let z = sz * 0.085;
            let trumpet = [(0.0, 0.026), (0.07, 0.026), (0.1, 0.034), (0.115, 0.046)];
            let lean = vec3(0.0, 1.0, sz * 0.22);
            spun(metal, p(x, car_top(x, z) - 0.02, z), lean, &trumpet, 8, CHROME, false);
        }
    }
    // The gearbox behind the tail.
    obox(metal, p(-1.84, 0.4, 0.0), Vec3::X * 0.1, Vec3::Y * 0.1, Vec3::Z * 0.09, STEEL);
    ball(metal, p(-1.95, 0.4, 0.0), vec3(0.07, 0.08, 0.08), 8, STEEL);

    // The cockpit: a padded rim, the seat's back, the wheel, the screen
    // and the roll bar.
    let (cx, ca, cb) = (-0.15, 0.43, 0.23);
    let rim = |k: u32, n: u32| {
        let a = k as f32 / n as f32 * TAU;
        let (x, z) = (cx + ca * a.cos(), cb * a.sin());
        p(x, car_top(x, z) + 0.008, z)
    };
    let n = if detailed { 20 } else { 12 };
    for k in 0..n {
        tube(dark, rim(k, n), rim(k + 1, n), 0.018, 6, rgb(26, 24, 24));
    }
    let top = car_top(cx, 0.0);
    ball(dark, p(-0.5, top + 0.0, 0.0), vec3(0.07, 0.15, 0.19), 12, RED_DARK);
    ball(dark, p(-0.2, top - 0.1, 0.0), vec3(0.3, 0.06, 0.2), 10, rgb(30, 24, 24));
    let hub = p(0.02, top + 0.05, 0.0);
    let lean = vec3(-0.85, 0.5, 0.0).normalize();
    let ring = Arc { c: hub, u: Vec3::Z * 0.16, v: lean.cross(Vec3::Z) * 0.16, turns: (0.0, 1.0) };
    arc(dark, ring, 0.012, if detailed { 16 } else { 10 }, rgb(70, 40, 22));
    for a in [0.0f32, 0.33, 0.67] {
        let d = ring.u * (a * TAU + 0.52).cos() + ring.v * (a * TAU + 0.52).sin();
        tube(metal, hub, hub + d, 0.006, 4, CHROME);
    }
    tube(metal, hub, hub - lean * 0.25, 0.012, 5, STEEL);
    // The screen: a band of clear plastic round the front of the cockpit.
    let steps = if detailed { 10 } else { 6 };
    let screen = |k: u32, up: f32| {
        let a = (k as f32 / steps as f32 - 0.5) * 2.3;
        let (x, z) = (cx + (ca + 0.02 - up * 0.3) * a.cos(), (cb + 0.03) * a.sin());
        p(x, car_top(x, z) + up * (1.0 - 0.55 * (a / 1.15).powi(2)), z)
    };
    let clear = Color::new(0.75, 0.88, 0.95, 0.3);
    for k in 0..steps {
        let q = [screen(k, 0.0), screen(k + 1, 0.0), screen(k + 1, 0.2), screen(k, 0.2)];
        face(glass, q, Vec3::X, clear);
        tube(metal, q[3], q[2], 0.006, 4, CHROME);
    }
    // The roll bar and its stay.
    let bar_x = -0.62;
    let hoop = Arc {
        c: p(bar_x, car_top(bar_x, 0.2) - 0.03, 0.0),
        u: Vec3::Z * 0.2,
        v: Vec3::Y * 0.36,
        turns: (0.0, 0.5),
    };
    arc(metal, hoop, 0.017, if detailed { 10 } else { 6 }, CHROME);
    let peak = hoop.c + hoop.v;
    tube(metal, peak, p(-1.0, car_top(-1.0, 0.0), 0.0), 0.013, 5, CHROME);
    // The filler cap on the nose.
    let cap = [(0.0, 0.04), (0.012, 0.04), (0.02, 0.03), (0.022, 0.0)];
    spun(metal, p(0.95, car_top(0.95, 0.0) - 0.004, 0.0), Vec3::Y, &cap, 12, CHROME, false);
}

/// The scissor lift under the car: a frame on the floor, crossed arms, a
/// ram, and the deck the body rests on.
fn lift(paint: &mut MeshBuilder, metal: &mut MeshBuilder, decal: &mut MeshBuilder, at: Vec3) {
    let top = at.y + car_section(0.0).0 - car_section(0.0).1 - 0.03;
    let p = |x: f32, y: f32, z: f32| vec3(at.x + x, y, at.z + z);
    for sz in [-1.0f32, 1.0] {
        let z = sz * 0.27;
        paint.cuboid(p(0.0, 0.04, z), vec3(1.9, 0.08, 0.1), 0.0, LIFT_BLUE, 1.0);
        paint.cuboid(p(0.0, top - 0.09, z), vec3(1.9, 0.06, 0.1), 0.0, LIFT_BLUE, 1.0);
        // The arms, crossed on a pin.
        for sx in [-1.0f32, 1.0] {
            let (a, b) =
                (p(sx * 0.85, 0.09, z + sx * 0.03), p(-sx * 0.85, top - 0.12, z + sx * 0.03));
            let along = (b - a) / 2.0;
            let up = along.cross(Vec3::Z).normalize() * 0.04;
            obox(paint, (a + b) / 2.0, along, up, Vec3::Z * 0.02, tone(LIFT_BLUE, 1.15));
        }
        tube(
            metal,
            p(0.0, top / 2.0 - 0.02, z - 0.07),
            p(0.0, top / 2.0 - 0.02, z + 0.07),
            0.03,
            8,
            STEEL,
        );
    }
    // The ram.
    tube(metal, p(-0.7, 0.08, 0.0), p(-0.1, top / 2.0, 0.0), 0.045, 8, IRON);
    tube(metal, p(-0.1, top / 2.0, 0.0), p(0.3, top - 0.14, 0.0), 0.025, 8, CHROME);
    for (x, y) in [(-0.7, 0.08), (0.3, top - 0.14), (0.0, top / 2.0 - 0.02)] {
        tube(metal, p(x, y, -0.27), p(x, y, 0.27), 0.018, 6, STEEL);
    }
    // The deck, with a striped edge and rubber blocks.
    paint.cuboid(p(0.0, top - 0.04, 0.0), vec3(2.0, 0.05, 0.7), 0.0, LIFT_BLUE, 1.0);
    for sz in [-1.0f32, 1.0] {
        let first = decal.len();
        let c = p(0.0, top - 0.04, sz * 0.352);
        crate::room::picture(decal, c, Vec3::X * sz, Vec3::Y, 2.0, 0.05, WHITE);
        for v in &mut decal.vertices[first..] {
            v.uv = vec2(
                v.uv.x * 0.75,
                HAZARD_V.0 + 0.004 + v.uv.y * (HAZARD_V.1 - HAZARD_V.0 - 0.008),
            );
        }
        for sx in [-1.0f32, 1.0] {
            paint.cuboid(p(sx * 0.6, top, sz * 0.2), vec3(0.16, 0.04, 0.12), 0.0, RUBBER, 1.0);
        }
    }
}

/// A red tool chest on castors with its drawers and handles, `yaw` 0
/// facing +Z; `top`: a second chest of small drawers stands on it.
fn tool_chest(
    red: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    dark: &mut MeshBuilder,
    s: Spot,
    top: bool,
) {
    let (w, d) = (0.72, 0.46);
    s.cube(red, vec3(0.0, 0.52, 0.0), vec3(w, 0.8, d), RED);
    s.cube(dark, vec3(0.0, 0.925, 0.0), vec3(w + 0.01, 0.012, d + 0.01), rgb(34, 34, 36));
    let drawers = |red: &mut MeshBuilder,
                   metal: &mut MeshBuilder,
                   y0: f32,
                   heights: &[f32],
                   w: f32,
                   z: f32| {
        let mut y = y0;
        for &h in heights {
            s.cube(
                red,
                vec3(0.0, y + h / 2.0, z),
                vec3(w - 0.05, h - 0.012, 0.016),
                tone(RED, 1.08),
            );
            s.cube(
                metal,
                vec3(0.0, y + h - 0.028, z + 0.012),
                vec3(w - 0.09, 0.016, 0.014),
                CHROME,
            );
            y += h;
        }
    };
    drawers(red, metal, 0.14, &[0.2, 0.16, 0.14, 0.1, 0.08, 0.08], w, d / 2.0);
    for (sx, sz) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let c = vec3(sx * (w / 2.0 - 0.07), 0.05, sz * (d / 2.0 - 0.07));
        tube(dark, s.p(c - Vec3::X * 0.02), s.p(c + Vec3::X * 0.02), 0.05, 10, RUBBER);
        s.cube(metal, c + Vec3::Y * 0.065, vec3(0.06, 0.03, 0.08), STEEL);
    }
    // The push handle at one end.
    for z in [-0.14f32, 0.14] {
        s.rod(metal, vec3(w / 2.0, 0.8, z), vec3(w / 2.0 + 0.06, 0.8, z), 0.008, 5, CHROME);
    }
    s.rod(
        metal,
        vec3(w / 2.0 + 0.06, 0.8, -0.16),
        vec3(w / 2.0 + 0.06, 0.8, 0.16),
        0.012,
        6,
        CHROME,
    );
    if top {
        let (w2, d2) = (0.68, 0.4);
        s.cube(red, vec3(0.0, 1.13, -0.02), vec3(w2, 0.4, d2), RED);
        drawers(red, metal, 0.94, &[0.1, 0.07, 0.07, 0.07, 0.06], w2, d2 / 2.0 - 0.02);
        // Its lid stands open against the wall, a tray of tools inside.
        s.cube(red, vec3(0.0, 1.5, -0.2), vec3(w2, 0.36, 0.03), RED);
        s.cube(dark, vec3(0.0, 1.335, -0.02), vec3(w2 - 0.04, 0.01, d2 - 0.06), rgb(40, 40, 44));
        for k in 0..5 {
            let x = -0.24 + k as f32 * 0.11;
            s.rod(metal, vec3(x, 1.35, -0.14), vec3(x + 0.03, 1.35, 0.1), 0.009, 4, CHROME);
        }
        for sx in [-1.0f32, 1.0] {
            s.rod(
                metal,
                vec3(sx * (w2 / 2.0), 1.1, -0.06),
                vec3(sx * (w2 / 2.0), 1.1, 0.06),
                0.01,
                5,
                CHROME,
            );
        }
    }
}

/// A steel drum standing at `at`, `band` painted round its middle.
fn drum(
    paint: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    at: Vec3,
    color: Color,
    band_c: Color,
    segs: u32,
) {
    let (r, h) = (0.29, 0.88);
    let mut profile = vec![(0.0, r - 0.01), (0.015, r)];
    for k in 1..3 {
        let y = h * k as f32 / 3.0;
        profile.extend_from_slice(&[(y - 0.02, r), (y, r + 0.012), (y + 0.02, r)]);
    }
    profile.extend_from_slice(&[(h - 0.015, r), (h, r + 0.008), (h + 0.012, r - 0.004)]);
    let first = paint.len();
    spun(paint, at, Vec3::Y, &profile, segs, color, false);
    for v in &mut paint.vertices[first..] {
        let y = v.position.y - at.y;
        if (h / 3.0 + 0.02..h * 2.0 / 3.0 - 0.02).contains(&y) {
            v.color =
                [(band_c.r * 255.0) as u8, (band_c.g * 255.0) as u8, (band_c.b * 255.0) as u8, 255];
        }
    }
    paint.disc(at + Vec3::Y * (h - 0.012), r - 0.004, segs, tone(color, 0.8));
    let bung = [(0.0, 0.03), (0.014, 0.03), (0.018, 0.0)];
    spun(metal, at + vec3(0.17, h - 0.012, 0.05), Vec3::Y, &bung, 8, STEEL, false);
    spun(
        metal,
        at + vec3(-0.16, h - 0.012, -0.1),
        Vec3::Y,
        &[(0.0, 0.016), (0.012, 0.016), (0.014, 0.0)],
        8,
        STEEL,
        false,
    );
}

/// A jerry can at `s`.
fn jerry_can(paint: &mut MeshBuilder, s: Spot, color: Color) {
    let (w, h, d) = (0.34, 0.4, 0.16);
    s.cube(paint, vec3(0.0, h / 2.0, 0.0), vec3(w, h, d), color);
    // The pressed cross on each side.
    for sz in [-1.0f32, 1.0] {
        for sx in [-1.0f32, 1.0] {
            let c = s.p(vec3(0.0, h / 2.0, sz * (d / 2.0 + 0.004)));
            let along = s.dir(vec3(sx * 0.12, 0.14, 0.0));
            let across = s.dir(vec3(-sx * 0.14, 0.12, 0.0).normalize() * 0.016);
            obox(paint, c, along, across, s.dir(Vec3::Z * 0.006), tone(color, 1.12));
        }
    }
    // The three bars of the handle and the cap.
    for z in [-0.05f32, 0.0, 0.05] {
        s.rod(paint, vec3(-0.11, h + 0.035, z), vec3(0.03, h + 0.035, z), 0.011, 5, color);
    }
    s.cube(paint, vec3(-0.12, h + 0.015, 0.0), vec3(0.03, 0.05, 0.13), color);
    s.cube(paint, vec3(0.03, h + 0.015, 0.0), vec3(0.03, 0.05, 0.13), color);
    spun(
        paint,
        s.p(vec3(0.11, h, 0.0)),
        Vec3::Y,
        &[(0.0, 0.035), (0.04, 0.035), (0.045, 0.0)],
        8,
        tone(color, 0.75),
        false,
    );
}

/// A tin on a shelf with a label from the atlas (`k`: which one).
fn tin(decal: &mut MeshBuilder, at: Vec3, (r, h): (f32, f32), k: usize, segs: u32) {
    let first = decal.len();
    spun(decal, at, Vec3::Y, &[(0.0, r), (h, r)], segs, WHITE, false);
    let u0 = (k % 8) as f32 / 8.0;
    for v in &mut decal.vertices[first..] {
        // The label goes twice round the tin.
        let u = (v.uv.x * 2.0).fract();
        let u = if v.uv.x >= 1.0 { 1.0 } else { u };
        v.uv = vec2(
            u0 + (0.006 + u * 0.988) / 8.0,
            LABELS_V.0 + 0.004 + (1.0 - v.uv.y) * (LABELS_V.1 - LABELS_V.0 - 0.008),
        );
    }
    // The lid, in the plain white of the atlas.
    let first = decal.len();
    decal.disc(at + Vec3::Y * h, r, segs, rgb(170, 172, 176));
    for v in &mut decal.vertices[first..] {
        v.uv = vec2(0.5, 0.97);
    }
}

/// The engine on its stand: a V8 with its heads, trumpets, pipes, pulleys
/// and bell housing, held by its back on a stand with castors.
fn engine(metal: &mut MeshBuilder, paint: &mut MeshBuilder, dark: &mut MeshBuilder, s: Spot) {
    let y = 0.95;
    let alloy = rgb(132, 136, 142);
    // The block, along its own X.
    s.cube(metal, vec3(0.0, y - 0.08, 0.0), vec3(0.56, 0.3, 0.3), alloy);
    s.cube(dark, vec3(0.0, y - 0.27, 0.0), vec3(0.5, 0.1, 0.26), rgb(40, 40, 44));
    for sz in [-1.0f32, 1.0] {
        // A bank of cylinders leaning out, its head and its red cover.
        let lean = s.dir(vec3(0.0, 0.72, sz * 0.7).normalize());
        let flat = s.dir(vec3(0.0, -0.7 * sz, 0.72).normalize());
        let c = s.p(vec3(0.0, y + 0.08, sz * 0.17));
        obox(metal, c, s.dir(Vec3::X * 0.27), lean * 0.09, flat * 0.1, alloy);
        obox(paint, c + lean * 0.12, s.dir(Vec3::X * 0.26), lean * 0.035, flat * 0.085, RED);
        for k in 0..4 {
            let x = -0.2 + k as f32 * 0.13;
            // A trumpet inside the vee, a pipe outside.
            let base = s.p(vec3(x, y + 0.12, sz * 0.06));
            let trumpet = [(0.0, 0.024), (0.09, 0.024), (0.13, 0.042)];
            spun(metal, base, s.dir(vec3(0.0, 1.0, -sz * 0.12)), &trumpet, 8, CHROME, false);
            let port = c + s.dir(Vec3::X * x) - lean * 0.03 + flat * sz * 0.1;
            let down = s.p(vec3(-0.2 + k as f32 * 0.05, y - 0.3, sz * 0.36));
            tube(metal, port, port + flat * sz * 0.08 - Vec3::Y * 0.04, 0.02, 6, rgb(150, 120, 96));
            tube(metal, port + flat * sz * 0.08 - Vec3::Y * 0.04, down, 0.02, 6, rgb(150, 120, 96));
        }
    }
    // Pulleys and a belt in front, the bell housing behind.
    let front = s.p(vec3(0.3, y - 0.12, 0.0));
    let ax = s.dir(Vec3::X);
    spun(metal, front, ax, &[(0.0, 0.09), (0.03, 0.09)], 14, STEEL, true);
    spun(
        metal,
        front + s.dir(vec3(0.0, 0.2, 0.12)),
        ax,
        &[(0.0, 0.05), (0.03, 0.05)],
        10,
        STEEL,
        true,
    );
    spun(
        metal,
        front + s.dir(vec3(0.0, 0.2, -0.12)),
        ax,
        &[(0.0, 0.045), (0.03, 0.045)],
        10,
        STEEL,
        true,
    );
    let bell = [(0.0, 0.16), (0.1, 0.19), (0.14, 0.19)];
    spun(metal, s.p(vec3(-0.42, y - 0.08, 0.0)), ax, &bell, 14, alloy, true);
    // The stand.
    let frame = rgb(34, 60, 110);
    s.cube(paint, vec3(-0.62, 0.5, 0.0), vec3(0.08, 0.86, 0.08), frame);
    s.cube(paint, vec3(-0.52, y - 0.08, 0.0), vec3(0.14, 0.2, 0.2), frame);
    s.cube(paint, vec3(-0.25, 0.1, 0.0), vec3(0.9, 0.07, 0.07), frame);
    s.cube(paint, vec3(-0.62, 0.1, 0.0), vec3(0.07, 0.07, 0.7), frame);
    s.cube(paint, vec3(0.18, 0.1, 0.0), vec3(0.07, 0.07, 0.5), frame);
    for (x, z) in [(-0.62, 0.33), (-0.62, -0.33), (0.18, 0.23), (0.18, -0.23)] {
        s.rod(dark, vec3(x - 0.02, 0.04, z), vec3(x + 0.02, 0.04, z), 0.04, 8, RUBBER);
    }
}

/// An enamelled shade of the lamp over the table, from its rim up.
const SHADE: [(f32, f32); 8] = [
    (0.0, 0.205),
    (0.012, 0.2),
    (0.05, 0.16),
    (0.085, 0.1),
    (0.105, 0.062),
    (0.17, 0.05),
    (0.2, 0.04),
    (0.23, 0.02),
];

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed { 18 } else { 10 };
    let ((block_px, floor_px), (atlas_px, view_px)) =
        both(|| both(blockwork, concrete), || both(atlas, evening));
    let block_tex = Some(kit.texture(block_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let atlas_tex = Some(kit.texture(atlas_px, true));
    let view_tex = Some(kit.texture(view_px, false));
    let (sheet_px, board_px) = both(sheet, pegboard);
    let sheet_tex = Some(kit.texture(sheet_px, true));
    let board_tex = Some(kit.texture(board_px, false));

    let ws = walls();
    let c = cell(quality);

    // The light: strip lights under the roof, the dusk and the forecourt's
    // lamp through the door, the caged lamp over the bench.
    let strips: Vec<Vec3> = [-3.6f32, 0.0, 3.6]
        .into_iter()
        .flat_map(|x| [-2.75f32, 2.75].map(|z| vec3(x, HEIGHT - 0.16, z)))
        .collect();
    let cage_lamp = vec3(-1.25, 2.02, HZ - 0.5);
    let pump = vec3(HX + 2.6, 0.0, -1.15);
    let mut lights = table_lights(vec3(1.0, 0.93, 0.8), table);
    for &p in &strips {
        lights.push(light(p - Vec3::Y * 0.1, vec3(0.9, 0.96, 1.0), 0.8, false));
    }
    lights.push(light(vec3(HX + 1.4, 1.3, 0.3), vec3(0.4, 0.5, 0.95), 1.3, false));
    lights.push(light(pump + Vec3::Y * 1.9, vec3(1.0, 0.72, 0.36), 1.6, false));
    lights.push(light(cage_lamp, vec3(1.0, 0.78, 0.46), 0.5, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.34, 0.34, 0.35), table, 1.9);
    lit.occlude_box(CAR + vec3(0.1, 0.42, 0.0), vec3(3.4, 0.5, 0.7));
    lit.occlude_box(vec3(0.0, 0.45, HZ - 0.38), vec3(3.3, 0.9, 0.72));
    lit.occlude_box(vec3(-HX + 0.3, 1.0, 0.7), vec3(0.5, 2.0, 2.3));

    let mut blocks = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut gloss = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let mut decal = MeshBuilder::default();
    let mut enamel = MeshBuilder::default();
    let mut body = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut view = MeshBuilder::default();
    let mut sheets = MeshBuilder::default();

    // --- The floor: sealed concrete, a bay of red paint round the table
    // inside a chequered border, yellow lines round the lift.
    let patch = |mb: &mut MeshBuilder, x: (f32, f32), z: (f32, f32), y: f32, color: Color| {
        let (nx, nz) = (((x.1 - x.0) / c).ceil() as u32, ((z.1 - z.0) / c).ceil() as u32);
        let first = mb.len();
        let (u, v) = (vec3(x.1 - x.0, 0.0, 0.0), vec3(0.0, 0.0, z.0 - z.1));
        mb.grid(vec3(x.0, y, z.1), u, v, nx.max(1), nz.max(1), color, 1.0);
        for v in &mut mb.vertices[first..] {
            v.uv = vec2(v.position.x, v.position.z) * 0.5;
        }
    };
    let mut floor = MeshBuilder::default();
    let grey = rgb(176, 176, 172);
    patch(&mut floor, (-HX, HX), (BAY.y, HZ), 0.0, grey);
    patch(&mut floor, (-HX, HX), (-HZ, -BAY.y), 0.0, grey);
    patch(&mut floor, (-HX, -BAY.x), (-BAY.y, BAY.y), 0.0, grey);
    patch(&mut floor, (BAY.x, HX), (-BAY.y, BAY.y), 0.0, grey);
    patch(&mut floor, (-BAY.x, BAY.x), (-BAY.y, BAY.y), 0.0, rgb(182, 62, 52));
    lit.floor(kit, floor, floor_tex, 0.13, (0.45, 50.0, 0.25));
    // The border: two rows of checks, laid whole along each side.
    let strip = |mb: &mut MeshBuilder, a: Vec3, b: Vec3, wide: Vec3, v: (f32, f32), per: f32| {
        let len = (b - a).length();
        let n = (len / c).ceil().max(1.0) as u32;
        let first = mb.len();
        mb.grid(a, b - a, wide, n, 1, WHITE, 1.0);
        for (i, p) in mb.vertices[first..].iter_mut().enumerate() {
            let t = (i as u32 % (n + 1)) as f32 / n as f32;
            let across = (i as u32 / (n + 1)) as f32;
            p.uv = vec2(t * len / per, v.0 + 0.004 + across * (v.1 - v.0 - 0.008));
        }
    };
    let y = 0.003;
    let checks = CHECK * 16.0;
    let (bx, bz) = (BAY.x, BAY.y);
    strip(&mut decal, vec3(-bx, y, bz), vec3(bx, y, bz), -Vec3::Z * CHECK, CHECKS_V, checks);
    strip(&mut decal, vec3(bx, y, -bz), vec3(-bx, y, -bz), Vec3::Z * CHECK, CHECKS_V, checks);
    let inner = bz - CHECK;
    strip(&mut decal, vec3(-bx, y, -inner), vec3(-bx, y, inner), Vec3::X * CHECK, CHECKS_V, checks);
    strip(&mut decal, vec3(bx, y, inner), vec3(bx, y, -inner), -Vec3::X * CHECK, CHECKS_V, checks);
    // Yellow lines round the lift's bay and a striped threshold at the door.
    let line = |mb: &mut MeshBuilder, x: (f32, f32), z: (f32, f32)| {
        patch(mb, x, z, 0.003, YELLOW);
        let n = mb.len();
        for v in &mut mb.vertices[n - 4.min(n)..] {
            v.uv = vec2(0.5, 0.97);
        }
    };
    let lines = decal.len();
    let (lx0, lx1, lz) = (CAR.x - 2.45, CAR.x + 2.45, -bz - 0.08);
    line(&mut decal, (lx0, lx1), (lz - 0.08, lz));
    line(&mut decal, (lx0, lx0 + 0.08), (-HZ + 0.02, lz - 0.08));
    line(&mut decal, (lx1 - 0.08, lx1), (-HZ + 0.02, lz - 0.08));
    for v in &mut decal.vertices[lines..] {
        v.uv = vec2(0.5, 0.97);
    }
    strip(
        &mut decal,
        vec3(HX - 0.02, y, DOOR_HALF),
        vec3(HX - 0.02, y, -DOOR_HALF),
        -Vec3::X * 0.2,
        HAZARD_V,
        1.6,
    );

    // --- The roof: ribbed steel sheet on steel beams, with conduits.
    let mut ceiling = MeshBuilder::default();
    let cc = c * 2.0;
    ceiling.grid(
        vec3(-HX, HEIGHT, -HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, 2.0 * HZ),
        (2.0 * HX / cc) as u32,
        (2.0 * HZ / cc) as u32,
        rgb(236, 234, 226),
        1.0,
    );
    for v in &mut ceiling.vertices {
        v.uv = vec2(v.position.z, v.position.x) / 0.72;
    }
    lit.add(kit, ceiling, sheet_tex);
    let beam = rgb(150, 44, 38);
    for x in [-4.4f32, -2.2, 0.0, 2.2, 4.4] {
        // An I-beam: two flanges and a web.
        for dy in [0.012f32, 0.228] {
            paint.cuboid(vec3(x, HEIGHT - dy, 0.0), vec3(0.16, 0.024, 2.0 * HZ), 0.0, beam, 1.0);
        }
        paint.cuboid(vec3(x, HEIGHT - 0.12, 0.0), vec3(0.02, 0.2, 2.0 * HZ), 0.0, beam, 1.0);
    }
    for z in [-1.3f32, 1.3] {
        tube(&mut metal, vec3(-HX, HEIGHT - 0.27, z), vec3(HX, HEIGHT - 0.27, z), 0.014, 5, STEEL);
    }
    // The strip lights: a white fitting with two tubes, hung on short rods.
    for &p in &strips {
        paint.cuboid(p + Vec3::Y * 0.03, vec3(1.5, 0.05, 0.2), 0.0, rgb(238, 238, 232), 1.0);
        for sz in [-1.0f32, 1.0] {
            let z = Vec3::Z * sz * 0.05;
            glow.cuboid(
                p - Vec3::Y * 0.012 + z,
                vec3(1.42, 0.03, 0.03),
                0.0,
                rgb(250, 253, 255),
                1.0,
            );
            let x = Vec3::X * sz * 0.5;
            tube(&mut metal, p + x + Vec3::Y * 0.05, p + x + Vec3::Y * 0.16, 0.006, 4, STEEL);
        }
        for sx in [-1.0f32, 1.0] {
            let end = p + vec3(sx * 0.73, 0.0, 0.0);
            paint.cuboid(end, vec3(0.04, 0.06, 0.14), 0.0, rgb(200, 200, 196), 1.0);
        }
        if detailed {
            kit.glow(p - Vec3::Y * 0.03, 0.5, Color::new(0.9, 0.96, 1.0, 0.28), false);
        }
    }

    // --- The walls: painted blockwork, grey below a red stripe, cream above.
    const BLOCK_UV: f32 = 1.0 / 1.6;
    let low = rgb(150, 154, 160);
    let stripe = rgb(206, 40, 34);
    let high = rgb(246, 236, 212);
    let door = (HZ - DOOR_HALF, HZ + DOOR_HALF, 0.0, DOOR_TOP);
    let windows: [(f32, f32, f32, f32); 3] = [1.4f32, 4.6, 7.8].map(|a| (a, a + 1.8, 2.12, 2.92));
    for (i, w) in ws.iter().enumerate() {
        let holes: &[(f32, f32, f32, f32)] = match i {
            1 => &windows,
            3 => &[door],
            _ => &[],
        };
        for (y0, y1, color) in [(0.0, 1.0, low), (1.0, 1.16, stripe), (1.16, HEIGHT, high)] {
            // (Only the openings that reach into this band of the wall.)
            let within: Vec<(f32, f32, f32, f32)> = holes
                .iter()
                .filter(|h| h.2 < y1 && h.3 > y0)
                .map(|h| (h.0, h.1, h.2.max(y0), h.3.min(y1)))
                .collect();
            wall_with_holes(&mut blocks, w, &within, y0, y1, c, color, BLOCK_UV);
        }
        // A dark kerb line at the foot, and a thin black line over the stripe.
        let mut at = 0.0;
        for &(a, b, lo, _) in holes.iter().chain(&[(w.length, w.length, 0.0, 0.0)]) {
            if lo < 0.1 && a > at {
                let mid = (at + a) / 2.0;
                wall_box(
                    &mut paint,
                    w,
                    mid,
                    0.06,
                    0.008,
                    vec3(a - at, 0.12, 0.016),
                    rgb(60, 62, 66),
                );
                wall_box(
                    &mut paint,
                    w,
                    mid,
                    1.17,
                    0.004,
                    vec3(a - at, 0.022, 0.008),
                    rgb(30, 30, 32),
                );
            }
            at = if lo < 0.1 { b } else { at };
        }
    }

    // --- The front wall: three high windows on the dusk.
    let w = &ws[1];
    for &(a, b, lo, hi) in &windows {
        window_frame(&mut dark, w, (a, b, lo, hi), 0.16, (4, 2), 0.05, rgb(52, 56, 62));
        let center =
            w.start + w.along * (a + b) / 2.0 - w.inward * 0.15 + Vec3::Y * (lo + hi) / 2.0;
        let first = view.len();
        crate::room::picture(&mut view, center, w.along, Vec3::Y, b - a, hi - lo, WHITE);
        let u0 = 0.08 + a / w.length * 0.6;
        for v in &mut view.vertices[first..] {
            v.uv = vec2(u0 + v.uv.x * 0.16, 0.06 + v.uv.y * 0.22);
        }
    }

    // --- The right-hand wall: the roller door, half open on the forecourt.
    {
        let x = HX;
        // The reveals and the steel guides.
        for sz in [-1.0f32, 1.0] {
            let z = sz * (DOOR_HALF + 0.04);
            paint.cuboid(
                vec3(x + 0.1, DOOR_TOP / 2.0, z),
                vec3(0.34, DOOR_TOP, 0.08),
                0.0,
                rgb(70, 74, 80),
                1.0,
            );
            let guide = vec3(x + 0.1, DOOR_TOP / 2.0, sz * (DOOR_HALF - 0.03));
            metal.cuboid(guide, vec3(0.09, DOOR_TOP, 0.06), 0.0, STEEL, 1.0);
        }
        paint.cuboid(
            vec3(x + 0.1, DOOR_TOP + 0.03, 0.0),
            vec3(0.34, 0.06, 2.0 * DOOR_HALF + 0.16),
            0.0,
            rgb(70, 74, 80),
            1.0,
        );
        // The curtain of ribbed slats, its bottom rail, and the barrel it
        // rolls on in its box under the roof.
        let first = sheets.len();
        let n = (2.0 * DOOR_HALF / c).ceil() as u32;
        sheets.grid(
            vec3(x + 0.1, CURTAIN, DOOR_HALF),
            vec3(0.0, 0.0, -2.0 * DOOR_HALF),
            vec3(0.0, DOOR_TOP - CURTAIN, 0.0),
            n,
            4,
            rgb(176, 44, 38),
            1.0,
        );
        for v in &mut sheets.vertices[first..] {
            v.uv = vec2(v.position.z * 0.5, v.position.y / 0.72);
        }
        metal.cuboid(
            vec3(x + 0.1, CURTAIN, 0.0),
            vec3(0.05, 0.09, 2.0 * DOOR_HALF - 0.1),
            0.0,
            STEEL,
            1.0,
        );
        dark.cuboid(
            vec3(x + 0.1, CURTAIN - 0.055, 0.0),
            vec3(0.04, 0.03, 2.0 * DOOR_HALF - 0.1),
            0.0,
            RUBBER,
            1.0,
        );
        tube(
            &mut metal,
            vec3(x + 0.075, CURTAIN + 0.0, -0.25),
            vec3(x + 0.075, CURTAIN, 0.25),
            0.012,
            5,
            CHROME,
        );
        paint.cuboid(
            vec3(x - 0.14, DOOR_TOP + 0.17, 0.0),
            vec3(0.3, 0.3, 2.0 * DOOR_HALF + 0.3),
            0.0,
            rgb(96, 100, 108),
            1.0,
        );
        // The push buttons beside it, on a conduit from the roof.
        let bz = -DOOR_HALF - 0.4;
        paint.cuboid(vec3(x - 0.04, 1.35, bz), vec3(0.08, 0.26, 0.14), 0.0, rgb(214, 196, 60), 1.0);
        for (dy, color) in
            [(0.07f32, rgb(40, 150, 60)), (0.0, rgb(30, 30, 30)), (-0.07, rgb(200, 30, 26))]
        {
            spun(
                &mut gloss,
                vec3(x - 0.08, 1.35 + dy, bz),
                -Vec3::X,
                &[(0.0, 0.022), (0.012, 0.02), (0.014, 0.0)],
                8,
                color,
                false,
            );
        }
        tube(
            &mut metal,
            vec3(x - 0.02, 1.48, bz),
            vec3(x - 0.02, HEIGHT - 0.25, bz),
            0.012,
            5,
            STEEL,
        );

        // Outside: the apron, the evening beyond, an old pump with its
        // lit globe, and two bollards.
        let mut apron = MeshBuilder::default();
        let far = 5.2;
        apron.grid(
            vec3(x, -0.002, 5.5),
            vec3(far, 0.0, 0.0),
            vec3(0.0, 0.0, -11.0),
            13,
            22,
            rgb(120, 122, 126),
            0.5,
        );
        lit.add(kit, apron, floor_tex);
        // (Its horizon is set low, as from a garage on a hill.)
        let first = view.len();
        crate::room::picture(
            &mut view,
            vec3(x + far, 1.7, 0.0),
            -Vec3::Z,
            Vec3::Y,
            13.0,
            3.4,
            WHITE,
        );
        for v in &mut view.vertices[first..] {
            v.uv.y *= 0.8;
        }
        for sz in [-1.0f32, 1.0] {
            let at = vec3(x + 1.5, 0.0, sz * (DOOR_HALF + 0.35));
            paint.lathe(at, &[(0.0, 0.07), (0.7, 0.07), (0.76, 0.05), (0.78, 0.0)], 10, YELLOW);
            paint.lathe(at + Vec3::Y * 0.5, &[(0.0, 0.072), (0.1, 0.072)], 10, rgb(30, 30, 32));
        }
        let s = Spot::new(pump, -FRAC_PI_2);
        s.cube(&mut gloss, vec3(0.0, 0.05, 0.0), vec3(0.6, 0.1, 0.44), rgb(70, 72, 76));
        s.cube(&mut gloss, vec3(0.0, 0.8, 0.0), vec3(0.5, 1.4, 0.36), RED);
        s.cube(&mut gloss, vec3(0.0, 1.1, 0.186), vec3(0.36, 0.5, 0.01), CREAM);
        s.cube(&mut gloss, vec3(0.0, 1.53, 0.0), vec3(0.42, 0.06, 0.3), CREAM);
        let first = decal.len();
        disc_facing(&mut decal, s.p(vec3(0.0, 1.14, 0.194)), s.dir(Vec3::Z), 0.13, 16, WHITE);
        into_cell(&mut decal, first, GAUGE);
        gloss.lathe(
            s.p(vec3(0.0, 1.56, 0.0)),
            &[(0.0, 0.07), (0.05, 0.05), (0.08, 0.05)],
            10,
            CHROME,
        );
        ball(&mut glow, s.p(vec3(0.0, 1.82, 0.0)), Vec3::splat(0.19), 14, rgb(255, 236, 190));
        s.rod(&mut dark, vec3(0.26, 1.2, 0.0), vec3(0.3, 0.5, 0.05), 0.016, 5, RUBBER);
        s.rod(&mut dark, vec3(0.3, 0.5, 0.05), vec3(0.27, 0.95, 0.12), 0.016, 5, RUBBER);
        if detailed {
            kit.glow(s.p(vec3(0.0, 1.82, 0.0)), 0.55, Color::new(1.0, 0.8, 0.5, 0.45), false);
        }
    }

    // --- The back wall: the car on its lift, the signs over it.
    let car_parts = CarParts {
        body: &mut body,
        decal: &mut decal,
        metal: &mut metal,
        dark: &mut dark,
        glass: &mut glass,
    };
    car(car_parts, CAR, detailed);
    lift(&mut paint, &mut metal, &mut decal, CAR);
    // A drip tray under the engine.
    paint.cuboid(vec3(CAR.x - 1.1, 0.02, CAR.z), vec3(0.7, 0.03, 0.5), 0.0, rgb(60, 62, 66), 1.0);
    let w = &ws[0];
    let on_wall = |w: &Wall, along: f32, y: f32, out: f32| {
        w.start + w.along * along + Vec3::Y * y + w.inward * out
    };
    // The great round sign, with a steel rim, between two crossed flags.
    let sign_at = on_wall(w, HX + CAR.x, 2.28, 0.03);
    round_sign(&mut enamel, sign_at, w.inward, 0.6, SIGNS[0]);
    for (sx, k) in [(-1.0f32, 1usize), (1.0, 2)] {
        let at = on_wall(w, HX + CAR.x + sx * 2.9, 2.3, 0.02);
        if k == 1 {
            round_sign(&mut enamel, at, w.inward, 0.4, SIGNS[k]);
        } else {
            plate(&mut enamel, at, w.along, Vec3::Y, vec2(0.7, 0.8), SIGNS[k]);
        }
    }
    // The flags: a pole each, the cloth in gentle waves.
    for sx in [-1.0f32, 1.0] {
        let foot = on_wall(w, HX + CAR.x + sx * 0.95, 1.72, 0.05);
        let lean = vec3(sx * 0.62, 0.78, 0.0).normalize();
        tube(&mut paint, foot, foot + lean * 1.25, 0.014, 6, WOOD);
        ball(&mut metal, foot + lean * 1.26, Vec3::splat(0.024), 8, CHROME);
        let across = vec3(sx * 0.78, -0.62, 0.0).normalize();
        let (nu, nv) = (8u32, 5u32);
        let first = decal.len() as u16;
        for j in 0..=nv {
            for i in 0..=nu {
                let (fu, fv) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let wave = (fu * 7.0 + fv * 2.0).sin() * 0.03 * fu;
                let p =
                    foot + lean * (1.22 - fv * 0.52) + across * fu * 0.74 + Vec3::Z * (0.03 + wave)
                        - Vec3::Y * fu * fu * 0.1;
                let v = CHECKS_V.0
                    + 0.004
                    + (fv * 4.0 % 1.0).min(0.999) * (CHECKS_V.1 - CHECKS_V.0 - 0.008);
                let n = vec3(-wave * 6.0, 0.0, 1.0).normalize();
                decal.push(p, vec2(fu * 0.1875, v), n, WHITE);
            }
        }
        for j in 0..nv as u16 {
            for i in 0..nu as u16 {
                let a = first + j * (nu as u16 + 1) + i;
                let b = a + nu as u16 + 1;
                decal.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }
    // A row of number plates either side, under the smaller signs.
    for (k, along) in [1.15f32, 1.75, 9.45, 10.05].into_iter().enumerate() {
        let at = on_wall(w, along + 0.1, 1.62, 0.012);
        let cell = (k as f32 / 4.0, PLATES_V.0, (k + 1) as f32 / 4.0, PLATES_V.1);
        plate(&mut enamel, at, w.along, Vec3::Y, vec2(0.52, 0.2), cell);
    }

    // The tall chest to the left of the car, the compressor beyond it.
    let chest = Spot::new(vec3(-3.25, 0.0, -HZ + 0.3), 0.0);
    tool_chest(&mut gloss, &mut metal, &mut dark, chest, true);
    lit.occlude_box(vec3(-3.25, 0.7, -HZ + 0.3), vec3(0.72, 1.4, 0.46));
    {
        // The compressor: a red tank on wheels, the motor and the pump on it.
        let s = Spot::new(vec3(-4.55, 0.0, -HZ + 0.42), 0.0);
        let tank = [
            (-0.5, 0.0),
            (-0.47, 0.12),
            (-0.4, 0.2),
            (-0.3, 0.22),
            (0.3, 0.22),
            (0.4, 0.2),
            (0.47, 0.12),
            (0.5, 0.0),
        ];
        spun(&mut gloss, s.p(vec3(0.0, 0.42, 0.0)), Vec3::X, &tank, segs, RED, false);
        for sx in [-1.0f32, 1.0] {
            s.cube(&mut dark, vec3(sx * 0.3, 0.12, 0.0), vec3(0.05, 0.2, 0.36), IRON);
        }
        for sz in [-1.0f32, 1.0] {
            s.rod(
                &mut dark,
                vec3(-0.3, 0.09, sz * 0.2),
                vec3(-0.3, 0.09, sz * 0.25),
                0.09,
                10,
                RUBBER,
            );
        }
        s.cube(&mut dark, vec3(0.0, 0.655, 0.0), vec3(0.7, 0.03, 0.26), IRON);
        spun(
            &mut gloss,
            s.p(vec3(-0.3, 0.78, 0.0)),
            Vec3::X,
            &[(0.0, 0.0), (0.0, 0.1), (0.3, 0.1), (0.3, 0.0)],
            12,
            rgb(60, 64, 70),
            false,
        );
        s.cube(&mut metal, vec3(0.2, 0.77, 0.0), vec3(0.16, 0.2, 0.16), STEEL);
        for k in 0..5 {
            s.cube(
                &mut metal,
                vec3(0.2, 0.9 + k as f32 * 0.022, 0.0),
                vec3(0.2, 0.008, 0.2),
                STEEL,
            );
        }
        s.cube(&mut dark, vec3(0.02, 0.8, 0.12), vec3(0.5, 0.24, 0.03), rgb(30, 30, 32));
        let first = decal.len();
        disc_facing(&mut decal, s.p(vec3(0.42, 0.62, 0.1)), Vec3::Z, 0.05, 12, WHITE);
        into_cell(&mut decal, first, GAUGE);
        s.rod(&mut metal, vec3(0.42, 0.6, 0.0), vec3(0.42, 0.62, 0.095), 0.012, 5, STEEL);
        // Its yellow hose, coiled on a hook on the wall.
        let hook = vec3(-4.55, 1.62, -HZ + 0.07);
        tube(&mut metal, hook - Vec3::Z * 0.07, hook + Vec3::Z * 0.06, 0.012, 5, STEEL);
        let turns = if detailed { 5 } else { 2 };
        let steps = if detailed { 14 } else { 10 };
        for t in 0..turns {
            let ring = Arc {
                c: hook + vec3(0.0, -0.2, -0.03 + t as f32 * 0.022),
                u: Vec3::X * (0.2 + (t % 2) as f32 * 0.012),
                v: Vec3::Y * 0.21,
                turns: (0.0, 1.0),
            };
            arc(&mut paint, ring, 0.011, steps, YELLOW);
        }
        tube(
            &mut paint,
            hook + vec3(0.2, -0.2, 0.05),
            vec3(-4.2, 0.66, -HZ + 0.36),
            0.011,
            5,
            YELLOW,
        );
    }

    // To the right of the car: a low chest, and drums in the corner.
    let cart = Spot::new(vec3(3.3, 0.0, -HZ + 0.3), 0.0);
    tool_chest(&mut gloss, &mut metal, &mut dark, cart, false);
    lit.occlude_box(vec3(3.3, 0.47, -HZ + 0.3), vec3(0.72, 0.94, 0.46));
    // A helmet and a pair of goggles on it.
    let helmet = vec3(3.18, 0.93 + 0.115, -HZ + 0.3);
    ball(&mut gloss, helmet, vec3(0.13, 0.115, 0.12), 14, CREAM);
    gloss.cuboid(helmet + vec3(0.0, 0.07, 0.0), vec3(0.266, 0.1, 0.05), 0.0, RED, 1.0);
    dark.cuboid(helmet + vec3(0.0, -0.07, 0.0), vec3(0.24, 0.09, 0.2), 0.0, rgb(44, 30, 22), 1.0);
    dark.cuboid(vec3(3.5, 0.955, -HZ + 0.36), vec3(0.16, 0.05, 0.07), 0.3, rgb(40, 34, 30), 1.0);
    drum(&mut gloss, &mut metal, vec3(4.5, 0.0, -HZ + 0.38), RED, CREAM, segs);
    drum(
        &mut gloss,
        &mut metal,
        vec3(5.12, 0.0, -HZ + 0.4),
        rgb(52, 72, 104),
        rgb(52, 72, 104),
        segs,
    );
    drum(&mut gloss, &mut metal, vec3(5.1, 0.0, -HZ + 1.02), CREAM, RED, segs);
    // A funnel in one, a hand pump in another.
    gloss.lathe(
        vec3(4.67, 0.86, -HZ + 0.43),
        &[(0.0, 0.015), (0.1, 0.02), (0.2, 0.12), (0.21, 0.12)],
        12,
        STEEL,
    );
    tube(&mut metal, vec3(4.94, 0.86, -HZ + 0.35), vec3(4.94, 1.3, -HZ + 0.35), 0.02, 6, STEEL);
    tube(&mut metal, vec3(4.94, 1.28, -HZ + 0.35), vec3(5.2, 1.2, -HZ + 0.45), 0.012, 5, STEEL);
    tube(&mut metal, vec3(4.94, 1.3, -HZ + 0.35), vec3(4.8, 1.38, -HZ + 0.3), 0.009, 5, IRON);

    // --- The front wall: the bench, the board of tools, the caged lamp.
    {
        let s = Spot::new(vec3(0.0, 0.0, HZ - 0.38), PI);
        let (len, deep, top) = (3.3, 0.72, 0.9);
        s.cube(&mut paint, vec3(0.0, top - 0.03, 0.0), vec3(len, 0.06, deep), WOOD);
        s.cube(
            &mut paint,
            vec3(0.0, top - 0.065, deep / 2.0 - 0.01),
            vec3(len, 0.02, 0.02),
            tone(WOOD, 0.8),
        );
        let frame = rgb(72, 80, 92);
        for x in [-len / 2.0 + 0.06, 0.0, len / 2.0 - 0.06] {
            for z in [-deep / 2.0 + 0.06, deep / 2.0 - 0.06] {
                s.cube(
                    &mut paint,
                    vec3(x, (top - 0.06) / 2.0, z),
                    vec3(0.05, top - 0.06, 0.05),
                    frame,
                );
            }
        }
        s.cube(&mut paint, vec3(0.0, 0.2, 0.0), vec3(len - 0.1, 0.03, deep - 0.1), frame);
        s.cube(
            &mut paint,
            vec3(0.0, top - 0.1, deep / 2.0 - 0.06),
            vec3(len - 0.1, 0.06, 0.03),
            frame,
        );
        // Drawers under one end, things on the shelf below.
        s.cube(&mut gloss, vec3(-1.05, 0.56, 0.02), vec3(1.0, 0.52, deep - 0.12), RED);
        for k in 0..3 {
            let y = 0.4 + k as f32 * 0.165;
            s.cube(
                &mut gloss,
                vec3(-1.05, y, deep / 2.0 - 0.04),
                vec3(0.94, 0.15, 0.016),
                tone(RED, 1.08),
            );
            s.cube(
                &mut metal,
                vec3(-1.05, y + 0.045, deep / 2.0 - 0.025),
                vec3(0.5, 0.014, 0.014),
                CHROME,
            );
        }
        jerry_can(&mut gloss, Spot::new(s.p(vec3(0.5, 0.215, 0.05)), PI + 0.2), rgb(74, 92, 60));
        jerry_can(&mut gloss, Spot::new(s.p(vec3(1.0, 0.215, 0.0)), PI - 0.1), RED);
        s.cube(&mut paint, vec3(-0.25, 0.33, 0.0), vec3(0.5, 0.22, 0.4), rgb(150, 116, 78));
        // The vice at the right-hand end.
        let v = vec3(1.25, top, deep / 2.0 - 0.14);
        let cast = rgb(44, 72, 120);
        s.cube(&mut gloss, v + vec3(0.0, 0.03, 0.0), vec3(0.2, 0.06, 0.2), cast);
        s.cube(&mut gloss, v + vec3(0.0, 0.11, -0.02), vec3(0.12, 0.12, 0.2), cast);
        s.cube(&mut gloss, v + vec3(0.0, 0.2, -0.03), vec3(0.16, 0.08, 0.05), cast);
        s.cube(&mut gloss, v + vec3(0.0, 0.2, 0.08), vec3(0.16, 0.08, 0.05), cast);
        s.cube(&mut gloss, v + vec3(0.0, 0.13, 0.13), vec3(0.08, 0.08, 0.1), cast);
        for z in [-0.002f32, 0.052] {
            s.cube(&mut metal, v + vec3(0.0, 0.225, z), vec3(0.16, 0.03, 0.008), STEEL);
        }
        s.rod(&mut metal, v + vec3(0.0, 0.12, 0.18), v + vec3(0.0, 0.12, 0.26), 0.014, 6, CHROME);
        s.rod(
            &mut metal,
            v + vec3(-0.01, 0.03, 0.24),
            v + vec3(0.02, 0.23, 0.24),
            0.007,
            5,
            CHROME,
        );
        // On the bench: a red tool box, an oil can, tins, a rag.
        s.cube(&mut gloss, vec3(-0.9, top + 0.09, -0.08), vec3(0.46, 0.18, 0.22), RED);
        s.cube(&mut gloss, vec3(-0.9, top + 0.2, -0.08), vec3(0.46, 0.05, 0.16), tone(RED, 0.9));
        s.rod(
            &mut metal,
            vec3(-1.05, top + 0.25, -0.08),
            vec3(-0.75, top + 0.25, -0.08),
            0.01,
            5,
            CHROME,
        );
        for sx in [-1.05f32, -0.75] {
            s.rod(
                &mut metal,
                vec3(sx, top + 0.2, -0.08),
                vec3(sx, top + 0.25, -0.08),
                0.007,
                4,
                CHROME,
            );
        }
        let can = s.p(vec3(0.5, top, -0.12));
        gloss.lathe(
            can,
            &[(0.0, 0.05), (0.07, 0.05), (0.1, 0.012), (0.14, 0.008)],
            10,
            rgb(190, 150, 50),
        );
        tube(
            &mut gloss,
            can + Vec3::Y * 0.13,
            can + vec3(-0.16, 0.2, 0.0),
            0.005,
            4,
            rgb(190, 150, 50),
        );
        if medium {
            for (k, (x, z)) in [(-0.15f32, -0.2f32), (0.02, -0.16), (0.2, -0.22), (0.82, -0.2)]
                .into_iter()
                .enumerate()
            {
                tin(
                    &mut decal,
                    s.p(vec3(x, top, z)),
                    (0.05 + (k % 2) as f32 * 0.012, 0.13 + (k % 3) as f32 * 0.03),
                    k + 2,
                    10,
                );
            }
            paint.cuboid(
                s.p(vec3(0.15, top + 0.012, 0.16)),
                vec3(0.24, 0.02, 0.16),
                0.4,
                rgb(196, 60, 50),
                1.0,
            );
        }
        // The board of tools in its frame, over the bench.
        let w = &ws[1];
        let (bw, bh, by) = (3.2f32, 0.96f32, 1.54f32);
        let at = on_wall(w, HX, by, 0.03);
        let mut board = MeshBuilder::default();
        crate::room::picture(&mut board, at, w.along, Vec3::Y, bw, bh, WHITE);
        lit.add(kit, board, board_tex);
        for (dy, size) in
            [(bh / 2.0, vec3(bw + 0.08, 0.04, 0.04)), (-bh / 2.0, vec3(bw + 0.08, 0.04, 0.04))]
        {
            wall_box(&mut paint, w, HX, by + dy, 0.03, size, tone(WOOD, 0.75));
        }
        for dx in [-bw / 2.0, bw / 2.0] {
            wall_box(&mut paint, w, HX + dx, by, 0.03, vec3(0.04, bh, 0.04), tone(WOOD, 0.75));
        }
        // The caged lamp on its hook, its flex looped back to the wall.
        let hook = vec3(cage_lamp.x, HEIGHT - 0.24, cage_lamp.z);
        tube(&mut dark, hook, cage_lamp + Vec3::Y * 0.2, 0.006, 4, RUBBER);
        tube(
            &mut dark,
            cage_lamp + Vec3::Y * 0.2,
            cage_lamp + Vec3::Y * 0.09,
            0.02,
            6,
            rgb(190, 60, 40),
        );
        ball(&mut glow, cage_lamp, vec3(0.045, 0.065, 0.045), 10, rgb(255, 232, 170));
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let ring = Arc { c: cage_lamp, u: d * 0.065, v: Vec3::Y * -0.1, turns: (-0.2, 0.25) };
            arc(&mut metal, ring, 0.003, 4, STEEL);
        }
        if detailed {
            kit.glow(cage_lamp, 0.3, Color::new(1.0, 0.82, 0.5, 0.5), false);
        }
        // A stool before the bench.
        let st = vec3(0.7, 0.0, HZ - 1.05);
        gloss.lathe(
            st + Vec3::Y * 0.6,
            &[(0.0, 0.15), (0.04, 0.17), (0.06, 0.16), (0.07, 0.0)],
            14,
            RED,
        );
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.6;
            let d = vec3(a.cos(), 0.0, a.sin());
            tube(&mut metal, st + d * 0.2, st + d * 0.1 + Vec3::Y * 0.6, 0.012, 5, CHROME);
        }
        let ring = Arc {
            c: st + Vec3::Y * 0.25,
            u: Vec3::X * 0.158,
            v: Vec3::Z * 0.158,
            turns: (0.0, 1.0),
        };
        arc(&mut metal, ring, 0.008, 12, CHROME);
    }
    // The parts washer in the front corner: a red tub on legs, its lid up.
    {
        let s = Spot::new(vec3(-3.3, 0.0, HZ - 0.4), PI);
        s.cube(&mut gloss, vec3(0.0, 0.72, 0.0), vec3(0.8, 0.3, 0.55), RED);
        s.cube(&mut dark, vec3(0.0, 0.872, 0.0), vec3(0.72, 0.006, 0.47), rgb(30, 34, 40));
        s.cube(&mut gloss, vec3(0.0, 1.14, -0.27), vec3(0.8, 0.55, 0.025), RED);
        for (sx, sz) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            s.cube(&mut paint, vec3(sx * 0.36, 0.29, sz * 0.24), vec3(0.04, 0.58, 0.04), IRON);
        }
        s.cube(&mut paint, vec3(0.0, 0.2, 0.0), vec3(0.74, 0.02, 0.5), IRON);
        s.rod(&mut metal, vec3(0.2, 0.87, -0.18), vec3(0.2, 1.06, -0.18), 0.01, 5, CHROME);
        s.rod(&mut metal, vec3(0.2, 1.06, -0.18), vec3(0.2, 1.0, 0.0), 0.01, 5, CHROME);
        drum(&mut gloss, &mut metal, vec3(-4.3, 0.0, HZ - 0.42), rgb(52, 72, 104), CREAM, segs);
    }
    // A fire extinguisher and a first row of plates at the other end.
    {
        let at = vec3(3.2, 0.0, HZ - 0.16);
        gloss.lathe(
            at + Vec3::Y * 0.3,
            &[(0.0, 0.07), (0.01, 0.08), (0.42, 0.08), (0.48, 0.05), (0.5, 0.03), (0.54, 0.03)],
            12,
            RED,
        );
        tube(&mut dark, at + vec3(0.0, 0.84, 0.0), at + vec3(0.1, 0.62, -0.06), 0.012, 5, RUBBER);
        metal.cuboid(at + vec3(0.0, 0.86, -0.02), vec3(0.04, 0.04, 0.12), 0.0, IRON, 1.0);
        let w = &ws[1];
        for (k, along) in [0.55f32, 1.15].into_iter().enumerate() {
            let at = on_wall(w, along, 1.62, 0.012);
            let cell = ((k + 2) as f32 / 4.0, PLATES_V.0, (k + 3) as f32 / 4.0, PLATES_V.1);
            plate(&mut enamel, at, w.along, Vec3::Y, vec2(0.52, 0.2), cell);
        }
        // A trolley jack on the floor near the door.
        let s = Spot::new(vec3(4.3, 0.0, HZ - 0.75), 2.5);
        let along = s.dir(vec3(0.34, 0.03, 0.0));
        obox(
            &mut gloss,
            s.p(vec3(0.0, 0.1, 0.0)),
            along,
            Vec3::Y * 0.055,
            s.dir(Vec3::Z * 0.13),
            RED,
        );
        s.rod(&mut metal, vec3(0.3, 0.1, 0.0), vec3(0.0, 0.24, 0.0), 0.03, 6, STEEL);
        gloss.lathe(
            s.p(vec3(0.3, 0.14, 0.0)),
            &[(0.0, 0.03), (0.04, 0.06), (0.05, 0.06)],
            10,
            STEEL,
        );
        s.rod(&mut metal, vec3(-0.3, 0.16, 0.0), vec3(-0.95, 0.8, 0.0), 0.016, 6, CHROME);
        s.rod(&mut dark, vec3(-0.85, 0.7, 0.0), vec3(-0.97, 0.82, 0.0), 0.02, 6, RUBBER);
        for (x, r) in [(0.3f32, 0.045f32), (-0.3, 0.03)] {
            s.rod(&mut metal, vec3(x, r, -0.15), vec3(x, r, 0.15), r, 8, IRON);
        }
    }

    // --- The left-hand wall: shelves of tins, tyres, the engine on its stand.
    {
        let s = Spot::new(vec3(-HX + 0.27, 0.0, 0.75), FRAC_PI_2);
        let (len, deep, tall) = (2.3f32, 0.46f32, 2.1f32);
        let frame = rgb(72, 80, 92);
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                s.cube(
                    &mut paint,
                    vec3(sx * (len / 2.0 - 0.02), tall / 2.0, sz * (deep / 2.0 - 0.02)),
                    vec3(0.04, tall, 0.04),
                    frame,
                );
            }
        }
        let shelves = [0.12f32, 0.62, 1.1, 1.56, 2.0];
        for (j, &y) in shelves.iter().enumerate() {
            s.cube(&mut paint, vec3(0.0, y, 0.0), vec3(len, 0.035, deep), tone(frame, 1.25));
            if j == 4 {
                break;
            }
            let count = if detailed {
                9
            } else if medium {
                6
            } else {
                4
            };
            for k in 0..count {
                let h = hash(k, j as i32, 77);
                let x = -len / 2.0 + 0.16 + (len - 0.32) * k as f32 / (count - 1) as f32;
                let at = s.p(vec3(x, y + 0.018, 0.04 + (h - 0.5) * 0.1));
                match (j, k % 4) {
                    (0, _) if k % 3 == 0 => {
                        let c = [RED, rgb(74, 92, 60), CREAM][(k / 3 % 3) as usize];
                        jerry_can(&mut gloss, Spot::new(at, FRAC_PI_2 + h - 0.5), c);
                    }
                    (0, _) => tin(&mut decal, at, (0.1, 0.3), (k + j as i32) as usize, 10),
                    (2, 1) => {
                        s.cube(
                            &mut paint,
                            vec3(x, y + 0.1, 0.02),
                            vec3(0.2, 0.17, 0.26),
                            rgb(160, 124, 84),
                        );
                    }
                    _ => {
                        let r = 0.055 + (h * 3.0).floor() * 0.012;
                        let hh = 0.13 + hash(k, j as i32, 91) * 0.12;
                        tin(
                            &mut decal,
                            at,
                            (r, hh),
                            (k * 3 + j as i32 * 5) as usize,
                            if detailed { 10 } else { 6 },
                        );
                    }
                }
            }
        }
        // Spare tyres lie on top.
        for k in 0..2 {
            let at = s.p(vec3(-0.5 + k as f32 * 0.95, 2.02 + 0.11, 0.0));
            tyre(&mut dark, at, Vec3::Y, 0.31, 0.22, segs);
        }
    }
    // Two stacks of tyres in the back corner.
    for (x, z, n, r) in [(-HX + 0.42, -HZ + 1.3, 4, 0.33f32), (-HX + 0.4, -HZ + 2.05, 3, 0.3)] {
        for k in 0..n {
            let h = hash(k, n, 5) - 0.5;
            let at = vec3(x + h * 0.04, 0.12 + k as f32 * 0.235, z + h * 0.03);
            tyre(&mut dark, at, Vec3::Y, r, 0.235, segs);
        }
    }
    // The engine on its stand, out from the front corner.
    let stand = Spot::new(vec3(-4.35, 0.0, 2.72), 0.5);
    if medium {
        engine(&mut metal, &mut gloss, &mut dark, stand);
    } else {
        drum(&mut gloss, &mut metal, vec3(-4.4, 0.0, 2.8), RED, CREAM, segs);
    }
    // Signs and plates on the wall over the tyres and beside the shelves.
    let w = &ws[2];
    round_sign(&mut enamel, on_wall(w, HZ + 2.75, 2.2, 0.02), w.inward, 0.45, SIGNS[1]);
    plate(
        &mut enamel,
        on_wall(w, HZ - 2.7, 2.35, 0.02),
        w.along,
        Vec3::Y,
        vec2(0.62, 0.7),
        SIGNS[2],
    );
    for (k, (along, y)) in
        [(HZ + 2.3, 1.45f32), (HZ + 2.95, 1.45), (HZ - 2.7, 1.72), (HZ - 2.7, 1.45)]
            .into_iter()
            .enumerate()
    {
        let cell = (k as f32 / 4.0, PLATES_V.0, (k + 1) as f32 / 4.0, PLATES_V.1);
        plate(&mut enamel, on_wall(w, along, y, 0.012), w.along, Vec3::Y, vec2(0.52, 0.2), cell);
    }
    // A wall clock over the shelves.
    let first = decal.len();
    disc_facing(&mut decal, on_wall(w, HZ - 0.75, 2.62, 0.03), w.inward, 0.2, 20, WHITE);
    into_cell(&mut decal, first, GAUGE);
    let ring = Arc {
        c: on_wall(w, HZ - 0.75, 2.62, 0.03),
        u: Vec3::Z * 0.2,
        v: Vec3::Y * 0.2,
        turns: (0.0, 1.0),
    };
    arc(&mut metal, ring, 0.014, 16, CHROME);

    // --- The right-hand wall, either side of the door: tyres on a rack,
    // cans, and a chequered band over the door.
    let w = &ws[3];
    for k in 0..3 {
        let at = on_wall(w, HZ + DOOR_HALF + 0.55 + k as f32 * 0.52, 1.95, 0.2);
        tyre(&mut dark, at, w.along, 0.3, 0.2, segs);
    }
    for dy in [-0.3f32, 0.0] {
        let (a, b) = (
            on_wall(w, HZ + DOOR_HALF + 0.25, 1.95 + dy, 0.0),
            on_wall(w, HZ + DOOR_HALF + 1.95, 1.95 + dy, 0.0),
        );
        for along in [a, b] {
            tube(&mut metal, along, along + w.inward * 0.36, 0.012, 5, STEEL);
        }
        tube(&mut metal, a + w.inward * 0.36, b + w.inward * 0.36, 0.014, 5, STEEL);
    }
    jerry_can(&mut gloss, Spot::new(vec3(HX - 0.22, 0.0, DOOR_HALF + 0.55), -FRAC_PI_2), RED);
    jerry_can(
        &mut gloss,
        Spot::new(vec3(HX - 0.24, 0.0, DOOR_HALF + 1.0), -FRAC_PI_2 + 0.3),
        CREAM,
    );
    plate(
        &mut enamel,
        on_wall(w, HZ - DOOR_HALF - 1.2, 2.3, 0.02),
        w.along,
        Vec3::Y,
        vec2(0.7, 0.8),
        SIGNS[2],
    );

    lit.add(kit, blocks, block_tex);
    lit.add(kit, paint, None);
    lit.shiny(kit, gloss, None, ENAMEL);
    lit.shiny(kit, metal, None, POLISHED);
    lit.add(kit, dark, None);
    lit.add(kit, decal, atlas_tex);
    lit.shiny(kit, enamel, atlas_tex, ENAMEL);
    lit.shiny(kit, body, atlas_tex, (1.0, 90.0, 0.5));
    lit.shiny(kit, sheets, sheet_tex, SATIN);
    add_glow(kit, glow, None);
    let dusk = View { drift: 0.01, clouds: (0.0, 0.4), twinkle: 0.4, ..View::STILL };
    add_view(kit, view, view_tex, dusk);
    kit.add(glass, None, Surface::baked(1.2, 160.0, 0.6), Layer::Blended);
}

/// The lamp over the table: three enamelled shades on chains from a
/// yellow hoist beam, with its trolley, chain block and hook.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let detailed = quality >= Quality::High;
    let segs = if quality != Quality::Low { 28 } else { 16 };
    let mut shades = MeshBuilder::default();
    let mut frame = MeshBuilder::default();
    let mut steel = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let beam_y = HEIGHT - 0.42;
    let half = reach + 0.75;
    // The beam: an I-section hung from the roof's own beams.
    for dy in [-0.08f32, 0.08] {
        frame.cuboid(vec3(0.0, beam_y + dy, 0.0), vec3(2.0 * half, 0.02, 0.13), 0.0, YELLOW, 1.0);
    }
    frame.cuboid(vec3(0.0, beam_y, 0.0), vec3(2.0 * half, 0.15, 0.016), 0.0, YELLOW, 1.0);
    for sx in [-1.0f32, 1.0] {
        frame.cuboid(
            vec3(sx * half, beam_y, 0.0),
            vec3(0.02, 0.19, 0.15),
            0.0,
            rgb(30, 30, 32),
            1.0,
        );
        let x = sx * (half - 0.3);
        steel.cuboid(
            vec3(x, (beam_y + 0.09 + HEIGHT - 0.24) / 2.0, 0.0),
            vec3(0.06, HEIGHT - 0.24 - beam_y - 0.09, 0.06),
            0.0,
            STEEL,
            1.0,
        );
    }
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        shades.lathe(at, &SHADE, segs, RED);
        let rim = SHADE[0].1;
        glow.frustum_at(at, 0.004, rim * 0.96, 0.09, rim * 0.5, segs, rgb(255, 250, 236));
        glow.disc(at + Vec3::Y * 0.09, rim * 0.5, segs, rgb(255, 246, 224));
        ball(&mut glow, at + Vec3::Y * 0.05, Vec3::splat(0.04), 10, rgb(255, 255, 246));
        // The chain: links turned a quarter each, up to a clamp on the beam.
        let (y0, y1) = (LAMP_Y + 0.23, beam_y - 0.12);
        if detailed {
            let n = ((y1 - y0) / 0.034) as u32;
            for k in 0..n {
                let y = y0 + (y1 - y0) * (k as f32 + 0.5) / n as f32;
                let size =
                    if k % 2 == 0 { vec3(0.022, 0.04, 0.006) } else { vec3(0.006, 0.04, 0.022) };
                steel.cuboid(vec3(x, y, 0.0), size, 0.0, STEEL, 1.0);
            }
        } else {
            tube(&mut steel, vec3(x, y0, 0.0), vec3(x, y1, 0.0), 0.007, 5, STEEL);
        }
        steel.cuboid(vec3(x, beam_y - 0.1, 0.0), vec3(0.05, 0.04, 0.16), 0.0, IRON, 1.0);
    }
    // The trolley on the beam with its chain block and hook, at one end.
    let tx = half - 0.75;
    for sz in [-1.0f32, 1.0] {
        steel.cuboid(vec3(tx, beam_y - 0.03, sz * 0.085), vec3(0.2, 0.2, 0.012), 0.0, IRON, 1.0);
        for dx in [-0.06f32, 0.06] {
            tube(
                &mut steel,
                vec3(tx + dx, beam_y - 0.04, sz * 0.02),
                vec3(tx + dx, beam_y - 0.04, sz * 0.08),
                0.032,
                8,
                STEEL,
            );
        }
    }
    frame.lathe(
        vec3(tx, beam_y - 0.36, 0.0),
        &[(0.0, 0.0), (0.02, 0.08), (0.16, 0.09), (0.2, 0.06), (0.22, 0.0)],
        12,
        rgb(196, 40, 34),
    );
    tube(&mut steel, vec3(tx, beam_y - 0.36, 0.0), vec3(tx, beam_y - 0.6, 0.0), 0.007, 5, STEEL);
    let hook = Arc {
        c: vec3(tx, beam_y - 0.66, 0.0),
        u: Vec3::X * 0.05,
        v: Vec3::Y * 0.06,
        turns: (0.25, -0.5),
    };
    arc(&mut steel, hook, 0.012, 8, STEEL);
    kit.add(shades, None, Surface::lit(0.7, 60.0, 0.06, 0.35), Layer::Lamp);
    kit.add(frame, None, Surface::lit(0.4, 40.0, 0.04, 0.2), Layer::Lamp);
    kit.add(steel, None, Surface::lit(1.2, 80.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The distance from (`x`, `y`) to the segment `a`-`b`.
fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    ((x - a.0 - dx * t).powi(2) + (y - a.1 - dy * t).powi(2)).sqrt()
}

/// Painted concrete blocks, laid in courses (white: the walls tint it).
/// Tileable: four blocks across, eight courses.
fn blockwork() -> Pixels {
    image(512, |u, v| {
        let row = (v * 8.0).floor();
        let x = u * 4.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let (fx, fy) = (x.fract(), (v * 8.0).fract());
        let id = hash(x.floor() as i32 % 4, row as i32, 31);
        // The joints: a groove with a shadow above and a light edge below.
        let jx = fx.min(1.0 - fx) * 0.4;
        let jy = fy.min(1.0 - fy) * 0.2;
        let joint = jx.min(jy);
        let mut k = 0.9 + (id - 0.5) * 0.05;
        k += (fbm(u * 24.0, v * 24.0, 24, 7, 4) - 0.5) * 0.09;
        k += (hash((u * 512.0) as i32, (v * 512.0) as i32, 3) - 0.5) * 0.03;
        k *= 0.74 + 0.26 * smooth(0.0, 0.012, joint);
        if fy > 0.94 {
            k += 0.04;
        }
        // Brush marks and a drip of old paint here and there.
        k += (noise(u * 6.0, v * 90.0, 6, 12) - 0.5) * 0.025;
        to8([k, k, k * 0.99])
    })
}

/// A sealed concrete floor (pale: the floor's paint tints it): trowel
/// marks, fine speckle, saw-cut joints every tile, a few hair cracks.
fn concrete() -> Pixels {
    image(512, |u, v| {
        let mut k = 0.84 + (fbm(u * 5.0, v * 5.0, 5, 41, 5) - 0.5) * 0.2;
        k += (fbm(u * 40.0, v * 40.0, 40, 43, 3) - 0.5) * 0.07;
        k += (hash((u * 512.0) as i32, (v * 512.0) as i32, 9) - 0.5) * 0.05;
        // Worn, shinier patches.
        k += smooth(0.58, 0.75, fbm(u * 3.0 + 0.3, v * 3.0, 3, 47, 3)) * 0.05;
        let joint = u.min(1.0 - u).min(v.min(1.0 - v));
        k *= 0.72 + 0.28 * smooth(0.0, 0.006, joint);
        let crack = (v - 0.37 - (fbm(u * 6.0, 0.5, 6, 51, 3) - 0.5) * 0.12).abs();
        if (0.1..0.62).contains(&u) {
            k *= 0.88 + 0.12 * smooth(0.0, 0.003, crack);
        }
        to8([k, k, k * 0.985])
    })
}

/// Ribbed steel sheet, painted (white: tinted where it is used): eight
/// ribs a tile along v, a lap between sheets and its screws.
fn sheet() -> Pixels {
    image(256, |u, v| {
        let rib = (v * 8.0).fract();
        let wave = (rib * TAU).cos();
        let mut k = 0.84 + 0.1 * wave - 0.05 * smooth(0.55, 0.9, (rib - 0.5).abs() * 2.0);
        k += (fbm(u * 12.0, v * 12.0, 12, 61, 3) - 0.5) * 0.04;
        if u < 0.012 {
            k *= 0.8;
        }
        let d = ((u - 0.05) * 256.0).powi(2) + ((rib - 0.0).min(1.0 - rib) * 32.0).powi(2);
        if d < 5.0 {
            k *= 0.7;
        }
        to8([k, k, k])
    })
}

/// The big figure painted in the car's roundels, in a box `h` high
/// centred on (0, 0), `y` down: true inside its strokes.
fn figure(x: f32, y: f32, h: f32) -> bool {
    let (x, y) = (x / h, y / h);
    let d = seg(x, y, (-0.26, -0.42), (0.28, -0.42)).min(seg(x, y, (0.28, -0.42), (-0.06, 0.46)));
    d < 0.085
}

/// The paint of the car's body (u from tail to nose, v round it from the
/// keel up one side and down the other): red, a cream stripe along the
/// top, a white roundel with its figure on each side and on the nose, the
/// dark of the cockpit, a cream nose band.
fn livery(u: f32, v: f32) -> [f32; 3] {
    let x = BODY.0 + (BODY.1 - BODY.0) * u;
    let (_, ry, rz) = car_section(x);
    let a = v * TAU;
    let z = a.sin() * rz;
    let upper = a.cos() < 0.0;
    let red = [0.8, 0.07, 0.06];
    let cream = [0.95, 0.9, 0.76];
    let mut c = red;
    // A sheen that follows the body's roundness, and the darker underside.
    let shade = 0.82 + 0.18 * (-a.cos()).max(-0.4);
    if upper {
        let stripe = z.abs();
        // A broad band between two fine lines.
        if stripe < 0.075 || (0.095..0.112).contains(&stripe) {
            c = cream;
        }
    }
    if x > 1.72 {
        c = cream;
    }
    if (1.69..1.72).contains(&x) {
        c = [0.1, 0.1, 0.1];
    }
    // Panel lines and their rivets.
    for (px, top_only) in [(0.5f32, false), (-0.64, false), (-1.3, true)] {
        if (x - px).abs() < 0.006 && (!top_only || upper) {
            c = mix(c, [0.0, 0.0, 0.0], 0.55);
        }
    }
    // The roundels.
    let girth = TAU * ((ry * ry + rz * rz) / 2.0).sqrt();
    let disc = |c: &mut [f32; 3], d: f32, r: f32, gx: f32, gy: f32| {
        if d < r {
            *c = [0.97, 0.96, 0.92];
            if d > r - 0.014 {
                *c = [0.08, 0.08, 0.08];
            }
            if figure(gx, gy, r * 1.15) {
                *c = [0.08, 0.08, 0.09];
            }
        }
    };
    let sx = x - 0.72;
    let (s0, s1) = ((v - 0.27) * girth, (v - 0.73) * girth);
    disc(&mut c, (sx * sx + s0 * s0).sqrt(), 0.17, sx, -s0);
    disc(&mut c, (sx * sx + s1 * s1).sqrt(), 0.17, -sx, s1);
    if upper {
        let nx = x - 1.3;
        disc(&mut c, (nx * nx + z * z).sqrt(), 0.135, -z, nx);
        // The cockpit.
        let inside = ((x + 0.15) / 0.43).powi(2) + (z / 0.23).powi(2);
        if inside < 1.0 {
            c = [0.05, 0.045, 0.045];
        }
    }
    c.map(|k| k * shade)
}

/// A wire wheel seen square on (`x`, `y` in -1..1): the drum behind, the
/// laced spokes, the polished rim, the hub.
fn wire_wheel(x: f32, y: f32) -> [f32; 3] {
    let r = (x * x + y * y).sqrt();
    let a = y.atan2(x);
    if r > 0.97 {
        return [0.08, 0.08, 0.09];
    }
    if r > 0.8 {
        // The rim, catching the light above and below.
        let k = 0.62 + 0.3 * (a * 2.0 + 1.0).sin().abs() + 0.1 * smooth(0.8, 0.9, r);
        return [k, k, k * 1.03];
    }
    let mut c = if r < 0.5 { [0.2, 0.2, 0.22] } else { [0.1, 0.1, 0.11] };
    if (0.47..0.5).contains(&r) {
        c = [0.32, 0.32, 0.34];
    }
    // Two sets of spokes, laced across each other.
    for twist in [-1.1f32, 1.1] {
        let s = ((a + twist * (r - 0.2)) * 18.0).sin().abs();
        if s < 0.16 + 0.1 * (1.0 - r) {
            let k = 0.66 + 0.25 * (a + twist).cos();
            c = [k, k, k * 1.02];
        }
    }
    if r < 0.2 {
        let k = 0.75 + 0.2 * (a * 2.0 + 0.6).cos();
        c = [k, k, k];
    }
    c
}

/// The three enamel signs (`x`, `y` in -1..1, y down), with invented
/// emblems: a winged wheel in a red ring, a drop on a yellow disc, a
/// piston on a shield.
fn sign(k: usize, x: f32, y: f32) -> [f32; 3] {
    let r = (x * x + y * y).sqrt();
    let black = [0.07, 0.07, 0.08];
    let red = [0.78, 0.1, 0.08];
    let cream = [0.95, 0.91, 0.78];
    let mut c;
    match k {
        0 => {
            c = cream;
            if r > 0.93 {
                c = [0.7, 0.72, 0.75];
            } else if r > 0.7 {
                c = red;
                // Blocks round the ring, like lettering.
                let a = y.atan2(x) / TAU * 26.0;
                let top = y < 0.2;
                if top
                    && (0.76..0.87).contains(&r)
                    && a.fract().abs() > 0.3
                    && a.fract().abs() < 0.85
                {
                    let g = hash(a.floor() as i32, 0, 5);
                    if g > 0.25 {
                        c = cream;
                    }
                }
                if !top && (r - 0.8).abs() < 0.03 && (a * 0.5).fract().abs() < 0.5 {
                    c = cream;
                }
            } else if r > 0.66 {
                c = black;
            }
            // The wheel, and three feathers each side.
            if r < 0.66 {
                let w = (x * x + (y - 0.05).powi(2)).sqrt();
                if w < 0.25 {
                    c = black;
                    let a = (y - 0.05).atan2(x);
                    if w < 0.19 && w > 0.06 && ((a * 4.0).sin().abs() > 0.25) {
                        c = cream;
                    }
                }
                for f in 0..3 {
                    let f = f as f32;
                    let (y0, len) = (-0.12 + f * 0.11, 0.36 - f * 0.07);
                    let d = seg(x.abs(), y, (0.27, y0 + 0.08), (0.27 + len, y0 - 0.1 + f * 0.03));
                    if d < 0.04 {
                        c = red;
                    }
                }
                if y > 0.4 && y < 0.47 && x.abs() < 0.3 {
                    c = black;
                }
            }
        }
        1 => {
            c = [0.95, 0.75, 0.14];
            if r > 0.9 {
                c = black;
            } else if r > 0.84 {
                c = cream;
            }
            // A drop: a point above a round belly.
            let belly = (x * x + (y - 0.18).powi(2)).sqrt();
            let taper = y > -0.5 && y < 0.18 && x.abs() < (y + 0.5) * 0.44;
            if belly < 0.31 || taper {
                c = black;
                if ((x + 0.1).powi(2) + (y - 0.22).powi(2)).sqrt() < 0.08 {
                    c = cream;
                }
            }
            if y > 0.6 && y < 0.7 && x.abs() < 0.36 && ((x + 1.0) * 9.0).fract() > 0.3 {
                c = red;
            }
        }
        _ => {
            // A plate with a red edge.
            let edge = x.abs().max(y.abs());
            c = cream;
            if edge > 0.86 {
                c = red;
            } else if edge > 0.8 {
                c = black;
            }
            if edge < 0.8 {
                // The piston: a crown with rings, its rod and big end.
                if x.abs() < 0.3 && (-0.62..-0.18).contains(&y) {
                    c = black;
                    if ((y + 0.62) * 14.0).fract() < 0.3 && y < -0.4 {
                        c = cream;
                    }
                }
                if seg(x, y, (0.0, -0.2), (0.0, 0.34)) < 0.07 {
                    c = black;
                }
                let big = (x * x + (y - 0.38).powi(2)).sqrt();
                if big < 0.2 {
                    c = black;
                }
                if big < 0.09 {
                    c = cream;
                }
                // A chequered bar across the top.
                if (-0.78..-0.68).contains(&y) && x.abs() < 0.7 {
                    c = if ((x + 1.0) * 10.0).floor() as i32 % 2 == 0 { black } else { cream };
                }
            }
        }
    }
    // Enamel: a soft shine from above and chips near the edge.
    let k = 0.93 + 0.07 * smooth(0.9, -0.9, y);
    c.map(|v| v * k)
}

/// A number plate (`x` 0..1, `y` 0..1): six invented glyphs.
fn number_plate(k: usize, x: f32, y: f32) -> [f32; 3] {
    let (bg, fg) = [
        ([0.08, 0.08, 0.09], [0.86, 0.87, 0.88]),
        ([0.95, 0.76, 0.14], [0.08, 0.08, 0.08]),
        ([0.94, 0.93, 0.9], [0.7, 0.1, 0.08]),
        ([0.13, 0.25, 0.5], [0.94, 0.93, 0.88]),
    ][k % 4];
    let edge = x.min(1.0 - x).min((y.min(1.0 - y)) * 0.38);
    if edge < 0.012 {
        return [0.55, 0.56, 0.58];
    }
    if edge < 0.03 {
        return fg;
    }
    let cell = ((x - 0.08) / 0.14).floor();
    if !(0.0..6.0).contains(&cell) || !(0.22..0.78).contains(&y) {
        return bg;
    }
    let gx = ((x - 0.08) / 0.14).fract() * 2.0 - 1.0;
    let gy = (y - 0.5) / 0.28;
    let kind = (hash(cell as i32, k as i32, 17) * 6.0) as i32;
    let on = match kind {
        0 => gx.abs() < 0.22,
        1 => ((gx * gx + gy * gy).sqrt() - 0.55).abs() < 0.2,
        2 => gy > -0.8 && gx.abs() < (gy + 0.8) * 0.45 && (gy < 0.45 || gx.abs() > 0.3),
        3 => gx.abs().max(gy.abs()) < 0.75 && gx.abs().max(gy.abs()) > 0.38,
        4 => seg(gx, gy, (-0.5, 0.8), (0.5, -0.8)) < 0.2,
        _ => gy.abs() < 0.2 || (gx.abs() < 0.2 && gy < 0.0),
    };
    if on && gx.abs() < 0.82 { fg } else { bg }
}

/// The label of a tin (`x`, `y` 0..1): bands, and a plain emblem.
fn tin_label(k: usize, x: f32, y: f32) -> [f32; 3] {
    let colors = [
        [0.78, 0.1, 0.08],
        [0.94, 0.9, 0.78],
        [0.95, 0.74, 0.12],
        [0.12, 0.3, 0.55],
        [0.16, 0.42, 0.26],
        [0.92, 0.45, 0.1],
        [0.1, 0.1, 0.11],
        [0.9, 0.9, 0.9],
    ];
    let base = colors[k % 8];
    let ink = colors[(k * 3 + 1) % 8];
    let pale = if k % 8 == 1 || k % 8 == 7 { [0.1, 0.1, 0.11] } else { [0.95, 0.92, 0.82] };
    if !(0.06..0.94).contains(&y) {
        return [0.66, 0.67, 0.7];
    }
    let mut c = base;
    if !(0.18..0.82).contains(&y) {
        c = ink;
    }
    let (gx, gy) = ((x - 0.5) * 1.6, (y - 0.5) * 1.0);
    let d = match k % 3 {
        0 => (gx * gx + gy * gy).sqrt(),
        1 => gx.abs() + gy.abs(),
        _ => gx.abs().max(gy.abs() * 1.3),
    };
    if d < 0.26 {
        c = pale;
    }
    if d < 0.16 {
        c = ink;
    }
    if (0.68..0.74).contains(&y) && (x - 0.5).abs() < 0.3 && (x * 14.0).fract() > 0.3 {
        c = pale;
    }
    c
}

/// A dial (`x`, `y` in -1..1): white, with ticks and a red hand.
fn dial(x: f32, y: f32) -> [f32; 3] {
    let r = (x * x + y * y).sqrt();
    if r > 0.9 {
        return [0.2, 0.2, 0.22];
    }
    let a = y.atan2(x) / TAU * 12.0;
    let mut c = [0.95, 0.94, 0.9];
    if r > 0.66 && r < 0.84 && (a.fract().abs() - 0.5).abs() > 0.38 {
        c = [0.08, 0.08, 0.08];
    }
    if seg(x, y, (0.0, 0.0), (0.42, -0.45)) < 0.07 {
        c = [0.75, 0.1, 0.08];
    }
    if seg(x, y, (0.0, 0.0), (-0.2, -0.36)) < 0.08 {
        c = [0.08, 0.08, 0.08];
    }
    if r < 0.12 {
        c = [0.08, 0.08, 0.08];
    }
    c
}

/// Everything small in one picture: the car's paint, a wire wheel, the
/// enamel signs, number plates, tin labels, a band of checks and one of
/// warning stripes (both tile along u), a dial, and plain white.
fn atlas() -> Pixels {
    image(512, |u, v| {
        let within = |c: Cell| ((u - c.0) / (c.2 - c.0), (v - c.1) / (c.3 - c.1));
        if v < LIVERY.3 {
            let (x, y) = within(LIVERY);
            return to8(livery(x, y));
        }
        if v < WHEEL.3 {
            if u < WHEEL.2 {
                let (x, y) = within(WHEEL);
                return to8(wire_wheel(x * 2.0 - 1.0, y * 2.0 - 1.0));
            }
            let k = ((u * 4.0) as usize).clamp(1, 3) - 1;
            let (x, y) = within(SIGNS[k]);
            return to8(sign(k, x * 2.0 - 1.0, y * 2.0 - 1.0));
        }
        if v < PLATES_V.1 {
            let k = (u * 4.0) as usize;
            return to8(number_plate(
                k,
                (u * 4.0).fract(),
                (v - PLATES_V.0) / (PLATES_V.1 - PLATES_V.0),
            ));
        }
        if v < LABELS_V.1 {
            let k = (u * 8.0) as usize;
            return to8(tin_label(
                k,
                (u * 8.0).fract(),
                (v - LABELS_V.0) / (LABELS_V.1 - LABELS_V.0),
            ));
        }
        if v < CHECKS_V.1 {
            let row = ((v - CHECKS_V.0) / (CHECKS_V.1 - CHECKS_V.0) * 2.0) as i32;
            let on = ((u * 16.0) as i32 + row) % 2 == 0;
            let wear = 0.92 + (fbm(u * 30.0, v * 30.0, 30, 71, 3) - 0.5) * 0.16;
            let k = if on { 0.1 } else { 0.93 } * wear;
            return to8([k, k, k * 0.98]);
        }
        if v < HAZARD_V.1 {
            let t = (u * 16.0 + (v - HAZARD_V.0) / (HAZARD_V.1 - HAZARD_V.0) * 1.0).fract();
            return to8(if t < 0.5 { [0.95, 0.74, 0.1] } else { [0.09, 0.09, 0.1] });
        }
        if u < GAUGE.2 {
            let (x, y) = within(GAUGE);
            return to8(dial(x * 2.0 - 1.0, y * 2.0 - 1.0));
        }
        [255, 255, 255]
    })
}

/// A stroke of a tool: from, to, half width.
type Stroke = ((f32, f32), (f32, f32), f32);

/// A tool on the board: strokes of steel or of a
/// coloured grip.
struct Tool {
    strokes: Vec<Stroke>,
    /// A hole through it (a ring spanner's eye): centre and radius.
    eye: Option<((f32, f32), f32)>,
    color: [f32; 3],
}

/// The tools that hang on the board, in metres from its top left corner
/// (3.2 by 0.96).
fn tools() -> Vec<Tool> {
    let steel = [0.72, 0.74, 0.78];
    let mut t = Vec::new();
    // Spanners in order of size: a ring below, open jaws above.
    for k in 0..9 {
        let s = 1.0 + k as f32 * 0.11;
        let x = 0.14 + k as f32 * 0.1 + k as f32 * k as f32 * 0.004;
        let (top, len) = (0.14, 0.2 * s);
        let r = 0.016 * s;
        t.push(Tool {
            strokes: vec![
                ((x, top), (x, top + len), 0.008 * s),
                ((x, top + len), (x, top + len), r),
                ((x - r * 0.9, top - r * 0.6), (x - r * 0.9, top + r * 0.3), 0.006 * s),
                ((x + r * 0.9, top - r * 0.6), (x + r * 0.9, top + r * 0.3), 0.006 * s),
                ((x - r * 0.9, top + r * 0.4), (x + r * 0.9, top + r * 0.4), 0.007 * s),
            ],
            eye: Some(((x, top + len), r * 0.55)),
            color: steel,
        });
    }
    // Screwdrivers: a blade and a grip.
    for k in 0..6 {
        let x = 1.36 + k as f32 * 0.075;
        let len = 0.16 + (k % 3) as f32 * 0.05;
        t.push(Tool {
            strokes: vec![((x, 0.12 + 0.13), (x, 0.25 + len), 0.005)],
            eye: None,
            color: steel,
        });
        let grip = [[0.8, 0.12, 0.1], [0.95, 0.72, 0.12], [0.15, 0.3, 0.55]][k % 3];
        t.push(Tool { strokes: vec![((x, 0.12), (x, 0.24), 0.016)], eye: None, color: grip });
    }
    // Two hammers: a wooden shaft, a steel head.
    for (x, head) in [(1.92f32, 0.06f32), (2.08, 0.075)] {
        t.push(Tool {
            strokes: vec![((x, 0.16), (x, 0.52), 0.011)],
            eye: None,
            color: [0.72, 0.52, 0.3],
        });
        t.push(Tool {
            strokes: vec![((x - head, 0.14), (x + head, 0.14), 0.024)],
            eye: None,
            color: steel,
        });
    }
    // A hacksaw: its bow, its blade, its grip.
    t.push(Tool {
        strokes: vec![
            ((2.28, 0.14), (2.78, 0.14), 0.008),
            ((2.28, 0.14), (2.28, 0.27), 0.008),
            ((2.78, 0.14), (2.78, 0.27), 0.008),
            ((2.28, 0.27), (2.78, 0.27), 0.004),
        ],
        eye: None,
        color: steel,
    });
    t.push(Tool {
        strokes: vec![((2.84, 0.16), (2.9, 0.3), 0.022), ((2.78, 0.2), (2.86, 0.2), 0.016)],
        eye: None,
        color: [0.8, 0.12, 0.1],
    });
    // Pliers and cutters: two jaws, two red grips.
    for x in [2.3f32, 2.52, 2.74] {
        t.push(Tool {
            strokes: vec![
                ((x - 0.012, 0.42), (x + 0.008, 0.52), 0.009),
                ((x + 0.012, 0.42), (x - 0.008, 0.52), 0.009),
            ],
            eye: None,
            color: steel,
        });
        t.push(Tool {
            strokes: vec![
                ((x + 0.01, 0.54), (x + 0.04, 0.72), 0.011),
                ((x - 0.01, 0.54), (x - 0.04, 0.72), 0.011),
            ],
            eye: None,
            color: [0.8, 0.12, 0.1],
        });
    }
    // A big adjustable spanner, a steel rule, and a row of sockets.
    t.push(Tool {
        strokes: vec![
            ((2.98, 0.5), (2.98, 0.84), 0.016),
            ((2.95, 0.44), (2.95, 0.5), 0.014),
            ((3.02, 0.43), (3.02, 0.52), 0.016),
        ],
        eye: Some(((2.98, 0.82), 0.008)),
        color: steel,
    });
    t.push(Tool {
        strokes: vec![((0.14, 0.82), (1.1, 0.82), 0.014)],
        eye: None,
        color: [0.8, 0.8, 0.78],
    });
    for k in 0..9 {
        let x = 1.36 + k as f32 * 0.062;
        let r = 0.014 + k as f32 * 0.0016;
        t.push(Tool {
            strokes: vec![((x, 0.78), (x, 0.78), r)],
            eye: Some(((x, 0.78), r * 0.5)),
            color: steel,
        });
    }
    t.push(Tool {
        strokes: vec![((1.32, 0.82), (1.92, 0.82), 0.006)],
        eye: None,
        color: [0.3, 0.3, 0.32],
    });
    // A set of files with wooden handles.
    for k in 0..4 {
        let x = 1.36 + k as f32 * 0.085;
        t.push(Tool {
            strokes: vec![((x, 0.58), (x, 0.72), 0.007 + k as f32 * 0.001)],
            eye: None,
            color: [0.42, 0.43, 0.46],
        });
        t.push(Tool {
            strokes: vec![((x, 0.52), (x, 0.57), 0.014)],
            eye: None,
            color: [0.72, 0.52, 0.3],
        });
    }
    // A wheel brace: a cross of steel.
    t.push(Tool {
        strokes: vec![((1.82, 0.62), (2.14, 0.62), 0.009), ((1.98, 0.5), (1.98, 0.74), 0.009)],
        eye: None,
        color: steel,
    });
    t
}

/// The board over the bench: white perforated board, each tool on its
/// hooks inside its painted outline.
fn pegboard() -> Pixels {
    let tools = tools();
    image_wh(512, 256, move |u, v| {
        let (x, y) = (u * 3.2, v * 0.96);
        let mut k = 0.93 + (fbm(u * 20.0, v * 10.0, 20, 81, 3) - 0.5) * 0.05;
        // The holes.
        let (hx, hy) = ((x / 0.05).fract() - 0.5, (y / 0.05).fract() - 0.5);
        k *= 0.7 + 0.3 * smooth(0.12, 0.2, (hx * hx + hy * hy).sqrt());
        let mut c = [k, k * 0.98, k * 0.93];
        let mut best = (f32::MAX, [0.0; 3]);
        let mut shadow = f32::MAX;
        for t in &tools {
            let mut d = f32::MAX;
            for &(a, b, w) in &t.strokes {
                d = d.min(seg(x, y, a, b) - w * 1.35);
                shadow = shadow.min(seg(x - 0.008, y - 0.012, a, b) - w * 1.35);
            }
            if let Some((c0, r)) = t.eye {
                d = d.max(r - seg(x, y, c0, c0));
            }
            if d < best.0 {
                best = (d, t.color);
            }
        }
        // The outline painted round each tool, its shadow, then the tool.
        if best.0 < 0.009 {
            c = mix(c, [0.16, 0.17, 0.2], 0.8);
        }
        if shadow < 0.0 {
            c = mix(c, [0.0, 0.0, 0.0], 0.35);
        }
        if best.0 < 0.0 {
            let bevel = 0.78 + 0.22 * smooth(0.0, -0.006, best.0);
            c = best.1.map(|k| k * bevel);
        }
        to8(c)
    })
}

/// The evening beyond the forecourt (2:1): a deep blue sky going to
/// amber over the hills, thin lit clouds, the first stars, poplars and
/// poles against the glow, a road and a low wall near by.
fn evening() -> Pixels {
    let horizon = 0.56;
    image_wh(1024, 512, move |u, v| {
        let mut c;
        if v < horizon {
            let h = v / horizon;
            c = mix([0.05, 0.08, 0.24], [0.16, 0.3, 0.52], smooth(0.0, 0.55, h));
            c = mix(c, [0.86, 0.56, 0.4], smooth(0.45, 0.85, h));
            c = mix(c, [1.0, 0.72, 0.36], smooth(0.8, 1.0, h));
            // The glow where the sun went down.
            let d = (((u - 0.56) * 1.6).powi(2) + (v - horizon).powi(2)).sqrt();
            c = mix(c, [1.0, 0.82, 0.5], smooth(0.4, 0.0, d) * 0.6);
            let cloud = fbm(u * 5.0, v * 26.0, 5, 91, 4);
            let band =
                smooth(0.52, 0.72, cloud) * smooth(0.12, 0.4, h) * (1.0 - smooth(0.9, 1.0, h));
            let lit_c = mix([0.42, 0.3, 0.46], [1.0, 0.56, 0.42], smooth(0.3, 0.9, h));
            c = mix(c, lit_c, band * 0.8);
            let (sx, sy) = ((u * 160.0).floor() as i32, (v * 80.0).floor() as i32);
            if h < 0.4 && hash(sx, sy, 93) > 0.985 {
                let (fx, fy) = ((u * 160.0).fract() - 0.5, (v * 80.0).fract() - 0.5);
                if fx * fx + fy * fy < 0.03 {
                    c = mix(c, [1.0, 1.0, 0.95], 0.8 * (1.0 - h * 2.0));
                }
            }
        } else {
            let d = (v - horizon) / (1.0 - horizon);
            c = mix([0.2, 0.17, 0.2], [0.07, 0.08, 0.11], smooth(0.0, 0.35, d));
            // The road, shining a little, and its verge.
            if (0.3..0.52).contains(&d) {
                c = mix([0.2, 0.2, 0.25], [0.13, 0.13, 0.17], (d - 0.3) / 0.22);
                if (d - 0.41).abs() < 0.008 && (u * 24.0).fract() < 0.5 {
                    c = [0.6, 0.56, 0.44];
                }
            }
            c = mix(c, [0.5, 0.36, 0.3], smooth(0.2, 0.0, d) * 0.35);
        }
        // Far hills, then a nearer line of trees with poplars.
        let hill = horizon - 0.035 - fbm(u * 4.0, 0.3, 4, 95, 4) * 0.07;
        if v > hill && v < horizon + 0.01 {
            c = mix([0.3, 0.24, 0.38], [0.22, 0.19, 0.3], (v - hill) * 12.0);
        }
        let mut trees = horizon - 0.012 - fbm(u * 30.0, 0.7, 30, 97, 3) * 0.03;
        let pop = (u * 22.0).fract() - 0.5;
        if hash((u * 22.0).floor() as i32, 0, 99) > 0.55 {
            trees -=
                (0.075 - pop.abs() * 0.5).max(0.0) * (0.7 + hash((u * 22.0).floor() as i32, 1, 99));
        }
        if v > trees && v < horizon + 0.03 {
            c = [0.06, 0.07, 0.1];
        }
        // A few houses with lit windows.
        for k in 0..5 {
            let x0 = 0.07 + k as f32 * 0.21 + hash(k, 2, 101) * 0.06;
            let (w, top) = (0.03 + hash(k, 3, 101) * 0.02, horizon - 0.03 - hash(k, 4, 101) * 0.02);
            let roof = top - (w * 0.5 - (u - x0 - w * 0.5).abs()).max(0.0) * 0.6;
            if u > x0 && u < x0 + w && v > roof && v < horizon + 0.02 {
                c = [0.08, 0.075, 0.1];
                let (wx, wy) = (((u - x0) / w * 3.0).fract(), (v - top) / 0.02);
                if (0.3..0.7).contains(&wx)
                    && (0.5..1.0).contains(&wy)
                    && hash(k, ((u - x0) / w * 3.0) as i32, 103) > 0.35
                {
                    c = [1.0, 0.8, 0.42];
                }
            }
        }
        // Poles and their sagging wires.
        for k in 0..6 {
            let x0 = 0.03 + k as f32 * 0.19;
            let top = horizon - 0.2;
            if (u - x0).abs() < 0.0022 && v > top && v < horizon + 0.12 {
                c = [0.05, 0.05, 0.07];
            }
            if (v - top - 0.012).abs() < 0.003 && (u - x0).abs() < 0.014 {
                c = [0.05, 0.05, 0.07];
            }
            let t = (u - x0) / 0.19;
            if (0.0..1.0).contains(&t) {
                let sag = top + 0.012 + 0.03 * 4.0 * t * (1.0 - t);
                if (v - sag).abs() < 0.0014 {
                    c = mix(c, [0.05, 0.05, 0.07], 0.8);
                }
            }
        }
        // The low wall of the forecourt, with a coping.
        if v > 0.86 {
            let brick = ((u * 60.0 + if (v * 40.0) as i32 % 2 == 0 { 0.0 } else { 0.5 }).fract()
                - 0.5)
                .abs();
            let k = if brick > 0.46 || (v * 40.0).fract() < 0.1 { 0.6 } else { 1.0 };
            c = [0.2 * k, 0.13 * k, 0.12 * k];
            if v < 0.875 {
                c = [0.34, 0.3, 0.3];
            }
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
    // The wall: cream over a red stripe over grey.
    let stripe = wall.y + wall.h * 0.66;
    draw_rectangle(wall.x, wall.y, wall.w, wall.h, rgb(232, 222, 198));
    draw_rectangle(wall.x, stripe, wall.w, wall.h - (stripe - wall.y), rgb(132, 136, 142));
    draw_rectangle(wall.x, stripe, wall.w, wall.h * 0.055, rgb(196, 38, 32));
    // The roof's beams and two strip lights.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.05, rgb(140, 42, 36));
    for k in 0..2 {
        let x = wall.x + wall.w * (0.14 + k as f32 * 0.36);
        draw_rectangle(x, wall.y + wall.h * 0.08, wall.w * 0.16, 2.0, rgb(250, 253, 255));
        draw_rectangle(
            x - 1.0,
            wall.y + wall.h * 0.06,
            wall.w * 0.16 + 2.0,
            1.2,
            rgb(200, 200, 196),
        );
    }
    // The roller door, half open on the evening.
    let (dx, dw) = (wall.x + wall.w * 0.68, wall.w * 0.27);
    let (top, bottom) = (wall.y + wall.h * 0.16, wall.y + wall.h);
    draw_rectangle(dx - 2.0, top - 2.0, dw + 4.0, bottom - top + 2.0, rgb(70, 74, 80));
    gradient(Rect::new(dx, top, dw, bottom - top), rgb(30, 50, 110), rgb(250, 170, 96), 7);
    draw_rectangle(dx, bottom - (bottom - top) * 0.14, dw, (bottom - top) * 0.14, rgb(22, 22, 30));
    for k in 0..4 {
        let x = dx + dw * (0.12 + k as f32 * 0.25);
        quad(
            vec2(x - 1.5, bottom - (bottom - top) * 0.14),
            vec2(x, bottom - (bottom - top) * (0.3 + (k % 2) as f32 * 0.08)),
            vec2(x + 1.5, bottom - (bottom - top) * 0.14),
            vec2(x, bottom - (bottom - top) * 0.14),
            rgb(16, 18, 26),
        );
    }
    let curtain = (bottom - top) * 0.36;
    draw_rectangle(dx, top, dw, curtain, rgb(170, 44, 38));
    for k in 1..6 {
        let y = top + curtain * k as f32 / 6.0;
        draw_line(dx, y, dx + dw, y, 0.8, rgb(120, 28, 26));
    }
    draw_rectangle(dx, top + curtain - 1.0, dw, 1.6, rgb(170, 174, 180));
    // A round sign and a plate on the wall.
    let (sx, sy) = (wall.x + wall.w * 0.33, wall.y + wall.h * 0.34);
    draw_circle(sx, sy, wall.h * 0.15, rgb(196, 38, 32));
    draw_circle(sx, sy, wall.h * 0.1, rgb(240, 232, 208));
    draw_circle(sx, sy, wall.h * 0.045, rgb(24, 24, 26));
    draw_rectangle(
        wall.x + wall.w * 0.06,
        wall.y + wall.h * 0.42,
        wall.w * 0.1,
        wall.h * 0.08,
        rgb(240, 190, 40),
    );
    // The floor: concrete, the red bay and its chequered edge.
    gradient(floor, rgb(150, 150, 148), rgb(112, 112, 112), 4);
    let bay =
        Rect::new(floor.x + floor.w * 0.08, floor.y + floor.h * 0.4, floor.w * 0.84, floor.h * 0.6);
    draw_rectangle(bay.x, bay.y, bay.w, bay.h, rgb(156, 52, 44));
    let n = 28;
    for k in 0..n {
        let x = bay.x + bay.w * k as f32 / n as f32;
        let c = if k % 2 == 0 { rgb(20, 20, 22) } else { rgb(236, 234, 228) };
        draw_rectangle(x, bay.y - 1.5, bay.w / n as f32 + 0.3, 3.0, c);
    }
    // The car on its lift: a red cigar, a cream stripe, dark wheels.
    let (cx, cy) = (wall.x + wall.w * 0.33, floor.y - wall.h * 0.13);
    let len = wall.w * 0.4;
    draw_rectangle(cx - len * 0.3, cy + wall.h * 0.07, len * 0.6, wall.h * 0.035, rgb(52, 84, 128));
    draw_line(
        cx - len * 0.26,
        floor.y + 2.0,
        cx + len * 0.26,
        cy + wall.h * 0.1,
        1.6,
        rgb(52, 84, 128),
    );
    draw_line(
        cx + len * 0.26,
        floor.y + 2.0,
        cx - len * 0.26,
        cy + wall.h * 0.1,
        1.6,
        rgb(52, 84, 128),
    );
    draw_ellipse(cx, cy, len * 0.5, wall.h * 0.075, rgb(200, 28, 26));
    draw_ellipse(
        cx + len * 0.05,
        cy - wall.h * 0.035,
        len * 0.4,
        wall.h * 0.025,
        rgb(240, 230, 200),
    );
    draw_ellipse(cx - len * 0.06, cy - wall.h * 0.06, len * 0.1, wall.h * 0.03, rgb(24, 22, 22));
    draw_circle(cx + len * 0.19, cy, wall.h * 0.045, rgb(246, 244, 236));
    for sx in [-0.3f32, 0.36] {
        draw_circle(cx + len * sx, cy + wall.h * 0.03, wall.h * 0.085, rgb(18, 18, 20));
        draw_circle(cx + len * sx, cy + wall.h * 0.03, wall.h * 0.045, rgb(190, 194, 200));
    }
    // A red tool chest and a stack of tyres.
    let tx = wall.x + wall.w * 0.06;
    draw_rectangle(tx, floor.y - wall.h * 0.3, wall.w * 0.08, wall.h * 0.32, rgb(190, 34, 30));
    for k in 0..5 {
        let y = floor.y - wall.h * 0.28 + k as f32 * wall.h * 0.058;
        draw_line(tx + 1.0, y, tx + wall.w * 0.08 - 1.0, y, 0.8, rgb(230, 232, 236));
    }
    for k in 0..3 {
        let y = floor.y + 1.0 - k as f32 * wall.h * 0.075;
        draw_ellipse(wall.x + wall.w * 0.6, y, wall.w * 0.045, wall.h * 0.045, rgb(16, 16, 18));
    }
    // The lamp: red shades under a yellow beam.
    let ly = wall.y + wall.h * 0.2;
    draw_rectangle(table_c.x - table_w * 0.42, ly - 3.0, table_w * 0.84, 2.4, rgb(236, 184, 40));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.24;
        let y = ly + wall.h * 0.2;
        draw_line(x, ly, x, y, 0.8, rgba(60, 60, 64, 0.9));
        quad(
            vec2(x - table_w * 0.03, y - 3.0),
            vec2(x + table_w * 0.03, y - 3.0),
            vec2(x + table_w * 0.085, y + 2.0),
            vec2(x - table_w * 0.085, y + 2.0),
            rgb(196, 38, 32),
        );
        draw_ellipse(x, y + 2.5, table_w * 0.075, 1.4, rgb(255, 244, 214));
    }
}
