//! Fifties diner: a fifties diner at night: chrome, a chequered floor, red
//! booths, a long counter with stools, neon, the highway outside.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The counter runs along the back wall, before the hatch to the kitchen;
//! the booths stand under a ribbon of windows on the highway along the
//! front wall; the record machine glows under a neon sign on the left, and
//! the doors to the car park are on the right.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface, Turn};
use crate::hall_textures as tx;
use crate::halls::add_view;
use crate::halls::{
    GLASS, LEATHER, Lighting, VARNISH, Wall, add_glow, bottles, cell, floor_and_ceiling, lamp_xs,
    light, rgb, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::{both, wall_box, wall_with_holes, window_frame};
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.75;

/// The chrome rail round the walls, which is the windows' sill too.
const SILL: f32 = 1.07;
/// The head of the windows.
const HEAD: f32 = 2.42;
/// The underside of the lowered border of the ceiling, where the neon is.
const SOFFIT: f32 = 2.8;
/// How far the lowered border comes out from the walls.
const BORDER: f32 = 0.6;
/// The hatch to the kitchen: its half width, its sill and its head.
const HATCH: (f32, f32, f32) = (1.15, 1.12, 2.0);
/// The counter: the middle of its depth, half its depth, half its straight
/// length, the height of its top.
const COUNTER_Z: f32 = -2.98;
const COUNTER_R: f32 = 0.27;
const COUNTER_HALF: f32 = 3.45;
const COUNTER_TOP: f32 = 1.05;
/// The top of the counter behind, under the shelves.
const BACK_BAR: f32 = 0.92;
/// The booths: the middle of their length, and their length out from the
/// front wall.
const BOOTH_Z: f32 = 3.4;
const BOOTH_LEN: f32 = 1.1;

const CHROME: Color = Color::new(0.9, 0.92, 0.95, 1.0);
const STEEL: Color = Color::new(0.93, 0.94, 0.96, 1.0);
const RED: Color = Color::new(0.8, 0.1, 0.13, 1.0);
const CREAM: Color = Color::new(0.95, 0.92, 0.83, 1.0);
const TURQUOISE: Color = Color::new(0.36, 0.76, 0.73, 1.0);
const PINK: Color = Color::new(0.96, 0.56, 0.68, 1.0);
const BLACK: Color = Color::new(0.06, 0.06, 0.07, 1.0);
const NEON_PINK: Color = Color::new(1.0, 0.36, 0.7, 1.0);
const NEON_TURQUOISE: Color = Color::new(0.36, 0.98, 0.92, 1.0);
const NEON_YELLOW: Color = Color::new(1.0, 0.88, 0.4, 1.0);
const NEON_WHITE: Color = Color::new(1.0, 0.95, 0.9, 1.0);

/// Chrome's gloss: (specular, shininess, coat).
const CHROME_GLOSS: (f32, f32, f32) = (2.2, 120.0, 0.85);
/// Glossy enamel and laminate.
const ENAMEL: (f32, f32, f32) = (0.8, 80.0, 0.4);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.13, 0.11, 0.14)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.16, Color::new(1.0, 0.9, 0.86, 1.0))
}

// --- Shapes --------------------------------------------------------------------

/// A point of a wall: `along` it, `y` up, `out` into the room.
fn on(w: &Wall, along: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * along + Vec3::Y * y + w.inward * out
}

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A flat face of four corners, turned so that it faces `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad(p, [Vec2::ZERO; 4], color);
}

/// A face of four corners with a normal at each (a rounded side), turned
/// so that it faces the way its normals point.
fn round_face(mb: &mut MeshBuilder, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4], color: Color) {
    let i: [u16; 4] = std::array::from_fn(|k| mb.push(p[k], uv[k], n[k], color));
    let flat = (p[1] - p[0]).cross(p[2] - p[0]);
    if flat.dot(n[0] + n[2]) >= 0.0 {
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    } else {
        mb.indices.extend_from_slice(&[i[0], i[2], i[1], i[0], i[3], i[2]]);
    }
}

/// Gives chrome its look before the light is baked in: bright where it
/// faces the ceiling, dull underneath, and streaked round every turned
/// part as if the room were mirrored in it.
fn polish(mb: &mut MeshBuilder) {
    for v in &mut mb.vertices {
        let n = v.normal;
        let k = if n.y > 0.6 {
            1.0
        } else if n.y < -0.6 {
            0.62
        } else {
            let streak = 0.5 + 0.5 * (n.z.atan2(n.x) * 4.0).cos();
            0.5 + 0.52 * streak.powf(1.5) + n.y * 0.2
        };
        for c in v.color.iter_mut().take(3) {
            *c = (*c as f32 * k).min(255.0) as u8;
        }
    }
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

/// A bent tube through `points` (a neon tube, a rail).
fn pipe(mb: &mut MeshBuilder, points: &[Vec3], r: f32, segs: u32, color: Color) {
    for w in points.windows(2) {
        tube(mb, w[0], w[1], r, segs, color);
    }
}

/// The points of an arc round `c` in a plane (x across, y up).
fn arc(c: Vec2, r: f32, from: f32, to: f32, steps: u32) -> Vec<Vec2> {
    (0..=steps)
        .map(|k| {
            let a = from + (to - from) * k as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// A slab with rounded ends lying along X (the counter, its top, its
/// rails): `half` is half its straight part, `r` the radius of its ends,
/// and it stands from `y0` to `y1` round `c`; its texture is `uv` to the
/// metre.
fn stadium(
    mb: &mut MeshBuilder,
    c: Vec3,
    (half, r): (f32, f32),
    (y0, y1): (f32, f32),
    segs: u32,
    (color, uv): (Color, f32),
) {
    // The outline: round the right end, back along the front, round the left.
    let mut ring: Vec<(Vec3, Vec3, f32)> = Vec::new();
    let mut run = 0.0;
    for (cx, from) in [(half, -FRAC_PI_2), (-half, FRAC_PI_2)] {
        for k in 0..=segs {
            let a = from + PI * k as f32 / segs as f32;
            let n = vec3(a.cos(), 0.0, a.sin());
            let p = vec3(c.x + cx, 0.0, c.z) + n * r;
            if let Some(last) = ring.last() {
                run += last.0.distance(p);
            }
            ring.push((p, n, run));
        }
    }
    let total = run + 2.0 * half;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let end = if k + 1 == ring.len() { total } else { b.2 };
        round_face(
            mb,
            [a.0 + Vec3::Y * y0, b.0 + Vec3::Y * y0, b.0 + Vec3::Y * y1, a.0 + Vec3::Y * y1],
            [a.1, b.1, b.1, a.1],
            [vec2(a.2, -y0) * uv, vec2(end, -y0) * uv, vec2(end, -y1) * uv, vec2(a.2, -y1) * uv],
            color,
        );
    }
    // The top.
    let top = |p: Vec3| vec3(p.x, y1, p.z);
    let centre = mb.push(top(c), vec2(c.x, c.z) * uv, Vec3::Y, color);
    let rim: Vec<u16> =
        ring.iter().map(|p| mb.push(top(p.0), vec2(p.0.x, p.0.z) * uv, Vec3::Y, color)).collect();
    for k in 0..rim.len() {
        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
        mb.indices.extend_from_slice(&[centre, b, a]);
    }
}

/// A counter stool: a chrome pedestal with a foot ring, a padded seat.
fn stool(chrome: &mut MeshBuilder, vinyl: &mut MeshBuilder, at: Vec3, segs: u32) {
    // The foot is duller than the rest: it is what a player sees from
    // above, at the edge of the picture.
    chrome.lathe(
        at,
        &[(0.0, 0.17), (0.012, 0.17), (0.035, 0.1), (0.07, 0.045)],
        segs,
        tone(CHROME, 0.66),
    );
    chrome.lathe(
        at,
        &[
            (0.07, 0.045),
            (0.3, 0.04),
            (0.31, 0.15),
            (0.33, 0.15),
            (0.34, 0.04),
            (0.64, 0.04),
            (0.67, 0.07),
            (0.69, 0.175),
            (0.72, 0.185),
            (0.74, 0.175),
        ],
        segs,
        CHROME,
    );
    let first = vinyl.len();
    vinyl.lathe(
        at,
        &[(0.73, 0.172), (0.76, 0.178), (0.785, 0.165), (0.8, 0.12), (0.805, 0.0)],
        segs,
        RED,
    );
    // The seat's pleats run out from its middle.
    for v in &mut vinyl.vertices[first..] {
        v.uv.x *= 6.0;
    }
}

/// The bench of a booth with its back to `back` (+1 or -1 along X): the
/// base, the seat, and half of the padded back it shares with the next.
fn bench(vinyl: &mut MeshBuilder, enamel: &mut MeshBuilder, x: f32, back: f32) {
    let len = BOOTH_LEN;
    enamel.cuboid(vec3(x, 0.17, BOOTH_Z), vec3(0.46, 0.34, len), 0.0, CREAM, 1.0);
    vinyl.cuboid(vec3(x - back * 0.01, 0.405, BOOTH_Z), vec3(0.48, 0.13, len), 0.0, RED, 1.0);
    vinyl.cuboid(vec3(x + back * 0.32, 0.76, BOOTH_Z), vec3(0.16, 0.6, len), 0.0, RED, 1.0);
}

/// A round bottle of sauce with a pointed cap.
fn sauce(mb: &mut MeshBuilder, at: Vec3, color: Color) {
    mb.lathe(
        at,
        &[(0.0, 0.026), (0.11, 0.028), (0.13, 0.016), (0.15, 0.012), (0.19, 0.004)],
        8,
        color,
    );
}

/// A plate with a burger on it.
fn burger(mb: &mut MeshBuilder, at: Vec3) {
    mb.lathe(at, &[(0.0, 0.06), (0.008, 0.11), (0.014, 0.115)], 12, rgb(244, 242, 236));
    mb.lathe(
        at + Vec3::Y * 0.01,
        &[(0.0, 0.05), (0.02, 0.055), (0.024, 0.06), (0.03, 0.056)],
        10,
        rgb(92, 50, 28),
    );
    mb.lathe(
        at + Vec3::Y * 0.04,
        &[(0.0, 0.056), (0.02, 0.052), (0.04, 0.03), (0.046, 0.0)],
        10,
        rgb(214, 150, 70),
    );
}

/// A tall glass of milkshake with a straw and a cherry.
fn milkshake(glass: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, color: Color) {
    glass.lathe(
        at,
        &[(0.0, 0.034), (0.012, 0.036), (0.02, 0.012), (0.05, 0.014), (0.07, 0.03), (0.2, 0.044)],
        10,
        color,
    );
    glass.lathe(
        at + Vec3::Y * 0.2,
        &[(0.0, 0.044), (0.02, 0.036), (0.035, 0.016), (0.04, 0.0)],
        10,
        rgb(250, 246, 238),
    );
    ball(glow, at + vec3(0.0, 0.25, 0.0), 0.013, 6, rgb(210, 20, 40));
    tube(
        glass,
        at + vec3(0.01, 0.18, 0.0),
        at + vec3(0.05, 0.3, 0.02),
        0.004,
        4,
        rgb(240, 240, 240),
    );
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let round = if detailed { 18 } else { 10 };
    let ((floor_px, wall_px), (view_px, steel_px)) =
        both(|| both(chequer, wall_tiles), || both(highway, quilted));
    let floor_tex = Some(kit.texture(floor_px, true));
    let wall_tex = Some(kit.texture(wall_px, true));
    let view_tex = Some(kit.texture(view_px, false));
    let steel_tex = Some(kit.texture(steel_px, true));
    let ceiling_tex = Some(kit.texture(ceiling_panels(), true));
    let vinyl_tex = Some(kit.texture(tuck_and_roll(), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // The lamps over the table, the neon in the coves (pink along the long
    // walls, turquoise along the short ones), the kitchen through the
    // hatch, the record machine, and the afterglow through the windows.
    let pink = vec3(1.0, 0.36, 0.66);
    let turquoise = vec3(0.3, 0.92, 0.86);
    let mut lights = table_lights(vec3(1.0, 0.93, 0.82), table);
    for x in [-3.6f32, -1.2, 1.2, 3.6] {
        for sz in [-1.0f32, 1.0] {
            lights.push(light(vec3(x, SOFFIT + 0.1, sz * (HZ - BORDER - 0.25)), pink, 0.32, false));
        }
    }
    for z in [-2.0f32, 0.0, 2.0] {
        for sx in [-1.0f32, 1.0] {
            let at = vec3(sx * (HX - BORDER - 0.25), SOFFIT + 0.1, z);
            lights.push(light(at, turquoise, 0.32, false));
        }
    }
    lights.push(light(vec3(0.0, 1.8, -HZ - 0.4), vec3(1.0, 0.82, 0.56), 3.2, false));
    lights.push(light(vec3(-4.95, 1.2, -3.0), vec3(0.7, 0.9, 1.0), 0.35, false));
    lights.push(light(vec3(-HX + 0.9, 1.0, 0.0), vec3(1.0, 0.66, 0.3), 0.55, false));
    lights.push(light(vec3(-HX + 0.4, 2.3, 0.0), pink, 0.35, false));
    for x in [-3.3f32, -1.1, 1.1, 3.3] {
        lights.push(light(vec3(x, 1.8, HZ + 0.7), vec3(0.8, 0.46, 0.66), 0.4, false));
    }
    lights.push(light(vec3(HX + 0.7, 1.8, 1.15), vec3(0.8, 0.46, 0.66), 0.5, false));
    // Soft white light from the ceiling's panels.
    for (x, z) in [(-3.3f32, -1.6f32), (3.3, -1.6), (-3.3, 1.6), (3.3, 1.6)] {
        lights.push(light(vec3(x, 2.1, z), vec3(1.0, 0.95, 0.9), 0.42, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.34, 0.33, 0.37), table, 2.5);
    let cell = cell(quality);
    // The counter and the booths cast shadows.
    lit.occlude_box(
        vec3(0.0, COUNTER_TOP / 2.0, COUNTER_Z),
        vec3(2.0 * COUNTER_HALF + 0.5, COUNTER_TOP, 2.0 * COUNTER_R),
    );
    lit.occlude_box(vec3(0.0, 0.55, BOOTH_Z + 0.05), vec3(9.2, 1.1, BOOTH_LEN));
    lit.occlude_box(vec3(-HX + 0.3, 0.7, 0.0), vec3(0.6, 1.4, 0.84));

    let mut tiled = MeshBuilder::default();
    let mut chrome = MeshBuilder::default();
    let mut steel = MeshBuilder::default();
    let mut enamel = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut vinyl = MeshBuilder::default();
    let mut china = MeshBuilder::default();
    let mut neon = MeshBuilder::default();
    let mut view = MeshBuilder::default();
    let mut clear = MeshBuilder::default();
    let mut pools = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    let walls = walls();

    // The floor of black and white tiles, polished; the ceiling of cream
    // panels inside a lowered border.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    floor_and_ceiling(&mut floor, &mut ceiling, cell, 1.0 / 1.52, 1.0 / 1.2, WHITE);
    lit.floor(kit, floor, floor_tex, 0.3, (0.7, 90.0, 0.4));
    lit.add(kit, ceiling, ceiling_tex);
    let drop = HEIGHT - SOFFIT;
    for sz in [-1.0f32, 1.0] {
        plain.cuboid(
            vec3(0.0, SOFFIT + drop / 2.0, sz * (HZ - BORDER / 2.0)),
            vec3(2.0 * HX, drop, BORDER),
            0.0,
            CREAM,
            1.0,
        );
    }
    for sx in [-1.0f32, 1.0] {
        plain.cuboid(
            vec3(sx * (HX - BORDER / 2.0), SOFFIT + drop / 2.0, 0.0),
            vec3(BORDER, drop, 2.0 * (HZ - BORDER)),
            0.0,
            CREAM,
            1.0,
        );
    }
    // The neon in the cove: a pink tube and a turquoise one all round, a
    // chrome lip under them, and their light on the ceiling.
    let (ix, iz) = (HX - BORDER - 0.035, HZ - BORDER - 0.035);
    let corners = [vec3(-ix, 0.0, -iz), vec3(ix, 0.0, -iz), vec3(ix, 0.0, iz), vec3(-ix, 0.0, iz)];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let long = k % 2 == 0;
        let (low, high) =
            if long { (NEON_PINK, NEON_TURQUOISE) } else { (NEON_TURQUOISE, NEON_PINK) };
        tube(&mut neon, a + Vec3::Y * (SOFFIT + 0.1), b + Vec3::Y * (SOFFIT + 0.1), 0.016, 6, low);
        if medium {
            let y = Vec3::Y * (SOFFIT + 0.25);
            tube(&mut neon, a + y, b + y, 0.013, 6, high);
        }
        let mid = (a + b) / 2.0;
        let inward = -mid.normalize_or_zero();
        let along = (b - a).normalize_or_zero();
        let len = a.distance(b);
        // The lip.
        let size = along.abs() * len + Vec3::Y * 0.035 + inward.abs() * 0.07;
        chrome.cuboid(mid + Vec3::Y * (SOFFIT + 0.018) + inward * 0.01, size, 0.0, CHROME, 1.0);
        // The glow on the ceiling beside the tubes.
        let c = mid + inward * 0.5 + Vec3::Y * (HEIGHT - 0.006);
        let (r, u) = (along * len / 2.0, inward * 0.62);
        let color =
            if long { Color::new(1.0, 0.3, 0.62, 0.5) } else { Color::new(0.3, 0.95, 0.9, 0.42) };
        pools.quad(
            [c - r - u, c - r + u, c + r + u, c + r - u],
            [vec2(0.5, 0.0), vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.5, 0.0)]
                .map(|uv: Vec2| vec2(uv.x, 0.5 + uv.y * 0.5)),
            color,
        );
    }
    for (k, c) in corners.iter().enumerate() {
        let color = if k % 2 == 0 { NEON_PINK } else { NEON_TURQUOISE };
        halos.push((
            *c + Vec3::Y * (SOFFIT + 0.15),
            0.3,
            Color::new(color.r, color.g, color.b, 0.3),
        ));
    }

    // The walls: tiles to the chrome rail, turquoise panels above; the
    // hatch in the back wall, a ribbon of windows in the front wall and
    // the right-hand one.
    let front = (HX - 4.4, HX + 4.4, SILL, HEAD);
    let side = (HZ - 0.55, HZ + 2.9, SILL, HEAD);
    for (i, w) in walls.iter().enumerate() {
        let holes: Vec<(f32, f32, f32, f32)> = match i {
            0 => vec![(HX - HATCH.0, HX + HATCH.0, HATCH.1, HATCH.2)],
            1 => vec![front],
            3 => vec![side],
            _ => Vec::new(),
        };
        wall_with_holes(&mut tiled, w, &holes, 0.0, SOFFIT, cell, WHITE, 1.0 / HEIGHT);
        // The chrome rail, and two fine chrome lines under the cove.
        let mid = w.length / 2.0;
        wall_box(&mut chrome, w, mid, SILL - 0.035, 0.012, vec3(w.length, 0.07, 0.03), CHROME);
        if medium {
            for y in [2.5f32, 2.66] {
                wall_box(&mut chrome, w, mid, y, 0.006, vec3(w.length, 0.018, 0.012), CHROME);
            }
        }
        // A black skirting.
        wall_box(&mut plain, w, mid, 0.06, 0.01, vec3(w.length, 0.12, 0.02), rgb(26, 26, 30));
    }
    window_frame(&mut chrome, &walls[1], front, 0.16, (4, 1), 0.07, CHROME);
    window_frame(&mut chrome, &walls[3], side, 0.16, (3, 1), 0.07, CHROME);
    window_frame(
        &mut chrome,
        &walls[0],
        (HX - HATCH.0, HX + HATCH.0, HATCH.1, HATCH.2),
        0.14,
        (1, 1),
        0.06,
        CHROME,
    );

    // The highway beyond the windows, the sky over it and the car park
    // under it.
    board(&mut view, vec3(0.0, 1.6, HZ + 1.5), -Vec3::X, Vec3::Y, 15.0, 2.8, WHITE);
    let first = view.len();
    board(&mut view, vec3(HX + 1.5, 1.6, 1.25), Vec3::Z, Vec3::Y, 8.5, 2.8, WHITE);
    for v in &mut view.vertices[first..] {
        v.uv.x = 0.433 + v.uv.x * 0.567;
    }
    let sky = rgb(18, 15, 56);
    let ground = rgb(40, 32, 52);
    for (c, right, w) in
        [(vec3(0.0, 0.0, HZ + 1.5), -Vec3::X, 15.0), (vec3(HX + 1.5, 0.0, 1.25), Vec3::Z, 8.5)]
    {
        board(&mut neon, c + Vec3::Y * 4.0, right, Vec3::Y, w, 2.0, sky);
        board(&mut neon, c - Vec3::Y * 0.3, right, Vec3::Y, w, 1.0, ground);
    }
    face(
        &mut neon,
        [
            vec3(-7.5, -0.8, HZ),
            vec3(-7.5, -0.8, HZ + 1.5),
            vec3(-7.5, 5.0, HZ + 1.5),
            vec3(-7.5, 5.0, HZ),
        ],
        Vec3::X,
        rgb(30, 22, 50),
    );
    // A sheen on the glass.
    for (w, hole) in [(&walls[1], front), (&walls[3], side)] {
        let (a, b) = (on(w, hole.0, hole.2, -0.09), on(w, hole.1, hole.3, -0.09));
        face(
            &mut clear,
            [a, vec3(b.x, a.y, b.z), b, vec3(a.x, b.y, a.z)],
            w.inward,
            Color::new(0.7, 0.8, 1.0, 0.07),
        );
    }

    // Venetian blinds, drawn half way up, over every light of the windows.
    let slat = rgb(238, 226, 214);
    for (w, hole, cols) in [(&walls[1], front, 4), (&walls[3], side, 3)] {
        let wide = (hole.1 - hole.0) / cols as f32;
        for k in 0..cols {
            let (a, b) = (hole.0 + wide * k as f32 + 0.06, hole.0 + wide * (k + 1) as f32 - 0.06);
            let mid = (a + b) / 2.0;
            let drop = 0.2 + ((k * 7 + cols) % 3) as f32 * 0.07;
            wall_box(&mut plain, w, mid, HEAD - 0.06, -0.03, vec3(b - a, 0.05, 0.06), slat);
            let n = if medium { (drop / 0.05) as i32 } else { (drop / 0.1) as i32 };
            for s in 0..n {
                let y = HEAD - 0.1 - drop * (s as f32 + 0.5) / n as f32;
                // Each slat leans down towards the room.
                let (hi, lo) = (y + 0.012, y - 0.012);
                let quad = [
                    on(w, a, hi, -0.055),
                    on(w, b, hi, -0.055),
                    on(w, b, lo, -0.005),
                    on(w, a, lo, -0.005),
                ];
                plain.quad(quad, [Vec2::ZERO; 4], slat);
                plain.quad([quad[0], quad[3], quad[2], quad[1]], [Vec2::ZERO; 4], tone(slat, 0.8));
            }
            wall_box(&mut plain, w, mid, HEAD - 0.12 - drop, -0.03, vec3(b - a, 0.025, 0.05), slat);
            if medium {
                for x in [a + 0.2, b - 0.2] {
                    let size = vec3(0.012, drop + 0.04, 0.004);
                    wall_box(
                        &mut plain,
                        w,
                        x,
                        HEAD - 0.1 - drop / 2.0,
                        -0.003,
                        size,
                        tone(slat, 0.7),
                    );
                }
            }
        }
    }

    // --- The counter ---
    // Quilted steel below, a turquoise band between chrome strips, a
    // white top with a chrome edge, a foot rail, and the stools.
    let cz = COUNTER_Z;
    let c = vec3(0.0, 0.0, cz);
    stadium(&mut plain, c, (COUNTER_HALF, COUNTER_R - 0.05), (0.0, 0.12), round, (BLACK, 1.0));
    stadium(&mut steel, c, (COUNTER_HALF, COUNTER_R), (0.12, 0.52), round, (STEEL, 1.0 / 0.42));
    stadium(&mut chrome, c, (COUNTER_HALF, COUNTER_R + 0.008), (0.52, 0.55), round, (CHROME, 1.0));
    stadium(&mut enamel, c, (COUNTER_HALF, COUNTER_R), (0.55, 0.92), round, (TURQUOISE, 1.0));
    stadium(&mut chrome, c, (COUNTER_HALF, COUNTER_R + 0.008), (0.92, 0.95), round, (CHROME, 1.0));
    stadium(&mut enamel, c, (COUNTER_HALF, COUNTER_R), (0.95, 0.99), round, (CREAM, 1.0));
    stadium(
        &mut chrome,
        c,
        (COUNTER_HALF, COUNTER_R + 0.05),
        (0.99, COUNTER_TOP - 0.008),
        round,
        (CHROME, 1.0),
    );
    stadium(
        &mut enamel,
        c,
        (COUNTER_HALF, COUNTER_R + 0.04),
        (COUNTER_TOP - 0.02, COUNTER_TOP),
        round,
        (rgb(228, 234, 232), 1.0),
    );
    let rail_z = cz + COUNTER_R + 0.1;
    tube(
        &mut chrome,
        vec3(-COUNTER_HALF, 0.2, rail_z),
        vec3(COUNTER_HALF, 0.2, rail_z),
        0.02,
        8,
        CHROME,
    );
    for k in 0..6 {
        let x = -COUNTER_HALF + 0.2 + k as f32 * (2.0 * COUNTER_HALF - 0.4) / 5.0;
        tube(&mut chrome, vec3(x, 0.2, rail_z), vec3(x, 0.2, cz + COUNTER_R), 0.012, 6, CHROME);
    }
    let stools: Vec<f32> = (0..8).map(|k| -3.15 + k as f32 * 0.9).collect();
    for &x in &stools {
        stool(&mut chrome, &mut vinyl, vec3(x, 0.0, cz + COUNTER_R + 0.33), round);
    }

    // The counter behind, under the shelves, and the steel wall over it.
    let back = &walls[0];
    wall_box(&mut steel, back, HX, 0.45, 0.23, vec3(8.6, 0.9, 0.46), STEEL);
    wall_box(&mut enamel, back, HX, BACK_BAR - 0.01, 0.25, vec3(8.64, 0.04, 0.5), CREAM);
    for sx in [-1.0f32, 1.0] {
        let x = HX + sx * 2.78;
        wall_box(&mut steel, back, x, 1.53, 0.012, vec3(3.0, 1.12, 0.02), STEEL);
        for y in [1.42f32, 1.78] {
            wall_box(&mut chrome, back, x, y, 0.12, vec3(2.8, 0.022, 0.22), CHROME);
        }
    }

    // --- The kitchen through the hatch ---
    // Steel walls in a warm light, a hood over the range, pots and pans.
    let kz = -HZ - 1.1;
    steel.cuboid(vec3(0.0, 1.6, kz - 0.05), vec3(3.2, 1.6, 0.1), 0.0, STEEL, 1.0 / 0.42);
    for sx in [-1.0f32, 1.0] {
        steel.cuboid(vec3(sx * 1.6, 1.6, -HZ - 0.55), vec3(0.1, 1.6, 1.1), 0.0, STEEL, 1.0 / 0.42);
    }
    plain.cuboid(vec3(0.0, 2.42, -HZ - 0.55), vec3(3.2, 0.06, 1.1), 0.0, rgb(214, 208, 196), 1.0);
    steel.cuboid(vec3(0.0, 0.5, kz + 0.32), vec3(3.2, 1.0, 0.64), 0.0, STEEL, 1.0 / 0.42);
    // The pass: a chrome shelf in the hatch.
    chrome.cuboid(
        vec3(0.0, HATCH.1, -HZ + 0.06),
        vec3(2.0 * HATCH.0, 0.035, 0.36),
        0.0,
        CHROME,
        1.0,
    );
    // The hood.
    for (y, w, d) in [(2.18f32, 1.5f32, 0.5f32), (1.98, 1.8, 0.62)] {
        chrome.cuboid(vec3(0.0, y, kz + 0.3), vec3(w, 0.22, d), 0.0, tone(CHROME, 0.95), 1.0);
    }
    if medium {
        // Pots on the range, pans and ladles on a rail, plates on a shelf.
        let pot = rgb(188, 190, 196);
        china.lathe(vec3(-0.3, 1.0, kz + 0.3), &[(0.0, 0.15), (0.24, 0.15), (0.25, 0.16)], 12, pot);
        china.lathe(vec3(0.25, 1.0, kz + 0.3), &[(0.0, 0.11), (0.12, 0.12), (0.13, 0.13)], 12, pot);
        tube(&mut china, vec3(0.37, 1.11, kz + 0.3), vec3(0.6, 1.14, kz + 0.34), 0.012, 5, BLACK);
        tube(
            &mut chrome,
            vec3(-1.4, 1.78, kz + 0.04),
            vec3(-0.6, 1.78, kz + 0.04),
            0.01,
            5,
            CHROME,
        );
        for (k, x) in [-1.3f32, -1.08, -0.86, -0.68].iter().enumerate() {
            let top = vec3(*x, 1.77, kz + 0.05);
            let len = 0.2 + (k % 2) as f32 * 0.06;
            tube(&mut china, top, top - Vec3::Y * len, 0.007, 4, pot);
            let r = 0.05 + (k % 3) as f32 * 0.02;
            disc_facing(
                &mut china,
                top - Vec3::Y * (len + r) + Vec3::Z * 0.01,
                Vec3::Z,
                r,
                10,
                pot,
            );
        }
        chrome.cuboid(vec3(1.05, 1.5, kz + 0.14), vec3(0.8, 0.02, 0.26), 0.0, CHROME, 1.0);
        for k in 0..3 {
            let at = vec3(0.8 + k as f32 * 0.25, 1.51, kz + 0.14);
            let h = 0.07 + (k % 2) as f32 * 0.05;
            china.lathe(at, &[(0.0, 0.09), (h, 0.1)], 10, rgb(240, 238, 230));
        }
        // Orders clipped to a rail, two plates waiting, a bell, the lamps
        // that keep them warm.
        let rail = vec3(0.0, HATCH.2 - 0.1, -HZ + 0.02);
        tube(&mut chrome, rail - Vec3::X * 1.0, rail + Vec3::X * 1.0, 0.008, 5, CHROME);
        for k in 0..5 {
            let x = -0.8 + k as f32 * 0.37 + (k % 2) as f32 * 0.06;
            let h = 0.1 + (k % 3) as f32 * 0.03;
            let p = rail + vec3(x, 0.0, 0.012);
            let ticket = [p, p + Vec3::X * 0.07, p + vec3(0.07, -h, 0.0), p - Vec3::Y * h];
            face(&mut plain, ticket, Vec3::Z, rgb(250, 246, 226));
        }
        for x in [-0.55f32, 0.3] {
            burger(&mut china, vec3(x, HATCH.1 + 0.018, -HZ + 0.1));
        }
        china.lathe(
            vec3(0.85, HATCH.1 + 0.018, -HZ + 0.14),
            &[(0.0, 0.05), (0.01, 0.05), (0.035, 0.035), (0.05, 0.012), (0.06, 0.012)],
            10,
            CHROME,
        );
        for x in [-0.55f32, 0.3] {
            let at = vec3(x, HATCH.2 - 0.2, -HZ + 0.02);
            chrome.lathe(at, &[(0.0, 0.085), (0.07, 0.03), (0.14, 0.012)], 10, CHROME);
            disc_facing(&mut neon, at + Vec3::Y * 0.004, -Vec3::Y, 0.078, 10, rgb(255, 150, 70));
        }
    }
    halos.push((vec3(0.0, 1.6, -HZ - 0.2), 0.7, Color::new(1.0, 0.78, 0.5, 0.16)));

    // --- On the back wall: a cooler, the kitchen door, a clock, boards ---
    // The cooler: a steel cabinet with a lit glass door.
    let cooler = vec3(-4.92, 0.0, -HZ + 0.3);
    chrome.cuboid(cooler + Vec3::Y * 0.98, vec3(0.92, 1.96, 0.6), 0.0, tone(CHROME, 0.95), 1.0);
    let door = cooler + vec3(0.0, 1.06, 0.302);
    board(&mut neon, door, Vec3::X, Vec3::Y, 0.74, 1.6, rgb(206, 232, 240));
    for k in 0..4 {
        let y = 0.36 + k as f32 * 0.4;
        let shelf = cooler + vec3(0.0, y, 0.306);
        board(&mut plain, shelf, Vec3::X, Vec3::Y, 0.74, 0.022, rgb(150, 160, 170));
        if medium {
            let colors =
                [rgb(196, 60, 40), rgb(240, 170, 50), rgb(60, 140, 90), rgb(230, 230, 220)];
            for j in 0..6 {
                let at = shelf + vec3(-0.3 + j as f32 * 0.12, 0.012, 0.006);
                let quad =
                    [at, at + Vec3::X * 0.07, at + vec3(0.07, 0.24, 0.0), at + Vec3::Y * 0.24];
                face(&mut neon, quad, Vec3::Z, tone(colors[(j + k) % 4], 0.92));
                let neck = at + vec3(0.022, 0.24, 0.0);
                let quad = [
                    neck,
                    neck + Vec3::X * 0.026,
                    neck + vec3(0.026, 0.08, 0.0),
                    neck + Vec3::Y * 0.08,
                ];
                face(&mut neon, quad, Vec3::Z, tone(colors[(j + k) % 4], 0.7));
            }
        }
    }
    for sx in [-1.0f32, 1.0] {
        chrome.cuboid(door + vec3(sx * 0.4, 0.0, 0.012), vec3(0.06, 1.72, 0.03), 0.0, CHROME, 1.0);
    }
    for sy in [-1.0f32, 1.0] {
        chrome.cuboid(door + vec3(0.0, sy * 0.83, 0.012), vec3(0.86, 0.06, 0.03), 0.0, CHROME, 1.0);
    }
    tube(
        &mut chrome,
        door + vec3(0.33, -0.25, 0.05),
        door + vec3(0.33, 0.25, 0.05),
        0.014,
        6,
        CHROME,
    );
    board(
        &mut clear,
        door + Vec3::Z * 0.01,
        Vec3::X,
        Vec3::Y,
        0.74,
        1.6,
        Color::new(0.8, 0.9, 1.0, 0.1),
    );
    halos.push((door + Vec3::Z * 0.1, 0.5, Color::new(0.7, 0.9, 1.0, 0.16)));

    // The swing door to the kitchen: cream, with a round window.
    let kd = HX + 4.92;
    wall_box(&mut chrome, back, kd, 1.06, 0.02, vec3(0.98, 2.12, 0.04), CHROME);
    wall_box(&mut enamel, back, kd, 1.05, 0.035, vec3(0.86, 2.04, 0.04), CREAM);
    wall_box(&mut chrome, back, kd, 0.2, 0.045, vec3(0.86, 0.34, 0.03), CHROME);
    wall_box(&mut chrome, back, kd - 0.28, 1.1, 0.045, vec3(0.12, 0.3, 0.03), CHROME);
    let port = on(back, kd, 1.6, 0.058);
    disc_facing(&mut neon, port, Vec3::Z, 0.17, 20, rgb(255, 214, 150));
    ring_facing(&mut chrome, port, (Vec3::X, Vec3::Y), 0.18, 0.02, 20, CHROME);

    // The clock over the hatch, ringed with neon.
    let clock = on(back, HX, 2.4, 0.03);
    disc_facing(&mut plain, clock, Vec3::Z, 0.2, 24, rgb(246, 242, 230));
    ring_facing(&mut chrome, clock, (Vec3::X, Vec3::Y), 0.215, 0.022, 24, CHROME);
    ring_facing(&mut neon, clock, (Vec3::X, Vec3::Y), 0.26, 0.012, 24, NEON_PINK);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = vec3(a.cos(), a.sin(), 0.0);
        tube(
            &mut plain,
            clock + d * 0.15 + Vec3::Z * 0.004,
            clock + d * 0.18 + Vec3::Z * 0.004,
            0.006,
            4,
            BLACK,
        );
    }
    for (a, len, r) in [(1.1f32, 0.15f32, 0.007f32), (2.7, 0.1, 0.009)] {
        let tip = clock + vec3(a.cos(), a.sin(), 0.0) * len + Vec3::Z * 0.008;
        tube(&mut plain, clock + Vec3::Z * 0.008, tip, r, 4, BLACK);
    }
    if quality >= Quality::High {
        // The second hand.
        let (from, face) = (plain.indices.len(), clock + Vec3::Z * 0.01);
        tube(&mut plain, face, face + Vec3::Y * 0.16, 0.003, 4, rgb(210, 40, 40));
        plain.turns(from, Turn::round(clock, -Vec3::Z, TAU / 60.0));
    }
    halos.push((clock, 0.34, Color::new(1.0, 0.36, 0.7, 0.22)));

    // The boards over the shelves: rows of coloured bars for the dishes
    // and dots for their prices, in a frame of turquoise neon.
    for sx in [-1.0f32, 1.0] {
        let c = on(back, HX + sx * 2.78, 2.37, 0.0);
        wall_box(
            &mut plain,
            back,
            HX + sx * 2.78,
            2.37,
            0.02,
            vec3(2.5, 0.5, 0.03),
            rgb(22, 24, 30),
        );
        let frame =
            [(-1.27f32, -0.27f32), (1.27, -0.27), (1.27, 0.27), (-1.27, 0.27), (-1.27, -0.27)]
                .map(|(x, y)| c + vec3(x, y, 0.05));
        pipe(&mut neon, &frame, 0.011, 6, NEON_TURQUOISE);
        {
            let inks =
                [rgb(255, 170, 190), rgb(150, 236, 226), rgb(255, 232, 150), rgb(246, 244, 236)];
            for col in 0..3 {
                for row in 0..4 {
                    let w = 0.3 + hash(col + (sx as i32) * 5, row, 91) * 0.26;
                    let x = -1.1 + col as f32 * 0.78;
                    let y = 0.16 - row as f32 * 0.105;
                    let at = c + vec3(x + w / 2.0, y, 0.036);
                    board(
                        &mut plain,
                        at,
                        Vec3::X,
                        Vec3::Y,
                        w,
                        0.042,
                        inks[(col + row) as usize % 4],
                    );
                    if medium {
                        let dot = c + vec3(x + 0.66, y, 0.036);
                        disc_facing(
                            &mut plain,
                            dot,
                            Vec3::Z,
                            0.022,
                            8,
                            inks[(row as usize + 2) % 4],
                        );
                    }
                }
            }
        }
    }

    // --- What stands on the shelves and the counters ---
    let mut glass = MeshBuilder::default();
    if detailed {
        // Cups in stacks, bottles of syrup, a wireless set; sundae glasses,
        // plates, jars of sweets.
        for k in 0..7 {
            let x = -4.0 + k as f32 * 0.22;
            for j in 0..(2 + (k % 2)) {
                let at = vec3(x, 1.792 + j as f32 * 0.045, -HZ + 0.12);
                china.lathe(
                    at,
                    &[(0.0, 0.026), (0.012, 0.034), (0.06, 0.042)],
                    8,
                    rgb(246, 244, 238),
                );
            }
        }
        bottles(&mut glass, vec3(-3.2, 1.432, -HZ + 0.12), Vec3::X, 12, 8);
        let radio = vec3(-3.75, 1.432, -HZ + 0.13);
        enamel.cuboid(radio + Vec3::Y * 0.1, vec3(0.34, 0.2, 0.16), 0.0, rgb(236, 196, 150), 1.0);
        tube(
            &mut enamel,
            radio + vec3(-0.17, 0.2, 0.0),
            radio + vec3(0.17, 0.2, 0.0),
            0.08,
            10,
            rgb(236, 196, 150),
        );
        disc_facing(
            &mut neon,
            radio + vec3(0.08, 0.13, 0.082),
            Vec3::Z,
            0.05,
            12,
            rgb(255, 214, 130),
        );
        for k in 0..4 {
            let quad_at = radio + vec3(-0.13, 0.07 + k as f32 * 0.035, 0.082);
            board(
                &mut plain,
                quad_at + Vec3::X * 0.05,
                Vec3::X,
                Vec3::Y,
                0.11,
                0.012,
                rgb(90, 60, 40),
            );
        }
        for k in 0..10 {
            let at = vec3(1.7 + k as f32 * 0.16, 1.792, -HZ + 0.12);
            glass.lathe(
                at,
                &[(0.0, 0.03), (0.008, 0.03), (0.015, 0.008), (0.05, 0.01), (0.13, 0.045)],
                8,
                rgb(206, 232, 240),
            );
        }
        for k in 0..4 {
            let at = vec3(3.5 + k as f32 * 0.2, 1.792, -HZ + 0.12);
            china.lathe(
                at,
                &[(0.0, 0.07), (0.05 + (k % 2) as f32 * 0.03, 0.085)],
                10,
                rgb(246, 244, 238),
            );
        }
        let sweets = [rgb(230, 70, 90), rgb(250, 200, 70), rgb(90, 190, 170), rgb(240, 130, 170)];
        for (k, c) in sweets.iter().enumerate() {
            let at = vec3(1.75 + k as f32 * 0.24, 1.432, -HZ + 0.12);
            glass.lathe(at, &[(0.0, 0.06), (0.14, 0.07), (0.17, 0.045)], 10, *c);
            china.lathe(
                at + Vec3::Y * 0.17,
                &[(0.0, 0.05), (0.02, 0.05), (0.03, 0.015)],
                8,
                CHROME,
            );
        }
        for k in 0..3 {
            let at = vec3(2.9 + k as f32 * 0.22, 1.432, -HZ + 0.12);
            china.lathe(
                at,
                &[(0.0, 0.08), (0.06 + (k % 2) as f32 * 0.04, 0.095)],
                10,
                rgb(246, 244, 238),
            );
        }
    }
    if medium {
        // Two coffee urns and the milkshake mixer on the left.
        for x in [-3.5f32, -3.05] {
            let at = vec3(x, BACK_BAR + 0.01, -HZ + 0.26);
            plain.lathe(at, &[(0.0, 0.13), (0.07, 0.13)], 12, BLACK);
            chrome.lathe(
                at + Vec3::Y * 0.07,
                &[
                    (0.0, 0.12),
                    (0.02, 0.135),
                    (0.36, 0.135),
                    (0.39, 0.11),
                    (0.43, 0.05),
                    (0.44, 0.02),
                ],
                round,
                CHROME,
            );
            ball(&mut plain, at + Vec3::Y * 0.53, 0.025, 8, BLACK);
            tube(
                &mut chrome,
                at + vec3(0.0, 0.13, 0.13),
                at + vec3(0.0, 0.13, 0.2),
                0.012,
                6,
                CHROME,
            );
            tube(
                &mut plain,
                at + vec3(0.0, 0.13, 0.19),
                at + vec3(0.0, 0.19, 0.2),
                0.009,
                5,
                BLACK,
            );
            tube(
                &mut glass,
                at + vec3(0.05, 0.14, 0.13),
                at + vec3(0.05, 0.38, 0.13),
                0.007,
                5,
                rgb(110, 60, 30),
            );
        }
        let mixer = vec3(-2.25, BACK_BAR + 0.01, -HZ + 0.24);
        let mint = rgb(150, 214, 190);
        enamel.cuboid(mixer + Vec3::Y * 0.03, vec3(0.3, 0.06, 0.22), 0.0, mint, 1.0);
        enamel.cuboid(mixer + vec3(0.0, 0.26, -0.07), vec3(0.09, 0.42, 0.07), 0.0, mint, 1.0);
        enamel.cuboid(mixer + vec3(0.0, 0.5, -0.01), vec3(0.3, 0.1, 0.2), 0.0, mint, 1.0);
        for sx in [-1.0f32, 1.0] {
            let top = mixer + vec3(sx * 0.08, 0.45, 0.04);
            tube(&mut chrome, top, top - Vec3::Y * 0.2, 0.006, 5, CHROME);
            chrome.lathe(
                top - Vec3::Y * 0.36,
                &[(0.0, 0.034), (0.17, 0.046), (0.175, 0.05)],
                10,
                CHROME,
            );
        }
        // The soda fountain on the right: three swan-necked taps.
        let soda = vec3(2.4, BACK_BAR + 0.01, -HZ + 0.25);
        chrome.cuboid(soda + Vec3::Y * 0.11, vec3(1.0, 0.22, 0.26), 0.0, CHROME, 1.0);
        for (k, c) in [RED, NEON_YELLOW, TURQUOISE].iter().enumerate() {
            let p = soda + vec3(-0.3 + k as f32 * 0.3, 0.22, 0.0);
            let neck: Vec<Vec3> = (0..=6)
                .map(|s| {
                    let a = s as f32 / 6.0 * PI;
                    p + vec3(0.0, 0.2 + a.sin() * 0.06, 0.06 - a.cos() * 0.06)
                })
                .collect();
            tube(&mut chrome, p, neck[0], 0.014, 6, CHROME);
            pipe(&mut chrome, &neck, 0.012, 6, CHROME);
            tube(&mut chrome, neck[6], neck[6] - Vec3::Y * 0.05, 0.012, 6, CHROME);
            tube(&mut plain, p + vec3(0.0, 0.16, 0.0), p + vec3(0.0, 0.3, -0.05), 0.01, 5, BLACK);
            ball(&mut enamel, p + vec3(0.0, 0.31, -0.054), 0.026, 8, *c);
        }
        // A pyramid of glasses.
        for (row, n) in [3, 2, 1].iter().enumerate() {
            for k in 0..*n {
                let x = 3.5 + (k as f32 - (*n as f32 - 1.0) / 2.0) * 0.1;
                let at = vec3(x, BACK_BAR + 0.012 + row as f32 * 0.125, -HZ + 0.25);
                glass.lathe(at, &[(0.0, 0.032), (0.12, 0.042)], 8, rgb(206, 232, 240));
            }
        }
    }

    // On the counter: the pie case, a cake under a glass dome, the till,
    // sauces and napkins, and somebody's supper.
    let top = COUNTER_TOP + 0.001;
    if medium {
        // The pie case: chrome posts, glass sides, pies on two shelves.
        let case = vec3(1.5, top, cz);
        let (w, h, d) = (0.76f32, 0.44f32, 0.36f32);
        chrome.cuboid(case + Vec3::Y * 0.015, vec3(w + 0.04, 0.03, d + 0.04), 0.0, CHROME, 1.0);
        chrome.cuboid(
            case + Vec3::Y * (h + 0.01),
            vec3(w + 0.04, 0.03, d + 0.04),
            0.0,
            CHROME,
            1.0,
        );
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let p = case + vec3(sx * w / 2.0, 0.03, sz * d / 2.0);
            tube(&mut chrome, p, p + Vec3::Y * (h - 0.03), 0.01, 6, CHROME);
        }
        clear.cuboid(
            case + Vec3::Y * (h / 2.0),
            vec3(w, h - 0.04, d),
            0.0,
            Color::new(0.8, 0.92, 1.0, 0.12),
            1.0,
        );
        chrome.cuboid(case + Vec3::Y * 0.22, vec3(w - 0.02, 0.008, d - 0.02), 0.0, CHROME, 1.0);
        let fillings = [rgb(170, 30, 50), rgb(240, 200, 90), rgb(96, 44, 110), rgb(236, 150, 60)];
        for (k, f) in fillings.iter().enumerate() {
            let at =
                case + vec3(-0.19 + (k % 2) as f32 * 0.38, 0.032 + (k / 2) as f32 * 0.195, 0.0);
            china.lathe(at, &[(0.0, 0.1), (0.035, 0.13), (0.042, 0.125)], 12, rgb(222, 170, 100));
            china.lathe(at + Vec3::Y * 0.036, &[(0.0, 0.12), (0.03, 0.08), (0.04, 0.0)], 12, *f);
        }
        // The cake under its dome.
        let cake = vec3(-0.45, top, cz);
        chrome.lathe(
            cake,
            &[(0.0, 0.08), (0.01, 0.08), (0.02, 0.02), (0.08, 0.02), (0.09, 0.16), (0.1, 0.16)],
            14,
            CHROME,
        );
        china.lathe(
            cake + Vec3::Y * 0.1,
            &[(0.0, 0.12), (0.09, 0.12), (0.1, 0.1)],
            14,
            rgb(250, 190, 206),
        );
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU;
            ball(
                &mut china,
                cake + vec3(a.cos() * 0.08, 0.21, a.sin() * 0.08),
                0.014,
                6,
                rgb(200, 20, 40),
            );
        }
        let dome: Vec<(f32, f32)> = (0..=6)
            .map(|k| {
                let a = k as f32 / 6.0 * FRAC_PI_2;
                (0.1 + a.sin() * 0.17, 0.155 * a.cos())
            })
            .collect();
        clear.lathe(cake, &dome, 14, Color::new(0.85, 0.94, 1.0, 0.14));
        ball(&mut chrome, cake + Vec3::Y * 0.285, 0.016, 6, CHROME);
        // The till: a rounded body, a bed of keys, the window for the sum.
        let till = vec3(3.25, top, cz - 0.02);
        enamel.cuboid(till + Vec3::Y * 0.11, vec3(0.38, 0.22, 0.4), 0.0, rgb(214, 96, 110), 1.0);
        enamel.cuboid(
            till + vec3(0.0, 0.3, -0.1),
            vec3(0.38, 0.18, 0.2),
            0.0,
            rgb(214, 96, 110),
            1.0,
        );
        let bed = [
            till + vec3(-0.17, 0.222, 0.2),
            till + vec3(0.17, 0.222, 0.2),
            till + vec3(0.17, 0.36, 0.002),
            till + vec3(-0.17, 0.36, 0.002),
        ];
        face(&mut chrome, bed, vec3(0.0, 0.8, 0.6), CHROME);
        if detailed {
            for row in 0..4 {
                for col in 0..6 {
                    let (u, v) = ((col as f32 + 0.5) / 6.0, (row as f32 + 0.5) / 4.0);
                    let p = bed[0].lerp(bed[1], u).lerp(bed[3].lerp(bed[2], u), v);
                    let key = if col == 5 { RED } else { rgb(250, 248, 240) };
                    disc_facing(
                        &mut plain,
                        p + vec3(0.0, 0.006, 0.005),
                        vec3(0.0, 0.82, 0.57),
                        0.017,
                        6,
                        key,
                    );
                }
            }
        }
        board(
            &mut neon,
            till + vec3(0.0, 0.32, 0.002),
            Vec3::X,
            Vec3::Y,
            0.26,
            0.07,
            rgb(255, 226, 150),
        );
        tube(
            &mut chrome,
            till + vec3(0.19, 0.16, 0.0),
            till + vec3(0.25, 0.16, 0.0),
            0.01,
            5,
            CHROME,
        );
        tube(
            &mut chrome,
            till + vec3(0.25, 0.16, 0.0),
            till + vec3(0.25, 0.26, 0.04),
            0.01,
            5,
            CHROME,
        );
        ball(&mut plain, till + vec3(0.25, 0.27, 0.044), 0.02, 6, BLACK);
    }
    if detailed {
        for x in [-2.7f32, 0.45, 2.45] {
            let at = vec3(x, top, cz - 0.08);
            chrome.cuboid(at + Vec3::Y * 0.06, vec3(0.13, 0.12, 0.05), 0.0, CHROME, 1.0);
            plain.cuboid(at + Vec3::Y * 0.07, vec3(0.11, 0.12, 0.03), 0.0, rgb(250, 248, 240), 1.0);
            sauce(&mut enamel, at + vec3(0.13, 0.0, 0.0), rgb(200, 24, 24));
            sauce(&mut enamel, at + vec3(0.2, 0.0, 0.02), rgb(240, 196, 40));
        }
        burger(&mut china, vec3(stools[1], top, cz + 0.1));
        burger(&mut china, vec3(stools[4], top, cz + 0.1));
        milkshake(
            &mut glass,
            &mut neon,
            vec3(stools[1] + 0.22, top, cz + 0.02),
            rgb(250, 176, 196),
        );
        milkshake(&mut glass, &mut neon, vec3(stools[6], top, cz + 0.06), rgb(240, 222, 180));
        // A cup of coffee on its saucer.
        for x in [stools[3] + 0.1, stools[4] + 0.26] {
            let at = vec3(x, top, cz + 0.05);
            china.lathe(at, &[(0.0, 0.03), (0.006, 0.07), (0.01, 0.072)], 10, rgb(246, 244, 238));
            china.lathe(
                at + Vec3::Y * 0.008,
                &[(0.0, 0.024), (0.01, 0.034), (0.06, 0.042), (0.052, 0.036)],
                10,
                rgb(246, 244, 238),
            );
            china.disc(at + Vec3::Y * 0.058, 0.036, 10, rgb(60, 34, 20));
        }
    }

    // --- The booths under the front windows ---
    // Four tables between benches in red tuck-and-roll, back to back.
    let tables = [-3.3f32, -1.1, 1.1, 3.3];
    for (k, &x) in tables.iter().enumerate() {
        bench(&mut vinyl, &mut enamel, x - 0.62, -1.0);
        bench(&mut vinyl, &mut enamel, x + 0.62, 1.0);
        // The table: a chrome pedestal, a white top edged with chrome.
        let at = vec3(x, 0.0, BOOTH_Z + 0.04);
        chrome.lathe(at, &[(0.0, 0.2), (0.015, 0.2), (0.05, 0.06), (0.7, 0.05)], round, CHROME);
        chrome.cuboid(at + Vec3::Y * 0.725, vec3(0.7, 0.03, 0.98), 0.0, CHROME, 1.0);
        enamel.cuboid(at + Vec3::Y * 0.74, vec3(0.68, 0.02, 0.96), 0.0, rgb(246, 244, 238), 1.0);
        if detailed {
            let on_top = at + Vec3::Y * 0.751;
            let by_wall = on_top + Vec3::Z * 0.36;
            chrome.cuboid(by_wall + Vec3::Y * 0.06, vec3(0.13, 0.12, 0.05), 0.0, CHROME, 1.0);
            plain.cuboid(
                by_wall + Vec3::Y * 0.07,
                vec3(0.11, 0.12, 0.03),
                0.0,
                rgb(250, 248, 240),
                1.0,
            );
            sauce(&mut enamel, by_wall + vec3(-0.14, 0.0, 0.0), rgb(200, 24, 24));
            sauce(&mut enamel, by_wall + vec3(0.14, 0.0, 0.0), rgb(240, 196, 40));
            match k {
                0 => {
                    burger(&mut china, on_top + vec3(-0.14, 0.0, -0.1));
                    milkshake(
                        &mut glass,
                        &mut neon,
                        on_top + vec3(0.16, 0.0, 0.0),
                        rgb(250, 176, 196),
                    );
                }
                2 => {
                    milkshake(
                        &mut glass,
                        &mut neon,
                        on_top + vec3(-0.15, 0.0, -0.2),
                        rgb(250, 176, 196),
                    );
                    milkshake(
                        &mut glass,
                        &mut neon,
                        on_top + vec3(0.15, 0.0, -0.12),
                        rgb(200, 150, 110),
                    );
                }
                3 => burger(&mut china, on_top + vec3(0.12, 0.0, -0.18)),
                _ => {}
            }
        }
    }
    // The backs between the booths: a white roll along the top, a chrome
    // strip, and a rounded end towards the room.
    for k in 0..5 {
        let x = -4.4 + k as f32 * 2.2;
        let (z0, z1) = (BOOTH_Z - BOOTH_LEN / 2.0, BOOTH_Z + BOOTH_LEN / 2.0);
        tube(&mut enamel, vec3(x, 1.06, z0), vec3(x, 1.06, z1), 0.1, 10, rgb(246, 244, 238));
        disc_facing(&mut enamel, vec3(x, 1.06, z0), -Vec3::Z, 0.1, 10, rgb(246, 244, 238));
        enamel.cuboid(vec3(x, 0.53, z0 - 0.015), vec3(0.52, 1.06, 0.03), 0.0, TURQUOISE, 1.0);
        chrome.cuboid(vec3(x, 0.53, z0 - 0.034), vec3(0.06, 1.06, 0.012), 0.0, CHROME, 1.0);
        chrome.cuboid(vec3(x, 0.05, z0 - 0.034), vec3(0.52, 0.1, 0.012), 0.0, CHROME, 1.0);
    }

    // --- The right-hand wall: a bench under the windows, the doors ---
    let right = &walls[3];
    let seat = HZ + 1.2;
    wall_box(&mut enamel, right, seat, 0.17, 0.26, vec3(3.1, 0.34, 0.46), CREAM);
    wall_box(&mut vinyl, right, seat, 0.405, 0.27, vec3(3.1, 0.13, 0.5), RED);
    wall_box(&mut vinyl, right, seat, 0.72, 0.07, vec3(3.1, 0.5, 0.14), RED);
    wall_box(&mut chrome, right, seat, 0.03, 0.5, vec3(3.1, 0.06, 0.012), CHROME);
    // The doors to the car park: two leaves of chrome and glass.
    let dz = HZ - 2.15;
    wall_box(&mut chrome, right, dz, 1.1, 0.02, vec3(1.76, 2.2, 0.05), CHROME);
    for s in [-1.0f32, 1.0] {
        let leaf = dz + s * 0.42;
        wall_box(&mut enamel, right, leaf, 1.07, 0.04, vec3(0.8, 2.1, 0.04), PINK);
        let c = on(right, leaf, 1.38, 0.064);
        let first = view.len();
        board(&mut view, c, Vec3::Z, Vec3::Y, 0.56, 1.2, WHITE);
        for v in &mut view.vertices[first..] {
            v.uv = vec2(0.52 + s * 0.02 + v.uv.x * 0.04, 0.12 + v.uv.y * 0.5);
        }
        board(
            &mut clear,
            c - Vec3::X * 0.004,
            Vec3::Z,
            Vec3::Y,
            0.56,
            1.2,
            Color::new(0.7, 0.8, 1.0, 0.1),
        );
        wall_box(&mut chrome, right, leaf, 0.22, 0.062, vec3(0.8, 0.36, 0.012), CHROME);
        let bar = on(right, leaf, 1.0, 0.1);
        tube(&mut chrome, bar - Vec3::Z * 0.3, bar + Vec3::Z * 0.3, 0.016, 6, CHROME);
        for e in [-1.0f32, 1.0] {
            let p = bar + Vec3::Z * e * 0.3;
            tube(&mut chrome, p, p + Vec3::X * 0.04, 0.012, 5, CHROME);
        }
    }
    // Over the doors, a neon arrow that points down at them between stars.
    let over = on(right, dz, 2.48, 0.05);
    let v2 = |z: f32, y: f32| over + vec3(0.0, y, z);
    pipe(
        &mut neon,
        &[
            v2(-0.1, 0.2),
            v2(0.1, 0.2),
            v2(0.1, 0.02),
            v2(0.22, 0.02),
            v2(0.0, -0.2),
            v2(-0.22, 0.02),
            v2(-0.1, 0.02),
            v2(-0.1, 0.2),
        ],
        0.012,
        6,
        NEON_TURQUOISE,
    );
    for s in [-1.0f32, 1.0] {
        sparkle(&mut neon, v2(s * 0.52, 0.02), (Vec3::Z, Vec3::Y), 0.14, NEON_YELLOW);
    }
    halos.push((over, 0.4, Color::new(0.3, 0.95, 0.9, 0.2)));
    if medium {
        // A mat inside the doors.
        plain.cuboid(
            vec3(HX - 0.75, 0.006, dz - HZ),
            vec3(1.0, 0.012, 1.5),
            0.0,
            rgb(92, 26, 34),
            1.0,
        );
    }

    // --- The left-hand wall: the record machine under the neon sign ---
    let left = &walls[2];
    record_machine(&mut enamel, &mut chrome, &mut plain, &mut neon, left, detailed);
    halos.push((vec3(-HX + 0.7, 1.15, 0.0), 0.7, Color::new(1.0, 0.7, 0.3, 0.28)));
    neon_sign(&mut plain, &mut chrome, &mut neon, left, medium);
    halos.push((vec3(-HX + 0.1, 2.3, 0.0), 0.9, Color::new(1.0, 0.4, 0.7, 0.16)));
    halos.push((vec3(-HX + 0.1, 2.25, 0.2), 0.4, Color::new(0.3, 0.95, 0.9, 0.2)));
    {
        // Records in frames: four on each side of the machine.
        let labels = [NEON_PINK, NEON_YELLOW, TURQUOISE, RED];
        for (g, z0) in [2.05f32, -2.6].iter().enumerate() {
            for k in 0..4 {
                let (col, row) = ((k % 2) as f32, (k / 2) as f32);
                let c = vec3(-HX, 1.42 + row * 0.5, z0 + col * 0.5);
                plain.cuboid(
                    c + Vec3::X * 0.015,
                    vec3(0.03, 0.42, 0.42),
                    0.0,
                    rgb(244, 240, 228),
                    1.0,
                );
                for (sy, sz) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let size = vec3(0.02, 0.02 + sz.abs() * 0.42, 0.02 + sy.abs() * 0.42);
                    chrome.cuboid(c + vec3(0.03, sy * 0.21, sz * 0.21), size, 0.0, CHROME, 1.0);
                }
                disc_facing(&mut plain, c + Vec3::X * 0.034, Vec3::X, 0.17, 20, rgb(16, 16, 18));
                disc_facing(
                    &mut plain,
                    c + Vec3::X * 0.037,
                    Vec3::X,
                    0.06,
                    12,
                    labels[(k + g) % 4],
                );
            }
        }
    }
    if detailed {
        // A coat stand in the corner by the booths, with a hat on it.
        let foot = vec3(-HX + 0.4, 0.0, HZ - 0.45);
        chrome.lathe(
            foot,
            &[(0.0, 0.2), (0.02, 0.2), (0.05, 0.025), (1.7, 0.02), (1.72, 0.035)],
            10,
            CHROME,
        );
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.5;
            let p = foot + Vec3::Y * 1.6;
            tube(&mut chrome, p, p + vec3(a.cos() * 0.14, 0.1, a.sin() * 0.14), 0.009, 5, CHROME);
        }
        plain.lathe(
            foot + vec3(0.12, 1.69, 0.07),
            &[(0.0, 0.17), (0.012, 0.17), (0.02, 0.09), (0.1, 0.08), (0.12, 0.05)],
            12,
            rgb(70, 60, 56),
        );
        // A sweet machine in the corner by the windows.
        let gum = vec3(HX - 0.5, 0.0, HZ - 0.5);
        enamel.lathe(
            gum,
            &[
                (0.0, 0.17),
                (0.03, 0.17),
                (0.07, 0.035),
                (0.8, 0.03),
                (0.83, 0.11),
                (0.86, 0.14),
                (0.99, 0.14),
                (1.01, 0.1),
            ],
            12,
            RED,
        );
        for k in 0..18 {
            let a = hash(k, 3, 17) * TAU;
            let r = hash(k, 5, 17).sqrt() * 0.12;
            let y = 1.06 + hash(k, 7, 17) * 0.1 * (1.0 - r / 0.14);
            let c = [RED, NEON_YELLOW, TURQUOISE, PINK, rgb(250, 250, 250)][k as usize % 5];
            ball(&mut enamel, gum + vec3(a.cos() * r, y, a.sin() * r), 0.026, 6, c);
        }
        let mut globe = MeshBuilder::default();
        ball(&mut globe, gum + Vec3::Y * 1.17, 0.17, 14, Color::new(0.85, 0.94, 1.0, 0.16));
        clear.vertices.reserve(globe.len());
        let base = clear.len() as u16;
        clear.vertices.extend(globe.vertices);
        clear.indices.extend(globe.indices.iter().map(|i| i + base));
        enamel.lathe(gum + Vec3::Y * 1.32, &[(0.0, 0.07), (0.03, 0.06), (0.05, 0.0)], 10, RED);
        // A telephone on the wall by the counter.
        let phone = on(left, HZ + 1.75, 1.45, 0.0);
        plain.cuboid(phone + Vec3::X * 0.06, vec3(0.12, 0.46, 0.3), 0.0, rgb(28, 28, 32), 1.0);
        chrome.cuboid(phone + vec3(0.125, 0.12, 0.0), vec3(0.012, 0.14, 0.2), 0.0, CHROME, 1.0);
        disc_facing(&mut chrome, phone + vec3(0.124, -0.08, 0.0), Vec3::X, 0.075, 14, CHROME);
        disc_facing(
            &mut plain,
            phone + vec3(0.128, -0.08, 0.0),
            Vec3::X,
            0.03,
            10,
            rgb(28, 28, 32),
        );
        let hook = phone + vec3(0.04, 0.02, -0.19);
        tube(&mut plain, hook - Vec3::Y * 0.12, hook + Vec3::Y * 0.12, 0.022, 6, rgb(28, 28, 32));
        for sy in [-1.0f32, 1.0] {
            ball(&mut plain, hook + Vec3::Y * sy * 0.12, 0.035, 6, rgb(28, 28, 32));
        }
    }

    lit.add(kit, tiled, wall_tex);
    polish(&mut chrome);
    lit.shiny(kit, chrome, None, CHROME_GLOSS);
    lit.shiny(kit, steel, steel_tex, (1.2, 70.0, 0.5));
    lit.shiny(kit, enamel, None, ENAMEL);
    lit.add(kit, plain, None);
    lit.shiny(kit, vinyl, vinyl_tex, LEATHER);
    lit.shiny(kit, china, None, VARNISH);
    lit.shiny(kit, glass, None, GLASS);
    let dusk = View { drift: 0.01, clouds: (0.0, 0.35), twinkle: 0.4, ..View::STILL };
    add_view(kit, view, view_tex, dusk);
    add_glow(kit, lively::lit_by(neon, lively::Light::Neon(5)), None);
    kit.add(clear, None, Surface::baked(1.0, 200.0, 0.6), Layer::Blended);

    // The neon's light on the walls and the floor.
    for (c, n, w, h, color) in [
        (vec3(-HX + 0.042, 2.3, -0.3), Vec3::X, 3.0, 1.0, Color::new(1.0, 0.3, 0.62, 0.3)),
        (vec3(-HX + 0.043, 2.24, 0.5), Vec3::X, 1.3, 0.95, Color::new(0.3, 0.95, 0.9, 0.26)),
        (vec3(-HX, 1.1, 0.0), Vec3::X, 2.6, 2.4, Color::new(1.0, 0.66, 0.3, 0.3)),
        (vec3(0.0, 2.4, -HZ), Vec3::Z, 1.4, 1.2, Color::new(1.0, 0.3, 0.62, 0.3)),
        (vec3(HX, 2.48, -2.15), -Vec3::X, 2.0, 1.0, Color::new(0.3, 0.95, 0.9, 0.22)),
    ] {
        let right = Vec3::Y.cross(n).normalize_or_zero();
        board(&mut pools, c + n * 0.008, right, Vec3::Y, w, h, color);
    }
    if medium {
        // The record machine's and the kitchen's light on the floor.
        for (c, rx, rz, color) in [
            (vec3(-HX + 1.2, 0.006, 0.0), 1.2, 1.5, Color::new(1.0, 0.62, 0.26, 0.24)),
            (vec3(-4.9, 0.006, -3.0), 0.9, 0.9, Color::new(0.7, 0.9, 1.0, 0.14)),
        ] {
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
        }
    }
    kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// A ring of round rod in the plane of `u` and `v`.
fn ring_facing(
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

/// A four-pointed star of neon tube in the plane of `u` and `v`.
fn sparkle(mb: &mut MeshBuilder, c: Vec3, (u, v): (Vec3, Vec3), r: f32, color: Color) {
    let points: Vec<Vec3> = (0..=8)
        .map(|k| {
            let a = k as f32 / 8.0 * TAU;
            let len = if k % 2 == 0 { r } else { r * 0.3 };
            c + (u * a.sin() + v * a.cos()) * len
        })
        .collect();
    pipe(mb, &points, 0.012, 5, color);
}

/// The record machine against the wall `w`: an arched cabinet of cherry
/// lacquer and chrome, arches of glowing coloured tubes round a window on
/// the record, a row of keys and a cloth grille.
fn record_machine(
    lacquer: &mut MeshBuilder,
    chrome: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    w: &Wall,
    detailed: bool,
) {
    let mid = w.length / 2.0;
    let (half, spring, depth) = (0.42f32, 1.0f32, 0.58f32);
    let body = rgb(124, 22, 30);
    // Everything is drawn a little larger than it was first measured.
    const K: f32 = 1.16;
    let p = |s: f32, y: f32, out: f32| on(w, mid + s * K, y * K, out * K);
    let bx = |mb: &mut MeshBuilder, s: f32, y: f32, out: f32, size: Vec3, color: Color| {
        wall_box(mb, w, mid + s * K, y * K, out * K, size * K, color);
    };
    let steps = if detailed { 16 } else { 8 };
    // The outline: up one side, over the arch, down the other.
    let mut outline = vec![vec2(-half, 0.1)];
    outline.extend(arc(vec2(0.0, spring), half, PI, 0.0, steps));
    outline.push(vec2(half, 0.1));
    for k in 0..outline.len() - 1 {
        let (a, b) = (outline[k], outline[k + 1]);
        let n = vec2(a.y - b.y, b.x - a.x);
        let out = w.along * n.x + Vec3::Y * n.y;
        let (na, nb) = if k == 0 || k + 2 == outline.len() {
            (out, out)
        } else {
            let c = vec2(0.0, spring);
            let (da, db) = (a - c, b - c);
            (w.along * da.x + Vec3::Y * da.y, w.along * db.x + Vec3::Y * db.y)
        };
        round_face(
            lacquer,
            [p(a.x, a.y, 0.0), p(b.x, b.y, 0.0), p(b.x, b.y, depth), p(a.x, a.y, depth)],
            [na, nb, nb, na].map(|n| n.normalize_or_zero()),
            [Vec2::ZERO; 4],
            body,
        );
    }
    // The front.
    let centre = lacquer.push(p(0.0, 0.7, depth), Vec2::ZERO, w.inward, body);
    let rim: Vec<u16> = outline
        .iter()
        .map(|q| lacquer.push(p(q.x, q.y, depth), Vec2::ZERO, w.inward, body))
        .collect();
    let flip = (p(outline[0].x, outline[0].y, depth) - p(0.0, 0.7, depth))
        .cross(p(outline[1].x, outline[1].y, depth) - p(0.0, 0.7, depth))
        .dot(w.inward)
        < 0.0;
    for k in 0..rim.len() {
        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
        if flip {
            lacquer.indices.extend_from_slice(&[centre, b, a]);
        } else {
            lacquer.indices.extend_from_slice(&[centre, a, b]);
        }
    }
    // The plinth.
    bx(plain, 0.0, 0.05, depth / 2.0 + 0.01, vec3(2.0 * half + 0.06, 0.1, depth + 0.04), BLACK);
    // The arches of tubes: amber outside, then a rainbow in pieces.
    let f = depth + 0.02;
    let mut outer = vec![vec2(-0.36, 0.5)];
    outer.extend(arc(vec2(0.0, spring), 0.36, PI, 0.0, steps));
    outer.push(vec2(0.36, 0.5));
    let outer: Vec<Vec3> = outer.iter().map(|q| p(q.x, q.y, f)).collect();
    pipe(glow, &outer, 0.038, 8, rgb(255, 176, 60));
    let colors = [NEON_PINK, NEON_YELLOW, rgb(140, 255, 120), NEON_TURQUOISE, rgb(170, 140, 255)];
    let mut inner = vec![vec2(-0.275, 0.62)];
    inner.extend(arc(vec2(0.0, spring), 0.275, PI, 0.0, 15));
    inner.push(vec2(0.275, 0.62));
    for (k, pair) in inner.windows(2).enumerate() {
        let c = colors[(k * colors.len()) / (inner.len() - 1)];
        tube(glow, p(pair[0].x, pair[0].y, f), p(pair[1].x, pair[1].y, f), 0.034, 8, c);
    }
    // Chrome between the tubes and at the corners.
    let mut trim = vec![vec2(-0.316, 0.56)];
    trim.extend(arc(vec2(0.0, spring), 0.316, PI, 0.0, steps));
    trim.push(vec2(0.316, 0.56));
    let trim: Vec<Vec3> = trim.iter().map(|q| p(q.x, q.y, f)).collect();
    pipe(chrome, &trim, 0.012, 5, CHROME);
    for s in [-1.0f32, 1.0] {
        tube(chrome, p(s * half, 0.1, depth), p(s * half, spring, depth), 0.022, 6, CHROME);
    }
    // The window: the record on its turntable and the arm.
    let window = p(0.0, spring, depth + 0.004);
    disc_facing(plain, window, w.inward, 0.215 * K, 24, rgb(26, 22, 40));
    ring_facing(chrome, window, (w.along, Vec3::Y), 0.22 * K, 0.012, 24, CHROME);
    disc_facing(plain, window + w.inward * 0.004, w.inward, 0.15 * K, 20, rgb(10, 10, 12));
    disc_facing(glow, window + w.inward * 0.007, w.inward, 0.055 * K, 12, NEON_PINK);
    disc_facing(chrome, window + w.inward * 0.01, w.inward, 0.012, 6, CHROME);
    tube(
        chrome,
        p(0.17, spring + 0.1, depth + 0.02),
        p(0.06, spring - 0.06, depth + 0.02),
        0.008,
        5,
        CHROME,
    );
    // The keys.
    bx(chrome, 0.0, 0.69, depth + 0.012, vec3(0.5, 0.07, 0.024), CHROME);
    if detailed {
        for k in 0..10 {
            let s = -0.2 + k as f32 * 0.0445;
            let key = if k % 3 == 0 { rgb(255, 120, 130) } else { rgb(252, 248, 236) };
            bx(glow, s, 0.69, depth + 0.027, vec3(0.03, 0.04, 0.006), key);
        }
    }
    // The grille: gold cloth behind a fan of chrome bars.
    bx(plain, 0.0, 0.38, depth + 0.004, vec3(0.56, 0.46, 0.008), rgb(206, 160, 76));
    for k in 0..7 {
        let t = k as f32 / 6.0 - 0.5;
        tube(
            chrome,
            p(t * 0.16, 0.16, depth + 0.014),
            p(t * 0.54, 0.6, depth + 0.014),
            0.009,
            5,
            CHROME,
        );
    }
    for y in [0.15f32, 0.61] {
        bx(chrome, 0.0, y, depth + 0.012, vec3(0.6, 0.022, 0.024), CHROME);
    }
    disc_facing(chrome, p(0.0, 0.38, depth + 0.026), w.inward, 0.06 * K, 12, CHROME);
    disc_facing(glow, p(0.0, 0.38, depth + 0.03), w.inward, 0.035 * K, 10, rgb(255, 196, 90));
}

/// The neon sign over the record machine, on a dark board: a steaming cup
/// on its saucer, an arrow that sweeps down towards the counter with a
/// row of bulbs along it, and stars.
fn neon_sign(
    plain: &mut MeshBuilder,
    chrome: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    w: &Wall,
    medium: bool,
) {
    let mid = w.length / 2.0;
    wall_box(plain, w, mid, 2.26, 0.02, vec3(3.3, 0.96, 0.04), rgb(20, 22, 40));
    for y in [1.77f32, 2.75] {
        wall_box(chrome, w, mid, y, 0.03, vec3(3.34, 0.03, 0.06), CHROME);
    }
    for s in [-1.66f32, 1.66] {
        wall_box(chrome, w, mid + s, 2.26, 0.03, vec3(0.03, 0.98, 0.06), CHROME);
    }
    let p = |s: f32, y: f32| on(w, mid + s, y, 0.065);
    let line = |mb: &mut MeshBuilder, points: &[Vec2], r: f32, color: Color| {
        let points: Vec<Vec3> = points.iter().map(|q| p(q.x, q.y)).collect();
        pipe(mb, &points, r, 6, color);
    };
    // The cup, its handle and its saucer.
    let cx = -0.5;
    let cup = [(-0.24f32, 2.42f32), (-0.17, 2.04), (0.17, 2.04), (0.24, 2.42), (-0.24, 2.42)]
        .map(|(s, y)| vec2(cx + s, y));
    line(glow, &cup, 0.02, NEON_TURQUOISE);
    line(
        glow,
        &arc(vec2(cx + 0.24, 2.26), 0.11, FRAC_PI_2 * 0.9, -FRAC_PI_2 * 0.9, 8),
        0.017,
        NEON_TURQUOISE,
    );
    line(glow, &[vec2(cx - 0.36, 1.96), vec2(cx + 0.36, 1.96)], 0.02, NEON_PINK);
    // The steam.
    for (k, s) in [-0.12f32, 0.0, 0.12].iter().enumerate() {
        let wave: Vec<Vec2> = (0..=8)
            .map(|j| {
                let t = j as f32 / 8.0;
                vec2(cx + s + (t * TAU + k as f32).sin() * 0.025, 2.46 + t * 0.11)
            })
            .collect();
        line(glow, &wave, 0.012, NEON_WHITE);
    }
    // The arrow: along the top, then down in a curve to its head.
    let mut shaft = vec![vec2(-1.5, 2.62), vec2(0.72, 2.62)];
    shaft.extend(arc(vec2(0.72, 2.22), 0.4, FRAC_PI_2, 0.0, 8).into_iter().skip(1));
    shaft.push(vec2(1.12, 2.02));
    line(glow, &shaft, 0.022, NEON_PINK);
    line(glow, &[vec2(0.92, 2.1), vec2(1.12, 1.88), vec2(1.32, 2.1)], 0.022, NEON_PINK);
    if medium {
        // The bulbs over the shaft.
        for k in 0..15 {
            let c = p(-1.42 + k as f32 * 0.15, 2.695);
            ball(glow, c, 0.026, 6, if k % 2 == 0 { NEON_YELLOW } else { NEON_WHITE });
        }
    }
    // The stars.
    for (s, y, r) in
        [(-1.25f32, 2.28f32, 0.17f32), (-1.02, 1.98, 0.09), (0.32, 2.2, 0.13), (1.42, 2.44, 0.1)]
    {
        sparkle(glow, p(s, y), (w.along, Vec3::Y), r, NEON_YELLOW);
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three chrome saucers, each with a ring of pink
/// neon round its rim, on a chrome bar between two neon tubes.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 28 } else { 16 };
    let mut chrome = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let bar_y = LAMP_Y + 0.3;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        // The saucer, a waist, and a cap over it.
        chrome.lathe(
            at,
            &[
                (0.0, 0.2),
                (0.012, 0.2),
                (0.045, 0.16),
                (0.075, 0.09),
                (0.09, 0.05),
                (0.12, 0.045),
                (0.135, 0.075),
                (0.15, 0.075),
                (0.17, 0.03),
                (0.3, 0.012),
            ],
            segs,
            CHROME,
        );
        // The white inside and the bulb.
        glow.frustum_at(at, 0.003, 0.192, 0.07, 0.09, segs, rgb(255, 240, 214));
        glow.disc(at + Vec3::Y * 0.07, 0.09, segs, rgb(255, 240, 214));
        glow.disc(at + Vec3::Y * 0.045, 0.04, 14, rgb(255, 254, 246));
        // The ring of neon under the rim.
        for k in 0..segs {
            let a = |k: u32| k as f32 / segs as f32 * TAU;
            let q = |k: u32| at + vec3(a(k).cos() * 0.215, 0.02, a(k).sin() * 0.215);
            tube(&mut glow, q(k), q(k + 1), 0.011, 5, NEON_PINK);
        }
    }
    // The bar, and a tube of neon along each side of it.
    let half = 0.66 + grow;
    tube(&mut chrome, vec3(-half, bar_y, 0.0), vec3(half, bar_y, 0.0), 0.022, 10, CHROME);
    for sx in [-1.0f32, 1.0] {
        ball(&mut chrome, vec3(sx * half, bar_y, 0.0), 0.034, 10, CHROME);
    }
    if quality >= Quality::Medium {
        for sz in [-1.0f32, 1.0] {
            let (a, b) =
                (vec3(-half + 0.08, bar_y, sz * 0.055), vec3(half - 0.08, bar_y, sz * 0.055));
            tube(&mut glow, a, b, 0.012, 6, NEON_TURQUOISE);
            for x in [-half + 0.08, 0.0, half - 0.08] {
                tube(
                    &mut chrome,
                    vec3(x, bar_y, sz * 0.055),
                    vec3(x, bar_y, 0.0),
                    0.006,
                    4,
                    CHROME,
                );
            }
        }
    }
    // Two stems up to chrome cups on the ceiling.
    for sx in [-1.0f32, 1.0] {
        let x = sx * (0.42 + grow);
        tube(&mut chrome, vec3(x, bar_y, 0.0), vec3(x, HEIGHT - 0.04, 0.0), 0.009, 6, CHROME);
        chrome.lathe(
            vec3(x, HEIGHT - 0.06, 0.0),
            &[(0.0, 0.02), (0.03, 0.07), (0.06, 0.08)],
            12,
            CHROME,
        );
    }
    polish(&mut chrome);
    kit.add(chrome, None, Surface::baked(1.6, 90.0, 0.7), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// A colour between the stops of a ramp (position, colour).
fn ramp(stops: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let k = ((t - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            return tx::mix(w[0].1, w[1].1, k);
        }
    }
    stops[stops.len() - 1].1
}

/// The floor: black and white tiles, marbled a little, with fine joints
/// and the wear of many shoes (tileable; four tiles each way).
fn chequer() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let (gx, gy) = (u * 4.0, v * 4.0);
        let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
        let (fx, fy) = (gx.fract(), gy.fract());
        let black = (ix + iy) % 2 == 0;
        let seed = 300 + (ix * 4 + iy) as u32;
        // Soft streaks across each tile, in its own direction.
        let (sx, sy) = if (ix * 3 + iy) % 2 == 0 { (fx, fy) } else { (fy, fx) };
        let warp = fbm(sx * 4.0, sy * 4.0, 4, seed, 3);
        let streak = fbm(sx * 3.0 + warp * 1.6, sy * 12.0 + warp, 12, seed + 7, 4);
        let fleck = hash((u * 512.0) as i32, (v * 512.0) as i32, 41);
        let mut c = if black {
            let k = 0.05 + streak * 0.07 + if fleck > 0.985 { 0.2 } else { 0.0 };
            [k, k, k * 1.08]
        } else {
            let k = 0.94 - streak * 0.12 - if fleck > 0.985 { 0.18 } else { 0.0 };
            [k, k * 0.985, k * 0.94]
        };
        let tile = 0.96 + hash(ix, iy, 43) * 0.06;
        // Scuffs: big soft patches of wear over the whole floor.
        let wear = 0.9 + fbm(u * 4.0, v * 4.0, 4, 47, 4) * 0.14;
        c = c.map(|x| x * tile * wear);
        let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        if edge < 0.011 {
            c = tx::mix(c, [0.2, 0.19, 0.18], 0.8);
        } else if edge < 0.02 {
            c = c.map(|x| x * 0.9 + 0.02);
        }
        tx::to8(c)
    })
}

/// The whole height of a wall, the top of the picture at the ceiling: a
/// black skirting, cream tiles with a chequered band under the chrome
/// rail, panels of turquoise enamel, a pink band and a cream frieze.
fn wall_tiles() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let x = u * HEIGHT;
        let y = (1.0 - v) * HEIGHT;
        let grain = fbm(u * 16.0, v * 16.0, 16, 61, 4);
        if y < 0.86 {
            // Square tiles, each glazed a little differently.
            let size = 0.86 / 7.0;
            let (ix, iy) = ((x / (HEIGHT / 26.0)).floor() as i32, (y / size).floor() as i32);
            let (fx, fy) = ((x / (HEIGHT / 26.0)).fract(), (y / size).fract());
            let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
            let glaze = 0.94 + hash(ix, iy, 67) * 0.06 - (fy - 0.5).abs() * 0.04;
            let mut c = [0.95 * glaze, 0.93 * glaze, 0.86 * glaze];
            if iy == 0 {
                c = [0.1 * glaze, 0.1 * glaze, 0.11 * glaze];
            }
            if edge < 0.05 {
                c = tx::mix(c, [0.56, 0.55, 0.52], 0.85);
            } else if edge < 0.1 {
                c = c.map(|k| k * 0.95);
            }
            tx::to8(c)
        } else if y < 1.0 {
            // Two rows of small black and white tiles.
            let size = 0.07;
            let (ix, iy) =
                ((x / (HEIGHT / 46.0)).floor() as i32, ((y - 0.86) / size).floor() as i32);
            let (fx, fy) = ((x / (HEIGHT / 46.0)).fract(), ((y - 0.86) / size).fract());
            let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
            let c = if (ix + iy) % 2 == 0 { [0.08, 0.08, 0.09] } else { [0.95, 0.94, 0.9] };
            tx::to8(if edge < 0.07 { tx::mix(c, [0.5, 0.5, 0.48], 0.8) } else { c })
        } else if y < 2.5 {
            // Enamel panels 80 cm wide: a sheen down each, a fine joint.
            let fx = (x / 0.8).fract();
            let sheen = 0.93 + 0.1 * (fx * PI).sin().powf(0.5) + (grain - 0.5) * 0.05;
            let fade = 0.96 + 0.06 * ((y - 1.0) / 1.5);
            let mut c = [0.42, 0.78, 0.75].map(|k| k * sheen * fade);
            let edge = fx.min(1.0 - fx);
            if edge < 0.008 {
                c = [0.2, 0.36, 0.36];
            } else if edge < 0.02 {
                c = c.map(|k| k * 1.08);
            }
            tx::to8(c)
        } else if y < 2.66 {
            let k = 0.96 + (grain - 0.5) * 0.06;
            tx::to8([0.98 * k, 0.6 * k, 0.7 * k])
        } else {
            let k = 0.95 + (grain - 0.5) * 0.06;
            tx::to8([0.96 * k, 0.93 * k, 0.84 * k])
        }
    })
}

/// The ceiling: cream panels pressed with a diamond, in a grid of ribs
/// (tileable; two panels each way).
fn ceiling_panels() -> Pixels {
    textures::image(256, |u, v| {
        let (fx, fy) = ((u * 2.0).fract(), (v * 2.0).fract());
        let edge = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let (dx, dy) = ((fx - 0.5).abs(), (fy - 0.5).abs());
        let diamond = dx + dy;
        let mut k = 0.93 + (fbm(u * 8.0, v * 8.0, 8, 71, 3) - 0.5) * 0.05;
        if edge < 0.03 {
            k *= 0.8;
        } else if edge < 0.06 {
            k *= 1.04;
        }
        // The pressed diamond: lit on one side, shaded on the other.
        if (diamond - 0.3).abs() < 0.012 {
            k *= if fx + fy < 1.0 { 1.05 } else { 0.88 };
        }
        if diamond < 0.05 {
            k *= 0.9;
        }
        tx::to8([0.97 * k, 0.94 * k, 0.86 * k])
    })
}

/// Quilted steel: diamonds pressed into brushed sheet (tileable).
fn quilted() -> Pixels {
    textures::image(256, |u, v| {
        let (a, b) = ((u + v) * 4.0, (u - v + 1.0) * 4.0);
        let (fa, fb) = (a.fract(), b.fract());
        let pillow = ((fa * PI).sin() * (fb * PI).sin()).sqrt();
        // Each diamond catches the light on its upper faces.
        let slope = (fa - 0.5) - (fb - 0.5);
        let brushed = noise(u * 4.0, v * 128.0, 128, 77) - 0.5;
        let k = 0.5 + pillow * 0.34 - slope * 0.26 + brushed * 0.07;
        let edge = fa.min(1.0 - fa).min(fb.min(1.0 - fb));
        let k = if edge < 0.04 { k * 0.62 } else { k };
        tx::to8([k * 0.95, k * 0.97, k])
    })
}

/// Tuck-and-roll upholstery: plump rolls side by side, a seam between
/// them (tileable; four rolls across).
fn tuck_and_roll() -> Pixels {
    textures::image(128, |u, v| {
        let f = (u * 4.0).fract();
        let roll = (f * PI).sin().powf(0.6);
        let shine = (1.0 - ((f - 0.36) / 0.1).powi(2)).max(0.0) * 0.22;
        let k = 0.5 + roll * 0.42 + shine + (noise(u * 32.0, v * 32.0, 32, 83) - 0.5) * 0.05;
        tx::to8([k, k, k])
    })
}

/// The highway at night through the windows, 15 m wide and 2.8 m tall with
/// the horizon half way up: the afterglow over far table hills, telephone
/// poles along the road, a filling station under its sign, and a car with
/// fins parked outside.
fn highway() -> Pixels {
    const HORIZON: f32 = 1.5;
    let hills = |x: f32| {
        let n = fbm(x * 0.5, 0.3, 64, 91, 3);
        let flat = ((n - 0.42) * 6.0).clamp(0.0, 1.0);
        HORIZON + 0.02 + flat * (0.16 + fbm(x * 0.21, 1.7, 64, 93, 2) * 0.22)
    };
    tx::image_wh_smooth(1024, 512, move |u, v| {
        let x = u * 15.0;
        let y = 3.0 - v * 2.8;
        let mut c;
        if y >= HORIZON {
            // The sky: the last orange at the horizon, pink, violet, night.
            let t = (y - HORIZON) / 1.5;
            c = ramp(
                &[
                    (0.0, [1.0, 0.66, 0.3]),
                    (0.08, [1.0, 0.48, 0.34]),
                    (0.24, [0.86, 0.3, 0.46]),
                    (0.48, [0.46, 0.18, 0.5]),
                    (0.75, [0.17, 0.1, 0.36]),
                    (1.0, [0.07, 0.06, 0.22]),
                ],
                t,
            );
            let glow = (-((x - 8.0) / 4.5).powi(2) - ((y - HORIZON) / 0.45).powi(2)).exp();
            c = tx::mix(c, [1.0, 0.86, 0.5], glow * 0.5);
            // Long thin clouds, lit from below.
            let cloud = fbm(x * 0.45, y * 5.0, 64, 95, 4);
            let band = tx::smooth(0.56, 0.74, cloud) * tx::smooth(0.1, 0.35, t) * (1.0 - t * 0.6);
            c = tx::mix(c, [1.0, 0.56, 0.5], band * 0.55);
            // The first stars.
            let star = hash((u * 1024.0) as i32, (v * 512.0) as i32, 97);
            if star > 0.9975 && t > 0.45 {
                c = tx::mix(c, [1.0, 0.98, 0.9], (t - 0.45) * 1.6);
            }
            if y < hills(x) {
                let haze = ((y - HORIZON) / 0.4).clamp(0.0, 1.0);
                c = tx::mix([0.3, 0.13, 0.26], [0.17, 0.08, 0.2], haze);
            }
            // The lights of a town far along the road.
            let town = hash((x * 22.0) as i32, ((y - HORIZON) * 60.0) as i32, 101);
            if y - HORIZON < 0.05 && town > 0.8 && (x * 0.31).sin() > 0.2 {
                c = tx::mix(c, [1.0, 0.86, 0.56], 0.85);
            }
        } else {
            // The ground: desert, the road across it, the car park near.
            let d = HORIZON - y;
            let n = fbm(x * 1.2 / (d + 0.2), d * 30.0, 64, 99, 3);
            c = tx::mix([0.24, 0.12, 0.2], [0.13, 0.09, 0.16], (d / 0.4).min(1.0));
            c = c.map(|k| k * (0.85 + n * 0.3));
            if (0.1..0.2).contains(&d) {
                c = [0.09, 0.08, 0.12].map(|k| k * (0.9 + n * 0.2));
                let lane = (d - 0.15).abs() < 0.004 && (x * 1.1).fract() < 0.5;
                let edges = (d - 0.105).abs() < 0.003 || (d - 0.195).abs() < 0.004;
                if lane {
                    c = [0.8, 0.66, 0.3];
                } else if edges {
                    c = [0.5, 0.48, 0.5];
                }
            } else if d > 0.3 {
                // The car park, lit pink and turquoise by the diner's neon.
                let near = ((d - 0.3) / 0.9).clamp(0.0, 1.0);
                let lot = tx::mix([0.14, 0.11, 0.17], [0.3, 0.2, 0.32], near);
                c = lot.map(|k| k * (0.86 + n * 0.28));
                let bay = ((x - 7.5) / (d + 0.05) * 0.2).fract().abs();
                if (0.5..1.05).contains(&d) && bay < 0.03 {
                    c = tx::mix(c, [0.8, 0.76, 0.7], 0.6);
                }
            }
        }
        let dark = [0.05, 0.03, 0.07];
        // Telephone poles along the far side of the road, and their wires.
        let span = 2.5;
        let t = ((x - 1.0) / span).rem_euclid(1.0);
        let px = (t - 0.5).abs() * span;
        let near_pole = span / 2.0 - px;
        if (1.4..2.36).contains(&y) && near_pole < 0.02 {
            c = dark;
        }
        for (arm, half) in [(2.27f32, 0.3f32), (2.13, 0.23)] {
            if (y - arm).abs() < 0.014 && near_pole < half {
                c = dark;
            }
            let sag = arm + 0.012 - 0.5 * t * (1.0 - t);
            if (y - sag).abs() < 0.0045 || (y - sag + 0.03).abs() < 0.0045 {
                c = tx::mix(c, dark, 0.85);
            }
        }
        c = filling_station(c, x, y);
        c = car(c, (x - 2.5) / 0.7, (y - 0.82) / 0.7);
        tx::to8(c)
    })
}

/// The filling station in the highway's picture, at (`x`, `y`) metres: a
/// canopy over two pumps, the office, and a round sign on a pole.
fn filling_station(mut c: [f32; 3], x: f32, y: f32) -> [f32; 3] {
    let ground = 1.17;
    let inside = |x0: f32, x1: f32, y0: f32, y1: f32| x >= x0 && x < x1 && y >= y0 && y < y1;
    // The office, with a lit window.
    if inside(13.1, 14.9, ground, 1.92) {
        c = [0.13, 0.2, 0.24];
        if inside(13.3, 14.5, 1.4, 1.78) {
            let bars = ((x - 13.3) / 0.4).fract() < 0.06 || (y - 1.6).abs() < 0.012;
            c = if bars { [0.2, 0.16, 0.14] } else { [1.0, 0.86, 0.5] };
        }
        if y > 1.86 {
            c = [0.7, 0.2, 0.26];
        }
    }
    // The light under the canopy.
    if inside(10.5, 13.0, ground, 2.0) {
        let k = ((y - ground) / 0.83).powi(2) * 0.34 * (1.0 - ((x - 11.75) / 1.25).abs().powi(3));
        c = tx::mix(c, [1.0, 0.92, 0.7], k.max(0.0));
    }
    if inside(10.3, 13.2, 2.0, 2.14) {
        c = if (y - 2.07).abs() < 0.022 { [0.86, 0.16, 0.2] } else { [0.93, 0.9, 0.8] };
        if y < 2.02 {
            c = [1.0, 0.97, 0.82];
        }
    }
    for px in [10.75f32, 12.75] {
        if inside(px - 0.04, px + 0.04, ground, 2.0) {
            c = [0.74, 0.72, 0.7];
        }
    }
    // The pumps, each with a lit globe.
    for px in [11.35f32, 12.15] {
        if inside(px - 0.13, px + 0.13, ground, 1.72) {
            c = if (y - 1.5).abs() < 0.07 { [0.95, 0.93, 0.86] } else { [0.8, 0.14, 0.14] };
            if (x - px).abs() > 0.11 {
                c = [0.5, 0.08, 0.1];
            }
        }
        let globe = vec2(x - px, y - 1.83).length();
        if globe < 0.1 {
            c = tx::mix([1.0, 0.98, 0.86], [1.0, 0.8, 0.4], globe / 0.1);
        } else if globe < 0.2 {
            c = tx::mix(c, [1.0, 0.8, 0.4], (1.0 - (globe - 0.1) / 0.1) * 0.3);
        }
    }
    // The sign: a disc on a pole, a turquoise star in a red ring.
    if inside(9.87, 9.93, ground, 2.4) {
        c = [0.6, 0.6, 0.62];
    }
    let p = vec2(x - 9.9, y - 2.62);
    let r = p.length();
    if r < 0.31 {
        let star = (p.x.abs().powf(0.6) + p.y.abs().powf(0.6)).powf(1.0 / 0.6);
        c = if r > 0.25 {
            [1.0, 0.26, 0.34]
        } else if star < 0.19 {
            [0.3, 0.95, 0.9]
        } else {
            [0.98, 0.95, 0.84]
        };
    } else if r < 0.5 {
        c = tx::mix(c, [1.0, 0.4, 0.5], (1.0 - (r - 0.31) / 0.19).powi(2) * 0.4);
    }
    c
}

/// The parked car in the highway's picture, seen from the side with its
/// nose to the right; `x` and `y` are metres from the back of the car on
/// the ground. Two-tone, with fins, whitewall tyres and plenty of chrome.
fn car(mut c: [f32; 3], x: f32, y: f32) -> [f32; 3] {
    if !(-0.4..5.4).contains(&x) || !(-0.12..1.6).contains(&y) {
        return c;
    }
    // Its shadow on the ground.
    if y < 0.06 && (0.1..4.9).contains(&x) {
        c = c.map(|k| k * 0.4);
    }
    // The line of the top of the body: the fin, the boot, the bonnet.
    let top = if x < 0.12 {
        0.8 + x / 0.12 * 0.3
    } else if x < 1.5 {
        1.1 - (x - 0.12) / 1.38 * 0.22
    } else if x < 3.3 {
        0.88 + ((x - 1.5) / 1.8 * PI).sin() * 0.03
    } else {
        0.9 - ((x - 3.3) / 1.6).powi(2) * 0.16
    };
    let nose = 4.9 - ((y - 0.58) / 0.5).powi(2) * 0.16;
    let tail = 0.02 + ((0.8 - y).max(0.0) / 0.8).powi(2) * 0.12;
    let bottom = 0.2;
    let wheels = [0.98f32, 3.9];
    let arch = wheels.iter().any(|w| vec2(x - w, y - 0.33).length() < 0.42);
    if y > bottom && y < top && x > tail && x < nose && !arch {
        // Turquoise over cream, a chrome spear between them.
        let sweep = 0.56 + (x / 4.9) * 0.06;
        c = if y > sweep { [0.2, 0.72, 0.7] } else { [0.93, 0.9, 0.82] };
        let shade = 0.5 + 0.5 * (y / 1.0).min(1.0);
        c = c.map(|k| k * shade);
        if top - y < 0.035 {
            c = tx::mix(c, [1.0, 0.72, 0.74], 0.6);
        }
        if (y - sweep).abs() < 0.016 {
            c = [0.86, 0.86, 0.92];
        }
        // The neon of the diner on its side.
        c = tx::mix(c, [1.0, 0.4, 0.7], 0.1);
        // The doors' joints.
        if ((x - 2.05).abs() < 0.008 || (x - 3.05).abs() < 0.008) && y < 0.86 {
            c = c.map(|k| k * 0.6);
        }
    }
    // The roof and the windows.
    let roof = if x < 1.45 {
        0.0
    } else if x < 1.95 {
        0.88 + (x - 1.45) / 0.5 * 0.5
    } else if x < 2.85 {
        1.38 + ((x - 1.95) / 0.9 * PI).sin() * 0.04
    } else if x < 3.35 {
        1.38 - (x - 2.85) / 0.5 * 0.5
    } else {
        0.0
    };
    if y >= 0.87 && y < roof {
        let glassy = roof - y > 0.07 && y > 0.9 && (x - 2.4).abs() > 0.03;
        c = if glassy {
            tx::mix([0.5, 0.26, 0.46], [0.16, 0.12, 0.3], (y - 0.9) / 0.45)
        } else if roof - y <= 0.07 {
            [0.96, 0.9, 0.86]
        } else {
            [0.82, 0.82, 0.88]
        };
    }
    // Bumpers, the tail light and the headlight.
    let front = (4.72..4.98).contains(&x) && (0.3..0.44).contains(&y);
    let rear = (-0.06..0.3).contains(&x) && (0.3..0.44).contains(&y);
    if front || rear {
        c = tx::mix([0.6, 0.6, 0.68], [0.96, 0.94, 1.0], (y - 0.3) / 0.14);
    }
    let tail_light = vec2(x - 0.1, y - 0.92).length();
    if tail_light < 0.06 {
        c = [1.0, 0.2, 0.16];
    } else if tail_light < 0.22 {
        c = tx::mix(c, [1.0, 0.16, 0.12], (1.0 - (tail_light - 0.06) / 0.16) * 0.5);
    }
    let headlight = vec2(x - 4.8, y - 0.7).length();
    if headlight < 0.085 {
        c = [1.0, 0.96, 0.8];
    }
    // The wheels: whitewall tyres round chrome caps.
    for w in wheels {
        let r = vec2(x - w, y - 0.33).length();
        if r < 0.33 {
            c = if r < 0.13 {
                [0.82, 0.82, 0.88]
            } else if r < 0.16 {
                [0.4, 0.4, 0.44]
            } else if r < 0.25 {
                [0.92, 0.9, 0.86]
            } else {
                [0.05, 0.05, 0.06]
            };
        }
    }
    c
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    let y = |f: f32| wall.y + wall.h * f;
    let x = |f: f32| wall.x + wall.w * f;
    // Turquoise panels over cream tiles, a pink band under the cove.
    gradient(wall, rgb(96, 196, 188), rgb(120, 210, 200), 4);
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(246, 236, 212));
    draw_rectangle(wall.x, y(0.1), wall.w, wall.h * 0.05, rgb(248, 150, 178));
    draw_rectangle(wall.x, y(0.74), wall.w, wall.h * 0.26, rgb(240, 234, 216));
    // The windows on the afterglow, the far hills and the car outside.
    let win = Rect::new(x(0.36), y(0.26), wall.w * 0.6, wall.h * 0.44);
    gradient(win, rgb(40, 24, 90), rgb(255, 150, 80), 7);
    let ground = win.y + win.h * 0.74;
    draw_rectangle(win.x, ground, win.w, win.y + win.h - ground, rgb(44, 30, 52));
    for (a, b, h) in [(0.0f32, 0.2f32, 0.16f32), (0.3, 0.5, 0.1), (0.62, 0.9, 0.14)] {
        let top = ground - win.h * h;
        draw_rectangle(win.x + win.w * a, top, win.w * (b - a), ground - top, rgb(70, 30, 70));
    }
    for k in 0..3 {
        let px = win.x + win.w * (0.12 + k as f32 * 0.38);
        draw_line(px, win.y + win.h * 0.2, px, ground, 1.0, rgb(16, 10, 22));
        draw_line(
            px - 3.0,
            win.y + win.h * 0.26,
            px + 3.0,
            win.y + win.h * 0.26,
            1.0,
            rgb(16, 10, 22),
        );
    }
    let car = vec2(win.x + win.w * 0.62, win.y + win.h * 0.9);
    let s = win.w * 0.2;
    quad(
        car + vec2(-s, -s * 0.34),
        car + vec2(s, -s * 0.28),
        car + vec2(s, 0.0),
        car + vec2(-s, 0.0),
        rgb(60, 196, 190),
    );
    quad(
        car + vec2(-s * 0.4, -s * 0.6),
        car + vec2(s * 0.3, -s * 0.6),
        car + vec2(s * 0.5, -s * 0.3),
        car + vec2(-s * 0.6, -s * 0.32),
        rgb(240, 232, 220),
    );
    draw_triangle(
        car + vec2(-s, -s * 0.34),
        car + vec2(-s * 1.04, -s * 0.5),
        car + vec2(-s * 0.6, -s * 0.33),
        rgb(60, 196, 190),
    );
    for wx in [-0.6f32, 0.62] {
        draw_circle(car.x + s * wx, car.y, s * 0.15, rgb(240, 236, 228));
        draw_circle(car.x + s * wx, car.y, s * 0.08, rgb(20, 18, 22));
    }
    draw_circle(car.x - s * 0.98, car.y - s * 0.3, 1.2, rgb(255, 60, 50));
    // Blinds half way down, the chrome frame and its bars.
    for k in 0..4 {
        let by = win.y + 1.0 + k as f32 * 2.0;
        draw_line(win.x, by, win.x + win.w, by, 1.0, rgba(244, 232, 220, 0.9));
    }
    let chrome = rgb(214, 220, 228);
    draw_rectangle_lines(win.x, win.y, win.w, win.h, 2.0, chrome);
    for k in 1..3 {
        let mx = win.x + win.w * k as f32 / 3.0;
        draw_line(mx, win.y, mx, win.y + win.h, 1.5, chrome);
    }
    draw_line(wall.x, y(0.74), wall.x + wall.w, y(0.74), 2.0, chrome);
    // The neon in the cove, and a neon cup with a star on the wall.
    draw_line(wall.x, y(0.045), wall.x + wall.w, y(0.045), 4.0, rgba(255, 90, 180, 0.3));
    draw_line(wall.x, y(0.045), wall.x + wall.w, y(0.045), 1.5, rgb(255, 130, 200));
    draw_line(wall.x, y(0.085), wall.x + wall.w, y(0.085), 1.0, rgb(110, 250, 236));
    let sign = vec2(x(0.17), y(0.42));
    let r = wall.h * 0.1;
    draw_rectangle(sign.x - r * 2.0, sign.y - r * 1.9, r * 4.0, r * 3.4, rgb(22, 22, 44));
    draw_circle(sign.x, sign.y, r * 2.0, rgba(255, 90, 180, 0.12));
    let cup = rgb(110, 250, 236);
    draw_line(sign.x - r, sign.y - r * 0.6, sign.x - r * 0.7, sign.y + r, 1.5, cup);
    draw_line(sign.x + r, sign.y - r * 0.6, sign.x + r * 0.7, sign.y + r, 1.5, cup);
    draw_line(sign.x - r, sign.y - r * 0.6, sign.x + r, sign.y - r * 0.6, 1.5, cup);
    draw_line(sign.x - r * 0.7, sign.y + r, sign.x + r * 0.7, sign.y + r, 1.5, cup);
    draw_line(
        sign.x - r * 1.5,
        sign.y + r * 1.3,
        sign.x + r * 1.5,
        sign.y + r * 1.3,
        1.5,
        rgb(255, 130, 200),
    );
    for k in -1..=1 {
        let sx = sign.x + k as f32 * r * 0.5;
        draw_line(sx, sign.y - r * 0.9, sx + r * 0.2, sign.y - r * 1.6, 1.0, rgb(255, 240, 230));
    }
    // The chequered floor, narrowing with distance, with a soft shine.
    draw_rectangle(floor.x, floor.y, floor.w, floor.h, rgb(236, 232, 222));
    let n = 12;
    for j in 0..4 {
        for i in 0..n + 4 {
            if (i + j) % 2 == 0 {
                let y0 = floor.y + floor.h * j as f32 / 4.0;
                let y1 = floor.y + floor.h * (j + 1) as f32 / 4.0;
                let spread = |fy: f32| 0.7 + (fy - floor.y) / floor.h * 0.3;
                let fx = |k: usize, fy: f32| {
                    let p = table_c.x
                        + (k as f32 / n as f32 - 0.5 - 2.0 / n as f32) * floor.w * spread(fy) * 1.3;
                    p.clamp(floor.x, floor.x + floor.w)
                };
                quad(
                    vec2(fx(i, y0), y0),
                    vec2(fx(i + 1, y0), y0),
                    vec2(fx(i + 1, y1), y1),
                    vec2(fx(i, y1), y1),
                    rgb(22, 22, 26),
                );
            }
        }
    }
    draw_rectangle(floor.x, floor.y, floor.w, floor.h * 0.3, rgba(255, 120, 190, 0.14));
    // Stools along the wall: chrome posts, red seats.
    for k in 0..3 {
        let sx = x(0.07 + k as f32 * 0.09);
        let seat = floor.y - wall.h * 0.1;
        draw_line(sx, seat, sx, floor.y + 2.0, 1.5, chrome);
        draw_ellipse(sx, floor.y + 2.0, 3.5, 1.2, 0.0, chrome);
        draw_ellipse(sx, seat, 4.5, 1.8, 0.0, rgb(214, 30, 40));
    }
    // The lamp: chrome saucers ringed with neon.
    let lamp = vec2(table_c.x, y(0.34));
    shades(lamp, table_w, chrome, wall.y);
    for k in -1..=1 {
        let lx = lamp.x + k as f32 * table_w * 0.22;
        draw_line(
            lx - table_w * 0.09,
            lamp.y + 0.5,
            lx + table_w * 0.09,
            lamp.y + 0.5,
            1.0,
            rgb(255, 110, 190),
        );
    }
}
