//! Wine cellar: an old cellar under a brick barrel vault on stone ribs, great
//! oak casks in arched recesses along one wall, racks of bottles in brick
//! niches along the other, an iron gate on a deeper gallery, a tasting
//! table under a barred window where the moon looks in, and candles
//! everywhere: warm candlelight against cool dark stone.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{mix, smooth, to8};
use crate::halls::{
    BRASS, GLASS, Lighting, SATIN, Wall, add_glow, cell, lamp_xs, light, pool, rgb, shaft,
    table_lights, walls,
};
use crate::living::Fire;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.5;

/// Where the vault springs from the long walls.
const SPRING: f32 = 2.15;
/// How far apart the stone ribs of the vault stand along the room.
const BAY: f32 = 2.2;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.11, 0.075, 0.045)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.16, Color::new(1.0, 0.82, 0.55, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// Old cellar brick in a running bond: uneven tones, soot, salt bloom and
/// worn lime mortar (tileable; 12 courses of 4 bricks).
fn brick() -> Pixels {
    image(512, |u, v| {
        let courses = 12.0;
        let row = (v * courses).floor();
        let fy = v * courses - row;
        let shift = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let x = u * 4.0 + shift;
        let fx = x - x.floor();
        let col = (x.floor() as i32).rem_euclid(4);
        let wobble = noise(u * 24.0, v * 24.0, 24, 301) - 0.5;
        let (jy, jx) = (0.13, 0.035);
        let grime = fbm(u * 3.0, v * 3.0, 3, 303, 4);
        let salt = smooth(0.6, 0.8, fbm(u * 5.0, v * 5.0, 5, 305, 4));
        if fy + wobble * 0.06 < jy || fx + wobble * 0.02 < jx {
            let t = noise(u * 180.0, v * 180.0, 180, 307);
            let c = mix([0.58, 0.54, 0.48], [0.40, 0.37, 0.33], t);
            return to8(c.map(|c| c * (0.7 + grime * 0.5)));
        }
        let tone = hash(row as i32, col, 309);
        let base = if tone > 0.88 {
            [0.42, 0.21, 0.15]
        } else if tone > 0.55 {
            [0.52, 0.26, 0.17]
        } else if tone > 0.2 {
            [0.56, 0.30, 0.20]
        } else {
            [0.59, 0.36, 0.25]
        };
        let spots = fbm(u * 48.0, v * 48.0, 48, 311, 3);
        let edge = smooth(0.0, 0.14, fy - jy)
            .min(smooth(0.0, 0.14, 1.0 - fy))
            .min(smooth(0.0, 0.05, fx - jx))
            .min(smooth(0.0, 0.05, 1.0 - fx));
        let c =
            base.map(|c| c * (0.72 + spots * 0.5) * (0.68 + edge * 0.32) * (0.72 + grime * 0.5));
        to8(mix(c, [0.66, 0.63, 0.58], salt * 0.3))
    })
}

/// Old flagstones: courses of uneven heights, each flag its own width and
/// grey, dark earth in the joints, worn faces and a few cracks (tileable).
fn flagstones() -> Pixels {
    const ROWS: [f32; 7] = [0.0, 0.19, 0.34, 0.55, 0.70, 0.86, 1.0];
    const COUNT: [i32; 6] = [3, 4, 3, 5, 4, 3];
    image(512, |u, v| {
        let wobble = (noise(u * 40.0, v * 40.0, 40, 321) - 0.5) * 0.006;
        let vv = (v + wobble).rem_euclid(1.0);
        let i = (0..6).find(|&i| vv < ROWS[i + 1]).unwrap_or(5);
        let n = COUNT[i];
        let x = (u + wobble + hash(i as i32, 99, 323)).fract() * n as f32;
        let edge = |k: i32| k as f32 + (hash(i as i32, k.rem_euclid(n), 325) - 0.5) * 0.5;
        let k = x.floor() as i32;
        let (x0, x1, id) = if x < edge(k) {
            (edge(k - 1), edge(k), k - 1)
        } else if x < edge(k + 1) {
            (edge(k), edge(k + 1), k)
        } else {
            (edge(k + 1), edge(k + 2), k + 1)
        };
        let id = id.rem_euclid(n);
        let d = ((x - x0).min(x1 - x) / n as f32).min((vv - ROWS[i]).min(ROWS[i + 1] - vv));
        if d < 0.006 {
            let t = noise(u * 90.0, v * 90.0, 90, 327);
            return to8(mix([0.13, 0.115, 0.10], [0.07, 0.065, 0.06], t));
        }
        let tone = hash(i as i32 * 7 + 1, id, 329);
        let mut c = mix([0.56, 0.54, 0.50], [0.38, 0.37, 0.37], tone);
        if hash(i as i32 * 7 + 2, id, 331) > 0.7 {
            c = mix(c, [0.52, 0.44, 0.34], 0.5);
        }
        let mottle = fbm(u * 8.0, v * 8.0, 8, 333, 4);
        let fine = noise(u * 128.0, v * 128.0, 128, 335);
        // Worn smooth and paler in the middle, darker and chipped at the edges.
        let worn = smooth(0.006, 0.05, d);
        let mut k = (0.62 + mottle * 0.5 + (fine - 0.5) * 0.12) * (0.72 + worn * 0.28);
        let crack = (fbm(u * 4.0, v * 4.0, 4, 337, 3) - 0.5).abs();
        if hash(i as i32 * 7 + 3, id, 339) > 0.72 && crack < 0.006 {
            k *= 0.55;
        }
        to8(c.map(|c| c * k))
    })
}

/// Pale limestone ashlar for the piers and the ribs: four courses of two
/// blocks, tooled faces, thin joints (tileable).
fn limestone() -> Pixels {
    image(256, |u, v| {
        let row = (v * 4.0).floor();
        let fy = v * 4.0 - row;
        let x = u * 2.0 + if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let fx = x - x.floor();
        let col = (x.floor() as i32).rem_euclid(2);
        let d = fy.min(1.0 - fy).min((fx.min(1.0 - fx)) * 2.0);
        if d < 0.035 {
            return to8([0.30, 0.28, 0.25]);
        }
        let tone = hash(row as i32, col, 341);
        let mottle = fbm(u * 6.0, v * 6.0, 6, 343, 4);
        // The mason's tooling: fine slanting strokes.
        let tool = noise((u + v) * 90.0, (u - v) * 14.0, 180, 345);
        let c = mix([0.74, 0.70, 0.62], [0.60, 0.57, 0.52], tone);
        let k = (0.74 + mottle * 0.34 + (tool - 0.5) * 0.12) * (0.8 + smooth(0.035, 0.12, d) * 0.2);
        to8(c.map(|c| c * k))
    })
}

/// Old oak in staves (8 a tile, running along `v`): wavy grain, dark
/// joints, each stave its own brown (tileable).
fn oak() -> Pixels {
    image(256, |u, v| {
        let s = (u * 8.0).floor();
        let fx = u * 8.0 - s;
        let tone = hash(s as i32, 3, 351);
        let phase = hash(s as i32, 5, 353);
        let wave = (TAU * (v + phase)).sin() * 1.3 + (TAU * (v * 3.0 + phase * 5.0)).sin() * 0.4;
        let grain = noise(u * 96.0 + wave, s * 3.7, 96, 355);
        let fine = noise(u * 256.0 + wave * 2.0, s * 1.9, 256, 357);
        let mut t = 0.25 + tone * 0.3 + (grain - 0.5) * 0.5 + (fine - 0.5) * 0.2;
        if fx < 0.05 || fx > 0.97 {
            t = 1.25;
        }
        to8(mix([0.66, 0.46, 0.26], [0.26, 0.15, 0.07], t))
    })
}

/// A rack full of bottles seen end on: sixteen pigeonholes of old wood,
/// in each the shoulder of a dark bottle and its foil capsule (tileable).
fn rack() -> Pixels {
    image(256, |u, v| {
        let (cx, cy) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        let (fx, fy) = ((u * 4.0).fract() - 0.5, (v * 4.0).fract() - 0.5);
        let dust = fbm(u * 16.0, v * 16.0, 16, 361, 3);
        if fx.abs() > 0.43 || fy.abs() > 0.43 {
            let g = noise(u * 128.0, v * 24.0, 128, 363);
            return to8(mix([0.40, 0.26, 0.14], [0.20, 0.12, 0.06], g));
        }
        let kind = hash(cx, cy, 365);
        let d = (fx * fx + fy * fy).sqrt();
        // The hole: darker at the top, where the shelf above shades it.
        let mut c = [0.05, 0.04, 0.035].map(|c: f32| c * (0.5 + (fy + 0.5) * 0.9));
        if kind > 0.08 && d < 0.37 {
            let glass = if kind > 0.6 { [0.05, 0.13, 0.07] } else { [0.10, 0.08, 0.04] };
            // A candle's glint on the shoulder, up and to the left.
            let glint = smooth(0.12, 0.0, ((fx + 0.17).powi(2) + (fy + 0.2).powi(2)).sqrt());
            c = glass.map(|c| c * (0.6 + smooth(0.37, 0.2, d) * 0.9));
            c = mix(c, [0.75, 0.85, 0.7], glint * 0.6);
            if d < 0.17 {
                let foil = hash(cx, cy, 367);
                let cap = if foil > 0.7 {
                    [0.74, 0.56, 0.22]
                } else if foil > 0.35 {
                    [0.48, 0.08, 0.10]
                } else if foil > 0.12 {
                    [0.10, 0.10, 0.11]
                } else {
                    [0.80, 0.78, 0.70]
                };
                let k = 0.65 + smooth(0.17, 0.0, d) * 0.3 + smooth(0.07, 0.0, d) * 0.25;
                c = cap.map(|c| c * k);
                if (d - 0.115).abs() < 0.012 {
                    c = c.map(|c| c * 0.7);
                }
            }
        }
        to8(mix(c, [0.5, 0.47, 0.42], dust * 0.16))
    })
}

/// The deeper gallery beyond the gate, painted in perspective: brick walls
/// and vault, stone ribs one behind another, casks along the walls, a flagged
/// floor, candles on the piers and a glow at the far end.
fn gallery() -> Pixels {
    image(256, |u, v| {
        // The vanishing point, and how far out this pixel is from it as a
        // share of the gallery's section (1: the nearest arch).
        let (dx, dy) = (u - 0.5, v - 0.6);
        let side = dx.abs() / 0.5;
        let r = if dy < 0.0 {
            ((dx / 0.5).powi(2) + (dy / 0.6).powi(2)).sqrt()
        } else {
            side.max(dy / 0.4)
        };
        let depth = 1.0 / r.max(0.02);
        // The end wall, far away, with a candle in a niche.
        if depth > 7.0 {
            let g = smooth(0.08, 0.0, (dx * dx + (dy + 0.012).powi(2)).sqrt());
            return to8(mix([0.16, 0.08, 0.04], [1.0, 0.74, 0.38], g));
        }
        let floor = dy > 0.0 && dy / 0.4 > side;
        let bays = depth * 0.9 + 0.1;
        let within = bays.fract();
        let grit = fbm(u * 24.0, v * 24.0, 24, 371, 3);
        let mut c = if floor {
            let joint = (within * 3.0).fract() < 0.07 || (dx * depth * 4.0).fract().abs() < 0.05;
            if joint { [0.12, 0.11, 0.10] } else { [0.40, 0.38, 0.35] }
        } else if within < 0.13 {
            // A stone rib.
            [0.56, 0.51, 0.43]
        } else {
            // Brick: the courses run away along the walls.
            let around = (dy.atan2(dx) * 9.0).rem_euclid(1.0);
            let course = (bays * 5.0 + if around > 0.5 { 0.5 } else { 0.0 }).fract();
            if around.fract() < 0.1 || (around - 0.5).abs() < 0.05 || course < 0.1 {
                [0.34, 0.30, 0.26]
            } else {
                [0.46, 0.24, 0.16]
            }
        };
        // Casks stand along both walls, their heads catching the light.
        if !floor && dy > -0.1 * r && (0.35..0.95).contains(&within) {
            let k = ((within - 0.65) / 0.3).powi(2) + ((dy / r - 0.17) / 0.24).powi(2);
            if k < 1.0 {
                c = mix([0.50, 0.33, 0.17], [0.14, 0.09, 0.05], k);
            }
        }
        // A candle on every pier, the glow at the end, the dark between.
        let candle = smooth(0.45, 0.0, (within - 0.13).abs()) * if floor { 0.6 } else { 1.0 };
        let far = smooth(1.5, 7.0, depth);
        let lit = (0.08 + candle * 0.34 + far * 0.6) * (0.8 + grit * 0.4);
        let warm = [1.0, 0.66, 0.36];
        let c = [0, 1, 2].map(|i| c[i] * lit * warm[i]);
        // Darker towards the edges, where the painting meets the real arch.
        to8(c.map(|c| c * (0.5 + 0.5 * smooth(1.2, 0.55, r))))
    })
}

// --- Shapes --------------------------------------------------------------------

fn shade(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}

/// The height of the vault over a point `z` across the room.
fn vault_y(z: f32) -> f32 {
    SPRING + (HEIGHT - SPRING) * (1.0 - (z / HZ).powi(2)).max(0.0).sqrt()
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

/// An arched opening in a wall: its middle along the wall, its half width,
/// its sill, where the arch springs and how high it rises above that.
#[derive(Clone, Copy)]
struct Arch {
    c: f32,
    hw: f32,
    sill: f32,
    spring: f32,
    rise: f32,
}

impl Arch {
    /// The height of the opening's head at `s` along the wall.
    fn top(&self, s: f32) -> f32 {
        let t = ((s - self.c) / self.hw).clamp(-1.0, 1.0);
        self.spring + self.rise * (1.0 - t * t).sqrt()
    }

    /// Points round the arch from its left springing to its right: where
    /// (along, up) and the way out of the opening there; `grow` widens it.
    fn points(&self, n: u32, grow: f32) -> Vec<(f32, f32, Vec2)> {
        (0..=n)
            .map(|k| {
                let a = PI * k as f32 / n as f32;
                let (hw, rise) = (self.hw + grow, self.rise + grow);
                let normal = vec2(-a.cos() / hw, a.sin() / rise).normalize_or_zero();
                (self.c - hw * a.cos(), self.spring + rise * a.sin(), normal)
            })
            .collect()
    }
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

/// A wall up to `top(s)` with arched openings (in order along it).
fn wall_with_arches(
    mb: &mut MeshBuilder,
    w: &Wall,
    arches: &[Arch],
    top: &dyn Fn(f32) -> f32,
    (cell, round): (f32, u32),
    look: (Color, f32),
) {
    let mut at = 0.0;
    for a in arches {
        wall_strip(mb, w, &steps(at, a.c - a.hw, cell), &|_| 0.0, top, cell, look);
        let stations: Vec<f32> = a.points(round, 0.0).iter().map(|p| p.0).collect();
        wall_strip(mb, w, &stations, &|s| a.top(s), top, cell, look);
        if a.sill > 0.0 {
            wall_strip(mb, w, &stations, &|_| 0.0, &|_| a.sill, cell, look);
        }
        at = a.c + a.hw;
    }
    wall_strip(mb, w, &steps(at, w.length, cell), &|_| 0.0, top, cell, look);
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
fn ribbon(mb: &mut MeshBuilder, a: &[Vec3], b: &[Vec3], normal: Vec3, (color, uv): (Color, f32)) {
    let first = mb.len() as u16;
    let mut run = 0.0;
    for k in 0..a.len() {
        if k > 0 {
            run += a[k].distance(a[k - 1]);
        }
        mb.push(a[k], vec2(run * uv, 0.0), normal, color);
        mb.push(b[k], vec2(run * uv, a[k].distance(b[k]) * uv), normal, color);
    }
    for k in 0..a.len() as u16 - 1 {
        let i = first + k * 2;
        mb.indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
    }
}

/// The inside of an arched opening `depth` deep behind a wall: its jambs,
/// the soffit of its arch and its sill.
fn reveal(
    mb: &mut MeshBuilder,
    w: &Wall,
    a: &Arch,
    depth: f32,
    (cell, round): (f32, u32),
    look: (Color, f32),
) {
    let rows = ((a.spring - a.sill) / cell).ceil().max(1.0) as u32;
    let cols = (depth / cell).ceil().max(1.0) as u32;
    let up = Vec3::Y * (a.spring - a.sill);
    mb.grid(on_wall(w, a.c - a.hw, a.sill, 0.0), -w.inward * depth, up, cols, rows, look.0, look.1);
    mb.grid(
        on_wall(w, a.c + a.hw, a.sill, -depth),
        w.inward * depth,
        up,
        cols,
        rows,
        look.0,
        look.1,
    );
    let path: Vec<(Vec3, Vec3)> = a
        .points(round, 0.0)
        .iter()
        .map(|&(s, y, n)| (on_wall(w, s, y, 0.0), -(w.along * n.x + Vec3::Y * n.y)))
        .collect();
    sweep(mb, &path, -w.inward, (0.0, depth, cols as u16), look);
    if a.sill > 0.0 {
        mb.grid(
            on_wall(w, a.c - a.hw, a.sill, 0.0),
            w.along * (2.0 * a.hw),
            -w.inward * depth,
            2,
            cols,
            look.0,
            look.1,
        );
    }
}

/// The wall at the back of an arched opening, `depth` behind the wall's face.
fn back(
    mb: &mut MeshBuilder,
    w: &Wall,
    a: &Arch,
    depth: f32,
    grain: (f32, u32),
    look: (Color, f32),
) {
    let first = mb.len();
    let stations: Vec<f32> = a.points(grain.1, 0.0).iter().map(|p| p.0).collect();
    wall_strip(mb, w, &stations, &|_| a.sill, &|s| a.top(s), grain.0, look);
    for v in &mut mb.vertices[first..] {
        v.position -= w.inward * depth;
    }
}

/// The dressed stones round an arch on the wall's face: a band `width`
/// wide, a little proud of the wall.
fn arch_ring(mb: &mut MeshBuilder, w: &Wall, a: &Arch, width: f32, round: u32, color: Color) {
    const PROUD: f32 = 0.03;
    let at = |p: &(f32, f32, Vec2)| on_wall(w, p.0, p.1, PROUD);
    let inner: Vec<Vec3> = a.points(round, 0.0).iter().map(at).collect();
    let outer: Vec<Vec3> = a.points(round, width).iter().map(at).collect();
    ribbon(mb, &inner, &outer, w.inward, (color, 2.0));
    // Its two edges, back to the wall.
    for (grow, sign) in [(0.0, -1.0f32), (width, 1.0)] {
        let path: Vec<(Vec3, Vec3)> = a
            .points(round, grow)
            .iter()
            .map(|p| (at(p), (w.along * p.2.x + Vec3::Y * p.2.y) * sign))
            .collect();
        sweep(mb, &path, -w.inward, (0.0, PROUD, 1), (shade(color, 0.8), 2.0));
    }
}

/// A turned shape about any axis: `profile` is (distance along the axis,
/// radius) pairs; open at both ends. Its texture goes `around` times round
/// it and `along` times a metre along it.
fn turned(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    (color, around, along): (Color, f32, f32),
) {
    let axis = axis.normalize_or_zero();
    let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(side).normalize_or_zero();
    let v = axis.cross(u);
    let n = profile.len();
    let first = mb.len() as u16;
    for k in 0..=segs {
        let a = k as f32 / segs as f32 * TAU;
        let d = u * a.cos() + v * a.sin();
        for (i, &(h, r)) in profile.iter().enumerate() {
            let (p0, p1) = (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)]);
            let normal = (d * (p1.0 - p0.0) - axis * (p1.1 - p0.1)).normalize_or_zero();
            let uv = vec2(k as f32 / segs as f32 * around, h * along);
            mb.push(at + axis * h + d * r, uv, normal, color);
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
}

/// A cask from the middle of one head, `at`, along `axis`: oak staves that
/// bulge towards the middle, heads set in behind the chimes, iron hoops
/// (`both_ends`: the far head and its hoops too, for a cask seen all round).
fn cask(
    oak: &mut MeshBuilder,
    iron: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    (len, r, bulge): (f32, f32, f32),
    (segs, both_ends): (u32, bool),
) {
    let radius = |h: f32| r + bulge * (PI * h / len).sin();
    let lip = r * 0.06;
    let mut profile = vec![(lip * 1.4, r - lip * 1.2), (0.0, r - lip), (0.0, r)];
    profile.extend((1..6).map(|k| (len * k as f32 / 6.0, radius(len * k as f32 / 6.0))));
    profile.extend([(len, r), (len, r - lip), (len - lip * 1.4, r - lip * 1.2)]);
    let staves = (TAU * r / 0.8).round().max(1.0);
    turned(oak, at, axis, &profile, segs, (rgb(205, 180, 150), staves, 1.0 / 0.9));
    let head = rgb(215, 190, 160);
    disc_facing(oak, at + axis * lip * 1.4, -axis, r - lip * 1.2, segs, head);
    if both_ends {
        disc_facing(oak, at + axis * (len - lip * 1.4), axis, r - lip * 1.2, segs, head);
    }
    // Hoops: one on each chime, two more towards the bilge.
    let band = (len * 0.045).max(0.022);
    for h in [0.004, len * 0.13, len * 0.29] {
        let far = [(len - h - band, len - h)];
        for (a, b) in [(h, h + band)].into_iter().chain(far.into_iter().filter(|_| both_ends)) {
            let ring = [(a, radius(a) + 0.006), (b, radius(b) + 0.006)];
            turned(iron, at, axis, &ring, segs, (rgb(52, 48, 44), 1.0, 1.0));
        }
    }
}

/// A candle standing at `at`, burning: returns where its flame is.
fn candle(wax: &mut MeshBuilder, flames: &mut MeshBuilder, at: Vec3, h: f32, r: f32) -> Vec3 {
    let pale = (rgb(232, 222, 196), 1.0, 1.0);
    turned(wax, at, Vec3::Y, &[(0.0, r), (h, r), (h + 0.004, 0.0)], 6, pale);
    let flame = [(0.0, 0.0), (0.012, 0.011), (0.03, 0.009), (0.062, 0.0)];
    let tip = at + Vec3::Y * (h + 0.012);
    let from = flames.indices.len();
    turned(flames, tip, Vec3::Y, &flame, 6, (rgb(255, 196, 104), 1.0, 1.0));
    // Its white heart swells out of the foot of the flame.
    let heart = [(0.0, 0.0), (0.011, 0.0125), (0.024, 0.0)];
    turned(flames, tip, Vec3::Y, &heart, 4, (rgb(255, 244, 214), 1.0, 1.0));
    flames.burns(from, Fire::candle(tip));
    tip + Vec3::Y * 0.03
}

/// A wine bottle standing at `at`: dark glass, a paper label, a foil capsule.
fn bottle(glass: &mut MeshBuilder, paper: &mut MeshBuilder, at: Vec3, segs: u32, k: usize) {
    let body = [rgb(22, 50, 28), rgb(50, 32, 14), rgb(14, 30, 20), rgb(58, 66, 26)][k % 4];
    let foil = [rgb(120, 22, 26), rgb(190, 150, 60), rgb(26, 26, 28)][k % 3];
    let (r, h) = (0.037, 0.2 + (k % 3) as f32 * 0.012);
    let profile = [
        (0.0, r * 0.9),
        (0.006, r),
        (h, r),
        (h + 0.03, r * 0.62),
        (h + 0.048, 0.0135),
        (h + 0.105, 0.013),
    ];
    glass.lathe(at, &profile, segs, body);
    let neck = [(h + 0.06, 0.0145), (h + 0.106, 0.0145), (h + 0.11, 0.016), (h + 0.118, 0.0155)];
    glass.lathe(at, &neck, segs, foil);
    let label = [(0.055, r + 0.0035), (0.145, r + 0.0035)];
    turned(paper, at, Vec3::Y, &label, segs, (rgb(226, 214, 184), 1.0, 1.0));
}

/// A wine glass standing at `at` (see-through), a little red wine in it.
fn wine_glass(clear: &mut MeshBuilder, glass: &mut MeshBuilder, at: Vec3, segs: u32) {
    let profile = [
        (0.0, 0.034),
        (0.004, 0.032),
        (0.01, 0.005),
        (0.085, 0.004),
        (0.1, 0.022),
        (0.125, 0.038),
        (0.16, 0.04),
        (0.2, 0.033),
    ];
    turned(clear, at, Vec3::Y, &profile, segs, (Color::new(0.86, 0.93, 0.92, 0.3), 1.0, 1.0));
    glass.lathe(
        at,
        &[(0.101, 0.0), (0.101, 0.021), (0.125, 0.036), (0.135, 0.037)],
        segs,
        rgb(92, 14, 26),
    );
}

/// A wooden crate standing at `at` (the middle of its base), turned `yaw`.
fn crate_box(oak: &mut MeshBuilder, at: Vec3, size: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let pale = rgb(214, 188, 150);
    oak.cuboid(at + Vec3::Y * size.y / 2.0, size, yaw, pale, 1.0 / 0.7);
    // Battens round the ends and a band along each long side.
    let batten = rgb(170, 140, 104);
    for sx in [-1.0f32, 1.0] {
        let c = at + rot * vec3(sx * (size.x / 2.0 - 0.03), size.y / 2.0, 0.0);
        oak.cuboid(c, vec3(0.06, size.y + 0.012, size.z + 0.024), yaw, batten, 1.0 / 0.7);
    }
    oak.cuboid(
        at + Vec3::Y * size.y * 0.5,
        vec3(size.x + 0.004, 0.05, size.z + 0.02),
        yaw,
        batten,
        1.0 / 0.7,
    );
}

/// The little dish under a candle that catches its wax.
fn drip_pan(iron: &mut MeshBuilder, at: Vec3, r: f32) {
    let black = (rgb(44, 40, 38), 1.0, 1.0);
    turned(iron, at, Vec3::Y, &[(0.0, 0.0), (0.0, r * 0.3), (0.014, r), (0.014, 0.0)], 8, black);
}

/// A wall sconce of wrought iron on a pier: a back plate and two curled arms,
/// a candle on each. Returns where the flames are.
fn sconce(
    iron: &mut MeshBuilder,
    wax: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    at: Vec3,
    out: Vec3,
) -> Vec<Vec3> {
    let side = Vec3::Y.cross(out);
    let black = rgb(44, 40, 38);
    iron.cuboid(
        at + out * 0.008,
        side.abs() * 0.07 + Vec3::Y * 0.3 + out.abs() * 0.016,
        0.0,
        black,
        1.0,
    );
    let mut lit = Vec::new();
    for s in [-1.0f32, 1.0] {
        let path = [
            at - Vec3::Y * 0.1 + out * 0.016,
            at - Vec3::Y * 0.13 + out * 0.09 + side * s * 0.05,
            at - Vec3::Y * 0.1 + out * 0.15 + side * s * 0.11,
            at - Vec3::Y * 0.02 + out * 0.16 + side * s * 0.13,
        ];
        for p in path.windows(2) {
            tube(iron, p[0], p[1], 0.008, 4, black);
        }
        let pan = path[3];
        drip_pan(iron, pan, 0.045);
        lit.push(candle(wax, flames, pan + Vec3::Y * 0.012, 0.13, 0.013));
    }
    lit
}

/// A hoop of wrought iron hung on three chains from the vault, candles all
/// round it. Returns where the flames are.
fn chandelier(
    iron: &mut MeshBuilder,
    wax: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    c: Vec3,
    (radius, candles, segs): (f32, u32, u32),
) -> Vec<Vec3> {
    let black = rgb(44, 40, 38);
    for k in 0..segs {
        let p = |k: u32| {
            let a = k as f32 / segs as f32 * TAU;
            c + vec3(a.cos(), 0.0, a.sin()) * radius
        };
        tube(iron, p(k), p(k + 1), 0.013, 5, black);
    }
    let hub = c + Vec3::Y * 0.42;
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        tube(iron, c + vec3(a.cos(), 0.0, a.sin()) * radius, hub, 0.005, 5, black);
    }
    iron.lathe(hub - Vec3::Y * 0.03, &[(0.0, 0.0), (0.03, 0.03), (0.06, 0.0)], 8, black);
    tube(iron, hub, vec3(c.x, vault_y(c.z), c.z), 0.006, 5, black);
    (0..candles)
        .map(|k| {
            let a = k as f32 / candles as f32 * TAU;
            let p = c + vec3(a.cos(), 0.0, a.sin()) * radius;
            drip_pan(iron, p + Vec3::Y * 0.018, 0.04);
            candle(wax, flames, p + Vec3::Y * 0.03, 0.11, 0.012)
        })
        .collect()
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((brick_px, flags_px), (stone_px, oak_px)) =
        both(|| both(brick, flagstones), || both(limestone, oak));
    let (rack_px, gallery_px) = both(rack, gallery);
    let brick_tex = Some(kit.texture(brick_px, true));
    let flags_tex = Some(kit.texture(flags_px, true));
    let stone_tex = Some(kit.texture(stone_px, true));
    let oak_tex = Some(kit.texture(oak_px, true));
    let rack_tex = Some(kit.texture(rack_px, true));
    let gallery_tex = Some(kit.texture(gallery_px, false));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    let cell = cell(quality);
    // How many sides round things have, and how many steps an arch.
    let segs: u32 = match quality {
        Quality::Low => 12,
        Quality::Medium => 16,
        Quality::High => 24,
        Quality::Ultra => 32,
    };
    let round = if detailed { 16 } else { 10 };
    let grain = (cell, round);

    // Where the ribs cross the room, the casks lie and the racks stand.
    let ribs: Vec<f32> = (1..5).map(|k| -HX + k as f32 * BAY).collect();
    let bays: Vec<f32> = (0..5).map(|k| (k as f32 + 0.5) * BAY).collect();
    let cask_arch = |c: f32| Arch { c, hw: 0.86, sill: 0.0, spring: 1.02, rise: 0.84 };
    let rack_arch = |c: f32| Arch { c, hw: 0.78, sill: 0.0, spring: 1.21, rise: 0.62 };
    let gate = Arch { c: HZ, hw: 0.85, sill: 0.0, spring: 1.35, rise: 0.8 };
    let window = Arch { c: HZ, hw: 0.62, sill: 2.18, spring: 2.18, rise: 0.6 };
    // Small niches in the end walls, a candle in each.
    let niche = |c: f32| Arch { c, hw: 0.2, sill: 1.3, spring: 1.58, rise: 0.2 };
    let niches = [niche(HZ - 1.95), niche(HZ + 1.95)];

    // The candles: sconces on the piers, two hoops under the vault, the
    // candelabrum on the tasting table; the moon in the window; the glow of
    // the gallery beyond the gate.
    let mut iron = MeshBuilder::default();
    let mut wax = MeshBuilder::default();
    let mut flames = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    let candlelight = vec3(1.0, 0.62, 0.3);
    let mut lights = table_lights(vec3(1.0, 0.8, 0.54), table);
    let mut sconces = Vec::new();
    for &x in &ribs {
        for sz in [-1.0f32, 1.0] {
            let at = vec3(x, 1.62, sz * (HZ - 0.24));
            let out = vec3(0.0, 0.0, -sz);
            sconces.push((at, out));
            lights.push(light(at + out * 0.3 + Vec3::Y * 0.15, candlelight, 0.62, false));
            for f in sconce(&mut iron, &mut wax, &mut flames, at, out) {
                halos.push((f, 0.1, Color::new(1.0, 0.66, 0.3, 0.5)));
            }
        }
    }
    for x in [-HX + BAY / 2.0, HX - BAY / 2.0] {
        let c = vec3(x, 2.36, 0.0);
        lights.push(light(c + Vec3::Y * 0.1, candlelight, 1.1, false));
        let n = if medium { 8 } else { 6 };
        for f in chandelier(&mut iron, &mut wax, &mut flames, c, (0.42, n, segs.min(20))) {
            halos.push((f, 0.09, Color::new(1.0, 0.66, 0.3, 0.42)));
        }
    }
    for w in &walls[2..] {
        for a in &niches {
            let at = on_wall(w, a.c, a.sill + 0.26, 0.12);
            lights.push(light(at, candlelight, 0.4, false));
        }
    }
    let table_top = 0.8;
    let tasting = vec3(HX - 0.62, table_top, 0.0);
    lights.push(light(tasting + vec3(-0.1, 0.55, 0.0), candlelight, 0.6, false));
    lights.push(light(vec3(HX + 0.2, 2.5, 0.0), vec3(0.42, 0.58, 1.0), 2.2, false));
    lights.push(light(vec3(-HX - 0.9, 1.5, 0.0), vec3(1.0, 0.55, 0.24), 0.7, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.065, 0.09, 0.15), table, 3.0);
    // The tasting table and the stacks in the corners cast shadows.
    lit.occlude_box(tasting - Vec3::Y * 0.4, vec3(0.8, 0.8, 2.1));

    // The floor of old flags.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0 / 2.2,
    );
    lit.floor(kit, floor, flags_tex, 0.05, (0.22, 24.0, 0.08));

    // The vault: brick, from one long wall to the other.
    let mut bricks = MeshBuilder::default();
    let mut stone = MeshBuilder::default();
    let brick_look = (WHITE, 1.0 / 0.9);
    let across = if detailed { 36 } else { 20 };
    let curve = |inset: f32| -> Vec<(Vec3, Vec3)> {
        (0..=across)
            .map(|k| {
                let a = -FRAC_PI_2 + PI * k as f32 / across as f32;
                let (z, y) = (HZ * a.sin(), (HEIGHT - SPRING) * a.cos());
                let n =
                    -vec3(0.0, y / (HEIGHT - SPRING).powi(2), z / (HZ * HZ)).normalize_or_zero();
                (vec3(0.0, SPRING + y, z) + n * inset, n)
            })
            .collect()
    };
    sweep(&mut bricks, &curve(0.0), Vec3::X, (-HX, HX, nx as u16), brick_look);

    // The walls: racks in niches at the back, casks in deep arches at the
    // front, the gate on the left, the window on the right.
    let back_arches: Vec<Arch> = bays.iter().map(|&c| rack_arch(c)).collect();
    let front_arches: Vec<Arch> = bays.iter().map(|&c| cask_arch(c)).collect();
    let flat = |_: f32| SPRING;
    let lunette = |s: f32| vault_y(s - HZ);
    wall_with_arches(&mut bricks, &walls[0], &back_arches, &flat, grain, brick_look);
    wall_with_arches(&mut bricks, &walls[1], &front_arches, &flat, grain, brick_look);
    let left = [niches[0], gate, niches[1]];
    let right = [niches[0], window, niches[1]];
    wall_with_arches(&mut bricks, &walls[2], &left, &lunette, grain, brick_look);
    wall_with_arches(&mut bricks, &walls[3], &right, &lunette, grain, brick_look);
    let dim = (rgb(170, 160, 156), 1.0 / 0.9);
    let voussoir = rgb(226, 218, 204);
    let mut racks = MeshBuilder::default();
    let mut oak = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut plain = MeshBuilder::default();
    let timber = rgb(190, 160, 128);
    for a in &back_arches {
        let w = &walls[0];
        reveal(&mut bricks, w, a, 0.4, grain, dim);
        arch_ring(&mut stone, w, a, 0.13, round, voussoir);
        // The rack: bottles end on at the back, uprights and shelves before.
        back(&mut racks, w, a, 0.3, grain, (WHITE, 1.0 / 0.44));
        if medium {
            for k in -1..=1 {
                let s = a.c + k as f32 * 0.44;
                let h = a.top(s) - 0.02;
                oak.cuboid(
                    on_wall(w, s, h / 2.0, -0.19),
                    vec3(0.035, h, 0.22),
                    0.0,
                    timber,
                    1.0 / 0.8,
                );
            }
            for k in 1..=3 {
                let y = k as f32 * 0.44;
                let t = ((y - a.spring) / a.rise).clamp(0.0, 0.999);
                let half = a.hw * (1.0 - t * t).sqrt() - 0.01;
                oak.cuboid(
                    on_wall(w, a.c, y, -0.19),
                    vec3(2.0 * half, 0.03, 0.22),
                    0.0,
                    timber,
                    1.0 / 0.8,
                );
            }
        }
    }
    for (k, a) in front_arches.iter().enumerate() {
        let w = &walls[1];
        reveal(&mut bricks, w, a, 1.1, grain, dim);
        back(&mut bricks, w, a, 1.1, grain, (rgb(110, 104, 102), 1.0 / 0.9));
        arch_ring(&mut stone, w, a, 0.15, round, voussoir);
        // The floor of the recess.
        let first = bricks.len();
        bricks.grid(
            on_wall(w, a.c - a.hw, 0.0, 0.0),
            w.along * (2.0 * a.hw),
            -w.inward * 1.1,
            2,
            3,
            rgb(120, 112, 108),
            1.0 / 0.9,
        );
        for v in &mut bricks.vertices[first..] {
            v.normal = vec4(0.0, 1.0, 0.0, 0.0);
        }
        // A great cask on its cradle, its head a little proud of the wall.
        let (r, bulge, len) = (0.6, 0.09, 1.25);
        let y = 0.25 + r;
        let head = on_wall(w, a.c, y, 0.12);
        cask(&mut oak, &mut iron, head, -w.inward, (len, r, bulge), (segs + 4, false));
        for out in [0.0f32, -0.85] {
            oak.cuboid(
                on_wall(w, a.c, 0.125, out),
                vec3(1.36, 0.25, 0.16),
                0.0,
                rgb(150, 120, 92),
                1.0 / 0.8,
            );
            for sx in [-1.0f32, 1.0] {
                oak.cuboid(
                    on_wall(w, a.c + sx * 0.36, 0.31, out),
                    vec3(0.2, 0.12, 0.16),
                    0.0,
                    rgb(150, 120, 92),
                    1.0 / 0.8,
                );
            }
        }
        // A batten across the head, the bung, the brass tap, chalk tallies.
        let face = head + w.inward * (-r * 0.084 + 0.004);
        oak.cuboid(
            face + w.inward * 0.014 + Vec3::Y * 0.02,
            vec3(2.0 * r - 0.1, 0.1, 0.028),
            0.0,
            rgb(170, 140, 108),
            1.0 / 0.8,
        );
        turned(
            &mut oak,
            face + Vec3::Y * 0.3,
            w.inward,
            &[(0.0, 0.034), (0.03, 0.03), (0.03, 0.0)],
            10,
            (rgb(120, 96, 70), 1.0, 1.0),
        );
        let tap = face - Vec3::Y * 0.36;
        let gold = rgb(214, 170, 84);
        turned(
            &mut brass,
            tap,
            w.inward,
            &[(0.0, 0.03), (0.02, 0.022), (0.1, 0.016), (0.115, 0.02), (0.14, 0.02), (0.14, 0.0)],
            10,
            (gold, 1.0, 1.0),
        );
        tube(
            &mut brass,
            tap + w.inward * 0.125,
            tap + w.inward * 0.125 - Vec3::Y * 0.06,
            0.012,
            8,
            gold,
        );
        tube(
            &mut brass,
            tap + w.inward * 0.085 + Vec3::Y * 0.015,
            tap + w.inward * 0.085 + Vec3::Y * 0.07,
            0.007,
            6,
            gold,
        );
        brass.cuboid(
            tap + w.inward * 0.085 + Vec3::Y * 0.075,
            vec3(0.07, 0.014, 0.02),
            0.0,
            gold,
            1.0,
        );
        if detailed {
            let chalk = rgb(226, 222, 210);
            let n = 2 + (k * 3) % 4;
            for j in 0..n {
                let c =
                    face + w.along * (0.32 - j as f32 * 0.04) + Vec3::Y * 0.2 + w.inward * 0.012;
                board(&mut plain, c, w.along, vec3(0.1, 1.0, 0.0).normalize(), 0.008, 0.1, chalk);
            }
            if n == 5 {
                let c = face + w.along * 0.24 + Vec3::Y * 0.2 + w.inward * 0.016;
                board(&mut plain, c, w.along, vec3(0.9, 0.44, 0.0).normalize(), 0.008, 0.22, chalk);
            }
        }
    }

    for w in &walls[2..] {
        for a in &niches {
            reveal(&mut bricks, w, a, 0.24, grain, dim);
            back(&mut bricks, w, a, 0.24, grain, (rgb(200, 180, 170), 1.0 / 0.9));
            arch_ring(&mut stone, w, a, 0.07, round / 2, voussoir);
            stone.cuboid(
                on_wall(w, a.c, a.sill - 0.03, 0.0),
                w.along.abs() * 0.58 + vec3(0.12, 0.06, 0.0),
                0.0,
                voussoir,
                1.0,
            );
            let pan = on_wall(w, a.c, a.sill, -0.1);
            iron.lathe(pan, &[(0.0, 0.03), (0.012, 0.05), (0.018, 0.05)], 10, rgb(44, 40, 38));
            let f = candle(&mut wax, &mut flames, pan + Vec3::Y * 0.012, 0.15, 0.016);
            halos.push((f, 0.13, Color::new(1.0, 0.66, 0.3, 0.5)));
        }
    }

    // The gate: a short passage, the deeper gallery painted at its end, and
    // iron bars across it.
    let mut distance = MeshBuilder::default();
    let mut flags = MeshBuilder::default();
    {
        let w = &walls[2];
        let deep = 1.5;
        reveal(&mut bricks, w, &gate, deep, grain, dim);
        arch_ring(&mut stone, w, &gate, 0.18, round, voussoir);
        flags.grid(
            on_wall(w, gate.c - gate.hw, 0.0, 0.0),
            w.along * (2.0 * gate.hw),
            -w.inward * deep,
            3,
            4,
            WHITE,
            1.0 / 2.2,
        );
        for v in &mut flags.vertices {
            v.normal = vec4(0.0, 1.0, 0.0, 0.0);
        }
        back(&mut distance, w, &gate, deep, (2.0, round), (rgb(236, 236, 236), 1.0));
        let (wide, tall) = (2.0 * gate.hw, gate.spring + gate.rise);
        for v in &mut distance.vertices {
            let s = (v.position - w.start).dot(w.along);
            v.uv = vec2((s - gate.c + gate.hw) / wide, 1.0 - v.position.y / tall);
        }
        // The bars, the rails, the frame under the arch, the lock.
        let black = rgb(40, 37, 35);
        let set = -0.16;
        let bars = if medium { 13 } else { 9 };
        for k in 0..bars {
            let s = gate.c - gate.hw + 2.0 * gate.hw * (k as f32 + 0.5) / bars as f32;
            let top = gate.top(s) - 0.03;
            tube(&mut iron, on_wall(w, s, 0.02, set), on_wall(w, s, top, set), 0.009, 4, black);
        }
        for y in [0.14, 1.22, 1.36] {
            iron.cuboid(
                on_wall(w, gate.c, y, set),
                vec3(0.022, 0.035, 2.0 * gate.hw),
                0.0,
                black,
                1.0,
            );
        }
        let frame: Vec<Vec3> =
            gate.points(round, -0.02).iter().map(|p| on_wall(w, p.0, p.1, set)).collect();
        for p in frame.windows(2) {
            tube(&mut iron, p[0], p[1], 0.014, 6, black);
        }
        // The two leaves meet in the middle: a heavier stile and a lock.
        tube(
            &mut iron,
            on_wall(w, gate.c, 0.02, set),
            on_wall(w, gate.c, gate.top(gate.c) - 0.03, set),
            0.016,
            8,
            black,
        );
        iron.cuboid(on_wall(w, gate.c, 1.05, set + 0.012), vec3(0.03, 0.2, 0.14), 0.0, black, 1.0);
        if detailed {
            // A frieze of rings between the two upper rails.
            for k in 0..bars - 1 {
                let s = gate.c - gate.hw + 2.0 * gate.hw * (k as f32 + 1.0) / bars as f32;
                let c = on_wall(w, s, 1.29, set);
                let ring: Vec<Vec3> = (0..=6)
                    .map(|j| {
                        let a = j as f32 / 6.0 * TAU;
                        c + (w.along * a.cos() + Vec3::Y * a.sin()) * 0.05
                    })
                    .collect();
                for p in ring.windows(2) {
                    tube(&mut iron, p[0], p[1], 0.005, 3, black);
                }
            }
        }
        halos.push((on_wall(w, gate.c, 1.2, -deep + 0.2), 0.7, Color::new(1.0, 0.6, 0.28, 0.16)));
        if detailed {
            // Over the gate: a keystone, and a roundel carved with a bunch
            // of grapes.
            let top = gate.spring + gate.rise;
            stone.cuboid(
                on_wall(w, gate.c, top + 0.08, 0.04),
                vec3(0.08, 0.34, 0.22),
                0.0,
                voussoir,
                1.0,
            );
            let c = on_wall(w, gate.c, top + 0.56, 0.0);
            disc_facing(&mut stone, c + w.inward * 0.04, w.inward, 0.27, 24, voussoir);
            let rim: Vec<(Vec3, Vec3)> = (0..=24)
                .map(|k| {
                    let a = k as f32 / 24.0 * TAU;
                    let d = w.along * a.cos() + Vec3::Y * a.sin();
                    (c + d * 0.27 + w.inward * 0.04, d)
                })
                .collect();
            sweep(&mut stone, &rim, -w.inward, (0.0, 0.04, 1), (shade(voussoir, 0.8), 1.0));
            let grape = [(0.0, 0.0), (0.012, 0.03), (0.036, 0.042), (0.06, 0.03), (0.072, 0.0)];
            for (row, n) in [4, 3, 3, 2, 1].into_iter().enumerate() {
                for k in 0..n {
                    let s = (k as f32 - (n - 1) as f32 / 2.0) * 0.075;
                    let at =
                        c + w.along * s + Vec3::Y * (0.07 - row as f32 * 0.062) + w.inward * 0.035;
                    stone.lathe(at, &grape, 8, shade(voussoir, 0.92));
                }
            }
            tube(
                &mut stone,
                c + Vec3::Y * 0.14 + w.inward * 0.05,
                c + Vec3::Y * 0.22 + w.along * 0.05 + w.inward * 0.05,
                0.012,
                6,
                voussoir,
            );
        }
    }

    // The window, high in the right wall: a deep splayed opening, iron bars,
    // the night and the moon outside.
    let mut night = MeshBuilder::default();
    {
        let w = &walls[3];
        reveal(&mut stone, w, &window, 0.5, grain, (rgb(214, 208, 198), 1.0));
        arch_ring(&mut stone, w, &window, 0.12, round, voussoir);
        let c = on_wall(w, window.c, window.sill + 0.3, -0.6);
        let (top, low) = (Color::new(0.07, 0.11, 0.3, 1.0), Color::new(0.3, 0.42, 0.72, 1.0));
        let (r, u) = (w.along * 1.1, Vec3::Y * 0.75);
        let i = [
            night.push(c - r - u, Vec2::ZERO, w.inward, low),
            night.push(c + r - u, Vec2::ZERO, w.inward, low),
            night.push(c + r + u, Vec2::ZERO, w.inward, top),
            night.push(c - r + u, Vec2::ZERO, w.inward, top),
        ];
        night.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        let moon = c + w.along * 0.16 + Vec3::Y * 0.02 + w.inward * 0.03;
        disc_facing(&mut night, moon, w.inward, 0.16, 28, rgb(240, 244, 250));
        disc_facing(
            &mut night,
            moon + w.along * 0.04 + Vec3::Y * 0.03 + w.inward * 0.015,
            w.inward,
            0.035,
            12,
            rgb(214, 222, 236),
        );
        halos.push((moon, 0.5, Color::new(0.6, 0.72, 1.0, 0.3)));
        for k in 0..5 {
            let s = window.c + (k as f32 - 2.0) * 0.22;
            tube(
                &mut iron,
                on_wall(w, s, window.sill, -0.3),
                on_wall(w, s, window.top(s), -0.3),
                0.011,
                6,
                rgb(34, 32, 32),
            );
        }
        iron.cuboid(
            on_wall(w, window.c, window.sill + 0.3, -0.3),
            vec3(0.02, 0.03, 2.0 * window.hw),
            0.0,
            rgb(34, 32, 32),
            1.0,
        );
    }

    // The piers and the ribs they carry across the vault.
    let ashlar = rgb(216, 208, 194);
    let stone_look = (ashlar, 1.0);
    let rib = |stone: &mut MeshBuilder, x: f32, half: f32| {
        let (outer, inner) = (curve(0.0), curve(0.15));
        sweep(stone, &inner, Vec3::X, (x - half, x + half, 1), stone_look);
        for sx in [-1.0f32, 1.0] {
            let at = Vec3::X * (x + sx * half);
            let a: Vec<Vec3> = outer.iter().map(|p| p.0 + at).collect();
            let b: Vec<Vec3> = inner.iter().map(|p| p.0 + at).collect();
            ribbon(stone, &a, &b, Vec3::X * sx, (shade(ashlar, 0.9), 1.0));
        }
    };
    for &x in &ribs {
        rib(&mut stone, x, 0.17);
        for sz in [-1.0f32, 1.0] {
            let z = sz * (HZ - 0.12);
            stone.cuboid(vec3(x, SPRING / 2.0, z), vec3(0.46, SPRING, 0.24), 0.0, ashlar, 1.0);
            stone.cuboid(vec3(x, 0.11, z), vec3(0.56, 0.22, 0.34), 0.0, ashlar, 1.0);
            stone.cuboid(vec3(x, SPRING - 0.06, z), vec3(0.58, 0.12, 0.36), 0.0, ashlar, 1.0);
            stone.cuboid(vec3(x, SPRING - 0.15, z), vec3(0.52, 0.06, 0.3), 0.0, ashlar, 1.0);
        }
    }
    for sx in [-1.0f32, 1.0] {
        rib(&mut stone, sx * (HX - 0.07), 0.07);
        for sz in [-1.0f32, 1.0] {
            let c = vec3(sx * (HX - 0.14), SPRING / 2.0, sz * (HZ - 0.12));
            stone.cuboid(c, vec3(0.28, SPRING, 0.24), 0.0, ashlar, 1.0);
            stone.cuboid(c.with_y(SPRING - 0.06), vec3(0.34, 0.12, 0.36), 0.0, ashlar, 1.0);
            stone.cuboid(c.with_y(0.11), vec3(0.34, 0.22, 0.34), 0.0, ashlar, 1.0);
        }
    }
    // A stone string course under the springing of the long walls' niches
    // would hide the racks: a low stone plinth along the end walls instead.
    for (w, gap) in [(&walls[2], Some(gate)), (&walls[3], None)] {
        let runs = match gap {
            Some(g) => vec![(0.28, g.c - g.hw - 0.18), (g.c + g.hw + 0.18, w.length - 0.28)],
            None => vec![(0.28, w.length - 0.28)],
        };
        for (a, b) in runs {
            stone.cuboid(
                on_wall(w, (a + b) / 2.0, 0.09, 0.03),
                w.along.abs() * (b - a) + vec3(0.06, 0.18, 0.0),
                0.0,
                ashlar,
                1.0,
            );
        }
    }

    // The tasting table against the right wall: a thick oak top on trestles,
    // bottles, glasses, a board of cheese and a brass candelabrum.
    let mut glass = MeshBuilder::default();
    let mut clear = MeshBuilder::default();
    let top_color = rgb(200, 164, 124);
    oak.cuboid(tasting - Vec3::Y * 0.035, vec3(0.78, 0.07, 2.1), 0.0, top_color, 1.0 / 0.8);
    for sz in [-1.0f32, 1.0] {
        let c = tasting + vec3(0.0, 0.0, sz * 0.8);
        for sx in [-1.0f32, 1.0] {
            oak.cuboid(
                c + vec3(sx * 0.28, -0.07 - (table_top - 0.07) / 2.0, 0.0),
                vec3(0.09, table_top - 0.07, 0.09),
                0.0,
                timber,
                1.0 / 0.8,
            );
        }
        oak.cuboid(c + vec3(0.0, -0.6, 0.0), vec3(0.6, 0.07, 0.06), 0.0, timber, 1.0 / 0.8);
    }
    oak.cuboid(tasting - Vec3::Y * 0.6, vec3(0.06, 0.07, 1.6), 0.0, timber, 1.0 / 0.8);
    {
        // The candelabrum: a turned stem, three arms.
        let gold = rgb(206, 164, 84);
        let base = tasting + vec3(0.08, 0.0, 0.0);
        brass.lathe(
            base,
            &[
                (0.0, 0.085),
                (0.012, 0.085),
                (0.03, 0.03),
                (0.07, 0.016),
                (0.1, 0.03),
                (0.13, 0.014),
                (0.3, 0.012),
                (0.33, 0.026),
                (0.36, 0.012),
            ],
            segs.min(16),
            gold,
        );
        let mut tops = vec![base + Vec3::Y * 0.36];
        for sz in [-1.0f32, 1.0] {
            let path: Vec<Vec3> = (0..=6)
                .map(|k| {
                    let t = k as f32 / 6.0;
                    base + vec3(0.0, 0.3 - (t * PI).sin() * 0.06 + t * 0.04, sz * t * 0.2)
                })
                .collect();
            for p in path.windows(2) {
                tube(&mut brass, p[0], p[1], 0.008, 6, gold);
            }
            tops.push(path[6]);
        }
        for (k, top) in tops.into_iter().enumerate() {
            brass.lathe(top, &[(0.0, 0.01), (0.02, 0.034), (0.026, 0.034)], 10, gold);
            let h = if k == 0 { 0.16 } else { 0.12 };
            let f = candle(&mut wax, &mut flames, top + Vec3::Y * 0.02, h, 0.012);
            halos.push((f, 0.11, Color::new(1.0, 0.66, 0.3, 0.5)));
        }
    }
    let small = if detailed { 14 } else { 8 };
    if medium {
        for (k, (dx, dz)) in
            [(0.2f32, -0.62f32), (0.06, -0.78), (0.22, 0.5), (0.02, 0.86), (0.24, 0.92)]
                .into_iter()
                .enumerate()
        {
            bottle(&mut glass, &mut plain, tasting + vec3(dx, 0.0, dz), small, k + 1);
        }
        for (dx, dz) in [(-0.16f32, -0.5f32), (-0.2, -0.28), (-0.14, 0.34), (-0.22, 0.6)] {
            wine_glass(&mut clear, &mut glass, tasting + vec3(dx, 0.0, dz), small);
        }
        // A board with a wheel of cheese, a wedge cut out of it.
        let b = tasting + vec3(-0.02, 0.0, 0.3);
        oak.cuboid(b + vec3(0.05, 0.01, -0.62), vec3(0.3, 0.02, 0.42), 0.3, timber, 1.0 / 0.8);
        plain.lathe(
            b + vec3(0.05, 0.02, -0.62),
            &[(0.0, 0.1), (0.05, 0.105), (0.07, 0.095)],
            small,
            rgb(226, 190, 96),
        );
        // Two three-legged stools before the table.
        for z in [-0.55f32, 0.6] {
            let c = vec3(HX - 1.35, 0.46, z);
            oak.lathe(c, &[(0.0, 0.15), (0.035, 0.17), (0.045, 0.16)], segs.min(20), top_color);
            for k in 0..3 {
                let a = k as f32 / 3.0 * TAU + z;
                let d = vec3(a.cos(), 0.0, a.sin());
                tube(&mut oak, c + d * 0.09, (c + d * 0.19).with_y(0.0), 0.02, 6, timber);
            }
        }
    }

    // In the corners: small casks stacked on their sides, casks on end with
    // a lantern and a bottle, crates of bottles packed in straw, demijohns.
    let small_cask = (0.72, 0.24, 0.045);
    {
        // By the tasting table, towards the racks: a pyramid of three.
        let x = HX - 0.1;
        for (y, z) in [(0.285f32, -3.2f32), (0.285, -2.62), (0.775, -2.91)] {
            cask(&mut oak, &mut iron, vec3(x, y, z), -Vec3::X, small_cask, (segs, true));
        }
        for z in [-3.5f32, -2.32] {
            oak.cuboid(vec3(x - 0.36, 0.04, z), vec3(0.6, 0.08, 0.08), 0.0, timber, 1.0 / 0.8);
        }
        lit.occlude_box(vec3(x - 0.36, 0.5, -2.9), vec3(0.72, 1.0, 1.2));
    }
    let lantern = |iron: &mut MeshBuilder, at: Vec3| {
        let black = rgb(40, 37, 35);
        iron.lathe(at, &[(0.0, 0.06), (0.012, 0.06), (0.016, 0.05)], 8, black);
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.4;
            let d = vec3(a.cos(), 0.0, a.sin()) * 0.052;
            tube(iron, at + d, at + d + Vec3::Y * 0.2, 0.004, 4, black);
        }
        iron.lathe(
            at + Vec3::Y * 0.2,
            &[(0.0, 0.062), (0.01, 0.062), (0.05, 0.02), (0.06, 0.02), (0.07, 0.0)],
            8,
            black,
        );
    };
    if medium {
        // By the table, towards the casks: two casks on end.
        let stand = (0.86, 0.3, 0.055);
        let a = vec3(HX - 0.5, 0.0, 2.95);
        let b = vec3(HX - 1.15, 0.0, 3.3);
        cask(&mut oak, &mut iron, a, Vec3::Y, stand, (segs, true));
        cask(&mut oak, &mut iron, b, Vec3::Y, (0.7, 0.26, 0.05), (segs, true));
        let top = a + Vec3::Y * (0.86 - 0.025);
        lantern(&mut iron, top + vec3(-0.05, 0.0, 0.06));
        let f = candle(&mut wax, &mut flames, top + vec3(-0.05, 0.016, 0.06), 0.07, 0.014);
        halos.push((f, 0.14, Color::new(1.0, 0.66, 0.3, 0.5)));
        bottle(&mut glass, &mut plain, top + vec3(0.1, 0.0, -0.1), small, 2);
        wine_glass(&mut clear, &mut glass, top + vec3(-0.12, 0.0, -0.12), small);
        bottle(&mut glass, &mut plain, b + vec3(0.02, 0.7 - 0.02, 0.0), small, 5);
        // Demijohns in wicker by the pyramid of casks.
        for (p, s) in [(vec3(HX - 1.05, 0.0, -2.2), 1.0f32), (vec3(HX - 0.42, 0.0, -1.95), 0.8)] {
            let profile: Vec<(f32, f32)> = [
                (0.0, 0.12),
                (0.02, 0.17),
                (0.14, 0.2),
                (0.26, 0.17),
                (0.33, 0.07),
                (0.37, 0.035),
                (0.45, 0.03),
                (0.46, 0.038),
            ]
            .iter()
            .map(|&(h, r)| (h * s, r * s))
            .collect();
            glass.lathe(p, &profile, segs.min(20), rgb(40, 78, 46));
            let wicker: Vec<(f32, f32)> =
                profile[..4].iter().map(|&(h, r)| (h, r + 0.006)).collect();
            turned(&mut plain, p, Vec3::Y, &wicker, segs.min(20), (rgb(176, 140, 84), 1.0, 1.0));
        }
    }
    {
        // Left of the gate (towards the casks): crates, one open on top with
        // bottles in straw.
        let c = vec3(-HX + 0.5, 0.0, 2.45);
        let size = vec3(0.56, 0.36, 0.4);
        crate_box(&mut oak, c, size, FRAC_PI_2);
        crate_box(&mut oak, c + vec3(0.02, 0.0, 0.66), size, FRAC_PI_2 + 0.12);
        lit.occlude_box(c + vec3(0.0, 0.4, 0.3), vec3(0.6, 0.8, 1.2));
        if medium {
            let top = c + vec3(0.03, 0.36, 0.3);
            let yaw = FRAC_PI_2 - 0.2;
            let rot = Quat::from_rotation_y(yaw);
            let pale = rgb(214, 188, 150);
            oak.cuboid(top + Vec3::Y * 0.02, vec3(0.56, 0.04, 0.4), yaw, pale, 1.0 / 0.7);
            for (d, s) in [
                (vec3(0.0, 0.15, 0.19), vec3(0.56, 0.3, 0.025)),
                (vec3(0.0, 0.15, -0.19), vec3(0.56, 0.3, 0.025)),
                (vec3(0.27, 0.15, 0.0), vec3(0.025, 0.3, 0.4)),
                (vec3(-0.27, 0.15, 0.0), vec3(0.025, 0.3, 0.4)),
            ] {
                oak.cuboid(top + rot * d, s, yaw, pale, 1.0 / 0.7);
            }
            plain.cuboid(top + Vec3::Y * 0.14, vec3(0.5, 0.2, 0.34), yaw, rgb(196, 168, 96), 1.0);
            for k in 0..6 {
                let d = vec3((k % 3) as f32 * 0.16 - 0.16, 0.0, (k / 3) as f32 * 0.16 - 0.08);
                bottle(&mut glass, &mut plain, top + rot * d + Vec3::Y * 0.05, small, k + 3);
            }
        }
    }
    if medium {
        // Right of the gate (towards the racks): a cask on end with a
        // lantern, a small one lying on a cradle with its tap, a bucket.
        let a = vec3(-HX + 0.52, 0.0, -2.2);
        cask(&mut oak, &mut iron, a, Vec3::Y, (0.86, 0.3, 0.055), (segs, true));
        let top = a + Vec3::Y * (0.86 - 0.025);
        lantern(&mut iron, top);
        let f = candle(&mut wax, &mut flames, top + Vec3::Y * 0.016, 0.07, 0.014);
        halos.push((f, 0.14, Color::new(1.0, 0.66, 0.3, 0.5)));
        let b = vec3(-HX + 0.12, 0.42, -3.1);
        cask(&mut oak, &mut iron, b, Vec3::X, small_cask, (segs, true));
        for x in [0.3f32, 0.66] {
            oak.cuboid(vec3(-HX + x, 0.07, -3.1), vec3(0.08, 0.14, 0.56), 0.0, timber, 1.0 / 0.8);
        }
        let bucket = vec3(-HX + 1.12, 0.0, -3.05);
        turned(
            &mut oak,
            bucket,
            Vec3::Y,
            &[(0.0, 0.11), (0.24, 0.14), (0.24, 0.125), (0.02, 0.1)],
            segs.min(16),
            (timber, 2.0, 1.0),
        );
        oak.disc(bucket + Vec3::Y * 0.02, 0.1, segs.min(16), shade(timber, 0.6));
        for h in [0.04f32, 0.18] {
            let r = 0.11 + 0.03 * h / 0.24 + 0.003;
            turned(
                &mut iron,
                bucket,
                Vec3::Y,
                &[(h, r), (h + 0.025, r + 0.003)],
                segs.min(16),
                (rgb(52, 48, 44), 1.0, 1.0),
            );
        }
    }

    lit.add(kit, bricks, brick_tex);
    lit.add(kit, stone, stone_tex);
    lit.add(kit, flags, flags_tex);
    lit.add(kit, racks, rack_tex);
    lit.shiny(kit, oak, oak_tex, SATIN);
    lit.shiny(kit, iron, None, (0.35, 26.0, 0.1));
    lit.shiny(kit, brass, None, BRASS);
    lit.shiny(kit, glass, None, GLASS);
    lit.add(kit, wax, None);
    lit.add(kit, plain, None);
    add_glow(kit, flames, None);
    add_glow(kit, distance, gallery_tex);
    add_glow(kit, night, None);
    clear.bake(|p, n| lit.at(p, n));
    kit.add(clear, None, Surface::baked(GLASS.0, GLASS.1, GLASS.2), Layer::Blended);

    if medium {
        // Pools of candlelight on the piers and on the floor under the
        // hoops, and the moon's shaft from the window.
        let mut pools = MeshBuilder::default();
        for (at, out) in &sconces {
            pool(&mut pools, *at + Vec3::Y * 0.2, *out, 1.1, 1.5, Color::new(1.0, 0.6, 0.28, 0.2));
        }
        for x in [-HX + BAY / 2.0, HX - BAY / 2.0] {
            let c = vec3(x, 0.006, 0.0);
            pools.quad(
                [
                    c + vec3(-1.2, 0.0, 1.5),
                    c + vec3(1.2, 0.0, 1.5),
                    c + vec3(1.2, 0.0, -1.5),
                    c + vec3(-1.2, 0.0, -1.5),
                ],
                [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
                Color::new(1.0, 0.62, 0.3, 0.1),
            );
        }
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
        let mut shafts = MeshBuilder::default();
        let w = &walls[3];
        let p = |s: f32, y: f32| on_wall(w, window.c + s, y, 0.02);
        let corners = [p(-0.5, 2.22), p(0.5, 2.22), p(0.34, 2.7), p(-0.34, 2.7)];
        let reach = |c: Vec3| vec3(c.x - 0.5 - (c.y - 2.2) * 1.6, 0.02, c.z * 1.5);
        shaft(&mut shafts, corners, corners.map(reach), Color::new(0.55, 0.68, 1.0, 0.2));
        kit.add(shafts, None, Surface::haze(1.0), Layer::Haze);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: a bar of wrought iron with curled ends, hung on
/// chains from the vault, three hammered iron shades under it and candles
/// standing on it.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality != Quality::Low { 32 } else { 18 };
    let grow = reach - 0.45;
    let black = rgb(34, 31, 29);
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut wax = MeshBuilder::default();
    let bar_y = LAMP_Y + 0.3;
    let half = 0.72 + grow;
    // The shades: wide hammered cones with a rolled rim and a little cap.
    let profile =
        [(0.0, 0.165), (0.012, 0.17), (0.024, 0.16), (0.09, 0.1), (0.15, 0.05), (0.19, 0.035)];
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        iron.lathe(at, &profile, segs, black);
        glow.frustum_at(at, 0.02, 0.132, 0.085, 0.084, segs, rgb(255, 206, 132));
        glow.disc(at + Vec3::Y * 0.085, 0.084, segs, rgb(255, 214, 150));
        glow.disc(at + Vec3::Y * 0.05, 0.032, 14, rgb(255, 250, 232));
        // A stem with a knot in it up to the bar.
        tube(&mut iron, at + Vec3::Y * 0.19, vec3(x, bar_y, 0.0), 0.007, 6, black);
        iron.lathe(at + Vec3::Y * 0.23, &[(0.0, 0.0), (0.012, 0.016), (0.024, 0.0)], 8, black);
    }
    // The bar, square in section, its ends drawn out and curled up.
    iron.cuboid(vec3(0.0, bar_y, 0.0), vec3(2.0 * half, 0.022, 0.022), 0.0, black, 1.0);
    for sx in [-1.0f32, 1.0] {
        let c = vec3(sx * half, bar_y + 0.07, 0.0);
        let curl: Vec<Vec3> = (0..=10)
            .map(|k| {
                let t = k as f32 / 10.0;
                let a = -FRAC_PI_2 + t * 1.6 * PI;
                let r = 0.07 * (1.0 - t * 0.62);
                c + vec3(sx * a.cos() * r, a.sin() * r - t * 0.012, 0.0)
            })
            .collect();
        for p in curl.windows(2) {
            tube(&mut iron, p[0], p[1], 0.009, 6, black);
        }
    }
    // Two chains to the vault: links turned a quarter turn one after another.
    for sx in [-1.0f32, 1.0] {
        let x = sx * (half - 0.28);
        if quality < Quality::High {
            tube(&mut iron, vec3(x, bar_y, 0.0), vec3(x, HEIGHT, 0.0), 0.005, 5, black);
            continue;
        }
        let links = ((HEIGHT - bar_y) / 0.042).ceil() as i32;
        for k in 0..links {
            let y = bar_y + 0.01 + (k as f32 + 0.5) * 0.042;
            let size = if k % 2 == 0 { vec3(0.03, 0.05, 0.007) } else { vec3(0.007, 0.05, 0.03) };
            iron.cuboid(vec3(x, y, 0.0), size, 0.0, black, 1.0);
        }
    }
    if quality >= Quality::Medium {
        // Candles on drip pans between the shades.
        for x in [-1.5f32, -0.5, 0.5, 1.5] {
            let at = vec3(x * reach * 0.62, bar_y + 0.011, 0.0);
            iron.lathe(at, &[(0.0, 0.01), (0.014, 0.036), (0.02, 0.036)], 10, black);
            let f = candle(&mut wax, &mut glow, at + Vec3::Y * 0.014, 0.1, 0.011);
            kit.glow(f, 0.07, Color::new(1.0, 0.66, 0.3, 0.45), true);
        }
    }
    kit.add(iron, None, Surface::lit(0.5, 28.0, 0.12, 0.18), Layer::Lamp);
    kit.add(wax, None, Surface::lit(0.1, 10.0, 0.3, 0.0), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    // Brick, darker towards the vault, in courses.
    gradient(wall, rgb(52, 28, 22), rgb(104, 54, 36), 6);
    for k in 1..9 {
        let y = wall.y + wall.h * k as f32 / 9.0;
        draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgba(40, 24, 18, 0.5));
    }
    // Three arches on stone piers: a cask, the gate on the gallery, a rack.
    let n = 3;
    let bay = wall.w / n as f32;
    for k in 0..n {
        let x = wall.x + bay * (k as f32 + 0.5);
        let (hw, top, base) = (bay * 0.36, wall.y + wall.h * 0.36, wall.y + wall.h);
        let dark = if k == 1 { rgb(60, 32, 14) } else { rgb(20, 14, 12) };
        draw_rectangle(x - hw - 2.0, top, 2.0 * hw + 4.0, base - top, rgb(150, 140, 122));
        draw_ellipse(x, top, hw + 2.0, hw * 0.8 + 2.0, rgb(150, 140, 122));
        draw_rectangle(x - hw, top, 2.0 * hw, base - top, dark);
        draw_ellipse(x, top, hw, hw * 0.8, dark);
        match k {
            0 => {
                // The head of a great cask, its hoop and its tap.
                let (cy, r) = (base - hw * 0.95, hw * 0.86);
                draw_circle(x, cy, r, rgb(70, 46, 26));
                draw_circle(x, cy, r * 0.86, rgb(150, 104, 58));
                for j in -2..=2 {
                    let dx = j as f32 * r * 0.3;
                    let half = (r * r * 0.74 - dx * dx).max(0.0).sqrt();
                    draw_line(x + dx, cy - half, x + dx, cy + half, 1.0, rgba(80, 50, 26, 0.8));
                }
                draw_rectangle(x - r * 0.8, cy - 1.5, r * 1.6, 3.0, rgb(112, 76, 42));
                draw_circle(x, cy + r * 0.5, 1.8, rgb(226, 180, 90));
            }
            1 => {
                // The gallery's glow behind iron bars.
                draw_ellipse(x, base - hw * 0.9, hw * 0.6, hw * 1.0, rgba(255, 170, 80, 0.3));
                draw_ellipse(x, base - hw * 0.8, hw * 0.3, hw * 0.55, rgba(255, 200, 110, 0.45));
                for j in 0..7 {
                    let bx = x - hw + 2.0 * hw * (j as f32 + 0.5) / 7.0;
                    let t = (bx - x) / hw;
                    let y0 = top - hw * 0.8 * (1.0 - t * t).max(0.0).sqrt();
                    draw_line(bx, y0, bx, base, 1.2, rgb(18, 16, 15));
                }
                draw_line(x - hw, top + 2.0, x + hw, top + 2.0, 1.5, rgb(18, 16, 15));
            }
            _ => {
                // Bottles end on in a rack.
                let foils = [rgb(190, 150, 60), rgb(130, 26, 30), rgb(40, 84, 46)];
                for row in 0..6 {
                    for col in 0..5 {
                        let bx = x - hw + 2.0 * hw * (col as f32 + 0.5) / 5.0;
                        let by = base - (row as f32 + 0.5) * hw * 0.42;
                        let t = (bx - x) / hw;
                        if by < top - hw * 0.8 * (1.0 - t * t).max(0.0).sqrt() + 2.0 {
                            continue;
                        }
                        draw_circle(bx, by, hw * 0.15, rgb(24, 50, 30));
                        draw_circle(bx, by, hw * 0.07, foils[(row * 2 + col) % 3]);
                    }
                }
            }
        }
    }
    // Candles on the piers between the arches.
    for k in 1..n {
        let x = wall.x + bay * k as f32;
        let y = wall.y + wall.h * 0.34;
        draw_circle(x, y - 3.0, wall.h * 0.2, rgba(255, 160, 70, 0.14));
        draw_circle(x, y - 3.0, wall.h * 0.1, rgba(255, 180, 90, 0.2));
        draw_rectangle(x - 1.0, y, 2.0, 6.0, rgb(232, 222, 196));
        draw_ellipse(x, y - 2.5, 1.6, 3.0, rgb(255, 206, 110));
        draw_line(x - 4.0, y + 6.5, x + 4.0, y + 6.5, 1.5, rgb(20, 18, 17));
    }
    // Flagstones in perspective.
    gradient(floor, rgb(92, 86, 80), rgb(46, 43, 42), 5);
    let far = vec2(floor.x + floor.w / 2.0, floor.y - floor.h * 1.4);
    for k in 0..=8 {
        let x = floor.x + floor.w * (k as f32 - 0.0) / 8.0;
        let a = vec2(far.x + (x - far.x) * 0.58, floor.y);
        draw_line(a.x, a.y, x, floor.y + floor.h, 1.0, rgba(24, 22, 20, 0.6));
    }
    for k in 1..4 {
        let y = floor.y + floor.h * (k as f32 / 4.0).powf(1.5);
        draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(24, 22, 20, 0.6));
    }
    quad(
        vec2(table_c.x - table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.36, table_c.y + floor.h * 0.2),
        vec2(table_c.x - table_w * 0.36, table_c.y + floor.h * 0.2),
        rgba(255, 170, 80, 0.08),
    );
    shades(vec2(table_c.x, wall.y + wall.h * 0.3), table_w, rgb(30, 27, 25), wall.y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cellar_builds_at_every_quality() {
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
