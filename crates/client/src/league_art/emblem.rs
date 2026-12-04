//! The leagues' emblems as pictures: a small vector illustrator and the
//! twelve drawings made with it.
//!
//! The style is that of a sticker: chunky shapes in flat colours with a
//! lighter face towards the light and a darker one away from it, a thick
//! dark outline around every object, a soft shadow under it, and one big
//! object from a pool hall standing out of its badge.
//!
//! A drawing is a list of groups painted one over the other; a group is an
//! object (the badge, a cue, a ball…) made of shapes in its own
//! coordinates, placed, turned and scaled as one, outlined as one. A shape
//! is a signed distance (a polygon, a circle, an ellipse, a tapered stroke,
//! a star), grown or shrunk, kept inside or outside other shapes, and
//! filled with a colour or a gradient: edges are smoothed from the
//! distance, so a picture is sharp at any size.
//!
//! Nothing here knows about the game: `render` takes a league's place in
//! the table (0 the Rookie … 11 the Legend) and gives pixels.

use macroquad::prelude::{Vec2, Vec3, Vec4, vec2, vec3, vec4};

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A shape's outline, as a signed distance.
#[derive(Clone)]
enum Prim {
    Poly(Vec<Vec2>),
    Circle(Vec2, f32),
    /// Centre, radii, turn (radians).
    Ellipse(Vec2, Vec2, f32),
    /// A stroke from one point to another, with a radius at each end.
    Stroke(Vec2, Vec2, f32, f32),
    /// Centre, outer radius, the inner corners' share of it, turn (radians).
    Star(Vec2, f32, f32, f32),
}

fn turned(p: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(p.x * c - p.y * s, p.x * s + p.y * c)
}

impl Prim {
    fn distance(&self, p: Vec2) -> f32 {
        match self {
            Prim::Poly(v) => {
                let mut d = (p - v[0]).length_squared();
                let mut sign = 1.0;
                let mut j = v.len() - 1;
                for i in 0..v.len() {
                    let (e, w) = (v[j] - v[i], p - v[i]);
                    let b = w - e * (w.dot(e) / e.dot(e)).clamp(0.0, 1.0);
                    d = d.min(b.length_squared());
                    let c = [p.y >= v[i].y, p.y < v[j].y, e.x * w.y > e.y * w.x];
                    if c == [true; 3] || c == [false; 3] {
                        sign = -sign;
                    }
                    j = i;
                }
                sign * d.sqrt()
            }
            Prim::Circle(c, r) => (p - *c).length() - r,
            Prim::Ellipse(c, r, turn) => {
                let q = turned(p - *c, -turn);
                let k0 = (q / *r).length();
                let k1 = (q / (*r * *r)).length();
                if k1 < 1e-6 { -r.x.min(r.y) } else { k0 * (k0 - 1.0) / k1 }
            }
            Prim::Stroke(a, b, ra, rb) => {
                let (pa, ba) = (p - *a, *b - *a);
                let t = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
                (pa - ba * t).length() - (ra + (rb - ra) * t)
            }
            Prim::Star(c, r, inner, turn) => {
                let q = turned(p - *c, -turn);
                let k1 = vec2(0.809_017, -0.587_785);
                let k2 = vec2(-k1.x, k1.y);
                let mut q = vec2(q.x.abs(), -q.y);
                q -= 2.0 * k1.dot(q).max(0.0) * k1;
                q -= 2.0 * k2.dot(q).max(0.0) * k2;
                q.x = q.x.abs();
                q.y -= r;
                let ba = *inner * vec2(-k1.y, k1.x) - vec2(0.0, 1.0);
                let h = (q.dot(ba) / ba.dot(ba)).clamp(0.0, *r);
                (q - ba * h).length() * (q.y * ba.x - q.x * ba.y).signum()
            }
        }
    }

    /// A box the shape is inside.
    fn bounds(&self) -> (Vec2, Vec2) {
        match self {
            Prim::Poly(v) => {
                v.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| {
                    (lo.min(*p), hi.max(*p))
                })
            }
            Prim::Circle(c, r) | Prim::Star(c, r, ..) => {
                (*c - Vec2::splat(*r), *c + Vec2::splat(*r))
            }
            Prim::Ellipse(c, r, _) => {
                let m = r.x.max(r.y);
                (*c - Vec2::splat(m), *c + Vec2::splat(m))
            }
            Prim::Stroke(a, b, ra, rb) => {
                let m = Vec2::splat(ra.max(*rb));
                (a.min(*b) - m, a.max(*b) + m)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Fill {
    Flat(Vec3),
    /// From a colour at one point to another colour at another.
    Linear(Vec2, Vec2, Vec3, Vec3),
}

impl Fill {
    fn at(&self, p: Vec2) -> Vec3 {
        match self {
            Fill::Flat(c) => *c,
            Fill::Linear(a, b, ca, cb) => {
                let ab = *b - *a;
                ca.lerp(*cb, ((p - *a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0))
            }
        }
    }
}

struct Shape {
    prim: Prim,
    grow: f32,
    fill: Fill,
    alpha: f32,
    /// Shapes it stays inside, and shapes cut out of it (each grown).
    clip: Vec<(Prim, f32)>,
    cut: Vec<(Prim, f32)>,
    lo: Vec2,
    hi: Vec2,
}

impl Shape {
    fn new(prim: Prim, fill: Fill) -> Shape {
        Shape {
            prim,
            grow: 0.0,
            fill,
            alpha: 1.0,
            clip: Vec::new(),
            cut: Vec::new(),
            lo: Vec2::ZERO,
            hi: Vec2::ZERO,
        }
    }
    fn grow(mut self, by: f32) -> Shape {
        self.grow = by;
        self
    }
    fn alpha(mut self, alpha: f32) -> Shape {
        self.alpha = alpha;
        self
    }
    fn clip(mut self, prim: &Prim, grow: f32) -> Shape {
        self.clip.push((prim.clone(), grow));
        self
    }
    fn cut(mut self, prim: &Prim, grow: f32) -> Shape {
        self.cut.push((prim.clone(), grow));
        self
    }
    fn distance(&self, p: Vec2) -> f32 {
        let mut d = self.prim.distance(p) - self.grow;
        for (prim, grow) in &self.clip {
            d = d.max(prim.distance(p) - grow);
        }
        for (prim, grow) in &self.cut {
            d = d.max(grow - prim.distance(p));
        }
        d
    }
}

/// The most shapes a group has.
const SHAPES: usize = 96;

/// Where a group's shadow falls (the light comes from the top left).
const SHADOW: Vec2 = Vec2::new(0.03, 0.055);

struct Group {
    shapes: Vec<Shape>,
    /// The outline's colour and width (0: none).
    ink: Vec3,
    outline: f32,
    /// How dark its shadow is (0: none).
    shadow: f32,
    /// Where its own coordinates are in the picture.
    at: Vec2,
    turn: f32,
    scale: f32,
    lo: Vec2,
    hi: Vec2,
}

impl Group {
    fn new(ink: Vec3, outline: f32) -> Group {
        Group {
            shapes: Vec::new(),
            ink,
            outline,
            shadow: 0.0,
            at: Vec2::ZERO,
            turn: 0.0,
            scale: 1.0,
            lo: Vec2::ZERO,
            hi: Vec2::ZERO,
        }
    }
    fn shadow(mut self, dark: f32) -> Group {
        self.shadow = dark;
        self
    }
    /// At `at`, turned `degrees` clockwise, `scale` times its size.
    fn placed(mut self, at: Vec2, degrees: f32, scale: f32) -> Group {
        (self.at, self.turn, self.scale) = (at, degrees.to_radians(), scale);
        self
    }
    fn add(&mut self, shape: Shape) {
        assert!(self.shapes.len() < SHAPES);
        self.shapes.push(shape);
    }
    fn flat(&mut self, prim: Prim, colour: Vec3) {
        self.add(Shape::new(prim, Fill::Flat(colour)));
    }
    /// The picture's point `p` in the group's coordinates.
    fn local(&self, p: Vec2) -> Vec2 {
        turned(p - self.at, -self.turn) / self.scale
    }
    /// Works out the boxes the shapes and the group are inside.
    fn seal(mut self) -> Group {
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for s in &mut self.shapes {
            let (a, b) = s.prim.bounds();
            let g = Vec2::splat(s.grow.max(0.0));
            (s.lo, s.hi) = (a - g, b + g);
            for corner in [s.lo, vec2(s.hi.x, s.lo.y), s.hi, vec2(s.lo.x, s.hi.y)] {
                let q = turned(corner * self.scale, self.turn) + self.at;
                (lo, hi) = (lo.min(q), hi.max(q));
            }
        }
        let reach = Vec2::splat(self.outline * self.scale + 0.14);
        (self.lo, self.hi) = (lo - reach, hi + reach);
        self
    }
}

/// One sample of a drawing at `p`: premultiplied colour and coverage.
/// `px`: a pixel, in the picture's units.
fn sample(groups: &[Group], p: Vec2, px: f32) -> Vec4 {
    let mut out = Vec4::ZERO;
    let mut over = |c: Vec3, a: f32| {
        if a > 0.0 {
            let a = a.min(1.0);
            out = vec4(c.x, c.y, c.z, 1.0) * a + out * (1.0 - a);
        }
    };
    let mut d = [0.0f32; SHAPES];
    for g in groups {
        if p.x < g.lo.x || p.y < g.lo.y || p.x > g.hi.x || p.y > g.hi.y {
            continue;
        }
        let q = g.local(p);
        // A pixel and the outline, in the group's units.
        let (e, line) = (px / g.scale, g.outline);
        let far = line + e;
        let mut union = f32::MAX;
        for (i, s) in g.shapes.iter().enumerate() {
            let outside = (s.lo - q).max(q - s.hi).max_element();
            d[i] = if outside > far { f32::MAX } else { s.distance(q) };
            // What can be seen through does not make the outline.
            if s.alpha >= 1.0 {
                union = union.min(d[i]);
            }
        }
        if g.shadow > 0.0 {
            let qs = g.local(p - SHADOW);
            let mut ds = f32::MAX;
            for s in g.shapes.iter().filter(|s| s.alpha >= 1.0) {
                if (s.lo - qs).max(qs - s.hi).max_element() < 0.1 {
                    ds = ds.min(s.distance(qs));
                }
            }
            over(Vec3::ZERO, g.shadow * smooth(0.07, -0.03, ds - line));
        }
        if line > 0.0 {
            over(g.ink, smooth(e, -e, union - line));
        }
        for (i, s) in g.shapes.iter().enumerate() {
            if d[i] < e {
                over(s.fill.at(q), smooth(e, -e, d[i]) * s.alpha);
            }
        }
    }
    out
}

const fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

/// Three tones of a material: towards the light, its own, away from it.
#[derive(Clone, Copy)]
struct Tones {
    light: Vec3,
    mid: Vec3,
    dark: Vec3,
}

const fn tones(light: Vec3, mid: Vec3, dark: Vec3) -> Tones {
    Tones { light, mid, dark }
}

const GOLD: Tones = tones(rgb(1.0, 0.93, 0.50), rgb(1.0, 0.74, 0.16), rgb(0.86, 0.48, 0.06));
const SILVER: Tones = tones(rgb(0.97, 0.98, 1.0), rgb(0.76, 0.80, 0.88), rgb(0.48, 0.53, 0.64));
const BRONZE: Tones = tones(rgb(1.0, 0.72, 0.46), rgb(0.86, 0.48, 0.25), rgb(0.58, 0.28, 0.13));
const STONE: Tones = tones(rgb(0.72, 0.76, 0.84), rgb(0.50, 0.55, 0.64), rgb(0.32, 0.36, 0.45));
const WOOD: Tones = tones(rgb(0.98, 0.74, 0.42), rgb(0.84, 0.54, 0.24), rgb(0.60, 0.33, 0.12));

const WHITE: Vec3 = rgb(1.0, 1.0, 1.0);
const BLACK: Vec3 = rgb(0.0, 0.0, 0.0);
const INK_WARM: Vec3 = rgb(0.22, 0.10, 0.06);
const INK_COOL: Vec3 = rgb(0.08, 0.09, 0.18);
const IVORY: Vec3 = rgb(0.98, 0.97, 0.92);

/// The outline's width, for every object.
const LINE: f32 = 0.042;

fn poly(points: &[(f32, f32)]) -> Prim {
    Prim::Poly(points.iter().map(|p| Vec2::from(*p)).collect())
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Prim {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

/// Everything above and to the left of the line x + y = `k`: where the
/// light falls.
fn lit(k: f32) -> Prim {
    poly(&[(-4.0, -4.0), (k + 4.0, -4.0), (-4.0, k + 4.0)])
}

fn down(a: Vec3, b: Vec3, y0: f32, y1: f32) -> Fill {
    Fill::Linear(vec2(0.0, y0), vec2(0.0, y1), a, b)
}

/// The badge's shield: flat sides down to a bend, then curving into its
/// foot; a small peak in the middle of its top.
fn shield() -> Prim {
    let (half, top, bend, foot, peak) = (0.68, -0.70, 0.0, 0.88, 0.07);
    let mut v = vec![vec2(0.0, top - peak), vec2(half, top)];
    let (a, c, b) = (vec2(half, bend), vec2(half, bend + (foot - bend) * 0.64), vec2(0.0, foot));
    for i in 0..=12 {
        let t = i as f32 / 12.0;
        v.push(a.lerp(c, t).lerp(c.lerp(b, t), t));
    }
    for i in (1..v.len() - 1).rev() {
        v.push(vec2(-v[i].x, v[i].y));
    }
    Prim::Poly(v)
}

/// A badge: its rim's metal, its field's colours (top, bottom) and what
/// stands out of its rim (0: nothing; 1: horns; 2: horns and fins; 3: a
/// sunburst too).
struct Badge {
    rim: Tones,
    field: [Vec3; 2],
    ink: Vec3,
    ornate: u8,
}

fn badge(b: &Badge) -> Group {
    let s = shield();
    let mut g = Group::new(b.ink, LINE).shadow(0.45);
    let rim = down(b.rim.mid, b.rim.dark, -0.5, 0.95);
    // What stands out of the rim, of the same metal (under it: one outline).
    if b.ornate >= 3 {
        // A sunburst: long and short rays in turn.
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            let reach = if i % 2 == 0 { 1.10 } else { 0.96 };
            let (tip, w) = (turned(vec2(0.0, -reach), a), turned(vec2(0.11, 0.0), a));
            let c = vec2(0.0, 0.04);
            let ray = Prim::Poly(vec![c + tip, c + w, c - w]);
            let tone = if (i + 14) % 16 < 8 { b.rim.mid } else { b.rim.light };
            g.flat(ray, tone);
        }
    }
    if b.ornate >= 1 {
        for side in [-1.0, 1.0] {
            // Horns at the top corners.
            let horn = poly(&[(side * 0.46, -0.66), (side * 0.90, -0.98), (side * 0.76, -0.40)]);
            g.add(Shape::new(horn.clone(), rim).grow(0.02));
            let face = poly(&[(side * 0.50, -0.66), (side * 0.86, -0.92), (side * 0.66, -0.60)]);
            g.add(Shape::new(face, Fill::Flat(b.rim.light)).clip(&horn, 0.0));
        }
    }
    if b.ornate >= 2 {
        for side in [-1.0, 1.0] {
            // Fins low on the sides.
            let fin = poly(&[(side * 0.60, 0.10), (side * 0.98, 0.30), (side * 0.50, 0.56)]);
            g.add(Shape::new(fin.clone(), rim).grow(0.02));
            let face = poly(&[(side * 0.60, 0.14), (side * 0.92, 0.30), (side * 0.60, 0.34)]);
            g.add(Shape::new(face, Fill::Flat(b.rim.light)).clip(&fin, 0.0));
        }
    }
    // The rim: its side, its lit top face, its inner slope.
    g.add(Shape::new(s.clone(), rim).grow(0.05));
    g.add(
        Shape::new(s.clone(), Fill::Flat(b.rim.light))
            .grow(0.05)
            .cut(&s, -0.025)
            .clip(&lit(0.1), 0.0),
    );
    g.add(
        Shape::new(s.clone(), down(b.rim.dark, b.rim.light, -0.7, 0.9)).grow(-0.025).cut(&s, -0.09),
    );
    // The field, in its own dark line.
    g.add(Shape::new(s.clone(), Fill::Flat(b.ink)).grow(-0.085));
    g.add(Shape::new(s.clone(), down(b.field[0], b.field[1], -0.7, 0.85)).grow(-0.115));
    // Its lower half a shade deeper, and a streak of light across the top.
    let chevron = poly(&[(-1.0, 0.02), (0.0, 0.34), (1.0, 0.02), (1.0, 1.2), (-1.0, 1.2)]);
    g.add(Shape::new(chevron, Fill::Flat(b.field[1] * 0.72)).alpha(0.55).clip(&s, -0.115));
    let streak = poly(&[(-0.9, -0.08), (-0.1, -0.9), (0.2, -0.9), (-0.9, 0.22)]);
    g.add(Shape::new(streak, Fill::Flat(WHITE)).alpha(0.09).clip(&s, -0.115));
    g.seal()
}

/// A tapering, leaning shape from `base` towards `angle` (clockwise from
/// straight up), `len` long and `width` wide at its foot, curving to one
/// side by `bend`: a tongue of flame, a feather.
fn tongue(base: Vec2, angle: f32, len: f32, width: f32, bend: f32) -> Prim {
    let dir = turned(vec2(0.0, -1.0), angle.to_radians());
    let perp = vec2(-dir.y, dir.x);
    let n = 10;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = base + dir * len * t + perp * bend * len * t * t;
        let w = width * (1.0 - t).powf(0.85) * (1.0 + 0.3 * (t * std::f32::consts::PI).sin());
        left.push(c - perp * w);
        right.push(c + perp * w);
    }
    left.extend(right.into_iter().rev());
    Prim::Poly(left)
}

/// The number on a ball (the 8 or the 9), `size` its half height, at `at`.
fn numeral(g: &mut Group, at: Vec2, size: f32, number: u8) {
    let ink = INK_COOL;
    let ring = |g: &mut Group, c: Vec2, r: f32, thick: f32| {
        let o = Prim::Circle(at + c * size, (r + thick) * size);
        g.add(Shape::new(o.clone(), Fill::Flat(ink)).cut(&o, -2.0 * thick * size));
    };
    if number == 8 {
        ring(g, vec2(0.0, -0.36), 0.25, 0.115);
        ring(g, vec2(0.0, 0.30), 0.31, 0.115);
    } else {
        // A 9: a ring and its tail, curving down and back.
        ring(g, vec2(0.0, -0.26), 0.30, 0.115);
        let (a, c, b) = (vec2(0.30, -0.22), vec2(0.34, 0.52), vec2(-0.26, 0.62));
        let n = 10;
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let at_t = |t: f32| a.lerp(c, t).lerp(c.lerp(b, t), t);
            let (p0, p1) = (at + at_t(t0) * size, at + at_t(t1) * size);
            g.flat(Prim::Stroke(p0, p1, 0.115 * size, 0.115 * size), ink);
        }
    }
}

/// A pool ball at `c`: `colour` all over or, `striped`, as a band on
/// white; its number in a white circle (0: none, 255: a blank circle).
fn ball(g: &mut Group, c: Vec2, r: f32, colour: Vec3, striped: bool, number: u8) {
    let body = Prim::Circle(c, r);
    let shade = |col: Vec3| {
        Fill::Linear(c - Vec2::splat(r * 0.7), c + Vec2::splat(r * 0.7), col * 1.12, col * 0.86)
    };
    if striped {
        g.add(Shape::new(body.clone(), shade(IVORY)));
        let band: Vec<Vec2> = [(-1.2, -0.52), (1.2, -0.52), (1.2, 0.52), (-1.2, 0.52)]
            .iter()
            .map(|p| c + turned(Vec2::from(*p) * r, -0.3))
            .collect();
        g.add(Shape::new(Prim::Poly(band), shade(colour)).clip(&body, 0.0));
    } else {
        g.add(Shape::new(body.clone(), shade(colour)));
    }
    // The side away from the light.
    let towards = Prim::Circle(c - vec2(0.16, 0.2) * r, r * 0.98);
    g.add(Shape::new(body.clone(), Fill::Flat(BLACK)).alpha(0.26).cut(&towards, 0.0));
    if number > 0 {
        let at = c + vec2(0.03, 0.02) * r;
        g.flat(Prim::Circle(at, r * 0.43), IVORY);
        if number != 255 {
            numeral(g, at, r * 0.30, number);
        }
    }
    // The light on it.
    let glow = Prim::Ellipse(c + vec2(-0.42, -0.50) * r, vec2(0.25, 0.13) * r, -0.65);
    g.add(Shape::new(glow, Fill::Flat(WHITE)).alpha(0.9).clip(&body, -0.03 * r));
    g.add(
        Shape::new(Prim::Circle(c + vec2(-0.68, -0.18) * r, 0.065 * r), Fill::Flat(WHITE))
            .alpha(0.8),
    );
}

/// A cue from its butt on the left to its tip on the right, along y = 0.
fn cue(at: Vec2, degrees: f32, scale: f32) -> Group {
    let mut g = Group::new(INK_WARM, LINE).shadow(0.4).placed(at, degrees, scale);
    let body = Prim::Stroke(vec2(-0.98, 0.0), vec2(0.98, 0.0), 0.108, 0.064);
    g.flat(body.clone(), rgb(1.0, 0.84, 0.54));
    let ring = rgb(1.0, 0.80, 0.28);
    let parts = [
        (-1.3, -0.93, rgb(0.20, 0.17, 0.18)),
        (-0.93, -0.61, rgb(0.62, 0.22, 0.10)),
        (-0.61, -0.565, ring),
        (-0.565, -0.20, rgb(0.16, 0.17, 0.24)),
        (-0.20, -0.155, ring),
        (-0.155, 0.17, rgb(0.72, 0.30, 0.12)),
        (0.17, 0.215, rgb(0.90, 0.92, 0.96)),
        (0.80, 0.92, IVORY),
        (0.92, 1.3, rgb(0.24, 0.56, 0.98)),
    ];
    for (x0, x1, colour) in parts {
        g.add(Shape::new(rect(x0, -0.3, x1, 0.3), Fill::Flat(colour)).clip(&body, 0.0));
    }
    // The points inlaid in its forearm.
    let point = poly(&[(-0.155, -0.075), (0.11, 0.0), (-0.155, 0.075)]);
    g.add(Shape::new(point, Fill::Flat(rgb(1.0, 0.86, 0.58))).clip(&body, 0.0));
    // The wrap's stitches.
    for x in [-0.47, -0.38, -0.29] {
        let stitch = poly(&[(x, -0.3), (x + 0.025, -0.3), (x + 0.075, 0.3), (x + 0.05, 0.3)]);
        g.add(Shape::new(stitch, Fill::Flat(WHITE)).alpha(0.16).clip(&body, 0.0));
    }
    // Round: darker underneath, a line of light along the top.
    g.add(Shape::new(rect(-1.3, 0.018, 1.3, 0.3), Fill::Flat(BLACK)).alpha(0.24).clip(&body, 0.0));
    let glint = Prim::Stroke(vec2(-0.9, -0.058), vec2(0.9, -0.034), 0.02, 0.012);
    g.add(Shape::new(glint, Fill::Flat(WHITE)).alpha(0.45).clip(&body, 0.0));
    g.seal()
}

/// The chalk: a blue cube in its paper, seen from above a corner.
fn chalk() -> Group {
    let mut g = Group::new(INK_COOL, LINE).shadow(0.45).placed(vec2(0.0, 0.03), -9.0, 1.06);
    let (t, r, c, l) = ((0.0, -0.66), (0.52, -0.40), (0.0, -0.14), (-0.52, -0.40));
    let drop = 0.62;
    let (lf, cf, rf) = ((l.0, l.1 + drop), (c.0, c.1 + drop), (r.0, r.1 + drop));
    // The paper around it: a face in the light, a face in the shade.
    let left = poly(&[l, c, cf, lf]);
    let right = poly(&[c, r, rf, cf]);
    g.flat(left.clone(), rgb(0.99, 0.95, 0.84));
    g.flat(right.clone(), rgb(0.80, 0.74, 0.66));
    // Its printed band.
    let band = |a: (f32, f32), b: (f32, f32)| {
        poly(&[(a.0, a.1 + 0.17), (b.0, b.1 + 0.17), (b.0, b.1 + 0.44), (a.0, a.1 + 0.44)])
    };
    g.flat(band(l, c), rgb(0.22, 0.52, 0.98));
    g.flat(band(c, r), rgb(0.13, 0.34, 0.76));
    // The chalk itself, worn into a hollow by the cues' tips.
    let top = poly(&[t, r, c, l]);
    g.flat(top.clone(), rgb(0.46, 0.74, 1.0));
    let hollow = Prim::Ellipse(vec2(0.0, -0.40), vec2(0.30, 0.15), 0.0);
    g.flat(hollow.clone(), rgb(0.20, 0.46, 0.90));
    let floor = Prim::Ellipse(vec2(0.02, -0.375), vec2(0.25, 0.115), 0.0);
    g.add(Shape::new(floor, Fill::Flat(rgb(0.32, 0.60, 0.98))).clip(&hollow, 0.0));
    // Light along the edges that face it.
    for (a, b) in [(l, t), (l, c)] {
        let edge = Prim::Stroke(Vec2::from(a), Vec2::from(b), 0.014, 0.014);
        g.add(Shape::new(edge, Fill::Flat(WHITE)).alpha(0.55));
    }
    g.seal()
}

/// The triangle the balls are racked in.
fn rack() -> Group {
    let mut g = Group::new(INK_WARM, LINE).shadow(0.42).placed(vec2(0.0, 0.0), 0.0, 1.0);
    let t = poly(&[(0.0, -0.62), (0.66, 0.44), (-0.66, 0.44)]);
    let wood = down(WOOD.light, WOOD.mid, -0.7, 0.5);
    // Its three sides: the wood, the slope into the opening, the light.
    g.add(Shape::new(t.clone(), wood).grow(0.11).cut(&t, -0.065));
    g.add(Shape::new(t.clone(), Fill::Flat(WOOD.dark)).grow(-0.01).cut(&t, -0.065));
    g.add(
        Shape::new(t.clone(), Fill::Flat(rgb(1.0, 0.88, 0.62)))
            .grow(0.11)
            .cut(&t, 0.07)
            .clip(&lit(-0.25), 0.0),
    );
    // The side at the bottom faces away from the light.
    g.add(
        Shape::new(rect(-1.0, 0.47, 1.0, 0.7), Fill::Flat(WOOD.dark))
            .clip(&t, 0.11)
            .cut(&t, -0.065),
    );
    g.seal()
}

/// The balls in the rack: three rows.
fn racked() -> Group {
    let mut g = Group::new(INK_COOL, LINE * 0.8).placed(vec2(0.0, 0.0), 0.0, 1.0);
    let r = 0.128;
    let balls = [
        (0.0, -0.215, rgb(1.0, 0.80, 0.10)),
        (-0.132, 0.012, rgb(0.16, 0.42, 0.98)),
        (0.132, 0.012, rgb(0.94, 0.16, 0.14)),
        (-0.264, 0.24, rgb(0.56, 0.24, 0.86)),
        (0.0, 0.24, rgb(0.14, 0.14, 0.18)),
        (0.264, 0.24, rgb(1.0, 0.50, 0.08)),
    ];
    for (x, y, colour) in balls {
        ball(&mut g, vec2(x, y), r, colour, false, 255);
    }
    g.seal()
}

/// One big ball.
fn big_ball(at: Vec2, r: f32, colour: Vec3, striped: bool, number: u8) -> Group {
    let mut g = Group::new(INK_COOL, LINE).shadow(0.45);
    ball(&mut g, at, r, colour, striped, number);
    g.seal()
}

/// The fire a ball leaves behind it, as it comes down from the top left.
fn fire(at: Vec2, r: f32) -> Group {
    let mut g = Group::new(rgb(0.42, 0.07, 0.04), LINE).shadow(0.3);
    // Tongues of flame: where each points (clockwise from up), how long,
    // how wide and which way it curls. The long ones trail behind the ball.
    let tongues = [
        (-52.0, 2.55, 0.62, 0.10),
        (-92.0, 1.95, 0.56, -0.16),
        (-14.0, 2.05, 0.56, -0.14),
        (-128.0, 1.45, 0.50, 0.14),
        (22.0, 1.50, 0.50, 0.16),
        (-160.0, 1.10, 0.42, -0.10),
        (56.0, 1.12, 0.42, -0.12),
    ];
    let layers = [
        (1.0, 1.0, 1.22, down(rgb(1.0, 0.40, 0.08), rgb(0.94, 0.16, 0.06), -0.9, 0.5)),
        (0.74, 0.70, 1.10, Fill::Flat(rgb(1.0, 0.64, 0.10))),
        (0.50, 0.42, 0.98, Fill::Flat(rgb(1.0, 0.90, 0.36))),
    ];
    for (long, wide, body, fill) in layers {
        g.add(Shape::new(Prim::Circle(at, r * body), fill));
        for (angle, len, width, bend) in tongues {
            let base = at + turned(vec2(0.0, -r * 0.45), f32::to_radians(angle));
            g.add(
                Shape::new(tongue(base, angle, len * long * r, width * wide * r, bend), fill)
                    .grow(0.012),
            );
        }
    }
    g.seal()
}

/// A cup: of silver, or of gold with a star.
fn trophy(metal: Tones, star: bool) -> Group {
    let mut g = Group::new(INK_WARM, LINE).shadow(0.45).placed(vec2(0.0, 0.0), 0.0, 1.08);
    // The handles, behind the bowl.
    for (side, tone) in [(-1.0, metal.mid), (1.0, metal.dark)] {
        let c = vec2(side * 0.46, -0.36);
        let handle = Prim::Circle(c, 0.20);
        g.add(Shape::new(handle.clone(), Fill::Flat(tone)).cut(&handle, -0.095));
    }
    // The foot: a plinth, the cup's base, its stem and the knot on it.
    let plinth = rect(-0.34, 0.42, 0.34, 0.60);
    g.add(Shape::new(plinth.clone(), Fill::Flat(rgb(0.36, 0.19, 0.12))).grow(0.025));
    g.add(
        Shape::new(rect(-0.4, 0.40, 0.4, 0.47), Fill::Flat(rgb(0.52, 0.29, 0.18)))
            .clip(&plinth, 0.025),
    );
    g.add(Shape::new(rect(-0.19, 0.475, 0.19, 0.555), Fill::Flat(metal.mid)).grow(0.012));
    let base = poly(&[(-0.16, 0.30), (0.16, 0.30), (0.25, 0.41), (-0.25, 0.41)]);
    g.add(Shape::new(base.clone(), Fill::Flat(metal.mid)).grow(0.015));
    g.add(Shape::new(rect(0.02, 0.2, 0.4, 0.5), Fill::Flat(metal.dark)).clip(&base, 0.015));
    let stem = rect(-0.07, 0.02, 0.07, 0.31);
    g.flat(stem.clone(), metal.mid);
    g.add(Shape::new(rect(0.0, 0.0, 0.2, 0.4), Fill::Flat(metal.dark)).clip(&stem, 0.0));
    g.flat(Prim::Ellipse(vec2(0.0, 0.15), vec2(0.135, 0.062), 0.0), metal.light);
    // The bowl: lit on the left, in shade on the right.
    let bowl = poly(&[
        (-0.46, -0.66),
        (0.46, -0.66),
        (0.44, -0.42),
        (0.35, -0.18),
        (0.19, -0.02),
        (0.07, 0.04),
        (-0.07, 0.04),
        (-0.19, -0.02),
        (-0.35, -0.18),
        (-0.44, -0.42),
    ]);
    g.add(Shape::new(bowl.clone(), Fill::Flat(metal.mid)).grow(0.02));
    g.add(Shape::new(rect(-0.6, -0.8, -0.14, 0.2), Fill::Flat(metal.light)).clip(&bowl, 0.02));
    g.add(Shape::new(rect(0.20, -0.8, 0.6, 0.2), Fill::Flat(metal.dark)).clip(&bowl, 0.02));
    let gloss = poly(&[(-0.36, -0.56), (-0.27, -0.56), (-0.23, -0.24), (-0.30, -0.24)]);
    g.add(Shape::new(gloss, Fill::Flat(WHITE)).alpha(0.75));
    // Its rim.
    let rim = rect(-0.50, -0.73, 0.50, -0.63);
    g.add(Shape::new(rim.clone(), Fill::Flat(metal.light)).grow(0.025));
    g.add(Shape::new(rect(0.18, -0.8, 0.6, -0.5), Fill::Flat(metal.mid)).clip(&rim, 0.025));
    if star {
        let s = Prim::Star(vec2(0.02, -0.33), 0.20, 0.46, 0.0);
        g.add(Shape::new(s.clone(), Fill::Flat(metal.dark)).grow(0.012));
        g.add(Shape::new(s, Fill::Flat(IVORY)).grow(-0.022));
    }
    g.seal()
}

/// A crown: `jewels` 1 a plain one with a ruby, 2 one lined with velvet
/// and set with three stones.
fn crown(at: Vec2, degrees: f32, scale: f32, jewels: u8) -> Group {
    let mut g = Group::new(INK_WARM, LINE).shadow(0.45).placed(at, degrees, scale);
    if jewels >= 2 {
        // The velvet inside it.
        g.flat(Prim::Ellipse(vec2(0.0, -0.10), vec2(0.44, 0.30), 0.0), rgb(0.80, 0.10, 0.20));
        g.flat(Prim::Ellipse(vec2(-0.12, -0.16), vec2(0.22, 0.16), 0.0), rgb(0.96, 0.22, 0.30));
    }
    let body = poly(&[
        (-0.50, 0.14),
        (-0.62, -0.42),
        (-0.29, -0.12),
        (0.0, -0.60),
        (0.29, -0.12),
        (0.62, -0.42),
        (0.50, 0.14),
    ]);
    g.add(Shape::new(body.clone(), Fill::Flat(GOLD.mid)).grow(0.02));
    // Each point has a face in the light and a face in the shade.
    let faces = [
        (poly(&[(-0.62, -0.42), (-0.29, -0.12), (-0.40, 0.2), (-0.56, 0.2)]), GOLD.light),
        (poly(&[(0.0, -0.60), (0.0, 0.2), (-0.29, 0.2), (-0.29, -0.12)]), GOLD.light),
        (poly(&[(0.62, -0.42), (0.56, 0.2), (0.40, 0.2), (0.29, -0.12)]), GOLD.dark),
        (poly(&[(0.0, -0.60), (0.29, -0.12), (0.29, 0.2), (0.14, 0.2)]), GOLD.dark),
    ];
    for (face, tone) in faces {
        g.add(Shape::new(face, Fill::Flat(tone)).clip(&body, 0.02));
    }
    // The band.
    let band = rect(-0.52, 0.14, 0.52, 0.36);
    g.add(Shape::new(band.clone(), down(GOLD.light, GOLD.mid, 0.12, 0.34)).grow(0.025));
    g.add(Shape::new(rect(-0.7, 0.31, 0.7, 0.5), Fill::Flat(GOLD.dark)).clip(&band, 0.025));
    g.add(Shape::new(rect(-0.7, 0.0, 0.7, 0.165), Fill::Flat(WHITE)).alpha(0.5).clip(&band, 0.025));
    // The pearls on its points.
    for (x, y) in [(-0.62, -0.44), (0.0, -0.62), (0.62, -0.44)] {
        let c = vec2(x, y);
        g.flat(Prim::Circle(c, 0.085), GOLD.light);
        g.add(
            Shape::new(Prim::Circle(c, 0.085), Fill::Flat(GOLD.dark))
                .cut(&Prim::Circle(c - vec2(0.02, 0.025), 0.08), 0.0),
        );
        g.flat(Prim::Circle(c - vec2(0.03, 0.035), 0.022), WHITE);
    }
    // The stones.
    let stone = |g: &mut Group, x: f32, size: f32, light: Vec3, deep: Vec3| {
        let y = 0.245;
        let cut = poly(&[(x, y - size), (x + size * 0.82, y), (x, y + size), (x - size * 0.82, y)]);
        g.add(Shape::new(cut.clone(), Fill::Flat(INK_WARM)).grow(0.022));
        g.add(Shape::new(cut.clone(), Fill::Flat(deep)).grow(0.004));
        g.add(Shape::new(lit(x + y), Fill::Flat(light)).clip(&cut, 0.004));
        g.flat(Prim::Circle(vec2(x - size * 0.22, y - size * 0.3), size * 0.14), WHITE);
    };
    stone(&mut g, 0.0, 0.105, rgb(1.0, 0.42, 0.44), rgb(0.82, 0.08, 0.16));
    if jewels >= 2 {
        stone(&mut g, -0.33, 0.085, rgb(0.50, 0.80, 1.0), rgb(0.10, 0.42, 0.92));
        stone(&mut g, 0.33, 0.085, rgb(0.50, 0.80, 1.0), rgb(0.10, 0.42, 0.92));
    }
    g.seal()
}

/// The wings of the Legend's ball: three rows of feathers on each side,
/// the longest at the back.
fn wings(at: Vec2) -> Vec<Group> {
    // Where each row points (clockwise from up), how long, and its gold.
    let rows = [
        (40.0, 0.92, vec2(0.26, 0.02), GOLD.light, GOLD.mid),
        (62.0, 0.88, vec2(0.28, 0.14), GOLD.mid, GOLD.dark),
        (86.0, 0.74, vec2(0.28, 0.26), GOLD.mid, GOLD.dark),
    ];
    rows.into_iter()
        .map(|(angle, len, root, face, under)| {
            let mut g = Group::new(INK_WARM, LINE).shadow(0.3).placed(at, 0.0, 1.0);
            for side in [-1.0f32, 1.0] {
                let base = vec2(root.x * side, root.y);
                let feather = tongue(base, angle * side, len, 0.15, -0.16 * side);
                g.add(Shape::new(feather.clone(), Fill::Flat(under)).grow(0.03));
                // Its upper half catches the light.
                let upper =
                    tongue(base + vec2(0.0, -0.035), angle * side, len * 0.9, 0.085, -0.16 * side);
                g.add(Shape::new(upper, Fill::Flat(face)).clip(&feather, 0.03));
            }
            g.seal()
        })
        .collect()
}

/// Small four-pointed glints.
fn sparkles(at: &[(f32, f32, f32)]) -> Group {
    let mut g = Group::new(INK_WARM, 0.0);
    for (x, y, s) in at {
        let k = 0.2;
        let points: Vec<(f32, f32)> =
            [(0.0, -1.0), (k, -k), (1.0, 0.0), (k, k), (0.0, 1.0), (-k, k), (-1.0, 0.0), (-k, -k)]
                .iter()
                .map(|(a, b)| (x + a * s, y + b * s))
                .collect();
        g.flat(poly(&points), WHITE);
    }
    g.seal()
}

/// The division's stars at the badge's foot: one for I, two for II.
fn stars(division: u8) -> Group {
    let mut g = Group::new(INK_WARM, LINE).shadow(0.4);
    let at: &[(f32, f32, f32, f32)] = match division {
        1 => &[(0.0, 0.83, 0.25, 0.0)],
        _ => &[(-0.215, 0.80, 0.215, -0.16), (0.215, 0.80, 0.215, 0.16)],
    };
    for (x, y, r, turn) in at {
        let s = Prim::Star(vec2(*x, *y), *r, 0.48, *turn);
        g.add(Shape::new(s.clone(), down(GOLD.mid, GOLD.dark, y - r, y + r)).grow(0.012));
        g.add(Shape::new(lit(x + y - 0.02), Fill::Flat(GOLD.light)).clip(&s, -0.03));
        g.flat(Prim::Circle(vec2(x - r * 0.2, y - r * 0.24), r * 0.085), WHITE);
    }
    g.seal()
}

/// The drawing of the league at `place` in the table.
fn drawing(place: usize) -> Vec<Group> {
    // The family (0 the Rookie … 6 the Legend) and the division in it.
    let (family, division) = match place {
        0 => (0, 0),
        11.. => (6, 0),
        n => (n.div_ceil(2), 2 - (n % 2) as u8),
    };
    let field = |top: Vec3, bottom: Vec3| [top, bottom];
    let b = match family {
        0 => Badge {
            rim: STONE,
            field: field(rgb(0.36, 0.40, 0.52), rgb(0.22, 0.25, 0.36)),
            ink: INK_COOL,
            ornate: 0,
        },
        1 => Badge {
            rim: BRONZE,
            field: field(rgb(0.52, 0.26, 0.20), rgb(0.33, 0.14, 0.12)),
            ink: INK_WARM,
            ornate: 0,
        },
        2 => Badge {
            rim: SILVER,
            field: field(rgb(0.16, 0.66, 0.40), rgb(0.06, 0.42, 0.28)),
            ink: INK_COOL,
            ornate: 0,
        },
        3 => Badge {
            rim: GOLD,
            field: field(rgb(0.22, 0.50, 1.0), rgb(0.10, 0.26, 0.76)),
            ink: INK_WARM,
            ornate: 0,
        },
        4 => Badge {
            rim: GOLD,
            field: field(rgb(0.62, 0.34, 0.96), rgb(0.36, 0.14, 0.68)),
            ink: INK_WARM,
            ornate: 1,
        },
        5 => Badge {
            rim: GOLD,
            field: field(rgb(0.96, 0.26, 0.24), rgb(0.62, 0.08, 0.12)),
            ink: INK_WARM,
            ornate: 2,
        },
        _ => Badge {
            rim: GOLD,
            field: field(rgb(0.30, 0.14, 0.52), rgb(0.12, 0.05, 0.26)),
            ink: INK_WARM,
            ornate: 3,
        },
    };
    let mut groups = vec![badge(&b)];
    match (family, division) {
        (0, _) => groups.push(chalk()),
        (1, 1) => groups.push(cue(vec2(0.0, -0.02), -47.0, 1.0)),
        (1, _) => {
            groups.push(cue(vec2(0.0, -0.02), -133.0, 1.0));
            groups.push(cue(vec2(0.0, -0.02), -47.0, 1.0));
        }
        (2, 1) => groups.push(rack()),
        (2, _) => {
            groups.push(racked());
            groups.push(rack());
        }
        (3, 1) => {
            groups.push(big_ball(vec2(0.0, 0.0), 0.52, rgb(1.0, 0.80, 0.10), true, 9));
        }
        (3, _) => {
            let (at, r) = (vec2(0.13, 0.15), 0.42);
            groups.push(fire(at, r));
            groups.push(big_ball(at, r, rgb(1.0, 0.80, 0.10), true, 9));
        }
        (4, 1) => groups.push(trophy(SILVER, false)),
        (4, _) => groups.push(trophy(GOLD, true)),
        (5, 1) => groups.push(crown(vec2(0.0, 0.06), -6.0, 1.08, 1)),
        (5, _) => groups.push(crown(vec2(0.0, 0.06), -6.0, 1.12, 2)),
        _ => {
            let at = vec2(0.0, 0.14);
            groups.extend(wings(at));
            groups.push(big_ball(at, 0.46, rgb(0.17, 0.17, 0.22), false, 8));
            groups.push(crown(at + vec2(0.04, -0.53), 7.0, 0.54, 2));
            groups.push(sparkles(&[(0.80, -0.80, 0.13), (-0.86, -0.40, 0.09), (0.84, 0.56, 0.07)]));
        }
    }
    if division > 0 {
        groups.push(stars(division));
    }
    groups
}

/// Half the picture's side, in the drawings' units.
const EXTENT: f32 = 1.2;

/// The emblem of the league at `place` in the table (0 the Rookie … 11 the
/// Legend), `locked` (in grey, faint) or not, as `size`×`size` RGBA pixels
/// (straight alpha).
pub fn render(place: usize, locked: bool, size: u32) -> Vec<u8> {
    let groups = drawing(place);
    let ss = if size <= 48 {
        3
    } else if size <= 160 {
        2
    } else {
        1
    };
    let px = 2.0 * EXTENT / size as f32;
    // Samples blur by a sample's width, not a pixel's.
    let edge = px / ss as f32 * 0.75;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut acc = Vec4::ZERO;
            for sy in 0..ss {
                for sx in 0..ss {
                    let q = vec2(
                        x as f32 + (sx as f32 + 0.5) / ss as f32,
                        y as f32 + (sy as f32 + 0.5) / ss as f32,
                    );
                    let p = (q / size as f32 * 2.0 - Vec2::ONE) * EXTENT;
                    acc += sample(&groups, p, edge);
                }
            }
            acc /= (ss * ss) as f32;
            let mut alpha = acc.w;
            let mut c = if alpha > 0.0 { acc.truncate() / alpha } else { Vec3::ZERO };
            if locked {
                let l = c.dot(vec3(0.3, 0.59, 0.11));
                c = Vec3::splat(l * 0.40 + 0.05);
                alpha *= 0.8;
            }
            let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out.extend_from_slice(&[to(c.x), to(c.y), to(c.z), to(alpha)]);
        }
    }
    out
}
