//! Lighthouse: the lantern room of a lighthouse: the great lens turning
//! light, glass all round on a stormy sea, brass and a spiral stair.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//! Storm panes in a lattice of iron stand on a low panelled wall on every
//! side, a dome of riveted plates rises over them to a brass boss, and the
//! night sea is painted on a ring a few metres out, beyond the gallery.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::Turn;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, VARNISH, add_glow, band, cell, lamp_xs, light, table_lights,
    walls,
};
use crate::living::View;
use crate::more_halls::both;
use crate::room::{HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, fine_wood, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect): painted iron does not, and the stair
/// well under the floor must not be mirrored above it.
pub const MIRROR_FADE: f32 = 0.0;

/// The top of the low wall under the glass, the foot of the dome, and how
/// far the dome rises above it.
const SILL: f32 = 1.0;
const EAVES: f32 = 2.9;
const RISE: f32 = 1.45;
/// How far outside the glass the painted sea stands, and the heights of
/// its foot and of its top.
const OUT: f32 = 6.0;
const DEEP: f32 = -4.0;
const CROWN: f32 = 8.0;
/// The height of the horizon on the painted sea.
const HORIZON: f32 = 1.5;
/// Where the lens stands, the height of its focal plane, and the way one
/// of its two beams points (the other the opposite way).
const LENS: Vec3 = vec3(-4.8, 0.0, 0.0);
const FOCUS: f32 = 1.95;
const BEAM: Vec3 = vec3(-0.0995, 0.0, 0.995);
/// The well of the spiral stair and its radius.
const WELL: Vec3 = vec3(4.45, 0.0, 2.9);
const WELL_R: f32 = 0.8;
/// The half width of the panelled part of the right-hand wall.
const SERVICE: f32 = 2.0;

const IRON: Color = Color::new(0.1, 0.12, 0.13, 1.0);
const GREEN: Color = Color::new(0.1, 0.25, 0.22, 1.0);
const GOLD: Color = Color::new(0.86, 0.68, 0.34, 1.0);
const ROPE: Color = Color::new(0.74, 0.64, 0.44, 1.0);
const PAINT: Color = Color::new(0.78, 0.8, 0.8, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.08, 0.09, 0.12)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.12, Color::new(1.0, 0.86, 0.6, 1.0))
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

/// A number in 0..1 that is always the same for the same thing and part.
fn rnd(i: usize, j: u32) -> f32 {
    hash(i as i32, j as i32, 6113)
}

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// `c` with `k` times the light `l` added.
fn lift(c: [f32; 3], l: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| c[i] + l[i] * k)
}

/// The builders of the hall, one for each texture and finish.
#[derive(Default)]
struct Parts {
    /// Painted and bare iron (plain colours, a satin sheen).
    iron: MeshBuilder,
    /// The panelling.
    panel: MeshBuilder,
    /// The plates of the dome.
    dome: MeshBuilder,
    /// Mahogany.
    wood: MeshBuilder,
    brass: MeshBuilder,
    /// Plain matte colours: rope, canvas, paper.
    plain: MeshBuilder,
    /// The sheet of flags, dials and papers.
    papers: MeshBuilder,
    /// What shines by itself: flames, the lit glass of the lanterns.
    glowing: MeshBuilder,
    /// The prisms of the lens.
    prisms: MeshBuilder,
    /// See-through glass.
    glass: MeshBuilder,
    /// Halos: where, how wide, their colour.
    glows: Vec<(Vec3, f32, Color)>,
}

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], uv: [Vec2; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    if n.dot(out) < 0.0 {
        mb.quad([p[0], p[3], p[2], p[1]], [uv[0], uv[3], uv[2], uv[1]], color);
    } else {
        mb.quad(p, uv, color);
    }
}

/// A box from its centre and its three half axes (any way up); the
/// texture, if any, runs along `ax` at one tile a metre.
fn obox(mb: &mut MeshBuilder, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, color: Color) {
    let (lx, ly, lz) = (ax.length(), ay.length(), az.length());
    let o = vec2(c.x * 0.37 + c.z * 0.61, c.y * 0.53 + c.z * 0.29);
    for (n, p, q, lp, lq) in [
        (ay, ax, az, lx, lz),
        (-ay, ax, az, lx, lz),
        (az, ax, ay, lx, ly),
        (-az, ax, ay, lx, ly),
        (ax, ay, az, ly, lz),
        (-ax, ay, az, ly, lz),
    ] {
        let m = c + n;
        let corners = [m - p - q, m + p - q, m + p + q, m - p + q];
        let uv = [(-lq, -lp), (-lq, lp), (lq, lp), (lq, -lp)].map(|(a, b)| o + vec2(a, b));
        face(mb, corners, uv, n, color);
    }
}

/// A box with its sides along the axes: centre and half sizes.
fn abox(mb: &mut MeshBuilder, c: Vec3, half: Vec3, color: Color) {
    // The grain along its longest side.
    if half.x >= half.y && half.x >= half.z {
        obox(mb, c, Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z, color);
    } else if half.z >= half.y {
        obox(mb, c, Vec3::Z * half.z, Vec3::Y * half.y, Vec3::X * half.x, color);
    } else {
        obox(mb, c, Vec3::Y * half.y, Vec3::X * half.x, Vec3::Z * half.z, color);
    }
}

/// A bar from `a` to `b`, `w` wide and `h` deep.
fn bar(mb: &mut MeshBuilder, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let side = if axis.y.abs() > 0.99 { Vec3::X } else { axis.cross(Vec3::Y).normalize_or_zero() };
    let up = side.cross(axis);
    obox(mb, (a + b) / 2.0, (b - a) / 2.0, up * h / 2.0, side * w / 2.0, color);
}

/// A round bar through `pts` (point, radius): a rail, a rib, a rope. The
/// texture goes once round it and once along it.
fn limb(mb: &mut MeshBuilder, pts: &[(Vec3, f32)], sides: u32, color: Color) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let total: f32 = pts.windows(2).map(|w| (w[1].0 - w[0].0).length()).sum();
    let first = mb.len() as u16;
    let mut side = Vec3::X;
    let mut along = 0.0;
    for i in 0..n {
        let (p, r) = pts[i];
        let t = (pts[(i + 1).min(n - 1)].0 - pts[i.saturating_sub(1)].0).normalize_or_zero();
        if i == 0 {
            let reference = if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
            side = t.cross(reference).normalize_or_zero();
        } else {
            along += (p - pts[i - 1].0).length();
            side = (side - t * side.dot(t)).normalize_or_zero();
        }
        let up = t.cross(side);
        for k in 0..=sides {
            let a = k as f32 / sides as f32 * TAU;
            let d = side * a.cos() + up * a.sin();
            let uv = vec2(k as f32 / sides as f32, along / total.max(1e-4));
            mb.push(p + d * r, uv, d, color);
        }
    }
    let stride = sides as u16 + 1;
    for i in 0..n as u16 - 1 {
        for k in 0..sides as u16 {
            let a = first + i * stride + k;
            let b = a + stride;
            mb.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
}

/// A straight rod from `a` to `b`.
fn rod(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, sides: u32, color: Color) {
    limb(mb, &[(a, r), (b, r)], sides, color);
}

/// A ball, `squash` times as tall as it is wide.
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

/// An arc of round rod in the plane of `u` and `v`, from the angle `from`
/// to `to`.
#[derive(Clone, Copy)]
struct Arc {
    c: Vec3,
    u: Vec3,
    v: Vec3,
    radius: f32,
    from: f32,
    to: f32,
}

fn arc(mb: &mut MeshBuilder, a: Arc, r: f32, (segs, sides): (u32, u32), color: Color) {
    let pts: Vec<(Vec3, f32)> = (0..=segs)
        .map(|k| {
            let t = a.from + (a.to - a.from) * k as f32 / segs as f32;
            (a.c + (a.u * t.cos() + a.v * t.sin()) * a.radius, r)
        })
        .collect();
    limb(mb, &pts, sides, color);
}

/// A whole ring of round rod in the plane of `u` and `v`.
fn ring(
    mb: &mut MeshBuilder,
    c: Vec3,
    (u, v): (Vec3, Vec3),
    radius: f32,
    r: f32,
    res: (u32, u32),
    color: Color,
) {
    arc(mb, Arc { c, u, v, radius, from: 0.0, to: TAU }, r, res, color);
}

/// Moves the texture coordinates (0..1) of the vertices from `first` on
/// into square `k` of the sheet of papers (four by four).
fn on_sheet(mb: &mut MeshBuilder, first: usize, k: usize) {
    for v in &mut mb.vertices[first..] {
        let uv = v.uv.clamp(Vec2::ZERO, Vec2::ONE) * 0.94 + Vec2::splat(0.03);
        v.uv = (vec2((k % 4) as f32, (k / 4) as f32) + uv) / 4.0;
    }
}

/// Square `k` of the sheet of papers on a rectangle.
fn sheet(mb: &mut MeshBuilder, c: Vec3, right: Vec3, up: Vec3, k: usize) {
    let first = mb.len();
    mb.quad(
        [c - right - up, c + right - up, c + right + up, c - right + up],
        [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
        WHITE,
    );
    on_sheet(mb, first, k);
}

/// A brass lantern with a lit glass, as ships and lighthouses carry:
/// `at` is the middle of its foot, `r` its radius. Used on the walls, on
/// the chest and (three of them) over the table.
fn ship_lantern(
    brass: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    at: Vec3,
    r: f32,
    segs: u32,
    metal: Color,
) {
    let h = r * 2.1;
    brass.lathe(
        at,
        &[(0.0, r * 0.8), (r * 0.12, r * 1.08), (r * 0.3, r * 1.08), (r * 0.36, r)],
        segs,
        metal,
    );
    glow.frustum_at(at, r * 0.36, r * 0.9, r * 0.36 + h, r * 0.9, segs, rgb(255, 214, 138));
    glow.disc(at + Vec3::Y * 0.002, r * 0.8, segs, rgb(255, 240, 200));
    // The guard: four rods and two hoops round the glass.
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin()) * r * 0.98;
        rod(
            brass,
            at + d + Vec3::Y * r * 0.3,
            at + d + Vec3::Y * (r * 0.4 + h),
            r * 0.05,
            4,
            metal,
        );
    }
    for f in [0.36, 0.68] {
        let c = at + Vec3::Y * (r * 0.36 + h * f);
        ring(brass, c, (Vec3::X, Vec3::Z), r * 0.98, r * 0.04, (segs.min(12), 3), metal);
    }
    // The cap with its vent, and the ring it hangs by.
    let top = at + Vec3::Y * (r * 0.36 + h);
    brass.lathe(
        top,
        &[
            (0.0, r * 1.08),
            (r * 0.1, r * 1.08),
            (r * 0.42, r * 0.5),
            (r * 0.6, r * 0.42),
            (r * 0.66, r * 0.56),
            (r * 0.8, r * 0.5),
            (r * 0.98, 0.0),
        ],
        segs,
        metal,
    );
    ring(brass, top + Vec3::Y * r * 1.14, (Vec3::X, Vec3::Y), r * 0.24, r * 0.045, (8, 3), metal);
}

// --- The room ------------------------------------------------------------------

/// The glazed walls on their low panelled wall, the dome and the gallery.
fn shell(p: &mut Parts, quality: Quality, cell: f32) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let walls = walls();
    for (i, w) in walls.iter().enumerate() {
        let bays = if i < 2 { 12 } else { 8 };
        let bay = w.length / bays as f32;
        let at = |a: f32, y: f32, out: f32| w.start + w.along * a + Vec3::Y * y + w.inward * out;
        // The panelled part of the right-hand wall is solid to the dome.
        let solid = (i == 3).then_some((HZ - SERVICE, HZ + SERVICE));
        let glazed = |a: f32| solid.is_none_or(|(from, to)| a < from - 0.01 || a > to + 0.01);
        band(&mut p.panel, w, 0.0, w.length, 0.0, SILL, cell, WHITE, 1.0 / bay);
        if let Some((from, to)) = solid {
            band(&mut p.panel, w, from, to, SILL, EAVES, cell, WHITE, 1.0 / bay);
        }
        // The skirting, the capping of the low wall and the ring beam the
        // dome stands on, with a strip of brass along it.
        let half = w.along * w.length / 2.0;
        let mid = w.length / 2.0;
        obox(&mut p.iron, at(mid, 0.05, 0.015), half, Vec3::Y * 0.05, w.inward * 0.015, IRON);
        obox(&mut p.iron, at(mid, SILL + 0.02, 0.04), half, Vec3::Y * 0.03, w.inward * 0.09, IRON);
        obox(
            &mut p.iron,
            at(mid, EAVES, 0.05),
            half,
            Vec3::Y * 0.11,
            w.inward * 0.1,
            tone(GREEN, 0.7),
        );
        obox(
            &mut p.brass,
            at(mid, EAVES - 0.13, 0.06),
            half,
            Vec3::Y * 0.014,
            w.inward * 0.08,
            GOLD,
        );

        // The lattice of glazing bars: two rows of slanting bars that
        // make diamonds, an upright through every crossing.
        let (y0, y1) = (SILL + 0.05, EAVES - 0.11);
        let ym = (y0 + y1) / 2.0;
        for k in 0..bays {
            let (a, b) = (k as f32 * bay, (k + 1) as f32 * bay);
            if !glazed((a + b) / 2.0) {
                continue;
            }
            let (near, far) = if k % 2 == 0 { (a, b) } else { (b, a) };
            for end in [y0, y1] {
                bar(&mut p.iron, at(near, end, 0.0), at(far, ym, 0.0), 0.05, 0.035, IRON);
            }
            if k % 2 == 1 && glazed(a - 0.1) {
                bar(&mut p.iron, at(a, y0, 0.0), at(a, y1, 0.0), 0.06, 0.05, IRON);
                if medium {
                    // A boss of brass where the bars cross.
                    let c = at(a, ym, 0.035);
                    disc_facing(&mut p.brass, c, w.inward, 0.045, 8, GOLD);
                }
            }
            // A round brass vent low in every second panel.
            if medium && k % 2 == 0 {
                let c = at((a + b) / 2.0, 0.24, 0.012);
                disc_facing(&mut p.iron, c, w.inward, 0.075, 12, rgb(14, 16, 18));
                ring(&mut p.brass, c, (w.along, Vec3::Y), 0.08, 0.012, (12, 4), GOLD);
                for s in [-1.0f32, 0.0, 1.0] {
                    let o = w.along * s * 0.035 + w.inward * 0.004;
                    let half = (0.0064 - 0.0012 * s.abs()).sqrt();
                    rod(
                        &mut p.brass,
                        c + o - Vec3::Y * half,
                        c + o + Vec3::Y * half,
                        0.006,
                        3,
                        GOLD,
                    );
                }
            }
        }
        // The brass handrail on its brackets, in front of the glass.
        let spans: Vec<(f32, f32)> = match solid {
            Some((from, to)) => vec![(0.1, from - 0.1), (to + 0.1, w.length - 0.1)],
            None => vec![(0.1, w.length - 0.1)],
        };
        for (from, to) in spans {
            rod(
                &mut p.brass,
                at(from, SILL + 0.14, 0.11),
                at(to, SILL + 0.14, 0.11),
                0.018,
                6,
                GOLD,
            );
            let n = ((to - from) / (2.0 * bay)).ceil() as usize;
            for k in 0..=n {
                let a = from + 0.1 + (to - from - 0.2) * k as f32 / n as f32;
                rod(
                    &mut p.brass,
                    at(a, SILL + 0.05, 0.06),
                    at(a, SILL + 0.14, 0.11),
                    0.009,
                    4,
                    GOLD,
                );
            }
        }
        // A sheen on the glass, with the rain running down it.
        let first = p.glass.len();
        let pane = Color::new(0.7, 0.82, 0.95, 0.5);
        for (from, to) in match solid {
            Some((from, to)) => vec![(0.0, from), (to, w.length)],
            None => vec![(0.0, w.length)],
        } {
            band(&mut p.glass, w, from, to, SILL, EAVES, 1.0, pane, 1.0 / 1.4);
        }
        for v in &mut p.glass.vertices[first..] {
            v.position -= w.inward * 0.012;
        }

        // The dome over this wall: a curved panel of plates from the ring
        // beam to the boss.
        let na = if detailed { 8 } else { 5 };
        let ns = ((w.length / cell.max(0.4)).ceil() as u32).max(4);
        let surface = |s: f32, a: f32| {
            let foot = w.start + w.along * (s * w.length);
            vec3(foot.x * a.cos(), EAVES + RISE * a.sin(), foot.z * a.cos())
        };
        let reach = if i < 2 { HZ } else { HX };
        let arch = (reach * reach + RISE * RISE).sqrt() * 1.1;
        let first = p.dome.len() as u16;
        for j in 0..=na {
            let a = j as f32 / na as f32 * FRAC_PI_2;
            for k in 0..=ns {
                let s = k as f32 / ns as f32;
                let q = surface(s, a);
                let e = 0.01;
                let ds = surface((s + e).min(1.0), a) - surface((s - e).max(0.0), a);
                let da = surface(s, (a + e).min(FRAC_PI_2)) - surface(s, (a - e).max(0.0));
                let mut n = ds.cross(da).normalize_or(-Vec3::Y);
                if n.dot(vec3(0.0, 1.2, 0.0) - q) < 0.0 {
                    n = -n;
                }
                let uv = vec2((s - 0.5) * w.length * (0.35 + 0.65 * a.cos()), a / FRAC_PI_2 * arch)
                    / 1.83;
                p.dome.push(q, uv, n, WHITE);
            }
        }
        let row = ns as u16 + 1;
        for j in 0..na as u16 {
            for k in 0..ns as u16 {
                let a = first + j * row + k;
                p.dome.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }

        // The gallery outside: its deck, and a rail on stanchions.
        let deck = rgb(40, 46, 52);
        let long = w.along * (w.length / 2.0 + 1.2);
        obox(&mut p.iron, at(mid, -0.06, -0.6), long, Vec3::Y * 0.03, w.inward * 0.6, deck);
        for y in [0.74, 1.24] {
            rod(&mut p.iron, at(-1.1, y, -1.1), at(w.length + 1.1, y, -1.1), 0.022, 5, PAINT);
        }
        let posts = bays / 2;
        for k in 0..=posts {
            let a = w.length * k as f32 / posts as f32;
            rod(&mut p.iron, at(a, -0.03, -1.1), at(a, 1.3, -1.1), 0.026, 5, PAINT);
            if medium {
                ball(&mut p.iron, at(a, 1.34, -1.1), 0.05, 1.0, 6, PAINT);
            }
        }
    }

    // The ribs of the dome: one up every corner, one up the middle of
    // every side and one between, all meeting at the boss.
    let segs = if detailed { 8 } else { 5 };
    let mut rib = |sx: f32, sz: f32, r: f32| {
        let pts: Vec<(Vec3, f32)> = (0..=segs)
            .map(|k| {
                let a = k as f32 / segs as f32 * FRAC_PI_2 * 0.97;
                let q = vec3(HX * sx * a.cos(), EAVES + RISE * a.sin(), HZ * sz * a.cos());
                (q * (1.0 - 0.02 * a.cos()) - Vec3::Y * 0.02, r)
            })
            .collect();
        limb(&mut p.brass, &pts, 5, GOLD);
    };
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        rib(sx, sz, 0.04);
    }
    for s in [-1.0f32, 1.0] {
        rib(s, 0.0, 0.035);
        rib(0.0, s, 0.035);
        if medium {
            for f in [-0.5f32, 0.5] {
                rib(s, f, 0.024);
                rib(f, s, 0.024);
            }
        }
    }
    // Two hoops round the dome, and the boss with its drop.
    if medium {
        for a in [0.42f32, 0.95] {
            let (d, y) = (a.cos() * 0.985, EAVES + RISE * a.sin() - 0.02);
            let c = [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];
            for k in 0..4 {
                let (a0, a1) = (c[k], c[(k + 1) % 4]);
                let from = vec3(HX * d * a0.0, y, HZ * d * a0.1);
                let to = vec3(HX * d * a1.0, y, HZ * d * a1.1);
                rod(&mut p.brass, from, to, 0.018, 4, tone(GOLD, 0.9));
            }
        }
    }
    let boss = vec3(0.0, EAVES + RISE, 0.0);
    let turns = if detailed { 16 } else { 10 };
    p.brass.lathe(
        boss - Vec3::Y * 0.36,
        &[
            (0.0, 0.0),
            (0.02, 0.05),
            (0.07, 0.065),
            (0.12, 0.04),
            (0.15, 0.03),
            (0.2, 0.07),
            (0.24, 0.16),
            (0.27, 0.34),
            (0.3, 0.42),
            (0.33, 0.42),
        ],
        turns,
        GOLD,
    );
}

/// The great lens on its pedestal: tiers of glass prisms in a brass cage,
/// a bull's eye on each of its four faces, the clockwork that turns it.
fn lens(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 24 } else { 12 };
    let c = LENS;
    // The pedestal of cast iron, banded with brass, and the turntable.
    p.iron.lathe(
        c,
        &[
            (0.0, 0.48),
            (0.05, 0.48),
            (0.09, 0.36),
            (0.15, 0.23),
            (0.4, 0.17),
            (0.72, 0.17),
            (0.8, 0.21),
            (0.86, 0.32),
            (0.92, 0.36),
        ],
        segs,
        GREEN,
    );
    for (y, r) in [(0.15, 0.235), (0.42, 0.175), (0.72, 0.175)] {
        ring(&mut p.brass, c + Vec3::Y * y, (Vec3::X, Vec3::Z), r, 0.014, (segs, 4), GOLD);
    }
    p.brass.lathe(
        c + Vec3::Y * 0.92,
        &[(0.0, 0.5), (0.03, 0.62), (0.09, 0.62), (0.12, 0.55), (0.16, 0.55)],
        segs,
        GOLD,
    );

    // The lens: how wide it is at each height. A drum in the middle, the
    // tiers above and below leaning in like a beehive.
    let (foot, low, high, top) = (1.1f32, 1.5f32, 2.4f32, 2.84f32);
    let radius = |y: f32| {
        if y < low {
            0.56 - 0.2 * ((low - y) / (low - foot)).powf(1.5)
        } else if y > high {
            0.56 - 0.27 * ((y - high) / (top - high)).powf(1.5)
        } else {
            0.56
        }
    };
    // Each prism is a ring with a sharp edge: its upper face catches the
    // light of the lamp inside, its lower face the room. The nearer the
    // focal plane, the brighter.
    let mut prism = |y0: f32, y1: f32| {
        let ym = (y0 + y1) / 2.0;
        let near = 1.0 - ((ym - FOCUS).abs() / 0.95).min(1.0);
        let bright = mix([0.62, 0.86, 0.84], [1.0, 0.97, 0.8], 0.35 + 0.65 * near);
        let shade = mix([0.2, 0.42, 0.44], [0.86, 0.72, 0.4], 0.2 + 0.6 * near);
        let col = |c: [f32; 3]| Color::new(c[0], c[1], c[2], 1.0);
        let lean = if ym > FOCUS { 0.62 } else { 0.38 };
        let edge = y0 + (y1 - y0) * lean;
        let (at, gap) = (c, 0.008);
        let (r0, r1, re) = (radius(y0) - 0.045, radius(y1) - 0.045, radius(edge));
        let (lower, upper) = if ym > FOCUS { (shade, bright) } else { (bright, shade) };
        p.prisms.frustum_at(at, y0 + gap, r0, edge, re, segs, col(lower));
        p.prisms.frustum_at(at, edge, re, y1 - gap, r1, segs, col(upper));
    };
    let tiers = if medium { (4, 5, 5) } else { (3, 3, 3) };
    for k in 0..tiers.0 {
        let f = |k: usize| foot + (low - foot) * k as f32 / tiers.0 as f32;
        prism(f(k), f(k + 1));
    }
    for k in 0..tiers.2 {
        let f = |k: usize| high + (top - high) * k as f32 / tiers.2 as f32;
        prism(f(k), f(k + 1));
    }
    // The drum: belts above and below the wide belt of the bull's eyes.
    let belt = 0.2;
    let side = (tiers.1 - 1) / 2;
    for k in 0..side {
        let step = (FOCUS - belt - low) / side as f32;
        prism(low + step * k as f32, low + step * (k + 1) as f32);
        prism(high - step * (k + 1) as f32, high - step * k as f32);
    }
    let warm = rgb(255, 236, 170);
    p.prisms.frustum_at(c, FOCUS - belt, 0.5, FOCUS + belt, 0.5, segs, rgb(214, 180, 104));
    for k in 0..4 {
        let d = Quat::from_rotation_y(k as f32 * FRAC_PI_2) * BEAM;
        let across = d.cross(Vec3::Y);
        let eye = c + Vec3::Y * FOCUS + d * 0.5;
        let first = p.prisms.len();
        p.prisms.lathe(
            Vec3::ZERO,
            &[(0.0, 0.19), (0.03, 0.17), (0.06, 0.11), (0.075, 0.0)],
            if detailed { 16 } else { 10 },
            rgb(255, 250, 226),
        );
        // Turned to face outwards.
        for v in &mut p.prisms.vertices[first..] {
            let (q, n) = (v.position, v.normal.truncate());
            v.position = eye + across * q.x + Vec3::Y * q.z + d * q.y;
            let n = across * n.x + Vec3::Y * n.z + d * n.y;
            v.normal = n.extend(0.0);
        }
        if medium {
            // The rings of prisms round it, squeezed into the belt.
            for (j, r) in [0.25f32, 0.33].into_iter().enumerate() {
                let reach = (belt - 0.01) / r;
                let a = Arc {
                    c: eye - d * (0.02 + 0.035 * j as f32),
                    u: across,
                    v: Vec3::Y,
                    radius: r,
                    from: -reach.asin(),
                    to: reach.asin(),
                };
                arc(&mut p.prisms, a, 0.022, (6, 4), warm);
                arc(&mut p.prisms, Arc { u: -across, ..a }, 0.022, (6, 4), warm);
            }
        }
    }

    // The cage: eight brass standards following the glass, a hoop at
    // every tier, and the crown with its finial.
    let standards = if detailed { 8 } else { 4 };
    for k in 0..standards {
        let a = (k as f32 + 0.5) / standards as f32 * TAU + BEAM.x.atan2(BEAM.z);
        let d = vec3(a.sin(), 0.0, a.cos());
        let pts: Vec<(Vec3, f32)> = (0..=10)
            .map(|j| {
                let y = foot - 0.02 + (top - foot + 0.04) * j as f32 / 10.0;
                (c + Vec3::Y * y + d * (radius(y) + 0.03), 0.016)
            })
            .collect();
        limb(&mut p.brass, &pts, 4, GOLD);
    }
    for y in [foot, low, FOCUS - belt, FOCUS + belt, high, top] {
        let r = radius(y) + 0.03;
        ring(&mut p.brass, c + Vec3::Y * y, (Vec3::X, Vec3::Z), r, 0.018, (segs, 4), GOLD);
    }
    p.brass.lathe(
        c + Vec3::Y * top,
        &[
            (0.0, 0.33),
            (0.04, 0.33),
            (0.13, 0.14),
            (0.17, 0.06),
            (0.23, 0.07),
            (0.27, 0.03),
            (0.33, 0.0),
        ],
        segs,
        GOLD,
    );
    p.glows.push((c + Vec3::Y * FOCUS + Vec3::X * 0.3, 1.5, Color::new(1.0, 0.9, 0.62, 0.42)));

    // The clockwork beside the pedestal: an iron case, three brass wheels
    // on its face, the shaft to the turntable and the winding handle.
    let case = c + vec3(0.12, 0.34, -0.86);
    abox(&mut p.iron, case, vec3(0.24, 0.3, 0.18), GREEN);
    abox(&mut p.iron, case - Vec3::Y * 0.32, vec3(0.28, 0.03, 0.22), IRON);
    abox(&mut p.brass, case + Vec3::Y * 0.31, vec3(0.26, 0.012, 0.2), GOLD);
    let front = case + Vec3::X * 0.245;
    for (dz, dy, r, teeth) in
        [(-0.04f32, 0.08f32, 0.11f32, 14), (0.1, -0.06, 0.07, 10), (-0.07, -0.13, 0.05, 8)]
    {
        let hub = front + vec3(0.0, dy, dz);
        disc_facing(&mut p.brass, hub, Vec3::X, r, if detailed { 16 } else { 10 }, GOLD);
        disc_facing(&mut p.iron, hub + Vec3::X * 0.004, Vec3::X, r * 0.22, 8, IRON);
        if medium {
            for t in 0..teeth {
                let a = t as f32 / teeth as f32 * TAU + r * 20.0;
                let out = vec3(0.0, a.sin(), a.cos());
                let tooth = hub + out * (r + 0.008) - Vec3::X * 0.004;
                obox(
                    &mut p.brass,
                    tooth,
                    out * 0.012,
                    Vec3::X * 0.008,
                    out.cross(Vec3::X) * 0.009,
                    { tone(GOLD, 0.9) },
                );
            }
        }
    }
    let shaft = case + vec3(-0.1, 0.36, 0.0);
    rod(&mut p.brass, shaft - Vec3::Y * 0.06, shaft + Vec3::Y * 0.22, 0.02, 6, GOLD);
    rod(&mut p.brass, shaft + Vec3::Y * 0.2, c + vec3(0.0, 0.9, -0.5), 0.016, 5, GOLD);
    let crank = case + vec3(0.05, 0.1, -0.185);
    rod(&mut p.iron, crank, crank - Vec3::Z * 0.07, 0.014, 5, IRON);
    rod(&mut p.iron, crank - Vec3::Z * 0.07, crank + vec3(0.0, -0.12, -0.07), 0.012, 5, IRON);
    let grip = crank + vec3(0.0, -0.12, -0.07);
    rod(&mut p.wood, grip, grip - Vec3::Z * 0.09, 0.02, 6, WHITE);
}

/// The spiral stair coming up through the floor in the corner: iron
/// treads round a newel, a brass rail, a guard round the well.
fn stair(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 28 } else { 16 };
    let c = WELL;
    // The well: a painted shaft, lit from the room below.
    p.plain.tube_inside(c + Vec3::Y * DEEP, WELL_R, -DEEP, segs, rgb(104, 100, 90));
    p.plain.disc(c + Vec3::Y * (DEEP + 0.02), WELL_R, segs, rgb(90, 46, 30));
    ring(&mut p.brass, c + Vec3::Y * 0.012, (Vec3::X, Vec3::Z), WELL_R, 0.022, (segs, 4), GOLD);
    rod(&mut p.iron, c + Vec3::Y * DEEP, c + Vec3::Y * 1.1, 0.055, 8, IRON);
    ball(&mut p.brass, c + Vec3::Y * 1.16, 0.075, 1.0, 10, GOLD);

    // The way in faces the middle of the room; the treads wind down from
    // there.
    let entry = (-c.z).atan2(-c.x);
    let step = 0.5;
    let rise = 0.19;
    let dir = |a: f32| vec3(a.cos(), 0.0, a.sin());
    let tread_y = |k: f32| -0.02 - k * rise;
    let count = if detailed { 14 } else { 10 };
    let tread = rgb(112, 118, 120);
    for k in 0..count {
        let (a0, a1) = (entry + step * (k as f32 - 0.5), entry + step * (k as f32 + 0.55));
        let y = Vec3::Y * tread_y(k as f32);
        let q = [
            c + y + dir(a0) * 0.05,
            c + y + dir(a0) * (WELL_R - 0.03),
            c + y + dir(a1) * (WELL_R - 0.03),
            c + y + dir(a1) * 0.05,
        ];
        face(&mut p.iron, q, [Vec2::ZERO; 4], Vec3::Y, tread);
        let under = q.map(|v| v - Vec3::Y * 0.03);
        face(&mut p.iron, under, [Vec2::ZERO; 4], -Vec3::Y, tone(tread, 0.6));
        face(
            &mut p.iron,
            [q[0], q[1], under[1], under[0]],
            [Vec2::ZERO; 4],
            -dir(a0 + FRAC_PI_2),
            { tone(tread, 0.8) },
        );
        // A brass nosing along its edge, and a baluster up to the rail.
        rod(&mut p.brass, q[0] + Vec3::Y * 0.006, q[1] + Vec3::Y * 0.006, 0.01, 4, GOLD);
        if medium {
            let foot = c + y + dir(entry + step * k as f32) * (WELL_R - 0.06);
            rod(&mut p.iron, foot, foot + Vec3::Y * 0.9, 0.01, 4, IRON);
        }
    }
    let rail: Vec<(Vec3, f32)> = (0..=count * 2)
        .map(|j| {
            let k = j as f32 / 2.0 - 0.4;
            (c + Vec3::Y * (tread_y(k) + 0.9) + dir(entry + step * k) * (WELL_R - 0.06), 0.02)
        })
        .collect();
    limb(&mut p.brass, &rail, 5, GOLD);

    // The guard round the well, open at the way in.
    let gap = 0.62;
    let (from, to) = (entry + gap, entry + TAU - gap);
    let round =
        Arc { c: c + Vec3::Y * 0.95, u: Vec3::X, v: Vec3::Z, radius: WELL_R + 0.03, from, to };
    arc(&mut p.brass, round, 0.022, (segs, 5), GOLD);
    if medium {
        arc(&mut p.iron, Arc { c: c + Vec3::Y * 0.5, ..round }, 0.012, (segs, 4), IRON);
    }
    let posts = if detailed { 12 } else { 7 };
    for k in 0..=posts {
        let a = from + (to - from) * k as f32 / posts as f32;
        let foot = c + dir(a) * (WELL_R + 0.03);
        let end = k == 0 || k == posts;
        rod(&mut p.iron, foot, foot + Vec3::Y * 0.95, if end { 0.022 } else { 0.012 }, 5, IRON);
        if end {
            ball(&mut p.brass, foot + Vec3::Y * 0.99, 0.045, 1.0, 8, GOLD);
        }
    }
}

/// The panelled wall: the iron door to the gallery, the keeper's desk,
/// the rack of signal flags, the barometer, the clock and the bell.
fn service(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 20 } else { 12 };
    // A post of iron at each end of the panelling.
    for s in [-1.0f32, 1.0] {
        abox(
            &mut p.iron,
            vec3(HX - 0.04, EAVES / 2.0, s * SERVICE),
            vec3(0.05, EAVES / 2.0, 0.05),
            IRON,
        );
    }

    // The door: riveted iron, a porthole, two dogs, a high sill.
    let door = vec3(HX - 0.035, 1.07, -1.25);
    let red = rgb(132, 44, 34);
    abox(&mut p.iron, door, vec3(0.025, 0.95, 0.41), red);
    for (dy, dz, hy, hz) in [
        (0.99f32, 0.0f32, 0.04f32, 0.49f32),
        (-0.99, 0.0, 0.07, 0.49),
        (0.0, 0.45, 1.0, 0.04),
        (0.0, -0.45, 1.0, 0.04),
    ] {
        abox(&mut p.iron, door + vec3(-0.01, dy, dz), vec3(0.04, hy, hz), IRON);
    }
    for (dy, half) in [(0.52f32, 0.3f32), (-0.5, 0.36)] {
        let c = door + vec3(-0.03, dy - 0.08, 0.0);
        abox(&mut p.iron, c, vec3(0.008, half, 0.3), tone(red, 0.82));
    }
    let port = door + vec3(-0.045, 0.5, 0.0);
    disc_facing(&mut p.glass, port, -Vec3::X, 0.15, segs, Color::new(0.2, 0.3, 0.46, 0.75));
    ring(&mut p.brass, port, (Vec3::Z, Vec3::Y), 0.16, 0.024, (segs, 5), GOLD);
    for s in [-1.0f32, 1.0] {
        let dog = door + vec3(-0.04, s * 0.55, -0.36);
        ball(&mut p.brass, dog, 0.03, 1.0, 8, GOLD);
        rod(&mut p.brass, dog, dog + vec3(-0.02, -0.02, 0.16), 0.014, 5, GOLD);
        let hinge = door + vec3(-0.03, s * 0.6, 0.3);
        abox(&mut p.iron, hinge, vec3(0.012, 0.03, 0.13), IRON);
    }
    if medium {
        for k in 0..14 {
            let (y, z) = if k < 7 { (k as f32 / 6.0, 0.0) } else { ((k - 7) as f32 / 6.0, 1.0) };
            let rivet = door + vec3(-0.027, -0.86 + 1.72 * y, -0.37 + 0.74 * z);
            ball(&mut p.iron, rivet, 0.012, 0.7, 5, tone(red, 1.2));
        }
    }

    // The desk: a mahogany top on two pedestals of drawers.
    let top = vec3(HX - 0.37, 0.79, 0.85);
    abox(&mut p.wood, top, vec3(0.33, 0.02, 0.75), WHITE);
    for s in [-1.0f32, 1.0] {
        let c = vec3(HX - 0.36, 0.385, top.z + s * 0.5);
        abox(&mut p.wood, c, vec3(0.3, 0.385, 0.22), tone(WHITE, 0.82));
        for d in 0..3 {
            let front = c + vec3(-0.305, 0.22 - d as f32 * 0.23, 0.0);
            abox(&mut p.wood, front, vec3(0.008, 0.095, 0.18), WHITE);
            ball(&mut p.brass, front - Vec3::X * 0.02, 0.016, 1.0, 6, GOLD);
        }
    }
    abox(&mut p.wood, vec3(HX - 0.08, 0.55, top.z), vec3(0.015, 0.2, 0.3), tone(WHITE, 0.7));
    let desk = top.y + 0.02;
    // The logbook lying open, a pen across it.
    let book = vec3(HX - 0.4, desk + 0.015, 0.8);
    let turn = Quat::from_rotation_y(0.12);
    obox(
        &mut p.plain,
        book,
        turn * Vec3::Z * 0.24,
        Vec3::Y * 0.015,
        turn * Vec3::X * 0.17,
        rgb(96, 34, 30),
    );
    let page = book + Vec3::Y * 0.017;
    sheet(&mut p.papers, page, turn * Vec3::Z * 0.225, turn * -Vec3::X * 0.155, 14);
    if medium {
        let pen = page + vec3(0.02, 0.008, 0.1);
        rod(&mut p.plain, pen, pen + turn * vec3(0.03, 0.0, 0.2), 0.005, 4, rgb(30, 30, 40));
        // The inkwell, and a mug.
        let ink = vec3(HX - 0.16, desk, 0.62);
        p.plain.lathe(
            ink,
            &[(0.0, 0.04), (0.04, 0.04), (0.055, 0.02), (0.06, 0.022)],
            10,
            rgb(24, 28, 44),
        );
        ring(&mut p.brass, ink + Vec3::Y * 0.06, (Vec3::X, Vec3::Z), 0.022, 0.005, (8, 3), GOLD);
        let mug = vec3(HX - 0.52, desk, 1.36);
        p.plain.frustum_at(mug, 0.0, 0.04, 0.09, 0.045, 12, rgb(226, 226, 220));
        p.plain.disc(mug + Vec3::Y * 0.07, 0.04, 12, rgb(60, 36, 22));
        let handle = Arc {
            c: mug + vec3(0.0, 0.045, 0.045),
            u: Vec3::Z,
            v: Vec3::Y,
            radius: 0.028,
            from: -1.6,
            to: 1.6,
        };
        arc(&mut p.plain, handle, 0.006, (6, 3), rgb(226, 226, 220));
    }
    // The brass telescope, drawn out, lying along the back of the desk.
    let glass = vec3(HX - 0.13, desk + 0.04, 0.95);
    let draws = [
        (glass, 0.022),
        (glass + Vec3::Z * 0.16, 0.022),
        (glass + Vec3::Z * 0.16, 0.029),
        (glass + Vec3::Z * 0.34, 0.029),
        (glass + Vec3::Z * 0.34, 0.036),
        (glass + Vec3::Z * 0.55, 0.036),
        (glass + Vec3::Z * 0.55, 0.042),
        (glass + Vec3::Z * 0.6, 0.042),
    ];
    limb(&mut p.brass, &draws, 10, GOLD);
    disc_facing(&mut p.glass, draws[7].0, Vec3::Z, 0.04, 10, Color::new(0.3, 0.45, 0.6, 0.8));
    disc_facing(&mut p.iron, draws[0].0, -Vec3::Z, 0.022, 8, IRON);
    // The desk lamp: a brass lantern with a lit glass.
    let lamp = vec3(HX - 0.2, desk, 0.3);
    ship_lantern(&mut p.brass, &mut p.glowing, lamp, 0.05, 10, GOLD);
    p.glows.push((lamp + Vec3::Y * 0.1, 0.32, Color::new(1.0, 0.74, 0.36, 0.5)));
    // The keeper's stool.
    let stool = vec3(HX - 1.0, 0.0, 0.95);
    p.wood.lathe(
        stool + Vec3::Y * 0.47,
        &[(0.0, 0.15), (0.02, 0.17), (0.045, 0.17), (0.055, 0.15)],
        segs,
        WHITE,
    );
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.3;
        let d = vec3(a.cos(), 0.0, a.sin());
        rod(
            &mut p.wood,
            stool + Vec3::Y * 0.47 + d * 0.08,
            stool + d * 0.2,
            0.018,
            5,
            tone(WHITE, 0.8),
        );
    }
    ring(&mut p.brass, stool + Vec3::Y * 0.2, (Vec3::X, Vec3::Z), 0.145, 0.008, (12, 3), GOLD);

    // The rack of signal flags over the desk: twelve pigeonholes, a flag
    // rolled in each, its toggle hanging out.
    let rack = vec3(HX - 0.11, 1.72, 0.85);
    let (cols, rows) = (4, 3);
    let (wide, tall) = (1.24f32, 0.66f32);
    abox(
        &mut p.wood,
        rack + Vec3::X * 0.095,
        vec3(0.008, tall / 2.0, wide / 2.0),
        tone(WHITE, 0.6),
    );
    for j in 0..=rows {
        let y = rack.y - tall / 2.0 + tall * j as f32 / rows as f32;
        abox(&mut p.wood, vec3(rack.x, y, rack.z), vec3(0.1, 0.012, wide / 2.0 + 0.012), WHITE);
    }
    for k in 0..=cols {
        let z = rack.z - wide / 2.0 + wide * k as f32 / cols as f32;
        abox(&mut p.wood, vec3(rack.x, rack.y, z), vec3(0.1, tall / 2.0, 0.012), WHITE);
    }
    for j in 0..rows {
        for k in 0..cols {
            let n = j * cols + k;
            if !medium && n % 2 == 1 {
                continue;
            }
            let c = vec3(
                rack.x,
                rack.y - tall / 2.0 + tall * (j as f32 + 0.5) / rows as f32 - 0.03,
                rack.z - wide / 2.0 + wide * (k as f32 + 0.5) / cols as f32,
            );
            let r = 0.062 + 0.012 * rnd(n, 0);
            let first = p.papers.len();
            limb(&mut p.papers, &[(c + Vec3::X * 0.08, r), (c - Vec3::X * 0.115, r)], 10, WHITE);
            disc_facing(&mut p.papers, c - Vec3::X * 0.115, -Vec3::X, r, 10, WHITE);
            on_sheet(&mut p.papers, first, n);
            if detailed {
                let cord = c + vec3(-0.115, -r * 0.6, r * 0.5);
                rod(&mut p.plain, cord, cord - Vec3::Y * 0.07, 0.004, 3, ROPE);
                rod(&mut p.wood, cord - Vec3::Y * 0.07, cord - Vec3::Y * 0.11, 0.009, 4, WHITE);
            }
        }
    }
    // A chart in a frame over the rack.
    let chart = vec3(HX - 0.03, 2.46, 0.85);
    abox(&mut p.wood, chart, vec3(0.015, 0.25, 0.47), WHITE);
    sheet(&mut p.papers, chart - Vec3::X * 0.017, Vec3::Z * 0.43, Vec3::Y * 0.21, 15);

    // The barometer between the door and the desk: a banjo of mahogany,
    // a brass bezel, a tube below; the clock above it.
    let baro = vec3(HX - 0.03, 1.62, -0.3);
    abox(&mut p.wood, baro - Vec3::Y * 0.22, vec3(0.014, 0.26, 0.05), WHITE);
    disc_facing(&mut p.wood, baro - Vec3::X * 0.02, -Vec3::X, 0.14, segs, WHITE);
    abox(&mut p.wood, baro + Vec3::Y * 0.16, vec3(0.014, 0.06, 0.035), WHITE);
    let first = p.papers.len();
    disc_facing(&mut p.papers, baro - Vec3::X * 0.024, -Vec3::X, 0.105, segs, WHITE);
    on_sheet(&mut p.papers, first, 12);
    ring(&mut p.brass, baro - Vec3::X * 0.026, (Vec3::Z, Vec3::Y), 0.11, 0.012, (segs, 4), GOLD);
    rod(
        &mut p.glass,
        baro + vec3(-0.02, -0.2, 0.0),
        baro + vec3(-0.02, -0.44, 0.0),
        0.009,
        5,
        Color::new(0.8, 0.3, 0.25, 0.9),
    );
    let clock = vec3(HX - 0.03, 2.3, -0.3);
    disc_facing(&mut p.brass, clock - Vec3::X * 0.02, -Vec3::X, 0.15, segs, GOLD);
    let first = p.papers.len();
    disc_facing(&mut p.papers, clock - Vec3::X * 0.024, -Vec3::X, 0.115, segs, WHITE);
    on_sheet(&mut p.papers, first, 13);
    ring(&mut p.brass, clock - Vec3::X * 0.03, (Vec3::Z, Vec3::Y), 0.125, 0.016, (segs, 4), GOLD);

    // The bell on its bracket, a lanyard on its clapper.
    let hang = vec3(HX - 0.26, 2.16, 1.78);
    rod(&mut p.brass, hang + Vec3::X * 0.24, hang, 0.014, 5, GOLD);
    rod(&mut p.brass, hang + vec3(0.24, -0.2, 0.0), hang + vec3(0.04, 0.0, 0.0), 0.01, 4, GOLD);
    let bell = hang - Vec3::Y * 0.24;
    p.brass.lathe(
        bell,
        &[
            (0.0, 0.125),
            (0.015, 0.125),
            (0.05, 0.1),
            (0.12, 0.08),
            (0.17, 0.065),
            (0.2, 0.035),
            (0.23, 0.02),
        ],
        segs,
        GOLD,
    );
    p.iron.disc(bell + Vec3::Y * 0.012, 0.115, segs, rgb(60, 44, 20));
    ball(&mut p.iron, bell - Vec3::Y * 0.01, 0.028, 1.0, 8, IRON);
    rod(&mut p.plain, bell - Vec3::Y * 0.02, bell - Vec3::Y * 0.3, 0.008, 4, ROPE);
    ball(&mut p.plain, bell - Vec3::Y * 0.3, 0.02, 1.4, 6, ROPE);
}

/// What stands about the floor: oil cans and a tank, coils of rope, a sea
/// chest, a life ring, the lanterns on the uprights.
fn clutter(p: &mut Parts, quality: Quality) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 18 } else { 10 };
    let copper = rgb(196, 112, 70);

    // The oil tank on its stand in the back corner by the lens, a brass
    // tap at its foot.
    let tank = vec3(-4.85, 0.0, -3.35);
    abox(&mut p.wood, tank + Vec3::Y * 0.09, vec3(0.3, 0.09, 0.3), tone(WHITE, 0.7));
    p.iron.lathe(
        tank + Vec3::Y * 0.18,
        &[(0.0, 0.26), (0.03, 0.28), (0.5, 0.28), (0.56, 0.2), (0.6, 0.07), (0.64, 0.07)],
        segs,
        tone(GREEN, 1.25),
    );
    for y in [0.24, 0.66] {
        ring(&mut p.brass, tank + Vec3::Y * y, (Vec3::X, Vec3::Z), 0.285, 0.012, (segs, 4), GOLD);
    }
    let tap = tank + vec3(0.2, 0.28, 0.2);
    rod(&mut p.brass, tap, tap + vec3(0.07, 0.0, 0.07), 0.016, 5, GOLD);
    rod(&mut p.brass, tap + vec3(0.07, 0.0, 0.07), tap + vec3(0.07, -0.06, 0.07), 0.013, 5, GOLD);
    // Oil cans: a copper body, a long spout, a handle.
    let cans = [(vec3(-4.3, 0.0, -3.5), 1.0f32, 0.6f32), (vec3(-4.05, 0.0, -3.25), 0.75, 2.2)];
    for (k, (at, s, yaw)) in cans.into_iter().enumerate() {
        if !medium && k == 1 {
            continue;
        }
        let metal = if k == 0 { copper } else { GOLD };
        p.brass.lathe(
            at,
            &[
                (0.0, 0.1 * s),
                (0.02 * s, 0.11 * s),
                (0.2 * s, 0.11 * s),
                (0.3 * s, 0.03 * s),
                (0.34 * s, 0.03 * s),
            ],
            segs,
            metal,
        );
        let d = vec3(yaw.cos(), 0.0, yaw.sin());
        let spout = [
            (at + d * 0.09 * s + Vec3::Y * 0.08 * s, 0.016 * s),
            (at + d * 0.2 * s + Vec3::Y * 0.2 * s, 0.012 * s),
            (at + d * 0.3 * s + Vec3::Y * 0.4 * s, 0.008 * s),
        ];
        limb(&mut p.brass, &spout, 5, metal);
        let grip = Arc {
            c: at - d * 0.11 * s + Vec3::Y * 0.13 * s,
            u: -d,
            v: Vec3::Y,
            radius: 0.07 * s,
            from: -1.5,
            to: 1.5,
        };
        arc(&mut p.brass, grip, 0.008 * s, (6, 4), metal);
    }

    // A sea chest in the front corner by the lens, a lantern on it.
    let chest = vec3(-4.75, 0.0, 3.42);
    abox(&mut p.wood, chest + Vec3::Y * 0.2, vec3(0.45, 0.2, 0.25), tone(WHITE, 0.85));
    abox(&mut p.wood, chest + Vec3::Y * 0.43, vec3(0.47, 0.035, 0.27), WHITE);
    for s in [-1.0f32, 1.0] {
        abox(&mut p.brass, chest + vec3(s * 0.3, 0.235, 0.0), vec3(0.025, 0.24, 0.275), GOLD);
        let handle = Arc {
            c: chest + vec3(s * 0.455, 0.27, 0.0),
            u: Vec3::Z,
            v: -Vec3::Y,
            radius: 0.07,
            from: 0.0,
            to: PI,
        };
        arc(&mut p.plain, handle, 0.012, (6, 4), ROPE);
    }
    abox(&mut p.brass, chest + vec3(0.0, 0.36, -0.255), vec3(0.04, 0.05, 0.008), GOLD);
    let lamp = chest + vec3(0.22, 0.465, 0.0);
    ship_lantern(&mut p.brass, &mut p.glowing, lamp, 0.055, 10, GOLD);
    p.glows.push((lamp + Vec3::Y * 0.1, 0.34, Color::new(1.0, 0.74, 0.36, 0.5)));

    // Rope: a coil on the floor in the back corner on the right, another
    // on the chest.
    let coil = |p: &mut Parts, at: Vec3, r: f32, turns: usize| {
        for k in 0..turns {
            let c = at + Vec3::Y * (0.022 + k as f32 * 0.04);
            let shade = tone(ROPE, 0.9 + 0.2 * rnd(k, 7));
            ring(
                &mut p.plain,
                c,
                (Vec3::X, Vec3::Z),
                r - 0.01 * (k % 2) as f32,
                0.022,
                (segs, 4),
                shade,
            );
        }
    };
    coil(p, vec3(4.75, 0.0, -3.35), 0.3, if medium { 5 } else { 3 });
    if medium {
        coil(p, chest + vec3(-0.2, 0.465, 0.02), 0.13, 2);
    }
    // A bucket of sand beside it.
    let pail = vec3(4.15, 0.0, -3.55);
    p.iron.frustum_at(pail, 0.0, 0.11, 0.28, 0.14, segs, rgb(150, 40, 34));
    p.plain.disc(pail + Vec3::Y * 0.25, 0.135, segs, rgb(196, 176, 130));
    let bail =
        Arc { c: pail + Vec3::Y * 0.28, u: Vec3::X, v: Vec3::Y, radius: 0.14, from: 0.0, to: PI };
    arc(&mut p.iron, bail, 0.006, (8, 3), IRON);

    // A life ring hung on the low wall at the back.
    let buoy = vec3(2.3, 0.52, -HZ + 0.07);
    let turns = if detailed { 24 } else { 12 };
    for k in 0..turns {
        let (a0, a1) = (k as f32 / turns as f32 * TAU, (k + 1) as f32 / turns as f32 * TAU);
        let band = (k * 8 / turns) % 2 == 1;
        let colour = if band { rgb(196, 50, 40) } else { rgb(236, 232, 220) };
        let at = |a: f32| buoy + vec3(a.cos(), a.sin(), 0.0) * 0.29;
        limb(&mut p.plain, &[(at(a0), 0.07), (at(a1), 0.07)], 6, colour);
    }
    if medium {
        ring(&mut p.plain, buoy + Vec3::Z * 0.02, (Vec3::X, Vec3::Y), 0.38, 0.008, (16, 3), ROPE);
    }

    // A compass let into the floor in brass round the table: a ring, the
    // four points and the four between, a tick for every point of sailing.
    let inlay = tone(GOLD, 0.95);
    let on_floor = |a: f32, r: f32| vec3(a.cos() * r, 0.004, a.sin() * r);
    let around = if detailed { 64 } else { 32 };
    for k in 0..around {
        let (a0, a1) = (k as f32 / around as f32 * TAU, (k + 1) as f32 / around as f32 * TAU);
        let q = [on_floor(a0, 3.06), on_floor(a1, 3.06), on_floor(a1, 3.12), on_floor(a0, 3.12)];
        face(&mut p.brass, q, [Vec2::ZERO; 4], Vec3::Y, inlay);
    }
    for k in 0..if medium { 32 } else { 8 } {
        let a = k as f32 / if medium { 32.0 } else { 8.0 } * TAU;
        let (inner, outer, wide) = match k % if medium { 8 } else { 2 } {
            0 => (2.78, 3.62, 0.055),
            4 if medium => (2.92, 3.38, 0.04),
            1 if !medium => (2.92, 3.38, 0.04),
            _ => (2.98, 3.06, 0.006),
        };
        let mid = (inner + outer) / 2.0 - 0.1;
        let q = [
            on_floor(a, inner),
            on_floor(a - wide, mid),
            on_floor(a, outer),
            on_floor(a + wide, mid),
        ];
        let q = q.map(|v| v + Vec3::Y * 0.001);
        face(&mut p.brass, q, [Vec2::ZERO; 4], Vec3::Y, inlay);
    }

    // The locker under the front windows: a long seat of mahogany with
    // cushions of ticking, a folded blanket, a book left open face down.
    let seat = vec3(-1.0, 0.0, HZ - 0.3);
    abox(&mut p.wood, seat + Vec3::Y * 0.21, vec3(1.9, 0.21, 0.26), tone(WHITE, 0.85));
    abox(&mut p.wood, seat + Vec3::Y * 0.435, vec3(1.94, 0.018, 0.29), WHITE);
    for k in 0..4 {
        let c = seat + vec3(-1.425 + 0.95 * k as f32, 0.22, -0.265);
        abox(&mut p.wood, c, vec3(0.4, 0.14, 0.008), WHITE);
        if medium {
            ring(&mut p.brass, c - Vec3::Z * 0.012, (Vec3::X, Vec3::Y), 0.035, 0.006, (8, 3), GOLD);
        }
    }
    let navy = rgb(40, 62, 110);
    let cream = rgb(226, 220, 200);
    for k in 0..3 {
        let c = seat + vec3(-1.26 + 1.26 * k as f32, 0.5, 0.0);
        abox(&mut p.plain, c, vec3(0.61, 0.05, 0.27), navy);
        // The stripes of the ticking, and the piping round the edge.
        let stripes = if detailed {
            9
        } else if medium {
            5
        } else {
            0
        };
        for j in 0..stripes {
            let x = -0.54 + 1.08 * j as f32 / (stripes - 1) as f32;
            abox(&mut p.plain, c + vec3(x, 0.0, 0.0), vec3(0.014, 0.052, 0.272), cream);
        }
    }
    if medium {
        let fold = seat + vec3(1.5, 0.585, 0.0);
        abox(&mut p.plain, fold, vec3(0.2, 0.035, 0.22), rgb(170, 60, 44));
        abox(&mut p.plain, fold + Vec3::Y * 0.06, vec3(0.19, 0.03, 0.21), rgb(186, 70, 50));
        let book = seat + vec3(-0.5, 0.56, -0.02);
        for s in [-1.0f32, 1.0] {
            let lean = vec3(s * 0.085, 0.012, 0.0);
            obox(
                &mut p.plain,
                book + lean,
                Vec3::Z * 0.1,
                vec3(s * 0.08, -0.022, 0.0),
                vec3(0.002, 0.008, 0.0),
                { rgb(30, 80, 70) },
            );
        }
    }

    // A signal lamp on a tripod at the back windows, trained on the sea.
    let apex = vec3(-0.95, 1.18, -HZ + 0.42);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.52;
        let foot = vec3(apex.x + a.cos() * 0.3, 0.0, apex.z + a.sin() * 0.3);
        rod(&mut p.wood, apex, foot, 0.02, 5, WHITE);
    }
    ball(&mut p.brass, apex, 0.045, 1.0, 8, GOLD);
    let aim = vec3(0.25, 0.1, -1.0).normalize();
    let body = apex + Vec3::Y * 0.2;
    let drum = [
        (body + aim * 0.17, 0.1),
        (body + aim * 0.17, 0.15),
        (body + aim * 0.12, 0.15),
        (body + aim * 0.12, 0.135),
        (body - aim * 0.12, 0.135),
        (body - aim * 0.15, 0.1),
        (body - aim * 0.17, 0.0),
    ];
    limb(&mut p.brass, &drum, segs.min(14), GOLD);
    disc_facing(&mut p.glowing, body + aim * 0.165, aim, 0.1, segs.min(14), rgb(255, 226, 160));
    rod(&mut p.brass, apex, body - Vec3::Y * 0.13, 0.016, 5, GOLD);
    let yoke = Arc {
        c: body,
        u: aim.cross(Vec3::Y).normalize(),
        v: -Vec3::Y,
        radius: 0.16,
        from: 0.0,
        to: PI,
    };
    arc(&mut p.brass, yoke, 0.01, (8, 4), GOLD);
    let sight = body + Vec3::Y * 0.165;
    rod(&mut p.brass, sight - aim * 0.14, sight + aim * 0.14, 0.014, 5, GOLD);
    rod(&mut p.brass, body - aim * 0.15, body - aim * 0.24 - Vec3::Y * 0.06, 0.012, 5, GOLD);

    // The keeper's oilskin and sou'wester on a stand by the door.
    let stand = vec3(HX - 0.36, 0.0, -2.35);
    rod(&mut p.wood, stand, stand + Vec3::Y * 1.78, 0.022, 6, WHITE);
    p.wood.lathe(stand, &[(0.0, 0.2), (0.03, 0.2), (0.06, 0.04)], segs, WHITE);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        let hook = stand + Vec3::Y * 1.66;
        rod(&mut p.brass, hook, hook + d * 0.1 + Vec3::Y * 0.07, 0.008, 4, GOLD);
    }
    let yellow = rgb(232, 180, 44);
    let coat = stand + vec3(-0.1, 0.0, 0.04);
    let first = p.plain.len();
    p.plain.frustum_at(Vec3::ZERO, 0.72, 0.27, 1.5, 0.2, 10, yellow);
    p.plain.frustum_at(Vec3::ZERO, 1.5, 0.2, 1.62, 0.07, 10, tone(yellow, 0.9));
    for v in &mut p.plain.vertices[first..] {
        // Hanging flat from its hook, a fold down its middle.
        let q = v.position;
        v.position = coat + vec3(q.x * 0.42 + 0.03 * (q.z * 14.0).sin(), q.y, q.z);
    }
    for s in [-1.0f32, 1.0] {
        let shoulder = coat + vec3(0.0, 1.5, s * 0.2);
        let sleeve = [
            (shoulder, 0.07),
            (shoulder + vec3(-0.02, -0.3, s * 0.07), 0.065),
            (shoulder + vec3(0.0, -0.62, s * 0.08), 0.06),
        ];
        limb(&mut p.plain, &sleeve, 6, tone(yellow, 0.92));
    }
    let hat = stand + Vec3::Y * 1.8;
    p.plain.lathe(
        hat,
        &[(0.0, 0.2), (0.015, 0.14), (0.06, 0.125), (0.11, 0.09), (0.14, 0.0)],
        segs.min(12),
        { tone(yellow, 0.96) },
    );

    // A brass lantern on four of the uprights.
    for (x, sz) in [(-2.75f32, -1.0f32), (2.75, -1.0), (-2.75, 1.0), (0.917, 1.0)] {
        let wall = vec3(x, 2.28, sz * (HZ - 0.03));
        let at = wall - Vec3::Z * sz * 0.16;
        rod(&mut p.brass, wall + Vec3::Y * 0.3, at + Vec3::Y * 0.3, 0.012, 5, GOLD);
        rod(&mut p.brass, at + Vec3::Y * 0.3, at + Vec3::Y * 0.24, 0.006, 4, GOLD);
        ship_lantern(&mut p.brass, &mut p.glowing, at, 0.062, if detailed { 12 } else { 8 }, GOLD);
        p.glows.push((at + Vec3::Y * 0.1, 0.36, Color::new(1.0, 0.76, 0.4, 0.5)));
    }
}

/// The lights of the hall's own lanterns on the uprights.
fn wall_lights() -> [Vec3; 4] {
    [(-2.75f32, -1.0f32), (2.75, -1.0), (-2.75, 1.0), (0.917, 1.0)]
        .map(|(x, sz)| vec3(x, 2.3, sz * (HZ - 0.3)))
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((floor_px, sea_px), (panel_px, plates_px)) =
        both(|| both(tread_plate, storm), || both(panelling, dome_plates));
    let ((churn_px, rain_px), (papers_px, wood_px)) = both(
        || both(churn, rain),
        || both(papers, || fine_wood([0.56, 0.27, 0.15], [0.3, 0.12, 0.07], 641)),
    );
    let floor_tex = Some(kit.texture(floor_px, true));
    let sea_tex = Some(kit.texture(sea_px, true));
    let panel_tex = Some(kit.texture(panel_px, true));
    let plates_tex = Some(kit.texture(plates_px, true));
    let churn_tex = Some(kit.texture(churn_px, true));
    let rain_tex = Some(kit.texture(rain_px, true));
    let papers_tex = Some(kit.texture(papers_px, false));
    let wood_tex = Some(kit.texture(wood_px, true));

    // The lamps over the table, the lens, the lanterns on the uprights and
    // on the desk, the glow up the stair; the cold of the storm outside.
    let mut lights = table_lights(vec3(1.0, 0.84, 0.58), table);
    lights.push(light(LENS + vec3(0.5, FOCUS, 0.0), vec3(1.0, 0.88, 0.62), 2.6, false));
    for at in wall_lights() {
        lights.push(light(at, vec3(1.0, 0.7, 0.36), 0.5, false));
    }
    lights.push(light(vec3(HX - 0.5, 1.2, 0.4), vec3(1.0, 0.68, 0.34), 0.5, false));
    lights.push(light(WELL + Vec3::Y * -2.2, vec3(1.0, 0.66, 0.36), 0.8, false));
    lights.push(light(vec3(-1.0, 3.4, -HZ - 3.0), vec3(0.46, 0.6, 0.95), 1.5, false));
    lights.push(light(vec3(1.5, 3.0, HZ + 3.0), vec3(0.5, 0.52, 0.9), 1.1, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.21, 0.26, 0.33), table, 2.8);
    let cell = cell(quality);
    // The lens on its pedestal and the desk cast shadows.
    lit.occlude_box(LENS + Vec3::Y * 0.5, vec3(0.7, 1.0, 0.7));
    lit.occlude_box(vec3(HX - 0.37, 0.4, 0.85), vec3(0.66, 0.8, 1.5));

    // The floor of iron tread plates, laid round the well of the stair.
    let mut floor = MeshBuilder::default();
    let (x0, x1, z0, z1) = (WELL.x - WELL_R, WELL.x + WELL_R, WELL.z - WELL_R, WELL.z + WELL_R);
    for (ax, bx, az, bz) in
        [(-HX, HX, -HZ, z0), (-HX, HX, z1, HZ), (-HX, x0, z0, z1), (x1, HX, z0, z1)]
    {
        let (nx, nz) = (((bx - ax) / cell).ceil() as u32, ((bz - az) / cell).ceil() as u32);
        floor.grid(vec3(ax, 0.0, bz), Vec3::X * (bx - ax), Vec3::Z * (az - bz), nx, nz, WHITE, 1.0);
    }
    let round = if detailed { 32 } else { 16 };
    for k in 0..round {
        let corner = |k: u32, far: bool| {
            let a = k as f32 / round as f32 * TAU;
            let reach = if far { WELL_R / a.cos().abs().max(a.sin().abs()) } else { WELL_R };
            WELL + vec3(a.cos(), 0.0, a.sin()) * reach
        };
        let q = [corner(k, false), corner(k + 1, false), corner(k + 1, true), corner(k, true)];
        face(&mut floor, q, [Vec2::ZERO; 4], Vec3::Y, WHITE);
    }
    for v in &mut floor.vertices {
        v.uv = vec2(v.position.x, v.position.z) / 2.0;
    }
    lit.floor(kit, floor, floor_tex, 0.0, (0.5, 40.0, 0.25));

    let mut p = Parts::default();
    shell(&mut p, quality, cell);
    lens(&mut p, quality);
    stair(&mut p, quality);
    service(&mut p, quality);
    clutter(&mut p, quality);

    // The storm: the sea painted on a ring round the tower, the surf below
    // and the clouds overhead.
    let mut view = MeshBuilder::default();
    let (ax, az) = (HX + OUT, HZ + OUT);
    let ring = [vec2(-ax, -az), vec2(ax, -az), vec2(ax, az), vec2(-ax, az)];
    let period = 4.0 * (ax + az) / 3.0;
    let mut s = 0.0;
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        let (u0, u1) = (s / period, (s + (b - a).length()) / period);
        s += (b - a).length();
        view.quad(
            [
                vec3(a.x, DEEP, a.y),
                vec3(b.x, DEEP, b.y),
                vec3(b.x, CROWN, b.y),
                vec3(a.x, CROWN, a.y),
            ],
            [vec2(u0, 1.0), vec2(u1, 1.0), vec2(u1, 0.0), vec2(u0, 0.0)],
            WHITE,
        );
    }
    let storm = View {
        horizon: (CROWN - HORIZON) / (CROWN - DEEP),
        sea: 1.5,
        drift: 0.03,
        clouds: (0.0, 0.5),
        wide: 2.4,
        lightning: 1.0,
        ..View::STILL
    };
    add_view(kit, view, sea_tex, storm);
    let mut beyond = MeshBuilder::default();
    for (y, k) in
        [(DEEP, Color::new(0.8, 0.86, 0.9, 1.0)), (CROWN, Color::new(0.09, 0.1, 0.13, 1.0))]
    {
        let q = [vec3(-ax, y, az), vec3(ax, y, az), vec3(ax, y, -az), vec3(-ax, y, -az)];
        let uv = q.map(|v| vec2(v.x, v.z) / 6.0);
        beyond.quad(q, uv, k);
    }
    add_view(kit, beyond, churn_tex, View { drift: 0.03, ..View::STILL });

    for (at, size, color) in p.glows.drain(..) {
        kit.glow(at, size, color, false);
    }
    lit.shiny(kit, p.iron, None, SATIN);
    lit.shiny(kit, p.panel, panel_tex, SATIN);
    lit.add(kit, p.dome, plates_tex);
    lit.shiny(kit, p.wood, wood_tex, VARNISH);
    lit.shiny(kit, p.brass, None, BRASS);
    lit.add(kit, p.plain, None);
    lit.add(kit, p.papers, papers_tex);
    add_glow(kit, p.glowing, None);
    // The lens turns on its pedestal, its beams sweeping the night.
    let turn = Turn::round(LENS, Vec3::Y, 0.32);
    let glass = Surface::baked(GLASS.0, GLASS.1, GLASS.2);
    kit.add_turning(p.prisms, None, glass, Layer::Solid, turn);
    kit.add(p.glass, rain_tex, Surface::baked(1.0, 200.0, 0.6), Layer::Blended);

    // The two beams of the lens, out through the glass into the night, and
    // the rain falling through them.
    let mut beams = MeshBuilder::default();
    let mut drops = MeshBuilder::default();
    let sides = if detailed { 16 } else { 10 };
    let eye = LENS + Vec3::Y * FOCUS;
    for (b, dir) in [BEAM, -BEAM].into_iter().enumerate() {
        let across = dir.cross(Vec3::Y);
        let stops = [
            (0.6f32, 0.2f32, 0.3f32),
            (2.2, 0.27, 0.2),
            (4.2, 0.36, 0.13),
            (7.0, 0.5, 0.06),
            (10.0, 0.62, 0.0),
        ];
        let first = beams.len() as u16;
        for (far, r, alpha) in stops {
            for k in 0..=sides {
                let a = k as f32 / sides as f32 * TAU;
                let d = across * a.cos() + Vec3::Y * a.sin();
                beams.push(
                    eye + dir * far + d * r,
                    Vec2::ZERO,
                    d,
                    Color::new(1.0, 0.95, 0.76, alpha),
                );
            }
        }
        let row = sides as u16 + 1;
        for j in 0..stops.len() as u16 - 1 {
            for k in 0..sides as u16 {
                let a = first + j * row + k;
                beams.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
        if medium {
            for k in 0..if detailed { 70 } else { 30 } {
                let seed = 800 + b * 200 + k;
                let far = 4.3 + 5.2 * rnd(seed, 0);
                let r = 0.2 + 0.035 * far;
                let a = rnd(seed, 1) * TAU;
                let at = eye
                    + dir * far
                    + (across * a.cos() + Vec3::Y * a.sin()) * r * rnd(seed, 2).sqrt();
                let fall = vec3(0.05, -0.16, 0.02) * (0.6 + 0.8 * rnd(seed, 3));
                let w = across * 0.004 + dir * 0.004;
                let alpha = 0.75 * (1.0 - (far - 4.3) / 6.5);
                let c = Color::new(1.0, 0.97, 0.86, alpha);
                drops.quad([at - w, at + w, at + fall + w, at + fall - w], [Vec2::ZERO; 4], c);
            }
        }
    }
    if !kit.alive {
        // (Real rain falls where the scenery lives.)
        kit.add(drops, None, Surface::UNLIT, Layer::Blended);
    }
    kit.add_turning(beams, None, Surface::haze(1.4), Layer::Blended, turn);
}

/// The lamp over the table: three brass ship's lanterns on a brass bar,
/// hung by two chains from the boss of the dome.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality >= Quality::Medium { 16 } else { 10 };
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let metal = rgb(226, 178, 92);
    let bar_y = LAMP_Y + 0.56;
    let half = 0.64 + grow;
    for x in lamp_xs(reach) {
        let foot = vec3(x, LAMP_Y, 0.0);
        ship_lantern(&mut brass, &mut glow, foot, 0.105, segs, metal);
        // A hook from the bar through the lantern's ring.
        let top = foot + Vec3::Y * 0.4;
        rod(&mut brass, top, vec3(x, bar_y, 0.0), 0.006, 5, metal);
        ball(&mut brass, vec3(x, bar_y, 0.0), 0.028, 1.0, 8, metal);
    }
    // The bar, a knob at each end, and a scroll under it between lanterns.
    rod(&mut brass, vec3(-half, bar_y, 0.0), vec3(half, bar_y, 0.0), 0.014, 8, metal);
    for s in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(s * half, bar_y, 0.0), 0.032, 1.0, 8, metal);
        if quality >= Quality::Medium {
            let c = vec3(s * reach * 0.5, bar_y - 0.06, 0.0);
            ring(&mut brass, c, (Vec3::X, Vec3::Y), 0.05, 0.006, (10, 4), metal);
        }
        // The chain up to the boss: long links, end on and side on by turns.
        let (from, to) = (vec3(s * (0.4 + grow), bar_y, 0.0), vec3(0.0, EAVES + RISE - 0.34, 0.0));
        let links = if quality >= Quality::Medium { 26 } else { 1 };
        for k in 0..links {
            let (a, b) = (
                from.lerp(to, k as f32 / links as f32),
                from.lerp(to, (k + 1) as f32 / links as f32),
            );
            if links == 1 {
                rod(&mut brass, a, b, 0.006, 4, metal);
                continue;
            }
            let axis = (b - a).normalize();
            let side = if k % 2 == 0 { Vec3::Z } else { axis.cross(Vec3::Z).normalize() };
            let (m, l) = ((a + b) / 2.0, (b - a).length() * 0.56);
            let link = [
                m - axis * l + side * 0.0,
                m - side * 0.014,
                m + axis * l,
                m + side * 0.014,
                m - axis * l,
            ];
            let pts: Vec<(Vec3, f32)> = link.into_iter().map(|q| (q, 0.0045)).collect();
            limb(&mut brass, &pts, 3, metal);
        }
    }
    kit.add(brass, None, Surface::lit(1.2, 70.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// The floor: plates of iron cast with a tread of small lozenges, painted
/// and worn back to the metal where feet go, bolted at their corners
/// (tileable; two plates each way).
fn tread_plate() -> Pixels {
    image(512, |u, v| {
        let (px, py) = ((u * 2.0).fract(), (v * 2.0).fract());
        let wear = fbm(u * 4.0, v * 4.0, 4, 601, 4);
        let grime = fbm(u * 16.0, v * 16.0, 16, 602, 3);
        let mut c = mix([0.3, 0.13, 0.1], [0.42, 0.2, 0.15], grime);
        // The lozenges: each cell holds one, leaning one way or the other.
        let n = 40.0;
        let (i, j) = ((u * n).floor(), (v * n).floor());
        let (x, y) = (u * n - i - 0.5, v * n - j - 0.5);
        let (a, b) = if (i + j) as i32 % 2 == 0 { (x + y, x - y) } else { (x - y, x + y) };
        let d = (a.abs() / 0.62).max(b.abs() / 0.2);
        let raised = smooth(1.0, 0.7, d);
        let slope = if (i + j) as i32 % 2 == 0 { -(x + y) } else { -(y - x) * 0.6 - y * 0.6 };
        let metal = mix([0.34, 0.3, 0.28], [0.52, 0.5, 0.47], smooth(0.35, 0.75, wear));
        let top = mix(c.map(|k| k * 1.2), metal, smooth(0.45, 0.8, wear));
        c = mix(c, top, raised);
        c = c.map(|k| k * (1.0 + 0.5 * raised * slope.clamp(-0.6, 0.6)));
        c = c.map(|k| k * (1.0 - 0.3 * smooth(0.7, 1.0, d) * smooth(1.3, 1.0, d)));
        // Rust creeping in from the joints, the joints, the bolts.
        let edge = px.min(1.0 - px).min(py.min(1.0 - py));
        c = mix(c, [0.2, 0.1, 0.07], smooth(0.08, 0.0, edge) * smooth(0.4, 0.7, grime) * 0.7);
        c = mix([0.03, 0.035, 0.04], c, smooth(0.004, 0.012, edge));
        let bolt = vec2(px.min(1.0 - px) - 0.06, py.min(1.0 - py) - 0.06).length();
        c = mix(c, [0.5, 0.44, 0.3], smooth(0.028, 0.02, bolt));
        c = mix(c, [0.12, 0.12, 0.12], smooth(0.012, 0.006, bolt));
        to8(c)
    })
}

/// The panelling: one raised panel to a tile, painted deep green, its
/// mouldings catching the light, the paint rubbed at the edges
/// (tileable).
fn panelling() -> Pixels {
    image(256, |u, v| {
        let (x, y) = (u.min(1.0 - u), v.min(1.0 - v));
        let brush = fbm(u * 4.0, v * 64.0, 4, 611, 3);
        let mut c = mix([0.07, 0.2, 0.18], [0.11, 0.27, 0.24], brush);
        let d = x.min(y);
        // The stile, the moulding round the panel, the raised field.
        let groove = smooth(0.006, 0.0, d);
        c = mix(c, [0.02, 0.05, 0.05], groove);
        let lit_edge = if y < x { v < 0.5 } else { u < 0.5 };
        let bevel = smooth(0.1, 0.115, d) * smooth(0.15, 0.135, d);
        let shade = if lit_edge { 1.5 } else { 0.55 };
        c = mix(c, c.map(|k| k * shade), bevel);
        let field = smooth(0.2, 0.215, d) * smooth(0.245, 0.23, d);
        c = mix(c, c.map(|k| k * if lit_edge { 0.6 } else { 1.4 }), field);
        // Rubbed along the bottom, a rivet in each corner of the stile.
        let scuff = fbm(u * 16.0, v * 16.0, 16, 612, 3);
        c = mix(c, [0.2, 0.22, 0.2], smooth(0.8, 1.0, v) * smooth(0.5, 0.75, scuff) * 0.5);
        let rivet = vec2(x - 0.05, y - 0.05).length();
        c = mix(c, [0.16, 0.36, 0.32], smooth(0.022, 0.014, rivet));
        c = mix(c, [0.03, 0.08, 0.07], smooth(0.03, 0.024, rivet) * smooth(0.02, 0.026, rivet));
        to8(c)
    })
}

/// The dome: plates of iron painted cream, riveted along their seams,
/// stained where the damp runs (tileable; two plates a tile).
fn dome_plates() -> Pixels {
    image(256, |u, v| {
        let (px, py) = ((u * 2.0).fract(), v);
        let brush = fbm(u * 4.0, v * 4.0, 4, 621, 4);
        let run = fbm(u * 16.0, v * 2.0, 2, 622, 3);
        let mut c = mix([0.7, 0.69, 0.6], [0.86, 0.84, 0.74], brush);
        c = mix(c, [0.52, 0.46, 0.34], smooth(0.6, 0.85, run) * 0.25);
        let edge = px.min(1.0 - px).min(py.min(1.0 - py));
        c = mix([0.22, 0.2, 0.16], c, smooth(0.0, 0.01, edge));
        c = mix(c, c.map(|k| k * 0.84), smooth(0.08, 0.0, edge) * 0.6);
        // Rivets along every seam.
        let along = if px.min(1.0 - px) < py.min(1.0 - py) { py } else { px };
        let rivet = vec2((along * 10.0).fract() - 0.5, (edge - 0.04) * 10.0).length();
        c = mix(c, [0.95, 0.93, 0.84], smooth(0.2, 0.12, rivet));
        c = mix(c, [0.36, 0.33, 0.26], smooth(0.32, 0.24, rivet) * smooth(0.16, 0.24, rivet) * 0.7);
        to8(c)
    })
}

/// Churning water: dark, marbled with foam. Laid under the tower as the
/// surf, and darkened overhead as the clouds (tileable).
fn churn() -> Pixels {
    image(256, |u, v| {
        let warp = fbm(u * 4.0, v * 4.0, 4, 631, 3) * 3.0;
        let f = fbm(u * 8.0 + warp, v * 8.0 + warp, 8, 632, 4);
        let ridge = 1.0 - (2.0 * f - 1.0).abs();
        let body = fbm(u * 16.0, v * 16.0, 16, 633, 3);
        let mut c = mix([0.02, 0.05, 0.08], [0.1, 0.2, 0.26], body);
        c = mix(c, [0.8, 0.88, 0.9], smooth(0.78, 0.98, ridge));
        to8(c)
    })
}

/// Rain on the glass: thin runs of water and drops, clear between them
/// (tileable; the alpha is the water).
fn rain() -> Pixels {
    let size = 256u16;
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            let wander = noise(u * 8.0, v * 8.0, 8, 651) * 1.5;
            let run = noise(u * 64.0 + wander, v * 8.0, 8, 652);
            let breaks = noise(u * 32.0, v * 16.0, 16, 653);
            let mut a = smooth(0.82, 0.97, run) * smooth(0.3, 0.6, breaks) * 0.5;
            // Drops: a few to a tile, of every size, each with a short tail.
            let cells = 9.0;
            let (ci, cj) = ((u * cells).floor(), (v * cells).floor());
            for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
                let (gi, gj) = (ci + i as f32, cj + j as f32);
                let (hi, hj) = (gi.rem_euclid(cells) as i32, gj.rem_euclid(cells) as i32);
                if hash(hi, hj, 654) > 0.4 {
                    continue;
                }
                let c = vec2(gi + hash(hi, hj, 655), gj + hash(hi, hj, 656));
                let r = 0.035 + 0.06 * hash(hi, hj, 657);
                let d = vec2(u * cells, v * cells) - c;
                let tail = if d.y < 0.0 { vec2(d.x * 1.6, d.y * 0.35) } else { d };
                a = a.max(smooth(r, r * 0.4, tail.length()) * 0.45);
            }
            rgba.extend_from_slice(&[226, 236, 255, (a * 255.0) as u8]);
        }
    }
    Pixels { width: size, height: size, rgba }
}

/// A sheet of sixteen squares: twelve signal flags of invented patterns,
/// the dial of the barometer, the face of the clock, the open pages of
/// the logbook and a chart of a coast that does not exist.
fn papers() -> Pixels {
    const DYE: [[f32; 3]; 6] = [
        [0.78, 0.16, 0.14],
        [0.95, 0.78, 0.16],
        [0.1, 0.22, 0.5],
        [0.93, 0.9, 0.82],
        [0.08, 0.42, 0.4],
        [0.9, 0.46, 0.14],
    ];
    image(256, |u, v| {
        let (i, j) = ((u * 4.0).floor() as usize, (v * 4.0).floor() as usize);
        let k = (j * 4 + i).min(15);
        let (x, y) = (u * 4.0 - i as f32, v * 4.0 - j as f32);
        let (cx, cy) = (x - 0.5, y - 0.5);
        let r = (cx * cx + cy * cy).sqrt();
        let paper = [0.92, 0.88, 0.76];
        let ink = [0.12, 0.1, 0.12];
        let c = match k {
            0..=11 => {
                let (a, b) = (DYE[k % 6], DYE[(k * 5 + 2 + k / 6) % 6]);
                let b = if a == b { DYE[(k + 3) % 6] } else { b };
                let on = match k {
                    0 => r < 0.26,
                    1 => (cx + cy).abs() < 0.16,
                    2 => cx.abs().max(cy.abs()) > 0.3,
                    3 => (x * 3.0).floor() as i32 % 2 == 1,
                    4 => cy > (cx.abs() - 0.25),
                    5 => (cx.abs() < 0.12) != (cy.abs() < 0.12),
                    6 => ((x * 3.0).floor() + (y * 3.0).floor()) as i32 % 2 == 0,
                    7 => (cx.abs() + cy.abs()) < 0.32,
                    8 => ((y + (x * 4.0 * PI).sin() * 0.07) * 4.0).floor() as i32 % 2 == 0,
                    9 => cx.abs().max(cy.abs()) < 0.36 && cx.abs().max(cy.abs()) > 0.18,
                    10 => x > y,
                    _ => (cy.abs() < 0.14) || (r < 0.12),
                };
                let weave = 0.9 + 0.15 * noise(u * 256.0, v * 256.0, 256, 661);
                let fold = 0.85 + 0.15 * ((x * 5.0).fract() - 0.5).abs() * 2.0;
                (if on { b } else { a }).map(|q| q * weave * fold)
            }
            12 | 13 => {
                // A dial: ticks round the rim, a ring, two hands.
                let a = cy.atan2(cx);
                let mut c = mix(paper, [0.8, 0.74, 0.58], smooth(0.2, 0.5, r));
                let ticks = if k == 12 { 40.0 } else { 12.0 };
                let tick = ((a / TAU * ticks).fract().abs() - 0.5).abs();
                if (0.36..0.44).contains(&r) && tick > 0.4 {
                    c = ink;
                }
                if (r - 0.46).abs() < 0.012 || (k == 12 && (r - 0.3).abs() < 0.006) {
                    c = ink;
                }
                let hands: [(f32, f32); 2] =
                    if k == 12 { [(-2.3, 0.36), (-0.9, 0.3)] } else { [(-1.2, 0.24), (0.9, 0.34)] };
                for (h, (angle, len)) in hands.into_iter().enumerate() {
                    let d = vec2(angle.cos(), angle.sin());
                    let t = (cx * d.x + cy * d.y).clamp(0.0, len);
                    let off = vec2(cx - d.x * t, cy - d.y * t).length();
                    if off < 0.016 {
                        c = if k == 12 && h == 1 { [0.72, 0.56, 0.2] } else { ink };
                    }
                }
                if r < 0.035 {
                    c = [0.72, 0.56, 0.2];
                }
                c
            }
            14 => {
                // Two ruled pages, written in a hand no one can read.
                let page = (x * 2.0).fract();
                let mut c =
                    mix(paper, [0.74, 0.68, 0.54], smooth(0.12, 0.0, page.min(1.0 - page)) * 0.5);
                let row = (y * 15.0).floor();
                let line = (y * 15.0).fract();
                let word = noise(x * 60.0, row * 3.7, 4096, 662);
                let length = 0.15 + 0.8 * hash(row as i32, (x * 2.0) as i32, 663);
                if (1.0..14.0).contains(&row)
                    && page > 0.1
                    && page < length
                    && (0.35..0.75).contains(&line)
                {
                    let stroke = noise(x * 220.0, y * 60.0, 4096, 664);
                    if word > 0.3 && stroke > 0.42 {
                        c = mix(c, [0.14, 0.14, 0.3], 0.8);
                    }
                }
                if (page - 0.07).abs() < 0.004 {
                    c = mix(c, [0.7, 0.3, 0.26], 0.7);
                }
                c
            }
            _ => {
                // The chart: soundings on a pale sea, a coast, a rose.
                let land = fbm(x * 3.0 + 2.0, y * 3.0, 4096, 665, 4) + (0.3 - x) * 0.5;
                let mut c = mix([0.78, 0.86, 0.84], [0.66, 0.78, 0.8], smooth(0.3, 0.5, land));
                if land > 0.52 {
                    c = mix([0.86, 0.78, 0.56], [0.7, 0.66, 0.42], smooth(0.52, 0.7, land));
                }
                if (land - 0.52).abs() < 0.008
                    || ((land * 30.0).fract() < 0.06 && land < 0.5 && land > 0.38)
                {
                    c = mix(c, ink, 0.6);
                }
                let rose = vec2(x - 0.76, y - 0.7);
                let ring = (rose.length() - 0.13).abs() < 0.008;
                let spokes = rose.x.abs().min(rose.y.abs()) < 0.008
                    || (rose.x.abs() - rose.y.abs()).abs() < 0.008 && rose.length() < 0.1;
                if ring || (spokes && rose.length() < 0.17) {
                    c = mix(c, [0.6, 0.2, 0.16], 0.75);
                }
                if ((x * 5.0).fract() < 0.012) || ((y * 5.0).fract() < 0.012) {
                    c = mix(c, ink, 0.25);
                }
                c
            }
        };
        // A dark margin between the squares.
        let edge = x.min(1.0 - x).min(y.min(1.0 - y));
        to8(mix(c.map(|q| q * 0.5), c, smooth(0.0, 0.03, edge)))
    })
}

/// The storm round the tower, painted once and laid three times round it
/// (tileable along `u`): a night sea heaving in long swells with foam on
/// their crests, dark clouds with a break where the moon comes through
/// and its light lies on the water, sheet lightning inside the clouds on
/// the other side, rain slanting across everything, a ship's lights and a
/// far light on a headland at the horizon, rocks and surf at the foot.
fn storm() -> Pixels {
    /// Metres across one tile, and the cells of noise across it.
    const WIDE: f32 = 28.67;
    const CELLS: f32 = 24.0;
    const MOON: f32 = 0.335;
    const FLASH: f32 = 0.93;
    const SHIP: f32 = 0.66;
    const HEAD: f32 = 0.14;
    image_wh(1024, 512, |u, v| {
        let y = CROWN - v * (CROWN - DEEP);
        let x = u * CELLS;
        let yc = y * CELLS / WIDE;
        let wrap = |a: f32| (a + 0.5).rem_euclid(1.0) - 0.5;
        let moon = vec2(wrap(u - MOON) * WIDE, y - 3.25);
        let flash = vec2(wrap(u - FLASH) * WIDE, y - 3.7);
        let mist = [0.13, 0.18, 0.27];
        let mut c;
        if y > HORIZON {
            let up = smooth(HORIZON, CROWN, y);
            let sky = mix(mist, [0.03, 0.045, 0.08], up);
            // The clouds: great dark masses, their billows paler; a break
            // round the moon with silver along its edges.
            let big = fbm(x * 0.25, yc * 0.6, 6, 671, 5);
            let billow = fbm(x, yc * 2.0, 24, 672, 4);
            let cloud = big * 0.6 + billow * 0.4;
            let gap = (-moon.length_squared() / 3.2).exp();
            let cover = smooth(0.36 + gap * 0.3, 0.56 + gap * 0.3, cloud);
            let tops = smooth(0.4, 0.75, billow);
            let mut cl = mix([0.03, 0.045, 0.075], [0.15, 0.19, 0.27], tops * 0.7);
            cl = lift(cl, [0.5, 0.58, 0.7], gap * (0.25 + 0.75 * tops) * (1.0 - cover * 0.4));
            let fl = (-flash.length_squared() / 7.0).exp();
            cl = lift(cl, [0.62, 0.56, 0.9], fl * (0.15 + 0.85 * tops));
            let d = moon.length();
            let mut open = mix(sky, [0.16, 0.22, 0.36], gap);
            open = lift(open, [0.5, 0.56, 0.62], (-d * d / 0.6).exp());
            if d < 0.4 {
                let mare = fbm(moon.x * 3.0 + 9.0, moon.y * 3.0 + 9.0, 4096, 673, 3);
                open = mix([0.98, 0.98, 0.9], [0.78, 0.8, 0.78], smooth(0.45, 0.65, mare));
            }
            c = mix(open, cl, cover * (1.0 - smooth(0.5, 0.36, d) * 0.6));
            // A fork of lightning down to the sea, far off.
            let fork = (noise(y * 2.2, 3.0, 4096, 674) - 0.5) * 1.5
                + (noise(y * 9.0, 5.0, 4096, 675) - 0.5) * 0.3;
            let off = (flash.x - fork).abs();
            if y < 4.6 {
                c = lift(c, [0.5, 0.45, 0.8], (-off * off / 0.08).exp() * 0.5);
                c = mix(c, [0.96, 0.94, 1.0], smooth(0.05, 0.012, off));
            }
            // The rain hides the horizon.
            c = mix(c, mist, smooth(HORIZON + 2.2, HORIZON, y) * 0.55);
        } else {
            // The sea: swells in rows that close up towards the horizon,
            // a chop over them, foam on the crests.
            let t = HORIZON - y;
            let far = 1.0 / (t + 0.14);
            let wobble = fbm(x * 0.5, far * 1.3, 12, 681, 3) * 3.4
                + fbm(x * 2.0, far * 3.0, 48, 689, 2) * 0.8;
            let swell = 0.5 + 0.5 * ((far * 4.6 + wobble) * TAU).sin();
            let crest = swell.powf(3.0);
            let chop = fbm(x * 4.0, far * 16.0, 96, 682, 3);
            let near = smooth(0.0, 3.5, t);
            let patch = smooth(0.42, 0.7, fbm(x, far * 2.4, 24, 688, 3));
            let mut s = mix([0.02, 0.045, 0.075], [0.07, 0.14, 0.2], crest * 0.5 + chop * 0.5);
            let foam = smooth(0.6, 0.86, crest * 0.6 + chop * 0.55) * smooth(0.03, 0.5, t) * patch;
            s = mix(s, [0.7, 0.78, 0.82], foam * (0.3 + 0.5 * near));
            // The moon's road on the water, the flash of the lightning.
            let road = (-(moon.x / (0.5 + 0.8 * t)).powi(2)).exp();
            s = lift(s, [0.6, 0.7, 0.8], road * smooth(0.45, 0.8, chop * 0.5 + crest * 0.5) * 0.9);
            let glare = (-(flash.x / (2.0 + t)).powi(2)).exp();
            s = lift(s, [0.24, 0.2, 0.4], glare * crest * 0.5);
            c = mix(s, mist, smooth(0.6, 0.0, t) * 0.85);
            // The rocks at the foot of the tower and the surf on them.
            let rocks = -3.3 + 2.0 * fbm(x * 0.5 + 3.0, 2.0, 12, 683, 4);
            if y < rocks {
                let wet = fbm(x * 4.0, yc * 8.0, 96, 684, 3);
                c = mix([0.02, 0.025, 0.035], [0.14, 0.17, 0.2], smooth(0.45, 0.8, wet));
            } else {
                let spray = fbm(x * 2.0, yc * 4.0, 48, 685, 4) * smooth(1.1, 0.0, y - rocks);
                c = mix(c, [0.84, 0.9, 0.92], smooth(0.28, 0.5, spray));
            }
        }
        // A ship riding out the storm: her hull against the sky, her
        // lights and their reflections.
        let ship = vec2(wrap(u - SHIP) * WIDE, y - HORIZON - 0.03);
        let hull =
            ship.x.abs() < 0.6 && ship.y > 0.0 && ship.y < 0.11 + 0.04 * (ship.x.abs() / 0.6);
        let house = (ship.x - 0.12).abs() < 0.16 && ship.y > 0.0 && ship.y < 0.24;
        let mast = (ship.x + 0.3).abs() < 0.012 && ship.y > 0.0 && ship.y < 0.5;
        if hull || house || mast {
            c = [0.02, 0.025, 0.04];
        }
        for (lx, ly, col) in [
            (-0.3, 0.5, [1.0, 0.95, 0.8]),
            (0.12, 0.19, [1.0, 0.8, 0.45]),
            (0.5, 0.15, [0.3, 1.0, 0.5]),
            (-0.52, 0.15, [1.0, 0.25, 0.2]),
        ] {
            let d = ship - vec2(lx, ly);
            c = lift(
                c,
                col,
                (-d.length_squared() / 0.0035).exp() * 1.2
                    + (-d.length_squared() / 0.03).exp() * 0.25,
            );
            if ship.y < 0.0 {
                let run = (-(d.x * d.x) / 0.003).exp() * (ship.y * 2.2).exp();
                c = lift(c, col, run * 0.4);
            }
        }
        // The headland and the light on it.
        let head = wrap(u - HEAD) * WIDE;
        let rise =
            0.6 * (-(head / 2.4).powi(2)).exp() * (0.75 + 0.5 * noise(x * 2.0, 1.0, 48, 686));
        let tower = (head - 0.4).abs() < 0.045 && y < HORIZON + rise + 0.42;
        if y > HORIZON - 0.02 && (y < HORIZON + rise || tower) {
            c = [0.025, 0.03, 0.045];
        }
        let star = vec2(head - 0.4, y - HORIZON - rise - 0.46);
        c = lift(c, [1.0, 0.92, 0.7], (-star.length_squared() / 0.004).exp() * 1.5);
        c = lift(c, [1.0, 0.9, 0.66], (-star.length_squared() / 0.12).exp() * 0.3);
        c = lift(
            c,
            [1.0, 0.9, 0.66],
            (-star.y * star.y / 0.0006).exp() * (-star.x * star.x / 0.5).exp() * 0.5,
        );
        // The rain, slanting.
        let streak = noise((x + yc * 0.3) * 20.0, yc * 1.6, 480, 687);
        c = lift(c, [0.14, 0.17, 0.22], smooth(0.74, 0.96, streak) * 0.7);
        to8(c)
    })
}

// --- The shop ------------------------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    // The storm through the glass: clouds, the moon in a break, the sea.
    let sill = wall.y + wall.h * 0.76;
    let horizon = wall.y + wall.h * 0.56;
    gradient(
        Rect::new(wall.x, wall.y, wall.w, horizon - wall.y),
        rgb(10, 14, 28),
        rgb(40, 54, 80),
        6,
    );
    let moon = vec2(wall.x + wall.w * 0.66, wall.y + wall.h * 0.24);
    draw_circle(moon.x, moon.y, wall.h * 0.22, rgba(120, 150, 200, 0.16));
    draw_circle(moon.x, moon.y, wall.h * 0.15, rgba(150, 176, 220, 0.25));
    draw_circle(moon.x, moon.y, wall.h * 0.085, rgb(244, 244, 226));
    for (cx, cy, w) in
        [(0.3f32, 0.2f32, 0.14f32), (0.5, 0.16, 0.1), (0.86, 0.24, 0.12), (0.42, 0.36, 0.1)]
    {
        draw_ellipse(
            wall.x + wall.w * cx,
            wall.y + wall.h * cy,
            wall.w * w,
            wall.h * 0.07,
            rgba(8, 11, 22, 0.85),
        );
    }
    gradient(
        Rect::new(wall.x, horizon, wall.w, sill - horizon),
        rgb(34, 54, 76),
        rgb(8, 18, 30),
        4,
    );
    for k in 0..4 {
        let y = horizon + 1.5 + k as f32 * (sill - horizon - 2.0) / 4.0;
        let half = 2.0 + k as f32 * 2.4;
        draw_line(moon.x - half, y, moon.x + half, y, 1.3, rgba(206, 224, 244, 0.85));
        let x = wall.x + wall.w * (0.12 + 0.2 * k as f32);
        draw_line(x, y + 1.0, x + 9.0, y + 1.0, 1.0, rgba(190, 206, 214, 0.5));
    }
    // The beam of the lens out into the rain.
    let lens = vec2(wall.x + wall.w * 0.13, wall.y + wall.h * 0.46);
    draw_triangle(
        lens,
        vec2(wall.x + wall.w, wall.y + wall.h * 0.2),
        vec2(wall.x + wall.w, wall.y + wall.h * 0.44),
        rgba(255, 240, 190, 0.2),
    );
    // The lattice of glazing bars, the ring beam and the dome's ribs.
    let bars = rgb(14, 17, 20);
    let n = 6;
    for k in 0..n {
        let (a, b) =
            (wall.x + wall.w * k as f32 / n as f32, wall.x + wall.w * (k + 1) as f32 / n as f32);
        let top = wall.y + wall.h * 0.1;
        let mid = (top + sill) / 2.0;
        let (near, far) = if k % 2 == 0 { (a, b) } else { (b, a) };
        draw_line(near, top, far, mid, 1.3, bars);
        draw_line(near, sill, far, mid, 1.3, bars);
        if k % 2 == 1 {
            draw_line(a, top, a, sill, 1.8, bars);
        }
    }
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(150, 140, 110));
    for k in 0..=6 {
        let x = wall.x + wall.w * k as f32 / 6.0;
        let lean = (k as f32 - 3.0) * 1.6;
        draw_line(x, wall.y + wall.h * 0.1, x - lean, wall.y, 1.5, rgb(206, 160, 76));
    }
    draw_rectangle(wall.x, wall.y + wall.h * 0.09, wall.w, 2.0, rgb(206, 160, 76));
    // The low wall of panels with its brass rail.
    draw_rectangle(wall.x, sill, wall.w, wall.y + wall.h - sill, rgb(22, 58, 52));
    for k in 0..n * 2 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / (n * 2) as f32;
        let w = wall.w / (n * 2) as f32 * 0.7;
        draw_rectangle(x - w / 2.0, sill + 2.5, w, wall.y + wall.h - sill - 4.0, rgb(16, 44, 40));
    }
    draw_rectangle(wall.x, sill - 1.0, wall.w, 1.8, rgb(226, 178, 92));
    // The lens: tiers of glass in a brass cage on a pedestal.
    let (lw, lh) = (wall.w * 0.085, wall.h * 0.5);
    draw_circle(lens.x, lens.y, lh * 0.62, rgba(255, 226, 150, 0.16));
    draw_rectangle(
        lens.x - lw * 0.35,
        lens.y + lh * 0.5,
        lw * 0.7,
        wall.y + wall.h - lens.y - lh * 0.5,
        { rgb(20, 50, 44) },
    );
    quad(
        vec2(lens.x - lw * 0.6, lens.y - lh * 0.5),
        vec2(lens.x + lw * 0.6, lens.y - lh * 0.5),
        vec2(lens.x + lw, lens.y - lh * 0.2),
        vec2(lens.x - lw, lens.y - lh * 0.2),
        rgb(200, 232, 220),
    );
    draw_rectangle(lens.x - lw, lens.y - lh * 0.2, lw * 2.0, lh * 0.4, rgb(255, 244, 200));
    quad(
        vec2(lens.x - lw, lens.y + lh * 0.2),
        vec2(lens.x + lw, lens.y + lh * 0.2),
        vec2(lens.x + lw * 0.7, lens.y + lh * 0.5),
        vec2(lens.x - lw * 0.7, lens.y + lh * 0.5),
        rgb(200, 232, 220),
    );
    for k in 0..7 {
        let y = lens.y - lh * 0.5 + lh * k as f32 / 6.0;
        let half = lw
            * if (2..=4).contains(&k) {
                1.0
            } else if k == 1 || k == 5 {
                0.86
            } else {
                0.64
            };
        draw_line(lens.x - half, y, lens.x + half, y, 1.0, rgb(196, 150, 70));
    }
    draw_circle(lens.x, lens.y, lw * 0.36, rgb(255, 252, 236));
    // The plates of the floor, and the light of the lens across them.
    gradient(floor, rgb(104, 50, 38), rgb(44, 20, 16), 5);
    for k in 1..5 {
        let y = floor.y + floor.h * (k as f32 / 5.0).powf(1.3);
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(8, 10, 12, 0.6));
    }
    for k in 0..7 {
        let x = floor.x + floor.w * k as f32 / 6.0;
        let far = floor.x + floor.w * (0.5 + (k as f32 / 6.0 - 0.5) * 0.7);
        draw_line(far, floor.y, x, floor.y + floor.h, 1.0, rgba(8, 10, 12, 0.5));
    }
    quad(
        vec2(lens.x - floor.w * 0.04, floor.y),
        vec2(lens.x + floor.w * 0.06, floor.y),
        vec2(lens.x + floor.w * 0.2, floor.y + floor.h),
        vec2(floor.x, floor.y + floor.h),
        rgba(255, 220, 140, 0.14),
    );
    // The brass compass let into the floor.
    for k in 0..24 {
        let (a0, a1) = (k as f32 / 24.0 * TAU, (k + 1) as f32 / 24.0 * TAU);
        let at = |a: f32| {
            vec2(
                table_c.x + a.cos() * table_w * 0.84,
                floor.y + floor.h * 0.55 + a.sin() * floor.h * 0.38,
            )
        };
        draw_line(at(a0).x, at(a0).y, at(a1).x, at(a1).y, 1.0, rgba(214, 168, 84, 0.8));
    }
    // The lamp: three ship's lanterns under a brass bar.
    let top = wall.y + wall.h * 0.34;
    draw_line(
        table_c.x - table_w * 0.3,
        top,
        table_c.x + table_w * 0.3,
        top,
        1.6,
        rgb(226, 178, 92),
    );
    shades(vec2(table_c.x, top + wall.h * 0.24), table_w, rgb(255, 214, 138), top);
}
