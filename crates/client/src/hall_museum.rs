//! Natural history museum: a natural history museum at night: the skeleton of
//! a great dinosaur, glass cases, marble, a skylight on the moon.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The gallery is higher than the other halls: a lower storey of pale stone
//! with pilasters, an arcade with a balustrade above it and a glazed barrel
//! skylight along the middle of the roof, with the moon in it. The skeleton
//! of a great theropod stands on a plinth along one long wall; mahogany
//! cases of minerals line the other; a horned dinosaur's skull closes one end
//! and a fossil slab the other, under a pterosaur hung from the roof.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, image_wh_smooth, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, LEATHER, Lighting, VARNISH, Wall, add_glow, band, cell, lamp_xs, light, rgb,
    smooth, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.75;

/// The flat ceiling's height, and how far the skylight's vault rises above it.
const CEIL: f32 = 4.5;
const RISE: f32 = 1.5;
/// Half the width of the skylight.
const SKY_HALF: f32 = 2.1;
/// The floor of the upper gallery (the top of the lower storey's cornice).
const STOREY: f32 = 3.05;
/// Where the lower storey's frieze starts, and the skirting's height.
const FRIEZE: f32 = 2.68;
const SKIRT: f32 = 0.18;
/// How deep the upper gallery is behind its arches.
const RECESS: f32 = 1.1;
/// The plane the dinosaur stands in, and the top of its plinth.
const ZD: f32 = -3.3;
const PLINTH: f32 = 0.36;
/// How deep the mineral cases are.
const CASE: f32 = 0.56;

const STONE: Color = Color::new(0.95, 0.93, 0.88, 1.0);
const VERDE: Color = Color::new(0.1, 0.2, 0.16, 1.0);
const WOOD: Color = Color::new(0.92, 0.8, 0.76, 1.0);
const BRASS_C: Color = Color::new(0.84, 0.65, 0.3, 1.0);
const BONE: Color = Color::new(0.76, 0.66, 0.5, 1.0);
const HOLE: Color = Color::new(0.09, 0.07, 0.06, 1.0);
const IRON: Color = Color::new(0.09, 0.09, 0.1, 1.0);
const ROPE: Color = Color::new(0.5, 0.06, 0.09, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.07, 0.08, 0.11)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.16, Color::new(1.0, 0.9, 0.72, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The hall's light for a room higher than the others: [`Lighting::at`]
/// darkens everything near the usual ceiling's height, which here is the
/// middle of the walls, so that share is taken out and put back under this
/// hall's own roof.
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
        let new = 0.55 + 0.45 * low.min(smooth(0.0, 0.35, CEIL + RISE + 0.4 - p.y));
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

    /// Bakes the light into see-through glass and adds it.
    fn glass(&self, kit: &mut Kit, mut mb: MeshBuilder) {
        mb.bake(|p, n| self.at(p, n));
        kit.add(mb, None, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Blended);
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

/// The meshes the room is gathered in, by texture and finish.
#[derive(Default)]
struct Parts {
    /// Pale stone (the stone texture).
    stone: MeshBuilder,
    /// Polished dark marble and painted things, without a texture.
    plain: MeshBuilder,
    /// Mahogany (the wood texture).
    wood: MeshBuilder,
    brass: MeshBuilder,
    bone: MeshBuilder,
    iron: MeshBuilder,
    /// Minerals and other glossy coloured things.
    gems: MeshBuilder,
    leather: MeshBuilder,
    /// The pictures of the specimen atlas.
    atlas: MeshBuilder,
    glass: MeshBuilder,
    /// Things that shine by themselves.
    glow: MeshBuilder,
    /// Halos round the lights: where, half width, colour.
    halos: Vec<(Vec3, f32, Color)>,
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A number in 0..1 for the `i`th thing of a kind.
fn rnd(i: usize, seed: u32) -> f32 {
    hash(i as i32, 11, seed)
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
            face(mb, [o - u - v, o + u - v, o + u + v, o - u + v], n * s, color, 1.0);
        }
    }
}

/// A box on a wall: from `a0` to `a1` along it, `y0` to `y1` up, `d0` to
/// `d1` out of it into the room.
fn wbox(mb: &mut MeshBuilder, w: &Wall, a: (f32, f32), y: (f32, f32), d: (f32, f32), color: Color) {
    let p0 = w.start + w.along * a.0 + Vec3::Y * y.0 + w.inward * d.0;
    let p1 = w.start + w.along * a.1 + Vec3::Y * y.1 + w.inward * d.1;
    mb.cuboid((p0 + p1) / 2.0, (p1 - p0).abs(), 0.0, color, 0.5);
}

/// A ball of radii `r` (an ellipsoid), with texture coordinates round it.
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
/// tip); `flat` stretches its section across the path's first bend.
fn sweep(mb: &mut MeshBuilder, pts: &[Vec3], radii: &[f32], segs: u32, flat: f32, color: Color) {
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
            let (sin, cos) = a.sin_cos();
            let normal = (u * cos / flat + v * sin).normalize_or_zero();
            mb.push(
                pts[i] + (u * cos * flat + v * sin) * radii[i],
                vec2(k as f32 / segs as f32, i as f32),
                normal,
                color,
            );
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
    sweep(mb, &[a, b], &[r, r], segs, 1.0, color);
}

/// A ring of round rod in the plane of `u` and `v`.
fn ring(mb: &mut MeshBuilder, c: Vec3, u: Vec3, v: Vec3, radius: f32, r: f32, color: Color) {
    let n = 24;
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * TAU;
            c + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    sweep(mb, &pts, &vec![r; pts.len()], 5, 1.0, color);
}

/// A long bone from `a` to `b`: a shaft `r` thick between two knuckles.
fn bone(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, segs: u32, color: Color) {
    let shape = [
        (0.0, 0.0),
        (0.02, 1.2),
        (0.09, 1.55),
        (0.2, 1.05),
        (0.5, 0.92),
        (0.8, 1.05),
        (0.91, 1.5),
        (0.98, 1.15),
        (1.0, 0.0),
    ];
    let pts: Vec<Vec3> = shape.iter().map(|&(t, _)| a.lerp(b, t)).collect();
    let radii: Vec<f32> = shape.iter().map(|&(_, k)| r * k).collect();
    sweep(mb, &pts, &radii, segs, 1.0, color);
}

/// A shape lofted through sections along a path: each is (centre, half
/// width along `side`, height above and depth below the centre along `up`).
/// Boxy sections (`power` under 1), as a skull's are.
fn loft(
    mb: &mut MeshBuilder,
    rings: &[(Vec3, f32, f32, f32)],
    (side, up): (Vec3, Vec3),
    segs: u32,
    color: Color,
) {
    let power = 0.62;
    let first = mb.len() as u16;
    for &(c, w, top, bottom) in rings {
        for k in 0..=segs {
            let a = k as f32 / segs as f32 * TAU;
            let (sin, cos) = a.sin_cos();
            let h = if sin > 0.0 { top } else { bottom };
            let x = cos.signum() * cos.abs().powf(power) * w;
            let y = sin.signum() * sin.abs().powf(power) * h;
            let normal = (side * cos / w.max(0.01) + up * sin / h.max(0.01)).normalize_or_zero();
            mb.push(c + side * x + up * y, Vec2::ZERO, normal, color);
        }
    }
    let row = segs as u16 + 1;
    for i in 0..rings.len() as u16 - 1 {
        for k in 0..segs as u16 {
            let a = first + i * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A point of the smooth curve through `pts`, `t` in 0..1 along it.
fn spline(pts: &[Vec2], t: f32) -> Vec2 {
    let n = pts.len() - 1;
    let x = (t.clamp(0.0, 1.0) * n as f32).min(n as f32 - 1e-4);
    let i = x.floor() as usize;
    let f = x - i as f32;
    let p = |k: isize| pts[(i as isize + k).clamp(0, n as isize) as usize];
    let (p0, p1, p2, p3) = (p(-1), p(0), p(1), p(2));
    0.5 * (2.0 * p1
        + (p2 - p0) * f
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * f * f * f)
}

/// A picture of the atlas (`uv`: its left, top, width and height there) on
/// a wall facing `n`, in a mahogany frame `frame` wide.
fn framed(p: &mut Parts, c: Vec3, n: Vec3, (w, h): (f32, f32), uv: Rect, frame: f32) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    let (r, u) = (right * w / 2.0, Vec3::Y * h / 2.0);
    let at = c + n * 0.03;
    p.atlas.quad(
        [at - r - u, at + r - u, at + r + u, at - r + u],
        [
            vec2(uv.x, uv.y + uv.h),
            vec2(uv.x + uv.w, uv.y + uv.h),
            vec2(uv.x + uv.w, uv.y),
            vec2(uv.x, uv.y),
        ],
        WHITE,
    );
    let depth = n * 0.03;
    for s in [-1.0f32, 1.0] {
        obox(
            &mut p.wood,
            c + u * s + Vec3::Y * s * frame / 2.0 + depth,
            r + right * frame,
            Vec3::Y * frame / 2.0,
            depth,
            WOOD,
        );
        obox(
            &mut p.wood,
            c + r * s + right * s * frame / 2.0 + depth,
            right * frame / 2.0,
            u,
            depth,
            WOOD,
        );
    }
}

/// A brass plate with engraved marks on a wall or a plinth facing `n`.
fn plate(p: &mut Parts, c: Vec3, n: Vec3, w: f32, h: f32) {
    let right = Vec3::Y.cross(n).normalize_or_zero();
    let up = n.cross(right);
    let (r, u) = (right * w / 2.0, up * h / 2.0);
    let at = c + n * 0.006;
    p.atlas.quad(
        [at - r - u, at + r - u, at + r + u, at - r + u],
        [vec2(0.5, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.8), vec2(0.5, 0.8)],
        WHITE,
    );
}

/// A brass post with a ball on top, for the ropes.
fn post(p: &mut Parts, at: Vec3, d: Detail) {
    p.brass.lathe(
        at,
        &[
            (0.0, 0.15),
            (0.02, 0.15),
            (0.04, 0.06),
            (0.07, 0.026),
            (0.84, 0.022),
            (0.86, 0.04),
            (0.89, 0.04),
            (0.91, 0.02),
        ],
        d.segs.min(10),
        BRASS_C,
    );
    ball(&mut p.brass, at + Vec3::Y * 0.95, Vec3::splat(0.05), d.segs.min(10), BRASS_C);
}

/// A velvet rope hanging between the tops of two posts.
fn rope(p: &mut Parts, a: Vec3, b: Vec3, d: Detail) {
    let n = if d.high { 8 } else { 4 };
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            a.lerp(b, t) + Vec3::Y * (0.88 - 0.22 * 4.0 * t * (1.0 - t))
        })
        .collect();
    sweep(&mut p.leather, &pts, &vec![0.02; pts.len()], 6, 1.0, ROPE);
}

/// A stone pedestal standing at `at`, `w` square and `h` high.
fn pedestal(p: &mut Parts, at: Vec3, w: f32, h: f32) {
    p.stone.cuboid(at + Vec3::Y * 0.05, vec3(w + 0.12, 0.1, w + 0.12), 0.0, STONE, 0.5);
    p.stone.cuboid(at + Vec3::Y * h / 2.0, vec3(w, h - 0.12, w), 0.0, tone(STONE, 0.94), 0.5);
    p.stone.cuboid(at + Vec3::Y * (h - 0.03), vec3(w + 0.08, 0.06, w + 0.08), 0.0, STONE, 0.5);
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let d = Detail {
        segs: match quality {
            Quality::Low => 8,
            Quality::Medium => 10,
            _ => 12,
        },
        medium: quality >= Quality::Medium,
        high: quality >= Quality::High,
    };
    let ((stone_px, floor_px), (atlas_px, sky_px)) =
        both(|| both(stone, marble), || both(specimens, night_sky));
    let stone_tex = Some(kit.texture(stone_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let atlas_tex = Some(kit.texture(atlas_px, false));
    let sky_tex = Some(kit.texture(sky_px, false));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.44, 0.17, 0.1], [0.2, 0.06, 0.04], 421), true));
    let coffer_tex = Some(kit.texture(coffer(), true));
    let globe_tex = Some(kit.texture(globe_map(), true));

    let ws = walls();
    let c = cell(quality);
    let cases = [-2.75f32, 0.0, 2.75];
    let uplights = [-3.7f32, -1.6, 0.6, 2.6];
    let desk = vec3(-4.62, 0.0, 3.2);

    // Where the lights are: the moon through the skylight, the cases, the
    // spots on the dinosaur's plinth, the guard's lamp, the picture lights.
    let warm = vec3(1.0, 0.76, 0.46);
    let moon = vec3(0.2, 0.42, 1.0);
    let mut lights = table_lights(vec3(0.9, 0.85, 0.78), table);
    for x in [-3.4f32, 0.0, 3.4] {
        lights.push(light(vec3(x, CEIL + 0.9, 0.0), moon, 1.9, false));
    }
    for x in cases {
        lights.push(light(vec3(x, 2.05, HZ - CASE + 0.1), warm, 0.8, false));
    }
    for x in uplights {
        lights.push(light(vec3(x, PLINTH + 0.25, -2.85), vec3(1.0, 0.66, 0.32), 0.85, false));
    }
    lights.push(light(vec3(3.1, 2.3, -2.5), vec3(1.0, 0.68, 0.34), 0.9, false));
    lights.push(light(desk + vec3(0.0, 1.12, 0.0), vec3(0.85, 1.0, 0.6), 0.32, false));
    lights.push(light(vec3(-HX + 0.5, 2.55, 0.0), warm, 0.6, false));
    lights.push(light(vec3(HX - 1.3, 2.5, 0.0), warm, 0.75, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.055, 0.09, 0.2), table, 2.0);
    lit.occlude(vec3(-4.95, 0.0, -HZ), vec3(4.1, PLINTH, -2.7));
    for x in cases {
        lit.occlude(vec3(x - 1.05, 0.0, HZ - CASE), vec3(x + 1.05, 0.8, HZ));
    }
    lit.occlude(vec3(4.35, 0.0, -1.0), vec3(HX, 0.5, 1.0));
    lit.occlude_box(desk + vec3(0.0, 0.38, 0.0), vec3(0.7, 0.76, 1.3));
    let bake = Bake { lit: &lit, gloss: d.high };

    let mut p = Parts::default();

    // The floor: polished marble with an inlay, laid square to the room.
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
        v.uv = vec2(v.position.x + 0.5, v.position.z) * 0.625;
    }
    lit.floor(kit, floor, floor_tex, 0.3, (0.7, 80.0, 0.4));

    shell(&mut p, &ws, c, d);
    let (mut ceiling, mut sky) = (MeshBuilder::default(), MeshBuilder::default());
    skylight(&mut p, &mut ceiling, &mut sky, d);
    dinosaur(&mut p, d);
    for (k, x) in cases.into_iter().enumerate() {
        mineral_case(&mut p, x, k, d);
    }
    horned_skull(&mut p, d);
    if d.medium {
        pterosaur(&mut p, vec3(-3.95, 3.55, 0.0), d);
    }
    let mut globe = MeshBuilder::default();
    great_globe(&mut p, &mut globe, vec3(4.55, 0.0, 3.05), d);
    armillary(&mut p, vec3(4.75, 0.0, -3.25), d);
    meteorite(&mut p, vec3(-4.72, 0.0, -2.1), d);
    guard_desk(&mut p, desk, d);
    far_wall(&mut p, d);
    benches(&mut p, d);

    // The moonlight on the floor: the skylight's panes, thrown to one side.
    let mut moonlight = MeshBuilder::default();
    let (bays, rows) = (9, 4);
    let step = 2.0 * (HX - 0.25) / bays as f32;
    for i in 0..bays {
        for j in 0..rows {
            let x0 = -HX + 0.25 + i as f32 * step + 0.07;
            let z0 = 1.02 + j as f32 * 0.58 + 0.04;
            let lean = |z: f32| (z - 1.0) * 0.42 - 0.5;
            let (x1, z1) = (x0 + step - 0.14, z0 + 0.5);
            let color = Color::new(0.5, 0.68, 1.0, 0.085 + 0.02 * ((i + j) % 2) as f32);
            moonlight.quad(
                [
                    vec3(x0 + lean(z0), 0.006, z0),
                    vec3(x1 + lean(z0), 0.006, z0),
                    vec3(x1 + lean(z1), 0.006, z1),
                    vec3(x0 + lean(z1), 0.006, z1),
                ],
                [Vec2::ZERO; 4],
                color,
            );
        }
    }
    kit.add(moonlight, None, Surface::UNLIT, Layer::Blended);

    bake.put(kit, p.stone, stone_tex, None);
    bake.put(kit, ceiling, coffer_tex, None);
    add_view(kit, sky, sky_tex, View { drift: 0.012, twinkle: 0.5, ..View::STILL });
    bake.put(kit, p.plain, None, Some((0.5, 60.0, 0.3)));
    bake.put(kit, p.wood, wood_tex, Some(VARNISH));
    bake.put(kit, p.brass, None, Some(BRASS));
    bake.put(kit, p.bone, None, None);
    bake.put(kit, p.iron, None, Some((0.4, 30.0, 0.1)));
    bake.put(kit, p.gems, None, Some(GLASS));
    bake.put(kit, p.leather, None, Some(LEATHER));
    bake.put(kit, p.atlas, atlas_tex, None);
    bake.put(kit, globe, globe_tex, Some(VARNISH));
    add_glow(kit, p.glow, None);
    bake.glass(kit, p.glass);
    if d.high {
        for (at, size, color) in p.halos {
            kit.glow(at, size, color, false);
        }
    }
}

/// The walls: a lower storey of stone with pilasters and a cornice, and an
/// arcade above it with a balustrade before a dark gallery.
fn shell(p: &mut Parts, ws: &[Wall; 4], c: f32, d: Detail) {
    let upper = tone(STONE, 0.97);
    for w in ws {
        let bays = if w.length > 9.0 { 5 } else { 3 };
        let bay = w.length / bays as f32;
        let len = w.length;
        band(&mut p.stone, w, 0.0, len, SKIRT, FRIEZE, c, STONE, 0.5);
        wbox(&mut p.plain, w, (0.0, len), (0.0, SKIRT), (0.0, 0.04), VERDE);
        wbox(&mut p.stone, w, (0.0, len), (FRIEZE, STOREY - 0.13), (0.0, 0.06), tone(STONE, 0.9));
        wbox(&mut p.stone, w, (0.0, len), (STOREY - 0.13, STOREY - 0.05), (0.0, 0.13), STONE);
        wbox(&mut p.stone, w, (0.0, len), (STOREY - 0.05, STOREY), (0.0, 0.19), STONE);
        wbox(&mut p.stone, w, (0.0, len), (CEIL - 0.16, CEIL), (0.0, 0.13), STONE);
        // The gallery behind the arches: its back wall and its ceiling.
        let back = Wall {
            start: w.start - w.inward * RECESS - w.along * RECESS,
            along: w.along,
            length: len + 2.0 * RECESS,
            inward: w.inward,
        };
        band(&mut p.stone, &back, 0.0, back.length, STOREY, CEIL, 0.9, tone(STONE, 0.62), 0.5);
        let o = w.start + Vec3::Y * (CEIL - 0.02);
        face(
            &mut p.stone,
            [o, o + w.along * len, o + w.along * len - w.inward * RECESS, o - w.inward * RECESS],
            -Vec3::Y,
            tone(STONE, 0.5),
            0.5,
        );
        for k in 0..bays {
            let (a0, a1) = (k as f32 * bay, (k + 1) as f32 * bay);
            arch_bay(p, w, (a0, a1), upper, d);
        }
        for k in 0..=bays {
            let a = (k as f32 * bay).clamp(0.19, len - 0.19);
            if d.medium {
                wbox(&mut p.stone, w, (a - 0.23, a + 0.23), (0.0, 0.3), (0.0, 0.11), STONE);
            }
            wbox(&mut p.stone, w, (a - 0.17, a + 0.17), (0.0, 2.56), (0.0, 0.07), STONE);
            if d.medium {
                wbox(&mut p.stone, w, (a - 0.2, a + 0.2), (0.3, 0.36), (0.0, 0.09), STONE);
                wbox(&mut p.stone, w, (a - 0.2, a + 0.2), (2.5, 2.56), (0.0, 0.09), STONE);
            }
            wbox(&mut p.stone, w, (a - 0.23, a + 0.23), (2.56, FRIEZE), (0.0, 0.12), STONE);
            wbox(&mut p.stone, w, (a - 0.14, a + 0.14), (STOREY, CEIL - 0.16), (0.0, 0.05), upper);
            if d.medium {
                let y = (CEIL - 0.26, CEIL - 0.16);
                wbox(&mut p.stone, w, (a - 0.17, a + 0.17), y, (0.0, 0.08), upper);
            }
        }
    }
}

/// One bay of the upper arcade: the wall round an arched opening, its
/// reveals and its balustrade.
fn arch_bay(p: &mut Parts, w: &Wall, (a0, a1): (f32, f32), color: Color, d: Detail) {
    let mid = (a0 + a1) / 2.0;
    let hw = (a1 - a0) / 2.0 - 0.42;
    let spring = STOREY + 0.66;
    let rise = (hw * 0.82).min(0.6);
    let at = |a: f32, y: f32, depth: f32| w.start + w.along * a + Vec3::Y * y - w.inward * depth;
    band(&mut p.stone, w, a0, mid - hw, STOREY, CEIL, 0.8, color, 0.5);
    band(&mut p.stone, w, mid + hw, a1, STOREY, CEIL, 0.8, color, 0.5);
    let n = if d.high {
        8
    } else if d.medium {
        6
    } else {
        4
    };
    let thick = 0.3;
    let curve = |k: usize| {
        let t = k as f32 / n as f32 * PI;
        (mid - hw * t.cos(), spring + rise * t.sin())
    };
    let reveal = tone(color, 0.8);
    for k in 0..n {
        let ((x0, y0), (x1, y1)) = (curve(k), curve(k + 1));
        // The wall above the arch.
        let i: Vec<u16> = [(x0, y0), (x1, y1), (x1, CEIL), (x0, CEIL)]
            .iter()
            .map(|&(a, y)| {
                let uv = vec2(a, -y) * 0.5;
                p.stone.push(at(a, y, 0.0), uv, w.inward, color)
            })
            .collect();
        p.stone.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        // The underside of the arch.
        let down = (at(mid, spring - 0.4, 0.0) - at((x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0))
            .normalize_or_zero();
        face(
            &mut p.stone,
            [at(x0, y0, 0.0), at(x1, y1, 0.0), at(x1, y1, thick), at(x0, y0, thick)],
            down,
            reveal,
            0.5,
        );
    }
    for s in [-1.0f32, 1.0] {
        let a = mid + s * hw;
        face(
            &mut p.stone,
            [at(a, STOREY, 0.0), at(a, spring, 0.0), at(a, spring, thick), at(a, STOREY, thick)],
            -w.along * s,
            reveal,
            0.5,
        );
        if d.medium {
            // An impost under the arch's springing.
            let y = (spring - 0.07, spring);
            wbox(&mut p.stone, w, (a - 0.07, a + 0.07), y, (-0.3, 0.035), color);
        }
    }
    // The balustrade: a plinth, turned balusters and a rail.
    wbox(&mut p.stone, w, (mid - hw, mid + hw), (STOREY, STOREY + 0.07), (-0.24, -0.04), color);
    wbox(
        &mut p.stone,
        w,
        (mid - hw, mid + hw),
        (STOREY + 0.5, STOREY + 0.58),
        (-0.25, -0.03),
        color,
    );
    let count = (2.0 * hw / if d.medium { 0.26 } else { 0.4 }).round() as usize;
    let segs = if d.high { 6 } else { 4 };
    for k in 0..count {
        let a = mid - hw + (k as f32 + 0.5) * 2.0 * hw / count as f32;
        let foot = at(a, STOREY + 0.07, 0.14);
        let shape = [(0.0, 0.05), (0.05, 0.03), (0.15, 0.06), (0.28, 0.028), (0.43, 0.045)];
        let pts: Vec<Vec3> = shape.iter().map(|&(y, _)| foot + Vec3::Y * y).collect();
        let radii: Vec<f32> = shape.iter().map(|&(_, r)| r).collect();
        sweep(&mut p.stone, &pts, &radii, segs, 1.0, color);
    }
}

/// The roof: flat coffered strips along the long walls and a glazed barrel
/// vault between them, with the night sky and the moon behind its bars.
fn skylight(p: &mut Parts, ceiling: &mut MeshBuilder, sky: &mut MeshBuilder, d: Detail) {
    for s in [-1.0f32, 1.0] {
        let z0 = if s < 0.0 { -HZ } else { SKY_HALF };
        let first = ceiling.len();
        ceiling.grid(
            vec3(-HX, CEIL, z0),
            vec3(2.0 * HX, 0.0, 0.0),
            vec3(0.0, 0.0, HZ - SKY_HALF),
            11,
            2,
            WHITE,
            1.0,
        );
        for v in &mut ceiling.vertices[first..] {
            v.uv = vec2(v.position.x + HX, (v.position.z.abs() - SKY_HALF) / 0.95);
        }
        // The stone kerb round the opening.
        p.stone.cuboid(
            vec3(0.0, CEIL - 0.05, s * (SKY_HALF + 0.08)),
            vec3(2.0 * HX, 0.26, 0.2),
            0.0,
            STONE,
            0.5,
        );
    }
    let arc =
        |a: f32, grow: f32| vec2(-(SKY_HALF + grow) * a.cos(), CEIL + (RISE + grow) * a.sin());
    // The lunettes that close the vault's ends.
    let n = 12;
    for s in [-1.0f32, 1.0] {
        let x = s * HX;
        let c = p.stone.push(vec3(x, CEIL, 0.0), vec2(0.0, -CEIL) * 0.5, -Vec3::X * s, STONE);
        for k in 0..=n {
            let q = arc(k as f32 / n as f32 * PI, 0.0);
            p.stone.push(vec3(x, q.y, q.x), vec2(q.x, -q.y) * 0.5, -Vec3::X * s, STONE);
        }
        for k in 0..n as u16 {
            p.stone.indices.extend_from_slice(&[c, c + 1 + k, c + 2 + k]);
        }
        // A round window of the same night in each.
        ring(
            &mut p.stone,
            vec3(x - s * 0.03, CEIL + 0.62, 0.0),
            Vec3::Y,
            Vec3::Z,
            0.42,
            0.05,
            STONE,
        );
        let first = sky.len();
        crate::room::disc_facing(
            sky,
            vec3(x - s * 0.02, CEIL + 0.62, 0.0),
            -Vec3::X * s,
            0.42,
            20,
            WHITE,
        );
        for v in &mut sky.vertices[first..] {
            v.uv = vec2(0.08 + v.uv.x * 0.1, 0.55 + v.uv.y * 0.2);
        }
        rod(
            &mut p.iron,
            vec3(x - s * 0.04, CEIL + 0.2, 0.0),
            vec3(x - s * 0.04, CEIL + 1.04, 0.0),
            0.014,
            4,
            IRON,
        );
        rod(
            &mut p.iron,
            vec3(x - s * 0.04, CEIL + 0.62, -0.42),
            vec3(x - s * 0.04, CEIL + 0.62, 0.42),
            0.014,
            4,
            IRON,
        );
    }
    // The sky, on a larger vault behind the glazing.
    let (nu, nv) = (8, 10);
    let first = sky.len() as u16;
    for j in 0..=nv {
        let a = j as f32 / nv as f32 * PI;
        let q = arc(a, 0.55);
        for i in 0..=nu {
            let t = i as f32 / nu as f32;
            let x = (t * 2.0 - 1.0) * (HX + 0.02);
            sky.push(vec3(x, q.y + 0.02, q.x), vec2(t, j as f32 / nv as f32), Vec3::NEG_Y, WHITE);
        }
    }
    let row = nu as u16 + 1;
    for j in 0..nv as u16 {
        for i in 0..nu as u16 {
            let k = first + j * row + i;
            sky.indices.extend_from_slice(&[k, k + 1, k + row + 1, k, k + row + 1, k + row]);
        }
    }
    // The glazing bars: arched ribs and purlins of painted iron.
    let bar = rgb(52, 60, 70);
    let ribs = 9;
    let steps = if d.high { 12 } else { 6 };
    for i in 0..=ribs {
        let x = (-HX + 0.25) + i as f32 * 2.0 * (HX - 0.25) / ribs as f32;
        let pts: Vec<Vec3> = (0..=steps)
            .map(|k| {
                let q = arc(k as f32 / steps as f32 * PI, 0.0);
                vec3(x, q.y, q.x)
            })
            .collect();
        let r = if i % 3 == 0 { 0.05 } else { 0.03 };
        sweep(&mut p.iron, &pts, &vec![r; pts.len()], 4, 1.0, bar);
    }
    for k in 1..6 {
        let q = arc(k as f32 / 6.0 * PI, 0.0);
        let r = if k == 3 { 0.045 } else { 0.026 };
        rod(&mut p.iron, vec3(-HX, q.y, q.x), vec3(HX, q.y, q.x), r, 4, bar);
    }
    p.halos.push((vec3(1.4, CEIL + RISE + 0.1, 0.55), 1.3, Color::new(0.6, 0.75, 1.0, 0.16)));
}

/// How thick the dinosaur's backbone is where it passes `x`, and how tall
/// the blades on its back are there.
fn spine_size(x: f32) -> (f32, f32) {
    if x < -0.5 {
        let t = smooth(-4.6, -0.5, x);
        (0.013 + 0.075 * t, 0.02 + 0.3 * t * t)
    } else if x < 1.2 {
        let t = (x + 0.5) / 1.7;
        (0.088 - 0.01 * t, 0.32 - 0.1 * t)
    } else {
        let t = ((x - 1.2) / 1.2).clamp(0.0, 1.0);
        (0.078 - 0.022 * t, 0.2 - 0.15 * t)
    }
}

/// The skeleton of a great theropod on its plinth along the back wall,
/// striding towards +X: the focal piece of the hall.
fn dinosaur(p: &mut Parts, d: Detail) {
    // The plinth, with a marble band and brass plates.
    p.stone.cuboid(vec3(-0.43, PLINTH / 2.0, -3.33), vec3(9.0, PLINTH, 1.3), 0.0, STONE, 0.5);
    p.plain.cuboid(vec3(-0.43, 0.05, -3.33), vec3(9.06, 0.1, 1.36), 0.0, VERDE, 1.0);
    p.stone.cuboid(vec3(-0.43, PLINTH - 0.02, -3.33), vec3(9.08, 0.05, 1.38), 0.0, STONE, 0.5);
    plate(p, vec3(0.4, 0.21, -2.68), Vec3::Z, 0.62, 0.16);
    plate(p, vec3(-2.6, 0.21, -2.68), Vec3::Z, 0.4, 0.14);

    let at = |q: Vec2, z: f32| vec3(q.x, q.y, ZD + z);
    let segs = if d.high { 6 } else { 5 };
    // The backbone, from the tip of the tail to the base of the skull.
    let line = [
        vec2(-4.6, 1.62),
        vec2(-3.6, 1.95),
        vec2(-2.5, 2.2),
        vec2(-1.4, 2.4),
        vec2(-0.5, 2.52),
        vec2(0.4, 2.54),
        vec2(1.2, 2.5),
        vec2(1.8, 2.62),
        vec2(2.18, 2.9),
        vec2(2.38, 3.22),
    ];
    let samples = 360;
    let mut next = 0.0f32;
    let mut walked = 0.0f32;
    let mut last = line[0];
    let mut index = 0usize;
    for k in 0..=samples {
        let t = k as f32 / samples as f32;
        let q = spline(&line, t);
        walked += (q - last).length();
        last = q;
        if walked < next {
            continue;
        }
        let (r, blade) = spine_size(q.x);
        let gap = r * 1.75 + 0.032;
        next = walked + gap;
        index += 1;
        let tan = (spline(&line, t + 0.004) - spline(&line, t - 0.004)).normalize_or_zero();
        let up = vec2(-tan.y, tan.x);
        let (c, t3, u3) = (at(q, 0.0), tan.extend(0.0), up.extend(0.0));
        let shade = tone(BONE, 0.92 + 0.12 * rnd(index, 3));
        let half = gap * 0.4;
        // The body of the vertebra, flared at its ends.
        sweep(
            &mut p.bone,
            &[c - t3 * half, c - t3 * half * 0.45, c + t3 * half * 0.45, c + t3 * half],
            &[r, r * 0.78, r * 0.78, r],
            segs,
            1.0,
            shade,
        );
        // The blade on its back, leaning towards the tail.
        let lean = u3 * blade * 0.5 - t3 * blade * 0.12;
        let mid = c + u3 * r * 0.8 + lean;
        if d.medium {
            obox(&mut p.bone, mid, t3 * half * 0.6, lean, Vec3::Z * 0.014, shade);
        } else {
            let along = t3 * half * 0.6;
            face(
                &mut p.bone,
                [mid - along - lean, mid + along - lean, mid + along + lean, mid - along + lean],
                Vec3::Z,
                shade,
                1.0,
            );
        }
        if q.x > -2.9 && d.medium {
            // Its side processes.
            for s in [-1.0f32, 1.0] {
                let reach = r * 1.9 + 0.03;
                sweep(
                    &mut p.bone,
                    &[c + u3 * r * 0.6, c + u3 * (r * 0.6 + 0.02) + Vec3::Z * s * reach],
                    &[r * 0.4, r * 0.22],
                    4,
                    1.0,
                    shade,
                );
            }
        }
        if q.x < -0.9 && d.medium {
            // A chevron under each bone of the tail.
            let drop = blade * 0.75 + 0.02;
            sweep(
                &mut p.bone,
                &[c - u3 * r * 0.8, c - u3 * (r * 0.8 + drop) - t3 * drop * 0.45],
                &[r * 0.34, 0.006],
                4,
                1.0,
                shade,
            );
        }
        if q.x > -0.2 && q.x < 1.3 {
            // A pair of ribs: out from the backbone, round and down.
            let f = (q.x + 0.2) / 1.5;
            let long = 0.72 + 0.34 * (f * PI).sin() + 0.1 * f;
            let wide = 0.86 + 0.22 * (f * PI).sin();
            for s in [-1.0f32, 1.0] {
                let z = Vec3::Z * s * wide;
                let pts = [
                    c + u3 * 0.03 + z * 0.07,
                    c + u3 * 0.06 + z * 0.28,
                    c - u3 * long * 0.2 + z * 0.43,
                    c - u3 * long * 0.5 + z * 0.47 - t3 * 0.07,
                    c - u3 * long * 0.8 + z * 0.38 - t3 * 0.14,
                    c - u3 * long + z * 0.22 - t3 * 0.2,
                ];
                sweep(
                    &mut p.bone,
                    &pts,
                    &[0.03, 0.027, 0.023, 0.02, 0.017, 0.011],
                    segs,
                    1.0,
                    shade,
                );
            }
        }
    }

    // The hips: a blade each side, the pubis with its boot, the ischium.
    let hip = vec2(-0.45, 2.38);
    for s in [-1.0f32, 1.0] {
        ball(
            &mut p.bone,
            at(hip + vec2(-0.02, 0.16), s * 0.2),
            vec3(0.44, 0.17, 0.035),
            d.segs,
            BONE,
        );
    }
    bone(
        &mut p.bone,
        at(hip + vec2(0.1, -0.05), 0.0),
        at(hip + vec2(0.62, -0.86), 0.0),
        0.04,
        segs,
        BONE,
    );
    ball(&mut p.bone, at(hip + vec2(0.66, -0.9), 0.0), vec3(0.17, 0.05, 0.05), d.segs, BONE);
    bone(
        &mut p.bone,
        at(hip + vec2(-0.14, -0.06), 0.0),
        at(hip + vec2(-0.74, -0.6), 0.0),
        0.032,
        segs,
        BONE,
    );
    // The legs, in mid stride (`f`: forwards or back).
    for (s, f) in [(1.0f32, 1.0f32), (-1.0, -1.0)] {
        let z = s * 0.3;
        let knee = hip + vec2(0.5 + 0.2 * f, -0.86);
        let ankle = hip + vec2(-0.06 + 0.46 * f, -1.5 + 0.06 * f);
        let toes = vec2(hip.x + 0.16 + 0.55 * f, PLINTH + 0.1);
        bone(&mut p.bone, at(hip, z * 0.85), at(knee, z), 0.062, segs + 1, BONE);
        bone(&mut p.bone, at(knee, z), at(ankle, z), 0.046, segs, BONE);
        bone(
            &mut p.bone,
            at(knee + vec2(-0.04, 0.0), z + s * 0.07),
            at(ankle, z + s * 0.05),
            0.018,
            5,
            BONE,
        );
        for k in [-1.0f32, 0.0, 1.0] {
            let dz = k * 0.045;
            bone(&mut p.bone, at(ankle, z + dz * 0.6), at(toes, z + dz), 0.024, 5, BONE);
            // A toe: two joints and a claw, spread on the plinth.
            let dir = vec3(1.0, 0.0, k * 0.42).normalize();
            let a = at(toes, z + dz);
            let b = a + dir * 0.17 - Vec3::Y * 0.045;
            let c2 = b + dir * 0.13 - Vec3::Y * 0.015;
            bone(&mut p.bone, a, b, 0.024, 5, BONE);
            bone(&mut p.bone, b, c2, 0.02, 5, BONE);
            sweep(
                &mut p.bone,
                &[c2, c2 + dir * 0.07 + Vec3::Y * 0.01, c2 + dir * 0.14 - Vec3::Y * 0.035],
                &[0.02, 0.016, 0.0],
                5,
                1.0,
                tone(BONE, 0.8),
            );
        }
    }
    // The shoulders and the small arms.
    for s in [-1.0f32, 1.0] {
        let z = s * 0.37;
        let tilt = vec3(0.9, -0.42, 0.0).normalize();
        obox(
            &mut p.bone,
            at(vec2(0.92, 2.36), z),
            tilt * 0.36,
            vec3(0.42, 0.9, 0.0).normalize() * 0.06,
            Vec3::Z * 0.016,
            BONE,
        );
        ball(&mut p.bone, at(vec2(1.3, 2.16), z * 0.9), vec3(0.1, 0.09, 0.03), d.segs, BONE);
        let (elbow, wrist) = (vec2(1.22, 1.84), vec2(1.44, 1.68));
        bone(&mut p.bone, at(vec2(1.3, 2.14), z), at(elbow, z + s * 0.02), 0.028, 5, BONE);
        bone(&mut p.bone, at(elbow, z + s * 0.02), at(wrist, z), 0.02, 5, BONE);
        for k in [-1.0f32, 1.0] {
            let tip = wrist + vec2(0.12, -0.08 + k * 0.035);
            sweep(
                &mut p.bone,
                &[
                    at(wrist, z),
                    at((wrist + tip) / 2.0 + vec2(0.01, 0.01), z + k * 0.015),
                    at(tip, z + k * 0.02),
                ],
                &[0.014, 0.012, 0.0],
                4,
                1.0,
                BONE,
            );
        }
    }
    skull(p, d);
    // The iron mounts that carry it.
    for (x, top) in [(-2.7f32, 2.1f32), (-0.62, 2.42), (0.82, 2.44), (2.3, 3.0)] {
        rod(&mut p.iron, vec3(x, PLINTH, ZD), vec3(x, top, ZD), 0.022, 6, IRON);
        p.iron.lathe(vec3(x, PLINTH, ZD), &[(0.0, 0.1), (0.015, 0.1), (0.03, 0.03)], 8, IRON);
    }
    // Small spots on the plinth light it from below.
    for x in [-3.7f32, -1.6, 0.6, 2.6] {
        let at = vec3(x, PLINTH, -2.85);
        p.brass.lathe(at, &[(0.0, 0.05), (0.05, 0.05), (0.09, 0.065), (0.1, 0.065)], 8, BRASS_C);
        p.glow.disc(at + Vec3::Y * 0.102, 0.055, 8, rgb(255, 226, 170));
        p.halos.push((at + Vec3::Y * 0.14, 0.26, Color::new(1.0, 0.8, 0.5, 0.3)));
    }
    // The posts and ropes that keep visitors off.
    let posts: Vec<Vec3> = (0..7).map(|k| vec3(-4.6 + k as f32 * 1.45, 0.0, -2.42)).collect();
    for (k, &at) in posts.iter().enumerate() {
        post(p, at, d);
        if k > 0 {
            rope(p, posts[k - 1], at, d);
        }
    }
}

/// The dinosaur's skull: a deep, boxy head with its windows, two rami of
/// the lower jaw hanging open, and rows of teeth.
fn skull(p: &mut Parts, d: Detail) {
    let base = vec3(2.36, 3.3, ZD);
    let lean = -0.16f32;
    let axis = vec3(lean.cos(), lean.sin(), 0.0);
    let up = vec3(-lean.sin(), lean.cos(), 0.0);
    let long = 1.3;
    // Along the skull: (place, half width, height above, depth below).
    let shape = [
        (-0.01, 0.02, 0.02, 0.02),
        (0.0, 0.16, 0.2, 0.1),
        (0.08, 0.27, 0.33, 0.16),
        (0.26, 0.26, 0.36, 0.18),
        (0.45, 0.2, 0.3, 0.16),
        (0.7, 0.16, 0.25, 0.14),
        (0.9, 0.135, 0.2, 0.12),
        (0.99, 0.1, 0.12, 0.09),
        (1.0, 0.02, 0.02, 0.02),
    ];
    let rings: Vec<(Vec3, f32, f32, f32)> =
        shape.iter().map(|&(t, w, a, b)| (base + axis * t * long, w, a, b)).collect();
    let segs = if d.high { 14 } else { 8 };
    loft(&mut p.bone, &rings, (Vec3::Z, up), segs, BONE);
    // The size of the skull at `t` along it.
    let size = |t: f32| {
        let k = shape.iter().position(|s| s.0 >= t).unwrap_or(shape.len() - 1).max(1);
        let (a, b) = (shape[k - 1], shape[k]);
        let f = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        (a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f, a.3 + (b.3 - a.3) * f)
    };
    // The windows of the skull, dark through it: behind the eye, the eye,
    // before the eye, the nostril.
    for (t, y, rx, ry) in [
        (0.1f32, 0.1f32, 0.07f32, 0.13f32),
        (0.27, 0.17, 0.08, 0.11),
        (0.5, 0.1, 0.16, 0.1),
        (0.9, 0.09, 0.055, 0.04),
    ] {
        let (w, ..) = size(t);
        for s in [-1.0f32, 1.0] {
            let at = base + axis * t * long + up * y + Vec3::Z * s * w * 0.985;
            ball(&mut p.bone, at, vec3(rx, ry, 0.02), 10, HOLE);
        }
    }
    // A brow over each eye.
    for s in [-1.0f32, 1.0] {
        ball(
            &mut p.bone,
            base + axis * 0.28 * long + up * 0.33 + Vec3::Z * s * 0.2,
            vec3(0.1, 0.04, 0.05),
            8,
            BONE,
        );
    }
    // The lower jaw, hanging open: a ramus each side, meeting at the chin.
    let droop = lean - 0.3;
    let jaw = vec3(droop.cos(), droop.sin(), 0.0);
    let jaw_up = vec3(-droop.sin(), droop.cos(), 0.0);
    let hinge = base + axis * 0.07 * long - up * 0.2;
    let reach = 0.98;
    let ramus = |t: f32, s: f32| {
        let z = 0.22 - 0.19 * t * t;
        hinge + jaw * t * reach + Vec3::Z * s * z
    };
    for s in [-1.0f32, 1.0] {
        let pts: Vec<Vec3> =
            [0.0f32, 0.05, 0.3, 0.6, 0.85, 1.0].iter().map(|&t| ramus(t, s)).collect();
        sweep(&mut p.bone, &pts, &[0.0, 0.035, 0.044, 0.04, 0.034, 0.028], segs.min(10), 2.5, BONE);
        // Teeth: curved cones along both jaws.
        let teeth = if d.high { 10 } else { 6 };
        for k in 0..teeth {
            let f = k as f32 / (teeth - 1) as f32;
            let t = 0.4 + 0.57 * f;
            let (w, _, below) = size(t);
            let root = base + axis * t * long - up * below * 0.82 + Vec3::Z * s * w * 0.8;
            let tall = 0.06 + 0.075 * (f * PI).sin() + 0.02 * rnd(k, 5);
            sweep(
                &mut p.bone,
                &[root, root - up * tall * 0.6 - axis * 0.004, root - up * tall - axis * 0.02],
                &[0.02, 0.014, 0.0],
                4,
                1.0,
                rgb(236, 226, 200),
            );
            let t = 0.36 + 0.6 * f;
            let root = ramus(t, s) + jaw_up * 0.08;
            let tall = 0.045 + 0.05 * (f * PI).sin() + 0.015 * rnd(k, 6);
            sweep(
                &mut p.bone,
                &[root, root + jaw_up * tall * 0.6, root + jaw_up * tall - jaw * 0.015],
                &[0.017, 0.012, 0.0],
                4,
                1.0,
                rgb(236, 226, 200),
            );
        }
    }
}

/// A mahogany case of minerals against the front wall at `x`: a panelled
/// base, a glazed cabinet lit from within, glass shelves of specimens.
fn mineral_case(p: &mut Parts, x: f32, which: usize, d: Detail) {
    let (half, front, back) = (1.0f32, HZ - CASE, HZ - 0.02);
    let (sill, top) = (0.8f32, 2.32f32);
    let mid = (front + back) / 2.0;
    // The base, with panels and a brass plate.
    p.wood.cuboid(
        vec3(x, sill / 2.0, mid),
        vec3(2.0 * half, sill, CASE),
        0.0,
        tone(WOOD, 0.85),
        1.0,
    );
    p.wood.cuboid(
        vec3(x, 0.05, mid - 0.02),
        vec3(2.0 * half + 0.06, 0.1, CASE + 0.04),
        0.0,
        tone(WOOD, 0.7),
        1.0,
    );
    p.wood.cuboid(
        vec3(x, sill - 0.02, mid - 0.02),
        vec3(2.0 * half + 0.06, 0.05, CASE + 0.05),
        0.0,
        WOOD,
        1.0,
    );
    for s in if d.medium { [-1.0f32, 1.0].as_slice() } else { [].as_slice() } {
        let c = vec3(x + s * 0.5, 0.43, front - 0.008);
        for (w, h) in [(0.4f32, 0.012f32), (0.012, 0.25)] {
            for e in [-1.0f32, 1.0] {
                let off = if w > h { vec3(0.0, e * 0.25, 0.0) } else { vec3(e * 0.4, 0.0, 0.0) };
                p.wood.cuboid(c + off, vec3(w * 2.0, h * 2.0, 0.016), 0.0, WOOD, 1.0);
            }
        }
    }
    plate(p, vec3(x, 0.44, front - 0.004), -Vec3::Z, 0.3, 0.1);
    // The cabinet: posts, a cornice, a cloth back and floor.
    for s in [-1.0f32, 0.0, 1.0] {
        let w = if s == 0.0 { 0.035 } else { 0.06 };
        p.wood.cuboid(
            vec3(x + s * (half - 0.03), (sill + top) / 2.0, front + 0.03),
            vec3(w, top - sill, 0.06),
            0.0,
            WOOD,
            1.0,
        );
    }
    p.wood.cuboid(
        vec3(x, top + 0.07, mid - 0.02),
        vec3(2.0 * half + 0.1, 0.14, CASE + 0.08),
        0.0,
        WOOD,
        1.0,
    );
    p.wood.cuboid(
        vec3(x, top + 0.17, mid - 0.02),
        vec3(2.0 * half + 0.18, 0.06, CASE + 0.14),
        0.0,
        tone(WOOD, 0.85),
        1.0,
    );
    p.wood.cuboid(vec3(x, sill + 0.03, front + 0.03), vec3(2.0 * half, 0.06, 0.06), 0.0, WOOD, 1.0);
    for s in [-1.0f32, 1.0] {
        p.wood.cuboid(
            vec3(x + s * (half - 0.015), (sill + top) / 2.0, mid),
            vec3(0.03, top - sill, CASE - 0.04),
            0.0,
            tone(WOOD, 0.8),
            1.0,
        );
    }
    let cloth = [rgb(30, 62, 70), rgb(70, 30, 36), rgb(44, 50, 84)][which % 3];
    let lining = |mb: &mut MeshBuilder, origin: Vec3, u: Vec3, v: Vec3| {
        mb.grid(origin, u, v, 6, 4, cloth, 1.0);
    };
    lining(&mut p.plain, vec3(x - half, sill, back), Vec3::X * 2.0 * half, Vec3::Y * (top - sill));
    lining(&mut p.plain, vec3(x - half, sill + 0.062, front), Vec3::X * 2.0 * half, Vec3::Z * CASE);
    // The lamp under the cornice, and the glass.
    p.glow.cuboid(
        vec3(x, top - 0.015, front + 0.12),
        vec3(2.0 * half - 0.2, 0.02, 0.05),
        0.0,
        rgb(255, 232, 186),
        1.0,
    );
    p.halos.push((vec3(x, top - 0.1, front + 0.1), 0.5, Color::new(1.0, 0.82, 0.55, 0.14)));
    let pane = Color::new(0.75, 0.9, 1.0, 0.1);
    p.glass.grid(
        vec3(x - half, sill + 0.06, front + 0.012),
        Vec3::X * 2.0 * half,
        Vec3::Y * (top - sill - 0.06),
        4,
        3,
        pane,
        1.0,
    );
    let shelf = 1.56f32;
    p.glass.cuboid(
        vec3(x, shelf, mid + 0.03),
        vec3(2.0 * half - 0.08, 0.012, CASE - 0.16),
        0.0,
        Color::new(0.7, 0.9, 0.95, 0.3),
        1.0,
    );

    // The specimens: crystals, geodes, polished spheres, cubes of pyrite.
    let colors = [
        rgb(150, 70, 210),
        rgb(240, 240, 250),
        rgb(40, 190, 110),
        rgb(250, 190, 40),
        rgb(240, 110, 150),
        rgb(40, 110, 230),
        rgb(230, 90, 40),
        rgb(90, 220, 220),
    ];
    let per_shelf = if d.medium { 5 } else { 3 };
    for (row, y) in [sill + 0.062, shelf + 0.006].into_iter().enumerate() {
        for k in 0..per_shelf {
            let i = which * 16 + row * 8 + k;
            let fx = (k as f32 + 0.5) / per_shelf as f32 * 2.0 - 1.0;
            let at = vec3(x + fx * (half - 0.14), y, mid + 0.06 + 0.06 * (rnd(i, 1) - 0.5));
            let color = colors[(i * 3 + which) % colors.len()];
            let size = 0.2 + 0.1 * rnd(i, 2);
            match (i + row) % 4 {
                0 | 3 => crystals(&mut p.gems, at, size, color, i as u32 * 7 + 3, d),
                1 => {
                    // A geode: a rough shell cut open on a hollow of crystal.
                    let r = size * 0.5;
                    let first = p.gems.len();
                    ball(
                        &mut p.gems,
                        at + Vec3::Y * r * 0.9,
                        vec3(r, r * 0.9, r * 0.5),
                        d.segs,
                        rgb(84, 76, 70),
                    );
                    ball(
                        &mut p.gems,
                        at + vec3(0.0, r * 0.9, -r * 0.42),
                        vec3(r * 0.8, r * 0.7, r * 0.14),
                        d.segs,
                        color,
                    );
                    turn(&mut p.gems, first, at, Quat::from_rotation_y(0.5 * (rnd(i, 4) - 0.5)));
                }
                _ => {
                    if (i / 4).is_multiple_of(2) {
                        // A polished sphere on a little brass ring.
                        let r = size * 0.36;
                        ball(&mut p.gems, at + Vec3::Y * (r + 0.02), Vec3::splat(r), d.segs, color);
                        p.brass.lathe(at, &[(0.0, r * 0.6), (0.025, r * 0.5)], 8, BRASS_C);
                    } else {
                        // Pyrite: golden cubes grown into each other.
                        for c in 0..3 {
                            let e = size * (0.2 - 0.045 * c as f32);
                            let q = Quat::from_euler(
                                EulerRot::YXZ,
                                0.7 * c as f32 + rnd(i, 5),
                                0.3 * c as f32,
                                0.2,
                            );
                            obox(
                                &mut p.gems,
                                at + vec3((c as f32 - 1.0) * size * 0.2, e * 0.95, 0.0),
                                q * Vec3::X * e,
                                q * Vec3::Y * e,
                                q * Vec3::Z * e,
                                rgb(226, 190, 96),
                            );
                        }
                    }
                }
            }
            if d.high {
                // Its label.
                let card = at + vec3(0.0, 0.02, -0.2);
                let (side, up) = (Vec3::X * 0.045, vec3(0.0, 0.02, 0.012));
                face(
                    &mut p.plain,
                    [card - side - up, card + side - up, card + side + up, card - side + up],
                    vec3(0.0, 0.5, -1.0),
                    rgb(232, 226, 206),
                    1.0,
                );
            }
        }
    }
}

/// A cluster of crystals on a bit of rock: six-sided points leaning apart.
fn crystals(mb: &mut MeshBuilder, at: Vec3, size: f32, color: Color, seed: u32, d: Detail) {
    ball(
        mb,
        at + Vec3::Y * size * 0.08,
        vec3(size * 0.42, size * 0.14, size * 0.3),
        6,
        rgb(96, 88, 80),
    );
    let count = if d.high { 6 } else { 4 };
    for k in 0..count {
        let a = rnd(k, seed) * TAU;
        let lean = if k == 0 { 0.08 } else { 0.25 + 0.6 * rnd(k, seed + 1) };
        let dir = vec3(a.cos() * lean, 1.0, a.sin() * lean * 0.6).normalize();
        let long = size * if k == 0 { 1.1 } else { 0.45 + 0.5 * rnd(k, seed + 2) };
        let r = size * (0.09 + 0.05 * rnd(k, seed + 3));
        let base = at + vec3(a.cos(), 0.2, a.sin() * 0.6) * size * 0.16;
        sweep(
            mb,
            &[base, base + dir * long * 0.78, base + dir * long],
            &[r, r * 0.92, 0.0],
            5,
            1.0,
            tone(color, 0.75 + 0.45 * rnd(k, seed + 4)),
        );
    }
}

/// The end of the hall at +X: the skull of a great horned dinosaur, with
/// its frill, on a plinth before a painted niche.
fn horned_skull(p: &mut Parts, d: Detail) {
    // The niche: a dark panel in a stone frame, and the plinth.
    let x = HX - 0.01;
    p.plain.grid(
        vec3(x, 0.5, -1.02),
        vec3(0.0, 0.0, 2.04),
        vec3(0.0, 2.1, 0.0),
        5,
        5,
        rgb(60, 104, 106),
        1.0,
    );
    for s in [-1.0f32, 1.0] {
        p.stone.cuboid(vec3(HX - 0.04, 1.55, s * 1.08), vec3(0.08, 2.1, 0.12), 0.0, STONE, 0.5);
    }
    p.stone.cuboid(vec3(HX - 0.04, 2.63, 0.0), vec3(0.08, 0.12, 2.28), 0.0, STONE, 0.5);
    p.stone.cuboid(vec3(4.86, 0.25, 0.0), vec3(1.2, 0.5, 2.0), 0.0, STONE, 0.5);
    p.plain.cuboid(vec3(4.86, 0.05, 0.0), vec3(1.26, 0.1, 2.06), 0.0, VERDE, 1.0);
    p.stone.cuboid(vec3(4.86, 0.48, 0.0), vec3(1.28, 0.05, 2.08), 0.0, STONE, 0.5);
    plate(p, vec3(4.255, 0.27, 0.0), -Vec3::X, 0.5, 0.15);
    // The skull: a great frill, a horn over each eye and one on the nose,
    // a hooked beak.
    let c = vec3(4.88, 1.3, 0.0);
    let first = p.bone.len();
    let frill = c + vec3(0.3, 0.4, 0.0);
    ball(&mut p.bone, frill, vec3(0.055, 0.64, 0.74), d.segs + 4, BONE);
    for s in [-1.0f32, 1.0] {
        // The two shallow windows of the frill.
        ball(
            &mut p.bone,
            frill + vec3(-0.045, 0.16, s * 0.3),
            vec3(0.02, 0.24, 0.17),
            10,
            tone(BONE, 0.62),
        );
    }
    // The knobs along its edge.
    let knobs = if d.medium { 13 } else { 7 };
    for k in 0..knobs {
        let a = (k as f32 / (knobs - 1) as f32 - 0.5) * PI * 1.5;
        let rim = vec3(0.0, a.cos() * 0.64, a.sin() * 0.74);
        sweep(
            &mut p.bone,
            &[frill + rim * 0.96, frill + rim * 1.1],
            &[0.05, 0.0],
            5,
            1.0,
            tone(BONE, 0.95),
        );
    }
    turn(&mut p.bone, first, frill - Vec3::Y * 0.5, Quat::from_rotation_z(-0.5));
    let out = vec3(-0.2, 0.98, 0.0);
    loft(
        &mut p.bone,
        &[
            (c + vec3(0.3, 0.12, 0.0), 0.1, 0.1, 0.1),
            (c + vec3(0.22, 0.1, 0.0), 0.3, 0.22, 0.2),
            (c + vec3(-0.1, 0.04, 0.0), 0.26, 0.2, 0.2),
            (c + vec3(-0.45, -0.08, 0.0), 0.16, 0.16, 0.17),
            (c + vec3(-0.68, -0.2, 0.0), 0.08, 0.1, 0.12),
            (c + vec3(-0.79, -0.34, 0.0), 0.015, 0.02, 0.03),
        ],
        (Vec3::Z, out),
        d.segs,
        BONE,
    );
    // The lower jaw, and the nose horn.
    sweep(
        &mut p.bone,
        &[
            c + vec3(0.2, -0.2, 0.0),
            c + vec3(-0.2, -0.27, 0.0),
            c + vec3(-0.55, -0.33, 0.0),
            c + vec3(-0.7, -0.4, 0.0),
        ],
        &[0.07, 0.085, 0.06, 0.0],
        d.segs.min(10),
        2.2,
        tone(BONE, 0.93),
    );
    sweep(
        &mut p.bone,
        &[c + vec3(-0.5, 0.02, 0.0), c + vec3(-0.56, 0.2, 0.0), c + vec3(-0.64, 0.36, 0.0)],
        &[0.075, 0.05, 0.0],
        8,
        1.0,
        rgb(238, 228, 200),
    );
    for s in [-1.0f32, 1.0] {
        ball(&mut p.bone, c + vec3(-0.12, 0.05, s * 0.252), vec3(0.065, 0.075, 0.02), 8, HOLE);
        ball(&mut p.bone, c + vec3(-0.52, -0.1, s * 0.125), vec3(0.075, 0.05, 0.02), 8, HOLE);
        // A long horn over the eye, and a small one on the cheek.
        let root = c + vec3(-0.06, 0.2, s * 0.19);
        let n = if d.high { 10 } else { 5 };
        let line: Vec<Vec3> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                root + vec3(-t, 0.62 * t.powf(0.75) + 0.06 * (t * PI).sin(), s * 0.2 * t)
            })
            .collect();
        let radii: Vec<f32> =
            (0..=n).map(|k| 0.09 * (1.0 - (k as f32 / n as f32).powf(1.4))).collect();
        sweep(&mut p.bone, &line, &radii, d.segs.min(10), 1.0, rgb(238, 228, 200));
        sweep(
            &mut p.bone,
            &[c + vec3(0.06, -0.1, s * 0.26), c + vec3(0.08, -0.26, s * 0.4)],
            &[0.07, 0.0],
            6,
            1.0,
            BONE,
        );
        rod(
            &mut p.iron,
            vec3(c.x - 0.3, 0.5, s * 0.1),
            c + vec3(-0.3, -0.26, s * 0.1),
            0.016,
            5,
            IRON,
        );
    }
    rod(&mut p.iron, vec3(c.x + 0.3, 0.5, 0.0), c + vec3(0.3, 0.0, 0.0), 0.03, 6, IRON);
    // A spot on the wall above it.
    spot(p, vec3(HX - 0.06, 2.86, 0.0), vec3(-0.5, -0.86, 0.0));
    // Posts and a rope before it.
    let posts = [vec3(3.08, 0.0, -1.35), vec3(3.08, 0.0, 0.0), vec3(3.08, 0.0, 1.35)];
    for (k, &at) in posts.iter().enumerate() {
        post(p, at, d);
        if k > 0 {
            rope(p, posts[k - 1], at, d);
        }
    }
}

/// A small brass spotlight on an arm, shining along `dir`.
fn spot(p: &mut Parts, at: Vec3, dir: Vec3) {
    let dir = dir.normalize();
    let head = at + dir * 0.2;
    rod(&mut p.brass, at, head, 0.012, 5, BRASS_C);
    sweep(&mut p.brass, &[head, head + dir * 0.12], &[0.035, 0.06], 8, 1.0, BRASS_C);
    let first = p.glow.len();
    crate::room::disc_facing(&mut p.glow, head + dir * 0.121, dir, 0.052, 8, rgb(255, 232, 180));
    let _ = first;
    p.halos.push((head + dir * 0.14, 0.24, Color::new(1.0, 0.84, 0.56, 0.3)));
}

/// The skeleton of a pterosaur hung from the roof by wires, gliding
/// towards +X with its wings spread across the hall.
fn pterosaur(p: &mut Parts, at: Vec3, d: Detail) {
    let segs = 5;
    let b = tone(BONE, 1.05);
    // The body: a short backbone, ribs, hips.
    let spine: Vec<Vec3> = (0..=6)
        .map(|k| at + vec3(-0.34 + k as f32 * 0.1, 0.02 * (k as f32 - 3.0).abs(), 0.0))
        .collect();
    sweep(&mut p.bone, &spine, &[0.012, 0.02, 0.024, 0.026, 0.026, 0.024, 0.02], segs, 1.0, b);
    for &c in &spine[2..6] {
        for s in [-1.0f32, 1.0] {
            sweep(
                &mut p.bone,
                &[c, c + vec3(-0.02, -0.06, s * 0.09), c + vec3(-0.04, -0.17, s * 0.07)],
                &[0.009, 0.008, 0.005],
                4,
                1.0,
                b,
            );
        }
    }
    // The neck and the long beaked skull with its crest.
    let neck = [at + vec3(0.26, 0.02, 0.0), at + vec3(0.42, 0.1, 0.0), at + vec3(0.54, 0.2, 0.0)];
    sweep(&mut p.bone, &neck, &[0.022, 0.02, 0.02], segs, 1.0, b);
    let head = neck[2];
    let beak = vec3(0.97, -0.24, 0.0).normalize();
    sweep(
        &mut p.bone,
        &[head - beak * 0.06, head + beak * 0.05, head + beak * 0.3, head + beak * 0.78],
        &[0.02, 0.05, 0.034, 0.0],
        6,
        1.5,
        b,
    );
    sweep(
        &mut p.bone,
        &[
            head + beak * 0.02 - Vec3::Y * 0.05,
            head + beak * 0.3 - Vec3::Y * 0.085,
            head + beak * 0.7 - Vec3::Y * 0.1,
        ],
        &[0.016, 0.014, 0.0],
        4,
        1.0,
        b,
    );
    sweep(
        &mut p.bone,
        &[head + vec3(0.0, 0.03, 0.0), head + vec3(-0.2, 0.12, 0.0), head + vec3(-0.44, 0.16, 0.0)],
        &[0.03, 0.02, 0.0],
        4,
        2.2,
        b,
    );
    ball(&mut p.bone, head + beak * 0.07 + Vec3::Y * 0.012, vec3(0.03, 0.03, 0.056), 8, HOLE);
    // The wings: arm, forearm, and the one long finger that carried the
    // membrane; three small claws at the wrist.
    let shoulder = at + vec3(0.2, 0.0, 0.0);
    for s in [-1.0f32, 1.0] {
        let z = |v: Vec3| vec3(v.x, v.y, v.z * s);
        let elbow = shoulder + z(vec3(-0.06, 0.07, 0.34));
        let wrist = shoulder + z(vec3(0.2, 0.1, 0.8));
        let knuckle = shoulder + z(vec3(0.1, 0.06, 1.2));
        let tip = shoulder + z(vec3(-0.5, -0.12, 2.0));
        bone(&mut p.bone, shoulder + z(vec3(0.0, 0.0, 0.05)), elbow, 0.018, segs, b);
        bone(&mut p.bone, elbow, wrist, 0.014, segs, b);
        bone(&mut p.bone, wrist, knuckle, 0.012, segs, b);
        let mid = knuckle.lerp(tip, 0.5) + vec3(0.05, 0.03, 0.0);
        sweep(&mut p.bone, &[knuckle, mid, tip], &[0.012, 0.009, 0.003], 4, 1.0, b);
        for k in 0..3 {
            let claw = wrist + vec3(0.1 + 0.02 * k as f32, -0.02, (k as f32 - 1.0) * 0.03);
            sweep(&mut p.bone, &[wrist, claw], &[0.006, 0.0], 4, 1.0, b);
        }
        // A leg trailing behind.
        let hip = at + z(vec3(-0.3, -0.02, 0.05));
        let knee = hip + z(vec3(-0.2, -0.05, 0.14));
        let foot = knee + z(vec3(-0.3, -0.02, -0.04));
        bone(&mut p.bone, hip, knee, 0.012, segs, b);
        bone(&mut p.bone, knee, foot, 0.009, segs, b);
        // The wires it hangs by.
        let wire = rgb(120, 126, 136);
        rod(&mut p.iron, wrist, vec3(wrist.x, CEIL + 0.9, wrist.z * 0.9), 0.003, 3, wire);
        if d.high {
            rod(
                &mut p.iron,
                tip.lerp(knuckle, 0.4),
                vec3(tip.x + 0.2, CEIL, tip.z.clamp(-3.0, 3.0)),
                0.003,
                3,
                wire,
            );
        }
    }
    rod(&mut p.iron, at, vec3(at.x, CEIL + RISE - 0.02, 0.0), 0.003, 3, rgb(120, 126, 136));
}

/// A great globe in a mahogany cradle with a brass meridian.
fn great_globe(p: &mut Parts, globe: &mut MeshBuilder, at: Vec3, d: Detail) {
    let r = 0.46;
    let c = at + Vec3::Y * 1.02;
    let first = globe.len();
    ball(globe, c, Vec3::splat(r), if d.high { 28 } else { 16 }, WHITE);
    let tilt = Quat::from_rotation_z(0.41) * Quat::from_rotation_y(2.2);
    turn(globe, first, c, tilt);
    let axis = tilt * Vec3::Y;
    ring(&mut p.brass, c, axis, Vec3::Z, r + 0.035, 0.014, BRASS_C);
    for s in [-1.0f32, 1.0] {
        ball(&mut p.brass, c + axis * s * (r + 0.035), Vec3::splat(0.03), 8, BRASS_C);
    }
    // The horizon ring and the turned legs.
    let n = if d.high { 24 } else { 12 };
    p.wood.lathe(
        c - Vec3::Y * 0.03,
        &[(0.0, r + 0.05), (0.0, r + 0.17), (0.05, r + 0.17), (0.05, r + 0.05)],
        n,
        WOOD,
    );
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + 0.6;
        let dir = vec3(a.cos(), 0.0, a.sin());
        p.wood.lathe(
            at + dir * (r + 0.1),
            &[(0.0, 0.035), (0.08, 0.05), (0.14, 0.03), (0.5, 0.042), (0.86, 0.028), (0.99, 0.045)],
            8,
            WOOD,
        );
        rod(&mut p.wood, at + dir * (r + 0.1) + Vec3::Y * 0.2, at + Vec3::Y * 0.3, 0.022, 5, WOOD);
    }
    p.wood.lathe(
        at + Vec3::Y * 0.26,
        &[(0.0, 0.1), (0.05, 0.12), (0.09, 0.05), (0.26, 0.03)],
        10,
        WOOD,
    );
    p.brass.lathe(at + Vec3::Y * 0.5, &[(0.0, 0.03), (0.04, 0.05), (0.055, 0.02)], 8, BRASS_C);
}

/// An armillary sphere of brass rings on a stone pedestal.
fn armillary(p: &mut Parts, at: Vec3, d: Detail) {
    pedestal(p, at, 0.5, 0.9);
    let c = at + Vec3::Y * 1.47;
    p.brass.lathe(
        at + Vec3::Y * 0.9,
        &[
            (0.0, 0.16),
            (0.03, 0.16),
            (0.05, 0.05),
            (0.12, 0.03),
            (0.16, 0.05),
            (0.2, 0.025),
            (0.26, 0.02),
        ],
        d.segs,
        BRASS_C,
    );
    let tilt = Quat::from_rotation_x(0.42);
    let (ax, ay, az) = (tilt * Vec3::X, tilt * Vec3::Y, tilt * Vec3::Z);
    let r = 0.3;
    ring(&mut p.brass, c, ax, ay, r, 0.011, BRASS_C);
    ring(&mut p.brass, c, az, ay, r, 0.011, BRASS_C);
    ring(&mut p.brass, c, ax, az, r, 0.016, BRASS_C);
    if d.medium {
        for s in [-1.0f32, 1.0] {
            ring(&mut p.brass, c + ay * s * r * 0.4, ax, az, r * 0.916, 0.007, BRASS_C);
        }
        // The band of the zodiac, askew.
        let q = tilt * Quat::from_rotation_x(0.41);
        ring(&mut p.brass, c, q * Vec3::X, q * Vec3::Z, r * 0.97, 0.02, tone(BRASS_C, 0.85));
    }
    ring(&mut p.brass, c, Vec3::X, Vec3::Z, r + 0.03, 0.013, tone(BRASS_C, 0.9));
    rod(&mut p.brass, c - ay * (r + 0.07), c + ay * (r + 0.07), 0.007, 4, BRASS_C);
    ball(&mut p.gems, c, Vec3::splat(0.05), 10, rgb(60, 110, 150));
    for s in [-1.0f32, 1.0] {
        rod(
            &mut p.brass,
            at + Vec3::Y * 1.14,
            c + vec3(s * (r + 0.03), 0.0, 0.0),
            0.009,
            4,
            BRASS_C,
        );
    }
}

/// A meteorite under a glass cover on a pedestal.
fn meteorite(p: &mut Parts, at: Vec3, d: Detail) {
    pedestal(p, at, 0.5, 0.95);
    plate(p, at + vec3(0.251, 0.55, 0.0), Vec3::X, 0.26, 0.1);
    let c = at + Vec3::Y * 1.17;
    let first = p.iron.len();
    ball(&mut p.iron, c, vec3(0.19, 0.14, 0.15), d.segs + 2, rgb(62, 50, 44));
    // Pitted and lumpy, as iron from the sky is.
    for v in &mut p.iron.vertices[first..] {
        let q = (v.position - c) * 9.0;
        let k = 0.8 + 0.4 * noise(q.x + q.z * 0.7 + 20.0, q.y + q.z + 20.0, 64, 77);
        v.position = c + (v.position - c) * k;
        let s = (0.6 + 0.6 * k).min(1.3);
        for ch in v.color.iter_mut().take(3) {
            *ch = (*ch as f32 * s).min(255.0) as u8;
        }
    }
    p.brass.lathe(
        at + Vec3::Y * 0.95,
        &[(0.0, 0.07), (0.02, 0.07), (0.035, 0.03), (0.09, 0.02)],
        8,
        BRASS_C,
    );
    let pane = Color::new(0.75, 0.9, 1.0, 0.09);
    p.glass.cuboid(at + Vec3::Y * 1.22, vec3(0.5, 0.54, 0.5), 0.0, pane, 1.0);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let e = at + vec3(sx * 0.25, 0.95, sz * 0.25);
        rod(&mut p.brass, e, e + Vec3::Y * 0.54, 0.006, 4, BRASS_C);
    }
    spot(p, vec3(-HX + 0.06, 2.4, at.z), vec3(0.45, -0.9, 0.0));
}

/// The night guard's desk in the corner: a lamp with a green shade, the
/// log book, a flask, a torch, keys on a hook, and his chair.
fn guard_desk(p: &mut Parts, at: Vec3, d: Detail) {
    let top = 0.76;
    p.wood.cuboid(at + Vec3::Y * (top - 0.02), vec3(0.74, 0.04, 1.36), 0.0, WOOD, 1.0);
    for s in [-1.0f32, 1.0] {
        p.wood.cuboid(
            at + vec3(0.0, top / 2.0 - 0.02, s * 0.46),
            vec3(0.66, top - 0.04, 0.36),
            0.0,
            tone(WOOD, 0.85),
            1.0,
        );
        for k in 0..3 {
            let y = 0.16 + k as f32 * 0.2;
            p.wood.cuboid(at + vec3(0.335, y, s * 0.46), vec3(0.012, 0.16, 0.3), 0.0, WOOD, 1.0);
            ball(&mut p.brass, at + vec3(0.35, y, s * 0.46), Vec3::splat(0.014), 6, BRASS_C);
        }
    }
    p.wood.cuboid(at + vec3(-0.3, 0.45, 0.0), vec3(0.03, 0.5, 0.56), 0.0, tone(WOOD, 0.8), 1.0);
    // The lamp: a brass foot and stem, a long shade of green glass.
    let foot = at + vec3(-0.1, top, -0.25);
    p.brass.lathe(
        foot,
        &[(0.0, 0.085), (0.012, 0.085), (0.03, 0.03), (0.05, 0.015), (0.3, 0.012)],
        d.segs,
        BRASS_C,
    );
    let shade = foot + vec3(0.06, 0.33, 0.0);
    rod(&mut p.brass, foot + Vec3::Y * 0.3, shade, 0.01, 5, BRASS_C);
    let first = p.glow.len();
    ball(&mut p.glow, shade, vec3(0.085, 0.06, 0.17), d.segs, rgb(34, 150, 84));
    // Open underneath: the lower half is squashed flat and shows the bulb.
    for v in &mut p.glow.vertices[first..] {
        if v.position.y < shade.y {
            v.position.y = shade.y - 0.004;
            v.color = [255, 240, 196, 255];
        }
    }
    p.halos.push((shade - Vec3::Y * 0.03, 0.36, Color::new(0.8, 1.0, 0.62, 0.3)));
    // The log book, open, with a pen.
    let book = at + vec3(0.05, top + 0.012, 0.12);
    p.leather.cuboid(book, vec3(0.3, 0.02, 0.44), 0.0, rgb(70, 26, 22), 1.0);
    for s in [-1.0f32, 1.0] {
        p.plain.cuboid(
            book + vec3(0.0, 0.014, s * 0.105),
            vec3(0.27, 0.012, 0.2),
            0.0,
            rgb(236, 228, 204),
            1.0,
        );
    }
    if d.medium {
        rod(
            &mut p.iron,
            book + vec3(-0.05, 0.026, 0.02),
            book + vec3(0.07, 0.026, 0.16),
            0.005,
            4,
            rgb(30, 40, 90),
        );
        // A flask and its cup, a torch.
        let flask = at + vec3(-0.18, top, 0.5);
        p.iron.lathe(
            flask,
            &[(0.0, 0.04), (0.2, 0.04), (0.22, 0.03), (0.27, 0.03)],
            10,
            rgb(40, 90, 70),
        );
        p.brass.lathe(
            flask + Vec3::Y * 0.2,
            &[(0.0, 0.041), (0.07, 0.036), (0.075, 0.0)],
            10,
            rgb(200, 200, 205),
        );
        p.plain.lathe(
            at + vec3(0.02, top, 0.5),
            &[(0.0, 0.03), (0.07, 0.037), (0.07, 0.03), (0.01, 0.025)],
            10,
            rgb(226, 220, 205),
        );
        let torch = at + vec3(0.2, top + 0.025, -0.36);
        sweep(
            &mut p.iron,
            &[
                torch,
                torch + vec3(0.0, 0.0, 0.16),
                torch + vec3(0.0, 0.0, 0.18),
                torch + vec3(0.0, 0.0, 0.23),
            ],
            &[0.02, 0.02, 0.03, 0.034],
            8,
            1.0,
            rgb(30, 30, 34),
        );
    }
    // Keys on a board on the wall.
    let board = vec3(-HX + 0.02, 1.5, at.z + 0.1);
    p.wood.cuboid(board, vec3(0.03, 0.3, 0.5), 0.0, tone(WOOD, 0.9), 1.0);
    let keys = if d.medium { 5 } else { 0 };
    for k in 0..keys {
        let hook = board + vec3(0.03, 0.08, (k as f32 - 2.0) * 0.09);
        ball(&mut p.brass, hook, Vec3::splat(0.008), 5, BRASS_C);
        if k != 3 {
            ring(
                &mut p.brass,
                hook + vec3(0.004, -0.03, 0.0),
                Vec3::Y,
                Vec3::Z,
                0.022,
                0.003,
                BRASS_C,
            );
            p.brass.cuboid(
                hook + vec3(0.004, -0.09, 0.0),
                vec3(0.004, 0.08, 0.014),
                0.0,
                BRASS_C,
                1.0,
            );
        }
    }
    // The chair: a leather seat, a slatted back, turned towards the hall.
    let seat = at + vec3(0.72, 0.0, 0.08);
    let q = Quat::from_rotation_y(0.35);
    let first = (p.wood.len(), p.leather.len());
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let tall = if sx > 0.0 { 0.96 } else { 0.45 };
        p.wood.cuboid(
            seat + vec3(sx * 0.2, tall / 2.0, sz * 0.2),
            vec3(0.04, tall, 0.04),
            0.0,
            WOOD,
            1.0,
        );
    }
    p.wood.cuboid(seat + Vec3::Y * 0.43, vec3(0.46, 0.04, 0.46), 0.0, WOOD, 1.0);
    p.leather.cuboid(seat + Vec3::Y * 0.47, vec3(0.4, 0.05, 0.4), 0.0, rgb(52, 74, 54), 1.0);
    for y in [0.66f32, 0.8, 0.93] {
        p.wood.cuboid(seat + vec3(0.2, y, 0.0), vec3(0.025, 0.07, 0.4), 0.0, WOOD, 1.0);
    }
    turn(&mut p.wood, first.0, seat, q);
    turn(&mut p.leather, first.1, seat, q);
}

/// The end of the hall at -X: a great fossil slab in a frame under picture
/// lights, smaller frames of butterflies, ammonites and trilobites.
fn far_wall(p: &mut Parts, d: Detail) {
    let x = -HX;
    framed(p, vec3(x, 1.72, 0.0), Vec3::X, (2.2, 0.75), Rect::new(0.0, 0.5, 1.0, 0.3), 0.08);
    plate(p, vec3(x, 1.1, 0.0), Vec3::X, 0.5, 0.14);
    for z in [-0.6f32, 0.6] {
        // A brass picture light on an arm over the frame.
        let arm = vec3(x + 0.02, 2.26, z);
        sweep(
            &mut p.brass,
            &[arm, arm + vec3(0.14, 0.1, 0.0), arm + vec3(0.3, 0.06, 0.0)],
            &[0.012, 0.01, 0.01],
            5,
            1.0,
            BRASS_C,
        );
        rod(
            &mut p.brass,
            arm + vec3(0.3, 0.06, -0.3),
            arm + vec3(0.3, 0.06, 0.3),
            0.03,
            8,
            BRASS_C,
        );
        p.glow.cuboid(
            arm + vec3(0.3, 0.032, 0.0),
            vec3(0.03, 0.006, 0.54),
            0.0,
            rgb(255, 232, 180),
            1.0,
        );
        p.halos.push((arm + vec3(0.3, 0.0, 0.0), 0.3, Color::new(1.0, 0.84, 0.56, 0.22)));
    }
    // On the front wall, between and beside the cases.
    let z = HZ;
    framed(p, vec3(-4.6, 1.75, z), -Vec3::Z, (0.8, 0.8), Rect::new(0.0, 0.0, 0.5, 0.5), 0.05);
    framed(p, vec3(4.6, 1.3, z), -Vec3::Z, (0.72, 0.72), Rect::new(0.5, 0.0, 0.5, 0.5), 0.05);
    framed(p, vec3(4.6, 2.12, z), -Vec3::Z, (0.72, 0.29), Rect::new(0.0, 0.8, 0.5, 0.2), 0.04);
    // On the back wall, over the dinosaur's tail and beyond its head.
    let z = -HZ;
    framed(p, vec3(4.6, 2.05, z), Vec3::Z, (0.7, 0.7), Rect::new(0.0, 0.0, 0.5, 0.5), 0.05);
    let _ = d;
}

/// Benches with leather tops for the visitors.
fn benches(p: &mut Parts, d: Detail) {
    let bench = |p: &mut Parts, c: Vec3, along: Vec3| {
        let across = Vec3::Y.cross(along);
        let size = |l: f32, h: f32, w: f32| (along * l + Vec3::Y * h + across * w).abs();
        p.wood.cuboid(c + Vec3::Y * 0.36, size(1.5, 0.06, 0.46), 0.0, WOOD, 1.0);
        p.leather.cuboid(c + Vec3::Y * 0.42, size(1.44, 0.07, 0.4), 0.0, rgb(92, 30, 28), 1.0);
        for s in [-1.0f32, 1.0] {
            p.wood.cuboid(
                c + along * s * 0.62 + Vec3::Y * 0.165,
                size(0.07, 0.33, 0.4),
                0.0,
                tone(WOOD, 0.85),
                1.0,
            );
        }
        p.wood.cuboid(c + Vec3::Y * 0.12, size(1.2, 0.04, 0.05), 0.0, tone(WOOD, 0.85), 1.0);
        if d.high {
            // Buttons along the leather.
            for k in 0..5 {
                let at = c + along * (k as f32 - 2.0) * 0.28 + Vec3::Y * 0.456;
                ball(&mut p.leather, at, vec3(0.016, 0.006, 0.016), 6, rgb(60, 18, 18));
            }
        }
    };
    bench(p, vec3(-4.2, 0.0, 0.0), Vec3::Z);
    bench(p, vec3(-1.37, 0.0, 2.78), Vec3::X);
    bench(p, vec3(1.37, 0.0, 2.78), Vec3::X);
}

/// The lamp over the table: three brass picture lights on a brass rail
/// hung from the skylight's ridge.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High { 16 } else { 8 };
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let half = reach + 0.42;
    let rail = LAMP_Y + 0.4;
    for z in [-0.045f32, 0.045] {
        rod(&mut brass, vec3(-half, rail, z), vec3(half, rail, z), 0.011, 6, BRASS_C);
    }
    for s in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(s * half, rail, 0.0), vec3(0.03, 0.03, 0.07), 10, BRASS_C);
    }
    for x in lamp_xs(reach) {
        // The hood: half a barrel of brass over a glowing tube, with its
        // ends closed.
        let (r, long) = (0.085f32, 0.15f32);
        let n = segs / 2;
        let first = brass.len() as u16;
        for k in 0..=n {
            let a = k as f32 / n as f32 * PI;
            let d = vec3(0.0, a.sin(), a.cos());
            for s in [-1.0f32, 1.0] {
                brass.push(vec3(x + s * long, LAMP_Y, 0.0) + d * r, Vec2::ZERO, d, BRASS_C);
            }
        }
        for k in 0..n as u16 {
            let a = first + k * 2;
            brass.indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        for s in [-1.0f32, 1.0] {
            let c = brass.push(vec3(x + s * long, LAMP_Y, 0.0), Vec2::ZERO, Vec3::X * s, BRASS_C);
            for k in 0..=n {
                let a = k as f32 / n as f32 * PI;
                brass.push(
                    vec3(x + s * long, LAMP_Y + a.sin() * r, a.cos() * r),
                    Vec2::ZERO,
                    Vec3::X * s,
                    BRASS_C,
                );
            }
            for k in 0..n as u16 {
                brass.indices.extend_from_slice(&[c, c + 1 + k, c + 2 + k]);
            }
        }
        glow.quad(
            [
                vec3(x - long, LAMP_Y + 0.004, -r),
                vec3(x + long, LAMP_Y + 0.004, -r),
                vec3(x + long, LAMP_Y + 0.004, r),
                vec3(x - long, LAMP_Y + 0.004, r),
            ],
            [Vec2::ZERO; 4],
            rgb(255, 244, 214),
        );
        rod(
            &mut glow,
            vec3(x - long * 0.9, LAMP_Y + 0.02, 0.0),
            vec3(x + long * 0.9, LAMP_Y + 0.02, 0.0),
            0.018,
            6,
            rgb(255, 250, 232),
        );
        // Two swan necks from the rail to the hood.
        for s in [-1.0f32, 1.0] {
            let top = vec3(x + s * 0.09, rail, 0.0);
            sweep(
                &mut brass,
                &[
                    top,
                    top + vec3(0.0, -0.08, 0.09),
                    top + vec3(0.0, -0.22, 0.1),
                    vec3(x + s * 0.09, LAMP_Y + r + 0.02, 0.03),
                    vec3(x + s * 0.09, LAMP_Y + r - 0.005, 0.0),
                ],
                &[0.009; 5],
                5,
                1.0,
                BRASS_C,
            );
            ball(&mut brass, top, Vec3::splat(0.022), 8, BRASS_C);
        }
    }
    // The rods, with a knop each, up to the ridge of the skylight.
    for x in [-half * 0.66, half * 0.66] {
        rod(&mut brass, vec3(x, rail, 0.0), vec3(x, CEIL + RISE - 0.04, 0.0), 0.008, 6, BRASS_C);
        ball(&mut brass, vec3(x, rail, 0.0), Vec3::splat(0.028), 10, BRASS_C);
        ball(&mut brass, vec3(x, rail + 0.5, 0.0), vec3(0.02, 0.04, 0.02), 10, BRASS_C);
    }
    kit.add(brass, None, Surface::lit(1.3, 80.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Pale limestone ashlar: six courses of long blocks with fine joints.
/// Tileable.
fn stone() -> Pixels {
    image(512, |u, v| {
        let row = (v * 6.0).floor();
        let fv = v * 6.0 - row;
        let x = u * 3.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let col = x.floor();
        let fu = x - col;
        let edge = (fu.min(1.0 - fu) / 3.0).min(fv.min(1.0 - fv) / 6.0);
        let joint = smooth(0.0, 0.0045, edge);
        let block = hash((col as i32).rem_euclid(3), row as i32, 31);
        let cloud = fbm(u * 6.0, v * 6.0, 6, 41, 4);
        let grain = fbm(u * 48.0, v * 48.0, 48, 43, 2);
        // Faint bedding lines along the blocks, a chamfer of light on top.
        let bed = ((v * 6.0 + cloud * 0.6) * 9.0 * PI).sin() * 0.012;
        let k = 0.84 + 0.1 * block + 0.12 * (cloud - 0.5) + 0.07 * (grain - 0.5) + bed;
        let chamfer = 0.06 * smooth(0.06, 0.0, fv) - 0.05 * smooth(0.94, 1.0, fv);
        let c = [0.86 * k + chamfer, 0.82 * k + chamfer, 0.73 * k + chamfer];
        to8(mix([0.4, 0.37, 0.33], c, joint))
    })
}

/// A polished marble floor, four squares a tile: cream fields with veins,
/// a thin ochre line set in each, dark green diamonds where they meet and
/// a small red or grey lozenge in the middle of each. Tileable.
fn marble() -> Pixels {
    image(512, |u, v| {
        let (x, y) = (u * 2.0, v * 2.0);
        let (cx, cy) = (x.floor(), y.floor());
        let (a, b) = (x - cx - 0.5, y - cy - 0.5);
        let warp = fbm(u * 4.0, v * 4.0, 4, 61, 4);
        let fine = fbm(u * 24.0, v * 24.0, 24, 67, 3);
        let vein = |k: f32, s: f32| {
            let w = (u * 3.0 * k + v * 2.0 * k + warp * 2.6 * s + fine * 0.2) * PI;
            (1.0 - w.sin().abs()).powf(9.0)
        };
        let veins = vein(1.0, 1.0) * 0.5 + vein(2.0, -1.3) * 0.25;
        let cream = mix([0.7, 0.67, 0.6], [0.48, 0.43, 0.36], veins * 0.7 + 0.25 * (warp - 0.5));
        let green = mix([0.07, 0.2, 0.15], [0.5, 0.66, 0.56], veins * 0.6);
        let red = mix([0.45, 0.13, 0.1], [0.8, 0.62, 0.52], veins * 0.5);
        let grey = mix([0.32, 0.34, 0.37], [0.75, 0.75, 0.74], veins * 0.6);
        let ochre = [0.7, 0.5, 0.2];
        let square = a.abs().max(b.abs());
        let corner = (0.5 - a.abs()) + (0.5 - b.abs());
        let middle = a.abs() + b.abs();
        let mut c = cream;
        if (0.39..0.405).contains(&square) {
            c = ochre;
        }
        if (cx + cy) as i32 % 2 == 0 {
            if middle < 0.1 {
                c = red;
            } else if middle < 0.113 {
                c = ochre;
            }
        } else if square < 0.36 {
            c = mix(cream, grey, 0.22);
        }
        if corner < 0.15 {
            c = green;
        } else if corner < 0.165 {
            c = ochre;
        }
        let joint = smooth(0.4985, 0.4955, square);
        to8(mix([0.25, 0.23, 0.2], c, 0.35 + 0.65 * joint))
    })
}

/// A plaster coffer: a stepped square recess with a rosette. Tileable.
fn coffer() -> Pixels {
    image(256, |u, v| {
        let (a, b) = ((u - 0.5).abs(), (v - 0.5).abs());
        let e = a.max(b);
        let step: f32 = if e > 0.44 {
            1.0
        } else if e > 0.38 {
            0.78
        } else if e > 0.33 {
            0.92
        } else {
            0.7
        };
        let r = (a * a + b * b).sqrt();
        let petals = 0.11 + 0.035 * ((b.atan2(a)) * 8.0).cos();
        let rose = if r < 0.04 {
            1.0
        } else if r < petals {
            0.95
        } else {
            0.0
        };
        let k = step.max(rose) * (0.94 + 0.08 * fbm(u * 8.0, v * 8.0, 8, 5, 3));
        to8([0.8 * k, 0.78 * k, 0.74 * k])
    })
}

/// The night through the skylight: deep blue, stars, thin clouds and a
/// full moon with its seas.
fn night_sky() -> Pixels {
    image_wh(512, 256, |u, v| {
        let (x, y) = (u * 2.0, v);
        let mut c = mix([0.015, 0.03, 0.09], [0.05, 0.09, 0.2], v);
        // Stars: one in some cells, of every brightness.
        let (gx, gy) = ((x * 90.0).floor(), (y * 90.0).floor());
        let h = hash(gx as i32, gy as i32, 9);
        if h > 0.93 {
            let (sx, sy) = (hash(gx as i32, gy as i32, 10), hash(gx as i32, gy as i32, 12));
            let dx = x * 90.0 - gx - 0.2 - 0.6 * sx;
            let dy = y * 90.0 - gy - 0.2 - 0.6 * sy;
            let s = (1.0 - (dx * dx + dy * dy).sqrt() * 3.4).max(0.0) * (h - 0.93) / 0.07;
            c = mix(c, [0.9, 0.93, 1.0], s * 1.4);
        }
        let (mx, my, mr) = (1.26, 0.56, 0.075);
        let dist = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
        let cloud = fbm(u * 6.0 + 3.0, v * 5.0, 64, 17, 5);
        let wisp = smooth(0.5, 0.78, cloud) * 0.5;
        let near = (1.0 - dist * 1.6).max(0.0);
        c = mix(c, [0.2 + 0.4 * near, 0.27 + 0.4 * near, 0.42 + 0.4 * near], wisp);
        // The moon's halo, then its disc.
        c = mix(c, [0.55, 0.68, 0.95], (1.0 - dist / 0.42).max(0.0).powi(3) * 0.6);
        if dist < mr + 0.004 {
            let seas = fbm((x - mx) * 22.0 + 7.0, (y - my) * 22.0 + 7.0, 64, 23, 4);
            let limb = 1.0 - 0.25 * (dist / mr).powi(3);
            let k = (0.78 + 0.3 * smooth(0.35, 0.6, seas)) * limb;
            let disc = [0.98 * k, 0.97 * k, 0.9 * k];
            c = mix(c, disc, smooth(mr + 0.004, mr - 0.002, dist));
        }
        to8(c)
    })
}

/// An old map for the globe: sepia seas, ochre lands, a graticule.
fn globe_map() -> Pixels {
    image_wh(256, 128, |u, v| {
        let land = fbm(u * 6.0, v * 3.0 + 9.0, 6, 87, 5) + 0.12 * (0.5 - (v - 0.5).abs());
        let shore = smooth(0.52, 0.55, land);
        let relief = fbm(u * 24.0, v * 12.0, 24, 91, 3);
        let sea = mix([0.5, 0.58, 0.5], [0.62, 0.66, 0.54], relief);
        let ground = mix(
            [0.74, 0.6, 0.34],
            [0.5, 0.42, 0.24],
            smooth(0.56, 0.7, land) + 0.3 * (relief - 0.5),
        );
        let mut c = mix(sea, ground, shore);
        let coast = smooth(0.03, 0.0, (land - 0.535).abs());
        c = mix(c, [0.25, 0.18, 0.1], coast * 0.7);
        let line = |t: f32, n: f32| smooth(0.035, 0.0, ((t * n).fract() - 0.5).abs() - 0.465);
        let grid = line(u, 12.0).max(line(v, 6.0));
        to8(mix(c, [0.3, 0.24, 0.16], grid * 0.45))
    })
}

/// The specimen atlas: a case of butterflies and an ammonite slab on top,
/// a long slab with the skeleton of a sea reptile under them, then a slab
/// of trilobites and a brass plate of engraved marks.
fn specimens() -> Pixels {
    image_wh_smooth(512, 512, |u, v| {
        let c = if v < 0.5 {
            if u < 0.5 { butterflies(u * 2.0, v * 2.0) } else { ammonites(u * 2.0 - 1.0, v * 2.0) }
        } else if v < 0.8 {
            sea_reptile(u * 3.3, (v - 0.5) / 0.3)
        } else if u < 0.5 {
            trilobites(u * 5.0, (v - 0.8) * 5.0)
        } else {
            brass_plate(u * 2.0 - 1.0, (v - 0.8) * 5.0)
        };
        to8(c)
    })
}

/// A rock slab's colour at a point: layered, mottled stone.
fn slab(u: f32, v: f32, seed: u32) -> [f32; 3] {
    let cloud = fbm(u * 5.0, v * 5.0, 64, seed, 4);
    let bed = ((v * 14.0 + cloud * 3.0) * PI).sin() * 0.03;
    let k = 0.85 + 0.3 * (cloud - 0.5) + bed;
    [0.7 * k, 0.63 * k, 0.5 * k]
}

/// Nine pinned butterflies on cream paper, each its own colours.
fn butterflies(u: f32, v: f32) -> [f32; 3] {
    let paper = 0.9 + 0.06 * fbm(u * 10.0, v * 10.0, 64, 3, 3);
    let mut c = [0.93 * paper, 0.9 * paper, 0.8 * paper];
    let (gx, gy) = ((u * 3.0).floor(), (v * 3.0).floor());
    let (a, b) = ((u * 3.0 - gx) * 2.0 - 1.0, (v * 3.0 - gy) * 2.0 - 1.0);
    let k = (gx + gy * 3.0) as usize;
    let palette = [
        ([0.1, 0.35, 0.85], [0.05, 0.05, 0.12]),
        ([0.95, 0.55, 0.1], [0.1, 0.06, 0.03]),
        ([0.95, 0.9, 0.5], [0.25, 0.2, 0.1]),
        ([0.2, 0.7, 0.55], [0.05, 0.1, 0.1]),
        ([0.85, 0.2, 0.2], [0.1, 0.03, 0.03]),
        ([0.95, 0.95, 0.92], [0.2, 0.2, 0.22]),
        ([0.55, 0.3, 0.75], [0.1, 0.05, 0.15]),
        ([0.5, 0.75, 0.2], [0.1, 0.15, 0.05]),
        ([0.9, 0.7, 0.75], [0.3, 0.1, 0.15]),
    ];
    let (wing, dark) = palette[k % 9];
    let scale = 0.8 + 0.2 * rnd(k, 3);
    let (x, y) = (a.abs() / scale, b / scale);
    let upper = ((x - 0.4) / 0.4).powi(2) + ((y + 0.2) / 0.36).powi(2);
    let lower = ((x - 0.3) / 0.28).powi(2) + ((y - 0.34) / 0.3).powi(2);
    let e = upper.min(lower);
    if e < 1.0 {
        let spots = ((x * 9.0).sin() * (y * 11.0 + k as f32).cos()).abs();
        let mut w = mix(wing, dark, smooth(0.62, 0.86, e));
        if e > 0.3 && spots > 0.8 {
            w = mix(w, [0.98, 0.95, 0.85], 0.7);
        }
        // The veins fan out from the body.
        let veins = ((y.atan2(x) * 9.0).sin()).abs();
        c = mix(w, dark, 0.35 * smooth(0.9, 1.0, veins));
    }
    if x < 0.045 && y.abs() < 0.5 {
        c = [0.1, 0.07, 0.05];
    }
    if (x * x + (y + 0.02).powi(2)) < 0.0008 {
        c = [0.8, 0.8, 0.82];
    }
    c
}

/// A slab with a great coiled ammonite and two small ones.
fn ammonites(u: f32, v: f32) -> [f32; 3] {
    let mut c = slab(u, v, 131);
    for (cx, cy, size, turn) in
        [(0.46f32, 0.5f32, 0.36f32, 0.4f32), (0.84, 0.17, 0.1, 2.0), (0.14, 0.86, 0.085, 4.0)]
    {
        let (x, y) = ((u - cx) / size, (v - cy) / size);
        let r = (x * x + y * y).sqrt().max(1e-4);
        let a = (y.atan2(x) + turn).rem_euclid(TAU);
        let b = 0.16f32;
        // On a spiral that grows `e^(b a)`: which whorl, and where across it.
        let l = (r.ln() - b * a) / (TAU * b);
        if l < -0.02 && r > 0.03 {
            let across = l.rem_euclid(1.0);
            let ribs = ((a + TAU * l.floor()) * 15.0).sin();
            let wall = smooth(0.0, 0.08, across.min(1.0 - across));
            let k = 0.55 + 0.25 * ribs * (0.4 + across) + 0.2 * across;
            let shell = [0.56 * k, 0.4 * k, 0.22 * k];
            c = mix([0.2, 0.14, 0.09], shell, wall);
        } else if r <= 0.03 {
            c = [0.3, 0.2, 0.12];
        }
    }
    c
}

/// A long slab with the skeleton of a sea reptile: a long snout, a great
/// eye, a backbone bent down into the tail, ribs and two paddles.
/// `u` runs 0..3.3 along it.
fn sea_reptile(u: f32, v: f32) -> [f32; 3] {
    let mut c = slab(u, v, 151);
    let dark = [0.14, 0.09, 0.05];
    let spine = |x: f32| 0.46 + 0.05 * (x * 1.4).sin() + (x - 2.72).max(0.0) * 0.62;
    let mut ink = 0.0f32;
    // The backbone: a row of round bones.
    if (0.9..3.12).contains(&u) {
        let k = ((u - 0.9) / 0.062).floor();
        let cx = 0.9 + (k + 0.5) * 0.062;
        let size = 0.03 * (1.0 - 0.6 * smooth(2.0, 3.1, cx));
        let dist = ((u - cx).powi(2) + (v - spine(cx)).powi(2)).sqrt();
        ink = ink.max(smooth(size, size - 0.008, dist));
        // The ribs: fine curved lines under the chest.
        if (0.95..2.05).contains(&u) {
            let long = 0.34 * ((u - 0.95) / 1.1 * PI).sin().max(0.0).powf(0.6);
            let below = v - spine(u);
            if below > 0.02 && below < long {
                let x = u + below * 0.25;
                let line = ((x / 0.062).fract() - 0.5).abs();
                ink = ink.max(smooth(0.13, 0.05, line) * 0.9);
            }
        }
    }
    // The skull: a long narrow snout, the ring of the eye.
    if (0.12..0.92).contains(&u) {
        let t = (u - 0.12) / 0.8;
        let half = 0.012 + 0.15 * t.powf(1.5);
        let off = (v - 0.47).abs();
        let outline = smooth(0.014, 0.004, (off - half).abs());
        let mouth = smooth(0.008, 0.002, (v - 0.47 - 0.03 * t).abs()) * (t < 0.8) as u8 as f32;
        let teeth = if off < half && (v - 0.47 - 0.03 * t).abs() < 0.02 && t < 0.75 {
            (((u / 0.02).fract() - 0.5).abs() < 0.2) as u8 as f32 * 0.7
        } else {
            0.0
        };
        ink = ink.max(outline).max(mouth).max(teeth);
        if off < half {
            ink = ink.max(0.25);
        }
    }
    let eye = ((u - 0.78).powi(2) + (v - 0.41).powi(2)).sqrt();
    if eye < 0.085 {
        let spokes = (((v - 0.41).atan2(u - 0.78) * 7.0).sin() > 0.0) as u8 as f32;
        ink = if eye < 0.04 { 0.9 } else { 0.5 + 0.4 * spokes };
    }
    // Two paddles of many small bones, and the tail's fluke.
    for (px, py, rx, ry) in [(1.16f32, 0.8f32, 0.2f32, 0.12f32), (2.1, 0.74, 0.11, 0.07)] {
        let (x, y) = ((u - px) / rx, (v - py) / ry);
        if x * x + y * y < 1.0 {
            let (fx, fy) = ((u / 0.04).fract() - 0.5, (v / 0.04).fract() - 0.5);
            ink = ink.max(smooth(0.42, 0.3, (fx * fx + fy * fy).sqrt()));
        }
    }
    let fluke = ((u - 3.0).powi(2) + (v - 0.5).powi(2)).sqrt();
    if (0.2..0.23).contains(&fluke) && u > 2.95 && v < 0.62 {
        ink = ink.max(0.6);
    }
    c = mix(c, dark, ink);
    c
}

/// A slab with three trilobites: a head shield, a ribbed body in three
/// lobes, a tail. `u` runs 0..2.5.
fn trilobites(u: f32, v: f32) -> [f32; 3] {
    let mut c = slab(u * 0.4, v * 0.4, 171);
    for (cx, cy, size) in [(0.5f32, 0.5f32, 0.42f32), (1.35, 0.55, 0.3), (2.05, 0.45, 0.38)] {
        let (x, y) = ((u - cx) / size, (v - cy) / size);
        let e = (x / 0.62).powi(2) + y.powi(2);
        if e < 1.0 {
            let head = y < -0.42;
            let ribs = if head { 1.0 } else { 0.7 + 0.3 * ((y * 26.0).sin() > 0.0) as u8 as f32 };
            let lobe = if x.abs() < 0.2 { 1.15 } else { 0.9 };
            let k = ribs * lobe * (1.0 - 0.3 * e);
            c = [0.34 * k, 0.25 * k, 0.16 * k];
            if head && ((x.abs() - 0.34).powi(2) + (y + 0.62).powi(2)) < 0.008 {
                c = [0.1, 0.07, 0.05];
            }
        } else if e < 1.12 {
            c = mix(c, [0.25, 0.18, 0.12], 0.6);
        }
    }
    c
}

/// A brass plate engraved with rows of small marks of no alphabet.
fn brass_plate(u: f32, v: f32) -> [f32; 3] {
    let sheen = 0.8 + 0.25 * (u * 2.4 + v).sin() + 0.05 * hash((u * 200.0) as i32, 3, 7);
    let mut c = [0.78 * sheen, 0.6 * sheen, 0.27 * sheen];
    let dark = [0.2, 0.13, 0.05];
    let edge = u.min(1.0 - u).min((v.min(1.0 - v)) * 0.4);
    if (0.025..0.035).contains(&edge) {
        c = dark;
    }
    // A larger row for the name, three rows of small marks under it.
    for (row, (y0, tall, cell)) in
        [(0.16f32, 0.2f32, 0.062f32), (0.46, 0.1, 0.034), (0.62, 0.1, 0.034), (0.78, 0.1, 0.034)]
            .into_iter()
            .enumerate()
    {
        let (x0, x1) = if row == 0 { (0.2, 0.8) } else { (0.1, 0.9 - 0.12 * row as f32) };
        if v < y0 || v > y0 + tall || u < x0 || u > x1 {
            continue;
        }
        let k = ((u - x0) / cell).floor();
        let (a, b) = (((u - x0) / cell - k) * 2.0 - 1.0, ((v - y0) / tall) * 2.0 - 1.0);
        let h = (hash(k as i32, row as i32, 55) * 7.0) as u32;
        if hash(k as i32, row as i32, 56) < 0.14 {
            continue;
        }
        let stroke = match h {
            0 => a.abs() < 0.16 && b.abs() < 0.8,
            1 => b.abs() < 0.16 && a.abs() < 0.7,
            2 => ((a * a + b * b).sqrt() - 0.55).abs() < 0.15,
            3 => (a - b).abs() < 0.22 && a.abs() < 0.7,
            4 => {
                (a.abs() < 0.16 && b < 0.3 && b > -0.8) || (b - 0.55).abs() < 0.15 && a.abs() < 0.6
            }
            5 => (a + b).abs() < 0.22 && a.abs() < 0.7 || (b + 0.7).abs() < 0.12 && a.abs() < 0.6,
            _ => (a.abs() - 0.45).abs() < 0.14 && b.abs() < 0.75,
        };
        if stroke {
            c = dark;
        }
    }
    c
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    gradient(wall, rgb(104, 110, 126), rgb(84, 86, 96), 5);
    let at = |fx: f32, fy: f32| vec2(wall.x + wall.w * fx, wall.y + wall.h * fy);
    // The skylight: a strip of night with the moon, behind its bars.
    let sky = Rect::new(wall.x, wall.y, wall.w, wall.h * 0.16);
    gradient(sky, rgb(8, 14, 40), rgb(22, 36, 84), 3);
    for k in 0..14 {
        let p = at((k as f32 * 0.618 + 0.07).fract(), 0.02 + 0.11 * (k as f32 * 0.37).fract());
        draw_circle(p.x, p.y, 0.6, rgba(230, 236, 255, 0.9));
    }
    let moon = at(0.7, 0.075);
    draw_circle(moon.x, moon.y, wall.h * 0.085, rgba(150, 180, 240, 0.3));
    draw_circle(moon.x, moon.y, wall.h * 0.055, rgb(246, 244, 226));
    for k in 0..=8 {
        let x = wall.x + wall.w * k as f32 / 8.0;
        draw_line(x, sky.y, x, sky.y + sky.h, 1.0, rgb(40, 48, 62));
    }
    draw_rectangle(wall.x, sky.y + sky.h, wall.w, wall.h * 0.03, rgb(150, 150, 150));
    // The arcade of the upper gallery, with its balustrade.
    let (top, sill) = (0.24, 0.46);
    for k in 0..5 {
        let c = at((k as f32 + 0.5) / 5.0, 0.0).x;
        let half = wall.w * 0.062;
        let spring = wall.y + wall.h * (top + 0.08);
        draw_circle(c, spring, half, rgb(38, 44, 62));
        draw_rectangle(
            c - half,
            spring,
            2.0 * half,
            wall.y + wall.h * sill - spring,
            rgb(38, 44, 62),
        );
        for b in 0..5 {
            let x = c - half + (b as f32 + 0.5) * 2.0 * half / 5.0;
            draw_line(
                x,
                wall.y + wall.h * (sill - 0.07),
                x,
                wall.y + wall.h * sill,
                1.0,
                rgb(150, 152, 158),
            );
        }
        draw_line(
            c - half,
            wall.y + wall.h * (sill - 0.07),
            c + half,
            wall.y + wall.h * (sill - 0.07),
            1.0,
            rgb(172, 172, 176),
        );
    }
    draw_rectangle(wall.x, wall.y + wall.h * sill, wall.w, wall.h * 0.045, rgb(158, 158, 160));
    for k in 0..=5 {
        let x = wall.x + wall.w * k as f32 / 5.0;
        draw_rectangle(
            x - 1.5,
            wall.y + wall.h * (sill + 0.045),
            3.0,
            wall.h * (1.0 - sill - 0.045),
            rgb(120, 122, 132),
        );
    }
    // A case of minerals, lit from within.
    let case =
        Rect::new(wall.x + wall.w * 0.8, wall.y + wall.h * 0.56, wall.w * 0.16, wall.h * 0.44);
    draw_rectangle(case.x, case.y, case.w, case.h, rgb(74, 26, 18));
    gradient(
        Rect::new(case.x + 2.0, case.y + 2.5, case.w - 4.0, case.h * 0.6),
        rgb(255, 214, 140),
        rgb(60, 70, 90),
        4,
    );
    for (k, c) in [rgb(160, 80, 220), rgb(60, 200, 120), rgb(240, 110, 150), rgb(250, 200, 60)]
        .into_iter()
        .enumerate()
    {
        let x = case.x + case.w * (0.2 + 0.2 * k as f32);
        draw_circle(x, case.y + case.h * (0.34 + 0.2 * (k % 2) as f32), 1.6, c);
    }
    // The dinosaur: its plinth, the warm light on the wall behind it, and
    // its skeleton.
    let plinth = wall.y + wall.h * 0.93;
    draw_ellipse(
        at(0.21, 0.0).x,
        wall.y + wall.h * 0.8,
        wall.w * 0.2,
        wall.h * 0.22,
        rgba(255, 190, 110, 0.22),
    );
    draw_rectangle(wall.x + wall.w * 0.02, plinth, wall.w * 0.4, wall.h * 0.07, rgb(176, 170, 156));
    let bone = rgb(244, 228, 190);
    let spine = [
        at(0.02, 0.78),
        at(0.08, 0.72),
        at(0.15, 0.68),
        at(0.21, 0.66),
        at(0.27, 0.665),
        at(0.31, 0.64),
        at(0.335, 0.58),
        at(0.35, 0.52),
    ];
    for (k, w) in spine.windows(2).enumerate() {
        draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 1.0 + 0.4 * k.min(4) as f32, bone);
    }
    for k in 0..6 {
        let x = at(0.225 + 0.016 * k as f32, 0.0).x;
        let long = wall.h * (0.1 + 0.03 * (k as f32 * 0.6).sin());
        draw_line(x, wall.y + wall.h * 0.67, x - 1.2, wall.y + wall.h * 0.67 + long, 0.9, bone);
    }
    for dx in [0.0f32, 0.04] {
        let hip = at(0.2 + dx * 0.2, 0.68);
        let knee = at(0.235 + dx, 0.79);
        let ankle = at(0.2 + dx, 0.87);
        let toe = at(0.235 + dx, 0.93);
        draw_line(hip.x, hip.y, knee.x, knee.y, 1.8, bone);
        draw_line(knee.x, knee.y, ankle.x, ankle.y, 1.4, bone);
        draw_line(ankle.x, ankle.y, toe.x, toe.y, 1.1, bone);
    }
    let head = at(0.345, 0.47);
    quad(
        head + vec2(-1.5, -wall.h * 0.05),
        head + vec2(wall.w * 0.075, -wall.h * 0.02),
        head + vec2(wall.w * 0.075, wall.h * 0.03),
        head + vec2(-1.5, wall.h * 0.04),
        bone,
    );
    quad(
        head + vec2(0.0, wall.h * 0.06),
        head + vec2(wall.w * 0.062, wall.h * 0.1),
        head + vec2(wall.w * 0.06, wall.h * 0.125),
        head + vec2(-1.0, wall.h * 0.09),
        bone,
    );
    draw_circle(head.x + wall.w * 0.016, head.y - wall.h * 0.01, 1.1, rgb(40, 32, 26));
    // The marble floor: squares, dark diamonds, the moonlight.
    gradient(floor, rgb(150, 150, 150), rgb(106, 108, 116), 4);
    for row in 0..3 {
        let y = floor.y + floor.h * (0.12 + 0.34 * row as f32);
        let n = 7 - row;
        for k in 0..=n {
            let x = floor.x + floor.w * k as f32 / n as f32;
            let r = 1.6 + row as f32 * 0.7;
            quad(
                vec2(x - r * 1.6, y),
                vec2(x, y - r * 0.6),
                vec2(x + r * 1.6, y),
                vec2(x, y + r * 0.6),
                rgb(22, 60, 46),
            );
        }
    }
    for k in 0..4 {
        let x = floor.x + floor.w * (0.56 + 0.105 * k as f32);
        quad(
            vec2(x, floor.y + floor.h * 0.2),
            vec2(x + floor.w * 0.08, floor.y + floor.h * 0.2),
            vec2(x + floor.w * 0.12, floor.y + floor.h * 0.95),
            vec2(x + floor.w * 0.02, floor.y + floor.h * 0.95),
            rgba(150, 190, 255, 0.22),
        );
    }
    // The brass rail of picture lights over the table.
    let ly = wall.y + wall.h * 0.56;
    for s in [-1.0f32, 1.0] {
        let x = table_c.x + s * table_w * 0.24;
        draw_line(x, wall.y + wall.h * 0.16, x, ly, 1.0, rgb(200, 156, 70));
    }
    draw_line(
        table_c.x - table_w * 0.36,
        ly,
        table_c.x + table_w * 0.36,
        ly,
        1.5,
        rgb(226, 180, 86),
    );
    for k in -1..=1 {
        let x = table_c.x + k as f32 * table_w * 0.24;
        draw_ellipse(x, ly + 6.5, table_w * 0.085, 2.0, rgba(255, 238, 190, 0.9));
        draw_rectangle(x - table_w * 0.08, ly + 3.0, table_w * 0.16, 3.5, rgb(214, 168, 78));
    }
}
