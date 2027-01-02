//! Jazz club: a jazz club after hours. A small stage hung with red velvet, a baby grand with its lid up, a double bass, a drum kit, a
//! saxophone and an old microphone under coloured spotlights; a curved bar
//! with a brass rail and backlit a quilted leather banquette,
//! round tables with candles in red glasses, portraits and record sleeves
//! on midnight blue walls.
//!
//! Built like every hall (see [`crate::halls`]): from code, with the light
//! baked into the vertices, the same size as the others so the cameras fit.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::hall_textures::{mix, smooth, to8};
use crate::halls::{
    BRASS, GLASS, LEATHER, Lighting, SATIN, VARNISH, Wall, add_glow, band, cell, lamp_xs, light,
    potted_plant, rgb, table_lights, walls,
};
use crate::living::Fire;
use crate::more_halls::both;
use crate::room::{HEIGHT, HX, HZ, disc_facing, picture as board, tube};
use crate::scene::LAMP_Y;
use crate::textures::{self, Pixels, fbm, hash, image, noise};

/// How fast what the polished floor reflects fades with height above it
/// (0: the floor does not reflect).
pub const MIRROR_FADE: f32 = 1.1;

/// The height of the stage.
const STAGE: f32 = 0.3;
/// How far the stage comes out from the left wall.
const STAGE_X: f32 = -HX + 1.85;
/// Half the width of the stage.
const STAGE_Z: f32 = 2.75;
/// The top of the wood panelling round the room.
const DADO: f32 = 0.95;
/// The front of the bar, along the back wall.
const BAR_Z: f32 = -2.95;
/// The top of the bar.
const BAR_TOP: f32 = 1.08;

const GOLD: Color = Color::new(0.84, 0.66, 0.32, 1.0);
const LACQUER: Color = Color::new(0.06, 0.058, 0.066, 1.0);
const CHROME: Color = Color::new(0.78, 0.8, 0.83, 1.0);
const VELVET: Color = Color::new(0.62, 0.07, 0.09, 1.0);
const IRON: Color = Color::new(0.1, 0.1, 0.11, 1.0);
const OXBLOOD: Color = Color::new(0.5, 0.11, 0.1, 1.0);
const BENTWOOD: Color = Color::new(0.24, 0.12, 0.07, 1.0);
const WALNUT: Color = Color::new(0.8, 0.72, 0.66, 1.0);

/// The hall's colour as the balls, the varnish and the brass reflect it.
pub fn tint() -> Vec3 {
    vec3(0.09, 0.06, 0.1)
}

/// The haze under the lamp: its shade's radius and its colour.
pub fn haze() -> (f32, Color) {
    (0.17, Color::new(1.0, 0.84, 0.6, 1.0))
}

// --- Textures ------------------------------------------------------------------

/// The floor: black and oxblood tiles laid on the diagonal, worn where
/// people walk, with thin dark joints (tileable; six diamonds across).
fn tiles() -> Pixels {
    image(512, |u, v| {
        let n = 3.0;
        let (a, b) = ((u + v) * n, (u - v) * n);
        let (ia, ib) = (a.floor(), b.floor());
        let (fa, fb) = (a - ia, b - ib);
        let dark = (ia as i32 + ib as i32).rem_euclid(2) == 0;
        // The tile's own number, the same across the texture's edges.
        let (cu, cv) = ((ia + ib + 1.0) / (2.0 * n), (ia - ib) / (2.0 * n));
        let key = (
            ((cu * 2.0 * n).round() as i32).rem_euclid(2 * n as i32),
            ((cv * 2.0 * n).round() as i32).rem_euclid(2 * n as i32),
        );
        let tone = hash(key.0, key.1, 611) - 0.5;
        let veins = (fbm(u * 6.0, v * 6.0, 6, 613, 4) - 0.5).abs();
        let vein = 1.0 - smooth(0.0, 0.035, veins);
        let cloud = fbm(u * 3.0, v * 3.0, 3, 617, 4);
        let grain = noise(u * 96.0, v * 96.0, 96, 619) - 0.5;
        let mut c = if dark {
            mix([0.04, 0.04, 0.047], [0.15, 0.15, 0.17], vein * 0.45)
        } else {
            mix([0.2, 0.05, 0.048], [0.34, 0.15, 0.11], vein * 0.5)
        };
        let k = 1.0 + tone * 0.22 + (cloud - 0.5) * 0.4 + grain * 0.06;
        c = [c[0] * k, c[1] * k, c[2] * k];
        // Joints, and a soft worn edge to each tile.
        let edge = fa.min(1.0 - fa).min(fb.min(1.0 - fb));
        let joint = 1.0 - smooth(0.012, 0.03, edge);
        c = mix(c, [0.02, 0.018, 0.018], joint * 0.9);
        let bevel = smooth(0.03, 0.08, edge);
        to8([
            c[0] * (0.86 + 0.14 * bevel),
            c[1] * (0.86 + 0.14 * bevel),
            c[2] * (0.86 + 0.14 * bevel),
        ])
    })
}

/// The wallpaper: midnight blue with a tone-on-tone pattern of fans, like
/// scales, each with a pale rim and fine ribs (tileable; four fans across).
fn fans() -> Pixels {
    image(256, |u, v| {
        let rows = 4.0;
        let y = v * rows;
        let row = y.floor();
        let fy = y - row;
        let x = u * rows + if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
        let fx = x - x.floor() - 0.5;
        let radius = 0.75;
        // A fan of this row, or the one of the row above that shows behind.
        let own = (fx * fx + (1.0 - fy) * (1.0 - fy)).sqrt();
        let (r, ang) = if own < radius {
            (own / radius, fx.atan2(1.0 - fy))
        } else {
            let cx = fx - 0.5 * fx.signum();
            ((cx * cx + fy * fy).sqrt() / radius, cx.atan2(-fy))
        };
        let rim = smooth(0.86, 0.93, r) * (1.0 - smooth(0.96, 1.0, r));
        let rings = (0.5 + 0.5 * (r * 5.0 * TAU).cos()).powi(6) * (1.0 - smooth(0.8, 0.9, r));
        let ribs = (0.5 + 0.5 * (ang * 14.0).cos()).powi(8) * smooth(0.15, 0.4, r);
        let cloth = noise(u * 128.0, v * 128.0, 128, 631) - 0.5;
        let cloud = fbm(u * 4.0, v * 4.0, 4, 633, 3) - 0.5;
        let mut c = mix([0.075, 0.105, 0.22], [0.05, 0.07, 0.16], r);
        c = mix(c, [0.16, 0.22, 0.4], rings * 0.3 + ribs * 0.22);
        c = mix(c, [0.42, 0.38, 0.36], rim * 0.55);
        let k = 1.0 + cloth * 0.12 + cloud * 0.22;
        to8([c[0] * k, c[1] * k, c[2] * k])
    })
}

/// Dark walnut boards, their grain running up the texture (tileable; four
/// boards across).
fn walnut() -> Pixels {
    image(256, |u, v| {
        let boards = 4.0;
        let x = u * boards;
        let board = x.floor() as i32;
        let fx = x - x.floor();
        let shift = hash(board, 0, 641);
        let grain = fbm(u * 48.0, (v + shift) * 3.0, 3, 643 + board as u32, 4);
        let figure = fbm(u * 6.0 + shift * 3.0, v * 2.0, 2, 647, 3);
        let ring = (0.5 + 0.5 * ((figure * 9.0 + u * 20.0) * TAU).sin()).powi(3);
        let mut c = mix([0.16, 0.085, 0.045], [0.4, 0.23, 0.12], grain * 0.7 + ring * 0.3);
        let tone = 0.85 + hash(board, 1, 649) * 0.3;
        let gap = 1.0 - smooth(0.0, 0.03, fx.min(1.0 - fx));
        c = mix([c[0] * tone, c[1] * tone, c[2] * tone], [0.04, 0.022, 0.014], gap * 0.85);
        to8(c)
    })
}

/// Velvet: a pale nap with soft streaks down it, to be tinted (tileable).
fn nap() -> Pixels {
    image(128, |u, v| {
        let streak = fbm(u * 24.0, v * 2.0, 2, 653, 3);
        let pile = noise(u * 64.0, v * 64.0, 64, 655);
        let l = 0.72 + streak * 0.22 + pile * 0.08;
        to8([l, l, l])
    })
}

/// Buttoned leather: diamonds that swell between deep buttons, pale so it
/// takes any tint (tileable; four diamonds across).
fn quilt() -> Pixels {
    image(256, |u, v| {
        let n = 4.0;
        let (a, b) = ((u + v) * n, (u - v) * n);
        let (fa, fb) = (a - a.floor(), b - b.floor());
        let swell = ((fa * PI).sin() * (fb * PI).sin()).max(0.0).powf(0.45);
        // Lit from above: the upper side of each diamond is brighter.
        let lean = (fa - 0.5) * -0.16 + (fb - 0.5) * 0.16;
        let corner = (fa.min(1.0 - fa).powi(2) + fb.min(1.0 - fb).powi(2)).sqrt();
        let button = 1.0 - smooth(0.05, 0.085, corner);
        let glint = 1.0 - smooth(0.0, 0.035, corner);
        let hide = fbm(u * 40.0, v * 40.0, 40, 661, 3) - 0.5;
        let l = (0.42 + 0.5 * swell + lean + hide * 0.1) * (1.0 - button * 0.55) + glint * 0.5;
        to8([l, l, l * 0.98])
    })
}

/// A pressed tin ceiling painted dark: square coffers with a raised border
/// and a rosette in each (tileable; two coffers across).
fn tin() -> Pixels {
    let height = |u: f32, v: f32| {
        let (x, y) = ((u * 2.0).fract() - 0.5, (v * 2.0).fract() - 0.5);
        let square = x.abs().max(y.abs());
        let border = smooth(0.4, 0.44, square) - smooth(0.47, 0.5, square) * 0.7;
        let step = smooth(0.3, 0.33, square) * 0.5;
        let r = (x * x + y * y).sqrt();
        let petals = 0.5 + 0.5 * (y.atan2(x) * 8.0).cos();
        let rosette = (1.0 - smooth(0.1, 0.2 + 0.06 * petals, r)) * 0.9;
        let boss = (1.0 - smooth(0.0, 0.06, r)) * 0.5;
        border + step + rosette + boss
    };
    image(256, |u, v| {
        let e = 1.5 / 256.0;
        let slope = height(u + e, v + e) - height(u - e, v - e);
        let h = height(u, v);
        let wear = fbm(u * 8.0, v * 8.0, 8, 671, 4);
        let l = 0.5 + slope * 1.1 + h * 0.12 + (wear - 0.5) * 0.25;
        let c = mix([0.06, 0.065, 0.09], [0.3, 0.3, 0.36], l);
        // Old gilding still shows on the high points.
        to8(mix(c, [0.5, 0.38, 0.18], (h - 0.9).max(0.0) * 1.2 * wear))
    })
}

/// How far a point is from a segment.
fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let t = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
    (pa - ba * t).length()
}

/// A portrait in flat planes of colour, as the painters of the club's
/// great years made them: a head in two halves, a hat or a horn (nobody
/// real; `x`, `y` in 0..1, `k` picks the picture).
fn portrait(k: usize, x: f32, y: f32) -> [f32; 3] {
    const PALETTES: [[[f32; 3]; 5]; 4] = [
        [
            [0.1, 0.2, 0.42],
            [0.82, 0.6, 0.2],
            [0.56, 0.3, 0.16],
            [0.86, 0.5, 0.3],
            [0.7, 0.14, 0.12],
        ],
        [
            [0.62, 0.14, 0.12],
            [0.12, 0.3, 0.4],
            [0.36, 0.2, 0.14],
            [0.8, 0.62, 0.42],
            [0.9, 0.78, 0.4],
        ],
        [
            [0.84, 0.66, 0.26],
            [0.2, 0.36, 0.34],
            [0.3, 0.16, 0.12],
            [0.6, 0.34, 0.2],
            [0.14, 0.16, 0.3],
        ],
        [
            [0.16, 0.34, 0.36],
            [0.74, 0.24, 0.16],
            [0.7, 0.46, 0.28],
            [0.4, 0.22, 0.14],
            [0.9, 0.8, 0.6],
        ],
    ];
    let [back_a, back_b, skin_a, skin_b, accent] = PALETTES[k % 4];
    let p = vec2(x, y);
    let lean = [0.06, -0.05, 0.03, -0.07][k % 4];
    // The ground: two planes that meet on a slanting line, and a disc.
    let mut c = if x + (y - 0.5) * (0.5 + lean * 4.0) < 0.5 { back_a } else { back_b };
    let sun = vec2(0.5 - lean * 5.0, 0.24);
    if (p - sun).length() < 0.2 {
        c = mix(c, accent, 0.55);
    }
    // Shoulders and a neck.
    let shoulder = 0.84 - (1.0 - ((x - 0.5) / 0.46).powi(2)).max(0.0).sqrt() * 0.14;
    if y > shoulder {
        c = if x < 0.5 + lean { [0.07, 0.07, 0.09] } else { [0.14, 0.13, 0.17] };
        // A shirt front and a tie.
        if (x - 0.5 - lean).abs() < (y - shoulder) * 0.35 {
            c = [0.9, 0.87, 0.8];
        }
        if (x - 0.5 - lean).abs() < 0.03 && y > shoulder + 0.03 {
            c = accent;
        }
    }
    let head = vec2(0.5 + lean, 0.44);
    if (x - head.x).abs() < 0.07 && y > 0.6 && y <= shoulder + 0.02 {
        c = mix(skin_a, [0.0, 0.0, 0.0], 0.25);
    }
    // The head: an egg in two halves, a dark plane under the cheek.
    let e = vec2((x - head.x) / 0.17, (y - head.y) / 0.23);
    if e.length() < 1.0 {
        c = if x < head.x + (y - head.y) * 0.3 { skin_a } else { skin_b };
        if e.y > 0.35 && e.x < -0.1 {
            c = mix(c, [0.0, 0.0, 0.0], 0.3);
        }
        // The eyes: one an almond, one a dot; the nose a line; the mouth.
        let eye_a = vec2(head.x - 0.07, head.y - 0.03);
        let eye_b = vec2(head.x + 0.075, head.y - 0.04);
        if seg(p, eye_a - vec2(0.03, 0.0), eye_a + vec2(0.03, 0.0)) < 0.013 {
            c = [0.05, 0.04, 0.05];
        }
        if (p - eye_b).length() < 0.02 {
            c = [0.05, 0.04, 0.05];
        }
        if seg(p, vec2(head.x, head.y - 0.05), vec2(head.x + 0.02, head.y + 0.07)) < 0.008 {
            c = [0.08, 0.05, 0.05];
        }
        if seg(p, vec2(head.x - 0.04, head.y + 0.14), vec2(head.x + 0.05, head.y + 0.135)) < 0.012 {
            c = mix(accent, [0.3, 0.05, 0.05], 0.5);
        }
    }
    match k % 4 {
        0 => {
            // A hat with a wide brim.
            if seg(p, vec2(head.x - 0.26, 0.27), vec2(head.x + 0.24, 0.24)) < 0.022 {
                c = [0.08, 0.07, 0.09];
            }
            if (x - head.x).abs() < 0.15 && y > 0.1 && y < 0.25 {
                c = [0.11, 0.1, 0.13];
            }
            if (x - head.x).abs() < 0.15 && (y - 0.215).abs() < 0.018 {
                c = accent;
            }
        }
        1 => {
            // A horn raised across the picture, its bell a wedge.
            let (a, b) = (vec2(head.x + 0.03, head.y + 0.14), vec2(0.93, 0.5));
            if seg(p, a, b) < 0.016 {
                c = accent;
            }
            let along = (p - b).dot((b - a).normalize());
            let across = (p - b).perp_dot((b - a).normalize()).abs();
            if along > -0.11 && along < 0.0 && across < 0.015 + (along + 0.11) * 0.55 {
                c = accent;
            }
        }
        2 => {
            // Hair piled high, and a ring in the ear.
            let h = vec2((x - head.x) / 0.21, (y - 0.25) / 0.14);
            if h.length() < 1.0 && y < head.y - 0.1 {
                c = [0.07, 0.05, 0.06];
            }
            let ring = (p - vec2(head.x - 0.17, head.y + 0.1)).length();
            if (ring - 0.035).abs() < 0.009 {
                c = accent;
            }
        }
        _ => {
            // A cap, and dark glasses.
            let h = vec2((x - head.x) / 0.18, (y - 0.26) / 0.09);
            if h.length() < 1.0 && y < 0.28 {
                c = accent;
            }
            if seg(p, vec2(head.x - 0.12, head.y - 0.035), vec2(head.x + 0.13, head.y - 0.045))
                < 0.028
            {
                c = [0.04, 0.04, 0.05];
            }
        }
    }
    c
}

/// The sleeve of a record: a bold design of circles, bars and waves, with
/// a row of blocks where a title would be (no words; `k` picks the sleeve).
fn sleeve(k: usize, x: f32, y: f32) -> [f32; 3] {
    const CREAM: [f32; 3] = [0.9, 0.85, 0.72];
    const INK: [f32; 3] = [0.06, 0.06, 0.08];
    const RED: [f32; 3] = [0.76, 0.16, 0.12];
    const BLUE: [f32; 3] = [0.12, 0.26, 0.56];
    const MUSTARD: [f32; 3] = [0.86, 0.64, 0.16];
    const TEAL: [f32; 3] = [0.1, 0.42, 0.42];
    let p = vec2(x, y);
    let mut c = match k % 8 {
        0 => {
            // A black disc half off the sleeve, a red one in its middle.
            let d = (p - vec2(0.68, 0.62)).length();
            if d < 0.09 {
                RED
            } else if d < 0.46 {
                if ((d * 60.0) as i32) % 3 == 0 { [0.12, 0.12, 0.14] } else { INK }
            } else {
                MUSTARD
            }
        }
        1 => {
            // Rays fanning from a corner.
            let a = (1.0 - y).atan2(x);
            if ((a / FRAC_PI_2 * 9.0) as i32) % 2 == 0 { BLUE } else { CREAM }
        }
        2 => {
            // Arcs from a corner, like ripples.
            let d = (p - vec2(0.0, 1.0)).length();
            let band = (d * 7.0) as i32;
            if d > 1.05 {
                INK
            } else {
                [INK, RED, INK, CREAM, INK, MUSTARD, INK, RED][band.rem_euclid(8) as usize]
            }
        }
        3 => {
            // Bars of uneven height, like keys.
            let col = (x * 7.0) as i32;
            let top = 0.25 + hash(col, 0, 681) * 0.5;
            if y > top && (x * 7.0).fract() > 0.14 {
                [BLUE, RED, INK][(col.rem_euclid(3)) as usize]
            } else {
                CREAM
            }
        }
        4 => {
            // Dots that grow down the sleeve.
            let (gx, gy) = ((x * 6.0).fract() - 0.5, (y * 6.0).fract() - 0.5);
            let r = 0.12 + (y * 6.0).floor() * 0.055;
            if (gx * gx + gy * gy).sqrt() < r { CREAM } else { RED }
        }
        5 => {
            // Saw teeth in bands.
            let row = (y * 4.0) as i32;
            let t = (x * 5.0 + row as f32 * 0.5).fract();
            if (y * 4.0).fract() > (t - 0.5).abs() * 2.0 {
                [INK, CREAM][(row.rem_euclid(2)) as usize]
            } else {
                TEAL
            }
        }
        6 => {
            // A half disc over a horizon of fine lines.
            let d = (p - vec2(0.5, 0.6)).length();
            if y < 0.6 && d < 0.32 {
                BLUE
            } else if y > 0.6 && ((y * 40.0) as i32) % 2 == 0 {
                INK
            } else {
                CREAM
            }
        }
        _ => {
            // Waves, one above the other.
            let w = y * 5.0 + (x * TAU * 2.0).sin() * 0.35;
            if (w as i32) % 2 == 0 { MUSTARD } else { INK }
        }
    };
    // Where the title would be: a row of small blocks of uneven length.
    if y > 0.06 && y < 0.13 && x > 0.07 {
        let block = (x * 9.0) as i32;
        if (x * 9.0).fract() < 0.3 + hash(block, k as i32, 683) * 0.6 && block < 5 {
            c = if k % 8 == 2 || k % 8 == 7 { CREAM } else { INK };
        }
    }
    c
}

/// The club's pictures on one sheet: four portraits across the top half,
/// eight record sleeves in the bottom half.
fn pictures() -> Pixels {
    image(512, |u, v| {
        let grit = 0.94 + fbm(u * 60.0, v * 60.0, 60, 691, 3) * 0.12;
        let c = if v < 0.5 {
            let k = ((u * 4.0) as usize).min(3);
            portrait(k, (u * 4.0).fract(), v * 2.0)
        } else {
            let (col, row) = (((u * 4.0) as usize).min(3), (((v - 0.5) * 4.0) as usize).min(1));
            sleeve(col + 4 * row, (u * 4.0).fract(), ((v - 0.5) * 4.0).fract())
        };
        to8([c[0] * grit, c[1] * grit, c[2] * grit])
    })
}

// --- Shapes --------------------------------------------------------------------

fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// A point on a wall: `s` metres along it, `y` up, `out` into the room.
fn on_wall(w: &Wall, s: f32, y: f32, out: f32) -> Vec3 {
    w.start + w.along * s + Vec3::Y * y + w.inward * out
}

/// Adds `part` to `mb`.
fn append(mb: &mut MeshBuilder, part: MeshBuilder) {
    let base = mb.len() as u16;
    mb.vertices.extend(part.vertices);
    mb.indices.extend(part.indices.iter().map(|i| i + base));
}

/// Adds `part`, made about the origin, moved and turned by `m`.
fn placed(mb: &mut MeshBuilder, mut part: MeshBuilder, m: Mat4) {
    for v in &mut part.vertices {
        v.position = m.transform_point3(v.position);
        v.normal = m.transform_vector3(v.normal.truncate()).normalize_or_zero().extend(0.0);
    }
    append(mb, part);
}

/// A turned shape (see [`MeshBuilder::lathe`]) about any axis.
fn turned(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
) {
    let mut part = MeshBuilder::default();
    part.lathe(Vec3::ZERO, profile, segs, color);
    let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or_zero());
    placed(mb, part, Mat4::from_rotation_translation(turn, at));
}

/// A turned shape like [`turned`], open at its top: a hoop, the inside
/// of a shade.
fn spun(
    mb: &mut MeshBuilder,
    at: Vec3,
    axis: Vec3,
    profile: &[(f32, f32)],
    segs: u32,
    color: Color,
) {
    let mut part = MeshBuilder::default();
    part.lathe(Vec3::ZERO, profile, segs, color);
    if profile.last().is_some_and(|p| p.1 > 1e-4) {
        // The lathe closes a flat top: take that disc off again.
        part.vertices.truncate(part.vertices.len() - (1 + 2 * segs as usize));
        part.indices.truncate(part.indices.len() - 3 * segs as usize);
    }
    let turn = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or_zero());
    placed(mb, part, Mat4::from_rotation_translation(turn, at));
}

/// A quad whose lit side faces `out`.
fn face(mb: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, color: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[3], p[2], p[1], p[0]] } else { p };
    mb.quad_world_uv(p, color, 1.0);
}

/// A flat shape with the corners `pts` (seen from its middle), lit on the
/// side that faces `out`.
fn fan(mb: &mut MeshBuilder, pts: &[Vec3], out: Vec3, color: Color) {
    let c = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    let mut n = (pts[0] - c).cross(pts[1] - c).normalize_or_zero();
    if n.dot(out) < 0.0 {
        n = -n;
    }
    let ci = mb.push(c, vec2(c.x, c.z), n, color);
    let first = mb.len() as u16;
    for p in pts {
        mb.push(*p, vec2(p.x, p.z), n, color);
    }
    for k in 0..pts.len() as u16 {
        mb.indices.extend_from_slice(&[ci, first + k, first + (k + 1) % pts.len() as u16]);
    }
}

/// A flat rectangle in cells of about `cell`, so the baked light varies
/// across it; `u` × `v` faces the viewer.
fn panel(mb: &mut MeshBuilder, origin: Vec3, u: Vec3, v: Vec3, cell: f32, color: Color, uv: f32) {
    let n = |d: Vec3| (d.length() / cell).ceil().max(1.0) as u32;
    mb.grid(origin, u, v, n(u), n(v), color, uv);
}

/// A curved sheet of `nu` × `nv` cells: `f(s, t)` (both 0..1) gives each
/// point, its texture coordinates and its colour. Its normals follow the
/// curve and face `toward`.
fn sheet(
    mb: &mut MeshBuilder,
    (nu, nv): (u32, u32),
    toward: Vec3,
    f: impl Fn(f32, f32) -> (Vec3, Vec2, Color),
) {
    let first = mb.len() as u16;
    let e = 0.004;
    for j in 0..=nv {
        for i in 0..=nu {
            let (s, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let (p, uv, c) = f(s, t);
            let du = f((s + e).min(1.0), t).0 - f((s - e).max(0.0), t).0;
            let dv = f(s, (t + e).min(1.0)).0 - f(s, (t - e).max(0.0)).0;
            let mut n = du.cross(dv).normalize_or_zero();
            if n.dot(toward) < 0.0 {
                n = -n;
            }
            mb.push(p, uv, n, c);
        }
    }
    let row = nu as u16 + 1;
    for j in 0..nv as u16 {
        for i in 0..nu as u16 {
            let a = first + j * row + i;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A round pipe through `pts`, `radius(i)` thick at each: bentwood, brass
/// rails, the tubes of a horn, a neon sign.
fn pipe(
    mb: &mut MeshBuilder,
    pts: &[Vec3],
    radius: impl Fn(usize) -> f32,
    segs: u32,
    color: Color,
) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let tangent =
        |i: usize| (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
    let mut before = tangent(0);
    let side = if before.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let mut u = before.cross(side).normalize_or_zero();
    let first = mb.len() as u16;
    for (i, p) in pts.iter().enumerate() {
        let t = tangent(i);
        // Carried along the pipe, so it does not twist.
        u = Quat::from_rotation_arc(before, t) * u;
        u = (u - t * u.dot(t)).normalize_or_zero();
        let v = t.cross(u);
        for k in 0..=segs {
            let a = k as f32 / segs as f32 * TAU;
            let d = u * a.cos() + v * a.sin();
            mb.push(*p + d * radius(i), Vec2::ZERO, d, color);
        }
        before = t;
    }
    let row = segs as u16 + 1;
    for i in 0..n as u16 - 1 {
        for k in 0..segs as u16 {
            let a = first + i * row + k;
            mb.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
        }
    }
}

/// A ring of pipe round `center`, across `normal`.
fn ring(
    mb: &mut MeshBuilder,
    center: Vec3,
    normal: Vec3,
    radius: f32,
    r: f32,
    n: u32,
    color: Color,
) {
    let side = if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = side.cross(normal).normalize_or_zero();
    let v = normal.cross(u);
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * TAU;
            center + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    pipe(mb, &pts, |_| r, 5, color);
}

/// A ball.
fn ball(mb: &mut MeshBuilder, c: Vec3, r: f32, segs: u32, color: Color) {
    let rings = (segs / 2).max(3);
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * PI;
            (-a.cos() * r, a.sin() * r)
        })
        .collect();
    mb.lathe(c, &profile, segs, color);
}

/// A picture from the sheet of [`pictures`] on a wall, in a frame: `rect`
/// is its part of the sheet.
fn framed(
    p: &mut Parts,
    w: &Wall,
    (s, y): (f32, f32),
    (wide, tall): (f32, f32),
    rect: Rect,
    frame: Color,
    tint: Color,
) {
    let first = p.art.len();
    board(&mut p.art, on_wall(w, s, y, 0.035), w.along, Vec3::Y, wide, tall, tint);
    for v in &mut p.art.vertices[first..] {
        v.uv = vec2(rect.x + v.uv.x * rect.w, rect.y + v.uv.y * rect.h);
    }
    let b = if frame.r < 0.5 { 0.022 } else { 0.045 };
    if frame.r < 0.5 {
        // A plain dark frame: one board behind the sleeve.
        let size = w.along.abs() * (wide + 2.0 * b) + vec3(0.0, tall + 2.0 * b, 0.0);
        p.matte.cuboid(on_wall(w, s, y, 0.015), size + w.inward.abs() * 0.03, 0.0, frame, 1.0);
        return;
    }
    let frames = &mut p.brass;

    for sy in [-1.0f32, 1.0] {
        let c = on_wall(w, s, y + sy * (tall + b) / 2.0, 0.025);
        frames.cuboid(
            c,
            w.along.abs() * (wide + 2.0 * b) + vec3(0.0, b, 0.0) + w.inward.abs() * 0.05,
            0.0,
            frame,
            1.0,
        );
        let c = on_wall(w, s + sy * (wide + b) / 2.0, y, 0.025);
        frames.cuboid(
            c,
            w.along.abs() * b + vec3(0.0, tall, 0.0) + w.inward.abs() * 0.05,
            0.0,
            frame,
            1.0,
        );
    }
}

/// The meshes of the club, by what they are made of.
#[derive(Default)]
struct Parts {
    /// Walnut: panelling, the stage, the bar.
    wood: MeshBuilder,
    /// Piano lacquer and other gloss black.
    lacquer: MeshBuilder,
    /// Polished brass.
    brass: MeshBuilder,
    /// Chrome and glass.
    chrome: MeshBuilder,
    /// Plain varnished wood: the bass, the chairs, the drums.
    varnish: MeshBuilder,
    /// Paint, iron, paper: anything dull.
    matte: MeshBuilder,
    /// Buttoned leather.
    quilt: MeshBuilder,
    /// Smooth leather.
    hide: MeshBuilder,
    /// Velvet.
    velvet: MeshBuilder,
    /// Pictures and record sleeves.
    art: MeshBuilder,
    /// What shines by itself.
    glow: MeshBuilder,
    /// Pools of light on the floor and the stage.
    pools: MeshBuilder,
    /// The beams of the spotlights.
    beams: MeshBuilder,
    halos: Vec<(Vec3, f32, Color)>,
}

/// How many sides a round thing gets at each quality.
#[derive(Clone, Copy)]
struct Detail {
    medium: bool,
    high: bool,
}

impl Detail {
    fn segs(self, n: u32) -> u32 {
        if self.high {
            n
        } else if self.medium {
            (n * 2 / 3).max(6)
        } else {
            (n / 2).max(5)
        }
    }
}

/// Where the round tables stand, and which way their two chairs face
/// (none where people sit on the banquette).
const TABLES: [(f32, f32, Option<f32>); 8] = [
    (-2.4, 2.98, None),
    (-0.8, 2.98, None),
    (0.8, 2.98, None),
    (2.4, 2.98, None),
    (-2.65, -3.1, Some(0.0)),
    (-0.75, -3.1, Some(0.0)),
    (4.45, -1.15, Some(FRAC_PI_2)),
    (4.3, 2.35, Some(FRAC_PI_2)),
];

/// The spotlights over the stage: where each hangs along the pipe, what it
/// lights, and its colour.
const SPOTS: [(f32, Vec3, [f32; 3]); 4] = [
    (-2.0, vec3(-4.55, 1.0, -1.7), [1.0, 0.74, 0.42]),
    (-0.7, vec3(-4.25, 1.2, 0.05), [1.0, 0.2, 0.16]),
    (0.7, vec3(-4.7, 1.1, 0.85), [0.25, 0.45, 1.0]),
    (2.0, vec3(-4.6, 0.8, 1.9), [0.85, 0.2, 0.5]),
];
/// Where the pipe of the spotlights hangs.
const PIPE: Vec2 = vec2(-2.95, HEIGHT - 0.2);

/// A bentwood chair: a round cane seat, a hooped back. `yaw` 0 faces +Z.
fn chair(p: &mut Parts, d: Detail, at: Vec3, yaw: f32) {
    let mut wood = MeshBuilder::default();
    let n = d.segs(9);
    let sides = if d.high { 5 } else { 4 };
    let seat = 0.45;
    // The back legs and the hoop of the back are one length of wood.
    let mut hoop = vec![vec3(-0.17, 0.0, -0.19), vec3(-0.155, seat, -0.15)];
    for k in 1..n {
        let a = k as f32 / n as f32 * PI;
        hoop.push(vec3(-0.155 * a.cos(), seat + 0.46 * a.sin().powf(0.7), -0.15 - 0.07 * a.sin()));
    }
    hoop.extend([vec3(0.155, seat, -0.15), vec3(0.17, 0.0, -0.19)]);
    pipe(&mut wood, &hoop, |_| 0.014, sides, BENTWOOD);
    let inner: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = k as f32 / n as f32 * PI;
            vec3(-0.095 * a.cos(), seat + 0.34 * a.sin().powf(0.8), -0.16 - 0.05 * a.sin())
        })
        .collect();
    pipe(&mut wood, &inner, |_| 0.011, sides, BENTWOOD);
    for sx in [-1.0f32, 1.0] {
        pipe(
            &mut wood,
            &[vec3(sx * 0.17, 0.0, 0.17), vec3(sx * 0.14, seat, 0.13)],
            |_| 0.014,
            sides,
            BENTWOOD,
        );
    }
    if d.medium {
        ring(&mut wood, vec3(0.0, 0.2, -0.01), Vec3::Y, 0.155, 0.009, d.segs(10), BENTWOOD);
    }
    wood.lathe(
        vec3(0.0, seat - 0.015, 0.0),
        &[(0.0, 0.0), (0.0, 0.195), (0.015, 0.205), (0.032, 0.2)],
        d.segs(14),
        BENTWOOD,
    );
    wood.disc(vec3(0.0, seat + 0.018, 0.0), 0.17, d.segs(14), rgb(176, 136, 78));
    placed(&mut p.varnish, wood, Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at));
}

/// A candle in a red glass; returns where its flame is.
fn candle(p: &mut Parts, d: Detail, at: Vec3) -> Vec3 {
    p.glow.lathe(
        at,
        &[(0.0, 0.0), (0.0, 0.03), (0.02, 0.036), (0.085, 0.04)],
        d.segs(12),
        rgb(170, 30, 22),
    );
    p.glow.disc(at + Vec3::Y * 0.05, 0.034, d.segs(12), rgb(255, 150, 60));
    let from = p.glow.indices.len();
    p.glow.lathe(
        at + Vec3::Y * 0.05,
        &[(0.0, 0.0), (0.0, 0.007), (0.015, 0.011), (0.05, 0.0)],
        6,
        rgb(255, 226, 150),
    );
    p.glow.burns(from, Fire::candle(at + Vec3::Y * 0.055));
    let flame = at + Vec3::Y * 0.08;
    p.halos.push((flame, 0.15, Color::new(1.0, 0.5, 0.22, 0.55)));
    flame
}

/// A round table on one leg, a candle on it.
fn round_table(p: &mut Parts, d: Detail, at: Vec3) {
    let n = d.segs(18);
    p.matte.lathe(
        at,
        &[(0.0, 0.0), (0.0, 0.21), (0.025, 0.2), (0.05, 0.06), (0.08, 0.03)],
        n,
        IRON,
    );
    p.brass.lathe(at, &[(0.08, 0.026), (0.66, 0.026), (0.7, 0.07)], d.segs(12), GOLD);
    p.lacquer.lathe(
        at + Vec3::Y * 0.7,
        &[(0.0, 0.0), (0.0, 0.31), (0.012, 0.325), (0.03, 0.325)],
        n,
        rgb(34, 22, 20),
    );
    spun(&mut p.brass, at + Vec3::Y * 0.706, Vec3::Y, &[(0.0, 0.327), (0.02, 0.327)], n, GOLD);
    candle(p, d, at + vec3(0.0, 0.73, 0.0));
    if d.high {
        // A glass left on the table.
        let g = at + vec3(0.14, 0.73, 0.09);
        p.chrome.lathe(
            g,
            &[(0.0, 0.03), (0.006, 0.006), (0.07, 0.005), (0.09, 0.03), (0.13, 0.045)],
            10,
            rgb(170, 190, 200),
        );
    }
}

/// A bottle on a shelf: one of a few shapes and colours of glass.
fn bottle(mb: &mut MeshBuilder, at: Vec3, k: usize, segs: u32) {
    const GLASS_COLORS: [(u8, u8, u8); 6] =
        [(36, 100, 44), (150, 84, 24), (200, 190, 160), (120, 24, 26), (30, 56, 130), (84, 54, 28)];
    let (r, g, b) = GLASS_COLORS[(k * 7 + k / 3) % 6];
    let tall = 0.2 + (k * 5 % 4) as f32 * 0.03;
    let wide = 0.036 - (k % 3) as f32 * 0.004;
    let neck = if k % 4 == 1 { 0.5 } else { 0.62 };
    mb.lathe(
        at,
        &[
            (0.0, wide),
            (tall * neck, wide),
            (tall * (neck + 0.14), 0.013),
            (tall, 0.012),
            (tall + 0.012, 0.0),
        ],
        segs,
        rgb(r, g, b),
    );
}

/// A bar stool: a brass column on a round foot, a leather seat.
fn stool(p: &mut Parts, d: Detail, at: Vec3, high: f32) {
    let n = d.segs(18);
    p.brass.lathe(
        at,
        &[
            (0.0, 0.0),
            (0.0, 0.2),
            (0.02, 0.19),
            (0.04, 0.035),
            (high - 0.06, 0.03),
            (high - 0.04, 0.1),
        ],
        n,
        GOLD,
    );
    if high > 0.6 && d.medium {
        ring(&mut p.brass, at + Vec3::Y * 0.28, Vec3::Y, 0.16, 0.011, d.segs(16), GOLD);
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU;
            let dir = vec3(a.cos(), 0.0, a.sin());
            tube(
                &mut p.brass,
                at + Vec3::Y * 0.28,
                at + Vec3::Y * 0.28 + dir * 0.16,
                0.007,
                5,
                GOLD,
            );
        }
    }
    p.hide.lathe(
        at + Vec3::Y * (high - 0.04),
        &[(0.0, 0.0), (0.0, 0.165), (0.02, 0.185), (0.06, 0.185), (0.085, 0.15), (0.09, 0.0)],
        n,
        OXBLOOD,
    );
}

// --- The room ------------------------------------------------------------------

/// The room round a table of half size `table` (with its rails).
pub fn room(kit: &mut Kit, quality: Quality, table: Vec2) {
    let d = Detail { medium: quality >= Quality::Medium, high: quality >= Quality::High };
    let (((tiles_px, fans_px), (walnut_px, quilt_px)), (art_px, tin_px)) =
        both(|| both(|| both(tiles, fans), || both(walnut, quilt)), || both(pictures, tin));
    let tiles_tex = Some(kit.texture(tiles_px, true));
    let fans_tex = Some(kit.texture(fans_px, true));
    let walnut_tex = Some(kit.texture(walnut_px, true));
    let quilt_tex = Some(kit.texture(quilt_px, true));
    let art_tex = Some(kit.texture(art_px, false));
    let tin_tex = Some(kit.texture(tin_px, true));
    let nap_tex = Some(kit.texture(nap(), true));
    let glow_tex = Some(kit.texture(textures::glow(), false));

    // The lamps over the table; the spotlights on the stage; the sign on the
    // curtain; the bar's bottles lit from behind; the door; blue glass
    // shades along the walls; a candle on every table.
    let mut lights = table_lights(vec3(1.0, 0.84, 0.6), table);
    for (z, target, c) in SPOTS {
        let from = vec3(PIPE.x, PIPE.y - 0.15, z);
        lights.push(light(from.lerp(target, 0.45), Vec3::from(c), 1.25, true));
    }
    lights.push(light(vec3(-HX + 0.5, 2.25, 0.0), vec3(1.0, 0.25, 0.4), 0.3, false));
    for x in [2.6f32, 4.3] {
        lights.push(light(vec3(x, 1.75, -HZ + 0.45), vec3(1.0, 0.62, 0.26), 0.5, false));
    }
    lights.push(light(vec3(HX - 0.3, 1.5, 0.9), vec3(1.0, 0.7, 0.4), 0.22, false));
    lights.push(light(vec3(HX - 0.3, 2.55, 0.9), vec3(0.25, 0.5, 1.0), 0.4, false));
    for at in sconces() {
        lights.push(light(at + Vec3::Y * 0.2, vec3(0.3, 0.48, 1.0), 0.5, false));
    }
    for (x, z, _) in TABLES {
        lights.push(light(vec3(x, 0.92, z), vec3(1.0, 0.5, 0.22), 0.14, false));
    }
    let mut lit = Lighting::new(quality, lights, vec3(0.105, 0.115, 0.185), table, 3.1);
    let cell = cell(quality);
    // The stage, the piano, the bar and the
    // banquette cast shadows.
    lit.occlude(vec3(-HX, 0.0, -STAGE_Z), vec3(STAGE_X, STAGE, STAGE_Z));
    lit.occlude(vec3(-5.2, STAGE + 0.6, -2.5), vec3(-3.9, STAGE + 0.95, -1.1));
    lit.occlude(vec3(2.45, 0.0, BAR_Z - 0.5), vec3(HX, BAR_TOP, BAR_Z));
    lit.occlude(vec3(-3.3, 0.0, HZ - 0.6), vec3(3.3, 0.46, HZ));

    let mut p = Parts::default();
    let walls = walls();

    // The floor of tiles, the tin ceiling.
    let mut floor = MeshBuilder::default();
    let mut ceiling = MeshBuilder::default();
    crate::halls::floor_and_ceiling(&mut floor, &mut ceiling, cell, 0.52, 1.0 / 1.2, WHITE);
    lit.floor(kit, floor, tiles_tex, 0.16, (0.5, 70.0, 0.3));
    lit.add(kit, ceiling, tin_tex);

    // The walls: blue paper over walnut panelling, a brass line between
    // them, a deep skirting and a cornice.
    let mut paper = MeshBuilder::default();
    for w in &walls {
        band(&mut paper, w, 0.0, w.length, DADO, HEIGHT, cell, WHITE, 1.0);
        band(&mut p.wood, w, 0.0, w.length, 0.0, DADO, cell, WALNUT, 1.25);
        let mid = w.length / 2.0;
        let along =
            |size: Vec3| w.along.abs() * size.x + Vec3::Y * size.y + w.inward.abs() * size.z;
        p.wood.cuboid(
            on_wall(w, mid, 0.07, 0.015),
            along(vec3(w.length, 0.14, 0.03)),
            0.0,
            shade(WALNUT, 0.7),
            1.0,
        );
        p.wood.cuboid(
            on_wall(w, mid, DADO, 0.02),
            along(vec3(w.length, 0.07, 0.04)),
            0.0,
            shade(WALNUT, 0.85),
            1.0,
        );
        p.brass.cuboid(
            on_wall(w, mid, DADO + 0.05, 0.008),
            along(vec3(w.length, 0.014, 0.016)),
            0.0,
            GOLD,
            1.0,
        );
        p.wood.cuboid(
            on_wall(w, mid, HEIGHT - 0.07, 0.035),
            along(vec3(w.length, 0.14, 0.07)),
            0.0,
            shade(WALNUT, 0.6),
            1.0,
        );
        p.brass.cuboid(
            on_wall(w, mid, HEIGHT - 0.16, 0.012),
            along(vec3(w.length, 0.014, 0.024)),
            0.0,
            GOLD,
            1.0,
        );
        // Stiles down the panelling.
        if d.medium {
            let n = (w.length / 1.1).round() as usize;
            for k in 0..=n {
                let s = (w.length * k as f32 / n as f32).clamp(0.04, w.length - 0.04);
                p.wood.cuboid(
                    on_wall(w, s, DADO / 2.0 + 0.05, 0.012),
                    along(vec3(0.08, DADO - 0.2, 0.024)),
                    0.0,
                    shade(WALNUT, 0.78),
                    1.0,
                );
            }
        }
    }

    stage(&mut p, d, cell);
    band_stand(&mut p, d);
    spotlights(&mut p, d);
    bar(&mut p, d, &walls[0]);
    banquette(&mut p, d, &walls[1]);
    door(&mut p, d, &walls[3]);
    hangings(&mut p, d, &walls);
    corners(&mut p, d);

    // The tables and their chairs; the stools along the bar.
    for (x, z, chairs) in TABLES {
        round_table(&mut p, d, vec3(x, 0.0, z));
        if let Some(turn) = chairs {
            for s in [-1.0f32, 1.0] {
                let away = Quat::from_rotation_y(turn) * vec3(s * 0.58, 0.0, 0.0);
                let yaw = (-away.x).atan2(-away.z) + s * 0.35;
                chair(&mut p, d, vec3(x, 0.0, z) + away, yaw);
            }
        }
    }
    chair(&mut p, d, vec3(-3.55, 0.0, 3.2), 2.2);
    chair(&mut p, d, vec3(3.55, 0.0, 3.15), -2.3);
    for k in 0..3 {
        stool(&mut p, d, vec3(3.72 + k as f32 * 0.66, 0.0, BAR_Z + 0.4), 0.78);
    }

    // A potted palm by the steps of the stage.
    let mut leaves = MeshBuilder::default();
    potted_plant(&mut leaves, &mut p.brass, vec3(-HX + 0.5, 0.0, HZ - 0.5), 1.7, true, GOLD);
    lit.add(kit, leaves, None);

    lit.add(kit, paper, fans_tex);
    lit.shiny(kit, p.wood, walnut_tex, SATIN);
    lit.shiny(kit, p.lacquer, None, GLASS);
    lit.shiny(kit, p.brass, None, BRASS);
    lit.shiny(kit, p.chrome, None, GLASS);
    lit.shiny(kit, p.varnish, None, VARNISH);
    lit.add(kit, p.matte, None);
    lit.shiny(kit, p.quilt, quilt_tex, LEATHER);
    lit.shiny(kit, p.hide, None, LEATHER);
    lit.add(kit, p.velvet, nap_tex);
    lit.add(kit, p.art, art_tex);
    add_glow(kit, p.glow, None);
    if d.medium {
        kit.add(p.pools, glow_tex, Surface::UNLIT, Layer::Blended);
    }
    if d.high {
        kit.add(p.beams, None, Surface::haze(1.6), Layer::Haze);
    }
    for (at, size, color) in p.halos {
        kit.glow(at, size, color, false);
    }
}

/// Where the blue glass shades hang on the walls.
fn sconces() -> Vec<Vec3> {
    let mut at: Vec<Vec3> =
        [-3.75f32, -1.2, 1.2, 3.75].iter().map(|x| vec3(*x, 1.85, HZ - 0.12)).collect();
    at.push(vec3(HX - 0.12, 1.85, -1.2));
    at.push(vec3(HX - 0.12, 1.85, 3.0));
    at.push(vec3(0.75, 1.85, -HZ + 0.12));
    at.push(vec3(-3.45, 1.85, -HZ + 0.12));
    at
}

/// The stage: boards on a low platform along the left wall, the great
/// curtain behind it under a walnut pelmet, a valance and drapes tied back
/// at the sides, a trough of footlights along the edge and two steps up.
fn stage(p: &mut Parts, d: Detail, cell: f32) {
    // The boards (they run across the stage) and the front of the platform.
    let boards = rgb(215, 190, 170);
    let first = p.wood.len();
    panel(
        &mut p.wood,
        vec3(-HX, STAGE, STAGE_Z),
        vec3(STAGE_X + HX, 0.0, 0.0),
        vec3(0.0, 0.0, -2.0 * STAGE_Z),
        cell,
        boards,
        1.0,
    );
    for v in &mut p.wood.vertices[first..] {
        v.uv = vec2(v.position.z * 1.6, v.position.x * 0.8);
    }
    panel(
        &mut p.wood,
        vec3(STAGE_X, 0.0, STAGE_Z),
        vec3(0.0, 0.0, -2.0 * STAGE_Z),
        vec3(0.0, STAGE, 0.0),
        cell,
        shade(WALNUT, 0.7),
        1.25,
    );
    for sz in [-1.0f32, 1.0] {
        let o = vec3(-HX, 0.0, sz * STAGE_Z);
        let (u, v) = (vec3(STAGE_X + HX, 0.0, 0.0), vec3(0.0, STAGE, 0.0));
        if sz > 0.0 {
            panel(&mut p.wood, o + u, -u, v, cell, shade(WALNUT, 0.7), 1.25);
        } else {
            panel(&mut p.wood, o, u, v, cell, shade(WALNUT, 0.7), 1.25);
        }
    }
    p.brass.cuboid(
        vec3(STAGE_X + 0.006, STAGE - 0.012, 0.0),
        vec3(0.03, 0.03, 2.0 * STAGE_Z + 0.03),
        0.0,
        GOLD,
        1.0,
    );

    // The pelmet: a walnut box under the ceiling that the curtain hangs
    // from, with a brass line along it.
    let wide = STAGE_Z + 0.4;
    let head = HEIGHT - 0.26;
    let front = -HX + 0.42;
    p.wood.cuboid(
        vec3((front - HX) / 2.0, (head + HEIGHT) / 2.0, 0.0),
        vec3(front + HX, HEIGHT - head, 2.0 * wide + 0.1),
        0.0,
        shade(WALNUT, 0.75),
        1.25,
    );
    p.brass.cuboid(
        vec3(front + 0.006, head + 0.03, 0.0),
        vec3(0.016, 0.02, 2.0 * wide + 0.1),
        0.0,
        GOLD,
        1.0,
    );

    // The great curtain: deep folds of red velvet from the pelmet to the
    // boards, darker in the hollows.
    let fold = |z: f32| {
        let a =
            (z * 7.4).sin() * 0.6 + (z * 15.1 + 1.0).sin() * 0.28 + (z * 3.3 + 0.5).sin() * 0.12;
        (a, -HX + 0.14 + a * 0.06)
    };
    let cols = if d.high {
        128
    } else if d.medium {
        96
    } else {
        64
    };
    sheet(&mut p.velvet, (cols, 7), Vec3::X, |s, t| {
        let z = -wide + 2.0 * wide * s;
        let low = if z.abs() > STAGE_Z { 0.0 } else { STAGE };
        let y = low + (HEIGHT - low) * t;
        let (a, x) = fold(z);
        // It gathers a little on the boards.
        let x = x + (1.0 - t).powi(4) * 0.03 * (z * 11.0).sin();
        (vec3(x, y, z), vec2(z * 1.5, y * 0.8), shade(VELVET, 0.72 + 0.34 * a))
    });
    // The valance: a short curtain under the pelmet, scalloped, with a
    // gold fringe.
    let swags = 5.0;
    let hem = |s: f32| 0.2 + 0.14 * ((s * swags).fract() * PI).sin();
    let cols = if d.high {
        80
    } else if d.medium {
        60
    } else {
        40
    };
    let vx = front - 0.1;
    sheet(&mut p.velvet, (cols, 3), Vec3::X, |s, t| {
        let z = -wide + 2.0 * wide * s;
        let a = (z * 13.0).sin();
        let y = head + 0.02 - (hem(s) + 0.2) * (1.0 - t);
        let x = vx + a * 0.025 * (1.0 - t * 0.5);
        (vec3(x, y, z), vec2(z * 1.5, y * 0.8), shade(VELVET, 0.86 + 0.25 * a))
    });
    sheet(&mut p.brass, (cols, 1), Vec3::X, |s, t| {
        let z = -wide + 2.0 * wide * s;
        let y = head + 0.02 - hem(s) - 0.2 - 0.045 * (1.0 - t);
        (vec3(vx + 0.005 + (z * 13.0).sin() * 0.025, y, z), Vec2::ZERO, GOLD)
    });
    // The drapes at the sides, gathered by a gold cord.
    let rows = if d.high { 12 } else { 8 };
    for sz in [-1.0f32, 1.0] {
        sheet(&mut p.velvet, (if d.high { 18 } else { 10 }, rows), Vec3::X, |s, t| {
            let y = (head + 0.02) * t;
            let tie = 1.5;
            // Wide at the pelmet, narrow at the cord, a little wider below.
            let wide_here = if y > tie {
                0.22 + 0.6 * smooth(tie, head, y).powf(0.8)
            } else {
                0.22 + 0.14 * (1.0 - smooth(0.0, tie, y))
            };
            let z = sz * (wide - 0.02 - wide_here * s);
            let a = (s * 17.0 + sz).sin();
            let x = vx - 0.07 + a * 0.03;
            (vec3(x, y, z), vec2(s * 0.9, y * 0.8), shade(VELVET, 0.9 + 0.26 * a))
        });
        let at = vec3(vx - 0.06, 1.5, sz * (wide - 0.13));
        ring(&mut p.brass, at, Vec3::Y, 0.11, 0.014, 10, GOLD);
        p.brass.lathe(
            at + vec3(0.08, -0.26, 0.0),
            &[(0.0, 0.03), (0.1, 0.02), (0.14, 0.0)],
            8,
            GOLD,
        );
    }

    // Footlights: a brass trough along the edge of the stage, its lamps
    // turned towards the band.
    let trough = vec3(STAGE_X - 0.09, STAGE + 0.04, 0.0);
    p.brass.cuboid(trough, vec3(0.03, 0.08, 2.0 * STAGE_Z - 0.5), 0.0, GOLD, 1.0);
    p.brass.cuboid(
        trough + vec3(-0.04, -0.03, 0.0),
        vec3(0.08, 0.02, 2.0 * STAGE_Z - 0.5),
        0.0,
        GOLD,
        1.0,
    );
    let n = if d.medium { 9 } else { 5 };
    for k in 0..n {
        let z = (k as f32 - (n - 1) as f32 / 2.0) * (2.0 * STAGE_Z - 0.9) / (n - 1) as f32;
        ball(&mut p.glow, trough + vec3(-0.045, 0.0, z), 0.028, 6, rgb(255, 222, 160));
    }
    // Two steps up, at the far end.
    for (k, h) in [(0.0f32, STAGE / 3.0), (1.0, STAGE * 2.0 / 3.0)] {
        let c = vec3(STAGE_X + 0.42 - k * 0.28, h / 2.0, STAGE_Z - 0.55);
        p.wood.cuboid(c, vec3(0.28, h, 0.9), 0.0, shade(WALNUT, 0.9), 1.25);
    }
}

/// The band's instruments, left on the stage: the piano, the double bass
/// on its stand, the drums, a saxophone and the microphone.
fn band_stand(p: &mut Parts, d: Detail) {
    piano(p, d);
    double_bass(p, d);
    drums(p, d);
    saxophone(p, d);
    microphone(p, d);
}

/// The baby grand: its curved case on three legs, the lid propped open
/// towards the room, the plate and the strings inside, the keys.
fn piano(p: &mut Parts, d: Detail) {
    // Across the case from the straight side (0) to the curved one, up from
    // the stage, and along it from the keys (0) to the tail.
    let at = |u: f32, y: f32, v: f32| vec3(-5.24 + u, STAGE + y, -0.95 - v);
    const CASE: [(f32, f32); 13] = [
        (0.0, 0.0),
        (1.42, 0.0),
        (1.42, 0.5),
        (1.39, 0.7),
        (1.27, 0.86),
        (1.08, 0.97),
        (0.9, 1.1),
        (0.76, 1.28),
        (0.6, 1.44),
        (0.4, 1.52),
        (0.2, 1.5),
        (0.05, 1.4),
        (0.0, 1.24),
    ];
    let (lo, hi) = (0.62, 0.95);
    let middle = at(0.55, 0.8, 0.6);
    for k in 0..CASE.len() {
        let (a, b) = (CASE[k], CASE[(k + 1) % CASE.len()]);
        let q = [at(a.0, lo, a.1), at(b.0, lo, b.1), at(b.0, hi, b.1), at(a.0, hi, a.1)];
        let out = (q[0] + q[1]) / 2.0 - middle;
        face(&mut p.lacquer, q, vec3(out.x, 0.0, out.z), LACQUER);
    }
    let rim = |y: f32, from: f32| -> Vec<Vec3> {
        let mut pts = vec![at(0.0, y, from), at(1.42, y, from)];
        pts.extend(CASE[2..].iter().map(|c| at(c.0, y, c.1)));
        pts
    };
    fan(&mut p.lacquer, &rim(lo, 0.0), -Vec3::Y, LACQUER);
    // Inside: the gilded iron plate, the strings fanning over it.
    fan(&mut p.brass, &rim(hi - 0.04, 0.26), Vec3::Y, rgb(196, 150, 70));
    fan(
        &mut p.lacquer,
        &[at(0.0, hi, 0.0), at(1.42, hi, 0.0), at(1.42, hi, 0.26), at(0.0, hi, 0.26)],
        Vec3::Y,
        LACQUER,
    );
    if d.medium {
        let n = if d.high { 14 } else { 8 };
        for k in 0..n {
            let t = k as f32 / (n - 1) as f32;
            let far = 1.42 - t * 0.95;
            let a = at(0.12 + t * 1.2, hi - 0.03, 0.3);
            let b = at(0.2 + t * 0.9, hi - 0.03, far.min(1.4 - t * 0.3));
            tube(&mut p.chrome, a, b, 0.004, 3, rgb(190, 180, 150));
        }
    }
    // The lid, hinged on the straight side and propped up.
    let open = 0.66f32;
    let lid = |c: &(f32, f32), y: f32| at(c.0 * open.cos(), y + c.0 * open.sin(), c.1);
    let outline: Vec<(f32, f32)> =
        [(0.0, 0.28), (1.42, 0.28)].into_iter().chain(CASE[2..].iter().copied()).collect();
    let slope = vec3(-open.sin(), open.cos(), 0.0);
    let top: Vec<Vec3> = outline.iter().map(|c| lid(c, hi + 0.035)).collect();
    let under: Vec<Vec3> = outline.iter().map(|c| lid(c, hi + 0.012)).collect();
    fan(&mut p.lacquer, &top, slope, LACQUER);
    fan(&mut p.lacquer, &under, -slope, rgb(30, 22, 20));
    tube(&mut p.brass, at(1.3, hi, 0.5), lid(&(0.98, 0.5), hi + 0.012), 0.009, 5, GOLD);
    // The keys: ivory, with the black ones in twos and threes.
    let front = -0.17;
    p.lacquer.cuboid(at(0.71, 0.69, front / 2.0), vec3(1.42, 0.07, -front), 0.0, LACQUER, 1.0);
    for u in [0.045f32, 1.375] {
        p.lacquer.cuboid(at(u, 0.76, front / 2.0), vec3(0.09, 0.08, -front), 0.0, LACQUER, 1.0);
    }
    fan(
        &mut p.matte,
        &[
            at(0.09, 0.732, front + 0.01),
            at(1.33, 0.732, front + 0.01),
            at(1.33, 0.732, -0.01),
            at(0.09, 0.732, -0.01),
        ],
        Vec3::Y,
        rgb(240, 232, 212),
    );
    if d.high {
        for k in 0..51 {
            if matches!(k % 7, 1 | 4) {
                continue;
            }
            let u = 0.09 + 1.24 * (k as f32 + 1.0) / 52.0;
            let ink = rgb(16, 15, 16);
            let (a, b) = (at(u - 0.006, 0.748, -0.105), at(u + 0.006, 0.748, -0.015));
            face(&mut p.matte, [a, vec3(b.x, a.y, a.z), b, vec3(a.x, a.y, b.z)], Vec3::Y, ink);
            let low = Vec3::Y * -0.016;
            face(
                &mut p.matte,
                [a, vec3(b.x, a.y, a.z), vec3(b.x, a.y, a.z) + low, a + low],
                Vec3::Z,
                ink,
            );
        }
    }
    // The music desk, the legs, the pedals.
    let desk = [
        at(0.4, hi + 0.02, 0.1),
        at(1.02, hi + 0.02, 0.1),
        at(1.02, hi + 0.26, 0.2),
        at(0.4, hi + 0.26, 0.2),
    ];
    face(&mut p.lacquer, desk, vec3(0.0, 0.3, 1.0), LACQUER);
    for (u, v) in [(0.12f32, 0.1f32), (1.3, 0.1), (0.42, 1.36)] {
        p.lacquer.lathe(
            at(u, 0.0, v),
            &[(0.03, 0.035), (0.08, 0.04), (0.5, 0.055), (0.56, 0.075), (lo, 0.075)],
            d.segs(8),
            LACQUER,
        );
        p.brass.lathe(at(u, 0.0, v), &[(0.0, 0.022), (0.03, 0.022)], 6, GOLD);
    }
    for u in [0.64f32, 0.78] {
        tube(&mut p.lacquer, at(u, lo, 0.12), at(u, 0.1, 0.12), 0.014, 5, LACQUER);
    }
    p.lacquer.cuboid(at(0.71, 0.08, 0.12), vec3(0.24, 0.06, 0.1), 0.0, LACQUER, 1.0);
    for k in -1..=1 {
        p.brass.cuboid(
            at(0.71 + k as f32 * 0.07, 0.045, 0.02),
            vec3(0.03, 0.012, 0.12),
            0.0,
            GOLD,
            1.0,
        );
    }
    // The stool.
    stool(p, d, at(0.71, 0.0, -0.62), 0.5);
}

/// The double bass leaning on its stand.
fn double_bass(p: &mut Parts, d: Detail) {
    // Its outline: half its width at heights up the body.
    const BODY: [(f32, f32); 13] = [
        (0.0, 0.09),
        (0.03, 0.22),
        (0.1, 0.31),
        (0.22, 0.335),
        (0.36, 0.31),
        (0.48, 0.235),
        (0.56, 0.2),
        (0.66, 0.215),
        (0.76, 0.25),
        (0.86, 0.245),
        (0.95, 0.19),
        (1.03, 0.11),
        (1.1, 0.045),
    ];
    let amber = rgb(168, 84, 30);
    let deep = rgb(110, 50, 20);
    let ebony = rgb(20, 16, 15);
    let depth = 0.1;
    let mut b = MeshBuilder::default();
    let mut dark = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    // Rounded between the stations of the outline.
    let width = |y: f32| {
        let k = BODY.iter().rposition(|s| s.0 <= y).unwrap_or(0).min(BODY.len() - 2);
        let at = |i: isize| BODY[i.clamp(0, BODY.len() as isize - 1) as usize].1;
        let t = (y - BODY[k].0) / (BODY[k + 1].0 - BODY[k].0);
        let k = k as isize;
        let (a, b, c, e) = (at(k - 1), at(k), at(k + 1), at(k + 2));
        0.5 * (2.0 * b
            + (c - a) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - e) * t * t
            + (3.0 * b - a - 3.0 * c + e) * t * t * t)
    };
    let stations = 26;
    for k in 0..stations {
        let (y0, y1) = (1.1 * k as f32 / stations as f32, 1.1 * (k + 1) as f32 / stations as f32);
        let (w0, w1) = (width(y0), width(y1));

        // The belly swells a little along its middle.
        let swell = |y: f32| depth + 0.035 * (y / 1.1 * PI).sin();
        for sx in [-1.0f32, 1.0] {
            let front = [
                vec3(sx * w0, y0, depth),
                vec3(0.0, y0, swell(y0)),
                vec3(0.0, y1, swell(y1)),
                vec3(sx * w1, y1, depth),
            ];
            face(&mut b, front, Vec3::Z, amber);
            let rib = [
                vec3(sx * w0, y0, -depth),
                vec3(sx * w0, y0, depth),
                vec3(sx * w1, y1, depth),
                vec3(sx * w1, y1, -depth),
            ];
            face(&mut b, rib, vec3(sx, 0.0, 0.0) + Vec3::Y * (w0 - w1).signum() * 0.3, deep);
        }
        let back = [
            vec3(-w0, y0, -depth),
            vec3(w0, y0, -depth),
            vec3(w1, y1, -depth),
            vec3(-w1, y1, -depth),
        ];
        face(&mut b, back, -Vec3::Z, deep);
    }
    face(
        &mut b,
        [
            vec3(-0.09, 0.0, -depth),
            vec3(0.09, 0.0, -depth),
            vec3(0.09, 0.0, depth),
            vec3(-0.09, 0.0, depth),
        ],
        -Vec3::Y,
        deep,
    );
    // The neck, the fingerboard, the pegbox and the scroll.
    b.cuboid(vec3(0.0, 1.42, 0.07), vec3(0.05, 0.68, 0.06), 0.0, deep, 1.0);
    dark.cuboid(vec3(0.0, 1.25, 0.145), vec3(0.06, 1.0, 0.014), 0.0, ebony, 1.0);
    b.cuboid(vec3(0.0, 1.84, 0.045), vec3(0.06, 0.2, 0.07), 0.0, deep, 1.0);
    turned(
        &mut b,
        vec3(-0.035, 1.97, 0.02),
        Vec3::X,
        &[(0.0, 0.0), (0.0, 0.045), (0.07, 0.045), (0.07, 0.0)],
        10,
        deep,
    );
    for (k, y) in [1.78f32, 1.83, 1.88, 1.93].iter().enumerate() {
        let sx = if k % 2 == 0 { 1.0 } else { -1.0 };
        tube(&mut metal, vec3(sx * 0.03, *y, 0.04), vec3(sx * 0.09, *y, 0.04), 0.007, 5, GOLD);
        metal.cuboid(vec3(sx * 0.1, *y, 0.04), vec3(0.012, 0.035, 0.03), 0.0, GOLD, 1.0);
    }
    // The bridge, the tailpiece, the strings, the f-holes and the pin.
    dark.cuboid(vec3(0.0, 0.47, 0.19), vec3(0.14, 0.012, 0.13), 0.0, rgb(200, 160, 100), 1.0);
    dark.cuboid(vec3(0.0, 0.2, 0.16), vec3(0.075, 0.3, 0.014), 0.0, ebony, 1.0);
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.028;
        let pts = [vec3(x * 0.7, 0.34, 0.17), vec3(x, 0.47, 0.258), vec3(x * 0.6, 1.74, 0.156)];
        tube(&mut metal, pts[0], pts[1], 0.0022, 3, CHROME);
        tube(&mut metal, pts[1], pts[2], 0.0022, 3, CHROME);
    }
    for sx in [-1.0f32, 1.0] {
        let (a, c) = (vec3(sx * 0.13, 0.38, 0.118), vec3(sx * 0.1, 0.6, 0.124));
        let w = vec3(0.012, 0.0, 0.0);
        face(&mut dark, [a - w, a + w, c + w, c - w], Vec3::Z, ebony);
    }
    tube(&mut metal, vec3(0.0, 0.0, 0.0), vec3(0.0, -0.16, 0.0), 0.006, 5, CHROME);
    // Leaning back, its front to the room.
    let m = Mat4::from_translation(vec3(-4.72, STAGE + 0.16, 0.95))
        * Mat4::from_rotation_y(FRAC_PI_2 - 0.25)
        * Mat4::from_rotation_x(-0.2);
    placed(&mut p.varnish, b, m);
    placed(&mut p.matte, dark, m);
    placed(&mut p.brass, metal, m);
    // The stand: a foot on the boards, a post, a padded yoke at the neck.
    if d.medium {
        let post = m.transform_point3(vec3(0.0, 1.3, -0.02));
        let foot = vec3(post.x - 0.22, STAGE, post.z + 0.03);
        tube(&mut p.matte, foot, post, 0.012, 5, IRON);
        for a in [-0.9f32, 0.9, PI] {
            let leg = foot + vec3(a.cos() * 0.3, 0.0, a.sin() * 0.3);
            tube(&mut p.matte, foot + Vec3::Y * 0.2, leg + Vec3::Y * 0.01, 0.01, 5, IRON);
        }
        p.matte.cuboid(post, vec3(0.05, 0.04, 0.14), -0.25, IRON, 1.0);
    }
}

/// A cymbal on `at`, tilted along `axis`.
fn cymbal(p: &mut Parts, d: Detail, at: Vec3, axis: Vec3, r: f32) {
    let brass = rgb(214, 168, 70);
    turned(
        &mut p.brass,
        at,
        axis,
        &[(0.0, r), (0.012, r * 0.6), (0.022, r * 0.25), (0.042, r * 0.14), (0.05, 0.0)],
        d.segs(20),
        brass,
    );
    // Its underside.
    turned(
        &mut p.brass,
        at - axis.normalize() * 0.002,
        -axis,
        &[(0.0, r), (-0.01, r * 0.6), (-0.02, 0.0)],
        d.segs(20),
        shade(brass, 0.8),
    );
}

/// A drum: a shell along `axis` from `at`, hoops and a head at each end.
fn drum(p: &mut Parts, d: Detail, at: Vec3, axis: Vec3, r: f32, deep: f32, shell: Color) {
    let axis = axis.normalize();
    let n = d.segs(22);
    turned(&mut p.varnish, at, axis, &[(0.0, r), (deep, r)], n, shell);
    for (k, c) in [(0.0, at), (1.0, at + axis * deep)] {
        let out = if k > 0.5 { axis } else { -axis };
        disc_facing(&mut p.matte, c + out * 0.004, out, r, n, rgb(232, 224, 204));
        spun(
            &mut p.chrome,
            c - axis * 0.012,
            axis,
            &[(0.0, r + 0.004), (0.024, r + 0.004)],
            n,
            CHROME,
        );
    }
}

/// The drum kit: a bass drum, a snare, two toms, a hi-hat, two cymbals on
/// stands and the drummer's stool.
fn drums(p: &mut Parts, d: Detail) {
    let pearl = rgb(224, 210, 180);
    let at = |x: f32, y: f32, z: f32| vec3(-4.55 + x, STAGE + y, 1.85 + z);
    // The bass drum faces the room; a ring and a dot painted on its head.
    drum(p, d, at(-0.1, 0.3, 0.0), Vec3::X, 0.29, 0.38, pearl);
    let head = at(0.285, 0.3, 0.0);
    disc_facing(&mut p.matte, head + Vec3::X * 0.002, Vec3::X, 0.16, d.segs(20), rgb(150, 24, 22));
    disc_facing(
        &mut p.matte,
        head + Vec3::X * 0.004,
        Vec3::X,
        0.125,
        d.segs(20),
        rgb(232, 224, 204),
    );
    disc_facing(&mut p.matte, head + Vec3::X * 0.006, Vec3::X, 0.05, d.segs(14), rgb(20, 30, 70));
    for sz in [-1.0f32, 1.0] {
        tube(&mut p.chrome, at(0.2, 0.2, sz * 0.25), at(0.34, 0.0, sz * 0.36), 0.008, 5, CHROME);
    }
    // A tom on the bass drum, a floor tom on three legs, the snare.
    let lean = vec3(-0.35, 1.0, 0.1);
    drum(p, d, at(0.1, 0.66, -0.2), lean, 0.15, 0.19, pearl);
    tube(&mut p.chrome, at(0.08, 0.58, -0.1), at(0.12, 0.7, -0.14), 0.01, 5, CHROME);
    drum(p, d, at(-0.3, 0.26, 0.52), Vec3::Y, 0.2, 0.38, pearl);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.5;
        let o = vec3(a.cos(), 0.0, a.sin()) * 0.215;
        tube(
            &mut p.chrome,
            at(-0.3, 0.5, 0.52) + o,
            at(-0.3, 0.0, 0.52) + o * 1.15,
            0.006,
            4,
            CHROME,
        );
    }
    drum(p, d, at(-0.32, 0.54, -0.5), vec3(0.1, 1.0, 0.05), 0.175, 0.13, CHROME);
    stand(p, at(-0.32, 0.0, -0.5), 0.54);
    // The hi-hat, the ride and the crash.
    let hat = at(-0.05, 0.0, -0.78);
    stand(p, hat, 0.98);
    cymbal(p, d, hat + Vec3::Y * 0.86, Vec3::Y, 0.17);
    cymbal(p, d, hat + Vec3::Y * 0.845, -Vec3::Y, 0.17);
    let ride = at(0.08, 0.0, 0.62);
    stand(p, ride, 1.12);
    cymbal(p, d, ride + Vec3::Y * 1.12, vec3(-0.25, 1.0, -0.15), 0.25);
    if d.medium {
        let crash = at(0.2, 0.0, -0.5);
        stand(p, crash, 1.3);
        cymbal(p, d, crash + Vec3::Y * 1.3, vec3(-0.3, 1.0, 0.12), 0.21);
    }
    stool(p, d, at(-0.62, 0.0, 0.02), 0.52);
}

/// A chrome stand on three feet.
fn stand(p: &mut Parts, at: Vec3, high: f32) {
    tube(&mut p.chrome, at + Vec3::Y * 0.02, at + Vec3::Y * high, 0.009, 5, CHROME);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.3;
        let foot = at + vec3(a.cos(), 0.0, a.sin()) * 0.2 + Vec3::Y * 0.008;
        tube(&mut p.chrome, at + Vec3::Y * 0.24, foot, 0.006, 4, CHROME);
    }
}

/// The saxophone on its stand.
fn saxophone(p: &mut Parts, d: Detail) {
    let at = vec3(-4.95, STAGE + 0.06, 0.32);
    // Across (towards the piano) and up.
    let q = |a: f32, y: f32| at + vec3(0.03 * a, y, -a);
    let path = [
        (q(-0.16, 0.8), 0.008),
        (q(-0.1, 0.83), 0.011),
        (q(-0.03, 0.82), 0.013),
        (q(0.0, 0.76), 0.016),
        (q(0.0, 0.5), 0.026),
        (q(0.0, 0.2), 0.04),
        (q(0.015, 0.1), 0.046),
        (q(0.06, 0.035), 0.05),
        (q(0.125, 0.03), 0.053),
        (q(0.18, 0.09), 0.056),
        (q(0.2, 0.22), 0.06),
        (q(0.215, 0.36), 0.072),
        (q(0.235, 0.43), 0.1),
    ];
    let pts: Vec<Vec3> = path.iter().map(|s| s.0).collect();
    pipe(&mut p.brass, &pts, |i| path[i].1, d.segs(12), GOLD);
    // The dark of the bell, the mouthpiece, the keys down the body.
    disc_facing(
        &mut p.matte,
        q(0.232, 0.42),
        vec3(0.0, 0.9, -0.3).normalize(),
        0.09,
        d.segs(12),
        rgb(60, 40, 16),
    );
    tube(&mut p.matte, q(-0.2, 0.775), q(-0.15, 0.805), 0.011, 6, rgb(18, 16, 16));
    if d.medium {
        for k in 0..6 {
            let y = 0.24 + k as f32 * 0.085;
            let r = 0.028 - k as f32 * 0.002;
            let c = q(0.0, y) + Vec3::X * (0.028 + (0.5 - y) * -0.045 + 0.012);
            turned(&mut p.brass, c, Vec3::X, &[(0.0, r), (0.008, r), (0.012, 0.0)], 8, GOLD);
        }
        tube(
            &mut p.brass,
            q(0.03, 0.2) + Vec3::X * 0.03,
            q(0.03, 0.72) + Vec3::X * 0.02,
            0.004,
            4,
            GOLD,
        );
    }
    // The stand: three feet, a cup under the bow and a peg in the bell.
    let foot = q(0.1, -0.06);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        tube(
            &mut p.matte,
            foot + Vec3::Y * 0.08,
            foot + vec3(a.cos() * 0.2, 0.004, a.sin() * 0.2),
            0.008,
            4,
            IRON,
        );
    }
    tube(&mut p.matte, foot + Vec3::Y * 0.08, q(0.1, 0.0), 0.009, 5, IRON);
    tube(&mut p.matte, q(0.1, 0.0), q(0.22, 0.3), 0.007, 4, IRON);
}

/// The microphone: an old ribbed capsule in a yoke, on a tall stand.
fn microphone(p: &mut Parts, d: Detail) {
    let at = vec3(STAGE_X - 0.42, STAGE, 0.1);
    let n = d.segs(14);
    p.matte.lathe(
        at,
        &[(0.0, 0.0), (0.0, 0.14), (0.015, 0.14), (0.035, 0.03), (0.05, 0.012)],
        n,
        IRON,
    );
    p.chrome.lathe(at, &[(0.05, 0.011), (1.26, 0.009), (1.28, 0.02), (1.3, 0.008)], 8, CHROME);
    let head = at + Vec3::Y * 1.42;
    turned(
        &mut p.chrome,
        head - Vec3::Y * 0.085,
        vec3(0.25, 1.0, 0.0),
        &[
            (0.0, 0.0),
            (0.0, 0.02),
            (0.02, 0.04),
            (0.05, 0.047),
            (0.12, 0.047),
            (0.15, 0.04),
            (0.17, 0.02),
            (0.175, 0.0),
        ],
        n,
        CHROME,
    );
    if d.medium {
        for k in 0..4 {
            let c = head + vec3(0.25, 1.0, 0.0).normalize() * (-0.05 + k as f32 * 0.036);
            ring(
                &mut p.matte,
                c,
                vec3(0.25, 1.0, 0.0).normalize(),
                0.048,
                0.004,
                n,
                rgb(40, 40, 44),
            );
        }
    }
    // The yoke.
    for sz in [-1.0f32, 1.0] {
        let arm = [
            at + Vec3::Y * 1.3,
            at + vec3(0.0, 1.33, sz * 0.065),
            head + vec3(0.0, 0.0, sz * 0.065),
            head + vec3(0.0, 0.0, sz * 0.05),
        ];
        pipe(&mut p.chrome, &arm, |_| 0.005, 4, CHROME);
    }
}

/// The spotlights: four cans on a pipe under the ceiling, each with its
/// beam through the smoke and its pool of colour on the stage.
fn spotlights(p: &mut Parts, d: Detail) {
    let rail = vec3(PIPE.x, PIPE.y, 0.0);
    tube(&mut p.matte, rail - Vec3::Z * 2.6, rail + Vec3::Z * 2.6, 0.022, 8, IRON);
    for z in [-2.4f32, 0.0, 2.4] {
        tube(&mut p.matte, rail + Vec3::Z * z, vec3(PIPE.x, HEIGHT, z), 0.012, 5, IRON);
    }
    for (z, target, c) in SPOTS {
        let hang = vec3(PIPE.x, PIPE.y, z);
        let from = hang - Vec3::Y * 0.17;
        let aim = (target - from).normalize();
        let color = Color::new(c[0], c[1], c[2], 1.0);
        // The yoke and the can.
        tube(&mut p.matte, hang, from, 0.008, 5, IRON);
        turned(
            &mut p.matte,
            from - aim * 0.12,
            aim,
            &[(0.0, 0.0), (0.0, 0.05), (0.03, 0.075), (0.24, 0.085), (0.25, 0.095), (0.27, 0.095)],
            d.segs(14),
            rgb(24, 24, 27),
        );
        let lens = from + aim * 0.13;
        disc_facing(&mut p.glow, lens, aim, 0.08, d.segs(14), mix_white(color, 0.45));
        p.halos.push((lens + aim * 0.03, 0.26, Color::new(c[0], c[1], c[2], 0.6)));
        // The beam, wider and fainter towards the stage.
        let reach = (from.y - STAGE - 0.05) / -aim.y;
        let end = from + aim * reach.min(3.4);
        beam(&mut p.beams, lens, end, 0.08, 0.62, color);
        // Its pool on the boards.
        let c0 = vec3(end.x.max(-HX + 0.75), STAGE + 0.006, end.z);
        let (rx, rz) = (0.72, 0.85);
        p.pools.quad(
            [
                c0 + vec3(-rx, 0.0, rz),
                c0 + vec3(rx, 0.0, rz),
                c0 + vec3(rx, 0.0, -rz),
                c0 + vec3(-rx, 0.0, -rz),
            ],
            [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)],
            Color::new(c[0], c[1], c[2], 0.2),
        );
    }
}

fn mix_white(c: Color, t: f32) -> Color {
    Color::new(c.r + (1.0 - c.r) * t, c.g + (1.0 - c.g) * t, c.b + (1.0 - c.b) * t, 1.0)
}

/// A beam of light through haze from `a` to `b`, `r0` wide at the lamp and
/// `r1` at its end, where it has faded to nothing.
fn beam(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r0: f32, r1: f32, color: Color) {
    let axis = (b - a).normalize_or_zero();
    let u = axis.cross(Vec3::Z).normalize_or_zero();
    let v = axis.cross(u);
    let (segs, bands) = (20u16, 5u16);
    let first = mb.len() as u16;
    for j in 0..=bands {
        let t = j as f32 / bands as f32;
        let alpha = (1.0 - t).powf(1.4) * 0.2;
        for k in 0..=segs {
            let ang = k as f32 / segs as f32 * TAU;
            let dir = u * ang.cos() + v * ang.sin();
            let at = a.lerp(b, t) + dir * (r0 + (r1 - r0) * t);
            mb.push(at, Vec2::ZERO, dir, Color::new(color.r, color.g, color.b, alpha));
        }
    }
    let row = segs + 1;
    for j in 0..bands {
        for k in 0..segs {
            let i = first + j * row + k;
            mb.indices.extend_from_slice(&[i, i + 1, i + row + 1, i, i + row + 1, i + row]);
        }
    }
}

/// The path of the bar's front on the floor: along the back wall from the
/// right wall, then round to the back wall. Each point with the way it
/// faces and how far along it is.
fn bar_path(d: Detail) -> Vec<(Vec2, Vec2, f32)> {
    let turn = vec2(2.45, -HZ);
    let radius = turn.y.abs() + BAR_Z;
    let radius = radius.abs();
    let mut path = Vec::new();
    let straight = 6;
    for k in 0..=straight {
        let x = HX + (turn.x - HX) * k as f32 / straight as f32;
        path.push((vec2(x, BAR_Z), vec2(0.0, 1.0), HX - x));
    }
    let n = d.segs(14);
    for k in 1..=n {
        let a = FRAC_PI_2 * k as f32 / n as f32;
        let out = vec2(-a.sin(), a.cos());
        path.push((turn + out * radius, out, HX - turn.x + radius * a));
    }
    path
}

/// The bar: a curved counter faced in buttoned leather between bands of
/// walnut and brass, a brass rail for the feet, stools, and behind it
/// shelves of bottles lit from behind.
fn bar(p: &mut Parts, d: Detail, back: &Wall) {
    let path = bar_path(d);
    let at = |k: usize, out: f32, y: f32| {
        let (c, n, _) = path[k];
        vec3(c.x + n.x * out, y, c.y + n.y * out)
    };
    let n3 = |k: usize| vec3(path[k].1.x, 0.0, path[k].1.y);
    let deep = 0.52;
    for k in 0..path.len() - 1 {
        let (s0, s1) = (path[k].2, path[k + 1].2);
        let out = n3(k) + n3(k + 1);
        // The front: a plinth, the leather, a band under the top.
        let strip = |mb: &mut MeshBuilder, y0: f32, y1: f32, off: f32, c: Color, uv: f32| {
            let first = mb.len();
            face(
                mb,
                [at(k, off, y0), at(k + 1, off, y0), at(k + 1, off, y1), at(k, off, y1)],
                out,
                c,
            );
            // Texture coordinates along the bar, so the pattern follows the curve.
            for (v, s) in mb.vertices[first..].iter_mut().zip([s0, s1, s1, s0]) {
                let s = if v.position.distance(at(k, off, v.position.y)) < 1e-4 { s0 } else { s };
                v.uv = vec2(s * uv, -v.position.y * uv);
            }
        };
        strip(&mut p.wood, 0.0, 0.2, -0.03, shade(WALNUT, 0.6), 1.25);
        strip(&mut p.quilt, 0.2, 0.86, 0.0, rgb(150, 44, 36), 2.2);
        strip(&mut p.wood, 0.86, BAR_TOP - 0.05, 0.01, shade(WALNUT, 0.9), 1.25);
        strip(&mut p.brass, 0.2, 0.225, 0.012, GOLD, 1.0);
        strip(&mut p.brass, 0.845, 0.87, 0.016, GOLD, 1.0);
        // The top, its edge, and the inside.
        strip(&mut p.lacquer, BAR_TOP - 0.05, BAR_TOP, 0.07, rgb(40, 22, 14), 1.0);
        strip(&mut p.brass, BAR_TOP - 0.035, BAR_TOP - 0.015, 0.073, GOLD, 1.0);
        face(
            &mut p.lacquer,
            [
                at(k, 0.07, BAR_TOP),
                at(k + 1, 0.07, BAR_TOP),
                at(k + 1, -deep, BAR_TOP),
                at(k, -deep, BAR_TOP),
            ],
            Vec3::Y,
            rgb(40, 22, 14),
        );
        face(
            &mut p.matte,
            [
                at(k, -deep, 0.0),
                at(k + 1, -deep, 0.0),
                at(k + 1, -deep, BAR_TOP),
                at(k, -deep, BAR_TOP),
            ],
            -out,
            rgb(40, 28, 22),
        );
    }
    // The rail for the feet, on brass brackets.
    let rail: Vec<Vec3> = (0..path.len()).map(|k| at(k, 0.17, 0.17)).collect();
    pipe(&mut p.brass, &rail, |_| 0.02, if d.high { 8 } else { 5 }, GOLD);
    for k in (1..path.len() - 1).step_by(if d.high { 3 } else { 5 }) {
        tube(&mut p.brass, at(k, 0.17, 0.17), at(k, 0.0, 0.1), 0.01, 5, GOLD);
    }

    // On the bar: beer taps, a shaker, glasses in a row, a small lamp.
    let top = |x: f32, z: f32| vec3(x, BAR_TOP, BAR_Z + z);
    for k in 0..3 {
        let c = top(3.55 + k as f32 * 0.13, -0.3);
        p.brass.lathe(
            c,
            &[(0.0, 0.03), (0.02, 0.02), (0.25, 0.016), (0.27, 0.024), (0.3, 0.0)],
            d.segs(10),
            GOLD,
        );
        tube(&mut p.brass, c + Vec3::Y * 0.22, c + vec3(0.0, 0.2, 0.07), 0.008, 5, GOLD);
        tube(
            &mut p.lacquer,
            c + Vec3::Y * 0.27,
            c + vec3(0.0, 0.4, 0.04),
            0.012,
            6,
            [rgb(120, 20, 20), rgb(20, 20, 24), rgb(230, 220, 200)][k],
        );
    }
    p.chrome.lathe(
        top(2.85, -0.18),
        &[(0.0, 0.035), (0.15, 0.045), (0.17, 0.04), (0.21, 0.025), (0.24, 0.025), (0.245, 0.0)],
        d.segs(12),
        CHROME,
    );
    if d.medium {
        for k in 0..5 {
            let c = top(4.25 + k as f32 * 0.1, -0.36 + (k % 2) as f32 * 0.07);
            p.chrome.lathe(c, &[(0.0, 0.028), (0.01, 0.03), (0.11, 0.036)], 8, rgb(170, 190, 200));
        }
    }
    let lamp = top(4.95, -0.22);
    p.brass.lathe(
        lamp,
        &[(0.0, 0.07), (0.015, 0.06), (0.03, 0.012), (0.26, 0.01)],
        d.segs(12),
        GOLD,
    );
    p.glow.lathe(lamp + Vec3::Y * 0.24, &[(0.0, 0.12), (0.14, 0.06)], d.segs(14), rgb(230, 80, 50));
    p.halos.push((lamp + Vec3::Y * 0.3, 0.22, Color::new(1.0, 0.4, 0.2, 0.45)));

    // Behind the bar: a walnut cabinet, and over it three bays of glass
    // shelves before panes lit from behind, between walnut posts.
    let (a, b) = (1.55 + HX, 2.0 * HX - 0.12);
    let mid = (a + b) / 2.0;
    let wb = |mb: &mut MeshBuilder, s: f32, y: f32, out: f32, size: Vec3, c: Color| {
        let center = on_wall(back, s, y, out);
        mb.cuboid(center, vec3(size.x, size.y, size.z), 0.0, c, 1.25);
    };
    wb(&mut p.wood, mid, 0.46, 0.21, vec3(b - a, 0.92, 0.42), shade(WALNUT, 0.85));
    wb(&mut p.lacquer, mid, 0.94, 0.22, vec3(b - a + 0.04, 0.04, 0.46), rgb(40, 22, 14));
    let (lo, hi) = (1.12, 2.62);
    let bays = 3;
    let wide = (b - a) / bays as f32;
    for k in 0..=bays {
        wb(
            &mut p.wood,
            a + wide * k as f32,
            (lo + hi) / 2.0 - 0.08,
            0.14,
            vec3(0.1, hi - lo + 0.16, 0.28),
            shade(WALNUT, 0.8),
        );
    }
    wb(&mut p.wood, mid, hi + 0.07, 0.16, vec3(b - a + 0.2, 0.14, 0.32), shade(WALNUT, 0.7));
    wb(&mut p.brass, mid, hi - 0.01, 0.29, vec3(b - a + 0.1, 0.016, 0.03), GOLD);
    for k in 0..bays {
        let (s0, s1) = (a + wide * k as f32 + 0.05, a + wide * (k + 1) as f32 - 0.05);
        // The pane: amber, brighter low down.
        let warm = [rgb(255, 176, 84), rgb(250, 120, 70), rgb(255, 176, 84)][k];
        let i = [
            p.glow.push(on_wall(back, s0, lo, 0.03), Vec2::ZERO, Vec3::Z, warm),
            p.glow.push(on_wall(back, s1, lo, 0.03), Vec2::ZERO, Vec3::Z, warm),
            p.glow.push(on_wall(back, s1, hi, 0.03), Vec2::ZERO, Vec3::Z, shade(warm, 0.34)),
            p.glow.push(on_wall(back, s0, hi, 0.03), Vec2::ZERO, Vec3::Z, shade(warm, 0.34)),
        ];
        p.glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
        for (j, y) in [lo, lo + 0.5, lo + 1.0].into_iter().enumerate() {
            wb(
                &mut p.chrome,
                (s0 + s1) / 2.0,
                y - 0.008,
                0.15,
                vec3(s1 - s0, 0.016, 0.22),
                rgb(150, 160, 170),
            );
            if d.medium || j == 0 {
                let count = ((s1 - s0 - 0.1) / 0.15) as usize;
                for i in 0..count {
                    let at = on_wall(back, s0 + 0.12 + i as f32 * 0.15, y, 0.16);
                    bottle(&mut p.chrome, at, i + j * 5 + k * 3, if d.high { 7 } else { 5 });
                }
            }
        }
        p.halos.push((
            on_wall(back, (s0 + s1) / 2.0, lo + 0.5, 0.2),
            0.75,
            Color::new(1.0, 0.56, 0.24, 0.2),
        ));
    }
}

/// The banquette along the front wall: a long seat and a high back in
/// buttoned oxblood leather on a walnut plinth, a brass rail along its top.
fn banquette(p: &mut Parts, d: Detail, front: &Wall) {
    let (a, b) = (HX - 3.3, HX + 3.3);
    let leather = rgb(168, 44, 38);
    let cols = if d.high { 44 } else { 22 };
    let at = |s: f32, y: f32, out: f32| on_wall(front, a + (b - a) * s, y, out);
    // The back, leaning a little, rolled over at the top.
    sheet(&mut p.quilt, (cols, 5), -Vec3::Z, |s, t| {
        let y = 0.44 + 0.84 * t;
        let out = 0.2 - 0.1 * t - 0.05 * smooth(0.8, 1.0, t);
        (at(s, y, out), vec2((b - a) * s * 2.4, y * 2.4), leather)
    });
    // The seat: its top, its rounded front.
    sheet(&mut p.quilt, (cols, 4), vec3(0.0, 1.0, -1.0), |s, t| {
        let a = t * FRAC_PI_2;
        let (y, out) = if t < 0.5 {
            (0.47, 0.16 + 0.76 * t)
        } else {
            (
                0.2 + 0.27 * (a * 2.0 - FRAC_PI_2).cos().max(0.0).powf(0.5),
                0.54 + 0.06 * (2.0 - 2.0 * t).powf(0.5),
            )
        };
        (at(s, y, out), vec2((b - a) * s * 2.4, out * 2.4 + t), leather)
    });
    let mid = HX;
    let wb = |mb: &mut MeshBuilder, s: f32, y: f32, out: f32, size: Vec3, c: Color| {
        mb.cuboid(on_wall(front, s, y, out), size, 0.0, c, 1.25);
    };
    wb(&mut p.wood, mid, 0.1, 0.28, vec3(b - a, 0.2, 0.56), shade(WALNUT, 0.6));
    wb(&mut p.wood, mid, 1.3, 0.06, vec3(b - a + 0.1, 0.06, 0.12), shade(WALNUT, 0.85));
    // The ends: walnut, with a rolled arm.
    for s in [a - 0.04, b + 0.04] {
        wb(&mut p.wood, s, 0.66, 0.32, vec3(0.08, 1.32, 0.64), shade(WALNUT, 0.8));
    }
    let rail: Vec<Vec3> =
        (0..=10).map(|k| on_wall(front, a + (b - a) * k as f32 / 10.0, 1.4, 0.07)).collect();
    pipe(&mut p.brass, &rail, |_| 0.016, 6, GOLD);
    for k in 0..=6 {
        let s = a + 0.05 + (b - a - 0.1) * k as f32 / 6.0;
        tube(
            &mut p.brass,
            on_wall(front, s, 1.32, 0.07),
            on_wall(front, s, 1.4, 0.07),
            0.008,
            5,
            GOLD,
        );
    }
}

/// The way out: a pair of doors padded in dark leather with brass studs
/// and round windows, light behind them; over them a sign of blue neon.
fn door(p: &mut Parts, d: Detail, right: &Wall) {
    let mid = HZ + 0.9;
    let (wide, tall) = (0.84, 2.16);
    let wb = |mb: &mut MeshBuilder, s: f32, y: f32, out: f32, size: Vec3, c: Color| {
        mb.cuboid(on_wall(right, s, y, out), vec3(size.z, size.y, size.x), 0.0, c, 1.25);
    };
    // The frame.
    for s in [mid - wide - 0.07, mid + wide + 0.07] {
        wb(
            &mut p.wood,
            s,
            (tall + 0.14) / 2.0,
            0.05,
            vec3(0.14, tall + 0.14, 0.1),
            shade(WALNUT, 0.7),
        );
    }
    wb(&mut p.wood, mid, tall + 0.1, 0.06, vec3(2.0 * wide + 0.4, 0.2, 0.12), shade(WALNUT, 0.7));
    wb(&mut p.brass, mid, tall + 0.21, 0.07, vec3(2.0 * wide + 0.46, 0.02, 0.15), GOLD);
    for side in [-1.0f32, 1.0] {
        let c = mid + side * (wide / 2.0 + 0.004);
        // The leaf, buttoned.
        let first = p.quilt.len();
        board(
            &mut p.quilt,
            on_wall(right, c, tall / 2.0 + 0.01, 0.045),
            right.along,
            Vec3::Y,
            wide - 0.012,
            tall - 0.02,
            rgb(46, 56, 96),
        );
        for v in &mut p.quilt.vertices[first..] {
            v.uv = vec2(v.uv.x * 2.0, v.uv.y * 5.0);
        }
        wb(&mut p.matte, c, tall / 2.0, 0.02, vec3(wide, tall, 0.04), rgb(14, 15, 22));
        // The round window, the plate to push and the plate to kick.
        let eye = on_wall(right, c, 1.58, 0.05);
        disc_facing(&mut p.glow, eye, right.inward, 0.17, d.segs(22), rgb(255, 196, 120));
        ring(
            &mut p.brass,
            eye + right.inward * 0.004,
            right.inward,
            0.175,
            0.018,
            d.segs(22),
            GOLD,
        );
        if d.medium {
            for k in 0..2 {
                let bar = on_wall(right, c, 1.58 + (k as f32 - 0.5) * 0.12, 0.054);
                p.brass.cuboid(bar, vec3(0.008, 0.01, 0.33), 0.0, GOLD, 1.0);
            }
        }
        p.halos.push((eye + right.inward * 0.05, 0.3, Color::new(1.0, 0.7, 0.4, 0.4)));
        wb(&mut p.brass, c - side * (wide / 2.0 - 0.12), 1.12, 0.05, vec3(0.1, 0.36, 0.012), GOLD);
        wb(&mut p.brass, c, 0.13, 0.05, vec3(wide - 0.04, 0.22, 0.01), GOLD);
    }
    // The sign: an arc, a bar and a dot of blue and rose neon.
    let sign = |s: f32, y: f32| on_wall(right, mid + s, 2.62 + y, 0.09);
    let n = d.segs(16);
    let arc: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = PI * k as f32 / n as f32;
            sign(-0.42 * a.cos(), 0.2 * a.sin() - 0.06)
        })
        .collect();
    let blue = rgb(120, 180, 255);
    pipe(&mut p.glow, &arc, |_| 0.016, 6, blue);
    pipe(&mut p.glow, &[sign(-0.26, -0.06), sign(0.26, -0.06)], |_| 0.014, 6, rgb(255, 120, 170));
    ball(&mut p.glow, sign(0.0, 0.05), 0.035, 8, rgb(255, 236, 200));
    wb(&mut p.matte, mid, 2.62, 0.04, vec3(1.0, 0.36, 0.03), rgb(14, 15, 22));
    p.halos.push((sign(0.0, 0.0), 0.5, Color::new(0.3, 0.55, 1.0, 0.4)));
}

/// What hangs on the walls: the sign over the stage, portraits under
/// picture lights, record sleeves in rows, and the blue glass shades.
fn hangings(p: &mut Parts, d: Detail, walls: &[Wall; 4]) {
    // The sign before the curtain: a ring, a wave and a triangle of neon
    // on a thin frame hung from the header.
    let at = |z: f32, y: f32| vec3(-HX + 0.34, 2.12 + y, z);
    let n = d.segs(24);
    let rose = rgb(255, 110, 150);
    let circle: Vec<Vec3> = (0..=n)
        .map(|k| {
            let a = TAU * k as f32 / n as f32;
            at(-0.75 + 0.27 * a.cos(), 0.27 * a.sin())
        })
        .collect();
    pipe(&mut p.glow, &circle, |_| 0.016, 6, rose);
    let crescent: Vec<Vec3> = (0..=n / 2)
        .map(|k| {
            let a = -0.6 + 2.6 * k as f32 / (n / 2) as f32;
            at(-0.75 + 0.14 * a.cos(), 0.14 * a.sin())
        })
        .collect();
    pipe(&mut p.glow, &crescent, |_| 0.013, 6, rgb(255, 220, 150));
    let wave: Vec<Vec3> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            at(-0.32 + 0.72 * t, 0.2 * (t * TAU * 2.0).sin() * (0.4 + 0.6 * (t * PI).sin()))
        })
        .collect();
    pipe(&mut p.glow, &wave, |_| 0.015, 6, rgb(130, 200, 255));
    let tri = [at(0.62, -0.24), at(1.02, -0.24), at(0.82, 0.26), at(0.62, -0.24), at(1.02, -0.24)];
    pipe(&mut p.glow, &tri, |_| 0.015, 6, rgb(255, 170, 80));
    for z in [-0.95f32, 1.0] {
        tube(
            &mut p.matte,
            at(z, 0.36) - Vec3::X * 0.03,
            vec3(-HX + 0.31, HEIGHT, z),
            0.004,
            4,
            IRON,
        );
    }
    for y in [-0.3f32, 0.36] {
        tube(
            &mut p.matte,
            at(-1.1, y) - Vec3::X * 0.03,
            at(1.1, y) - Vec3::X * 0.03,
            0.008,
            4,
            IRON,
        );
    }
    p.halos.push((at(-0.75, 0.0), 0.5, Color::new(1.0, 0.3, 0.5, 0.4)));
    p.halos.push((at(0.05, 0.0), 0.45, Color::new(0.4, 0.7, 1.0, 0.35)));
    p.halos.push((at(0.82, 0.0), 0.4, Color::new(1.0, 0.6, 0.25, 0.35)));

    // Portraits in gilt frames, a brass picture light over each.
    let portraits = [
        (0usize, HX - 1.9, 0usize),
        (0, HX - 0.55, 1),
        (0, HX - 4.55, 2),
        (3, HZ - 2.55, 3),
        (3, HZ + 2.2, 1),
        (1, HX + 4.55, 2),
    ];
    for (wi, s, k) in portraits {
        let w = &walls[wi];
        let rect = Rect::new(k as f32 * 0.25 + 0.004, 0.004, 0.242, 0.492);
        framed(p, w, (s, 1.9), (0.66, 0.9), rect, GOLD, WHITE);
        if d.medium {
            let top = on_wall(w, s, 2.5, 0.03);
            tube(&mut p.brass, top, top + w.inward * 0.14, 0.008, 5, GOLD);
            let a = top + w.inward * 0.14 - w.along * 0.2;
            tube(&mut p.brass, a, a + w.along * 0.4, 0.022, 6, GOLD);
            p.glow.cuboid(
                top + w.inward * 0.14 - Vec3::Y * 0.02,
                w.along.abs() * 0.36 + vec3(0.0, 0.006, 0.0) + w.inward.abs() * 0.02,
                0.0,
                rgb(255, 226, 170),
                1.0,
            );
        }
    }

    // Record sleeves in rows over the banquette.
    let w = &walls[1];
    let mut k = 0;
    for group in [-2.45f32, 0.0, 2.45] {
        for col in -1..=1 {
            for row in 0..2 {
                let s = HX + group + col as f32 * 0.46;
                let y = 1.78 + row as f32 * 0.46;
                let cellr = Rect::new(
                    (k % 4) as f32 * 0.25 + 0.003,
                    0.5 + ((k / 4) % 2) as f32 * 0.25 + 0.003,
                    0.244,
                    0.244,
                );
                let tone = 0.85 + 0.15 * hash(k, 3, 701);
                framed(p, w, (s, y), (0.34, 0.34), cellr, rgb(20, 18, 18), shade(WHITE, tone));
                k += 3;
            }
        }
    }

    // The shades: fans of blue glass on brass, lit from inside.
    for at in sconces() {
        let out = if at.z > HZ - 0.5 {
            -Vec3::Z
        } else if at.z < -HZ + 0.5 {
            Vec3::Z
        } else {
            -Vec3::X
        };
        let side = Vec3::Y.cross(out);
        let blades = if d.high { 7 } else { 5 };
        for k in 0..blades {
            let (a0, a1) = (
                -0.95 + 1.9 * k as f32 / blades as f32,
                -0.95 + 1.9 * (k + 1) as f32 / blades as f32,
            );
            let pt = |a: f32, r: f32, o: f32| {
                at + side * (a.sin() * r) + Vec3::Y * (a.cos() * r) + out * o
            };
            let i = [
                p.glow.push(pt(a0, 0.05, 0.02), Vec2::ZERO, out, rgb(190, 225, 255)),
                p.glow.push(pt(a1, 0.05, 0.02), Vec2::ZERO, out, rgb(190, 225, 255)),
                p.glow.push(pt(a1, 0.3, 0.1), Vec2::ZERO, out, rgb(40, 84, 200)),
                p.glow.push(pt(a0, 0.3, 0.1), Vec2::ZERO, out, rgb(40, 84, 200)),
            ];
            p.glow.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
            rib(&mut p.brass, pt(a0, 0.04, 0.022), pt(a0, 0.31, 0.104), out);
        }
        rib(
            &mut p.brass,
            pt_last(at, side, out, 0.95, 0.04),
            pt_last(at, side, out, 0.95, 0.31),
            out,
        );
        p.brass.lathe(
            at - Vec3::Y * 0.05 + out * 0.03,
            &[(0.0, 0.0), (0.02, 0.05), (0.07, 0.06), (0.09, 0.0)],
            d.segs(10),
            GOLD,
        );
        p.halos.push((at + Vec3::Y * 0.15 + out * 0.1, 0.34, Color::new(0.3, 0.5, 1.0, 0.45)));
    }
}

/// A brass rib of a glass shade, from `a` to `b`, facing `out`.
fn rib(mb: &mut MeshBuilder, a: Vec3, b: Vec3, out: Vec3) {
    let across = (b - a).cross(out).normalize_or_zero() * 0.005;
    let lift = out * 0.003;
    face(
        mb,
        [a - across + lift, a + across + lift, b + across + lift, b - across + lift],
        out,
        GOLD,
    );
}

/// The last rib of a glass shade (see [`hangings`]).
fn pt_last(at: Vec3, side: Vec3, out: Vec3, a: f32, r: f32) -> Vec3 {
    at + side * (a.sin() * r) + Vec3::Y * (a.cos() * r) + out * (0.022 + (r - 0.05) * 0.32)
}

/// The corners of the room: a gramophone on its cabinet, the band's cases
/// and an old amplifier by the stage.
fn corners(p: &mut Parts, d: Detail) {
    // The gramophone, in the corner by the door.
    let at = vec3(HX - 0.42, 0.0, HZ - 0.42);
    let yaw = -PI * 0.75;
    let turn = Quat::from_rotation_y(yaw);
    p.wood.cuboid(at + Vec3::Y * 0.4, vec3(0.56, 0.8, 0.5), yaw, WALNUT, 1.25);
    p.lacquer.cuboid(at + Vec3::Y * 0.815, vec3(0.6, 0.03, 0.54), yaw, rgb(40, 22, 14), 1.0);
    p.wood.cuboid(at + Vec3::Y * 0.9, vec3(0.42, 0.14, 0.42), yaw, shade(WALNUT, 0.9), 1.25);
    let deck = at + Vec3::Y * 0.972;
    p.lacquer.lathe(deck, &[(0.0, 0.15), (0.008, 0.15)], d.segs(20), rgb(14, 14, 16));
    p.matte.disc(deck + Vec3::Y * 0.01, 0.05, d.segs(12), rgb(170, 36, 30));
    // The horn: a thin neck that opens into a wide brass bell.
    let n = d.segs(12);
    let path: Vec<(Vec3, f32)> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let a = t * 1.9;
            let local = vec3(
                0.17,
                0.02 + 0.42 * a.sin().max(0.0).powf(0.8) + t * 0.25,
                -0.12 + 0.5 * (1.0 - a.cos()) * 0.6,
            );
            (deck + turn * local, 0.014 + 0.25 * t.powf(2.6))
        })
        .collect();
    let pts: Vec<Vec3> = path.iter().map(|s| s.0).collect();
    pipe(&mut p.brass, &pts, |i| path[i].1, d.segs(16), GOLD);
    tube(
        &mut p.brass,
        deck + turn * vec3(0.17, 0.0, -0.12),
        deck + turn * vec3(0.05, 0.03, 0.0),
        0.008,
        5,
        GOLD,
    );

    // By the stage, on the bar's side: the band's cases and an amplifier.
    let c = vec3(-HX + 0.5, 0.0, -HZ + 0.48);
    p.matte.cuboid(c + Vec3::Y * 0.21, vec3(0.74, 0.42, 0.5), 0.1, rgb(22, 20, 22), 1.0);
    p.matte.cuboid(c + vec3(0.02, 0.52, 0.0), vec3(0.62, 0.2, 0.34), -0.12, rgb(86, 50, 28), 1.0);
    if d.medium {
        for sx in [-1.0f32, 1.0] {
            p.brass.cuboid(
                c + vec3(0.02 + sx * 0.18, 0.52, 0.168),
                vec3(0.04, 0.05, 0.012),
                -0.12,
                GOLD,
                1.0,
            );
        }
        p.brass.cuboid(c + vec3(0.0, 0.3, 0.25), vec3(0.76, 0.02, 0.012), 0.1, CHROME, 1.0);
    }
    let amp = vec3(-HX + 1.35, 0.0, -HZ + 0.34);
    p.matte.cuboid(amp + Vec3::Y * 0.3, vec3(0.6, 0.6, 0.28), 0.0, rgb(150, 120, 70), 1.0);
    p.matte.cuboid(amp + vec3(0.0, 0.27, 0.142), vec3(0.5, 0.42, 0.004), 0.0, rgb(60, 44, 28), 1.0);
    p.brass.cuboid(amp + vec3(0.0, 0.54, 0.143), vec3(0.5, 0.06, 0.006), 0.0, CHROME, 1.0);
    p.glow.cuboid(
        amp + vec3(0.2, 0.54, 0.148),
        vec3(0.02, 0.02, 0.004),
        0.0,
        rgb(255, 80, 50),
        1.0,
    );
    tube(
        &mut p.hide,
        amp + vec3(-0.12, 0.6, 0.0),
        amp + vec3(0.12, 0.6, 0.0),
        0.014,
        6,
        rgb(60, 36, 22),
    );
}

// --- The lamp ------------------------------------------------------------------

/// The lamp over the table: three brass shades flared like the bells of
/// horns, each on its own rod from a brass rail hung under the ceiling.
pub fn lamp(kit: &mut Kit, quality: Quality, reach: f32) {
    let segs = if quality >= Quality::High {
        36
    } else if quality == Quality::Medium {
        24
    } else {
        16
    };
    let grow = reach - 0.45;
    let mut brass = MeshBuilder::default();
    let mut inside = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let brass_c = rgb(206, 160, 76);
    // The bell, from its rim up to the neck.
    let bell = [
        (0.0, 0.17),
        (0.006, 0.172),
        (0.012, 0.166),
        (0.03, 0.135),
        (0.06, 0.098),
        (0.1, 0.07),
        (0.15, 0.05),
        (0.21, 0.036),
        (0.27, 0.028),
        (0.3, 0.03),
        (0.31, 0.02),
    ];
    let rail_y = LAMP_Y + 0.62;
    for x in lamp_xs(reach) {
        let at = vec3(x, LAMP_Y, 0.0);
        brass.lathe(at, &bell, segs, brass_c);
        // Inside: pale enamel, bright round the bulb.
        let inner: Vec<(f32, f32)> =
            bell[2..8].iter().rev().map(|(y, r)| (*y - 0.004, r - 0.004)).collect();
        spun(&mut inside, at, Vec3::Y, &inner, segs, rgb(255, 222, 160));
        glow.disc(at + Vec3::Y * 0.1, 0.066, segs, rgb(255, 236, 190));
        let mut bulb = MeshBuilder::default();
        ball(&mut bulb, at + Vec3::Y * 0.07, 0.034, 12, rgb(255, 250, 232));
        append(&mut glow, bulb);
        // A collar, the rod and a cup on the rail.
        brass.lathe(at + Vec3::Y * 0.31, &[(0.0, 0.02), (0.02, 0.026), (0.04, 0.012)], 12, brass_c);
        tube(&mut brass, at + Vec3::Y * 0.33, vec3(x, rail_y, 0.0), 0.0065, 6, brass_c);
        brass.lathe(
            vec3(x, rail_y - 0.04, 0.0),
            &[(0.0, 0.008), (0.02, 0.022), (0.04, 0.022)],
            12,
            brass_c,
        );
    }
    // The rail, with a ball at each end, on two rods from the ceiling.
    let half = reach + 0.2 + grow * 0.2;
    tube(&mut brass, vec3(-half, rail_y, 0.0), vec3(half, rail_y, 0.0), 0.014, 10, brass_c);
    for sx in [-1.0f32, 1.0] {
        ball(&mut brass, vec3(sx * half, rail_y, 0.0), 0.026, 10, brass_c);
        let x = sx * reach * 0.5;
        tube(&mut brass, vec3(x, rail_y, 0.0), vec3(x, HEIGHT, 0.0), 0.006, 6, brass_c);
        brass.lathe(vec3(x, HEIGHT - 0.03, 0.0), &[(0.0, 0.02), (0.03, 0.05)], 12, brass_c);
    }
    kit.add(brass, None, Surface::lit(1.2, 70.0, 0.25, 0.5), Layer::Lamp);
    kit.add(inside, None, Surface::UNLIT, Layer::Lamp);
    kit.add(glow, None, Surface::UNLIT, Layer::Lamp);
}

// --- The picture in the shop ---------------------------------------------------

/// The hall's picture in the shop: `wall` and `floor` are the two parts of
/// the frame, the little table is drawn afterwards at `table_c`, `table_w`
/// wide.
pub fn picture(wall: Rect, floor: Rect, table_c: Vec2, table_w: f32) {
    use crate::paint::{
        draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle, draw_triangle,
    };
    use crate::theme_art::{gradient, quad, rgb, rgba, shades};
    let (x0, y0, w, h) = (wall.x, wall.y, wall.w, wall.h);
    let base = y0 + h;
    // Midnight blue walls over dark panelling.
    gradient(wall, rgb(14, 20, 46), rgb(24, 34, 74), 6);
    draw_rectangle(x0, base - h * 0.2, w, h * 0.2, rgb(52, 28, 18));
    draw_line(x0, base - h * 0.2, x0 + w, base - h * 0.2, 1.0, rgb(200, 156, 76));
    // The stage on the left: the red curtain in folds, a valance over it.
    let (sx, sw) = (x0, w * 0.56);
    let stage_y = base - h * 0.1;
    draw_rectangle(sx, y0, sw, stage_y - y0, rgb(96, 12, 18));
    let folds = 13;
    for k in 0..folds {
        let x = sx + sw * k as f32 / folds as f32;
        let fw = sw / folds as f32;
        draw_rectangle(x, y0, fw * 0.45, stage_y - y0, rgb(140, 20, 26));
        draw_rectangle(x + fw * 0.45, y0, fw * 0.2, stage_y - y0, rgb(66, 8, 14));
    }
    for k in 0..5 {
        let cx = sx + sw * (k as f32 + 0.5) / 5.0;
        draw_ellipse(cx, y0 + h * 0.07, sw / 10.0, h * 0.09, rgb(120, 14, 20));
    }
    draw_rectangle(sx, y0, sw, h * 0.07, rgb(120, 14, 20));
    for k in 0..5 {
        let cx = sx + sw * (k as f32 + 0.5) / 5.0;
        draw_ellipse(cx, y0 + h * 0.155, sw / 12.0, 1.2, rgb(214, 170, 84));
    }
    // The boards, with a brass edge.
    draw_rectangle(sx, stage_y, sw, base - stage_y, rgb(70, 40, 24));
    draw_line(sx, stage_y, sx + sw, stage_y, 1.2, rgb(214, 170, 84));
    draw_rectangle(sx + sw, y0, 3.0, h, rgb(40, 22, 16));
    // The sign: a ring, a wave and a triangle of neon.
    let (nx, ny) = (sx + sw * 0.34, y0 + h * 0.3);
    draw_circle(nx - sw * 0.2, ny, h * 0.12, rgba(255, 90, 140, 0.14));
    draw_circle_lines(nx - sw * 0.2, ny, h * 0.075, 1.5, rgb(255, 120, 160));
    for k in 0..8 {
        let (t0, t1) = (k as f32 / 8.0, (k + 1) as f32 / 8.0);
        let p = |t: f32| vec2(nx - sw * 0.08 + sw * 0.2 * t, ny + (t * TAU * 2.0).sin() * h * 0.05);
        draw_line(p(t0).x, p(t0).y, p(t1).x, p(t1).y, 1.5, rgb(130, 200, 255));
    }
    let tri = [
        vec2(nx + sw * 0.17, ny + h * 0.06),
        vec2(nx + sw * 0.29, ny + h * 0.06),
        vec2(nx + sw * 0.23, ny - h * 0.07),
    ];
    for k in 0..3 {
        draw_line(
            tri[k].x,
            tri[k].y,
            tri[(k + 1) % 3].x,
            tri[(k + 1) % 3].y,
            1.5,
            rgb(255, 176, 90),
        );
    }
    // The piano with its lid up, and the double bass.
    let (px, pw) = (sx + sw * 0.1, sw * 0.36);
    let body = stage_y - h * 0.22;
    draw_rectangle(px, body, pw, h * 0.07, rgb(10, 10, 12));
    quad(
        vec2(px + pw * 0.1, body),
        vec2(px + pw, body),
        vec2(px + pw * 0.95, body - h * 0.2),
        vec2(px + pw * 0.4, body - h * 0.17),
        rgb(22, 20, 24),
    );
    draw_line(px + pw * 0.8, body, px + pw * 0.75, body - h * 0.18, 1.0, rgb(214, 170, 84));
    draw_rectangle(px - pw * 0.06, body + h * 0.02, pw * 0.1, h * 0.025, rgb(236, 228, 208));
    for lx in [px + pw * 0.08, px + pw * 0.9] {
        draw_rectangle(lx, body + h * 0.07, 2.0, h * 0.15, rgb(10, 10, 12));
    }
    let bx = sx + sw * 0.56;
    draw_ellipse(bx, stage_y - h * 0.12, w * 0.032, h * 0.1, rgb(150, 76, 28));
    draw_ellipse(bx, stage_y - h * 0.25, w * 0.024, h * 0.07, rgb(150, 76, 28));
    draw_rectangle(bx - 1.2, stage_y - h * 0.52, 2.4, h * 0.26, rgb(30, 20, 16));
    draw_circle(bx, stage_y - h * 0.53, 2.2, rgb(110, 54, 22));
    // Spotlights through the smoke.
    for (k, c) in [rgba(255, 190, 110, 0.16), rgba(255, 60, 50, 0.14), rgba(80, 120, 255, 0.16)]
        .into_iter()
        .enumerate()
    {
        let tx = sx + sw * (0.24 + 0.24 * k as f32);
        let top = vec2(sx + sw * (0.5 + 0.2 * k as f32), y0);
        draw_triangle(top, vec2(tx - sw * 0.13, stage_y), vec2(tx + sw * 0.13, stage_y), c);
        draw_circle(top.x, top.y + 1.5, 2.2, rgb(255, 240, 210));
    }
    // On the right: the bar's bottles lit from behind, a portrait, a shade.
    let (rx, rw) = (sx + sw + 3.0, w - sw - 3.0);
    let (bx0, bw) = (rx + rw * 0.36, rw * 0.6);
    draw_rectangle(bx0 - 2.0, y0 + h * 0.24, bw + 4.0, h * 0.5, rgb(52, 28, 18));
    gradient(Rect::new(bx0, y0 + h * 0.27, bw, h * 0.44), rgb(120, 60, 30), rgb(255, 170, 80), 4);
    for row in 0..3 {
        let y = y0 + h * (0.41 + row as f32 * 0.15);
        draw_line(bx0, y, bx0 + bw, y, 1.0, rgb(60, 34, 20));
        for k in 0..6 {
            let x = bx0 + bw * (k as f32 + 0.5) / 6.0;
            let c = [rgb(30, 70, 40), rgb(90, 40, 16), rgb(30, 40, 90)][(k + row) % 3];
            draw_rectangle(x - 1.3, y - h * 0.09, 2.6, h * 0.09, c);
            draw_rectangle(x - 0.5, y - h * 0.12, 1.0, h * 0.03, c);
        }
    }
    draw_rectangle(bx0 - 4.0, base - h * 0.2, bw + 8.0, h * 0.2, rgb(110, 30, 26));
    draw_rectangle(bx0 - 5.0, base - h * 0.22, bw + 10.0, 2.5, rgb(214, 170, 84));
    let (fx, fy) = (rx + rw * 0.17, y0 + h * 0.4);
    draw_rectangle(fx - rw * 0.1, fy - h * 0.14, rw * 0.2, h * 0.28, rgb(214, 170, 84));
    draw_rectangle(fx - rw * 0.08, fy - h * 0.12, rw * 0.16, h * 0.24, rgb(30, 60, 110));
    draw_ellipse(fx, fy - h * 0.01, rw * 0.045, h * 0.06, rgb(200, 130, 80));
    draw_rectangle(fx - rw * 0.08, fy + h * 0.07, rw * 0.16, h * 0.05, rgb(16, 16, 20));
    draw_circle(fx, y0 + h * 0.13, h * 0.09, rgba(80, 130, 255, 0.16));
    draw_triangle(
        vec2(fx, y0 + h * 0.18),
        vec2(fx - 4.0, y0 + h * 0.09),
        vec2(fx + 4.0, y0 + h * 0.09),
        rgb(110, 160, 255),
    );

    // The floor: black and oxblood tiles on the diagonal.
    gradient(floor, rgb(40, 14, 16), rgb(16, 8, 10), 4);
    let rows = 4;
    for j in 0..rows {
        let t = (j as f32 + 0.5) / rows as f32;
        let (cy, hh) = (floor.y + floor.h * t, floor.h / rows as f32 / 2.0);
        let hw = floor.w / 18.0 * (0.75 + 0.5 * t);
        let n = (floor.w / (4.0 * hw)) as i32 + 1;
        for k in -n..=n {
            let cx = floor.x + floor.w / 2.0 + (k as f32 * 2.0 + (j % 2) as f32) * hw;
            if cx - hw < floor.x || cx + hw > floor.x + floor.w {
                continue;
            }
            quad(
                vec2(cx - hw, cy),
                vec2(cx, cy - hh),
                vec2(cx + hw, cy),
                vec2(cx, cy + hh),
                rgba(120, 30, 30, 0.5 - 0.2 * t),
            );
        }
    }
    // Candles on round tables at the sides.
    for cx in [floor.x + floor.w * 0.1, floor.x + floor.w * 0.9] {
        let cy = floor.y + floor.h * 0.3;
        draw_ellipse(cx, cy, floor.w * 0.055, floor.h * 0.09, rgb(28, 18, 16));
        draw_rectangle(cx - 0.8, cy, 1.6, floor.h * 0.4, rgb(150, 116, 60));
        draw_circle(cx, cy - 3.0, 7.0, rgba(255, 130, 60, 0.16));
        draw_rectangle(cx - 1.5, cy - 4.0, 3.0, 4.0, rgb(190, 40, 30));
        draw_circle(cx, cy - 4.5, 1.2, rgb(255, 220, 140));
    }
    quad(
        vec2(table_c.x - table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.5, floor.y + floor.h),
        vec2(table_c.x + table_w * 0.36, table_c.y + floor.h * 0.2),
        vec2(table_c.x - table_w * 0.36, table_c.y + floor.h * 0.2),
        rgba(255, 190, 110, 0.07),
    );
    shades(vec2(table_c.x, wall.y + wall.h * 0.3), table_w, rgb(206, 160, 76), wall.y);
}
