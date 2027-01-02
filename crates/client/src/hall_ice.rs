//! Ice palace: a palace of ice under the northern lights: walls of ice blocks, furs, cold blue light.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, mix, smooth, to8};
use crate::halls::add_view;
use crate::halls::{
    GLASS, Lighting, Wall, add_glow, backdrop, bottles, cell, lamp_xs, light, pool, rgb,
    table_lights, walls,
};
use crate::living::Fire;
use crate::living::View;
use crate::more_halls::{both, wall_with_holes};
use crate::room::{HEIGHT, HX, HZ, disc_facing, hoop, tube};
use crate::scene::LAMP_Y;
use crate::textures::{Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect): the ice is polished like a mirror.
pub const MIRROR_FADE: f32 = 0.6;

/// The width of a bay of the long walls: six bays, a column between each.
const BAY: f32 = 2.0 * HX / 6.0;
/// How high the vault rises over the walls.
const RISE: f32 = 1.2;
/// The windows: their sill, the height their arches spring from and the
/// arches' rise.
const SILL: f32 = 0.9;
const SPRING: f32 = 2.25;
const ARCH: f32 = 0.62;
/// The two round openings of the vault: how far from the middle, their radius.
const OCULUS: f32 = 1.5 * BAY;
const OCULUS_R: f32 = 0.74;
/// The sky's picture: its length, the height of its top edge and its height
/// (metres).
const SKY_W: f32 = 2.0 * HX + 2.0 * SKY_OUT + 2.0;
const SKY_TOP: f32 = 4.4;
const SKY_H: f32 = 5.6;
/// How far behind a wall the sky's picture stands.
const SKY_OUT: f32 = 2.6;

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.06, 0.1, 0.13)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.19, Color::new(0.88, 0.95, 1.0, 1.0))
}

/// The height of the vault over a point `z` across the room.
fn vault(z: f32) -> f32 {
    HEIGHT + RISE * (z / HZ * std::f32::consts::FRAC_PI_2).cos()
}

// --- Textures --------------------------------------------------------------------

/// A wall of great blocks of ice, four courses of two blocks a tile:
/// deep blue inside, pale where the light catches their edges, white veins
/// and frosted joints. Tileable.
fn ice_blocks() -> Pixels {
    image(512, |u, v| {
        let row = (v * 4.0).floor();
        let fv = (v * 4.0).fract();
        let along = u * 2.0 + row * 0.5;
        let fu = along.fract();
        let block = hash(along.floor() as i32 % 2, row as i32, 499);
        // The distance to the block's edge, in metres.
        let edge = (fu.min(1.0 - fu) * 1.6).min(fv.min(1.0 - fv) * 0.8);
        let veil = fbm(u * 4.0, v * 4.0, 4, 501, 4);
        let sawn = noise(u * 256.0, v * 4.0, 4, 503);
        let depth = smooth(0.0, 0.11, edge) * (0.7 + 0.3 * veil);
        let mut c = mix([0.66, 0.87, 0.96], [0.13, 0.38, 0.63], depth);
        c = mix(c, [0.08, 0.26, 0.56], block * 0.3);
        // The heart of a block is a little brighter: light comes through it.
        let heart = vec2((fu - 0.5) * 1.5, fv - 0.5).length();
        c = mix(c, [0.3, 0.66, 0.84], smooth(0.5, 0.0, heart) * (0.15 + 0.3 * block));
        // Clouds of fine bubbles, and cracks that catch the light.
        let cloud = smooth(0.55, 0.8, fbm(u * 8.0 + 3.0, v * 8.0, 8, 505, 3));
        c = mix(c, [0.7, 0.88, 0.96], cloud * 0.3);
        let vein = (fbm(u * 3.0, v * 3.0, 1, 507, 5) - 0.5).abs();
        c = mix(c, [0.86, 0.95, 1.0], smooth(0.006, 0.001, vein) * 0.4 * smooth(0.0, 0.1, edge));
        c = c.map(|x| x * (0.95 + 0.08 * sawn));
        // The joint: frost creeping over the edge.
        let frost = fbm(u * 32.0, v * 32.0, 32, 509, 3);
        let joint = smooth(0.02 + 0.05 * frost, 0.004, edge);
        c = mix(c, [0.93, 0.97, 1.0], joint * 0.9);
        c = c.map(|x| x * (0.8 + 0.2 * smooth(0.0, 0.008, edge)));
        to8(c)
    })
}

/// Carved ice: pale and smooth, with soft clouds inside and fine marks of
/// the chisel. Tileable.
fn carved_ice() -> Pixels {
    image(256, |u, v| {
        let veil = fbm(u * 4.0, v * 4.0, 4, 511, 4);
        let mark =
            noise(u * 8.0, v * 96.0, 8, 513) * 0.6 + noise(u * 64.0, v * 16.0, 16, 515) * 0.4;
        let mut c = mix([0.6, 0.82, 0.94], [0.86, 0.95, 0.99], veil * 0.7 + mark * 0.3);
        let bubbles = smooth(0.6, 0.85, fbm(u * 16.0, v * 16.0, 16, 517, 3));
        c = mix(c, [0.95, 0.98, 1.0], bubbles * 0.35);
        to8(c)
    })
}

/// The floor: one sheet of dark polished ice, white cracks and bubbles
/// deep inside, frost in patches. Tileable.
fn ice_floor() -> Pixels {
    image(512, |u, v| {
        let deep = fbm(u * 3.0, v * 3.0, 3, 521, 4);
        let mut c = mix([0.07, 0.2, 0.32], [0.17, 0.4, 0.52], deep);
        // Cracks under the surface: thin and branching, some wide and faint.
        let fine = (fbm(u * 5.0, v * 5.0, 1, 525, 5) - 0.5).abs();
        let wide = (fbm(u * 3.0 + 0.7, v * 3.0, 1, 527, 4) - 0.5).abs();
        c = mix(c, [0.8, 0.93, 0.98], smooth(0.007, 0.001, fine) * 0.6);
        c = mix(c, [0.5, 0.76, 0.88], smooth(0.035, 0.0, wide) * 0.3);
        // Bubbles frozen in columns, seen from above as pale dots.
        let (iu, iv) = ((u * 36.0) as i32, (v * 36.0) as i32);
        let seed = hash(iu, iv, 523);
        if seed > 0.86 {
            let at = vec2(hash(iu, iv, 524), hash(iu, iv, 526)) * 0.6 + 0.2;
            let d = (vec2((u * 36.0).fract(), (v * 36.0).fract()) - at).length();
            c = mix(c, [0.7, 0.88, 0.95], smooth(0.2 * seed, 0.08 * seed, d) * 0.35);
        }
        // Bloom of frost in patches.
        let frost = fbm(u * 16.0, v * 16.0, 16, 529, 4);
        c = mix(c, [0.78, 0.9, 0.96], smooth(0.62, 0.9, frost) * 0.3);
        to8(c)
    })
}

/// Snow: white, blue in its hollows, with sparkles. Tileable.
fn snow() -> Pixels {
    image(128, |u, v| {
        let soft = fbm(u * 4.0, v * 4.0, 4, 531, 4);
        let grain = noise(u * 64.0, v * 64.0, 64, 533);
        let mut c = mix([0.74, 0.84, 0.96], [0.97, 0.985, 1.0], soft * 0.7 + grain * 0.3);
        if hash((u * 128.0) as i32, (v * 128.0) as i32, 535) > 0.985 {
            c = [1.0, 1.0, 1.0];
        }
        to8(c)
    })
}

/// Fur: long hairs that lie one way, pale at their tips. Tileable.
fn fur() -> Pixels {
    image(256, |u, v| {
        let lie = fbm(u * 4.0, v * 4.0, 4, 541, 3) - 0.5;
        let hair = noise(u * 256.0 + lie * 24.0, v * 32.0, 32, 543) * 0.55
            + noise(u * 128.0 + lie * 12.0, v * 16.0, 16, 545) * 0.45;
        let tuft = fbm(u * 6.0, v * 6.0, 2, 547, 4);
        let t = hair * 0.45 + tuft * 0.6;
        to8(mix([0.6, 0.55, 0.5], [1.0, 0.98, 0.95], t))
    })
}

/// The night outside: curtains of the northern lights, green below and
/// violet above, over two ranges of snowy peaks, a snowfield and pines.
/// The picture is [`SKY_W`] metres long and [`SKY_H`] high.
fn aurora() -> Pixels {
    image_wh(1024, 512, |u, v| {
        let (s, y) = (u * SKY_W, SKY_TOP - v * SKY_H);
        let mut c = mix([0.03, 0.07, 0.16], [0.006, 0.012, 0.045], smooth(1.4, 4.4, y));
        let star = hash((u * 1024.0) as i32, (v * 512.0) as i32, 551);
        if star > 0.9965 {
            c = mix(c, [0.9, 0.95, 1.0], (star - 0.9965) * 280.0);
        }
        // Three curtains, each hanging from a wavy line: sharp at its foot,
        // fading upwards, striped by its rays.
        let mut glow = [0.0f32; 3];
        for k in 0..3usize {
            let kf = k as f32;
            let foot = [2.0, 2.45, 2.95][k]
                + 0.36 * (s * [0.55, 0.4, 0.7][k] + [0.0, 2.0, 4.2][k]).sin()
                + 0.5 * (fbm(s * 0.3, kf * 3.1 + 0.5, 64, 553, 3) - 0.5);
            let above = y - foot;
            if above > -0.06 {
                let ray = 0.3
                    + 0.7
                        * noise(
                            s * [5.0, 7.0, 4.0][k] + above * 0.25,
                            kf * 5.0,
                            64,
                            555 + k as u32,
                        );
                let tall = [1.25, 1.0, 0.85][k] * (0.5 + noise(s * 0.8, 7.0 + kf, 64, 557));
                let power =
                    smooth(-0.06, 0.05, above) * (-above / tall).exp() * ray * [1.0, 0.8, 0.6][k];
                let hue = mix([0.12, 1.0, 0.48], [0.6, 0.22, 0.95], smooth(0.0, tall * 1.3, above));
                for i in 0..3 {
                    glow[i] += hue[i] * power;
                }
            }
        }
        for i in 0..3 {
            c[i] = 1.0 - (1.0 - c[i]) * (-glow[i] * 1.5).exp();
        }
        // The far range: sharp peaks, their faces lit green by the sky.
        let peak = |f: f32, seed: u32| {
            fbm(s * f, 0.5, 64, seed, 5) + 0.3 * (1.0 - ((s * f * 1.7).fract() - 0.5).abs() * 2.0)
        };
        let far = 1.25 + 0.95 * peak(0.24, 559);
        if y < far {
            let face = smooth(0.42, 0.58, fbm(s * 1.6 + y * 1.3, y * 2.2 - s * 0.4, 64, 561, 4));
            c = mix([0.1, 0.17, 0.3], [0.44, 0.62, 0.74], face * smooth(far - 0.9, far, y));
            c = mix(c, [0.2, 0.5, 0.45], 0.22 * face);
        }
        let near = 0.95 + 0.62 * peak(0.43, 563);
        if y < near {
            let face = smooth(0.4, 0.6, fbm(s * 2.4 - y * 1.1, y * 3.0 + s * 0.6, 64, 565, 4));
            c = mix([0.06, 0.11, 0.22], [0.36, 0.5, 0.66], face * smooth(near - 0.7, near, y));
        }
        // The snowfield, and pines along its far edge.
        let field = 0.98 + 0.1 * fbm(s * 0.5, 2.5, 64, 567, 3);
        if y < field {
            let drift = fbm(s * 0.7, y * 3.0, 64, 569, 4);
            c = mix([0.2, 0.3, 0.46], [0.5, 0.66, 0.8], drift * 0.8 + 0.2 * smooth(field, -1.0, y));
            c = mix(c, [0.25, 0.6, 0.5], 0.12);
        }
        let tree = (s / 0.24).floor();
        let lone = hash(tree as i32, 3, 571);
        if lone > 0.35 {
            let tall = 0.25 + 0.4 * hash(tree as i32, 5, 573);
            let foot = field - 0.12 - 0.25 * hash(tree as i32, 9, 575);
            let up = (y - foot) / tall;
            let across = ((s / 0.24).fract() - 0.5).abs() * 2.0;
            if (0.0..1.0).contains(&up) {
                let tiers = 0.75 + 0.25 * ((1.0 - up) * 5.0).fract();
                if across < (1.0 - up) * 0.8 * tiers || (across < 0.08 && up < 0.2) {
                    c = mix([0.015, 0.04, 0.06], [0.5, 0.64, 0.76], smooth(0.5, 0.9, tiers) * 0.3);
                }
            }
        }
        to8(c)
    })
}

// --- Shapes ----------------------------------------------------------------------

/// A point of wall `w`: `along` it, `y` up, `out` from it into the room.
fn at(w: &Wall, along: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * along + Vec3::Y * y + w.inward * out
}

/// A block on wall `w`: its middle `along` the wall, `y` up and `out` from
/// it, its size along the wall, up and out.
fn wall_block(
    mb: &mut MeshBuilder,
    w: &Wall,
    along: f32,
    y: f32,
    out: f32,
    size: Vec3,
    color: Color,
) {
    let s = w.along.abs() * size.x + Vec3::Y * size.y + w.inward.abs() * size.z;
    mb.cuboid(at(w, along, y, out), s, 0.0, color, 0.8);
}

/// The points of an arch over the opening `a..b` of wall `w`, `out` from
/// it: it springs at `spring` and rises `rise`, drawn `grow` outside its
/// line. With each point, the direction away from the arch's middle.
fn arch(
    w: &Wall,
    (a, b): (f32, f32),
    spring: f32,
    rise: f32,
    grow: f32,
    out: f32,
    n: usize,
) -> Vec<(Vec3, Vec3)> {
    let (mid, half) = ((a + b) / 2.0, (b - a) / 2.0);
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32 * std::f32::consts::PI;
            let dir = (w.along * t.cos() * rise + Vec3::Y * t.sin() * half).normalize_or_zero();
            let p = at(w, mid + half * t.cos(), spring + rise * t.sin(), out);
            (p + dir * grow, dir)
        })
        .collect()
}

/// The wall over an arch: from its line up to `top`.
fn over_arch(mb: &mut MeshBuilder, w: &Wall, span: (f32, f32), spring: f32, rise: f32, top: f32) {
    let line = arch(w, span, spring, rise, 0.0, 0.0, 16);
    for s in line.windows(2) {
        let (p, q) = (s[1].0, s[0].0);
        let up = |p: Vec3, y: f32| vec3(p.x, y, p.z);
        let mid = |p: Vec3| (p.y + top) / 2.0;
        for (lo, hi) in [(None, Some(())), (Some(()), None)] {
            let y0 = |p: Vec3| if lo.is_some() { mid(p) } else { p.y };
            let y1 = |p: Vec3| if hi.is_some() { mid(p) } else { top };
            let quad = [up(p, y0(p)), up(q, y0(q)), up(q, y1(q)), up(p, y1(p))];
            let uv = quad.map(|c| vec2((c - w.start).dot(w.along), -c.y) / 3.2);
            mb.quad(quad, uv, WHITE);
        }
    }
}

/// The inside of an arched opening `deep` behind wall `w`: its two jambs
/// from `y0` up, the soffit of the arch, and its sill if it has one.
fn reveal(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (y0, spring, rise): (f32, f32, f32),
    deep: f32,
    color: Color,
) {
    let back = -w.inward * deep;
    let mut strip = |p: Vec3, q: Vec3, n: Vec3| {
        let uv = |c: Vec3, d: f32| vec2(d, c.y + (c - w.start).dot(w.along)) / 0.8;
        let i = [
            mb.push(p, uv(p, 0.0), n, color),
            mb.push(q, uv(q, 0.0), n, color),
            mb.push(q + back, uv(q, deep), n, color),
            mb.push(p + back, uv(p, deep), n, color),
        ];
        mb.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    };
    let steps = 3;
    for k in 0..steps {
        let y = |k: i32| y0 + (spring - y0) * k as f32 / steps as f32;
        strip(at(w, a, y(k), 0.0), at(w, a, y(k + 1), 0.0), w.along);
        strip(at(w, b, y(k), 0.0), at(w, b, y(k + 1), 0.0), -w.along);
    }
    for s in arch(w, (a, b), spring, rise, 0.0, 0.0, 16).windows(2) {
        strip(s[0].0, s[1].0, -(s[0].1 + s[1].1).normalize_or_zero());
    }
    if y0 > 0.01 {
        strip(at(w, a, y0, 0.0), at(w, b, y0, 0.0), Vec3::Y);
    }
}

/// A moulding round an arch on wall `w`: a band `wide` outside its line,
/// standing `out` from the wall.
fn archivolt(
    mb: &mut MeshBuilder,
    w: &Wall,
    span: (f32, f32),
    (spring, rise): (f32, f32),
    wide: f32,
    out: f32,
    color: Color,
) {
    let inner = arch(w, span, spring, rise, -0.01, out, 16);
    let outer = arch(w, span, spring, rise, wide, out, 16);
    let flat = arch(w, span, spring, rise, wide, 0.0, 16);
    for k in 0..16 {
        let t = |k: usize| k as f32 / 16.0 * 3.0;
        mb.quad(
            [inner[k + 1].0, inner[k].0, outer[k].0, outer[k + 1].0],
            [vec2(t(k + 1), 0.0), vec2(t(k), 0.0), vec2(t(k), 0.2), vec2(t(k + 1), 0.2)],
            color,
        );
        mb.quad(
            [outer[k + 1].0, outer[k].0, flat[k].0, flat[k + 1].0],
            [vec2(t(k + 1), 0.2), vec2(t(k), 0.2), vec2(t(k), 0.3), vec2(t(k + 1), 0.3)],
            color,
        );
    }
}

/// A recess in wall `w` from `a` to `b` along it, between two heights,
/// `deep` behind the wall: its back, its sides, its floor and its ceiling.
fn recess(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (y0, y1): (f32, f32),
    deep: f32,
    cell: f32,
    color: Color,
) {
    let n = |len: f32| (len / cell).ceil().max(1.0) as u32;
    let (wide, tall) = (b - a, y1 - y0);
    let (u, v, o) = (w.along * wide, Vec3::Y * tall, w.inward * deep);
    mb.grid(at(w, a, y0, -deep), u, v, n(wide), n(tall), color, 1.0 / 3.2);
    mb.grid(at(w, a, y0, -deep), v, o, n(tall), n(deep), color, 1.0 / 3.2);
    mb.grid(at(w, b, y0, -deep), o, v, n(deep), n(tall), color, 1.0 / 3.2);
    mb.grid(at(w, a, y1, -deep), u, o, n(wide), n(deep), color, 1.0 / 3.2);
    mb.grid(at(w, a, y0, -deep), o, u, n(deep), n(wide), color, 1.0 / 3.2);
}

/// A rounded shape of radii `r`: a swan's body, a cushion of snow.
fn blob(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|i| {
            let t = i as f32 / rings as f32 * std::f32::consts::PI;
            (-t.cos(), t.sin())
        })
        .collect();
    let first = mb.len();
    mb.lathe(Vec3::ZERO, &profile, segs, color);
    for v in &mut mb.vertices[first..] {
        let n = (v.normal.truncate() / r).normalize_or_zero();
        v.normal = n.extend(0.0);
        v.position = c + v.position * r;
        v.uv *= vec2(2.0, r.y * 2.0);
    }
}

/// A crystal of ice: a six-sided prism `len` long that ends in a point,
/// growing from `base` towards `lean`.
fn crystal(mb: &mut MeshBuilder, base: Vec3, lean: Vec3, len: f32, r: f32, color: Color) {
    let mut one = MeshBuilder::default();
    one.lathe(
        Vec3::ZERO,
        &[(0.0, r * 0.75), (len * 0.1, r), (len * 0.76, r * 0.9), (len, 0.0)],
        6,
        color,
    );
    let turn = Quat::from_rotation_arc(Vec3::Y, lean.normalize_or_zero());
    let first = mb.len() as u16;
    for mut v in one.vertices {
        v.position = base + turn * v.position;
        v.normal = (turn * v.normal.truncate()).extend(0.0);
        mb.vertices.push(v);
    }
    mb.indices.extend(one.indices.iter().map(|i| i + first));
}

/// An icicle hanging from `top`.
fn icicle(mb: &mut MeshBuilder, top: Vec3, len: f32, r: f32, color: Color) {
    let profile = [(0.0, 0.0), (len * 0.45, r * 0.42), (len * 0.85, r * 0.8), (len, r), (len, 0.0)];
    mb.lathe(top - Vec3::Y * len, &profile, 5, color);
}

/// A drift of snow against wall `w` from `a` to `b` along it.
fn drift(mb: &mut MeshBuilder, w: &Wall, (a, b): (f32, f32), seed: u32) {
    const PROFILE: [(f32, f32); 6] =
        [(0.0, 1.0), (0.14, 0.88), (0.34, 0.52), (0.56, 0.2), (0.78, 0.05), (1.0, 0.0)];
    let n = ((b - a) / 0.35).ceil().max(2.0) as u16;
    let first = mb.len() as u16;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let along = a + (b - a) * t;
        let ends = 0.08 + 0.92 * smooth(0.0, 0.3, t.min(1.0 - t));
        let high = (0.12
            + 0.3 * noise(along * 0.8, 0.5, 64, seed)
            + 0.14 * noise(along * 3.1, 1.5, 64, seed))
            * ends;
        let reach = (0.42 + 0.5 * noise(along * 0.6, 3.5, 64, seed + 1)) * (0.45 + 0.55 * ends);
        for (j, &(o, f)) in PROFILE.iter().enumerate() {
            let (o0, f0) = PROFILE[j.saturating_sub(1)];
            let (o1, f1) = PROFILE[(j + 1).min(PROFILE.len() - 1)];
            let normal =
                (w.inward * ((f0 - f1) * high) + Vec3::Y * ((o1 - o0) * reach)).normalize_or_zero();
            let p = at(w, along, high * f + 0.004, o * reach);
            // Blue where it thins out over the ice.
            let k = 0.55 + 0.45 * f.sqrt();
            mb.push(
                p,
                vec2(along, o * reach) * 1.3,
                normal,
                Color::new(k * 0.92, k * 0.97, k.max(0.8), 1.0),
            );
        }
    }
    let rows = PROFILE.len() as u16;
    for i in 0..n {
        for j in 0..rows - 1 {
            let k = first + i * rows + j;
            mb.indices.extend_from_slice(&[k, k + rows, k + rows + 1, k, k + rows + 1, k + 1]);
        }
    }
}

/// A fur lying flat: an oval of radii `r` round `c`, turned by `yaw`.
fn fur_rug(mb: &mut MeshBuilder, c: Vec3, r: Vec2, yaw: f32) {
    let (rings, segs) = (3u16, 18u16);
    let first = mb.len() as u16;
    let turn = Quat::from_rotation_y(yaw);
    for j in 0..=rings {
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            // A ragged outline, like a skin.
            let lobe = 1.0 + 0.1 * (a * 4.0).cos() + 0.05 * (a * 7.0 + 1.0).sin();
            let f = j as f32 / rings as f32 * lobe;
            let flat = vec3(a.cos() * r.x * f, 0.0, a.sin() * r.y * f);
            let k = 1.0 - 0.25 * (j as f32 / rings as f32).powi(3);
            mb.push(c + turn * flat, vec2(flat.x, flat.z) * 1.1, Vec3::Y, Color::new(k, k, k, 1.0));
        }
    }
    for j in 0..rings {
        for i in 0..segs {
            let k = first + j * (segs + 1) + i;
            mb.indices.extend_from_slice(&[k, k + 1, k + segs + 2, k, k + segs + 2, k + segs + 1]);
        }
    }
}

/// A fur thrown over a block: it lies on its top round `top`, `half` its
/// half size along `right` and towards `out`, and hangs `drop` down the
/// front with a ragged edge.
fn fur_throw(
    mb: &mut MeshBuilder,
    top: Vec3,
    right: Vec3,
    out: Vec3,
    half: Vec2,
    drop: f32,
    shade: Color,
) {
    // Across the fur: (towards the front, up, how much the normal faces out).
    let across = [
        (-half.y, 0.022, 0.0),
        (0.0, 0.04, 0.0),
        (half.y, 0.03, 0.3),
        (half.y + 0.035, -0.02, 1.0),
        (half.y + 0.04, -1.0, 1.0),
    ];
    let n = 10u16;
    let first = mb.len() as u16;
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let x = (f * 2.0 - 1.0) * half.x;
        let ragged = 0.72 + 0.28 * hash(i as i32, (top.x * 7.0 + top.z * 3.0) as i32, 585);
        let mut run = 0.0;
        for (j, &(d, y, face)) in across.iter().enumerate() {
            let y = if j == across.len() - 1 { -drop * ragged } else { y };
            run += if j == 0 {
                0.0
            } else {
                (d - across[j - 1].0).abs() + (y - across[j - 1].1).abs() * 0.5
            };
            let normal = (Vec3::Y * (1.0 - face) + out * face).normalize_or_zero();
            let k = if j == across.len() - 1 { 0.82 } else { 1.0 };
            let c = Color::new(shade.r * k, shade.g * k, shade.b * k, 1.0);
            mb.push(top + right * x + out * d + Vec3::Y * y, vec2(x, run) * 1.4, normal, c);
        }
    }
    let rows = across.len() as u16;
    for i in 0..n {
        for j in 0..rows - 1 {
            let k = first + i * rows + j;
            mb.indices.extend_from_slice(&[k, k + rows, k + rows + 1, k, k + rows + 1, k + 1]);
        }
    }
}

/// A candle and its flame, standing at `foot`.
fn candle(wax: &mut MeshBuilder, flames: &mut MeshBuilder, foot: Vec3, tall: f32) {
    wax.lathe(foot, &[(0.0, 0.018), (tall, 0.018), (tall + 0.004, 0.008)], 7, rgb(236, 226, 200));
    let base = foot + Vec3::Y * (tall + 0.012);
    let from = flames.indices.len();
    for (side, color) in [(Vec3::X, rgb(255, 176, 70)), (Vec3::Z, rgb(255, 214, 120))] {
        flames.quad(
            [
                base - side * 0.014,
                base + side * 0.014,
                base + side * 0.004 + Vec3::Y * 0.075,
                base - side * 0.004 + Vec3::Y * 0.075,
            ],
            [Vec2::ZERO; 4],
            color,
        );
    }
    flames.burns(from, Fire::candle(base));
}

/// An iron lantern with a candle in it: its foot is at `foot`.
fn lantern(
    iron: &mut MeshBuilder,
    wax: &mut MeshBuilder,
    flames: &mut MeshBuilder,
    foot: Vec3,
    size: f32,
) {
    let black = rgb(34, 32, 34);
    let (half, tall) = (0.075 * size, 0.24 * size);
    iron.cuboid(
        foot + Vec3::Y * 0.01,
        vec3(2.0 * half + 0.03, 0.02, 2.0 * half + 0.03),
        0.0,
        black,
        1.0,
    );
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let c = foot + vec3(sx * half, 0.02 + tall / 2.0, sz * half);
        iron.cuboid(c, vec3(0.012, tall, 0.012), 0.0, black, 1.0);
    }
    let top = foot + Vec3::Y * (0.02 + tall);
    iron.lathe(
        top,
        &[(0.0, half * 1.7), (0.012, half * 1.7), (0.08 * size, half * 0.4), (0.1 * size, 0.0)],
        4,
        black,
    );
    hoop(iron, top + Vec3::Y * (0.1 * size + 0.02), 0.022, 0.004, 8, black);
    candle(wax, flames, foot + Vec3::Y * 0.02, tall * 0.45);
}

// --- The room --------------------------------------------------------------------

/// What stands in a bay of a wall.
#[derive(Clone, Copy, PartialEq)]
enum Bay {
    /// Blocks of ice, a light frozen inside.
    Solid,
    /// An arched window on the night.
    Window,
    /// A deep arched niche.
    Niche,
    /// Blocks of ice with a recess of shelves.
    Shelves,
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs: u32 = if detailed {
        20
    } else if medium {
        14
    } else {
        10
    };
    let ((blocks_px, floor_px), (sky_px, (carved_px, fur_px))) =
        both(|| both(ice_blocks, ice_floor), || both(aurora, || both(carved_ice, fur)));
    let blocks_tex = Some(kit.texture(blocks_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let sky_tex = Some(kit.texture(sky_px, false));
    let carved_tex = Some(kit.texture(carved_px, true));
    let fur_tex = Some(kit.texture(fur_px, true));
    let snow_tex = Some(kit.texture(snow(), true));
    let glow_tex = Some(kit.texture(crate::textures::glow(), false));

    let ws = walls();
    // What each wall is made of, bay by bay.
    let long = |k: usize| (k as f32 * BAY, (k + 1) as f32 * BAY);
    let plan: [Vec<((f32, f32), Bay)>; 4] = [
        (0..6)
            .map(|k| (long(k), if (1..5).contains(&k) { Bay::Window } else { Bay::Solid }))
            .collect(),
        vec![
            (long(0), Bay::Solid),
            (long(1), Bay::Window),
            ((2.0 * BAY, 4.0 * BAY), Bay::Niche),
            (long(4), Bay::Window),
            (long(5), Bay::Solid),
        ],
        vec![((0.0, 2.2), Bay::Solid), ((2.2, 5.8), Bay::Niche), ((5.8, 8.0), Bay::Solid)],
        vec![((0.0, 2.0), Bay::Solid), ((2.0, 6.0), Bay::Shelves), ((6.0, 8.0), Bay::Solid)],
    ];
    // The lights frozen inside the walls: where, and their colour.
    let cyan = vec3(0.25, 0.85, 1.0);
    let violet = vec3(0.62, 0.42, 1.0);
    let green = vec3(0.25, 1.0, 0.62);
    let mut frozen: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    for (i, w) in ws.iter().enumerate() {
        for (k, &((a, b), bay)) in plan[i].iter().enumerate() {
            let mid = (a + b) / 2.0;
            let hue = [cyan, violet, green][(i + k) % 3];
            match bay {
                Bay::Solid => {
                    frozen.push((at(w, mid - 0.2, 1.0, 0.0), w.inward, hue));
                    frozen.push((
                        at(w, mid + 0.25, 2.2, 0.0),
                        w.inward,
                        [violet, cyan, cyan][(i + k) % 3],
                    ));
                }
                Bay::Niche => frozen.push((at(w, mid, 1.3, -0.5), w.inward, cyan)),
                Bay::Shelves => frozen.push((at(w, mid, 1.8, -0.3), w.inward, cyan)),
                Bay::Window => {}
            }
        }
    }

    // The lamp's clean white light, the frozen lights, the green of the sky
    // through the windows and the vault, and the candles.
    let throne = vec3(-HX + 0.75, 0.0, 0.0);
    let bar_x = HX - 1.15;
    let candles = [
        vec3(-HX + 0.55, 1.62, -1.75),
        vec3(-HX + 0.55, 1.62, 1.75),
        vec3(bar_x, 1.32, -1.45),
        vec3(bar_x, 1.32, 1.45),
        vec3(-HX + 0.55, 0.62, -HZ + 0.6),
        vec3(HX - 0.55, 0.62, -HZ + 0.6),
        vec3(-1.0, 0.7, HZ - 0.5),
        vec3(1.0, 0.7, HZ - 0.5),
    ];
    let mut lights = table_lights(vec3(1.0, 0.99, 0.97), table);
    for &(p, n, hue) in &frozen {
        lights.push(light(p + n * 0.3, hue, 0.5, false));
    }
    for k in 1..5 {
        let x = -HX + (k as f32 + 0.5) * BAY;
        lights.push(light(vec3(x, 2.2, -HZ - 0.9), vec3(0.3, 0.95, 0.62), 0.5, false));
    }
    for x in [-OCULUS, OCULUS] {
        lights.push(light(vec3(x, vault(0.0) + 0.3, 0.0), vec3(0.3, 1.0, 0.66), 2.2, true));
        lights.push(light(vec3(x, 2.2, HZ + 0.9), vec3(0.45, 0.5, 1.0), 0.5, false));
    }
    for p in candles {
        lights.push(light(p + Vec3::Y * 0.1, vec3(1.0, 0.62, 0.26), 0.42, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.115, 0.155, 0.235), table, 2.8);
    let cell = cell(quality);
    lit.occlude_box(throne + Vec3::Y * 0.15, vec3(1.3, 0.3, 1.6));
    lit.occlude_box(vec3(bar_x, 0.52, 0.0), vec3(0.6, 1.04, 3.6));

    // The floor of polished ice.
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
    lit.floor(kit, floor, floor_tex, 0.42, (1.3, 110.0, 0.55));

    // The vault: courses of blocks between carved ribs, with two round
    // openings on the sky.
    let mut carved = MeshBuilder::default();
    let mut blocks = MeshBuilder::default();
    let mut sky = MeshBuilder::default();
    {
        let mut shell = MeshBuilder::default();
        let (r, c) = (OCULUS_R, OCULUS);
        let piece = |shell: &mut MeshBuilder, x0: f32, x1: f32, z0: f32, z1: f32| {
            let n = |len: f32| (len / cell.min(0.4)).ceil().max(1.0) as u32;
            shell.grid(
                vec3(x0, HEIGHT, z0),
                vec3(x1 - x0, 0.0, 0.0),
                vec3(0.0, 0.0, z1 - z0),
                n(x1 - x0),
                n(z1 - z0),
                WHITE,
                1.0,
            );
        };
        piece(&mut shell, -HX, -c - r, -HZ, HZ);
        piece(&mut shell, -c + r, c - r, -HZ, HZ);
        piece(&mut shell, c + r, HX, -HZ, HZ);
        for x in [-c, c] {
            piece(&mut shell, x - r, x + r, -HZ, -r);
            piece(&mut shell, x - r, x + r, r, HZ);
            // Between the square left open and the circle.
            let n = 32;
            for k in 0..n {
                let ang = |k: i32| k as f32 / n as f32 * std::f32::consts::TAU;
                let dir = |a: f32| vec3(a.cos(), 0.0, a.sin());
                let round = |a: f32| vec3(x, HEIGHT, 0.0) + dir(a) * r;
                let square =
                    |a: f32| vec3(x, HEIGHT, 0.0) + dir(a) * (r / a.cos().abs().max(a.sin().abs()));
                let (a0, a1) = (ang(k), ang(k + 1));
                shell.quad([round(a0), round(a1), square(a1), square(a0)], [Vec2::ZERO; 4], WHITE);
            }
        }
        for v in &mut shell.vertices {
            let z = v.position.z;
            v.position.y = vault(z);
            let slope = -RISE * std::f32::consts::FRAC_PI_2 / HZ
                * (z / HZ * std::f32::consts::FRAC_PI_2).sin();
            v.normal = vec3(0.0, -1.0, slope).normalize().extend(0.0);
            v.uv = vec2(v.position.x, z * 1.08) / 3.2;
        }
        lit.shiny(kit, shell, blocks_tex, (0.9, 70.0, 0.4));
        // The well of each opening, a ring round it, and the sky over it.
        for (k, x) in [-c, c].into_iter().enumerate() {
            let n = if medium { 32 } else { 16 };
            let rim = |a: f32, up: f32| {
                let p = vec3(x + a.cos() * r, 0.0, a.sin() * r);
                vec3(p.x, vault(p.z) + up, p.z)
            };
            for j in 0..n {
                let (a0, a1) = (
                    j as f32 / n as f32 * std::f32::consts::TAU,
                    (j + 1) as f32 / n as f32 * std::f32::consts::TAU,
                );
                let (n0, n1) = (-vec3(a0.cos(), 0.0, a0.sin()), -vec3(a1.cos(), 0.0, a1.sin()));
                let pale = rgb(214, 244, 236);
                let i = [
                    carved.push(rim(a0, 0.0), vec2(a0, 0.0), n0, WHITE),
                    carved.push(rim(a1, 0.0), vec2(a1, 0.0), n1, WHITE),
                    carved.push(rim(a1, 0.5), vec2(a1, 0.4), n1, pale),
                    carved.push(rim(a0, 0.5), vec2(a0, 0.4), n0, pale),
                ];
                carved.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                tube(&mut carved, rim(a0, -0.02), rim(a1, -0.02), 0.05, 5, WHITE);
            }
            let y = vault(0.0) + 0.55;
            let u0 = 0.2 + 0.36 * k as f32;
            sky.quad(
                [
                    vec3(x - 1.5, y, -1.5),
                    vec3(x + 1.5, y, -1.5),
                    vec3(x + 1.5, y, 1.5),
                    vec3(x - 1.5, y, 1.5),
                ],
                [vec2(u0, 0.36), vec2(u0 + 0.22, 0.36), vec2(u0 + 0.22, 0.03), vec2(u0, 0.03)],
                WHITE,
            );
        }
        // The ribs of the vault, one on every bay.
        let (wide, deep) = (0.2, 0.16);
        let steps = if medium { 16 } else { 10 };
        for k in 0..=6 {
            let x = -HX + k as f32 * BAY;
            for j in 0..steps {
                let z = |j: i32| -HZ + 2.0 * HZ * j as f32 / steps as f32;
                let (z0, z1) = (z(j), z(j + 1));
                let p = |z: f32, sx: f32, down: f32| vec3(x + sx * wide / 2.0, vault(z) - down, z);
                let uv = |z: f32, t: f32| vec2(z, t) / 0.8;
                carved.quad(
                    [p(z0, -1.0, deep), p(z0, 1.0, deep), p(z1, 1.0, deep), p(z1, -1.0, deep)],
                    [uv(z0, 0.0), uv(z0, wide), uv(z1, wide), uv(z1, 0.0)],
                    WHITE,
                );
                for sx in [-1.0f32, 1.0] {
                    let q = [p(z0, sx, deep), p(z1, sx, deep), p(z1, sx, -0.02), p(z0, sx, -0.02)];
                    let n = Vec3::X * sx;
                    let i = [
                        carved.push(q[0], uv(z0, 0.3), n, WHITE),
                        carved.push(q[1], uv(z1, 0.3), n, WHITE),
                        carved.push(q[2], uv(z1, 0.5), n, WHITE),
                        carved.push(q[3], uv(z0, 0.5), n, WHITE),
                    ];
                    carved.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                }
            }
        }
        // The end walls under the vault.
        for w in &ws[2..] {
            let n = 16;
            for j in 0..n {
                let a = |j: i32| w.length * j as f32 / n as f32;
                let top = |a: f32| {
                    let p = at(w, a, 0.0, 0.0);
                    vec3(p.x, vault(p.z), p.z)
                };
                let q = [
                    at(w, a(j), HEIGHT, 0.0),
                    at(w, a(j + 1), HEIGHT, 0.0),
                    top(a(j + 1)),
                    top(a(j)),
                ];
                let uv = q.map(|c| vec2((c - w.start).dot(w.along), -c.y) / 3.2);
                blocks.quad(q, uv, WHITE);
            }
        }
    }

    // The walls of blocks, their windows and niches, a column on every bay.
    let mut panes = MeshBuilder::default();
    let mut clear = MeshBuilder::default();
    let mut drifts = MeshBuilder::default();
    let column = [
        (0.0, 0.2),
        (0.1, 0.2),
        (0.14, 0.15),
        (0.2, 0.125),
        (SPRING - 0.2, 0.11),
        (SPRING - 0.14, 0.14),
        (SPRING - 0.08, 0.2),
        (SPRING, 0.2),
    ];
    let pale = rgb(226, 244, 252);
    for (i, w) in ws.iter().enumerate() {
        let mut holes: Vec<(f32, f32, f32, f32)> = Vec::new();
        for &((a, b), bay) in &plan[i] {
            let (span, y0, rise) = match bay {
                Bay::Window => ((a + 0.34, b - 0.34), SILL, ARCH),
                Bay::Niche => ((a + 0.4, b - 0.4), 0.0, if i == 1 { 0.75 } else { 0.8 }),
                Bay::Shelves => {
                    holes.push((a + 0.5, b - 0.5, 1.3, 2.3));
                    continue;
                }
                Bay::Solid => continue,
            };
            holes.push((span.0, span.1, y0, HEIGHT));
            over_arch(&mut blocks, w, span, SPRING, rise, HEIGHT);
            archivolt(&mut carved, w, span, (SPRING, rise), 0.13, 0.05, pale);
            if bay == Bay::Window {
                reveal(&mut carved, w, span, (y0, SPRING, rise), 0.24, pale);
                // Its sill with snow on it, bars of ice, a pane of thin ice.
                let mid = (span.0 + span.1) / 2.0;
                wall_block(
                    &mut carved,
                    w,
                    mid,
                    y0 - 0.04,
                    0.02,
                    vec3(span.1 - span.0 + 0.16, 0.08, 0.3),
                    pale,
                );
                blob(
                    &mut drifts,
                    at(w, mid, y0, -0.08),
                    vec3((span.1 - span.0) * 0.46, 0.07, 0.13),
                    8,
                    WHITE,
                );
                wall_block(
                    &mut carved,
                    w,
                    mid,
                    (y0 + SPRING + rise) / 2.0,
                    -0.14,
                    vec3(0.05, SPRING + rise - y0, 0.05),
                    pale,
                );
                wall_block(
                    &mut carved,
                    w,
                    mid,
                    SPRING,
                    -0.14,
                    vec3(span.1 - span.0, 0.05, 0.05),
                    pale,
                );
                let sheen = Color::new(0.7, 0.9, 1.0, 0.1);
                let glass = at(w, mid, SPRING, -0.15);
                let line = arch(w, span, SPRING, rise, 0.0, -0.15, 12);
                for s in line.windows(2) {
                    panes.quad([glass, s[1].0, s[0].0, glass], [Vec2::ZERO; 4], sheen);
                }
                panes.quad(
                    [
                        at(w, span.0, y0, -0.15),
                        at(w, span.1, y0, -0.15),
                        at(w, span.1, SPRING, -0.15),
                        at(w, span.0, SPRING, -0.15),
                    ],
                    [Vec2::ZERO; 4],
                    sheen,
                );
            }
        }
        wall_with_holes(&mut blocks, w, &holes, 0.0, HEIGHT, cell, WHITE, 1.0 / 3.2);
        if i < 2 {
            backdrop(&mut sky, w, SKY_OUT, SKY_TOP - SKY_H, SKY_TOP, i == 1, 1.0);
        }
        // The columns: one in the corner, one between every two bays.
        let mut stands: Vec<f32> = plan[i].iter().skip(1).map(|&((a, _), _)| a).collect();
        stands.push(0.0);
        for a in stands {
            let out = if a == 0.0 { 0.2 } else { 0.17 };
            let base = at(w, a.max(0.2), 0.0, out);
            carved.lathe(base, &column, segs.max(12), WHITE);
            // The impost block the arches rest on, up to the cornice.
            carved.cuboid(base + Vec3::Y * (SPRING + 0.04), vec3(0.44, 0.08, 0.44), 0.0, pale, 1.0);
            carved.cuboid(
                base + Vec3::Y * ((SPRING + 0.08 + HEIGHT) / 2.0),
                vec3(0.24, HEIGHT - SPRING - 0.08, 0.24),
                0.0,
                WHITE,
                1.0,
            );
        }
        // The cornice and its icicles.
        wall_block(
            &mut carved,
            w,
            w.length / 2.0,
            HEIGHT - 0.07,
            0.1,
            vec3(w.length, 0.14, 0.2),
            pale,
        );
        wall_block(
            &mut carved,
            w,
            w.length / 2.0,
            HEIGHT - 0.17,
            0.06,
            vec3(w.length, 0.06, 0.12),
            WHITE,
        );
        let step = if detailed {
            0.2
        } else if medium {
            0.34
        } else {
            0.6
        };
        let mut a = 0.45;
        let mut k = 0;
        while a < w.length - 0.4 {
            let h = hash(k, i as i32, 581);
            let len = 0.1 + 0.42 * h * h + if k % 5 == 0 { 0.12 } else { 0.0 };
            if h > 0.12 {
                icicle(
                    &mut clear,
                    at(w, a, HEIGHT - 0.14, 0.17),
                    len,
                    0.016 + len * 0.045,
                    rgb(206, 236, 250),
                );
            }
            a += step * (0.7 + 0.6 * hash(k, i as i32, 583));
            k += 1;
        }
        // Snow drifted along the foot of the solid bays.
        for &((a, b), bay) in &plan[i] {
            if bay == Bay::Solid || (bay == Bay::Window && medium) {
                drift(&mut drifts, w, (a + 0.25, b - 0.25), 591 + i as u32 * 7);
            }
        }
    }

    // The lights frozen inside the walls, glowing through the ice.
    let mut pools = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();
    for &(p, n, hue) in &frozen {
        let c = Color::new(hue.x, hue.y, hue.z, 0.55);
        pool(&mut pools, p + n * 0.012, n, 1.7, 1.7, c);
        // Those at the back of a niche only light it.
        let open = (HX - p.x.abs()).min(HZ - p.z.abs()) > -0.1;
        if open {
            pool(&mut pools, p + n * 0.016, n, 0.5, 0.5, Color::new(0.9, 1.0, 1.0, 0.55));
            halos.push((p + n * 0.05, 0.5, Color::new(hue.x, hue.y, hue.z, 0.3)));
        }
    }

    // The throne of ice in its niche on the left wall: steps, a seat with
    // a fur, a back of tall crystals, a candle stand on each side.
    let mut furs = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut wax = MeshBuilder::default();
    let mut flames = MeshBuilder::default();
    let mut shine = MeshBuilder::default();
    {
        let w = &ws[2];
        let ((a, b), _) = plan[2][1];
        recess(
            &mut blocks,
            w,
            (a + 0.4, b - 0.4),
            (0.0, SPRING + 0.8),
            0.55,
            cell,
            rgb(226, 240, 255),
        );
        let x = -HX;
        carved.cuboid(vec3(x + 0.55, 0.08, 0.0), vec3(2.2, 0.16, 2.9), 0.0, WHITE, 1.0);
        carved.cuboid(vec3(x + 0.42, 0.24, 0.0), vec3(1.7, 0.16, 2.2), 0.0, pale, 1.0);
        let seat = vec3(x + 0.3, 0.32, 0.0);
        carved.cuboid(seat + vec3(0.0, 0.24, 0.0), vec3(0.8, 0.48, 0.9), 0.0, WHITE, 1.0);
        for sz in [-1.0f32, 1.0] {
            carved.cuboid(seat + vec3(0.0, 0.4, sz * 0.54), vec3(0.8, 0.8, 0.2), 0.0, pale, 1.0);
            tube(
                &mut carved,
                seat + vec3(-0.4, 0.8, sz * 0.54),
                seat + vec3(0.42, 0.8, sz * 0.54),
                0.11,
                10,
                WHITE,
            );
            blob(
                &mut shine,
                seat + vec3(0.44, 0.8, sz * 0.54),
                Vec3::splat(0.13),
                10,
                rgb(190, 232, 250),
            );
        }
        carved.cuboid(seat + vec3(-0.36, 0.7, 0.0), vec3(0.2, 1.4, 1.28), 0.0, WHITE, 1.0);
        carved.cuboid(seat + vec3(-0.36, 1.44, 0.0), vec3(0.26, 0.08, 1.4), 0.0, pale, 1.0);
        // The crystals of its back, the tallest in the middle.
        for (k, (dz, tall, lean)) in [
            (0.0f32, 2.75f32, 0.0f32),
            (-0.26, 2.4, -0.08),
            (0.26, 2.4, 0.08),
            (-0.48, 2.05, -0.2),
            (0.48, 2.05, 0.2),
            (-0.66, 1.6, -0.36),
            (0.66, 1.6, 0.36),
        ]
        .iter()
        .enumerate()
        {
            let base = seat + vec3(-0.5, 0.3, *dz);
            let tone = [rgb(190, 236, 255), rgb(170, 220, 250), rgb(196, 214, 255)][k % 3];
            crystal(&mut shine, base, vec3(0.0, 1.0, *lean), *tall, 0.16 - k as f32 * 0.012, tone);
        }
        // The fur over the seat, hanging down its front.
        let top = seat + vec3(0.02, 0.485, 0.0);
        fur_throw(&mut furs, top, Vec3::Z, Vec3::X, vec2(0.43, 0.38), 0.36, WHITE);
        fur_rug(&mut furs, vec3(x + 2.05, 0.006, 0.0), vec2(0.6, 0.95), 0.0);
        // The candle stands: an iron stem, three arms, three candles.
        for (k, c) in candles[..2].iter().enumerate() {
            let foot = vec3(c.x, 0.0, c.z);
            let black = rgb(34, 32, 34);
            iron.lathe(
                foot,
                &[
                    (0.0, 0.16),
                    (0.03, 0.15),
                    (0.06, 0.03),
                    (1.3, 0.016),
                    (1.34, 0.04),
                    (1.36, 0.016),
                ],
                10,
                black,
            );
            for j in 0..3 {
                let a = j as f32 / 3.0 * std::f32::consts::TAU + k as f32;
                let arm = foot + vec3(a.cos() * 0.16, 1.42, a.sin() * 0.16);
                tube(&mut iron, foot + Vec3::Y * 1.3, arm - Vec3::Y * 0.02, 0.008, 5, black);
                iron.lathe(
                    arm - Vec3::Y * 0.02,
                    &[(0.0, 0.01), (0.015, 0.04), (0.02, 0.04)],
                    8,
                    black,
                );
                candle(&mut wax, &mut flames, arm, 0.16);
            }
            halos.push((*c + Vec3::Y * 0.05, 0.4, Color::new(1.0, 0.68, 0.3, 0.5)));
        }
    }

    // The bar of ice on the right wall: a counter of blocks under a slab,
    // glasses and lanterns on it, bottles on shelves cut in the wall.
    {
        let w = &ws[3];
        let ((a, b), _) = plan[3][1];
        recess(&mut blocks, w, (a + 0.5, b - 0.5), (1.3, 2.3), 0.36, cell, rgb(216, 240, 255));
        wall_block(&mut carved, w, HZ, 1.3, -0.14, vec3(b - a - 0.9, 0.05, 0.4), pale);
        wall_block(&mut carved, w, HZ, 1.8, -0.2, vec3(b - a - 1.0, 0.04, 0.3), pale);
        wall_block(&mut carved, w, HZ, 2.3, 0.02, vec3(b - a - 0.8, 0.07, 0.1), pale);
        // The back of the shelves glows; the bottles stand dark against it.
        let back = at(w, HZ, 1.8, -0.35);
        let (wide, n) = (b - a - 1.0, 8u16);
        let first = flames.len() as u16;
        for j in 0..=2u16 {
            for i in 0..=n {
                let (fu, fv) = (i as f32 / n as f32, j as f32 / 2.0);
                let p = back + w.along * (fu - 0.5) * wide + Vec3::Y * (fv - 0.5);
                let k =
                    0.5 + 0.5 * (fu * std::f32::consts::PI).sin() * (1.0 - 0.5 * (fv - 0.4).abs());
                flames.push(
                    p,
                    Vec2::ZERO,
                    w.inward,
                    Color::new(0.2 + 0.5 * k, 0.5 + 0.45 * k, 0.72 + 0.28 * k, 1.0),
                );
            }
        }
        for j in 0..2u16 {
            for i in 0..n {
                let k = first + j * (n + 1) + i;
                flames.indices.extend_from_slice(&[k, k + 1, k + n + 2, k, k + n + 2, k + n + 1]);
            }
        }
        let rows = if medium {
            vec![(1.325, 9, a + 0.75), (1.82, 7, a + 1.3), (1.325, 6, b - 1.45)]
        } else {
            vec![(1.325, 6, a + 0.9), (1.82, 5, b - 1.6)]
        };
        for (y, n, from) in rows {
            bottles(
                &mut shine,
                at(w, from, y, -0.2),
                w.along,
                n,
                if medium { segs.min(12) } else { 6 },
            );
        }
        blocks.cuboid(vec3(bar_x, 0.5, 0.0), vec3(0.5, 1.0, 3.5), 0.0, WHITE, 1.0 / 3.2);
        carved.cuboid(vec3(bar_x - 0.03, 1.03, 0.0), vec3(0.68, 0.06, 3.7), 0.0, pale, 1.0);
        carved.cuboid(vec3(bar_x - 0.3, 0.05, 0.0), vec3(0.14, 0.1, 3.5), 0.0, pale, 1.0);
        for z in [-0.9f32, 0.9] {
            let p = vec3(bar_x - 0.262, 0.55, z);
            pool(&mut pools, p, -Vec3::X, 1.5, 1.0, Color::new(0.25, 0.85, 1.0, 0.5));
        }
        let top = 1.06;
        for (k, c) in candles[2..4].iter().enumerate() {
            lantern(&mut iron, &mut wax, &mut flames, vec3(c.x, top, c.z), 1.0);
            halos.push((*c + Vec3::Y * 0.02, 0.36, Color::new(1.0, 0.68, 0.3, 0.5)));
            // Glasses in a row beside each lantern.
            if medium {
                for j in 0..4 {
                    let z = c.z + (if k == 0 { 1.0 } else { -1.0 }) * (0.3 + j as f32 * 0.14);
                    let stem = [
                        (0.0, 0.03),
                        (0.004, 0.03),
                        (0.01, 0.005),
                        (0.07, 0.005),
                        (0.085, 0.022),
                        (0.13, 0.036),
                        (0.16, 0.034),
                    ];
                    shine.lathe(
                        vec3(bar_x - 0.12 + (j % 2) as f32 * 0.1, top, z),
                        &stem,
                        10,
                        rgb(210, 236, 250),
                    );
                }
            }
        }
        // A bucket of ice with a bottle in it.
        shine.lathe(
            vec3(bar_x, top, 0.1),
            &[(0.0, 0.07), (0.16, 0.1), (0.17, 0.105), (0.17, 0.09), (0.02, 0.06)],
            segs,
            rgb(200, 226, 244),
        );
        bottles(&mut shine, vec3(bar_x + 0.01, top + 0.03, 0.11), Vec3::Z, 1, 10);
        // Stools: drums of ice with a fur on top.
        for k in 0..4 {
            let c = vec3(bar_x - 0.72, 0.0, -1.35 + k as f32 * 0.9);
            carved.lathe(
                c,
                &[(0.0, 0.2), (0.05, 0.2), (0.1, 0.16), (0.56, 0.16), (0.62, 0.2), (0.66, 0.2)],
                segs,
                WHITE,
            );
            blob(&mut furs, c + Vec3::Y * 0.67, vec3(0.21, 0.045, 0.21), 10, WHITE);
        }
    }

    // Under the windows of the back wall: benches of ice covered with furs.
    for (k, &((a, b), bay)) in plan[0].iter().enumerate() {
        if bay != Bay::Window || (!medium && k % 2 == 0) {
            continue;
        }
        let w = &ws[0];
        let mid = (a + b) / 2.0;
        wall_block(&mut carved, w, mid, 0.21, 0.42, vec3(1.3, 0.42, 0.5), WHITE);
        let top = at(w, mid, 0.425, 0.42);
        let shade = [WHITE, rgb(196, 170, 150), rgb(236, 226, 214), rgb(160, 140, 128)][k % 4];
        fur_throw(&mut furs, top, w.along, w.inward, vec2(0.66, 0.25), 0.3, shade);
    }
    for (c, r, yaw) in [
        (vec3(-2.9, 0.006, -2.95), vec2(0.8, 0.5), 0.2f32),
        (vec3(3.0, 0.006, 2.95), vec2(0.85, 0.52), -0.15),
    ] {
        if medium {
            fur_rug(&mut furs, c, r, yaw);
        }
    }

    // The niche of the front wall: a swan carved of ice on a pedestal,
    // with a lantern on each side.
    {
        let w = &ws[1];
        let ((a, b), _) = plan[1][2];
        recess(
            &mut blocks,
            w,
            (a + 0.4, b - 0.4),
            (0.0, SPRING + 0.75),
            0.6,
            cell,
            rgb(226, 240, 255),
        );
        let foot = vec3(0.0, 0.0, HZ + 0.12);
        carved.cuboid(foot + Vec3::Y * 0.08, vec3(2.3, 0.16, 0.9), 0.0, pale, 1.0);
        carved.cuboid(foot + Vec3::Y * 0.42, vec3(1.0, 0.52, 0.6), 0.0, WHITE, 1.0);
        carved.cuboid(foot + Vec3::Y * 0.71, vec3(1.14, 0.06, 0.72), 0.0, pale, 1.0);
        let base = foot + Vec3::Y * 0.74;
        let ice = rgb(196, 234, 252);
        let s = if detailed { 16 } else { 10 };
        // Its body, breast and tail.
        blob(&mut shine, base + vec3(0.0, 0.19, 0.0), vec3(0.34, 0.19, 0.2), s, ice);
        blob(&mut shine, base + vec3(-0.22, 0.24, 0.0), vec3(0.16, 0.17, 0.16), s, ice);
        crystal(&mut shine, base + vec3(0.22, 0.22, 0.0), vec3(1.0, 0.55, 0.0), 0.28, 0.07, ice);
        // The neck, an S that ends in the head and the bill.
        let neck = [
            vec3(-0.27, 0.3, 0.0),
            vec3(-0.4, 0.44, 0.0),
            vec3(-0.43, 0.6, 0.0),
            vec3(-0.36, 0.74, 0.0),
            vec3(-0.3, 0.86, 0.0),
            vec3(-0.34, 0.97, 0.0),
            vec3(-0.43, 1.0, 0.0),
        ];
        for (k, p) in neck.windows(2).enumerate() {
            let r = 0.07 - k as f32 * 0.006;
            tube(&mut shine, base + p[0], base + p[1], r, 8, ice);
            blob(&mut shine, base + p[1], Vec3::splat(r), 8, ice);
        }
        blob(&mut shine, base + vec3(-0.46, 0.99, 0.0), vec3(0.075, 0.05, 0.048), 8, ice);
        crystal(
            &mut shine,
            base + vec3(-0.5, 0.985, 0.0),
            vec3(-1.0, -0.35, 0.0),
            0.13,
            0.022,
            rgb(255, 196, 120),
        );
        // Its wings, half raised: three feathers each.
        for sz in [-1.0f32, 1.0] {
            for (k, (dx, len)) in [(0.0f32, 0.42f32), (0.12, 0.5), (0.24, 0.44)].iter().enumerate()
            {
                let root = base + vec3(-0.08 + dx * 0.5, 0.22, sz * 0.15);
                let lean = vec3(0.55 + *dx, 0.62 - k as f32 * 0.1, sz * 0.24);
                let first = shine.len();
                crystal(&mut shine, root, lean, *len, 0.085, ice);
                // Feathers are flat: squeeze each across the swan.
                for v in &mut shine.vertices[first..] {
                    v.position.z = root.z + (v.position.z - root.z) * 0.45 + sz * 0.02;
                }
            }
        }
        for c in &candles[6..8] {
            carved.cuboid(vec3(c.x, 0.34, c.z), vec3(0.3, 0.36, 0.3), 0.0, WHITE, 1.0);
            lantern(&mut iron, &mut wax, &mut flames, vec3(c.x, 0.52, c.z), 1.25);
            halos.push((*c + Vec3::Y * 0.02, 0.36, Color::new(1.0, 0.68, 0.3, 0.5)));
        }
    }

    // In the corners: clusters of crystals round a light, and by the back
    // wall two lanterns on blocks of ice.
    for (k, (sx, sz)) in [(-1.0f32, 1.0f32), (1.0, 1.0)].iter().enumerate() {
        let c = vec3(sx * (HX - 0.62), 0.0, sz * (HZ - 0.62));
        let hue = [rgb(170, 236, 255), rgb(206, 190, 255)][k];
        let n = if medium { 8 } else { 5 };
        for j in 0..n {
            let a = j as f32 / n as f32 * std::f32::consts::TAU + k as f32;
            let h = hash(j, k as i32, 593);
            let lean = vec3(a.cos() * (0.25 + 0.5 * h), 1.0, a.sin() * (0.25 + 0.5 * h));
            let foot = c + vec3(a.cos() * 0.16, 0.0, a.sin() * 0.16);
            crystal(
                &mut shine,
                foot,
                lean,
                0.55 + 0.7 * hash(j, k as i32, 595),
                0.07 + 0.05 * h,
                hue,
            );
        }
        crystal(&mut flames, c, Vec3::Y, 1.5, 0.1, rgb(214, 250, 255));
        halos.push((c + Vec3::Y * 0.7, 0.75, Color::new(0.45, 0.9, 1.0, 0.4)));
    }
    for c in &candles[4..6] {
        carved.cuboid(vec3(c.x, 0.2, c.z), vec3(0.46, 0.4, 0.46), 0.0, WHITE, 1.0);
        carved.cuboid(vec3(c.x, 0.42, c.z), vec3(0.54, 0.05, 0.54), 0.0, pale, 1.0);
        lantern(&mut iron, &mut wax, &mut flames, vec3(c.x, 0.445, c.z), 1.35);
        halos.push((*c + Vec3::Y * 0.02, 0.4, Color::new(1.0, 0.68, 0.3, 0.5)));
    }
    // Small flames need a core that reads from far.
    for c in &candles[2..] {
        disc_facing(&mut flames, *c + Vec3::Y * 0.01, Vec3::Y, 0.02, 6, rgb(255, 226, 150));
    }

    lit.shiny(kit, blocks, blocks_tex, (0.9, 70.0, 0.4));
    lit.shiny(kit, carved, carved_tex, (0.5, 50.0, 0.35));
    lit.shiny(kit, shine, None, GLASS);
    lit.shiny(kit, clear, None, GLASS);
    lit.add(kit, drifts, snow_tex);
    lit.add(kit, furs, fur_tex);
    lit.add(kit, iron, None);
    lit.add(kit, wax, None);
    add_glow(kit, flames, None);
    let lights = View { aurora: 1.0, twinkle: 0.3, wide: 2.4, ..View::STILL };
    add_view(kit, sky, sky_tex, lights);
    kit.add(panes, None, Surface::baked(1.0, 200.0, 0.6), Layer::Blended);
    kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    for (p, size, color) in halos {
        kit.glow(p, size, color, false);
    }
}

/// The lamp over the table: a chandelier of ice crystals, a ring of them
/// round each of its three lights, on a bar of frosted silver.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let mut metal = MeshBuilder::default();
    let mut ice = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let silver = rgb(196, 206, 216);
    let bar = LAMP_Y + 0.36;
    let top = vault(0.0) - 0.14;
    let ring = if quality >= Quality::Medium { 12 } else { 8 };
    for (k, x) in lamp_xs(reach).into_iter().enumerate() {
        let c = vec3(x, LAMP_Y, 0.0);
        // Two hoops under the bar; the crystals hang from them.
        for (y, radius, r) in [(0.3f32, 0.17f32, 0.008f32), (0.33, 0.09, 0.006)] {
            let n = if quality >= Quality::High { 20 } else { 12 };
            for j in 0..n {
                let p = |j: i32| {
                    let a = j as f32 / n as f32 * std::f32::consts::TAU;
                    c + vec3(a.cos() * radius, y, a.sin() * radius)
                };
                tube(&mut metal, p(j), p(j + 1), r, 4, silver);
            }
        }
        tube(&mut metal, c + Vec3::Y * 0.3, c + Vec3::Y * (bar - LAMP_Y), 0.008, 6, silver);
        for j in 0..ring {
            let a = j as f32 / ring as f32 * std::f32::consts::TAU;
            let dir = vec3(a.cos(), 0.0, a.sin());
            let len = 0.2 + 0.1 * ((j + k) % 3) as f32 * 0.5;
            crystal(
                &mut ice,
                c + dir * 0.17 + Vec3::Y * 0.3,
                -Vec3::Y,
                len,
                0.022,
                rgb(226, 244, 255),
            );
            if j % 2 == 0 {
                crystal(
                    &mut ice,
                    c + dir * 0.09 + Vec3::Y * 0.33,
                    -Vec3::Y,
                    0.3 + 0.03 * (j % 4) as f32,
                    0.026,
                    rgb(206, 234, 255),
                );
                tube(
                    &mut metal,
                    c + dir * 0.17 + Vec3::Y * 0.3,
                    c + Vec3::Y * 0.33,
                    0.004,
                    4,
                    silver,
                );
            }
        }
        // The light inside: a bright core over a round sheet of frosted ice.
        glow.lathe(
            c + Vec3::Y * 0.05,
            &[(0.0, 0.0), (0.02, 0.045), (0.07, 0.06), (0.13, 0.045), (0.2, 0.012)],
            12,
            rgb(255, 254, 250),
        );
        glow.disc(c + Vec3::Y * 0.004, 0.075, 16, rgb(250, 253, 255));
    }
    // The bar, a row of small crystals along it, and the two chains.
    let half = reach + 0.3;
    metal.cuboid(vec3(0.0, bar, 0.0), vec3(2.0 * half, 0.024, 0.036), 0.0, silver, 1.0);
    let n = ((2.0 * half) / if quality >= Quality::Medium { 0.09 } else { 0.18 }) as i32;
    for j in 0..=n {
        let x = -half + 2.0 * half * j as f32 / n as f32;
        // Longest between the lights, so the row hangs in swags.
        let near = lamp_xs(reach).iter().map(|l| (x - l).abs()).fold(f32::MAX, f32::min);
        let len = 0.07 + 0.12 * (near / (reach * 0.5)).min(1.0) * (0.7 + 0.3 * (j % 2) as f32);
        if near > 0.2 {
            crystal(&mut ice, vec3(x, bar - 0.01, 0.0), -Vec3::Y, len, 0.014, rgb(220, 240, 255));
        }
    }
    for x in [-half * 0.6, half * 0.6] {
        tube(&mut metal, vec3(x, bar, 0.0), vec3(x * 0.35, top, 0.0), 0.005, 5, silver);
    }
    metal.lathe(vec3(0.0, top - 0.03, 0.0), &[(0.0, 0.03), (0.03, 0.12), (0.05, 0.12)], 12, silver);
    kit.add(metal, None, Surface::lit(1.2, 80.0, 0.2, 0.5), Layer::Lamp);
    // The crystals carry the light of the lamp: bright at their points,
    // blue towards the bar, each facet of its own tone.
    for v in &mut ice.vertices {
        let t = ((v.position.y - LAMP_Y) / (bar - LAMP_Y)).clamp(0.0, 1.0);
        let facet = 0.78 + 0.22 * v.normal.truncate().dot(vec3(0.5, 0.2, 0.84)).abs();
        let c = vec3(1.0, 1.0, 1.0).lerp(vec3(0.52, 0.74, 0.92), t) * facet * 255.0;
        v.color = [c.x as u8, c.y as u8, c.z as u8, 255];
    }
    kit.add(ice, None, Surface::baked(1.6, 140.0, 0.7), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba};
    // The wall of ice blocks, lights glowing inside it.
    gradient(wall, rgb(70, 132, 176), rgb(40, 92, 138), 8);
    for (x, y, c) in
        [(0.1f32, 0.62f32, rgba(90, 230, 255, 0.2)), (0.9, 0.56, rgba(170, 130, 255, 0.2))]
    {
        for k in 0..3 {
            draw_circle(
                wall.x + wall.w * x,
                wall.y + wall.h * y,
                wall.h * (0.12 + 0.07 * k as f32),
                c,
            );
        }
    }
    for row in 0..5 {
        let y = wall.y + wall.h * (0.12 + row as f32 * 0.19);
        draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgba(214, 240, 252, 0.5));
        for k in 0..7 {
            let x = wall.x + wall.w * (k as f32 + (row % 2) as f32 * 0.5) / 6.0;
            draw_line(x, y, x, y + wall.h * 0.19, 1.0, rgba(214, 240, 252, 0.4));
        }
    }
    // Three arched windows on the northern lights over snowy peaks.
    for k in 0..3 {
        let cx = wall.x + wall.w * (0.25 + 0.25 * k as f32);
        let (w, top, base) = (wall.w * 0.17, wall.y + wall.h * 0.34, wall.y + wall.h * 0.84);
        let win = Rect::new(cx - w / 2.0, top, w, base - top);
        draw_circle(cx, top, w / 2.0 + 2.0, rgb(216, 240, 250));
        draw_rectangle(win.x - 2.0, top, w + 4.0, win.h + 2.0, rgb(216, 240, 250));
        draw_circle(cx, top, w / 2.0, rgb(8, 16, 44));
        gradient(win, rgb(8, 16, 44), rgb(20, 44, 84), 5);
        // The curtains of light: green below, violet above.
        for j in 0..5 {
            let x = win.x + w * (j as f32 + 0.5) / 5.0;
            let lift = ((j + k * 2) % 3) as f32 * 0.07;
            let y = top + win.h * (0.18 + lift);
            draw_line(x, y - win.h * 0.32, x, y - win.h * 0.1, w / 5.0, rgba(150, 90, 240, 0.3));
            draw_line(x, y - win.h * 0.12, x, y + win.h * 0.14, w / 5.0, rgba(70, 250, 150, 0.6));
        }
        let peak = vec2(cx + w * (k as f32 - 1.0) * 0.15, top + win.h * 0.5);
        draw_triangle(vec2(win.x, base), peak, vec2(win.x + w, base), rgb(120, 160, 200));
        draw_triangle(
            vec2(peak.x - w * 0.12, peak.y + win.h * 0.14),
            peak,
            vec2(peak.x + w * 0.1, peak.y + win.h * 0.12),
            rgb(226, 240, 250),
        );
        draw_line(cx, top - w / 2.0, cx, base, 1.5, rgb(216, 240, 250));
    }
    // The cornice with its icicles, and a column at each end.
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.1, rgb(226, 244, 252));
    for k in 0..22 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 22.0;
        let len = wall.h * (0.05 + 0.1 * ((k * 7 % 5) as f32 / 4.0));
        draw_triangle(
            vec2(x - 1.6, wall.y + wall.h * 0.1),
            vec2(x + 1.6, wall.y + wall.h * 0.1),
            vec2(x, wall.y + wall.h * 0.1 + len),
            rgb(214, 240, 252),
        );
    }
    for x in [0.0f32, 1.0] {
        let cx = wall.x + 5.0 + (wall.w - 10.0) * x;
        draw_rectangle(cx - 5.0, wall.y + wall.h * 0.1, 10.0, wall.h * 0.9, rgb(150, 200, 228));
        draw_rectangle(cx - 1.5, wall.y + wall.h * 0.1, 2.0, wall.h * 0.9, rgb(214, 240, 250));
    }
    // A candle lantern: the one warm light.
    let c = vec2(wall.x + wall.w * 0.9, wall.y + wall.h * 0.88);
    draw_circle(c.x, c.y, wall.h * 0.16, rgba(255, 170, 70, 0.22));
    draw_rectangle(c.x - 3.0, c.y - 5.0, 6.0, 10.0, rgb(30, 28, 30));
    draw_rectangle(c.x - 1.5, c.y - 3.5, 3.0, 6.0, rgb(255, 196, 96));
    // The floor of polished ice: the windows mirrored in it, snow at the wall.
    gradient(floor, rgb(84, 150, 186), rgb(30, 70, 104), 6);
    for k in 0..3 {
        let cx = floor.x + floor.w * (0.25 + 0.25 * k as f32);
        quad(
            vec2(cx - floor.w * 0.07, floor.y),
            vec2(cx + floor.w * 0.07, floor.y),
            vec2(cx + floor.w * 0.1, floor.y + floor.h * 0.6),
            vec2(cx - floor.w * 0.1, floor.y + floor.h * 0.6),
            rgba(90, 240, 170, 0.12),
        );
    }
    for k in 0..4 {
        let (x0, x1) = (
            floor.x + floor.w * (0.1 + 0.27 * k as f32),
            floor.x + floor.w * (0.02 + 0.32 * k as f32),
        );
        draw_line(x0, floor.y, x1, floor.y + floor.h, 1.0, rgba(220, 244, 252, 0.35));
    }
    crate::paint::draw_ellipse(
        floor.x + floor.w * 0.16,
        floor.y + 1.0,
        floor.w * 0.14,
        4.0,
        rgb(236, 246, 255),
    );
    crate::paint::draw_ellipse(
        floor.x + floor.w * 0.85,
        floor.y + 1.0,
        floor.w * 0.12,
        3.5,
        rgb(236, 246, 255),
    );
    // The chandelier of crystals over the table.
    let c = vec2(table_c.x, wall.y + wall.h * 0.5);
    for sx in [-1.0f32, 1.0] {
        draw_line(
            c.x + sx * table_w * 0.2,
            c.y,
            c.x + sx * table_w * 0.06,
            wall.y,
            1.0,
            rgb(200, 210, 220),
        );
    }
    draw_rectangle(c.x - table_w * 0.34, c.y - 1.0, table_w * 0.68, 2.0, rgb(206, 216, 226));
    for k in 0..15 {
        let x = c.x - table_w * 0.32 + table_w * 0.64 * k as f32 / 14.0;
        let len = wall.h * (0.08 + 0.1 * (1.0 - ((k % 7) as f32 - 3.0).abs() / 3.0));
        draw_triangle(
            vec2(x - 1.8, c.y + 1.0),
            vec2(x + 1.8, c.y + 1.0),
            vec2(x, c.y + 1.0 + len),
            rgb(226, 246, 255),
        );
    }
    for k in -1..=1 {
        let x = c.x + k as f32 * table_w * 0.22;
        draw_circle(x, c.y + wall.h * 0.09, wall.h * 0.1, rgba(255, 255, 255, 0.2));
        draw_circle(x, c.y + wall.h * 0.09, 2.6, rgb(255, 255, 255));
    }
}
