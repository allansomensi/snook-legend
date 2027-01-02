//! What is in the air of each hall on High and Ultra: dust in the light,
//! snow, rain, petals, embers, bubbles, spray; and the light of its fires,
//! which flickers on everything round them.
//!
//! The halls themselves say what water, fire and views they have (see
//! [`crate::living`]); this adds the rest once a hall is built.

use macroquad::prelude::*;
use snook_legend_proto::shop::HallStyle;

use crate::config::Quality;
use crate::gfx::{Kit, Layer, MeshBuilder, lively};
use crate::living::{Fire, Motes, motes, motes_from};
use crate::room::{HEIGHT, HX, HZ};

/// Fills the air of the hall built in `kit`.
pub fn fill(kit: &mut Kit, quality: Quality, style: HallStyle) {
    if !kit.alive {
        return;
    }
    firelight(kit);
    sparks(kit, quality);
    // (High has half of it: it runs on lighter cards.)
    let n = |ultra: usize| if quality == Quality::Ultra { ultra } else { ultra / 2 };
    let c = |r: f32, g: f32, b: f32, a: f32| Color::new(r, g, b, a);
    // Dust adrift in the whole room, seen where light strikes it.
    let mut dust = |count: usize, color: Color| {
        let look = Motes { twinkle: 0.8, ..Motes::DRIFT };
        let pale = Color { a: color.a * 0.6, ..color };
        kit.float(motes(look, n(count), (0.0016, 0.0042), &[color, pale, pale]));
    };
    match style {
        HallStyle::Pool => dust(150, c(1.0, 0.88, 0.66, 0.4)),
        HallStyle::Beach => dust(110, c(1.0, 0.78, 0.5, 0.45)),
        HallStyle::Club => dust(170, c(1.0, 0.82, 0.58, 0.4)),
        HallStyle::Loft => dust(190, c(0.9, 0.9, 1.0, 0.36)),
        HallStyle::Lodge => dust(120, c(1.0, 0.8, 0.55, 0.4)),
        HallStyle::Arcade => dust(110, c(0.8, 0.6, 1.0, 0.36)),
        HallStyle::Deco => dust(110, c(1.0, 0.9, 0.7, 0.32)),
        HallStyle::Penthouse => dust(60, c(0.9, 0.92, 1.0, 0.25)),
        HallStyle::Arena => dust(280, c(0.85, 0.9, 1.0, 0.42)),
        HallStyle::Cellar => dust(190, c(1.0, 0.8, 0.55, 0.38)),
        HallStyle::Saloon => dust(300, c(1.0, 0.78, 0.5, 0.48)),
        HallStyle::Greenhouse => dust(300, c(1.0, 0.98, 0.78, 0.5)),
        HallStyle::Pavilion => dust(60, c(0.8, 0.88, 1.0, 0.3)),
        HallStyle::Castle => dust(240, c(1.0, 0.82, 0.58, 0.42)),
        HallStyle::Cabin => dust(150, c(1.0, 0.84, 0.6, 0.38)),
        HallStyle::Tomb => dust(340, c(1.0, 0.82, 0.5, 0.5)),
        HallStyle::Aquarium => {}
        HallStyle::Ice => dust(360, c(0.8, 0.95, 1.0, 0.7)),
        HallStyle::Station => dust(50, c(0.8, 0.92, 1.0, 0.22)),
        HallStyle::Library => dust(320, c(1.0, 0.86, 0.62, 0.46)),
        HallStyle::Jazz => dust(190, c(0.85, 0.7, 1.0, 0.36)),
        HallStyle::Diner => dust(70, c(1.0, 0.8, 0.85, 0.26)),
        HallStyle::Treehouse => dust(320, c(1.0, 0.9, 0.55, 0.5)),
        HallStyle::Metro => dust(160, c(1.0, 0.92, 0.78, 0.34)),
        HallStyle::Garage => dust(150, c(1.0, 0.94, 0.84, 0.34)),
        HallStyle::Longhouse => dust(240, c(1.0, 0.74, 0.45, 0.45)),
        HallStyle::Mine => dust(300, c(0.72, 0.9, 1.0, 0.45)),
        HallStyle::Riad => dust(120, c(1.0, 0.84, 0.6, 0.36)),
        HallStyle::Lighthouse => dust(60, c(0.85, 0.9, 1.0, 0.25)),
        HallStyle::Casino => dust(150, c(1.0, 0.85, 0.55, 0.36)),
        HallStyle::Museum => dust(280, c(0.78, 0.86, 1.0, 0.42)),
        HallStyle::Temple => dust(340, c(1.0, 0.95, 0.7, 0.5)),
        HallStyle::Observatory => dust(180, c(0.75, 0.85, 1.0, 0.36)),
        HallStyle::Theatre => dust(320, c(1.0, 0.86, 0.6, 0.44)),
        HallStyle::Forge => dust(160, c(1.0, 0.5, 0.2, 0.5)),
        HallStyle::Wizard => dust(260, c(0.78, 0.66, 1.0, 0.55)),
        HallStyle::Cove => dust(170, c(1.0, 0.8, 0.55, 0.4)),
        HallStyle::Alley => {}
        HallStyle::Olympus => dust(260, c(1.0, 0.86, 0.55, 0.55)),
    }
    match style {
        HallStyle::Lodge => {
            // Snow past the windows of the back wall and of the right one.
            for (from, size) in [
                (vec3(-HX, -0.2, -HZ - 1.1), vec3(2.0 * HX, 3.4, 0.95)),
                (vec3(HX + 0.12, -0.2, -HZ), vec3(0.95, 3.4, 2.0 * HZ)),
            ] {
                kit.float(snow(from, size, n(420)));
            }
        }
        HallStyle::Ice => {
            for (from, size) in [
                (vec3(-HX - 1.0, -0.4, -HZ - 2.4), vec3(2.0 * HX + 2.0, 4.6, 2.1)),
                (vec3(-HX - 1.0, -0.4, HZ + 0.3), vec3(2.0 * HX + 2.0, 4.6, 2.1)),
            ] {
                kit.float(snow(from, size, n(620)));
            }
        }
        HallStyle::Pavilion => {
            // Petals falling outside, now and then one blown in; fireflies.
            let look = Motes {
                shape: 2.0,
                glow: 0.0,
                from: vec3(-HX - 2.0, 0.0, -HZ - 2.2),
                size: vec3(2.0 * HX + 4.0, 3.6, 3.4),
                velocity: vec3(0.16, -0.24, 0.05),
                swirl: 0.3,
                rate: 0.9,
                ..Motes::DRIFT
            };
            let petals =
                [c(1.0, 0.76, 0.84, 0.9), c(0.96, 0.62, 0.74, 0.9), c(1.0, 0.88, 0.92, 0.9)];
            kit.float(motes(look, n(110), (0.012, 0.022), &petals));
            kit.float(fireflies(vec3(-HX, 0.2, -HZ - 2.0), vec3(2.0 * HX, 1.6, 1.8), n(40)));
        }
        HallStyle::Treehouse => {
            let look = Motes {
                shape: 2.0,
                glow: 0.0,
                from: vec3(-HX - 2.5, -1.0, -HZ - 2.5),
                size: vec3(2.0 * HX + 3.5, 5.0, 2.0 * HZ + 5.0),
                velocity: vec3(0.14, -0.3, 0.08),
                swirl: 0.42,
                rate: 0.8,
                ..Motes::DRIFT
            };
            let leaves =
                [c(0.92, 0.7, 0.2, 1.0), c(0.55, 0.62, 0.2, 1.0), c(0.85, 0.45, 0.16, 1.0)];
            kit.float(motes(look, n(120), (0.018, 0.034), &leaves));
            kit.float(fireflies(vec3(-HX - 2.0, 0.2, HZ), vec3(2.0 * HX, 2.4, 2.4), n(36)));
            kit.float(fireflies(vec3(-HX - 2.0, 0.2, -HZ - 2.4), vec3(2.0 * HX, 2.4, 2.4), n(36)));
        }
        HallStyle::Lighthouse => {
            // The storm's rain, slanting past the glass on every side.
            for (from, size) in around(0.25, 2.4, -1.5, 6.0) {
                kit.float(rain(from, size, vec3(2.3, -8.5, 0.9), n(620), 0.6));
            }
        }
        HallStyle::Alley => {
            // Rain along the fronts and down the alley, not on the table.
            for (from, size) in [
                (vec3(-HX, 0.0, -HZ + 0.05), vec3(2.0 * HX, 6.4, 1.1)),
                (vec3(-HX, 0.0, HZ - 1.15), vec3(2.0 * HX, 6.4, 1.1)),
                (vec3(-HX, 0.0, -HZ + 1.1), vec3(1.3, 6.4, 2.0 * HZ - 2.2)),
                (vec3(HX - 1.3, 0.0, -HZ + 1.1), vec3(1.3, 6.4, 2.0 * HZ - 2.2)),
                (vec3(HX, 0.0, -1.2), vec3(5.5, 6.4, 2.4)),
            ] {
                kit.float(rain(from, size, vec3(0.25, -8.0, 0.1), n(330), 0.5));
            }
            // It splashes on the paving.
            let places: Vec<Vec3> = (0..n(300))
                .map(|k| {
                    let r = |j| crate::textures::hash(k as i32, j, 6011);
                    let side = r(2) * 2.0 - 1.0;
                    let edge = 0.55 + 0.43 * r(3);
                    if k % 3 == 0 {
                        vec3(side.signum() * HX * edge.max(0.8), 0.01, (r(1) * 2.0 - 1.0) * HZ)
                    } else {
                        vec3((r(1) * 2.0 - 1.0) * HX, 0.01, side.signum() * HZ * edge.max(0.74))
                    }
                })
                .collect();
            let splash = Motes {
                motion: 2.0,
                glow: 0.7,
                velocity: vec3(0.0, 0.8, 0.0),
                life: 0.2,
                swirl: 1.0,
                ..Motes::DRIFT
            };
            kit.float(motes_from(splash, &places, 3, (0.003, 0.005), &[c(0.75, 0.84, 1.0, 0.55)]));
        }
        HallStyle::Forge => {
            // Embers on the hot air, through the whole cave.
            let look = Motes {
                velocity: vec3(0.05, 0.26, 0.02),
                from: vec3(-HX, 0.0, -HZ),
                size: vec3(2.0 * HX, HEIGHT + 0.6, 2.0 * HZ),
                swirl: 0.3,
                rate: 1.4,
                twinkle: 0.9,
                ..Motes::DRIFT
            };
            let hot = [c(1.0, 0.55, 0.14, 1.0), c(1.0, 0.34, 0.06, 1.0), c(1.0, 0.76, 0.34, 1.0)];
            kit.float(motes(look, n(300), (0.003, 0.0075), &hot));
        }
        HallStyle::Wizard => {
            // Sparks of magic rising from the circle round the table.
            let ring: Vec<Vec3> = (0..48)
                .map(|k| {
                    let a = k as f32 / 48.0 * std::f32::consts::TAU;
                    vec3(a.cos() * 2.5, 0.02, a.sin() * 2.5)
                })
                .collect();
            let look = Motes {
                motion: 1.0,
                velocity: vec3(0.0, 0.17, 0.0),
                life: 6.0,
                swirl: 0.14,
                rate: 1.1,
                twinkle: 0.7,
                ..Motes::DRIFT
            };
            let magic = [c(0.72, 0.45, 1.0, 1.0), c(0.45, 0.7, 1.0, 1.0), c(1.0, 0.72, 1.0, 1.0)];
            kit.float(motes_from(look, &ring, n(6), (0.004, 0.01), &magic));
        }
        HallStyle::Olympus => {
            // Golden petals on the morning wind.
            let look = Motes {
                shape: 2.0,
                glow: 0.15,
                from: vec3(-HX - 1.5, 0.1, -HZ - 1.5),
                size: vec3(2.0 * HX + 3.0, 4.4, 2.0 * HZ + 3.0),
                velocity: vec3(0.3, -0.13, 0.12),
                swirl: 0.34,
                rate: 0.8,
                ..Motes::DRIFT
            };
            let gold = [c(1.0, 0.84, 0.5, 0.9), c(1.0, 0.95, 0.85, 0.9), c(1.0, 0.72, 0.6, 0.9)];
            kit.float(motes(look, n(90), (0.012, 0.02), &gold));
        }
        HallStyle::Jazz => {
            // Smoke hanging in the spotlights.
            let look = Motes {
                from: vec3(-HX, 1.3, -HZ),
                size: vec3(2.0 * HX, 1.7, 2.0 * HZ),
                velocity: vec3(0.05, 0.008, 0.02),
                swirl: 0.4,
                rate: 0.12,
                ..Motes::DRIFT
            };
            let smoke = [c(0.5, 0.4, 0.8, 0.028), c(0.8, 0.45, 0.5, 0.024)];
            kit.float(motes(look, n(46), (0.45, 0.9), &smoke));
        }
        HallStyle::Cove => {
            // Sea mist in the mouth of the cave.
            let look = Motes {
                from: vec3(-12.0, -0.6, 3.0),
                size: vec3(14.0, 1.1, 7.0),
                velocity: vec3(0.12, 0.0, 0.02),
                swirl: 0.3,
                rate: 0.1,
                ..Motes::DRIFT
            };
            kit.float(motes(look, n(40), (0.7, 1.4), &[c(1.0, 0.72, 0.5, 0.03)]));
        }
        _ => {}
    }
}

/// Snow falling in a box.
fn snow(from: Vec3, size: Vec3, count: usize) -> crate::living::LivePart {
    let look = Motes {
        shape: 3.0,
        glow: 0.25,
        from,
        size,
        velocity: vec3(0.11, -0.42, 0.06),
        swirl: 0.16,
        rate: 0.9,
        ..Motes::DRIFT
    };
    let white = Color::new(0.92, 0.96, 1.0, 0.85);
    motes(look, count, (0.006, 0.017), &[white, Color { a: 0.6, ..white }])
}

/// Rain falling in a box, each drop drawn out along its way.
fn rain(from: Vec3, size: Vec3, velocity: Vec3, count: usize, a: f32) -> crate::living::LivePart {
    let look = Motes { streak: 0.13, glow: 0.8, from, size, velocity, swirl: 0.0, ..Motes::DRIFT };
    let water = Color::new(0.68, 0.78, 0.95, a);
    motes(look, count, (0.0022, 0.0036), &[water, Color { a: a * 0.6, ..water }])
}

/// Fireflies wandering in a box, lighting up and going out.
fn fireflies(from: Vec3, size: Vec3, count: usize) -> crate::living::LivePart {
    let look = Motes {
        from,
        size,
        velocity: vec3(0.05, 0.01, 0.03),
        swirl: 0.5,
        rate: 0.55,
        twinkle: 1.0,
        ..Motes::DRIFT
    };
    motes(look, count, (0.014, 0.026), &[Color::new(0.85, 1.0, 0.35, 0.95)])
}

/// Four boxes round the room, `gap` outside its walls and `deep` thick,
/// from `y0` up `tall`.
fn around(gap: f32, deep: f32, y0: f32, tall: f32) -> [(Vec3, Vec3); 4] {
    let (x, z) = (HX + gap, HZ + gap);
    let long = vec3(2.0 * (x + deep), tall, deep);
    let side = vec3(deep, tall, 2.0 * z);
    [
        (vec3(-x - deep, y0, -z - deep), long),
        (vec3(-x - deep, y0, z), long),
        (vec3(-x - deep, y0, -z), side),
        (vec3(x, y0, -z), side),
    ]
}

/// Sparks over the hall's larger fires.
fn sparks(kit: &mut Kit, quality: Quality) {
    let big: Vec<Fire> =
        kit.fires().iter().copied().filter(|f| f.wild > 0.5 && f.height > 0.2).collect();
    if big.is_empty() {
        return;
    }
    // (Never so many that a hall full of torches fills with them.)
    let most = if quality == Quality::Ultra { 260 } else { 120 };
    let each = (most / big.len()).clamp(2, 12);
    let at: Vec<Vec3> = big.iter().map(|f| f.at + Vec3::Y * f.height * 0.45).collect();
    let look = Motes {
        motion: 1.0,
        velocity: vec3(0.02, 0.5, 0.0),
        life: 1.9,
        swirl: 0.16,
        rate: 3.0,
        twinkle: 0.3,
        ..Motes::DRIFT
    };
    let hot = [Color::new(1.0, 0.6, 0.18, 1.0), Color::new(1.0, 0.4, 0.08, 1.0)];
    kit.float(motes_from(look, &at, each, (0.0025, 0.0055), &hot));
}

/// Makes what the hall's fires light flicker with them: each vertex by how
/// much of its light comes from them (the walls by a torch, the floor
/// before a hearth, the pools of light painted under them).
fn firelight(kit: &mut Kit) {
    // (Flames side by side are one fire.)
    let mut fires: Vec<(Vec3, f32)> = Vec::new();
    for f in kit.fires() {
        let power = 0.25 + f.height * 4.0;
        match fires.iter_mut().find(|(at, _)| at.distance(f.at) < 0.5) {
            Some((_, p)) => *p = (*p + power * 0.25).min(4.0),
            None => fires.push((f.at + Vec3::Y * f.height * 0.5, power.min(3.0))),
        }
    }
    if fires.is_empty() {
        return;
    }
    for part in &mut kit.parts {
        let pool = part.layer == Layer::Blended && !part.surface_is_glass();
        if !part.baked && !pool {
            continue;
        }
        flicker(&mut part.mesh, &fires, pool);
    }
}

fn flicker(mb: &mut MeshBuilder, fires: &[(Vec3, f32)], pool: bool) {
    for k in 0..mb.vertices.len() {
        let v = &mb.vertices[k];
        let (p, n) = (v.position, v.normal.truncate());
        let warm = v.color[0] > v.color[2];
        let mut light = 0.0;
        for &(at, power) in fires {
            let d = at - p;
            let d2 = d.length_squared();
            if d2 > 20.0 {
                continue;
            }
            let facing = if pool { 1.0 } else { (n.dot(d) / d2.sqrt().max(0.05)).max(0.0) };
            light += power * facing / (1.0 + 1.6 * d2);
        }
        // (A cold pool, moonlight, doesn't flicker with the candles.)
        let share = if pool && !warm { 0.0 } else { light / (light + 0.55) };
        if share > 0.03 {
            lively::shine_vertex(&mut mb.vertices[k], lively::Light::Fire(share));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_near_a_fire_flickers_and_what_is_far_does_not() {
        let mut mb = MeshBuilder::default();
        for x in [0.0f32, 8.0] {
            mb.push(vec3(x, 0.0, 0.0), Vec2::ZERO, Vec3::Y, WHITE);
        }
        flicker(&mut mb, &[(vec3(0.0, 0.5, 0.0), 2.0)], false);
        assert!(mb.vertices[0].normal.w >= 5.0);
        assert_eq!(mb.vertices[1].normal.w, 0.0);
    }

    #[test]
    fn the_rain_stays_outside_the_glass() {
        for (from, size) in around(0.25, 2.0, 0.0, 4.0) {
            let to = from + size;
            let inside = from.x < HX && to.x > -HX && from.z < HZ && to.z > -HZ;
            assert!(!inside, "{from} {to}");
        }
    }
}
