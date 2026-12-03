//! The leagues on the game's screens: the bar from a league to the next one
//! and the line that says how far it is, the same everywhere (the menu's
//! card, the profile, the end of a game, the way of the leagues).

use macroquad::prelude::*;
use snook_legend_proto::{Standing, Tier};

use crate::i18n::{t, tw};
use crate::ui::{mix, rrect, rrect_gradient, shade, tier_color};

/// How far a player is from the next league: "38 to Skilled I" (the top
/// league and the provisional games say so instead).
pub fn to_next(s: &Standing) -> String {
    if s.provisional() {
        let n = (s.games + 1).min(Tier::PROVISIONAL_GAMES);
        return tw(
            "Provisional: game {n} of {total}",
            &[("n", &n), ("total", &Tier::PROVISIONAL_GAMES)],
        );
    }
    match s.to_next() {
        Some((next, points)) => tw("{n} to {tier}", &[("n", &points), ("tier", &t(next.name()))]),
        None => t("The top league").to_string(),
    }
}

/// The league and the way to the next: "Amateur II · 38 to Skilled I".
pub fn line(s: &Standing) -> String {
    format!("{} · {}", t(s.tier().name()), to_next(s))
}

/// The bar of a league: `k` (0..=1) of the way from `tier` to the next,
/// filled in the league's colour towards the next one's, with a light
/// passing over it now and then.
pub fn bar(r: Rect, k: f32, tier: Tier) {
    let radius = r.h / 2.0;
    // The groove.
    rrect(r, radius, Color::new(0.0, 0.0, 0.0, 0.42));
    rrect(Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0), 0.5, Color::new(1.0, 1.0, 1.0, 0.05));
    let k = k.clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let from = tier_color(tier);
    let to = tier.next().map_or(from, tier_color);
    let w = (r.w * k).max(r.h);
    let fill = Rect::new(r.x, r.y, w, r.h);
    // The league's colour, turning into the next one's near the end.
    let body = mix(from, to, k * k * 0.6);
    rrect_gradient(fill, radius, shade(body, 0.22), shade(body, -0.22));
    // Gloss along the top.
    if r.h >= 5.0 {
        let gloss =
            Rect::new(fill.x + radius * 0.6, fill.y + 1.0, fill.w - radius * 1.2, r.h * 0.34);
        rrect(gloss, gloss.h / 2.0, Color::new(1.0, 1.0, 1.0, 0.22));
    }
    // A light passing over it.
    if !crate::ui::motion::reduced() && fill.w > r.h * 3.0 {
        let period = 3.4f64;
        let phase = ((get_time() % period) / period) as f32;
        let band = (fill.w * 0.22).clamp(10.0, 46.0);
        let x = fill.x - band + (fill.w + band * 2.0) * (phase * 2.2).min(1.0);
        let (a, b) = (x.max(fill.x + radius), (x + band).min(fill.x + fill.w - radius));
        if b > a && phase * 2.2 < 1.0 {
            let lit = Rect::new(a, fill.y + 1.0, b - a, r.h - 2.0);
            rrect(lit, 1.0, Color::new(1.0, 1.0, 1.0, 0.16));
        }
    }
    // Where it stands: a bright end.
    if k < 1.0 && r.h >= 5.0 {
        let c = vec2(fill.x + fill.w - radius, fill.y + radius);
        draw_circle(
            c.x,
            c.y,
            radius * 0.62,
            Color::new(1.0, 1.0, 1.0, 0.75 * crate::paint::alpha()),
        );
    }
}

/// A soft glow in a league's colour behind its emblem (`size`: the
/// emblem's), breathing slowly.
pub fn glow(c: Vec2, size: f32, tier: Tier, strength: f32) {
    let col = tier_color(tier);
    let breath = if crate::ui::motion::reduced() {
        1.0
    } else {
        1.0 + 0.06 * ((get_time() * 1.6) as f32).sin()
    };
    for (k, a) in [(0.78, 0.035), (0.66, 0.05), (0.54, 0.07), (0.42, 0.09)] {
        let alpha = a * strength * crate::paint::alpha();
        draw_circle(c.x, c.y, size * k * breath, Color::new(col.r, col.g, col.b, alpha));
    }
}
