//! The newer tables of the shop: the temple gate, the pharaoh's pylons, the
//! old forest, the starship, the Gothic oak, the imperial jade, the rum
//! barrels, the laser grid, the solid gold and the monolith. Their styles,
//! their legs, the pictures on their aprons and what they are made of; the
//! rest of a table (rails, castings, pockets) is built in [`crate::tables`].

use macroquad::prelude::*;
use snook_legend_proto::shop::TableStyle;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, Surface};
use crate::room::tube;
use crate::tables::{Apron, Finish, Legs, Pockets, Style, tapered_post};
use crate::textures::{Pixels, fbm, hash, image, lerp3, noise};

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

const GOLD: Color = Color::new(0.90, 0.70, 0.28, 1.0);
const GOLD_SURFACE: Surface = Surface::lit(2.2, 120.0, 0.15, 0.9);
const LEATHER: Surface = Surface::lit(0.5, 30.0, 0.0, 0.2);
const IRON: Surface = Surface::lit(0.9, 40.0, 0.12, 0.3);

/// The styles of the newer tables (the older ones are in
/// [`crate::tables`]).
pub(crate) fn style(s: TableStyle) -> Style {
    let cold = Color::new(0.62, 0.82, 1.0, 1.0);
    match s {
        TableStyle::Zen => Style {
            rail: ([0.055, 0.05, 0.05], [0.02, 0.018, 0.018], 197),
            body: ([0.05, 0.045, 0.045], [0.018, 0.016, 0.016], 199),
            wood: Surface::lit(1.5, 140.0, 0.1, 0.9),
            cast: Color::new(0.60, 0.09, 0.06, 1.0),
            cast_surface: Surface::lit(1.3, 110.0, 0.1, 0.85),
            lip: rgb(16, 14, 14),
            lip_surface: LEATHER,
            sights: Color::new(0.88, 0.70, 0.32, 1.0),
            diamonds: false,
            trim: Color::new(0.66, 0.10, 0.07, 1.0),
            legs: Legs::Trestle,
            leg_rings: false,
            apron: Apron::Panel,
            apron_h: 0.17,
            pockets: Pockets::Plates,
            finish: Finish::Wood,
            glow: cold,
            gilt: false,
        },
        TableStyle::Pharaoh => Style {
            rail: ([0.82, 0.68, 0.46], [0.56, 0.42, 0.25], 211),
            body: ([0.80, 0.66, 0.44], [0.54, 0.40, 0.24], 223),
            wood: Surface::lit(0.25, 20.0, 0.04, 0.1),
            cast: GOLD,
            cast_surface: GOLD_SURFACE,
            lip: rgb(20, 36, 104),
            lip_surface: LEATHER,
            sights: Color::new(0.10, 0.22, 0.62, 1.0),
            diamonds: true,
            trim: GOLD,
            legs: Legs::Pylon,
            leg_rings: false,
            apron: Apron::Panel,
            apron_h: 0.22,
            pockets: Pockets::Plates,
            finish: Finish::Sandstone,
            glow: cold,
            gilt: false,
        },
        TableStyle::Forest => Style {
            rail: ([0.52, 0.34, 0.18], [0.24, 0.14, 0.07], 227),
            body: ([0.40, 0.31, 0.22], [0.13, 0.09, 0.06], 229),
            wood: Surface::lit(0.3, 26.0, 0.05, 0.2),
            cast: Color::new(0.30, 0.24, 0.14, 1.0),
            cast_surface: Surface::lit(1.2, 60.0, 0.1, 0.5),
            lip: rgb(48, 30, 18),
            lip_surface: LEATHER,
            sights: rgb(232, 226, 204),
            diamonds: false,
            trim: Color::new(0.24, 0.38, 0.14, 1.0),
            legs: Legs::Trunk,
            leg_rings: false,
            apron: Apron::Lip,
            apron_h: 0.2,
            pockets: Pockets::Nets,
            finish: Finish::Wood,
            glow: cold,
            gilt: false,
        },
        TableStyle::Starship => Style {
            rail: ([0.90, 0.92, 0.95], [0.50, 0.55, 0.64], 233),
            body: ([0.88, 0.90, 0.94], [0.48, 0.53, 0.62], 239),
            wood: Surface::lit(1.4, 130.0, 0.12, 0.85),
            cast: Color::new(0.50, 0.54, 0.60, 1.0),
            cast_surface: Surface::lit(1.3, 120.0, 0.1, 0.55),
            lip: rgb(20, 24, 32),
            lip_surface: Surface::lit(0.3, 20.0, 0.0, 0.1),
            sights: Color::new(0.30, 0.85, 1.0, 1.0),
            diamonds: false,
            trim: Color::new(0.30, 0.85, 1.0, 1.0),
            legs: Legs::Pedestal,
            leg_rings: false,
            apron: Apron::Slim,
            apron_h: 0.13,
            pockets: Pockets::Plates,
            finish: Finish::Hull,
            glow: Color::new(0.35, 0.88, 1.0, 1.0),
            gilt: false,
        },
        TableStyle::Gothic => Style {
            rail: ([0.21, 0.135, 0.08], [0.07, 0.045, 0.03], 241),
            body: ([0.19, 0.12, 0.075], [0.065, 0.04, 0.028], 251),
            wood: Surface::lit(0.5, 50.0, 0.06, 0.45),
            cast: Color::new(0.13, 0.13, 0.14, 1.0),
            cast_surface: IRON,
            lip: rgb(70, 16, 18),
            lip_surface: LEATHER,
            sights: rgb(236, 228, 204),
            diamonds: true,
            trim: Color::new(0.55, 0.42, 0.20, 1.0),
            legs: Legs::Cluster,
            leg_rings: false,
            apron: Apron::Panel,
            apron_h: 0.26,
            pockets: Pockets::Nets,
            finish: Finish::Wood,
            glow: cold,
            gilt: false,
        },
        TableStyle::Jade => Style {
            rail: ([0.44, 0.74, 0.58], [0.10, 0.33, 0.22], 257),
            body: ([0.42, 0.72, 0.56], [0.09, 0.31, 0.21], 263),
            wood: Surface::lit(1.4, 130.0, 0.08, 0.85),
            cast: GOLD,
            cast_surface: GOLD_SURFACE,
            lip: rgb(14, 40, 28),
            lip_surface: LEATHER,
            sights: Color::new(0.88, 0.70, 0.32, 1.0),
            diamonds: true,
            trim: GOLD,
            legs: Legs::Cabriole,
            leg_rings: true,
            apron: Apron::Beaded,
            apron_h: 0.2,
            pockets: Pockets::Plates,
            finish: Finish::Marble,
            glow: cold,
            gilt: true,
        },
        TableStyle::Galleon => Style {
            rail: ([0.46, 0.38, 0.29], [0.20, 0.15, 0.11], 269),
            body: ([0.44, 0.31, 0.19], [0.18, 0.11, 0.06], 271),
            wood: Surface::lit(0.2, 20.0, 0.04, 0.12),
            cast: Color::new(0.12, 0.12, 0.13, 1.0),
            cast_surface: IRON,
            lip: rgb(44, 28, 16),
            lip_surface: LEATHER,
            sights: Color::new(0.72, 0.56, 0.26, 1.0),
            diamonds: false,
            trim: Color::new(0.15, 0.14, 0.14, 1.0),
            legs: Legs::Barrel,
            leg_rings: false,
            apron: Apron::Panel,
            apron_h: 0.21,
            pockets: Pockets::Nets,
            finish: Finish::Wood,
            glow: cold,
            gilt: false,
        },
        TableStyle::Synthwave => Style {
            rail: ([0.05, 0.03, 0.09], [0.15, 0.95, 1.0], 277),
            body: ([0.04, 0.02, 0.08], [1.0, 0.2, 0.8], 281),
            wood: Surface::lit(1.4, 140.0, 0.12, 0.9),
            cast: Color::new(0.25, 0.22, 0.32, 1.0),
            cast_surface: Surface::lit(1.6, 90.0, 0.2, 0.6),
            lip: rgb(14, 10, 22),
            lip_surface: Surface::lit(0.3, 20.0, 0.0, 0.1),
            sights: Color::new(1.0, 0.62, 0.15, 1.0),
            diamonds: true,
            trim: Color::new(1.0, 0.2, 0.75, 1.0),
            legs: Legs::Blade,
            leg_rings: false,
            apron: Apron::Slim,
            apron_h: 0.12,
            pockets: Pockets::Plates,
            finish: Finish::Grid,
            glow: Color::new(1.0, 0.2, 0.8, 1.0),
            gilt: false,
        },
        TableStyle::Midas => Style {
            rail: ([1.0, 0.80, 0.30], [0.72, 0.47, 0.10], 283),
            body: ([0.98, 0.78, 0.28], [0.70, 0.45, 0.09], 293),
            wood: Surface::lit(2.0, 110.0, 0.14, 0.85),
            cast: Color::new(0.98, 0.82, 0.42, 1.0),
            cast_surface: Surface::lit(2.4, 130.0, 0.16, 0.95),
            lip: rgb(12, 11, 11),
            lip_surface: LEATHER,
            sights: Color::new(0.06, 0.06, 0.07, 1.0),
            diamonds: true,
            trim: Color::new(0.98, 0.82, 0.42, 1.0),
            legs: Legs::Column,
            leg_rings: false,
            apron: Apron::Beaded,
            apron_h: 0.24,
            pockets: Pockets::Plates,
            finish: Finish::Metal,
            glow: cold,
            gilt: true,
        },
        TableStyle::Monolith => Style {
            rail: ([0.64, 0.63, 0.61], [0.38, 0.37, 0.36], 307),
            body: ([0.60, 0.59, 0.57], [0.35, 0.34, 0.33], 311),
            wood: Surface::lit(0.15, 12.0, 0.03, 0.05),
            cast: Color::new(0.11, 0.11, 0.12, 1.0),
            cast_surface: IRON,
            lip: rgb(14, 14, 15),
            lip_surface: Surface::lit(0.3, 16.0, 0.0, 0.05),
            sights: Color::new(0.95, 0.85, 0.65, 1.0),
            diamonds: false,
            trim: Color::new(0.14, 0.14, 0.15, 1.0),
            legs: Legs::Plinth,
            leg_rings: false,
            apron: Apron::Slim,
            apron_h: 0.16,
            pockets: Pockets::Plates,
            finish: Finish::Concrete,
            glow: Color::new(1.0, 0.78, 0.45, 1.0),
            gilt: false,
        },
        other => unreachable!("{other:?} is one of the first tables"),
    }
}

/// What a table's legs are made of, when it is not what its rails are.
pub(crate) fn leg_finish(s: TableStyle) -> Option<Finish> {
    match s {
        TableStyle::Forest => Some(Finish::Bark),
        _ => None,
    }
}

// --- Materials -------------------------------------------------------------------

/// The textures of the newer finishes (see [`crate::tables::Finish`]).
pub(crate) fn material(finish: Finish, (light, dark, seed): ([f32; 3], [f32; 3], u32)) -> Pixels {
    use std::f32::consts::TAU;
    match finish {
        Finish::Sandstone => image(256, move |u, v| {
            // Fine strata lying along the stone, drifting a little, and a
            // grain of sand all over.
            let drift = fbm(u * 3.0, v * 3.0, 3, seed, 3);
            let strata = ((v * 14.0 + drift * 2.4) * TAU).sin() * 0.5 + 0.5;
            let band = fbm(u * 2.0, v * 24.0, 2, seed + 5, 2);
            let grain = hash((u * 512.0) as i32, (v * 512.0) as i32, seed + 9);
            lerp3(light, dark, 0.16 + 0.3 * strata * band + 0.3 * drift + 0.16 * (grain - 0.5))
        }),
        Finish::Hull => image(256, move |u, v| {
            // Panels four across and two up, each of its own shade of
            // white, with dark seams, a rivet at each corner and a faint
            // stencilled stripe on some.
            let (pu, pv) = (u * 4.0, v * 2.0);
            let (fu, fv) = (pu.fract(), pv.fract());
            let id = hash(pu as i32, pv as i32, seed);
            let seam = fu.min(1.0 - fu).min((fv.min(1.0 - fv)) * 0.5);
            let rivet = {
                let (du, dv) = (fu.min(1.0 - fu) - 0.1, (fv.min(1.0 - fv)) * 0.5 - 0.1);
                du * du + dv * dv < 0.0009
            };
            let mut t = 0.06 + 0.16 * id + 0.05 * noise(u * 64.0, v * 8.0, 64, seed + 3);
            if id > 0.7 && (0.42..0.5).contains(&fv) {
                t += 0.3;
            }
            if rivet {
                t = 0.55;
            }
            if seam < 0.012 {
                t = 0.95;
            } else if seam < 0.024 {
                t -= 0.08;
            }
            lerp3(light, dark, t)
        }),
        Finish::Grid => image(256, move |u, v| {
            // A dark ground ruled with fine glowing lines, brighter where
            // they cross, with a soft glow either side of each.
            let n = 8.0;
            let d = |x: f32| ((x * n).fract() - 0.5).abs();
            let (du, dv) = (0.5 - d(u), 0.5 - d(v));
            let near = du.min(dv);
            let line = (1.0 - near / 0.035).clamp(0.0, 1.0);
            let glow = (1.0 - near / 0.16).clamp(0.0, 1.0).powi(2) * 0.3;
            let cross = if du < 0.05 && dv < 0.05 { 0.3 } else { 0.0 };
            let c = lerp3(light, dark, (line + glow).min(1.0));
            let k = cross * line;
            [0, 1, 2].map(|i| (c[i] as f32 + (255.0 - c[i] as f32) * k) as u8)
        }),
        Finish::Metal => image(256, move |u, v| {
            // Brushed: fine scratches along the metal, a slow change of
            // tone across it.
            let scratch = noise(u * 6.0, v * 220.0, 220, seed) * 0.6
                + noise(u * 24.0, v * 96.0, 96, seed + 3) * 0.4;
            let tone = fbm(u * 2.0, v * 2.0, 2, seed + 7, 2);
            lerp3(light, dark, 0.1 + 0.26 * (scratch - 0.5) + 0.2 * tone)
        }),
        Finish::Concrete => image(256, move |u, v| {
            // Clouds of cement, the pores the air left, the lines of the
            // boards it was cast against.
            let cloud = fbm(u * 4.0, v * 4.0, 4, seed, 4);
            let fine = noise(u * 96.0, v * 96.0, 96, seed + 5);
            let pore = hash((u * 256.0) as i32 / 2, (v * 256.0) as i32 / 2, seed + 11);
            let board = ((v * 4.0).fract() - 0.5).abs();
            let mut t = 0.1 + 0.5 * cloud + 0.14 * (fine - 0.5);
            if pore > 0.985 {
                t += 0.4;
            }
            if board > 0.488 {
                t += 0.14;
            }
            lerp3(light, dark, t)
        }),
        Finish::Bark => image(256, move |u, v| {
            // Ridges running up the trunk (along `v`), forking and
            // joining, deep furrows between them, lichen here and there.
            let wander = fbm(u * 4.0, v * 2.0, 4, seed, 3) * 1.4;
            let ridge = ((u * 14.0 + wander) * TAU).sin() * 0.5 + 0.5;
            let split = noise(u * 28.0, v * 6.0, 28, seed + 3);
            let furrow = (1.0 - ridge).powf(2.2) * (0.6 + 0.4 * split);
            let plate = noise(u * 20.0, v * 34.0, 20, seed + 7);
            let c = lerp3(light, dark, 0.12 + 0.75 * furrow + 0.22 * (plate - 0.5));
            let lichen = fbm(u * 6.0, v * 6.0, 6, seed + 13, 3);
            if lichen > 0.66 && furrow < 0.3 {
                let k = ((lichen - 0.66) * 6.0).min(0.5);
                let moss = [96.0, 128.0, 70.0];
                [0, 1, 2].map(|i| (c[i] as f32 + (moss[i] - c[i] as f32) * k) as u8)
            } else {
                c
            }
        }),
        _ => unreachable!("one of the first finishes"),
    }
}

/// The picture on the apron of a table whose apron is a panel
/// ([`Apron::Panel`]): once from the rail (`v` = 0) to the apron's lower
/// edge, repeating along the table.
pub(crate) fn skirt(s: TableStyle) -> Pixels {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    };
    let to8 = |c: [f32; 3]| [0, 1, 2].map(|i| (c[i].clamp(0.0, 1.0) * 255.0).round() as u8);
    match s {
        TableStyle::Zen => image(256, move |u, v| {
            // Black lacquer between two vermilion borders; a line of gold
            // waves rolling along the middle, and gold dust above it.
            let lacquer = [0.045, 0.04, 0.04];
            let red = [0.62, 0.09, 0.06];
            let gold = [0.86, 0.66, 0.28];
            if !(0.07..=0.9).contains(&v) {
                return to8(red);
            }
            if !(0.09..=0.88).contains(&v) {
                return to8(gold);
            }
            // Each wave: a crest curling over, drawn as nested arcs.
            let x = (u * 4.0).fract() - 0.5;
            let y = (v - 0.62) / 0.5;
            let r = (x * x + y * y).sqrt();
            let arcs = y < 0.0 && r < 0.48 && ((r * 9.0).fract() < 0.26);
            let dust = hash((u * 256.0) as i32, (v * 256.0) as i32, 3) > 0.993 && v < 0.4;
            let sheen = 0.5 + 0.5 * ((u * 2.0 + v) * std::f32::consts::TAU).sin();
            if arcs || dust {
                to8(gold)
            } else {
                to8(mix(lacquer, [0.09, 0.08, 0.08], sheen * 0.6))
            }
        }),
        TableStyle::Pharaoh => image(256, move |u, v| {
            // A frieze cut in sandstone: a band of lapis with gold bars
            // above, tall lotus buds below, each between two reeds.
            let stone = |t: f32| mix([0.80, 0.66, 0.44], [0.56, 0.42, 0.25], t);
            let lapis = [0.09, 0.19, 0.55];
            let gold = [0.88, 0.68, 0.27];
            let grain = fbm(u * 4.0, v * 16.0, 4, 31, 3);
            if v < 0.05 || (0.3..0.34).contains(&v) || v > 0.95 {
                return to8(gold);
            }
            if v < 0.3 {
                // Lapis and gold blocks in turn, with a fine line between.
                let k = (u * 12.0).fract();
                return to8(if k < 0.06 {
                    stone(0.9)
                } else if (u * 12.0) as i32 % 2 == 0 {
                    lapis
                } else {
                    gold
                });
            }
            let x = (u * 6.0).fract() - 0.5;
            let y = (v - 0.34) / 0.61; // 0 under the band, 1 at the bottom
            // The bud: a pointed oval on a stem; the reeds either side.
            let bud = (x / (0.2 * (1.0 - (y - 0.35).abs() * 1.9).max(0.0))).abs() < 1.0
                && (0.08..0.62).contains(&y);
            let stem = x.abs() < 0.03 && y >= 0.62;
            let reed = (x.abs() - 0.38).abs() < 0.025 && y > 0.2;
            if bud {
                to8(if x.abs() < 0.035 { gold } else { lapis })
            } else if stem || reed {
                to8(gold)
            } else {
                to8(stone(0.2 + 0.5 * grain))
            }
        }),
        TableStyle::Gothic => image(256, move |u, v| {
            // A row of pointed arches cut deep into the oak, a trefoil in
            // the head of each, slim mullions between them.
            let wood = |t: f32| mix([0.36, 0.23, 0.13], [0.05, 0.03, 0.02], t);
            let grain =
                noise(u * 4.0, v * 90.0, 90, 17) * 0.6 + fbm(u * 3.0, v * 3.0, 3, 19, 2) * 0.4;
            let x = (u * 2.0).fract() - 0.5; // two arches a tile
            let y = v;
            // The arch: two arcs struck from either foot, meeting in a point.
            let (half, spring) = (0.36, 0.52);
            let inside = if y > spring {
                x.abs() < half && y < 0.93
            } else {
                let d = |cx: f32| ((x - cx).powi(2) + ((spring - y) * 0.5).powi(2)).sqrt();
                d(-half) < 2.0 * half && d(half) < 2.0 * half && y > 0.07
            };
            let edge = {
                let d = |cx: f32| ((x - cx).powi(2) + ((spring - y) * 0.5).powi(2)).sqrt();
                if y > spring {
                    (half - x.abs()).min(0.93 - y)
                } else {
                    (2.0 * half - d(-half)).min(2.0 * half - d(half))
                }
            };
            // The trefoil: three little circles in the arch's head.
            let lobe =
                |cx: f32, cy: f32| ((x - cx).powi(2) + ((y - cy) * 0.5).powi(2)).sqrt() < 0.075;
            let trefoil = lobe(0.0, 0.3) || lobe(-0.085, 0.5) || lobe(0.085, 0.5);
            if inside && trefoil {
                to8(wood(0.25 + 0.3 * grain))
            } else if inside {
                // The recess: in shade, darkest under its upper edge.
                let shade = 1.25 - (edge / 0.08).min(1.0) * 0.35;
                to8(wood((0.82 + 0.2 * grain) * shade))
            } else if edge > -0.03 {
                // The moulding round the arch catches the light.
                to8(wood(-0.35 + 0.3 * grain))
            } else {
                to8(wood(0.15 + 0.45 * grain))
            }
        }),
        TableStyle::Galleon => image(256, move |u, v| {
            // Three ship's planks, weathered grey, caulked dark, studded
            // with iron nails; a tarred rope along the top.
            let plank = |t: f32| mix([0.46, 0.38, 0.29], [0.19, 0.14, 0.10], t);
            if v < 0.16 {
                // The rope: strands laid on a slant.
                let strand = ((u * 28.0 + v * 6.0).fract() - 0.5).abs() * 2.0;
                let round = 1.0 - ((v - 0.08) / 0.08).powi(2);
                let c = mix([0.30, 0.22, 0.12], [0.72, 0.58, 0.36], strand * round);
                return to8(c);
            }
            let row = ((v - 0.16) / 0.28).min(2.999);
            let (k, f) = (row as i32, row.fract());
            let grain = noise(u * 3.0 + k as f32 * 7.0, v * 70.0, 70, 23 + k as u32) * 0.5
                + fbm(u * 6.0, v * 6.0, 6, 29, 3) * 0.5;
            let seam = f < 0.05 || f > 0.96;
            // Butt joints, staggered plank to plank, a nail either side.
            let joint = (u * 2.0 + k as f32 * 0.37).fract();
            let nail = {
                let du = (joint.min(1.0 - joint) - 0.04) * 0.5;
                let dv = (f - 0.5).abs() - 0.25;
                du * du * 64.0 + dv * dv < 0.004
            };
            if nail {
                to8([0.08, 0.08, 0.09])
            } else if seam || joint < 0.006 {
                to8([0.06, 0.045, 0.035])
            } else {
                to8(plank(0.15 + 0.6 * grain + (hash(k, 0, 37) - 0.5) * 0.2))
            }
        }),
        other => unreachable!("{other:?} has no panel"),
    }
}

// --- Legs ------------------------------------------------------------------------

/// A box whose sides slope: `(x0, z0)` its half size at the bottom,
/// `(x1, z1)` at the top, `h` high.
#[allow(clippy::too_many_arguments)]
fn battered(
    mb: &mut MeshBuilder,
    at: Vec3,
    h: f32,
    (x0, z0): (f32, f32),
    (x1, z1): (f32, f32),
    color: Color,
    uv: f32,
) {
    let c = |sx: f32, sz: f32, t: f32| {
        at + vec3(sx * (x0 + (x1 - x0) * t), h * t, sz * (z0 + (z1 - z0) * t))
    };
    for (a, b) in [
        ((-1.0, 1.0), (1.0, 1.0)),
        ((1.0, 1.0), (1.0, -1.0)),
        ((1.0, -1.0), (-1.0, -1.0)),
        ((-1.0, -1.0), (-1.0, 1.0)),
    ] {
        mb.quad_world_uv(
            [c(a.0, a.1, 0.0), c(b.0, b.1, 0.0), c(b.0, b.1, 1.0), c(a.0, a.1, 1.0)],
            color,
            uv,
        );
    }
    mb.quad_world_uv(
        [c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, -1.0, 1.0), c(-1.0, -1.0, 1.0)],
        color,
        uv,
    );
}

/// A shape swept up through horizontal rings: each a circle of its own
/// radius round its own centre (a cabriole leg, a leaning trunk), from the
/// bottom up, shaded smoothly.
fn swept(mb: &mut MeshBuilder, rings: &[(Vec3, f32)], segments: u32, color: Color) {
    let n = rings.len();
    let first = mb.vertices.len() as u16;
    for k in 0..=segments {
        let a = k as f32 / segments as f32 * std::f32::consts::TAU;
        let d = vec3(a.cos(), 0.0, a.sin());
        for (i, &(c, r)) in rings.iter().enumerate() {
            let (below, above) = (rings[i.saturating_sub(1)], rings[(i + 1).min(n - 1)]);
            let p = c + d * r;
            // The slope of the surface along the sweep, on this side.
            let along = (above.0 + d * above.1) - (below.0 + d * below.1);
            let round = vec3(-a.sin(), 0.0, a.cos());
            let normal = round.cross(along).normalize_or_zero();
            let normal = if normal.dot(d) < 0.0 { -normal } else { normal };
            mb.push(p, vec2(k as f32 / segments as f32 * 2.0, c.y * 1.2), normal, color);
        }
    }
    let stride = n as u16;
    for k in 0..segments as u16 {
        for i in 0..stride - 1 {
            let a = first + k * stride + i;
            let b = first + (k + 1) * stride + i;
            mb.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
}

/// Points along a smooth curve through `knots` (Catmull-Rom), `steps` to
/// each span: (height, offset, radius) of a leg's rings.
fn smooth_rings(knots: &[(f32, f32, f32)], steps: usize) -> Vec<(f32, f32, f32)> {
    let at = |i: isize| knots[i.clamp(0, knots.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..knots.len() - 1 {
        let (p0, p1, p2, p3) =
            (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            out.push((
                f(p0.0, p1.0, p2.0, p3.0),
                f(p0.1, p1.1, p2.1, p3.1),
                f(p0.2, p1.2, p2.2, p3.2),
            ));
        }
    }
    out.push(knots[knots.len() - 1]);
    out
}

/// A sphere.
fn ball(mb: &mut MeshBuilder, center: Vec3, r: f32, segments: u32, color: Color) {
    let rings = 8;
    let profile: Vec<(f32, f32)> = (0..=rings)
        .map(|k| {
            let a = k as f32 / rings as f32 * std::f32::consts::PI;
            (r - r * a.cos(), r * a.sin())
        })
        .collect();
    mb.lathe(center - Vec3::Y * r, &profile, segments, color);
}

/// The legs of the newer tables: `l` and `w` the table's size, `leg_h` the
/// height of the apron's underside, `tex` the body's texture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn legs(
    kit: &mut Kit,
    st: &Style,
    quality: Quality,
    l: f32,
    w: f32,
    leg_h: f32,
    tex: usize,
) {
    // The body's own material, its metal, what is painted, what glows.
    let mut body = MeshBuilder::default();
    let mut metal = MeshBuilder::default();
    let mut paint = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let low = quality == Quality::Low;
    let segs = match quality {
        Quality::Ultra => 36,
        Quality::Low => 12,
        _ => 22,
    };
    let corners = [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    match st.legs {
        Legs::Trestle => {
            // Two trestles like a temple gate: a pair of posts on a
            // runner, a beam passed through them, a top beam whose ends
            // reach past the posts, capped in vermilion.
            let (ex, pz) = (l / 2.0 - 0.3, w / 2.0 - 0.1);
            for sx in [1.0f32, -1.0] {
                let x = sx * ex;
                body.cuboid(vec3(x, 0.03, 0.0), vec3(0.15, 0.06, 2.0 * pz + 0.3), 0.0, WHITE, 1.2);
                for sz in [1.0f32, -1.0] {
                    tapered_post(
                        &mut body,
                        vec3(x, 0.06, sz * pz),
                        leg_h - 0.15,
                        0.1,
                        0.085,
                        WHITE,
                    );
                    // Wedges holding the tie beam, and the runner's caps.
                    if !low {
                        paint.cuboid(
                            vec3(x, leg_h * 0.52, sz * (pz + 0.075)),
                            vec3(0.03, 0.09, 0.022),
                            0.0,
                            st.trim,
                            1.0,
                        );
                    }
                    paint.cuboid(
                        vec3(x, 0.03, sz * (pz + 0.156)),
                        vec3(0.156, 0.066, 0.02),
                        0.0,
                        st.trim,
                        1.0,
                    );
                    paint.cuboid(
                        vec3(x, leg_h - 0.045, sz * (pz + 0.2)),
                        vec3(0.132, 0.1, 0.03),
                        0.0,
                        st.trim,
                        1.0,
                    );
                }
                body.cuboid(
                    vec3(x, leg_h * 0.52, 0.0),
                    vec3(0.05, 0.075, 2.0 * pz + 0.22),
                    0.0,
                    WHITE,
                    1.2,
                );
                body.cuboid(
                    vec3(x, leg_h - 0.045, 0.0),
                    vec3(0.125, 0.09, 2.0 * pz + 0.4),
                    0.0,
                    WHITE,
                    1.2,
                );
            }
            // A stretcher along the table, resting on the runners.
            body.cuboid(vec3(0.0, 0.1, 0.0), vec3(2.0 * ex + 0.24, 0.08, 0.07), 0.0, WHITE, 1.2);
            if !low {
                for sx in [1.0f32, -1.0] {
                    metal.cuboid(
                        vec3(sx * (ex + 0.12), 0.1, 0.0),
                        vec3(0.012, 0.09, 0.08),
                        0.0,
                        st.sights,
                        1.0,
                    );
                }
            }
        }
        Legs::Pylon => {
            // Two pylons across the table, their walls leaning in, under
            // a flaring cornice with a band of gold; a panel of lapis on
            // each outer face; a low plinth joining them.
            let ex = l / 2.0 - 0.36;
            let (h, cornice) = (leg_h - 0.07, 0.07);
            let (base, top) = ((0.2, w * 0.4), (0.13, w * 0.34));
            let lapis = Color::new(0.09, 0.19, 0.55, 1.0);
            for sx in [1.0f32, -1.0] {
                let at = vec3(sx * ex, 0.0, 0.0);
                battered(&mut body, at, h, base, top, WHITE, 1.2);
                battered(
                    &mut body,
                    at + Vec3::Y * h,
                    cornice,
                    (top.0 + 0.004, top.1 + 0.004),
                    (top.0 + 0.05, top.1 + 0.035),
                    WHITE,
                    1.2,
                );
                battered(
                    &mut metal,
                    at + Vec3::Y * (h - 0.035),
                    0.035,
                    (top.0 + 0.008, top.1 + 0.008),
                    (top.0 + 0.008, top.1 + 0.008),
                    st.trim,
                    1.0,
                );
                // The outer face leans: the panel lies on it.
                let face = |t: f32, z: f32, lift: f32| {
                    let x = base.0 + (top.0 - base.0) * t + lift;
                    at + vec3(sx * x, h * t, z)
                };
                let (pw, t0, t1) = (w * 0.2, 0.14, 0.78);
                let panel =
                    |mb: &mut MeshBuilder, half: f32, a: f32, b: f32, lift: f32, c: Color| {
                        let p = [
                            face(a, -half, lift),
                            face(a, half, lift),
                            face(b, half, lift),
                            face(b, -half, lift),
                        ];
                        let p = if sx > 0.0 { [p[1], p[0], p[3], p[2]] } else { p };
                        mb.quad(p, [Vec2::ZERO; 4], c);
                    };
                panel(&mut metal, pw + 0.012, t0 - 0.02, t1 + 0.02, 0.002, st.trim);
                panel(&mut paint, pw, t0, t1, 0.004, lapis);
                if !low {
                    // Three gold bars across the lapis.
                    for k in 1..=3 {
                        let t = t0 + (t1 - t0) * k as f32 / 4.0;
                        panel(&mut metal, pw * 0.7, t - 0.012, t + 0.012, 0.006, st.trim);
                    }
                }
            }
            body.cuboid(
                vec3(0.0, 0.045, 0.0),
                vec3(2.0 * ex, 0.09, w * 0.46),
                0.0,
                Color::new(0.62, 0.62, 0.62, 1.0),
                1.2,
            );
        }
        Legs::Trunk => {
            // Four trunks: the roots spreading at the floor, the bole a
            // little out of round and leaning its own way, a stub where a
            // branch was, a sprig of leaves on it.
            for (k, (sx, sz)) in corners.into_iter().enumerate() {
                let at = vec3(sx * (l / 2.0 - 0.1), 0.0, sz * (w / 2.0 - 0.1));
                let lean = vec3(-sx * 0.035, 0.0, -sz * 0.03);
                let knots = [
                    (0.0, 0.0, 0.19),
                    (0.03, 0.0, 0.16),
                    (0.1, 0.1, 0.115),
                    (leg_h * 0.45, 0.6, 0.092),
                    (leg_h * 0.8, 0.9, 0.094),
                    (leg_h, 1.0, 0.11),
                ];
                let rings: Vec<(Vec3, f32)> = smooth_rings(&knots, if low { 1 } else { 3 })
                    .into_iter()
                    .map(|(y, t, r)| (at + lean * (1.0 - t) + Vec3::Y * y, r))
                    .collect();
                let first = body.vertices.len();
                swept(&mut body, &rings, segs.max(16), WHITE);
                // Out of round: buttresses at the roots, a waver up the bole.
                for v in &mut body.vertices[first..] {
                    let p = v.position - at;
                    let a = p.z.atan2(p.x);
                    let roots = (1.0 - p.y / 0.22).clamp(0.0, 1.0);
                    let k = 1.0
                        + 0.24 * roots * (a * 5.0 + k as f32).sin().max(0.0)
                        + 0.05 * (a * 3.0 + p.y * 7.0 + k as f32 * 2.0).sin();
                    v.position = at + vec3(p.x * k, p.y, p.z * k);
                }
                if !low {
                    let from = at + vec3(-sx * 0.05, leg_h * 0.58, sz * 0.06);
                    let to = from + vec3(-sx * 0.05, 0.07, sz * 0.12);
                    tube(&mut body, from, to, 0.026, 8, WHITE);
                    crate::room::disc_facing(
                        &mut paint,
                        to,
                        (to - from).normalize(),
                        0.026,
                        8,
                        rgb(196, 160, 110),
                    );
                    for (j, d) in [(0.0f32, 1.0f32), (2.2, 0.8), (4.1, 0.9)].into_iter().enumerate()
                    {
                        let dir = vec3(d.0.cos() * 0.6, 0.55, d.0.sin() * 0.6).normalize();
                        let side = dir.cross(Vec3::Y).normalize_or_zero() * 0.022;
                        let (a, b) = (to, to + dir * 0.09 * d.1);
                        let c = if j == 1 { st.trim } else { Color::new(0.3, 0.46, 0.18, 1.0) };
                        for flip in [1.0f32, -1.0] {
                            paint.quad(
                                [a, a.lerp(b, 0.5) + side * flip, b, a.lerp(b, 0.5) - side * flip],
                                [Vec2::ZERO; 4],
                                c,
                            );
                        }
                    }
                }
            }
        }
        Legs::Pedestal => {
            // One pedestal under the middle, oval in plan: a foot on the
            // floor, a waist, a wide collar under the table; a ring of
            // light at the waist and another under the collar.
            let (sx, sz) = (l * 0.33, w * 0.36);
            let profile = [
                (0.0, 0.0),
                (0.0, 1.0),
                (0.025, 1.0),
                (0.05, 0.9),
                (0.12, 0.66),
                (leg_h * 0.42, 0.5),
                (leg_h * 0.52, 0.5),
                (leg_h - 0.16, 0.66),
                (leg_h - 0.05, 0.9),
                (leg_h, 0.94),
            ];
            let oval = |mb: &mut MeshBuilder, from: usize| {
                for v in &mut mb.vertices[from..] {
                    v.position = vec3(v.position.x * sx, v.position.y, v.position.z * sz);
                    let n = vec3(v.normal.x / sx, v.normal.y, v.normal.z / sz).normalize_or_zero();
                    v.normal = n.extend(0.0);
                    // Twelve hull panels round it.
                    v.uv = vec2(v.uv.x * 3.0, v.uv.y * 1.6);
                }
            };
            body.lathe(Vec3::ZERO, &profile, segs.max(24) * 2, WHITE);
            oval(&mut body, 0);
            let from = glow.vertices.len();
            let waist = leg_h * 0.47;
            glow.lathe(
                Vec3::Y * (waist - 0.012),
                &[(0.0, 0.506), (0.024, 0.506)],
                segs.max(24) * 2,
                st.glow,
            );
            glow.lathe(
                Vec3::Y * (leg_h - 0.045),
                &[(0.0, 0.915), (0.012, 0.922)],
                segs.max(24) * 2,
                st.glow,
            );
            oval(&mut glow, from);
            let from = metal.vertices.len();
            metal.lathe(
                Vec3::ZERO,
                &[(0.0, 1.0), (0.0, 1.03), (0.02, 1.03), (0.028, 1.0)],
                segs.max(24) * 2,
                st.cast,
            );
            oval(&mut metal, from);
        }
        Legs::Cluster => {
            // Clustered columns: an eight-sided core with four slim
            // shafts round it, on a stepped base, under a spreading
            // capital; a ring of brass binding them halfway up.
            for (sx, sz) in corners {
                let at = vec3(sx * (l / 2.0 - 0.07), 0.0, sz * (w / 2.0 - 0.07));
                body.cuboid(at + Vec3::Y * 0.03, vec3(0.24, 0.06, 0.24), 0.0, WHITE, 1.2);
                body.lathe(
                    at + Vec3::Y * 0.06,
                    &[(0.0, 0.115), (0.03, 0.11), (0.05, 0.085)],
                    8,
                    WHITE,
                );
                let (y0, y1) = (0.11, leg_h - 0.13);
                body.lathe(at + Vec3::Y * y0, &[(0.0, 0.056), (y1 - y0, 0.056)], 8, WHITE);
                for (dx, dz) in corners {
                    let c = at + vec3(dx * 0.058, y0, dz * 0.058);
                    body.lathe(
                        c,
                        &[(0.0, 0.034), (0.02, 0.027), (y1 - y0 - 0.02, 0.027), (y1 - y0, 0.034)],
                        if low { 6 } else { 10 },
                        WHITE,
                    );
                }
                body.lathe(
                    at + Vec3::Y * y1,
                    &[(0.0, 0.085), (0.04, 0.095), (0.075, 0.125), (0.1, 0.135)],
                    8,
                    WHITE,
                );
                body.cuboid(
                    at + Vec3::Y * (leg_h - 0.015),
                    vec3(0.27, 0.03, 0.27),
                    0.0,
                    WHITE,
                    1.2,
                );
                for y in [(y0 + y1) / 2.0] {
                    metal.lathe(
                        at + Vec3::Y * (y - 0.011),
                        &[(0.0, 0.088), (0.011, 0.092), (0.022, 0.088)],
                        segs,
                        st.trim,
                    );
                }
            }
        }
        Legs::Cabriole => {
            // Cabriole legs: a block under the apron, the knee swelling
            // outwards, the ankle drawn in, on a golden ball.
            for (sx, sz) in corners {
                let at = vec3(sx * (l / 2.0 - 0.07), 0.0, sz * (w / 2.0 - 0.07));
                let out = vec3(sx, 0.0, sz).normalize();
                let block = 0.15;
                body.cuboid(
                    at + Vec3::Y * (leg_h - block / 2.0),
                    vec3(0.17, block, 0.17),
                    0.0,
                    WHITE,
                    1.2,
                );
                let h = leg_h - block;
                let knots = [
                    (0.085, 0.03, 0.036),
                    (0.13, 0.0, 0.033),
                    (h * 0.36, -0.012, 0.042),
                    (h * 0.62, 0.028, 0.062),
                    (h - 0.1, 0.066, 0.086),
                    (h - 0.035, 0.05, 0.09),
                    (h, 0.0, 0.078),
                ];
                let rings: Vec<(Vec3, f32)> = smooth_rings(&knots, if low { 2 } else { 4 })
                    .into_iter()
                    .map(|(y, d, r)| (at + out * d + Vec3::Y * y, r))
                    .collect();
                swept(&mut body, &rings, segs, WHITE);
                ball(&mut metal, at + out * 0.035 + Vec3::Y * 0.05, 0.05, segs, st.trim);
                metal.lathe(
                    at + out * 0.03 + Vec3::Y * 0.08,
                    &[(0.0, 0.04), (0.012, 0.044), (0.024, 0.038)],
                    segs,
                    st.trim,
                );
                if st.leg_rings {
                    metal.cuboid(
                        at + Vec3::Y * (leg_h - block + 0.008),
                        vec3(0.178, 0.016, 0.178),
                        0.0,
                        st.trim,
                        1.0,
                    );
                }
            }
        }
        Legs::Barrel => {
            // Four barrels: staves of their own tones, bulging in the
            // middle, bound by iron hoops; a board on each head carries
            // the table. A plank ties each pair near the floor.
            let h = leg_h - 0.05;
            let radius = |y: f32| 0.15 + 0.045 * (1.0 - (2.0 * y / h - 1.0).powi(2));
            let staves = if low { 10 } else { 18 };
            let rows = if low { 3 } else { 6 };
            let (x, z) = (l / 2.0 - 0.25, w / 2.0 - 0.2);
            for (k, (sx, sz)) in corners.into_iter().enumerate() {
                let at = vec3(sx * x, 0.0, sz * z);
                for s in 0..staves {
                    let tone = 0.82 + 0.18 * hash(s, k as i32, 71);
                    let c = Color::new(tone, tone, tone, 1.0);
                    let (a0, a1) = (
                        (s as f32 + 0.04) / staves as f32 * std::f32::consts::TAU,
                        (s as f32 + 0.96) / staves as f32 * std::f32::consts::TAU,
                    );
                    for j in 0..rows {
                        let (y0, y1) =
                            (h * j as f32 / rows as f32, h * (j + 1) as f32 / rows as f32);
                        let p =
                            |a: f32, y: f32| at + vec3(a.cos() * radius(y), y, a.sin() * radius(y));
                        let nrm = |a: f32, y: f32| {
                            let slope = -0.18 * (2.0 * y / h - 1.0);
                            vec3(a.cos(), -slope, a.sin()).normalize()
                        };
                        let uv = |a: f32, y: f32| vec2(y * 1.4, a * 0.3 + s as f32 * 0.37);
                        let i = [
                            body.push(p(a1, y0), uv(a1, y0), nrm(a1, y0), c),
                            body.push(p(a0, y0), uv(a0, y0), nrm(a0, y0), c),
                            body.push(p(a0, y1), uv(a0, y1), nrm(a0, y1), c),
                            body.push(p(a1, y1), uv(a1, y1), nrm(a1, y1), c),
                        ];
                        body.indices.extend_from_slice(&[i[0], i[1], i[2], i[0], i[2], i[3]]);
                    }
                }
                // The dark between the staves, and the head.
                paint.lathe(
                    at,
                    &[(0.004, 0.146), (h * 0.5, 0.191), (h - 0.004, 0.146)],
                    segs,
                    rgb(20, 14, 10),
                );
                body.disc(at + Vec3::Y * (h - 0.012), 0.15, segs, Color::new(0.8, 0.8, 0.8, 1.0));
                body.cuboid(at + Vec3::Y * (h + 0.025), vec3(0.27, 0.05, 0.27), 0.0, WHITE, 1.2);
                for y in [0.03, h * 0.28, h * 0.72, h - 0.055] {
                    metal.lathe(
                        at + Vec3::Y * y,
                        &[(0.0, radius(y) + 0.004), (0.028, radius(y + 0.028) + 0.004)],
                        segs,
                        st.trim,
                    );
                }
            }
            if !low {
                for sx in [1.0f32, -1.0] {
                    body.cuboid(
                        vec3(sx * x, 0.2, 0.0),
                        vec3(0.04, 0.11, 2.0 * z - 0.3),
                        0.0,
                        WHITE,
                        1.2,
                    );
                }
            }
        }
        Legs::Blade => {
            // Four blades raked towards the middle: wide under the rail,
            // a hand's width at the floor, their outer edge a line of
            // light; a tube of light joins each pair.
            let thick = 0.028;
            for (sx, sz) in corners {
                let (x, z) = (sx * (l / 2.0 - 0.12), sz * (w / 2.0 - 0.1));
                // Outer and inner edge, at the top and at the floor.
                let (to, ti) = (vec3(x, leg_h, z), vec3(x - sx * 0.4, leg_h, z));
                let (fo, fi) = (vec3(x - sx * 0.2, 0.012, z), vec3(x - sx * 0.3, 0.012, z));
                let half = Vec3::Z * thick / 2.0;
                let side = |mb: &mut MeshBuilder, s: f32| {
                    let p = [fi + half * s, fo + half * s, to + half * s, ti + half * s];
                    let p = if s * sx > 0.0 { p } else { [p[1], p[0], p[3], p[2]] };
                    mb.quad_world_uv(p, WHITE, 1.2);
                };
                side(&mut body, 1.0);
                side(&mut body, -1.0);
                let edge = |mb: &mut MeshBuilder, a: Vec3, b: Vec3, out: Vec3, c: Color| {
                    let p = [a - half, a + half, b + half, b - half];
                    let n = (p[1] - p[0]).cross(p[2] - p[0]);
                    let p = if n.dot(out) > 0.0 { p } else { [p[1], p[0], p[3], p[2]] };
                    mb.quad(p, [Vec2::ZERO; 4], c);
                };
                edge(&mut glow, fo, to, Vec3::X * sx, st.glow);
                edge(&mut body, fi, ti, -Vec3::X * sx, WHITE);
                metal.cuboid(
                    vec3(x - sx * 0.25, 0.006, z),
                    vec3(0.16, 0.012, 0.07),
                    0.0,
                    st.cast,
                    1.0,
                );
            }
            for sx in [1.0f32, -1.0] {
                let x = sx * (l / 2.0 - 0.12) - sx * 0.27;
                let y = leg_h * 0.45;
                tube(
                    &mut glow,
                    vec3(x, y, -(w / 2.0 - 0.1)),
                    vec3(x, y, w / 2.0 - 0.1),
                    0.011,
                    8,
                    Color::new(0.15, 0.95, 1.0, 1.0),
                );
            }
        }
        Legs::Plinth => {
            // One block under the middle, standing a finger off the floor
            // and a hand under the table on dark reveals, with a line of
            // light in the upper one.
            let (bx, bz) = (l * 0.62, w * 0.5);
            let (y0, y1) = (0.03, leg_h - 0.04);
            body.cuboid(vec3(0.0, (y0 + y1) / 2.0, 0.0), vec3(bx, y1 - y0, bz), 0.0, WHITE, 0.9);
            let dark = rgb(16, 16, 17);
            paint.cuboid(vec3(0.0, y0 / 2.0, 0.0), vec3(bx - 0.08, y0, bz - 0.08), 0.0, dark, 1.0);
            paint.cuboid(
                vec3(0.0, (y1 + leg_h) / 2.0, 0.0),
                vec3(bx - 0.1, leg_h - y1, bz - 0.1),
                0.0,
                dark,
                1.0,
            );
            glow.cuboid(
                vec3(0.0, y1 + 0.008, 0.0),
                vec3(bx - 0.096, 0.008, bz - 0.096),
                0.0,
                st.glow,
                1.0,
            );
        }
        _ => {}
    }
    kit.add(body, Some(tex), st.wood, Layer::Solid);
    let metal_surface = match st.legs {
        // Iron hoops, brushed steel feet: not polished.
        Legs::Barrel | Legs::Blade | Legs::Pedestal => IRON,
        _ => Surface::lit(2.0, 110.0, 0.15, 0.8),
    };
    kit.add(metal, None, metal_surface, Layer::Solid);
    kit.add(paint, None, Surface::lit(0.9, 80.0, 0.06, 0.6), Layer::Solid);
    kit.add(glow, None, Surface::UNLIT, Layer::Solid);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel for every table that has one, and a texture for every
    /// newer finish.
    #[test]
    fn panels_and_materials() {
        for s in TableStyle::ALL {
            let first = !matches!(
                s,
                TableStyle::Zen
                    | TableStyle::Pharaoh
                    | TableStyle::Forest
                    | TableStyle::Starship
                    | TableStyle::Gothic
                    | TableStyle::Jade
                    | TableStyle::Galleon
                    | TableStyle::Synthwave
                    | TableStyle::Midas
                    | TableStyle::Monolith
            );
            if first {
                continue;
            }
            let st = style(s);
            if st.apron == Apron::Panel {
                let p = skirt(s);
                assert_eq!(p.rgba.len(), p.width as usize * p.height as usize * 4, "{s:?}");
            }
        }
        let tones = ([0.8, 0.7, 0.5], [0.3, 0.2, 0.1], 5);
        for f in [
            Finish::Sandstone,
            Finish::Hull,
            Finish::Grid,
            Finish::Metal,
            Finish::Concrete,
            Finish::Bark,
        ] {
            let p = material(f, tones);
            assert_eq!(p.width, p.height);
        }
    }
}
