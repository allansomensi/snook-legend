//! Grand casino: a grand casino: a roulette table, card tables, chandeliers,
//! a deep red carpet, gold and mirrors.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.
//!
//! A belle-époque gaming room. The walls are green silk damask in gilded
//! mouldings between ivory pilasters, over a mahogany dado; a coved ceiling
//! carries a painted oval of sky. Tall arched mirrors stand in the long
//! walls, a great one behind the roulette table at one end; at the other end
//! a wheel of fortune hangs between a card table and a dice table. The
//! cashier's cage is in the middle of the back wall, three reel machines in
//! the middle of the front one. Two crystal chandeliers hang over the ends.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface, Turn, lively};
use crate::hall_textures::{image_wh, image_wh_smooth, mix, smooth, to8};
use crate::halls::{
    BRASS, GLASS, LEATHER, Lighting, VARNISH, Wall, add_glow, band, bottles, cell, lamp_xs, light,
    rgb, table_lights, walls,
};
use crate::living::Fire;
use crate::more_halls::{both, wall_box};
use crate::room::{HEIGHT, HX, HZ, disc_facing};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect; this one is a carpet).
pub const MIRROR_FADE: f32 = 0.0;

/// The top of the mahogany dado and the bottom of the cornice.
const DADO: f32 = 0.92;
const CORNICE: f32 = 2.7;
/// How far the cove of the ceiling reaches into the room.
const COVE: f32 = 0.4;

const GOLD: Color = Color::new(0.86, 0.66, 0.3, 1.0);
const GOLD_DARK: Color = Color::new(0.6, 0.43, 0.17, 1.0);
const IVORY: Color = Color::new(0.9, 0.85, 0.74, 1.0);
const MAHOGANY: Color = Color::new(0.78, 0.5, 0.42, 1.0);
const MAHOGANY_DARK: Color = Color::new(0.5, 0.3, 0.25, 1.0);
const BAIZE: Color = Color::new(0.07, 0.4, 0.22, 1.0);
const OXBLOOD: Color = Color::new(0.36, 0.07, 0.07, 1.0);
const VELVET: Color = Color::new(0.6, 0.06, 0.1, 1.0);
const CRYSTAL: Color = Color::new(0.86, 0.9, 0.96, 1.0);
const FLAME: Color = Color::new(1.0, 0.9, 0.66, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.13, 0.07, 0.045)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.18, Color::new(1.0, 0.9, 0.68, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// The carpet: deep red pile under a gold trellis, a quatrefoil in every
/// diamond and a rosette where the lines cross. One tile is two metres.
fn carpet() -> Pixels {
    image_wh_smooth(512, 512, |u, v| {
        let deep = [0.25, 0.018, 0.04];
        let red = [0.47, 0.05, 0.07];
        let gold = [0.74, 0.54, 0.2];
        let pale = [0.9, 0.74, 0.4];
        let pile = fbm(u * 96.0, v * 96.0, 96, 3, 3);
        let cloud = fbm(u * 6.0, v * 6.0, 6, 9, 3);
        let mut c = mix(deep, red, 0.3 + 0.5 * pile + 0.3 * cloud);
        // The trellis: two families of diagonal lines.
        let a = ((u + v) * 2.0).fract();
        let b = ((u - v) * 2.0).rem_euclid(1.0);
        let (da, db) = ((a - 0.5).abs(), (b - 0.5).abs());
        let near = da.min(db);
        if near < 0.034 {
            c = mix(c, deep, 0.7);
        }
        if (0.016..0.028).contains(&near) || near < 0.006 {
            c = mix(gold, pale, pile);
        }
        // A rosette where they cross.
        let cross = da + db;
        if cross < 0.11 {
            c = if cross < 0.035 {
                pale
            } else if cross < 0.085 {
                deep
            } else {
                gold
            };
        }
        // A quatrefoil in the middle of each diamond, in a dotted ring.
        let sa = if a > 0.5 { a - 1.0 } else { a };
        let sb = if b > 0.5 { b - 1.0 } else { b };
        let (r, th) = (sa.hypot(sb), sb.atan2(sa));
        let petal = 0.07 + 0.11 * (2.0 * th).cos().powi(2);
        if r < petal {
            c = if r < 0.03 {
                deep
            } else if r > petal - 0.022 {
                mix(gold, pale, pile)
            } else {
                mix([0.58, 0.1, 0.08], gold, 0.25 + 0.3 * (r / petal))
            };
        } else if (r - 0.27).abs() < 0.012 && (th * 16.0 / TAU).rem_euclid(1.0) < 0.55 {
            c = gold;
        }
        to8(c)
    })
}

/// The silk on the walls: a green damask, tone on tone: an ogee net with
/// a fleuron in every mesh.
fn silk() -> Pixels {
    image(256, |u, v| {
        let base = [0.05, 0.185, 0.115];
        let lite = [0.115, 0.32, 0.195];
        let (cu, cv) = (u * 2.0, v * 2.0);
        let row = cv.floor();
        let x = (cu + 0.5 * row).fract() - 0.5;
        let y = cv.fract() - 0.5;
        // The net: each mesh is as wide as the tile in its middle and
        // closes to a point above and below.
        let half = 0.25 + 0.25 * (TAU * y).cos();
        let d = (x.abs() - half).abs();
        let net = d < 0.02 || (0.034..0.044).contains(&d);
        // The fleuron: three petals over a knot, two leaves and a bud under.
        let oval = |cx: f32, cy: f32, rx: f32, ry: f32, lean: f32| {
            let (dx, dy) = (x.abs() - cx, y - cy);
            let (s, c) = lean.sin_cos();
            ((dx * c + dy * s) / rx).hypot((dy * c - dx * s) / ry) < 1.0
        };
        let flower = oval(0.0, -0.13, 0.04, 0.13, 0.0)
            || oval(0.085, -0.08, 0.032, 0.1, -0.7)
            || oval(0.0, 0.02, 0.05, 0.035, 0.0)
            || oval(0.07, 0.1, 0.028, 0.08, 0.8)
            || oval(0.0, 0.17, 0.026, 0.07, 0.0);
        let vein = oval(0.0, -0.13, 0.012, 0.09, 0.0) || oval(0.0, 0.02, 0.02, 0.014, 0.0);
        let on = (net || (flower && !vein)) as u8 as f32;
        // The weave: fine ribs and a slow moiré.
        let rib = 0.5 + 0.5 * (v * 128.0 * TAU).sin();
        let moire = fbm(u * 4.0, v * 12.0, 4, 21, 3);
        let c = mix(base, lite, on * 0.7 + rib * 0.1 + moire * 0.25);
        to8(c)
    })
}

/// What a mirror on the wall shows: the room across, out of focus, behind
/// the sheen of the glass (`v` 0 is the top of the arch).
fn mirror() -> Pixels {
    image_wh(256, 512, |u, v| {
        // Metres across and down the glass.
        let (x, y) = (u - 0.5, v * 1.33);
        let gold = [0.66, 0.5, 0.2];
        let grain = fbm(u * 8.0, v * 16.0, 16, 7, 3);
        // The cove and the frieze, the silk, the dado, the carpet.
        let mut c = mix([0.5, 0.45, 0.35], [0.66, 0.6, 0.47], smooth(0.0, 0.2, y));
        let silk = mix([0.04, 0.15, 0.095], [0.08, 0.25, 0.155], grain);
        c = mix(c, gold, smooth(0.19, 0.2, y));
        c = mix(c, silk, smooth(0.215, 0.23, y));
        for px in [-0.29f32, 0.29] {
            let d = ((x - px).abs() - 0.19).max((y - 0.53).abs() - 0.23);
            c = mix(c, gold, 1.0 - smooth(0.004, 0.012, d.abs()));
        }
        let post = (1.0 - smooth(0.025, 0.035, x.abs())) * smooth(0.215, 0.23, y);
        c = mix(c, [0.58, 0.53, 0.43], post);
        c = mix(c, [0.2, 0.07, 0.05], smooth(0.84, 0.855, y));
        c = mix(c, gold, (1.0 - smooth(0.004, 0.01, (y - 0.85).abs())) * 0.8);
        if y > 1.0 {
            let (a, b) =
                ((x * 5.0 + (y - 1.0) * 13.0).fract(), (x * 5.0 - (y - 1.0) * 13.0).fract());
            let line = (a.abs() - 0.5).abs().min((b.abs() - 0.5).abs());
            let red = mix([0.26, 0.03, 0.045], [0.4, 0.05, 0.065], grain);
            c = mix(
                mix(red, [0.6, 0.42, 0.16], 1.0 - smooth(0.02, 0.07, line)),
                c,
                1.0 - smooth(1.0, 1.02, y),
            );
        }
        // The pool table under its three green shades.
        let body = (1.0 - smooth(0.17, 0.19, (x + 0.02).abs()))
            * smooth(0.925, 0.935, y)
            * (1.0 - smooth(1.0, 1.02, y));
        c = mix(c, [0.12, 0.05, 0.03], body);
        let cloth = (1.0 - smooth(0.18, 0.2, (x + 0.02).abs()))
            * (1.0 - smooth(0.008, 0.016, (y - 0.925).abs()));
        c = mix(c, [0.1, 0.5, 0.26], cloth);
        let mut lights = 0.0;
        for k in -1..=1 {
            let sx = x + 0.02 - 0.1 * k as f32;
            let t = (y - 0.7) / 0.05;
            if (0.0..1.0).contains(&t) && sx.abs() < 0.012 + 0.03 * t {
                c = [0.03, 0.26, 0.15];
            }
            let d = sx.hypot(y - 0.765);
            lights += 0.9 * (-d * d / 0.0006).exp();
            let fall = sx.hypot((y - 0.84) * 0.5);
            lights += 0.25 * (-fall * fall / 0.0016).exp();
        }
        if (y - 0.67).abs() < 0.004 && (x + 0.02).abs() < 0.15 {
            c = gold;
        }
        // A chandelier: a gilt stem, a cloud of points of light.
        if x.abs() < 0.004 && (0.2..0.3).contains(&y) {
            c = gold;
        }
        for k in 0..30 {
            let a = k as f32 * 2.4;
            let rr = 0.03 + 0.12 * hash(k, 3, 77);
            let d = (x - rr * a.cos()).hypot(y - 0.36 - 0.5 * rr * a.sin());
            lights += 0.8 * (-d * d / 0.00007).exp();
        }
        let halo = x.hypot(y - 0.36);
        c = mix(c, [1.0, 0.8, 0.5], 0.35 * (-halo * halo / 0.02).exp());
        c = mix(c, [1.0, 0.92, 0.7], lights.min(1.0));
        // The glass: a cool cast, two bands of sheen, darker at the frame.
        c = mix(c, [0.55, 0.64, 0.66], 0.1);
        let s = u * 0.8 + v * 0.9;
        let sheen = (1.0 - smooth(0.0, 0.07, (s - 0.55).abs()))
            + 0.6 * (1.0 - smooth(0.0, 0.03, (s - 0.72).abs()));
        c = mix(c, [0.9, 0.95, 1.0], 0.1 * sheen);
        let edge = (u - 0.5).abs().max((v - 0.5).abs()) * 2.0;
        c = mix(c, [0.02, 0.03, 0.03], 0.35 * smooth(0.8, 1.0, edge));
        to8(c)
    })
}

/// A symbol of the reel machines (`x`, `y` in -1..1, `y` down): a star, a
/// bell, a diamond or a bar. `None` outside it.
fn symbol(kind: u32, x: f32, y: f32) -> Option<[f32; 3]> {
    let gold = [0.95, 0.72, 0.16];
    match kind % 4 {
        0 => {
            let (r, a) = (x.hypot(y), x.atan2(-y));
            let edge = 0.42 + 0.36 * (2.5 * a).cos().abs().powf(3.0);
            (r < edge).then(|| mix(gold, [1.0, 0.92, 0.5], 1.0 - r / edge))
        }
        1 => {
            let half = if y < 0.42 {
                0.2 + 0.5 * smooth(-0.85, 0.42, y).powf(1.5)
            } else if y < 0.58 {
                0.84
            } else {
                0.0
            };
            let body = y > -0.85 && x.abs() < half;
            let clapper = x.hypot(y - 0.72) < 0.17;
            (body || clapper).then(|| mix([1.0, 0.86, 0.3], [0.8, 0.52, 0.1], x.abs() / 0.8))
        }
        2 => {
            let d = x.abs() * 1.25 + y.abs();
            (d < 0.86).then(|| {
                let facet = if y < -0.2 { 1.0 } else { 0.55 + 0.25 * (x * 6.0).sin().abs() };
                mix([0.5, 0.05, 0.1], [1.0, 0.3, 0.36], facet)
            })
        }
        _ => {
            let bar = x.abs() < 0.82 && y.abs() < 0.3;
            let rim = x.abs() > 0.72 || y.abs() > 0.2;
            bar.then_some(if rim { [0.9, 0.7, 0.2] } else { [0.1, 0.16, 0.45] })
        }
    }
}

/// The glowing front of a reel machine (`x`, `y` in 0..1): the sign at the
/// top, the window on the three reels, the painted glass below.
fn reel_front(x: f32, y: f32, kind: u32) -> [f32; 3] {
    let (ground, deep) = if kind == 0 {
        ([0.1, 0.16, 0.55], [0.03, 0.05, 0.22])
    } else {
        ([0.6, 0.07, 0.1], [0.22, 0.02, 0.05])
    };
    let gold = [1.0, 0.8, 0.3];
    if y < 0.24 {
        // The sign: rays from below behind a great star, bulbs round it.
        let (lx, ly) = ((x - 0.5) * 2.0, (y / 0.24) * 2.0 - 1.0);
        let a = lx.atan2(1.25 - ly);
        let ray = (a * 9.0).cos() > 0.0;
        let mut c = if ray { mix(ground, gold, 0.75) } else { ground };
        if let Some(s) = symbol(0, lx * 1.25, ly * 1.2 + 0.05) {
            c = mix(s, [1.0, 1.0, 0.85], 0.35);
        }
        let edge = lx.abs().max(ly.abs());
        if edge > 0.86 {
            let t = if lx.abs() > ly.abs() { ly } else { lx };
            let bulb = ((t * 7.0).fract().abs() - 0.5).abs() < 0.28;
            c = if bulb { [1.0, 0.95, 0.7] } else { deep };
        }
        c
    } else if y < 0.3 || (0.58..0.64).contains(&y) {
        mix([0.5, 0.36, 0.12], [0.95, 0.76, 0.34], (x * 40.0).sin().abs())
    } else if y < 0.58 {
        // Three reels behind the window.
        let col = (x * 3.0).floor();
        let lx = (x * 3.0).fract() * 2.0 - 1.0;
        if lx.abs() > 0.88 {
            return [0.2, 0.14, 0.06];
        }
        let t = (y - 0.3) / 0.28;
        let turn = t * 1.7 + 0.15 + col * 0.37 + kind as f32 * 0.5;
        let which = hash(col as i32, turn.floor() as i32, 31 + kind);
        let ly = turn.fract() * 2.0 - 1.0;
        // The reel curves away at the top and the bottom of the window.
        let round = 1.0 - 0.75 * (t * 2.0 - 1.0).abs().powi(3);
        let mut c = [0.98 * round, 0.95 * round, 0.84 * round];
        if let Some(s) = symbol((which * 4.0) as u32 + col as u32, lx * 1.15, ly * 1.15) {
            c = [s[0] * round, s[1] * round, s[2] * round];
        }
        if (t - 0.5).abs() < 0.012 {
            c = mix(c, [1.0, 0.15, 0.1], 0.8);
        }
        c
    } else {
        // The painted glass: a trellis of gold on colour, a jewel in it.
        let (lx, ly) = ((x - 0.5) * 2.0, ((y - 0.64) / 0.36) * 2.0 - 1.0);
        let a = ((lx + ly * 1.4) * 2.5).fract().abs();
        let b = ((lx - ly * 1.4) * 2.5).fract().abs();
        let lattice = (a - 0.5).abs() < 0.05 || (b - 0.5).abs() < 0.05;
        let glow = 1.0 - 0.6 * lx.hypot(ly * 0.8);
        let mut c = mix(deep, ground, glow.max(0.0));
        if lattice {
            c = mix(c, gold, 0.6);
        }
        let d = lx.abs() + ly.abs() * 0.8;
        if d < 0.62 {
            c = deep;
            if let Some(s) = symbol(1 + kind, lx * 1.9, ly * 1.5) {
                c = s;
            }
        } else if d < 0.7 {
            c = gold;
        }
        if lx.abs().max(ly.abs()) > 0.93 {
            c = mix([0.5, 0.36, 0.12], gold, 0.5);
        }
        c
    }
}

/// The roulette wheel seen from above (`x`, `y` in 0..1): pockets as red and
/// black wedges, one green, round a mahogany cone inlaid with brass.
fn wheel_face(x: f32, y: f32) -> [f32; 3] {
    let (dx, dy) = (x - 0.5, y - 0.5);
    let r = dx.hypot(dy) * 2.0;
    let turn = (dy.atan2(dx) / TAU).rem_euclid(1.0);
    let t = turn * 37.0;
    let (k, f) = (t.floor() as i32, t.fract());
    let brass = mix([0.55, 0.4, 0.14], [0.95, 0.78, 0.36], 0.5 + 0.5 * (turn * TAU * 3.0).sin());
    let wedge = if k == 0 {
        [0.05, 0.5, 0.22]
    } else if k % 2 == 0 {
        [0.05, 0.05, 0.06]
    } else {
        [0.72, 0.06, 0.07]
    };
    let sep = !(0.07..=0.93).contains(&f);
    if r > 0.96 || (0.63..0.66).contains(&r) || (0.42..0.45).contains(&r) {
        brass
    } else if r > 0.66 {
        // The ring of numbers: a pale mark stands for each.
        let mark = ((f - 0.5) * 0.12).hypot(r - 0.82) < 0.03;
        if sep {
            mix(wedge, brass, 0.6)
        } else if mark {
            [0.92, 0.88, 0.76]
        } else {
            wedge
        }
    } else if r > 0.45 {
        if sep { brass } else { mix(wedge, [0.0, 0.0, 0.0], 0.35) }
    } else {
        let grain = fbm(x * 40.0, y * 8.0, 64, 5, 3);
        let wood = mix([0.3, 0.1, 0.05], [0.52, 0.22, 0.1], grain);
        let ray = ((turn * 8.0).fract() - 0.5).abs() < 0.035 && r > 0.1;
        if ray || (0.2..0.22).contains(&r) { brass } else { wood }
    }
}

/// The roulette layout (`x` along the cloth, `y` across, 0..1): a grid of
/// red and black boxes with a mark in each, a green one at the head, and
/// the outside bets along the players' side.
fn layout_cloth(x: f32, y: f32) -> [f32; 3] {
    let green = [0.05, 0.33, 0.19];
    let gold = [0.88, 0.74, 0.36];
    let line = 0.012;
    let mut c = green;
    if (0.09..0.85).contains(&x) && (0.07..0.67).contains(&y) {
        let (cx, cy) = ((x - 0.09) / 0.76 * 12.0, (y - 0.07) / 0.6 * 3.0);
        let (col, row) = (cx.floor() as i32, cy.floor() as i32);
        let (fx, fy) = (cx.fract(), cy.fract());
        let red = hash(col, row, 5) < 0.5;
        c = if red { [0.68, 0.07, 0.07] } else { [0.06, 0.06, 0.07] };
        if ((fx - 0.5) * 0.7).hypot(fy - 0.5) < 0.2 {
            c = mix(c, [0.95, 0.9, 0.78], 0.85);
        }
        if fx < 0.07 || fx > 0.93 || fy < 0.05 || fy > 0.95 {
            c = gold;
        }
    } else if x < 0.09 && (0.07..0.67).contains(&y) {
        // The green box at the head, with a rounded end.
        let d = ((x - 0.09) / 0.07).hypot((y - 0.37) / 0.3);
        if d < 1.0 {
            c = if d > 0.88 { gold } else { [0.07, 0.48, 0.25] };
            if ((x - 0.05) / 0.5).hypot(y - 0.37) < 0.07 {
                c = [0.95, 0.9, 0.78];
            }
        }
    } else if (0.85..0.93).contains(&x) && (0.07..0.67).contains(&y) {
        let fy = ((y - 0.07) / 0.2).fract();
        if x > 0.93 - line || !(0.06..=0.94).contains(&fy) {
            c = gold;
        }
    } else if (0.09..0.85).contains(&x) && (0.67..0.93).contains(&y) {
        // Outside bets: six boxes, a lozenge or a ring in each.
        let cx = (x - 0.09) / 0.76 * 6.0;
        let (k, fx) = (cx.floor() as i32, cx.fract());
        let fy = (y - 0.67) / 0.26;
        let (sx, sy) = ((fx - 0.5) * 2.0, (fy - 0.5) * 2.0);
        let lozenge = sx.abs() * 0.9 + sy.abs() < 0.6;
        let ring = (0.34..0.52).contains(&(sx * 0.8).hypot(sy));
        c = match k {
            2 if lozenge => [0.72, 0.07, 0.07],
            3 if lozenge => [0.05, 0.05, 0.06],
            0 | 1 | 4 | 5 if ring => gold,
            _ => green,
        };
        if !(0.03..=0.97).contains(&fx) || fy > 0.93 {
            c = gold;
        }
    }
    let nap = fbm(x * 90.0, y * 45.0, 128, 11, 2);
    mix(c, [0.0, 0.0, 0.0], 0.12 * nap)
}

/// The bed of the dice table (`x` along it, `y` across, 0..1): invented
/// fields, lines and marks in gold, white and red on green.
fn dice_cloth(x: f32, y: f32) -> [f32; 3] {
    let green = [0.04, 0.36, 0.2];
    let gold = [0.9, 0.76, 0.36];
    let mut c = green;
    // The same at both ends, mirrored.
    let h = if x > 0.5 { 1.0 - x } else { x } * 2.0;
    let frame = |a: f32, b: f32, lo: f32, hi: f32, w: f32| {
        let inside = (a..b).contains(&h) && (lo..hi).contains(&y);
        let inner = (a + w..b - w).contains(&h) && (lo + w * 1.6..hi - w * 1.6).contains(&y);
        inside && !inner
    };
    // An L of two lines round the end, a broad field, a row of rings.
    let dx = (0.3 - h).max(0.0);
    let dy = (y - 0.5).abs();
    let l = dx.hypot((dy - 0.12).max(0.0) * 0.6);
    if (0.2..0.215).contains(&l) || (0.25..0.265).contains(&l) {
        c = gold;
    }
    if frame(0.36, 0.96, 0.08, 0.36, 0.012) {
        c = gold;
    } else if (0.36..0.96).contains(&h) && (0.08..0.36).contains(&y) {
        let k = ((h - 0.36) / 0.6 * 5.0).fract();
        let ring = ((k - 0.5) * 0.9).hypot((y - 0.22) / 0.28 * 0.9);
        if (0.26..0.34).contains(&ring) {
            c = [0.95, 0.92, 0.82];
        }
    }
    if frame(0.36, 0.96, 0.44, 0.92, 0.012) {
        c = gold;
    } else if (0.37..0.95).contains(&h) && (0.46..0.9).contains(&y) {
        // Boxes with the faces of dice.
        let (cx, cy) = ((h - 0.37) / 0.58 * 4.0, (y - 0.46) / 0.44 * 2.0);
        let (fx, fy) = (cx.fract() - 0.5, cy.fract() - 0.5);
        let n = (cx.floor() as i32 + 2 * cy.floor() as i32) % 6;
        if fx.abs() < 0.3 && fy.abs() < 0.34 {
            c = [0.66, 0.07, 0.07];
            let pip = |px: f32, py: f32| ((fx - px) * 1.0).hypot(fy - py) < 0.05;
            let on = match n {
                0 => pip(0.0, 0.0),
                1 => pip(-0.15, -0.18) || pip(0.15, 0.18),
                2 => pip(-0.15, -0.18) || pip(0.0, 0.0) || pip(0.15, 0.18),
                3 => pip(-0.15, -0.18) || pip(0.15, 0.18) || pip(-0.15, 0.18) || pip(0.15, -0.18),
                4 => {
                    pip(-0.15, -0.18)
                        || pip(0.15, 0.18)
                        || pip(-0.15, 0.18)
                        || pip(0.15, -0.18)
                        || pip(0.0, 0.0)
                }
                _ => pip(-0.15, -0.2) || pip(0.15, 0.2) || pip(-0.15, 0.2) || pip(0.15, -0.2),
            };
            if on {
                c = [0.96, 0.94, 0.88];
            }
        }
    }
    let nap = fbm(x * 90.0, y * 45.0, 128, 13, 2);
    mix(c, [0.0, 0.0, 0.0], 0.12 * nap)
}

/// A playing card (`x`, `y` in 0..1), with invented pips: `k` 0..2 faces,
/// 3 the back.
fn card_face(x: f32, y: f32, k: u32) -> [f32; 3] {
    let (sx, sy) = ((x - 0.5) * 2.0, (y - 0.5) * 2.0);
    let edge = sx.abs().max(sy.abs());
    if edge > 0.94 {
        return [0.62, 0.6, 0.55];
    }
    let paper = [0.97, 0.96, 0.92];
    let red = [0.8, 0.08, 0.1];
    let ink = [0.08, 0.08, 0.1];
    let lozenge = |cx: f32, cy: f32, s: f32| (sx - cx).abs() * 1.2 + (sy - cy).abs() < s;
    let dot = |cx: f32, cy: f32, s: f32| (sx - cx).hypot(sy - cy) < s;
    match k {
        0 => {
            if lozenge(0.0, -0.5, 0.2) || lozenge(0.0, 0.0, 0.2) || lozenge(0.0, 0.5, 0.2) {
                red
            } else {
                paper
            }
        }
        1 => {
            let on = dot(-0.4, -0.5, 0.15)
                || dot(0.4, -0.5, 0.15)
                || dot(0.0, 0.0, 0.15)
                || dot(-0.4, 0.5, 0.15)
                || dot(0.4, 0.5, 0.15);
            if on { ink } else { paper }
        }
        2 => {
            // A court card: a framed panel of colour round one great pip.
            if edge > 0.7 {
                paper
            } else if edge > 0.62 {
                [0.85, 0.66, 0.2]
            } else if lozenge(0.0, 0.0, 0.42) {
                [0.9, 0.74, 0.3]
            } else if ((sx + sy) * 4.0).fract().abs() < 0.5 {
                red
            } else {
                [0.1, 0.16, 0.5]
            }
        }
        _ => {
            if edge > 0.8 {
                paper
            } else {
                let a = ((sx + sy) * 3.0).fract().abs();
                let b = ((sx - sy) * 3.0).fract().abs();
                if (a - 0.5).abs() < 0.08 || (b - 0.5).abs() < 0.08 {
                    [0.9, 0.74, 0.34]
                } else {
                    [0.55, 0.06, 0.1]
                }
            }
        }
    }
}

/// Where each picture lies in the atlas (see [`atlas`]): left, top, right,
/// bottom, in texture coordinates.
type Patch = (f32, f32, f32, f32);
const WHEEL: Patch = (0.0, 0.0, 0.5, 0.5);
const LAYOUT: Patch = (0.5, 0.0, 1.0, 0.25);
const DICE: Patch = (0.5, 0.25, 1.0, 0.5);
const REELS: [Patch; 2] = [(0.0, 0.5, 0.25, 1.0), (0.25, 0.5, 0.5, 1.0)];
const CARDS: Patch = (0.5, 0.5, 1.0, 0.625);

/// A part of a patch (`a`, `b`: its corners in 0..1 within the patch).
fn part(p: Patch, a: Vec2, b: Vec2) -> Patch {
    let (w, h) = (p.2 - p.0, p.3 - p.1);
    (p.0 + w * a.x, p.1 + h * a.y, p.0 + w * b.x, p.1 + h * b.y)
}

/// The pictures of the gaming tables and machines, on one texture.
fn atlas() -> Pixels {
    let inside = |p: Patch, u: f32, v: f32| {
        ((p.0..p.2).contains(&u) && (p.1..p.3).contains(&v))
            .then_some(((u - p.0) / (p.2 - p.0), (v - p.1) / (p.3 - p.1)))
    };
    image_wh_smooth(512, 512, move |u, v| {
        let c = if let Some((x, y)) = inside(WHEEL, u, v) {
            wheel_face(x, y)
        } else if let Some((x, y)) = inside(LAYOUT, u, v) {
            layout_cloth(x, y)
        } else if let Some((x, y)) = inside(DICE, u, v) {
            dice_cloth(x, y)
        } else if let Some((x, y)) = inside(REELS[0], u, v) {
            reel_front(x, y, 0)
        } else if let Some((x, y)) = inside(REELS[1], u, v) {
            reel_front(x, y, 1)
        } else if let Some((x, y)) = inside(CARDS, u, v) {
            let k = (x * 4.0).floor();
            card_face(x * 4.0 - k, y, k as u32)
        } else {
            [0.5, 0.5, 0.5]
        };
        to8(c)
    })
}

/// The ceiling, once over the whole room: ivory plaster with gilded stucco,
/// a rosette over each chandelier and, in the middle, an oval of painted sky.
fn ceiling_paint() -> Pixels {
    image_wh_smooth(512, 512, |u, v| {
        let (x, z) = ((u - 0.5) * 2.0 * HX, (v - 0.5) * 2.0 * HZ);
        let plaster = fbm(u * 40.0, v * 40.0, 64, 41, 3);
        let ivory = mix([0.8, 0.74, 0.6], [0.92, 0.87, 0.74], plaster);
        let gold = mix([0.6, 0.42, 0.14], [0.95, 0.76, 0.34], plaster);
        let shade = [0.5, 0.36, 0.16];
        let mut c = ivory;
        // The frames of the three compartments.
        let (ex, ez) = (HX - x.abs(), HZ - z.abs());
        let edge = ex.min(ez);
        if (0.62..0.7).contains(&edge) || (0.78..0.8).contains(&edge) {
            c = gold;
        }
        if edge > 0.7 && ((x.abs() - 2.9).abs() < 0.04 || (x.abs() - 2.78).abs() < 0.012) {
            c = gold;
        }
        // The oval of sky in its gilded frame, in a wreath.
        let e = (x / 2.5).hypot(z / 1.6);
        let turn = z.atan2(x);
        if e < 1.0 {
            let sky = mix([0.36, 0.56, 0.82], [0.98, 0.8, 0.62], smooth(-1.7, 1.5, z + x * 0.2));
            let cloud = fbm(u * 14.0 + 3.0, v * 22.0, 64, 53, 4);
            let puff = smooth(0.5, 0.72, cloud);
            let lit = mix([1.0, 0.96, 0.9], [1.0, 0.82, 0.7], smooth(0.6, 0.9, cloud));
            c = mix(sky, lit, puff * 0.9);
            c = mix(c, [0.2, 0.2, 0.3], 0.35 * smooth(0.82, 1.0, e));
        } else if e < 1.09 {
            let bead = ((turn * 40.0 / TAU).rem_euclid(1.0) - 0.5).abs() < 0.3;
            c = if !(1.015..=1.075).contains(&e) {
                shade
            } else if bead {
                gold
            } else {
                mix(gold, shade, 0.4)
            };
        } else if (1.16..1.25).contains(&e) && edge > 0.8 && x.abs() < 2.75 {
            let leaf = (turn * 28.0 / TAU).rem_euclid(1.0);
            if (leaf - 0.5).abs() < 0.36 * (1.0 - ((e - 1.205) / 0.045).abs()) {
                c = gold;
            }
        }
        // A rosette over each chandelier.
        let (rx, rz) = (x.abs() - 4.05, z);
        let (r, a) = (rx.hypot(rz), rz.atan2(rx));
        if r < 0.62 && x.abs() > 2.94 {
            let petal = 0.2 + 0.3 * (4.0 * a).cos().powi(2);
            c = if r < 0.1 {
                shade
            } else if r < petal {
                mix(gold, shade, 0.5 * (r / petal))
            } else if (0.56..0.6).contains(&r) {
                gold
            } else {
                mix(ivory, [0.7, 0.2, 0.2], 0.25)
            };
        }
        // Scrolls in the corners of the end compartments.
        if x.abs() > 2.94 && edge > 0.8 {
            let (cx, cz) = (x.abs() - 4.05, z.abs() - 2.1);
            let (r, a) = (cx.hypot(cz), cz.atan2(cx));
            let spiral = ((r * 4.5 - a / TAU).fract() - 0.5).abs() < 0.14;
            if r < 0.55 && r > 0.06 && spiral {
                c = gold;
            }
        }
        to8(c)
    })
}

// --- Shapes --------------------------------------------------------------------

/// A colour `k` times as bright.
fn tone(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A ball of radii `r` (an ellipsoid).
fn ball(mb: &mut MeshBuilder, c: Vec3, r: Vec3, segs: u32, color: Color) {
    let rings = (segs / 2).max(2);
    let first = mb.len() as u16;
    for j in 0..=rings {
        let a = j as f32 / rings as f32 * PI;
        for k in 0..=segs {
            let b = k as f32 / segs as f32 * TAU;
            let d = vec3(a.sin() * b.cos(), a.cos(), a.sin() * b.sin());
            mb.push(c + d * r, Vec2::ZERO, (d / r).normalize_or_zero(), color);
        }
    }
    let row = segs as u16 + 1;
    for j in 0..rings as u16 {
        for k in 0..segs as u16 {
            let i = first + j * row + k;
            mb.indices.extend_from_slice(&[i, i + row, i + row + 1, i, i + row + 1, i + 1]);
        }
    }
}

/// A rod through `pts` (round the loop if `closed`), `sides` round, its
/// rings shared from one length to the next so it costs few vertices.
fn sweep(mb: &mut MeshBuilder, pts: &[Vec3], r: f32, sides: u32, color: Color, closed: bool) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let first = mb.len() as u16;
    let mut u = Vec3::ZERO;
    for (k, &at) in pts.iter().enumerate() {
        let (prev, next) = if closed {
            (pts[(k + n - 1) % n], pts[(k + 1) % n])
        } else {
            (pts[k.saturating_sub(1)], pts[(k + 1).min(n - 1)])
        };
        let axis = (next - prev).normalize_or_zero();
        // Carried along from ring to ring, so the rod does not twist.
        if k == 0 {
            let side = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
            u = axis.cross(side).normalize_or_zero();
        } else {
            u = (u - axis * u.dot(axis)).normalize_or_zero();
        }
        let v = axis.cross(u);
        for j in 0..=sides {
            let a = j as f32 / sides as f32 * TAU;
            let d = u * a.cos() + v * a.sin();
            mb.push(at + d * r, Vec2::ZERO, d, color);
        }
    }
    let row = sides as u16 + 1;
    let rings = if closed { n } else { n - 1 } as u16;
    for k in 0..rings {
        let (a, b) = (first + k * row, first + ((k + 1) % n as u16) * row);
        for j in 0..sides as u16 {
            mb.indices.extend_from_slice(&[a + j, a + j + 1, b + j + 1, a + j, b + j + 1, b + j]);
        }
    }
}

/// A rod from `a` to `c`.
fn tube(mb: &mut MeshBuilder, a: Vec3, c: Vec3, r: f32, sides: u32, color: Color) {
    sweep(mb, &[a, c], r, sides, color, false);
}

/// A rod through `pts`.
fn path(mb: &mut MeshBuilder, pts: &[Vec3], r: f32, sides: u32, color: Color) {
    sweep(mb, pts, r, sides, color, false);
}

/// A ring of rod round `c`, facing `n`.
fn ring(mb: &mut MeshBuilder, c: Vec3, n: Vec3, radius: f32, r: f32, segs: u32, color: Color) {
    let side = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = side.cross(n).normalize_or_zero();
    let v = n.cross(u);
    let pts: Vec<Vec3> = (0..segs)
        .map(|k| {
            let a = k as f32 / segs as f32 * TAU;
            c + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    sweep(mb, &pts, r, 6, color, true);
}

/// Moves the texture coordinates of the vertices from `first` on (0..1
/// each way) into a patch of the atlas.
fn into_patch(mb: &mut MeshBuilder, first: usize, p: Patch) {
    for v in &mut mb.vertices[first..] {
        v.uv = vec2(p.0 + (p.2 - p.0) * v.uv.x, p.1 + (p.3 - p.1) * v.uv.y);
    }
}

/// A place and a heading in the room: `x` to its right, `z` out of its
/// front, as a piece of furniture is drawn on paper.
#[derive(Clone, Copy)]
struct Frame {
    o: Vec3,
    yaw: f32,
}

impl Frame {
    /// Against wall `w`, `along` metres along it and `out` from it, facing
    /// the room.
    fn on(w: &Wall, along: f32, out: f32) -> Frame {
        Frame { o: w.start + w.along * along + w.inward * out, yaw: w.inward.x.atan2(w.inward.z) }
    }

    fn p(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.o + Quat::from_rotation_y(self.yaw) * vec3(x, y, z)
    }

    fn dir(&self, x: f32, y: f32, z: f32) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * vec3(x, y, z)
    }

    /// A box of `size` centred on `c`.
    fn solid(&self, mb: &mut MeshBuilder, c: Vec3, size: Vec3, color: Color) {
        mb.cuboid(self.p(c.x, c.y, c.z), size, self.yaw, color, 1.0);
    }

    /// An upright picture facing the front, from (`x0`, `y0`) to (`x1`,
    /// `y1`) at depth `z`.
    fn panel(&self, mb: &mut MeshBuilder, a: Vec2, b: Vec2, z: f32, uv: Patch, color: Color) {
        mb.quad(
            [self.p(a.x, a.y, z), self.p(b.x, a.y, z), self.p(b.x, b.y, z), self.p(a.x, b.y, z)],
            [vec2(uv.0, uv.3), vec2(uv.2, uv.3), vec2(uv.2, uv.1), vec2(uv.0, uv.1)],
            color,
        );
    }

    /// A picture lying flat at height `y`, from (`x0`, `z0`) to (`x1`,
    /// `z1`): the patch's width runs along `x`.
    fn flat(&self, mb: &mut MeshBuilder, a: Vec2, b: Vec2, y: f32, uv: Patch, color: Color) {
        mb.quad(
            [self.p(a.x, y, b.y), self.p(b.x, y, b.y), self.p(b.x, y, a.y), self.p(a.x, y, a.y)],
            [vec2(uv.0, uv.3), vec2(uv.2, uv.3), vec2(uv.2, uv.1), vec2(uv.0, uv.1)],
            color,
        );
    }
}

/// The meshes the room is made of, by material.
#[derive(Default)]
struct Parts {
    wood: MeshBuilder,
    gilt: MeshBuilder,
    plain: MeshBuilder,
    leather: MeshBuilder,
    cloth: MeshBuilder,
    art: MeshBuilder,
    lights: MeshBuilder,
    signs: MeshBuilder,
    glass: MeshBuilder,
    mirrors: MeshBuilder,
    leaves: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
    /// Round things' segments, and whether the small things are made.
    segs: u32,
    medium: bool,
    detailed: bool,
}

/// A stack of `n` chips standing at `at`, striped down its side.
fn chips(mb: &mut MeshBuilder, at: Vec3, n: u32, color: Color) {
    let (r, t) = (0.02, 0.0068);
    let bands = n.div_ceil(2).clamp(1, 3);
    let h = n as f32 * t;
    let profile: Vec<(f32, f32)> = (0..=bands).map(|k| (h * k as f32 / bands as f32, r)).collect();
    let first = mb.len();
    mb.lathe(at, &profile, 5, color);
    // The lathe makes its rings in order up each of its six sides.
    let dark = tone(color, 0.45);
    let side = 6 * (bands as usize + 1);
    for (k, v) in mb.vertices[first..first + side].iter_mut().enumerate() {
        if (k % (bands as usize + 1)) % 2 == 1 {
            v.color = [(dark.r * 255.0) as u8, (dark.g * 255.0) as u8, (dark.b * 255.0) as u8, 255];
        }
    }
    mb.disc(at + Vec3::Y * (h + 0.0006), r * 0.6, 5, rgb(240, 232, 210));
}

/// The colours of the chips.
const CHIP: [Color; 5] = [
    Color::new(0.8, 0.1, 0.1, 1.0),
    Color::new(0.1, 0.22, 0.62, 1.0),
    Color::new(0.08, 0.45, 0.2, 1.0),
    Color::new(0.1, 0.1, 0.12, 1.0),
    Color::new(0.9, 0.72, 0.2, 1.0),
];

/// A turned leg standing at `at`, `h` high.
fn leg(mb: &mut MeshBuilder, at: Vec3, h: f32, r: f32, segs: u32, color: Color) {
    mb.lathe(
        at,
        &[
            (0.0, r * 0.6),
            (0.04, r * 0.8),
            (0.07, r * 0.5),
            (h * 0.6, r),
            (h * 0.74, r * 1.1),
            (h * 0.8, r * 0.7),
            (h * 0.86, r * 1.15),
            (h, r * 1.15),
        ],
        segs,
        color,
    );
}

/// A high stool: a buttoned velvet seat on a brass column with a foot ring.
fn stool(p: &mut Parts, at: Vec3, seat: f32) {
    let segs = p.segs.min(10);
    p.gilt.lathe(
        at,
        &[
            (0.0, 0.2),
            (0.015, 0.2),
            (0.03, 0.05),
            (0.06, 0.028),
            (seat - 0.1, 0.024),
            (seat - 0.07, 0.07),
            (seat - 0.06, 0.15),
        ],
        segs,
        GOLD,
    );
    if p.medium {
        ring(&mut p.gilt, at + Vec3::Y * seat * 0.38, Vec3::Y, 0.15, 0.009, segs, GOLD);
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let y = at + Vec3::Y * seat * 0.38;
            tube(&mut p.gilt, y + d * 0.02, y + d * 0.15, 0.006, 4, GOLD);
        }
    }
    p.leather.lathe(
        at + Vec3::Y * (seat - 0.06),
        &[(0.0, 0.16), (0.02, 0.185), (0.05, 0.185), (0.075, 0.15), (0.085, 0.0)],
        segs,
        VELVET,
    );
}

/// A wall sconce at `at` on wall `w`: two candles on gilt arms.
fn sconce(p: &mut Parts, w: &Wall, at: Vec3) {
    let side = w.along;
    let (round, sides) = if p.detailed { (6, 5) } else { (5, 4) };
    disc_facing(&mut p.gilt, at + w.inward * 0.012, w.inward, 0.075, round + 4, GOLD);
    ball(&mut p.gilt, at + w.inward * 0.03, vec3(0.03, 0.03, 0.03), round, GOLD);
    if p.detailed {
        let drop = at + w.inward * 0.02 - Vec3::Y * 0.13;
        ball(&mut p.gilt, drop, vec3(0.02, 0.05, 0.02), 4, GOLD_DARK);
    }
    for s in [-1.0f32, 1.0] {
        let tip = at + w.inward * 0.15 + side * s * 0.14 + Vec3::Y * 0.05;
        path(
            &mut p.gilt,
            &[
                at + w.inward * 0.02,
                at + w.inward * 0.1 + side * s * 0.04 - Vec3::Y * 0.06,
                at + w.inward * 0.16 + side * s * 0.11 - Vec3::Y * 0.04,
                tip,
            ],
            0.009,
            sides,
            GOLD,
        );
        candle(p, tip, 0.035);
        if p.detailed {
            // A crystal drop under each cup.
            bead(p, tip - Vec3::Y * 0.035, 0.03, false);
        }
    }
    p.halos.push((at + w.inward * 0.15 + Vec3::Y * 0.18, 0.22, Color::new(1.0, 0.76, 0.42, 0.45)));
}

/// A candle with its flame in a gilt cup of radius `r` at `at`.
fn candle(p: &mut Parts, at: Vec3, r: f32) {
    let segs = if p.medium { 6 } else { 4 };
    p.gilt.lathe(at, &[(0.0, 0.012), (0.012, r), (0.02, r * 1.08), (0.022, 0.015)], segs, GOLD);
    p.plain.lathe(at + Vec3::Y * 0.02, &[(0.0, 0.011), (0.09, 0.011)], segs - 1, IVORY);
    let from = p.lights.indices.len();
    ball(&mut p.lights, at + Vec3::Y * 0.135, vec3(0.014, 0.03, 0.014), segs - 1, FLAME);
    p.lights.burns(from, Fire::candle(at + Vec3::Y * 0.11));
}

/// A crystal bead hanging at `at`.
fn bead(p: &mut Parts, at: Vec3, size: f32, lit: bool) {
    let profile = [(-size, 0.0), (-size * 0.1, size * 0.5), (size, 0.0)];
    if lit {
        p.lights.lathe(at, &profile, 3, Color::new(1.0, 0.95, 0.82, 1.0));
    } else {
        p.glass.lathe(at, &profile, 3, CRYSTAL);
    }
}

/// A crystal chandelier whose lowest drop hangs at `at`: two tiers of
/// candles on gilt arms under a tent of beads.
fn chandelier(p: &mut Parts, at: Vec3) {
    let segs = p.segs.min(12);
    let top = HEIGHT - at.y;
    p.gilt.lathe(
        at,
        &[
            (0.03, 0.0),
            (0.05, 0.03),
            (0.09, 0.05),
            (0.13, 0.03),
            (0.16, 0.022),
            (0.19, 0.05),
            (0.23, 0.09),
            (0.29, 0.095),
            (0.33, 0.05),
            (0.39, 0.03),
            (0.52, 0.04),
            (0.57, 0.075),
            (0.62, 0.04),
            (0.68, 0.02),
            (top - 0.1, 0.014),
            (top - 0.05, 0.05),
            (top - 0.02, 0.13),
            (top, 0.15),
        ],
        segs,
        GOLD,
    );
    // The great drop under it.
    ball(&mut p.glass, at, vec3(0.04, 0.055, 0.04), 8, CRYSTAL);
    bead(p, at - Vec3::Y * 0.075, 0.022, true);
    // A glass dish under the body and a hoop of prisms round it.
    p.glass.lathe(
        at + Vec3::Y * 0.1,
        &[(0.0, 0.03), (0.02, 0.12), (0.05, 0.19), (0.07, 0.21)],
        segs,
        CRYSTAL,
    );
    if p.medium {
        let hoop = at + Vec3::Y * 0.2;
        ring(&mut p.gilt, hoop, Vec3::Y, 0.3, 0.008, segs, GOLD);
        let n = if p.detailed { 18 } else { 10 };
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            bead(p, hoop + d * 0.3 - Vec3::Y * 0.05, 0.034, k % 3 == 0);
            if k % 3 == 0 {
                tube(&mut p.gilt, hoop + d * 0.09, hoop + d * 0.3, 0.006, 4, GOLD);
            }
        }
    }
    let tiers: &[(u32, f32, f32, f32)] = if p.medium {
        &[(8, 0.26, 0.62, 0.0), (6, 0.57, 0.4, 0.5)]
    } else {
        &[(6, 0.26, 0.62, 0.0)]
    };
    for &(n, y, reach, turn) in tiers {
        let mut cups = Vec::new();
        for k in 0..n {
            let a = (k as f32 + turn) / n as f32 * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let q = |r: f32, h: f32| at + d * r + Vec3::Y * (y + h);
            let cup = q(reach, 0.06);
            path(
                &mut p.gilt,
                &[
                    q(0.06, 0.0),
                    q(reach * 0.4, -0.09),
                    q(reach * 0.72, -0.1),
                    q(reach * 0.95, -0.04),
                    cup,
                ],
                0.013,
                if p.medium { 5 } else { 4 },
                GOLD,
            );
            candle(p, cup, 0.04);
            bead(p, cup - Vec3::Y * 0.06, 0.036, k % 2 == 0);
            cups.push(cup);
        }
        if !p.detailed {
            continue;
        }
        // Swags of beads from cup to cup, and strings from the crown.
        for k in 0..cups.len() {
            let (a, b) = (cups[k], cups[(k + 1) % cups.len()]);
            for j in 1..4 {
                let t = j as f32 / 4.0;
                let at_bead = a.lerp(b, t) - Vec3::Y * (0.02 + 0.3 * t * (1.0 - t));
                bead(p, at_bead, 0.021, (j + k) % 2 == 0);
            }
            if y > 0.4 {
                continue;
            }
            let crown = at + Vec3::Y * (y + 0.36) + (a - at).with_y(0.0) * 0.12;
            for j in 1..5 {
                let t = j as f32 / 5.0;
                let sag = 0.22 * t * (1.0 - t);
                let at_bead = crown.lerp(a + Vec3::Y * 0.02, t) - Vec3::Y * sag;
                bead(p, at_bead, 0.019, (j + 2 * k) % 3 == 0);
            }
        }
    }
    p.halos.push((at + Vec3::Y * 0.4, 0.75, Color::new(1.0, 0.82, 0.5, 0.4)));
    p.halos.push((at + Vec3::Y * 0.45, 0.3, Color::new(1.0, 0.95, 0.8, 0.5)));
}

/// An arched mirror on wall `w`, centred `along` it: from `foot` up to the
/// spring of its arch, `half` wide each side, in a gilt frame with a crest.
fn arched_mirror(p: &mut Parts, w: &Wall, along: f32, foot: f32, spring: f32, half: f32) {
    let at =
        |a: f32, y: f32, out: f32| w.start + w.along * (along + a) + Vec3::Y * y + w.inward * out;
    let top = spring + half;
    let uv = |a: f32, y: f32| vec2(0.5 + a / (2.0 * half), (top - y) / (top - foot));
    let n = w.inward;
    let segs = p.segs.clamp(12, 16);
    // The glass: a rectangle under a half disc.
    let i = [
        p.mirrors.push(at(-half, foot, 0.02), uv(-half, foot), n, WHITE),
        p.mirrors.push(at(half, foot, 0.02), uv(half, foot), n, WHITE),
        p.mirrors.push(at(half, spring, 0.02), uv(half, spring), n, WHITE),
        p.mirrors.push(at(-half, spring, 0.02), uv(-half, spring), n, WHITE),
    ];
    p.mirrors.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
    let c = p.mirrors.push(at(0.0, spring, 0.02), uv(0.0, spring), n, WHITE);
    let mut arch = vec![at(half, foot, 0.035), at(half, spring, 0.035)];
    let mut prev = None;
    for k in 0..=segs {
        let a = k as f32 / segs as f32 * PI;
        let (x, y) = (half * a.cos(), spring + half * a.sin());
        let cur = p.mirrors.push(at(x, y, 0.02), uv(x, y), n, WHITE);
        if let Some(prev) = prev {
            p.mirrors.indices.extend_from_slice(&[c, prev, cur]);
        }
        prev = Some(cur);
        arch.push(at(x, y, 0.035));
    }
    arch.push(at(-half, foot, 0.035));
    arch.push(at(half, foot, 0.035));
    // The frame: a broad gilt moulding with a bead inside it.
    path(&mut p.gilt, &arch, 0.045, if p.detailed { 6 } else { 5 }, GOLD);
    let inner: Vec<Vec3> = arch
        .iter()
        .map(|q| {
            let rel = *q - at(0.0, (foot + spring) / 2.0, 0.035);
            *q - rel.normalize_or_zero() * 0.05 + n * 0.02
        })
        .collect();
    if p.detailed && half > 0.6 {
        path(&mut p.gilt, &inner, 0.012, 4, GOLD_DARK);
    }
    for sx in [-1.0f32, 1.0] {
        ball(&mut p.gilt, at(sx * half, foot, 0.04), vec3(0.065, 0.065, 0.05), 6, GOLD);
        ball(&mut p.gilt, at(sx * half, spring, 0.05), vec3(0.05, 0.05, 0.04), 6, GOLD);
    }
    // The crest: a shell between two scrolls.
    let crown = at(0.0, top + 0.03, 0.05);
    ball(&mut p.gilt, crown, vec3(0.1, 0.12, 0.05), 8, GOLD);
    ball(&mut p.gilt, crown + n * 0.03, vec3(0.04, 0.05, 0.04), 6, GOLD_DARK);
    if p.medium {
        for sx in [-1.0f32, 1.0] {
            let s = w.along * sx;
            path(
                &mut p.gilt,
                &[
                    crown + s * 0.08 - Vec3::Y * 0.03,
                    crown + s * 0.2 + Vec3::Y * 0.04,
                    crown + s * 0.3 - Vec3::Y * 0.02,
                    crown + s * 0.33 - Vec3::Y * 0.1,
                    crown + s * 0.27 - Vec3::Y * 0.13,
                ],
                0.018,
                4,
                GOLD,
            );
        }
    }
}

/// The frame of a silk panel on wall `w`: a gilt moulding from `a` to `b`
/// along it.
fn panel_frame(p: &mut Parts, w: &Wall, a: f32, b: f32, lo: f32, hi: f32) {
    let t = 0.04;
    for y in [lo, hi] {
        wall_box(&mut p.gilt, w, (a + b) / 2.0, y, 0.012, vec3(b - a + t, t, 0.024), GOLD);
    }
    for x in [a, b] {
        wall_box(&mut p.gilt, w, x, (lo + hi) / 2.0, 0.012, vec3(t, hi - lo, 0.024), GOLD);
    }
    if p.medium {
        // A lozenge at each corner.
        for (x, y) in [(a, lo), (b, lo), (a, hi), (b, hi)] {
            let c = w.start + w.along * x + Vec3::Y * y + w.inward * 0.026;
            disc_facing(&mut p.gilt, c, w.inward, 0.05, 4, GOLD_DARK);
        }
    }
}

/// A parlour palm in a gilt urn at `at`: slender stems leaning out, each
/// arching over into a frond of leaflets.
fn palm(p: &mut Parts, at: Vec3, height: f32) {
    p.gilt.lathe(
        at,
        &[
            (0.0, 0.15),
            (0.03, 0.16),
            (0.05, 0.09),
            (0.09, 0.1),
            (0.2, 0.2),
            (0.36, 0.25),
            (0.44, 0.22),
            (0.47, 0.25),
            (0.5, 0.25),
        ],
        p.segs.min(12),
        GOLD,
    );
    ring(&mut p.gilt, at + Vec3::Y * 0.36, Vec3::Y, 0.25, 0.012, 12, GOLD_DARK);
    p.plain.disc(at + Vec3::Y * 0.48, 0.24, 12, rgb(46, 32, 22));
    let stems = if p.medium { 7 } else { 5 };
    let steps = if p.detailed { 9 } else { 6 };
    for k in 0..stems {
        let a = k as f32 / stems as f32 * TAU + 0.4;
        let (r0, r1) = (hash(k, 1, 91), hash(k, 2, 91));
        let d = vec3(a.cos(), 0.0, a.sin());
        let side = vec3(-d.z, 0.0, d.x);
        let h = height * (0.62 + 0.38 * r0) - 0.48;
        let reach = 0.35 + 0.35 * r1;
        let base = at + Vec3::Y * 0.48 + d * 0.06;
        let rib = |t: f32| {
            base + d * (0.12 * t + reach * t * t) + Vec3::Y * (h * (1.7 * t - 0.95 * t * t * t))
        };
        let up = (Vec3::Y + d * 0.3).normalize();
        let stem: Vec<Vec3> = (0..=steps).map(|j| rib(j as f32 / steps as f32)).collect();
        sweep(&mut p.leaves, &stem, 0.009, 3, rgb(74, 110, 52), false);
        for j in 0..steps {
            let (t0, t1) = (j as f32 / steps as f32, (j + 1) as f32 / steps as f32);
            let (q0, q1) = (rib(t0), rib(t1));
            if t1 < 0.42 {
                continue;
            }
            // A pair of leaflets, drooping a little, shorter towards the tip.
            let along = (q1 - q0).normalize_or_zero();
            let len = 0.42 * (1.0 - (t1 - 0.6).abs() * 1.3).max(0.25);
            let shade = 0.75 + 0.5 * hash(k, j, 93);
            let green = Color::new(0.2 * shade, 0.5 * shade, 0.17 * shade, 1.0);
            for s in [-1.0f32, 1.0] {
                let tip = q1 + side * s * len + along * len * 0.45 - Vec3::Y * len * 0.3;
                let i = [q0, q1, tip].map(|q| p.leaves.push(q, Vec2::ZERO, up, green));
                p.leaves.indices.extend_from_slice(&i);
            }
        }
    }
}

/// A reel machine with its back to the wall at `f`: an enamelled cabinet
/// with a glowing sign, a window on three reels, painted glass and a lever.
fn reel_machine(p: &mut Parts, f: Frame, kind: usize) {
    let enamel = [rgb(120, 18, 26), rgb(22, 40, 110), rgb(120, 18, 26)][kind % 3];
    let front = REELS[kind % 2];
    let glow = if kind == 2 { Color::new(1.0, 0.9, 0.82, 1.0) } else { WHITE };
    // The plinth, the lower cabinet, the shelf and the upper cabinet.
    f.solid(&mut p.plain, vec3(0.0, 0.05, 0.27), vec3(0.6, 0.1, 0.56), rgb(26, 20, 18));
    f.solid(&mut p.leather, vec3(0.0, 0.5, 0.26), vec3(0.56, 0.8, 0.52), enamel);
    f.solid(&mut p.gilt, vec3(0.0, 0.93, 0.3), vec3(0.6, 0.06, 0.62), GOLD);
    f.solid(&mut p.leather, vec3(0.0, 1.3, 0.23), vec3(0.56, 0.68, 0.46), enamel);
    f.solid(&mut p.gilt, vec3(0.0, 1.66, 0.24), vec3(0.6, 0.04, 0.5), GOLD);
    f.solid(&mut p.leather, vec3(0.0, 1.8, 0.22), vec3(0.54, 0.26, 0.42), tone(enamel, 0.8));
    // The arched top.
    tube(&mut p.gilt, f.p(-0.27, 1.93, 0.22), f.p(0.27, 1.93, 0.22), 0.06, 10, GOLD);
    for sx in [-1.0f32, 1.0] {
        disc_facing(&mut p.gilt, f.p(sx * 0.27, 1.93, 0.22), f.dir(sx, 0.0, 0.0), 0.06, 10, GOLD);
    }
    // The glowing fronts.
    let third = |a: f32, b: f32| part(front, vec2(0.0, a), vec2(1.0, b));
    f.panel(&mut p.signs, vec2(-0.24, 1.69), vec2(0.24, 1.91), 0.432, third(0.0, 0.24), glow);
    f.panel(&mut p.signs, vec2(-0.24, 1.02), vec2(0.24, 1.6), 0.462, third(0.24, 0.64), glow);
    f.panel(&mut p.signs, vec2(-0.23, 0.2), vec2(0.23, 0.84), 0.522, third(0.64, 1.0), glow);
    // Gilt beads round the glass, the coin tray and the buttons.
    let glasses = [(1.02f32, 1.6f32, 0.465f32, 0.24f32), (0.2, 0.84, 0.525, 0.23)];
    for (y0, y1, z, hw) in glasses.into_iter().filter(|_| p.medium) {
        let corners = [f.p(-hw, y0, z), f.p(hw, y0, z), f.p(hw, y1, z), f.p(-hw, y1, z)];
        sweep(&mut p.gilt, &corners, 0.012, 4, GOLD, true);
    }
    f.solid(&mut p.gilt, vec3(0.0, 0.14, 0.56), vec3(0.34, 0.05, 0.1), GOLD_DARK);
    if p.medium {
        for (k, x) in [-0.16f32, 0.0, 0.16].into_iter().enumerate() {
            let c = [rgb(255, 80, 60), rgb(255, 220, 110), rgb(90, 220, 140)][k];
            p.lights.lathe(f.p(x, 0.96, 0.5), &[(0.0, 0.028), (0.014, 0.024), (0.018, 0.0)], 8, c);
        }
    }
    // The lever on its right side.
    let pivot = f.p(0.3, 1.1, 0.3);
    disc_facing(&mut p.gilt, pivot + f.dir(0.012, 0.0, 0.0), f.dir(1.0, 0.0, 0.0), 0.05, 10, GOLD);
    let knob = f.p(0.36, 1.52, 0.42);
    path(&mut p.gilt, &[pivot, f.p(0.36, 1.12, 0.31), knob], 0.012, 6, GOLD);
    ball(&mut p.leather, knob, Vec3::splat(0.04), 10, rgb(200, 24, 30));
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let medium = quality >= Quality::Medium;
    let detailed = quality >= Quality::High;
    let ((carpet_px, atlas_px), (ceiling_px, (silk_px, mirror_px))) =
        both(|| both(carpet, atlas), || both(ceiling_paint, || both(silk, mirror)));
    let carpet_tex = Some(kit.texture(carpet_px, true));
    let atlas_tex = Some(kit.texture(atlas_px, false));
    let ceiling_tex = Some(kit.texture(ceiling_px, false));
    let silk_tex = Some(kit.texture(silk_px, true));
    let mirror_tex = Some(kit.texture(mirror_px, false));
    let wood_tex =
        Some(kit.texture(textures::fine_wood([0.5, 0.2, 0.1], [0.2, 0.06, 0.04], 311), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    let walls = walls();
    let cell = cell(quality);
    let mut p = Parts {
        segs: if detailed {
            20
        } else if medium {
            14
        } else {
            10
        },
        medium,
        detailed,
        ..Default::default()
    };

    // The chandeliers hang over the two ends of the room; sconces stand in
    // the bays of the walls.
    let chandeliers = [vec3(-4.05, 2.22, 0.0), vec3(4.05, 2.22, 0.0)];
    let long_bays = [1.1f32, 3.3, 5.5, 7.7, 9.9];
    let mut sconces: Vec<(usize, f32)> = Vec::new();
    for wi in [0usize, 1] {
        for a in [long_bays[0], long_bays[4]] {
            sconces.push((wi, a));
        }
    }
    for wi in [2usize, 3] {
        for a in [1.33f32, 2.72, 5.28, 6.67] {
            sconces.push((wi, a));
        }
    }
    const SCONCE_Y: f32 = 1.82;
    let warm = vec3(1.0, 0.78, 0.5);
    let mut lights = table_lights(vec3(1.0, 0.86, 0.62), table);
    for c in chandeliers {
        lights.push(light(c + Vec3::Y * 0.35, vec3(1.0, 0.86, 0.62), 1.5, false));
    }
    for &(wi, a) in &sconces {
        let w = &walls[wi];
        let at = w.start + w.along * a + Vec3::Y * (SCONCE_Y + 0.15) + w.inward * 0.25;
        lights.push(light(at, warm, 0.3, false));
    }
    // The glowing fronts of the reel machines, and the lamp in the cage.
    for (x, c) in
        [(0.68f32, vec3(0.5, 0.6, 1.0)), (0.0, vec3(1.0, 0.5, 0.4)), (-0.68, vec3(0.5, 0.6, 1.0))]
    {
        lights.push(light(vec3(x, 1.3, HZ - 0.9), c, 0.16, false));
    }
    lights.push(light(vec3(0.0, 1.5, -HZ + 0.3), vec3(1.0, 0.85, 0.55), 0.3, false));
    let mut lit = Lighting::new(quality, lights, vec3(0.3, 0.24, 0.2), table, 3.1);
    // The gaming tables, the cage and the machines cast shadows.
    lit.occlude_box(vec3(-4.15, 0.45, 0.0), vec3(1.3, 0.85, 2.8));
    lit.occlude_box(vec3(4.2, 0.45, -1.95), vec3(1.2, 0.85, 1.9));
    lit.occlude_box(vec3(4.45, 0.5, 1.95), vec3(1.0, 0.95, 2.0));
    lit.occlude_box(vec3(0.0, 0.55, -HZ + 0.32), vec3(2.0, 1.1, 0.6));
    lit.occlude_box(vec3(0.0, 0.9, HZ - 0.28), vec3(2.0, 1.8, 0.55));

    // The carpet and the painted ceiling.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    let (nx, nz) = ((2.0 * HX / cell) as u32, (2.0 * HZ / cell) as u32);
    let (along, across) = (vec3(2.0 * HX, 0.0, 0.0), vec3(0.0, 0.0, 2.0 * HZ));
    floor.grid(vec3(-HX, 0.0, HZ), along, -across, nx, nz, WHITE, 0.5);
    // (The light on the ceiling changes slowly: coarser cells do.)
    ceiling.grid(vec3(-HX, HEIGHT, -HZ), along, across, nx / 2, nz / 2, WHITE, 1.0);
    for v in &mut ceiling.vertices {
        v.uv = vec2((v.position.x + HX) / (2.0 * HX), (v.position.z + HZ) / (2.0 * HZ));
    }
    lit.floor(kit, floor, carpet_tex, 0.0, (0.0, 1.0, 0.0));
    lit.add(kit, ceiling, ceiling_tex);

    // The walls: silk over a mahogany dado, under a cove.
    let mut silk_mb = MeshBuilder::default();
    for (wi, w) in walls.iter().enumerate() {
        band(&mut silk_mb, w, 0.0, w.length, DADO, CORNICE + 0.1, cell * 1.5, WHITE, 1.0 / 0.9);
        band(&mut p.wood, w, 0.0, w.length, 0.0, DADO, cell * 1.5, MAHOGANY, 1.0);
        let mid = w.length / 2.0;
        wall_box(&mut p.plain, w, mid, 0.07, 0.02, vec3(w.length, 0.14, 0.04), rgb(30, 18, 14));
        wall_box(&mut p.gilt, w, mid, 0.15, 0.022, vec3(w.length, 0.02, 0.044), GOLD_DARK);
        wall_box(&mut p.gilt, w, mid, DADO, 0.025, vec3(w.length, 0.05, 0.05), GOLD);
        // The frieze and the cornice.
        wall_box(&mut p.plain, w, mid, CORNICE - 0.09, 0.02, vec3(w.length, 0.16, 0.04), IVORY);
        wall_box(&mut p.gilt, w, mid, CORNICE - 0.18, 0.025, vec3(w.length, 0.025, 0.05), GOLD);
        wall_box(&mut p.gilt, w, mid, CORNICE + 0.02, 0.04, vec3(w.length, 0.06, 0.08), GOLD);
        if medium {
            // Rosettes along the frieze.
            let n = (w.length / 0.8).round() as u32;
            for k in 0..n {
                let a = (k as f32 + 0.5) * w.length / n as f32;
                let c = w.start + w.along * a + Vec3::Y * (CORNICE - 0.085) + w.inward * 0.042;
                disc_facing(&mut p.gilt, c, w.inward, 0.045, 6, GOLD);
            }
        }
        // The cove: a quarter round from the cornice to the ceiling.
        let steps = if detailed { 5 } else { 4 };
        let nu = (w.length / (cell * 2.0)).ceil() as u32;
        let first = p.plain.len() as u16;
        for j in 0..=steps {
            let a = j as f32 / steps as f32 * FRAC_PI_2;
            let out = COVE * (1.0 - a.cos());
            let y = CORNICE + 0.05 + (HEIGHT - CORNICE - 0.05) * a.sin();
            let n = (w.inward * a.cos() - Vec3::Y * a.sin()).normalize_or_zero();
            for i in 0..=nu {
                let at = w.start + w.along * (w.length * i as f32 / nu as f32);
                p.plain.push(at + w.inward * out + Vec3::Y * y, Vec2::ZERO, n, IVORY);
            }
        }
        let row = nu as u16 + 1;
        for j in 0..steps as u16 {
            for i in 0..nu as u16 {
                let k = first + j * row + i;
                p.plain.indices.extend_from_slice(&[
                    k,
                    k + 1,
                    k + row + 1,
                    k,
                    k + row + 1,
                    k + row,
                ]);
            }
        }
        let top = Vec3::Y * (HEIGHT - 0.012) + w.inward * (COVE + 0.02);
        p.gilt.cuboid(
            w.start + w.along * mid + top,
            w.along.abs() * w.length + Vec3::Y * 0.024 + w.inward.abs() * 0.05,
            0.0,
            GOLD,
            1.0,
        );

        // Ivory pilasters between the bays, with gilt capitals.
        let bays: Vec<f32> = if wi < 2 {
            (0..=5).map(|k| k as f32 * 2.2).collect()
        } else {
            (0..=3).map(|k| k as f32 * w.length / 3.0).collect()
        };
        for &a in &bays {
            wall_box(&mut p.plain, w, a, CORNICE / 2.0, 0.03, vec3(0.26, CORNICE, 0.06), IVORY);
            wall_box(&mut p.plain, w, a, 0.12, 0.045, vec3(0.34, 0.24, 0.09), tone(IVORY, 0.8));
            wall_box(&mut p.gilt, w, a, CORNICE - 0.26, 0.05, vec3(0.34, 0.14, 0.1), GOLD);
            if medium {
                let size = vec3(0.3, 0.03, 0.08);
                wall_box(&mut p.gilt, w, a, CORNICE - 0.37, 0.04, size, GOLD_DARK);
                // Two gilt fillets down the shaft.
                for d in [-0.06f32, 0.06] {
                    let at = |da: f32, y: f32| {
                        w.start + w.along * (a + d + da) + Vec3::Y * y + w.inward * 0.062
                    };
                    p.gilt.quad(
                        [at(-0.008, 0.45), at(0.008, 0.45), at(0.008, 2.15), at(-0.008, 2.15)],
                        [Vec2::ZERO; 4],
                        GOLD_DARK,
                    );
                }
            }
        }
        // Raised panels in the dado.
        for pair in bays.windows(2).filter(|_| medium) {
            let (a, b) = (pair[0] + 0.3, pair[1] - 0.3);
            let n = ((b - a) / 0.9).round().max(1.0) as u32;
            for k in 0..n {
                let c = a + (b - a) * (k as f32 + 0.5) / n as f32;
                let size = vec3((b - a) / n as f32 - 0.12, 0.5, 0.03);
                wall_box(&mut p.wood, w, c, 0.53, 0.015, size, tone(MAHOGANY, 1.12));
            }
        }
        // What stands in each bay: silk panels, mirrors.
        for (k, pair) in bays.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let c = (a + b) / 2.0;
            let framed = match (wi, k) {
                (0 | 1, 1 | 3) => {
                    arched_mirror(&mut p, w, c, 1.12, 1.95, 0.5);
                    false
                }
                (2, 1) => {
                    arched_mirror(&mut p, w, c, 1.06, 1.72, 0.78);
                    false
                }
                (0 | 1, 2) => false,
                _ => true,
            };
            if framed {
                panel_frame(&mut p, w, a + 0.32, b - 0.32, 1.14, CORNICE - 0.5);
            }
        }
    }
    lit.add(kit, silk_mb, silk_tex);

    for &(wi, a) in &sconces {
        let w = &walls[wi];
        sconce(&mut p, w, w.start + w.along * a + Vec3::Y * SCONCE_Y);
    }
    for c in chandeliers {
        chandelier(&mut p, c);
    }

    cage(&mut p, Frame::on(&walls[0], HX, 0.0));
    for (k, x) in [-0.68f32, 0.0, 0.68].into_iter().enumerate() {
        let f = Frame::on(&walls[1], HX + x, 0.02);
        reel_machine(&mut p, f, k);
        if medium {
            stool(&mut p, f.p(0.0, 0.0, 1.0), 0.66);
        }
    }
    roulette(&mut p, Frame { o: vec3(-4.15, 0.0, 0.0), yaw: FRAC_PI_2 });
    card_table(&mut p, Frame { o: vec3(4.72, 0.0, -1.95), yaw: -FRAC_PI_2 });
    dice_table(&mut p, Frame { o: vec3(4.45, 0.0, 1.95), yaw: -FRAC_PI_2 });
    fortune_wheel(&mut p, &walls[3]);
    ropes(&mut p);
    if medium {
        bar_cart(&mut p, Frame::on(&walls[1], HX + 3.75, 0.42));
    }
    // A palm in a brass pot in every corner.
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let at = vec3(sx * (HX - 0.48), 0.0, sz * (HZ - 0.48));
        palm(&mut p, at, 2.5);
    }

    lit.shiny(kit, p.wood, wood_tex, VARNISH);
    lit.shiny(kit, p.gilt, None, BRASS);
    lit.add(kit, p.plain, None);
    lit.shiny(kit, p.leather, None, LEATHER);
    lit.add(kit, p.cloth, None);
    lit.add(kit, p.art, atlas_tex);
    lit.add(kit, lively::stir(p.leaves, 0.01), None);
    lit.shiny(kit, p.glass, None, GLASS);
    add_glow(kit, p.signs, atlas_tex);
    add_glow(kit, p.mirrors, mirror_tex);
    add_glow(kit, p.lights, None);

    // The chandeliers' light on the ceiling and the carpet, the sconces'
    // on the silk.
    if medium {
        let mut pools = MeshBuilder::default();
        let uv = [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)];
        for c in chandeliers {
            let y = HEIGHT - 0.006;
            let r = 1.5;
            pools.quad(
                [
                    vec3(c.x - r, y, c.z - r),
                    vec3(c.x + r, y, c.z - r),
                    vec3(c.x + r, y, c.z + r),
                    vec3(c.x - r, y, c.z + r),
                ],
                uv,
                Color::new(1.0, 0.86, 0.6, 0.3),
            );
        }
        for &(wi, a) in &sconces {
            let w = &walls[wi];
            let at = w.start + w.along * a + Vec3::Y * (SCONCE_Y + 0.25);
            crate::halls::pool(&mut pools, at, w.inward, 1.0, 1.3, Color::new(1.0, 0.8, 0.5, 0.2));
        }
        kit.add(pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    for (at, size, color) in p.halos {
        kit.glow(at, size, color, false);
    }
}

/// The cashier's cage against the back wall: a mahogany counter under
/// brass bars with a window in them, a safe and racks of chips behind.
fn cage(p: &mut Parts, f: Frame) {
    let (half, deep, top) = (1.0f32, 0.6f32, 2.36f32);
    // The back of the cage, dark, and its two sides.
    f.panel(
        &mut p.plain,
        vec2(-half, DADO),
        vec2(half, top),
        0.012,
        (0.0, 0.0, 1.0, 1.0),
        rgb(40, 30, 24),
    );
    for sx in [-1.0f32, 1.0] {
        f.solid(
            &mut p.wood,
            vec3(sx * half, top / 2.0, deep / 2.0),
            vec3(0.08, top, deep),
            MAHOGANY,
        );
        f.solid(&mut p.gilt, vec3(sx * half, 1.08, deep + 0.005), vec3(0.1, 0.03, 0.02), GOLD);
    }
    // The counter, panelled, with a brass-edged top.
    f.solid(&mut p.wood, vec3(0.0, 0.52, deep - 0.06), vec3(2.0, 1.04, 0.12), MAHOGANY);
    for k in 0..4 {
        let x = -0.72 + k as f32 * 0.48;
        f.solid(
            &mut p.wood,
            vec3(x, 0.56, deep + 0.008),
            vec3(0.38, 0.62, 0.02),
            tone(MAHOGANY, 1.15),
        );
    }
    f.solid(&mut p.plain, vec3(0.0, 0.07, deep + 0.012), vec3(2.0, 0.14, 0.03), rgb(30, 18, 14));
    f.solid(&mut p.wood, vec3(0.0, 1.06, deep - 0.12), vec3(2.06, 0.05, 0.4), MAHOGANY_DARK);
    f.solid(&mut p.gilt, vec3(0.0, 1.06, deep + 0.085), vec3(2.06, 0.03, 0.015), GOLD);
    // The bars, with a window for the cashier in the middle.
    let bars = if p.medium { 21 } else { 13 };
    let sides = if p.detailed { 5 } else { 4 };
    for k in 0..=bars {
        let x = -0.94 + 1.88 * k as f32 / bars as f32;
        let lo = if x.abs() < 0.27 { 1.66 } else { 1.085 };
        tube(&mut p.gilt, f.p(x, lo, deep - 0.02), f.p(x, 2.12, deep - 0.02), 0.009, sides, GOLD);
    }
    for y in [1.66f32, 2.12] {
        tube(&mut p.gilt, f.p(-0.96, y, deep - 0.02), f.p(0.96, y, deep - 0.02), 0.014, 6, GOLD);
    }
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.285;
        tube(&mut p.gilt, f.p(x, 1.085, deep - 0.02), f.p(x, 1.66, deep - 0.02), 0.014, 6, GOLD);
        ball(&mut p.gilt, f.p(x, 1.66, deep - 0.02), Vec3::splat(0.028), 8, GOLD);
    }
    // The header and its crest.
    f.solid(&mut p.wood, vec3(0.0, top - 0.1, deep / 2.0), vec3(2.08, 0.24, deep + 0.04), MAHOGANY);
    f.solid(&mut p.gilt, vec3(0.0, top + 0.03, deep / 2.0), vec3(2.14, 0.035, deep + 0.1), GOLD);
    f.solid(&mut p.gilt, vec3(0.0, top - 0.22, deep + 0.02), vec3(2.08, 0.025, 0.02), GOLD);
    let crest = f.p(0.0, top + 0.04, deep - 0.02);
    let fan = if p.medium { 9 } else { 5 };
    for k in 0..fan {
        let a = (k as f32 + 0.5) / fan as f32 * PI;
        let d = f.dir(a.cos(), a.sin(), 0.0);
        path(&mut p.gilt, &[crest, crest + d * (0.2 + 0.05 * (k % 2) as f32)], 0.012, 5, GOLD);
    }
    ball(&mut p.gilt, crest, vec3(0.07, 0.07, 0.04), 10, GOLD);
    // A lozenge of gilt on the header.
    for sx in [-1.0f32, 1.0] {
        let c = f.p(sx * 0.6, top - 0.1, deep + 0.022);
        disc_facing(&mut p.gilt, c, f.dir(0.0, 0.0, 1.0), 0.06, 4, GOLD);
    }
    // Inside: a safe, racks of chips and a green-shaded lamp on the desk.
    f.solid(&mut p.plain, vec3(-0.6, 1.5, 0.14), vec3(0.56, 0.72, 0.24), rgb(52, 56, 60));
    f.solid(&mut p.plain, vec3(-0.6, 1.5, 0.265), vec3(0.46, 0.62, 0.012), rgb(70, 74, 80));
    ring(&mut p.gilt, f.p(-0.6, 1.5, 0.28), f.dir(0.0, 0.0, 1.0), 0.07, 0.009, 10, GOLD);
    for k in 0..3 {
        let a = k as f32 / 3.0 * PI;
        let d = f.dir(a.cos(), a.sin(), 0.0) * 0.07;
        tube(&mut p.gilt, f.p(-0.6, 1.5, 0.28) - d, f.p(-0.6, 1.5, 0.28) + d, 0.006, 4, GOLD);
    }
    if p.medium {
        for row in 0..2 {
            let y = 1.3 + row as f32 * 0.34;
            f.solid(&mut p.wood, vec3(0.5, y, 0.12), vec3(0.8, 0.025, 0.2), MAHOGANY_DARK);
            for k in 0..5 {
                let at = f.p(0.2 + k as f32 * 0.15, y + 0.0125, 0.14);
                chips(
                    &mut p.cloth,
                    at,
                    9 + (k * 5 + row * 3) % 8,
                    CHIP[(k + row * 2) as usize % 5],
                );
            }
        }
    }
    let lamp = f.p(0.0, 1.085, 0.2);
    p.gilt.lathe(lamp, &[(0.0, 0.07), (0.012, 0.06), (0.02, 0.012), (0.26, 0.01)], 8, GOLD);
    p.cloth.lathe(
        lamp + Vec3::Y * 0.24,
        &[(0.0, 0.14), (0.05, 0.11), (0.08, 0.05), (0.09, 0.0)],
        12,
        rgb(20, 130, 80),
    );
    p.lights.disc(lamp + Vec3::Y * 0.239, 0.13, 12, Color::new(1.0, 0.92, 0.7, 1.0));
    let mut under = MeshBuilder::default();
    under.disc(lamp + Vec3::Y * 0.238, 0.13, 12, Color::new(1.0, 0.92, 0.7, 1.0));
    for v in &mut under.vertices {
        v.normal = vec4(0.0, -1.0, 0.0, 0.0);
    }
    p.lights.vertices.extend(under.vertices.iter().copied());
    p.halos.push((lamp + Vec3::Y * 0.22, 0.28, Color::new(0.8, 1.0, 0.7, 0.35)));
}

/// The roulette table: the wheel in its bowl at one end, the layout along
/// the cloth, chips, the croupier's rake and stools along the room's side.
fn roulette(p: &mut Parts, f: Frame) {
    let segs = p.segs;
    let top = 0.84;
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        leg(&mut p.wood, f.p(sx * 1.2, 0.0, sz * 0.47), 0.68, 0.06, 8, MAHOGANY);
    }
    f.solid(&mut p.wood, vec3(0.0, 0.73, 0.0), vec3(2.66, 0.14, 1.16), MAHOGANY);
    f.solid(&mut p.wood, vec3(0.0, 0.81, 0.0), vec3(2.8, 0.05, 1.3), MAHOGANY_DARK);
    f.solid(&mut p.gilt, vec3(0.0, 0.672, 0.0), vec3(2.68, 0.02, 1.18), GOLD_DARK);
    // The padded rail round the cloth.
    for sz in [-1.0f32, 1.0] {
        tube(
            &mut p.leather,
            f.p(-1.36, top, sz * 0.61),
            f.p(1.36, top, sz * 0.61),
            0.04,
            8,
            OXBLOOD,
        );
    }
    for sx in [-1.0f32, 1.0] {
        tube(
            &mut p.leather,
            f.p(sx * 1.36, top, -0.61),
            f.p(sx * 1.36, top, 0.61),
            0.04,
            8,
            OXBLOOD,
        );
        for sz in [-1.0f32, 1.0] {
            ball(&mut p.leather, f.p(sx * 1.36, top, sz * 0.61), Vec3::splat(0.04), 8, OXBLOOD);
        }
    }
    f.flat(
        &mut p.cloth,
        vec2(-1.36, -0.61),
        vec2(1.36, 0.61),
        top - 0.003,
        (0.0, 0.0, 1.0, 1.0),
        BAIZE,
    );
    f.flat(&mut p.art, vec2(-0.3, -0.52), vec2(1.28, 0.3), top, LAYOUT, WHITE);
    // The wheel in its bowl.
    let hub = f.p(-0.83, top - 0.003, 0.0);
    p.wood.lathe(
        hub,
        &[(0.0, 0.47), (0.075, 0.48), (0.085, 0.455), (0.07, 0.43), (0.03, 0.365)],
        segs.max(16),
        MAHOGANY,
    );
    ring(&mut p.gilt, hub + Vec3::Y * 0.082, Vec3::Y, 0.467, 0.008, segs.max(16), GOLD);
    let first = p.art.len();
    let (face, turret) = (p.art.indices.len(), p.gilt.indices.len());
    let spin = Turn::round(hub, Vec3::Y, 0.55);
    disc_facing(&mut p.art, hub + Vec3::Y * 0.03, Vec3::Y, 0.37, segs.max(16), WHITE);
    into_patch(&mut p.art, first, WHEEL);
    p.art.turns(face, spin);
    p.gilt.lathe(
        hub + Vec3::Y * 0.03,
        &[
            (0.0, 0.07),
            (0.02, 0.05),
            (0.04, 0.055),
            (0.06, 0.022),
            (0.11, 0.014),
            (0.13, 0.03),
            (0.15, 0.016),
            (0.17, 0.0),
        ],
        12,
        GOLD,
    );
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        let c = hub + Vec3::Y * 0.075;
        tube(&mut p.gilt, c - d * 0.0, c + d * 0.15, 0.007, 5, GOLD);
        ball(&mut p.gilt, c + d * 0.15, Vec3::splat(0.014), 6, GOLD);
    }
    p.gilt.turns(turret, spin);
    // (The ball runs against the wheel.)
    let ivory = p.plain.indices.len();
    ball(&mut p.plain, hub + vec3(0.2, 0.042, 0.17), Vec3::splat(0.011), 8, rgb(250, 248, 240));
    p.plain.turns(ivory, Turn::round(hub, Vec3::Y, -1.9));
    if !p.medium {
        return;
    }
    // Chips on the layout and before the players, the rake, the marker.
    for (k, (x, z)) in [
        (0.1f32, -0.3f32),
        (0.42, 0.02),
        (0.47, -0.22),
        (0.8, -0.38),
        (1.02, 0.18),
        (0.66, 0.2),
        (-0.12, -0.05),
    ]
    .into_iter()
    .enumerate()
    {
        chips(&mut p.cloth, f.p(x, top + 0.001, z), 2 + (k as u32 * 3) % 5, CHIP[k % 5]);
    }
    for (k, x) in [-0.2f32, 0.5, 1.1].into_iter().enumerate() {
        for j in 0..3 {
            let at = f.p(x + j as f32 * 0.05, top + 0.001, 0.47);
            chips(&mut p.cloth, at, 5 + (j * 4 + k as u32 * 3) % 7, CHIP[(k + j as usize) % 5]);
        }
    }
    let (a, b) = (f.p(-0.25, top + 0.012, -0.35), f.p(0.75, top + 0.012, -0.5));
    tube(&mut p.wood, a, b, 0.008, 5, MAHOGANY_DARK);
    f.solid(&mut p.wood, vec3(0.78, top + 0.012, -0.505), vec3(0.03, 0.02, 0.14), MAHOGANY_DARK);
    p.gilt.lathe(
        f.p(0.42, top + 0.001, 0.02) + Vec3::Y * 0.02,
        &[(0.0, 0.016), (0.03, 0.006), (0.05, 0.012), (0.06, 0.0)],
        8,
        GOLD,
    );
    for x in [-0.75f32, 0.2, 1.0] {
        stool(p, f.p(x, 0.0, 1.02), 0.66);
    }
}

/// The card table: a half round of baize with a padded rail, cards fanned
/// before three places, the dealer's shoe and tray of chips.
fn card_table(p: &mut Parts, f: Frame) {
    let segs = p.segs.max(12);
    let (r, top) = (1.0f32, 0.8f32);
    let arc = |k: u32, radius: f32, y: f32| {
        let a = k as f32 / segs as f32 * PI;
        f.p(radius * a.cos(), y, radius * a.sin())
    };
    // The pedestal.
    p.wood.lathe(
        f.p(0.0, 0.0, 0.42),
        &[
            (0.0, 0.36),
            (0.04, 0.34),
            (0.07, 0.14),
            (0.2, 0.1),
            (0.5, 0.09),
            (0.62, 0.16),
            (0.72, 0.4),
        ],
        segs,
        MAHOGANY,
    );
    // The top: its cloth, its edge and its padded rail.
    let centre = p.cloth.push(f.p(0.0, top, 0.0), Vec2::ZERO, Vec3::Y, BAIZE);
    let mut prev = None;
    for k in 0..=segs {
        let cur = p.cloth.push(arc(k, r, top), Vec2::ZERO, Vec3::Y, BAIZE);
        if let Some(prev) = prev {
            p.cloth.indices.extend_from_slice(&[centre, cur, prev]);
        }
        prev = Some(cur);
        if k < segs {
            p.wood.quad_world_uv(
                [
                    arc(k + 1, r, top - 0.09),
                    arc(k, r, top - 0.09),
                    arc(k, r, top),
                    arc(k + 1, r, top),
                ],
                MAHOGANY,
                1.0,
            );
            tube(
                &mut p.leather,
                arc(k, r, top + 0.005),
                arc(k + 1, r, top + 0.005),
                0.045,
                8,
                OXBLOOD,
            );
            // The line the bets stand behind.
            p.gilt.quad(
                [
                    arc(k, 0.56, top + 0.001),
                    arc(k, 0.575, top + 0.001),
                    arc(k + 1, 0.575, top + 0.001),
                    arc(k + 1, 0.56, top + 0.001),
                ],
                [Vec2::ZERO; 4],
                GOLD,
            );
        }
    }
    f.solid(&mut p.wood, vec3(0.0, top - 0.045, -0.02), vec3(2.0 * r + 0.08, 0.09, 0.04), MAHOGANY);
    f.solid(&mut p.wood, vec3(0.0, top - 0.11, 0.4), vec3(1.5, 0.05, 0.7), MAHOGANY_DARK);
    // The dealer's tray of chips and the shoe.
    f.solid(&mut p.gilt, vec3(0.0, top + 0.008, 0.12), vec3(0.5, 0.016, 0.16), GOLD_DARK);
    for k in 0..7 {
        let x = -0.21 + k as f32 * 0.07;
        let c = CHIP[k % 5];
        tube(&mut p.cloth, f.p(x, top + 0.03, 0.05), f.p(x, top + 0.03, 0.19), 0.02, 8, c);
        disc_facing(
            &mut p.cloth,
            f.p(x, top + 0.03, 0.19),
            f.dir(0.0, 0.0, 1.0),
            0.02,
            8,
            tone(c, 1.2),
        );
    }
    f.solid(&mut p.plain, vec3(-0.62, top + 0.05, 0.14), vec3(0.12, 0.1, 0.24), rgb(24, 22, 24));
    f.solid(&mut p.plain, vec3(-0.62, top + 0.022, 0.28), vec3(0.11, 0.044, 0.06), rgb(40, 38, 40));
    // Cards: two before the dealer, a fan at each place.
    let card = |mb: &mut MeshBuilder, c: Vec3, turn: f32, k: u32, lift: f32| {
        let (s, co) = turn.sin_cos();
        let (hw, hh) = (0.032, 0.045);
        let q =
            |x: f32, z: f32| f.p(c.x + x * co - z * s, top + 0.0015 + lift, c.z + x * s + z * co);
        let uv = part(CARDS, vec2(k as f32 / 4.0, 0.0), vec2((k + 1) as f32 / 4.0, 1.0));
        mb.quad(
            [q(-hw, hh), q(hw, hh), q(hw, -hh), q(-hw, -hh)],
            [vec2(uv.0, uv.3), vec2(uv.2, uv.3), vec2(uv.2, uv.1), vec2(uv.0, uv.1)],
            WHITE,
        );
    };
    card(&mut p.art, vec3(-0.06, 0.0, 0.32), 0.05, 3, 0.0);
    card(&mut p.art, vec3(0.03, 0.0, 0.33), -0.08, 2, 0.001);
    for (k, a) in [0.5f32, 1.57, 2.64].into_iter().enumerate() {
        let (x, z) = (0.74 * a.cos(), 0.74 * a.sin());
        let turn = a - FRAC_PI_2;
        card(&mut p.art, vec3(x - 0.02, 0.0, z), turn - 0.2, k as u32 % 3, 0.0);
        card(&mut p.art, vec3(x + 0.02, 0.0, z + 0.004), turn + 0.2, (k as u32 + 1) % 3, 0.001);
        if p.medium {
            // The bet, and the player's chips by the rail.
            let (bx, bz) = (0.6 * a.cos(), 0.6 * a.sin());
            chips(&mut p.cloth, f.p(bx, top + 0.001, bz), 3 + k as u32, CHIP[(k * 2) % 5]);
            let (cx, cz) = (0.86 * (a + 0.16).cos(), 0.86 * (a + 0.16).sin());
            chips(&mut p.cloth, f.p(cx, top + 0.001, cz), 6 + k as u32 * 2, CHIP[(k + 1) % 5]);
            chips(&mut p.cloth, f.p(cx + 0.045, top + 0.001, cz + 0.01), 4, CHIP[(k + 3) % 5]);
            stool(p, f.p(1.3 * a.cos(), 0.0, 1.3 * a.sin()), 0.62);
        }
    }
}

/// The dice table: a deep mahogany tub with a padded rail, its bed marked
/// with fields, two dice and the stickman's stick.
fn dice_table(p: &mut Parts, f: Frame) {
    let (hl, hw, bed, rim) = (1.0f32, 0.5f32, 0.74f32, 0.98f32);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        leg(&mut p.wood, f.p(sx * (hl - 0.12), 0.0, sz * (hw - 0.1)), 0.62, 0.055, 8, MAHOGANY);
    }
    f.solid(&mut p.wood, vec3(0.0, 0.67, 0.0), vec3(2.0 * hl, 0.12, 2.0 * hw), MAHOGANY_DARK);
    // The walls of the tub: wood outside, baize inside, leather on top.
    let wall = 0.07;
    for sz in [-1.0f32, 1.0] {
        let z = sz * (hw - wall / 2.0);
        f.solid(&mut p.wood, vec3(0.0, 0.85, z), vec3(2.0 * hl, 0.26, wall), MAHOGANY);
        f.solid(
            &mut p.cloth,
            vec3(0.0, 0.85, z - sz * wall / 2.0),
            vec3(2.0 * hl - 2.0 * wall, 0.22, 0.006),
            tone(BAIZE, 0.8),
        );
        tube(&mut p.leather, f.p(-hl, rim, z), f.p(hl, rim, z), 0.045, 8, OXBLOOD);
    }
    for sx in [-1.0f32, 1.0] {
        let x = sx * (hl - wall / 2.0);
        f.solid(&mut p.wood, vec3(x, 0.85, 0.0), vec3(wall, 0.26, 2.0 * hw), MAHOGANY);
        f.solid(
            &mut p.cloth,
            vec3(x - sx * wall / 2.0, 0.85, 0.0),
            vec3(0.006, 0.22, 2.0 * hw - 2.0 * wall),
            tone(BAIZE, 0.8),
        );
        tube(&mut p.leather, f.p(x, rim, -hw), f.p(x, rim, hw), 0.045, 8, OXBLOOD);
        for sz in [-1.0f32, 1.0] {
            ball(
                &mut p.leather,
                f.p(x, rim, sz * (hw - wall / 2.0)),
                Vec3::splat(0.045),
                8,
                OXBLOOD,
            );
        }
    }
    f.solid(
        &mut p.gilt,
        vec3(0.0, 0.725, 0.0),
        vec3(2.0 * hl + 0.01, 0.02, 2.0 * hw + 0.01),
        GOLD_DARK,
    );
    f.flat(&mut p.art, vec2(-hl + wall, -hw + wall), vec2(hl - wall, hw - wall), bed, DICE, WHITE);
    // Two dice and the stick.
    for (x, z, turn) in [(0.22f32, 0.08f32, 0.5f32), (0.31, -0.06, 1.1)] {
        let c = f.p(x, bed + 0.011, z);
        p.leather.cuboid(c, Vec3::splat(0.02), turn, rgb(210, 24, 30), 1.0);
        p.plain.cuboid(
            c + Vec3::Y * 0.0102,
            vec3(0.006, 0.0006, 0.006),
            turn,
            rgb(250, 248, 240),
            1.0,
        );
    }
    if !p.medium {
        return;
    }
    let (a, b) = (f.p(-0.6, bed + 0.01, 0.2), f.p(0.1, bed + 0.01, -0.12));
    path(&mut p.wood, &[a, b, b + f.dir(0.07, 0.0, 0.05)], 0.008, 5, rgb(190, 150, 90));
    for (k, (x, z)) in [(-0.5f32, -0.25f32), (-0.3, 0.3), (0.6, 0.26), (0.55, -0.28), (-0.72, 0.0)]
        .into_iter()
        .enumerate()
    {
        chips(&mut p.cloth, f.p(x, bed + 0.001, z), 2 + (k as u32 * 2) % 5, CHIP[(k + 1) % 5]);
    }
}

/// The wheel of fortune on the right wall: wedges of red, black and gold in
/// a gilt rim of pegs and bulbs, under its pointer.
fn fortune_wheel(p: &mut Parts, w: &Wall) {
    let c = w.start + w.along * (w.length / 2.0) + Vec3::Y * 1.72;
    let n = w.inward;
    let side = w.along;
    let radius = 0.74;
    let wedges = 24u32;
    let at = |a: f32, r: f32, out: f32| c + (side * a.cos() + Vec3::Y * a.sin()) * r + n * out;
    // A gilt bracket holds it off the silk.
    p.gilt.cuboid(
        c + n * 0.04,
        side.abs() * 0.3 + Vec3::Y * 0.3 + n.abs() * 0.08,
        0.0,
        GOLD_DARK,
        1.0,
    );
    let back = if p.detailed { 32 } else { 16 };
    disc_facing(&mut p.wood, c + n * 0.085, n, radius + 0.05, back, MAHOGANY_DARK);
    let colors = [rgb(170, 22, 28), rgb(18, 18, 22), rgb(170, 22, 28), rgb(18, 18, 22)];
    let (wedge, gilt) = (p.cloth.indices.len(), p.gilt.indices.len());
    let spin = Turn::round(c, n, 0.35);
    for k in 0..wedges {
        let (a0, a1) = (k as f32 / wedges as f32 * TAU, (k + 1) as f32 / wedges as f32 * TAU);
        let color = match k % 12 {
            5 => rgb(226, 178, 70),
            11 => rgb(24, 130, 70),
            _ => colors[(k % 4) as usize],
        };
        let mid = (a0 + a1) / 2.0;
        // Wound so the faces look into the room.
        let (a0, a1) = if side.cross(Vec3::Y).dot(n) > 0.0 { (a0, a1) } else { (a1, a0) };
        p.cloth.quad(
            [at(a0, 0.16, 0.09), at(a0, radius, 0.09), at(a1, radius, 0.09), at(a1, 0.16, 0.09)],
            [Vec2::ZERO; 4],
            color,
        );
        // A jewel on each wedge and a peg between two.
        if p.medium {
            let jewel = if k % 12 == 5 { rgb(170, 22, 28) } else { rgb(236, 196, 96) };
            disc_facing(&mut p.gilt, at(mid, radius * 0.72, 0.093), n, 0.035, 4, jewel);
        }
        ball(&mut p.gilt, at(a0, radius - 0.03, 0.11), Vec3::splat(0.014), 5, GOLD);
    }
    ring(&mut p.gilt, c + n * 0.1, n, radius + 0.015, 0.03, if p.detailed { 32 } else { 16 }, GOLD);
    ring(&mut p.gilt, c + n * 0.095, n, 0.16, 0.014, 16, GOLD);
    disc_facing(&mut p.gilt, c + n * 0.1, n, 0.15, 16, GOLD_DARK);
    // The hub: a star of gilt rays round a boss.
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        path(&mut p.gilt, &[at(a, 0.0, 0.11), at(a, 0.13, 0.11)], 0.012, 4, GOLD);
    }
    ball(&mut p.gilt, c + n * 0.12, Vec3::splat(0.05), 10, GOLD);
    p.cloth.turns(wedge, spin);
    p.gilt.turns(gilt, spin);
    // Bulbs round the rim.
    let bulbs = if p.detailed { 24 } else { 12 };
    for k in 0..bulbs {
        let a = (k as f32 + 0.5) / bulbs as f32 * TAU;
        let first = p.lights.len();
        ball(&mut p.lights, at(a, radius + 0.015, 0.135), Vec3::splat(0.017), 5, FLAME);
        lively::shine(&mut p.lights, first, lively::Light::Twinkle(k as u32 * 5));
    }
    // The pointer, on a gilt shell above the wheel.
    let tip = at(FRAC_PI_2, radius - 0.09, 0.13);
    let top = at(FRAC_PI_2, radius + 0.1, 0.13);
    p.leather.quad(
        [tip, top + side * 0.05, top - side * 0.05, tip],
        [Vec2::ZERO; 4],
        rgb(230, 40, 40),
    );
    let last = p.leather.len() - 4;
    for v in &mut p.leather.vertices[last..] {
        v.normal = n.extend(0.0);
    }
    ball(&mut p.gilt, top + Vec3::Y * 0.03, vec3(0.09, 0.07, 0.05), 8, GOLD);
    p.halos.push((c + n * 0.3, 0.9, Color::new(1.0, 0.8, 0.5, 0.22)));
}

/// Velvet ropes on brass posts before the cashier's cage.
fn ropes(p: &mut Parts) {
    let z = -HZ + 1.0;
    let post = |x: f32| vec3(x, 0.0, z);
    for x in [-1.7f32, -0.65, 0.65, 1.7] {
        p.gilt.lathe(
            post(x),
            &[
                (0.0, 0.15),
                (0.02, 0.15),
                (0.035, 0.05),
                (0.06, 0.025),
                (0.9, 0.022),
                (0.92, 0.04),
                (0.95, 0.04),
                (0.96, 0.02),
            ],
            p.segs.min(10),
            GOLD,
        );
        ball(&mut p.gilt, post(x) + Vec3::Y * 0.99, Vec3::splat(0.04), 8, GOLD);
    }
    for (a, b) in [(-1.7f32, -0.65f32), (0.65, 1.7)] {
        let steps = if p.medium { 8 } else { 4 };
        let pts: Vec<Vec3> = (0..=steps)
            .map(|k| {
                let t = k as f32 / steps as f32;
                vec3(a + (b - a) * t, 0.9 - 0.72 * t * (1.0 - t), z)
            })
            .collect();
        path(&mut p.leather, &pts, 0.022, 6, VELVET);
        for x in [a, b] {
            let s = if x == a { 1.0 } else { -1.0 };
            p.gilt.cuboid(vec3(x + s * 0.03, 0.9, z), vec3(0.05, 0.03, 0.03), 0.0, GOLD, 1.0);
        }
    }
}

/// A bar cart of brass and glass: a champagne bucket, bottles and coupes.
fn bar_cart(p: &mut Parts, f: Frame) {
    let (hw, hd) = (0.42f32, 0.24f32);
    for (sx, sz) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let (x, z) = (sx * hw, sz * hd);
        tube(&mut p.gilt, f.p(x, 0.09, z), f.p(x, 0.9, z), 0.012, 6, GOLD);
        ring(&mut p.gilt, f.p(x, 0.055, z), f.dir(1.0, 0.0, 0.0), 0.045, 0.012, 8, GOLD);
        ball(&mut p.gilt, f.p(x, 0.92, z), Vec3::splat(0.02), 6, GOLD);
    }
    for y in [0.3f32, 0.82] {
        f.solid(
            &mut p.glass,
            vec3(0.0, y, 0.0),
            vec3(2.0 * hw, 0.012, 2.0 * hd),
            rgb(170, 200, 196),
        );
        for sz in [-1.0f32, 1.0] {
            tube(
                &mut p.gilt,
                f.p(-hw, y + 0.04, sz * hd),
                f.p(hw, y + 0.04, sz * hd),
                0.008,
                5,
                GOLD,
            );
        }
        for sx in [-1.0f32, 1.0] {
            tube(
                &mut p.gilt,
                f.p(sx * hw, y + 0.04, -hd),
                f.p(sx * hw, y + 0.04, hd),
                0.008,
                5,
                GOLD,
            );
        }
    }
    // The handle.
    path(
        &mut p.gilt,
        &[f.p(hw, 0.9, -hd), f.p(hw + 0.12, 0.98, -hd), f.p(hw + 0.12, 0.98, hd), f.p(hw, 0.9, hd)],
        0.012,
        6,
        GOLD,
    );
    // The bucket with its bottle, bottles below, coupes beside.
    let bucket = f.p(-0.18, 0.826, 0.0);
    p.glass.lathe(
        bucket,
        &[(0.0, 0.08), (0.01, 0.09), (0.2, 0.12), (0.215, 0.13), (0.22, 0.12), (0.21, 0.11)],
        14,
        rgb(206, 208, 214),
    );
    p.plain.disc(bucket + Vec3::Y * 0.19, 0.112, 12, rgb(214, 228, 236));
    let neck = bucket + vec3(0.03, 0.1, 0.02);
    let tip = neck + vec3(0.07, 0.3, 0.03);
    tube(&mut p.glass, neck, neck.lerp(tip, 0.55), 0.04, 8, rgb(20, 70, 40));
    tube(&mut p.glass, neck.lerp(tip, 0.55), tip, 0.017, 8, rgb(20, 70, 40));
    tube(&mut p.gilt, neck.lerp(tip, 0.78), tip + (tip - neck) * 0.03, 0.02, 8, GOLD);
    bottles(&mut p.glass, f.p(-0.3, 0.306, -0.05), f.dir(1.0, 0.0, 0.0), 6, 6);
    for (x, z) in [(0.12f32, 0.08f32), (0.24, -0.05), (0.3, 0.1)] {
        p.glass.lathe(
            f.p(x, 0.826, z),
            &[(0.0, 0.03), (0.004, 0.006), (0.07, 0.005), (0.09, 0.045), (0.115, 0.05)],
            10,
            rgb(226, 232, 236),
        );
    }
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three green glass shades fringed in gold, on a
/// brass bar with scrolls, hung by two rods.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let grow = reach - 0.45;
    let segs = if quality != Quality::Low { 28 } else { 18 };
    let rim = 0.18;
    let brass_c = rgb(214, 166, 80);
    let mut shades = MeshBuilder::default();
    let mut brass = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let bar_y = LAMP_Y + 0.34;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        shades.lathe(
            at,
            &[
                (0.0, rim),
                (0.012, rim * 0.985),
                (0.05, 0.155),
                (0.095, 0.11),
                (0.13, 0.07),
                (0.155, 0.045),
                (0.17, 0.04),
            ],
            segs,
            rgb(12, 120, 70),
        );
        glow.lathe(at, &[(0.003, rim * 0.96), (0.09, rim * 0.62)], segs, rgb(255, 244, 214));
        glow.disc(at + Vec3::Y * 0.05, 0.035, 16, rgb(255, 253, 244));
        // The fringe: a gold braid round the rim and tassels under it.
        ring(&mut brass, at + Vec3::Y * 0.004, Vec3::Y, rim, 0.006, segs / 2, brass_c);
        if quality >= Quality::Medium {
            let n = 30;
            for k in 0..n {
                let a = k as f32 / n as f32 * TAU;
                let d = vec3(a.cos(), 0.0, a.sin());
                let side = vec3(-d.z, 0.0, d.x) * 0.008;
                let top = at + d * rim;
                let c = if k % 2 == 0 { brass_c } else { rgb(170, 124, 50) };
                brass.quad(
                    [
                        top - side - Vec3::Y * 0.035,
                        top + side - Vec3::Y * 0.035,
                        top + side,
                        top - side,
                    ],
                    [Vec2::ZERO; 4],
                    c,
                );
                let last = brass.len() - 4;
                for v in &mut brass.vertices[last..] {
                    v.normal = d.extend(0.0);
                }
            }
        }
        // The cap and the stem up to the bar.
        brass.lathe(
            at + Vec3::Y * 0.165,
            &[
                (0.0, 0.048),
                (0.012, 0.05),
                (0.03, 0.03),
                (0.05, 0.016),
                (0.07, 0.022),
                (0.085, 0.01),
            ],
            16,
            brass_c,
        );
        tube(&mut brass, at + Vec3::Y * 0.24, vec3(x, bar_y, 0.0), 0.008, 8, brass_c);
        ball(&mut brass, vec3(x, bar_y, 0.0), Vec3::splat(0.03), 10, brass_c);
    }
    // The bar, its finials and the scrolls between the stems.
    let end = 0.72 + grow;
    tube(&mut brass, vec3(-end, bar_y, 0.0), vec3(end, bar_y, 0.0), 0.014, 10, brass_c);
    for s in [-1.0f32, 1.0] {
        let tip = vec3(s * end, bar_y, 0.0);
        ball(&mut brass, tip, Vec3::splat(0.028), 10, brass_c);
        brass.lathe(tip - Vec3::Y * 0.09, &[(0.0, 0.0), (0.03, 0.014), (0.07, 0.008)], 8, brass_c);
        if quality >= Quality::Medium {
            // A scroll each side of the middle stem, curling under the bar.
            let mid = s * reach * 0.5;
            let w = reach * 0.36;
            let pts: Vec<Vec3> = (0..=10)
                .map(|k| {
                    let t = k as f32 / 10.0;
                    let a = t * PI;
                    vec3(mid - w * a.cos(), bar_y - 0.1 * a.sin(), 0.0)
                })
                .collect();
            path(&mut brass, &pts, 0.006, 6, brass_c);
            ball(&mut brass, vec3(mid, bar_y - 0.1, 0.0), Vec3::splat(0.016), 8, brass_c);
        }
        // The rods to the ceiling, each with a knop.
        let x = s * (reach * 0.5 + 0.1 * grow);
        tube(&mut brass, vec3(x, bar_y, 0.0), vec3(x, HEIGHT, 0.0), 0.007, 8, brass_c);
        brass.lathe(
            vec3(x, bar_y + 0.3, 0.0),
            &[(0.0, 0.008), (0.02, 0.022), (0.04, 0.008)],
            10,
            brass_c,
        );
        brass.lathe(
            vec3(x, HEIGHT - 0.03, 0.0),
            &[(0.0, 0.012), (0.02, 0.05), (0.03, 0.055)],
            12,
            brass_c,
        );
    }
    kit.add(shades, None, Surface::lit(0.9, 70.0, 0.12, 0.5), Layer::Lamp);
    kit.add(brass, None, Surface::lit(0.9, 60.0, 0.1, 0.45), Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The picture in the shop ---------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    // Green silk over a mahogany dado, a gilt cornice.
    gradient(wall, rgb(20, 62, 40), rgb(12, 44, 28), 5);
    let dado = wall.y + wall.h * 0.78;
    draw_rectangle(wall.x, dado, wall.w, wall.y + wall.h - dado, rgb(70, 30, 20));
    draw_line(wall.x, dado, wall.x + wall.w, dado, 1.5, rgb(214, 170, 80));
    draw_rectangle(wall.x, wall.y, wall.w, wall.h * 0.07, rgb(226, 214, 180));
    draw_line(
        wall.x,
        wall.y + wall.h * 0.08,
        wall.x + wall.w,
        wall.y + wall.h * 0.08,
        1.5,
        rgb(214, 170, 80),
    );
    // Ivory pilasters and arched mirrors in gilt frames between them.
    for k in 0..=4 {
        let x = wall.x + wall.w * k as f32 / 4.0;
        draw_rectangle(x - 2.5, wall.y + wall.h * 0.08, 5.0, wall.h * 0.92, rgb(222, 208, 176));
        draw_rectangle(x - 3.5, wall.y + wall.h * 0.1, 7.0, 2.5, rgb(214, 170, 80));
    }
    for k in [0usize, 3] {
        let x = wall.x + wall.w * (k as f32 + 0.5) / 4.0;
        let (w, top, bottom) = (wall.w * 0.11, wall.y + wall.h * 0.34, wall.y + wall.h * 0.7);
        draw_circle(x, top, w / 2.0 + 1.5, rgb(214, 170, 80));
        draw_rectangle(x - w / 2.0 - 1.5, top, w + 3.0, bottom - top + 1.5, rgb(214, 170, 80));
        draw_circle(x, top, w / 2.0, rgb(120, 150, 150));
        gradient(
            Rect::new(x - w / 2.0, top, w, bottom - top),
            rgb(120, 150, 150),
            rgb(110, 60, 60),
            4,
        );
        draw_line(
            x - w * 0.3,
            bottom - 2.0,
            x + w * 0.2,
            top - w * 0.2,
            1.0,
            rgba(255, 255, 255, 0.5),
        );
        draw_circle(x, top + 2.0, 1.6, rgb(255, 236, 170));
    }
    // The wheel of fortune.
    let (cx, cy, r) = (wall.x + wall.w * 0.375, wall.y + wall.h * 0.5, wall.h * 0.24);
    draw_circle(cx, cy, r + 2.0, rgb(214, 170, 80));
    let n = 12;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
        let c = match k % 6 {
            5 => rgb(226, 178, 70),
            k if k % 2 == 0 => rgb(170, 22, 28),
            _ => rgb(18, 18, 22),
        };
        draw_triangle(
            vec2(cx, cy),
            vec2(cx + r * a0.cos(), cy + r * a0.sin()),
            vec2(cx + r * a1.cos(), cy + r * a1.sin()),
            c,
        );
    }
    draw_circle(cx, cy, r * 0.2, rgb(214, 170, 80));
    draw_triangle(
        vec2(cx - 2.5, cy - r - 4.0),
        vec2(cx + 2.5, cy - r - 4.0),
        vec2(cx, cy - r + 3.0),
        rgb(230, 40, 40),
    );
    // Reel machines against the wall.
    for k in 0..3 {
        let x = wall.x + wall.w * (0.56 + k as f32 * 0.062);
        let (w, top) = (wall.w * 0.052, wall.y + wall.h * 0.42);
        let body = [rgb(120, 18, 26), rgb(22, 40, 110), rgb(120, 18, 26)][k];
        draw_circle(x + w / 2.0, top, w / 2.0, rgb(214, 170, 80));
        draw_rectangle(x, top, w, wall.y + wall.h - top, body);
        draw_rectangle(x + 1.0, top + 1.0, w - 2.0, wall.h * 0.08, rgb(255, 214, 110));
        draw_rectangle(x + 1.0, top + wall.h * 0.13, w - 2.0, wall.h * 0.12, rgb(250, 244, 220));
        draw_line(
            x + 1.0,
            top + wall.h * 0.19,
            x + w - 1.0,
            top + wall.h * 0.19,
            1.0,
            rgb(230, 40, 40),
        );
        draw_rectangle(x + 1.0, top + wall.h * 0.33, w - 2.0, wall.h * 0.16, rgb(60, 90, 200));
    }
    // A chandelier each side: a gilt stem and a cloud of lights.
    for fx in [0.14f32, 0.9] {
        let (x, y) = (wall.x + wall.w * fx, wall.y + wall.h * 0.2);
        draw_line(x, wall.y, x, y, 1.0, rgb(214, 170, 80));
        draw_ellipse(x, y + 3.0, wall.w * 0.07, wall.h * 0.1, rgba(255, 220, 150, 0.16));
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU;
            let (px, py) = (x + wall.w * 0.045 * a.cos(), y + 3.0 + wall.h * 0.05 * a.sin());
            draw_circle(px, py, 1.3, rgb(255, 240, 190));
        }
        quad(
            vec2(x - wall.w * 0.045, y + 1.0),
            vec2(x + wall.w * 0.045, y + 1.0),
            vec2(x + 2.0, y + wall.h * 0.12),
            vec2(x - 2.0, y + wall.h * 0.12),
            rgba(230, 236, 246, 0.35),
        );
    }
    // The red carpet with its gold trellis.
    gradient(floor, rgb(120, 16, 24), rgb(78, 8, 16), 4);
    for k in -6..14 {
        let x = floor.x + floor.w * k as f32 / 8.0;
        for s in [-1.0f32, 1.0] {
            let (x0, x1) = (x, x + s * floor.h * 2.2);
            let (lo, hi) = (floor.x, floor.x + floor.w);
            // Clipped to the floor's sides.
            let t0 = if x0 < lo {
                (lo - x0) / (x1 - x0)
            } else if x0 > hi {
                (hi - x0) / (x1 - x0)
            } else {
                0.0
            };
            let t1 = if x1 < lo {
                (lo - x0) / (x1 - x0)
            } else if x1 > hi {
                (hi - x0) / (x1 - x0)
            } else {
                1.0
            };
            if !(0.0..=1.0).contains(&t0) || !(0.0..=1.0).contains(&t1) || t0 >= t1 {
                continue;
            }
            draw_line(
                x0 + (x1 - x0) * t0,
                floor.y + floor.h * t0,
                x0 + (x1 - x0) * t1,
                floor.y + floor.h * t1,
                1.0,
                rgba(214, 170, 80, 0.55),
            );
        }
    }
    // The lamp: green shades on a brass bar.
    let bar = wall.y + wall.h * 0.2;
    draw_line(
        table_c.x - table_w * 0.3,
        bar,
        table_c.x + table_w * 0.3,
        bar,
        1.5,
        rgb(214, 170, 80),
    );
    shades(vec2(table_c.x, wall.y + wall.h * 0.34), table_w, rgb(16, 120, 72), bar);
}
