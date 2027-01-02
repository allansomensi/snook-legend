//! Moroccan riad: the courtyard of a riad at dusk: tiled walls, horseshoe
//! arches, a fountain, pierced brass lanterns, orange trees.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The courtyard is open to the sky: over the carved cedar cornice an upper
//! storey with a balcony rises to green tiled eaves, and the first stars
//! are out. Arcades on the back and the right-hand side open on lamplit
//! galleries; a star-shaped fountain plays against the left-hand wall and
//! the great cedar door is in the front one.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures as tx;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, VARNISH, Wall, add_glow, band, cell, cushion, lamp_xs, light,
    rgb, table_lights, walls,
};
use crate::living::{self, Kind, Motes, Water};
use crate::more_halls::{both, wall_box};
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.4;

/// The top of the tiles on the walls.
const DADO: f32 = 1.25;
/// Where the carved plaster ends and the cedar frieze begins.
const FRIEZE: f32 = 2.9;
/// The top of the walls of the upper storey, under the eaves.
const TOP: f32 = 5.3;
/// How thick the walls of the arcades are, and how deep the galleries
/// behind them.
const THICK: f32 = 0.3;
const GALLERY: f32 = 1.7;
/// The width of a bay of the arcades.
const BAY: f32 = 2.0;
/// The middle of the fountain's basin, and its height.
const BASIN: Vec3 = vec3(-HX + 0.86, 0.0, 0.0);
const BASIN_H: f32 = 0.46;

/// The size in metres of one repeat of each texture.
const ZELLIGE_M: f32 = 1.0;
const PLASTER_M: f32 = FRIEZE - DADO;
const FLOOR_M: f32 = 1.0;
const CEDAR_M: f32 = 0.5;

const IVORY: Color = Color::new(0.96, 0.92, 0.84, 1.0);
const MARBLE: Color = Color::new(0.93, 0.92, 0.9, 1.0);
const GILT: Color = Color::new(0.86, 0.62, 0.22, 1.0);
const CEDAR: Color = Color::new(0.62, 0.36, 0.2, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.13, 0.1, 0.09)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.15, Color::new(1.0, 0.82, 0.52, 1.0))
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
    let n = (p[2] - p[0]).cross(p[3] - p[1]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    let i: [u16; 4] = std::array::from_fn(|k| mb.push(p[k], Vec2::ZERO, out, color));
    mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
}

/// A flat piece of a wall's face, `out` metres into the room: its corners
/// are (along, up), and its texture is laid in metres, `per` to a repeat,
/// with its top at the height `top`.
fn sheet(mb: &mut MeshBuilder, w: &Wall, p: [Vec2; 4], out: f32, (per, top): (f32, f32), c: Color) {
    let pos = p.map(|q| on(w, q.x, q.y, out));
    let n = (pos[2] - pos[0]).cross(pos[3] - pos[1]);
    let order = if n.dot(w.inward) < 0.0 { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
    let i = order.map(|k| mb.push(pos[k], vec2(p[k].x, top - p[k].y) / per, w.inward, c));
    mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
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

/// A bent tube through `points`.
fn pipe(mb: &mut MeshBuilder, points: &[Vec3], r: f32, segs: u32, color: Color) {
    for w in points.windows(2) {
        tube(mb, w[0], w[1], r, segs, color);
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
    for k in 0..segs {
        tube(mb, p(k), p(k + 1), r, 5, color);
    }
}

/// A horseshoe arch: its opening is `a` wide each side of its middle, and
/// its curve is a circle of radius `r` round a point `yc` up, wider than
/// the opening, so that it comes in again to the jambs.
#[derive(Clone, Copy)]
struct Arch {
    a: f32,
    r: f32,
    yc: f32,
}

impl Arch {
    /// How far under the circle's middle the curve meets the jambs.
    fn drop(&self) -> f32 {
        (self.r * self.r - self.a * self.a).sqrt()
    }

    /// The height where the curve springs from the jambs.
    fn spring(&self) -> f32 {
        self.yc - self.drop()
    }

    /// The angle round the circle where the curve begins (it ends at π
    /// less this).
    fn from(&self) -> f32 {
        -(self.drop() / self.a).atan()
    }

    /// The point of the curve at the angle `t`: (across, up).
    fn at(&self, t: f32) -> Vec2 {
        vec2(self.r * t.cos(), self.yc + self.r * t.sin())
    }

    /// The curve in `steps` pieces, from one jamb to the other.
    fn curve(&self, steps: u32) -> Vec<Vec2> {
        let from = self.from();
        (0..=steps).map(|k| self.at(from + (PI - 2.0 * from) * k as f32 / steps as f32)).collect()
    }
}

/// The wall over a horseshoe arch whose middle is `mid` along the wall:
/// what is left of the rectangle `half` wide each side, from the arch's
/// spring to `top`, outside its curve.
fn spandrel(
    mb: &mut MeshBuilder,
    w: &Wall,
    (mid, arch): (f32, Arch),
    (half, top): (f32, f32),
    (out, steps): (f32, u32),
    tex: (f32, f32),
    color: Color,
) {
    let (from, spring) = (arch.from(), arch.spring());
    let mut angles: Vec<f32> =
        (0..=steps).map(|k| from + (PI - 2.0 * from) * k as f32 / steps as f32).collect();
    // The rays to the corners of the rectangle, so that it is filled.
    for (x, y) in [(half, top), (-half, top), (half, spring), (-half, spring)] {
        let a = (y - arch.yc).atan2(x);
        angles.push(if a < from { a + TAU } else { a });
    }
    angles.sort_by(|a, b| a.total_cmp(b));
    let outer = |t: f32| {
        let (sin, cos) = t.sin_cos();
        let across = half / cos.abs().max(1e-4);
        let up =
            if sin > 0.0 { (top - arch.yc) / sin } else { (spring - arch.yc) / sin.min(-1e-4) };
        vec2(cos, sin) * across.min(up) + vec2(0.0, arch.yc)
    };
    let shift = vec2(mid, 0.0);
    for pair in angles.windows(2) {
        if pair[1] - pair[0] < 1e-4 {
            continue;
        }
        let (i0, i1) = (arch.at(pair[0]), arch.at(pair[1]));
        let (o0, o1) = (outer(pair[0]), outer(pair[1]));
        let (m0, m1) = (i0.lerp(o0, 0.5), i1.lerp(o1, 0.5));
        sheet(mb, w, [i0, m0, m1, i1].map(|p| p + shift), out, tex, color);
        sheet(mb, w, [m0, o0, o1, m1].map(|p| p + shift), out, tex, color);
    }
}

/// A flat panel the shape of a horseshoe arch (a door, a niche), from
/// `base` up, `out` metres from the wall.
fn arch_panel(
    mb: &mut MeshBuilder,
    w: &Wall,
    (mid, arch): (f32, Arch),
    (base, out): (f32, f32),
    steps: u32,
    tex: (f32, f32),
    color: Color,
) {
    let spring = arch.spring();
    let shift = vec2(mid, 0.0);
    // The straight part, in a few pieces so that the light varies over it.
    let (nx, ny) = (2, 3);
    for j in 0..ny {
        for i in 0..nx {
            let x = |i: i32| -arch.a + 2.0 * arch.a * i as f32 / nx as f32;
            let y = |j: i32| base + (spring - base) * j as f32 / ny as f32;
            let p = [
                vec2(x(i), y(j)),
                vec2(x(i + 1), y(j)),
                vec2(x(i + 1), y(j + 1)),
                vec2(x(i), y(j + 1)),
            ];
            sheet(mb, w, p.map(|p| p + shift), out, tex, color);
        }
    }
    // The head: a fan from the middle of the circle.
    let c = vec2(0.0, arch.yc);
    let mut curve = arch.curve(steps);
    curve.push(curve[0]);
    for pair in curve.windows(2) {
        sheet(mb, w, [c, pair[0], pair[1], c].map(|p| p + shift), out, tex, color);
    }
}

/// A slim marble column: a base, a shaft with a ring under the capital,
/// and a capital that spreads to carry the arches.
fn column(mb: &mut MeshBuilder, at: Vec3, height: f32, segs: u32) {
    mb.lathe(
        at,
        &[
            (0.0, 0.14),
            (0.07, 0.14),
            (0.09, 0.11),
            (0.13, 0.1),
            (0.15, 0.082),
            (height - 0.22, 0.074),
            (height - 0.21, 0.095),
            (height - 0.19, 0.095),
            (height - 0.18, 0.078),
            (height - 0.1, 0.1),
            (height - 0.02, 0.16),
            (height, 0.16),
        ],
        segs,
        MARBLE,
    );
}

/// The body of a pierced brass lantern, turned from `profile` (height,
/// radius): its texture goes six times round it.
fn pierced_lathe(mb: &mut MeshBuilder, at: Vec3, profile: &[(f32, f32)], segs: u32, scale: f32) {
    let first = mb.len();
    mb.lathe(at, profile, segs, WHITE);
    for v in &mut mb.vertices[first..] {
        v.uv = vec2(v.uv.x * 6.0, v.uv.y / scale / 0.09);
    }
}

/// A lantern of pierced brass hanging on a chain from `top`: `drop` is the
/// length of the chain, `s` the lantern's size. Returns where its light is.
fn hanging_lantern(
    pierced: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    top: Vec3,
    drop: f32,
    s: f32,
    segs: u32,
) -> Vec3 {
    let at = top - Vec3::Y * (drop + 0.5 * s);
    let k = |p: &[(f32, f32)]| p.iter().map(|(y, r)| (y * s, r * s)).collect::<Vec<_>>();
    pierced_lathe(
        pierced,
        at,
        &k(&[(0.07, 0.05), (0.1, 0.1), (0.16, 0.135), (0.23, 0.13), (0.29, 0.09), (0.33, 0.055)]),
        segs,
        s,
    );
    brass.lathe(at, &k(&[(0.0, 0.0), (0.015, 0.022), (0.035, 0.012), (0.07, 0.052)]), segs, GILT);
    brass.lathe(
        at,
        &k(&[
            (0.33, 0.058),
            (0.345, 0.075),
            (0.36, 0.05),
            (0.4, 0.04),
            (0.44, 0.014),
            (0.47, 0.01),
        ]),
        segs,
        GILT,
    );
    tube(brass, at + Vec3::Y * 0.5 * s, top, 0.004, 4, tone(GILT, 0.6));
    at + Vec3::Y * 0.2 * s
}

/// A tall lantern of pierced brass standing on the floor at `at`. Returns
/// where its light is.
fn standing_lantern(pierced: &mut MeshBuilder, brass: &mut MeshBuilder, at: Vec3, s: f32) -> Vec3 {
    let k = |p: &[(f32, f32)]| p.iter().map(|(y, r)| (y * s, r * s)).collect::<Vec<_>>();
    brass.lathe(at, &k(&[(0.0, 0.17), (0.025, 0.17), (0.05, 0.13), (0.07, 0.14)]), 8, GILT);
    pierced_lathe(pierced, at, &k(&[(0.07, 0.135), (0.5, 0.135), (0.54, 0.15)]), 8, s);
    brass.lathe(at, &k(&[(0.54, 0.16), (0.56, 0.16), (0.57, 0.13)]), 8, GILT);
    pierced_lathe(
        pierced,
        at,
        &k(&[(0.57, 0.13), (0.65, 0.11), (0.72, 0.065), (0.76, 0.03)]),
        8,
        s,
    );
    brass.lathe(at, &k(&[(0.76, 0.032), (0.79, 0.016), (0.82, 0.03), (0.85, 0.008)]), 8, GILT);
    ring(brass, at + Vec3::Y * 0.875 * s, (Vec3::X, Vec3::Y), 0.03 * s, 0.005, 8, GILT);
    at + Vec3::Y * 0.32 * s
}

/// An orange tree in a great glazed pot.
fn orange_tree(pots: &mut MeshBuilder, leaves: &mut MeshBuilder, at: Vec3, seed: u32, segs: u32) {
    pots.lathe(
        at,
        &[
            (0.0, 0.2),
            (0.03, 0.23),
            (0.3, 0.34),
            (0.46, 0.36),
            (0.52, 0.33),
            (0.56, 0.37),
            (0.6, 0.37),
        ],
        segs,
        rgb(40, 96, 150),
    );
    pots.lathe(
        at + Vec3::Y * 0.2,
        &[(0.0, 0.312), (0.06, 0.33), (0.12, 0.347)],
        segs,
        rgb(236, 230, 210),
    );
    pots.lathe(
        at + Vec3::Y * 0.56,
        &[(0.0, 0.372), (0.04, 0.375), (0.045, 0.33)],
        segs,
        rgb(214, 160, 60),
    );
    pots.disc(at + Vec3::Y * 0.58, 0.33, segs, rgb(54, 38, 26));
    let bark = rgb(104, 78, 54);
    let fork = at + vec3(0.03, 1.3, -0.02);
    tube(pots, at + Vec3::Y * 0.58, fork, 0.04, 7, bark);
    // The crown: a few rough balls of leaves, and the fruit among them.
    let crown = at + Vec3::Y * 1.82;
    for (k, (off, r)) in [
        (vec3(0.0, 0.0, 0.0), 0.42f32),
        (vec3(0.26, -0.1, 0.12), 0.3),
        (vec3(-0.24, -0.06, -0.14), 0.31),
        (vec3(0.05, 0.24, -0.1), 0.3),
        (vec3(-0.06, -0.12, 0.26), 0.28),
    ]
    .iter()
    .enumerate()
    {
        tube(pots, fork, crown + *off * 0.5, 0.02, 5, bark);
        let first = leaves.len();
        ball(leaves, crown + *off, *r, segs.max(8) + 2, WHITE);
        for v in &mut leaves.vertices[first..] {
            // The same bump wherever two vertices meet, so no leaf tears.
            let q = ((v.position - crown) * 40.0).round();
            let h = hash(q.x as i32 + q.z as i32 * 57, q.y as i32, seed + k as u32);
            let n = v.normal.truncate();
            v.position += n * (h - 0.5) * 0.13;
            let shade = 0.55 + h * 0.5 + n.y * 0.22;
            v.color = [(40.0 * shade) as u8, (104.0 * shade) as u8, (38.0 * shade) as u8, 255];
        }
    }
    for k in 0..16 {
        let a = hash(k, 1, seed) * TAU;
        let up = hash(k, 2, seed) * 1.5 - 0.6;
        let dir = vec3(a.cos(), up, a.sin()).normalize_or_zero();
        let r = 0.38 + hash(k, 3, seed) * 0.08;
        ball(pots, crown + dir * r * vec3(1.15, 0.9, 1.15), 0.05, 5, rgb(250, 140, 20));
    }
}

/// A low round table: a brass tray on turned legs, with a teapot and
/// glasses of mint tea on it.
fn tray_table(
    brass: &mut MeshBuilder,
    wood: &mut MeshBuilder,
    glass: &mut MeshBuilder,
    at: Vec3,
    rich: bool,
) {
    let h = 0.42;
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        let d = vec3(a.cos(), 0.0, a.sin());
        tube(wood, at + d * 0.3, at + d * 0.2 + Vec3::Y * h, 0.016, 6, tone(CEDAR, 0.8));
    }
    ring(wood, at + Vec3::Y * 0.2, (Vec3::X, Vec3::Z), 0.25, 0.012, 12, tone(CEDAR, 0.8));
    brass.lathe(
        at + Vec3::Y * h,
        &[(0.0, 0.3), (0.006, 0.37), (0.03, 0.395), (0.036, 0.39), (0.014, 0.365), (0.012, 0.0)],
        24,
        GILT,
    );
    if !rich {
        return;
    }
    // The teapot: a round belly, a tall lid, a curved spout and a handle.
    let pot = at + vec3(0.05, h + 0.012, -0.04);
    let silver = rgb(226, 224, 214);
    brass.lathe(
        pot,
        &[
            (0.0, 0.04),
            (0.012, 0.05),
            (0.02, 0.04),
            (0.05, 0.075),
            (0.1, 0.085),
            (0.14, 0.06),
            (0.16, 0.035),
            (0.19, 0.04),
            (0.23, 0.018),
            (0.25, 0.014),
            (0.265, 0.02),
            (0.28, 0.0),
        ],
        12,
        silver,
    );
    let spout: Vec<Vec3> = (0..=5)
        .map(|k| {
            let t = k as f32 / 5.0;
            pot + vec3(0.07 + t * 0.1, 0.07 + t * t * 0.1, 0.0)
        })
        .collect();
    pipe(brass, &spout, 0.011, 5, silver);
    let handle: Vec<Vec3> = (0..=6)
        .map(|k| {
            let a = FRAC_PI_2 + k as f32 / 6.0 * PI;
            pot + vec3(-0.07 + a.cos() * 0.06, 0.11 - a.sin() * 0.055, 0.0)
        })
        .collect();
    pipe(brass, &handle, 0.007, 5, silver);
    // Glasses of tea, gilt at the rim.
    for (k, c) in
        [rgb(60, 150, 90), rgb(190, 50, 60), rgb(50, 90, 170), rgb(214, 150, 40)].iter().enumerate()
    {
        let a = 0.9 + k as f32 * 1.25;
        let g = at + vec3(a.cos() * 0.22, h + 0.012, a.sin() * 0.22);
        glass.lathe(g, &[(0.0, 0.02), (0.07, 0.027)], 8, *c);
        brass.lathe(g + Vec3::Y * 0.07, &[(0.0, 0.028), (0.014, 0.03)], 8, GILT);
    }
}

/// A low seat along a wall: a cedar base, a mattress, and striped cushions
/// leaning on the wall. `mid` is the middle of it along the wall.
fn banquette(
    wood: &mut MeshBuilder,
    cloth: &mut MeshBuilder,
    stripes: &mut MeshBuilder,
    w: &Wall,
    mid: f32,
    len: f32,
    out: f32,
) {
    wall_box(wood, w, mid, 0.11, out + 0.38, vec3(len, 0.22, 0.76), CEDAR);
    let yaw = if w.along.x.abs() > 0.5 { 0.0 } else { FRAC_PI_2 };
    cushion(
        cloth,
        on(w, mid, 0.3, out + 0.39),
        vec3(len - 0.02, 0.17, 0.78),
        yaw,
        rgb(150, 34, 40),
    );
    let n = (len / 0.62).floor() as i32;
    for k in 0..n {
        let a = mid - len / 2.0 + len * (k as f32 + 0.5) / n as f32;
        let c = on(w, a, 0.6, out + 0.1);
        let size = w.along.abs() * (len / n as f32 - 0.06) + Vec3::Y * 0.42 + w.inward.abs() * 0.16;
        let first = stripes.len();
        stripes.cuboid(c, size, 0.0, WHITE, 1.0 / 0.5);
        let tint =
            [[255, 255, 255, 255], [255, 226, 200, 255], [226, 236, 255, 255]][k as usize % 3];
        for v in &mut stripes.vertices[first..] {
            v.color = tint;
        }
    }
    // A bolster at each end.
    for s in [-1.0f32, 1.0] {
        let c = on(w, mid + s * (len / 2.0 - 0.12), 0.48, out + 0.42);
        tube(cloth, c - w.inward * 0.3, c + w.inward * 0.3, 0.1, 10, rgb(214, 150, 50));
        for e in [-1.0f32, 1.0] {
            disc_facing(cloth, c + w.inward * e * 0.3, w.inward * e, 0.1, 10, rgb(190, 120, 40));
        }
    }
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let round = if detailed { 12 } else { 8 };
    let steps = if detailed { 18 } else { 10 };
    let ((zellige_px, plaster_px), (floor_px, cedar_px)) =
        both(|| both(zellige, plaster), || both(floor_tiles, cedar));
    let zellige_tex = Some(kit.texture(zellige_px, true));
    let plaster_tex = Some(kit.texture(plaster_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let cedar_tex = Some(kit.texture(cedar_px, true));
    let kilim_tex = Some(kit.texture(kilim(), true));
    let pierced_tex = Some(kit.texture(pierced(), true));
    let lattice_tex = Some(kit.texture(lattice(), true));
    let light_tex = Some(kit.texture(lantern_light(), false));

    let walls = walls();
    let (back, front, left, right) = (&walls[0], &walls[1], &walls[2], &walls[3]);
    // The arcades: the back wall has five bays, the right-hand one three.
    let arcades: [(&Wall, usize); 2] = [(back, 5), (right, 3)];
    let first_bay = |w: &Wall, bays: usize| w.length / 2.0 - (bays as f32 - 1.0) / 2.0 * BAY;
    let arch = Arch { a: 0.7, r: 0.8, yc: 2.0 };

    // The lamps over the table, the blue of the sky, and the lanterns:
    // one in every bay of the galleries, others standing and hanging round
    // the courtyard.
    let gold = vec3(1.0, 0.68, 0.32);
    let mut lights = table_lights(vec3(1.0, 0.86, 0.6), table);
    lights.push(light(vec3(-2.0, 9.0, 0.5), vec3(0.3, 0.42, 1.0), 20.0, false));
    let mut gallery_lanterns = Vec::new();
    for (w, bays) in arcades {
        for k in 0..bays {
            let top = on(w, first_bay(w, bays) + k as f32 * BAY, FRIEZE, -1.0);
            gallery_lanterns.push((w, top));
            lights.push(light(top - Vec3::Y * 0.9, gold, 1.0, false));
        }
    }
    let standing = [
        vec3(-HX + 0.4, 0.0, 1.15),
        vec3(-HX + 0.4, 0.0, -1.15),
        vec3(HX - 0.5, 0.0, HZ - 0.5),
        vec3(-0.0, 0.0, HZ - 0.42),
    ];
    for (k, p) in standing.iter().enumerate() {
        if k < 3 {
            lights.push(light(*p + vec3(0.0, 0.4, 0.0), gold, 0.9, false));
        }
    }
    let door_lanterns = [vec3(-1.45, FRIEZE, HZ - 0.3), vec3(1.45, FRIEZE, HZ - 0.3)];
    for p in door_lanterns {
        lights.push(light(p - Vec3::Y * 0.8, gold, 0.9, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.09, 0.13, 0.28), table, 2.3);
    let cell = cell(quality);
    lit.occlude_box(BASIN + Vec3::Y * BASIN_H / 2.0, vec3(1.5, BASIN_H, 1.5));
    for sx in [-1.0f32, 1.0] {
        lit.occlude_box(vec3(sx * 2.9, 0.25, HZ - 0.4), vec3(2.6, 0.5, 0.8));
    }

    let mut tiles = MeshBuilder::default();
    let mut stucco = MeshBuilder::default();
    let mut wood = MeshBuilder::default();
    let mut marble = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut pierced = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let mut cloth = MeshBuilder::default();
    let mut stripes = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut leaves = MeshBuilder::default();
    let mut screens = MeshBuilder::default();
    let mut clear = MeshBuilder::default();
    let mut spots = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    let p_tex = (PLASTER_M, FRIEZE);
    let c_tex = (CEDAR_M, HEIGHT);

    // --- The floor ---
    // Patterned tiles; round the table they are laid on the diagonal,
    // inside a border of white marble and green.
    const FIELD: Vec2 = vec2(3.3, 2.35);
    let patch = |mb: &mut MeshBuilder, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, c: Color| {
        let (nx, nz) = (((x1 - x0) / cell).ceil() as u32, ((z1 - z0) / cell).ceil() as u32);
        let first = mb.len();
        mb.grid(vec3(x0, y, z1), vec3(x1 - x0, 0.0, 0.0), vec3(0.0, 0.0, z0 - z1), nx, nz, c, 1.0);
        for v in &mut mb.vertices[first..] {
            v.uv = vec2(v.position.x, v.position.z) / FLOOR_M;
        }
    };
    let mut floor = MeshBuilder::default();
    patch(&mut floor, -HX, HX, FIELD.y, HZ, 0.0, WHITE);
    patch(&mut floor, -HX, HX, -HZ, -FIELD.y, 0.0, WHITE);
    patch(&mut floor, -HX, -FIELD.x, -FIELD.y, FIELD.y, 0.0, WHITE);
    patch(&mut floor, FIELD.x, HX, -FIELD.y, FIELD.y, 0.0, WHITE);
    let first = floor.len();
    patch(&mut floor, -FIELD.x, FIELD.x, -FIELD.y, FIELD.y, 0.0, rgb(255, 246, 236));
    for v in &mut floor.vertices[first..] {
        let p = vec2(v.position.x, v.position.z) / FLOOR_M;
        v.uv = vec2(p.x + p.y, p.x - p.y) * FRAC_1_SQRT_2;
    }
    // The galleries' floors.
    for (w, bays) in arcades {
        let (a0, a1) =
            (first_bay(w, bays) - BAY / 2.0, first_bay(w, bays) + (bays as f32 - 0.5) * BAY);
        let (p, q) = (on(w, a0, 0.0, 0.0), on(w, a1, 0.0, -GALLERY));
        patch(&mut floor, p.x.min(q.x), p.x.max(q.x), p.z.min(q.z), p.z.max(q.z), 0.0, WHITE);
    }
    lit.floor(kit, floor, floor_tex, 0.14, (0.4, 60.0, 0.25));
    let (bx, bz) = (FIELD.x, FIELD.y);
    for (wide, y, c) in [(0.16f32, 0.002f32, MARBLE), (0.05, 0.003, rgb(30, 110, 84))] {
        let o = (0.16 - wide) / 2.0;
        patch(&mut marble, -bx - o - wide, bx + o + wide, bz + o, bz + o + wide, y, c);
        patch(&mut marble, -bx - o - wide, bx + o + wide, -bz - o - wide, -bz - o, y, c);
        patch(&mut marble, -bx - o - wide, -bx - o, -bz - o, bz + o, y, c);
        patch(&mut marble, bx + o, bx + o + wide, -bz - o, bz + o, y, c);
    }

    // --- The walls ---
    for (i, w) in walls.iter().enumerate() {
        let arcade = arcades.iter().find(|(a, _)| std::ptr::eq(*a, w)).map(|(_, bays)| *bays);
        // The solid parts: tiles to the dado, carved plaster over them.
        let solid: Vec<(f32, f32)> = match arcade {
            Some(bays) => {
                let a0 = first_bay(w, bays) - BAY / 2.0;
                vec![(0.0, a0), (w.length - a0, w.length)]
            }
            None => vec![(0.0, w.length)],
        };
        for (a, b) in solid {
            band(&mut tiles, w, a, b, 0.0, DADO, cell, WHITE, 1.0 / ZELLIGE_M);
            let first = stucco.len();
            band(&mut stucco, w, a, b, DADO, FRIEZE, cell, IVORY, 1.0 / PLASTER_M);
            for v in &mut stucco.vertices[first..] {
                v.uv.y = (FRIEZE - v.position.y) / PLASTER_M;
            }
            // A black and white fillet over the tiles, a marble skirting.
            let mid = (a + b) / 2.0;
            wall_box(
                &mut plain,
                w,
                mid,
                DADO + 0.02,
                0.008,
                vec3(b - a, 0.04, 0.016),
                rgb(30, 60, 50),
            );
            wall_box(&mut marble, w, mid, 0.05, 0.012, vec3(b - a, 0.1, 0.024), MARBLE);
        }
        // The arches on their columns, and the gallery behind them.
        if let Some(bays) = arcade {
            let first = first_bay(w, bays);
            for k in 0..bays {
                let mid = first + k as f32 * BAY;
                spandrel(
                    &mut stucco,
                    w,
                    (mid, arch),
                    (BAY / 2.0, FRIEZE),
                    (0.0, steps),
                    p_tex,
                    IVORY,
                );
                // The underside of the arch.
                let curve = arch.curve(steps);
                for pair in curve.windows(2) {
                    let (p, q) = (pair[0] + vec2(mid, 0.0), pair[1] + vec2(mid, 0.0));
                    let c = on(w, mid, arch.yc, -THICK / 2.0);
                    let quad = [
                        on(w, p.x, p.y, 0.0),
                        on(w, q.x, q.y, 0.0),
                        on(w, q.x, q.y, -THICK),
                        on(w, p.x, p.y, -THICK),
                    ];
                    face(
                        &mut plain,
                        quad,
                        (c - (quad[0] + quad[2]) / 2.0).normalize_or_zero(),
                        tone(IVORY, 0.92),
                    );
                }
                if medium {
                    // A moulding round the arch.
                    let line: Vec<Vec3> = arch
                        .curve(steps)
                        .iter()
                        .map(|p| {
                            let d = (*p - vec2(0.0, arch.yc)).normalize_or_zero() * 0.07;
                            on(w, mid + p.x + d.x, p.y + d.y, 0.006)
                        })
                        .collect();
                    pipe(&mut plain, &line, 0.018, 3, IVORY);
                }
            }
            for k in 0..=bays {
                let a = first - BAY / 2.0 + k as f32 * BAY;
                column(&mut marble, on(w, a, 0.0, -THICK / 2.0), arch.spring() - 0.2, round);
                // The block the arches spring from.
                wall_box(
                    &mut plain,
                    w,
                    a,
                    arch.spring() - 0.1,
                    -THICK / 2.0,
                    vec3(0.62, 0.2, THICK + 0.06),
                    IVORY,
                );
                wall_box(
                    &mut plain,
                    w,
                    a,
                    arch.spring() - 0.005,
                    -THICK / 2.0,
                    vec3(0.68, 0.03, THICK + 0.1),
                    MARBLE,
                );
            }
            // The gallery: its back wall, its ends and its cedar ceiling.
            let (a0, a1) = (first - BAY / 2.0, first + (bays as f32 - 0.5) * BAY);
            let inner = Wall {
                start: on(w, a0, 0.0, -GALLERY),
                along: w.along,
                length: a1 - a0,
                inward: w.inward,
            };
            band(
                &mut tiles,
                &inner,
                0.0,
                inner.length,
                0.0,
                DADO,
                cell * 2.0,
                WHITE,
                1.0 / ZELLIGE_M,
            );
            let first_v = stucco.len();
            band(
                &mut stucco,
                &inner,
                0.0,
                inner.length,
                DADO,
                FRIEZE,
                cell * 2.0,
                IVORY,
                1.0 / PLASTER_M,
            );
            for v in &mut stucco.vertices[first_v..] {
                v.uv.y = (FRIEZE - v.position.y) / PLASTER_M;
            }
            wall_box(
                &mut plain,
                &inner,
                inner.length / 2.0,
                DADO + 0.02,
                0.008,
                vec3(inner.length, 0.04, 0.016),
                rgb(30, 60, 50),
            );
            for (a, dir) in [(a0, 1.0f32), (a1, -1.0)] {
                let end = if dir > 0.0 {
                    Wall {
                        start: on(w, a, 0.0, -THICK),
                        along: -w.inward,
                        length: GALLERY - THICK,
                        inward: w.along,
                    }
                } else {
                    Wall {
                        start: on(w, a, 0.0, -GALLERY),
                        along: w.inward,
                        length: GALLERY - THICK,
                        inward: -w.along,
                    }
                };
                band(
                    &mut tiles,
                    &end,
                    0.0,
                    end.length,
                    0.0,
                    DADO,
                    cell * 2.0,
                    WHITE,
                    1.0 / ZELLIGE_M,
                );
                let first_v = stucco.len();
                band(
                    &mut stucco,
                    &end,
                    0.0,
                    end.length,
                    DADO,
                    FRIEZE,
                    cell * 2.0,
                    IVORY,
                    1.0 / PLASTER_M,
                );
                for v in &mut stucco.vertices[first_v..] {
                    v.uv.y = (FRIEZE - v.position.y) / PLASTER_M;
                }
            }
            let c = on(w, (a0 + a1) / 2.0, FRIEZE + 0.03, -(GALLERY + THICK) / 2.0);
            let size =
                w.along.abs() * (a1 - a0) + Vec3::Y * 0.06 + w.inward.abs() * (GALLERY - THICK);
            wood.cuboid(c, size, 0.0, tone(CEDAR, 0.8), 1.0 / CEDAR_M);
            if medium {
                for k in 0..(bays * 2) {
                    let a = a0 + (k as f32 + 0.5) * BAY / 2.0;
                    wall_box(
                        &mut wood,
                        w,
                        a,
                        FRIEZE - 0.06,
                        -(GALLERY + THICK) / 2.0,
                        vec3(0.08, 0.12, GALLERY - THICK),
                        CEDAR,
                    );
                }
            }
        }
        // The cedar frieze under the cornice, all round.
        let first = wood.len();
        band(&mut wood, w, 0.0, w.length, FRIEZE, HEIGHT, cell, CEDAR, 1.0 / CEDAR_M);
        for v in &mut wood.vertices[first..] {
            v.uv.y = (HEIGHT - v.position.y) / CEDAR_M;
        }
        let mid = w.length / 2.0;
        wall_box(
            &mut wood,
            w,
            mid,
            FRIEZE + 0.015,
            0.02,
            vec3(w.length, 0.05, 0.04),
            tone(CEDAR, 0.8),
        );
        // The cornice: a cedar beam on little brackets, the floor of the
        // balcony over the arcades.
        let reach = if arcade.is_some() { 0.42 } else { 0.2 };
        wall_box(
            &mut wood,
            w,
            mid,
            HEIGHT + 0.05,
            reach / 2.0,
            vec3(w.length, 0.1, reach),
            tone(CEDAR, 0.9),
        );
        if medium {
            let n = (w.length / 0.8) as i32;
            for k in 0..n {
                let a = (k as f32 + 0.5) * w.length / n as f32;
                wall_box(
                    &mut wood,
                    w,
                    a,
                    HEIGHT - 0.06,
                    reach / 2.0 - 0.03,
                    vec3(0.07, 0.12, reach - 0.06),
                    CEDAR,
                );
            }
        }

        // --- The upper storey ---
        let dusk = Color::new(0.82, 0.86, 1.0, 1.0);
        let first = stucco.len();
        band(&mut stucco, w, 0.0, w.length, HEIGHT + 0.1, TOP, 1.05, dusk, 1.0 / PLASTER_M);
        for v in &mut stucco.vertices[first..] {
            v.uv.y = (TOP - v.position.y) / PLASTER_M + 0.16;
        }
        // Windows behind wooden screens, some with a lamp lit inside.
        let n = (w.length / 2.2).round() as i32;
        for k in 0..n {
            let a = (k as f32 + 0.5) * w.length / n as f32;
            let lit_up = (k + i as i32) % 3 != 1;
            let c = on(w, a, 4.15, 0.02);
            let right = Vec3::Y.cross(w.inward);
            let first = screens.len();
            board(
                &mut screens,
                c,
                right,
                Vec3::Y,
                0.9,
                1.3,
                if lit_up { rgb(214, 150, 96) } else { rgb(56, 58, 88) },
            );
            for v in &mut screens.vertices[first..] {
                v.uv *= vec2(3.0, 4.0);
            }
            wall_box(&mut wood, w, a, 4.15, 0.008, vec3(1.04, 1.44, 0.016), CEDAR);
            wall_box(&mut wood, w, a, 4.92, 0.1, vec3(1.2, 0.05, 0.2), tone(CEDAR, 0.9));
            if lit_up {
                halos.push((c + w.inward * 0.1, 0.55, Color::new(1.0, 0.7, 0.34, 0.14)));
            }
        }
        // The balustrade of the balcony over an arcade.
        if arcade.is_some() {
            wall_box(
                &mut wood,
                w,
                mid,
                HEIGHT + 0.98,
                reach - 0.04,
                vec3(w.length, 0.07, 0.09),
                CEDAR,
            );
            wall_box(
                &mut wood,
                w,
                mid,
                HEIGHT + 0.2,
                reach - 0.04,
                vec3(w.length, 0.05, 0.06),
                CEDAR,
            );
            let posts = (w.length / 1.0).round() as i32;
            for k in 0..=posts {
                let a = (k as f32 * w.length / posts as f32).clamp(0.05, w.length - 0.05);
                wall_box(
                    &mut wood,
                    w,
                    a,
                    HEIGHT + 0.56,
                    reach - 0.04,
                    vec3(0.09, 0.96, 0.09),
                    tone(CEDAR, 0.9),
                );
            }
            if medium {
                let n = (w.length / 0.2) as i32;
                for k in 0..n {
                    let a = (k as f32 + 0.5) * w.length / n as f32;
                    let (p, q) = (
                        on(w, a - 0.02, HEIGHT + 0.22, reach - 0.04),
                        on(w, a + 0.02, HEIGHT + 0.95, reach - 0.04),
                    );
                    let quad = [p, vec3(q.x, p.y, q.z), q, vec3(p.x, q.y, p.z)];
                    face(&mut plain, quad, w.inward, tone(CEDAR, 0.8));
                }
            }
        }
        // The eaves: green glazed tiles, leaning out over the courtyard.
        let tiles_n = if medium { (w.length / 0.28) as i32 } else { 1 };
        for k in 0..tiles_n {
            let (a, b) =
                (k as f32 * w.length / tiles_n as f32, (k + 1) as f32 * w.length / tiles_n as f32);
            let green = if k % 2 == 0 { rgb(40, 130, 96) } else { rgb(30, 104, 78) };
            let quad = [
                on(w, a, TOP + 0.3, -0.1),
                on(w, b, TOP + 0.3, -0.1),
                on(w, b, TOP - 0.02, 0.55),
                on(w, a, TOP - 0.02, 0.55),
            ];
            face(&mut plain, quad, (w.inward + Vec3::Y * -1.4).normalize_or_zero(), green);
        }
        wall_box(&mut wood, w, mid, TOP - 0.06, 0.26, vec3(w.length, 0.08, 0.52), tone(CEDAR, 0.7));
    }

    // --- The sky ---
    // Deep blue overhead, paler and warmer towards the west, the first
    // stars and a thin moon.
    let mut sky = MeshBuilder::default();
    let n = 8;
    let at = |i: i32, j: i32| {
        vec3(-44.0 + 88.0 * i as f32 / n as f32, 15.0, -44.0 + 88.0 * j as f32 / n as f32)
    };
    let shade = |p: Vec3| {
        let west = ((-p.x + 10.0) / 50.0).clamp(0.0, 1.0);
        let low = (p.length() / 46.0).clamp(0.0, 1.0);
        let c = tx::mix([0.05, 0.08, 0.26], [0.2, 0.26, 0.56], low);
        let c = tx::mix(c, [0.62, 0.4, 0.5], west * low * 0.8);
        Color::new(c[0], c[1], c[2], 1.0)
    };
    for j in 0..n {
        for i in 0..n {
            let p = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let idx = p.map(|q| sky.push(q, Vec2::ZERO, -Vec3::Y, shade(q)));
            sky.indices.extend_from_slice(&[idx[0], idx[1], idx[2], idx[0], idx[2], idx[3]]);
        }
    }
    let stars = if detailed { 110 } else { 60 };
    for k in 0..stars {
        let p = vec3(hash(k, 1, 501) * 50.0 - 25.0, 14.9, hash(k, 2, 501) * 40.0 - 20.0);
        let s = 0.035 + hash(k, 3, 501).powi(3) * 0.07;
        let c = tone(rgb(255, 246, 226), 0.55 + hash(k, 4, 501) * 0.45);
        for (u, v) in [
            (Vec3::X, Vec3::Z),
            ((Vec3::X + Vec3::Z) * FRAC_1_SQRT_2, (Vec3::X - Vec3::Z) * FRAC_1_SQRT_2),
        ] {
            let quad = [p - u * s, p - v * s * 0.25, p + u * s, p + v * s * 0.25];
            let idx = quad.map(|q| sky.push(q, Vec2::ZERO, -Vec3::Y, c));
            sky.indices.extend_from_slice(&[idx[0], idx[1], idx[2], idx[0], idx[2], idx[3]]);
            sky.indices.extend_from_slice(&[idx[0], idx[2], idx[1], idx[0], idx[3], idx[2]]);
        }
    }
    let moon = vec3(3.5, 14.8, -4.0);
    disc_facing(&mut sky, moon, -Vec3::Y, 0.5, 24, rgb(255, 246, 220));
    disc_facing(&mut sky, moon + vec3(0.2, -0.05, 0.08), -Vec3::Y, 0.46, 24, shade(moon));
    add_glow(kit, sky, None);

    // --- The galleries ---
    // A lantern hangs in every bay; cedar doors and screened windows in
    // the back wall of the one, a long seat in the other.
    let door = Arch { a: 0.5, r: 0.56, yc: 1.75 };
    for (w, top) in &gallery_lanterns {
        let at = hanging_lantern(&mut pierced, &mut brass, *top, 0.35, 1.25, round);
        halos.push((at, 0.42, Color::new(1.0, 0.72, 0.36, 0.5)));
        // Its light on the wall behind it and on the floor under it.
        let right = Vec3::Y.cross(w.inward);
        let behind = vec3(top.x, 1.75, top.z) - w.inward * (GALLERY - 1.0 - 0.012);
        board(&mut spots, behind, right, Vec3::Y, 2.3, 2.3, Color::new(1.0, 0.78, 0.42, 0.5));
        if medium {
            let c = vec3(top.x, 0.008, top.z);
            spots.quad(
                [
                    c + vec3(-1.0, 0.0, 1.0),
                    c + vec3(1.0, 0.0, 1.0),
                    c + vec3(1.0, 0.0, -1.0),
                    c + vec3(-1.0, 0.0, -1.0),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                Color::new(1.0, 0.78, 0.42, 0.4),
            );
        }
    }
    for k in 0..5 {
        let a = first_bay(back, 5) + k as f32 * BAY;
        let out = -GALLERY + 0.02;
        if k % 2 == 1 {
            // A cedar door in a carved frame, studded with brass.
            arch_panel(&mut wood, back, (a, door), (0.0, out), steps, c_tex, tone(CEDAR, 1.1));
            let line: Vec<Vec3> =
                door.curve(steps).iter().map(|p| on(back, a + p.x, p.y, out + 0.01)).collect();
            pipe(&mut plain, &line, 0.03, 5, IVORY);
            for s in [-1.0f32, 1.0] {
                wall_box(
                    &mut plain,
                    back,
                    a + s * 0.53,
                    door.spring() / 2.0,
                    out,
                    vec3(0.06, door.spring(), 0.05),
                    IVORY,
                );
            }
            wall_box(
                &mut wood,
                back,
                a,
                door.spring() / 2.0,
                out + 0.01,
                vec3(0.025, door.spring(), 0.02),
                tone(CEDAR, 0.6),
            );
            if medium {
                for row in 0..5 {
                    for col in 0..4 {
                        let x = a - 0.36 + col as f32 * 0.24;
                        stud(
                            &mut brass,
                            on(back, x, 0.3 + row as f32 * 0.32, out + 0.008),
                            back.inward,
                            0.02,
                        );
                    }
                }
            }
        } else {
            // A window behind a wooden screen, lit from within.
            let c = on(back, a, 1.85, out);
            let first = screens.len();
            board(&mut screens, c, Vec3::X, Vec3::Y, 0.8, 1.1, WHITE);
            for v in &mut screens.vertices[first..] {
                v.uv *= vec2(3.0, 4.0);
            }
            wall_box(&mut wood, back, a, 1.85, out - 0.012, vec3(0.94, 1.24, 0.016), CEDAR);
            if medium {
                // A tall jar under it.
                marble.lathe(
                    on(back, a, 0.0, -GALLERY + 0.32),
                    &[
                        (0.0, 0.1),
                        (0.03, 0.13),
                        (0.3, 0.22),
                        (0.5, 0.2),
                        (0.64, 0.09),
                        (0.72, 0.09),
                        (0.76, 0.13),
                    ],
                    round,
                    rgb(60, 130, 150),
                );
            }
        }
    }
    // The right-hand gallery: a long seat with cushions, a tray table.
    let seat_mid = right.length / 2.0;
    banquette(&mut wood, &mut cloth, &mut stripes, right, seat_mid, 5.4, -GALLERY);
    tray_table(
        &mut brass,
        &mut wood,
        &mut glass,
        on(right, seat_mid, 0.0, -GALLERY + 1.1),
        detailed,
    );
    for s in [-1.0f32, 1.0] {
        let c = on(right, seat_mid + s * BAY, 2.05, -GALLERY + 0.02);
        let first = screens.len();
        board(&mut screens, c, Vec3::Z, Vec3::Y, 0.9, 0.9, WHITE);
        for v in &mut screens.vertices[first..] {
            v.uv *= vec2(3.0, 3.0);
        }
        wall_box(
            &mut wood,
            right,
            seat_mid + s * BAY,
            2.05,
            -GALLERY + 0.008,
            vec3(1.04, 1.04, 0.016),
            CEDAR,
        );
    }
    // A great brass plate on the wall between them.
    let plate = on(right, seat_mid, 2.05, -GALLERY + 0.03);
    disc_facing(&mut brass, plate, right.inward, 0.42, 20, GILT);
    disc_facing(&mut brass, plate + right.inward * 0.006, right.inward, 0.3, 20, tone(GILT, 0.8));
    disc_facing(&mut brass, plate + right.inward * 0.012, right.inward, 0.1, 16, GILT);

    // --- The fountain against the left-hand wall ---
    // A niche of tiles in a carved frame, a brass spout, and a basin the
    // shape of an eight-pointed star with a little jet in the middle.
    let niche = Arch { a: 0.95, r: 1.06, yc: 1.72 };
    let lmid = left.length / 2.0;
    arch_panel(
        &mut tiles,
        left,
        (lmid, niche),
        (DADO, 0.012),
        steps,
        (ZELLIGE_M * 0.62, DADO),
        rgb(255, 250, 236),
    );
    let line: Vec<Vec3> =
        niche.curve(steps).iter().map(|p| on(left, lmid + p.x, p.y, 0.02)).collect();
    pipe(&mut plain, &line, 0.045, 6, IVORY);
    for s in [-1.0f32, 1.0] {
        wall_box(
            &mut plain,
            left,
            lmid + s * 1.2,
            (DADO + 2.86) / 2.0,
            0.02,
            vec3(0.08, 2.86 - DADO, 0.04),
            IVORY,
        );
        wall_box(
            &mut plain,
            left,
            lmid + s * 0.98,
            (DADO + niche.spring()) / 2.0,
            0.02,
            vec3(0.08, niche.spring() - DADO, 0.05),
            IVORY,
        );
    }
    wall_box(&mut plain, left, lmid, 2.86, 0.02, vec3(2.48, 0.08, 0.04), IVORY);
    let spout = on(left, lmid, 1.12, 0.0);
    disc_facing(&mut brass, spout + Vec3::X * 0.02, Vec3::X, 0.12, 16, GILT);
    disc_facing(&mut brass, spout + Vec3::X * 0.03, Vec3::X, 0.07, 12, tone(GILT, 0.8));
    tube(&mut brass, spout, spout + Vec3::X * 0.14, 0.022, 8, GILT);
    let water = Color::new(0.75, 0.9, 1.0, 0.5);
    let mut pool = MeshBuilder::default();
    let fall: Vec<Vec3> = (0..=7)
        .map(|k| {
            let t = k as f32 / 7.0;
            spout + vec3(0.14 + t * 0.3, -t * t * (1.12 - BASIN_H + 0.08), 0.0)
        })
        .collect();
    let bright = vec3(0.9, 0.95, 1.0);
    if kit.alive {
        let fall: Vec<(Vec3, f32)> = fall.iter().map(|p| (*p, 0.034)).collect();
        kit.float(living::stream(&fall, Vec3::ZERO, 0.4, bright));
    } else {
        pipe(&mut clear, &fall, 0.014, 5, water);
    }
    // The basin.
    let star = |r: f32| -> Vec<Vec3> {
        (0..16)
            .map(|k| {
                let a = k as f32 / 16.0 * TAU;
                let r = if k % 2 == 0 { r } else { r * 0.765 };
                BASIN + vec3(a.cos() * r, 0.0, a.sin() * r)
            })
            .collect()
    };
    let (outer, inner) = (star(0.84), star(0.72));
    let level = BASIN_H - 0.09;
    let mut run = 0.0;
    for k in 0..16 {
        let (a, b) = (outer[k], outer[(k + 1) % 16]);
        let len = a.distance(b);
        let n = ((a + b) / 2.0 - BASIN).normalize_or_zero();
        let up = Vec3::Y * BASIN_H;
        let p = [a, b, b + up, a + up];
        let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
        let uv =
            [vec2(run, BASIN_H), vec2(run + len, BASIN_H), vec2(run + len, 0.0), vec2(run, 0.0)]
                .map(|q| q / (ZELLIGE_M * 0.62));
        if flip {
            tiles.quad([p[0], p[3], p[2], p[1]], [uv[0], uv[3], uv[2], uv[1]], WHITE);
        } else {
            tiles.quad(p, uv, WHITE);
        }
        run += len;
        let (c, d) = (inner[k], inner[(k + 1) % 16]);
        face(&mut marble, [a + up, b + up, d + up, c + up], Vec3::Y, MARBLE);
        face(
            &mut marble,
            [c + up, d + up, d + Vec3::Y * level, c + Vec3::Y * level],
            -n,
            tone(MARBLE, 0.85),
        );
        let centre = BASIN + Vec3::Y * level;
        face(
            if kit.alive { &mut pool } else { &mut glass },
            [centre, c + Vec3::Y * level, d + Vec3::Y * level, centre],
            Vec3::Y,
            rgb(30, 110, 130),
        );
    }
    basin_rim(&mut marble, &outer, BASIN_H);
    // The jet: a little marble bowl on a stem, the water rising and falling.
    marble.lathe(
        BASIN,
        &[
            (0.0, 0.1),
            (level + 0.02, 0.07),
            (level + 0.1, 0.05),
            (level + 0.16, 0.2),
            (level + 0.19, 0.22),
            (level + 0.17, 0.17),
            (level + 0.15, 0.0),
        ],
        round,
        MARBLE,
    );
    let jet = BASIN + Vec3::Y * (level + 0.17);
    if kit.alive {
        let blue = Water {
            ripple: 0.16,
            horizon: vec3(0.5, 0.42, 0.38),
            zenith: vec3(0.2, 0.24, 0.4),
            light: vec3(0.0, 2.6, 0.0),
            caustics: 0.9,
            ..Water::POOL
        };
        kit.live(Kind::Water, pool, None, blue.params(), Surface::UNLIT);
        let up = [(jet, 0.03), (jet + Vec3::Y * 0.17, 0.026), (jet + Vec3::Y * 0.33, 0.05)];
        kit.float(living::stream(&up, Vec3::ZERO, 0.3, bright));
        let crown = Motes {
            motion: 2.0,
            glow: 0.6,
            velocity: vec3(0.0, 0.35, 0.0),
            life: 0.38,
            swirl: 1.1,
            ..Motes::DRIFT
        };
        let drops = [Color::new(0.85, 0.95, 1.0, 0.85)];
        let top = jet + Vec3::Y * 0.32;
        kit.float(living::motes_from(crown, &[top], 130, (0.003, 0.007), &drops));
        kit.float(living::spray(&[fall[7]], 24, 0.9));
    } else {
        tube(&mut clear, jet, jet + Vec3::Y * 0.3, 0.012, 5, water);
    }
    for k in 0..if kit.alive { 0 } else { 6 } {
        let a = k as f32 / 6.0 * TAU;
        let d = vec3(a.cos(), 0.0, a.sin());
        let arc: Vec<Vec3> = (0..=5)
            .map(|s| {
                let t = s as f32 / 5.0;
                jet + d * t * 0.16 + Vec3::Y * (0.3 - t * t * 0.28)
            })
            .collect();
        pipe(&mut clear, &arc, 0.006, 3, water);
    }
    if medium && !kit.alive {
        // Rings on the water.
        for r in [0.3f32, 0.48] {
            ring(
                &mut clear,
                BASIN + Vec3::Y * (level + 0.002),
                (Vec3::X, Vec3::Z),
                r,
                0.006,
                12,
                Color::new(0.8, 0.95, 1.0, 0.3),
            );
        }
    }

    // --- The great door in the front wall ---
    let gate = Arch { a: 0.86, r: 0.97, yc: 1.84 };
    let fmid = front.length / 2.0;
    arch_panel(&mut wood, front, (fmid, gate), (0.0, 0.03), steps, c_tex, tone(CEDAR, 1.12));
    spandrel(
        &mut tiles,
        front,
        (fmid, gate),
        (1.12, 2.84),
        (0.014, steps),
        (ZELLIGE_M * 0.62, DADO),
        rgb(255, 250, 236),
    );
    let line: Vec<Vec3> =
        gate.curve(steps).iter().map(|p| on(front, fmid + p.x, p.y, 0.035)).collect();
    pipe(&mut plain, &line, 0.05, 6, IVORY);
    for s in [-1.0f32, 1.0] {
        wall_box(&mut plain, front, fmid + s * 1.16, 1.44, 0.025, vec3(0.09, 2.88, 0.05), IVORY);
        wall_box(
            &mut plain,
            front,
            fmid + s * 0.9,
            gate.spring() / 2.0,
            0.03,
            vec3(0.09, gate.spring(), 0.06),
            IVORY,
        );
        // A ring to knock with on each leaf.
        let knock = on(front, fmid + s * 0.16, 1.1, 0.06);
        disc_facing(&mut brass, knock + Vec3::Y * 0.07, front.inward, 0.04, 10, GILT);
        ring(&mut brass, knock, (Vec3::X, Vec3::Y), 0.07, 0.01, 12, GILT);
    }
    wall_box(&mut plain, front, fmid, 2.86, 0.025, vec3(2.41, 0.09, 0.05), IVORY);
    wall_box(
        &mut wood,
        front,
        fmid,
        gate.spring() / 2.0,
        0.04,
        vec3(0.03, gate.spring(), 0.02),
        tone(CEDAR, 0.55),
    );
    for row in 0..7 {
        for col in 0..6 {
            if !medium && (row + col) % 2 == 1 {
                continue;
            }
            let x = fmid - 0.7 + col as f32 * 0.28;
            let at = on(front, x, 0.22 + row as f32 * 0.3, 0.036);
            stud(&mut brass, at, front.inward, 0.026);
        }
    }
    for (k, p) in door_lanterns.iter().enumerate() {
        let at = hanging_lantern(&mut pierced, &mut brass, *p + Vec3::Y * 0.1, 0.42, 1.1, round);
        // An arm of brass holds it out from the wall.
        tube(&mut brass, vec3(p.x, p.y + 0.1, HZ), *p + Vec3::Y * 0.1, 0.012, 5, GILT);
        halos.push((at, 0.4, Color::new(1.0, 0.72, 0.36, 0.5)));
        let s = if k == 0 { -1.0 } else { 1.0 };
        board(
            &mut spots,
            vec3(p.x + s * 0.1, 2.0, HZ - 0.03),
            -Vec3::X,
            Vec3::Y,
            2.2,
            2.2,
            Color::new(1.0, 0.78, 0.42, 0.55),
        );
    }
    // Low seats each side of the door, with rugs and tray tables.
    for s in [-1.0f32, 1.0] {
        banquette(&mut wood, &mut cloth, &mut stripes, front, fmid + s * 2.95, 2.6, 0.0);
        if medium {
            tray_table(&mut brass, &mut wood, &mut glass, vec3(-s * 2.95, 0.0, HZ - 1.3), detailed);
        }
        let first = stripes.len();
        stripes.grid(
            vec3(-s * 2.95 - 1.5, 0.005, HZ - 0.82),
            vec3(3.0, 0.0, 0.0),
            vec3(0.0, 0.0, -1.15),
            8,
            4,
            WHITE,
            1.0,
        );
        for v in &mut stripes.vertices[first..] {
            v.uv = vec2((v.position.z - HZ) / 1.15, (v.position.x + s * 2.95) / 1.5);
        }
    }
    // Screened windows over the seats.
    for s in [-1.0f32, 1.0] {
        let a = fmid + s * 2.95;
        let c = on(front, a, 2.0, 0.02);
        let first = screens.len();
        board(&mut screens, c, -Vec3::X, Vec3::Y, 1.2, 1.0, WHITE);
        for v in &mut screens.vertices[first..] {
            v.uv *= vec2(4.0, 3.0);
        }
        wall_box(&mut wood, front, a, 2.0, 0.008, vec3(1.36, 1.16, 0.016), CEDAR);
        halos.push((c, 0.6, Color::new(1.0, 0.7, 0.34, 0.14)));
    }

    // --- Round the courtyard: lanterns on the floor, orange trees ---
    for (k, p) in standing.iter().enumerate() {
        if k == 3 {
            continue;
        }
        let at = standing_lantern(&mut pierced, &mut brass, *p, 1.0);
        halos.push((at, 0.45, Color::new(1.0, 0.72, 0.36, 0.5)));
        // Its pattern of light on the floor and on the wall beside it.
        let c = vec3(p.x, 0.008, p.z);
        spots.quad(
            [
                c + vec3(-1.3, 0.0, 1.3),
                c + vec3(1.3, 0.0, 1.3),
                c + vec3(1.3, 0.0, -1.3),
                c + vec3(-1.3, 0.0, -1.3),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(1.0, 0.78, 0.42, 0.55),
        );
        let n = if p.x < 0.0 { Vec3::X } else { -Vec3::X };
        let on_wall = vec3(p.x.signum() * (HX - 0.03), 0.9, p.z);
        board(
            &mut spots,
            on_wall,
            Vec3::Y.cross(n),
            Vec3::Y,
            2.4,
            2.4,
            Color::new(1.0, 0.78, 0.42, 0.55),
        );
    }
    for (k, z) in [1.95f32, -1.95].iter().enumerate() {
        orange_tree(&mut marble, &mut leaves, vec3(-HX + 0.6, 0.0, *z), 600 + k as u32 * 17, round);
    }
    // The lamp's pattern on the floor round the table.
    spots.quad(
        [
            vec3(-3.4, 0.007, 2.6),
            vec3(3.4, 0.007, 2.6),
            vec3(3.4, 0.007, -2.6),
            vec3(-3.4, 0.007, -2.6),
        ],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        Color::new(1.0, 0.8, 0.46, 0.4),
    );

    lit.add(kit, tiles, zellige_tex);
    lit.add(kit, stucco, plaster_tex);
    lit.shiny(kit, wood, cedar_tex, SATIN);
    lit.shiny(kit, marble, None, VARNISH);
    gild(&mut brass);
    lit.shiny(kit, brass, None, BRASS);
    lit.add(kit, plain, None);
    lit.add(kit, cloth, None);
    lit.add(kit, stripes, kilim_tex);
    lit.shiny(kit, glass, None, GLASS);
    lit.add(kit, lively::stir(leaves, 0.02), None);
    add_glow(kit, pierced, pierced_tex);
    add_glow(kit, screens, lattice_tex);
    kit.add(clear, None, Surface::baked(1.0, 160.0, 0.5), Layer::Blended);
    kit.add(spots, light_tex, Surface::UNLIT, Layer::Blended);
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// A brass stud on a door: a little pyramid facing `out`.
fn stud(mb: &mut MeshBuilder, at: Vec3, out: Vec3, r: f32) {
    let side = Vec3::Y.cross(out).normalize_or_zero();
    let tip = at + out * r * 0.8;
    let corners = [at - side * r, at - Vec3::Y * r, at + side * r, at + Vec3::Y * r];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let n = ((a + b) / 2.0 - at).normalize_or_zero() + out;
        face(mb, [a, b, tip, tip], n.normalize_or_zero(), GILT);
    }
}

/// A rounded marble edge round the top of the basin.
fn basin_rim(mb: &mut MeshBuilder, outline: &[Vec3], y: f32) {
    for k in 0..outline.len() {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        tube(mb, a + Vec3::Y * y, b + Vec3::Y * y, 0.014, 4, MARBLE);
    }
}

/// Gives brass its look before the light is baked in: bright where it
/// faces up, deep underneath, and banded round every turned part.
fn gild(mb: &mut MeshBuilder) {
    for v in &mut mb.vertices {
        let n = v.normal;
        let band = 0.5 + 0.5 * (n.z.atan2(n.x) * 3.0 + 0.6).cos();
        let k = 0.62 + 0.3 * band + n.y * 0.22;
        for c in v.color.iter_mut().take(3) {
            *c = (*c as f32 * k).min(255.0) as u8;
        }
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three great lanterns of pierced brass on a
/// brass rod, which hangs by chains from a cable strung across the
/// courtyard.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 24 } else { 14 };
    let pierced_tex = Some(kit.texture(pierced(), true));
    let mut shell = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let rod_y = LAMP_Y + 0.62;
    for (k, x) in lamp_xs(reach).into_iter().enumerate() {
        let at = vec3(x, LAMP_Y, 0.0);
        // The middle lantern is the largest.
        let s = if k == 1 { 1.0 } else { 0.9 };
        let rim = 0.15;
        // The skirt, the belly and the dome, all pierced.
        pierced_lathe(
            &mut shell,
            at,
            &[
                (0.0, rim),
                (0.03, rim + 0.012),
                (0.1, 0.175 * s),
                (0.18, 0.18 * s),
                (0.26, 0.135 * s),
                (0.31, 0.09 * s),
                (0.34, 0.06 * s),
            ],
            segs,
            1.0,
        );
        brass.lathe(
            at,
            &[(-0.012, rim + 0.012), (0.0, rim + 0.016), (0.012, rim + 0.008)],
            segs,
            GILT,
        );
        brass.lathe(
            at + Vec3::Y * 0.34,
            &[
                (0.0, 0.064 * s),
                (0.015, 0.08 * s),
                (0.03, 0.05 * s),
                (0.07, 0.04),
                (0.11, 0.016),
                (0.15, 0.012),
            ],
            segs,
            GILT,
        );
        // The light inside.
        glow.disc(at + Vec3::Y * 0.1, 0.17 * s, segs, rgb(255, 214, 140));
        glow.frustum_at(at, 0.002, rim * 0.99, 0.1, 0.172 * s, segs, rgb(255, 196, 110));
        glow.disc(at + Vec3::Y * 0.06, 0.04, 14, rgb(255, 250, 232));
        // The chain up to the rod.
        let links = 6;
        for j in 0..links {
            let y0 = LAMP_Y + 0.5 + (rod_y - LAMP_Y - 0.5) * j as f32 / links as f32;
            let y1 = LAMP_Y + 0.5 + (rod_y - LAMP_Y - 0.5) * (j + 1) as f32 / links as f32;
            let off = if j % 2 == 0 { Vec3::X } else { Vec3::Z } * 0.006;
            tube(&mut brass, vec3(x, y0, 0.0) + off, vec3(x, y1, 0.0) + off, 0.004, 4, GILT);
        }
        ring(&mut brass, at + Vec3::Y * 0.505, (Vec3::X, Vec3::Y), 0.016, 0.004, 6, GILT);
    }
    // The rod, with a ball at each end and a crescent over the middle.
    let half = 0.6 + grow;
    tube(&mut brass, vec3(-half, rod_y, 0.0), vec3(half, rod_y, 0.0), 0.014, 8, GILT);
    for sx in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(sx * half, rod_y, 0.0), 0.03, 8, GILT);
    }
    if quality >= Quality::Medium {
        let c = vec3(0.0, rod_y + 0.1, 0.0);
        for k in 0..10 {
            let a = |k: i32| -0.5 + k as f32 / 10.0 * (PI + 1.0);
            let p = |k: i32| c + vec3(a(k).cos() * 0.07, a(k).sin() * 0.07 - 0.02, 0.0);
            tube(&mut brass, p(k), p(k + 1), 0.006, 4, GILT);
        }
    }
    // Two chains up to a cable strung across the courtyard from eaves to
    // eaves.
    let low = vec3(0.0, HEIGHT + 0.35, 0.0);
    for sx in [-1.0f32, 1.0] {
        tube(&mut brass, vec3(sx * (0.42 + grow), rod_y, 0.0), low, 0.005, 5, tone(GILT, 0.8));
    }
    ball(&mut brass, low, 0.03, 8, GILT);
    let cable: Vec<Vec3> = (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0 * 2.0 - 1.0;
            low + vec3(0.0, t * t * (TOP - 0.5 - low.y), t * HZ)
        })
        .collect();
    pipe(&mut iron, &cable, 0.008, 4, rgb(40, 34, 30));
    gild(&mut brass);
    kit.add(shell, pierced_tex, Surface::UNLIT, Layer::Lamp);
    kit.add(brass, None, Surface::baked(1.4, 80.0, 0.5), Layer::Lamp);
    kit.add(iron, None, Surface::UNLIT, Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// How far `p` is outside an eight-pointed star of size `r` (two squares,
/// one turned an eighth); negative inside.
fn star8(p: Vec2, r: f32) -> f32 {
    let square = p.x.abs().max(p.y.abs()) - r;
    let turned = (p.x.abs() + p.y.abs()) * FRAC_1_SQRT_2 - r;
    square.min(turned)
}

/// Zellige: eight-pointed stars in blue and green with white and ochre
/// hearts, and the crosses between them, every piece cut and glazed by
/// hand (tileable; four stars each way).
fn zellige() -> Pixels {
    const BLUE: [f32; 3] = [0.1, 0.24, 0.62];
    const GREEN: [f32; 3] = [0.07, 0.44, 0.33];
    const WHITE: [f32; 3] = [0.94, 0.92, 0.85];
    const OCHRE: [f32; 3] = [0.88, 0.62, 0.2];
    const BLACK: [f32; 3] = [0.1, 0.1, 0.15];
    const TEAL: [f32; 3] = [0.14, 0.52, 0.56];
    const GROUT: [f32; 3] = [0.8, 0.76, 0.66];
    tx::image_wh_smooth(512, 512, |u, v| {
        let (gx, gy) = (u * 4.0, v * 4.0);
        let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
        let p = vec2(gx.fract() - 0.5, gy.fract() - 0.5);
        const R: f32 = 0.3536;
        let d = star8(p, R);
        // Which piece this is (for its glaze), its colour, and how near
        // its edge.
        let (piece, c, edge) = if d < 0.0 {
            let (mid, heart) = (star8(p, 0.22), star8(p, 0.115));
            // The points of the star, between its outline and its heart.
            let point = ((p.y.atan2(p.x) / TAU + 1.0) * 8.0 + 0.5).floor() as i32 % 8;
            if heart < 0.0 {
                let dot = p.length() - 0.05;
                if dot < 0.0 { (1, BLACK, -dot) } else { (2, OCHRE, dot.min(-heart)) }
            } else if mid < 0.0 {
                (3, WHITE, (-mid).min(heart))
            } else {
                let c = if (ix + iy) % 2 == 0 { BLUE } else { GREEN };
                let ray = {
                    let a = (p.y.atan2(p.x) / TAU + 1.0) * 8.0 + 0.5;
                    (a.fract() - 0.5).abs().min(0.5 - (a.fract() - 0.5).abs()) * p.length() * 0.78
                };
                (4 + point, c, (-d).min(mid).min(ray))
            }
        } else {
            // The cross round the nearest corner of the cell.
            let q = vec2(p.x - p.x.signum() * 0.5, p.y - p.y.signum() * 0.5);
            let small = star8(q, 0.1);
            let lozenge = (q.x.abs() + q.y.abs()) - 0.25;
            if small < 0.0 {
                (20, OCHRE, -small)
            } else if lozenge < 0.0 {
                (21, TEAL, small.min(-lozenge))
            } else {
                let arm = if q.x.abs() > q.y.abs() { 22 } else { 23 };
                (arm, WHITE, d.min(lozenge).min((q.x.abs() - q.y.abs()).abs() * 0.7))
            }
        };
        let cell = if piece >= 20 {
            (ix + (p.x > 0.0) as i32) % 4 * 7 + (iy + (p.y > 0.0) as i32) % 4
        } else {
            ix * 5 + iy * 11
        };
        let glaze =
            0.86 + hash(cell, piece, 211) * 0.2 + (noise(u * 64.0, v * 64.0, 64, 213) - 0.5) * 0.08;
        let c = c.map(|k| k * glaze);
        tx::to8(if edge < 0.012 { tx::mix(GROUT, c, edge / 0.012 * 0.5) } else { c })
    })
}

/// How high the carving of the plaster stands at a point: `u` across one
/// repeat, `t` down from the frieze (both 0..1).
fn carving(u: f32, t: f32) -> f32 {
    let ridge =
        |f: f32, w: f32| (1.0 - (f.fract() - 0.5).abs().mul_add(-2.0, 1.0) / w).clamp(0.0, 1.0);
    if t < 0.012 || (0.15..0.165).contains(&t) || (0.875..0.89).contains(&t) || t > 0.988 {
        // The fillets between the bands.
        1.0
    } else if t < 0.15 {
        // A band of stars, their outlines standing proud.
        let p = vec2((u * 8.0).fract() - 0.5, (t - 0.081) / 0.125);
        let d = star8(p, 0.33).abs();
        let inner = star8(p, 0.14);
        if inner < 0.0 { 0.8 } else { (1.0 - d / 0.07).clamp(0.0, 1.0) }
    } else if t < 0.875 {
        // A net of lobed lozenges, a leaf in each.
        let (a, b) = (u * 8.0, (t - 0.165) / 0.142);
        let wave = 0.5 * (a * TAU).cos();
        let net = ridge(b + wave, 0.2).max(ridge(b - wave, 0.2));
        let leaf = {
            let p = vec2((a + 0.5).fract() - 0.5, (b + 0.5).fract() - 0.5);
            let q = vec2(a.fract() - 0.5, b.fract() - 0.5);
            let bud = |p: Vec2| (1.0 - (p.x.abs() * 2.2 + p.y.abs() * 1.3) / 0.2).clamp(0.0, 1.0);
            bud(p).max(bud(q))
        };
        net.max(leaf * 0.8)
    } else {
        // A row of stepped battlements.
        let f = ((u * 12.0).fract() - 0.5).abs();
        let h = (t - 0.89) / 0.098;
        let step = if f < 0.12 {
            0.08
        } else if f < 0.25 {
            0.36
        } else if f < 0.38 {
            0.64
        } else {
            0.9
        };
        if h > step { 1.0 } else { 0.0 }
    }
}

/// Carved plaster, the height of the wall between the tiles and the cedar
/// frieze: a band of stars, a net of lozenges, a row of battlements
/// (tileable across).
fn plaster() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let h = carving(u, v);
        let e = 1.0 / 400.0;
        // Lit from above and a little from the left.
        let slope = (h - carving(u + e, v)) * 0.5 + (h - carving(u, v + e));
        let grain = fbm(u * 16.0, v * 16.0, 16, 221, 4);
        let k = 0.8 + h * 0.1 + slope.clamp(-1.0, 1.0) * 0.13 + (grain - 0.5) * 0.07;
        let warm = tx::mix([0.9, 0.8, 0.66], [1.0, 0.97, 0.9], h);
        tx::to8(warm.map(|c| c * k))
    })
}

/// The floor: eight-sided terracotta tiles, each fired a little
/// differently, with small glazed squares of blue and green between them
/// (tileable; four tiles each way).
fn floor_tiles() -> Pixels {
    tx::image_wh_smooth(512, 512, |u, v| {
        let (gx, gy) = (u * 4.0, v * 4.0);
        let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
        let p = vec2(gx.fract() - 0.5, gy.fract() - 0.5);
        // The little square set on its point at the nearest corner.
        let q = vec2(0.5 - p.x.abs(), 0.5 - p.y.abs());
        let inset = q.x + q.y;
        let (cx, cy) = ((ix + (p.x > 0.0) as i32) % 4, (iy + (p.y > 0.0) as i32) % 4);
        let grain = fbm(u * 32.0, v * 32.0, 32, 231, 4);
        let wear = 0.86 + fbm(u * 4.0, v * 4.0, 4, 233, 4) * 0.26;
        let mut c;
        let edge;
        if inset < 0.2 {
            let k = 0.85 + hash(cx, cy, 235) * 0.25;
            c = if (cx + cy) % 2 == 0 { [0.12, 0.26, 0.5] } else { [0.1, 0.4, 0.32] };
            if inset < 0.07 {
                c = [0.84, 0.76, 0.58];
            }
            c = c.map(|x| x * k);
            edge = 0.2 - inset;
        } else {
            let fired = hash(ix, iy, 237);
            c = tx::mix([0.6, 0.3, 0.19], [0.74, 0.45, 0.28], fired);
            c = c.map(|x| x * (0.88 + grain * 0.24));
            edge = (inset - 0.2).min((0.5 - p.x.abs()).min(0.5 - p.y.abs()) * 1.4);
        }
        let mut c = c.map(|x| x * wear);
        if edge < 0.016 {
            c = tx::mix(c, [0.66, 0.6, 0.5], 0.85);
        }
        tx::to8(c)
    })
}

/// Carved cedar: panels with a star cut into each, in a grooved frame,
/// the grain running up them (tileable; two panels each way).
fn cedar() -> Pixels {
    let height = |u: f32, v: f32| -> f32 {
        let p = vec2((u * 2.0).fract() - 0.5, (v * 2.0).fract() - 0.5);
        let frame = p.x.abs().max(p.y.abs());
        if frame > 0.46 {
            0.3
        } else if frame > 0.4 {
            1.0
        } else if frame > 0.36 {
            0.2
        } else {
            let d = star8(p, 0.24);
            let inner = star8(p, 0.1);
            if inner < 0.0 {
                1.0
            } else if d < 0.0 {
                0.35
            } else {
                0.75
            }
        }
    };
    tx::image_wh_smooth(256, 256, move |u, v| {
        let h = height(u, v);
        let e = 1.0 / 220.0;
        let slope = (h - height(u + e, v)) * 0.5 + (h - height(u, v + e));
        let grain = fbm(u * 24.0, v * 3.0, 3, 241, 4);
        let ring = (fbm(u * 4.0, v * 2.0, 2, 243, 3) * 14.0).fract();
        let k = 0.66 + h * 0.22 + slope.clamp(-1.0, 1.0) * 0.2 + (grain - 0.5) * 0.24 - ring * 0.08;
        tx::to8([0.74 * k, 0.5 * k, 0.33 * k])
    })
}

/// A woven rug: bands of red, indigo, saffron and cream, some with
/// lozenges or a zigzag (tileable).
fn kilim() -> Pixels {
    const RED: [f32; 3] = [0.62, 0.13, 0.12];
    const INDIGO: [f32; 3] = [0.12, 0.16, 0.38];
    const SAFFRON: [f32; 3] = [0.88, 0.6, 0.16];
    const CREAM: [f32; 3] = [0.9, 0.84, 0.7];
    const BLACK: [f32; 3] = [0.1, 0.08, 0.08];
    tx::image_wh_smooth(256, 256, |u, v| {
        let band = (v * 16.0).floor() as i32;
        let f = (v * 16.0).fract();
        let tri = ((u * 8.0).fract() - 0.5).abs() * 2.0;
        let c = match band {
            0 | 8 => RED,
            1 | 9 => {
                if (tri - f).abs() < 0.22 {
                    CREAM
                } else {
                    INDIGO
                }
            }
            2 | 10 => RED,
            3 | 7 | 11 | 15 => {
                if f < 0.3 || f > 0.7 {
                    BLACK
                } else {
                    SAFFRON
                }
            }
            4 | 6 => CREAM,
            5 => {
                let lozenge = tri + (f - 0.5).abs() * 2.0;
                if lozenge < 0.5 {
                    RED
                } else if lozenge < 0.8 {
                    INDIGO
                } else {
                    CREAM
                }
            }
            12 | 14 => INDIGO,
            _ => {
                let lozenge = (1.0 - tri) + (f - 0.5).abs() * 2.0;
                if lozenge < 0.55 { SAFFRON } else { INDIGO }
            }
        };
        let weave = 0.88 + hash((u * 256.0) as i32, (v * 128.0) as i32, 251) * 0.16;
        tx::to8(c.map(|k| k * weave))
    })
}

/// Pierced brass with the lamp alight behind it: stars and round holes
/// through hammered sheet (tileable).
fn pierced() -> Pixels {
    tx::image_wh_smooth(128, 128, |u, v| {
        let p = vec2((u * 2.0).fract() - 0.5, (v * 2.0).fract() - 0.5);
        let q = vec2(0.5 - p.x.abs(), 0.5 - p.y.abs());
        let hole = star8(p, 0.2).min(q.length() - 0.11).min(
            (p.length() - 0.33).abs() - 0.02
                + if (p.y.atan2(p.x) * 8.0).sin() > 0.0 { 0.0 } else { 0.1 },
        );
        if hole < 0.0 {
            tx::to8(tx::mix([1.0, 0.8, 0.4], [1.0, 0.95, 0.72], (-hole / 0.1).min(1.0)))
        } else {
            let hammered = 0.8 + noise(u * 24.0, v * 24.0, 24, 261) * 0.3;
            let rim = (hole / 0.04).min(1.0);
            tx::to8([0.52, 0.34, 0.1].map(|k| k * hammered * (0.55 + 0.45 * rim)))
        }
    })
}

/// A wooden screen of turned spindles before a lamplit room (tileable).
fn lattice() -> Pixels {
    tx::image_wh_smooth(128, 128, |u, v| {
        let (a, b) = ((u + v) * 4.0, (u - v + 1.0) * 4.0);
        let (fa, fb) = ((a.fract() - 0.5).abs(), (b.fract() - 0.5).abs());
        let bar = fa.min(fb);
        let bead = vec2(fa, fb).length();
        if bar < 0.17 || bead < 0.27 {
            let round = (bar / 0.17).min(1.0);
            let k = 0.5 + 0.5 * (1.0 - round) + if bead < 0.27 { 0.25 } else { 0.0 };
            tx::to8([0.3 * k, 0.16 * k, 0.08 * k])
        } else {
            let k = 0.86 + noise(u * 8.0, v * 8.0, 8, 271) * 0.2;
            tx::to8([1.0 * k, 0.66 * k, 0.26 * k])
        }
    })
}

/// The light a pierced lantern throws: rings of little stars and dots,
/// fading away from the lantern (white, see-through between the spots).
fn lantern_light() -> Pixels {
    let size: u16 = 256;
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let p = vec2(
                (x as f32 + 0.5) / size as f32 * 2.0 - 1.0,
                (y as f32 + 0.5) / size as f32 * 2.0 - 1.0,
            );
            let r = p.length();
            let a = p.y.atan2(p.x) / TAU + 0.5;
            // Rings of spots, more of them in the wider rings.
            let ring = (r * 7.0).floor();
            let count = 6.0 + ring * 5.0;
            let turn = a * count + ring * 0.37;
            let local = vec2((turn.fract() - 0.5) * 1.1, (r * 7.0).fract() - 0.5);
            let spot =
                if (ring as i32) % 2 == 0 { -star8(local, 0.26) } else { 0.24 - local.length() };
            let lit = (spot / 0.1).clamp(0.0, 1.0);
            let fade = (1.0 - r).clamp(0.0, 1.0);
            let alpha = (lit * fade.powf(1.2) * 0.9 + fade.powi(3) * 0.35).min(1.0);
            rgba.extend_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Pixels { width: size, height: size, rgba }
}

// --- The shop's picture --------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::theme_art::{gradient, quad, rgb, rgba};
    let x = |f: f32| wall.x + wall.w * f;
    let y = |f: f32| wall.y + wall.h * f;
    let bottom = wall.y + wall.h;
    // The dusk sky over the wall, and the first stars.
    gradient(wall, rgb(16, 22, 74), rgb(62, 64, 130), 4);
    for (sx, sy) in
        [(0.06f32, 0.05f32), (0.2, 0.11), (0.38, 0.04), (0.6, 0.1), (0.78, 0.05), (0.93, 0.12)]
    {
        draw_circle(x(sx), y(sy), 0.8, rgb(255, 246, 220));
    }
    // The wall: green tiles on the eaves, a cedar frieze, carved plaster,
    // and a dado of blue and green tiles.
    let eaves = y(0.18);
    draw_rectangle(wall.x, eaves, wall.w, bottom - eaves, rgb(226, 208, 176));
    draw_rectangle(wall.x, eaves, wall.w, wall.h * 0.05, rgb(34, 118, 88));
    draw_rectangle(wall.x, y(0.23), wall.w, wall.h * 0.06, rgb(112, 62, 34));
    let dado = y(0.7);
    draw_rectangle(wall.x, dado, wall.w, bottom - dado, rgb(34, 70, 150));
    let n = 22;
    for k in 0..n {
        let cx = wall.x + wall.w * (k as f32 + 0.5) / n as f32;
        let cy = (dado + bottom) / 2.0;
        let s = (bottom - dado) * 0.36;
        let c = if k % 2 == 0 { rgb(236, 228, 204) } else { rgb(40, 150, 116) };
        quad(vec2(cx, cy - s), vec2(cx + s, cy), vec2(cx, cy + s), vec2(cx - s, cy), c);
    }
    draw_line(wall.x, dado, wall.x + wall.w, dado, 1.0, rgb(240, 234, 214));
    // Three horseshoe arches on slim columns, a lamplit gallery behind.
    let r = wall.h * 0.2;
    let cy = y(0.52);
    for k in 0..3 {
        let cx = x(0.2 + k as f32 * 0.3);
        draw_circle(cx, cy, r + 1.2, rgb(246, 240, 224));
        draw_circle(cx, cy, r, rgb(128, 66, 30));
        draw_rectangle(
            cx - r * 0.88,
            cy + r * 0.45,
            r * 1.76,
            bottom - cy - r * 0.45,
            rgb(128, 66, 30),
        );
        draw_rectangle(cx - r * 0.88, dado, r * 1.76, bottom - dado, rgb(96, 50, 30));
        draw_circle(cx, cy + r * 0.25, r * 0.7, rgba(255, 176, 80, 0.3));
        // The lantern in the arch.
        draw_line(cx, cy - r, cx, cy - r * 0.1, 1.0, rgb(50, 32, 12));
        let s = r * 0.26;
        quad(
            vec2(cx, cy - s),
            vec2(cx + s * 0.7, cy + s * 0.2),
            vec2(cx, cy + s * 1.3),
            vec2(cx - s * 0.7, cy + s * 0.2),
            rgb(255, 226, 140),
        );
    }
    for k in 0..6 {
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let cx = x(0.2 + (k / 2) as f32 * 0.3) + side * r * 0.98;
        draw_rectangle(cx - 1.0, cy + r * 0.6, 2.0, bottom - cy - r * 0.6, rgb(244, 240, 230));
        draw_rectangle(cx - 2.0, cy + r * 0.45, 4.0, r * 0.18, rgb(244, 240, 230));
    }
    // The floor: terracotta tiles, their joints narrowing with distance.
    gradient(floor, rgb(176, 98, 60), rgb(132, 66, 42), 4);
    let joint = rgba(70, 34, 22, 0.5);
    for k in 0..=12 {
        let t = k as f32 / 12.0 - 0.5;
        let far = (table_c.x + t * floor.w * 1.1).clamp(floor.x, floor.x + floor.w);
        let near = (table_c.x + t * floor.w * 1.7).clamp(floor.x, floor.x + floor.w);
        draw_line(far, floor.y, near, floor.y + floor.h, 1.0, joint);
    }
    for j in 1..4 {
        let fy = floor.y + floor.h * (j as f32 / 4.0).powf(1.4);
        draw_line(floor.x, fy, floor.x + floor.w, fy, 1.0, joint);
    }
    draw_rectangle(floor.x, floor.y, floor.w, floor.h * 0.25, rgba(255, 190, 90, 0.16));
    // An orange tree in a blue pot.
    let foot = vec2(x(0.94), floor.y + floor.h * 0.3);
    let s = wall.h * 0.1;
    quad(
        foot + vec2(-s, -s * 1.6),
        foot + vec2(s, -s * 1.6),
        foot + vec2(s * 0.7, 0.0),
        foot + vec2(-s * 0.7, 0.0),
        rgb(40, 96, 160),
    );
    draw_line(foot.x, foot.y - s * 1.6, foot.x, y(0.5), 1.5, rgb(100, 76, 52));
    draw_circle(foot.x, y(0.44), wall.h * 0.16, rgb(36, 100, 44));
    draw_circle(foot.x - wall.h * 0.05, y(0.4), wall.h * 0.08, rgb(52, 124, 52));
    for (ox, oy) in [(-0.08f32, 0.02f32), (0.06, 0.06), (0.01, -0.09), (0.09, -0.04)] {
        draw_circle(foot.x + wall.h * ox, y(0.44) + wall.h * oy, 1.3, rgb(255, 150, 30));
    }
    // The lamp: three pierced brass lanterns on a rod.
    let top = y(0.2);
    let rod = y(0.26);
    draw_line(table_c.x, wall.y, table_c.x, rod, 1.0, rgb(80, 56, 20));
    draw_line(
        table_c.x - table_w * 0.26,
        rod,
        table_c.x + table_w * 0.26,
        rod,
        1.5,
        rgb(206, 150, 54),
    );
    for k in -1..=1 {
        let lx = table_c.x + k as f32 * table_w * 0.22;
        let s = table_w * 0.065;
        draw_circle(lx, top + s * 2.4, s * 2.2, rgba(255, 190, 90, 0.18));
        quad(
            vec2(lx, rod),
            vec2(lx + s, top + s * 2.2),
            vec2(lx, top + s * 3.4),
            vec2(lx - s, top + s * 2.2),
            rgb(206, 150, 54),
        );
        draw_circle(lx, top + s * 2.3, s * 0.5, rgb(255, 240, 180));
    }
}
