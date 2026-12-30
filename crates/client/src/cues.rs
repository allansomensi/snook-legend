//! The patterns of the cues' forearms and butt sleeves, shared by the 3D
//! cue at the table and its picture in the shop (so the shop shows what
//! the table will).
//!
//! `u` runs round the cue (0 to 1), `v` along the part painted (0 at the
//! joint end, 1 at the butt end).

use macroquad::prelude::Color;
use snook_legend_proto::shop::CueStyle;

/// The colours a cue is painted with (from its shop look).
#[derive(Debug, Clone, Copy)]
pub struct Paint {
    pub butt: Color,
    pub accent: Color,
    pub ring: Color,
}

impl Paint {
    pub fn of(butt: [u8; 3], accent: [u8; 3], ring: [u8; 3]) -> Paint {
        let c = |v: [u8; 3]| Color::from_rgba(v[0], v[1], v[2], 255);
        Paint { butt: c(butt), accent: c(accent), ring: c(ring) }
    }
}

pub(crate) fn mix(a: Color, b: Color, k: f32) -> Color {
    let k = k.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k, 1.0)
}

pub(crate) fn shade(c: Color, k: f32) -> Color {
    if k >= 0.0 {
        mix(c, Color::new(1.0, 1.0, 1.0, 1.0), k)
    } else {
        mix(c, Color::new(0.0, 0.0, 0.0, 1.0), -k)
    }
}

/// A repeatable pseudo-random number in 0..1 for a cell.
pub(crate) fn hash(i: i32, j: i32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x8DA6_B343) ^ (j as u32).wrapping_mul(0xD816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);

/// How far along the forearm the newer styles are drawn to scale: their
/// patterns are laid out in millimetres, so that a honeycomb's cells or a
/// flower's petals keep their shape on the forearm and on the shorter
/// sleeve alike (see [`to_scale`]).
pub const FOREARM_MM: f32 = 288.0;
/// The cue's girth where those patterns are laid out, in millimetres.
const GIRTH_MM: f32 = 72.0;

/// Whether a style's pattern is laid out to scale (in millimetres): `v`
/// is then the distance along the part over [`FOREARM_MM`], whatever the
/// part's own length.
pub fn to_scale(style: CueStyle) -> bool {
    matches!(
        style,
        CueStyle::Honeycomb
            | CueStyle::Circuit
            | CueStyle::Chevron
            | CueStyle::Waves
            | CueStyle::Feather
            | CueStyle::Vines
            | CueStyle::Blossom
            | CueStyle::Argyle
            | CueStyle::Constellation
            | CueStyle::Topo
            | CueStyle::Plasma
            | CueStyle::Burl
            | CueStyle::Mosaic
            | CueStyle::Runes
            | CueStyle::Bamboo
            | CueStyle::Pixel
            | CueStyle::Rosettes
            | CueStyle::Braid
    )
}

/// Smooth noise in 0..1, seamless round the cue: `x` repeats every
/// `period` cells.
fn vnoise(x: f32, y: f32, period: i32, seed: i32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (x0, y0) = (xf as i32, yf as i32);
    let h = |i: i32, j: i32| hash(i.rem_euclid(period.max(1)) * 7919 + seed * 104_729, j);
    let top = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * sx;
    let bottom = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * sx;
    top + (bottom - top) * sy
}

/// The distance from `(px, py)` to the segment from `a` to `b`.
fn to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t =
        if len > 0.0 { (((px - a.0) * dx + (py - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    ((px - a.0 - dx * t).powi(2) + (py - a.1 - dy * t).powi(2)).sqrt()
}

/// One point scattered in each cell of a grid laid round the cue (`n`
/// cells round it, each `ch` mm long; `jitter`: how far a point strays
/// from its cell's middle, 0 to 0.5): where the cell `(i, j)`'s point is,
/// in millimetres, and its own random number.
fn scatter_point(i: i32, j: i32, n: i32, ch: f32, jitter: f32, seed: i32) -> (f32, f32, f32) {
    let cw = GIRTH_MM / n as f32;
    let k = i.rem_euclid(n);
    let jx = (hash(k * 31 + seed, j) - 0.5) * 2.0 * jitter;
    let jy = (hash(j * 17 + seed + 3, k + 11) - 0.5) * 2.0 * jitter;
    ((i as f32 + 0.5 + jx) * cw, (j as f32 + 0.5 + jy) * ch, hash(k + seed * 7, j * 3 + 1))
}

/// The scattered point nearest to `(x, y)` mm (see [`scatter_point`]): the
/// offsets to it, its random number, and how much farther the next one is.
fn scattered(x: f32, y: f32, n: i32, ch: f32, jitter: f32, seed: i32) -> (f32, f32, f32, f32) {
    let cw = GIRTH_MM / n as f32;
    let (ci, cj) = ((x / cw).floor() as i32, (y / ch).floor() as i32);
    let mut best = (0.0, 0.0, 0.0);
    let (mut d1, mut d2) = (f32::MAX, f32::MAX);
    for i in ci - 1..=ci + 1 {
        for j in cj - 1..=cj + 1 {
            let (sx, sy, h) = scatter_point(i, j, n, ch, jitter, seed);
            let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
                best = (x - sx, y - sy, h);
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (best.0, best.1, best.2, d2 - d1)
}

/// Whether a style also paints the butt sleeve (the plainer ones keep it
/// plain, as before).
pub fn paints_sleeve(style: CueStyle) -> bool {
    !matches!(
        style,
        CueStyle::Plain | CueStyle::Points | CueStyle::Spiral | CueStyle::Weave | CueStyle::Stripes
    )
}

/// The colour of the wrap (the grip): the accent's, or for the finest
/// styles a dark leather of the butt's tone, so that the gold or the
/// pearl stays for the inlays.
pub fn wrap_color(style: CueStyle, p: Paint) -> Color {
    if leather_wrap(style) { shade(p.butt, -0.55) } else { p.accent }
}

/// Whether a style's wrap is leather (stitched; the finest styles) rather
/// than Irish linen.
pub fn leather_wrap(style: CueStyle) -> bool {
    matches!(
        style,
        CueStyle::Filigree
            | CueStyle::Inlay
            | CueStyle::Damascus
            | CueStyle::Lightning
            | CueStyle::Aurora
            | CueStyle::Lava
            | CueStyle::Crystal
            | CueStyle::Gems
            | CueStyle::Honeycomb
            | CueStyle::Feather
            | CueStyle::Mosaic
            | CueStyle::Constellation
            | CueStyle::Runes
            | CueStyle::Circuit
    )
}

/// The colour at `(u, v)` of a forearm (or sleeve) of `style`.
pub fn pattern(style: CueStyle, p: Paint, u: f32, v: f32) -> Color {
    use std::f32::consts::TAU;
    let (b, a, ring) = (p.butt, p.accent, p.ring);
    match style {
        CueStyle::Plain => b,
        CueStyle::Points => {
            // Four points rising from the butt end towards the tip.
            let side = ((u * 4.0).fract() - 0.5).abs() * 2.0;
            if v > 0.12 + 0.88 * side { a } else { b }
        }
        CueStyle::Spiral => {
            if (u * 2.0 + v * 3.0).fract() < 0.38 {
                a
            } else {
                b
            }
        }
        CueStyle::Weave => {
            let (i, j) = ((u * 12.0) as i32, (v * 15.0) as i32);
            if (i + j) % 2 == 0 { a } else { b }
        }
        CueStyle::Flame => {
            // Five tongues of fire licking up from the butt end, flickering
            // edges, hot at the base and pale at the tips.
            let k = u * 5.0;
            let phase = k.fract();
            let tongue = 1.0 - (phase * 2.0 - 1.0).abs();
            let wobble =
                (v * 22.0 + k.floor() * 1.7).sin() * 0.06 + (v * 41.0 + u * 30.0).sin() * 0.03;
            let height = 0.25 + 0.65 * tongue.powf(1.6) + wobble;
            let up = 1.0 - v; // 0 at the butt end
            if up < height {
                let t = up / height.max(0.01);
                // A dark outline round each tongue.
                if height - up < 0.035 { shade(a, -0.55) } else { mix(a, ring, t * t) }
            } else {
                b
            }
        }
        CueStyle::Marble => {
            // Veins winding along the stone, with a soft cloudiness.
            let x = u * TAU;
            let n = (x * 2.0
                + v * 9.0
                + (v * 23.0 + x * 3.0).sin() * 1.6
                + (x * 5.0 - v * 11.0).sin() * 0.7)
                .sin();
            let fine = (x * 7.0 - v * 31.0 + (v * 13.0).sin() * 2.0).sin();
            let cloud = ((x * 3.0 + v * 5.0).sin() * (v * 7.0 - x).cos()) * 0.06;
            if n.abs() < 0.05 {
                shade(a, -0.15)
            } else if n.abs() < 0.11 {
                mix(b, a, 0.75 - n.abs() * 3.0)
            } else if fine.abs() < 0.04 {
                mix(b, a, 0.45)
            } else {
                shade(b, cloud)
            }
        }
        CueStyle::Gems => {
            // Diamond-cut stones in rows, set in the ring's metal, with a
            // spark of light on each.
            let (cu, cv) = (u * 8.0, v * 6.0);
            let row = cv.floor() as i32;
            let cu = cu + if row % 2 == 0 { 0.0 } else { 0.5 };
            let (fu, fv) = (cu.fract() - 0.5, cv.fract() - 0.5);
            let d = fu.abs() * 2.0 + fv.abs() * 2.0;
            if d < 0.5 {
                // Facets: lighter on one side, a white spark near the top.
                if (fu + 0.12).abs() < 0.06 && (fv + 0.12).abs() < 0.06 {
                    Color::new(1.0, 1.0, 1.0, 1.0)
                } else if fu + fv < 0.0 {
                    shade(a, 0.25)
                } else {
                    shade(a, -0.2)
                }
            } else if d < 0.66 {
                ring
            } else {
                b
            }
        }
        CueStyle::Scales => {
            // Overlapping scales, each darker at its rim and lighter at its
            // heart, in offset rows.
            let rows = 9.0;
            let cv = v * rows;
            let row = cv.floor() as i32;
            let cu = u * 7.0 + if row % 2 == 0 { 0.0 } else { 0.5 };
            let (fu, fv) = (cu.fract() - 0.5, cv.fract());
            // Distance from the scale's root (at the top of its cell).
            let d = (fu * fu + (fv - 1.0) * (fv - 1.0) * 0.6).sqrt();
            let jitter = hash(cu.floor() as i32, row) * 0.12;
            if d > 0.52 {
                mix(b, a, 0.15 + jitter)
            } else if d > 0.46 {
                ring
            } else {
                mix(b, a, 0.35 + (1.0 - d / 0.46) * 0.6 + jitter)
            }
        }
        CueStyle::Chrome => {
            // Polished metal: a bright reflection running along the cue and
            // a darker side, with engraved bands of the accent colour.
            let x = u * TAU;
            let light = 0.5 + 0.5 * (x - 0.6).cos();
            let base = mix(shade(b, -0.45), shade(b, 0.55), light.powf(2.2));
            let band = (v * 6.0).fract();
            if band < 0.06 {
                a
            } else if (0.06..0.09).contains(&band) {
                ring
            } else {
                // Fine engraving: a scroll between the bands.
                let scroll = ((x * 6.0 + v * 60.0).sin() * (v * 40.0).sin()).abs();
                if scroll > 0.93 { shade(a, 0.1) } else { base }
            }
        }
        CueStyle::Nebula => {
            // Clouds of colour drifting over a night sky, and stars.
            let x = u * TAU;
            let cloud = ((x * 2.0 + v * 4.0).sin()
                + (x * 3.0 - v * 7.0).cos() * 0.6
                + (v * 13.0 + x).sin() * 0.3)
                / 1.9;
            let cloud = (cloud * 0.5 + 0.5).powf(2.5);
            let sky = mix(b, a, cloud * 0.9);
            let (i, j) = ((u * 96.0) as i32, (v * 80.0) as i32);
            let star = hash(i, j);
            if star > 0.985 {
                Color::new(1.0, 1.0, 1.0, 1.0)
            } else if star > 0.96 {
                mix(sky, ring, 0.7)
            } else {
                sky
            }
        }
        CueStyle::Filigree => {
            // Gold wire scrolls on lacquer: a running vine with curls on
            // either side, between two fine bands, and a soft glint of the
            // lacquer between.
            let x = u * TAU;
            let band = (v * 3.0).fract();
            let cell = (v * 3.0).floor();
            let stem = (x * 2.0 + cell * 1.3).sin() * 0.18 + 0.5;
            let d_stem = (band - stem).abs();
            // Curls: circles hung off the vine every eighth of a turn.
            let k = (u * 8.0).fract() - 0.5;
            let side = if ((u * 8.0) as i32 + cell as i32) % 2 == 0 { 0.2 } else { -0.2 };
            let (cx, cy) = (k * 0.9, band - stem - side);
            let ring_d = ((cx * cx + cy * cy).sqrt() - 0.12).abs();
            let rim = !(0.03..=0.97).contains(&band);
            let lacquer = shade(b, 0.08 * (x - 0.6).cos());
            if rim || d_stem < 0.025 || ring_d < 0.022 {
                // The wire: brighter where it turns to the light.
                let lit = 0.5 + 0.5 * (x * 3.0 + v * 20.0).sin();
                mix(a, ring, 0.35 * lit)
            } else if d_stem < 0.04 || ring_d < 0.034 {
                mix(lacquer, a, 0.35)
            } else {
                lacquer
            }
        }
        CueStyle::Inlay => {
            // Mother-of-pearl: long ovals and diamonds set in rows, each
            // shimmering from the accent to the ring colour across its face.
            let (cu, cv) = (u * 6.0, v * 4.0);
            let row = cv.floor() as i32;
            let cu = cu + if row % 2 == 0 { 0.0 } else { 0.5 };
            let (fu, fv) = (cu.fract() - 0.5, cv.fract() - 0.5);
            let oval = (fu * fu * 9.0 + fv * fv * 4.0).sqrt();
            let diamond = fu.abs() * 4.0 + fv.abs() * 6.0;
            let shape = if row % 2 == 0 { oval } else { diamond };
            if shape < 0.95 {
                let sheen = ((fu * 9.0 + fv * 7.0 + cu.floor() * 1.7).sin() * 0.5 + 0.5).powf(1.5);
                let pearl = mix(a, ring, sheen);
                shade(pearl, 0.2 * (1.0 - shape))
            } else if shape < 1.12 {
                shade(ring, -0.35)
            } else {
                b
            }
        }
        CueStyle::Damascus => {
            // Folded steel: many thin layers rippling along the cue, the
            // bright ones of the accent, the dark ones of the butt.
            let x = u * TAU;
            let wave = (v * 40.0
                + (x * 2.0 + v * 6.0).sin() * 2.2
                + (x * 5.0 - v * 13.0).sin() * 0.9
                + (v * 3.0 + x).cos() * 1.5)
                .sin();
            let layer = wave * 0.5 + 0.5;
            let steel = mix(shade(b, -0.25), a, layer.powf(0.8));
            // Polished: a bright streak where the light falls.
            let light = 0.5 + 0.5 * (x - 0.6).cos();
            let steel = shade(steel, 0.25 * light.powf(6.0));
            let band = (v * 5.0).fract();
            if band < 0.025 { ring } else { steel }
        }
        CueStyle::Lightning => {
            // Forked bolts zigzagging down the cue: white-hot at the core,
            // the accent colour round it, a glow fading into the dark.
            let mut best = 1.0f32;
            for bolt in 0..3 {
                let base = bolt as f32 / 3.0 + 0.08;
                let seg = (v * 7.0).floor();
                let t = (v * 7.0).fract();
                let jag = |s: f32| (hash(bolt, s as i32) - 0.5) * 0.14;
                let path = base + jag(seg) + (jag(seg + 1.0) - jag(seg)) * t;
                let du = ((u - path + 0.5).rem_euclid(1.0) - 0.5).abs();
                best = best.min(du);
                // A fork leaving the bolt halfway down.
                if (0.4..0.7).contains(&v) {
                    let fork = path + (v - 0.4) * 0.35;
                    best = best.min(((u - fork + 0.5).rem_euclid(1.0) - 0.5).abs() * 1.5);
                }
            }
            if best < 0.006 {
                Color::new(1.0, 1.0, 1.0, 1.0)
            } else if best < 0.016 {
                mix(ring, a, (best - 0.006) / 0.01)
            } else {
                mix(b, a, (0.35 - best * 5.0).max(0.0))
            }
        }
        CueStyle::Aurora => {
            // Curtains of light hanging down the cue, from the accent to the
            // ring colour, waving round it, over a night sky with stars.
            let x = u * TAU;
            let fold = (x * 3.0 + (v * 4.0 + x).sin() * 1.2).sin() * 0.5 + 0.5;
            let curtain = fold.powf(3.0) * (1.0 - v * 0.6);
            let hue = mix(a, ring, (v * 1.4 + fold * 0.3).min(1.0));
            let sky = mix(b, hue, curtain.min(1.0) * 0.95);
            let (i, j) = ((u * 90.0) as i32, (v * 60.0) as i32);
            if hash(i, j) > 0.988 { mix(sky, Color::new(1.0, 1.0, 1.0, 1.0), 0.8) } else { sky }
        }
        CueStyle::Lava => {
            // Cooled black rock in plates, split by cracks that glow from
            // the accent at their edge to the ring colour at the hottest.
            let (cu, cv) = (u * 6.0, v * 5.0);
            let (iu, iv) = (cu.floor() as i32, cv.floor() as i32);
            // How far from the edge between the nearest two cells (cracks).
            let mut d1 = 9.0f32;
            let mut d2 = 9.0f32;
            for du in -1..=1 {
                for dv in -1..=1 {
                    let (nu, nv) = (iu + du, iv + dv);
                    let pu = nu as f32 + 0.2 + 0.6 * hash(nu.rem_euclid(6), nv);
                    let pv = nv as f32 + 0.2 + 0.6 * hash(nv, nu.rem_euclid(6) + 17);
                    let d = ((cu - pu).powi(2) + (cv - pv).powi(2)).sqrt();
                    if d < d1 {
                        d2 = d1;
                        d1 = d;
                    } else if d < d2 {
                        d2 = d;
                    }
                }
            }
            let edge = d2 - d1;
            if edge < 0.05 {
                mix(ring, a, edge / 0.05)
            } else if edge < 0.14 {
                mix(a, shade(b, 0.05), ((edge - 0.05) / 0.09).sqrt())
            } else {
                shade(b, 0.06 * (hash(iu, iv) - 0.5))
            }
        }
        CueStyle::Crystal => {
            // Ice facets: triangles of light and shade, with bright edges.
            let (cu, cv) = (u * 8.0, v * 5.0);
            let (fu, fv) = (cu.fract(), cv.fract());
            let upper = fu + fv < 1.0;
            let cell = hash(cu.floor() as i32 * 2 + upper as i32, cv.floor() as i32);
            let facet = mix(shade(a, -0.3), shade(b, 0.2), cell);
            let edge = fu.min(fv).min((1.0 - fu - fv).abs());
            if edge < 0.03 {
                mix(ring, Color::new(1.0, 1.0, 1.0, 1.0), 0.5)
            } else if cell > 0.9 {
                mix(facet, ring, 0.6)
            } else {
                facet
            }
        }
        CueStyle::Stripes => {
            // Bold diagonal stripes, with a thin line of the ring colour
            // between them.
            let t = (u * 3.0 + v * 2.0).fract();
            if t < 0.36 {
                a
            } else if !(0.42..=0.94).contains(&t) {
                ring
            } else {
                b
            }
        }
        CueStyle::Confetti => {
            // Little discs and slivers of the accent, the ring colour and
            // white, scattered every which way.
            let (cu, cv) = (u * 14.0, v * 12.0);
            let (iu, iv) = (cu.floor() as i32, cv.floor() as i32);
            let h = hash(iu.rem_euclid(14), iv);
            let (pu, pv) = (0.3 + 0.4 * hash(iv, iu.rem_euclid(14)), 0.3 + 0.4 * h);
            let (du, dv) = (cu.fract() - pu, cv.fract() - pv);
            let r = 0.18 + 0.14 * hash(iu.rem_euclid(14) + 3, iv + 5);
            let inside = if h > 0.5 {
                du * du + dv * dv < r * r
            } else {
                // A sliver, turned.
                let (c, s) = ((h * 9.0).cos(), (h * 9.0).sin());
                let (x, y) = (du * c - dv * s, du * s + dv * c);
                x.abs() < r * 1.3 && y.abs() < r * 0.4
            };
            if !inside || hash(iu, iv + 99) < 0.25 {
                b
            } else {
                match (h * 3.0) as i32 {
                    0 => a,
                    1 => ring,
                    _ => Color::new(1.0, 1.0, 1.0, 1.0),
                }
            }
        }
        CueStyle::Snowflake => {
            // Six-pointed flakes of the accent colour, of two sizes, on a
            // frosty ground.
            let (cu, cv) = (u * 5.0, v * 4.0);
            let row = cv.floor() as i32;
            let cu = cu + if row % 2 == 0 { 0.0 } else { 0.5 };
            let (fu, fv) = ((cu.fract() - 0.5) * 1.2, cv.fract() - 0.5);
            let r = (fu * fu + fv * fv).sqrt();
            let ang = fv.atan2(fu);
            let arm = ((ang * 3.0).cos().abs() - 1.0).abs() * r;
            let sub = ((ang * 3.0 + 0.5).cos().abs() - 1.0).abs() * r;
            let small = hash(cu.floor() as i32, row) > 0.5;
            let reach = if small { 0.28 } else { 0.42 };
            let flake = r < reach
                && (arm < 0.022 || (sub < 0.016 && (r - reach * 0.6).abs() < reach * 0.25));
            let frost = mix(b, ring, 0.15 * ((u * 60.0).sin() * (v * 47.0).sin()).abs());
            if flake || r < 0.035 { a } else { frost }
        }
        CueStyle::Web => {
            // A spider's web: spokes round its centre and threads looping
            // between them, slightly sagging.
            let (cu, cv) = (u * 2.0, v * 1.5);
            let (fu, fv) = (cu.fract() - 0.5, cv.fract() - 0.5);
            let r = (fu * fu + fv * fv).sqrt();
            let ang = fv.atan2(fu);
            let spokes = 8.0;
            let spoke = ((ang / TAU * spokes).fract() - 0.5).abs() * r * TAU / spokes;
            let sag = (ang * spokes).sin().abs() * 0.012;
            let rings = ((r + sag) * 14.0).fract();
            let thread = spoke < 0.006 || (r < 0.48 && !(0.07..=0.93).contains(&rings));
            if thread {
                a
            } else if r < 0.04 {
                ring
            } else {
                b
            }
        }
        CueStyle::Bunting => {
            // Strings of little triangular flags looping round the cue, of
            // the accent, the ring colour and white in turn.
            let lines = 4.0;
            let cv = v * lines;
            let (row, fv) = (cv.floor() as i32, cv.fract());
            let flags = 9.0;
            let cu = u * flags + row as f32 * 0.5;
            let (k, fu) = (cu.floor() as i32, cu.fract());
            // The string sags a little between the flags.
            let string = 0.12 + (fu - 0.5).powi(2) * 0.12;
            let flag = fv > string && fv < string + 0.55 * (1.0 - (fu - 0.5).abs() * 2.0);
            if (fv - string).abs() < 0.02 {
                shade(b, -0.5)
            } else if flag {
                match k.rem_euclid(3) {
                    0 => a,
                    1 => ring,
                    _ => Color::new(0.98, 0.96, 0.9, 1.0),
                }
            } else {
                b
            }
        }
        CueStyle::Honeycomb => {
            // Six cells round the cue, each a little pot of honey: lighter
            // at its heart, walled in the ring's metal.
            let (px, py) = (u * 6.0, v * FOREARM_MM / 12.0);
            let h = 1.732_050_8f32;
            let cell = |ox: f32, oy: f32, which: i32| {
                let (qx, qy) = (px - ox, py - oy);
                let (gx, gy) = (qx.rem_euclid(1.0) - 0.5, qy.rem_euclid(h) - h / 2.0);
                let id = (qx.div_euclid(1.0) as i32).rem_euclid(6) * 2 + which;
                (gx, gy, hash(id, qy.div_euclid(h) as i32))
            };
            let (c0, c1) = (cell(0.0, 0.0, 0), cell(0.5, h / 2.0, 1));
            let near = |c: (f32, f32, f32)| c.0 * c.0 + c.1 * c.1;
            let (gx, gy, id) = if near(c0) < near(c1) { c0 } else { c1 };
            let edge = 0.5 - gx.abs().max(gx.abs() * 0.5 + gy.abs() * 0.866_025_4);
            if edge < 0.06 {
                ring
            } else if edge < 0.1 {
                shade(b, -0.35)
            } else {
                shade(mix(b, a, 0.3 + 0.7 * id), 0.22 * (edge - 0.1) / 0.4)
            }
        }
        CueStyle::Circuit => {
            // Six traces running down the board, jogging aside now and
            // then, with a soldered pad on most runs; a grid of vias
            // between them.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let run = 24.0;
            let (sg, f) = ((y / run).floor() as i32, (y / run).fract());
            let mut trace = f32::MAX;
            let mut pad = f32::MAX;
            for k in 0..6 {
                let base = (k as f32 + 0.5) * 12.0;
                let off = |s: i32| ((hash(k * 31 + 7, s) * 3.0).floor() - 1.0) * 3.0;
                let (o0, o1) = (off(sg), off(sg + 1));
                let path = if f < 0.75 { o0 } else { o0 + (o1 - o0) * (f - 0.75) / 0.25 };
                let wrap = |d: f32| (d + GIRTH_MM / 2.0).rem_euclid(GIRTH_MM) - GIRTH_MM / 2.0;
                trace = trace.min(wrap(x - base - path).abs());
                if hash(k, sg + 100) > 0.4 {
                    let (dx, dy) = (wrap(x - base - o0), (f - 0.3) * run);
                    pad = pad.min((dx * dx + dy * dy).sqrt());
                }
            }
            if pad < 0.9 {
                shade(b, -0.6)
            } else if pad < 2.3 {
                ring
            } else if trace < 0.7 {
                a
            } else if trace < 1.9 {
                mix(b, a, 0.4 * (1.0 - (trace - 0.7) / 1.2))
            } else {
                let via =
                    ((x / 3.0).fract() - 0.5).abs() < 0.1 && ((y / 3.0).fract() - 0.5).abs() < 0.1;
                if via { mix(b, a, 0.3) } else { b }
            }
        }
        CueStyle::Chevron => {
            // A herringbone of two woods, a fine line between the bands;
            // each side of a zigzag cut the other way of the grain.
            let k = (u * 6.0).fract();
            let zig = (k - 0.5).abs() * 2.0;
            let t = (v * FOREARM_MM / 14.0 + zig * 0.9).fract();
            let lean = if k < 0.5 { 0.07 } else { -0.07 };
            if t < 0.44 {
                shade(a, lean)
            } else if t < 0.5 || t >= 0.94 {
                ring
            } else {
                b
            }
        }
        CueStyle::Waves => {
            // Rows of wave crests, each over the row before it: rings of
            // the ring colour inside a rim of the accent's.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (r, step) = (9.0f32, 4.5f32);
            let top = ((y + r) / step).floor() as i32;
            let mut c = b;
            for row in (top - 5..=top).rev() {
                let cy = row as f32 * step;
                let off = if row.rem_euclid(2) == 1 { r } else { 0.0 };
                let dx = ((x - off) / (2.0 * r) + 0.5).rem_euclid(1.0) - 0.5;
                let d = ((dx * 2.0 * r).powi(2) + (y - cy).powi(2)).sqrt();
                if d < r && y <= cy {
                    let k = d / r;
                    c = if k > 0.86 {
                        a
                    } else if (k * 3.0 + 0.5).fract() < 0.5 {
                        ring
                    } else {
                        b
                    };
                    break;
                }
            }
            c
        }
        CueStyle::Feather => {
            // The eyes of a peacock's train, in offset rows: a dark pupil,
            // an iris of the ring colour, a halo of the accent's, and the
            // fine barbs of the feather round it.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let row = (y / 30.0).floor() as i32;
            let off = if row.rem_euclid(2) == 1 { 6.0 } else { 0.0 };
            let ex = (((x + off) / 12.0).fract() - 0.5) * 12.0;
            let ey = ((y / 30.0).fract() - 0.5) * 30.0;
            let e = ((ex / 4.4).powi(2) + ((ey - 2.0) / 8.5).powi(2)).sqrt();
            let pupil = ((ex / 1.9).powi(2) + ((ey - 3.4) / 3.0).powi(2)).sqrt();
            if pupil < 1.0 {
                shade(b, -0.55)
            } else if e < 0.55 {
                shade(ring, 0.25 * (1.0 - e / 0.55))
            } else if e < 0.8 {
                a
            } else if e < 1.0 {
                mix(a, b, 0.55)
            } else if ex.abs() < 0.3 {
                shade(a, -0.2)
            } else if ((ex.abs() * 0.9 + ey * 0.55) / 1.3).rem_euclid(1.0) < 0.36 {
                mix(b, a, 0.5)
            } else {
                b
            }
        }
        CueStyle::Vines => {
            // Two stems winding up the cue, a leaf at every turn on one
            // side then the other, each with its vein.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let wrap = |d: f32| (d + GIRTH_MM / 2.0).rem_euclid(GIRTH_MM) - GIRTH_MM / 2.0;
            let mut c = b;
            'stems: for k in 0..2 {
                let stem = |y: f32| {
                    18.0 + 36.0 * k as f32
                        + 8.0 * (y / FOREARM_MM * TAU * 3.0 + k as f32 * 3.1).sin()
                };
                let m = (y / 15.0).round() as i32;
                for leaf in m - 1..=m + 1 {
                    let ly = leaf as f32 * 15.0;
                    let side = if (leaf + k).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
                    // The leaf's middle, and its axis (out and towards the tip).
                    let (cx, cy) = (stem(ly) + side * 5.2, ly - 3.6);
                    let (ax, ay) = (side * 0.82, -0.57);
                    let (dx, dy) = (wrap(x - cx), y - cy);
                    let (l, w) = (dx * ax + dy * ay, -dx * ay + dy * ax);
                    let half = 2.5 * (1.0 - 0.4 * l / 5.6);
                    if l.abs() < 5.6 && (l / 5.6).powi(2) + (w / half).powi(2) < 1.0 {
                        c = if w.abs() < 0.32 {
                            ring
                        } else if w * side > 0.0 {
                            shade(a, 0.14)
                        } else {
                            shade(a, -0.1)
                        };
                        break 'stems;
                    }
                }
                if wrap(x - stem(y)).abs() < 0.85 {
                    c = shade(a, -0.3);
                    break;
                }
            }
            c
        }
        CueStyle::Blossom => {
            // Five-petalled flowers, each turned its own way, and loose
            // petals drifting between them.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (dx, dy, h, _) = scattered(x, y, 4, 21.0, 0.28, 3);
            let r = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx) + h * 6.0;
            let reach = 5.2 + 1.6 * h;
            let petal = reach * (0.42 + 0.58 * (ang * 2.5).cos().abs().powf(0.7));
            if r < 1.0 {
                ring
            } else if r < petal {
                // Paler at the rim, a blush towards the heart, a crease
                // down the middle of each petal.
                let crease = (ang * 2.5).sin().abs() < 0.07 && r > 1.6;
                if crease { shade(a, -0.18) } else { shade(a, 0.3 * (r / reach) - 0.08) }
            } else {
                let (px, py, k, _) = scattered(x, y, 8, 11.0, 0.35, 17);
                let (c, s) = ((k * 9.0).cos(), (k * 9.0).sin());
                let (lx, ly) = (px * c - py * s, px * s + py * c);
                if k > 0.62 && (lx / 1.7).powi(2) + (ly / 0.9).powi(2) < 1.0 {
                    mix(a, WHITE, 0.35)
                } else {
                    b
                }
            }
        }
        CueStyle::Argyle => {
            // Diamonds of two tones of the accent on the butt's ground,
            // with fine stitched lines crossing through them.
            let (px, py) = (u * 4.0, v * FOREARM_MM / 36.0);
            let (p, q) = (px + py, px - py);
            let (fp, fq) = (p.floor() as i32, q.floor() as i32);
            let stitch =
                ((p + 0.5).fract() - 0.5).abs().min(((q + 0.5).rem_euclid(1.0) - 0.5).abs());
            if stitch < 0.028 && (py * 9.0).fract() < 0.62 {
                ring
            } else if (fp + fq).rem_euclid(2) == 0 {
                if ((fp - fq).div_euclid(2)).rem_euclid(2) == 0 { a } else { shade(a, -0.45) }
            } else {
                b
            }
        }
        CueStyle::Constellation => {
            // Stars scattered over the night, the bright ones joined into
            // figures by fine lines; star dust between.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (n, ch) = (4, 24.0f32);
            let cw = GIRTH_MM / n as f32;
            let (ci, cj) = ((x / cw).floor() as i32, (y / ch).floor() as i32);
            let (mut star, mut size, mut line) = (f32::MAX, 0.0, f32::MAX);
            for i in ci - 1..=ci + 1 {
                for j in cj - 2..=cj + 1 {
                    let (sx, sy, h) = scatter_point(i, j, n, ch, 0.36, 5);
                    let d = ((x - sx).powi(2) + (y - sy).powi(2)).sqrt();
                    if d < star {
                        star = d;
                        size = h;
                    }
                    let k = i.rem_euclid(n);
                    if hash(k + 40, j) > 0.3 {
                        let (tx, ty, _) = scatter_point(i, j + 1, n, ch, 0.36, 5);
                        line = line.min(to_segment(x, y, (sx, sy), (tx, ty)));
                    }
                    if hash(k + 80, j) > 0.62 {
                        let (tx, ty, _) = scatter_point(i + 1, j, n, ch, 0.36, 5);
                        line = line.min(to_segment(x, y, (sx, sy), (tx, ty)));
                    }
                }
            }
            let sky = mix(b, a, 0.16 * vnoise(u * 5.0, y / 20.0, 5, 23));
            let core = 0.55 + 0.75 * size;
            if star < core {
                mix(ring, WHITE, 0.6)
            } else if star < core * 2.6 {
                mix(sky, ring, 0.7 * (1.0 - (star - core) / (core * 1.6)).powi(2))
            } else if line < 0.24 {
                mix(sky, a, 0.75)
            } else if hash((x / 0.9) as i32, (y / 0.9) as i32 + 7) > 0.992 {
                mix(sky, WHITE, 0.65)
            } else {
                sky
            }
        }
        CueStyle::Topo => {
            // The lie of the land: contour lines, every fifth one bolder
            // and of the ring colour, the heights shaded a little.
            let y = v * FOREARM_MM;
            let h = vnoise(u * 3.0, y / 40.0, 3, 3) * 0.78 + vnoise(u * 6.0, y / 22.0, 6, 5) * 0.22;
            let k = h * 11.0;
            let (level, f) = (k.floor() as i32, k.fract());
            if level.rem_euclid(5) == 0 && f < 0.2 {
                ring
            } else if f < 0.13 {
                a
            } else {
                shade(b, (h - 0.5) * 0.45)
            }
        }
        CueStyle::Plasma => {
            // Bands of colour flowing into each other round the cue: the
            // butt's through the accent to the ring's, with a bright seam
            // where they run hottest.
            let x = u * TAU;
            let w = v * FOREARM_MM / 288.0;
            let t =
                (x * 2.0 + w * 7.0 + 1.6 * (w * 9.0 - x).sin() + 0.8 * (x * 3.0 + w * 4.0).sin())
                    .sin()
                    * 0.5
                    + 0.5;
            let c = if t < 0.5 { mix(b, a, t * 2.0) } else { mix(a, ring, (t - 0.5) * 2.0) };
            if t > 0.965 { mix(c, WHITE, 0.6) } else { c }
        }
        CueStyle::Burl => {
            // Burl wood: the grain swirls round scattered eyes, in tight
            // rings of the two tones.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (dx, dy, h, _) = scattered(x, y, 5, 17.0, 0.4, 9);
            let d = (dx * dx + dy * dy).sqrt();
            let warp = vnoise(u * 10.0, y / 7.0, 10, 9) * 3.2 + vnoise(u * 30.0, y / 2.5, 30, 4);
            let rings = ((d + warp) / 2.1).fract();
            let tone = 1.0 - (rings - 0.5).abs() * 2.0;
            if d < 0.9 + 0.5 * h {
                shade(b, -0.5)
            } else {
                mix(shade(b, -0.12), a, (0.15 + 0.75 * tone * tone) * (0.65 + 0.35 * h))
            }
        }
        CueStyle::Mosaic => {
            // Stained glass: little panes of five colours, each lit from
            // its middle, set in dark lead.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (dx, dy, h, edge) = scattered(x, y, 8, 10.0, 0.42, 21);
            if edge < 0.75 {
                b
            } else {
                let pane = match (h * 5.0) as i32 {
                    0 => a,
                    1 => ring,
                    2 => shade(a, 0.4),
                    3 => shade(ring, -0.35),
                    _ => mix(a, ring, 0.5),
                };
                shade(pane, 0.16 - 0.05 * (dx * dx + dy * dy).sqrt())
            }
        }
        CueStyle::Runes => {
            // Rows of signs cut into stone and lit from within: each a
            // few strokes on a lattice, no two alike.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (row, fy) = ((y / 22.0).floor() as i32, (y / 22.0).fract());
            let stone = shade(b, (hash((x * 2.0) as i32, (y * 2.0) as i32) - 0.5) * 0.1);
            if !(0.045..=0.955).contains(&fy) {
                return ring;
            }
            let col = (u * 6.0).floor() as i32;
            let (gx, gy) = (((u * 6.0).fract() - 0.5) * 12.0, (fy - 0.5) * 22.0);
            const STROKES: [((f32, f32), (f32, f32)); 9] = [
                ((0.0, -6.5), (0.0, 6.5)),
                ((0.0, -6.5), (2.6, -2.5)),
                ((0.0, -1.5), (2.6, -5.5)),
                ((0.0, -1.5), (2.6, 2.5)),
                ((0.0, 2.5), (-2.6, 6.5)),
                ((-2.6, -6.5), (0.0, -2.5)),
                ((-2.6, -2.0), (2.6, 2.0)),
                ((0.0, 6.5), (2.6, 2.5)),
                ((-2.6, 2.5), (0.0, -1.5)),
            ];
            let bits = (hash(col.rem_euclid(6) * 13 + 5, row) * 511.0) as u32 | 0b1000;
            let mut d = f32::MAX;
            for (k, &(p0, p1)) in STROKES.iter().enumerate() {
                // Most signs stand on a stem; the other strokes come and go.
                if (k == 0 && !bits.is_multiple_of(4)) || (k > 0 && bits >> k & 1 == 1) {
                    d = d.min(to_segment(gx, gy, p0, p1));
                }
            }
            if d < 0.22 {
                mix(a, WHITE, 0.55)
            } else if d < 0.55 {
                a
            } else if d < 1.7 {
                mix(stone, a, 0.45 * (1.0 - (d - 0.55) / 1.15))
            } else {
                stone
            }
        }
        CueStyle::Bamboo => {
            // A cane: long joints, each of its own tone, swelling to a
            // node ringed dark, with the fine fibres along it.
            let y = v * FOREARM_MM;
            let (joint, f) = ((y / 48.0).floor() as i32, (y / 48.0).fract());
            let fibre =
                (vnoise(u * 44.0, y / 26.0, 44, 7) - 0.5) * 0.16 + (hash(joint, 91) - 0.5) * 0.12;
            if f < 0.03 {
                shade(a, -0.35)
            } else if f < 0.085 {
                mix(b, a, 0.75 - 4.0 * (f - 0.03))
            } else if f > 0.965 {
                shade(b, 0.2)
            } else {
                // A scar where a branch grew, just past the node.
                let at = hash(joint, 57);
                let du = ((u - at + 0.5).rem_euclid(1.0) - 0.5) * GIRTH_MM;
                let scar = (du / 2.2).powi(2) + (((f - 0.14) * 48.0) / 1.3).powi(2);
                if scar < 1.0 { shade(a, -0.2) } else { shade(b, fibre) }
            }
        }
        CueStyle::Pixel => {
            // Square pixels, dithered from the butt colour to the accent
            // and on to the ring's, with a white spark here and there.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let (i, j) = ((x / 3.0).floor() as i32, (y / 3.0).floor() as i32);
            const BAYER: [[f32; 4]; 4] = [
                [0.0, 8.0, 2.0, 10.0],
                [12.0, 4.0, 14.0, 6.0],
                [3.0, 11.0, 1.0, 9.0],
                [15.0, 7.0, 13.0, 5.0],
            ];
            let drift = vnoise(i as f32 / 4.0, j as f32 / 5.0, 6, 11) - 0.5;
            let level = (j as f32 * 3.0 / FOREARM_MM).min(1.0) * 2.1 + drift * 1.1;
            let dither = BAYER[j.rem_euclid(4) as usize][i.rem_euclid(4) as usize] / 16.0;
            let c = if hash(i.rem_euclid(24), j + 300) > 0.988 {
                WHITE
            } else {
                match (level + dither).floor() as i32 {
                    i32::MIN..=0 => b,
                    1 => a,
                    _ => ring,
                }
            };
            // Each pixel a little tile: its far edges in shade.
            let edge = (x / 3.0).fract() > 0.86 || (y / 3.0).fract() > 0.86;
            if edge { shade(c, -0.22) } else { c }
        }
        CueStyle::Rosettes => {
            // A big cat's coat: broken rings round a darker heart, and
            // small spots between them, on short fur.
            let (x, y) = (u * GIRTH_MM, v * FOREARM_MM);
            let fur = shade(b, (vnoise(u * 40.0, y / 6.0, 40, 13) - 0.5) * 0.14);
            let (dx, dy, h, _) = scattered(x, y, 5, 14.5, 0.3, 29);
            let r = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            let outer = (3.7 + 1.1 * h) * (0.8 + 0.2 * (ang * 3.0 + h * 20.0).sin());
            let gap = (ang * 2.0 + h * 9.0).sin() > 0.72;
            if r < outer * 0.56 {
                mix(fur, a, 0.85)
            } else if r < outer && !gap {
                ring
            } else {
                let (sx, sy, k, _) = scattered(x + 7.0, y + 7.0, 10, 7.2, 0.4, 41);
                if k > 0.5 && r > outer + 1.2 && sx * sx + sy * sy < 0.9 + k { ring } else { fur }
            }
        }
        CueStyle::Braid => {
            // Three plaits side by side, each of two cords crossing over
            // and under, with the twist of the cord on them.
            let y = v * FOREARM_MM;
            let lx = (u * 3.0).fract();
            let ph = y / 17.0 * TAU;
            let (s1, s2) = (0.5 + 0.27 * ph.sin(), 0.5 - 0.27 * ph.sin());
            let over = ph.cos() > 0.0;
            let (top, under) = if over { ((s1, a), (s2, ring)) } else { ((s2, ring), (s1, a)) };
            let w = 0.17;
            let twist = if (y / 1.5 + lx * 9.0).fract() < 0.5 { 0.07 } else { -0.07 };
            let cord = |at: f32, c: Color, depth: f32| {
                let k = (lx - at) / w;
                shade(c, twist + 0.2 - 0.45 * k * k - depth)
            };
            if (lx - top.0).abs() < w {
                cord(top.0, top.1, 0.0)
            } else if (lx - under.0).abs() < w {
                cord(under.0, under.1, 0.22)
            } else if !(0.04..=0.96).contains(&lx) {
                shade(b, -0.3)
            } else {
                b
            }
        }
    }
}

/// A cue's look (the colours and pattern of its shop item).
#[derive(Debug, Clone, Copy)]
pub struct Design {
    pub paint: Paint,
    pub style: CueStyle,
    pub shaft: Color,
    /// A carbon-fibre shaft (else maple).
    pub carbon: bool,
    /// How fine its make is (its rarity in the shop): collars, rings,
    /// veneers, metal (see `cue_skin`).
    pub tier: snook_legend_proto::shop::Rarity,
}

impl Design {
    pub fn of(code: &str) -> Option<Design> {
        use snook_legend_proto::shop::{CARBON_SHAFT, Look, item, rarity};
        let item = item(code)?;
        match item.look {
            Look::Cue { butt, accent, ring, style, shaft } => Some(Design {
                paint: Paint::of(butt, accent, ring),
                style,
                shaft: Color::from_rgba(shaft[0], shaft[1], shaft[2], 255),
                carbon: shaft == CARBON_SHAFT,
                tier: rarity(item),
            }),
            _ => None,
        }
    }
}

/// A picture of the cue, `w` by `h` pixels, from its butt to `span` along
/// it (1: the whole cue): its skin (see `cue_skin`) lit as in a studio,
/// lacquer with a sharp streak of light, metal mirroring a bright band,
/// linen and rubber matte, pearl shifting its colours.
pub fn image(d: &Design, span: f32, w: u16, h: u16) -> macroquad::texture::Image {
    use crate::cue_skin::{Finish, LENGTH, Look, radius, texel};
    let look = Look { design: *d, chalk: Color::from_rgba(40, 80, 150, 255), level: 0 };
    let mut img = macroquad::texture::Image::gen_image_color(w, h, Color::new(0.0, 0.0, 0.0, 0.0));
    // The butt (29.6 mm) fills all but a pixel or two of the height.
    let unit = h as f32 / 2.0 / 0.0155;
    for px in 0..w {
        let k = (px as f32 + 0.5) / w as f32 * span;
        let y = (1.0 - k) * LENGTH;
        // (The bumper's rounded end is left square: a picture's edge.)
        let hw = radius(y.clamp(0.0, LENGTH - 0.002)) * unit;
        for py in 0..h {
            let dy = py as f32 + 0.5 - h as f32 / 2.0;
            // Coverage of the edge, for a smooth outline.
            let cover = (hw - dy.abs() + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let n = (dy / hw).clamp(-1.0, 1.0); // -1 at the top, 1 at the bottom
            let u = 0.25 + 0.5 * (n + 1.0) / 2.0;
            let (base, finish) = texel(&look, y, u);
            let facing = (1.0 - n * n).sqrt();
            let light = 0.55 + 0.45 * facing - 0.18 * n;
            let streak = |width: f32, at: f32| (-((n - at) / width).powi(2)).exp();
            let lit = |k: f32| Color::new(base.r * k, base.g * k, base.b * k, 1.0);
            let c = match finish {
                Finish::Metal => {
                    // A bright band of the room above, dark below it, a
                    // pale rim: the metal's own colour throughout.
                    let band = 0.25 + 1.1 * streak(0.28, -0.45) + 0.35 * streak(0.2, 0.75);
                    let c = lit(band);
                    mix(c, Color::new(1.0, 1.0, 1.0, 1.0), 0.35 * streak(0.07, -0.47))
                }
                Finish::Matte => lit(0.5 + 0.42 * facing - 0.2 * n),
                Finish::Satin => {
                    let c = lit(light);
                    mix(c, Color::new(1.0, 1.0, 1.0, 1.0), 0.16 * streak(0.2, -0.42))
                }
                Finish::Lacquer | Finish::Pearl => {
                    let c = lit(light);
                    let c = mix(c, Color::new(1.0, 1.0, 1.0, 1.0), 0.42 * streak(0.1, -0.42));
                    if finish == Finish::Pearl {
                        let t = n * 3.0 + k * 40.0;
                        let tint = Color::new(
                            0.5 + 0.5 * t.cos(),
                            0.5 + 0.5 * (t - 2.1).cos(),
                            0.5 + 0.5 * (t + 2.1).cos(),
                            1.0,
                        );
                        mix(c, tint, 0.14)
                    } else {
                        c
                    }
                }
            };
            img.set_pixel(
                px as u32,
                py as u32,
                Color::new(c.r.min(1.0), c.g.min(1.0), c.b.min(1.0), cover),
            );
        }
    }
    img
}

thread_local! {
    static PICTURES: std::cell::RefCell<std::collections::HashMap<(String, u32), macroquad::texture::Texture2D>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The picture of `code` from its butt to `span` along it, made once.
pub fn picture(code: &str, span: f32) -> Option<macroquad::texture::Texture2D> {
    let key = (code.to_string(), (span * 1000.0) as u32);
    if let Some(t) = PICTURES.with(|p| p.borrow().get(&key).cloned()) {
        return Some(t);
    }
    let d = Design::of(code)?;
    let w = (720.0 * span) as u16;
    let tex = macroquad::texture::Texture2D::from_image(&image(&d, span, w.max(64), 64));
    tex.set_filter(macroquad::texture::FilterMode::Linear);
    PICTURES.with(|p| p.borrow_mut().insert(key, tex.clone()));
    Some(tex)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every style paints something other than plain wood somewhere (so no
    /// two cues of different styles look alike), and stays in range.
    #[test]
    fn every_style_shows_its_pattern() {
        let p = Paint::of([20, 20, 20], [230, 60, 30], [240, 220, 120]);
        for style in CueStyle::ALL {
            let mut differs = false;
            for i in 0..48 {
                for j in 0..64 {
                    let c = pattern(style, p, i as f32 / 48.0, j as f32 / 64.0);
                    assert!((0.0..=1.0).contains(&c.r) && (0.0..=1.0).contains(&c.g), "{style:?}");
                    differs |= (c.r - p.butt.r).abs() > 0.05;
                }
            }
            assert_eq!(differs, style != CueStyle::Plain, "{style:?}");
        }
    }

    /// Every cue's picture comes out, with its outline see-through and its
    /// middle solid.
    #[test]
    fn pictures_of_every_cue() {
        use snook_legend_proto::shop::{Category, ITEMS};
        for item in ITEMS.iter().filter(|i| i.category == Category::Cue) {
            let d = Design::of(item.code).expect("a cue");
            let img = image(&d, 0.62, 120, 32);
            assert_eq!(img.get_pixel(60, 0).a, 0.0, "{}", item.code);
            assert_eq!(img.get_pixel(20, 16).a, 1.0, "{}", item.code);
        }
    }
}
