//! Ultra's indirect light, worked out once while a hall is being made (on
//! the thread that makes it): rays are cast through the finished hall, so
//! that corners, shelves and the feet of the furniture darken as they do in
//! a real room, a red carpet warms the wall beside it, and what is polished
//! mirrors the room that is really there (see [`probe`]).
//!
//! Nothing of this runs while the game is played: the result is in the
//! colours of the vertices and in one small picture.

use macroquad::prelude::*;

use crate::coords::TABLE_HEIGHT;
use crate::gfx::{Kit, KitPart, Layer, MeshBuilder};
use crate::textures::Pixels;

/// How far a surface can darken or colour another (m).
const REACH: f32 = 2.2;
/// The rays cast from each point.
const RAYS: usize = 24;
/// Where the room is seen from in the picture of it: over the table, where
/// the balls, the cues and the rails that mirror it are.
pub const EYE: Vec3 = Vec3::new(0.0, TABLE_HEIGHT + 0.45, 0.0);

/// A triangle: a corner, its two edges, and what it looks like.
struct Tri {
    a: Vec3,
    e1: Vec3,
    e2: Vec3,
    colors: [Vec3; 3],
    uvs: [Vec2; 3],
    tex: Option<u16>,
}

/// A box of the tree: its children follow it (`left` = the next one) or,
/// for a leaf, its triangles.
struct Node {
    min: Vec3,
    max: Vec3,
    /// The right child, or the first triangle of a leaf.
    at: u32,
    /// How many triangles (0: not a leaf).
    count: u32,
}

/// The hall as rays see it.
pub struct Tracer {
    nodes: Vec<Node>,
    tris: Vec<Tri>,
    /// The mean colour of each texture.
    means: Vec<Vec3>,
}

/// What a ray meets: how far, which triangle and where on it.
struct Hit {
    t: f32,
    tri: usize,
    u: f32,
    v: f32,
}

fn rgb(c: [u8; 4]) -> Vec3 {
    vec3(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0
}

impl Tracer {
    /// `table`: the table's half size with its rails (it isn't in the kit:
    /// boxes stand in for it); none to leave it out.
    pub fn new(kit: &Kit, table: Option<Vec2>) -> Tracer {
        let mut tris = Vec::new();
        let solid = |p: &&KitPart| matches!(p.layer, Layer::Solid | Layer::Floor);
        let parts = kit.parts.iter().filter(solid).map(|p| (&p.mesh, p.tex));
        let living = kit.living.iter().filter(|p| p.kind.solid()).map(|p| (&p.mesh, p.tex));
        for (mesh, tex) in parts.chain(living) {
            for i in mesh.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|k| &mesh.vertices[i[k] as usize]);
                let (a, b, c) = (v[0].position, v[1].position, v[2].position);
                if (b - a).cross(c - a).length_squared() < 1e-12 {
                    continue;
                }
                tris.push(Tri {
                    a,
                    e1: b - a,
                    e2: c - a,
                    colors: v.map(|v| rgb(v.color)),
                    uvs: v.map(|v| v.uv),
                    tex: tex.map(|t| t as u16),
                });
            }
        }
        if let Some(table) = table {
            let top = TABLE_HEIGHT + 0.03;
            boxed(&mut tris, vec3(-table.x, top - 0.25, -table.y), vec3(table.x, top, table.y));
            for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let c = vec3(sx * (table.x - 0.25), 0.0, sz * (table.y - 0.22));
                boxed(&mut tris, c - vec3(0.07, 0.0, 0.07), c + vec3(0.07, top - 0.25, 0.07));
            }
        }
        let means = kit.textures.iter().map(|(p, _)| mean(p)).collect();
        let mut tracer = Tracer { nodes: Vec::with_capacity(tris.len()), tris, means };
        let n = tracer.tris.len();
        tracer.split(0, n);
        tracer
    }

    /// Builds the tree over the triangles `from..to`.
    fn split(&mut self, from: usize, to: usize) {
        let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
        let (mut cmin, mut cmax) = (Vec3::MAX, Vec3::MIN);
        for t in &self.tris[from..to] {
            for p in [t.a, t.a + t.e1, t.a + t.e2] {
                (min, max) = (min.min(p), max.max(p));
            }
            let c = t.a + (t.e1 + t.e2) / 3.0;
            (cmin, cmax) = (cmin.min(c), cmax.max(c));
        }
        let me = self.nodes.len();
        self.nodes.push(Node { min, max, at: from as u32, count: (to - from) as u32 });
        let size = cmax - cmin;
        if to - from <= 4 || size.max_element() < 1e-5 {
            return;
        }
        let axis = if size.x >= size.y && size.x >= size.z {
            0
        } else if size.y >= size.z {
            1
        } else {
            2
        };
        let middle = (from + to) / 2;
        let key = |t: &Tri| t.a[axis] + (t.e1[axis] + t.e2[axis]) / 3.0;
        self.tris[from..to].select_nth_unstable_by(middle - from, |a, b| key(a).total_cmp(&key(b)));
        self.split(from, middle);
        let right = self.nodes.len() as u32;
        self.split(middle, to);
        self.nodes[me].at = right;
        self.nodes[me].count = 0;
    }

    /// The nearest thing from `p` along `d` (unit), within `most` metres.
    fn cast(&self, p: Vec3, d: Vec3, most: f32) -> Option<Hit> {
        let inv = Vec3::ONE / vec3(nudge(d.x), nudge(d.y), nudge(d.z));
        let mut best = Hit { t: most, tri: usize::MAX, u: 0.0, v: 0.0 };
        let mut stack = [0u32; 48];
        let mut depth = 1;
        while depth > 0 {
            depth -= 1;
            let k = stack[depth] as usize;
            let node = &self.nodes[k];
            let (a, b) = ((node.min - p) * inv, (node.max - p) * inv);
            let near = a.min(b).max_element();
            let far = a.max(b).min_element();
            if near > far || far < 0.0 || near > best.t {
                continue;
            }
            if node.count == 0 {
                if depth + 2 <= stack.len() {
                    stack[depth] = node.at;
                    stack[depth + 1] = k as u32 + 1;
                    depth += 2;
                }
                continue;
            }
            let first = node.at as usize;
            let here = &self.tris[first..first + node.count as usize];
            for (i, t) in (first..).zip(here) {
                let h = d.cross(t.e2);
                let det = t.e1.dot(h);
                if det.abs() < 1e-9 {
                    continue;
                }
                let s = (p - t.a) / det;
                let u = s.dot(h);
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = s.cross(t.e1);
                let v = d.dot(q);
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let at = t.e2.dot(q);
                if at > 1e-4 && at < best.t {
                    best = Hit { t: at, tri: i, u, v };
                }
            }
        }
        (best.tri != usize::MAX).then_some(best)
    }

    /// The colour of what was hit, its texture at its mean.
    fn color(&self, h: &Hit) -> Vec3 {
        let t = &self.tris[h.tri];
        let c = t.colors[0] * (1.0 - h.u - h.v) + t.colors[1] * h.u + t.colors[2] * h.v;
        c * t.tex.map_or(Vec3::ONE, |k| self.means[k as usize])
    }

    /// How the light at `p` (facing `n`) changes with what is round it: kept
    /// out by what is near, tinted by what that reflects.
    fn indirect(&self, p: Vec3, n: Vec3, rays: &[Vec3]) -> Vec3 {
        let (side, up) = n.any_orthonormal_pair();
        let from = p + n * 0.008;
        let (mut kept, mut back) = (0.0, Vec3::ZERO);
        for r in rays {
            let d = side * r.x + up * r.y + n * r.z;
            if let Some(h) = self.cast(from, d, REACH) {
                let near = 1.0 - h.t / REACH;
                kept += near * near;
                back += self.color(&h) * near;
            }
        }
        let k = 1.0 / rays.len() as f32;
        Vec3::splat(1.0 - 0.8 * (kept * k).min(1.0)) + back * k * 1.25
    }
}

/// Never quite zero (a ray along an axis).
fn nudge(x: f32) -> f32 {
    if x.abs() < 1e-7 { 1e-7f32.copysign(x) } else { x }
}

fn mean(p: &Pixels) -> Vec3 {
    let n = p.rgba.len() / 4;
    let step = (n / 4096).max(1);
    let mut sum = Vec3::ZERO;
    let mut count = 0.0;
    for k in (0..n).step_by(step) {
        sum += vec3(p.rgba[4 * k] as f32, p.rgba[4 * k + 1] as f32, p.rgba[4 * k + 2] as f32);
        count += 1.0;
    }
    sum / (255.0 * f32::max(count, 1.0))
}

/// A box standing in for the table: dark wood, green on top.
fn boxed(tris: &mut Vec<Tri>, min: Vec3, max: Vec3) {
    let p = |k: usize| {
        vec3(
            if k & 1 == 0 { min.x } else { max.x },
            if k & 2 == 0 { min.y } else { max.y },
            if k & 4 == 0 { min.z } else { max.z },
        )
    };
    let (wood, cloth) = (vec3(0.12, 0.07, 0.04), vec3(0.05, 0.3, 0.14));
    for (q, color) in [
        ([0, 1, 3, 2], wood),
        ([4, 5, 7, 6], wood),
        ([0, 2, 6, 4], wood),
        ([1, 3, 7, 5], wood),
        ([0, 1, 5, 4], wood),
        ([2, 3, 7, 6], cloth),
    ] {
        for (a, b, c) in [(q[0], q[1], q[2]), (q[0], q[2], q[3])] {
            let a = p(a);
            tris.push(Tri {
                a,
                e1: p(b) - a,
                e2: p(c) - a,
                colors: [color; 3],
                uvs: [Vec2::ZERO; 3],
                tex: None,
            });
        }
    }
}

/// Directions spread over the half sphere round z, more of them upright (as
/// much as each counts for the light on a surface). The same for every
/// point: neighbours agree, and nothing looks grainy.
fn directions() -> Vec<Vec3> {
    (0..RAYS)
        .map(|k| {
            let r = ((k as f32 + 0.5) / RAYS as f32).sqrt();
            let a = k as f32 * 2.399_963;
            vec3(r * a.cos(), r * a.sin(), (1.0 - r * r).max(0.0).sqrt())
        })
        .collect()
}

/// Lights the baked parts of `kit` again with what the room itself keeps
/// out and sends back.
pub fn relight(kit: &mut Kit, tracer: &Tracer) {
    let rays = directions();
    // (One is left for the game, which goes on being drawn meanwhile.)
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() - 1).clamp(1, 8);
    let before = light(kit);
    for part in kit.parts.iter_mut().filter(|p| lit(p)) {
        let size = part.mesh.vertices.len().div_ceil(threads).max(256);
        let inward = inward(&part.mesh);
        std::thread::scope(|s| {
            for (some, inward) in part.mesh.vertices.chunks_mut(size).zip(inward.chunks(size)) {
                let rays = &rays;
                s.spawn(move || {
                    for (v, inward) in some.iter_mut().zip(inward) {
                        let n = v.normal.truncate();
                        if n.length_squared() < 0.25 {
                            continue;
                        }
                        let k = tracer.indirect(v.position + *inward, n.normalize(), rays);
                        for (c, k) in v.color.iter_mut().zip(k.to_array()) {
                            *c = (*c as f32 * k).min(255.0) as u8;
                        }
                    }
                });
            }
        });
    }
    // The light is moved about, not taken away: the room as a whole stays as
    // bright as it was lit.
    brighten(kit, (before / light(kit).max(0.01)).clamp(1.0, 1.3));
}

/// How far from each corner of `mesh` its light is looked at: a little way
/// in, over the faces that meet there, along the surface. (A picture's four
/// corners are tucked under its frame, a wall's in the corner of the room:
/// judged right there, the whole of a big face went dark.)
fn inward(mesh: &MeshBuilder) -> Vec<Vec3> {
    let mut sums = vec![(Vec3::ZERO, 0.0f32); mesh.vertices.len()];
    for i in mesh.indices.as_chunks::<3>().0 {
        let p = [0, 1, 2].map(|k| mesh.vertices[i[k] as usize].position);
        let area = (p[1] - p[0]).cross(p[2] - p[0]).length();
        let middle = (p[0] + p[1] + p[2]) / 3.0;
        for (k, p) in i.iter().zip(p) {
            let sum = &mut sums[*k as usize];
            *sum = (sum.0 + (middle - p) * area, sum.1 + area);
        }
    }
    sums.into_iter()
        .zip(&mesh.vertices)
        .map(|((sum, area), v)| {
            let n = v.normal.truncate().normalize_or_zero();
            let d = sum / area.max(1e-9) * 0.35;
            (d - n * d.dot(n)).clamp_length_max(0.25)
        })
        .collect()
}

/// Whether `part` is lit by the hall's lights.
fn lit(part: &KitPart) -> bool {
    part.baked && part.layer != Layer::Lamp
}

/// How much light falls on the baked parts, on average.
fn light(kit: &Kit) -> f32 {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for part in kit.parts.iter().filter(|p| lit(p)) {
        n += part.mesh.vertices.len();
        for v in &part.mesh.vertices {
            sum +=
                (v.color[0] as f64) * 0.3 + (v.color[1] as f64) * 0.59 + (v.color[2] as f64) * 0.11;
        }
    }
    (sum / n.max(1) as f64) as f32
}

fn brighten(kit: &mut Kit, k: f32) {
    for part in kit.parts.iter_mut().filter(|p| lit(p)) {
        for v in &mut part.mesh.vertices {
            for c in &mut v.color[..3] {
                *c = (*c as f32 * k).min(255.0) as u8;
            }
        }
    }
}

/// Lets the eye get used to a dark room: a dim one is shown a little
/// brighter (`probe`: what is seen all round), a bright one as it is.
pub fn adapt(kit: &mut Kit, probe: &mut Pixels) {
    let seen = mean(probe).dot(vec3(0.3, 0.59, 0.11));
    let k = (0.17 / seen.max(0.01)).powf(0.5).clamp(1.0, 2.1);
    brighten(kit, k);
    for c in probe.rgba.as_chunks_mut::<4>().0 {
        for x in &mut c[..3] {
            *x = (*x as f32 * k).min(255.0) as u8;
        }
    }
}

/// The side of the picture [`probe`] makes.
pub const PROBE: usize = 256;

/// The direction of the column `x` and the row `y` of a picture of the
/// whole room, `w` by `h` (its first and last columns are the same place, so
/// that it closes without a seam).
fn towards(x: usize, y: usize, w: usize, h: usize) -> Vec3 {
    let a = (x as f32 / (w - 1) as f32 - 0.5) * std::f32::consts::TAU;
    let b = y as f32 / (h - 1) as f32 * std::f32::consts::PI;
    vec3(a.cos() * b.sin(), b.cos(), a.sin() * b.sin())
}

/// A picture of the room all round, seen from [`EYE`]: sharp on top (256 by
/// 128), then blurred for what is only satin (128 by 64) and for what is
/// nearly matte (64 by 32).
pub fn probe(kit: &Kit, tracer: &Tracer) -> Pixels {
    let mut rgba = vec![255u8; PROBE * PROBE * 4];
    let put = |rgba: &mut [u8], x: usize, y: usize, c: Vec3| {
        let c = c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
        rgba[(y * PROBE + x) * 4..][..3].copy_from_slice(&[c.x as u8, c.y as u8, c.z as u8]);
    };
    let sharp: Vec<Vec3> = (0..PROBE * PROBE / 2)
        .map(|k| {
            let d = towards(k % PROBE, k / PROBE, PROBE, PROBE / 2);
            // (Past everything there is: the dark.)
            let Some(h) = tracer.cast(EYE, d, 60.0) else { return Vec3::ZERO };
            let t = &tracer.tris[h.tri];
            let c = t.colors[0] * (1.0 - h.u - h.v) + t.colors[1] * h.u + t.colors[2] * h.v;
            let uv = t.uvs[0] * (1.0 - h.u - h.v) + t.uvs[1] * h.u + t.uvs[2] * h.v;
            c * t.tex.map_or(Vec3::ONE, |k| sample(&kit.textures[k as usize].0, uv))
        })
        .collect();
    for (k, c) in sharp.iter().enumerate() {
        put(&mut rgba, k % PROBE, k / PROBE, *c);
    }
    // The blurred ones, from a small copy of the sharp one.
    let (sw, sh) = (64, 32);
    let small: Vec<(Vec3, Vec3, f32)> = (0..sw * sh)
        .map(|k| {
            let (x, y) = (k % sw, k / sw);
            let mut c = Vec3::ZERO;
            for j in 0..16 {
                let (px, py) = (x * 4 + j % 4, y * 4 + j / 4);
                c += sharp[py * PROBE + px];
            }
            let d = towards(x, y, sw, sh);
            (d, c / 16.0, (1.0 - d.y * d.y).max(0.0).sqrt() + 0.01)
        })
        .collect();
    for (w, top, power) in [(128usize, 128usize, 90), (64, 192, 9)] {
        for k in 0..w * w / 2 {
            let d = towards(k % w, k / w, w, w / 2);
            let (mut sum, mut weight) = (Vec3::ZERO, 1e-6);
            for (e, c, area) in &small {
                let cos = d.dot(*e);
                if cos > 0.2 {
                    let m = cos.powi(power) * area;
                    sum += *c * m;
                    weight += m;
                }
            }
            put(&mut rgba, k % w, top + k / w, sum / weight);
        }
    }
    Pixels { width: PROBE as u16, height: PROBE as u16, rgba }
}

/// The texture `p` at `uv` (it tiles).
fn sample(p: &Pixels, uv: Vec2) -> Vec3 {
    let (w, h) = (p.width as usize, p.height as usize);
    let x = (uv.x.rem_euclid(1.0) * w as f32) as usize % w;
    let y = (uv.y.rem_euclid(1.0) * h as f32) as usize % h;
    let i = (y * w + x) * 4;
    rgb([p.rgba[i], p.rgba[i + 1], p.rgba[i + 2], 255])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Surface;

    /// A white floor with a red wall at x = 2.
    fn corner() -> Kit {
        let mut kit = Kit::default();
        let mut floor = MeshBuilder::default();
        floor.grid(vec3(-4.0, 0.0, 4.0), Vec3::X * 6.0, Vec3::Z * -8.0, 12, 12, WHITE, 1.0);
        kit.add_baked(floor, None, Surface::UNLIT, Layer::Floor);
        let mut wall = MeshBuilder::default();
        let red = Color::new(0.8, 0.1, 0.1, 1.0);
        wall.quad(
            [vec3(2.0, 0.0, 4.0), vec3(2.0, 0.0, -4.0), vec3(2.0, 3.0, -4.0), vec3(2.0, 3.0, 4.0)],
            [Vec2::ZERO; 4],
            red,
        );
        kit.add(wall, None, Surface::UNLIT, Layer::Solid);
        kit
    }

    #[test]
    fn a_big_face_is_judged_inside_its_edges() {
        let mut mb = MeshBuilder::default();
        let p = |x: f32, y: f32| vec3(x, y, 0.0);
        mb.quad([p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)], [Vec2::ZERO; 4], WHITE);
        for (v, d) in mb.vertices.iter().zip(inward(&mb)) {
            let q = v.position + d;
            assert!(q.z == 0.0 && q.x > 0.05 && q.x < 0.95 && q.y > 0.05 && q.y < 0.95, "{q}");
        }
    }

    #[test]
    fn a_ray_meets_the_nearest_thing() {
        let t = Tracer::new(&corner(), Some(vec2(0.5, 0.5)));
        let hit = t.cast(vec3(0.0, 2.0, 3.0), Vec3::X, 9.0).expect("the wall");
        assert!((hit.t - 2.0).abs() < 1e-3);
        assert!(t.cast(vec3(0.0, 2.0, 3.0), Vec3::Y, 9.0).is_none());
        let down = t.cast(vec3(0.0, 2.0, 0.0), -Vec3::Y, 9.0).expect("the table");
        assert!((down.t - (2.0 - TABLE_HEIGHT - 0.03)).abs() < 1e-3);
    }

    #[test]
    fn a_corner_darkens_and_takes_the_colour_of_the_wall() {
        let t = Tracer::new(&corner(), Some(vec2(0.5, 0.5)));
        let rays = directions();
        let open = t.indirect(vec3(-3.5, 0.0, 3.5), Vec3::Y, &rays);
        let near = t.indirect(vec3(1.95, 0.0, 3.0), Vec3::Y, &rays);
        assert!(open.x > 0.95, "{open}");
        assert!(near.y < open.y - 0.15, "{near}");
        assert!(near.x > near.y + 0.1, "{near}");
    }

    #[test]
    fn the_picture_of_the_room_closes_without_a_seam() {
        let (a, b) = (towards(0, 20, 256, 128), towards(255, 20, 256, 128));
        assert!(a.distance(b) < 1e-4);
        let kit = corner();
        let p = probe(&kit, &Tracer::new(&kit, None));
        assert_eq!(p.rgba.len(), PROBE * PROBE * 4);
        // Straight towards the wall (x): red.
        let i = (64 * PROBE + PROBE / 2) * 4;
        assert!(p.rgba[i] > 150 && p.rgba[i + 1] < 60);
    }
}
