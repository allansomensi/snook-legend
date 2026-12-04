//! The leagues on the game's screens: the bar from a league to the next one
//! and the line that says how far it is, the same everywhere (the menu's
//! card, the profile, the end of a game, the way of the leagues).

use macroquad::prelude::*;
use snook_legend_proto::{Standing, Tier};

use crate::i18n::{t, tw};
use crate::ui::motion::ease_out;
use crate::ui::{GOLD, MUTED, Ui, mix, rrect, rrect_gradient, shade, tier_color};

/// How far a player is from the next league: "38 to Skilled I" (the top
/// league and the provisional games say so instead).
pub fn to_next(s: &Standing) -> String {
    if s.provisional() {
        return tw(
            "Provisional games: {n} of {total}",
            &[("n", &s.games), ("total", &Tier::PROVISIONAL_GAMES)],
        );
    }
    match s.to_next() {
        Some((next, points)) => tw("{n} to {tier}", &[("n", &points), ("tier", &t(next.name()))]),
        None => t("The top league").to_string(),
    }
}

/// How full a player's bar is, 0..=1: the way from their league to the next,
/// or, while their games are provisional, how many of those are played.
pub fn progress(s: &Standing) -> f32 {
    if s.provisional() { s.games as f32 / Tier::PROVISIONAL_GAMES as f32 } else { s.progress() }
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
    if k < 1.0 && r.h >= 5.0 && fill.w > r.h * 2.5 {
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
    let per = 0.02 * strength * crate::paint::alpha();
    crate::aa::soft_disc(c, size * 0.64 * breath, size * 0.276 * breath, 14, per, col);
}

/// How long the end of a game takes to show what it did to the league
/// (seconds): the bar fills, and into a new league when one was reached.
pub const CLIMB_SECS: f32 = 2.2;

/// A player's standing before and after a rated game.
#[derive(Clone, Copy)]
pub struct Climbed {
    pub before: Standing,
    pub after: Standing,
}

impl Climbed {
    /// From the game's result (`climb`: what the server said of the peak
    /// and the games; an older server says nothing, and where the player
    /// stood when the game started, `known`, stands in).
    pub fn of(
        rating: i32,
        delta: i32,
        climb: Option<snook_legend_proto::Climb>,
        known: Standing,
    ) -> Climbed {
        let was = rating - delta;
        let (peak_before, peak, games) = match climb {
            Some(c) => (c.peak_before, c.peak, c.games),
            None => {
                let peak = known.peak().max(was);
                (peak, peak.max(rating), known.games + 1)
            }
        };
        let before =
            Standing { rating: was, games: games.saturating_sub(1), wins: 0, peak: peak_before };
        let after = Standing { rating, games, wins: 0, peak };
        Climbed { before, after }
    }

    /// The game took them into a league they had not been in.
    pub fn went_up(&self) -> bool {
        self.after.tier() > self.before.tier()
    }
}

/// The league's strip at the end of a rated game, `age` seconds after the
/// result came: the emblem, the league, the bar filling from where the
/// rating was to where it is (through the league's end and on into the new
/// one when it went up), and how far the next league is.
pub fn climb_strip(ui: &Ui, r: Rect, c: &Climbed, age: f32) {
    let still = crate::ui::motion::reduced();
    let k = if still { 1.0 } else { ((age - 0.25) / (CLIMB_SECS - 0.25)).clamp(0.0, 1.0) };
    // A scale going up as the bar fills (a rating that rose).
    if !still && c.after.rating > c.before.rating {
        let steps = if c.went_up() { 10.0 } else { 6.0 };
        let at = |age: f32| ((age - 0.25) / (CLIMB_SECS - 0.25)).clamp(0.0, 1.0);
        let (before, after) = ((at(age - get_frame_time()) * steps) as i32, (k * steps) as i32);
        if after > before {
            crate::audio::cue(crate::game::ImpactKind::Blip, after as f32 / steps);
        }
    }
    let (was, now) = (c.before.tier(), c.after.tier());
    // The league shown, how full its bar is, and how long ago it changed.
    let (tier, fill, changed) = if c.went_up() {
        let turn = 0.55;
        if k < turn {
            let e = ease_out(k / turn);
            (was, progress(&c.before) + (1.0 - progress(&c.before)) * e, None)
        } else {
            let e = ease_out((k - turn) / (1.0 - turn));
            (now, progress(&c.after) * e, Some((k - turn) * (CLIMB_SECS - 0.25)))
        }
    } else {
        let e = ease_out(k);
        // (The last provisional game: the bar counted games and now counts
        // points, so it fills from empty instead of running back.)
        let from =
            if c.before.provisional() == c.after.provisional() { progress(&c.before) } else { 0.0 };
        (now, from + (progress(&c.after) - from) * e, None)
    };
    let color = tier_color(tier);
    // The emblem, landing with a bounce in a new league.
    let size = (r.h + 6.0).min(64.0);
    let ec = vec2(r.x + size * 0.46, r.y + r.h / 2.0);
    let pop = match changed {
        Some(t) if t < 0.45 => 1.0 + 0.32 * (1.0 - t / 0.45).powi(2),
        _ => 1.0,
    };
    glow(ec, size, tier, if changed.is_some() { 1.6 } else { 0.8 });
    crate::league_art::draw(ec, size * pop, tier);
    let x = r.x + size * 0.92 + 8.0;
    let w = r.x + r.w - x;
    // The league's name, and at the right how far the next one is.
    let name = t(tier.name());
    let to = if k >= 1.0 { to_next(&c.after) } else { String::new() };
    let to_w = if to.is_empty() { 0.0 } else { ui.text_size(&to, 12.5, false).x + 10.0 };
    let (name, ns) = ui.fitted(name, 16.0, (w - to_w).max(w * 0.4), true);
    ui.text(&name, x, r.y + r.h / 2.0 - 19.0 + (16.0 - ns) * 0.8, ns, color, true);
    if !to.is_empty() {
        let room = w - ui.text_size(&name, ns, true).x - 10.0;
        let (to, ts) = ui.fitted(&to, 12.5, room, false);
        let tw_ = ui.text_size(&to, ts, false).x;
        let fade = if still { 1.0 } else { ((age - CLIMB_SECS) / 0.3).clamp(0.0, 1.0) };
        let col = Color::new(MUTED.r, MUTED.g, MUTED.b, fade);
        ui.text(&to, x + w - tw_, r.y + r.h / 2.0 - 16.0 + (12.5 - ts) * 0.8, ts, col, false);
    }
    let track = Rect::new(x, r.y + r.h / 2.0 + 6.0, w, 9.0);
    bar(track, fill, tier);
    // A flash along the bar as the new league takes it.
    if let Some(t) = changed.filter(|t| *t < 0.5) {
        let a = (1.0 - t / 0.5).powi(2) * 0.55;
        rrect(track, track.h / 2.0, Color::new(1.0, 1.0, 1.0, a));
    }
    // A new best rating: a small gold mark at the bar's end.
    if k >= 1.0 && c.after.peak > c.before.peak && !c.after.provisional() && !c.went_up() {
        let label = tw("New best: {n}", &[("n", &c.after.peak)]);
        let (label, size) = ui.fitted(&label, 11.5, w, true);
        ui.text(&label, x, track.y + track.h + 4.0, size, GOLD, true);
    }
}
