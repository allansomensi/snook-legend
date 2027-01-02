//! Grand library: a grand old library: two storeys of bookshelves, rolling
//! ladders, a gallery, a globe, green reading lamps.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! The room is higher than the other halls (the cameras stay under 2.8 m,
//! so the gallery's deck starts above that). Three walls are oak bookcases
//! on two storeys with a gallery between them, reached by a spiral stair in
//! a corner; the fourth has a tall arched window on a rainy dusk between
//! bookcases as high as the room. A great globe stands before the window.

use std::f32::consts::{PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{image_wh, image_wh_smooth, mix, to8};
use crate::halls::add_view;
use crate::halls::{
    BRASS, LEATHER, Lighting, SATIN, VARNISH, Wall, add_glow, band, cell, cushion, lamp_xs, light,
    rgb, shaft, smooth, table_lights, walls,
};
use crate::living::View;
use crate::more_halls::{both, wall_box};
use crate::room::{HEIGHT, HX, HZ, disc_facing, hoop, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.3;

/// The coffered ceiling's height.
const CEIL: f32 = 4.9;
/// The gallery's floor, and how thick its deck is.
const DECK: f32 = 2.96;
const DECK_T: f32 = 0.12;
/// How far the gallery stands out from the walls.
const GALLERY: f32 = 0.85;
/// How deep the bookcases are.
const CASE: f32 = 0.36;
/// The plinth under the lower bookcases, and the pitch of their shelves.
const PLINTH: f32 = 0.16;
const ROW: f32 = 0.42;
/// The plinth and the shelves of the bookcases on the gallery.
const UP_PLINTH: f32 = DECK + 0.1;
const UP_ROW: f32 = 0.38;
/// The width of the uprights between two bays of shelves.
const POST: f32 = 0.11;
/// How wide the book texture is on the shelves (it holds four shelves).
const BOOK_TILE: f32 = 1.28;
/// The arched window: its half width, its sill and where its arch springs.
const WIN_HALF: f32 = 1.2;
const WIN_SILL: f32 = 0.95;
const WIN_SPRING: f32 = 3.3;

/// Oak, as the vertex colour of what wears the wood texture.
const OAK: Color = Color::new(0.86, 0.78, 0.7, 1.0);
const OAK_DARK: Color = Color::new(0.6, 0.52, 0.46, 1.0);
const BRASS_C: Color = Color::new(0.83, 0.64, 0.28, 1.0);
const IRON: Color = Color::new(0.1, 0.1, 0.11, 1.0);
const MARBLE: Color = Color::new(0.9, 0.88, 0.83, 1.0);
const GREEN_GLASS: Color = Color::new(0.05, 0.5, 0.29, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.1, 0.075, 0.05)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.19, Color::new(1.0, 0.9, 0.7, 1.0))
}

// --- Baked light ---------------------------------------------------------------

/// The hall's light for a room higher than the others: [`Lighting::at`]
/// darkens everything near the usual ceiling's height, which here is the
/// middle of the walls, so that share is taken out and put back under this
/// hall's own ceiling.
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
        let new = 0.55 + 0.45 * low.min(smooth(0.0, 0.35, CEIL - p.y));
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

/// A flat face of four corners whose normal is made to point along `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
    mb.quad_world_uv(p, color, 1.0);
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
        tube(mb, p(k), p(k + 1), r, 6, color);
    }
}

/// A trough of glass, open below (a banker's lamp's shade): half an
/// ellipse `half` wide and `rise` high, `len` long along `axis`. The
/// outside is lit from within (darker on top), the inside glows white.
#[allow(clippy::too_many_arguments)]
fn trough(
    out: &mut MeshBuilder,
    c: Vec3,
    axis: Vec3,
    len: f32,
    half: f32,
    rise: f32,
    segs: u32,
    glass: Color,
) {
    let side = axis.cross(Vec3::Y).normalize_or_zero();
    let p = |a: f32, s: f32| {
        c + axis * s * len / 2.0 + side * a.cos() * half + Vec3::Y * a.sin() * rise
    };
    let shade = |a: f32| tone(glass, 1.4 - 0.8 * a.sin());
    let white = Color::new(1.0, 0.97, 0.86, 1.0);
    for k in 0..segs {
        let (a0, a1) = (k as f32 / segs as f32 * PI, (k + 1) as f32 / segs as f32 * PI);
        let n = |a: f32| (side * a.cos() / half + Vec3::Y * a.sin() / rise).normalize_or_zero();
        let i = [
            out.push(p(a0, -1.0), Vec2::ZERO, n(a0), shade(a0)),
            out.push(p(a0, 1.0), Vec2::ZERO, n(a0), shade(a0)),
            out.push(p(a1, 1.0), Vec2::ZERO, n(a1), shade(a1)),
            out.push(p(a1, -1.0), Vec2::ZERO, n(a1), shade(a1)),
        ];
        out.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        // The inside, a little smaller, glowing.
        let q = |a: f32, s: f32| p(a, s * 0.98) - n(a) * 0.004;
        out.quad([q(a0, 1.0), q(a0, -1.0), q(a1, -1.0), q(a1, 1.0)], [Vec2::ZERO; 4], white);
        // The two ends.
        for s in [-1.0f32, 1.0] {
            let m = c + axis * s * len / 2.0;
            let i = [
                out.push(m, Vec2::ZERO, axis * s, shade(0.0)),
                out.push(p(a0, s), Vec2::ZERO, axis * s, shade(a0)),
                out.push(p(a1, s), Vec2::ZERO, axis * s, shade(a1)),
            ];
            out.indices.extend_from_slice(&i);
        }
    }
}

/// A banker's lamp standing at `at`: a brass foot and stem, a green glass
/// shade along `axis`.
fn bankers_lamp(brass: &mut MeshBuilder, glow: &mut MeshBuilder, at: Vec3, axis: Vec3, segs: u32) {
    brass.lathe(
        at,
        &[
            (0.0, 0.085),
            (0.012, 0.085),
            (0.022, 0.05),
            (0.035, 0.016),
            (0.27, 0.012),
            (0.285, 0.02),
        ],
        segs,
        BRASS_C,
    );
    let top = at + Vec3::Y * 0.29;
    tube(brass, top - axis * 0.11, top + axis * 0.11, 0.008, 6, BRASS_C);
    trough(glow, top - Vec3::Y * 0.012, axis, 0.25, 0.07, 0.062, segs.min(8), GREEN_GLASS);
}

/// A marble bust on its socle, standing at `at` and looking along `facing`
/// (an axis of the room): shoulders cut off square below, a neck, a head
/// with its nose, brow and hair.
fn bust(mb: &mut MeshBuilder, at: Vec3, facing: Vec3, segs: u32) {
    let segs = segs.min(12);
    mb.lathe(
        at,
        &[(0.0, 0.1), (0.02, 0.105), (0.045, 0.08), (0.1, 0.062), (0.12, 0.09), (0.13, 0.0)],
        segs,
        MARBLE,
    );
    // The chest and shoulders are turned round, then pressed flat from
    // front to back.
    let first = mb.len();
    mb.lathe(
        at + Vec3::Y * 0.12,
        &[
            (0.0, 0.1),
            (0.05, 0.15),
            (0.13, 0.215),
            (0.19, 0.21),
            (0.225, 0.15),
            (0.25, 0.075),
            (0.33, 0.058),
            (0.36, 0.062),
        ],
        segs,
        MARBLE,
    );
    let flat = Vec3::ONE - facing.abs() * 0.42;
    for v in &mut mb.vertices[first..] {
        v.position = at + (v.position - at) * flat;
    }
    let head = at + Vec3::Y * 0.56;
    let side = Vec3::Y.cross(facing);
    ball(mb, head, vec3(0.08, 0.105, 0.08) + facing.abs() * 0.012, segs, MARBLE);
    // The jaw, the nose, the brow, and the hair swept back.
    ball(
        mb,
        head + facing * 0.02 - Vec3::Y * 0.055,
        vec3(0.062, 0.06, 0.062) + facing.abs() * 0.012,
        segs.min(10),
        MARBLE,
    );
    let nose = head + facing * 0.092 - Vec3::Y * 0.012;
    ball(mb, nose, Vec3::splat(0.016) + Vec3::Y * 0.016, 6, MARBLE);
    ball(
        mb,
        head + facing * 0.062 + Vec3::Y * 0.03,
        side.abs() * 0.058 + Vec3::splat(0.022),
        6,
        MARBLE,
    );
    ball(
        mb,
        head - facing * 0.02 + Vec3::Y * 0.035,
        vec3(0.088, 0.09, 0.088) + facing.abs() * 0.01,
        segs,
        tone(MARBLE, 0.9),
    );
}

/// A square pedestal `h` high standing at `at`.
fn pedestal(mb: &mut MeshBuilder, at: Vec3, h: f32, color: Color) {
    mb.cuboid(at + Vec3::Y * 0.05, vec3(0.4, 0.1, 0.4), 0.0, color, 1.0);
    mb.cuboid(at + Vec3::Y * (h / 2.0), vec3(0.3, h - 0.02, 0.3), 0.0, color, 1.0);
    mb.cuboid(at + Vec3::Y * (h - 0.04), vec3(0.38, 0.08, 0.38), 0.0, color, 1.0);
}

/// A pile of books lying flat at `at`, `count` high.
fn book_pile(mb: &mut MeshBuilder, at: Vec3, count: usize, seed: i32) {
    let colors =
        [rgb(120, 34, 28), rgb(30, 50, 96), rgb(34, 84, 50), rgb(150, 110, 60), rgb(70, 40, 24)];
    let mut y = at.y;
    for k in 0..count {
        let h = 0.035 + hash(seed, k as i32, 61) * 0.03;
        let size =
            vec3(0.2 + hash(seed, k as i32, 62) * 0.06, h, 0.27 + hash(seed, k as i32, 63) * 0.06);
        let yaw = (hash(seed, k as i32, 64) - 0.5) * 0.7;
        let c = vec3(at.x, y + h / 2.0, at.z);
        mb.cuboid(c, size, yaw, colors[(seed as usize + k * 3) % colors.len()], 1.0);
        // The block of pages shows on three sides.
        mb.cuboid(
            c + Quat::from_rotation_y(yaw) * vec3(0.006, 0.0, 0.0),
            size * vec3(1.0, 0.72, 0.96),
            yaw,
            rgb(226, 214, 186),
            1.0,
        );
        y += h;
    }
}

/// A library chair with a leather seat, standing at `at`; `yaw` 0 faces +Z.
fn chair(wood: &mut MeshBuilder, leather: &mut MeshBuilder, at: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let top = if sz < 0.0 { 0.95 } else { 0.44 };
        wood.cuboid(p(sx * 0.2, top / 2.0, sz * 0.2), vec3(0.04, top, 0.04), yaw, OAK_DARK, 1.0);
    }
    wood.cuboid(p(0.0, 0.42, 0.0), vec3(0.46, 0.05, 0.46), yaw, OAK_DARK, 1.0);
    leather.cuboid(p(0.0, 0.46, 0.01), vec3(0.4, 0.04, 0.4), yaw, rgb(96, 36, 26), 1.0);
    // The back: a top rail, a splat of leather.
    wood.cuboid(p(0.0, 0.92, -0.2), vec3(0.44, 0.07, 0.035), yaw, OAK_DARK, 1.0);
    leather.cuboid(p(0.0, 0.72, -0.2), vec3(0.3, 0.3, 0.025), yaw, rgb(96, 36, 26), 1.0);
}

/// A wing chair in oxblood leather standing at `at`; `yaw` 0 faces +Z.
fn armchair(leather: &mut MeshBuilder, wood: &mut MeshBuilder, at: Vec3, yaw: f32) {
    let rot = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + rot * vec3(x, y, z);
    let hide = Color::new(0.44, 0.13, 0.1, 1.0);
    let dark = tone(hide, 0.72);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        wood.lathe(
            p(sx * 0.33, 0.0, sz * 0.32),
            &[(0.0, 0.022), (0.05, 0.03), (0.13, 0.04)],
            8,
            OAK_DARK,
        );
    }
    leather.cuboid(p(0.0, 0.25, 0.0), vec3(0.82, 0.24, 0.8), yaw, dark, 1.0);
    cushion(leather, p(0.0, 0.43, 0.06), vec3(0.56, 0.14, 0.62), yaw, hide);
    // The arms, rolled over, a round face at the front of each.
    for sx in [-1.0f32, 1.0] {
        leather.cuboid(p(sx * 0.35, 0.47, 0.02), vec3(0.14, 0.22, 0.76), yaw, hide, 1.0);
        tube(leather, p(sx * 0.35, 0.6, -0.36), p(sx * 0.35, 0.6, 0.4), 0.09, 12, hide);
        disc_facing(leather, p(sx * 0.35, 0.6, 0.4), rot * Vec3::Z, 0.09, 12, dark);
        // The wings at either side of the head.
        leather.cuboid(p(sx * 0.36, 0.92, -0.22), vec3(0.09, 0.5, 0.26), yaw, hide, 1.0);
        tube(leather, p(sx * 0.36, 0.68, -0.09), p(sx * 0.36, 1.17, -0.09), 0.045, 8, hide);
    }
    // The back, rounded over the top, buttoned in a diamond pattern.
    leather.cuboid(p(0.0, 0.77, -0.33), vec3(0.8, 0.8, 0.15), yaw, hide, 1.0);
    tube(leather, p(-0.4, 1.17, -0.33), p(0.4, 1.17, -0.33), 0.075, 10, hide);
    for row in 0..4 {
        for k in 0..4 {
            let x = -0.21 + k as f32 * 0.14 + if row % 2 == 0 { 0.0 } else { 0.07 };
            if x > 0.27 {
                continue;
            }
            disc_facing(
                leather,
                p(x, 0.62 + row as f32 * 0.14, -0.253),
                rot * Vec3::Z,
                0.013,
                6,
                tone(hide, 0.45),
            );
        }
    }
}

/// A rolling ladder on the bookcases of the wall `w`, `along` metres along
/// it: it leans from the floor to the brass rail at height `top`.
fn ladder(
    wood: &mut MeshBuilder,
    brass: &mut MeshBuilder,
    w: &Wall,
    along: f32,
    top: f32,
    lean: f32,
) {
    let at = |side: f32, t: f32| {
        w.start
            + w.along * (along + side * 0.21)
            + w.inward * (CASE + 0.07 + lean * (1.0 - t))
            + Vec3::Y * (0.07 + (top - 0.07) * t)
    };
    for side in [-1.0f32, 1.0] {
        tube(wood, at(side, 0.0), at(side, 1.02), 0.024, 8, OAK);
        // A wheel under each stile, a hook over the rail.
        let foot = at(side, 0.0) - Vec3::Y * 0.02;
        tube(brass, foot - w.along * 0.015, foot + w.along * 0.015, 0.05, 10, BRASS_C);
        disc_facing(brass, foot + w.along * 0.015, w.along, 0.05, 10, BRASS_C);
        disc_facing(brass, foot - w.along * 0.015, -w.along, 0.05, 10, BRASS_C);
        tube(
            brass,
            at(side, 1.0),
            at(side, 1.0) - w.inward * 0.07 + Vec3::Y * 0.03,
            0.012,
            6,
            BRASS_C,
        );
    }
    let rungs = ((top - 0.3) / 0.27) as i32;
    for k in 1..=rungs {
        let t = k as f32 / (rungs + 1) as f32;
        tube(wood, at(-1.0, t), at(1.0, t), 0.016, 6, OAK);
    }
}

/// The face of a bay of shelves: the books of `rows` shelves from `y0` up,
/// from `a` to `b` along the wall, standing back from the bookcase's front.
#[allow(clippy::too_many_arguments)]
fn shelf_face(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    y0: f32,
    rows: u32,
    row: f32,
    cell: f32,
    seed: i32,
) {
    let h = rows as f32 * row;
    let first = mb.len();
    mb.grid(
        w.start + w.along * a + w.inward * (CASE - 0.07) + Vec3::Y * y0,
        w.along * (b - a),
        Vec3::Y * h,
        ((b - a) / cell).ceil().max(1.0) as u32,
        (h / cell).ceil().max(1.0) as u32,
        WHITE,
        1.0,
    );
    // Every bay starts elsewhere in the texture, so no two look the same.
    let du = hash(seed, 3, 91);
    let dv = (hash(seed, 5, 91) * 4.0).floor() / 4.0;
    for v in &mut mb.vertices[first..] {
        let along = (v.position - w.start).dot(w.along) - a;
        v.uv = vec2(along / BOOK_TILE + du, dv - (v.position.y - y0) / (row * 4.0));
    }
}

/// The front edges of the shelves of a bay (High, Ultra): they stand out
/// from the books.
fn shelf_lips(mb: &mut MeshBuilder, w: &Wall, (a, b): (f32, f32), y0: f32, rows: u32, row: f32) {
    for j in 0..rows {
        let y = y0 + j as f32 * row;
        let p =
            |along: f32, y: f32, out: f32| w.start + w.along * along + w.inward * out + Vec3::Y * y;
        let (back, front) = (CASE - 0.07, CASE - 0.015);
        face(
            mb,
            [p(a, y, front), p(b, y, front), p(b, y + 0.03, front), p(a, y + 0.03, front)],
            w.inward,
            OAK,
        );
        if y < 1.6 {
            face(
                mb,
                [
                    p(a, y + 0.03, back),
                    p(b, y + 0.03, back),
                    p(b, y + 0.03, front),
                    p(a, y + 0.03, front),
                ],
                Vec3::Y,
                OAK,
            );
        } else {
            face(
                mb,
                [p(a, y, back), p(b, y, back), p(b, y, front), p(a, y, front)],
                -Vec3::Y,
                OAK_DARK,
            );
        }
    }
}

/// The front of a rail of a bookcase (a plinth, a frieze) between two
/// uprights, from `a` to `b` along the wall and between two heights, with
/// its top (`cap` 1) or its underside (`cap` -1) back to the books.
fn rail_face(
    mb: &mut MeshBuilder,
    w: &Wall,
    (a, b): (f32, f32),
    (y0, y1): (f32, f32),
    cap: i8,
    color: Color,
) {
    let p = |along: f32, y: f32, out: f32| w.start + w.along * along + w.inward * out + Vec3::Y * y;
    let (a, b) = (a - POST / 2.0, b + POST / 2.0);
    let (back, front) = (CASE - 0.07, CASE + 0.02);
    face(mb, [p(a, y0, front), p(b, y0, front), p(b, y1, front), p(a, y1, front)], w.inward, color);
    if cap != 0 {
        let y = if cap > 0 { y1 } else { y0 };
        let q = [p(a, y, back), p(b, y, back), p(b, y, front), p(a, y, front)];
        face(mb, q, Vec3::Y * cap as f32, color);
    }
}

/// An upright of a bookcase: its front and its two sides, `half` wide
/// either side of `along`, standing `out` from the wall.
fn upright(
    mb: &mut MeshBuilder,
    w: &Wall,
    along: f32,
    (y0, y1): (f32, f32),
    half: f32,
    out: f32,
    color: Color,
) {
    let p = |s: f32, y: f32, o: f32| {
        w.start + w.along * (along + s * half) + w.inward * o + Vec3::Y * y
    };
    let back = CASE - 0.08;
    face(
        mb,
        [p(-1.0, y0, out), p(1.0, y0, out), p(1.0, y1, out), p(-1.0, y1, out)],
        w.inward,
        color,
    );
    for s in [-1.0f32, 1.0] {
        face(
            mb,
            [p(s, y0, back), p(s, y0, out), p(s, y1, out), p(s, y1, back)],
            w.along * s,
            color,
        );
    }
}

/// How many bays of shelves fit a wall `len` long between its two corner
/// posts, and how wide each is.
fn bays(len: f32) -> (usize, f32) {
    let n = ((len - 2.0 * CASE) / 1.2).round().max(1.0) as usize;
    (n, (len - 2.0 * CASE) / n as f32)
}

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let segs = if detailed { 16 } else { 10 };
    let ((books_px, floor_px), (carpet_px, view_px)) =
        both(|| both(books, parquet), || both(carpet, dusk));
    let books_tex = Some(kit.texture(books_px, true));
    let floor_tex = Some(kit.texture(floor_px, true));
    let carpet_tex = Some(kit.texture(carpet_px, false));
    let view_tex = Some(kit.texture(view_px, false));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.62, 0.42, 0.23], [0.3, 0.17, 0.08], 811), true));
    let coffer_tex = Some(kit.texture(coffer(), true));
    let globe_tex = Some(kit.texture(globe_map(), true));

    let ws = walls();
    let c = cell(quality);

    // Where the lights are: two chandeliers under the ceiling, a brass
    // picture light under the gallery over every other upright, the green
    // lamps on the tables, the dusk in the window.
    let chandeliers = [vec3(-3.67, 3.85, 0.0), vec3(3.67, 3.85, 0.0)];
    let mut picture_lights: Vec<(usize, f32)> = Vec::new();
    for (wi, w) in ws.iter().enumerate().take(3) {
        let (n, width) = bays(w.length);
        for k in (1..n).step_by(2) {
            picture_lights.push((wi, CASE + k as f32 * width));
        }
    }
    let desk = vec3(-3.95, 0.78, -0.3);
    let side_table = vec3(3.95, 0.62, -2.85);
    let catalogue = (HX - 2.9, 1.8);
    let green_lamps = [
        (desk + vec3(0.0, 0.0, -0.6), Vec3::Z),
        (desk + vec3(0.0, 0.0, 0.6), Vec3::Z),
        (side_table, Vec3::X),
        (vec3(2.3, 1.32, HZ - CASE - 0.25), Vec3::X),
    ];
    let mut lights = table_lights(vec3(1.0, 0.9, 0.72), table);
    for p in chandeliers {
        lights.push(light(p, vec3(1.0, 0.8, 0.52), 1.5, false));
    }
    for &(wi, along) in &picture_lights {
        let w = &ws[wi];
        let p = w.start + w.along * along + w.inward * (CASE + 0.42) + Vec3::Y * 2.5;
        lights.push(light(p, vec3(1.0, 0.74, 0.42), 0.42, false));
    }
    for (p, _) in green_lamps {
        lights.push(light(p + Vec3::Y * 0.2, vec3(0.7, 1.0, 0.62), 0.22, false));
    }
    lights.push(light(vec3(HX + 0.6, 2.4, 0.0), vec3(0.42, 0.55, 1.0), 1.5, false));
    lights.push(light(vec3(HX - 1.4, 3.6, 0.0), vec3(0.42, 0.55, 1.0), 0.5, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.25, 0.21, 0.18), table, 3.3);
    // The gallery's decks keep the chandeliers' light from what is below.
    lit.occlude(vec3(-HX, DECK - DECK_T, -HZ), vec3(HX, DECK, -HZ + GALLERY));
    lit.occlude(vec3(-HX, DECK - DECK_T, HZ - GALLERY), vec3(HX, DECK, HZ));
    lit.occlude(vec3(-HX, DECK - DECK_T, -HZ), vec3(-HX + GALLERY, DECK, HZ));
    lit.occlude_box(vec3(desk.x, 0.4, desk.z), vec3(0.9, 0.8, 2.2));
    let bake = Bake { lit: &lit, gloss: detailed };

    let mut oak = MeshBuilder::default();
    let mut shelves = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut iron = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let mut leather = MeshBuilder::default();
    let mut cloth = MeshBuilder::default();
    let mut marble = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut halos: Vec<(Vec3, f32, Color)> = Vec::new();

    // The floor: herringbone oak laid on the diagonal.
    let mut floor = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / c) as u32, (2.0 * HZ / c) as u32);
    floor.grid(
        vec3(-HX, 0.0, HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * HZ),
        nx,
        nz,
        WHITE,
        1.0,
    );
    for v in &mut floor.vertices {
        v.uv = vec2(v.position.x + v.position.z, v.position.x - v.position.z) * 0.49;
    }
    lit.floor(kit, floor, floor_tex, 0.14, (0.4, 50.0, 0.25));

    // The carpet under the table, a little larger than the clear floor.
    let mut rug = MeshBuilder::default();
    let (rx, rz) = (3.3f32, 2.3f32);
    rug.grid(
        vec3(-rx, 0.005, rz),
        vec3(2.0 * rx, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * rz),
        22,
        16,
        WHITE,
        1.0,
    );
    for v in &mut rug.vertices {
        v.uv = vec2((v.position.x + rx) / (2.0 * rx), (v.position.z + rz) / (2.0 * rz));
    }
    bake.put(kit, rug, carpet_tex, None);

    // The ceiling: painted coffers between oak beams.
    let mut ceiling = MeshBuilder::default();
    let cc = c * 2.0;
    ceiling.grid(
        vec3(-HX, CEIL, -HZ),
        vec3(2.0 * HX, 0.0, 0.0),
        vec3(0.0, 0.0, 2.0 * HZ),
        (2.0 * HX / cc) as u32,
        (2.0 * HZ / cc) as u32,
        WHITE,
        1.0,
    );
    let (cx, cz) = (2.0 * HX / 6.0, 2.0 * HZ / 4.0);
    for v in &mut ceiling.vertices {
        v.uv = vec2((v.position.x + HX) / cx, (v.position.z + HZ) / cz);
    }
    bake.put(kit, ceiling, coffer_tex, None);
    for k in 1..6 {
        let x = -HX + k as f32 * cx;
        for j in 0..4 {
            let z = -HZ + (j as f32 + 0.5) * cz;
            oak.cuboid(vec3(x, CEIL - 0.1, z), vec3(0.2, 0.2, cz), 0.0, OAK_DARK, 1.0);
        }
    }
    for j in 1..4 {
        let z = -HZ + j as f32 * cz;
        for k in 0..6 {
            let x = -HX + (k as f32 + 0.5) * cx;
            oak.cuboid(vec3(x, CEIL - 0.13, z), vec3(cx, 0.26, 0.22), 0.0, OAK_DARK, 1.0);
        }
    }

    // --- The three walls of bookcases, and the gallery --------------------------
    // The centre bay of the back wall is a niche with a bust, that of the
    // front wall a door.
    for (wi, w) in ws.iter().enumerate().take(3) {
        let (n, width) = bays(w.length);
        let special = if wi < 2 { Some(n / 2) } else { None };
        for k in 0..n {
            let (a, b) =
                (CASE + k as f32 * width + POST / 2.0, CASE + (k + 1) as f32 * width - POST / 2.0);
            let mid = (a + b) / 2.0;
            let seed = (wi * 40 + k) as i32;
            // The lower storey.
            if special != Some(k) {
                shelf_face(&mut shelves, w, (a, b), PLINTH, 6, ROW, c, seed);
                if detailed {
                    shelf_lips(&mut oak, w, (a, b), PLINTH, 6, ROW);
                }
                rail_face(&mut oak, w, (a, b), (0.0, PLINTH), 1, OAK_DARK);
            }
            let frieze = PLINTH + 6.0 * ROW;
            rail_face(&mut oak, w, (a, b), (frieze, DECK - DECK_T), -1, OAK);
            // The upper storey, up to the cornice under the ceiling.
            shelf_face(&mut shelves, w, (a, b), UP_PLINTH, 4, UP_ROW, c, seed + 500);
            if detailed {
                shelf_lips(&mut oak, w, (a, b), UP_PLINTH, 4, UP_ROW);
            }
            rail_face(&mut oak, w, (a, b), (DECK, UP_PLINTH), 1, OAK_DARK);
            let top = UP_PLINTH + 4.0 * UP_ROW;
            rail_face(&mut oak, w, (a, b), (top, CEIL), -1, OAK);
            wall_box(
                &mut oak,
                w,
                mid,
                top + 0.03,
                (CASE + 0.09) / 2.0,
                vec3(width, 0.05, CASE + 0.09),
                OAK_DARK,
            );
            if medium {
                // A brass plate on the frieze names the bay's subject.
                let p = |da: f32, dy: f32| {
                    w.start
                        + w.along * (mid + da)
                        + w.inward * (CASE + 0.024)
                        + Vec3::Y * (top + 0.16 + dy)
                };
                let plate = [p(-0.11, -0.025), p(0.11, -0.025), p(0.11, 0.025), p(-0.11, 0.025)];
                face(&mut brass, plate, w.inward, BRASS_C);
            }
        }
        // The uprights between the bays, with a base and a cap; corner posts.
        for k in 0..=n {
            let along = CASE + k as f32 * width;
            for (y0, y1) in [(0.0, DECK - DECK_T), (DECK, UP_PLINTH + 4.0 * UP_ROW)] {
                upright(&mut oak, w, along, (y0, y1), POST / 2.0, CASE + 0.024, OAK);
                if medium {
                    upright(
                        &mut oak,
                        w,
                        along,
                        (y0, y0 + 0.22),
                        POST / 2.0 + 0.02,
                        CASE + 0.05,
                        OAK_DARK,
                    );
                    let cap =
                        [(-1.0f32, 1.0f32), (1.0, 1.0), (1.0, 0.0), (-1.0, 0.0)].map(|(s, o)| {
                            w.start
                                + w.along * (along + s * (POST / 2.0 + 0.02))
                                + w.inward * (CASE - 0.02 + o * 0.07)
                                + Vec3::Y * (y0 + 0.22)
                        });
                    face(&mut oak, cap, Vec3::Y, OAK_DARK);
                }
                if detailed {
                    upright(
                        &mut oak,
                        w,
                        along,
                        (y1 - 0.23, y1 - 0.17),
                        POST / 2.0 + 0.02,
                        CASE + 0.05,
                        OAK_DARK,
                    );
                }
            }
        }

        // The gallery's deck: its boards, its soffit, its fascia. The back
        // and front walls' decks run the whole length, the left wall's lies
        // between them.
        let (d0, d1) = if wi == 2 { (GALLERY, w.length - GALLERY) } else { (0.0, w.length) };
        let (f0, f1) = match wi {
            0 => (GALLERY, w.length),
            1 => (0.0, w.length - GALLERY),
            _ => (GALLERY, w.length - GALLERY),
        };
        let nu = ((d1 - d0) / c).ceil() as u32;
        let first = oak.len();
        oak.grid(
            w.start + w.along * d0 + w.inward * GALLERY + Vec3::Y * DECK,
            w.along * (d1 - d0),
            -w.inward * (GALLERY - CASE),
            nu,
            2,
            OAK,
            2.0,
        );
        oak.grid(
            w.start + w.along * d0 + w.inward * CASE + Vec3::Y * (DECK - DECK_T),
            w.along * (d1 - d0),
            w.inward * (GALLERY - CASE),
            nu,
            2,
            OAK,
            2.0,
        );
        let fu = ((f1 - f0) / c).ceil() as u32;
        oak.grid(
            w.start + w.along * f0 + w.inward * GALLERY + Vec3::Y * (DECK - DECK_T - 0.08),
            w.along * (f1 - f0),
            Vec3::Y * (DECK_T + 0.1),
            fu,
            1,
            OAK_DARK,
            2.0,
        );
        let _ = first;
        // A gilt bead along the fascia.
        let bead = |along: f32| {
            w.start + w.along * along + w.inward * (GALLERY + 0.004) + Vec3::Y * (DECK - 0.04)
        };
        brass.cuboid(
            (bead(f0) + bead(f1)) / 2.0,
            w.along.abs() * (f1 - f0) + vec3(0.012, 0.014, 0.012),
            0.0,
            BRASS_C,
            1.0,
        );
        // Brackets under the deck at every upright.
        for k in 0..=n {
            let along = CASE + k as f32 * width;
            if along < f0 - 0.2 || along > f1 + 0.2 {
                continue;
            }
            let p = |out: f32, y: f32| w.start + w.along * along + w.inward * out + Vec3::Y * y;
            let y = DECK - DECK_T;
            for s in [-1.0f32, 1.0] {
                let e = w.along * s * 0.035;
                face(
                    &mut oak,
                    [
                        p(CASE, y - 0.42) + e,
                        p(CASE + 0.05, y - 0.42) + e,
                        p(GALLERY - 0.03, y - 0.08) + e,
                        p(CASE, y) + e,
                    ],
                    w.along * s,
                    OAK_DARK,
                );
            }
            face(
                &mut oak,
                [
                    p(CASE + 0.05, y - 0.42) - w.along * 0.035,
                    p(CASE + 0.05, y - 0.42) + w.along * 0.035,
                    p(GALLERY - 0.03, y - 0.08) + w.along * 0.035,
                    p(GALLERY - 0.03, y - 0.08) - w.along * 0.035,
                ],
                w.inward - Vec3::Y,
                OAK_DARK,
            );
        }

        // The rail: newel posts over the uprights, a brass handrail,
        // slender iron balusters. It stops short of the corner where the
        // spiral stair lands.
        let (r0, r1) = match wi {
            1 => (f0, f1 - 0.95),
            2 => (f0 + 0.95, f1),
            _ => (f0, f1),
        };
        let at = |along: f32, y: f32| {
            w.start + w.along * along + w.inward * (GALLERY - 0.05) + Vec3::Y * (DECK + y)
        };
        let posts = ((r1 - r0) / 1.25).round().max(1.0) as usize;
        let step = (r1 - r0) / posts as f32;
        for k in 0..=posts {
            let along = r0 + k as f32 * step;
            oak.cuboid(at(along, 0.52), vec3(0.075, 1.04, 0.075), 0.0, OAK_DARK, 1.0);
            ball(
                &mut brass,
                at(along, 1.1),
                Vec3::splat(0.05),
                if detailed { 8 } else { 6 },
                BRASS_C,
            );
            if k == posts {
                break;
            }
            tube(&mut brass, at(along, 0.98), at(along + step, 0.98), 0.026, 8, BRASS_C);
            tube(&mut iron, at(along, 0.1), at(along + step, 0.1), 0.012, 5, IRON);
            let gap = if detailed { 0.19 } else { 0.36 };
            let count = (step / gap).round() as i32;
            if medium {
                for j in 1..count {
                    let a = along + step * j as f32 / count as f32;
                    tube(&mut brass, at(a, 0.1), at(a, 0.96), 0.009, 3, tone(BRASS_C, 0.72));
                }
            } else {
                tube(&mut iron, at(along, 0.54), at(along + step, 0.54), 0.012, 5, IRON);
            }
        }
    }

    // The picture lights under the gallery: a brass arm, a tube of a shade.
    for &(wi, along) in &picture_lights {
        let w = &ws[wi];
        let p = |out: f32, y: f32| w.start + w.along * along + w.inward * out + Vec3::Y * y;
        tube(&mut brass, p(CASE + 0.03, 2.72), p(CASE + 0.3, 2.62), 0.008, 5, BRASS_C);
        let head = p(CASE + 0.3, 2.6);
        tube(&mut brass, head - w.along * 0.16, head + w.along * 0.16, 0.03, 8, BRASS_C);
        let under = head - Vec3::Y * 0.022 - w.inward * 0.008;
        glow.cuboid(
            under,
            w.along.abs() * 0.28 + vec3(0.02, 0.012, 0.02),
            0.0,
            rgb(255, 226, 170),
            1.0,
        );
        halos.push((under, 0.16, Color::new(1.0, 0.76, 0.42, 0.4)));
    }

    // The niche in the back wall: a painted recess, a bust on a pedestal.
    {
        let w = &ws[0];
        let (n, width) = bays(w.length);
        let mid = CASE + (n / 2) as f32 * width + width / 2.0;
        let (a, b) = (mid - width / 2.0 + POST / 2.0, mid + width / 2.0 - POST / 2.0);
        let top = PLINTH + 6.0 * ROW;
        band(&mut paint, w, a, b, 0.0, top, c, rgb(40, 74, 58), 1.0);
        for v in &mut paint.vertices {
            v.position += w.inward * 0.1;
        }
        // An arched head of oak over the recess.
        let centre = w.start + w.along * mid + w.inward * (CASE - 0.02) + Vec3::Y * (top - 0.52);
        let half = (b - a) / 2.0;
        let arc = if detailed { 12 } else { 6 };
        for k in 0..arc {
            let (a0, a1) = (k as f32 / arc as f32 * PI, (k + 1) as f32 / arc as f32 * PI);
            let q = |t: f32, r: f32| centre + w.along * t.cos() * r + Vec3::Y * t.sin() * r * 0.95;
            let up = |t: f32| centre + w.along * t.cos() * half + Vec3::Y * 0.55;
            face(&mut oak, [q(a0, half), q(a1, half), up(a1), up(a0)], w.inward, OAK);
        }
        let stand = w.start + w.along * mid + w.inward * 0.3;
        pedestal(&mut marble, stand, 1.15, rgb(196, 190, 180));
        bust(&mut marble, stand + Vec3::Y * 1.15, w.inward, segs);
    }

    // The door in the front wall: two panelled leaves, a clock above.
    {
        let w = &ws[1];
        let (n, width) = bays(w.length);
        let mid = CASE + (n / 2) as f32 * width + width / 2.0;
        let half = width / 2.0 - POST / 2.0;
        let top = PLINTH + 6.0 * ROW;
        wall_box(&mut oak, w, mid, top / 2.0, 0.1, vec3(2.0 * half, top, 0.2), OAK_DARK);
        for s in [-1.0f32, 1.0] {
            // Each leaf: a frame and two sunk panels.
            let x = mid + s * half / 2.0;
            wall_box(&mut oak, w, x, 1.15, 0.215, vec3(half - 0.03, 2.2, 0.03), OAK);
            for (y, h) in [(0.62, 0.9), (1.68, 0.9)] {
                wall_box(&mut oak, w, x, y, 0.235, vec3(half - 0.2, h, 0.02), tone(OAK, 0.85));
                wall_box(&mut oak, w, x, y, 0.25, vec3(half - 0.3, h - 0.1, 0.012), OAK);
            }
            let knob = w.start + w.along * (mid + s * 0.06) + w.inward * 0.25 + Vec3::Y * 1.05;
            ball(&mut brass, knob + w.inward * 0.03, Vec3::splat(0.03), 10, BRASS_C);
            tube(&mut brass, knob, knob + w.inward * 0.03, 0.01, 6, BRASS_C);
        }
        // The clock: a brass rim, a cream dial, two hands.
        let dial = w.start + w.along * mid + w.inward * 0.215 + Vec3::Y * 2.47;
        disc_facing(&mut paint, dial, w.inward, 0.17, 24, rgb(236, 226, 200));
        ring(&mut brass, dial, (w.along, Vec3::Y), 0.175, 0.016, 24, BRASS_C);
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU;
            let d = w.along * a.cos() + Vec3::Y * a.sin();
            tube(
                &mut iron,
                dial + d * 0.125 + w.inward * 0.004,
                dial + d * 0.15 + w.inward * 0.004,
                0.005,
                4,
                IRON,
            );
        }
        let hand = |a: f32, len: f32| {
            dial + (w.along * a.sin() + Vec3::Y * a.cos()) * len + w.inward * 0.008
        };
        tube(&mut iron, dial + w.inward * 0.008, hand(-1.05, 0.085), 0.007, 4, IRON);
        tube(&mut iron, dial + w.inward * 0.008, hand(0.65, 0.13), 0.005, 4, IRON);
        // A bust on a pedestal at either side of the door.
        if medium {
            for s in [-1.0f32, 1.0] {
                let stand =
                    w.start + w.along * (mid + s * (half + 0.42)) + w.inward * (CASE + 0.26);
                pedestal(&mut oak, stand, 1.2, OAK_DARK);
                bust(&mut marble, stand + Vec3::Y * 1.2, w.inward, segs);
            }
        }
    }

    // --- The window wall ---------------------------------------------------------
    {
        let w = &ws[3];
        let mid = w.length / 2.0;
        let (a, b) = (mid - WIN_HALF, mid + WIN_HALF);
        let panel = Color::new(0.7, 0.62, 0.55, 1.0);
        band(&mut oak, w, 0.0, a, 0.0, CEIL, c, panel, 1.0);
        band(&mut oak, w, b, w.length, 0.0, CEIL, c, panel, 1.0);
        band(&mut oak, w, a, b, 0.0, WIN_SILL, c, panel, 1.0);
        // Round the arch, up to the ceiling.
        let arc = if detailed { 20 } else { 10 };
        let centre = w.start + w.along * mid + Vec3::Y * WIN_SPRING;
        let on_arch = |t: f32| centre + (w.along * t.cos() + Vec3::Y * t.sin()) * WIN_HALF;
        for k in 0..arc {
            let (t0, t1) = (k as f32 / arc as f32 * PI, (k + 1) as f32 / arc as f32 * PI);
            let (p0, p1) = (on_arch(t0), on_arch(t1));
            let up = |p: Vec3| vec3(p.x, CEIL, p.z);
            let mid_up = |p: Vec3| vec3(p.x, (p.y + CEIL) / 2.0, p.z);
            face(&mut oak, [p0, p1, mid_up(p1), mid_up(p0)], w.inward, panel);
            face(&mut oak, [mid_up(p0), mid_up(p1), up(p1), up(p0)], w.inward, panel);
            // The arch's reveal and its moulding.
            let deep = -w.inward * 0.3;
            face(&mut oak, [p0, p1, p1 + deep, p0 + deep], centre - p0, OAK);
            let q = |t: f32, r: f32| {
                centre + (w.along * t.cos() + Vec3::Y * t.sin()) * r + w.inward * 0.03
            };
            face(
                &mut oak,
                [q(t0, WIN_HALF), q(t1, WIN_HALF), q(t1, WIN_HALF + 0.14), q(t0, WIN_HALF + 0.14)],
                w.inward,
                OAK,
            );
        }
        // The jambs, the sill and the architrave down the sides.
        for (x, s) in [(a, 1.0f32), (b, -1.0)] {
            let p = |y: f32, out: f32| w.start + w.along * x + Vec3::Y * y + w.inward * out;
            face(
                &mut oak,
                [p(WIN_SILL, 0.0), p(WIN_SILL, -0.3), p(WIN_SPRING, -0.3), p(WIN_SPRING, 0.0)],
                w.along * s,
                OAK,
            );
            wall_box(
                &mut oak,
                w,
                x - s * 0.07,
                (WIN_SILL + WIN_SPRING) / 2.0,
                0.015,
                vec3(0.14, WIN_SPRING - WIN_SILL, 0.03),
                OAK,
            );
        }
        wall_box(
            &mut oak,
            w,
            mid,
            WIN_SILL - 0.03,
            -0.1,
            vec3(2.0 * WIN_HALF + 0.36, 0.06, 0.5),
            OAK,
        );
        // The panelling under the sill.
        for k in 0..3 {
            let x = a + (k as f32 + 0.5) * (b - a) / 3.0;
            wall_box(&mut oak, w, x, 0.5, 0.012, vec3(0.66, 0.62, 0.024), OAK);
            wall_box(&mut oak, w, x, 0.5, 0.02, vec3(0.5, 0.46, 0.024), tone(OAK, 0.85));
        }
        wall_box(&mut oak, w, mid, 0.08, 0.02, vec3(2.0 * WIN_HALF + 0.8, 0.16, 0.04), OAK_DARK);
        // The glazing bars: two mullions, three transoms, a fan in the arch.
        let bar = rgb(34, 28, 24);
        let glass = |along: f32, y: f32| w.start + w.along * along + Vec3::Y * y - w.inward * 0.2;
        for x in [mid - 0.4, mid + 0.4] {
            let top = WIN_SPRING + (WIN_HALF * WIN_HALF - 0.16).sqrt();
            iron.cuboid(
                (glass(x, WIN_SILL) + glass(x, top)) / 2.0,
                vec3(0.05, top - WIN_SILL, 0.05),
                0.0,
                bar,
                1.0,
            );
        }
        for y in [1.75, 2.52, WIN_SPRING] {
            iron.cuboid(glass(mid, y), vec3(0.05, 0.05, 2.0 * WIN_HALF), 0.0, bar, 1.0);
        }
        if medium {
            let hub = glass(mid, WIN_SPRING);
            for k in 1..6 {
                let t = k as f32 / 6.0 * PI;
                let d = w.along * t.cos() + Vec3::Y * t.sin();
                if k != 3 {
                    tube(&mut iron, hub + d * 0.5, hub + d * WIN_HALF, 0.02, 4, bar);
                }
            }
            for k in 0..12 {
                let (t0, t1) = (k as f32 / 12.0 * PI, (k + 1) as f32 / 12.0 * PI);
                let d = |t: f32| w.along * t.cos() + Vec3::Y * t.sin();
                tube(&mut iron, hub + d(t0) * 0.5, hub + d(t1) * 0.5, 0.02, 4, bar);
            }
        }
        // The dusk outside, a way behind the glass.
        let mut view = MeshBuilder::default();
        crate::room::picture(
            &mut view,
            w.start + w.along * mid + Vec3::Y * 2.7 - w.inward * 0.75,
            w.along,
            Vec3::Y,
            4.6,
            5.0,
            WHITE,
        );
        let dusk = View { drift: 0.02, clouds: (0.0, 0.5), twinkle: 0.3, wide: 1.0, ..View::STILL };
        add_view(kit, view, view_tex, dusk);

        // Velvet curtains at either side, gathered by a brass tie, on a
        // brass pole with rings.
        let pole = |z: f32| w.start + w.along * (mid + z) + Vec3::Y * 4.68 + w.inward * 0.14;
        tube(&mut brass, pole(-1.85), pole(1.85), 0.022, 8, BRASS_C);
        for s in [-1.0f32, 1.0] {
            ball(&mut brass, pole(s * 1.88), Vec3::splat(0.045), 10, BRASS_C);
            let folds = if detailed { 9 } else { 5 };
            // Heights, and the curtain's two edges at each (from the
            // window's middle): full at the pole, gathered at the tie.
            let shape = [
                (4.66, 0.62, 1.78),
                (3.3, 0.95, 1.76),
                (1.75, 1.36, 1.7),
                (1.45, 1.42, 1.66),
                (0.06, 1.12, 1.78),
            ];
            let velvet = Color::new(0.13, 0.3, 0.2, 1.0);
            for rows in shape.windows(2) {
                for k in 0..folds {
                    let p = |(y, inner, outer): (f32, f32, f32), j: i32| {
                        let t = j as f32 / folds as f32;
                        let out = 0.1 + if j % 2 == 0 { 0.0 } else { 0.07 };
                        w.start
                            + w.along * (mid + s * (inner + (outer - inner) * t))
                            + Vec3::Y * y
                            + w.inward * out
                    };
                    let shade = if k % 2 == 0 { 1.0 } else { 0.72 };
                    face(
                        &mut cloth,
                        [p(rows[1], k), p(rows[1], k + 1), p(rows[0], k + 1), p(rows[0], k)],
                        w.inward,
                        tone(velvet, shade),
                    );
                }
            }
            let tie = w.start + w.along * (mid + s * 1.55) + Vec3::Y * 1.6 + w.inward * 0.15;
            tube(&mut brass, tie - w.along * 0.2, tie + w.along * 0.16, 0.022, 6, BRASS_C);
        }

        // Bookcases as high as the room at either side of the window, two
        // bays each.
        let rows = 10;
        let top = PLINTH + rows as f32 * ROW;
        for s in [-1.0f32, 1.0] {
            let (from, to) = (1.92f32, HZ - GALLERY);
            let width = (to - from) / 2.0;
            for k in 0..2 {
                let lo = mid + s * (from + k as f32 * width);
                let hi = lo + s * width;
                let (x0, x1) = (lo.min(hi) + POST / 2.0, lo.max(hi) - POST / 2.0);
                let seed = 300 + k + if s > 0.0 { 10 } else { 0 };
                shelf_face(&mut shelves, w, (x0, x1), PLINTH, rows, ROW, c, seed);
                if detailed {
                    shelf_lips(&mut oak, w, (x0, x1), PLINTH, rows, ROW);
                }
                let m = (x0 + x1) / 2.0;
                wall_box(
                    &mut oak,
                    w,
                    m,
                    PLINTH / 2.0,
                    (CASE + 0.02) / 2.0,
                    vec3(width, PLINTH, CASE + 0.02),
                    OAK_DARK,
                );
                wall_box(
                    &mut oak,
                    w,
                    m,
                    (top + CEIL) / 2.0,
                    (CASE + 0.03) / 2.0,
                    vec3(width, CEIL - top, CASE + 0.03),
                    OAK,
                );
                wall_box(
                    &mut oak,
                    w,
                    m,
                    top + 0.03,
                    (CASE + 0.09) / 2.0,
                    vec3(width, 0.05, CASE + 0.09),
                    OAK_DARK,
                );
            }
            for k in 0..3 {
                let x = mid + s * (from + k as f32 * width);
                wall_box(
                    &mut oak,
                    w,
                    x,
                    top / 2.0,
                    CASE / 2.0 + 0.012,
                    vec3(POST, top, CASE + 0.024),
                    OAK,
                );
                if medium {
                    wall_box(
                        &mut oak,
                        w,
                        x,
                        0.11,
                        CASE / 2.0 + 0.025,
                        vec3(POST + 0.04, 0.22, CASE + 0.05),
                        OAK_DARK,
                    );
                }
            }
        }
        // The high rail and its ladder on the right-hand case; another on
        // the back wall's lower shelves.
        let rail_y = 4.05;
        let rail =
            |along: f32, y: f32| w.start + w.along * along + w.inward * (CASE + 0.07) + Vec3::Y * y;
        tube(
            &mut brass,
            rail(mid + 1.95, rail_y),
            rail(mid + HZ - GALLERY, rail_y),
            0.016,
            8,
            BRASS_C,
        );
        ladder(&mut oak, &mut brass, w, mid + 2.5, rail_y, 0.8);
        // A cornice under the ceiling over the window.
        wall_box(&mut oak, w, mid, CEIL - 0.08, 0.05, vec3(3.9, 0.16, 0.1), OAK_DARK);
    }
    {
        let w = &ws[0];
        let rail =
            |along: f32| w.start + w.along * along + w.inward * (CASE + 0.07) + Vec3::Y * 2.45;
        let (n, width) = bays(w.length);
        tube(&mut brass, rail(CASE), rail(CASE + (n / 2) as f32 * width), 0.016, 8, BRASS_C);
        tube(
            &mut brass,
            rail(CASE + (n / 2 + 1) as f32 * width),
            rail(w.length - CASE),
            0.016,
            8,
            BRASS_C,
        );
        for k in 0..=n {
            let p = rail(CASE + k as f32 * width);
            tube(&mut brass, p, p - w.inward * 0.06, 0.008, 5, BRASS_C);
        }
        ladder(&mut oak, &mut brass, w, CASE + 2.5 * width, 2.45, 0.58);
    }

    // --- The spiral stair to the gallery, in the front left corner ---------------
    {
        let centre = vec3(-HX + GALLERY + 0.74, 0.0, HZ - GALLERY - 0.74);
        let radius = 0.7;
        let steps = 16;
        let rise = DECK / steps as f32;
        let turn = 28.0f32.to_radians();
        // The last step points at the corner of the gallery.
        let angle = |k: f32| 0.75 * PI - (steps as f32 - 1.0 - k) * turn;
        let dir = |a: f32| vec3(a.cos(), 0.0, a.sin());
        tube(&mut iron, centre, centre + Vec3::Y * (DECK + 1.1), 0.06, 12, IRON);
        ball(&mut brass, centre + Vec3::Y * (DECK + 1.15), Vec3::splat(0.075), 12, BRASS_C);
        let mut rail_at: Vec<Vec3> = Vec::new();
        for k in 0..steps {
            let y = (k + 1) as f32 * rise;
            let (a0, a1) = (angle(k as f32 - 0.55), angle(k as f32 + 0.55));
            let p = |a: f32, r: f32, y: f32| centre + dir(a) * r + Vec3::Y * y;
            let tread = [p(a0, 0.05, y), p(a1, 0.05, y), p(a1, radius, y), p(a0, radius, y)];
            face(&mut oak, tread, Vec3::Y, OAK);
            let under = tread.map(|q| q - Vec3::Y * 0.035);
            face(&mut iron, under, -Vec3::Y, IRON);
            for (q, r) in [(0usize, 3usize), (1, 2), (3, 2)] {
                let out = if q == 3 {
                    dir(angle(k as f32))
                } else {
                    (tread[q] - tread[1 - q.min(1)]).normalize_or_zero()
                };
                face(&mut iron, [under[q], under[r], tread[r], tread[q]], out, IRON);
            }
            // A baluster at the tread's outer edge, the handrail's points.
            let foot = p(angle(k as f32), radius - 0.03, y);
            if medium {
                tube(&mut iron, foot, foot + Vec3::Y * 0.92, 0.009, 5, IRON);
            }
            rail_at.push(foot + Vec3::Y * 0.92);
            if k + 1 < steps && detailed {
                let half = p(angle(k as f32 + 0.5), radius - 0.03, y + rise * 0.5);
                tube(
                    &mut iron,
                    half - Vec3::Y * (rise * 0.5),
                    half + Vec3::Y * 0.92,
                    0.009,
                    5,
                    IRON,
                );
                rail_at.push(half + Vec3::Y * 0.92);
            }
        }
        for pair in rail_at.windows(2) {
            tube(&mut brass, pair[0], pair[1], 0.022, 6, BRASS_C);
        }
        // The landing between the last step and the gallery's corner.
        let corner = vec3(-HX + GALLERY, DECK, HZ - GALLERY);
        let to = (corner - vec3(centre.x, DECK, centre.z)).normalize_or_zero();
        let side = vec3(-to.z, 0.0, to.x);
        let near = vec3(centre.x, DECK, centre.z) + to * 0.45;
        let far = corner + to * 0.5;
        let slab = [near - side * 0.5, near + side * 0.5, far + side * 0.95, far - side * 0.95];
        face(&mut oak, slab, Vec3::Y, OAK);
        face(&mut oak, slab.map(|q| q - Vec3::Y * DECK_T), -Vec3::Y, OAK_DARK);
        face(
            &mut oak,
            [slab[0] - Vec3::Y * DECK_T, slab[1] - Vec3::Y * DECK_T, slab[1], slab[0]],
            -to,
            OAK_DARK,
        );
    }

    // --- The furniture -----------------------------------------------------------
    // The great globe before the window: a painted ball in a brass
    // meridian, a horizon ring of oak on four turned legs.
    {
        let at = vec3(4.15, 1.02, 0.25);
        let r = 0.44;
        let mut globe = MeshBuilder::default();
        ball(&mut globe, at, Vec3::splat(r), if detailed { 28 } else { 16 }, WHITE);
        // Tipped on its axis, as globes are.
        let tip = Quat::from_rotation_x(0.41);
        for v in &mut globe.vertices {
            v.position = at + tip * (v.position - at);
            let n = tip * v.normal.truncate();
            v.normal = n.extend(0.0);
        }
        bake.put(kit, globe, globe_tex, Some(VARNISH));
        let axis = tip * Vec3::Y;
        ring(
            &mut brass,
            at,
            (axis, Vec3::X),
            r + 0.035,
            0.014,
            if detailed { 28 } else { 14 },
            BRASS_C,
        );
        tube(&mut brass, at + axis * r, at + axis * (r + 0.07), 0.012, 6, BRASS_C);
        tube(&mut brass, at - axis * r, at - axis * (r + 0.05), 0.012, 6, BRASS_C);
        let seg = if detailed { 28 } else { 14 };
        for k in 0..seg {
            let (a0, a1) = (k as f32 / seg as f32 * TAU, (k + 1) as f32 / seg as f32 * TAU);
            let p = |a: f32, rr: f32, y: f32| at + vec3(a.cos() * rr, y, a.sin() * rr);
            face(
                &mut oak,
                [
                    p(a0, r + 0.05, 0.0),
                    p(a1, r + 0.05, 0.0),
                    p(a1, r + 0.17, 0.0),
                    p(a0, r + 0.17, 0.0),
                ],
                Vec3::Y,
                OAK,
            );
            face(
                &mut oak,
                [
                    p(a0, r + 0.17, 0.0),
                    p(a1, r + 0.17, 0.0),
                    p(a1, r + 0.17, -0.045),
                    p(a0, r + 0.17, -0.045),
                ],
                p(a0, 1.0, 0.0) - at,
                OAK_DARK,
            );
            face(
                &mut oak,
                [
                    p(a0, r + 0.05, -0.045),
                    p(a1, r + 0.05, -0.045),
                    p(a1, r + 0.17, -0.045),
                    p(a0, r + 0.17, -0.045),
                ],
                -Vec3::Y,
                OAK_DARK,
            );
        }
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.785;
            let foot = vec3(at.x + a.cos() * (r + 0.1), 0.0, at.z + a.sin() * (r + 0.1));
            oak.lathe(
                foot,
                &[
                    (0.0, 0.03),
                    (0.06, 0.045),
                    (0.12, 0.025),
                    (0.5, 0.04),
                    (0.8, 0.03),
                    (0.9, 0.045),
                    (at.y - 0.045, 0.035),
                ],
                10,
                OAK_DARK,
            );
        }
        // Stretchers between the legs, and the cradle under the ball.
        hoop(&mut oak, vec3(at.x, 0.3, at.z), r + 0.1, 0.018, 12, OAK_DARK);
        tube(&mut brass, vec3(at.x, 0.3, at.z), at - Vec3::Y * (r + 0.035), 0.016, 6, BRASS_C);
        for k in 0..2 {
            let a = k as f32 * PI / 2.0 + 0.785;
            let d = vec3(a.cos(), 0.0, a.sin()) * (r + 0.1);
            tube(
                &mut oak,
                vec3(at.x, 0.3, at.z) - d,
                vec3(at.x, 0.3, at.z) + d,
                0.016,
                6,
                OAK_DARK,
            );
        }
    }

    // The reading table by the left wall: a green leather top, two lamps,
    // open books, two chairs.
    {
        let top = desk.y;
        oak.cuboid(vec3(desk.x, top - 0.025, desk.z), vec3(0.92, 0.05, 2.2), 0.0, OAK, 1.0);
        leather.cuboid(
            vec3(desk.x, top + 0.002, desk.z),
            vec3(0.74, 0.006, 2.02),
            0.0,
            rgb(30, 78, 54),
            1.0,
        );
        oak.cuboid(vec3(desk.x, top - 0.11, desk.z), vec3(0.8, 0.12, 2.06), 0.0, OAK_DARK, 1.0);
        for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            oak.lathe(
                vec3(desk.x + sx * 0.36, 0.0, desk.z + sz * 1.0),
                &[
                    (0.0, 0.03),
                    (0.08, 0.045),
                    (0.14, 0.03),
                    (0.5, 0.045),
                    (0.58, 0.03),
                    (0.6, 0.05),
                    (top - 0.17, 0.05),
                ],
                10,
                OAK_DARK,
            );
        }
        if medium {
            for z in [-0.75f32, 0.75] {
                chair(&mut oak, &mut leather, vec3(desk.x + 0.68, 0.0, desk.z + z), -PI / 2.0);
            }
            // An open book: two leaves of pages on a dark cover.
            for (z, yaw) in [(-0.1f32, 0.2f32), (1.0, -0.35)] {
                let at = vec3(desk.x + 0.08, top + 0.008, desk.z + z);
                paint.cuboid(at, vec3(0.3, 0.012, 0.42), yaw, rgb(70, 30, 26), 1.0);
                let rot = Quat::from_rotation_y(yaw);
                for s in [-1.0f32, 1.0] {
                    let c0 = at + rot * vec3(0.0, 0.012, s * 0.1);
                    paint.cuboid(c0, vec3(0.27, 0.014, 0.19), yaw, rgb(232, 222, 196), 1.0);
                }
            }
            book_pile(&mut paint, vec3(desk.x - 0.12, top + 0.005, desk.z - 0.95), 4, 3);
        }
    }

    // Two leather armchairs and a round table with a lamp, by the window.
    armchair(&mut leather, &mut oak, vec3(4.2, 0.0, -1.75), -0.95);
    if medium {
        armchair(&mut leather, &mut oak, vec3(3.0, 0.0, -3.12), 0.3);
        oak.lathe(
            vec3(side_table.x, 0.0, side_table.z),
            &[
                (0.0, 0.2),
                (0.03, 0.2),
                (0.06, 0.05),
                (0.5, 0.035),
                (0.57, 0.06),
                (0.58, 0.3),
                (side_table.y, 0.3),
            ],
            segs,
            OAK_DARK,
        );
        book_pile(&mut paint, side_table + vec3(-0.12, 0.0, 0.1), 3, 11);
    }
    if detailed {
        book_pile(&mut paint, vec3(4.75, 0.0, -2.6), 6, 21);
        book_pile(&mut paint, vec3(-4.6, 0.0, 1.55), 5, 31);
        book_pile(&mut paint, vec3(-1.9, 0.0, -3.3), 4, 41);
        // A step stool by the back wall.
        oak.cuboid(vec3(1.9, 0.14, -3.3), vec3(0.42, 0.28, 0.34), 0.0, OAK, 1.0);
        oak.cuboid(vec3(1.9, 0.42, -3.38), vec3(0.42, 0.28, 0.18), 0.0, OAK, 1.0);
    }

    // The card catalogue against the front wall: ranks of small drawers
    // with brass pulls, a lamp and a bust on top.
    {
        let w = &ws[1];
        let (along, width) = catalogue;
        let (cols, rows) = (6, 5);
        wall_box(&mut oak, w, along, 0.66, CASE + 0.24, vec3(width, 1.32, 0.48), OAK_DARK);
        wall_box(&mut oak, w, along, 1.33, CASE + 0.25, vec3(width + 0.06, 0.04, 0.54), OAK);
        for i in 0..cols {
            for j in 0..rows {
                let x = along - width / 2.0 + (i as f32 + 0.5) * width / cols as f32;
                let y = 0.2 + (j as f32 + 0.5) * 1.06 / rows as f32;
                wall_box(
                    &mut oak,
                    w,
                    x,
                    y,
                    CASE + 0.485,
                    vec3(width / cols as f32 - 0.03, 1.06 / rows as f32 - 0.03, 0.02),
                    OAK,
                );
                if medium {
                    let p = w.start + w.along * x + w.inward * (CASE + 0.5) + Vec3::Y * y;
                    // A card holder and a pull on every drawer.
                    let q = |da: f32, dy: f32| p + w.along * da + Vec3::Y * dy;
                    let holder = [q(-0.05, 0.015), q(0.05, 0.015), q(0.05, 0.055), q(-0.05, 0.055)];
                    face(&mut brass, holder, w.inward, BRASS_C);
                    brass.cuboid(
                        p - Vec3::Y * 0.04 + w.inward * 0.01,
                        vec3(0.06, 0.016, 0.02),
                        0.0,
                        BRASS_C,
                        1.0,
                    );
                }
            }
        }
        if medium {
            let on = w.start + w.along * (along - 0.55) + w.inward * (CASE + 0.24) + Vec3::Y * 1.35;
            bust(&mut marble, on, w.inward, segs);
            book_pile(&mut paint, on + w.along * 0.9 + w.inward * 0.02, 3, 51);
        }
    }

    // The green lamps.
    for (p, axis) in green_lamps {
        bankers_lamp(&mut brass, &mut glow, p, axis, segs);
        halos.push((p + Vec3::Y * 0.26, 0.2, Color::new(0.55, 1.0, 0.6, 0.32)));
    }

    // The chandeliers: a brass stem on a chain, six arms with glass globes.
    for at in chandeliers {
        tube(&mut brass, at + Vec3::Y * 0.5, vec3(at.x, CEIL - 0.26, at.z), 0.012, 6, BRASS_C);
        brass.lathe(
            at - Vec3::Y * 0.3,
            &[
                (0.0, 0.0),
                (0.03, 0.05),
                (0.08, 0.03),
                (0.16, 0.09),
                (0.24, 0.035),
                (0.5, 0.03),
                (0.62, 0.075),
                (0.7, 0.025),
                (0.8, 0.02),
            ],
            segs,
            BRASS_C,
        );
        let arms = 6;
        for k in 0..arms {
            let a = k as f32 / arms as f32 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let pts = [
                at - Vec3::Y * 0.1,
                at + d * 0.22 - Vec3::Y * 0.22,
                at + d * 0.42 - Vec3::Y * 0.16,
                at + d * 0.48,
            ];
            for pair in pts.windows(2) {
                tube(&mut brass, pair[0], pair[1], 0.011, 6, BRASS_C);
            }
            brass.lathe(at + d * 0.48, &[(0.0, 0.012), (0.015, 0.05), (0.03, 0.04)], 8, BRASS_C);
            ball(
                &mut glow,
                at + d * 0.48 + Vec3::Y * 0.09,
                Vec3::splat(0.065),
                10,
                rgb(255, 236, 190),
            );
        }
        halos.push((at + Vec3::Y * 0.08, 0.75, Color::new(1.0, 0.8, 0.5, 0.3)));
    }

    bake.put(kit, shelves, books_tex, None);
    bake.put(kit, oak, wood_tex, Some(SATIN));
    bake.put(kit, brass, None, Some(BRASS));
    bake.put(kit, iron, None, Some(SATIN));
    bake.put(kit, leather, None, Some(LEATHER));
    bake.put(kit, cloth, None, None);
    bake.put(kit, marble, None, Some(SATIN));
    bake.put(kit, paint, None, None);
    add_glow(kit, glow, None);

    // The dusk's light falling in through the window.
    if medium {
        let mut shafts = MeshBuilder::default();
        let x = HX - 0.05;
        let corners = [
            vec3(x, WIN_SILL, -WIN_HALF),
            vec3(x, WIN_SILL, WIN_HALF),
            vec3(x, WIN_SPRING + 0.9, WIN_HALF * 0.7),
            vec3(x, WIN_SPRING + 0.9, -WIN_HALF * 0.7),
        ];
        let floor = corners.map(|p| vec3(p.x - 0.4 - p.y * 0.55, 0.02, p.z * 1.15));
        shaft(&mut shafts, corners, floor, Color::new(0.5, 0.64, 1.0, 0.05));
        kit.add(shafts, None, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in halos {
        kit.glow(at, size, color, false);
    }
}

/// The lamp over the table: one long shade of green glass in a brass
/// frame, hung on two brass rods from the high ceiling.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High { 16 } else { 8 };
    let half = reach + 0.36;
    let mut brass = MeshBuilder::default();
    let mut glass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let at = vec3(0.0, LAMP_Y, 0.0);
    trough(&mut glass, at, Vec3::X, 2.0 * half, 0.2, 0.15, segs, GREEN_GLASS);
    // The brass frame: a rail along each rim, a ridge, hoops at the ends
    // and between the bulbs.
    for z in [-0.2f32, 0.2] {
        tube(&mut brass, vec3(-half, LAMP_Y, z), vec3(half, LAMP_Y, z), 0.012, 6, BRASS_C);
    }
    tube(
        &mut brass,
        vec3(-half, LAMP_Y + 0.152, 0.0),
        vec3(half, LAMP_Y + 0.152, 0.0),
        0.012,
        6,
        BRASS_C,
    );
    let hoops = [-half, -reach / 2.0, reach / 2.0, half];
    for x in hoops {
        let segs = segs / 2;
        for k in 0..segs {
            let (a0, a1) = (k as f32 / segs as f32 * PI, (k + 1) as f32 / segs as f32 * PI);
            let p = |a: f32| vec3(x, LAMP_Y + a.sin() * 0.153, a.cos() * 0.203);
            tube(&mut brass, p(a0), p(a1), 0.009, 4, BRASS_C);
        }
    }
    // The bulbs, and the warm white inside of the shade.
    for x in lamp_xs(reach) {
        ball(&mut glow, vec3(x, LAMP_Y + 0.045, 0.0), Vec3::splat(0.04), 10, rgb(255, 250, 232));
        brass.lathe(vec3(x, LAMP_Y + 0.08, 0.0), &[(0.0, 0.022), (0.06, 0.018)], 8, BRASS_C);
    }
    // The rods, with a knop each, and the bar they hang from.
    for x in [-half * 0.62, half * 0.62] {
        tube(&mut brass, vec3(x, LAMP_Y + 0.15, 0.0), vec3(x, CEIL - 0.26, 0.0), 0.009, 6, BRASS_C);
        ball(&mut brass, vec3(x, LAMP_Y + 0.2, 0.0), Vec3::splat(0.028), 10, BRASS_C);
        ball(&mut brass, vec3(x, LAMP_Y + 0.9, 0.0), vec3(0.022, 0.04, 0.022), 10, BRASS_C);
        brass.lathe(
            vec3(x, CEIL - 0.3, 0.0),
            &[(0.0, 0.02), (0.03, 0.06), (0.04, 0.06)],
            10,
            BRASS_C,
        );
    }
    kit.add(brass, None, Surface::lit(1.3, 80.0, 0.1, 0.5), Layer::Lamp);
    kit.add(glass, None, Surface::UNLIT, Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- Textures ------------------------------------------------------------------

/// Four shelves of books: leather spines of every height and colour with
/// gilt bands and labels, sets of matching volumes, a gap here and there
/// with a book leaning in it, on oak boards. Tileable.
fn books() -> Pixels {
    const N: usize = 512;
    const ROWS: usize = 4;
    #[derive(Clone, Copy)]
    struct Book {
        x0: f32,
        x1: f32,
        h: f32,
        color: [f32; 3],
        style: u32,
        gap: bool,
    }
    let palette = [
        [0.42, 0.1, 0.08],
        [0.1, 0.15, 0.32],
        [0.1, 0.27, 0.15],
        [0.6, 0.42, 0.22],
        [0.29, 0.16, 0.09],
        [0.1, 0.09, 0.09],
        [0.78, 0.7, 0.52],
        [0.33, 0.07, 0.15],
        [0.36, 0.33, 0.14],
        [0.1, 0.3, 0.32],
        [0.5, 0.24, 0.1],
    ];
    let mut rows: Vec<Vec<Book>> = Vec::new();
    let mut index: Vec<Vec<u16>> = Vec::new();
    for r in 0..ROWS as i32 {
        let mut row = Vec::new();
        let mut at = vec![0u16; N];
        let (mut x, mut k, mut run) = (0.0f32, 0i32, 0u32);
        let mut proto = (10.0f32, 0.8f32, palette[0], 0u32);
        while x < N as f32 {
            let mut gap = false;
            if run == 0 {
                let set = hash(k, r, 401) > 0.7;
                run = if set { 3 + (hash(k, r, 402) * 6.0) as u32 } else { 1 };
                proto = (
                    7.0 + hash(k, r, 403) * 12.0,
                    0.6 + hash(k, r, 404) * 0.36,
                    palette[(hash(k, r, 405) * palette.len() as f32) as usize % palette.len()],
                    (hash(k, r, 406) * 4.0) as u32,
                );
                gap = !set && hash(k, r, 407) > 0.93;
            }
            let w = if gap { 30.0 + hash(k, r, 408) * 12.0 } else { proto.0 };
            let mut x1 = (x + w).round().min(N as f32);
            if N as f32 - x1 < 7.0 {
                x1 = N as f32;
            }
            for slot in &mut at[x as usize..x1 as usize] {
                *slot = row.len() as u16;
            }
            row.push(Book { x0: x, x1, h: proto.1, color: proto.2, style: proto.3, gap });
            x = x1;
            run -= 1;
            k += 1;
        }
        rows.push(row);
        index.push(at);
    }
    let gilt = [0.88, 0.7, 0.32];
    // A spine: `fx` across it, `t` up it (0..1).
    let spine = move |fx: f32, t: f32, color: [f32; 3], style: u32| -> [f32; 3] {
        let round = 0.6 + 0.5 * (PI * fx).sin().max(0.0).powf(0.7);
        let mut c = color.map(|v| v * round);
        let inside = (0.12..0.88).contains(&fx);
        let near = |at: f32, half: f32| (t - at).abs() < half;
        let bands: &[f32] = match style {
            0 => &[0.1, 0.9],
            1 => &[0.08, 0.15, 0.85, 0.92],
            2 => &[0.12],
            _ => &[],
        };
        if inside && bands.iter().any(|&b| near(b, 0.012)) {
            c = mix(c, gilt, 0.85);
        }
        if style == 2 && inside && (0.6..0.8).contains(&t) {
            // A label of another leather with a line of gilt lettering.
            c = [0.3 * round, 0.06 * round, 0.05 * round];
            if near(0.7, 0.02) || near(0.61, 0.008) || near(0.79, 0.008) {
                c = mix(c, gilt, 0.8);
            }
        }
        if style == 3 {
            // Raised bands, and a gilt title between two of them.
            if [0.2, 0.4, 0.6, 0.8].iter().any(|&b| near(b, 0.014)) {
                c = c.map(|v| v * 1.35 + 0.03);
            }
            if inside && near(0.7, 0.035) {
                c = mix(c, gilt, 0.7);
            }
        }
        if !(0.07..0.93).contains(&fx) {
            c = c.map(|v| v * 0.4);
        }
        if t > 0.975 {
            c = c.map(|v| v * 1.3 + 0.04);
        }
        c
    };
    image(N as u16, move |u, v| {
        let r = ((v * ROWS as f32) as usize).min(ROWS - 1);
        let fy = (v * ROWS as f32).fract();
        let x = (u * N as f32).min(N as f32 - 0.01);
        let wear = 0.88 + 0.24 * noise(u * 160.0, v * 160.0, 160, 409);
        if fy > 0.925 {
            // The shelf's board, its top edge catching the light.
            let t = (fy - 0.925) / 0.075;
            let grain = 0.85 + 0.3 * noise(u * 40.0, v * 400.0, 40, 410);
            let c = if t < 0.25 { [0.5, 0.34, 0.19] } else { [0.36, 0.23, 0.12] };
            return to8(c.map(|c| c * grain * (1.0 - 0.25 * t)));
        }
        let t = 1.0 - fy / 0.925;
        let b = rows[r][index[r][x as usize] as usize];
        let gloom = 1.0 - 0.45 * smooth(0.7, 1.0, t);
        let back = [0.075, 0.052, 0.04].map(|c: f32| c * (1.0 - 0.6 * t));
        let c = if b.gap {
            // A book leaning against its neighbour in the gap.
            let left = b.x0 + 3.0 + t * 0.78 * 24.0;
            if t < 0.78 && x >= left && x < left + 11.0 {
                spine((x - left) / 11.0, t / 0.78, b.color, 1)
            } else {
                back
            }
        } else if t > b.h {
            back
        } else {
            spine((x - b.x0) / (b.x1 - b.x0), t / b.h, b.color, b.style)
        };
        to8(c.map(|c| c * gloom * wear))
    })
}

/// Herringbone parquet of oak blocks, four times as long as wide (laid on
/// the diagonal by the floor's texture coordinates). Tileable.
fn parquet() -> Pixels {
    image(512, |u, v| {
        let cells = 16.0;
        let (x, y) = (u * cells, v * cells);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let d = (i - j).rem_euclid(8);
        // The block this cell belongs to, and where the point is in it.
        let (bi, bj, lying, along, across) = if d < 4 {
            (i - d, j, 0, (x - (i - d) as f32) / 4.0, y.fract())
        } else {
            let j0 = j - (7 - d);
            (i, j0, 1, (y - j0 as f32) / 4.0, x.fract())
        };
        let id = |s: u32| hash(bi.rem_euclid(16), bj.rem_euclid(16), s + lying);
        let grain = noise(along * 5.0 + id(421) * 31.0, across * 16.0 + id(422) * 17.0, 4096, 423);
        let figure = fbm(along * 2.0 + id(424) * 13.0, across * 2.0, 4096, 425, 2);
        let t = 0.2 + 0.5 * id(426) + 0.28 * (grain - 0.5) + 0.2 * (figure - 0.5);
        let mut c = mix([0.7, 0.47, 0.25], [0.4, 0.23, 0.11], t);
        let joint = across.min(1.0 - across).min(along.min(1.0 - along) * 4.0);
        c = c.map(|v| v * (0.45 + 0.55 * smooth(0.0, 0.06, joint)));
        to8(c)
    })
}

/// The carpet under the table: a dark blue field of small rosettes in a
/// lattice, red corners, a wide red border of rosettes and leaves between
/// ivory guard stripes.
fn carpet() -> Pixels {
    let navy = [0.07, 0.1, 0.22];
    let red = [0.5, 0.1, 0.09];
    let ivory = [0.82, 0.76, 0.6];
    let gold = [0.72, 0.54, 0.22];
    let green = [0.12, 0.28, 0.2];
    image_wh_smooth(512, 512, move |u, v| {
        let (x, z) = ((u - 0.5) * 6.6, (v - 0.5) * 4.6);
        let (ex, ez) = (3.3 - x.abs(), 2.3 - z.abs());
        let e = ex.min(ez);
        // Along the border, whichever side this is.
        let s = if ez < ex { x } else { z };
        let wool = 0.86 + 0.28 * noise(u * 256.0, v * 256.0, 256, 431);
        let c = if e < 0.035 {
            navy
        } else if e < 0.1 {
            if ((s / 0.07).floor() as i32).rem_euclid(2) == 0 { ivory } else { red }
        } else if e < 0.13 {
            gold
        } else if e < 0.42 {
            // The main border: a rosette every 36 cm, leaves between.
            let p = (s / 0.36).fract().abs();
            let (dx, dy) = ((p - 0.5).abs() * 0.36, (e - 0.275).abs());
            let r = (dx * dx + dy * dy).sqrt();
            let a = dy.atan2(dx);
            if ex < 0.42 && ez < 0.42 {
                // The corner: a square rosette.
                let q = (ex - 0.275).abs().max((ez - 0.275).abs());
                if q < 0.05 {
                    gold
                } else if q < 0.09 {
                    navy
                } else if q < 0.11 {
                    ivory
                } else {
                    red
                }
            } else if r < 0.035 {
                gold
            } else if r < 0.075 * (0.8 + 0.2 * (a * 8.0).cos()) {
                ivory
            } else if r < 0.095 {
                navy
            } else if (dy - 0.06 * (p * TAU).cos().abs()).abs() < 0.012 && dx > 0.1 {
                green
            } else {
                red
            }
        } else if e < 0.45 {
            gold
        } else if e < 0.5 {
            if ((s / 0.07).floor() as i32).rem_euclid(2) == 0 { ivory } else { navy }
        } else if e < 0.53 {
            gold
        } else {
            // The field: a diagonal lattice, a rosette at every crossing.
            let (fx, fz) = (3.3 - 0.53 - x.abs(), 2.3 - 0.53 - z.abs());
            let corner = (fx * fx + fz * fz).sqrt();
            let (p, q) = ((x + z) / 0.42, (x - z) / 0.42);
            let (dp, dq) = ((p.fract().abs() - 0.5).abs(), (q.fract().abs() - 0.5).abs());
            let r = ((0.5 - dp).powi(2) + (0.5 - dq).powi(2)).sqrt();
            let turn = fz.atan2(fx);
            let lobe = 0.72 * (1.0 + 0.05 * (turn * 16.0).cos());
            if corner < lobe {
                // The corner piece: a quarter of a scalloped medallion.
                let leaf = 1.0 - ((corner - 0.37) / 0.2).abs();
                if corner > lobe - 0.03 {
                    ivory
                } else if corner > lobe - 0.085 || corner < 0.09 {
                    navy
                } else if corner < 0.15 {
                    gold
                } else if leaf > 0.0 && (turn * 8.0).sin().abs() > 1.0 - leaf * 0.75 {
                    ivory
                } else {
                    red
                }
            } else if corner < lobe + 0.03 || r < 0.07 {
                gold
            } else if r < 0.15 {
                red
            } else if r < 0.18 {
                ivory
            } else if dp > 0.47 || dq > 0.47 {
                [0.16, 0.22, 0.4]
            } else {
                navy
            }
        };
        to8(c.map(|c| c * wool))
    })
}

/// A coffer of the ceiling: oak mouldings with a gilt bead round a panel
/// painted like a night sky, a gilt rosette in the middle. Tileable.
fn coffer() -> Pixels {
    image(256, |u, v| {
        let e = u.min(1.0 - u).min(v.min(1.0 - v));
        let grain = 0.85 + 0.3 * noise(u * 6.0, v * 90.0, 512, 441);
        let oak = |k: f32| [0.44 * k * grain, 0.28 * k * grain, 0.14 * k * grain];
        if e < 0.08 {
            return to8(oak(0.8));
        }
        if e < 0.1 {
            return to8([0.8, 0.62, 0.26]);
        }
        if e < 0.16 {
            return to8(oak(1.1 - (e - 0.1) * 6.0));
        }
        if e < 0.175 {
            return to8(oak(0.45));
        }
        let (x, y) = (u - 0.5, v - 0.5);
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let mut c = mix([0.07, 0.12, 0.27], [0.1, 0.2, 0.36], fbm(u * 4.0, v * 4.0, 4, 442, 3));
        // Stars, a ring, a rosette of eight petals.
        let (gx, gy) = ((u * 9.0).floor() as i32, (v * 9.0).floor() as i32);
        let star = vec2(hash(gx, gy, 443), hash(gx, gy, 444)) * 0.6 + Vec2::splat(0.2);
        let d = (vec2((u * 9.0).fract(), (v * 9.0).fract()) - star).length();
        if d < 0.07 + 0.07 * hash(gx, gy, 445) && r > 0.2 {
            c = [0.9, 0.76, 0.4];
        }
        if (r - 0.17).abs() < 0.006 {
            c = [0.8, 0.62, 0.26];
        }
        if r < 0.13 * (0.62 + 0.38 * (a * 4.0).cos().abs()) {
            c = mix([0.86, 0.68, 0.3], [0.6, 0.42, 0.14], r / 0.13);
        }
        to8(c)
    })
}

/// The view from the window: a rainy dusk over a park and the roofs of a
/// town, the last light low in the sky, a street lamp.
fn dusk() -> Pixels {
    let lamp = vec2(0.3, 0.7);
    image_wh(512, 512, move |u, v| {
        let horizon = 0.7;
        // The sky: indigo above, a band of amber over the roofs, clouds.
        let t = (v / horizon).min(1.0);
        let mut c = mix([0.05, 0.07, 0.17], [0.16, 0.24, 0.45], smooth(0.0, 0.75, t));
        c = mix(c, [0.95, 0.6, 0.34], smooth(0.62, 1.0, t).powf(1.6));
        let cloud = fbm(u * 3.0 + 7.0, v * 9.0, 64, 451, 4);
        let lit = smooth(0.5, 1.0, t);
        c = mix(c, mix([0.08, 0.09, 0.16], [0.5, 0.3, 0.3], lit), smooth(0.48, 0.72, cloud) * 0.8);
        // The roofs of the town against the light, some windows lit.
        let col = (u * 46.0).floor();
        let roof =
            horizon - 0.035 - 0.06 * hash(col as i32 / 3, 0, 452) - 0.02 * hash(col as i32, 0, 453);
        let pitch = ((u * 46.0 / 3.0).fract() - 0.5).abs() * 0.03;
        if v > roof + pitch {
            c = [0.055, 0.06, 0.1];
            let (wx, wy) = ((u * 140.0).floor() as i32, (v * 110.0).floor() as i32);
            if hash(wx, wy, 454) > 0.9 && (u * 140.0).fract() < 0.6 && v < horizon + 0.02 {
                c = [0.95, 0.72, 0.36];
            }
        }
        // The trees of the park, nearer and darker; the wet lawn below.
        let crown = fbm(u * 7.0, v * 7.0, 64, 455, 4);
        let line = horizon + 0.02 - 0.12 * smooth(0.35, 0.75, fbm(u * 4.0, 0.5, 64, 456, 3));
        if v > line + (crown - 0.5) * 0.08 {
            c = mix([0.02, 0.04, 0.04], [0.05, 0.09, 0.08], crown);
        }
        if v > 0.83 {
            let wet = smooth(0.83, 1.0, v);
            let path = ((u - 0.5 - (v - 0.83) * 0.6).abs() < 0.03 + (v - 0.83) * 0.5) as u8 as f32;
            c = mix([0.03, 0.06, 0.05], [0.07, 0.11, 0.1], wet);
            c = mix(c, [0.3, 0.26, 0.26], path * 0.7);
        }
        // The street lamp: a post, a warm light, its halo in the rain.
        let d = (vec2(u, v) - lamp).length();
        if (u - lamp.x).abs() < 0.004 && v > lamp.y {
            c = [0.02, 0.02, 0.03];
        }
        c = mix(c, [1.0, 0.8, 0.45], (1.0 - d / 0.14).max(0.0).powf(2.2) * 0.85);
        if d < 0.012 {
            c = [1.0, 0.95, 0.8];
        }
        // The rain.
        let strip = (u * 150.0 + v * 22.0).floor() as i32;
        let fall = (v * 5.0 + hash(strip, 0, 457) * 9.0).fract();
        if hash(strip, 1, 458) > 0.55 && fall < 0.22 {
            c = c.map(|k| k + 0.07);
        }
        to8(c)
    })
}

/// The globe's map, as an old one: pale seas, lands in ochre, green and
/// rose with dark coasts, the lines of latitude and longitude.
fn globe_map() -> Pixels {
    image_wh_smooth(512, 256, |u, v| {
        let land = fbm(u * 6.0, v * 3.0 + 3.0, 6, 461, 5) + 0.1 * (v * PI).sin() - 0.05;
        let mut c = mix([0.6, 0.64, 0.5], [0.46, 0.54, 0.46], fbm(u * 12.0, v * 6.0, 12, 462, 3));
        if land > 0.56 {
            let k = fbm(u * 6.0 + 2.0, v * 3.0, 6, 463, 2);
            c = if k < 0.42 {
                [0.7, 0.56, 0.3]
            } else if k < 0.56 {
                [0.44, 0.5, 0.28]
            } else {
                [0.7, 0.46, 0.36]
            };
            c = mix(c, [0.5, 0.36, 0.2], smooth(0.62, 0.75, land));
        }
        if (land - 0.56).abs() < 0.007 {
            c = [0.24, 0.16, 0.1];
        }
        if !(0.07..0.93).contains(&v) {
            c = [0.84, 0.82, 0.74];
        }
        if (u * 12.0).fract() < 0.02 || (v * 6.0).fract() < 0.035 {
            c = c.map(|k| k * 0.72);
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
    gradient(wall, rgb(62, 40, 24), rgb(40, 26, 16), 5);
    // Two storeys of books: rows of spines between oak uprights.
    let colors = [
        rgb(120, 34, 28),
        rgb(34, 50, 100),
        rgb(34, 88, 52),
        rgb(170, 124, 62),
        rgb(84, 46, 26),
        rgb(206, 186, 140),
        rgb(96, 24, 44),
    ];
    let deck = wall.y + wall.h * 0.46;
    let shelf = |top: f32, bottom: f32, rows: usize, seed: usize| {
        let h = (bottom - top) / rows as f32;
        for r in 0..rows {
            let y = top + r as f32 * h;
            draw_rectangle(wall.x, y, wall.w, h, rgb(20, 13, 9));
            let mut x = wall.x;
            let mut k = seed + r * 17;
            while x < wall.x + wall.w {
                let w = 1.6 + ((k * 7) % 3) as f32 * 0.7;
                let tall = h * (0.62 + ((k * 5) % 4) as f32 * 0.08);
                draw_rectangle(
                    x,
                    y + h - tall - 1.0,
                    w - 0.4,
                    tall,
                    colors[(k * 11 + k / 3) % colors.len()],
                );
                x += w;
                k += 1;
            }
            draw_rectangle(wall.x, y + h - 1.0, wall.w, 1.0, rgb(112, 74, 40));
        }
    };
    shelf(wall.y + wall.h * 0.06, deck - wall.h * 0.04, 3, 1);
    shelf(deck + wall.h * 0.05, wall.y + wall.h, 4, 9);
    for k in 0..=6 {
        let x = wall.x + wall.w * k as f32 / 6.0;
        draw_rectangle(x - 1.5, wall.y, 3.0, wall.h, rgb(96, 62, 34));
    }
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.06, rgb(84, 54, 30));
    // The gallery: its deck, the brass rail and its balusters.
    draw_rectangle(wall.x, deck - wall.h * 0.04, wall.w, wall.h * 0.09, rgb(74, 46, 26));
    draw_line(
        wall.x,
        deck + wall.h * 0.04,
        wall.x + wall.w,
        deck + wall.h * 0.04,
        1.0,
        rgb(214, 170, 80),
    );
    let rail = deck - wall.h * 0.2;
    for k in 0..40 {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 40.0;
        draw_line(x, rail, x, deck - wall.h * 0.04, 0.8, rgba(16, 14, 14, 0.9));
    }
    draw_line(wall.x, rail, wall.x + wall.w, rail, 1.6, rgb(226, 182, 88));
    // The arched window on the dusk, with its glazing bars and curtains.
    let (wx, ww) = (wall.x + wall.w * 0.74, wall.w * 0.2);
    let (top, bottom) = (wall.y + wall.h * 0.2, wall.y + wall.h * 0.9);
    draw_rectangle(wx - ww * 0.62, wall.y, ww * 1.24, wall.h, rgb(70, 46, 28));
    draw_circle(wx, top, ww / 2.0, rgb(30, 44, 92));
    gradient(
        Rect::new(wx - ww / 2.0, top, ww, bottom - top),
        rgb(40, 60, 116),
        rgb(230, 150, 90),
        7,
    );
    draw_rectangle(
        wx - ww / 2.0,
        bottom - (bottom - top) * 0.16,
        ww,
        (bottom - top) * 0.16,
        rgb(12, 20, 22),
    );
    for k in -1..=1 {
        let x = wx + k as f32 * ww / 4.0;
        draw_line(x, top - ww * 0.4, x, bottom, 1.0, rgb(24, 18, 14));
    }
    for k in 0..3 {
        let y = top + (bottom - top) * k as f32 / 3.0;
        draw_line(wx - ww / 2.0, y, wx + ww / 2.0, y, 1.0, rgb(24, 18, 14));
    }
    for s in [-1.0f32, 1.0] {
        quad(
            vec2(wx + s * ww * 0.3, wall.y),
            vec2(wx + s * ww * 0.66, wall.y),
            vec2(wx + s * ww * 0.66, bottom + wall.h * 0.1),
            vec2(wx + s * ww * 0.5, bottom + wall.h * 0.1),
            rgb(28, 72, 48),
        );
    }
    // A ladder on its rail, and the globe before the window.
    let lx = wall.x + wall.w * 0.2;
    for dx in [0.0f32, 5.0] {
        draw_line(
            lx + dx + 5.0,
            wall.y + wall.h,
            lx + dx,
            deck + wall.h * 0.08,
            1.2,
            rgb(190, 136, 76),
        );
    }
    for k in 1..6 {
        let t = k as f32 / 6.0;
        let y = wall.y + wall.h - (wall.y + wall.h - deck - wall.h * 0.08) * t;
        draw_line(lx + 5.0 * (1.0 - t), y, lx + 5.0 * (1.0 - t) + 5.0, y, 1.0, rgb(190, 136, 76));
    }
    gradient(floor, rgb(126, 80, 42), rgb(70, 42, 22), 5);
    // The carpet: red border, blue field.
    let rug =
        Rect::new(floor.x + floor.w * 0.1, floor.y + floor.h * 0.3, floor.w * 0.8, floor.h * 0.7);
    draw_rectangle(rug.x, rug.y, rug.w, rug.h, rgb(118, 30, 26));
    draw_rectangle(rug.x + 4.0, rug.y + 3.0, rug.w - 8.0, rug.h, rgb(24, 32, 66));
    draw_line(rug.x + 2.0, rug.y + 1.5, rug.x + rug.w - 2.0, rug.y + 1.5, 1.0, rgb(210, 190, 140));
    let (gx, gy) = (wx - ww * 0.2, floor.y - wall.h * 0.16);
    draw_line(gx - 5.0, floor.y + 3.0, gx + 5.0, gy, 1.2, rgb(70, 44, 24));
    draw_line(gx + 5.0, floor.y + 3.0, gx - 5.0, gy, 1.2, rgb(70, 44, 24));
    draw_circle(gx, gy, wall.h * 0.11, rgb(136, 150, 120));
    draw_ellipse(gx - 1.5, gy - 1.0, wall.h * 0.05, wall.h * 0.035, rgb(176, 140, 76));
    draw_ellipse(gx, gy, wall.h * 0.15, wall.h * 0.025, rgb(150, 100, 52));
    crate::paint::draw_circle_lines(gx, gy, wall.h * 0.12, 1.0, rgb(226, 182, 88));
    // The long green shade over the table.
    let ly = wall.y + wall.h * 0.36;
    for s in [-1.0f32, 1.0] {
        draw_line(
            table_c.x + s * table_w * 0.2,
            wall.y,
            table_c.x + s * table_w * 0.2,
            ly,
            1.0,
            rgb(214, 170, 80),
        );
    }
    draw_ellipse(table_c.x, ly + 4.0, table_w * 0.36, 3.0, rgba(255, 236, 180, 0.9));
    quad(
        vec2(table_c.x - table_w * 0.3, ly - 3.0),
        vec2(table_c.x + table_w * 0.3, ly - 3.0),
        vec2(table_c.x + table_w * 0.36, ly + 4.0),
        vec2(table_c.x - table_w * 0.36, ly + 4.0),
        rgb(24, 140, 84),
    );
    draw_line(
        table_c.x - table_w * 0.36,
        ly + 4.0,
        table_c.x + table_w * 0.36,
        ly + 4.0,
        1.2,
        rgb(226, 182, 88),
    );
}
