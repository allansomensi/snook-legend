//! A new league reached: the ceremony. The screen dims, rays turn in the
//! league's colour, the emblem lands with a ring and a burst of confetti,
//! and under it the league's name and what it brought (the coins and the
//! item). It waits for a game being played to end and for the result's bar
//! to reach the new league, and stays until the player goes on.

use macroquad::prelude::*;
use snook_legend_proto::Tier;

use super::Online;
use crate::game::{ImpactKind, Match, Phase};
use crate::i18n::{t, tw};
use crate::icons::Icon;
use crate::ui::motion::ease_out;
use crate::ui::{CREAM, GOLD, MUTED, Ui, mix, shade, tier_color};

/// When the emblem lands (seconds into the ceremony).
const LAND: f32 = 0.5;
/// When Continue (and Enter, Esc, a click) may close it.
const READY: f32 = 1.5;
/// How long it takes to go out.
const OUT: f32 = 0.28;

/// A league reached and not celebrated yet.
pub(super) struct LeagueUp {
    tier: Tier,
    /// The coins it brought (they come in a message of their own).
    coins: u32,
    /// It brought its prize (the first time the league is reached, under
    /// either of the rules: the server said so).
    prize: bool,
    /// Seconds since it could show.
    wait: f32,
    /// Seconds it has shown.
    age: f32,
    /// Seconds since the player went on.
    out: Option<f32>,
}

fn hash(i: u32, k: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Out past 1 and back (`k`: how far past).
fn back(t: f32, k: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (k + 1.0) * t * t * t + k * t * t
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Online {
    /// The server said a league was reached (its achievement unlocked):
    /// its ceremony is due. Several at once (the first sign-in after the
    /// leagues came, the last provisional game): the highest one.
    pub(super) fn league_reached(&mut self, tier: Tier) {
        self.league_due(tier, true);
    }

    /// A rated game took the player into a league they had not been in
    /// under its rules: its ceremony is due, with or without a prize (one
    /// already reached under the other rules has given its own).
    pub(super) fn league_climbed(&mut self, tier: Tier) {
        self.league_due(tier, false);
    }

    fn league_due(&mut self, tier: Tier, prize: bool) {
        // (Screenshots keep clear of it as of the achievements' cards.)
        if crate::dev::flag("SNOOK_LEGEND_QUIET_INBOX") {
            return;
        }
        // Once each: a league already celebrated in this session (the game's
        // end told again after the connection came back, a late word of a
        // lower league) is not celebrated again. Its prize still shows on
        // the ceremony that is up.
        if self.league_celebrated.is_some_and(|done| tier <= done)
            && !self.league_up.as_ref().is_some_and(|up| up.tier == tier)
        {
            return;
        }
        self.league_celebrated = self.league_celebrated.max(Some(tier));
        crate::league_art::prepare(tier, 300.0);
        match &mut self.league_up {
            // Not shown yet: the highest league, and its prize when the
            // server spoke of that very league.
            Some(up) if up.age <= 0.0 => {
                if tier > up.tier {
                    (up.tier, up.prize) = (tier, prize);
                } else if tier == up.tier {
                    up.prize |= prize;
                }
            }
            // Showing: the prize of the league it shows may still come.
            Some(up) => {
                if tier == up.tier {
                    up.prize |= prize;
                }
            }
            None => {
                self.league_up =
                    Some(LeagueUp { tier, coins: 0, prize, wait: 0.0, age: 0.0, out: None });
            }
        }
    }

    /// The league's coins came: the ceremony says them (true), unless none
    /// is due (the usual count at the top of the screen then).
    pub(super) fn league_coins(&mut self, amount: u32) -> bool {
        match &mut self.league_up {
            Some(up) if up.out.is_none() => {
                up.coins += amount;
                true
            }
            _ => false,
        }
    }

    /// Development aid (screenshots, `SNOOK_LEGEND_LEAGUE_UP=<code>[@secs]`):
    /// the ceremony of a league, held at a moment.
    pub fn dev_league_up(&mut self, spec: &str) {
        let (code, at) = spec.split_once('@').unwrap_or((spec, "2.4"));
        let tier = Tier::from_code(code).unwrap_or(Tier::Professional1);
        let age = at.parse().unwrap_or(2.4);
        self.league_up =
            Some(LeagueUp { tier, coins: tier.prize(), prize: true, wait: 99.0, age, out: None });
        self.league_up_held = true;
    }

    /// Whether the ceremony is on the screen (it holds the pointer and the
    /// keys of everything under it).
    pub fn league_up_showing(&self) -> bool {
        self.league_up.as_ref().is_some_and(|up| up.age > 0.0)
    }

    /// Whether a ceremony waits or shows (other dialogs wait for it).
    pub fn league_up_due(&self) -> bool {
        self.league_up.is_some()
    }

    /// Signed out: nothing of the account's stays for the next one.
    pub(super) fn league_up_clear(&mut self) {
        self.league_up = None;
        self.league_up_held = false;
        self.league_celebrated = None;
    }

    /// `playing`: a game is being played (on any server), over which the
    /// ceremony never starts.
    pub(super) fn league_up_tick(&mut self, dt: f32, current: Option<&Match>, playing: bool) {
        let held = self.league_up_held;
        let Some(up) = &mut self.league_up else { return };
        if let Some(out) = &mut up.out {
            *out += dt;
            if *out >= OUT {
                self.league_up = None;
            }
            return;
        }
        // Never over a game being played: at its end, once the result's
        // bar has got to the new league.
        // (One that is up already goes on: frozen there, it could not be
        // closed.)
        let in_play = playing || current.is_some_and(|m| !matches!(m.phase, Phase::GameOver));
        if up.age <= 0.0 && in_play {
            return;
        }
        let delay = if current.is_some() { crate::league_ui::CLIMB_SECS * 0.72 } else { 0.5 };
        up.wait += dt;
        if up.wait < delay {
            return;
        }
        if up.age <= 0.0 {
            crate::audio::cue(ImpactKind::Fanfare, 1.0);
        }
        if !held {
            up.age += dt.max(0.0001);
        }
    }

    /// Draws the ceremony over everything. Returns true while it shows.
    pub fn draw_league_up(&mut self, ui: &mut Ui) -> bool {
        let Some(up) = &self.league_up else { return false };
        if up.age <= 0.0 {
            return false;
        }
        let (tier, coins, age, prize) = (up.tier, up.coins, up.age, up.prize);
        let up_out_none = up.out.is_none();
        let still = crate::ui::motion::reduced();
        // (Without motion: as it is once everything is in.)
        let age_in = if still { age.max(READY + 1.0) } else { age };
        let out = up.out.map_or(0.0, |o| (o / OUT).clamp(0.0, 1.0));
        let (sw, sh) = (crate::ui::vw(), crate::ui::vh());
        let all = Rect::new(0.0, 0.0, sw, sh);
        ui.block(all);
        let saved = crate::paint::opacity();
        let alpha = (1.0 - out) * smooth(0.0, 0.22, age_in);
        crate::paint::set_opacity(saved * alpha);
        let a = crate::paint::alpha();
        let color = tier_color(tier);
        // The dark, with the league's colour rising from the middle.
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.015, 0.01, 0.008, 0.9 * a));
        // What it brought: one pill for each, side by side (stacked when
        // too wide).
        let item = snook_legend_proto::shop::league_item(tier).filter(|_| prize);
        let coins_text = (coins > 0).then(|| tw("+{n} coins", &[("n", &coins)]));
        let item_text = item.map(|i| tw("New item: {name}", &[("name", &t(i.name))]));
        let pills: Vec<(Option<Icon>, String, Color)> = [
            coins_text.map(|text| (Some(Icon::Coin), text, GOLD)),
            item_text.map(|text| (Some(Icon::Gift), text, CREAM)),
        ]
        .into_iter()
        .flatten()
        .collect();
        let widths: Vec<f32> =
            pills.iter().map(|(_, text, _)| ui.text_size(text, 16.0, true).x + 54.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 12.0 * (pills.len().max(1) - 1) as f32;
        let stacked = total > sw - 32.0;
        // The page held sideways on a phone is short: a smaller name, and
        // the emblem as large as what goes under it leaves room for (the
        // button always on the page, nothing over anything).
        let short = crate::ui::short_page();
        let (name_size, name_h) = if short { (34.0, 46.0) } else { (44.0, 58.0) };
        let pills_h = match pills.len() {
            0 => 0.0,
            n if stacked => 46.0 * n as f32,
            _ => 46.0,
        };
        // Under the emblem's middle: its lower half, the name, the pills,
        // the line under them, the button and a margin.
        let below = |size: f32| size * 0.56 + name_h + pills_h + 8.0 + 34.0 + 46.0 + 16.0;
        // Over it: the label "new league" and a margin.
        let above = |size: f32| size * 0.6 + 30.0 + 12.0;
        let fits = (sh - 42.0 - name_h - pills_h - 8.0 - 34.0 - 62.0) / 1.16;
        let size = (sh * 0.42).clamp(150.0, 320.0).min(sw * 0.6).min(fits).max(90.0);
        let c = vec2(sw / 2.0, (sh * 0.41).min(sh - below(size)).max(above(size)));
        crate::aa::soft_disc(c, size * 2.0, size * 0.2, 30, 0.0075 * a, color);
        // Rays turning behind the emblem.
        let rays = smooth(LAND - 0.1, LAND + 0.5, age_in);
        if rays > 0.0 {
            let turn = if still { 0.3 } else { age * 0.16 };
            let n = 14;
            let reach = sw.max(sh) * 0.75;
            for k in 0..n {
                let mid = turn + k as f32 / n as f32 * std::f32::consts::TAU;
                let half = std::f32::consts::TAU / n as f32 * if k % 2 == 0 { 0.2 } else { 0.11 };
                let (p, q) = (
                    c + Vec2::from_angle(mid - half) * reach,
                    c + Vec2::from_angle(mid + half) * reach,
                );
                let lit = if k % 2 == 0 { 0.075 } else { 0.045 };
                draw_triangle(c, p, q, Color::new(color.r, color.g, color.b, lit * rays * a));
            }
            // The middle stays dark enough for the emblem to stand out.
            let dark = Color::new(0.02, 0.012, 0.008, 1.0);
            crate::aa::soft_disc(c, size * 0.8, size * 0.332, 36, 0.0225 * a, dark);
        }
        // The ring the landing sends out.
        let ring = (age_in - LAND) / 0.7;
        if !still && ring > 0.0 && ring < 1.0 {
            let e = ease_out(ring);
            for (grow, thick) in [(1.5, 5.0), (1.05, 2.5)] {
                draw_circle_lines(
                    c.x,
                    c.y,
                    size * (0.36 + grow * e),
                    thick * (1.0 - e) + 0.5,
                    Color::new(1.0, 0.94, 0.78, 0.7 * (1.0 - ring) * a),
                );
            }
        }
        // The emblem: down from large, a small bounce, then afloat.
        let land = if still { 1.0 } else { (age / LAND).clamp(0.0, 1.0) };
        let scale = if land < 1.0 {
            2.7 - 1.7 * land * land
        } else {
            let since = age_in - LAND;
            1.0 + 0.12 * (-since * 7.0).exp() * (since * 16.0).cos()
        };
        let float = if still { 0.0 } else { (age * 1.5).sin() * 4.0 };
        let ec = vec2(c.x, c.y + float);
        crate::league_ui::glow(ec, size, tier, 2.2 * smooth(LAND, LAND + 0.4, age_in));
        let turn = if still { 0.0 } else { (1.0 - land) * -0.5 };
        crate::league_art::draw_turned(
            ec,
            size * scale,
            tier,
            false,
            turn,
            smooth(0.0, 0.2, age_in),
        );
        // A flash as it lands.
        let flash = (age_in - LAND) / 0.35;
        if !still && (0.0..1.0).contains(&flash) {
            let k = (1.0 - flash).powi(2);
            disc(ec, size * (0.5 + 0.5 * flash), Color::new(1.0, 1.0, 1.0, 0.3 * k * a));
        }
        // Confetti from the landing, and a few sparks that keep twinkling.
        if !still {
            confetti(c, age - LAND, size, color, a);
            sparks(ec, age, size, a);
        }
        // Over it: what happened.
        let head = smooth(0.15, 0.5, age_in);
        if head > 0.0 {
            let label = t("New league").to_uppercase();
            let (label, hs) = ui.fitted(&label, 17.0, sw - 48.0, true);
            let y = c.y - size * 0.6 - 30.0 - (1.0 - head) * 10.0;
            let w = ui.text_size(&label, hs, true).x;
            let line = Color::new(GOLD.r, GOLD.g, GOLD.b, 0.5 * head * a);
            let ly = y + hs * 0.55;
            draw_line(sw / 2.0 - w / 2.0 - 70.0, ly, sw / 2.0 - w / 2.0 - 14.0, ly, 1.5, line);
            draw_line(sw / 2.0 + w / 2.0 + 14.0, ly, sw / 2.0 + w / 2.0 + 70.0, ly, 1.5, line);
            ui.text_over(&label, sw / 2.0 - w / 2.0, y, hs, Color { a: head, ..GOLD }, true);
        }
        // Under it: the league, and what it brought.
        let named = smooth(LAND + 0.15, LAND + 0.5, age_in);
        let mut y = c.y + size * 0.56;
        if named > 0.0 {
            let pop = if still { 1.0 } else { back(named, 1.6) };
            let (name, ns) = ui.fitted(t(tier.name()), name_size * pop, sw - 40.0, true);
            // (A dark copy under it: the name stands out of the rays. Written
            // with `text_over`: the panels under the ceremony don't hold it.)
            let x = sw / 2.0 - ui.text_size(&name, ns, true).x / 2.0;
            ui.text_over(&name, x + 1.5, y + 2.5, ns, Color::new(0.0, 0.0, 0.0, 0.6 * named), true);
            let top = mix(color, WHITE, 0.35);
            ui.text_over(&name, x, y, ns, Color { a: named, ..top }, true);
        }
        y += name_h;
        let prizes = smooth(LAND + 0.5, LAND + 0.85, age_in);
        if prizes > 0.0 {
            let rise = (1.0 - ease_out(prizes)) * 10.0;
            let mut x = sw / 2.0 - total / 2.0;
            for ((icon, text, col), w) in pills.iter().zip(&widths) {
                let w = if stacked { w.min(sw - 32.0) } else { *w };
                let pill =
                    Rect::new(if stacked { sw / 2.0 - w / 2.0 } else { x }, y + rise, w, 38.0);
                crate::ui::rrect(pill, 19.0, Color::new(0.0, 0.0, 0.0, 0.55 * prizes));
                let edge = Color::new(col.r, col.g, col.b, 0.45 * prizes);
                crate::ui::rrect_lines(pill, 19.0, 1.2, edge);
                if let Some(icon) = icon {
                    let at = vec2(pill.x + 22.0, pill.y + 19.0);
                    crate::icons::draw(*icon, at, 19.0, Color { a: prizes, ..*col });
                }
                let (text, size) = ui.fitted(text, 16.0, w - 50.0, true);
                let ty = crate::ranking::text_y(pill.y + 19.0, size);
                ui.text_over(&text, pill.x + 40.0, ty, size, Color { a: prizes, ..*col }, true);
                if stacked {
                    y += 46.0;
                } else {
                    x += w + 12.0;
                }
            }
            if !stacked && !pills.is_empty() {
                y += 46.0;
            }
            y += 8.0;
            let (keep, ks) = ui.fitted(
                t("This league is yours for good: nobody goes back down."),
                14.0,
                sw - 40.0,
                false,
            );
            let x = sw / 2.0 - ui.text_size(&keep, ks, false).x / 2.0;
            ui.text_over(&keep, x, y + rise, ks, Color { a: prizes * 0.9, ..MUTED }, false);
            y += 34.0;
        }
        // Going on.
        let ready = smooth(READY - 0.2, READY + 0.15, age_in);
        let mut close = false;
        if ready > 0.0 {
            crate::paint::set_opacity(saved * alpha * ready);
            let bw = (ui.text_size(t("Continue"), 18.0, true).x + 72.0).max(200.0);
            let by = y.min(sh - 62.0);
            let b = Rect::new(sw / 2.0 - bw / 2.0, by, bw, 46.0);
            // A soft light breathing behind the button.
            let breath = if still { 0.5 } else { 0.5 + 0.5 * (age * 2.6).sin() };
            let halo = Rect::new(b.x - 6.0, b.y - 6.0, b.w + 12.0, b.h + 12.0);
            crate::ui::rrect(halo, 14.0, Color::new(0.3, 0.9, 0.5, 0.06 + 0.07 * breath));
            // (Its label over whatever panel is under the ceremony.)
            ui.forget_panels();
            if age_in >= READY && up_out_none {
                close =
                    ui.primary_button(b, t("Continue")) || ui.enter() || crate::ui::esc_pressed();
            } else {
                crate::ui::rrect(b, 8.0, shade(crate::ui::GREEN, -0.1));
            }
        }
        crate::paint::set_opacity(saved);
        if close && let Some(up) = &mut self.league_up {
            up.out = Some(0.0);
            self.league_up_held = false;
        }
        true
    }
}

/// A round disc (enough sides for a large one to look round).
fn disc(c: Vec2, r: f32, color: Color) {
    draw_poly(c.x, c.y, 72, r, 0.0, color);
}

/// The burst of confetti from the emblem's landing, `age` seconds ago.
fn confetti(c: Vec2, age: f32, size: f32, color: Color, a: f32) {
    if !(0.0..3.4).contains(&age) {
        return;
    }
    let palette = [color, mix(color, WHITE, 0.45), GOLD, CREAM, mix(color, BLACK, 0.25)];
    for i in 0..90u32 {
        let angle = hash(i, 1) * std::f32::consts::TAU;
        let speed = size * (1.3 + 2.6 * hash(i, 2));
        // Out fast, slowing in the air, and falling.
        let reach = speed * (1.0 - (-2.4 * age).exp()) / 2.4;
        let dir = Vec2::from_angle(angle);
        let p = c
            + vec2(dir.x * reach * 1.25, dir.y * reach * 0.9 - size * 0.1)
            + vec2(0.0, size * 0.62 * age * age);
        let life = 2.2 + 1.1 * hash(i, 3);
        let fade = (1.0 - age / life).clamp(0.0, 1.0);
        if fade <= 0.0 {
            continue;
        }
        let col = palette[i as usize % palette.len()];
        // A paper turning: its width swings.
        let spin = age * (4.0 + 6.0 * hash(i, 4)) + hash(i, 5) * 6.0;
        let (w, h) = (3.0 + 5.0 * hash(i, 6), 4.0 + 5.0 * hash(i, 7));
        let w = w * spin.cos().abs().max(0.18);
        draw_rectangle_ex(
            p.x,
            p.y,
            w,
            h,
            DrawRectangleParams {
                offset: vec2(0.5, 0.5),
                rotation: spin * 0.7,
                color: Color::new(col.r, col.g, col.b, fade.sqrt() * a),
            },
        );
    }
}

/// Small four-pointed sparks around the emblem, each twinkling in its turn.
fn sparks(c: Vec2, age: f32, size: f32, a: f32) {
    for i in 0..16u32 {
        let period = 1.6 + 1.4 * hash(i, 11);
        let phase = ((age + hash(i, 12) * period) % period) / period;
        let lit = (phase * std::f32::consts::PI).sin().powi(3);
        if lit < 0.02 || age < LAND {
            continue;
        }
        let angle = hash(i, 13) * std::f32::consts::TAU;
        let r = size * (0.42 + 0.34 * hash(i, 14));
        let p = c + Vec2::from_angle(angle) * r;
        let s = (3.0 + 6.0 * hash(i, 15)) * lit;
        let col = Color::new(1.0, 0.96, 0.82, 0.9 * lit * a);
        draw_triangle(p + vec2(0.0, -s), p + vec2(s * 0.28, 0.0), p + vec2(-s * 0.28, 0.0), col);
        draw_triangle(p + vec2(0.0, s), p + vec2(s * 0.28, 0.0), p + vec2(-s * 0.28, 0.0), col);
        draw_triangle(p + vec2(-s, 0.0), p + vec2(0.0, s * 0.28), p + vec2(0.0, -s * 0.28), col);
        draw_triangle(p + vec2(s, 0.0), p + vec2(0.0, s * 0.28), p + vec2(0.0, -s * 0.28), col);
    }
}
