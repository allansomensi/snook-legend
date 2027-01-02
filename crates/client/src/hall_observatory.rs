//! Observatory: an observatory: a dome open on the Milky Way, a great brass
//! telescope, star charts, an orrery.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The walls are dark blue panelling with brass; over them, instead of a
//! ceiling, stands a riveted dome whose slit is open on the night sky from
//! the zenith down to one end of the room. At the other end the great
//! refractor on its equatorial mount looks up through the slit. A brass
//! orrery stands under the open sky; charts, a moon map, a chalkboard, a
//! long-case clock, a desk with a red lamp and a spiral stair fill the walls.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::Turn;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, image_wh_smooth, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, LEATHER, Lighting, SATIN, VARNISH, add_glow, cell, lamp_xs, light, rgb, smooth, sofa,
    table_lights,
};
use crate::living::View;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, detailed, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.2;

/// The dome springs from the top of the walls and rises this much.
const BASE: f32 = HEIGHT;
const RISE: f32 = 3.0;
/// Half the width of the slit in the dome.
const SLIT: f32 = 1.05;
/// Where the slit starts and ends, as angles along the dome from the
/// telescope's end (0) over the zenith to the other end (π).
const SLIT_FROM: f32 = 0.4 * PI;
const SLIT_TO: f32 = 0.925 * PI;

const BRASS_C: Color = Color::new(0.84, 0.65, 0.3, 1.0);
const BRASS_DARK: Color = Color::new(0.56, 0.41, 0.17, 1.0);
const IRON: Color = Color::new(0.13, 0.2, 0.24, 1.0);
const ENAMEL: Color = Color::new(0.9, 0.89, 0.84, 1.0);
const WOOD: Color = Color::new(0.78, 0.66, 0.56, 1.0);
const WOOD_DARK: Color = Color::new(0.5, 0.4, 0.34, 1.0);
const PAPER: Color = Color::new(0.9, 0.86, 0.74, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.07, 0.08, 0.12)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.13, Color::new(1.0, 0.9, 0.74, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// How high the dome is over a point of the floor.
fn roof(x: f32, z: f32) -> f32 {
    let k = 1.0 - (x / HX).powi(2) - (z / HZ).powi(2);
    BASE + RISE * k.max(0.0).sqrt()
}

/// The hall's light for a room under a dome: [`Lighting::at`] darkens
/// everything near the usual ceiling's height, so that share is taken out
/// and put back under the dome itself.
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
        let low = if p.y > BASE { smooth(0.0, 0.45, p.y) } else { low };
        let new = 0.55 + 0.45 * low.min(smooth(0.0, 0.35, roof(p.x, p.z) - p.y + 0.12));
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

/// A point of the dome: `a` along it (0 at the telescope's end, π at the
/// other), `b` across it (0 on the middle line), `s` times its size.
fn dome_at(a: f32, b: f32, s: f32) -> Vec3 {
    vec3(HX * b.cos() * a.cos() * s, BASE + RISE * b.cos() * a.sin() * s, HZ * b.sin() * s)
}

/// The direction into the room from a point of the dome.
fn dome_normal(p: Vec3) -> Vec3 {
    -vec3(p.x / (HX * HX), (p.y - BASE) / (RISE * RISE), p.z / (HZ * HZ)).normalize_or_zero()
}

/// A ball with texture coordinates in the rectangle `uv` (u0, v0, u1, v1).
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, segs: u32, color: Color, uv: (f32, f32, f32, f32)) {
    let rings = (segs / 2).max(3);
    let first = mb.len() as u16;
    for j in 0..=rings {
        let t = j as f32 / rings as f32;
        let (sp, cp) = (t * PI).sin_cos();
        for k in 0..=segs {
            let s = k as f32 / segs as f32;
            let (sa, ca) = (s * TAU).sin_cos();
            let n = vec3(sp * ca, cp, sp * sa);
            let at = vec2(uv.0 + (uv.2 - uv.0) * s, uv.1 + (uv.3 - uv.1) * t);
            mb.push(c + n * r, at, n, color);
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
/// (distance, radius) pairs; closed with flat ends.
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
            mb.push(a + dir * t + out * r, vec2(k as f32 / segs as f32, t), normal, color);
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

/// A ring of tube round `c` in the plane across `n`.
fn ring(mb: &mut MeshBuilder, c: Vec3, n: Vec3, radius: f32, r: f32, segs: u32, color: Color) {
    let n = n.normalize_or_zero();
    let side = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = n.cross(side).normalize_or_zero();
    let v = n.cross(u);
    let p = |k: u32| {
        let a = k as f32 / segs as f32 * TAU;
        c + (u * a.cos() + v * a.sin()) * radius
    };
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, 4, color);
    }
}

/// A part of the atlas of charts: (u0, v0, u1, v1).
type Part = (f32, f32, f32, f32);
const PLANISPHERE: Part = (0.0, 0.0, 0.5, 0.5);
const MOON: Part = (0.5, 0.0, 1.0, 0.5);
const SLATE: Part = (0.0, 0.5, 0.5, 1.0);
const CHART: Part = (0.5, 0.5, 1.0, 1.0);

/// A framed chart on a wall facing `n`: the sheet of the atlas `part` and
/// a moulded frame round it.
fn framed(
    sheets: &mut MeshBuilder,
    frames: &mut MeshBuilder,
    c: Vec3,
    n: Vec3,
    (w, h): (f32, f32),
    part: Part,
    color: Color,
) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    let first = sheets.len();
    board(sheets, c + n * 0.02, right, Vec3::Y, w, h, WHITE);
    for v in &mut sheets.vertices[first..] {
        v.uv = vec2(part.0 + (part.2 - part.0) * v.uv.x, part.1 + (part.3 - part.1) * v.uv.y);
    }
    let bar = 0.07;
    let size = |along: f32, up: f32, out: f32| right.abs() * along + Vec3::Y * up + n.abs() * out;
    for s in [-1.0f32, 1.0] {
        frames.cuboid(
            c + right * s * (w + bar) / 2.0 + n * 0.025,
            size(bar, h + 2.0 * bar, 0.05),
            0.0,
            color,
            1.0,
        );
        frames.cuboid(
            c + Vec3::Y * s * (h + bar) / 2.0 + n * 0.025,
            size(w, bar, 0.05),
            0.0,
            color,
            1.0,
        );
    }
}

/// A brass wall light with an opal globe; returns where it shines.
fn sconce(brass: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, n: Vec3, segs: u32) -> Vec3 {
    let globe = at + n * 0.2 + Vec3::Y * 0.1;
    spindle(brass, at, n, &[(0.0, 0.07), (0.015, 0.07), (0.03, 0.02)], segs, BRASS_C);
    tube(brass, at + n * 0.02, at + n * 0.2 - Vec3::Y * 0.03, 0.012, 6, BRASS_C);
    brass.lathe(
        globe - Vec3::Y * 0.13,
        &[(0.0, 0.015), (0.02, 0.05), (0.04, 0.055)],
        segs,
        BRASS_C,
    );
    ball(glow, globe, 0.085, segs, rgb(255, 232, 190), (0.0, 0.0, 0.0, 0.0));
    globe
}

/// The lights of the hall, with the halos they get.
struct Lamps {
    sconces: Vec<Vec3>,
    red: Vec3,
    red_pier: Vec3,
    sun: Vec3,
}

fn lamps() -> Lamps {
    Lamps {
        sconces: vec![
            vec3(-2.75, 2.05, -HZ),
            vec3(2.75, 2.05, -HZ),
            vec3(-2.75, 2.05, HZ),
            vec3(2.75, 2.05, HZ),
        ],
        red: vec3(0.72, 1.2, HZ - 0.5),
        red_pier: vec3(4.75, 1.55, -0.95),
        sun: vec3(ORRERY.x, 1.72, ORRERY.z),
    }
}

/// Where the orrery stands, and where the telescope's axes cross.
const ORRERY: Vec3 = Vec3::new(-4.25, 0.0, 0.0);
const PIVOT: Vec3 = Vec3::new(3.6, 2.2, 0.016);

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let round = match quality {
        Quality::Low => 10,
        Quality::Medium => 14,
        _ => 22,
    };
    let ((wall_px, floor_px), (sky_px, atlas_px)) =
        both(|| both(panelling, herringbone), || both(night_sky, charts));
    let wall_tex = Some(kit.texture(wall_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let sky_tex = Some(kit.texture(sky_px, false));
    let atlas_tex = Some(kit.texture(atlas_px, false));
    let plate_tex = Some(kit.texture(plates(), true));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.5, 0.3, 0.16], [0.2, 0.1, 0.05], 311), true));
    let rug_tex = Some(kit.texture(star_rug(), false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // The lamps over the table, the wall lights, the red lamps, the
    // orrery's sun and the cold light of the sky through the slit.
    let lamps = lamps();
    let mut lights = table_lights(vec3(1.0, 0.87, 0.66), table);
    for s in &lamps.sconces {
        let inward = vec3(0.0, 0.1, -s.z.signum() * 0.22);
        lights.push(light(*s + inward, vec3(1.0, 0.74, 0.42), 0.62, false));
    }
    lights.push(light(lamps.red + Vec3::Y * 0.1, vec3(1.0, 0.12, 0.06), 0.5, false));
    lights.push(light(lamps.red_pier, vec3(1.0, 0.12, 0.06), 0.45, false));
    lights.push(light(lamps.sun, vec3(1.0, 0.66, 0.3), 0.55, false));
    lights.push(light(vec3(-2.6, 5.2, 0.0), vec3(0.42, 0.58, 1.0), 2.6, false));
    lights.push(light(vec3(0.6, 5.6, 0.0), vec3(0.42, 0.58, 1.0), 1.5, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.17, 0.18, 0.25), table, 3.2);
    let cell = cell(quality);
    // The telescope's pier, the orrery's table and the desk cast shadows.
    lit.occlude_box(vec3(PIVOT.x, 0.95, PIVOT.z + 0.16), vec3(0.5, 1.9, 0.5));
    lit.occlude_box(ORRERY + Vec3::Y * 0.42, vec3(0.9, 0.84, 0.9));
    lit.occlude_box(vec3(0.0, 0.39, HZ - 0.5), vec3(1.9, 0.78, 0.8));
    let bake = Bake { lit: &lit, gloss: detailed };

    // The floor: walnut herringbone, waxed.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 0.84,
    );
    lit.floor(kit, floor, floor_tex, 0.16, (0.4, 50.0, 0.22));

    // The rug under the table: night blue with gold stars.
    let mut rug = MeshBuilder::default();
    let (rx, rz) = (table.x + 1.05, table.y + 0.95);
    rug.grid(
        vec3(-rx, 0.004, rz),
        vec3(2.0 * rx, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * rz),
        20,
        14,
        WHITE,
        1.0,
    );
    for v in &mut rug.vertices {
        v.uv = vec2((v.position.x + rx) / (2.0 * rx), (v.position.z + rz) / (2.0 * rz));
    }
    bake.put(kit, rug, rug_tex, None);

    // The walls: one panel of the texture every metre or so, the same on
    // both sides of each wall's middle.
    let mut wall = MeshBuilder::default();
    for (start, along, len, panels) in [
        (vec3(-HX, 0.0, -HZ), Vec3::X, 2.0 * HX, 10.0),
        (vec3(HX, 0.0, HZ), -Vec3::X, 2.0 * HX, 10.0),
        (vec3(-HX, 0.0, HZ), -Vec3::Z, 2.0 * HZ, 8.0),
        (vec3(HX, 0.0, -HZ), Vec3::Z, 2.0 * HZ, 8.0),
    ] {
        let first = wall.len();
        let (nu, nv) = ((len / cell).ceil() as u32, (HEIGHT / cell).ceil() as u32);
        wall.grid(start, along * len, Vec3::Y * HEIGHT, nu, nv, WHITE, 1.0);
        for v in &mut wall.vertices[first..] {
            let a = (v.position - start).dot(along);
            v.uv = vec2(a / len * panels, 1.0 - v.position.y / HEIGHT);
        }
    }
    bake.put(kit, wall, wall_tex, Some(SATIN));

    // The dome: riveted plates between the wall's top and the zenith, open
    // along the slit; the flat corners of the ceiling round its foot.
    let mut shell = MeshBuilder::default();
    let mut ribs = MeshBuilder::default();
    let (na, side) = if detailed { (40u32, 9u32) } else { (20, 5) };
    let b0 = (SLIT / HZ).asin();
    let mut betas: Vec<f32> = Vec::new();
    for k in 0..=side {
        betas.push(-FRAC_PI_2 + (FRAC_PI_2 - b0) * k as f32 / side as f32);
    }
    betas.push(0.0);
    for k in 0..=side {
        betas.push(b0 + (FRAC_PI_2 - b0) * k as f32 / side as f32);
    }
    let first = shell.len() as u16;
    for &b in &betas {
        for k in 0..=na {
            let a = k as f32 / na as f32 * PI;
            let p = dome_at(a, b, 1.0);
            let uv = vec2(a / PI * 20.0, (b / FRAC_PI_2) * 5.0);
            shell.push(p, uv, dome_normal(p), rgb(232, 228, 214));
        }
    }
    let row = na as u16 + 1;
    for j in 0..betas.len() - 1 {
        let across = (betas[j] + betas[j + 1]) / 2.0;
        for k in 0..na {
            let along = (k as f32 + 0.5) / na as f32 * PI;
            if across.abs() < b0 && along > SLIT_FROM && along < SLIT_TO {
                continue;
            }
            let p = first + j as u16 * row + k as u16;
            shell.indices.extend_from_slice(&[p, p + 1, p + row + 1, p, p + row + 1, p + row]);
        }
    }
    // The corners of the ceiling, between the dome's foot and the walls.
    let mut thetas: Vec<f32> = (0..32).map(|k| k as f32 / 32.0 * TAU).collect();
    let corner = HZ.atan2(HX);
    thetas.extend([corner, PI - corner, PI + corner, TAU - corner]);
    thetas.sort_by(f32::total_cmp);
    thetas.push(TAU);
    let foot = |t: f32| vec3(HX * t.cos(), BASE, HZ * t.sin());
    let edge = |t: f32| {
        let (s, c) = t.sin_cos();
        let k = (HX / c.abs().max(1e-4)).min(HZ / s.abs().max(1e-4));
        vec3(c * k, BASE, s * k)
    };
    for w in thetas.windows(2) {
        for (f0, f1) in [(0.0f32, 0.5f32), (0.5, 1.0)] {
            let q = [
                foot(w[0]).lerp(edge(w[0]), f0),
                foot(w[1]).lerp(edge(w[1]), f0),
                foot(w[1]).lerp(edge(w[1]), f1),
                foot(w[0]).lerp(edge(w[0]), f1),
            ];
            let i = q.map(|p| shell.push(p, vec2(p.x, p.z) * 1.2, -Vec3::Y, rgb(186, 184, 176)));
            shell.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
    bake.put(kit, shell, plate_tex, None);

    // The arches along the slit, the ribs across the dome and the lip of
    // the slit (the thickness of the dome seen against the sky).
    let arch = rgb(70, 76, 92);
    let steps = if detailed { 20 } else { 10 };
    for s in [-1.0f32, 1.0] {
        let b = s * b0 * 1.16;
        for k in 0..steps {
            let (a0, a1) = (k as f32 / steps as f32 * PI, (k + 1) as f32 / steps as f32 * PI);
            tube(&mut ribs, dome_at(a0, b, 0.985), dome_at(a1, b, 0.985), 0.07, 5, arch);
        }
        // The lip: from the inner face of the dome out to its outer skin.
        let n = if detailed { 16 } else { 8 };
        for k in 0..n {
            let a0 = SLIT_FROM + (SLIT_TO - SLIT_FROM) * k as f32 / n as f32;
            let a1 = SLIT_FROM + (SLIT_TO - SLIT_FROM) * (k + 1) as f32 / n as f32;
            let q = [
                dome_at(a0, s * b0, 1.0),
                dome_at(a1, s * b0, 1.0),
                dome_at(a1, s * b0, 1.05),
                dome_at(a0, s * b0, 1.05),
            ];
            let i = q.map(|p| ribs.push(p, Vec2::ZERO, -Vec3::Z * s, rgb(150, 156, 168)));
            ribs.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
    for a in [SLIT_FROM, SLIT_TO] {
        let q = [
            dome_at(a, -b0, 1.0),
            dome_at(a, b0, 1.0),
            dome_at(a, b0, 1.05),
            dome_at(a, -b0, 1.05),
        ];
        let n = (dome_at(PI * 0.66, 0.0, 1.0) - dome_at(a, 0.0, 1.0)).normalize_or_zero();
        let i = q.map(|p| ribs.push(p, Vec2::ZERO, n, rgb(150, 156, 168)));
        ribs.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    let cross: &[f32] = if medium { &[0.2, 0.4, 0.6, 0.8] } else { &[0.4, 0.8] };
    for &f in cross {
        let a = f * PI;
        let n = if detailed { 7 } else { 5 };
        for s in [-1.0f32, 1.0] {
            // A rib that would cross the open slit stops at its arches.
            let from = if a > SLIT_FROM && a < SLIT_TO { b0 * 1.16 } else { 0.0 };
            for k in 0..n {
                let b = |k: i32| s * (from + (FRAC_PI_2 - from) * k as f32 / n as f32);
                tube(
                    &mut ribs,
                    dome_at(a, b(k), 0.988),
                    dome_at(a, b(k + 1), 0.988),
                    0.045,
                    4,
                    arch,
                );
            }
        }
    }
    // The dome's foot: a moulding round it, and on it the rail of the
    // gallery the dome turns on.
    let mut brass = MeshBuilder::default();
    let n = if detailed { 36 } else { 24 };
    let at = |k: u32, s: f32, y: f32| {
        let t = k as f32 / n as f32 * TAU;
        vec3(HX * t.cos() * s, BASE + y, HZ * t.sin() * s)
    };
    for k in 0..n {
        tube(&mut ribs, at(k, 0.992, 0.0), at(k + 1, 0.992, 0.0), 0.08, 5, arch);
        if medium {
            tube(&mut brass, at(k, 0.955, 0.42), at(k + 1, 0.955, 0.42), 0.02, 5, BRASS_C);
        }
        if detailed && k % 2 == 0 {
            tube(&mut brass, at(k, 0.955, 0.0), at(k, 0.955, 0.42), 0.012, 4, BRASS_DARK);
        }
    }
    bake.put(kit, ribs, None, None);

    // The night through the slit: a far shell painted with the Milky Way.
    let mut sky = MeshBuilder::default();
    let (reach, from) = (b0 * 2.7, SLIT_FROM - 0.5);
    let (nu, nv) = (16u32, 6u32);
    let first = sky.len() as u16;
    for j in 0..=nv {
        let v = j as f32 / nv as f32;
        for k in 0..=nu {
            let u = k as f32 / nu as f32;
            let p = dome_at(from + (PI - 0.012 - from) * u, -reach + 2.0 * reach * v, 1.3);
            sky.push(p, vec2(u, v), Vec3::Y, WHITE);
        }
    }
    for j in 0..nv as u16 {
        for k in 0..nu as u16 {
            let p = first + j * (nu as u16 + 1) + k;
            let q = p + nu as u16 + 1;
            sky.indices.extend_from_slice(&[p, p + 1, q + 1, p, q + 1, q]);
        }
    }
    add_view(kit, sky, sky_tex, View { twinkle: 0.8, wide: 1.0, ..View::STILL });

    let mut wood = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut enamel = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut sheets = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut leather = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // A brass cornice under the dome's foot, along the four walls.
    for (c, size) in [
        (vec3(0.0, HEIGHT - 0.04, -HZ + 0.03), vec3(2.0 * HX, 0.05, 0.06)),
        (vec3(0.0, HEIGHT - 0.04, HZ - 0.03), vec3(2.0 * HX, 0.05, 0.06)),
        (vec3(-HX + 0.03, HEIGHT - 0.04, 0.0), vec3(0.06, 0.05, 2.0 * HZ)),
        (vec3(HX - 0.03, HEIGHT - 0.04, 0.0), vec3(0.06, 0.05, 2.0 * HZ)),
    ] {
        brass.cuboid(c, size, 0.0, BRASS_DARK, 1.0);
    }

    telescope(&mut brass, &mut enamel, &mut iron, &mut plain, round, detailed);
    observing_steps(&mut wood, &mut iron, &mut brass, vec3(4.72, 0.0, 1.45), detailed);
    let still = (&mut brass, &mut wood, &mut plain, &mut glow);
    let planets = orrery(still, round, medium, detailed, kit.alive);
    halos.push((lamps.sun, 0.42, Color::new(1.0, 0.7, 0.3, 0.5)));

    // The wall under the slit: the great planisphere over the orrery, a
    // chalkboard of orbits and the map of the moon.
    let n = Vec3::X;
    let x = -HX;
    framed(&mut sheets, &mut wood, vec3(x, 2.05, 0.0), n, (1.7, 1.7), PLANISPHERE, WOOD_DARK);
    framed(&mut sheets, &mut wood, vec3(x, 1.75, -2.55), n, (1.5, 1.5), SLATE, WOOD);
    framed(&mut sheets, &mut wood, vec3(x, 1.8, 2.55), n, (1.4, 1.4), MOON, WOOD_DARK);
    // The chalk ledge with its sticks of chalk and a sponge.
    wood.cuboid(vec3(x + 0.07, 0.94, -2.55), vec3(0.1, 0.03, 1.5), 0.0, WOOD, 1.0);
    if detailed {
        for (k, z) in [-2.9f32, -2.75, -2.3].iter().enumerate() {
            let c = [rgb(240, 240, 232), rgb(236, 200, 120), rgb(240, 240, 232)][k];
            tube(
                &mut plain,
                vec3(x + 0.08, 0.965, *z),
                vec3(x + 0.08, 0.965, z + 0.08),
                0.008,
                5,
                c,
            );
        }
        plain.cuboid(
            vec3(x + 0.08, 0.975, -2.05),
            vec3(0.06, 0.04, 0.12),
            0.0,
            rgb(190, 150, 70),
            1.0,
        );
    }

    // The long wall behind the desk: two charts, the desk with its red
    // lamp, a celestial globe and a cabinet of instruments.
    let n = -Vec3::Z;
    framed(&mut sheets, &mut wood, vec3(-1.05, 2.0, HZ), n, (1.5, 1.1), CHART, WOOD_DARK);
    framed(&mut sheets, &mut wood, vec3(1.05, 2.0, HZ), n, (1.1, 1.1), PLANISPHERE, WOOD_DARK);
    desk(&mut wood, &mut brass, &mut plain, &mut glow, vec3(0.0, 0.0, HZ - 0.5), round, medium);
    halos.push((lamps.red, 0.3, Color::new(1.0, 0.16, 0.08, 0.55)));
    let mut globe = MeshBuilder::default();
    celestial_globe(&mut globe, &mut wood, &mut brass, vec3(-4.3, 0.0, HZ - 0.75), round);
    bake.put(kit, globe, atlas_tex, Some(VARNISH));
    cabinet(
        &mut wood,
        &mut brass,
        &mut plain,
        vec3(4.0, 0.0, HZ - 0.2),
        n,
        (round, medium, detailed),
    );

    // The other long wall: charts over a low cabinet, armchairs and the
    // spiral stair up to the gallery.
    let n = Vec3::Z;
    framed(&mut sheets, &mut wood, vec3(-1.0, 2.0, -HZ), n, (1.3, 1.3), MOON, WOOD_DARK);
    framed(&mut sheets, &mut wood, vec3(0.95, 2.0, -HZ), n, (1.5, 1.1), CHART, WOOD_DARK);
    sideboard(&mut wood, &mut brass, &mut plain, vec3(0.0, 0.0, -HZ + 0.27), round, medium);
    if medium {
        for (x, yaw) in [(-3.9f32, 0.5f32), (-2.55, -0.35)] {
            sofa(&mut leather, vec3(x, 0.0, -HZ + 0.72), yaw, 0.95, rgb(104, 36, 30), detailed);
        }
        // A little round table between them, with a brass tray.
        let c = vec3(-3.22, 0.0, -HZ + 0.6);
        wood.lathe(
            c,
            &[(0.0, 0.2), (0.03, 0.18), (0.06, 0.035), (0.5, 0.03), (0.53, 0.27), (0.56, 0.27)],
            round,
            WOOD,
        );
        brass.lathe(c + Vec3::Y * 0.56, &[(0.0, 0.0), (0.004, 0.15), (0.02, 0.16)], round, BRASS_C);
    }
    spiral_stair(&mut iron, &mut brass, vec3(HX - 0.98, 0.0, -HZ + 0.98), detailed, medium);
    // The hatch the stair goes up through.
    plain.cuboid(
        vec3(HX - 0.75, HEIGHT - 0.012, -HZ + 0.62),
        vec3(0.95, 0.02, 0.8),
        0.0,
        rgb(8, 9, 12),
        1.0,
    );

    // The telescope's end: the long-case clock and a chart, each side.
    let n = -Vec3::X;
    clock(&mut wood, &mut brass, &mut plain, vec3(HX - 0.19, 0.0, -1.9), round);
    framed(&mut sheets, &mut wood, vec3(HX, 1.95, 2.6), n, (1.1, 1.1), PLANISPHERE, WOOD_DARK);
    if medium {
        framed(&mut sheets, &mut wood, vec3(HX, 2.25, 0.0), n, (1.7, 0.75), CHART, WOOD_DARK);
    }
    // The red lantern by the eyepiece, on a bracket of the wall.
    let at = lamps.red_pier;
    tube(&mut brass, vec3(HX, at.y + 0.16, at.z), at + vec3(0.0, 0.16, 0.0), 0.012, 5, BRASS_DARK);
    brass.lathe(at + Vec3::Y * 0.09, &[(0.0, 0.07), (0.05, 0.02), (0.07, 0.012)], round, BRASS_C);
    brass.lathe(at - Vec3::Y * 0.12, &[(0.0, 0.0), (0.0, 0.06), (0.03, 0.06)], round, BRASS_C);
    glow.lathe(at - Vec3::Y * 0.09, &[(0.0, 0.05), (0.18, 0.05)], round, rgb(236, 44, 26));
    halos.push((at, 0.3, Color::new(1.0, 0.16, 0.08, 0.55)));

    // The wall lights.
    for s in &lamps.sconces {
        let n = vec3(0.0, 0.0, -s.z.signum());
        let globe = sconce(&mut brass, &mut glow, *s, n, round);
        halos.push((globe, 0.26, Color::new(1.0, 0.76, 0.46, 0.5)));
    }

    bake.put(kit, wood, wood_tex, Some(VARNISH));
    bake.put(kit, brass, None, Some(BRASS));
    bake.put(kit, enamel, None, Some(VARNISH));
    bake.put(kit, iron, None, Some(LEATHER));
    bake.put(kit, leather, None, Some(LEATHER));
    bake.put(kit, plain, None, None);
    bake.put(kit, sheets, atlas_tex, None);
    for (k, (mut metal, mut enamel)) in planets.into_iter().enumerate() {
        // (The inner ones run faster, as they do.)
        let turn = Turn::round(ORRERY, Vec3::Y, 0.42 / (1.0 + k as f32 * 0.75));
        metal.bake(|p, n| bake.at(p, n));
        enamel.bake(|p, n| bake.at(p, n));
        let (specular, shininess, coat) = BRASS;
        let brassy = Surface::baked(specular, shininess, coat);
        kit.add_turning(metal, None, brassy, Layer::Solid, turn);
        kit.add_turning(enamel, None, Surface::UNLIT, Layer::Solid, turn);
    }
    add_glow(kit, glow, None);

    // The starlight on the floor under the slit, and the lamps' red pools.
    if medium {
        let mut pools = MeshBuilder::default();
        let mut pool = |c: Vec3, (w, d): (f32, f32), color: Color| {
            pools.quad(
                [
                    c + vec3(-w, 0.0, d),
                    c + vec3(w, 0.0, d),
                    c + vec3(w, 0.0, -d),
                    c + vec3(-w, 0.0, -d),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                color,
            );
        };
        pool(vec3(-3.6, 0.007, 0.0), (1.9, 1.6), Color::new(0.45, 0.62, 1.0, 0.16));
        pool(vec3(4.5, 0.007, -0.9), (0.9, 0.9), Color::new(1.0, 0.14, 0.06, 0.12));
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The great refractor: an iron pier, an equatorial mount with its two
/// axes, setting circles and counterweights, and the long white tube with
/// its brass cells, finder and eyepiece, looking up through the slit.
fn telescope(
    brass: &mut MeshBuilder,
    enamel: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    round: u32,
    detailed: bool,
) {
    // The polar axis leans towards the long wall; the tube looks up at 48°
    // towards the slit; the declination axis is square to both.
    let polar = vec3(0.0, 0.643, -0.766);
    let aim = vec3(-0.669, 0.743, 0.0);
    let dec = polar.cross(aim).normalize_or_zero();
    let head = PIVOT + polar * 0.42;

    // The pier: a cast column on a stepped foot, bolted to the floor.
    let foot = vec3(PIVOT.x, 0.0, PIVOT.z + 0.2);
    iron.lathe(
        foot,
        &[
            (0.0, 0.46),
            (0.06, 0.46),
            (0.08, 0.38),
            (0.16, 0.36),
            (0.22, 0.25),
            (0.9, 0.21),
            (1.6, 0.19),
            (1.66, 0.24),
            (1.74, 0.24),
        ],
        round,
        IRON,
    );
    if detailed {
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            let c = foot + vec3(a.cos() * 0.41, 0.06, a.sin() * 0.41);
            brass.lathe(c, &[(0.0, 0.022), (0.02, 0.022), (0.03, 0.0)], 6, BRASS_DARK);
        }
        for y in [0.3f32, 1.56] {
            ring(brass, foot + Vec3::Y * y, Vec3::Y, 0.245 - y * 0.03, 0.012, 16, BRASS_C);
        }
    }
    // The head of the pier, cut to the latitude, and the polar axis in it.
    iron.cuboid(foot + vec3(0.0, 1.86, -0.04), vec3(0.4, 0.3, 0.46), 0.0, IRON, 1.0);
    spindle(
        iron,
        PIVOT - polar * 0.5,
        polar,
        &[(0.0, 0.1), (0.06, 0.15), (0.72, 0.15), (0.8, 0.19), (0.92, 0.19)],
        round,
        tone(IRON, 1.5),
    );
    // The hour circle at the foot of the polar axis, with its worm wheel.
    spindle(brass, PIVOT - polar * 0.56, polar, &[(0.0, 0.26), (0.02, 0.26)], round + 4, BRASS_C);
    spindle(brass, PIVOT - polar * 0.6, polar, &[(0.0, 0.05), (0.04, 0.05)], round, BRASS_DARK);
    // The declination axis: its housing, the saddle that holds the tube,
    // the declination circle and the counterweights on their shaft.
    spindle(
        iron,
        head - dec * 0.34,
        dec,
        &[(0.0, 0.14), (0.05, 0.16), (0.62, 0.16), (0.7, 0.12)],
        round,
        tone(IRON, 1.5),
    );
    spindle(brass, head - dec * 0.4, dec, &[(0.0, 0.24), (0.018, 0.24)], round + 4, BRASS_C);
    spindle(brass, head - dec * 1.12, dec, &[(0.0, 0.035), (0.74, 0.035)], round, BRASS_DARK);
    for d in [0.62f32, 0.8, 0.98] {
        spindle(
            brass,
            head - dec * (d + 0.07),
            dec,
            &[(0.0, 0.17), (0.02, 0.2), (0.12, 0.2), (0.14, 0.17)],
            round,
            BRASS_C,
        );
    }
    spindle(brass, head - dec * 1.16, dec, &[(0.0, 0.06), (0.04, 0.06)], round, BRASS_C);
    // The tube: the eyepiece end low by the wall, the objective high up.
    let centre = head + dec * 0.6;
    let back = centre - aim * 1.3;
    iron.cuboid(centre - dec * 0.2, vec3(0.3, 0.16, 0.3), 0.0, tone(IRON, 1.5), 1.0);
    spindle(
        enamel,
        back,
        aim,
        &[(0.06, 0.17), (2.62, 0.17), (2.64, 0.2), (3.22, 0.2)],
        round + 4,
        ENAMEL,
    );
    spindle(brass, back, aim, &[(0.0, 0.13), (0.01, 0.175), (0.07, 0.175)], round + 4, BRASS_C);
    spindle(brass, back + aim * 2.56, aim, &[(0.0, 0.176), (0.09, 0.206)], round + 4, BRASS_C);
    spindle(brass, back + aim * 3.2, aim, &[(0.0, 0.206), (0.05, 0.206)], round + 4, BRASS_C);
    // The cradle rings that hold it to the saddle.
    for t in [0.95f32, 1.65] {
        spindle(
            brass,
            back + aim * (t - 0.035),
            aim,
            &[(0.0, 0.178), (0.07, 0.178)],
            round + 4,
            BRASS_DARK,
        );
    }
    // The objective: dark glass that catches a little of the sky.
    disc_facing(plain, back + aim * 3.19, aim, 0.19, round + 4, rgb(34, 50, 84));
    // The focuser, the eyepiece and the knobs of the rack.
    spindle(
        brass,
        back - aim * 0.26,
        aim,
        &[(0.0, 0.022), (0.06, 0.022), (0.065, 0.04), (0.14, 0.04), (0.15, 0.06), (0.27, 0.06)],
        round,
        BRASS_C,
    );
    let knob = back - aim * 0.08;
    tube(brass, knob - dec * 0.11, knob + dec * 0.11, 0.008, 5, BRASS_DARK);
    for s in [-1.0f32, 1.0] {
        spindle(brass, knob + dec * s * 0.1, dec * s, &[(0.0, 0.03), (0.025, 0.03)], 10, BRASS_C);
    }
    // The finder, a little telescope riding on the big one.
    let up = aim.cross(dec).normalize_or_zero();
    let ride = (up * 0.8 + dec * 0.6).normalize_or_zero();
    let finder = back + aim * 0.25 + ride * 0.27;
    spindle(
        brass,
        finder,
        aim,
        &[(0.0, 0.018), (0.08, 0.018), (0.09, 0.03), (0.74, 0.03), (0.75, 0.04), (0.86, 0.04)],
        round,
        BRASS_C,
    );
    for t in [0.2f32, 0.66] {
        let at = finder + aim * t;
        tube(brass, at - ride * 0.1, at, 0.012, 5, BRASS_DARK);
        if detailed {
            ring(brass, at, aim, 0.036, 0.008, 10, BRASS_DARK);
        }
    }
    // The hand wheel of the slow motion, on a rod down to the observer.
    if detailed {
        let from = head - polar * 0.1 + Vec3::X * 0.16;
        let to = from + vec3(0.5, -0.55, 0.1);
        tube(brass, from, to, 0.008, 5, BRASS_DARK);
        ring(brass, to, to - from, 0.06, 0.008, 12, BRASS_C);
    }
}

/// The observing steps: a short stair on wheels with a seat at the top.
fn observing_steps(
    wood: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    at: Vec3,
    detailed: bool,
) {
    let (rise, going, width) = (0.21, 0.24, 0.62);
    for k in 0..4 {
        let (y, z) = ((k + 1) as f32 * rise, k as f32 * going);
        wood.cuboid(at + vec3(0.0, y, -z), vec3(width, 0.035, going + 0.03), 0.0, WOOD, 1.0);
    }
    // The strings, two sloping boards, and the back legs.
    for s in [-1.0f32, 1.0] {
        let x = s * (width / 2.0 + 0.012);
        let (a, b) = (at + vec3(x, 0.07, 0.16), at + vec3(x, 4.0 * rise, -3.0 * going - 0.14));
        let up = Vec3::Y * 0.16;
        let n = Vec3::X * s;
        let i = [a, b, b + up, a + up].map(|p| wood.push(p, vec2(p.z, p.y), n, WOOD_DARK));
        wood.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        wood.cuboid(
            at + vec3(x, 0.47, -3.0 * going - 0.12),
            vec3(0.04, 0.82, 0.05),
            0.0,
            WOOD_DARK,
            1.0,
        );
        // The hand rail on its posts.
        let top = at + vec3(x, 4.0 * rise + 0.5, -3.0 * going - 0.12);
        tube(brass, at + vec3(x, rise + 0.62, 0.1), top, 0.014, 6, BRASS_C);
        tube(brass, at + vec3(x, rise, 0.1), at + vec3(x, rise + 0.62, 0.1), 0.011, 5, BRASS_DARK);
        tube(brass, top, top - Vec3::Y * 0.5, 0.011, 5, BRASS_DARK);
        // The wheels.
        if detailed {
            for z in [0.14f32, -3.0 * going - 0.12] {
                let c = at + vec3(x, 0.045, z);
                spindle(
                    iron,
                    c - Vec3::X * 0.015,
                    Vec3::X,
                    &[(0.0, 0.045), (0.03, 0.045)],
                    10,
                    IRON,
                );
            }
        }
    }
}

/// The hall's brass, wood, enamel and what shines.
type Meshes<'a> =
    (&'a mut MeshBuilder, &'a mut MeshBuilder, &'a mut MeshBuilder, &'a mut MeshBuilder);

/// The orrery: a round table, a drum of clockwork, the sun on its shaft
/// and the planets on brass arms, inside a ring of the zodiac.
///
/// Returns the planets that turn (brass and enamel, nearest first), where
/// the scenery lives.
fn orrery(
    (brass, wood, plain, glow): Meshes,
    round: u32,
    medium: bool,
    detailed: bool,
    alive: bool,
) -> Vec<(MeshBuilder, MeshBuilder)> {
    let at = ORRERY;
    wood.lathe(
        at,
        &[
            (0.0, 0.42),
            (0.05, 0.42),
            (0.08, 0.3),
            (0.14, 0.12),
            (0.4, 0.09),
            (0.6, 0.13),
            (0.72, 0.1),
            (0.76, 0.3),
            (0.8, 0.5),
            (0.84, 0.5),
        ],
        round + 6,
        WOOD,
    );
    // The drum of clockwork, with a toothed rim.
    brass.lathe(
        at + Vec3::Y * 0.84,
        &[(0.0, 0.3), (0.02, 0.32), (0.1, 0.32), (0.12, 0.26), (0.14, 0.26)],
        round + 6,
        BRASS_C,
    );
    if detailed {
        for k in 0..24 {
            let a = k as f32 / 24.0 * TAU;
            let c = at + vec3(a.cos() * 0.33, 0.9, a.sin() * 0.33);
            brass.cuboid(c, vec3(0.022, 0.05, 0.022), -a, BRASS_DARK, 1.0);
        }
    }
    let sun = at + Vec3::Y * 1.72;
    spindle(brass, at + Vec3::Y * 0.98, Vec3::Y, &[(0.0, 0.03), (0.62, 0.018)], 8, BRASS_DARK);
    ball(glow, sun, 0.13, round.max(12), rgb(255, 196, 96), (0.0, 0.0, 0.0, 0.0));
    // The planets: (distance, angle, size, colour), nearest first.
    let planets: [(f32, f32, f32, Color); 6] = [
        (0.3, 0.6, 0.028, rgb(170, 160, 150)),
        (0.44, 2.5, 0.042, rgb(226, 196, 130)),
        (0.6, 4.3, 0.046, rgb(70, 120, 190)),
        (0.74, 1.4, 0.036, rgb(196, 84, 50)),
        (0.94, 3.4, 0.085, rgb(212, 170, 124)),
        (1.12, 5.4, 0.07, rgb(224, 200, 140)),
    ];
    let mut turning = Vec::new();
    for (k, &(d, a, r, color)) in planets.iter().enumerate() {
        let mut own = (MeshBuilder::default(), MeshBuilder::default());
        let (brass, plain) =
            if alive { (&mut own.0, &mut own.1) } else { (&mut *brass, &mut *plain) };
        let hub = at + Vec3::Y * (1.02 + k as f32 * 0.055);
        let out = vec3(a.cos(), 0.0, a.sin());
        let elbow = hub + out * d;
        let top = vec3(elbow.x, sun.y - r - 0.02, elbow.z);
        brass.lathe(hub - Vec3::Y * 0.015, &[(0.0, 0.04), (0.03, 0.04)], 10, BRASS_C);
        tube(brass, hub, elbow, 0.007, 5, BRASS_C);
        tube(brass, elbow, top, 0.006, 5, BRASS_C);
        let c = vec3(elbow.x, sun.y, elbow.z);
        ball(plain, c, r, (round * 2 / 3).max(8), color, (0.0, 0.0, 0.0, 0.0));
        if k == 2 {
            // The moon on its own little arm.
            let m = c + vec3(0.09, 0.03, 0.05);
            tube(brass, top, m - Vec3::Y * 0.012, 0.004, 4, BRASS_C);
            ball(plain, m, 0.014, 8, rgb(210, 210, 204), (0.0, 0.0, 0.0, 0.0));
        }
        if k == 5 {
            // The ringed planet.
            let tilt = vec3(0.3, 1.0, 0.15).normalize();
            spindle(brass, c - tilt * 0.002, tilt, &[(0.0, 0.13), (0.004, 0.13)], 20, BRASS_C);
        }
        if alive {
            turning.push(own);
        }
    }
    // The zodiac: a broad brass ring on four arms.
    if medium {
        let y = sun.y - 0.3;
        ring(brass, at + Vec3::Y * y, Vec3::Y, 1.22, 0.014, round + 10, BRASS_C);
        ring(brass, at + Vec3::Y * (y + 0.07), Vec3::Y, 1.22, 0.014, round + 10, BRASS_C);
        let n = 12;
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU;
            let p = at + vec3(a.cos() * 1.22, y, a.sin() * 1.22);
            tube(brass, p, p + Vec3::Y * 0.07, 0.006, 4, BRASS_DARK);
        }
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.78;
            let out = vec3(a.cos(), 0.0, a.sin());
            let from = at + Vec3::Y * 0.9 + out * 0.3;
            let knee = at + Vec3::Y * (y - 0.2) + out * 0.95;
            tube(brass, from, knee, 0.012, 5, BRASS_DARK);
            tube(brass, knee, at + Vec3::Y * y + out * 1.22, 0.012, 5, BRASS_DARK);
        }
    }
    turning
}

/// The desk: two pedestals of drawers, a leather top, open notebooks, an
/// astrolabe on a stand, an inkwell and the red lamp. `at`: its middle on
/// the floor; it stands against the +Z wall.
fn desk(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    at: Vec3,
    round: u32,
    medium: bool,
) {
    let top = 0.78;
    wood.cuboid(at + Vec3::Y * (top - 0.025), vec3(1.9, 0.05, 0.8), 0.0, WOOD, 1.0);
    plain.cuboid(at + Vec3::Y * (top + 0.001), vec3(1.6, 0.004, 0.56), 0.0, rgb(40, 66, 54), 1.0);
    for s in [-1.0f32, 1.0] {
        wood.cuboid(at + vec3(s * 0.68, 0.39, 0.0), vec3(0.46, 0.7, 0.72), 0.0, WOOD_DARK, 1.0);
        wood.cuboid(at + vec3(s * 0.68, 0.02, 0.0), vec3(0.5, 0.04, 0.76), 0.0, WOOD, 1.0);
        for k in 0..3 {
            let y = 0.16 + k as f32 * 0.22;
            wood.cuboid(at + vec3(s * 0.68, y, -0.365), vec3(0.4, 0.18, 0.012), 0.0, WOOD, 1.0);
            brass.cuboid(at + vec3(s * 0.68, y, -0.38), vec3(0.1, 0.018, 0.02), 0.0, BRASS_C, 1.0);
        }
    }
    wood.cuboid(at + vec3(0.0, top - 0.12, 0.3), vec3(0.9, 0.14, 0.02), 0.0, WOOD_DARK, 1.0);
    // The chair, pushed back from the desk.
    let chair = at + vec3(-0.1, 0.0, -0.78);
    wood.cuboid(chair + Vec3::Y * 0.45, vec3(0.46, 0.05, 0.44), 0.3, WOOD, 1.0);
    plain.cuboid(chair + Vec3::Y * 0.485, vec3(0.4, 0.03, 0.38), 0.3, rgb(96, 34, 28), 1.0);
    let rot = Quat::from_rotation_y(0.3);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let foot = chair + rot * vec3(sx * 0.2, 0.0, sz * 0.19);
        let h = if sz < 0.0 { 1.0 } else { 0.45 };
        wood.cuboid(foot + Vec3::Y * h / 2.0, vec3(0.04, h, 0.04), 0.3, WOOD_DARK, 1.0);
    }
    for y in [0.72f32, 0.94] {
        wood.cuboid(chair + rot * vec3(0.0, y, -0.19), vec3(0.4, 0.09, 0.025), 0.3, WOOD, 1.0);
    }
    // The red lamp: a brass stem and a red glass shade.
    let lamp = at + vec3(0.72, top, 0.0);
    brass.lathe(
        lamp,
        &[(0.0, 0.09), (0.015, 0.09), (0.03, 0.02), (0.3, 0.012), (0.33, 0.03), (0.34, 0.0)],
        round,
        BRASS_C,
    );
    glow.lathe(
        lamp + Vec3::Y * 0.33,
        &[(0.0, 0.15), (0.05, 0.13), (0.11, 0.08), (0.14, 0.035), (0.15, 0.0)],
        round,
        rgb(226, 38, 22),
    );
    glow.lathe(lamp + Vec3::Y * 0.33, &[(0.0, 0.0), (0.001, 0.15)], round, rgb(255, 120, 80));
    if !medium {
        return;
    }
    // Open notebooks, a rolled chart and a pencil.
    for (x, z, yaw) in [(-0.1f32, -0.06f32, 0.12f32), (-0.62, 0.02, -0.3)] {
        let c = at + vec3(x, top + 0.012, z);
        plain.cuboid(c, vec3(0.42, 0.014, 0.3), yaw, rgb(60, 30, 22), 1.0);
        let rot = Quat::from_rotation_y(yaw);
        for s in [-1.0f32, 1.0] {
            let page = c + rot * vec3(s * 0.1, 0.012, 0.0);
            plain.cuboid(page, vec3(0.19, 0.008, 0.27), yaw, PAPER, 1.0);
            // A few lines of notes and a sketch of an orbit.
            for k in 0..2 {
                let l = page + rot * vec3(0.0, 0.0045, -0.07 + k as f32 * 0.09);
                plain.cuboid(l, vec3(0.14, 0.001, 0.004), yaw, rgb(70, 70, 90), 1.0);
            }
        }
    }
    spindle(
        plain,
        at + vec3(0.2, top + 0.03, 0.22),
        vec3(1.0, 0.0, 0.12),
        &[(0.0, 0.028), (0.5, 0.028)],
        10,
        PAPER,
    );
    tube(
        plain,
        at + vec3(0.1, top + 0.008, -0.2),
        at + vec3(0.25, top + 0.008, -0.24),
        0.005,
        5,
        rgb(190, 60, 40),
    );
    // The astrolabe on its stand, and an inkwell.
    let stand = at + vec3(-0.42, top, 0.22);
    brass.lathe(
        stand,
        &[(0.0, 0.07), (0.012, 0.07), (0.025, 0.012), (0.1, 0.01)],
        round,
        BRASS_DARK,
    );
    let c = stand + Vec3::Y * 0.26;
    spindle(brass, c - Vec3::Z * 0.006, Vec3::Z, &[(0.0, 0.16), (0.012, 0.16)], round * 2, BRASS_C);
    ring(brass, c - Vec3::Z * 0.012, Vec3::Z, 0.1, 0.006, 16, BRASS_DARK);
    ring(brass, c - Vec3::Z * 0.012 + vec3(0.02, 0.03, 0.0), Vec3::Z, 0.055, 0.005, 12, BRASS_DARK);
    tube(brass, c + vec3(-0.14, -0.05, -0.016), c + vec3(0.14, 0.05, -0.016), 0.006, 4, BRASS_DARK);
    ring(brass, c + Vec3::Y * 0.185, Vec3::Z, 0.025, 0.006, 10, BRASS_C);
    plain.lathe(
        at + vec3(0.42, top, 0.2),
        &[(0.0, 0.04), (0.05, 0.04), (0.06, 0.018), (0.075, 0.02)],
        10,
        rgb(20, 24, 40),
    );
}

/// The celestial globe on its floor stand: the sphere of the fixed stars
/// in a brass meridian, inside a wooden horizon ring on turned legs.
fn celestial_globe(
    globe: &mut MeshBuilder,
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    at: Vec3,
    round: u32,
) {
    let c = at + Vec3::Y * 0.95;
    let r = 0.36;
    ball(globe, c, r, round.max(12) + 6, WHITE, (0.52, 0.52, 0.98, 0.98));
    // The horizon ring, flat and broad, on four legs joined by a stretcher.
    wood.lathe(
        c - Vec3::Y * 0.02,
        &[(0.0, r + 0.03), (0.0, r + 0.13), (0.04, r + 0.13), (0.04, r + 0.03), (0.0, r + 0.03)],
        round * 2,
        WOOD,
    );
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.78;
        let out = vec3(a.cos(), 0.0, a.sin());
        wood.lathe(
            at + out * (r + 0.08),
            &[(0.0, 0.03), (0.06, 0.04), (0.12, 0.022), (0.5, 0.03), (0.56, 0.045), (0.93, 0.03)],
            8,
            WOOD_DARK,
        );
        tube(wood, at + out * (r + 0.08) + Vec3::Y * 0.3, at + Vec3::Y * 0.3, 0.018, 6, WOOD_DARK);
    }
    wood.lathe(
        at + Vec3::Y * 0.27,
        &[(0.0, 0.07), (0.06, 0.07), (0.1, 0.02), (0.3, 0.018)],
        10,
        WOOD,
    );
    // The meridian: a brass ring through the poles, leaning with the axis.
    let axis = vec3(0.39, 0.92, 0.0);
    ring(brass, c, axis.cross(Vec3::Z), r + 0.02, 0.012, round * 2, BRASS_C);
    for s in [-1.0f32, 1.0] {
        let pole = c + axis.normalize() * s * (r + 0.02);
        spindle(
            brass,
            pole - axis.normalize() * s * 0.02,
            axis * s,
            &[(0.0, 0.02), (0.05, 0.012)],
            8,
            BRASS_C,
        );
    }
}

/// A shelf of the cabinet: the middle of its top, the way along it and
/// the way out of it.
#[derive(Clone, Copy)]
struct Shelf {
    at: Vec3,
    along: Vec3,
    n: Vec3,
}

/// A tall open cabinet of instruments against the wall facing `n`.
/// `detail`: how round things are, and whether the quality is at least
/// Medium, at least High.
fn cabinet(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    at: Vec3,
    n: Vec3,
    detail: (u32, bool, bool),
) {
    let (round, medium, detailed) = detail;
    let along = Vec3::Y.cross(n).normalize_or_zero();
    let (w, h, d) = (1.7, 2.35, 0.38);
    let size = |a: f32, up: f32, out: f32| along.abs() * a + Vec3::Y * up + n.abs() * out;
    let p = |a: f32, y: f32, out: f32| at + along * a + Vec3::Y * y + n * out;
    wood.cuboid(p(0.0, h / 2.0, 0.01), size(w, h, 0.02), 0.0, tone(WOOD_DARK, 0.7), 1.0);
    for s in [-1.0f32, 1.0] {
        wood.cuboid(p(s * (w / 2.0 - 0.025), h / 2.0, d / 2.0), size(0.05, h, d), 0.0, WOOD, 1.0);
    }
    wood.cuboid(p(0.0, h + 0.04, d / 2.0 + 0.02), size(w + 0.1, 0.08, d + 0.06), 0.0, WOOD, 1.0);
    wood.cuboid(p(0.0, 0.38, d / 2.0 + 0.02), size(w, 0.76, d + 0.04), 0.0, WOOD_DARK, 1.0);
    // The doors of the cupboard under the shelves, with brass knobs.
    for s in [-1.0f32, 1.0] {
        wood.cuboid(p(s * 0.4, 0.4, d + 0.045), size(0.72, 0.6, 0.014), 0.0, WOOD, 1.0);
        spindle(brass, p(s * 0.08, 0.42, d + 0.05), n, &[(0.0, 0.012), (0.03, 0.02)], 8, BRASS_C);
    }
    let shelves = [0.78f32, 1.2, 1.62, 2.0];
    for y in shelves {
        wood.cuboid(p(0.0, y, d / 2.0), size(w - 0.1, 0.03, d), 0.0, WOOD, 1.0);
    }
    if !medium {
        return;
    }
    let shelf = |k: usize| Shelf { at: p(0.0, shelves[k] + 0.015, d / 2.0), along, n };
    // A small brass telescope on a stand, and a pile of books.
    let s = shelf(0);
    let c = s.at + s.along * -0.45;
    brass.lathe(c, &[(0.0, 0.07), (0.01, 0.07), (0.02, 0.012), (0.2, 0.01)], round, BRASS_DARK);
    spindle(
        brass,
        c + Vec3::Y * 0.2 - s.along * 0.22 - Vec3::Y * 0.06,
        s.along * 0.95 + Vec3::Y * 0.3,
        &[(0.0, 0.018), (0.12, 0.018), (0.13, 0.026), (0.34, 0.026), (0.35, 0.034), (0.46, 0.034)],
        round,
        BRASS_C,
    );
    books(plain, s.at + s.along * 0.2, s.along, 5, 3);
    // An hourglass, a small globe and a sextant.
    let s = shelf(1);
    let c = s.at + s.along * 0.5;
    for y in [0.0f32, 0.26] {
        brass.lathe(c + Vec3::Y * y, &[(0.0, 0.06), (0.015, 0.06)], round, BRASS_C);
    }
    plain.lathe(
        c + Vec3::Y * 0.015,
        &[(0.0, 0.045), (0.07, 0.04), (0.12, 0.008), (0.17, 0.04), (0.245, 0.045)],
        round,
        rgb(170, 200, 210),
    );
    let c = s.at + s.along * -0.05;
    brass.lathe(c, &[(0.0, 0.06), (0.012, 0.06), (0.02, 0.01), (0.07, 0.01)], round, BRASS_DARK);
    ball(plain, c + Vec3::Y * 0.17, 0.1, round, rgb(60, 110, 130), (0.0, 0.0, 0.0, 0.0));
    ring(brass, c + Vec3::Y * 0.17, s.along, 0.108, 0.005, 14, BRASS_C);
    if detailed {
        let c = s.at + s.along * -0.52 + Vec3::Y * 0.02;
        let (a, b, top) = (c - s.along * 0.12, c + s.along * 0.12, c + Vec3::Y * 0.26);
        for (p, q) in [(a, top), (b, top), (a, b)] {
            tube(brass, p, q, 0.006, 4, BRASS_C);
        }
        tube(brass, top, c + s.along * 0.04, 0.005, 4, BRASS_DARK);
        spindle(
            brass,
            top - s.n * 0.02 + s.along * 0.03,
            s.along,
            &[(0.0, 0.012), (0.1, 0.012)],
            6,
            BRASS_DARK,
        );
    }
    // Books, and a box of eyepieces.
    let s = shelf(2);
    books(plain, s.at - s.along * 0.7, s.along, 7, 11);
    plain.cuboid(
        s.at + s.along * 0.45 + Vec3::Y * 0.06,
        size(0.34, 0.12, 0.24),
        0.0,
        rgb(70, 40, 26),
        1.0,
    );
    if detailed {
        for k in 0..3 {
            let c = s.at + s.along * (0.34 + k as f32 * 0.1) + Vec3::Y * 0.12;
            brass.lathe(
                c,
                &[(0.0, 0.028), (0.05, 0.028), (0.06, 0.018), (0.08, 0.018)],
                8,
                BRASS_C,
            );
        }
    }
    // An armillary sphere and rolled charts on the top shelf.
    let s = shelf(3);
    let c = s.at + s.along * 0.42;
    brass.lathe(c, &[(0.0, 0.06), (0.012, 0.06), (0.02, 0.01), (0.06, 0.01)], round, BRASS_DARK);
    let c = c + Vec3::Y * 0.19;
    for axis in [Vec3::Y, Vec3::X, vec3(0.5, 0.6, 0.6), Vec3::Z] {
        ring(brass, c, axis, 0.125, 0.005, 14, BRASS_C);
    }
    ball(plain, c, 0.025, 8, rgb(70, 120, 190), (0.0, 0.0, 0.0, 0.0));
    for k in 0..4 {
        let c = s.at - s.along * (0.62 - k as f32 * 0.07)
            + Vec3::Y * (0.03 + (k % 2) as f32 * 0.05)
            - s.n * 0.05;
        spindle(
            plain,
            c,
            s.along + s.n * 0.5,
            &[(0.0, 0.028), (0.44, 0.028)],
            8,
            tone(PAPER, 0.9 + k as f32 * 0.03),
        );
    }
}

/// A row of books standing on a shelf from `at` along `along`.
fn books(mb: &mut MeshBuilder, at: Vec3, along: Vec3, count: usize, seed: i32) {
    let colors = [
        rgb(110, 34, 30),
        rgb(30, 50, 96),
        rgb(36, 80, 56),
        rgb(150, 112, 60),
        rgb(70, 40, 30),
        rgb(40, 40, 52),
    ];
    let mut x = 0.0;
    for k in 0..count {
        let r = hash(k as i32, seed, 71);
        let (w, h) = (0.035 + r * 0.03, 0.2 + hash(k as i32, seed, 73) * 0.1);
        let size = along.abs() * w + Vec3::Y * h + along.cross(Vec3::Y).abs() * 0.2;
        let c = colors[(r * 97.0) as usize % colors.len()];
        mb.cuboid(at + along * (x + w / 2.0) + Vec3::Y * h / 2.0, size, 0.0, c, 1.0);
        x += w + 0.003;
    }
}

/// The low cabinet along the wall behind the table: drawers with brass
/// pulls, an armillary sphere, a sextant case and books on its top.
fn sideboard(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    at: Vec3,
    round: u32,
    medium: bool,
) {
    let (w, h, d) = (3.3, 0.92, 0.5);
    wood.cuboid(at + Vec3::Y * (h / 2.0 + 0.03), vec3(w, h - 0.06, d), 0.0, WOOD_DARK, 1.0);
    wood.cuboid(
        at + Vec3::Y * 0.03,
        vec3(w + 0.04, 0.06, d + 0.04),
        0.0,
        tone(WOOD_DARK, 0.7),
        1.0,
    );
    wood.cuboid(at + Vec3::Y * (h + 0.015), vec3(w + 0.08, 0.04, d + 0.06), 0.0, WOOD, 1.0);
    // Wide shallow drawers for charts, three high and four across.
    for col in 0..4 {
        for row in 0..3 {
            let c = at
                + vec3(
                    -w / 2.0 + (col as f32 + 0.5) * w / 4.0,
                    0.2 + row as f32 * 0.27,
                    d / 2.0 + 0.004,
                );
            wood.cuboid(c, vec3(w / 4.0 - 0.05, 0.22, 0.016), 0.0, WOOD, 1.0);
            if medium {
                brass.cuboid(c + Vec3::Z * 0.016, vec3(0.16, 0.02, 0.02), 0.0, BRASS_C, 1.0);
            }
        }
    }
    let top = at + Vec3::Y * (h + 0.035);
    // The armillary sphere: rings for the equator, the tropics, the
    // ecliptic and the colures round a little earth.
    let c = top + vec3(-1.0, 0.0, 0.0);
    brass.lathe(
        c,
        &[(0.0, 0.14), (0.02, 0.14), (0.05, 0.03), (0.22, 0.022), (0.25, 0.04), (0.27, 0.0)],
        round,
        BRASS_DARK,
    );
    let c = c + Vec3::Y * 0.56;
    let axis = vec3(0.39, 0.92, 0.0).normalize();
    let segs = round.max(12);
    ring(brass, c, Vec3::Z, 0.3, 0.01, segs, BRASS_C);
    ring(brass, c, axis, 0.29, 0.008, segs, BRASS_C);
    if medium {
        ring(brass, c, axis.cross(Vec3::Z), 0.29, 0.008, segs, BRASS_C);
        ring(brass, c, vec3(-0.02, 0.92, 0.39), 0.285, 0.012, segs, BRASS_DARK);
        for s in [-1.0f32, 1.0] {
            ring(brass, c + axis * s * 0.12, axis, 0.262, 0.006, segs, BRASS_C);
        }
    }
    tube(brass, c - axis * 0.3, c + axis * 0.3, 0.005, 4, BRASS_DARK);
    ball(plain, c, 0.05, round, rgb(60, 110, 150), (0.0, 0.0, 0.0, 0.0));
    if !medium {
        return;
    }
    // Books lying flat, a sextant's case and a brass-bound spyglass.
    for (k, c) in [rgb(110, 34, 30), rgb(30, 50, 96), rgb(150, 112, 60)].iter().enumerate() {
        let y = 0.025 + k as f32 * 0.05;
        plain.cuboid(
            top + vec3(0.25, y, 0.0),
            vec3(0.3 - k as f32 * 0.03, 0.05, 0.22),
            0.15 * k as f32,
            *c,
            1.0,
        );
    }
    plain.cuboid(top + vec3(1.2, 0.07, -0.02), vec3(0.4, 0.14, 0.32), -0.1, rgb(64, 36, 24), 1.0);
    brass.cuboid(top + vec3(1.2, 0.09, 0.143), vec3(0.06, 0.05, 0.012), -0.1, BRASS_C, 1.0);
    spindle(
        brass,
        top + vec3(0.6, 0.035, 0.1),
        vec3(1.0, 0.0, 0.25),
        &[(0.0, 0.02), (0.1, 0.02), (0.105, 0.027), (0.26, 0.027), (0.265, 0.034), (0.4, 0.034)],
        round,
        BRASS_C,
    );
}

/// The spiral stair in the corner: iron treads round a post, a brass
/// hand rail, up to the hatch of the gallery.
fn spiral_stair(
    iron: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    at: Vec3,
    detailed: bool,
    medium: bool,
) {
    let steps = 15;
    tube(iron, at, at + Vec3::Y * (HEIGHT + 0.5), 0.06, 10, IRON);
    let turn = |k: f32| 2.4 + k * 0.42;
    let mut rail = Vec::new();
    for k in 0..steps {
        let a = turn(k as f32);
        let y = (k + 1) as f32 * HEIGHT / steps as f32;
        let out = vec3(a.cos(), 0.0, a.sin());
        iron.cuboid(
            at + out * 0.44 + Vec3::Y * (y - 0.02),
            vec3(0.76, 0.035, 0.27),
            -a,
            tone(IRON, 1.6),
            1.0,
        );
        let post = at + out * 0.8 + Vec3::Y * y;
        if medium {
            tube(iron, post, post + Vec3::Y * 0.9, 0.01, 4, IRON);
        }
        rail.push(post + Vec3::Y * 0.9);
    }
    for w in rail.windows(2) {
        tube(brass, w[0], w[1], 0.018, if detailed { 6 } else { 4 }, BRASS_C);
    }
}

/// The long-case clock: a hood with a dial and a glazed trunk in which
/// the pendulum hangs. `at`: its middle on the floor; it faces -X.
fn clock(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    plain: &mut MeshBuilder,
    at: Vec3,
    round: u32,
) {
    let front = -0.17;
    wood.cuboid(at + Vec3::Y * 0.22, vec3(0.34, 0.44, 0.56), 0.0, WOOD_DARK, 1.0);
    wood.cuboid(at + Vec3::Y * 1.05, vec3(0.28, 1.25, 0.42), 0.0, WOOD, 1.0);
    wood.cuboid(at + Vec3::Y * 1.95, vec3(0.34, 0.56, 0.56), 0.0, WOOD_DARK, 1.0);
    wood.cuboid(at + Vec3::Y * 2.26, vec3(0.38, 0.06, 0.62), 0.0, WOOD, 1.0);
    for s in [-1.0f32, 1.0] {
        wood.lathe(
            at + vec3(0.0, 2.29, s * 0.24),
            &[(0.0, 0.03), (0.05, 0.04), (0.1, 0.0)],
            8,
            WOOD,
        );
    }
    // The glass of the trunk: dark inside, the pendulum and the weights.
    let x = at.x + front + 0.028;
    plain.cuboid(vec3(x, 1.05, at.z), vec3(0.004, 1.02, 0.26), 0.0, rgb(14, 12, 12), 1.0);
    let x = x - 0.012;
    tube(brass, vec3(x, 1.52, at.z), vec3(x, 0.78, at.z + 0.05), 0.006, 4, BRASS_DARK);
    disc_facing(brass, vec3(x - 0.004, 0.76, at.z + 0.05), -Vec3::X, 0.075, round, BRASS_C);
    for (z, y) in [(-0.08f32, 1.1f32), (0.09, 1.28)] {
        tube(brass, vec3(x, y, at.z + z), vec3(x, y + 0.18, at.z + z), 0.022, 8, BRASS_C);
    }
    // The dial: enamel in a brass ring, twelve marks and two hands.
    let c = vec3(at.x + front - 0.004, 1.95, at.z);
    disc_facing(plain, c, -Vec3::X, 0.19, round * 2, rgb(232, 224, 200));
    ring(brass, c, Vec3::X, 0.195, 0.012, round.max(12), BRASS_C);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = vec3(0.0, a.cos(), a.sin());
        tube(
            plain,
            c - Vec3::X * 0.003 + d * 0.14,
            c - Vec3::X * 0.003 + d * 0.17,
            0.006,
            4,
            rgb(24, 22, 26),
        );
    }
    let hand = |a: f32, len: f32| c - Vec3::X * 0.006 + vec3(0.0, a.cos(), a.sin()) * len;
    tube(plain, c - Vec3::X * 0.006, hand(0.9, 0.1), 0.007, 4, rgb(20, 20, 26));
    tube(plain, c - Vec3::X * 0.006, hand(-1.9, 0.15), 0.005, 4, rgb(20, 20, 26));
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three opal globes under a long brass ring, an
/// armillary sphere above them, hung on chains from the arches of the slit.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality != Quality::Low { 24 } else { 14 };
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let ring_y = LAMP_Y + 0.3;
    let (rx, rz) = (reach + 0.3, 0.2);
    let oval = |k: u32, n: u32| {
        let a = k as f32 / n as f32 * TAU;
        vec3(a.cos() * rx, ring_y, a.sin() * rz)
    };
    let n = if quality != Quality::Low { 28 } else { 20 };
    for k in 0..n {
        tube(&mut brass, oval(k, n), oval(k + 1, n), 0.016, 5, BRASS_C);
    }
    for x in lamp_xs(reach) {
        // A globe in a brass cup, on a stem from a bar across the ring.
        let c = vec3(x, LAMP_Y + 0.105, 0.0);
        ball(&mut glow, c, 0.105, segs, rgb(255, 240, 212), (0.0, 0.0, 0.0, 0.0));
        brass.lathe(
            c + Vec3::Y * 0.06,
            &[(0.0, 0.092), (0.03, 0.075), (0.05, 0.03), (0.135, 0.012)],
            segs,
            BRASS_C,
        );
        let k = (1.0 - (x / rx).powi(2)).max(0.0).sqrt() * rz;
        tube(&mut brass, vec3(x, ring_y, -k), vec3(x, ring_y, k), 0.01, 6, BRASS_C);
        ring(&mut brass, c - Vec3::Y * 0.02, Vec3::Y, 0.103, 0.006, 16, BRASS_C);
    }
    // The armillary sphere over the middle.
    let c = vec3(0.0, ring_y + 0.3, 0.0);
    tube(&mut brass, vec3(0.0, ring_y, 0.0), c + Vec3::Y * 0.2, 0.008, 6, BRASS_C);
    if quality >= Quality::Medium {
        for axis in [Vec3::Y, Vec3::Z, vec3(0.4, 0.9, 0.2), Vec3::X] {
            ring(&mut brass, c, axis, 0.17, 0.007, 16, BRASS_C);
        }
        ball(&mut brass, c, 0.035, 10, BRASS_DARK, (0.0, 0.0, 0.0, 0.0));
    }
    // Four chains up to the arches each side of the slit.
    let b = (SLIT / HZ).asin() * 1.16;
    for sx in [-1.0f32, 1.0] {
        let from = vec3(sx * rx, ring_y, 0.0);
        tube(&mut brass, from, c + Vec3::Y * 0.2, 0.006, 5, BRASS_C);
        for sz in [-1.0f32, 1.0] {
            let cos = (sx * rx * 0.75 / (HX * b.cos())).clamp(-1.0, 1.0);
            let to = dome_at(cos.acos(), sz * b, 0.975);
            tube(&mut brass, c + Vec3::Y * 0.2, to, 0.005, 4, BRASS_DARK);
        }
    }
    kit.add(brass, None, Surface::lit(1.2, 70.0, 0.2, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// A canvas the charts are drawn on, in 0..1 coordinates.
struct Canvas {
    n: usize,
    px: Vec<[f32; 3]>,
}

impl Canvas {
    fn new(n: usize) -> Canvas {
        Canvas { n, px: vec![[0.0; 3]; n * n] }
    }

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

    fn dot(&mut self, c: Vec2, r: f32, color: [f32; 3], alpha: f32) {
        self.line(c, c, 2.0 * r, color, alpha);
    }

    /// An ellipse drawn as a line, turned by `turn`.
    fn ellipse(
        &mut self,
        c: Vec2,
        (rx, ry): (f32, f32),
        turn: f32,
        w: f32,
        color: [f32; 3],
        a: f32,
    ) {
        let at = |k: u32| {
            let t = k as f32 / 48.0 * TAU;
            c + Vec2::from_angle(turn).rotate(vec2(t.cos() * rx, t.sin() * ry))
        };
        for k in 0..48 {
            self.line(at(k), at(k + 1), w, color, a);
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

/// Stars joined into invented constellations, drawn inside `r`; `inside`
/// says whether a point (0..1 across `r`) may hold a star.
fn constellations(
    c: &mut Canvas,
    r: Part,
    seed: u32,
    (star, line): ([f32; 3], [f32; 3]),
    inside: impl Fn(Vec2) -> bool,
) {
    let at = |p: Vec2| vec2(r.0 + (r.2 - r.0) * p.x, r.1 + (r.3 - r.1) * p.y);
    let scale = r.2 - r.0;
    // The faint stars of the field.
    for k in 0..260 {
        let p = vec2(hash(k, 1, seed), hash(k, 2, seed));
        if inside(p) {
            let size = 0.0022 + 0.004 * hash(k, 3, seed).powi(3);
            c.dot(at(p), size * scale, star, 0.85);
        }
    }
    // The figures: a few bright stars each, joined in a chain with a fork.
    for k in 0..15 {
        let mut p = vec2(0.12 + 0.76 * hash(k, 11, seed), 0.12 + 0.76 * hash(k, 12, seed));
        let mut dir = hash(k, 13, seed) * TAU;
        let count = 4 + (hash(k, 14, seed) * 4.0) as i32;
        let mut prev: Option<Vec2> = None;
        let mut fork = p;
        for j in 0..count {
            if !inside(p) {
                break;
            }
            if let Some(q) = prev {
                c.line(at(q), at(p), 0.0028 * scale, line, 0.8);
            }
            if j == 1 {
                fork = p;
            }
            c.dot(at(p), (0.006 + 0.006 * hash(k * 9 + j, 15, seed)) * scale, star, 1.0);
            prev = Some(p);
            dir += (hash(k * 9 + j, 16, seed) - 0.5) * 2.2;
            p += Vec2::from_angle(dir) * (0.05 + 0.06 * hash(k * 9 + j, 17, seed));
        }
        let twig = fork + Vec2::from_angle(dir + 1.9) * 0.06;
        if count > 5 && inside(twig) && inside(fork) {
            c.line(at(fork), at(twig), 0.0028 * scale, line, 0.8);
            c.dot(at(twig), 0.006 * scale, star, 1.0);
        }
    }
}

/// The atlas of charts: the planisphere, the map of the moon, the
/// chalkboard of orbits and a star chart on parchment.
fn charts() -> Pixels {
    let mut c = Canvas::new(detailed(512) as usize);
    let gold = [0.86, 0.7, 0.36];
    let cream = [0.88, 0.83, 0.68];
    let ink = [0.16, 0.14, 0.2];

    // The planisphere: a blue disc of stars on cream paper, ruled in gold.
    c.fill(PLANISPHERE, |u, v| {
        let d = vec2(u - 0.5, v - 0.5).length();
        let grain = fbm(u * 24.0, v * 24.0, 24, 401, 3);
        if d < 0.445 {
            let deep = [0.04, 0.07, 0.19];
            mix(deep, [0.08, 0.14, 0.32], grain * 0.9 + (0.445 - d) * 0.6)
        } else {
            mix(cream, [0.7, 0.62, 0.46], grain * 0.5 + smooth(0.5, 0.72, d))
        }
    });
    let mid = vec2(0.25, 0.25);
    for (r, w) in [(0.2225, 0.004), (0.21, 0.0012), (0.15, 0.001), (0.095, 0.001), (0.045, 0.001)] {
        c.ellipse(mid, (r, r), 0.0, w, gold, 0.9);
    }
    c.ellipse(mid + vec2(0.03, 0.018), (0.15, 0.15), 0.0, 0.0016, [0.8, 0.4, 0.3], 0.8);
    for k in 0..24 {
        let d = Vec2::from_angle(k as f32 / 24.0 * TAU);
        let from = if k % 2 == 0 { 0.045 } else { 0.15 };
        c.line(mid + d * from, mid + d * 0.21, 0.001, gold, 0.55);
    }
    for k in 0..72 {
        let d = Vec2::from_angle(k as f32 / 72.0 * TAU);
        let len = if k % 6 == 0 { 0.0125 } else { 0.006 };
        c.line(mid + d * (0.2225 - len), mid + d * 0.2225, 0.0014, gold, 0.9);
    }
    constellations(&mut c, PLANISPHERE, 409, ([0.98, 0.95, 0.82], gold), |p| {
        (p - vec2(0.5, 0.5)).length() < 0.41
    });
    // Signs of invented shapes round the rim.
    for k in 0..12 {
        let a = (k as f32 + 0.5) / 12.0 * TAU;
        let at = mid + Vec2::from_angle(a) * 0.236;
        for j in 0..3 {
            let t = a + hash(k, j, 431) * 3.0;
            let d = Vec2::from_angle(t) * 0.006;
            c.line(at - d, at + d, 0.0016, ink, 0.85);
        }
    }

    // The moon: a grey disc with seas and craters, on dark paper.
    c.fill(MOON, |u, v| {
        let p = vec2(u - 0.5, v - 0.5);
        let d = p.length();
        let grain = fbm(u * 20.0, v * 20.0, 20, 433, 3);
        if d > 0.43 {
            return mix([0.05, 0.06, 0.1], [0.09, 0.1, 0.16], grain);
        }
        let sea = fbm(u * 3.2 + 3.0, v * 3.2, 16, 439, 4);
        let rough = fbm(u * 14.0, v * 14.0, 28, 443, 4);
        let land = mix([0.62, 0.61, 0.57], [0.86, 0.85, 0.8], rough);
        let col = mix(land, [0.3, 0.31, 0.33], smooth(0.5, 0.6, sea) * 0.85);
        // The limb darkens; the terminator falls off to one side.
        let limb = 1.0 - smooth(0.3, 0.43, d) * 0.45;
        let shade = 0.72 + 0.28 * smooth(-0.45, 0.2, -p.x * 0.8 - p.y * 0.4);
        [col[0] * limb * shade, col[1] * limb * shade, col[2] * limb * shade]
    });
    let mid = vec2(0.75, 0.25);
    for k in 0..70 {
        let p = vec2(hash(k, 1, 449) - 0.5, hash(k, 2, 449) - 0.5) * 0.4;
        let r = 0.003 + 0.014 * hash(k, 3, 449).powi(3);
        if p.length() + r > 0.205 {
            continue;
        }
        let at = mid + p;
        c.dot(at, r, [0.52, 0.52, 0.5], 0.5);
        c.ellipse(at + vec2(r, r) * 0.12, (r, r), 0.0, r * 0.3, [0.2, 0.2, 0.22], 0.7);
        c.ellipse(at - vec2(r, r) * 0.12, (r, r), 0.0, r * 0.25, [0.96, 0.95, 0.9], 0.8);
    }
    // Rays from two young craters, and the frame of the sheet.
    for (k, at) in [mid + vec2(0.05, 0.12), mid + vec2(-0.09, -0.04)].iter().enumerate() {
        for j in 0..11 {
            let d = Vec2::from_angle(j as f32 * 0.571 + k as f32);
            let len = 0.02 + 0.03 * hash(j, k as i32, 457);
            c.line(*at + d * 0.006, *at + d * len, 0.0016, [0.95, 0.94, 0.9], 0.35);
        }
    }
    c.ellipse(mid, (0.215, 0.215), 0.0, 0.0014, gold, 0.9);
    for (a, b) in [(vec2(0.535, 0.25), vec2(0.965, 0.25)), (vec2(0.75, 0.035), vec2(0.75, 0.465))] {
        c.line(a, b, 0.0008, gold, 0.45);
    }

    // The chalkboard: orbits round a sun, a comet's path, a triangle of
    // sight lines and rows of invented figures.
    c.fill(SLATE, |u, v| {
        let cloud = fbm(u * 5.0, v * 5.0, 5, 461, 4);
        let wipe = fbm(u * 2.0 + v * 6.0, v * 1.5, 8, 463, 3);
        mix([0.07, 0.11, 0.1], [0.17, 0.22, 0.2], cloud * 0.6 + wipe * 0.35)
    });
    let chalk = [0.92, 0.92, 0.86];
    let sun = vec2(0.17, 0.72);
    c.dot(sun, 0.009, [0.98, 0.86, 0.5], 1.0);
    for k in 0..8 {
        let d = Vec2::from_angle(k as f32 / 8.0 * TAU);
        c.line(sun + d * 0.013, sun + d * 0.02, 0.0016, [0.98, 0.86, 0.5], 0.9);
    }
    for (k, r) in [0.04f32, 0.065, 0.095, 0.13].iter().enumerate() {
        let centre = sun + vec2(r * 0.12, 0.0);
        c.ellipse(centre, (*r, r * 0.62), -0.18, 0.0018, chalk, 0.8);
        let a = 0.8 + k as f32 * 1.7;
        let p = centre + Vec2::from_angle(-0.18).rotate(vec2(a.cos() * r, a.sin() * r * 0.62));
        c.dot(p, 0.0055, [0.6, 0.8, 0.95], 1.0);
    }
    // The comet: a long ellipse with a tail away from the sun.
    c.ellipse(sun + vec2(0.11, -0.03), (0.2, 0.05), -0.42, 0.0014, [0.95, 0.78, 0.5], 0.7);
    let comet = vec2(0.4, 0.585);
    c.dot(comet, 0.005, chalk, 1.0);
    for k in -1..=1 {
        let d = (comet - sun).normalize().rotate(Vec2::from_angle(k as f32 * 0.12));
        c.line(comet, comet + d * 0.05, 0.0014, chalk, 0.6);
    }
    // The triangle of sight lines with an arc for its angle.
    let (a, b, top) = (vec2(0.3, 0.93), vec2(0.46, 0.93), vec2(0.4, 0.78));
    for (p, q) in [(a, b), (a, top), (b, top)] {
        c.line(p, q, 0.0016, chalk, 0.85);
    }
    for k in 0..6 {
        let t = |k: i32| a + Vec2::from_angle(-(k as f32) * 0.165) * 0.035;
        c.line(t(k), t(k + 1), 0.0014, [0.95, 0.78, 0.5], 0.8);
    }
    // Rows of figures: little strokes, loops and bars of no alphabet.
    for row in 0..5 {
        let y = 0.545 + row as f32 * 0.03;
        let count = 6 + (hash(row, 0, 467) * 6.0) as i32;
        for k in 0..count {
            let x = 0.045 + k as f32 * 0.019 + if row > 2 { 0.0 } else { 0.21 };
            if row <= 2 && k > 8 {
                continue;
            }
            let at = vec2(x, y);
            match (hash(row, k, 471) * 4.0) as i32 {
                0 => c.ellipse(at, (0.005, 0.007), 0.0, 0.0013, chalk, 0.8),
                1 => {
                    c.line(at - vec2(0.004, 0.007), at + vec2(0.004, 0.007), 0.0014, chalk, 0.8);
                    c.line(at - vec2(0.005, 0.0), at + vec2(0.005, 0.0), 0.0014, chalk, 0.8);
                }
                2 => {
                    c.line(at - vec2(0.0, 0.008), at + vec2(0.0, 0.008), 0.0014, chalk, 0.8);
                    c.line(at + vec2(0.0, 0.008), at + vec2(0.006, 0.004), 0.0014, chalk, 0.8);
                }
                _ => {
                    c.line(at - vec2(0.005, -0.006), at + vec2(0.0, -0.007), 0.0014, chalk, 0.8);
                    c.line(at + vec2(0.0, -0.007), at + vec2(0.005, 0.006), 0.0014, chalk, 0.8);
                }
            }
        }
    }
    c.line(vec2(0.04, 0.695), vec2(0.0401, 0.5351), 0.0012, chalk, 0.0);

    // The star chart: brown ink on parchment, ruled with a curved grid.
    c.fill(CHART, |u, v| {
        let grain = fbm(u * 6.0, v * 6.0, 6, 479, 4);
        let fox = fbm(u * 18.0, v * 18.0, 18, 487, 3);
        let edge = (u.min(1.0 - u).min(v).min(1.0 - v) * 9.0).min(1.0);
        let c =
            mix([0.9, 0.82, 0.62], [0.74, 0.62, 0.42], grain * 0.7 + smooth(0.6, 0.8, fox) * 0.3);
        mix([0.5, 0.38, 0.22], c, 0.55 + 0.45 * edge)
    });
    let sepia = [0.32, 0.2, 0.12];
    let at = |x: f32, y: f32| vec2(0.5 + x * 0.5, 0.5 + y * 0.5);
    for k in 1..8 {
        // Meridians that bow outwards, and parallels that sag.
        let x = k as f32 / 8.0;
        let mut prev = at(x, 0.06);
        for j in 1..=16 {
            let y = 0.06 + 0.88 * j as f32 / 16.0;
            let p = at(x + (x - 0.5) * 0.16 * (1.0 - (2.0 * y - 1.0).powi(2)), y);
            c.line(prev, p, 0.0009, sepia, 0.4);
            prev = p;
        }
        let mut prev = at(0.05, x);
        for j in 1..=16 {
            let u = 0.05 + 0.9 * j as f32 / 16.0;
            let p = at(u, x + 0.03 * (1.0 - (2.0 * u - 1.0).powi(2)));
            c.line(prev, p, 0.0009, sepia, 0.4);
            prev = p;
        }
    }
    for (a, b) in [
        ((0.05, 0.06), (0.95, 0.06)),
        ((0.95, 0.06), (0.95, 0.94)),
        ((0.95, 0.94), (0.05, 0.94)),
        ((0.05, 0.94), (0.05, 0.06)),
    ] {
        c.line(at(a.0, a.1), at(b.0, b.1), 0.002, sepia, 0.9);
    }
    constellations(&mut c, CHART, 491, ([0.2, 0.12, 0.08], [0.6, 0.2, 0.12]), |p| {
        p.x > 0.08 && p.x < 0.92 && p.y > 0.1 && p.y < 0.9
    });
    c.pixels()
}

/// The night sky through the slit: the Milky Way along the picture, dust
/// lanes, a nebula, crowds of stars and one bright planet.
fn night_sky() -> Pixels {
    image_wh(1024, 512, |u, v| {
        // The band of the galaxy wanders a little about the middle line.
        let mid = 0.5 + 0.05 * (u * 5.0).sin() + 0.02 * (u * 13.0 + 1.0).sin();
        let d = (v - mid) / 0.1;
        let band = (-d * d).exp();
        let cloud = fbm(u * 10.0, v * 5.0, 64, 503, 5);
        let dust = fbm(u * 16.0 + 7.0, v * 9.0, 64, 509, 4);
        let glow = band * (0.35 + 0.9 * cloud) * (1.0 - 0.6 * smooth(0.5, 0.68, dust) * band);
        let mut c =
            mix([0.012, 0.018, 0.045], [0.03, 0.05, 0.11], fbm(u * 4.0, v * 2.0, 32, 521, 3));
        let core = mix([0.34, 0.4, 0.62], [0.78, 0.66, 0.5], smooth(0.3, 0.9, cloud * band));
        for k in 0..3 {
            c[k] += core[k] * glow * 1.05;
        }
        // The nebula: rose and teal in the dark beside the band.
        let n = vec2((u - 0.3) * 2.0, v - 0.36);
        let neb = (-n.length_squared() / 0.012).exp() * fbm(u * 22.0, v * 11.0, 64, 523, 4) * 1.6;
        c = [c[0] + 0.7 * neb, c[1] + 0.22 * neb, c[2] + 0.42 * neb];
        let n = vec2((u - 0.33) * 2.0, v - 0.33);
        let neb = (-n.length_squared() / 0.006).exp() * fbm(u * 30.0, v * 15.0, 64, 541, 3);
        c = [c[0] + 0.1 * neb, c[1] + 0.5 * neb, c[2] + 0.55 * neb];
        // Stars: one in some cells of three grids, small ones crowding
        // the band.
        for (cells, seed, chance, size) in
            [(300.0f32, 547u32, 0.1f32, 0.5f32), (120.0, 557, 0.12, 0.8), (36.0, 563, 0.2, 1.5)]
        {
            let (x, y) = (u * cells * 2.0, v * cells);
            let (ix, iy) = (x.floor() as i32, y.floor() as i32);
            let r = hash(ix, iy, seed);
            let more = if cells > 200.0 { band * 0.35 } else { 0.0 };
            if r < chance + more {
                let p =
                    vec2(0.3 + 0.4 * hash(ix, iy, seed + 1), 0.3 + 0.4 * hash(ix, iy, seed + 2));
                let dist = (vec2(x.fract(), y.fract()) - p).length() * 1024.0 / (cells * 2.0);
                let bright = 0.35 + 0.65 * hash(ix, iy, seed + 3).powi(2);
                let k = (1.0 - dist / size).clamp(0.0, 1.0).powf(1.5) * bright;
                let hue = hash(ix, iy, seed + 4);
                let col = mix([1.0, 0.8, 0.62], [0.72, 0.84, 1.0], hue);
                c = [c[0] + col[0] * k, c[1] + col[1] * k, c[2] + col[2] * k];
            }
        }
        // The planet: a steady warm disc with a wide soft glow.
        let p = vec2((u - 0.6) * 2.0, v - 0.4);
        let dist = p.length() * 512.0;
        let k = (1.0 - dist / 3.2).clamp(0.0, 1.0) + 0.5 * (-dist * dist / 60.0).exp();
        c = [c[0] + 1.0 * k, c[1] + 0.9 * k, c[2] + 0.7 * k];
        to8(c)
    })
}

/// A panel of the walls from the frieze down to the skirting: night blue
/// paint in raised frames, inlaid brass lines, a brass dado, gold stars.
fn panelling() -> Pixels {
    image_wh(256, 512, |u, v| {
        let y = (1.0 - v) * HEIGHT;
        let paint = fbm(u * 8.0, v * 16.0, 8, 571, 3);
        let brush = noise(u * 4.0, v * 220.0, 4, 577);
        let blue = mix([0.065, 0.11, 0.24], [0.1, 0.16, 0.32], paint * 0.7 + brush * 0.3);
        let brass = |t: f32| mix([0.5, 0.36, 0.14], [0.95, 0.78, 0.4], t);
        // A raised panel between `lo` and `hi`: a bevel lit from above and
        // a brass line inlaid inside it.
        let panel = |lo: f32, hi: f32, base: [f32; 3]| -> [f32; 3] {
            let x = u.min(1.0 - u) * 1.08;
            let edge = x.min(y - lo).min(hi - y);
            if edge < 0.0 {
                return mix(base, [0.0; 3], 0.25);
            }
            if edge < 0.012 {
                // The groove round the panel.
                return mix(base, [0.0; 3], 0.6);
            }
            if edge < 0.04 {
                let top = hi - y < 0.04 || u < 0.5 && x < 0.04;
                return mix(base, if top { [0.3, 0.4, 0.6] } else { [0.0; 3] }, 0.3);
            }
            if (edge - 0.085).abs() < 0.005 {
                return brass(0.55 + 0.3 * noise(u * 60.0, v * 120.0, 60, 587));
            }
            base
        };
        let stile = u.min(1.0 - u) * 1.08 < 0.07;
        let c = if y < 0.13 {
            // The skirting, with a bead along its top.
            let t = smooth(0.105, 0.13, y);
            mix([0.03, 0.045, 0.1], [0.14, 0.2, 0.36], t * (1.0 - smooth(0.12, 0.13, y)) * 2.0)
        } else if y < 1.0 {
            if stile || y < 0.2 || y > 0.94 {
                mix(blue, [0.0; 3], 0.25)
            } else {
                panel(0.2, 0.94, mix(blue, [0.0; 3], 0.12))
            }
        } else if y < 1.07 {
            // The dado: a brass strip with a bright line along it.
            let t = 1.0 - ((y - 1.035) / 0.035).abs();
            brass(0.25 + 0.7 * t.powi(2) + 0.1 * noise(u * 40.0, 0.0, 40, 593))
        } else if y < 2.78 {
            if stile || y < 1.16 || y > 2.72 {
                mix(blue, [0.0; 3], 0.25)
            } else {
                panel(1.16, 2.72, blue)
            }
        } else if y < 2.82 || y > 3.12 && y < 3.15 {
            brass(0.6)
        } else {
            // The frieze: gold stars of eight points on a darker blue.
            let base = mix(blue, [0.01, 0.02, 0.06], 0.45);
            let p = vec2((u * 2.0).fract() - 0.5, (y - 2.97) / 0.5);
            let (r, a) = (p.length(), p.y.atan2(p.x));
            let big = (u * 2.0).floor() as i32 == 0;
            let reach =
                if big { 0.2 } else { 0.11 } * (0.42 + 0.58 * (a * 4.0).cos().abs().powi(3));
            if r < reach { brass(0.5 + 0.5 * (1.0 - r / reach)) } else { base }
        };
        to8(c)
    })
}

/// The floor: walnut laid in herringbone, four blocks to a tile each way.
fn herringbone() -> Pixels {
    image(512, |u, v| {
        const N: i32 = 4;
        let (x, y) = (u * 2.0 * N as f32, v * 2.0 * N as f32);
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let k = (ix - iy).rem_euclid(2 * N);
        // The block this cell belongs to, and where the point lies in it:
        // `across` its width (0..1) and `along` its length (0..N).
        let (id, across, along) = if k < N {
            ((ix - k, iy), y.fract(), k as f32 + x.fract())
        } else {
            ((ix, iy + (k - N)), x.fract(), (2 * N - 1 - k) as f32 + (1.0 - y.fract()))
        };
        let id = (id.0.rem_euclid(2 * N), id.1.rem_euclid(2 * N));
        let lay = if k < N { 0 } else { 1 };
        let tone = hash(id.0, id.1 * 2 + lay, 601);
        let (gu, gv) = if lay == 0 { (x, y) } else { (y, x) };
        let grain = noise(gu * 3.0 + tone * 9.0, gv * 40.0, 40 * 2 * N, 607) * 0.6
            + noise(gu * 1.5, gv * 14.0 + tone * 5.0, 14 * 2 * N, 613) * 0.4;
        let figure = fbm(gu * 1.2 + tone * 3.0, gv * 5.0, 5 * 2 * N, 617, 3);
        let mut c = mix([0.5, 0.31, 0.17], [0.24, 0.13, 0.07], grain * 0.55 + figure * 0.35);
        let k = 0.8 + 0.4 * tone;
        c = [c[0] * k, c[1] * k, c[2] * k];
        // The joints: a fine dark line round every block.
        let gap = across.min(1.0 - across).min(along.min(N as f32 - along));
        let joint = 1.0 - smooth(0.0, 0.045, gap);
        to8(mix(c, [0.06, 0.035, 0.02], joint * 0.85))
    })
}

/// The dome's plates: painted iron, seamed and riveted, streaked with age.
fn plates() -> Pixels {
    image(256, |u, v| {
        let stain = fbm(u * 3.0, v * 6.0, 3, 631, 4);
        let streak = noise(u * 40.0, v * 3.0, 40, 641);
        let mut c = mix([0.8, 0.8, 0.76], [0.58, 0.63, 0.6], stain * 0.7 + streak * 0.2);
        // Seams along the tile's edges, with a lit lap and a dark gap.
        let e = u.min(1.0 - u).min(v).min(1.0 - v);
        if e < 0.012 {
            c = mix(c, [0.1, 0.11, 0.13], 0.8);
        } else if e < 0.03 {
            c = mix(c, [1.0, 1.0, 0.98], 0.25);
        }
        // Rivets along the seams.
        let (ru, rv) = ((u * 8.0).fract() - 0.5, (v * 8.0).fract() - 0.5);
        let near_u = u.min(1.0 - u) < 0.125 && (u.min(1.0 - u) - 0.0625).abs() < 0.03;
        let near_v = v.min(1.0 - v) < 0.125 && (v.min(1.0 - v) - 0.0625).abs() < 0.03;
        if near_u || near_v {
            let d = vec2(ru, rv).length();
            if d < 0.17 {
                let lit = 0.5 - (ru + rv) * 1.6;
                c = mix([0.3, 0.32, 0.34], [0.98, 0.98, 0.94], lit);
            } else if d < 0.24 {
                c = mix(c, [0.1, 0.1, 0.12], 0.45);
            }
        }
        to8(c)
    })
}

/// The rug: night blue, a border of gold lines and stars, a ring of the
/// zodiac's marks in the middle, stars scattered over the field.
fn star_rug() -> Pixels {
    image_wh_smooth(512, 512, |u, v| {
        let (x, y) = (u * 2.0, v);
        let weave = 0.92 + 0.08 * noise(u * 256.0, v * 128.0, 256, 643);
        let gold = [0.8, 0.62, 0.28];
        let field = mix([0.05, 0.08, 0.2], [0.08, 0.12, 0.27], fbm(u * 8.0, v * 4.0, 8, 647, 3));
        let e = x.min(2.0 - x).min(y).min(1.0 - y);
        // A star of four points with hollow sides.
        let star = |p: Vec2, size: f32| p.x.abs().sqrt() + p.y.abs().sqrt() < size.sqrt();
        let mut c = field;
        if e < 0.02 {
            c = [0.03, 0.045, 0.11];
        } else if e < 0.03 || (e - 0.115).abs() < 0.006 {
            c = gold;
        } else if e < 0.115 {
            // The border: stars in a row on wine red.
            c = [0.3, 0.07, 0.08];
            let t = if (x.min(2.0 - x)) < 0.115 { y } else { x };
            let p = vec2((t * 8.0 + 0.5).fract() - 0.5, (e - 0.0725) * 8.0);
            if star(p, 0.42) {
                c = gold;
            }
        } else {
            // Stars over the field, small and few.
            let (cx, cy) = ((x * 9.0).floor(), (y * 9.0).floor());
            let centre = vec2(hash(cx as i32, cy as i32, 653), hash(cx as i32, cy as i32, 659));
            let p = vec2((x * 9.0).fract(), (y * 9.0).fract()) - (centre * 0.5 + Vec2::splat(0.25));
            if hash(cx as i32, cy as i32, 661) > 0.45 && star(p, 0.2) {
                c = mix(gold, [0.95, 0.9, 0.7], 0.3);
            }
        }
        to8([c[0] * weave, c[1] * weave, c[2] * weave])
    })
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The dome: pale plates over the blue walls, its ribs, and the slit
    // open on the Milky Way.
    gradient(wall, rgb(150, 156, 160), rgb(96, 104, 116), 5);
    let springing = wall.y + wall.h * 0.56;
    for k in 0..7 {
        let x = wall.x + wall.w * k as f32 / 6.0;
        // The ribs meet above the picture: each starts at its top edge.
        let apex = vec2(wall.x + wall.w * 0.36, wall.y - wall.h * 0.5);
        let t = (wall.y - apex.y) / (springing - apex.y);
        let from = apex.x + (x - apex.x) * t;
        draw_line(from, wall.y, x, springing, 1.0, rgba(40, 46, 60, 0.7));
    }
    let (sx, sw) = (wall.x + wall.w * 0.3, wall.w * 0.2);
    quad(
        vec2(sx + sw * 0.25, wall.y),
        vec2(sx + sw * 0.85, wall.y),
        vec2(sx + sw, springing - 2.0),
        vec2(sx, springing - 2.0),
        rgb(8, 12, 30),
    );
    quad(
        vec2(sx + sw * 0.45, wall.y),
        vec2(sx + sw * 0.7, wall.y),
        vec2(sx + sw * 0.62, springing - 2.0),
        vec2(sx + sw * 0.3, springing - 2.0),
        rgba(120, 130, 190, 0.45),
    );
    for k in 0..16 {
        let t = (k as f32 * 0.618).fract();
        let u = (k as f32 * 0.381 + 0.2).fract();
        let x = sx + sw * (0.25 * (1.0 - t) + u * (0.6 + 0.4 * t));
        let y = wall.y + (springing - 2.0 - wall.y) * t;
        draw_circle(x, y, if k % 5 == 0 { 1.1 } else { 0.6 }, rgb(255, 250, 230));
    }
    draw_circle(sx + sw * 0.72, wall.y + wall.h * 0.2, 1.6, rgb(255, 226, 170));
    // The walls: blue panels, a brass cornice and dado.
    let top = springing;
    gradient(
        Rect::new(wall.x, top, wall.w, wall.y + wall.h - top),
        rgb(30, 48, 96),
        rgb(16, 26, 58),
        4,
    );
    draw_rectangle(wall.x, top, wall.w, 1.6, rgb(214, 170, 84));
    draw_rectangle(wall.x, wall.y + wall.h * 0.86, wall.w, 1.2, rgb(190, 148, 70));
    for k in 0..=8 {
        let x = wall.x + wall.w * k as f32 / 8.0;
        draw_line(x, top + 2.0, x, wall.y + wall.h, 1.0, rgba(8, 14, 34, 0.8));
    }
    // A framed planisphere and the map of the moon.
    let (cx, cy) = (wall.x + wall.w * 0.12, wall.y + wall.h * 0.74);
    draw_rectangle(cx - 8.0, cy - 8.0, 16.0, 16.0, rgb(70, 44, 26));
    draw_rectangle(cx - 6.5, cy - 6.5, 13.0, 13.0, rgb(214, 200, 160));
    draw_circle(cx, cy, 5.6, rgb(20, 34, 84));
    draw_circle_lines(cx, cy, 3.2, 0.6, rgb(214, 170, 84));
    for k in 0..5 {
        let a = k as f32 * 1.9;
        draw_circle(cx + a.cos() * 3.4, cy + a.sin() * 3.0, 0.6, rgb(255, 250, 220));
    }
    // The telescope on its pier, looking up at the slit.
    let pier = wall.x + wall.w * 0.82;
    let base = floor.y + floor.h * 0.22;
    quad(
        vec2(pier - 3.0, wall.y + wall.h * 0.62),
        vec2(pier + 3.0, wall.y + wall.h * 0.62),
        vec2(pier + 5.0, base),
        vec2(pier - 5.0, base),
        rgb(22, 24, 32),
    );
    let (a, b) = (
        vec2(pier + wall.w * 0.1, wall.y + wall.h * 0.78),
        vec2(pier - wall.w * 0.22, wall.y + wall.h * 0.2),
    );
    draw_line(a.x, a.y, b.x, b.y, 6.0, rgb(232, 228, 214));
    let d = (b - a).normalize();
    for t in [0.0f32, 0.82, 1.0] {
        let p = a + (b - a) * t;
        draw_line(p.x, p.y, p.x + d.x * 3.0, p.y + d.y * 3.0, 7.0, rgb(214, 170, 84));
    }
    draw_line(a.x, a.y, a.x - d.x * 5.0, a.y - d.y * 5.0, 2.5, rgb(214, 170, 84));
    draw_circle(pier, wall.y + wall.h * 0.6, 4.0, rgb(214, 170, 84));
    draw_circle(pier + 7.0, wall.y + wall.h * 0.68, 3.0, rgb(160, 120, 54));
    // The floor and the rug.
    gradient(floor, rgb(104, 64, 34), rgb(54, 32, 18), 5);
    let rug = Rect::new(
        floor.x + floor.w * 0.14,
        floor.y + floor.h * 0.34,
        floor.w * 0.72,
        floor.h * 0.66,
    );
    draw_rectangle(rug.x, rug.y, rug.w, rug.h, rgb(86, 22, 26));
    draw_rectangle(rug.x + 3.0, rug.y + 2.5, rug.w - 6.0, rug.h, rgb(16, 26, 62));
    // The orrery: a sun and planets on brass arms.
    let (ox, oy) = (wall.x + wall.w * 0.36, floor.y - wall.h * 0.04);
    draw_rectangle(ox - 1.0, oy, 2.0, floor.y + floor.h * 0.2 - oy, rgb(160, 120, 54));
    draw_ellipse(ox, floor.y + floor.h * 0.2, 7.0, 2.0, rgb(84, 50, 28));
    draw_ellipse(ox, oy + 2.0, 13.0, 2.2, rgba(214, 170, 84, 0.9));
    draw_ellipse(ox, oy + 2.0, 11.5, 1.4, rgb(22, 34, 74));
    draw_circle(ox, oy - 2.0, 2.6, rgb(255, 200, 100));
    for (dx, r, c) in [
        (-9.0f32, 1.5f32, rgb(70, 120, 190)),
        (6.0, 1.2, rgb(196, 84, 50)),
        (11.0, 2.0, rgb(212, 170, 124)),
    ] {
        draw_line(ox, oy + 1.0, ox + dx, oy + 1.0, 0.8, rgb(214, 170, 84));
        draw_line(ox + dx, oy + 1.0, ox + dx, oy - 2.0, 0.8, rgb(214, 170, 84));
        draw_circle(ox + dx, oy - 2.0, r, c);
    }
    // The lamp: opal globes under a brass ring.
    let ly = wall.y + wall.h * 0.5;
    draw_ellipse(table_c.x, ly - 3.0, table_w * 0.34, 1.6, rgb(214, 170, 84));
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.22;
        draw_line(x, ly - 3.0, x, ly, 0.8, rgb(214, 170, 84));
        draw_circle(x, ly + 1.5, 2.6, rgba(255, 240, 200, 0.35));
        draw_circle(x, ly + 1.5, 1.8, rgb(255, 242, 214));
    }
    draw_line(
        table_c.x - table_w * 0.3,
        ly - 3.0,
        table_c.x - table_w * 0.1,
        wall.y,
        0.7,
        rgb(150, 110, 50),
    );
    draw_line(
        table_c.x + table_w * 0.3,
        ly - 3.0,
        table_c.x + table_w * 0.1,
        wall.y,
        0.7,
        rgb(150, 110, 50),
    );
}
