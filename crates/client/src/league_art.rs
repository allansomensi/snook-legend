//! The leagues' emblems: a crest for each league, grander as the leagues
//! go up, with the league's ball at its heart.
//!
//! A family of leagues has its shield, its metal and its enamel: a plain
//! iron plaque for the Rookie, a bronze heater shield for the Amateur, a
//! silver one with a scalloped top for the Skilled, gold with short wings
//! for the Professional, a peaked platinum shield with full wings for the
//! Master, a crown on red gold for the Grandmaster, and for the Legend a
//! crown set with a diamond over a sunburst. The ball in the middle is the
//! pool ball of the family's colour (the cue ball, then the 1, 6, 2, 4 and
//! 5, and the 8 for the Legend), and the division is told by the stars
//! under it: one for I, two for II.
//!
//! Like the medals (see `medal_art`), an emblem is ray-cast on the CPU once
//! per size it is shown at: every piece is a height field over a signed
//! distance (rounded rims, domed enamel, faceted stars, feathers with their
//! ribs), lit by the same studio, with the pieces above casting their
//! shadow on those below. The big ones take a moment, so they are drawn on
//! another thread and a smaller one stands in until they are ready.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::mpsc::{Receiver, channel};

use macroquad::prelude::*;
use snook_legend_proto::{Family, Tier};

use crate::medal_art::{diamond, glint, hash, smooth, star, studio, tone};

/// The sizes (pixels) an emblem is rendered at; the smallest that covers
/// the size on screen is used.
const STEPS: [u32; 11] = [16, 20, 24, 32, 48, 64, 96, 128, 192, 288, 400];

/// Up to this size an emblem is rendered at once (a few milliseconds);
/// above it, on another thread.
const AT_ONCE: u32 = 64;

enum Slot {
    Ready(Texture2D),
    Coming(Receiver<Vec<u8>>),
}

thread_local! {
    static CACHE: RefCell<HashMap<(Tier, bool, u32), Slot>> = RefCell::new(HashMap::new());
}

/// Draws the emblem of `tier`, `size` high (the picture is square), centred
/// on `c`.
pub fn draw(c: Vec2, size: f32, tier: Tier) {
    draw_faded(c, size, tier, false, 1.0);
}

/// [`draw`]; `locked`: in grey, faint (a league not reached yet); `alpha`
/// opaque (times the layer's opacity).
pub fn draw_faded(c: Vec2, size: f32, tier: Tier, locked: bool, alpha: f32) {
    let pixels = size * crate::ui::ui_scale();
    let step = STEPS
        .iter()
        .copied()
        .find(|s| *s as f32 >= pixels * 0.95)
        .unwrap_or(STEPS[STEPS.len() - 1]);
    let Some(texture) = texture(tier, locked, step) else { return };
    draw_texture_ex(
        &texture,
        c.x - size / 2.0,
        c.y - size / 2.0,
        Color::new(1.0, 1.0, 1.0, (alpha * crate::paint::alpha()).clamp(0.0, 1.0)),
        DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() },
    );
}

/// Starts rendering the emblem of `tier` at `size` (so that it is ready
/// when a ceremony shows it).
pub fn prepare(tier: Tier, size: f32) {
    let pixels = size * crate::ui::ui_scale();
    let step = STEPS
        .iter()
        .copied()
        .find(|s| *s as f32 >= pixels * 0.95)
        .unwrap_or(STEPS[STEPS.len() - 1]);
    let _ = texture(tier, false, step);
}

fn upload(rgba: &[u8], step: u32) -> Texture2D {
    let t = Texture2D::from_rgba8(step as u16, step as u16, rgba);
    t.set_filter(FilterMode::Linear);
    t
}

/// The picture of `tier` at `step` pixels, or the best one there is while
/// it is being drawn.
fn texture(tier: Tier, locked: bool, step: u32) -> Option<Texture2D> {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (tier, locked, step);
        // A picture that was being drawn and is done.
        if let Some(Slot::Coming(rx)) = cache.get(&key)
            && let Ok(rgba) = rx.try_recv()
        {
            cache.insert(key, Slot::Ready(upload(&rgba, step)));
        }
        match cache.get(&key) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(Slot::Coming(_)) => {}
            None => {
                // Screenshots and tests wait for the picture itself.
                if step <= AT_ONCE || crate::dev::flag("SNOOK_LEGEND_DT") {
                    let t = upload(&render(tier, locked, step), step);
                    cache.insert(key, Slot::Ready(t.clone()));
                    return Some(t);
                }
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(render(tier, locked, step));
                });
                cache.insert(key, Slot::Coming(rx));
            }
        }
        // Meanwhile: the biggest one that is ready, or the small one now.
        let ready = STEPS.iter().rev().find_map(|s| match cache.get(&(tier, locked, *s)) {
            Some(Slot::Ready(t)) => Some(t.clone()),
            _ => None,
        });
        ready.or_else(|| {
            let t = upload(&render(tier, locked, AT_ONCE), AT_ONCE);
            cache.insert((tier, locked, AT_ONCE), Slot::Ready(t.clone()));
            Some(t)
        })
    })
}

/// The colour a family of leagues is written in (names, bars, glows).
pub fn color(family: Family) -> Color {
    let [r, g, b] = match family {
        Family::Rookie => [0.74, 0.76, 0.80],
        Family::Amateur => [0.93, 0.70, 0.48],
        Family::Skilled => [0.45, 0.88, 0.55],
        Family::Professional => [0.42, 0.72, 1.00],
        Family::Master => [0.80, 0.58, 1.00],
        Family::Grandmaster => [1.00, 0.52, 0.30],
        Family::Legend => [1.00, 0.84, 0.32],
    };
    Color::new(r, g, b, 1.0)
}

/// The top edge of a shield.
#[derive(Clone, Copy, PartialEq)]
enum Top {
    /// Flat, over straight sides and a round foot: a plaque.
    Plaque,
    /// Flat, over a heater shield's pointed foot.
    Flat,
    /// Two bites out of it: ears at the corners, a peak between.
    Scalloped,
    /// Rising to a point in the middle.
    Peaked,
}

/// How a family's emblem is made.
struct Design {
    metal: Vec3,
    enamel: Vec3,
    /// The ball's colour and number (0: the cue ball, with none).
    ball: Vec3,
    number: u8,
    top: Top,
    /// Feathers of each wing.
    feathers: u8,
    /// Points of the crown (0: none).
    crown: u8,
    /// A sunburst behind it all.
    rays: bool,
    /// Half the picture's side, in the emblem's units.
    extent: f32,
    /// How far down the shield sits (to leave room for a crown).
    drop: f32,
}

fn design(family: Family) -> Design {
    let base = Design {
        metal: vec3(0.60, 0.63, 0.68),
        enamel: vec3(0.20, 0.23, 0.28),
        ball: vec3(0.96, 0.94, 0.88),
        number: 0,
        top: Top::Plaque,
        feathers: 0,
        crown: 0,
        rays: false,
        extent: 0.96,
        drop: -0.03,
    };
    match family {
        Family::Rookie => base,
        Family::Amateur => Design {
            metal: vec3(0.88, 0.54, 0.31),
            enamel: vec3(0.36, 0.17, 0.08),
            ball: vec3(1.0, 0.76, 0.10),
            number: 1,
            top: Top::Flat,
            extent: 0.98,
            drop: -0.055,
            ..base
        },
        Family::Skilled => Design {
            metal: vec3(0.90, 0.92, 0.95),
            enamel: vec3(0.03, 0.30, 0.15),
            ball: vec3(0.08, 0.62, 0.28),
            number: 6,
            top: Top::Scalloped,
            extent: 0.98,
            drop: -0.055,
            ..base
        },
        Family::Professional => Design {
            metal: vec3(1.0, 0.77, 0.30),
            enamel: vec3(0.04, 0.16, 0.50),
            ball: vec3(0.10, 0.33, 0.95),
            number: 2,
            top: Top::Scalloped,
            feathers: 2,
            extent: 1.04,
            drop: -0.055,
            ..base
        },
        Family::Master => Design {
            metal: vec3(0.86, 0.86, 0.97),
            enamel: vec3(0.27, 0.08, 0.50),
            ball: vec3(0.52, 0.20, 0.86),
            number: 4,
            top: Top::Peaked,
            feathers: 3,
            extent: 1.08,
            drop: 0.0,
            ..base
        },
        Family::Grandmaster => Design {
            metal: vec3(1.0, 0.66, 0.40),
            enamel: vec3(0.52, 0.07, 0.03),
            ball: vec3(1.0, 0.42, 0.06),
            number: 5,
            top: Top::Peaked,
            feathers: 4,
            crown: 3,
            extent: 1.15,
            drop: 0.15,
            ..base
        },
        Family::Legend => Design {
            metal: vec3(1.0, 0.78, 0.28),
            enamel: vec3(0.05, 0.05, 0.08),
            ball: vec3(0.045, 0.045, 0.055),
            number: 8,
            top: Top::Peaked,
            feathers: 5,
            crown: 5,
            rays: true,
            extent: 1.19,
            drop: 0.115,
            ..base
        },
    }
}

/// The shield: half its width, its top, where its sides start to curve in
/// and the radius they curve with, and its rim's width.
const W: f32 = 0.62;
const TOP: f32 = -0.80;
const BEND: f32 = -0.22;
const CURVE: f32 = 1.3;
const RIM: f32 = 0.09;

/// The gold of the stars and the crowns.
const GOLD: Vec3 = Vec3::new(1.0, 0.76, 0.26);

/// The pieces of an emblem, from the back to the front.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    Rays,
    Wings,
    Shield,
    Crown,
    Stars,
    Ball,
}

const FRONT_TO_BACK: [Piece; 6] =
    [Piece::Ball, Piece::Stars, Piece::Crown, Piece::Shield, Piece::Wings, Piece::Rays];

/// An emblem being drawn.
struct Emblem {
    d: Design,
    /// The division's stars: how many, where, how big.
    stars: usize,
    star_at: [Vec2; 2],
    star_r: f32,
    ball_at: Vec2,
    ball_r: f32,
    /// Small detail is drawn (large sizes).
    fine: bool,
}

/// The distance from `p` to the segment `a`–`b`.
fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    (pa - ba * h).length()
}

/// A number's strokes, in a box from -1 to 1 (y down).
fn strokes(number: u8) -> &'static [(f32, f32)] {
    match number {
        1 => &[(-0.24, -0.36), (0.06, -0.64), (0.06, 0.64)],
        2 => &[
            (-0.33, -0.36),
            (-0.22, -0.57),
            (0.0, -0.65),
            (0.22, -0.57),
            (0.32, -0.36),
            (0.22, -0.10),
            (-0.34, 0.63),
            (0.36, 0.63),
        ],
        4 => &[(0.18, 0.64), (0.18, -0.64), (-0.40, 0.22), (0.42, 0.22)],
        5 => &[
            (0.30, -0.63),
            (-0.24, -0.63),
            (-0.30, -0.06),
            (-0.06, -0.17),
            (0.17, -0.12),
            (0.32, 0.06),
            (0.34, 0.28),
            (0.22, 0.50),
            (0.0, 0.63),
            (-0.20, 0.58),
            (-0.34, 0.42),
        ],
        6 => &[
            (0.26, -0.55),
            (0.04, -0.65),
            (-0.18, -0.52),
            (-0.32, -0.22),
            (-0.34, 0.20),
            (-0.24, 0.48),
            (0.0, 0.63),
            (0.24, 0.50),
            (0.33, 0.26),
            (0.24, 0.02),
            (0.0, -0.08),
            (-0.22, 0.02),
            (-0.33, 0.22),
        ],
        _ => &[
            (0.0, -0.65),
            (0.21, -0.55),
            (0.27, -0.35),
            (0.18, -0.15),
            (0.0, -0.04),
            (-0.24, 0.10),
            (-0.33, 0.32),
            (-0.22, 0.54),
            (0.0, 0.65),
            (0.22, 0.54),
            (0.33, 0.32),
            (0.24, 0.10),
            (0.0, -0.04),
            (-0.18, -0.15),
            (-0.27, -0.35),
            (-0.21, -0.55),
            (0.0, -0.65),
        ],
    }
}

/// The distance from `p` (in the number's box) to the number's strokes.
fn number(p: Vec2, number: u8) -> f32 {
    strokes(number)
        .windows(2)
        .map(|w| segment(p, Vec2::from(w[0]), Vec2::from(w[1])))
        .fold(f32::MAX, f32::min)
}

impl Emblem {
    fn new(tier: Tier, fine: bool) -> Emblem {
        let d = design(tier.family());
        let stars = tier.division() as usize;
        // With stars under it the ball sits higher, and is smaller.
        let (ball_at, ball_r) =
            if stars == 0 { (vec2(0.0, -0.05), 0.42) } else { (vec2(0.0, -0.24), 0.345) };
        let (star_at, star_r) = match stars {
            1 => ([vec2(0.0, 0.42), Vec2::ZERO], 0.2),
            _ => ([vec2(-0.185, 0.39), vec2(0.185, 0.39)], 0.165),
        };
        Emblem { d, stars, star_at, star_r, ball_at, ball_r, fine }
    }

    /// The shield's signed distance (negative inside).
    fn shield(&self, p: Vec2) -> f32 {
        let x = p.x.abs();
        let side = if self.d.top == Top::Plaque {
            let foot = 0.24;
            if p.y > foot { vec2(x, p.y - foot).length() - W } else { x - W }
        } else if p.y > BEND {
            vec2(x + CURVE - W, p.y - BEND).length() - CURVE
        } else {
            x - W
        };
        let roof = if self.d.top == Top::Peaked {
            let slope = 0.26;
            (TOP - 0.13 + slope * x - p.y) / (1.0 + slope * slope).sqrt()
        } else {
            TOP - p.y
        };
        // The corner between the two, rounded.
        let r = 0.07;
        let q = vec2(side + r, roof + r);
        let mut d = q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r;
        if self.d.top == Top::Scalloped {
            d = d.max(0.27 - vec2(x - 0.33, p.y - (TOP - 0.17)).length());
        }
        d
    }

    /// The wings: the signed distance, and how far across its feather the
    /// point is (-1 to 1).
    fn wings(&self, p: Vec2) -> (f32, f32) {
        let n = self.d.feathers;
        let p = vec2(p.x.abs(), p.y);
        let mut best = (f32::MAX, 0.0);
        for i in 0..n {
            let k = i as f32;
            let base = vec2(0.44, 0.34 - 0.155 * k);
            let angle = -(9.0 + 13.5 * k).to_radians();
            let dir = vec2(angle.cos(), angle.sin());
            let len = 0.50 + 0.055 * k + if i + 1 == n { 0.04 } else { 0.0 };
            let rel = p - base;
            let (u, v) = (rel.dot(dir), rel.dot(vec2(-dir.y, dir.x)));
            let t = (u / len).clamp(0.0, 1.0);
            // A leaf: widest a third of the way, a sharp tip.
            let w = 0.105 * (t.powf(0.55) * (1.0 - t).powf(0.8)) * 2.1;
            let along = (u - u.clamp(0.0, len)).abs();
            let d = if along > 0.0 { vec2(along, v).length() } else { v.abs() - w };
            if d < best.0 {
                best = (d, if w > 1e-4 { (v / w).clamp(-1.0, 1.0) } else { 0.0 });
            }
        }
        best
    }

    /// The sunburst's signed distance.
    fn rays(&self, p: Vec2) -> f32 {
        let c = p - vec2(0.0, -0.05);
        let (rho, theta) = (c.length(), c.x.atan2(-c.y));
        let n = 14.0;
        let s = theta / TAU * n;
        // A long ray, a short one, in turn.
        let long = (s.round() as i32).rem_euclid(2) == 0;
        let tri = 1.0 - (s - s.round()).abs() * 2.0;
        let reach = if long { 1.12 } else { 0.96 };
        // Each ray narrows to its tip.
        rho - (0.55 + (reach - 0.55) * tri.powf(1.6))
    }

    /// Where the crown stands.
    fn crown_at(&self) -> Vec2 {
        vec2(0.0, TOP - 0.07)
    }

    /// The crown's signed distance.
    fn crown(&self, p: Vec2) -> f32 {
        let c = p - self.crown_at();
        let half = if self.d.crown >= 5 { 0.36 } else { 0.30 };
        // The band, a little wider at the top.
        let widen = 0.04 * smooth(0.10, -0.08, c.y);
        let band = (c.x.abs() - half - widen).max((c.y - 0.01).abs() - 0.09);
        let mut d = band;
        let side = (self.d.crown as i32 - 1) / 2;
        for k in -side..=side {
            let x = k as f32 * (2.0 * half / (self.d.crown as f32 - 1.0));
            let tall = 0.25 - 0.045 * (k.abs() as f32);
            let apex = vec2(x * 1.12, -0.07 - tall);
            let halfw = 0.105;
            // A point: an isosceles triangle from its apex down to the band.
            let q = vec2((c.x - apex.x).abs(), c.y - apex.y);
            let slant = (q.x * tall - halfw * q.y) / (tall * tall + halfw * halfw).sqrt();
            d = d.min(slant.max(q.y - tall - 0.02).max(-q.y - 0.02));
            // And the pearl on it.
            d = d.min((c - apex).length() - 0.05);
        }
        d
    }

    /// The stars' signed distance (and which star).
    fn stars(&self, p: Vec2) -> (f32, usize) {
        let mut best = (f32::MAX, 0);
        for (i, at) in self.star_at.iter().enumerate().take(self.stars) {
            let q = p - *at;
            let d = star(vec2(q.x, -q.y), self.star_r, 0.46);
            if d < best.0 {
                best = (d, i);
            }
        }
        best
    }

    /// Every piece's signed distance at `p`.
    fn distances(&self, p: Vec2) -> [f32; 6] {
        let none = f32::MAX;
        FRONT_TO_BACK.map(|piece| match piece {
            Piece::Ball => (p - self.ball_at).length() - self.ball_r,
            Piece::Stars if self.stars > 0 => self.stars(p).0,
            Piece::Crown if self.d.crown > 0 => self.crown(p),
            Piece::Shield => self.shield(p),
            Piece::Wings if self.d.feathers > 0 => self.wings(p).0,
            Piece::Rays if self.d.rays => self.rays(p),
            _ => none,
        })
    }

    /// A piece's height at `p` (defined a little past its edge too).
    fn height(&self, piece: Piece, p: Vec2) -> f32 {
        // A rounded shoulder `w` wide rising `amp` from the edge inwards.
        let shoulder = |d: f32, w: f32, amp: f32| {
            let t = (-d / w).clamp(0.0, 1.0);
            amp * (1.0 - (1.0 - t) * (1.0 - t)).max(0.0).sqrt()
        };
        match piece {
            Piece::Ball => {
                let q = (p - self.ball_at) / self.ball_r;
                self.ball_r * (1.0 - q.length_squared()).max(0.0).sqrt()
            }
            Piece::Stars => {
                let (d, _) = self.stars(p);
                0.02 + (-d).clamp(0.0, 0.2) * 0.85
            }
            Piece::Crown => {
                let d = self.crown(p);
                let c = p - self.crown_at();
                let mut h = shoulder(d, 0.05, 0.06);
                if self.fine {
                    // The band's two beaded edges.
                    for y in [-0.065, 0.085] {
                        h += 0.012 * (-((c.y - y) / 0.014).powi(2)).exp();
                    }
                }
                h
            }
            Piece::Shield => {
                let d = self.shield(p);
                if d > -RIM {
                    // The rim: a rounded moulding.
                    let u = ((-d / RIM) * 2.0 - 1.0).clamp(-1.0, 1.0);
                    return 0.05 + 0.075 * (1.0 - u * u).max(0.0).sqrt();
                }
                // The enamel: a gentle dome behind the rim's inner wall.
                let depth = (-d - RIM).min(0.5);
                let mut h = 0.035 + 0.03 * smooth(0.0, 0.5, depth);
                h -= 0.02 * (-(depth / 0.035).powi(2)).exp();
                h
            }
            Piece::Wings => {
                let (d, across) = self.wings(p);
                let mut h = shoulder(d, 0.06, 0.05);
                // The feather's rib.
                h += 0.02 * (-(across / 0.16).powi(2)).exp() * smooth(0.0, -0.02, d);
                if self.fine {
                    // And its barbs, slanting away from it.
                    let q = vec2(p.x.abs(), p.y);
                    h += 0.004
                        * ((q.x * 0.8 - q.y + across.abs() * 0.06) * 150.0).sin()
                        * smooth(0.0, -0.03, d);
                }
                h
            }
            Piece::Rays => {
                let d = self.rays(p);
                let c = p - vec2(0.0, -0.05);
                let s = c.x.atan2(-c.y) / TAU * 14.0;
                // Each ray is a ridge along its middle.
                let ridge = 1.0 - (s - s.round()).abs() * 2.0;
                shoulder(d, 0.03, 0.01) + 0.03 * ridge
            }
        }
    }

    /// A piece's normal at `p`.
    fn normal(&self, piece: Piece, p: Vec2, e: f32) -> Vec3 {
        if piece == Piece::Ball {
            let q = (p - self.ball_at) / self.ball_r;
            return vec3(q.x, q.y, (1.0 - q.length_squared()).max(0.0).sqrt()).normalize();
        }
        let hx = (self.height(piece, p + vec2(e, 0.0)) - self.height(piece, p - vec2(e, 0.0)))
            / (2.0 * e);
        let hy = (self.height(piece, p + vec2(0.0, e)) - self.height(piece, p - vec2(0.0, e)))
            / (2.0 * e);
        vec3(-hx, -hy, 1.0).normalize()
    }

    /// The light a piece gives at `p`, before the tone curve. `shade`: how
    /// much of the light the pieces in front of it let through.
    fn light(&self, piece: Piece, p: Vec2, px: f32, shade: f32) -> Vec3 {
        let n = self.normal(piece, p, px * 0.75);
        let r = vec3(2.0 * n.z * n.x, 2.0 * n.z * n.y, 2.0 * n.z * n.z - 1.0);
        let (sky, spec) = studio(r);
        let polished = |m: Vec3, gloss: f32| {
            (m * (0.24 + sky * 1.45) + m.lerp(Vec3::ONE, 0.5) * spec * gloss) * shade
        };
        match piece {
            Piece::Ball => self.ball(p, n, sky, spec) * (0.55 + 0.45 * shade),
            Piece::Stars => polished(GOLD, 1.0),
            Piece::Crown => {
                let c = p - self.crown_at();
                // The diamond in the middle of the Legend's band.
                if self.d.crown >= 5 && self.fine && c.length() < 0.062 {
                    return diamond(c / 0.062) * 1.1;
                }
                polished(GOLD, 1.0)
            }
            Piece::Shield => {
                let d = self.shield(p);
                let grain = if self.fine {
                    0.97 + 0.06 * hash((p.x * 260.0) as i32, (p.y * 37.0) as i32)
                } else {
                    1.0
                };
                let rim = polished(self.d.metal, 1.0) * grain;
                if d > -RIM + px {
                    return rim;
                }
                let field = self.enamel(p, sky, spec) * shade;
                // The rim's inner wall keeps the enamel next to it dark.
                let wall = 1.0 - 0.45 * (-((-d - RIM) / 0.045).powi(2)).exp();
                rim.lerp(field * wall, smooth(-RIM + px, -RIM - px, d))
            }
            Piece::Wings => {
                let (_, across) = self.wings(p);
                // Feathers are a shade deeper along their trailing edge.
                polished(self.d.metal, 0.9) * (0.86 + 0.14 * (1.0 - across.abs()))
            }
            Piece::Rays => polished(self.d.metal * 0.82, 0.5),
        }
    }

    /// The enamel of the shield at `p`: deep colour under glass, lighter
    /// towards the top, with rays engraved under it.
    fn enamel(&self, p: Vec2, sky: f32, spec: f32) -> Vec3 {
        let mut c = self.d.enamel * (0.75 + 1.25 * smooth(0.75, -0.85, p.y));
        if self.fine {
            let q = p - self.ball_at;
            let theta = q.y.atan2(q.x);
            c *= 0.90 + 0.14 * (theta * 36.0).sin().powi(2);
        }
        // Glass: it mirrors the studio faintly, and the key light sharply.
        c * (0.55 + 0.6 * sky) + Vec3::splat(0.035 * sky + spec * 0.55)
    }

    /// The ball at `p`, its normal `n` there.
    fn ball(&self, p: Vec2, n: Vec3, sky: f32, spec: f32) -> Vec3 {
        let key = vec3(-0.45, -0.62, 0.64).normalize();
        let diffuse = (n.dot(key) * 0.6 + 0.4).max(0.0);
        let mut base = self.d.ball;
        if self.d.number > 0 {
            // The number's white circle, turned a little to the light.
            let facing = vec3(-0.09, -0.10, 1.0).normalize();
            let reach: f32 = 0.50;
            let off = vec2(n.x - facing.x, n.y - facing.y) / reach.sin();
            let edge = 0.012 / self.ball_r;
            let inside = smooth(1.0 + edge, 1.0 - edge, off.length());
            if inside > 0.0 {
                let mut spot = vec3(0.97, 0.96, 0.91);
                if self.fine || self.ball_r > 0.4 {
                    let ink = number(off / 0.60, self.d.number) - 0.125;
                    spot = spot.lerp(vec3(0.05, 0.05, 0.06), smooth(0.03, -0.03, ink));
                }
                base = base.lerp(spot, inside);
            }
        }
        let _ = p;
        // A polished phenolic ball: the colour, the studio mirrored at its
        // edge, the soft box as a small bright window.
        let fresnel = (1.0 - n.z).powi(3);
        let window = spec * 1.25 + 0.5 * n.dot(key).max(0.0).powf(90.0);
        base * (0.14 + 0.98 * diffuse) + Vec3::splat(0.22 * fresnel * sky + window)
    }

    /// One sample of the picture at `p` (the emblem's units): premultiplied
    /// colour and coverage. `px`: a pixel in those units.
    fn sample(&self, p: Vec2, px: f32) -> Vec4 {
        let d = self.distances(p);
        // The shadow the pieces in front throw on those behind: the light
        // comes from the top left, so it falls down and to the right.
        let lit = p - vec2(0.022, 0.04);
        let shadow = self.distances(lit);
        let mut out = Vec4::ZERO;
        let mut left = 1.0f32;
        for (i, piece) in FRONT_TO_BACK.into_iter().enumerate() {
            if d[i] > px {
                continue;
            }
            let cover = smooth(px, -px, d[i]) * left;
            if cover <= 0.001 {
                continue;
            }
            // What stands in front of this piece, near enough to shade it.
            let near = shadow[..i].iter().copied().fold(f32::MAX, f32::min);
            let shade = 1.0 - 0.55 * smooth(0.075, -0.01, near);
            let c = tone(self.light(piece, p, px, shade));
            out += vec4(c.x, c.y, c.z, 1.0) * cover;
            left -= cover;
            if left <= 0.004 {
                return out;
            }
        }
        // The whole emblem's soft shadow on what is behind it.
        let all = shadow.iter().copied().fold(f32::MAX, f32::min);
        let dark = 0.42 * smooth(0.07, -0.03, all) * left;
        out + vec4(0.0, 0.0, 0.0, dark)
    }
}

/// The emblem of `tier`, `locked` or not, as `size`×`size` RGBA pixels
/// (straight alpha).
pub fn render(tier: Tier, locked: bool, size: u32) -> Vec<u8> {
    let ss = if size <= 64 {
        3
    } else if size <= 200 {
        2
    } else {
        1
    };
    let emblem = Emblem::new(tier, size >= 90);
    let extent = emblem.d.extent;
    let centre = vec2(0.0, 0.045 - emblem.d.drop);
    let px = 2.0 * extent / size as f32;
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
                    let p = (q / size as f32 * 2.0 - Vec2::ONE) * extent + centre;
                    acc += emblem.sample(p, px);
                }
            }
            acc /= (ss * ss) as f32;
            let mut alpha = acc.w;
            let mut c = if alpha > 0.0 { acc.truncate() / alpha } else { Vec3::ZERO };
            if locked {
                let l = c.dot(vec3(0.3, 0.59, 0.11));
                c = Vec3::splat(l * 0.42 + 0.06);
                alpha *= 0.78;
            }
            let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out.extend_from_slice(&[to(c.x), to(c.y), to(c.z), to(alpha)]);
        }
    }
    // The Legend's diamond catches the light.
    if tier == Tier::Legend && !locked && size >= 48 {
        let at =
            (emblem.crown_at() + vec2(-0.02, -0.03) - centre) / extent * 0.5 + Vec2::splat(0.5);
        let len = (0.085f32).max(4.0 / size as f32);
        for y in 0..size {
            for x in 0..size {
                let q = vec2(x as f32 + 0.5, y as f32 + 0.5) / size as f32;
                let g = glint((q - at) / len * 0.12, 0.12);
                if g > 0.004 {
                    let a = (g * 0.9).min(1.0);
                    let i = ((y * size + x) * 4) as usize;
                    for k in 0..3 {
                        out[i + k] = (out[i + k] as f32 + (255.0 - out[i + k] as f32) * a) as u8;
                    }
                    out[i + 3] = out[i + 3].max((a * 255.0) as u8);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emblems_are_opaque_in_the_middle_and_clear_in_the_corners() {
        for tier in Tier::ALL {
            let px = render(tier, false, 32);
            let at = |x: usize, y: usize| px[(y * 32 + x) * 4 + 3];
            assert_eq!(at(0, 0), 0, "{tier:?}");
            assert_eq!(at(31, 31), 0, "{tier:?}");
            assert!(at(16, 16) > 250, "{tier:?}");
        }
    }

    /// Every league has its own picture, and a family its own colour.
    #[test]
    fn every_league_has_its_own_emblem() {
        let pictures: Vec<Vec<u8>> = Tier::ALL.iter().map(|t| render(*t, false, 48)).collect();
        for (i, a) in pictures.iter().enumerate() {
            for b in &pictures[i + 1..] {
                assert!(a != b);
            }
        }
        let mut colours: Vec<[u8; 3]> = Family::ALL
            .iter()
            .map(|f| {
                let c = color(*f);
                [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8]
            })
            .collect();
        colours.sort();
        colours.dedup();
        assert_eq!(colours.len(), Family::ALL.len());
    }

    /// Every number a ball carries is drawn inside its circle.
    #[test]
    fn the_numbers_fit_their_circle() {
        for n in [1, 2, 4, 5, 6, 8] {
            assert!(strokes(n).iter().all(|(x, y)| x.abs() <= 0.5 && y.abs() <= 0.7), "{n}");
        }
    }

    /// Writes every emblem as PNG files to look at, and one file for each
    /// league (what the site shows):
    /// `cargo test -p snook-legend export_leagues -- --ignored`
    /// (into `$SNOOK_LEGEND_LEAGUES_OUT`, by default the system's temporary
    /// folder).
    #[test]
    #[ignore]
    fn export_leagues() {
        let dir = std::env::var("SNOOK_LEGEND_LEAGUES_OUT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let save = |name: String, w: u32, h: u32, data: &[u8]| {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(data).unwrap();
        };
        for size in [20u32, 32, 64, 128, 288] {
            // All twelve side by side, then locked, over a panel's brown.
            let n = Tier::ALL.len() as u32;
            let w = size * n;
            let mut sheet = vec![0u8; (w * size * 2 * 4) as usize];
            for (i, tier) in Tier::ALL.into_iter().enumerate() {
                for (row, locked) in [false, true].into_iter().enumerate() {
                    let px = render(tier, locked, size);
                    for y in 0..size {
                        for x in 0..size {
                            let s = ((y * size + x) * 4) as usize;
                            let d =
                                (((y + row as u32 * size) * w + i as u32 * size + x) * 4) as usize;
                            let a = px[s + 3] as f32 / 255.0;
                            let bg = [24.0, 15.0, 10.0];
                            for k in 0..3 {
                                sheet[d + k] = (px[s + k] as f32 * a + bg[k] * (1.0 - a)) as u8;
                            }
                            sheet[d + 3] = 255;
                        }
                    }
                }
            }
            save(format!("leagues-{size}.png"), w, size * 2, &sheet);
        }
        for tier in Tier::ALL {
            save(format!("{}.png", tier.code()), 256, 256, &render(tier, false, 256));
        }
    }
}
