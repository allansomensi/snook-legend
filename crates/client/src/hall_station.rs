//! Space station: the observation deck of a station in orbit. A long bay of
//! canted windows looks out on a banded, ringed planet, its lit limb and
//! the stars; a round port shows a moon; white hull panels on ring frames,
//! an airlock behind warning stripes, a bank of consoles with glowing
//! screens, hydroponic racks under violet grow lights, strips of cyan light
//! in the coves and guide lines in a polished dark deck.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//! The view outside is real geometry (a sky dome, stars, the planet, its
//! ring, a moon, the station's own solar wing), all within the cameras'
//! reach, so it shifts behind the window frames as the camera moves.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::lively;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{
    GLASS, Lighting, Wall, add_glow, cell, lamp_xs, light, rgb, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 0.6;

/// The window bay in the back wall: where it starts and ends along the
/// wall, its sill and its head, and how far its knee leans out into space.
const BAY: (f32, f32) = (0.9, 10.1);
const SILL: f32 = 0.62;
const HEAD: f32 = 2.72;
const KNEE: (f32, f32) = (0.7, 1.5);
/// Where the walls end and the lit cove up to the ceiling begins, and how
/// far the cove comes in.
const COVE: f32 = 2.9;
const COVE_IN: f32 = 0.3;
/// The round port in the right wall: its height and its radius.
const PORT: (f32, f32) = (1.62, 0.95);

/// The planet: its middle, its radius, the way to its sun.
const PLANET: Vec3 = vec3(-3.4, 0.8, -21.0);
const PLANET_R: f32 = 5.2;
const SUN: Vec3 = vec3(-0.87, 0.37, 0.31);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.07, 0.1, 0.13)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.12, Color::new(0.8, 0.94, 1.0, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// White hull panels, four a tile: dark seams with a bevel, fasteners at
/// the corners and the edges, a brushed finish, here and there an inset
/// plate or a row of vent slots (tileable).
fn hull() -> Pixels {
    image(512, |u, v| {
        let (px, py) = ((u * 2.0).floor() as i32, (v * 2.0).floor() as i32);
        let (fx, fy) = ((u * 2.0).fract(), (v * 2.0).fract());
        let id = hash(px, py, 401);
        let d = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let brushed = noise(u * 8.0, v * 256.0, 256, 403);
        let cloud = fbm(u * 4.0, v * 4.0, 4, 405, 3);
        let mut k = 0.9 + (id - 0.5) * 0.07 + (brushed - 0.5) * 0.05 + (cloud - 0.5) * 0.09;
        if d < 0.01 {
            k = 0.28;
        } else if d < 0.024 {
            k += 0.1;
        } else if d < 0.034 {
            k -= 0.05;
        }
        // Fasteners.
        for (cx, cy) in
            [(0.07, 0.07), (0.93, 0.07), (0.07, 0.93), (0.93, 0.93), (0.5, 0.07), (0.5, 0.93)]
        {
            let r = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if r < 0.013 {
                k = 0.46;
            } else if r < 0.02 {
                k += 0.09;
            }
        }
        if id > 0.66 {
            // An inset plate: a fine groove round the middle of the panel.
            let g = (fx - 0.5).abs().max((fy - 0.5).abs());
            if (g - 0.3).abs() < 0.006 {
                k -= 0.3;
            } else if g < 0.3 {
                k -= 0.03;
            }
        } else if id < 0.22 && (0.28..0.72).contains(&fx) && (0.6..0.82).contains(&fy) {
            // Vent slots.
            let slot = ((fy - 0.6) / 0.22 * 5.0).fract();
            k = if slot < 0.5 { 0.2 } else { k + 0.06 };
        }
        to8([0.87, 0.9, 0.94].map(|c| c * k))
    })
}

/// The deck: dark plates with fine seams, a grid of small studs against
/// slipping, scuffs where people walk (tileable; four plates a tile).
fn deck() -> Pixels {
    image(512, |u, v| {
        let (fx, fy) = ((u * 2.0).fract(), (v * 2.0).fract());
        let id = hash((u * 2.0).floor() as i32, (v * 2.0).floor() as i32, 411);
        let d = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
        let cloud = fbm(u * 6.0, v * 6.0, 6, 413, 4);
        let scuff = noise(u * 160.0, v * 12.0, 160, 415);
        let mut k = 0.2 + (id - 0.5) * 0.03 + (cloud - 0.5) * 0.09 + (scuff - 0.5) * 0.03;
        if d < 0.008 {
            k = 0.05;
        } else if d < 0.02 {
            k += 0.07;
        }
        let (sx, sy) = ((fx * 12.0).fract() - 0.5, (fy * 12.0).fract() - 0.5);
        if d > 0.06 && sx * sx + sy * sy < 0.03 {
            k += 0.035;
        }
        to8([0.72, 0.8, 0.95].map(|c| c * k))
    })
}

/// The planet's face, unrolled (2:1, its poles at the top and the bottom):
/// cream, amber and rust bands torn by the winds, a pale storm, teal haze
/// over the poles (tileable round the planet).
fn planet() -> Pixels {
    const BANDS: [[f32; 3]; 8] = [
        [0.93, 0.83, 0.64],
        [0.84, 0.56, 0.32],
        [0.95, 0.88, 0.74],
        [0.62, 0.33, 0.22],
        [0.88, 0.7, 0.48],
        [0.74, 0.46, 0.3],
        [0.96, 0.86, 0.66],
        [0.56, 0.4, 0.34],
    ];
    image_wh(512, 256, |u, v| {
        let swirl = fbm(u * 8.0, v * 4.0, 8, 421, 5) - 0.5;
        let fine = fbm(u * 32.0, v * 16.0, 32, 423, 4) - 0.5;
        // A great oval storm in the south.
        let (sx, sy) = ((u - 0.3) / 0.045, (v - 0.63) / 0.05);
        let storm = smooth(1.0, 0.2, (sx * sx + sy * sy).sqrt());
        // The winds: each band is torn into waves along its edges.
        let wave = (u * TAU * 9.0 + v * 40.0).sin() * (v * 61.0).sin() * 0.006;
        let lat = v + swirl * 0.045 + fine * 0.02 + wave + storm * (sx * 0.02);
        let b = lat * 17.0 + (lat * 5.0).sin() * 1.5;
        let k = b.floor() as i32;
        let pick = |k: i32| BANDS[(k.rem_euclid(8)) as usize];
        let mut c = mix(pick(k), pick(k + 1), smooth(0.36, 0.64, b.fract()));
        // Streaks drawn out along the bands.
        let streak = noise(u * 16.0, lat * 90.0, 16, 425) - 0.5;
        c = c.map(|x| x * (1.0 + streak * 0.24 + fine * 0.3));
        c = mix(c, [0.98, 0.9, 0.8], storm * 0.75);
        let pole = smooth(0.2, 0.02, v).max(smooth(0.8, 0.98, v));
        to8(mix(c, [0.36, 0.56, 0.6], pole * 0.8))
    })
}

/// Deep space: almost black, with a river of violet and teal gas across it
/// (2:1, tileable round the sky).
fn nebula() -> Pixels {
    image_wh(512, 256, |u, v| {
        let warp = fbm(u * 4.0, v * 2.0, 4, 431, 4) - 0.5;
        let band = smooth(0.34, 0.0, (v - 0.46 + warp * 0.3 + (u * TAU * 2.0).sin() * 0.06).abs());
        let cloud = fbm(u * 12.0, v * 6.0, 12, 433, 5);
        let wisp = fbm(u * 24.0, v * 12.0, 24, 435, 4);
        let gas = (band * smooth(0.3, 0.75, cloud)).powf(1.3);
        let hue = fbm(u * 6.0, v * 3.0, 6, 437, 3);
        let tint = mix([0.42, 0.15, 0.6], [0.06, 0.42, 0.5], smooth(0.35, 0.65, hue));
        let mut c = mix([0.012, 0.014, 0.035], tint, (gas * 1.15).min(1.0));
        c = mix(c, [0.8, 0.45, 0.6], gas * smooth(0.6, 0.85, wisp) * 0.35);
        // Dark lanes of dust through the gas.
        let dust = smooth(0.52, 0.7, fbm(u * 16.0, v * 8.0, 16, 439, 4));
        to8(c.map(|x| x * (1.0 - dust * 0.6 * band)))
    })
}

/// The consoles' screens, eight to the sheet (two across, four down), each
/// twice as wide as tall: plots, bars, rings and traces, no writing.
fn screens() -> Pixels {
    image(256, |u, v| {
        let (cx, cy) = ((u * 2.0).floor() as i32, (v * 4.0).floor() as i32);
        let (x, y) = ((u * 2.0).fract(), (v * 4.0).fract());
        let kind = cy * 2 + cx;
        let cyan = [0.3, 0.95, 1.0];
        let amber = [1.0, 0.7, 0.25];
        let green = [0.4, 1.0, 0.55];
        let mut c = [0.012, 0.035, 0.06];
        // A faint grid and a frame on every screen.
        if (x * 16.0).fract() < 0.06 || (y * 8.0).fract() < 0.12 {
            c = [0.03, 0.09, 0.13];
        }
        let line = |d: f32, w: f32| smooth(w, w * 0.4, d.abs());
        let mut put = |color: [f32; 3], k: f32| c = mix(c, color, k);
        match kind {
            0 => {
                // Orbits round a body.
                let (dx, dy) = ((x - 0.4) * 2.0, y - 0.5);
                let r = (dx * dx + dy * dy * 2.2).sqrt();
                for (orbit, color) in [(0.2, cyan), (0.33, cyan), (0.47, amber)] {
                    put(color, line(r - orbit, 0.012));
                }
                put(amber, smooth(0.07, 0.05, r));
                put(green, smooth(0.03, 0.02, ((dx - 0.3).powi(2) + (dy - 0.1).powi(2)).sqrt()));
            }
            1 => {
                // A bar graph.
                let col = (x * 14.0).floor();
                let h = 0.15 + hash(col as i32, 1, 441) * 0.7;
                if (x * 14.0).fract() > 0.25 && 1.0 - y < h && y < 0.92 && x > 0.07 && x < 0.93 {
                    put(if h > 0.7 { amber } else { cyan }, 0.9);
                }
            }
            2 => {
                // Two traces.
                let a = 0.4 + (x * 19.0).sin() * 0.14 + (x * 47.0).sin() * 0.06;
                let b = 0.68 + (x * 9.0 + 1.0).sin() * 0.1;
                put(green, line(y - a, 0.03));
                put(cyan, line(y - b, 0.03));
            }
            3 => {
                // The station's ring in sectors, one of them flagged.
                let (dx, dy) = ((x - 0.28) * 2.0, y - 0.5);
                let r = (dx * dx + dy * dy).sqrt();
                let sector = ((dy.atan2(dx) / TAU + 0.5) * 8.0).floor() as i32;
                if (0.24..0.38).contains(&r) && ((dy.atan2(dx) / TAU + 0.5) * 8.0).fract() > 0.1 {
                    put(if sector == 5 { amber } else { cyan }, 0.85);
                }
                // Rows of blocks beside it.
                let row = (y * 6.0).floor();
                let len = 0.2 + hash(row as i32, 3, 443) * 0.22;
                if x > 0.56 && x < 0.56 + len && (y * 6.0).fract() > 0.35 && (0.1..0.9).contains(&y)
                {
                    put(if row as i32 == 2 { green } else { cyan }, 0.7);
                }
            }
            4 => {
                // A sweep: rings and a bright spoke.
                let (dx, dy) = ((x - 0.5) * 2.0, y - 0.5);
                let r = (dx * dx + dy * dy).sqrt();
                for ring in [0.15, 0.3, 0.44] {
                    put(green, line(r - ring, 0.01) * 0.8);
                }
                let a = (dy.atan2(dx) - 0.6).rem_euclid(TAU) / TAU;
                if r < 0.44 {
                    put(green, (1.0 - a).powi(6) * 0.7);
                }
                put(amber, smooth(0.03, 0.015, ((dx + 0.2).powi(2) + (dy - 0.12).powi(2)).sqrt()));
            }
            5 => {
                // Levels: horizontal gauges.
                let row = (y * 5.0).floor();
                let fill = 0.2 + hash(row as i32, 5, 445) * 0.65;
                let inside = (y * 5.0).fract() > 0.3 && (y * 5.0).fract() < 0.75;
                if inside && (0.08..0.92).contains(&x) {
                    put([0.05, 0.16, 0.22], 1.0);
                    if x < 0.08 + fill * 0.84 {
                        put(if fill > 0.7 { amber } else { cyan }, 0.9);
                    }
                }
            }
            6 => {
                // A field of dots: a chart of stars with a course through it.
                let (gx, gy) = ((x * 20.0).floor() as i32, (y * 10.0).floor() as i32);
                let (dx, dy) = ((x * 20.0).fract() - 0.5, (y * 10.0).fract() - 0.5);
                if hash(gx, gy, 447) > 0.8 && dx * dx + dy * dy < 0.05 {
                    put(cyan, 0.9);
                }
                put(amber, line(y - (0.75 - x * 0.5 + (x * 6.0).sin() * 0.05), 0.02));
            }
            _ => {
                // A column of blocks: a list with one line picked out.
                let row = (y * 7.0).floor();
                let len = 0.3 + hash(row as i32, 7, 449) * 0.55;
                if (0.06..0.06 + len).contains(&x)
                    && (y * 7.0).fract() > 0.4
                    && (0.08..0.92).contains(&y)
                {
                    put(if row as i32 == 3 { amber } else { cyan }, 0.75);
                }
            }
        }
        // The glass darkens towards the frame.
        let edge = smooth(0.0, 0.05, x.min(1.0 - x)) * smooth(0.0, 0.1, y.min(1.0 - y));
        to8(c.map(|c| c * (0.25 + 0.75 * edge)))
    })
}

// --- Shapes --------------------------------------------------------------------

fn shade(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}

/// A point of a wall: `s` along it, `y` up, `out` into the room.
fn on_wall(w: &Wall, s: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * s + Vec3::Y * y + w.inward * out
}

/// Evenly spaced stations from `a` to `b`, at most `cell` apart.
fn steps(a: f32, b: f32, cell: f32) -> Vec<f32> {
    let n = ((b - a) / cell).ceil().max(1.0) as u32;
    (0..=n).map(|k| a + (b - a) * k as f32 / n as f32).collect()
}

/// A piece of wall over the stations `at` (metres along it), between the
/// heights `lo(s)` and `hi(s)`: in cells, so the baked light varies over it.
fn wall_strip(
    mb: &mut MeshBuilder,
    w: &Wall,
    at: &[f32],
    lo: &dyn Fn(f32) -> f32,
    hi: &dyn Fn(f32) -> f32,
    cell: f32,
    (color, uv): (Color, f32),
) {
    let tallest = at.iter().map(|&s| hi(s) - lo(s)).fold(0.0, f32::max);
    let rows = (tallest / cell).ceil().max(1.0) as u16;
    let first = mb.len() as u16;
    for &s in at {
        let (y0, y1) = (lo(s), hi(s));
        for j in 0..=rows {
            let y = y0 + (y1 - y0) * j as f32 / rows as f32;
            mb.push(on_wall(w, s, y, 0.0), vec2(s * uv, -y * uv), w.inward, color);
        }
    }
    let row = rows + 1;
    for i in 0..at.len() as u16 - 1 {
        for j in 0..rows {
            let a = first + i * row + j;
            mb.indices.extend_from_slice(&[a, a + row, a + row + 1, a, a + row + 1, a + 1]);
        }
    }
}

/// A surface swept from `path` along `dir` (from `t0` to `t1` metres), with
/// the normals given along the path.
fn sweep(
    mb: &mut MeshBuilder,
    path: &[(Vec3, Vec3)],
    dir: Vec3,
    (t0, t1, n): (f32, f32, u16),
    (color, uv): (Color, f32),
) {
    let first = mb.len() as u16;
    let mut run = 0.0;
    for (i, &(p, normal)) in path.iter().enumerate() {
        if i > 0 {
            run += p.distance(path[i - 1].0);
        }
        for j in 0..=n {
            let t = t0 + (t1 - t0) * j as f32 / n as f32;
            mb.push(p + dir * t, vec2(t * uv, run * uv), normal, color);
        }
    }
    let row = n + 1;
    for i in 0..path.len() as u16 - 1 {
        for j in 0..n {
            let a = first + i * row + j;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A flat band between two lines of points, facing `normal`.
fn ribbon(mb: &mut MeshBuilder, a: &[Vec3], b: &[Vec3], normal: Vec3, color: Color) {
    let first = mb.len() as u16;
    for k in 0..a.len() {
        mb.push(a[k], Vec2::ZERO, normal, color);
        mb.push(b[k], Vec2::ZERO, normal, color);
    }
    for k in 0..a.len() as u16 - 1 {
        let i = first + k * 2;
        mb.indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
    }
}

/// A bar of rectangular section from `a` to `b`: `wide` across `side`,
/// `thick` the other way.
fn bar(
    mb: &mut MeshBuilder,
    a: Vec3,
    b: Vec3,
    side: Vec3,
    (wide, thick): (f32, f32),
    color: Color,
) {
    let dir = (b - a).normalize_or_zero();
    let s = (side - dir * side.dot(dir)).normalize_or_zero() * wide / 2.0;
    let t = dir.cross(s).normalize_or_zero() * thick / 2.0;
    let corner = |p: Vec3, i: usize| p + [s + t, t - s, -s - t, s - t][i];
    for i in 0..4 {
        let j = (i + 1) % 4;
        mb.quad([corner(a, i), corner(b, i), corner(b, j), corner(a, j)], [Vec2::ZERO; 4], color);
    }
    mb.quad([corner(a, 3), corner(a, 2), corner(a, 1), corner(a, 0)], [Vec2::ZERO; 4], color);
    mb.quad([corner(b, 0), corner(b, 1), corner(b, 2), corner(b, 3)], [Vec2::ZERO; 4], color);
}

/// A box lying along a wall: `s` metres along it, `y` up, `out` from it
/// into the room, of size (along, up, out).
fn wall_box(
    mb: &mut MeshBuilder,
    w: &Wall,
    (s, y, out): (f32, f32, f32),
    size: Vec3,
    color: Color,
) {
    let size = w.along.abs() * size.x + Vec3::Y * size.y + w.inward.abs() * size.z;
    mb.cuboid(on_wall(w, s, y, out), size, 0.0, color, 1.0 / 1.2);
}

/// A rectangle on a wall showing one screen of the sheet (see [`screens`]),
/// or the whole of a texture when `screen` is none; `tilt` leans its top
/// back towards the wall.
fn panel(
    mb: &mut MeshBuilder,
    w: &Wall,
    (s, y, out): (f32, f32, f32),
    (wide, tall, tilt): (f32, f32, f32),
    screen: Option<u32>,
) {
    let c = on_wall(w, s, y, out);
    let r = w.along * wide / 2.0;
    let u = (Vec3::Y * tilt.cos() - w.inward * tilt.sin()) * tall / 2.0;
    let (u0, v0, du, dv) = match screen {
        Some(k) => ((k % 2) as f32 * 0.5, (k / 2) as f32 * 0.25, 0.5, 0.25),
        None => (0.0, 0.0, 1.0, 1.0),
    };
    let e = 0.004;
    mb.quad(
        [c - r - u, c + r - u, c + r + u, c - r + u],
        [
            vec2(u0 + e, v0 + dv - e),
            vec2(u0 + du - e, v0 + dv - e),
            vec2(u0 + du - e, v0 + e),
            vec2(u0 + e, v0 + e),
        ],
        WHITE,
    );
}

/// A ball of `r` round `c` whose poles lie along `axes.2`; `tone` gives each
/// point its colour from the way it faces. Its texture goes twice round it.
fn globe(
    mb: &mut MeshBuilder,
    c: Vec3,
    r: f32,
    axes: (Vec3, Vec3, Vec3),
    (around, down): (u16, u16),
    tone: &dyn Fn(Vec3) -> Color,
) {
    let first = mb.len() as u16;
    for j in 0..=down {
        let lat = -FRAC_PI_2 + PI * j as f32 / down as f32;
        for k in 0..=around {
            let lon = TAU * k as f32 / around as f32;
            let n = (axes.0 * lon.cos() + axes.1 * lon.sin()) * lat.cos() + axes.2 * lat.sin();
            let uv = vec2(k as f32 / around as f32 * 2.0, 1.0 - j as f32 / down as f32);
            mb.push(c + n * r, uv, n, tone(n));
        }
    }
    let row = around + 1;
    for j in 0..down {
        for k in 0..around {
            let a = first + j * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// How bright a point facing `n` is under the sun: day, a soft terminator,
/// a night that is not quite black.
fn sunlit(n: Vec3) -> f32 {
    0.035 + 0.965 * smooth(-0.12, 0.4, n.dot(SUN))
}

/// Everything outside the windows: the sky, the stars, the planet with its
/// ring and its lit limb, two moons and the station's solar wing.
fn space(kit: &mut Kit, quality: Quality, planet_tex: Option<usize>, sky_tex: Option<usize>) {
    let detailed = quality >= Quality::High;
    // The sky: a dome round the room, just within the cameras' far plane.
    const FAR: f32 = 31.0;
    let mut sky = MeshBuilder::default();
    let (around, down) = (32u16, 10u16);
    for j in 0..=down {
        let lat = -1.2 + 2.5 * j as f32 / down as f32;
        for k in 0..=around {
            let lon = TAU * k as f32 / around as f32;
            let n = vec3(lon.cos() * lat.cos(), lat.sin(), lon.sin() * lat.cos());
            let uv = vec2(k as f32 / around as f32 * 2.0, 1.0 - j as f32 / down as f32);
            sky.push(n * FAR, uv, -n, WHITE);
        }
    }
    for j in 0..down {
        for k in 0..around {
            let a = j * (around + 1) + k;
            sky.indices.extend_from_slice(&[
                a,
                a + 1,
                a + around + 2,
                a,
                a + around + 2,
                a + around + 1,
            ]);
        }
    }
    kit.add(sky, sky_tex, Surface::UNLIT, Layer::Blended);

    // Stars: small diamonds just inside the dome, thicker along the river
    // of gas, a few of them bright enough to flare.
    let mut stars = MeshBuilder::default();
    let count = match quality {
        Quality::Low => 320,
        Quality::Medium => 520,
        _ => 900,
    };
    for k in 0..count {
        let h = |j: i32| hash(k, j, 451);
        let lon = h(0) * TAU;
        let mut lat = (h(1) * 2.0 - 1.0) * 1.1;
        if h(2) > 0.45 {
            // Drawn towards the river of gas.
            lat = 0.12 + (lat - 0.12) * 0.35 + (lon * 2.0).sin() * 0.1;
        }
        let n = vec3(lon.cos() * lat.cos(), lat.sin(), lon.sin() * lat.cos());
        // Only the half of the sky the windows look on.
        if n.z > 0.35 && n.x < 0.5 {
            continue;
        }
        let p = n * (FAR - 0.6);
        let right = n.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(n);
        let bright = h(3).powi(3);
        let size = 0.04 + bright * 0.11;
        let hue = h(4);
        let color = if hue > 0.8 {
            Color::new(1.0, 0.86, 0.7, 1.0)
        } else if hue > 0.55 {
            Color::new(0.74, 0.85, 1.0, 1.0)
        } else {
            WHITE
        };
        let color = shade(color, 0.55 + bright * 0.45);
        stars.quad(
            [p - right * size, p - up * size, p + right * size, p + up * size],
            [Vec2::ZERO; 4],
            color,
        );
        if bright > 0.6 && detailed {
            let (l, t) = (size * 3.2, size * 0.16);
            let dim = shade(color, 0.6);
            stars.quad(
                [p - right * l, p - up * t, p + right * l, p + up * t],
                [Vec2::ZERO; 4],
                dim,
            );
            stars.quad(
                [p - right * t, p - up * l, p + right * t, p + up * l],
                [Vec2::ZERO; 4],
                dim,
            );
        }
    }
    kit.add(lively::twinkling(stars, 4), None, Surface::UNLIT, Layer::Blended);

    // The planet: its ring lies in the plane of its equator, tipped so that
    // one side of it climbs across the windows.
    let tip = 0.36f32;
    let major = vec3(tip.cos(), tip.sin(), 0.0);
    let minor = (vec3(tip.sin(), -tip.cos(), 0.0) * 0.24 + Vec3::Z * 0.97).normalize_or_zero();
    let pole = major.cross(minor).normalize_or_zero();
    let pole = if pole.y < 0.0 { -pole } else { pole };
    let mut ball = MeshBuilder::default();
    let grain = match quality {
        Quality::Low => (40, 20),
        Quality::Medium => (56, 28),
        _ => (80, 40),
    };
    let to_room = (-PLANET).normalize_or_zero();
    globe(&mut ball, PLANET, PLANET_R, (major, minor, pole), grain, &|n| {
        // Day and night, and the air glowing along the limb.
        let limb = (1.0 - n.dot(to_room).abs()).powi(3);
        let day = sunlit(n);
        let c = mix([day; 3], [day * 0.75 + 0.2, day * 0.9 + 0.25, day + 0.3], limb * 0.8);
        Color::new(c[0].min(1.0), c[1].min(1.0), c[2].min(1.0), 1.0)
    });
    if kit.alive {
        // (Its bands go round; its day and its night stay.)
        let turning = View { scroll: vec2(0.0012, 0.0), ..View::STILL };
        add_view(kit, ball, planet_tex, turning);
    } else {
        kit.add(ball, planet_tex, Surface::UNLIT, Layer::Blended);
    }

    // Three moons: a big grey one and a small icy one off the right-hand
    // port, a small one in the bay. Their craters are baked into their colours.
    let mut moons = MeshBuilder::default();
    for (c, r, seed, tone) in [
        (vec3(26.0, 2.5, -0.9), 2.3f32, 461u32, [0.78, 0.8, 0.86]),
        (vec3(11.5, 5.4, -24.0), 0.8, 463, [0.9, 0.82, 0.74]),
        (vec3(21.0, 0.9, -5.4), 1.1, 465, [0.72, 0.86, 0.92]),
    ] {
        let fine = if detailed { (36, 18) } else { (20, 10) };
        globe(&mut moons, c, r, (Vec3::X, Vec3::Z, Vec3::Y), fine, &|n| {
            let lon = n.z.atan2(n.x) / TAU + 0.5;
            let lat = n.y * 0.5 + 0.5;
            let seas = smooth(0.45, 0.62, fbm(lon * 8.0, lat * 8.0, 8, seed, 3));
            let pits = noise(lon * 24.0, lat * 24.0, 24, seed + 1);
            let k = sunlit(n) * (1.0 - seas * 0.4) * (0.82 + pits * 0.3);
            Color::new(tone[0] * k, tone[1] * k, tone[2] * k, 1.0)
        });
    }
    kit.add(moons, None, Surface::UNLIT, Layer::Blended);

    // The station's own solar wing, reaching away past the right of the bay:
    // a boom, blue panels in gold frames, a red light at its tip.
    let mut wing = MeshBuilder::default();
    let (root, tip) = (vec3(4.6, 3.1, -5.4), vec3(11.5, 4.3, -19.0));
    let along = (tip - root).normalize_or_zero();
    let across = along.cross(vec3(0.3, 1.0, 0.1)).normalize_or_zero();
    let face = across.cross(along);
    let lit = |n: Vec3| 0.25 + 0.75 * n.dot(SUN).abs();
    bar(&mut wing, root, tip, across, (0.14, 0.14), shade(rgb(190, 194, 204), lit(face)));
    let length = root.distance(tip);
    let panels = 7;
    for k in 0..panels {
        let t0 = (0.08 + k as f32 * 0.13) * length;
        let t1 = t0 + 0.115 * length;
        for side in [-1.0f32, 1.0] {
            let (near, far) = (across * side * 0.2, across * side * 1.75);
            let p = [
                root + along * t0 + near,
                root + along * t1 + near,
                root + along * t1 + far,
                root + along * t0 + far,
            ];
            let k = lit(face);
            wing.quad(p, [Vec2::ZERO; 4], Color::new(0.07 * k, 0.12 * k, 0.34 * k, 1.0));
            // The cells' grid and the frame, in gold.
            let gold = Color::new(0.85 * k, 0.66 * k, 0.3 * k, 1.0);
            for i in 0..4 {
                let (a, b) = (p[i] + face * 0.01, p[(i + 1) % 4] + face * 0.01);
                bar(&mut wing, a, b, face, (0.02, 0.035), gold);
            }
            if detailed {
                for j in 1..4 {
                    let f = j as f32 / 4.0;
                    let (a, b) =
                        (p[0].lerp(p[3], f) + face * 0.01, p[1].lerp(p[2], f) + face * 0.01);
                    bar(&mut wing, a, b, face, (0.02, 0.012), shade(gold, 0.6));
                }
            }
        }
    }
    disc_facing(
        &mut wing,
        tip + along * 0.1,
        (-tip).normalize_or_zero(),
        0.09,
        10,
        rgb(255, 70, 50),
    );

    // Off the right-hand port: another arm of the station, a round node
    // and a long module with lit ports reaching away from it.
    let (from, to) = (vec3(19.0, 1.3, 5.2), vec3(25.5, 2.8, 11.0));
    let axis = (to - from).normalize_or_zero();
    let side = axis.cross(Vec3::Y).normalize_or_zero();
    let up = side.cross(axis);
    let reach = from.distance(to);
    let sides: u16 = if detailed { 16 } else { 10 };
    // The module's skin, then a wider collar at each joint.
    let mut hoop = |t0: f32, t1: f32, r: f32, tone: f32| {
        let first = wing.len() as u16;
        for t in [t0, t1] {
            for k in 0..=sides {
                let a = TAU * k as f32 / sides as f32;
                let n = side * a.cos() + up * a.sin();
                let k = (0.1 + 0.9 * smooth(-0.2, 0.6, n.dot(SUN))) * tone;
                let color = Color::new(0.8 * k, 0.83 * k, 0.9 * k, 1.0);
                wing.push(from + axis * reach * t + n * r, Vec2::ZERO, n, color);
            }
        }
        for k in 0..sides {
            let a = first + k;
            let b = a + sides + 1;
            wing.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    };
    hoop(0.0, 1.0, 0.95, 1.0);
    for t in [0.3, 0.55, 0.8] {
        hoop(t, t + 0.035, 1.06, 0.72);
    }
    globe(&mut wing, from, 1.5, (Vec3::X, Vec3::Z, Vec3::Y), (sides * 2, sides), &|n| {
        let k = 0.1 + 0.9 * smooth(-0.2, 0.6, n.dot(SUN));
        Color::new(0.8 * k, 0.83 * k, 0.9 * k, 1.0)
    });
    // Its ports, warm with light, on the side the room sees.
    let seen = (-from).normalize_or_zero();
    let seen = (seen - axis * seen.dot(axis)).normalize_or_zero();
    for k in 0..14 {
        let t = 0.06 + k as f32 * 0.065;
        if (t * 4.0).fract() > 0.88 || (t * 4.0).fract() < 0.14 {
            continue;
        }
        for tilt in [-0.45f32, 0.25] {
            let n = (seen + axis.cross(seen) * tilt).normalize_or_zero();
            let p = from + axis * reach * t + n * 0.97;
            disc_facing(&mut wing, p, n, 0.11, 8, rgb(255, 214, 150));
        }
    }
    kit.add(wing, None, Surface::UNLIT, Layer::Blended);

    // The ring: bands of ice and dust with dark gaps between them, lit
    // by the sun, dark where the planet's shadow falls across it.
    let mut ring = MeshBuilder::default();
    const BANDS: [(f32, f32, f32); 14] = [
        (0.0, 0.0, 0.8),
        (0.03, 0.42, 0.8),
        (0.2, 0.62, 0.9),
        (0.34, 0.8, 1.0),
        (0.36, 0.08, 0.6),
        (0.42, 0.08, 0.6),
        (0.44, 0.86, 1.0),
        (0.6, 0.7, 0.92),
        (0.72, 0.82, 1.0),
        (0.74, 0.1, 0.6),
        (0.77, 0.1, 0.6),
        (0.79, 0.6, 0.9),
        (0.95, 0.3, 0.8),
        (1.0, 0.0, 0.8),
    ];
    let around = if detailed { 144u16 } else { 80 };
    let (inner, outer) = (PLANET_R * 1.22, PLANET_R * 1.7);
    for &(t, alpha, tone) in &BANDS {
        let r = inner + (outer - inner) * t;
        for k in 0..=around {
            let a = TAU * k as f32 / around as f32;
            let d = major * a.cos() + minor * a.sin();
            // In the planet's shadow: behind it as the sun sees it, and
            // within its radius of the line to the sun.
            let off = d * r;
            let behind = -off.dot(SUN);
            let from_axis = (off + SUN * behind).length();
            let shadow = if behind > 0.0 {
                smooth(PLANET_R * 0.96, PLANET_R * 1.04, from_axis)
            } else {
                1.0
            };
            let k = tone * (0.12 + 0.88 * shadow);
            ring.push(
                PLANET + off,
                Vec2::ZERO,
                pole,
                Color::new(0.95 * k, 0.86 * k, 0.72 * k, alpha),
            );
        }
    }
    let row = around + 1;
    for j in 0..BANDS.len() as u16 - 1 {
        for k in 0..around {
            let a = j * row + k;
            ring.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
    // The air along the lit limb: a thin bright edge round the planet as
    // the room sees it.
    let right = to_room.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(to_room);
    let first = ring.len() as u16;
    let n = 96u16;
    for k in 0..=n {
        let a = TAU * k as f32 / n as f32;
        let d = right * a.cos() + up * a.sin();
        let glow = smooth(-0.3, 0.5, d.dot(SUN)) * 0.85;
        for (r, alpha) in [(0.992, glow), (1.012, glow * 0.5), (1.05, 0.0)] {
            ring.push(
                PLANET + d * PLANET_R * r + to_room * 0.6,
                Vec2::ZERO,
                to_room,
                Color::new(0.62, 0.86, 1.0, alpha),
            );
        }
    }
    for k in 0..n {
        for j in 0..2 {
            let a = first + k * 3 + j;
            ring.indices.extend_from_slice(&[a, a + 3, a + 4, a, a + 4, a + 1]);
        }
    }
    kit.add(ring, None, Surface::UNLIT, Layer::Blended);
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((hull_px, deck_px), (planet_px, sky_px)) =
        both(|| both(hull, deck), || both(planet, nebula));
    let hull_tex = Some(kit.texture(hull_px, true));
    let deck_tex = Some(kit.texture(deck_px, true));
    let planet_tex = Some(kit.texture(planet_px, true));
    let sky_tex = Some(kit.texture(sky_px, true));
    let screens_tex = Some(kit.texture(screens(), false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    let cell = cell(quality);
    let segs: u32 = match quality {
        Quality::Low => 12,
        Quality::Medium => 16,
        Quality::High => 24,
        Quality::Ultra => 32,
    };
    // Where the ring frames cross the room: the bay's mullions carry on
    // over the ceiling and down the front wall.
    let panes = 5;
    let pane = (BAY.1 - BAY.0) / panes as f32;
    let frames: Vec<f32> = (1..panes).map(|k| -HX + BAY.0 + k as f32 * pane).collect();

    // The lights: the lamp over the table, the strips in the coves all
    // round, the planet's warm light through the bay and the moon's through
    // the port, the grow lights, the consoles, the airlock's lamps.
    let strip = vec3(0.62, 0.9, 1.0);
    let mut lights = table_lights(vec3(0.94, 0.97, 1.0), table);
    for w in &walls {
        let n = (w.length / 2.6).round() as i32;
        for k in 0..n {
            let s = w.length * (k as f32 + 0.5) / n as f32;
            lights.push(light(on_wall(w, s, COVE - 0.05, 0.32), strip, 0.34, false));
        }
    }
    for x in [-3.2f32, 0.0, 3.2] {
        lights.push(light(vec3(x, 1.5, -HZ - 1.1), vec3(1.0, 0.72, 0.44), 0.85, false));
    }
    lights.push(light(vec3(HX + 0.9, PORT.0, 0.0), vec3(0.62, 0.72, 1.0), 0.8, false));
    let racks = [-2.75f32, 2.75];
    for z in racks {
        lights.push(light(vec3(HX - 0.7, 1.5, z), vec3(0.95, 0.4, 0.9), 0.5, false));
    }
    lights.push(light(vec3(0.0, 1.35, HZ - 0.9), vec3(0.35, 0.85, 1.0), 0.55, false));
    lights.push(light(vec3(-HX + 0.5, 2.5, 0.0), vec3(0.4, 1.0, 0.6), 0.3, false));
    for (x, z) in [(-3.9f32, -1.7f32), (-3.9, 1.7), (3.9, -1.7), (3.9, 1.7)] {
        lights.push(light(vec3(x, HEIGHT - 0.08, z), vec3(0.9, 0.96, 1.0), 0.45, true));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.17, 0.19, 0.23), table, 2.9);
    // The consoles and the racks cast shadows.
    lit.occlude_box(vec3(0.0, 0.5, HZ - 0.35), vec3(3.8, 1.0, 0.7));
    for z in racks {
        lit.occlude_box(vec3(HX - 0.25, 1.1, z), vec3(0.5, 2.2, 1.1));
    }

    // The deck, polished and dark, and the guide lines let into it.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 2.0,
    );
    lit.floor(kit, floor, deck_tex, 0.34, (1.1, 110.0, 0.55));

    let mut glow = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    let cyan = rgb(120, 236, 255);
    let line = |glow: &mut MeshBuilder, a: Vec3, b: Vec3, wide: f32, color: Color| {
        let d = (b - a).normalize_or_zero();
        let side = vec3(-d.z, 0.0, d.x) * wide / 2.0;
        glow.quad([a - side, b - side, b + side, a + side], [Vec2::ZERO; 4], color);
    };
    {
        // A lane round the table with cut corners, and paths from it to the
        // airlock, the consoles and the bay.
        let (lx, lz, cut, y) = (table.x + 1.55, table.y + 1.5, 0.5, 0.008);
        let lane = [
            vec3(-lx + cut, y, -lz),
            vec3(lx - cut, y, -lz),
            vec3(lx, y, -lz + cut),
            vec3(lx, y, lz - cut),
            vec3(lx - cut, y, lz),
            vec3(-lx + cut, y, lz),
            vec3(-lx, y, lz - cut),
            vec3(-lx, y, -lz + cut),
        ];
        for k in 0..lane.len() {
            line(&mut glow, lane[k], lane[(k + 1) % lane.len()], 0.035, cyan);
        }
        if medium {
            // Dashes to the airlock and to the port, chevrons pointing along.
            let dashes = |glow: &mut MeshBuilder, from: f32, to: f32, color: Color| {
                let n = ((to - from).abs() / 0.36) as i32;
                let dir = (to - from).signum();
                for k in 0..n {
                    let x = from + dir * (0.12 + k as f32 * 0.36);
                    line(glow, vec3(x, y, 0.0), vec3(x + dir * 0.2, y, 0.0), 0.05, color);
                }
            };
            dashes(&mut glow, -lx, -HX + 0.55, rgb(255, 196, 70));
            dashes(&mut glow, lx, HX - 0.3, cyan);
            for z in [-lz, lz] {
                let to = if z < 0.0 { -HZ + 0.4 } else { HZ - 1.0 };
                for x in [-1.2f32, 1.2] {
                    line(&mut glow, vec3(x, y, z), vec3(x, y, to), 0.03, shade(cyan, 0.75));
                }
            }
        }
    }

    // The ceiling inside the coves, and the coves themselves.
    let mut panels = MeshBuilder::default();
    let mut frame = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let white = rgb(236, 238, 242);
    let grey = rgb(150, 156, 166);
    let look = (white, 1.0 / 1.2);
    {
        let (cx, cz) = (HX - COVE_IN, HZ - COVE_IN);
        panels.grid(
            vec3(-cx, HEIGHT, -cz),
            vec3(2.0 * cx, 0.0, 0.0),
            vec3(0.0, 0.0, 2.0 * cz),
            (2.0 * cx / cell) as u32,
            (2.0 * cz / cell) as u32,
            rgb(214, 218, 226),
            1.0 / 1.2,
        );
        for w in &walls {
            let a = [on_wall(w, 0.0, COVE, 0.0), on_wall(w, w.length, COVE, 0.0)];
            let b = [
                on_wall(w, COVE_IN, HEIGHT, COVE_IN),
                on_wall(w, w.length - COVE_IN, HEIGHT, COVE_IN),
            ];
            let n = (w.inward - Vec3::Y).normalize_or_zero();
            let steps = (w.length / cell).ceil() as u32;
            let first = panels.len() as u16;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                panels.push(
                    a[0].lerp(a[1], t),
                    vec2(t * w.length / 1.2, 0.0),
                    n,
                    rgb(196, 202, 212),
                );
                panels.push(
                    b[0].lerp(b[1], t),
                    vec2(t * w.length / 1.2, 0.35),
                    n,
                    rgb(196, 202, 212),
                );
            }
            for k in 0..steps as u16 {
                let i = first + k * 2;
                panels.indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
            }
            // The strip of light under the cove, and one along the deck.
            wall_box(
                &mut glow,
                w,
                (w.length / 2.0, COVE - 0.035, 0.02),
                vec3(w.length - 0.1, 0.03, 0.04),
                rgb(190, 244, 255),
            );
            wall_box(
                &mut frame,
                w,
                (w.length / 2.0, COVE - 0.075, 0.03),
                vec3(w.length, 0.05, 0.06),
                grey,
            );
        }
    }

    // The back wall: the bay. Hull below the sill, above the head and at
    // both ends; the windows lean out to a knee and back.
    let flat = |y: f32| move |_: f32| y;
    {
        let w = &walls[0];
        wall_strip(
            &mut panels,
            w,
            &steps(0.0, w.length, cell),
            &flat(0.0),
            &flat(SILL),
            cell,
            look,
        );
        wall_strip(
            &mut panels,
            w,
            &steps(0.0, w.length, cell),
            &flat(HEAD),
            &flat(COVE),
            cell,
            look,
        );
        for (a, b) in [(0.0, BAY.0), (BAY.1, w.length)] {
            wall_strip(&mut panels, w, &steps(a, b, cell), &flat(SILL), &flat(HEAD), cell, look);
        }
        let at = |s: f32, k: usize| {
            let (out, y) = [(0.0, SILL), KNEE, (0.0, HEAD)][k];
            on_wall(w, s, y, -out)
        };
        // The cheeks at the two ends of the bay, and its outer frame.
        for (s, n) in [(BAY.0, w.along), (BAY.1, -w.along)] {
            let i = [0, 1, 2].map(|k| frame.push(at(s, k), Vec2::ZERO, n, grey));
            frame.indices.extend_from_slice(&i);
        }
        let mullion = rgb(206, 210, 218);
        for k in 0..=panes {
            let s = BAY.0 + k as f32 * pane;
            let wide = if k == 0 || k == panes { 0.1 } else { 0.16 };
            bar(&mut frame, at(s, 0), at(s, 1), w.along, (wide, 0.16), mullion);
            bar(&mut frame, at(s, 1), at(s, 2), w.along, (wide, 0.16), mullion);
        }
        for k in 0..3 {
            let thick = if k == 1 { 0.1 } else { 0.14 };
            bar(&mut frame, at(BAY.0, k), at(BAY.1, k), Vec3::Y, (thick, thick), mullion);
        }
        // The sill: a deep ledge with a handrail before it, vents under it.
        let mid = w.length / 2.0;
        let wide = BAY.1 - BAY.0;
        wall_box(&mut frame, w, (mid, SILL - 0.04, 0.1), vec3(wide + 0.3, 0.08, 0.34), white);
        wall_box(
            &mut glow,
            w,
            (mid, SILL - 0.095, 0.2),
            vec3(wide, 0.02, 0.03),
            rgb(150, 236, 255),
        );
        let rail = rgb(214, 218, 226);
        tube(
            &mut frame,
            on_wall(w, BAY.0 + 0.2, 0.98, 0.34),
            on_wall(w, BAY.1 - 0.2, 0.98, 0.34),
            0.022,
            10,
            rail,
        );
        for k in 0..=panes {
            let s = BAY.0 + 0.2 + (wide - 0.4) * k as f32 / panes as f32;
            tube(
                &mut frame,
                on_wall(w, s, 0.98, 0.34),
                on_wall(w, s, SILL - 0.02, 0.2),
                0.014,
                8,
                rail,
            );
        }
        if medium {
            for k in 0..panes {
                let s = BAY.0 + (k as f32 + 0.5) * pane;
                wall_box(&mut dark, w, (s, 0.3, 0.012), vec3(0.9, 0.2, 0.02), rgb(40, 44, 52));
                for j in 0..4 {
                    wall_box(
                        &mut frame,
                        w,
                        (s, 0.225 + j as f32 * 0.05, 0.03),
                        vec3(0.9, 0.014, 0.03),
                        grey,
                    );
                }
            }
        }
        // The glass: a faint sheen over the view.
        let mut glass = MeshBuilder::default();
        let sheen = Color::new(0.62, 0.82, 1.0, 0.06);
        for k in 0..panes {
            let (a, b) = (BAY.0 + k as f32 * pane, BAY.0 + (k + 1) as f32 * pane);
            glass.quad([at(a, 0), at(b, 0), at(b, 1), at(a, 1)], [Vec2::ZERO; 4], sheen);
            glass.quad([at(a, 1), at(b, 1), at(b, 2), at(a, 2)], [Vec2::ZERO; 4], sheen);
        }
        space(kit, quality, planet_tex, sky_tex);
        kit.add(glass, None, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Blended);
    }

    // The right wall: the round port on a moon, hydroponic racks either side.
    let mut leaves = MeshBuilder::default();
    let mut clear = MeshBuilder::default();
    {
        let w = &walls[3];
        let (c, cy, r) = (w.length / 2.0, PORT.0, PORT.1);
        let round = if detailed { 20 } else { 12 };
        let stations: Vec<f32> =
            (0..=round).map(|k| c - r * (PI * k as f32 / round as f32).cos()).collect();
        let half = |s: f32| (r * r - (s - c).powi(2)).max(0.0).sqrt();
        wall_strip(&mut panels, w, &steps(0.0, c - r, cell), &flat(0.0), &flat(COVE), cell, look);
        wall_strip(
            &mut panels,
            w,
            &steps(c + r, w.length, cell),
            &flat(0.0),
            &flat(COVE),
            cell,
            look,
        );
        wall_strip(&mut panels, w, &stations, &|s| cy + half(s), &flat(COVE), cell, look);
        wall_strip(&mut panels, w, &stations, &flat(0.0), &|s| cy - half(s), cell, look);
        // The port's throat through the hull, its bolted rim, its glass.
        let circle = |radius: f32, out: f32| -> Vec<(Vec3, Vec3)> {
            (0..=2 * round)
                .map(|k| {
                    let a = PI * k as f32 / round as f32;
                    let d = w.along * a.cos() + Vec3::Y * a.sin();
                    (on_wall(w, c, cy, out) + d * radius, d)
                })
                .collect()
        };
        let inward: Vec<(Vec3, Vec3)> = circle(r, 0.0).iter().map(|&(p, d)| (p, -d)).collect();
        sweep(&mut frame, &inward, -w.inward, (0.0, 0.4, 2), (grey, 1.0));
        let pts = |radius: f32, out: f32| -> Vec<Vec3> {
            circle(radius, out).iter().map(|p| p.0).collect()
        };
        ribbon(&mut frame, &pts(r - 0.03, 0.05), &pts(r + 0.16, 0.05), w.inward, white);
        sweep(&mut frame, &circle(r + 0.16, 0.05), -w.inward, (0.0, 0.05, 1), (grey, 1.0));
        sweep(
            &mut frame,
            &inward.iter().map(|&(p, n)| (p + n * 0.03 + w.inward * 0.05, n)).collect::<Vec<_>>(),
            -w.inward,
            (0.0, 0.05, 1),
            (grey, 1.0),
        );
        ribbon(&mut frame, &pts(r - 0.1, -0.4), &pts(r, -0.4), w.inward, rgb(60, 66, 78));
        if medium {
            for k in 0..16 {
                let a = TAU * (k as f32 + 0.5) / 16.0;
                let p =
                    on_wall(w, c, cy, 0.064) + (w.along * a.cos() + Vec3::Y * a.sin()) * (r + 0.09);
                disc_facing(&mut frame, p, w.inward, 0.022, 8, grey);
            }
        }
        disc_facing(
            &mut clear,
            on_wall(w, c, cy, -0.38),
            w.inward,
            r,
            2 * round,
            Color::new(0.62, 0.82, 1.0, 0.07),
        );
        // A handrail under the port.
        let rail = rgb(214, 218, 226);
        tube(
            &mut frame,
            on_wall(w, c - 0.9, 0.5, 0.1),
            on_wall(w, c + 0.9, 0.5, 0.1),
            0.02,
            10,
            rail,
        );
        for s in [c - 0.9, c + 0.9] {
            tube(&mut frame, on_wall(w, s, 0.5, 0.1), on_wall(w, s, 0.5, 0.0), 0.014, 8, rail);
        }

        // The racks: a cabinet, three trays of leaves under violet lamps
        // behind a glass front, a tank of water with a gauge.
        for z in racks {
            let s = z + HZ;
            let (wide, deep) = (1.1, 0.46);
            wall_box(&mut frame, w, (s, 0.3, deep / 2.0), vec3(wide, 0.6, deep), white);
            wall_box(
                &mut dark,
                w,
                (s, 0.04, deep / 2.0 + 0.01),
                vec3(wide - 0.06, 0.08, deep),
                rgb(40, 44, 52),
            );
            wall_box(&mut frame, w, (s, 2.3, deep / 2.0), vec3(wide, 0.2, deep), white);
            wall_box(&mut dark, w, (s, 1.4, 0.01), vec3(wide, 1.6, 0.02), rgb(34, 30, 44));
            for sx in [-1.0f32, 1.0] {
                wall_box(
                    &mut frame,
                    w,
                    (s + sx * (wide / 2.0 - 0.025), 1.4, deep / 2.0),
                    vec3(0.05, 1.6, deep),
                    white,
                );
            }
            for tier in 0..3 {
                let y = 0.66 + tier as f32 * 0.53;
                wall_box(
                    &mut dark,
                    w,
                    (s, y, deep / 2.0 - 0.02),
                    vec3(wide - 0.1, 0.09, deep - 0.1),
                    rgb(52, 56, 66),
                );
                wall_box(
                    &mut glow,
                    w,
                    (s, y + 0.46, deep / 2.0 - 0.02),
                    vec3(wide - 0.2, 0.02, 0.07),
                    rgb(255, 130, 240),
                );
                // Tufts of leaves in the tray.
                let tufts = if medium { 5 } else { 3 };
                for k in 0..tufts {
                    let base = on_wall(
                        w,
                        s + (k as f32 - (tufts - 1) as f32 / 2.0) * (wide - 0.3) / tufts as f32,
                        y + 0.045,
                        deep / 2.0 - 0.02,
                    );
                    let blades = if detailed { 7 } else { 5 };
                    for b in 0..blades {
                        let a = b as f32 / blades as f32 * TAU + k as f32 * 1.7 + tier as f32;
                        let d = vec3(a.cos(), 0.0, a.sin());
                        let side = vec3(-d.z, 0.0, d.x) * 0.035;
                        let h = 0.16 + hash(k * 7 + b, tier, 471) * 0.14;
                        let (mid, tip) =
                            (base + d * 0.05 + Vec3::Y * h * 0.6, base + d * 0.13 + Vec3::Y * h);
                        let green = [rgb(110, 220, 90), rgb(150, 240, 110), rgb(80, 190, 90)]
                            [((k + b) % 3) as usize];
                        leaves.quad(
                            [base - side * 0.4, base + side * 0.4, mid + side, mid - side],
                            [Vec2::ZERO; 4],
                            green,
                        );
                        leaves.quad(
                            [mid - side, mid + side, tip + side * 0.15, tip - side * 0.15],
                            [Vec2::ZERO; 4],
                            green,
                        );
                    }
                }
            }
            let front = on_wall(w, s, 1.4, deep - 0.01);
            let (r, u) = (w.along * (wide / 2.0 - 0.05), Vec3::Y * 0.8);
            clear.quad(
                [front - r - u, front + r - u, front + r + u, front - r + u],
                [Vec2::ZERO; 4],
                Color::new(0.8, 0.7, 1.0, 0.1),
            );
            // Lamps on the cabinet: a row of small lights.
            for k in 0..4 {
                let c =
                    [rgb(90, 255, 150), rgb(90, 255, 150), rgb(255, 190, 70), rgb(120, 236, 255)]
                        [k];
                wall_box(
                    &mut glow,
                    w,
                    (s - 0.36 + k as f32 * 0.08, 0.5, deep),
                    vec3(0.04, 0.02, 0.03),
                    c,
                );
            }
            halos.push((on_wall(w, s, 1.5, deep / 2.0), 0.75, Color::new(0.95, 0.4, 0.95, 0.2)));
        }
    }

    // The left wall: the airlock. A heavy door in a deep frame behind
    // warning stripes, a wheel to dog it shut, a small dark port, lamps over
    // it and a status panel beside it; lockers and pipes either side.
    let mut stripes = MeshBuilder::default();
    {
        let w = &walls[2];
        let c = w.length / 2.0;
        let (hw, spring, rise, depth) = (0.78, 1.72, 0.46, 0.26);
        let round = if detailed { 16 } else { 10 };
        let arch: Vec<(f32, f32, Vec2)> = (0..=round)
            .map(|k| {
                let a = PI * k as f32 / round as f32;
                (
                    c - hw * a.cos(),
                    spring + rise * a.sin(),
                    vec2(-a.cos() / hw, a.sin() / rise).normalize_or_zero(),
                )
            })
            .collect();
        let top = |s: f32| spring + rise * (1.0 - ((s - c) / hw).clamp(-1.0, 1.0).powi(2)).sqrt();
        let stations: Vec<f32> = arch.iter().map(|p| p.0).collect();
        wall_strip(&mut panels, w, &steps(0.0, c - hw, cell), &flat(0.0), &flat(COVE), cell, look);
        wall_strip(
            &mut panels,
            w,
            &steps(c + hw, w.length, cell),
            &flat(0.0),
            &flat(COVE),
            cell,
            look,
        );
        wall_strip(&mut panels, w, &stations, &top, &flat(COVE), cell, look);
        // The frame's throat and the door at the back of it.
        let mut path = vec![(on_wall(w, c - hw, 0.0, 0.0), w.along)];
        path.extend(
            arch.iter().map(|&(s, y, n)| (on_wall(w, s, y, 0.0), -(w.along * n.x + Vec3::Y * n.y))),
        );
        path.push((on_wall(w, c + hw, 0.0, 0.0), -w.along));
        sweep(&mut frame, &path, -w.inward, (0.0, depth, 1), (grey, 1.0));
        let door = rgb(196, 202, 212);
        let first = frame.len();
        wall_strip(&mut frame, w, &stations, &flat(0.0), &top, cell, (door, 1.0));
        for v in &mut frame.vertices[first..] {
            v.position -= w.inward * depth;
        }
        let face = -depth + 0.012;
        // Raised plates on the door, the seam between its leaves, the sill.
        wall_box(&mut frame, w, (c - 0.36, 0.62, face), vec3(0.5, 0.86, 0.07), shade(door, 0.92));
        wall_box(&mut frame, w, (c + 0.36, 0.62, face), vec3(0.5, 0.86, 0.07), shade(door, 0.92));
        wall_box(&mut dark, w, (c, 1.05, face), vec3(0.022, 2.1, 0.05), rgb(40, 44, 52));
        wall_box(&mut frame, w, (c, 0.03, -depth / 2.0), vec3(2.0 * hw, 0.06, depth), grey);
        // The dark port in the door and the wheel under it.
        let eye = on_wall(w, c, 1.72, face + 0.022);
        disc_facing(&mut dark, eye, w.inward, 0.17, segs, rgb(14, 22, 40));
        let ring: Vec<Vec3> = (0..=segs)
            .map(|k| {
                let a = TAU * k as f32 / segs as f32;
                eye + (w.along * a.cos() + Vec3::Y * a.sin()) * 0.19
            })
            .collect();
        for p in ring.windows(2) {
            tube(&mut frame, p[0], p[1], 0.022, 6, white);
        }
        let hub = on_wall(w, c, 1.22, face + 0.1);
        let wheel: Vec<Vec3> = (0..=segs)
            .map(|k| {
                let a = TAU * k as f32 / segs as f32;
                hub + (w.along * a.cos() + Vec3::Y * a.sin()) * 0.2
            })
            .collect();
        let red = rgb(214, 60, 44);
        for p in wheel.windows(2) {
            tube(&mut stripes, p[0], p[1], 0.018, 8, red);
        }
        for k in 0..3 {
            let a = TAU * k as f32 / 3.0 + 0.5;
            let d = w.along * a.cos() + Vec3::Y * a.sin();
            tube(&mut stripes, hub, hub + d * 0.2, 0.012, 6, red);
        }
        tube(&mut frame, hub, hub - w.inward * 0.09, 0.03, 10, grey);
        // Warning stripes round the frame: yellow and black, slanted.
        let (inner_w, outer_w) = (0.0, 0.17);
        let mut edge: Vec<(Vec3, Vec3)> = Vec::new();
        let legs = 9;
        for k in 0..legs {
            let y = spring * k as f32 / legs as f32;
            edge.push((
                on_wall(w, c - hw - inner_w, y, 0.016),
                on_wall(w, c - hw - outer_w, y, 0.016),
            ));
        }
        for &(s, y, n) in &arch {
            let out = w.along * n.x + Vec3::Y * n.y;
            let p = on_wall(w, s, y, 0.016);
            edge.push((p + out * inner_w, p + out * outer_w));
        }
        for k in (0..legs).rev() {
            let y = spring * k as f32 / legs as f32;
            edge.push((
                on_wall(w, c + hw + inner_w, y, 0.016),
                on_wall(w, c + hw + outer_w, y, 0.016),
            ));
        }
        for (k, e) in edge.windows(2).enumerate() {
            let color = if k % 2 == 0 { rgb(244, 196, 40) } else { rgb(26, 26, 30) };
            // Each stripe leans: its outer edge runs a little ahead.
            let lean = (e[1].1 - e[0].1) * 0.5;
            let p = [e[0].0, e[1].0, e[1].1 + lean, e[0].1 + lean];
            let i = p.map(|p| stripes.push(p, Vec2::ZERO, w.inward, color));
            stripes.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        // A threshold plate in the deck before the door, striped too.
        for k in 0..8 {
            let s0 = c - hw + 2.0 * hw * k as f32 / 8.0;
            let color = if k % 2 == 0 { rgb(244, 196, 40) } else { rgb(26, 26, 30) };
            let p = [
                on_wall(w, s0, 0.012, 0.02),
                on_wall(w, s0 + 2.0 * hw / 8.0, 0.012, 0.02),
                on_wall(w, s0 + 2.0 * hw / 8.0 + 0.1, 0.012, 0.3),
                on_wall(w, s0 + 0.1, 0.012, 0.3),
            ];
            let i = p.map(|p| stripes.push(p, Vec2::ZERO, Vec3::Y, color));
            stripes.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
        // The lamps over the door: a green bar (sealed) between two beacons.
        let over = spring + rise + 0.2;
        wall_box(&mut frame, w, (c, over, 0.03), vec3(1.2, 0.16, 0.06), grey);
        wall_box(&mut glow, w, (c, over, 0.06), vec3(0.7, 0.07, 0.03), rgb(110, 255, 160));
        halos.push((on_wall(w, c, over, 0.1), 0.5, Color::new(0.4, 1.0, 0.6, 0.22)));
        for sx in [-1.0f32, 1.0] {
            let p = on_wall(w, c + sx * 0.48, over, 0.075);
            disc_facing(&mut glow, p, w.inward, 0.04, 12, rgb(255, 170, 60));
        }
        // The status panel: a screen, keys, a lever behind a guard.
        let ps = c + hw + 0.55;
        wall_box(&mut frame, w, (ps, 1.35, 0.05), vec3(0.42, 0.62, 0.1), grey);
        let mut screen = MeshBuilder::default();
        panel(&mut screen, w, (ps, 1.48, 0.124), (0.34, 0.17, 0.0), Some(5));
        add_glow(kit, lively::lit_by(screen, lively::Light::Screen(6)), screens_tex);
        for k in 0..9 {
            let color = if k == 4 { rgb(255, 190, 70) } else { rgb(120, 236, 255) };
            let (dx, dy) = ((k % 3) as f32 * 0.07 - 0.07, (k / 3) as f32 * 0.06);
            wall_box(&mut glow, w, (ps + dx, 1.14 + dy, 0.105), vec3(0.045, 0.035, 0.04), color);
        }
        halos.push((on_wall(w, ps, 1.4, 0.16), 0.3, Color::new(0.4, 0.9, 1.0, 0.2)));
        // Lockers towards the bay, with small windows and handles.
        {
            for k in 0..3 {
                let s = c + hw + 1.35 + k as f32 * 0.6;
                wall_box(&mut frame, w, (s, 1.05, 0.2), vec3(0.56, 2.1, 0.4), white);
                wall_box(&mut dark, w, (s, 1.62, 0.4), vec3(0.3, 0.2, 0.03), rgb(26, 34, 52));
                wall_box(&mut frame, w, (s + 0.2, 1.1, 0.41), vec3(0.03, 0.22, 0.03), grey);
                wall_box(
                    &mut glow,
                    w,
                    (s - 0.19, 1.88, 0.4),
                    vec3(0.05, 0.02, 0.03),
                    rgb(90, 255, 150),
                );
                wall_box(&mut dark, w, (s, 0.4, 0.4), vec3(0.4, 0.012, 0.03), rgb(40, 44, 52));
                wall_box(&mut dark, w, (s, 0.34, 0.4), vec3(0.4, 0.012, 0.03), rgb(40, 44, 52));
            }
        }
        if medium {
            // Towards the consoles: pipes up the wall, a hatch with a
            // handle, an oxygen bottle in clips.
            for (k, color) in
                [rgb(226, 150, 50), rgb(200, 204, 212), rgb(70, 150, 214)].into_iter().enumerate()
            {
                let s = c - hw - 1.6 - k as f32 * 0.14;
                tube(
                    &mut frame,
                    on_wall(w, s, 0.0, 0.07),
                    on_wall(w, s, COVE - 0.1, 0.07),
                    0.035,
                    10,
                    color,
                );
                for y in [0.5f32, 1.5, 2.5] {
                    wall_box(
                        &mut frame,
                        w,
                        (s, y + k as f32 * 0.03, 0.06),
                        vec3(0.1, 0.05, 0.12),
                        grey,
                    );
                }
            }
            let hatch = c - hw - 0.75;
            wall_box(
                &mut frame,
                w,
                (hatch, 0.62, 0.035),
                vec3(0.74, 0.74, 0.07),
                shade(white, 0.94),
            );
            wall_box(&mut frame, w, (hatch, 0.62, 0.085), vec3(0.3, 0.035, 0.04), grey);
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                disc_facing(
                    &mut frame,
                    on_wall(w, hatch + dx * 0.32, 0.62 + dy * 0.32, 0.086),
                    w.inward,
                    0.02,
                    8,
                    grey,
                );
            }
            let bottle = on_wall(w, c - hw - 2.45, 0.12, 0.16);
            frame.lathe(
                bottle,
                &[(0.0, 0.07), (0.02, 0.1), (0.62, 0.1), (0.7, 0.05), (0.74, 0.03), (0.8, 0.03)],
                segs.min(20),
                rgb(236, 238, 242),
            );
            wall_box(
                &mut stripes,
                w,
                (c - hw - 2.45, 0.56, 0.16),
                vec3(0.21, 0.07, 0.21),
                rgb(70, 150, 214),
            );
            wall_box(&mut frame, w, (c - hw - 2.45, 0.3, 0.1), vec3(0.24, 0.03, 0.2), grey);
        }
    }

    // The front wall: the consoles. A long desk with sloping screens, a big
    // display over it showing the orbit, racks of equipment either side.
    let mut screen = MeshBuilder::default();
    {
        let w = &walls[1];
        wall_strip(
            &mut panels,
            w,
            &steps(0.0, w.length, cell),
            &flat(0.0),
            &flat(COVE),
            cell,
            look,
        );
        let c = w.length / 2.0;
        let wide = 3.8;
        // The desk: a plinth, a body, a sloping top with a lip.
        wall_box(&mut dark, w, (c, 0.05, 0.3), vec3(wide - 0.1, 0.1, 0.5), rgb(40, 44, 52));
        wall_box(&mut frame, w, (c, 0.44, 0.3), vec3(wide, 0.68, 0.6), white);
        let slope = 0.5f32;
        let (y0, out0) = (0.8, 0.62);
        let top = |t: f32, lift: f32| {
            (
                y0 + t * 0.5 * slope.sin() + lift * slope.cos(),
                out0 - t * 0.5 * slope.cos() + lift * slope.sin(),
            )
        };
        let p = |s: f32, t: f32, lift: f32| {
            let (y, out) = top(t, lift);
            on_wall(w, s, y, out)
        };
        let (a, b) = (c - wide / 2.0, c + wide / 2.0);
        frame.quad(
            [p(a, 0.0, 0.0), p(b, 0.0, 0.0), p(b, 1.0, 0.0), p(a, 1.0, 0.0)],
            [Vec2::ZERO; 4],
            rgb(60, 66, 78),
        );
        frame.quad(
            [p(a, 0.0, 0.0), p(b, 0.0, 0.0), on_wall(w, b, 0.78, out0), on_wall(w, a, 0.78, out0)],
            [Vec2::ZERO; 4],
            grey,
        );
        for s in [a, b] {
            let i = [
                p(s, 0.0, 0.0),
                p(s, 1.0, 0.0),
                on_wall(w, s, 0.78, out0 - 0.5 * slope.cos()),
                on_wall(w, s, 0.78, out0),
            ];
            frame.quad(i, [Vec2::ZERO; 4], white);
        }
        wall_box(&mut frame, w, (c, 0.92, 0.09), vec3(wide, 0.28, 0.18), white);
        // Screens on the slope, rows of keys before them.
        for k in 0..5 {
            let s = c - 1.5 + k as f32 * 0.75;
            let (y, out) = top(0.62, 0.016);
            let quad = (0.62, 0.31, FRAC_PI_2 - slope);
            panel(&mut screen, w, (s, y, out), quad, Some([1, 2, 3, 4, 6][k]));
            if medium {
                for j in 0..8 {
                    let (y, out) = top(0.14, 0.008);
                    let lamp = [
                        cyan,
                        cyan,
                        rgb(255, 190, 70),
                        cyan,
                        rgb(90, 255, 150),
                        cyan,
                        cyan,
                        rgb(255, 90, 70),
                    ][(j + k * 3) % 8];
                    let key = on_wall(w, s - 0.245 + j as f32 * 0.07, y, out);
                    glow.cuboid(
                        key,
                        w.along.abs() * 0.045 + vec3(0.0, 0.02, 0.03),
                        0.0,
                        shade(lamp, 0.85),
                        1.0,
                    );
                }
            }
        }
        halos.push((on_wall(w, c, 1.1, 0.5), 1.1, Color::new(0.3, 0.85, 1.0, 0.1)));
        // The big display: a frame, a dark glass, the planet's orbits drawn
        // on it in light.
        let (dy, dw, dh) = (1.95, 2.7, 1.15);
        wall_box(&mut frame, w, (c, dy, 0.03), vec3(dw + 0.12, dh + 0.12, 0.06), grey);
        wall_box(&mut dark, w, (c, dy, 0.06), vec3(dw, dh, 0.04), rgb(8, 18, 30));
        let at = |x: f32, y: f32, lift: f32| on_wall(w, c + x, dy + y, 0.095 + lift);
        let trace = |glow: &mut MeshBuilder, pts: &[Vec3], wide: f32, color: Color| {
            for p in pts.windows(2) {
                let d = (p[1] - p[0]).normalize_or_zero();
                let side = d.cross(w.inward) * wide / 2.0;
                glow.quad(
                    [p[0] - side, p[1] - side, p[1] + side, p[0] + side],
                    [Vec2::ZERO; 4],
                    color,
                );
            }
        };
        let faint = rgb(22, 60, 82);
        for k in -4..=4 {
            let x = k as f32 * dw / 9.0;
            trace(
                &mut glow,
                &[at(x, -dh / 2.0 + 0.04, 0.0), at(x, dh / 2.0 - 0.04, 0.0)],
                0.006,
                faint,
            );
        }
        for k in -1..=1 {
            let y = k as f32 * dh / 3.6;
            trace(
                &mut glow,
                &[at(-dw / 2.0 + 0.04, y, 0.0), at(dw / 2.0 - 0.04, y, 0.0)],
                0.006,
                faint,
            );
        }
        let n = if detailed { 48 } else { 24 };
        let ellipse = |rx: f32, ry: f32, cx: f32, turn: f32| -> Vec<Vec3> {
            (0..=n)
                .map(|k| {
                    let a = TAU * k as f32 / n as f32;
                    let (x, y) = (rx * a.cos(), ry * a.sin());
                    at(cx + x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos(), 0.008)
                })
                .collect()
        };
        let planet_at = -0.45;
        trace(&mut glow, &ellipse(0.5, 0.2, planet_at, 0.3), 0.012, rgb(255, 190, 90));
        trace(&mut glow, &ellipse(0.62, 0.25, planet_at, 0.3), 0.008, rgb(190, 140, 70));
        trace(&mut glow, &ellipse(0.95, 0.42, planet_at + 0.1, -0.12), 0.008, cyan);
        trace(&mut glow, &ellipse(1.3, 0.5, planet_at + 0.4, 0.05), 0.006, shade(cyan, 0.6));
        disc_facing(&mut glow, at(planet_at, 0.0, 0.016), w.inward, 0.2, 28, rgb(226, 160, 90));
        disc_facing(
            &mut glow,
            at(planet_at + 0.1 + 0.95 * 0.8, -0.3, 0.024),
            w.inward,
            0.035,
            12,
            rgb(120, 255, 170),
        );
        disc_facing(
            &mut glow,
            at(planet_at + 0.4 - 1.3 * 0.5, 0.42, 0.024),
            w.inward,
            0.025,
            10,
            WHITE,
        );
        // Gauges down the display's right side.
        for k in 0..6 {
            let y = 0.4 - k as f32 * 0.15;
            let len = 0.12 + hash(k, 9, 473) * 0.3;
            trace(&mut glow, &[at(0.78, y, 0.0), at(0.78 + 0.46, y, 0.0)], 0.05, rgb(16, 44, 62));
            let color = if k == 2 { rgb(255, 190, 70) } else { cyan };
            trace(&mut glow, &[at(0.78, y, 0.014), at(0.78 + len, y, 0.014)], 0.05, color);
        }
        // Two smaller screens beside it.
        for (sx, k) in [(-1.0f32, 0u32), (1.0, 7)] {
            let s = c + sx * (dw / 2.0 + 0.62);
            wall_box(&mut frame, w, (s, dy, 0.025), vec3(0.94, 0.5, 0.05), grey);
            panel(&mut screen, w, (s, dy, 0.066), (0.86, 0.43, 0.0), Some(k));
        }
        // Two stools on pedestals before the desk.
        if medium {
            let seat = rgb(52, 58, 72);
            for x in [-0.9f32, 0.9] {
                let base = on_wall(w, c + x, 0.0, 1.12);
                frame.lathe(
                    base,
                    &[(0.0, 0.24), (0.02, 0.24), (0.04, 0.04), (0.42, 0.035)],
                    segs.min(20),
                    grey,
                );
                dark.lathe(
                    base + Vec3::Y * 0.42,
                    &[(0.0, 0.16), (0.02, 0.21), (0.07, 0.21), (0.09, 0.17)],
                    segs.min(20),
                    seat,
                );
            }
        }
        // Racks of equipment in the corners: dark faces, rows of lamps,
        // a few handles.
        for sx in [-1.0f32, 1.0] {
            let s = c + sx * 4.35;
            wall_box(&mut frame, w, (s, 1.15, 0.22), vec3(1.5, 2.3, 0.44), white);
            wall_box(&mut dark, w, (s, 1.3, 0.44), vec3(1.3, 1.7, 0.03), rgb(30, 34, 44));
            let rows = if medium { 7 } else { 4 };
            for row in 0..rows {
                let y = 0.6 + row as f32 * 1.4 / (rows - 1) as f32;
                wall_box(&mut frame, w, (s, y - 0.1, 0.462), vec3(1.26, 0.012, 0.016), grey);
                let lamps = if detailed { 12 } else { 6 };
                for k in 0..lamps {
                    let h = hash(row * 13 + k, sx as i32, 475);
                    if h < 0.25 {
                        continue;
                    }
                    let color = if h > 0.92 {
                        rgb(255, 90, 70)
                    } else if h > 0.78 {
                        rgb(255, 190, 70)
                    } else if h > 0.5 {
                        rgb(90, 255, 150)
                    } else {
                        cyan
                    };
                    let at = s - 0.55 + k as f32 * 1.1 / (lamps - 1) as f32;
                    wall_box(&mut glow, w, (at, y, 0.46), vec3(0.03, 0.03, 0.022), color);
                }
            }
            halos.push((on_wall(w, s, 1.3, 0.5), 0.8, Color::new(0.4, 0.9, 0.8, 0.08)));
        }
    }

    // The ring frames: over the ceiling and down the front wall; the
    // corners' posts; panels of light in the ceiling; a kick strip and a
    // line of light along the deck.
    for &x in &frames {
        frame.cuboid(
            vec3(x, HEIGHT - 0.06, 0.0),
            vec3(0.16, 0.12, 2.0 * (HZ - COVE_IN)),
            0.0,
            white,
            1.0,
        );
        for sz in [-1.0f32, 1.0] {
            let (a, b) = (vec3(x, COVE, sz * HZ), vec3(x, HEIGHT, sz * (HZ - COVE_IN)));
            let n = (Vec3::Y + Vec3::Z * sz).normalize_or_zero() * 0.06;
            bar(&mut frame, a - n, b - n, Vec3::X, (0.16, 0.12), white);
        }
        frame.cuboid(
            vec3(x, (HEAD + COVE) / 2.0, -HZ + 0.05),
            vec3(0.16, COVE - HEAD, 0.1),
            0.0,
            white,
            1.0,
        );
        if (x.abs() - 2.0).abs() > 0.9 {
            continue;
        }
        frame.cuboid(vec3(x, COVE / 2.0, HZ - 0.05), vec3(0.16, COVE, 0.1), 0.0, white, 1.0);
    }
    for (x, z) in [(-3.9f32, -1.7f32), (-3.9, 1.7), (3.9, -1.7), (3.9, 1.7)] {
        let c = vec3(x, HEIGHT - 0.012, z);
        frame.cuboid(c, vec3(1.3, 0.024, 0.5), 0.0, grey, 1.0);
        glow.cuboid(c - Vec3::Y * 0.018, vec3(1.2, 0.02, 0.4), 0.0, rgb(236, 248, 255), 1.0);
        halos.push((c - Vec3::Y * 0.05, 0.4, Color::new(0.8, 0.95, 1.0, 0.25)));
    }
    for (i, w) in walls.iter().enumerate() {
        let gaps: &[(f32, f32)] =
            if i == 2 { &[(w.length / 2.0 - 0.8, w.length / 2.0 + 0.8)] } else { &[] };
        let mut at = 0.0;
        let mut runs = Vec::new();
        for &(a, b) in gaps {
            runs.push((at, a));
            at = b;
        }
        runs.push((at, w.length));
        for (a, b) in runs {
            wall_box(
                &mut dark,
                w,
                ((a + b) / 2.0, 0.06, 0.03),
                vec3(b - a, 0.12, 0.06),
                rgb(48, 52, 62),
            );
            wall_box(
                &mut glow,
                w,
                ((a + b) / 2.0, 0.135, 0.03),
                vec3(b - a - 0.06, 0.014, 0.05),
                rgb(110, 226, 255),
            );
        }
    }

    lit.add(kit, panels, hull_tex);
    lit.shiny(kit, frame, None, (0.5, 50.0, 0.22));
    lit.shiny(kit, dark, None, (0.9, 90.0, 0.4));
    lit.add(kit, stripes, None);
    lit.add(kit, lively::stir(leaves, 0.006), None);
    add_glow(kit, glow, None);
    add_glow(kit, lively::lit_by(screen, lively::Light::Screen(4)), screens_tex);
    clear.bake(|p, n| lit.at(p, n));
    kit.add(clear, None, Surface::baked(1.0, 160.0, 0.1), Layer::Blended);

    if medium {
        // The planet's light lying on the deck before the bay, the grow
        // lights' on the wall round the racks.
        let mut pools = MeshBuilder::default();
        let c = vec3(0.0, 0.014, -HZ + 1.1);
        pools.quad(
            [
                c + vec3(-4.6, 0.0, 1.3),
                c + vec3(4.6, 0.0, 1.3),
                c + vec3(4.6, 0.0, -1.1),
                c + vec3(-4.6, 0.0, -1.1),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(1.0, 0.7, 0.42, 0.14),
        );
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: a long loop of light hung on four rods, a slim
/// spine through it carrying three spots.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs: u32 = if quality != Quality::Low { 14 } else { 8 };
    let grow = reach - 0.45;
    let mut body = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let steel = rgb(196, 202, 212);
    let y = LAMP_Y + 0.07;
    let (half, r) = (0.62 + grow, 0.4);
    // The loop: two straights and two half circles.
    let mut path = Vec::new();
    for k in 0..=segs {
        let a = -FRAC_PI_2 + PI * k as f32 / segs as f32;
        path.push(vec3(half + a.cos() * r, y, a.sin() * r));
    }
    for k in 0..=segs {
        let a = FRAC_PI_2 + PI * k as f32 / segs as f32;
        path.push(vec3(-half + a.cos() * r, y, a.sin() * r));
    }
    path.push(path[0]);
    // A band of light, bright on every side, between two thin steel rims.
    let light = rgb(206, 246, 255);
    let (tall, thick) = (0.05, 0.022);
    for p in path.windows(2) {
        let out = (p[1] - p[0]).cross(Vec3::Y).normalize_or_zero() * thick / 2.0;
        let up = Vec3::Y * tall;
        for side in [out, -out] {
            glow.quad(
                [p[0] + side, p[1] + side, p[1] + side + up, p[0] + side + up],
                [Vec2::ZERO; 4],
                light,
            );
        }
        glow.quad([p[0] - out, p[1] - out, p[1] + out, p[0] + out], [Vec2::ZERO; 4], light);
        for lift in [-0.004, tall + 0.004] {
            tube(&mut body, p[0] + Vec3::Y * lift, p[1] + Vec3::Y * lift, thick * 0.62, 6, steel);
        }
    }
    // The spine and the three spots under it.
    let dark = rgb(60, 66, 78);
    body.cuboid(vec3(0.0, y + 0.02, 0.0), vec3(2.0 * (half + r), 0.03, 0.05), 0.0, dark, 1.0);
    for x in [-half, half] {
        body.cuboid(vec3(x, y + 0.02, 0.0), vec3(0.04, 0.026, 2.0 * r), 0.0, dark, 1.0);
    }
    let round = if quality != Quality::Low { 28 } else { 16 };
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        body.lathe(
            at,
            &[(0.0, 0.12), (0.012, 0.125), (0.05, 0.115), (0.075, 0.06), (0.09, 0.03)],
            round,
            rgb(34, 38, 46),
        );
        glow.disc(at + Vec3::Y * 0.001, 0.105, round, rgb(244, 252, 255));
    }
    for (sx, sz) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let p = vec3(sx * half, y + 0.05, sz * r);
        tube(&mut body, p, p.with_y(HEIGHT), 0.004, 5, rgb(120, 126, 136));
    }
    kit.glow(vec3(half + r, y, 0.0), 0.16, Color::new(0.6, 0.92, 1.0, 0.3), true);
    kit.glow(vec3(-half - r, y, 0.0), 0.16, Color::new(0.6, 0.92, 1.0, 0.3), true);
    kit.add(body, None, Surface::lit(0.9, 70.0, 0.12, 0.4), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The hull, and the long window on space in it.
    gradient(wall, rgb(206, 212, 222), rgb(150, 158, 172), 5);
    let win =
        Rect::new(wall.x + wall.w * 0.06, wall.y + wall.h * 0.2, wall.w * 0.88, wall.h * 0.58);
    gradient(win, rgb(6, 8, 22), rgb(20, 14, 44), 5);
    // A river of gas, stars.
    draw_ellipse(
        win.x + win.w * 0.7,
        win.y + win.h * 0.3,
        win.w * 0.3,
        win.h * 0.16,
        rgba(90, 50, 150, 0.35),
    );
    draw_ellipse(
        win.x + win.w * 0.82,
        win.y + win.h * 0.4,
        win.w * 0.16,
        win.h * 0.1,
        rgba(40, 130, 150, 0.3),
    );
    for k in 0..26 {
        let x = win.x + win.w * ((k * 37 % 100) as f32 / 100.0);
        let y = win.y + win.h * ((k * 61 % 90) as f32 / 100.0 + 0.04);
        draw_circle(x, y, if k % 5 == 0 { 1.1 } else { 0.7 }, rgba(255, 255, 255, 0.9));
    }
    // The planet, its bands, its night side and its ring.
    let (px, py, pr) = (win.x + win.w * 0.3, win.y + win.h * 0.55, win.h * 0.4);
    let bands = [
        rgb(236, 212, 164),
        rgb(214, 144, 82),
        rgb(242, 224, 188),
        rgb(158, 84, 56),
        rgb(224, 178, 122),
    ];
    draw_circle(px, py, pr + 1.2, rgba(150, 220, 255, 0.5));
    let half = |y: f32| (pr * pr - (y - py).powi(2)).max(0.0).sqrt();
    for k in 0..10 {
        // Bands as chords of the disc.
        let y0 = py - pr + 2.0 * pr * k as f32 / 10.0;
        let y1 = y0 + 2.0 * pr / 10.0;
        quad(
            vec2(px - half(y0), y0),
            vec2(px + half(y0), y0),
            vec2(px + half(y1), y1),
            vec2(px - half(y1), y1),
            bands[(k * 3) % 5],
        );
    }
    // Its night side.
    draw_ellipse(px + pr * 0.62, py, pr * 0.42, pr * 0.86, rgba(6, 8, 22, 0.6));
    // The ring: three ellipses round the planet, tipped, the far half
    // hidden behind it.
    for (k, alpha) in [0.85f32, 0.55, 0.75].into_iter().enumerate() {
        let (rx, ry) = (pr * (1.45 + k as f32 * 0.14), pr * (0.2 + k as f32 * 0.02));
        let at = |a: f32| {
            let (x, y) = (rx * a.cos(), ry * a.sin());
            vec2(px + x * 0.95 + y * 0.3, py - x * 0.3 + y * 0.95)
        };
        for j in 0..24 {
            let (a0, a1) = (TAU * j as f32 / 24.0, TAU * (j + 1) as f32 / 24.0);
            let (p0, p1) = (at(a0), at(a1));
            let hidden = a0.sin() < 0.0 && (p0 - vec2(px, py)).length() < pr;
            if !hidden {
                draw_line(p0.x, p0.y, p1.x, p1.y, 1.3, rgba(236, 216, 180, alpha));
            }
        }
    }
    draw_circle(win.x + win.w * 0.86, win.y + win.h * 0.7, win.h * 0.07, rgb(196, 202, 214));
    // Hide what spilled past the window, then its mullions and its sill.
    draw_rectangle(
        wall.x,
        win.y + win.h,
        wall.w,
        wall.y + wall.h - win.y - win.h,
        rgb(160, 168, 182),
    );
    draw_rectangle(wall.x, wall.y, wall.w, win.y - wall.y, rgb(204, 210, 220));
    draw_rectangle(wall.x, win.y, win.x - wall.x, win.h, rgb(190, 197, 208));
    draw_rectangle(
        win.x + win.w,
        win.y,
        wall.x + wall.w - win.x - win.w,
        win.h,
        rgb(190, 197, 208),
    );
    for k in 0..=4 {
        let x = win.x + win.w * k as f32 / 4.0;
        draw_rectangle(x - 1.5, win.y, 3.0, win.h, rgb(214, 220, 230));
    }
    draw_line(
        win.x,
        win.y + win.h * 0.45,
        win.x + win.w,
        win.y + win.h * 0.45,
        1.5,
        rgb(214, 220, 230),
    );
    // The strips of light in the cove and along the deck.
    draw_rectangle(wall.x, wall.y + wall.h * 0.1, wall.w, 1.5, rgb(150, 240, 255));
    draw_rectangle(wall.x, wall.y + wall.h * 0.1 - 2.0, wall.w, 5.5, rgba(120, 230, 255, 0.2));
    draw_rectangle(wall.x, wall.y + wall.h - 2.5, wall.w, 1.5, rgb(120, 226, 255));
    // The deck: dark, polished, with the lane round the table.
    gradient(floor, rgb(30, 36, 50), rgb(12, 14, 22), 5);
    draw_rectangle(floor.x, floor.y, floor.w, floor.h * 0.2, rgba(255, 170, 100, 0.1));
    let (lw, ly) = (table_w * 0.74, floor.y + floor.h * 0.72);
    draw_line(table_c.x - lw, ly, table_c.x + lw, ly, 1.5, rgb(110, 226, 255));
    draw_line(
        table_c.x - lw,
        ly,
        table_c.x - lw * 0.86,
        floor.y + floor.h * 0.2,
        1.5,
        rgba(110, 226, 255, 0.7),
    );
    draw_line(
        table_c.x + lw,
        ly,
        table_c.x + lw * 0.86,
        floor.y + floor.h * 0.2,
        1.5,
        rgba(110, 226, 255, 0.7),
    );
    // The loop of light over the table, on its rods.
    let ly = wall.y + wall.h * 0.33;
    for sx in [-1.0f32, 1.0] {
        let x = table_c.x + sx * table_w * 0.2;
        draw_line(x, wall.y, x, ly, 1.0, rgba(40, 44, 54, 0.9));
    }
    draw_ellipse(table_c.x, ly, table_w * 0.4, wall.h * 0.07, rgba(150, 240, 255, 0.22));
    draw_ellipse(table_c.x, ly, table_w * 0.31, wall.h * 0.035, rgb(214, 248, 255));
    draw_ellipse(table_c.x, ly, table_w * 0.26, wall.h * 0.016, rgb(70, 84, 104));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_station_builds_at_every_quality() {
        let table = vec2(1.27, 0.75);
        for q in [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra] {
            let mut kit = Kit::default();
            room(&mut kit, q, table);
            lamp(&mut kit, q, 0.45);
            let verts: usize = kit.parts.iter().map(|p| p.mesh.len()).sum();
            assert!(verts > 1000 && verts < 90_000, "{q:?}: {verts} vertices");
            assert!(kit.parts.iter().all(|p| p.mesh.len() < 65_535));
            assert!(kit.textures.len() <= 8);
        }
    }
}
