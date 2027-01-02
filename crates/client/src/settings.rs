//! The settings screen: graphics, game, controls and sound, in tabs. Every
//! tab is laid out the same way: section headings over grouped rows, each
//! row a label (with a short hint where it helps) on the left and its control
//! on the right. The panel is sized to the tab shown, and its top stays put
//! when the tab changes, so the tabs never move under the pointer (the long
//! Controls tab grows downwards from there and scrolls).

use macroquad::prelude::*;

#[allow(unused_imports)]
use crate::paint::{draw_circle, draw_circle_lines, draw_line, draw_rectangle, draw_triangle};

use crate::config::{AimGuide, Config, DEFAULT_SERVER, Quality};
use crate::i18n::{t, tw};
use crate::icons::Icon;
use crate::keys::{self, Action, Bindings, Conflict};
use crate::ui::{ALERT, BORDER, CREAM, Drag, GOLD, MUTED, Ui, mix, motion, rrect, rrect_lines};
use crate::update::{self, Status};
use crate::whatsnew::WhatsNew;

pub enum SettingsAction {
    None,
    Close,
    /// Start the new version that was downloaded.
    Restart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Graphics,
    Game,
    Controls,
    Sound,
}

const TABS: [Tab; 4] = [Tab::Graphics, Tab::Game, Tab::Controls, Tab::Sound];

/// The most anti-aliasing the screen takes: a phone's 4× (its window
/// finds no screen format with 8×).
const MOST_SAMPLES: i32 = if crate::channel::ANDROID { 4 } else { 8 };

/// The Controls tab's sections.
const KEY_SECTIONS: [(&str, &[Action]); 4] = [
    (
        "Aiming and shooting",
        &[Action::AimLeft, Action::AimRight, Action::FineAim, Action::Shoot, Action::BallInHand],
    ),
    (
        "Spin and elevation",
        &[
            Action::SpinUp,
            Action::SpinDown,
            Action::SpinLeft,
            Action::SpinRight,
            Action::ElevationUp,
            Action::ElevationDown,
        ],
    ),
    ("Camera", &[Action::ToggleView, Action::ResetCamera, Action::ZoomIn, Action::ZoomOut]),
    ("Game", &[Action::Replay, Action::Help, Action::Fullscreen]),
];

/// Panel width and its inner padding.
const WIDTH: f32 = 700.0;
const PAD: f32 = 28.0;
/// From the panel's top to the first section (title and tabs).
const HEADER_H: f32 = 112.0;
/// From the last section to the panel's bottom (the buttons).
const FOOTER_H: f32 = 84.0;
/// Space kept around the panel.
const MARGIN: f32 = 8.0;
/// Inside a section's card: padding left and right, above and below each row.
const CARD_PAD: f32 = 16.0;
const ROW_PAD: f32 = 8.0;
const ROW_MIN_H: f32 = 44.0;
/// Between a row's text and its control.
const GUTTER: f32 = 24.0;
const HEADING_H: f32 = 25.0;
const SECTION_GAP: f32 = 16.0;
const LABEL: f32 = 15.0;

#[derive(Default)]
pub struct SettingsScreen {
    /// MSAA when the game started (changes apply after a restart).
    pub startup_msaa: Option<i32>,
    tab: Tab,
    /// The interface size being dragged (applied on release, so the slider
    /// doesn't move under the pointer).
    pending_size: Option<f32>,
    /// The "Advanced" section is open.
    advanced: bool,
    /// How far the rows are scrolled (only when the window is too short).
    scroll: crate::ui::Scroll,
    /// "Reset to defaults" was pressed once, at this time: a second press
    /// within a few seconds resets.
    reset_armed: Option<f64>,
    /// The key slot waiting for a key (Controls tab).
    capture: Option<(Action, usize)>,
    /// A note under an action's keys (what a change did), and since when.
    key_note: Option<(Action, String, f64)>,
    /// An action whose keys just changed because of another one, lit up.
    flash: Option<(Action, f64)>,
    /// Where the key caps were drawn (a click elsewhere stops waiting).
    cap_rects: Vec<Rect>,
    /// The "What's new" dialog, over the settings.
    whats_new: Option<WhatsNew>,
    /// "Restart now" was pressed in the Updates section.
    restart: bool,
    /// What the "Snook Legend" section just copied (the link or the
    /// address), and when: its button says "Copied." for a moment.
    copied: Option<(Copied, f64)>,
}

/// What a button of the "Snook Legend" section copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Copied {
    Link,
    Address,
}

/// How long "Copied." shows on a button (seconds).
const COPIED_SECS: f64 = 1.6;

impl SettingsScreen {
    /// Development aid (`--settings` with SNOOK_LEGEND_SETTINGS_TAB=game): opens on a tab.
    pub fn dev_tab(&mut self) {
        match crate::dev::var("SNOOK_LEGEND_SETTINGS_TAB").as_deref() {
            Some("game") => self.tab = Tab::Game,
            Some("controls") => self.tab = Tab::Controls,
            Some("sound") => self.tab = Tab::Sound,
            _ => {}
        }
        if crate::dev::flag("SNOOK_LEGEND_SETTINGS_ADVANCED") {
            // (At the end of the Game tab: shown scrolled to it.)
            self.advanced = true;
            self.tab = Tab::Game;
            self.scroll.jump_to(f32::MAX);
        }
        // SNOOK_LEGEND_SETTINGS_CAPTURE=shoot: waiting for a key for that action.
        if let Some(a) = crate::dev::var("SNOOK_LEGEND_SETTINGS_CAPTURE")
            .and_then(|code| Action::ALL.into_iter().find(|a| a.code() == code))
        {
            self.capture = Some((a, 0));
        }
        // SNOOK_LEGEND_SETTINGS_NOTE=shoot: a conflict note on that action.
        if let Some(a) = crate::dev::var("SNOOK_LEGEND_SETTINGS_NOTE")
            .and_then(|code| Action::ALL.into_iter().find(|a| a.code() == code))
        {
            self.key_note = Some((
                a,
                tw(
                    "Swapped: {action} is now on {key}.",
                    &[("action", &t(Action::Replay.label())), ("key", &"F5")],
                ),
                f64::MAX / 2.0,
            ));
        }
        if crate::dev::flag("SNOOK_LEGEND_SETTINGS_WHATS_NEW") {
            self.whats_new = Some(WhatsNew::all());
        }
    }

    /// Stops waiting for a key (the settings are closing).
    pub fn stop_capture(&mut self) {
        // (A size being dragged when the settings closed wasn't chosen.)
        self.pending_size = None;
        self.capture = None;
        keys::set_capturing(false);
    }

    /// Waiting for a key: Esc cancels, Backspace or Delete clears the slot,
    /// a key that can be bound is bound (taking it from another action if
    /// needed), a click elsewhere cancels. Returns true when Esc was used.
    fn capture_keys(&mut self, ui: &mut Ui, keys: &mut Bindings) -> bool {
        let last_caps = std::mem::take(&mut self.cap_rects);
        let Some((action, slot)) = self.capture else { return false };
        let now = get_time();
        if is_key_pressed(KeyCode::Escape) {
            self.capture = None;
            return true;
        }
        let pressed = get_keys_pressed();
        let key = if is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::Delete) {
            Some(None)
        } else {
            // Several keys in one frame: the one that can be bound.
            let mut list: Vec<KeyCode> =
                pressed.iter().copied().filter(|k| keys::bindable(*k)).collect();
            list.sort_by_key(|k| *k as u32);
            list.first().map(|k| Some(*k))
        };
        match key {
            Some(key) => {
                let conflict = keys.bind(action, slot, key);
                self.capture = None;
                self.key_note = match conflict {
                    Conflict::None => None,
                    Conflict::Swapped { other, given } => {
                        self.flash = Some((other, now));
                        let name = t(other.label());
                        let text = match given {
                            Some(g) => tw(
                                "Swapped: {action} is now on {key}.",
                                &[("action", &name), ("key", &keys::key_label(g))],
                            ),
                            None if keys.get(other).iter().all(Option::is_none) => tw(
                                "Taken from {action}, which now has no key.",
                                &[("action", &name)],
                            ),
                            None => tw("Taken from {action}.", &[("action", &name)]),
                        };
                        Some((action, text, now))
                    }
                };
            }
            None if !pressed.is_empty() => {
                self.key_note =
                    Some((action, t("That key can't be used: try another.").into(), now));
            }
            None => {
                if is_mouse_button_pressed(MouseButton::Left)
                    && !last_caps.iter().any(|r| r.contains(ui.mouse()))
                {
                    self.capture = None;
                }
            }
        }
        false
    }

    pub fn draw(&mut self, ui: &mut Ui, config: &mut Config, in_match: bool) -> SettingsAction {
        let sw = crate::ui::vw();
        let sh = crate::ui::vh();
        let startup_msaa = *self.startup_msaa.get_or_insert(config.msaa);
        let advanced = self.advanced;
        // "What's new" is over the settings: nothing under it reacts.
        let dialog =
            (self.whats_new.is_some() || crate::avatars::is_open() || crate::languages::is_open())
                .then(|| ui.suspend_input());
        // Setting a key when the frame began: a press elsewhere only stops it.
        let was_capturing = self.capture.is_some();
        let esc_used = dialog.is_none() && self.capture_keys(ui, &mut config.keys);
        let _modal = ui.modal_scope(crate::ui::motion::id("settings"), 0.5);

        let w = WIDTH.min(sw - 2.0 * MARGIN);
        let inner = w - 2.0 * PAD;
        // Measure every tab (with "Advanced" open): the tallest one fixes
        // where the panel's top is, so neither changing tabs nor opening that
        // section moves it. The tab shown sets the panel's height. The
        // Controls tab, much longer, takes the room below that top and
        // scrolls.
        let mut tallest = 0.0f32;
        for tab in TABS.into_iter().filter(|t| *t != Tab::Controls) {
            let mut rows = Rows::measure(inner);
            self.rows(tab, ui, config, in_match, startup_msaa, true, &mut rows);
            tallest = tallest.max(rows.finish());
        }
        let mut rows = Rows::measure(inner);
        self.rows(self.tab, ui, config, in_match, startup_msaa, advanced, &mut rows);
        let content = rows.finish();
        let cards = rows.cards;
        let room = (sh - 2.0 * MARGIN - HEADER_H - FOOTER_H).max(80.0);
        let top = ((sh - HEADER_H - FOOTER_H - tallest.min(room)) / 2.0).max(MARGIN);
        let room = if self.tab == Tab::Controls {
            (sh - MARGIN - top - HEADER_H - FOOTER_H).max(80.0)
        } else {
            room
        };
        // Another tab taller or shorter: the panel grows or shrinks to it.
        let fits = content <= room;
        let body_h = ui.glide(motion::id("settings-body"), content.min(room), 16.0);
        let r = Rect::new((sw - w) / 2.0, top, w, HEADER_H + body_h + FOOTER_H);
        ui.panel(r);
        let x = r.x + PAD;

        // Title.
        crate::icons::draw(Icon::Gear, vec2(x + 13.0, r.y + 33.0), 26.0, GOLD);
        ui.text(t("Settings"), x + 38.0, r.y + 20.0, 24.0, GOLD, true);

        // Tabs.
        // A touch screen has no keys to change: no Controls tab.
        let tabs: Vec<_> = [
            (Tab::Graphics, Icon::Monitor, t("Graphics")),
            (Tab::Game, Icon::Sliders, t("Game")),
            (Tab::Controls, Icon::Mouse, t("Controls")),
            (Tab::Sound, Icon::Speaker, t("Sound")),
        ]
        .into_iter()
        .filter(|(tab, _, _)| *tab != Tab::Controls || !crate::touch::enabled())
        .collect();
        let tab_w = (inner - 8.0 * (tabs.len() - 1) as f32) / tabs.len() as f32;
        for (k, (tab, icon, label)) in tabs.into_iter().enumerate() {
            let tr = Rect::new(x + k as f32 * (tab_w + 8.0), r.y + 60.0, tab_w, 34.0);
            if ui.tab_with_icon(tr, icon, label, self.tab == tab) && self.tab != tab {
                self.tab = tab;
                self.scroll.reset();
                self.capture = None;
            }
        }

        // The rows, scrolled when the window is too short for them: rows
        // cut by the edges are clipped there and fade into the panel, and
        // the parts out of sight take no clicks.
        let body = Rect::new(x, r.y + HEADER_H, inner, body_h);
        // Another tab slides in from its side.
        let index = TABS.iter().position(|t| *t == self.tab).unwrap_or(0);
        let fx = ui.switch_in(motion::id("settings-tab"), index as i64, 16.0);
        let mut view = ui.scroll_begin(
            Rect::new(body.x - 4.0, body.y, body.w + 8.0, body.h),
            &mut self.scroll,
            content,
        );
        view.track = Rect::new(r.x + r.w - 15.0, body.y, 4.0, body.h);
        // (While the panel grows to a tab that fits, it doesn't scroll.)
        view.bar = !fits;
        let mut rows = Rows::draw(body, view.offset, cards);
        let tab = self.tab;
        self.rows(tab, ui, config, in_match, startup_msaa, advanced, &mut rows);
        ui.scroll_end(view, &mut self.scroll);
        ui.pop_fx(fx);

        // Buttons. On the Controls tab, the reset is for the keys only.
        let by = r.y + r.h - 22.0 - 40.0;
        let armed = self.reset_armed.is_some_and(|at| get_time() - at < 4.0);
        let (ask, idle) = if self.tab == Tab::Controls {
            (t("Reset every key?"), t("Reset all keys"))
        } else {
            (t("Reset everything?"), t("Reset to defaults"))
        };
        let reset_label = if armed { ask } else { idle };
        // As wide as the longer of its two labels, so it doesn't jump.
        let reset_w = [ask, idle]
            .iter()
            .map(|l| ui.text_size(l, 17.0, true).x + 40.0)
            .fold(190.0, f32::max)
            .min(280.0);
        let reset = Rect::new(x, by, reset_w, 40.0);
        let nothing_to_reset = self.tab == Tab::Controls && config.keys == Bindings::default();
        let pressed = ui.button(reset, reset_label, !nothing_to_reset);
        if armed {
            rrect_lines(reset, 6.0, 1.6, ALERT);
        }
        if pressed {
            if armed {
                self.reset_armed = None;
                if self.tab == Tab::Controls {
                    config.keys = Bindings::default();
                    self.key_note = None;
                    self.capture = None;
                } else {
                    reset_defaults(config);
                }
            } else {
                self.reset_armed = Some(get_time());
            }
        } else if !armed {
            self.reset_armed = None;
        }
        if armed && ui.hovering(reset) {
            let tip = if self.tab == Tab::Controls {
                t("Click again to put every key back")
            } else {
                t("Click again to reset every setting")
            };
            ui.tooltip(tip, reset);
        }
        let mut action = SettingsAction::None;
        // A press on the dimmed screen around the settings is Done too (not
        // while a key is being set: that press only stops it).
        if ui.primary_button(Rect::new(x + inner - 190.0, by, 190.0, 40.0), t("Done"))
            || (ui.escape() && !esc_used && dialog.is_none())
            || (dialog.is_none() && !was_capturing && ui.dismissed(r))
        {
            if config.server.trim().is_empty() {
                config.server = DEFAULT_SERVER.into();
            }
            config.server = config.server.trim().to_string();
            self.stop_capture();
            action = SettingsAction::Close;
        }
        if std::mem::take(&mut self.restart) {
            action = SettingsAction::Restart;
        }
        if let Some(saved) = dialog {
            ui.resume_input(saved);
            if self.whats_new.as_mut().is_some_and(|w| w.draw(ui)) {
                self.whats_new = None;
            }
            // The chosen picture is saved (and sent to the account) by the game.
            crate::avatars::draw_picker(ui);
            if let Some(lang) = crate::languages::draw_picker(ui, config.language) {
                config.language = lang;
            }
        }
        keys::set_capturing(self.capture.is_some());
        action
    }

    /// The rows of `tab`. Measuring and drawing share this code: while
    /// measuring, no row hands out a control, so nothing changes.
    #[allow(clippy::too_many_arguments)]
    fn rows(
        &mut self,
        tab: Tab,
        ui: &mut Ui,
        config: &mut Config,
        in_match: bool,
        startup_msaa: i32,
        advanced: bool,
        rows: &mut Rows,
    ) {
        match tab {
            Tab::Graphics => {
                rows.heading(ui, t("Quality"), None);
                let hint = match config.quality {
                    Quality::Low => "For old or very slow computers.",
                    Quality::Medium => "Balanced: smooth on most laptops.",
                    Quality::High => "Soft shadows from every lamp, glossy halls, halos.",
                    Quality::Ultra => {
                        "Everything, with reflections in polished floors: for gaming PCs."
                    }
                };
                if let Some((_, c)) =
                    rows.row(ui, t("Graphics quality"), t(hint), Control::Wide(32.0))
                {
                    let labels: Vec<&str> = Quality::ALL.iter().map(|q| t(q.name())).collect();
                    let sel = Quality::ALL.iter().position(|q| *q == config.quality).unwrap_or(0);
                    if let Some(i) = ui.segmented(c, &labels, sel)
                        && Quality::ALL[i] != config.quality
                    {
                        config.quality = Quality::ALL[i];
                        config.msaa = config.quality.default_msaa().min(MOST_SAMPLES);
                    }
                }
                // (A phone's: a computer draws as its screen does.)
                if config.quality == Quality::Low
                    && (crate::channel::ANDROID || crate::touch::enabled())
                    && let Some((_, c)) = rows.row(
                        ui,
                        t("Frames per second"),
                        t("60 is smoother: the table gets less sharp if the phone can't keep up. 30 saves battery."),
                        Control::Wide(32.0),
                    )
                    && let Some(i) = ui.segmented(c, &["30", "60"], config.low_at_60 as usize)
                {
                    config.low_at_60 = i == 1;
                }
                let restart = config.msaa != startup_msaa;
                let hint = if restart {
                    t("Restart the game to apply this change.")
                } else {
                    t("Smooths the jagged edges of lines and balls.")
                };
                let color = if restart { ALERT } else { MUTED };
                if let Some((_, c)) = rows.row_ex(
                    ui,
                    t("Anti-aliasing"),
                    hint,
                    color,
                    Control::Wide(32.0),
                    true,
                    false,
                ) {
                    // (A phone's screen takes 4× at most.)
                    let all = [(1, t("Off")), (2, "2×"), (4, "4×"), (8, "8×")];
                    let levels: Vec<(i32, &str)> =
                        all.into_iter().filter(|(n, _)| *n <= MOST_SAMPLES).collect();
                    let labels: Vec<&str> = levels.iter().map(|(_, l)| *l).collect();
                    let sel = levels.iter().position(|(n, _)| *n == config.msaa).unwrap_or(0);
                    if let Some(i) = ui.segmented(c, &labels, sel) {
                        config.msaa = levels[i].0;
                    }
                }

                rows.heading(ui, t("Display"), None);
                // (A phone's game is always full screen.)
                if !crate::touch::enabled() {
                    let hint = match config.keys.short(Action::Fullscreen) {
                        "" => String::new(),
                        key => tw("Also with {key}.", &[("key", &key)]),
                    };
                    if switch_row(rows, ui, t("Full screen"), &hint, &mut config.fullscreen) {
                        set_fullscreen(config.fullscreen);
                    }
                }
                let size = self.pending_size.unwrap_or(config.ui_size);
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Interface size"),
                    t("Text, buttons and panels."),
                    Control::Wide(24.0),
                ) {
                    let value = format!("{:.0}%", size * 100.0);
                    // A touch screen's interface is as large as the screens
                    // fit already: it can only be made smaller.
                    let largest = if crate::touch::enabled() { 1.0 } else { 1.5 };
                    let (v, released) = slider(ui, 73, c, size.min(largest), 0.7, largest, &value);
                    // Applied when the slider is let go, so it doesn't move
                    // under the pointer.
                    if released {
                        config.ui_size = (v * 20.0).round() / 20.0;
                        self.pending_size = None;
                    } else if v != size || self.pending_size.is_some() {
                        self.pending_size = Some((v * 20.0).round() / 20.0);
                    }
                }
                switch_row(
                    rows,
                    ui,
                    t("Vignette"),
                    t("Darkens the edges of the picture, like a film."),
                    &mut config.vignette,
                );
                switch_row(
                    rows,
                    ui,
                    t("Dark room"),
                    t("A spotlight on the table, the room in shadow."),
                    &mut config.focused_scene,
                );
                switch_row(
                    rows,
                    ui,
                    t("Shadows"),
                    t("The shadows of the balls and of the cue on the table."),
                    &mut config.shadows,
                );
                switch_row(
                    rows,
                    ui,
                    t("Show FPS"),
                    t("Frames per second, in a corner of the screen."),
                    &mut config.show_fps,
                );
                switch_row(
                    rows,
                    ui,
                    t("Show ping"),
                    t("Your connection's delay, in online games."),
                    &mut config.show_ping,
                );
            }
            Tab::Game => {
                rows.heading(ui, t("General"), None);
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Rules of your games"),
                    t("The switch on the main menu: online, against the computer and two players. Each of the rules has its own rating."),
                    Control::Wide(38.0),
                ) && let Some(rules) = crate::rulesui::switch(ui, c, config.rules(), None)
                {
                    config.rules = Some(rules);
                }
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Profile picture"),
                    t("Shown by your name at the table and in your profile."),
                    Control::Wide(44.0),
                ) {
                    let mine = crate::avatars::mine();
                    crate::avatars::draw(&mine, vec2(c.x + 22.0, c.y + 22.0), 21.0);
                    let b = Rect::new(c.x + 54.0, c.y + 6.0, (c.w - 54.0).min(150.0), 32.0);
                    if ui.button(b, t("Choose…"), true) {
                        crate::avatars::open();
                    }
                }
                if let Some((_, c)) = rows.row(ui, t("Language"), "", Control::Wide(34.0))
                    && crate::languages::field(ui, c, config.language)
                {
                    crate::languages::open();
                }

                switch_row(
                    rows,
                    ui,
                    t("Opponents' remarks"),
                    t("The computer opponents comment on the game in speech bubbles."),
                    &mut config.opponent_talk,
                );
                switch_row(
                    rows,
                    ui,
                    t("Focus mode"),
                    t(
                        "No invitations while you play: they are turned away until the game is over.",
                    ),
                    &mut config.focus_mode,
                );
                switch_row(
                    rows,
                    ui,
                    t("Reduce motion"),
                    t("Screens, windows and lists change at once, without sliding or easing."),
                    &mut config.reduce_motion,
                );

                // What the opponent says and sends in online games.
                rows.heading(ui, t("Chat and reactions"), None);
                switch_row(
                    rows,
                    ui,
                    t("Mute the opponent's chat"),
                    t("Their messages in online games are not shown (yours still reach them)."),
                    &mut config.mute_chat,
                );
                switch_row(
                    rows,
                    ui,
                    t("Game events in the chat"),
                    t(
                        "Balls made, fouls and the rest in the chat of online games too. They are always in the game's history, at the top.",
                    ),
                    &mut config.game_events_in_chat,
                );
                switch_row(
                    rows,
                    ui,
                    t("Messages from anyone"),
                    t("Off: only your friends can send you private messages."),
                    &mut config.messages_from_anyone,
                );
                // Whose reactions are shown at the table: one choice for
                // the two settings (everyone's, all but the opponent's, none).
                let sel = match (config.show_reactions, config.hide_reactions) {
                    (false, _) => 2,
                    (true, true) => 1,
                    (true, false) => 0,
                };
                let hint = match sel {
                    0 => t("Everyone's reactions are shown during matches."),
                    1 => t("The reactions they send at the table are not shown."),
                    _ => t("Off: no reactions are shown during matches, from anyone."),
                };
                if let Some((_, c)) = rows.row(ui, t("Reactions"), hint, Control::Wide(32.0)) {
                    let options = [t("All"), t("Hide opponent"), t("Off")];
                    if let Some(i) = ui.segmented(c, &options, sel) {
                        config.show_reactions = i != 2;
                        config.hide_reactions = i == 1;
                    }
                }
                let muted: std::collections::BTreeSet<&String> =
                    config.muted_chat.iter().chain(&config.muted_reactions).collect();
                if !muted.is_empty() {
                    let names: Vec<&str> = muted.iter().map(|n| n.as_str()).collect();
                    let hint = names.join(", ");
                    let label = tw("Players muted from a game: {n}", &[("n", &names.len())]);
                    if let Some((_, c)) = rows.row(ui, &label, &hint, Control::Wide(32.0)) {
                        let b = Rect::new(c.x, c.y, c.w.min(220.0), c.h);
                        if ui.button(b, t("Unmute them all"), true) {
                            config.muted_chat.clear();
                            config.muted_reactions.clear();
                        }
                    }
                }

                rows.heading(ui, t("Aiming"), None);
                let hint = match config.guide {
                    AimGuide::Full => t(
                        "Shows where the object ball and the cue ball go (only in free games and practice).",
                    ),
                    AimGuide::Standard => {
                        t("Shows the contact point; judging the cut is up to you.")
                    }
                    AimGuide::Short => t("Only a short line from the cue ball."),
                    AimGuide::Off => t("No lines on the table: aim by eye, along the cue."),
                };
                if let Some((_, c)) = rows.row(ui, t("Aiming guide"), hint, Control::Wide(32.0)) {
                    let names: Vec<&str> = AimGuide::ALL.iter().map(|g| t(g.name())).collect();
                    let sel = AimGuide::ALL.iter().position(|g| *g == config.guide).unwrap_or(0);
                    if let Some(i) = ui.segmented(c, &names, sel) {
                        config.guide = AimGuide::ALL[i];
                    }
                }
                switch_row(
                    rows,
                    ui,
                    t("Always show the head string"),
                    t(
                        "The line the break is played from, always on the table (off: only while placing the cue ball behind it).",
                    ),
                    &mut config.head_string,
                );
                // VIP: the colour of the aim line and the ghost ball.
                let vip = crate::perks::vip();
                let hint = if vip {
                    t("The colour of your aim line and ghost ball.")
                } else {
                    t("For VIP members: the colour of the aim line and the ghost ball.")
                };
                if let Some((_, c)) =
                    rows.row_ex(ui, t("Aim colour"), hint, MUTED, Control::Wide(30.0), true, true)
                {
                    let n = crate::perks::AIM_COLORS.len();
                    let d = ((c.w - 4.0) / n as f32).min(30.0);
                    for (k, (code, rgb)) in crate::perks::AIM_COLORS.iter().enumerate() {
                        let cell = Rect::new(c.x + k as f32 * d, c.y, d - 4.0, d - 4.0);
                        let center = vec2(cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
                        let chosen = config.aim_color == *code || (k == 0 && !vip);
                        let alpha = if vip || k == 0 { 1.0 } else { 0.35 };
                        let color = Color::from_rgba(rgb[0], rgb[1], rgb[2], (alpha * 255.0) as u8);
                        draw_circle(center.x, center.y, cell.w * 0.36, color);
                        if chosen {
                            draw_circle_lines(center.x, center.y, cell.w * 0.48, 2.0, GOLD);
                        }
                        let hover = ui.hovering(cell);
                        if hover && vip && ui.clicked(cell) {
                            config.aim_color = code.to_string();
                        }
                        if hover && !vip && k > 0 {
                            ui.tooltip(t("For VIP members"), cell);
                        }
                    }
                }
                // (Fine aim with the mouse: Shift and a drag, which a touch
                // screen hasn't.)
                if !crate::touch::enabled()
                    && let Some((_, c)) = rows.row(
                        ui,
                        t("Mouse aim sensitivity"),
                        t("How fast the cue turns with the mouse."),
                        Control::Wide(24.0),
                    )
                {
                    let value = format!("{:.1}×", config.aim_sensitivity);
                    let (v, _) = slider(ui, 72, c, config.aim_sensitivity, 0.3, 2.5, &value);
                    config.aim_sensitivity = v;
                }

                rows.heading(ui, t("Camera"), None);
                switch_row(
                    rows,
                    ui,
                    t("Top view only"),
                    t("The table is always seen from above: no 3D view, no turning."),
                    &mut config.top_view_only,
                );
                // The 3D camera's own settings, idle while it is locked above.
                let free = !config.top_view_only;
                let hint = if free {
                    t("Each game opens with the view you left the last one with.")
                } else {
                    t("Not with the top view only.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("Remember the view"),
                    hint,
                    MUTED,
                    Control::Switch,
                    free,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.remember_view, free);
                }
                let hint = if free {
                    t("Off: it stays where you put it.")
                } else {
                    t("Not with the top view only.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("Camera follows the cue"),
                    hint,
                    MUTED,
                    Control::Switch,
                    free,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.camera_follow, free);
                }
                // Only the cameras that follow the cue pull back (the
                // first-person view does too).
                let follows = (config.camera_follow || config.camera_pov) && free;
                let hint = if follows {
                    t("Camera pulls back to watch each shot")
                } else {
                    t("Only when the camera follows the cue.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("Pull back for shots"),
                    hint,
                    MUTED,
                    Control::Switch,
                    follows,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.shot_camera, follows);
                }
                let hint = if free {
                    t("Low behind the cue, as if you were holding it.")
                } else {
                    t("Not with the top view only.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("First-person view"),
                    hint,
                    MUTED,
                    Control::Switch,
                    free,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.camera_pov, free);
                }
                let hint = if free {
                    t("While the balls roll, the camera cuts between angles like on TV.")
                } else {
                    t("Not with the top view only.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("Broadcast camera in your games"),
                    hint,
                    MUTED,
                    Control::Switch,
                    free,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.tv_own_games, free);
                }
                let hint = if free {
                    t("Broadcast angles for other players' games and replays.")
                } else {
                    t("Not with the top view only.")
                };
                if let Some((row, c)) = rows.row_ex(
                    ui,
                    t("TV camera when watching"),
                    hint,
                    MUTED,
                    Control::Switch,
                    free,
                    true,
                ) {
                    toggle_on_click(ui, row, c, &mut config.tv_camera, free);
                }

                self.updates_rows(ui, config, in_match, rows);
                self.share_rows(ui, rows);

                // The terms, the privacy policy and who made what.
                rows.heading(ui, t("About"), None);
                // The rules of both, a tab each (also by the menu's rules
                // switch and the badge at the table).
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Rules of the game"),
                    t("The Brazilian rule and the official rules, a tab for each."),
                    Control::Wide(32.0),
                ) {
                    let b = Rect::new(c.x + c.w - c.w.min(150.0), c.y, c.w.min(150.0), 32.0);
                    if ui.button(b, t("Open"), true) {
                        self.whats_new = Some(WhatsNew::rules(config.rules()));
                    }
                }
                for (page, hint) in [
                    (
                        crate::legal::Page::Terms,
                        t("Accounts, purchases and refunds, the rules of the online game."),
                    ),
                    (crate::legal::Page::Privacy, t("What the game keeps, and your rights.")),
                ] {
                    if let Some((_, c)) = rows.row(ui, page.label(), hint, Control::Wide(32.0)) {
                        let b = Rect::new(c.x + c.w - c.w.min(150.0), c.y, c.w.min(150.0), 32.0);
                        if ui.button(b, t("Open"), true) {
                            crate::legal::open(&config.server, page);
                        }
                    }
                }
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Credits"),
                    t("Fonts: Inter, DejaVu and Noto (OFL). Icons: Phosphor (MIT). Flags: flag-icons (MIT). Reactions and emoji: Twemoji (CC-BY 4.0). Country names: iso-codes (LGPL-2.1). The game's code is open (MIT)."),
                    Control::Wide(32.0),
                ) {
                    let b = Rect::new(c.x + c.w - c.w.min(150.0), c.y, c.w.min(150.0), 32.0);
                    if ui.button(b, t("Open"), true) {
                        crate::util::open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "#credits"));
                    }
                }

                // The server, out of the way: few players ever change it.
                if !in_match {
                    // Closed, it still says when another server is in use.
                    let custom = config.server.trim() != DEFAULT_SERVER;
                    let note = if custom { t("Custom server") } else { "" };
                    if rows.heading(ui, t("Advanced"), Some((advanced, note))) {
                        self.advanced = !advanced;
                    }
                    if advanced
                        && let Some((_, c)) = rows.row(
                            ui,
                            t("Game server"),
                            t("Change it only to play on another server."),
                            Control::Wide(32.0),
                        )
                    {
                        let input = Rect::new(c.x, c.y, c.w - 40.0, c.h);
                        ui.text_input(71, input, &mut config.server, 200);
                        let default = config.server.trim() == DEFAULT_SERVER;
                        if ui.icon_button(
                            Rect::new(c.x + c.w - 32.0, c.y, 32.0, 32.0),
                            Icon::Refresh,
                            t("Use default"),
                            !default,
                        ) {
                            config.server = DEFAULT_SERVER.into();
                        }
                    }
                }
            }
            Tab::Controls => {
                for (heading, actions) in KEY_SECTIONS {
                    rows.heading(ui, t(heading), None);
                    for action in actions {
                        self.key_row(rows, ui, &mut config.keys, *action);
                    }
                }
                rows.heading(ui, t("Fixed keys"), None);
                for (label, key) in [
                    (t("Menu, back and cancel"), KeyCode::Escape),
                    (t("Confirm (forms, the cue ball in hand)"), KeyCode::Enter),
                ] {
                    if let Some((_, c)) = rows.row(ui, label, "", Control::Keys) {
                        let cap = Rect::new(c.x, c.y, (c.w - 46.0) / 2.0, c.h);
                        let name = if key == KeyCode::Escape { "Esc" } else { "Enter" };
                        key_cap(ui, cap, name, false, false);
                        if ui.hovering(cap) {
                            ui.tooltip(t("This key can't be changed."), cap);
                        }
                    }
                }
                // A game controller: whether one is there, and its buttons.
                rows.heading(ui, t("Game controller"), None);
                let connected = crate::gamepad::connected();
                let status = if connected {
                    crate::gamepad::name().unwrap_or_else(|| t("Controller connected").to_string())
                } else {
                    t("No controller connected").to_string()
                };
                let hint = t(
                    "Xbox, PlayStation and Switch Pro controllers work: connect one to play with it. In the menus, the d-pad moves, A chooses and B goes back.",
                );
                if let Some((_, c)) = rows.row(ui, &status, hint, Control::Switch) {
                    let at = vec2(c.x + c.w - 14.0, c.y + c.h / 2.0);
                    let color = if connected { crate::dm::ONLINE } else { MUTED };
                    crate::icons::draw(Icon::GameController, at, 22.0, color);
                }
                for (label, what) in crate::hud::pad_controls_list(false) {
                    rows.row(ui, label, &what, Control::Switch);
                }
            }
            Tab::Sound => {
                rows.heading(ui, t("Sound"), None);
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Volume"),
                    t("The cue, the balls, the cushions and the pockets."),
                    Control::Wide(24.0),
                ) {
                    let value = format!("{:.0}%", config.volume * 100.0);
                    let (v, _) = slider(ui, 70, c, config.volume, 0.0, 1.0, &value);
                    config.volume = v;
                }
                if let Some((_, c)) = rows.row(
                    ui,
                    t("Hall ambience"),
                    t("The fire, the water, the wind: each hall has its own sound."),
                    Control::Wide(24.0),
                ) {
                    let value = format!("{:.0}%", config.ambience * 100.0);
                    let (v, _) = slider(ui, 74, c, config.ambience, 0.0, 1.0, &value);
                    config.ambience = v;
                }
                switch_row(
                    rows,
                    ui,
                    t("Interface sounds"),
                    t("A click when you press buttons, tabs and windows."),
                    &mut config.interface_sounds,
                );

                rows.heading(ui, t("Notifications"), None);
                switch_row(
                    rows,
                    ui,
                    t("System notifications"),
                    t("Invites, friends coming online and games starting, while you're away."),
                    &mut config.desktop_notifications,
                );
                // The phone's alarms bring them: a computer has none.
                if crate::touch::enabled() {
                    switch_row(
                        rows,
                        ui,
                        t("Reminders"),
                        t(
                            "With the game closed, at most one a day: your streak about to end, the weekly cup about to start.",
                        ),
                        &mut config.reminders,
                    );
                }
            }
        }
    }
}

impl SettingsScreen {
    /// An action's row on the Controls tab: its two keys (click one to
    /// change it) and a button back to the defaults.
    fn key_row(&mut self, rows: &mut Rows, ui: &mut Ui, keys: &mut Bindings, action: Action) {
        let now = get_time();
        let waiting = self.capture.filter(|(a, _)| *a == action).map(|(_, s)| s);
        let note = self
            .key_note
            .as_ref()
            .filter(|(a, _, at)| *a == action && now - at < 6.0)
            .map(|(_, n, _)| n.clone());
        let (hint, color) = match (&note, waiting) {
            (Some(n), _) => (n.as_str(), GOLD),
            (None, Some(_)) => (t("Press a key · Esc cancels · Backspace clears"), GOLD),
            (None, None) => ("", MUTED),
        };
        let Some((row, c)) =
            rows.row_ex(ui, t(action.label()), hint, color, Control::Keys, true, false)
        else {
            return;
        };
        if let Some((a, at)) = self.flash
            && a == action
            && now - at < 2.0
        {
            let k = (1.0 - (now - at) / 2.0) as f32;
            rrect(
                Rect::new(row.x + 3.0, row.y + 3.0, row.w - 6.0, row.h - 6.0),
                6.0,
                Color::new(GOLD.r, GOLD.g, GOLD.b, 0.14 * k),
            );
        }
        let reset = Rect::new(c.x + c.w - 30.0, c.y, 30.0, 30.0);
        let cap_w = (c.w - 46.0) / 2.0;
        let slots = keys.get(action);
        for (slot, key) in slots.into_iter().enumerate() {
            let r = Rect::new(c.x + slot as f32 * (cap_w + 8.0), c.y, cap_w, c.h);
            self.cap_rects.push(r);
            let on = waiting == Some(slot);
            let label = match key {
                _ if on => t("Press a key…"),
                Some(k) => keys::key_label(k),
                None => "—",
            };
            if key_cap(ui, r, label, on, true) {
                self.capture = if on { None } else { Some((action, slot)) };
                self.key_note = None;
                ui.focus = None;
            }
            if !on && ui.hovering(r) {
                let tip =
                    if key.is_some() { t("Click to change") } else { t("Click to add a key") };
                ui.tooltip(tip, r);
            }
        }
        let defaults = Bindings::default().label(action);
        let tip = if defaults.is_empty() {
            t("Back to no key").to_string()
        } else {
            tw("Back to {keys}", &[("keys", &defaults)])
        };
        if ui.icon_button(reset, Icon::Refresh, &tip, !keys.is_default(action)) {
            keys.reset(action);
            self.key_note = None;
            if self.capture.is_some_and(|(a, _)| a == action) {
                self.capture = None;
            }
        }
    }

    /// The Updates section (Game tab): automatic updates, this version,
    /// what the updater is doing, and "What's new".
    /// Rate the game (where it came from a store), share it, write to
    /// support: the ways a player helps it along.
    fn share_rows(&mut self, ui: &mut Ui, rows: &mut Rows) {
        rows.heading(ui, "Snook Legend", None);
        let copied =
            |what| self.copied.is_some_and(|(w, at)| w == what && get_time() - at < COPIED_SECS);
        let (link_copied, address_copied) = (copied(Copied::Link), copied(Copied::Address));
        let right = |c: Rect| Rect::new(c.x + c.w - c.w.min(150.0), c.y, c.w.min(150.0), 32.0);
        if let Some(store) = crate::share::store()
            && let Some((_, c)) = rows.row(
                ui,
                t("Rate the game"),
                &tw(
                    "On {store}: your stars and a few words help other players find it.",
                    &[("store", &store)],
                ),
                Control::Wide(32.0),
            )
            && ui.button(right(c), t("Rate"), true)
        {
            crate::share::rate();
        }
        if let Some((_, c)) = rows.row(
            ui,
            t("Share the game"),
            t("Send a friend the link: phones and computers play together."),
            Control::Wide(32.0),
        ) {
            let label = if crate::share::shares_natively() {
                t("Share")
            } else if link_copied {
                t("Copied.")
            } else {
                t("Copy link")
            };
            if ui.button(right(c), label, true) {
                crate::share::share();
                if !crate::share::shares_natively() {
                    self.copied = Some((Copied::Link, get_time()));
                }
            }
        }
        if let Some((_, c)) = rows.row(
            ui,
            t("Send feedback"),
            &tw(
                "A bug, an idea, something you'd change: write to {address}, which reaches the person who makes the game.",
                &[("address", &crate::share::SUPPORT)],
            ),
            Control::Wide(32.0),
        ) {
            let half = (c.w - 8.0) / 2.0;
            let copy = if address_copied { t("Copied.") } else { t("Copy") };
            if ui.button(Rect::new(c.x, c.y, half, c.h), copy, true) {
                crate::share::copy_address();
                self.copied = Some((Copied::Address, get_time()));
            }
            if ui.button(Rect::new(c.x + half + 8.0, c.y, half, c.h), t("Write"), true) {
                crate::share::write();
            }
        }
    }

    fn updates_rows(&mut self, ui: &mut Ui, config: &mut Config, in_match: bool, rows: &mut Rows) {
        rows.heading(ui, t("Updates"), None);
        if !update::managed() {
            switch_row(
                rows,
                ui,
                t("Update automatically"),
                t("New versions download in the background and install when you restart."),
                &mut config.auto_update,
            );
        }
        let status = update::status();
        let (line, bad) = update::describe(&status);
        let label = tw("Version {v}", &[("v", &update::VERSION)]);
        let color = if bad { ALERT } else { MUTED };
        let Some((_, c)) = rows.row_ex(ui, &label, &line, color, Control::Wide(32.0), true, false)
        else {
            return;
        };
        let half = (c.w - 8.0) / 2.0;
        if ui.button(Rect::new(c.x, c.y, half, c.h), t("What's new"), true) {
            self.whats_new = Some(WhatsNew::all());
        }
        let second = Rect::new(c.x + half + 8.0, c.y, half, c.h);
        match status {
            Status::Ready { .. } if !in_match => {
                if ui.primary_button(second, t("Restart now")) {
                    self.restart = true;
                }
            }
            Status::Ready { .. } => {
                ui.button(second, t("Restart now"), false);
                if ui.hovering(second) {
                    ui.tooltip(t("After the game, from the main menu."), second);
                }
            }
            Status::Available { .. } => {
                if ui.button(second, t("Download"), true) {
                    crate::util::open_url(update::RELEASES);
                }
            }
            _ => {
                let can = update::allowed() && !update::busy();
                if ui.button(second, t("Check now"), can) {
                    update::check_now();
                }
            }
        }
    }
}

/// A key on its cap: `label`, waiting for a key (`waiting`, pulsing), or
/// greyed out (`enabled` false: a fixed key). Returns true when clicked.
fn key_cap(ui: &mut Ui, r: Rect, label: &str, waiting: bool, enabled: bool) -> bool {
    ui.block(r);
    let hover = enabled && ui.hovering(r);
    let a = if enabled { 1.0 } else { 0.5 };
    // A key: a darker edge underneath, a slightly lighter face.
    rrect(Rect::new(r.x, r.y + 2.0, r.w, r.h), 6.0, Color::new(0.0, 0.0, 0.0, 0.4 * a));
    let face = if hover || waiting {
        Color::new(0.20, 0.14, 0.09, a)
    } else {
        Color::new(0.13, 0.09, 0.06, a)
    };
    crate::ui::rrect_gradient(r, 6.0, crate::ui::shade(face, 0.06), crate::ui::shade(face, -0.12));
    let edge = if waiting {
        let pulse = ((get_time() * 4.0).sin() * 0.5 + 0.5) as f32;
        Color::new(GOLD.r, GOLD.g, GOLD.b, 0.45 + 0.55 * pulse)
    } else if hover {
        GOLD
    } else {
        Color::new(BORDER.r, BORDER.g, BORDER.b, a)
    };
    rrect_lines(r, 6.0, if waiting { 1.8 } else { 1.2 }, edge);
    let (size, bold, color) = if waiting {
        (13.0, false, GOLD)
    } else if label == "—" {
        (15.0, false, MUTED)
    } else {
        (15.0, true, Color::new(CREAM.r, CREAM.g, CREAM.b, a))
    };
    let (text, size) = ui.fitted(label, size, r.w - 12.0, bold);
    ui.text_centered(&text, r.x + r.w / 2.0, r.y + (r.h - size) / 2.0 - 1.0, size, color, bold);
    enabled && ui.activated(r, hover)
}

/// Everything back to how it was on the first run, except who is playing
/// and the language.
/// Puts every setting back. What is not a setting stays: the names, the
/// session and the server that gave it (without it the session would be
/// taken for the default server's and sent there), the picture, the items
/// in use and the cue's level (as the server last confirmed them), and what
/// the game remembers for the player (the last opponent, notes seen).
fn reset_defaults(config: &mut Config) {
    *config = defaults_keeping(config);
    // (A phone's game is always full screen: its system bars stay hidden.)
    set_fullscreen(config.fullscreen || cfg!(target_os = "android"));
}

fn defaults_keeping(config: &Config) -> Config {
    let keep = config.clone();
    Config {
        player_name: keep.player_name,
        second_player_name: keep.second_player_name,
        lan_name: keep.lan_name,
        username: keep.username,
        token: keep.token,
        token_server: keep.token_server,
        avatar: keep.avatar,
        cloth: keep.cloth,
        cue: keep.cue,
        chalk: keep.chalk,
        balls: keep.balls,
        effect: keep.effect,
        table: keep.table,
        hall: keep.hall,
        cue_level: keep.cue_level,
        difficulty: keep.difficulty,
        opponent: keep.opponent,
        email_offer_declined: keep.email_offer_declined,
        board_seen: keep.board_seen,
        // The first-game pointers were seen: not shown again.
        coached: keep.coached,
        coach_step: keep.coach_step,
        first_game: keep.first_game,
        streak_days: keep.streak_days,
        streak_day: keep.streak_day,
        wins: keep.wins,
        review_day: keep.review_day,
        next_breaker: keep.next_breaker,
        language: keep.language,
        last_version: keep.last_version,
        // A choice of the player's, not a setting to tune.
        rules: keep.rules,
        // Which account the settings are in step with (the reset goes up
        // to it as a change).
        settings_account: keep.settings_account,
        settings_synced_at: keep.settings_synced_at,
        graphics_checked: true,
        ..Config::default()
    }
}

/// What sits at the right of a row.
#[derive(Clone, Copy)]
enum Control {
    /// Fills the controls' column, this tall (choices, sliders, fields).
    Wide(f32),
    /// An on/off switch (the text gets the rest of the row).
    Switch,
    /// Two key caps and a reset button (Controls tab).
    Keys,
}

impl Control {
    /// Its size in rows `w` wide.
    fn size(self, w: f32) -> Vec2 {
        match self {
            Control::Wide(h) => vec2((w * 0.5).min(330.0), h),
            Control::Switch => vec2(44.0, 24.0),
            Control::Keys => vec2((w * 0.5).min(330.0), 30.0),
        }
    }
}

/// Lays out a tab: section headings, each over a card of rows. The same
/// calls measure the tab (nothing drawn, no control handed out) and then
/// draw it, so the panel can be sized before anything inside it is drawn.
struct Rows {
    x: f32,
    w: f32,
    y: f32,
    /// Where the rows start (to work out the height).
    y0: f32,
    drawing: bool,
    /// The band in sight (the rows scroll): rows out of it are skipped.
    clip: (f32, f32),
    /// The height of each section's card: recorded while measuring, used
    /// to draw the card before its rows.
    cards: Vec<f32>,
    /// Where the current section's card starts, and its index.
    card_top: Option<f32>,
    section: usize,
    /// Rows so far in the current section (a rule goes between rows).
    in_section: usize,
}

impl Rows {
    fn measure(w: f32) -> Rows {
        Rows {
            x: 0.0,
            w,
            y: 0.0,
            y0: 0.0,
            drawing: false,
            clip: (f32::MIN, f32::MAX),
            cards: Vec::new(),
            card_top: None,
            section: 0,
            in_section: 0,
        }
    }

    fn draw(body: Rect, scroll: f32, cards: Vec<f32>) -> Rows {
        Rows {
            x: body.x,
            w: body.w,
            y: body.y - scroll,
            y0: body.y - scroll,
            drawing: true,
            clip: (body.y, body.y + body.h),
            cards,
            card_top: None,
            section: 0,
            in_section: 0,
        }
    }

    /// Whether any of this band shows (what is out of sight isn't drawn).
    fn visible(&self, y: f32, h: f32) -> bool {
        y + h > self.clip.0 && y < self.clip.1
    }

    /// Ends the current section's card.
    fn close_card(&mut self) {
        if let Some(top) = self.card_top.take() {
            if !self.drawing {
                self.cards.push(self.y - top);
            }
            self.section += 1;
        }
    }

    /// The height of everything laid out so far.
    fn finish(&mut self) -> f32 {
        self.close_card();
        self.y - self.y0
    }

    /// A section heading. `fold`: the section can be opened and closed (it
    /// is open when `Some((true, _))`), with a note shown beside the heading
    /// while it is closed; returns true when the heading is clicked.
    fn heading(&mut self, ui: &mut Ui, text: &str, fold: Option<(bool, &str)>) -> bool {
        self.close_card();
        if self.section > 0 {
            self.y += SECTION_GAP;
        }
        let mut clicked = false;
        if self.drawing && self.visible(self.y, 16.0) {
            match fold {
                None => ui.text(text, self.x + 2.0, self.y, 15.0, GOLD, true),
                Some((open, note)) => {
                    let tw = ui.text_size(text, 15.0, true).x;
                    let hit = Rect::new(self.x - 6.0, self.y - 5.0, tw + 36.0, 26.0);
                    let hover = ui.hovering(hit);
                    if hover {
                        rrect(hit, 6.0, Color::new(1.0, 0.9, 0.7, 0.06));
                    }
                    ui.block(hit);
                    let color = if hover { GOLD } else { Color::new(GOLD.r, GOLD.g, GOLD.b, 0.85) };
                    ui.text(text, self.x + 2.0, self.y, 15.0, color, true);
                    // A small arrow: pointing right when closed, down when open.
                    let c = vec2(self.x + tw + 16.0, self.y + 8.5);
                    let (a, b, d) = if open {
                        (vec2(-5.0, -3.0), vec2(5.0, -3.0), vec2(0.0, 3.5))
                    } else {
                        (vec2(-3.0, -5.0), vec2(-3.0, 5.0), vec2(3.5, 0.0))
                    };
                    draw_triangle(c + a, c + b, c + d, color);
                    if !open && !note.is_empty() {
                        ui.pill(note, hit.x + hit.w + 6.0, self.y - 0.5, MUTED);
                    }
                    clicked = ui.activated(hit, hover);
                }
            }
        }
        // A closed section has no card under its heading.
        let closed = matches!(fold, Some((false, _)));
        self.y += if closed { 16.0 } else { HEADING_H };
        // The card behind the section's rows.
        self.card_top = Some(self.y);
        if self.drawing
            && let Some(&h) = self.cards.get(self.section)
            && h > 0.0
            && self.visible(self.y, h)
        {
            let card = Rect::new(self.x, self.y, self.w, h);
            rrect(card, 8.0, Color::new(0.0, 0.0, 0.0, 0.22));
            rrect_lines(card, 8.0, 1.0, Color::new(BORDER.r, BORDER.g, BORDER.b, 0.55));
        }
        self.in_section = 0;
        clicked
    }

    /// A row: `label` and `hint` ("" for none) on the left, `control` on
    /// the right. Returns the row and the control's place when it is drawn.
    fn row(
        &mut self,
        ui: &mut Ui,
        label: &str,
        hint: &str,
        control: Control,
    ) -> Option<(Rect, Rect)> {
        self.row_ex(ui, label, hint, MUTED, control, true, false)
    }

    /// [`Rows::row`] with the hint in `hint_color`, greyed out when not
    /// `enabled`, and lit up on hover when the whole row is `clickable`.
    #[allow(clippy::too_many_arguments)]
    fn row_ex(
        &mut self,
        ui: &mut Ui,
        label: &str,
        hint: &str,
        hint_color: Color,
        control: Control,
        enabled: bool,
        clickable: bool,
    ) -> Option<(Rect, Rect)> {
        let hint_size = crate::ui::small_text();
        let size = control.size(self.w);
        let text_w = self.w - 2.0 * CARD_PAD - size.x - GUTTER;
        let label_lines = ui.wrap(label, text_w, LABEL);
        let hint_lines =
            if hint.is_empty() { Vec::new() } else { ui.wrap(hint, text_w, hint_size) };
        let label_h = label_lines.len() as f32 * (LABEL + 4.0) - 4.0;
        let hint_h = if hint_lines.is_empty() {
            0.0
        } else {
            3.0 + hint_lines.len() as f32 * (hint_size + 3.0)
        };
        let text_h = label_h + hint_h;
        let h = (text_h.max(size.y) + 2.0 * ROW_PAD).max(ROW_MIN_H);
        let row = Rect::new(self.x, self.y, self.w, h);
        let first = self.in_section == 0;
        self.y += h;
        self.in_section += 1;
        if !self.drawing || !self.visible(row.y, row.h) {
            return None;
        }
        if !first {
            draw_line(
                row.x + CARD_PAD,
                row.y,
                row.x + row.w - CARD_PAD,
                row.y,
                1.0,
                Color::new(BORDER.r, BORDER.g, BORDER.b, 0.35),
            );
        }
        let lit = ui.hover_anim(row, clickable && enabled && ui.hovering(row));
        if lit > 0.01 {
            rrect(
                Rect::new(row.x + 3.0, row.y + 3.0, row.w - 6.0, row.h - 6.0),
                6.0,
                Color::new(1.0, 0.9, 0.7, 0.05 * lit),
            );
        }
        let fade = |c: Color| if enabled { c } else { Color::new(c.r, c.g, c.b, c.a * 0.5) };
        let mut ty = row.y + (h - text_h) / 2.0;
        for line in &label_lines {
            ui.text(line, row.x + CARD_PAD, ty, LABEL, fade(CREAM), false);
            ty += LABEL + 4.0;
        }
        ty -= 1.0;
        for line in &hint_lines {
            ui.text(line, row.x + CARD_PAD, ty, hint_size, fade(hint_color), false);
            ty += hint_size + 3.0;
        }
        let place = Rect::new(
            row.x + row.w - CARD_PAD - size.x,
            row.y + (h - size.y) / 2.0,
            size.x,
            size.y,
        );
        Some((row, place))
    }
}

/// A row with an on/off switch; clicking anywhere on the row flips it.
fn switch_row(rows: &mut Rows, ui: &mut Ui, label: &str, hint: &str, value: &mut bool) -> bool {
    match rows.row_ex(ui, label, hint, MUTED, Control::Switch, true, true) {
        Some((row, place)) => toggle_on_click(ui, row, place, value, true),
        None => false,
    }
}

/// Draws the switch in `place` and flips `value` when the row is clicked.
fn toggle_on_click(ui: &mut Ui, row: Rect, place: Rect, value: &mut bool, enabled: bool) -> bool {
    ui.block(row);
    let hover = enabled && ui.hovering(row);
    if enabled && ui.activated(row, hover) {
        *value = !*value;
        switch(ui, place, *value, enabled, hover);
        return true;
    }
    switch(ui, place, *value, enabled, hover);
    false
}

/// An on/off switch: a gold track with the knob on the right when on, a
/// dark one with the knob on the left when off. The knob slides across and
/// the track's colour follows it.
fn switch(ui: &Ui, track: Rect, on: bool, enabled: bool, hover: bool) {
    let a = if enabled { 1.0 } else { 0.4 };
    let radius = track.h / 2.0;
    let k = ui.glide(motion::rect_key(motion::id("switch"), track), on as u8 as f32, 16.0);
    let lit = ui.hover_anim(track, hover);
    let bg = mix(Color::new(0.07, 0.05, 0.035, a), Color::new(0.62, 0.46, 0.19, a), k);
    let rest = mix(Color::new(BORDER.r, BORDER.g, BORDER.b, a), Color::new(0.80, 0.63, 0.30, a), k);
    let edge = mix(rest, GOLD, lit);
    rrect(track, radius, bg);
    rrect_lines(track, radius, 1.2, edge);
    let kx = track.x + radius + (track.w - 2.0 * radius) * k;
    let cy = track.y + radius;
    draw_circle(kx, cy + 1.0, radius - 3.5, Color::new(0.0, 0.0, 0.0, 0.3 * a));
    let knob = mix(Color::new(MUTED.r, MUTED.g, MUTED.b, a), Color::new(1.0, 0.97, 0.9, a), k);
    draw_circle(kx, cy, radius - 3.5, knob);
}

/// A slider with a visible track and its value written at the right.
/// Returns the value (under the pointer while it is dragged) and whether
/// the drag ended this frame.
#[allow(clippy::too_many_arguments)]
fn slider(
    ui: &mut Ui,
    id: u64,
    r: Rect,
    value: f32,
    min: f32,
    max: f32,
    label: &str,
) -> (f32, bool) {
    let value_w = 52.0;
    let track_r = Rect::new(r.x + 9.0, r.y, r.w - value_w - 18.0, r.h);
    // The pointer can grab the knob a little past either end.
    let hit = Rect::new(r.x, r.y - 4.0, r.w - value_w, r.h + 8.0);
    let drag = ui.drag_area(id, hit);
    let at = |p: Vec2| min + ((p.x - track_r.x) / track_r.w).clamp(0.0, 1.0) * (max - min);
    // The arrows, a twentieth at a time (as fine as the values are kept).
    let way = ui.slider_focus(id, hit);
    let step = ((max - min) / 20.0).max(0.05);
    let (v, released) = match drag {
        Drag::Held(p) => (at(p), false),
        Drag::Released(p) => (at(p), true),
        _ if way != 0.0 => ((value + way * step).clamp(min, max), true),
        _ => (value, false),
    };
    let k = ((v - min) / (max - min)).clamp(0.0, 1.0);
    let cy = r.y + r.h / 2.0;
    let track = Rect::new(track_r.x, cy - 3.0, track_r.w, 6.0);
    rrect(track, 3.0, Color::new(0.24, 0.17, 0.11, 1.0));
    rrect_lines(track, 3.0, 1.0, Color::new(BORDER.r, BORDER.g, BORDER.b, 0.8));
    if k > 0.0 {
        rrect(Rect::new(track.x, track.y, (track.w * k).max(6.0), track.h), 3.0, GOLD);
    }
    let hot = matches!(drag, Drag::Held(_) | Drag::Hover);
    let kx = track.x + track.w * k;
    draw_circle(kx, cy + 1.0, 9.0, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_circle(kx, cy, 9.0, CREAM);
    draw_circle_lines(kx, cy, 9.0, 1.5, if hot { GOLD } else { Color::new(0.55, 0.42, 0.25, 1.0) });
    let lw = ui.text_size(label, 14.0, true).x;
    ui.text(label, r.x + r.w - lw, cy - 8.0, 14.0, CREAM, true);
    (v, released)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Reset to defaults" puts the settings back, never the session's
    /// owner: a session given by another server must not be taken for the
    /// default server's (and sent there).
    #[test]
    fn a_reset_keeps_the_session_with_its_server() {
        let mine = Config {
            server: "wss://elsewhere.example/ws".into(),
            token: "abc".into(),
            token_server: "wss://elsewhere.example/ws".into(),
            cue: "cue_maple".into(),
            head_string: true,
            volume: 0.1,
            ..Config::default()
        };
        let reset = defaults_keeping(&mine);
        assert_eq!(reset.server, DEFAULT_SERVER);
        assert_eq!(reset.session_token(), "", "not for the default server");
        assert_eq!(reset.token, "abc");
        assert_eq!(reset.cue, "cue_maple");
        assert!(!reset.head_string);
        assert_eq!(reset.volume, Config::default().volume);
    }
}
