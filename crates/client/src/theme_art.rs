//! Small pictures of the themed tables and halls for the shop's cards (2D,
//! like the other cards' pictures): the table from the front, and a corner
//! of each hall with its light.

use macroquad::prelude::*;
use snook_legend_proto::shop::{HallStyle, TableStyle};

#[allow(unused_imports)]
use crate::paint::{draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_triangle};
use crate::ui::{rrect, rrect_gradient};

pub(crate) fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

pub(crate) fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub(crate) fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

/// A vertical gradient in `r` (no rounding), in bands.
pub(crate) fn gradient(r: Rect, top: Color, bottom: Color, bands: u32) {
    for k in 0..bands {
        let t = (k as f32 + 0.5) / bands as f32;
        let c = Color::new(
            top.r + (bottom.r - top.r) * t,
            top.g + (bottom.g - top.g) * t,
            top.b + (bottom.b - top.b) * t,
            1.0,
        );
        let y0 = r.y + r.h * k as f32 / bands as f32;
        draw_rectangle(r.x, y0, r.w, r.h / bands as f32 + 0.5, c);
    }
}

struct TableLook {
    rail: Color,
    apron: Color,
    legs: Color,
    metal: Color,
    /// The apron's depth (share of the picture's height).
    depth: f32,
}

fn table_look(s: TableStyle) -> TableLook {
    match s {
        TableStyle::Classic => TableLook {
            rail: rgb(92, 40, 22),
            apron: rgb(70, 32, 18),
            legs: rgb(60, 28, 16),
            metal: rgb(176, 136, 64),
            depth: 0.13,
        },
        TableStyle::Beach => TableLook {
            rail: rgb(178, 122, 70),
            apron: rgb(200, 162, 100),
            legs: rgb(150, 100, 56),
            metal: rgb(214, 218, 226),
            depth: 0.12,
        },
        TableStyle::Club => TableLook {
            rail: rgb(104, 34, 18),
            apron: rgb(84, 28, 16),
            legs: rgb(76, 26, 14),
            metal: rgb(70, 42, 24),
            depth: 0.17,
        },
        TableStyle::Modern => TableLook {
            rail: rgb(24, 24, 27),
            apron: rgb(18, 18, 20),
            legs: rgb(20, 20, 23),
            metal: rgb(172, 176, 182),
            depth: 0.08,
        },
        TableStyle::Royal => TableLook {
            rail: rgb(40, 28, 22),
            apron: rgb(32, 22, 17),
            legs: rgb(46, 32, 25),
            metal: rgb(224, 178, 80),
            depth: 0.13,
        },
        TableStyle::Industrial => TableLook {
            rail: rgb(122, 98, 74),
            apron: rgb(44, 44, 48),
            legs: rgb(30, 30, 33),
            metal: rgb(36, 36, 40),
            depth: 0.12,
        },
        TableStyle::Tournament => TableLook {
            rail: rgb(32, 32, 35),
            apron: rgb(26, 26, 29),
            legs: rgb(28, 28, 31),
            metal: rgb(196, 200, 206),
            depth: 0.16,
        },
        TableStyle::Heritage => TableLook {
            rail: rgb(112, 62, 28),
            apron: rgb(96, 52, 22),
            legs: rgb(90, 48, 20),
            metal: rgb(176, 136, 64),
            depth: 0.16,
        },
        TableStyle::Deco => TableLook {
            rail: rgb(234, 224, 202),
            apron: rgb(222, 210, 186),
            legs: rgb(228, 216, 192),
            metal: rgb(224, 178, 80),
            depth: 0.13,
        },
        TableStyle::Marble => TableLook {
            rail: rgb(236, 234, 230),
            apron: rgb(224, 222, 218),
            legs: rgb(230, 228, 224),
            metal: rgb(226, 180, 82),
            depth: 0.14,
        },
        TableStyle::Neon => TableLook {
            rail: rgb(14, 12, 18),
            apron: rgb(10, 9, 14),
            legs: rgb(12, 11, 16),
            metal: rgb(40, 240, 255),
            depth: 0.08,
        },
        TableStyle::Carbon => TableLook {
            rail: rgb(36, 36, 40),
            apron: rgb(28, 28, 32),
            legs: rgb(30, 30, 34),
            metal: rgb(220, 30, 24),
            depth: 0.09,
        },
        TableStyle::Copper => TableLook {
            rail: rgb(70, 40, 22),
            apron: rgb(50, 46, 46),
            legs: rgb(34, 32, 32),
            metal: rgb(204, 112, 60),
            depth: 0.12,
        },
        TableStyle::Ice => TableLook {
            rail: rgb(222, 238, 250),
            apron: rgb(196, 220, 240),
            legs: rgb(214, 232, 248),
            metal: rgb(214, 222, 232),
            depth: 0.1,
        },
        TableStyle::Volcano => TableLook {
            rail: rgb(24, 20, 20),
            apron: rgb(18, 15, 15),
            legs: rgb(20, 17, 17),
            metal: rgb(255, 120, 20),
            depth: 0.14,
        },
        TableStyle::Rustic => TableLook {
            rail: rgb(164, 122, 76),
            apron: rgb(150, 110, 68),
            legs: rgb(136, 98, 60),
            metal: rgb(44, 42, 40),
            depth: 0.15,
        },
        TableStyle::Champion => TableLook {
            rail: rgb(16, 14, 14),
            apron: rgb(12, 11, 11),
            legs: rgb(18, 16, 16),
            metal: rgb(236, 186, 80),
            depth: 0.14,
        },
        TableStyle::Zen => TableLook {
            rail: rgb(16, 14, 14),
            apron: rgb(18, 15, 15),
            legs: rgb(16, 14, 14),
            metal: rgb(166, 28, 20),
            depth: 0.11,
        },
        TableStyle::Pharaoh => TableLook {
            rail: rgb(206, 172, 116),
            apron: rgb(196, 160, 104),
            legs: rgb(190, 154, 100),
            metal: rgb(228, 180, 74),
            depth: 0.14,
        },
        TableStyle::Forest => TableLook {
            rail: rgb(132, 86, 46),
            apron: rgb(116, 74, 40),
            legs: rgb(86, 66, 46),
            metal: rgb(84, 66, 38),
            depth: 0.13,
        },
        TableStyle::Starship => TableLook {
            rail: rgb(230, 234, 242),
            apron: rgb(206, 212, 224),
            legs: rgb(214, 220, 232),
            metal: rgb(80, 216, 255),
            depth: 0.09,
        },
        TableStyle::Gothic => TableLook {
            rail: rgb(58, 36, 22),
            apron: rgb(40, 25, 16),
            legs: rgb(46, 29, 18),
            metal: rgb(40, 40, 44),
            depth: 0.17,
        },
        TableStyle::Jade => TableLook {
            rail: rgb(96, 176, 134),
            apron: rgb(70, 150, 110),
            legs: rgb(84, 164, 124),
            metal: rgb(228, 180, 74),
            depth: 0.13,
        },
        TableStyle::Galleon => TableLook {
            rail: rgb(116, 96, 74),
            apron: rgb(96, 78, 58),
            legs: rgb(110, 76, 44),
            metal: rgb(36, 34, 34),
            depth: 0.14,
        },
        TableStyle::Synthwave => TableLook {
            rail: rgb(16, 10, 28),
            apron: rgb(12, 8, 22),
            legs: rgb(14, 9, 26),
            metal: rgb(255, 60, 200),
            depth: 0.08,
        },
        TableStyle::Midas => TableLook {
            rail: rgb(240, 194, 86),
            apron: rgb(222, 172, 66),
            legs: rgb(232, 184, 76),
            metal: rgb(250, 210, 110),
            depth: 0.16,
        },
        TableStyle::Monolith => TableLook {
            rail: rgb(160, 158, 154),
            apron: rgb(140, 138, 134),
            legs: rgb(128, 126, 122),
            metal: rgb(30, 30, 32),
            depth: 0.11,
        },
    }
}

/// The colour of the light under a table's apron (the glowing ones).
fn under_light(style: TableStyle) -> Option<Color> {
    match style {
        TableStyle::Modern => Some(rgb(150, 210, 255)),
        TableStyle::Neon => Some(rgb(255, 60, 210)),
        TableStyle::Carbon => Some(rgb(255, 50, 30)),
        TableStyle::Ice => Some(rgb(140, 216, 255)),
        TableStyle::Volcano => Some(rgb(255, 120, 20)),
        TableStyle::Starship => Some(rgb(90, 224, 255)),
        TableStyle::Synthwave => Some(rgb(255, 60, 210)),
        TableStyle::Monolith => Some(rgb(255, 200, 116)),
        _ => None,
    }
}

/// The table, seen from the front and a little above, on a soft spotlight.
pub fn table(r: Rect, style: TableStyle) {
    rrect_gradient(r, 8.0, rgb(30, 22, 17), rgb(14, 10, 8));
    let lk = table_look(style);
    let c = r.x + r.w / 2.0;
    let tw = (r.w * 0.82).min(r.h * 2.2);
    let floor = r.y + r.h * 0.9;
    // A pool of light and the shadow on the floor.
    draw_ellipse(c, floor, tw * 0.6, r.h * 0.08, rgba(0, 0, 0, 0.45));
    let top0 = r.y + r.h * 0.12;
    let top1 = top0 + r.h * 0.36;
    let (w0, w1) = (tw * 0.74, tw);
    let rail = r.h * 0.045;
    // The rail (a frame) and the cloth.
    quad(
        vec2(c - w0 / 2.0, top0),
        vec2(c + w0 / 2.0, top0),
        vec2(c + w1 / 2.0, top1),
        vec2(c - w1 / 2.0, top1),
        lk.rail,
    );
    let inset = |k: f32| rail * k;
    quad(
        vec2(c - w0 / 2.0 + inset(1.0), top0 + inset(0.5)),
        vec2(c + w0 / 2.0 - inset(1.0), top0 + inset(0.5)),
        vec2(c + w1 / 2.0 - inset(1.3), top1 - inset(0.6)),
        vec2(c - w1 / 2.0 + inset(1.3), top1 - inset(0.6)),
        rgb(28, 112, 56),
    );
    // Castings at the corners and the middle pockets (or leathers).
    let plate = rail * 1.1;
    for (x, y) in
        [(c - w0 / 2.0, top0), (c + w0 / 2.0, top0), (c - w1 / 2.0, top1), (c + w1 / 2.0, top1)]
    {
        let k = if y > top0 { 1.0 } else { 0.8 };
        draw_circle(
            x + (c - x).signum() * plate * 0.45,
            y + (top0 + top1 - 2.0 * y).signum() * plate * 0.2,
            plate * 0.75 * k,
            lk.metal,
        );
    }
    for (y, k) in [(top0, 0.8f32), (top1, 1.0)] {
        draw_rectangle(
            c - plate * 0.8 * k,
            y - plate * 0.3,
            plate * 1.6 * k,
            plate * 0.6,
            lk.metal,
        );
    }
    for (x, y, k) in [
        (c - w0 / 2.0 + inset(1.0), top0 + inset(0.5), 0.38),
        (c + w0 / 2.0 - inset(1.0), top0 + inset(0.5), 0.38),
        (c, top0 + inset(0.45), 0.34),
        (c - w1 / 2.0 + inset(1.3), top1 - inset(0.6), 0.5),
        (c + w1 / 2.0 - inset(1.3), top1 - inset(0.6), 0.5),
        (c, top1 - inset(0.55), 0.46),
    ] {
        draw_circle(x, y, rail * k * 1.4, rgb(8, 6, 5));
    }
    // A few balls in a triangle.
    for (k, (dx, dy)) in
        [(0.0f32, 0.0f32), (-0.03, 0.03), (0.03, 0.03), (-0.06, 0.06), (0.0, 0.06), (0.06, 0.06)]
            .into_iter()
            .enumerate()
    {
        let colors = [
            rgb(240, 200, 20),
            rgb(30, 60, 200),
            rgb(220, 30, 30),
            rgb(20, 20, 22),
            rgb(120, 40, 170),
            rgb(240, 120, 20),
        ];
        draw_circle(
            c + tw * 0.16 + dx * tw * 0.7,
            top0 + (top1 - top0) * 0.38 + dy * r.h * 0.9,
            r.h * 0.022,
            colors[k],
        );
    }
    draw_circle(c - tw * 0.2, top0 + (top1 - top0) * 0.55, r.h * 0.024, rgb(245, 242, 230));
    // The apron.
    let depth = r.h * lk.depth;
    let apron = Rect::new(c - w1 / 2.0, top1, w1, depth);
    draw_rectangle(apron.x, apron.y, apron.w, apron.h, lk.apron);
    draw_rectangle(apron.x, apron.y, apron.w, (r.h * 0.025).max(1.5), lk.rail);
    match style {
        TableStyle::Beach => {
            // Bamboo canes.
            let n = (apron.w / 4.0).max(8.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                draw_line(x, apron.y + 2.0, x, apron.y + apron.h, 1.0, rgba(90, 60, 30, 0.6));
            }
            draw_line(
                apron.x,
                apron.y + apron.h * 0.5,
                apron.x + apron.w,
                apron.y + apron.h * 0.5,
                1.0,
                rgba(120, 84, 40, 0.5),
            );
        }
        TableStyle::Industrial => {
            // Rivets along the steel plate.
            let n = (apron.w / 7.0).max(6.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                for y in [apron.y + 3.0, apron.y + apron.h - 2.5] {
                    draw_circle(x, y, 0.9, rgb(120, 120, 126));
                }
            }
        }
        TableStyle::Tournament => {
            let y = apron.y + apron.h * 0.75;
            draw_line(apron.x, y, apron.x + apron.w, y, 1.5, lk.metal);
        }
        TableStyle::Club
        | TableStyle::Royal
        | TableStyle::Heritage
        | TableStyle::Deco
        | TableStyle::Marble
        | TableStyle::Jade
        | TableStyle::Midas
        | TableStyle::Champion => {
            let y = apron.y + apron.h * 0.55;
            let color =
                if style == TableStyle::Club { crate::ui::shade(lk.apron, 0.12) } else { lk.metal };
            draw_line(apron.x, y, apron.x + apron.w, y, 1.6, color);
            draw_rectangle(apron.x - 1.5, apron.y + apron.h - 2.0, apron.w + 3.0, 2.5, lk.rail);
            if style == TableStyle::Champion {
                // A gold star in the middle of the apron.
                let (cx, cy, s) = (c, apron.y + apron.h * 0.55, apron.h * 0.32);
                for k in 0..5 {
                    let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.0;
                    let tip = vec2(cx + a.cos() * s, cy + a.sin() * s);
                    let l = a + std::f32::consts::PI / 5.0 * 2.5;
                    draw_triangle(
                        vec2(cx, cy),
                        tip,
                        vec2(cx + l.cos() * s * 0.4, cy + l.sin() * s * 0.4),
                        lk.metal,
                    );
                    let r = a - std::f32::consts::PI / 5.0 * 2.5;
                    draw_triangle(
                        vec2(cx, cy),
                        tip,
                        vec2(cx + r.cos() * s * 0.4, cy + r.sin() * s * 0.4),
                        lk.metal,
                    );
                }
            }
        }
        TableStyle::Modern
        | TableStyle::Neon
        | TableStyle::Carbon
        | TableStyle::Ice
        | TableStyle::Starship
        | TableStyle::Synthwave
        | TableStyle::Monolith
        | TableStyle::Volcano => {
            draw_line(apron.x, apron.y + 1.0, apron.x + apron.w, apron.y + 1.0, 1.4, lk.metal);
            if style == TableStyle::Volcano {
                // Glowing cracks through the stone.
                for k in 0..7 {
                    let x = apron.x + apron.w * (k as f32 + 0.3) / 7.0;
                    let y0 = apron.y + 2.0;
                    let y1 = apron.y + apron.h - 2.0;
                    let mid = vec2(x + (k % 3) as f32 * 2.0 - 2.0, (y0 + y1) / 2.0);
                    draw_line(x, y0, mid.x, mid.y, 1.0, rgba(255, 130, 30, 0.8));
                    draw_line(mid.x, mid.y, x + 3.0, y1, 1.0, rgba(255, 90, 20, 0.7));
                }
            }
            // The light under the edge.
            let light = under_light(style).unwrap_or(WHITE);
            draw_rectangle(apron.x + 2.0, apron.y + apron.h - 1.5, apron.w - 4.0, 1.5, light);
            draw_ellipse(
                c,
                apron.y + apron.h + 3.0,
                apron.w * 0.48,
                4.0,
                Color::new(light.r, light.g, light.b, 0.2),
            );
        }
        TableStyle::Copper => {
            // Copper rivets along the plate.
            let n = (apron.w / 7.0).max(6.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                for y in [apron.y + 3.0, apron.y + apron.h - 2.5] {
                    draw_circle(x, y, 1.0, lk.metal);
                }
            }
        }
        TableStyle::Zen => {
            // Vermilion borders and a line of gold waves on the lacquer.
            for y in [apron.y + 1.5, apron.y + apron.h - 1.5] {
                draw_line(apron.x, y, apron.x + apron.w, y, 1.6, lk.metal);
            }
            let n = (apron.w / 9.0).max(6.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                crate::paint::draw_circle_lines(
                    x,
                    apron.y + apron.h * 0.72,
                    apron.h * 0.24,
                    1.0,
                    rgb(220, 170, 72),
                );
            }
        }
        TableStyle::Pharaoh => {
            // A band of lapis and gold blocks, a gold line under it.
            let n = (apron.w / 6.0).max(8.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * k as f32 / n as f32;
                let c = if k % 2 == 0 { rgb(24, 50, 142) } else { lk.metal };
                draw_rectangle(x, apron.y + 2.0, apron.w / n as f32 - 0.8, apron.h * 0.3, c);
            }
            let y = apron.y + apron.h * 0.5;
            draw_line(apron.x, y, apron.x + apron.w, y, 1.2, lk.metal);
        }
        TableStyle::Gothic => {
            // Pointed arches cut into the oak.
            let n = (apron.w / 9.0).max(6.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                let (hw, top, bottom) =
                    (apron.w / n as f32 * 0.32, apron.y + 2.5, apron.y + apron.h - 2.0);
                let spring = top + (bottom - top) * 0.45;
                draw_rectangle(x - hw, spring, 2.0 * hw, bottom - spring, rgb(16, 10, 7));
                draw_triangle(
                    vec2(x - hw, spring),
                    vec2(x + hw, spring),
                    vec2(x, top),
                    rgb(16, 10, 7),
                );
            }
        }
        TableStyle::Galleon => {
            // Planks, their nails, a rope along the top.
            draw_line(
                apron.x,
                apron.y + 2.0,
                apron.x + apron.w,
                apron.y + 2.0,
                2.0,
                rgb(170, 138, 86),
            );
            for k in 1..3 {
                let y = apron.y + 2.0 + (apron.h - 2.0) * k as f32 / 3.0;
                draw_line(apron.x, y, apron.x + apron.w, y, 1.0, rgba(20, 14, 10, 0.7));
            }
            let n = (apron.w / 12.0).max(5.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * (k as f32 + 0.5) / n as f32;
                draw_circle(x, apron.y + apron.h * 0.55, 0.9, lk.metal);
            }
        }
        TableStyle::Classic | TableStyle::Rustic | TableStyle::Forest => {
            draw_rectangle(apron.x - 1.0, apron.y + apron.h - 2.5, apron.w + 2.0, 2.5, lk.rail);
            if style == TableStyle::Rustic {
                // Rough planks.
                for k in 1..4 {
                    let y = apron.y + apron.h * k as f32 / 4.0;
                    draw_line(apron.x, y, apron.x + apron.w, y, 1.0, rgba(60, 40, 20, 0.5));
                }
            }
        }
    }
    // The rail's own material: marble veins, carbon weave, frost.
    match style {
        TableStyle::Marble => {
            for k in 0..5 {
                let x = c - w1 / 2.0 + w1 * (k as f32 + 0.2) / 5.0;
                draw_line(
                    x,
                    top1 - rail * 0.2,
                    x + w1 * 0.08,
                    top1 + depth * 0.8,
                    1.0,
                    rgba(140, 146, 156, 0.6),
                );
            }
        }
        TableStyle::Carbon => {
            let n = (apron.w / 3.0) as i32;
            for k in 0..n {
                let x = apron.x + apron.w * k as f32 / n as f32;
                let y = apron.y + if k % 2 == 0 { 2.0 } else { apron.h * 0.5 };
                draw_rectangle(
                    x,
                    y,
                    apron.w / n as f32 * 0.6,
                    apron.h * 0.3,
                    rgba(70, 70, 78, 0.6),
                );
            }
        }
        _ => {}
    }
    // The legs.
    let leg_top = apron.y + apron.h;
    let leg_h = floor - leg_top;
    match style {
        TableStyle::Industrial | TableStyle::Copper => {
            let x0 = c - w1 / 2.0 + w1 * 0.07;
            let x1 = c + w1 / 2.0 - w1 * 0.07;
            for x in [x0, x1] {
                draw_rectangle(x - 2.0, leg_top, 4.0, leg_h, lk.legs);
            }
            // The X brace.
            draw_line(x0, leg_top + 2.0, x1, floor - 4.0, 1.5, lk.legs);
            draw_line(x0, floor - 4.0, x1, leg_top + 2.0, 1.5, lk.legs);
        }
        TableStyle::Tournament | TableStyle::Volcano => {
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * 0.07;
                draw_rectangle(x - lw / 2.0, leg_top, lw, leg_h - 3.0, lk.legs);
                draw_rectangle(x - lw / 2.0, floor - leg_h * 0.3, lw, 1.6, lk.metal);
                draw_rectangle(x - lw * 0.35, floor - 3.0, lw * 0.7, 3.0, lk.metal);
            }
        }
        TableStyle::Deco | TableStyle::Marble | TableStyle::Ice => {
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * 0.05;
                draw_rectangle(x - lw / 2.0, leg_top + 3.0, lw, leg_h - 6.0, lk.legs);
                for k in -1..=1 {
                    let fx = x + k as f32 * lw * 0.25;
                    draw_line(fx, leg_top + 4.0, fx, floor - 4.0, 1.0, rgba(150, 130, 100, 0.5));
                }
                draw_rectangle(x - lw * 0.7, leg_top, lw * 1.4, 3.0, lk.metal);
                draw_rectangle(x - lw * 0.75, floor - 3.0, lw * 1.5, 3.0, lk.metal);
            }
        }
        TableStyle::Modern | TableStyle::Neon | TableStyle::Carbon => {
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * w1 * 0.3;
                let lw = w1 * 0.06;
                draw_rectangle(x - lw / 2.0, leg_top, lw, leg_h, lk.legs);
                draw_line(x - lw / 2.0, leg_top, x - lw / 2.0, floor, 1.0, lk.metal);
                draw_rectangle(x - lw * 0.9, floor - 2.5, lw * 1.8, 2.5, lk.metal);
            }
        }
        TableStyle::Beach | TableStyle::Rustic => {
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.06);
                let (a, b) = (w1 * 0.035, w1 * 0.026);
                quad(
                    vec2(x - a, leg_top),
                    vec2(x + a, leg_top),
                    vec2(x + b, floor - 3.0),
                    vec2(x - b, floor - 3.0),
                    lk.legs,
                );
                draw_rectangle(x - b - 1.0, floor - 3.0, 2.0 * b + 2.0, 3.0, lk.metal);
            }
            let y = floor - leg_h * 0.2;
            draw_line(
                c - w1 / 2.0 + w1 * 0.06,
                y,
                c + w1 / 2.0 - w1 * 0.06,
                y,
                2.0,
                rgb(200, 164, 104),
            );
        }
        TableStyle::Zen => {
            // Two posts under a beam whose ends reach past them.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.12);
                let lw = w1 * 0.035;
                draw_rectangle(x - lw / 2.0, leg_top, lw, leg_h, lk.legs);
                draw_rectangle(x - lw * 1.6, floor - 2.5, lw * 3.2, 2.5, lk.legs);
                draw_rectangle(x - lw * 2.0, floor - 2.5, 2.0, 2.5, lk.metal);
                draw_rectangle(x + lw * 2.0 - 2.0, floor - 2.5, 2.0, 2.5, lk.metal);
            }
            let y = leg_top + leg_h * 0.45;
            draw_line(c - w1 * 0.4, y, c + w1 * 0.4, y, 2.0, lk.legs);
        }
        TableStyle::Pharaoh => {
            // Two pylons leaning in, a panel of lapis on each.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.13);
                let (a, b) = (w1 * 0.085, w1 * 0.12);
                quad(
                    vec2(x - a, leg_top),
                    vec2(x + a, leg_top),
                    vec2(x + b, floor),
                    vec2(x - b, floor),
                    lk.legs,
                );
                draw_rectangle(x - a, leg_top, 2.0 * a, 2.0, lk.metal);
                draw_rectangle(
                    x - a * 0.4,
                    leg_top + leg_h * 0.25,
                    a * 0.8,
                    leg_h * 0.55,
                    rgb(24, 50, 142),
                );
            }
        }
        TableStyle::Forest => {
            // Trunks spreading into roots at the floor.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * 0.03;
                quad(
                    vec2(x - lw, leg_top),
                    vec2(x + lw, leg_top),
                    vec2(x + lw * 2.2, floor),
                    vec2(x - lw * 2.2, floor),
                    lk.legs,
                );
                draw_line(
                    x - lw * 0.3,
                    leg_top + 2.0,
                    x - lw * 0.6,
                    floor - 2.0,
                    1.0,
                    rgba(0, 0, 0, 0.35),
                );
                draw_circle(x + sx * -lw * 1.4, leg_top + leg_h * 0.45, 2.2, rgb(70, 110, 44));
            }
        }
        TableStyle::Starship | TableStyle::Monolith => {
            // One body under the middle.
            let (a, b) = if style == TableStyle::Starship {
                (w1 * 0.2, w1 * 0.3)
            } else {
                (w1 * 0.3, w1 * 0.3)
            };
            let top = leg_top + if style == TableStyle::Monolith { 2.0 } else { 0.0 };
            quad(
                vec2(c - b, top),
                vec2(c + b, top),
                vec2(c + a, top + leg_h * 0.5),
                vec2(c - a, top + leg_h * 0.5),
                lk.legs,
            );
            quad(
                vec2(c - a, top + leg_h * 0.5),
                vec2(c + a, top + leg_h * 0.5),
                vec2(c + b, floor),
                vec2(c - b, floor),
                lk.legs,
            );
            if let Some(light) = under_light(style).filter(|_| style == TableStyle::Starship) {
                draw_rectangle(c - a, top + leg_h * 0.5 - 0.8, 2.0 * a, 1.6, light);
            }
        }
        TableStyle::Gothic => {
            // Clustered columns: slim shafts side by side.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * 0.05;
                for k in -1..=1 {
                    let fx = x + k as f32 * lw * 0.36;
                    draw_rectangle(fx - lw * 0.14, leg_top + 2.0, lw * 0.28, leg_h - 4.0, lk.legs);
                }
                draw_rectangle(x - lw * 0.7, leg_top, lw * 1.4, 2.5, lk.legs);
                draw_rectangle(x - lw * 0.7, floor - 2.5, lw * 1.4, 2.5, lk.legs);
                draw_rectangle(
                    x - lw * 0.55,
                    leg_top + leg_h * 0.5,
                    lw * 1.1,
                    1.2,
                    rgb(150, 116, 56),
                );
            }
        }
        TableStyle::Jade => {
            // Cabriole legs on golden balls.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * 0.05;
                draw_rectangle(x - lw / 2.0, leg_top, lw, leg_h * 0.2, lk.legs);
                draw_ellipse(
                    x + sx * lw * 0.25,
                    leg_top + leg_h * 0.34,
                    lw * 0.5,
                    leg_h * 0.2,
                    lk.legs,
                );
                draw_line(
                    x + sx * lw * 0.2,
                    leg_top + leg_h * 0.4,
                    x - sx * lw * 0.1,
                    floor - 4.0,
                    lw * 0.34,
                    lk.legs,
                );
                draw_circle(x, floor - 2.2, 2.2, lk.metal);
            }
        }
        TableStyle::Galleon => {
            // Barrels, hooped.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.13);
                let bw = w1 * 0.075;
                draw_rectangle(x - bw * 0.8, leg_top, bw * 1.6, leg_h, lk.legs);
                draw_ellipse(x, leg_top + leg_h * 0.5, bw, leg_h * 0.5, lk.legs);
                for t in [0.2f32, 0.8] {
                    let y = leg_top + leg_h * t;
                    draw_line(x - bw * 0.92, y, x + bw * 0.92, y, 1.4, lk.metal);
                }
            }
        }
        TableStyle::Synthwave => {
            // Raked blades, their outer edge lit.
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.04);
                let (top_in, foot_out, foot_in) =
                    (x - sx * w1 * 0.16, x - sx * w1 * 0.08, x - sx * w1 * 0.12);
                quad(
                    vec2(x, leg_top),
                    vec2(top_in, leg_top),
                    vec2(foot_in, floor),
                    vec2(foot_out, floor),
                    lk.legs,
                );
                draw_line(x, leg_top, foot_out, floor, 1.4, lk.metal);
            }
        }
        _ => {
            let carved = matches!(style, TableStyle::Club | TableStyle::Midas);
            for sx in [-1.0f32, 1.0] {
                let x = c + sx * (w1 / 2.0 - w1 * 0.07);
                let lw = w1 * if carved { 0.07 } else { 0.055 };
                // A block, a swelling turned body, a narrow neck, a foot.
                draw_rectangle(x - lw / 2.0, leg_top, lw, leg_h * 0.12, lk.legs);
                draw_ellipse(x, leg_top + leg_h * 0.38, lw * 0.62, leg_h * 0.24, lk.legs);
                draw_rectangle(
                    x - lw * 0.22,
                    leg_top + leg_h * 0.1,
                    lw * 0.44,
                    leg_h * 0.8,
                    lk.legs,
                );
                draw_ellipse(x, floor - leg_h * 0.1, lw * 0.5, leg_h * 0.1, lk.legs);
                if carved {
                    for k in -1..=1 {
                        let fx = x + k as f32 * lw * 0.22;
                        draw_line(
                            fx,
                            leg_top + leg_h * 0.22,
                            fx,
                            leg_top + leg_h * 0.52,
                            1.0,
                            rgba(0, 0, 0, 0.35),
                        );
                    }
                }
                if style == TableStyle::Heritage {
                    // The barley twist.
                    let mut y = leg_top + leg_h * 0.16;
                    while y < floor - leg_h * 0.12 {
                        draw_line(
                            x - lw * 0.22,
                            y,
                            x + lw * 0.22,
                            y + 3.0,
                            1.0,
                            rgba(0, 0, 0, 0.4),
                        );
                        y += 4.0;
                    }
                }
                if matches!(style, TableStyle::Royal | TableStyle::Champion) {
                    for y in [leg_top + leg_h * 0.12, floor - leg_h * 0.18] {
                        draw_rectangle(x - lw * 0.4, y, lw * 0.8, 1.6, lk.metal);
                    }
                }
            }
        }
    }
    // A soft shine on the rail.
    draw_line(
        c - w0 / 2.0 + 2.0,
        top0 + 1.0,
        c + w0 / 2.0 - 2.0,
        top0 + 1.0,
        1.0,
        rgba(255, 255, 255, 0.18),
    );
}

/// A tiny pool table in the middle of a hall picture.
fn little_table(c: Vec2, w: f32) {
    let h = w * 0.22;
    draw_ellipse(c.x, c.y + h * 1.9, w * 0.55, h * 0.35, rgba(0, 0, 0, 0.45));
    quad(
        vec2(c.x - w * 0.42, c.y),
        vec2(c.x + w * 0.42, c.y),
        vec2(c.x + w * 0.5, c.y + h * 0.7),
        vec2(c.x - w * 0.5, c.y + h * 0.7),
        rgb(60, 28, 16),
    );
    quad(
        vec2(c.x - w * 0.38, c.y + h * 0.1),
        vec2(c.x + w * 0.38, c.y + h * 0.1),
        vec2(c.x + w * 0.45, c.y + h * 0.58),
        vec2(c.x - w * 0.45, c.y + h * 0.58),
        rgb(30, 120, 60),
    );
    draw_rectangle(c.x - w * 0.5, c.y + h * 0.7, w, h * 0.35, rgb(46, 20, 12));
    for sx in [-1.0f32, 1.0] {
        draw_rectangle(
            c.x + sx * w * 0.42 - w * 0.03,
            c.y + h * 1.05,
            w * 0.06,
            h * 0.85,
            rgb(40, 18, 10),
        );
    }
}

/// Lamp shades over the table: `color`, with a warm glow under them.
pub(crate) fn shades(c: Vec2, w: f32, color: Color, top: f32) {
    for k in -1..=1 {
        let x = c.x + k as f32 * w * 0.22;
        draw_line(x, top, x, c.y, 1.0, rgba(20, 16, 12, 0.9));
        let s = w * 0.09;
        quad(
            vec2(x - s * 0.4, c.y - s * 0.6),
            vec2(x + s * 0.4, c.y - s * 0.6),
            vec2(x + s, c.y),
            vec2(x - s, c.y),
            color,
        );
        draw_ellipse(x, c.y + 1.0, s * 0.9, s * 0.25, rgb(255, 226, 170));
    }
}

/// A corner of the hall with a little table in front.
pub fn hall(r: Rect, style: HallStyle) {
    rrect(r, 8.0, rgb(12, 9, 7));
    let inner = Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0);
    let horizon = inner.y + inner.h * 0.62;
    let wall = Rect::new(inner.x, inner.y, inner.w, horizon - inner.y);
    let floor = Rect::new(inner.x, horizon, inner.w, inner.y + inner.h - horizon);
    let table_c = vec2(inner.x + inner.w / 2.0, horizon + floor.h * 0.12);
    let table_w = inner.w * 0.5;
    match style {
        HallStyle::Pool => {
            gradient(wall, rgb(22, 52, 38), rgb(14, 36, 26), 6);
            // Damask dots, the wainscot and a neon ring.
            for k in 0..8 {
                for j in 0..3 {
                    let x = wall.x + wall.w * (k as f32 + 0.5 + (j % 2) as f32 * 0.5) / 8.0;
                    let y = wall.y + wall.h * (0.15 + j as f32 * 0.18);
                    draw_circle(x, y, 2.2, rgba(60, 100, 70, 0.6));
                }
            }
            draw_rectangle(wall.x, wall.y + wall.h * 0.7, wall.w, wall.h * 0.3, rgb(64, 30, 18));
            draw_line(
                wall.x,
                wall.y + wall.h * 0.7,
                wall.x + wall.w,
                wall.y + wall.h * 0.7,
                1.5,
                rgb(110, 60, 36),
            );
            draw_circle(
                wall.x + wall.w * 0.82,
                wall.y + wall.h * 0.35,
                wall.h * 0.16,
                rgba(255, 80, 170, 0.18),
            );
            crate::paint::draw_circle_lines(
                wall.x + wall.w * 0.82,
                wall.y + wall.h * 0.35,
                wall.h * 0.12,
                1.6,
                rgb(255, 110, 190),
            );
            // Bottles on the back bar.
            for k in 0..6 {
                let x = wall.x + wall.w * (0.06 + k as f32 * 0.035);
                draw_rectangle(
                    x,
                    wall.y + wall.h * 0.5,
                    2.5,
                    wall.h * 0.16,
                    [rgb(40, 120, 50), rgb(160, 90, 30), rgb(130, 30, 30)][k % 3],
                );
            }
            gradient(floor, rgb(70, 40, 22), rgb(40, 22, 12), 5);
            draw_ellipse(
                table_c.x,
                table_c.y + floor.h * 0.35,
                table_w * 0.8,
                floor.h * 0.3,
                rgb(110, 26, 22),
            );
            shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(40, 130, 76), wall.y);
        }
        HallStyle::Beach => {
            // The sunset through a wide window, the sea, a palm.
            let win = Rect::new(wall.x, wall.y + wall.h * 0.12, wall.w, wall.h * 0.62);
            gradient(
                Rect::new(win.x, win.y, win.w, win.h * 0.7),
                rgb(70, 50, 110),
                rgb(255, 150, 70),
                10,
            );
            gradient(
                Rect::new(win.x, win.y + win.h * 0.7, win.w, win.h * 0.3),
                rgb(140, 80, 80),
                rgb(40, 36, 70),
                4,
            );
            draw_circle(
                win.x + win.w * 0.3,
                win.y + win.h * 0.66,
                win.h * 0.12,
                rgb(255, 222, 150),
            );
            draw_rectangle(
                win.x + win.w * 0.3 - 3.0,
                win.y + win.h * 0.72,
                6.0,
                win.h * 0.2,
                rgba(255, 190, 110, 0.6),
            );
            let palm = vec2(win.x + win.w * 0.78, win.y + win.h * 0.18);
            draw_line(palm.x + 6.0, win.y + win.h, palm.x, palm.y, 2.5, rgb(30, 20, 30));
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU + 0.3;
                let tip = palm + vec2(a.cos() * win.h * 0.32, a.sin().abs() * win.h * 0.12 + 2.0);
                draw_line(palm.x, palm.y, tip.x, tip.y, 2.0, rgb(30, 20, 30));
            }
            // Posts, the header and the plank wall below.
            draw_rectangle(wall.x, wall.y, wall.w, win.y - wall.y, rgb(150, 120, 90));
            for k in 0..5 {
                let x = win.x + win.w * k as f32 / 4.0;
                draw_rectangle(x - 2.5, win.y, 5.0, win.h, rgb(110, 76, 46));
            }
            draw_rectangle(
                wall.x,
                win.y + win.h,
                wall.w,
                wall.y + wall.h - win.y - win.h,
                rgb(190, 172, 140),
            );
            draw_line(wall.x, win.y + win.h, wall.x + wall.w, win.y + win.h, 2.5, rgb(120, 84, 52));
            // String lights.
            for k in 0..14 {
                let t = k as f32 / 13.0;
                let x = wall.x + wall.w * t;
                let y = wall.y + wall.h * 0.08 + (t * (1.0 - t)) * wall.h * 0.25;
                draw_circle(x, y, 1.6, rgb(255, 214, 140));
            }
            gradient(floor, rgb(170, 130, 90), rgb(110, 80, 52), 5);
            for k in 0..5 {
                let y = floor.y + floor.h * (k as f32 + 1.0) / 6.0;
                draw_line(floor.x, y, floor.x + floor.w, y, 1.0, rgba(60, 40, 24, 0.5));
            }
            shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(170, 130, 80), wall.y);
        }
        HallStyle::Club => {
            gradient(wall, rgb(52, 18, 16), rgb(38, 12, 12), 4);
            // Bookshelves on the right, a fireplace on the left.
            let shelf = Rect::new(
                wall.x + wall.w * 0.56,
                wall.y + wall.h * 0.06,
                wall.w * 0.44,
                wall.h * 0.94,
            );
            draw_rectangle(shelf.x, shelf.y, shelf.w, shelf.h, rgb(40, 18, 10));
            let colors = [
                rgb(110, 22, 22),
                rgb(24, 56, 36),
                rgb(30, 36, 80),
                rgb(120, 80, 36),
                rgb(70, 30, 18),
            ];
            for row in 0..4 {
                let y = shelf.y + 3.0 + row as f32 * shelf.h / 4.0;
                let mut x = shelf.x + 3.0;
                let mut k = row * 3;
                while x < shelf.x + shelf.w - 4.0 {
                    let bw = 2.0 + (k % 3) as f32;
                    let bh = shelf.h / 4.0 - 5.0 - (k % 4) as f32;
                    draw_rectangle(
                        x,
                        y + (shelf.h / 4.0 - 5.0 - bh),
                        bw,
                        bh,
                        colors[k % colors.len()],
                    );
                    x += bw + 0.6;
                    k += 1;
                }
                draw_rectangle(shelf.x, y + shelf.h / 4.0 - 4.0, shelf.w, 2.0, rgb(70, 34, 18));
            }
            draw_rectangle(
                wall.x,
                wall.y + wall.h * 0.66,
                wall.w * 0.56,
                wall.h * 0.34,
                rgb(58, 22, 12),
            );
            let fp = Rect::new(
                wall.x + wall.w * 0.12,
                wall.y + wall.h * 0.5,
                wall.w * 0.3,
                wall.h * 0.5,
            );
            draw_rectangle(fp.x, fp.y, fp.w, fp.h, rgb(190, 180, 164));
            let fire = Rect::new(fp.x + fp.w * 0.22, fp.y + fp.h * 0.35, fp.w * 0.56, fp.h * 0.65);
            draw_rectangle(fire.x, fire.y, fire.w, fire.h, rgb(14, 10, 8));
            draw_ellipse(
                fire.x + fire.w / 2.0,
                fire.y + fire.h * 0.8,
                fire.w * 0.36,
                fire.h * 0.3,
                rgb(255, 130, 40),
            );
            draw_ellipse(
                fire.x + fire.w / 2.0,
                fire.y + fire.h * 0.82,
                fire.w * 0.2,
                fire.h * 0.18,
                rgb(255, 210, 110),
            );
            // A painting in a gilt frame above the mantel.
            let p = Rect::new(fp.x + fp.w * 0.1, wall.y + wall.h * 0.14, fp.w * 0.8, wall.h * 0.26);
            draw_rectangle(p.x - 2.0, p.y - 2.0, p.w + 4.0, p.h + 4.0, rgb(196, 156, 72));
            gradient(p, rgb(120, 110, 80), rgb(40, 50, 30), 3);
            gradient(floor, rgb(50, 28, 16), rgb(26, 14, 8), 4);
            draw_ellipse(
                table_c.x,
                table_c.y + floor.h * 0.35,
                table_w * 0.85,
                floor.h * 0.32,
                rgb(110, 20, 20),
            );
            draw_ellipse(
                table_c.x,
                table_c.y + floor.h * 0.35,
                table_w * 0.5,
                floor.h * 0.18,
                rgb(26, 30, 70),
            );
            // The canopy lamp.
            let y = wall.y + wall.h * 0.3;
            draw_line(
                table_c.x - table_w * 0.3,
                wall.y,
                table_c.x - table_w * 0.3,
                y,
                1.0,
                rgb(160, 120, 60),
            );
            draw_line(
                table_c.x + table_w * 0.3,
                wall.y,
                table_c.x + table_w * 0.3,
                y,
                1.0,
                rgb(160, 120, 60),
            );
            draw_rectangle(table_c.x - table_w * 0.45, y, table_w * 0.9, 5.0, rgb(80, 30, 16));
            draw_rectangle(
                table_c.x - table_w * 0.43,
                y + 5.0,
                table_w * 0.86,
                2.0,
                rgb(255, 230, 180),
            );
        }
        HallStyle::Loft => {
            // Brick with a tall steel window over the city.
            draw_rectangle(wall.x, wall.y, wall.w, wall.h, rgb(110, 50, 32));
            let rows = 10;
            for row in 0..rows {
                let y = wall.y + wall.h * row as f32 / rows as f32;
                draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgba(190, 170, 150, 0.35));
                let shift = if row % 2 == 0 { 0.0 } else { 5.0 };
                let mut x = wall.x + shift;
                while x < wall.x + wall.w {
                    draw_line(x, y, x, y + wall.h / rows as f32, 1.0, rgba(190, 170, 150, 0.3));
                    x += 10.0;
                }
            }
            let win = Rect::new(
                wall.x + wall.w * 0.42,
                wall.y + wall.h * 0.1,
                wall.w * 0.5,
                wall.h * 0.8,
            );
            gradient(win, rgb(16, 22, 50), rgb(70, 62, 110), 6);
            for k in 0..9 {
                let bx = win.x + win.w * k as f32 / 9.0;
                let bh = win.h * (0.25 + ((k * 37) % 5) as f32 * 0.09);
                draw_rectangle(bx, win.y + win.h - bh, win.w / 9.0 - 1.0, bh, rgb(14, 16, 30));
                for j in 0..4 {
                    if (k + j) % 3 != 0 {
                        draw_rectangle(
                            bx + 2.0,
                            win.y + win.h - bh + 3.0 + j as f32 * 4.0,
                            1.5,
                            1.5,
                            rgb(255, 214, 140),
                        );
                    }
                }
            }
            for k in 0..=4 {
                let x = win.x + win.w * k as f32 / 4.0;
                draw_line(x, win.y, x, win.y + win.h, 1.6, rgb(24, 26, 28));
            }
            for k in 0..=5 {
                let y = win.y + win.h * k as f32 / 5.0;
                draw_line(win.x, y, win.x + win.w, y, 1.6, rgb(24, 26, 28));
            }
            // A neon ring on the brick.
            draw_circle(
                wall.x + wall.w * 0.18,
                wall.y + wall.h * 0.36,
                wall.h * 0.17,
                rgba(80, 230, 255, 0.16),
            );
            crate::paint::draw_circle_lines(
                wall.x + wall.w * 0.18,
                wall.y + wall.h * 0.36,
                wall.h * 0.12,
                1.6,
                rgb(90, 230, 255),
            );
            gradient(floor, rgb(90, 90, 94), rgb(54, 54, 58), 4);
            shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(26, 28, 30), wall.y);
        }
        HallStyle::Lodge => {
            // Log walls, a tall window on snowy peaks, a stone chimney.
            let logs = 9;
            for k in 0..logs {
                let y = wall.y + wall.h * k as f32 / logs as f32;
                let h = wall.h / logs as f32;
                draw_rectangle(wall.x, y, wall.w, h, rgb(120, 76, 42));
                draw_rectangle(wall.x, y + h * 0.15, wall.w, h * 0.35, rgb(150, 98, 56));
                draw_line(wall.x, y, wall.x + wall.w, y, 1.0, rgb(50, 30, 16));
            }
            let win = Rect::new(
                wall.x + wall.w * 0.5,
                wall.y + wall.h * 0.14,
                wall.w * 0.36,
                wall.h * 0.62,
            );
            gradient(win, rgb(20, 26, 60), rgb(200, 140, 150), 6);
            let peaks = [(0.0f32, 0.7f32), (0.3, 0.3), (0.55, 0.6), (0.8, 0.25), (1.0, 0.65)];
            for p in peaks.windows(2) {
                let (a, b) = (p[0], p[1]);
                quad(
                    vec2(win.x + win.w * a.0, win.y + win.h * a.1),
                    vec2(win.x + win.w * b.0, win.y + win.h * b.1),
                    vec2(win.x + win.w * b.0, win.y + win.h),
                    vec2(win.x + win.w * a.0, win.y + win.h),
                    rgb(220, 222, 236),
                );
            }
            for k in 0..8 {
                let x = win.x + win.w * (k as f32 + 0.5) / 8.0;
                draw_triangle(
                    vec2(x, win.y + win.h * 0.7),
                    vec2(x - 3.0, win.y + win.h),
                    vec2(x + 3.0, win.y + win.h),
                    rgb(16, 28, 24),
                );
            }
            for k in 0..=2 {
                let x = win.x + win.w * k as f32 / 2.0;
                draw_line(x, win.y, x, win.y + win.h, 2.0, rgb(90, 56, 30));
            }
            // The chimney and the fire.
            let ch = Rect::new(wall.x + wall.w * 0.08, wall.y, wall.w * 0.28, wall.h);
            draw_rectangle(ch.x, ch.y, ch.w, ch.h, rgb(120, 112, 104));
            for k in 0..14 {
                let x = ch.x + ch.w * ((k * 37 % 10) as f32 / 10.0);
                let y = ch.y + ch.h * ((k * 53 % 14) as f32 / 14.0);
                draw_circle(x, y, 3.0, rgba(70, 64, 58, 0.6));
            }
            let fire = Rect::new(ch.x + ch.w * 0.2, ch.y + ch.h * 0.6, ch.w * 0.6, ch.h * 0.4);
            draw_rectangle(fire.x, fire.y, fire.w, fire.h, rgb(16, 10, 8));
            draw_ellipse(
                fire.x + fire.w / 2.0,
                fire.y + fire.h * 0.8,
                fire.w * 0.38,
                fire.h * 0.32,
                rgb(255, 130, 40),
            );
            draw_ellipse(
                fire.x + fire.w / 2.0,
                fire.y + fire.h * 0.85,
                fire.w * 0.2,
                fire.h * 0.18,
                rgb(255, 214, 110),
            );
            gradient(floor, rgb(110, 70, 40), rgb(60, 36, 20), 4);
            draw_ellipse(
                table_c.x,
                table_c.y + floor.h * 0.35,
                table_w * 0.8,
                floor.h * 0.3,
                rgb(130, 30, 26),
            );
            shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(40, 34, 30), wall.y);
        }
        HallStyle::Arcade => {
            draw_rectangle(wall.x, wall.y, wall.w, wall.h, rgb(14, 12, 20));
            // Neon lines and cabinets with lit screens.
            draw_line(wall.x, wall.y + 4.0, wall.x + wall.w, wall.y + 4.0, 2.0, rgb(255, 60, 180));
            for k in 0..5 {
                let x = wall.x + wall.w * (0.08 + k as f32 * 0.18);
                let cab = Rect::new(x, wall.y + wall.h * 0.3, wall.w * 0.12, wall.h * 0.7);
                draw_rectangle(
                    cab.x,
                    cab.y,
                    cab.w,
                    cab.h,
                    [rgb(30, 30, 90), rgb(100, 20, 40)][k % 2],
                );
                draw_rectangle(
                    cab.x + 2.0,
                    cab.y + 2.0,
                    cab.w - 4.0,
                    cab.h * 0.08,
                    [rgb(255, 80, 190), rgb(80, 230, 255)][k % 2],
                );
                draw_rectangle(
                    cab.x + 3.0,
                    cab.y + cab.h * 0.16,
                    cab.w - 6.0,
                    cab.h * 0.28,
                    rgb(40, 60, 200),
                );
                draw_circle(cab.x + cab.w * 0.6, cab.y + cab.h * 0.3, 1.5, rgb(255, 230, 60));
            }
            crate::paint::draw_circle_lines(
                wall.x + wall.w * 0.85,
                wall.y + wall.h * 0.22,
                wall.h * 0.12,
                1.6,
                rgb(90, 230, 255),
            );
            // The black mirror floor with the neon in it.
            gradient(floor, rgb(20, 18, 28), rgb(6, 6, 10), 4);
            draw_line(
                floor.x,
                floor.y + 6.0,
                floor.x + floor.w,
                floor.y + 6.0,
                1.0,
                rgba(255, 60, 180, 0.35),
            );
            for k in 0..5 {
                let x = wall.x + wall.w * (0.08 + k as f32 * 0.18) + wall.w * 0.06;
                draw_rectangle(x - 3.0, floor.y + 2.0, 6.0, floor.h * 0.4, rgba(60, 80, 255, 0.18));
            }
            let y = wall.y + wall.h * 0.32;
            draw_rectangle(table_c.x - table_w * 0.42, y, table_w * 0.84, 4.0, rgb(16, 16, 18));
            draw_rectangle(
                table_c.x - table_w * 0.42,
                y + 4.0,
                table_w * 0.84,
                1.5,
                rgb(255, 240, 220),
            );
            draw_line(
                table_c.x - table_w * 0.43,
                y,
                table_c.x + table_w * 0.43,
                y,
                1.0,
                rgb(255, 60, 180),
            );
        }
        HallStyle::Deco => {
            gradient(wall, rgb(14, 60, 46), rgb(8, 40, 30), 4);
            // Gilt pilasters, a sunburst, walnut below.
            for k in 0..5 {
                let x = wall.x + wall.w * k as f32 / 4.0;
                draw_rectangle(x - 3.0, wall.y, 6.0, wall.h, rgb(70, 40, 22));
                draw_line(x, wall.y, x, wall.y + wall.h * 0.7, 1.0, rgb(214, 170, 76));
            }
            let c = vec2(wall.x + wall.w * 0.38, wall.y + wall.h * 0.3);
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                let r = if k % 2 == 0 { wall.h * 0.2 } else { wall.h * 0.15 };
                draw_line(c.x, c.y, c.x + a.cos() * r, c.y + a.sin() * r, 1.2, rgb(220, 176, 80));
            }
            draw_circle(c.x, c.y, wall.h * 0.08, rgb(150, 160, 170));
            draw_rectangle(wall.x, wall.y + wall.h * 0.7, wall.w, wall.h * 0.3, rgb(60, 32, 18));
            draw_line(
                wall.x,
                wall.y + wall.h * 0.7,
                wall.x + wall.w,
                wall.y + wall.h * 0.7,
                1.5,
                rgb(214, 170, 76),
            );
            // The black and white floor.
            draw_rectangle(floor.x, floor.y, floor.w, floor.h, rgb(232, 228, 220));
            let n = 10;
            for j in 0..4 {
                for i in 0..n {
                    if (i + j) % 2 == 0 {
                        let y0 = floor.y + floor.h * j as f32 / 4.0;
                        let y1 = floor.y + floor.h * (j + 1) as f32 / 4.0;
                        let spread = |y: f32| 0.7 + (y - floor.y) / floor.h * 0.3;
                        let x = |k: usize, y: f32| {
                            let t = k as f32 / n as f32 - 0.5;
                            table_c.x + t * floor.w * spread(y)
                        };
                        quad(
                            vec2(x(i, y0), y0),
                            vec2(x(i + 1, y0), y0),
                            vec2(x(i + 1, y1), y1),
                            vec2(x(i, y1), y1),
                            rgb(18, 18, 20),
                        );
                    }
                }
            }
            shades(vec2(table_c.x, wall.y + wall.h * 0.32), table_w, rgb(236, 226, 206), wall.y);
        }
        HallStyle::Penthouse => {
            // Glass on the city at night, slim mullions.
            gradient(wall, rgb(10, 14, 36), rgb(60, 56, 100), 6);
            for k in 0..14 {
                let bx = wall.x + wall.w * k as f32 / 14.0;
                let bh = wall.h * (0.25 + ((k * 37) % 6) as f32 * 0.08);
                draw_rectangle(bx, wall.y + wall.h - bh, wall.w / 14.0 - 1.0, bh, rgb(14, 16, 30));
                for j in 0..5 {
                    if (k + j) % 3 != 0 {
                        draw_rectangle(
                            bx + 2.0,
                            wall.y + wall.h - bh + 3.0 + j as f32 * 4.0,
                            1.5,
                            1.5,
                            rgb(255, 214, 140),
                        );
                    }
                }
            }
            for k in 0..=5 {
                let x = wall.x + wall.w * k as f32 / 5.0;
                draw_line(x, wall.y, x, wall.y + wall.h, 1.5, rgb(20, 20, 22));
            }
            // A pale marble floor with the city's lights in it.
            gradient(floor, rgb(200, 196, 190), rgb(150, 146, 140), 4);
            for k in 0..8 {
                let x = floor.x + floor.w * (k as f32 + 0.5) / 8.0;
                draw_line(
                    x,
                    floor.y + 2.0,
                    x,
                    floor.y + floor.h * 0.3,
                    1.0,
                    rgba(255, 214, 140, 0.25),
                );
            }
            let y = wall.y + wall.h * 0.32;
            draw_line(table_c.x, wall.y, table_c.x, y, 1.0, rgb(30, 30, 30));
            draw_rectangle(table_c.x - table_w * 0.45, y, table_w * 0.9, 3.0, rgb(22, 22, 24));
            draw_rectangle(
                table_c.x - table_w * 0.44,
                y + 3.0,
                table_w * 0.88,
                1.5,
                rgb(255, 246, 228),
            );
        }
        HallStyle::Arena => {
            // A dark arena: stands rising into the dark with the crowd's
            // faces, banners, the scoreboard, and the table alone in a
            // white spotlight on a blue stage.
            draw_rectangle(wall.x, wall.y, wall.w, wall.h, rgb(6, 7, 12));
            let rows = 6;
            for k in 0..rows {
                let y = wall.y + wall.h * (0.22 + k as f32 * 0.13);
                let shade = 14 + k as u8 * 5;
                draw_rectangle(wall.x, y, wall.w, wall.h * 0.1, rgb(shade, shade, shade + 8));
                let n = (wall.w / 6.0) as i32;
                for j in 0..n {
                    let x = wall.x + (j as f32 + 0.5 + (k % 2) as f32 * 0.5) * wall.w / n as f32;
                    let lit = 0.1 + 0.06 * k as f32;
                    draw_circle(x, y - 1.0, 1.4, rgba(220, 200, 180, lit));
                }
            }
            // Banners hanging from the roof.
            for (k, color) in
                [rgb(30, 80, 190), rgb(200, 160, 50), rgb(30, 80, 190), rgb(200, 160, 50)]
                    .into_iter()
                    .enumerate()
            {
                let x = wall.x + wall.w * (0.1 + k as f32 * 0.25);
                let bw = wall.w * 0.06;
                draw_rectangle(x, wall.y, bw, wall.h * 0.34, color);
                draw_triangle(
                    vec2(x, wall.y + wall.h * 0.34),
                    vec2(x + bw, wall.y + wall.h * 0.34),
                    vec2(x + bw / 2.0, wall.y + wall.h * 0.42),
                    color,
                );
                draw_circle(x + bw / 2.0, wall.y + wall.h * 0.2, bw * 0.28, rgb(16, 16, 20));
            }
            // The scoreboard.
            let sb = Rect::new(
                table_c.x - wall.w * 0.16,
                wall.y + wall.h * 0.05,
                wall.w * 0.32,
                wall.h * 0.16,
            );
            draw_rectangle(sb.x, sb.y, sb.w, sb.h, rgb(10, 12, 20));
            draw_rectangle(sb.x + 2.0, sb.y + 2.0, sb.w * 0.4, sb.h - 4.0, rgb(30, 90, 200));
            draw_rectangle(
                sb.x + sb.w * 0.6 - 2.0,
                sb.y + 2.0,
                sb.w * 0.4,
                sb.h - 4.0,
                rgb(190, 40, 50),
            );
            draw_rectangle(
                sb.x + sb.w * 0.44,
                sb.y + sb.h * 0.25,
                sb.w * 0.12,
                sb.h * 0.5,
                rgb(255, 214, 90),
            );
            // The floor: black, a blue stage, the spotlight's pool.
            gradient(floor, rgb(10, 10, 14), rgb(4, 4, 6), 4);
            draw_ellipse(
                table_c.x,
                floor.y + floor.h * 0.32,
                table_w * 0.8,
                floor.h * 0.3,
                rgb(16, 40, 96),
            );
            draw_ellipse(
                table_c.x,
                floor.y + floor.h * 0.32,
                table_w * 0.62,
                floor.h * 0.22,
                rgba(255, 255, 255, 0.1),
            );
            // LED boards round the stage.
            for sx in [-1.0f32, 1.0] {
                let x = table_c.x + sx * table_w * 0.95;
                draw_rectangle(
                    x - table_w * 0.18,
                    floor.y + 2.0,
                    table_w * 0.36,
                    4.0,
                    rgb(40, 160, 255),
                );
            }
            // The cone of light from above.
            let y = wall.y + wall.h * 0.3;
            draw_triangle(
                vec2(table_c.x - table_w * 0.08, wall.y),
                vec2(table_c.x + table_w * 0.08, wall.y),
                vec2(table_c.x + table_w * 0.6, horizon + floor.h * 0.2),
                rgba(255, 255, 255, 0.05),
            );
            draw_triangle(
                vec2(table_c.x - table_w * 0.08, wall.y),
                vec2(table_c.x + table_w * 0.6, horizon + floor.h * 0.2),
                vec2(table_c.x - table_w * 0.6, horizon + floor.h * 0.2),
                rgba(255, 255, 255, 0.05),
            );
            draw_rectangle(table_c.x - table_w * 0.45, y, table_w * 0.9, 4.0, rgb(14, 14, 16));
            draw_rectangle(
                table_c.x - table_w * 0.44,
                y + 4.0,
                table_w * 0.88,
                1.5,
                rgb(255, 255, 255),
            );
        }
        HallStyle::Cellar => crate::hall_cellar::picture(wall, floor, table_c, table_w),
        HallStyle::Saloon => crate::hall_saloon::picture(wall, floor, table_c, table_w),
        HallStyle::Greenhouse => crate::hall_greenhouse::picture(wall, floor, table_c, table_w),
        HallStyle::Pavilion => crate::hall_pavilion::picture(wall, floor, table_c, table_w),
        HallStyle::Castle => crate::hall_castle::picture(wall, floor, table_c, table_w),
        HallStyle::Cabin => crate::hall_cabin::picture(wall, floor, table_c, table_w),
        HallStyle::Tomb => crate::hall_tomb::picture(wall, floor, table_c, table_w),
        HallStyle::Aquarium => crate::hall_aquarium::picture(wall, floor, table_c, table_w),
        HallStyle::Ice => crate::hall_ice::picture(wall, floor, table_c, table_w),
        HallStyle::Station => crate::hall_station::picture(wall, floor, table_c, table_w),
        HallStyle::Library => crate::hall_library::picture(wall, floor, table_c, table_w),
        HallStyle::Jazz => crate::hall_jazz::picture(wall, floor, table_c, table_w),
        HallStyle::Diner => crate::hall_diner::picture(wall, floor, table_c, table_w),
        HallStyle::Treehouse => crate::hall_treehouse::picture(wall, floor, table_c, table_w),
        HallStyle::Metro => crate::hall_metro::picture(wall, floor, table_c, table_w),
        HallStyle::Garage => crate::hall_garage::picture(wall, floor, table_c, table_w),
        HallStyle::Longhouse => crate::hall_longhouse::picture(wall, floor, table_c, table_w),
        HallStyle::Mine => crate::hall_mine::picture(wall, floor, table_c, table_w),
        HallStyle::Riad => crate::hall_riad::picture(wall, floor, table_c, table_w),
        HallStyle::Lighthouse => crate::hall_lighthouse::picture(wall, floor, table_c, table_w),
        HallStyle::Casino => crate::hall_casino::picture(wall, floor, table_c, table_w),
        HallStyle::Museum => crate::hall_museum::picture(wall, floor, table_c, table_w),
        HallStyle::Temple => crate::hall_temple::picture(wall, floor, table_c, table_w),
        HallStyle::Observatory => crate::hall_observatory::picture(wall, floor, table_c, table_w),
        HallStyle::Theatre => crate::hall_theatre::picture(wall, floor, table_c, table_w),
        HallStyle::Forge => crate::hall_forge::picture(wall, floor, table_c, table_w),
        HallStyle::Wizard => crate::hall_wizard::picture(wall, floor, table_c, table_w),
        HallStyle::Cove => crate::hall_cove::picture(wall, floor, table_c, table_w),
        HallStyle::Alley => crate::hall_alley::picture(wall, floor, table_c, table_w),
        HallStyle::Olympus => crate::hall_olympus::picture(wall, floor, table_c, table_w),
    }
    little_table(table_c, table_w);
}
