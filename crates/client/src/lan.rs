//! Local network games: host one (the game runs a small server) or join
//! one found on the network, or by address.

use macroquad::prelude::*;
use snook_legend_proto::valid_username;
use snook_legend_server::lan::{Discovery, LanHost};

#[allow(unused_imports)]
use crate::paint::{draw_circle, draw_line, draw_rectangle};

use crate::config::Config;
use crate::i18n::{t, tw};
use crate::icons::Icon;
use crate::ui::{ALERT, BORDER, CREAM, GOLD, MUTED, Ui, rrect, rrect_lines};

pub enum LanAction {
    None,
    Back,
    /// Host a game as `name`.
    Host(String),
    /// Join the server at this address as `name`, with the game's code.
    Join(String, String, String),
}

pub struct LanScreen {
    discovery: Discovery,
    address: String,
    /// The code of the game to join (from its host's screen).
    code: String,
    error: Option<String>,
    first: crate::ui::Scroll,
    /// The name field was filled in once (emptying it must not refill it).
    named: bool,
}

/// Panel width and inner padding.
const WIDTH: f32 = 560.0;
const PAD: f32 = 28.0;
/// Back button and title, from the panel's top to the first field.
const HEADER_H: f32 = 78.0;
/// A field's label, then its control.
const LABEL_H: f32 = 20.0;
const CONTROL_H: f32 = 36.0;
const HINT: f32 = 12.0;
/// A game in the list, and how many show without scrolling.
const ROW_H: f32 = 48.0;
const ROWS: usize = 3;
/// The field of a game's code (four digits).
const CODE_W: f32 = 96.0;

impl LanScreen {
    pub fn new() -> LanScreen {
        LanScreen {
            discovery: Discovery::new(),
            address: String::new(),
            code: String::new(),
            error: None,
            first: Default::default(),
            named: false,
        }
    }

    /// Starts hosting; returns the address to join (the host's code is
    /// in [`LanHost::code`]).
    pub fn host(&mut self, name: &str) -> Option<(LanHost, String)> {
        match LanHost::start(name) {
            Ok(host) => {
                let url = format!("ws://127.0.0.1:{}/ws", host.port);
                Some((host, url))
            }
            Err(e) => {
                self.error = Some(tw("Could not host a game: {e}", &[("e", &e)]));
                None
            }
        }
    }

    /// `hosting`: the port and the code of the game this computer hosts.
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        config: &mut Config,
        hosting: Option<(u16, &str)>,
    ) -> LanAction {
        self.discovery.poll();
        let sw = crate::ui::vw();
        let sh = crate::ui::vh();
        ui.screen_dim(0.45);
        if !self.named && config.lan_name.is_empty() {
            config.lan_name = if config.username.is_empty() {
                config
                    .player_name
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .take(16)
                    .collect()
            } else {
                config.username.clone()
            };
            if config.lan_name.chars().count() < 3 {
                config.lan_name = format!("Player{}", crate::game::clock_seed() % 900 + 100);
            }
        }
        self.named = true;

        // A short screen held sideways (a phone): two columns, the name,
        // hosting and the address on the left, the games found on the right
        // (as tall as the panel).
        let two = crate::ui::short_page();
        let w = if two { (sw - 24.0).min(960.0) } else { WIDTH.min(sw - 20.0) };
        let full = w - 2.0 * PAD;
        let inner = if two { (full - 28.0) / 2.0 } else { full };
        // The note at the bottom: what went wrong, or the firewall tip (a
        // computer's: a phone asks nothing).
        let (note, note_color) = match &self.error {
            Some(e) => (e.as_str(), ALERT),
            None if crate::channel::ANDROID => ("", MUTED),
            None => {
                (t("The first time, allow Snook Legend through the firewall when asked."), MUTED)
            }
        };
        let note_lines = ui.wrap(note, inner, HINT);
        let hosting_line = hosting.map(|(port, code)| {
            let ip = local_ip().unwrap_or_else(|| "?".into());
            tw(
                "Others can join at {ip}:{port} with the code {code}",
                &[("ip", &ip), ("port", &port), ("code", &code)],
            )
        });
        let code_hint = ui.wrap(t("It's on the host's screen."), inner - CODE_W - 12.0, HINT);
        // Everything but the list, which gets what the window leaves (up to
        // a few rows, at least one).
        let heading = if two { 0.0 } else { 28.0 + 15.0 + 12.0 }; // the games' (on the right)
        let fixed = HEADER_H
            + LABEL_H + CONTROL_H + 6.0 + HINT   // name and its rule
            + 20.0 + 44.0                        // host button
            + if hosting_line.is_some() { 26.0 } else { 0.0 }
            + LABEL_H + CONTROL_H + 20.0         // the code to join with
            + heading
            + 20.0 + LABEL_H + CONTROL_H         // by address
            + 12.0 + note_lines.len() as f32 * (HINT + 3.0)
            - 3.0
            + 26.0;
        let list_h = if two {
            // The games down the right column, as tall as the left one.
            (fixed - HEADER_H - 15.0 - 12.0 - 26.0).max(ROW_H + 12.0)
        } else {
            (ROWS as f32 * ROW_H + 12.0).min(sh - 16.0 - fixed).max(ROW_H + 12.0)
        };
        let h = if two { fixed } else { fixed + list_h };
        let r = Rect::new((sw - w) / 2.0, ((sh - h) / 2.0).max(8.0), w, h);
        ui.panel(r);
        let mut action = LanAction::None;
        let x = r.x + PAD;

        // Header: back, then the title.
        if ui.icon_button(Rect::new(x, r.y + 20.0, 36.0, 36.0), Icon::Back, t("Back"), true)
            || ui.escape()
        {
            action = LanAction::Back;
        }
        crate::icons::draw(Icon::Network, vec2(x + 62.0, r.y + 38.0), 24.0, GOLD);
        ui.text(t("Local network"), x + 84.0, r.y + 25.0, 24.0, GOLD, true);
        let mut y = r.y + HEADER_H;

        // The name the others will see.
        ui.text(t("Your name"), x, y, 13.0, MUTED, true);
        ui.text_input(50, Rect::new(x, y + LABEL_H, inner, CONTROL_H), &mut config.lan_name, 16);
        let name_ok = valid_username(config.lan_name.trim());
        // The rule is always there, in red when the name breaks it.
        ui.text(
            t("3–16 letters, digits or underscores."),
            x,
            y + LABEL_H + CONTROL_H + 6.0,
            HINT,
            if name_ok { MUTED } else { ALERT },
            false,
        );
        y += LABEL_H + CONTROL_H + 6.0 + HINT + 20.0;

        // Host.
        let host_r = Rect::new(x, y, inner, 44.0);
        match &hosting_line {
            None => {
                let clicked = if name_ok {
                    ui.primary_button(host_r, t("Host a game on this computer"))
                } else {
                    ui.button(host_r, t("Host a game on this computer"), false)
                };
                if clicked {
                    action = LanAction::Host(config.lan_name.trim().to_string());
                }
            }
            Some(line) => {
                ui.button(host_r, t("You are hosting a game"), false);
                ui.text_centered(line, host_r.x + host_r.w / 2.0, y + 52.0, 13.0, CREAM, false);
                y += 26.0;
            }
        }
        y += 44.0 + if two { 20.0 } else { 28.0 };

        // The code of the game to join: four digits, from its host's screen
        // (who is on the network sees the games, who has the code comes in).
        ui.text(t("Game code"), x, y, 13.0, MUTED, true);
        let code_r = Rect::new(x, y + LABEL_H, CODE_W, CONTROL_H);
        let code_enter = ui.text_input(52, code_r, &mut self.code, 4);
        self.code.retain(|c| c.is_ascii_digit());
        if self.code.is_empty() && ui.focus != Some(52) {
            let size = (CONTROL_H * 0.5).clamp(12.0, 18.0);
            let ty = code_r.y + (CONTROL_H - size) / 2.0;
            let faint = Color::new(MUTED.r, MUTED.g, MUTED.b, 0.6);
            ui.text("0000", code_r.x + 8.0, ty, size, faint, false);
        }
        let hint_h = code_hint.len() as f32 * (HINT + 3.0) - 3.0;
        let mut hy = code_r.y + (CONTROL_H - hint_h) / 2.0;
        for line in &code_hint {
            ui.text(line, code_r.x + CODE_W + 12.0, hy, HINT, MUTED, false);
            hy += HINT + 3.0;
        }
        let code_ok = self.code.len() == 4;
        y += LABEL_H + CONTROL_H + 20.0;
        let left_y = y;

        // Games found (on a phone, in the right column).
        let (x, mut y, inner) =
            if two { (x + inner + 28.0, r.y + HEADER_H, inner) } else { (x, y, inner) };
        ui.text(t("Games on your network"), x, y, 15.0, GOLD, true);
        let listening = self.discovery.listening();
        if listening {
            crate::ui::spinner(vec2(x + inner - 10.0, y + 8.0), 6.0, GOLD);
        }
        y += 15.0 + 12.0;
        let list = Rect::new(x, y, inner, list_h);
        rrect(list, 8.0, Color::new(0.0, 0.0, 0.0, 0.22));
        rrect_lines(list, 8.0, 1.0, Color::new(BORDER.r, BORDER.g, BORDER.b, 0.55));
        let games = self.discovery.games.clone();
        if games.is_empty() {
            // Empty: a muted icon and one line, in the middle of the box.
            let c = vec2(list.x + list.w / 2.0, list.y + list.h / 2.0);
            let tall = list.h > 80.0;
            if tall {
                crate::icons::draw(Icon::Network, vec2(c.x, c.y - 16.0), 26.0, MUTED);
            }
            let ty = if tall { c.y + 6.0 } else { c.y - 7.0 };
            if listening {
                // The dots move; the words stay put.
                let text = t("Looking for games");
                let tw = ui.text_size(text, 14.0, false).x;
                let dots_w = ui.text_size("...", 14.0, false).x;
                let tx = c.x - (tw + dots_w) / 2.0;
                ui.text(text, tx, ty, 14.0, MUTED, false);
                let n = ((get_time() * 2.0) as usize) % 4;
                ui.text(&".".repeat(n), tx + tw, ty, 14.0, MUTED, false);
            } else {
                let lines = ui.wrap(
                    t("Can't listen for games here: join by address below."),
                    list.w - 32.0,
                    14.0,
                );
                for (k, line) in lines.iter().enumerate() {
                    ui.text_centered(line, c.x, ty + k as f32 * 18.0, 14.0, MUTED, false);
                }
            }
        }
        let games_area = Rect::new(list.x, list.y + 6.0, list.w, list.h - 12.0);
        let mut view = ui.list_begin(games_area, &mut self.first, games.len(), ROW_H);
        // (On a darker box of its own: no fades into the panel.)
        view.fades = false;
        let scrolls = view.scrolls();
        for k in view.rows() {
            let g = &games[k];
            let row = Rect::new(
                list.x + 6.0,
                view.y(k),
                list.w - if scrolls { 20.0 } else { 12.0 },
                ROW_H - 4.0,
            );
            let lit = ui.hover_anim(row, ui.hovering(row));
            rrect(row, 6.0, Color::new(1.0, 0.9, 0.7, 0.04 + 0.04 * lit));
            crate::icons::draw(Icon::Table, vec2(row.x + 22.0, row.y + row.h / 2.0), 20.0, CREAM);
            let button = Rect::new(row.x + row.w - 96.0, row.y + (row.h - 32.0) / 2.0, 88.0, 32.0);
            let name = ui.ellipsize(
                &tw("{host}'s game", &[("host", &g.host)]),
                button.x - row.x - 56.0,
                15.0,
            );
            ui.text(&name, row.x + 44.0, row.y + 6.0, 15.0, CREAM, true);
            ui.text(&g.address.to_string(), row.x + 44.0, row.y + 25.0, 12.0, MUTED, false);
            if ui.button(button, t("Join"), name_ok && code_ok) {
                action =
                    LanAction::Join(g.url(), config.lan_name.trim().to_string(), self.code.clone());
            }
        }
        ui.scroll_end(view, &mut self.first);
        y = list.y + list.h + 20.0;
        // (Two columns: the address back on the left, under hosting.)
        let x = if two { r.x + PAD } else { x };
        if two {
            y = left_y;
        }

        // By address.
        ui.text(t("Or join by address"), x, y, 13.0, MUTED, true);
        let input = Rect::new(x, y + LABEL_H, inner - 112.0, CONTROL_H);
        let enter = ui.text_input(51, input, &mut self.address, 60);
        if self.address.is_empty() && ui.focus != Some(51) {
            let size = (CONTROL_H * 0.5).clamp(12.0, 18.0);
            let ty = input.y + (CONTROL_H - size) / 2.0;
            ui.text(
                "192.168.0.10",
                input.x + 8.0,
                ty,
                size,
                Color::new(MUTED.r, MUTED.g, MUTED.b, 0.6),
                false,
            );
        }
        let can = name_ok && code_ok && !self.address.trim().is_empty();
        let join = Rect::new(x + inner - 100.0, y + LABEL_H, 100.0, CONTROL_H);
        if (ui.button(join, t("Join"), can) || enter || code_enter) && can {
            action = LanAction::Join(
                address_url(&self.address),
                config.lan_name.trim().to_string(),
                self.code.clone(),
            );
        }
        y += LABEL_H + CONTROL_H + 12.0;
        for (k, line) in note_lines.iter().enumerate() {
            ui.text(line, x, y + k as f32 * (HINT + 3.0), HINT, note_color, false);
        }
        action
    }
}

/// "192.168.0.10" or "192.168.0.10:47879" → a WebSocket URL.
fn address_url(address: &str) -> String {
    let a = address.trim();
    // (Whatever was pasted in front or after: "http://…/".)
    let a = a.split_once("://").map_or(a, |(_, rest)| rest);
    let a = a.trim_end_matches('/').trim_end_matches("/ws").trim_end_matches('/');
    if a.contains(':') {
        format!("ws://{a}/ws")
    } else {
        format!("ws://{a}:{}/ws", snook_legend_proto::LAN_GAME_PORT)
    }
}

/// This computer's address on the local network.
pub fn local_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // No packet is sent: connecting a UDP socket only picks the route.
    sock.connect("10.255.255.255:1").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses_become_urls() {
        assert_eq!(super::address_url("10.0.0.2"), "ws://10.0.0.2:47879/ws");
        assert_eq!(super::address_url(" 10.0.0.2:9000 "), "ws://10.0.0.2:9000/ws");
    }
}
