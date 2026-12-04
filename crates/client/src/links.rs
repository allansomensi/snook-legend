//! What a click on a link in a chat does (the lounge's, a game's, a
//! conversation's). Which links light is the server's to say (see
//! [`snook_legend_proto::links`]): the game's own site anywhere, any other
//! only between adult friends and from the staff.
//!
//! The game's own site opens at once (a player's page: their profile, in
//! the game). Any other site asks first, with where it leads in full: a
//! link can say one thing and lead to another.

use std::cell::RefCell;

use macroquad::prelude::*;
use snook_legend_proto::links::{self, Destination};

use crate::i18n::t;
use crate::ui::{self, Ui};

/// The keyboard "focus" the question holds while it is up, so nothing
/// under it takes Esc or Enter (no field has this id).
const FOCUS: u64 = ui::MODAL_FOCUS + 3;

/// How long "Copied." shows on the button (seconds).
const COPIED_SECS: f64 = 1.6;

/// The question about a link: open it, copy it, or leave it.
struct Asking {
    /// Where it opens (always `https://`).
    url: String,
    /// The site, as the player should read it.
    host: String,
    /// Its address has letters of other alphabets (which can look like
    /// ours and lead somewhere else).
    lookalike: bool,
    /// When it was copied.
    copied: Option<f64>,
    /// The field that had the keyboard before (it gets it back).
    focus: Option<u64>,
    /// Held since a frame began with it up.
    held: bool,
}

thread_local! {
    static ASKING: RefCell<Option<Asking>> = const { RefCell::new(None) };
}

/// A click on `link` (as written in a chat line). The game's own site: a
/// player's page gives their name (the caller opens their profile) when
/// `profiles` says the caller can, and any other page opens in the browser
/// at once. Another site: the player is asked first (see [`draw`]).
pub fn open(link: &str, profiles: bool) -> Option<String> {
    match links::destination(link) {
        Some(Destination::Profile(name)) if profiles => return Some(name),
        Some(_) => {
            if let Some(url) = links::url(link) {
                crate::util::open_url(&url);
            }
        }
        None => {
            let found = links::find(link).into_iter().next()?;
            let url = links::url(link)?;
            let lookalike = !found.host.is_ascii();
            ASKING.with(|a| {
                *a.borrow_mut() = Some(Asking {
                    url,
                    host: found.host,
                    lookalike,
                    copied: None,
                    focus: None,
                    held: false,
                });
            });
        }
    }
    None
}

/// The pointer and the buttons as [`Ui::suspend_input`] keeps them.
pub type Held = (Vec2, bool, bool, bool);

/// At the start of a frame: while the question is up, nothing drawn before
/// it takes the pointer or the keyboard. Give what it returns to [`draw`].
pub fn hold(ui: &mut Ui) -> Option<Held> {
    let up = ASKING.with(|a| {
        let mut a = a.borrow_mut();
        let asking = a.as_mut()?;
        if !asking.held {
            asking.held = true;
            asking.focus = ui.focus.filter(|&f| f < ui::MODAL_FOCUS);
        }
        Some(())
    });
    up?;
    // Esc (Android's Back) is the question's.
    let _ = ui::esc_pressed();
    ui.focus = Some(FOCUS);
    ui.wants_keyboard = true;
    Some(ui.suspend_input())
}

/// The question, over everything (call it last, with what [`hold`] gave
/// at the start of the frame).
pub fn draw(ui: &mut Ui, held: Option<Held>) {
    if let Some(saved) = held {
        ui.resume_input(saved);
    }
    if ui.focus == Some(FOCUS) {
        ui.focus = None;
        ui.wants_keyboard = false;
    }
    let Some(mut asking) = ASKING.with(|a| a.borrow_mut().take()) else { return };
    // Asked this very frame (by a click whose release is still under the
    // pointer): it takes the pointer from the next.
    let fresh = held.is_none().then(|| ui.suspend_input());
    let keep = ui.page(ui::PAGE_HEIGHT, |ui| question(ui, &mut asking));
    if let Some(saved) = fresh {
        ui.resume_input(saved);
    }
    if keep {
        ASKING.with(|a| *a.borrow_mut() = Some(asking));
    } else if asking.held {
        // (The field that had the keyboard has it again.)
        ui.focus = asking.focus;
    }
}

/// `host` as the dialog shows it: one too long loses its start, never its
/// end (the end says whose site it is: `accounts.google.com.….evil.io`
/// must not read as Google's).
fn host_end(ui: &Ui, host: &str, width: f32, size: f32) -> String {
    if ui.text_size(host, size, true).x <= width {
        return host.to_string();
    }
    let mut from = 0;
    loop {
        from += host[from..].chars().next().map_or(1, char::len_utf8);
        let cut = format!("…{}", &host[from.min(host.len())..]);
        if from >= host.len() || ui.text_size(&cut, size, true).x <= width {
            return cut;
        }
    }
}

/// The dialog: where the link leads (its site, the whole address), and
/// Copy, Cancel and Open. Whether it stays up.
fn question(ui: &mut Ui, a: &mut Asking) -> bool {
    let (sw, sh) = (ui::vw(), ui::vh());
    let _modal = ui.modal_scope(ui::motion::id("link-question"), 0.5);
    let w = 440.0f32.min(sw - 24.0);
    let room = w - 48.0;
    // The address in full (a very long one cut after three lines).
    let mut address = ui.wrap(&a.url, room, 13.0);
    if address.len() > 3 {
        address.truncate(3);
        let last = format!("{}…", address[2]);
        address[2] = ui.ellipsize(&last, room, 13.0);
    }
    let note =
        ui.wrap(t("It leads out of the game. Open it only if you trust who sent it."), room, 13.5);
    let warning = if a.lookalike {
        ui.wrap(t("Careful: its address has letters that look like others."), room, 13.5)
    } else {
        Vec::new()
    };
    let h = 24.0
        + 24.0
        + 14.0
        + 24.0
        + 6.0
        + address.len() as f32 * 17.0
        + 14.0
        + (note.len() + warning.len()) as f32 * 19.0
        + 22.0
        + 40.0
        + 24.0;
    let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
    ui.block(Rect::new(0.0, 0.0, sw, sh));
    ui.panel(r);
    let cx = sw / 2.0;
    let mut y = r.y + 24.0;
    ui.text_centered(t("Open this link?"), cx, y, 19.0, ui::GOLD, true);
    y += 24.0 + 14.0;
    let host = host_end(ui, &a.host, room, 17.0);
    ui.text_centered(&host, cx, y, 17.0, ui::CREAM, true);
    y += 24.0 + 6.0;
    for line in &address {
        ui.text_centered(line, cx, y, 13.0, ui::MUTED, false);
        y += 17.0;
    }
    y += 14.0;
    for line in &warning {
        ui.text_centered(line, cx, y, 13.5, ui::ALERT, false);
        y += 19.0;
    }
    for line in &note {
        ui.text_centered(line, cx, y, 13.5, ui::CREAM, false);
        y += 19.0;
    }
    let by = r.y + r.h - 24.0 - 40.0;
    let bw = (room - 2.0 * 10.0) / 3.0;
    let copied = a.copied.is_some_and(|at| get_time() - at < COPIED_SECS);
    let copy = if copied { t("Copied.") } else { t("Copy") };
    if ui.button(Rect::new(r.x + 24.0, by, bw, 40.0), copy, true) {
        macroquad::miniquad::window::clipboard_set(&a.url);
        a.copied = Some(get_time());
    }
    if ui.button(Rect::new(r.x + 24.0 + bw + 10.0, by, bw, 40.0), t("Cancel"), true) {
        return false;
    }
    if ui.primary_button(Rect::new(r.x + 24.0 + 2.0 * (bw + 10.0), by, bw, 40.0), t("Open")) {
        crate::util::open_url(&a.url);
        return false;
    }
    !(ui.escape() || ui.dismissed(r))
}
