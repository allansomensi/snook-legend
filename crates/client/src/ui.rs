//! A small immediate-mode UI toolkit drawn with macroquad shapes and a TTF font.

use std::collections::HashMap;

use macroquad::prelude::*;

use crate::emoji::{self, Piece};

mod focus;
mod ghost;
pub mod motion;
pub mod scroll;

use crate::fonts::{Face, Run};
#[allow(unused_imports)]
use crate::paint::{draw_circle, draw_circle_lines, draw_line, draw_rectangle, draw_triangle};
pub use scroll::Scroll;

pub const GOLD: Color = Color::new(0.91, 0.75, 0.38, 1.0);
pub const CREAM: Color = Color::new(0.94, 0.89, 0.80, 1.0);
pub const MUTED: Color = Color::new(0.70, 0.64, 0.56, 1.0);
pub const PANEL: Color = Color::new(0.09, 0.055, 0.035, 0.96);
/// Outlines and separators: warm and quiet (gold is for what is chosen or
/// under the pointer).
pub const BORDER: Color = Color::new(0.30, 0.215, 0.135, 1.0);
/// The faint edge of a button or a field (light, so it reads on any surface).
pub const HAIRLINE: Color = Color::new(1.0, 0.86, 0.6, 0.13);
pub const ALERT: Color = Color::new(1.0, 0.56, 0.44, 1.0);
pub const GREEN: Color = Color::new(0.12, 0.45, 0.25, 1.0);
/// A link in a chat (underlined too, so it isn't told by its colour alone).
pub const LINK: Color = Color::new(0.47, 0.74, 1.0, 1.0);

/// A row of [`Ui::chat_log`]: the author's name (on a message's first
/// row), the text, where it starts, the line it belongs to, whether it is
/// a centred notice, and whether a little room goes above it (a new author
/// or a notice).
struct LogRow {
    name: Option<(String, Color)>,
    text: String,
    /// Where the row starts in its line's text (bytes): its styles' runs.
    start: usize,
    /// A poll's option (its bar), or the poll's last row (its votes).
    option: Option<u8>,
    poll_end: bool,
    indent: f32,
    index: usize,
    centred: bool,
    gap: bool,
    /// The day the lines below it were written (a small pill).
    day: bool,
}

/// Where a chat log shows when its lines were written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatTimes {
    /// In a quiet column at the right of each author's first line, with
    /// the days between them (the lounge).
    Column,
    /// Only on the line under the pointer (a small chat over the table).
    Hover,
}

/// An author's colour in the chat: one of a few soft, readable hues on the
/// dark panel, always the same for the same name.
pub fn author_color(name: &str) -> Color {
    const HUES: [(f32, f32, f32); 8] = [
        (0.55, 0.78, 0.98),
        (0.62, 0.88, 0.62),
        (0.96, 0.66, 0.58),
        (0.80, 0.68, 0.98),
        (0.98, 0.80, 0.52),
        (0.52, 0.86, 0.84),
        (0.96, 0.64, 0.82),
        (0.78, 0.86, 0.52),
    ];
    let h = name
        .to_lowercase()
        .bytes()
        .fold(2_166_136_261u32, |h, b| (h ^ b as u32).wrapping_mul(16_777_619));
    let (r, g, b) = HUES[h as usize % HUES.len()];
    Color::new(r, g, b, 1.0)
}

/// One line of a chat panel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FeedLine {
    /// Who wrote it, with their rating (0: unknown) for the name's colour.
    pub from: Option<(String, i32)>,
    pub text: String,
    pub kind: FeedKind,
    /// The lounge chat line's number (0: not one, can't be deleted).
    pub id: u64,
    /// Written by an administrator (the name is red).
    pub admin: bool,
    /// Deleted, and by whom (the text is gone).
    pub deleted: Option<snook_legend_proto::Deleted>,
    /// This player's own line, shown the moment it is sent and dimmed until
    /// the server passes it on (it never waits for the round trip).
    pub pending: bool,
    /// The players it mentions with `@name` (real usernames, from the
    /// server): lit, and a click opens their profile.
    pub mentions: Vec<String>,
    /// When it was written (Unix seconds; 0: not known, the game's own
    /// notices).
    pub at: i64,
    /// How its text is drawn, run by run (a VIP's or the staff's styles;
    /// none: plainly).
    pub runs: Vec<snook_legend_proto::chat_style::Run>,
    /// A poll: its text is the question.
    pub poll: Option<PollView>,
    /// The links of its text that light and open (as written; see
    /// [`snook_legend_proto::links`]): the server says which.
    pub links: Vec<String>,
    /// A player became VIP (an announcement): told in gold, with crowns.
    pub vip: bool,
}

/// A poll in a chat log, as this player sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PollView {
    pub options: Vec<String>,
    pub votes: Vec<u32>,
    pub closed: bool,
    /// This player's vote.
    pub mine: Option<u8>,
}

/// What the reader did with a line of [`Ui::chat_log`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatAction {
    /// Delete line `id` (`silent`: without a trace, administrators).
    Delete { id: u64, silent: bool },
    /// Pin line `id` at the top of the chat (the staff).
    Pin { id: u64 },
    /// Open the profile of a player a line mentions.
    Profile(String),
    /// Open a link of a line (see [`crate::links::open`]).
    Link(String),
    /// Vote in poll `id` (none: take the vote back).
    Vote { id: u64, option: Option<u8> },
    /// Close poll `id` (its author, the staff).
    ClosePoll { id: u64 },
}

/// What a piece of a chat line is: its words, a player it mentions (lit,
/// a click opens their profile) or a link (lit, a click opens it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mark {
    Plain,
    Mention,
    Link(String),
}

/// A link of a chat line: where it is in the line's text (bytes), and as
/// written.
pub type LinkSpan = (usize, usize, String);

/// The links of `text` that light (those the server named in `links`; see
/// [`snook_legend_proto::links`]), and where they are in it.
pub fn link_spans(text: &str, links: &[String]) -> Vec<LinkSpan> {
    if links.is_empty() {
        return Vec::new();
    }
    snook_legend_proto::links::find(text)
        .into_iter()
        .filter_map(|l| {
            let written = l.text(text);
            links.iter().any(|x| x == written).then(|| (l.start, l.end, written.to_string()))
        })
        .collect()
}

/// A row of a line (`row`, from `start` in the line's `text`) cut where it
/// mentions players or has links (a link cut by the end of a row goes on
/// on the next, the whole of it opening from either).
pub(crate) fn marked_spans(
    text: &str,
    row: &str,
    start: usize,
    mentions: &[String],
    links: &[LinkSpan],
) -> Vec<(String, Mark)> {
    let plain = |out: &mut Vec<(String, Mark)>, s: &str| {
        for (span, m) in mention_spans(s, mentions) {
            out.push((span, if m { Mark::Mention } else { Mark::Plain }));
        }
    };
    let mut out = Vec::new();
    let end = start + row.len();
    // (A row that is not where it says in the line: its words alone.)
    if links.is_empty() || text.get(start..end) != Some(row) {
        plain(&mut out, row);
        return out;
    }
    let mut at = start;
    for (a, b, link) in links.iter().filter(|(a, b, _)| *b > start && *a < end) {
        let (a, b) = ((*a).max(at), (*b).min(end));
        if a > at {
            plain(&mut out, &text[at..a]);
        }
        if b > a {
            out.push((text[a..b].to_string(), Mark::Link(link.clone())));
        }
        at = at.max(b);
    }
    if at < end {
        plain(&mut out, &text[at..end]);
    }
    out
}

/// A row of a chat line cut into what is drawn one way: (text, its style,
/// what it is). `start`: where the row starts in the line's `text`.
fn styled_pieces(
    text: &str,
    row: &str,
    start: usize,
    runs: &[snook_legend_proto::chat_style::Run],
    mentions: &[String],
    links: &[LinkSpan],
) -> Vec<(String, snook_legend_proto::chat_style::Style, Mark)> {
    let mut out = Vec::new();
    let mut at = start;
    for (span, mark) in marked_spans(text, row, start, mentions, links) {
        let end = at + span.len();
        let mut cut = at;
        // Cut where the runs change (within the span).
        for r in runs.iter().filter(|r| r.end > at && r.start < end) {
            let (a, b) = (r.start.max(at), r.end.min(end));
            if a > cut
                && let Some(piece) = span.get(cut - at..a - at)
            {
                out.push((piece.to_string(), Default::default(), mark.clone()));
            }
            if let Some(piece) = span.get(a - at..b - at) {
                out.push((piece.to_string(), r.style, mark.clone()));
            }
            cut = b;
        }
        if cut < end
            && let Some(piece) = span.get(cut - at..)
        {
            out.push((piece.to_string(), Default::default(), mark));
        }
        at = end;
    }
    out
}

/// The colour a chat line is written in (the secret one: its hue for
/// where a letter is, moving with time).
fn ink_color(ink: snook_legend_proto::chat_style::Ink, x: f32) -> Color {
    use snook_legend_proto::chat_style::Ink;
    let c = |r: u8, g: u8, b: u8| Color::from_rgba(r, g, b, 255);
    match ink {
        Ink::Gold => GOLD,
        Ink::Yellow => c(255, 228, 92),
        Ink::Orange => c(255, 156, 64),
        Ink::Pink => c(255, 128, 190),
        Ink::Purple => c(190, 140, 255),
        Ink::Blue => c(116, 168, 255),
        Ink::Cyan => c(92, 228, 240),
        Ink::Green => c(118, 226, 128),
        Ink::White => c(255, 255, 255),
        Ink::Grey => c(166, 162, 156),
        Ink::Red => c(255, 92, 80),
        Ink::Secret => {
            let h = (get_time() as f32 * 0.35 - x / 160.0).rem_euclid(1.0) * 6.0;
            let f = |n: f32| {
                let k = (n + h).rem_euclid(6.0);
                1.0 - (k.min(4.0 - k).clamp(0.0, 1.0)) * 0.62
            };
            Color::new(f(5.0), f(3.0), f(1.0), 1.0)
        }
    }
}

/// A line's text cut where it mentions players: (text, mentioned).
pub fn mention_spans(text: &str, mentions: &[String]) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let after = &rest[at + 1..];
        let len = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').count();
        let name = &after[..len];
        let starts = at == 0
            || !rest[..at].chars().last().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if starts && len > 0 && mentions.iter().any(|m| m.eq_ignore_ascii_case(name)) {
            if at > 0 {
                out.push((rest[..at].to_string(), false));
            }
            out.push((rest[at..at + 1 + len].to_string(), true));
            rest = &rest[at + 1 + len..];
        } else {
            out.push((rest[..at + 1].to_string(), false));
            rest = &rest[at + 1..];
        }
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), false));
    }
    // Plain text next to plain text, together.
    let mut merged: Vec<(String, bool)> = Vec::new();
    for (s, m) in out {
        match merged.last_mut() {
            Some((last, false)) if !m => last.push_str(&s),
            _ => merged.push((s, m)),
        }
    }
    merged
}

/// What goes before a centred notice of a chat log (a star before the
/// staff's announcements).
fn notice_prefix(kind: FeedKind) -> &'static str {
    if kind == FeedKind::Announcement { "★ " } else { "" }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FeedKind {
    /// A message from a player.
    #[default]
    Player,
    /// From the staff.
    Announcement,
    /// Something that happened in the game.
    Event,
    /// Something important that happened in the game (a foul…).
    Alert,
}

/// The colour of a league (used for player names everywhere): its
/// family's, the two divisions of one alike.
pub fn tier_color(tier: snook_legend_proto::Tier) -> Color {
    crate::league_art::color(tier.family())
}

/// The colour of administrators' names everywhere; no one else's name is
/// red (no tier and no name style from the shop is).
pub const ADMIN_RED: Color = Color::new(1.0, 0.32, 0.27, 1.0);

/// Keyboard marks from here up belong to dialogs, not to text fields: a
/// dialog over a screen holds the keyboard with one while it is open, so the
/// screen's Enter and Esc wait.
pub const MODAL_FOCUS: u64 = 9_000;

/// The colour of a name: red for administrators, else the rating tier's.
pub fn name_color_of(admin: bool, rating: i32) -> Color {
    if admin { ADMIN_RED } else { tier_color(snook_legend_proto::Tier::of(rating)) }
}

/// The colour of a player's name.
pub fn name_color(p: &snook_legend_proto::PlayerInfo) -> Color {
    if p.role == snook_legend_proto::Role::Admin { ADMIN_RED } else { tier_color(p.tier()) }
}

/// A VIP name style (two colours), if the player has one (administrators
/// keep their red).
pub fn name_style(p: &snook_legend_proto::PlayerInfo) -> Option<(Color, Color)> {
    if !p.vip || p.role == snook_legend_proto::Role::Admin {
        return None;
    }
    match snook_legend_proto::shop::item(&p.name_style)?.look {
        snook_legend_proto::shop::Look::Name(Some((a, b))) => {
            Some((Color::from_rgba(a[0], a[1], a[2], 255), Color::from_rgba(b[0], b[1], b[2], 255)))
        }
        _ => None,
    }
}

/// A player's name in their colour (their VIP style, else their tier's).
pub fn draw_name(ui: &Ui, p: &snook_legend_proto::PlayerInfo, x: f32, y: f32, size: f32) {
    match name_style(p) {
        Some((a, b)) => ui.styled_text(&p.username, x, y, size, a, b, true),
        None => ui.text(&p.username, x, y, size, name_color(p), true),
    }
}

/// State of a [`Ui::drag_area`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    Idle,
    Hover,
    /// Being dragged; the pointer position.
    Held(Vec2),
    /// The drag ended this frame, here.
    Released(Vec2),
}

static UI_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// Size factor of the interface: 1.0 at 1280×760, larger on big screens,
/// smaller on small windows (times the player's own preference).
pub fn ui_scale() -> f32 {
    f32::from_bits(UI_SCALE.load(std::sync::atomic::Ordering::Relaxed))
}

static POINTER_PARKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The mouse's back button counts as Esc this frame (see [`back_button`]).
static BACK_BUTTON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether the mouse's back button acts as Esc (Back) from now on: on the
/// screens, not at the table while a match is played (a press while aiming
/// must not pause or leave it).
pub fn back_button(on: bool) {
    BACK_BUTTON.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Something asked for Esc this frame, and it was pressed (see
/// [`esc_unanswered`]).
static ESC_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Esc (or Back) was pressed this frame and nothing asked whether it was:
/// no dialog or screen took it (Android's Back on the main menu then steps
/// out to the home screen). Asks after everything was drawn.
#[cfg(target_os = "android")]
pub fn esc_unanswered() -> bool {
    (is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Back))
        && !ESC_SEEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Esc was pressed this frame, or the mouse's back button (where it acts:
/// see [`back_button`]), or Android's Back. Every Back, Cancel and Close
/// that answers Esc answers this.
pub fn esc_pressed() -> bool {
    let pressed = esc_or_back();
    if pressed {
        ESC_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    pressed
}

fn esc_or_back() -> bool {
    key_pressed(KeyCode::Escape)
        // Android's Back (the gesture, or the button).
        || is_key_pressed(KeyCode::Back)
        // A controller's B (and Start) step back on the screens (at the
        // table, the game has them).
        || (focus::pad_menus()
            && (crate::gamepad::pressed(crate::gamepad::Button::East)
                || crate::gamepad::pressed(crate::gamepad::Button::Start)))
        || (BACK_BUTTON.load(std::sync::atomic::Ordering::Relaxed)
            && (is_mouse_button_pressed(MouseButton::Back) || motion::scripted_back()))
}

/// `key` was pressed this frame (by a development script too, see
/// [`motion::scripted_input`]).
pub fn key_pressed(key: KeyCode) -> bool {
    is_key_pressed(key) || motion::scripted_key(key)
}

/// Development aid (screenshots): the interface acts as if the pointer were
/// off the window, so no hover state or tooltip depends on where the
/// offscreen server happened to leave it.
pub fn park_pointer() {
    POINTER_PARKED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The height most dense pages need, at the least, to lay themselves out
/// in (interface units; see [`Ui::page`]): their lists and panes scroll.
pub const PAGE_HEIGHT: f32 = 440.0;

/// The page being drawn is short: only a phone's (a desktop's is 720 units
/// or more). Its denser parts tighten up (a profile's header, the lounge's
/// controls) so its lists and panes keep their room.
pub fn short_page() -> bool {
    vh() < 600.0
}

/// What [`Ui::zoom_begin`] changed, to put back with [`Ui::zoom_end`].
#[must_use = "give it back to Ui::zoom_end"]
pub struct Zoom(Option<(motion::Fx, f32)>);

/// What the advances of a font's characters depend on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct AdvancesOf {
    face: Option<Face>,
    bold: bool,
    /// The display face (see [`Ui::main_font`]).
    display: bool,
    px: u16,
    dpi: u32,
}

/// How wide the characters of a font are at a size: kept, as measuring a
/// text takes several locks and look-ups a character in macroquad, and the
/// interface measures thousands of characters a frame (to wrap, centre and
/// shorten its texts).
struct Advances {
    /// NaN: not measured yet.
    ascii: [f32; 128],
    others: HashMap<char, f32>,
}

#[derive(Default)]
struct AllAdvances(HashMap<AdvancesOf, Advances>);

/// The fonts and sizes kept: more than any screen shows (a window being
/// resized goes through many).
const ADVANCES_KEPT: usize = 256;

impl AllAdvances {
    /// The width of `text`, each character `scale` times its advance.
    fn width(&mut self, key: AdvancesOf, text: &str, scale: f32, font: impl Fn() -> Font) -> f32 {
        if self.0.len() >= ADVANCES_KEPT && !self.0.contains_key(&key) {
            self.0.clear();
        }
        let kept = self
            .0
            .entry(key)
            .or_insert_with(|| Advances { ascii: [f32::NAN; 128], others: HashMap::new() });
        let measure =
            |c: char| measure_text(c.encode_utf8(&mut [0; 4]), Some(&font()), key.px, 1.0).width;
        let mut width = 0.0;
        for c in text.chars() {
            let advance = match kept.ascii.get_mut(c as usize) {
                Some(a) => {
                    if a.is_nan() {
                        *a = measure(c);
                    }
                    *a
                }
                None => *kept.others.entry(c).or_insert_with(|| measure(c)),
            };
            width += advance * scale;
        }
        width
    }
}

thread_local! {
    /// How much larger the page being drawn is (see [`Ui::page`]).
    static ZOOM: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Where `p` (in the units things are drawn in now) is on the screen, in
/// interface units: where what [`Ui::overlay`] draws after everything
/// goes for it.
pub fn on_screen(p: Vec2) -> Vec2 {
    motion::xf().point(p)
}

/// How much larger what is being drawn now is (see [`Ui::zoom_begin`]):
/// 1 but on a phone's dense pages and its bars at the table.
pub fn zoom() -> f32 {
    ZOOM.with(std::cell::Cell::get)
}

/// Screen pixels in an interface unit where things are drawn now: the
/// interface's scale, times a larger page's (see [`Ui::page`]). Text and
/// icons are rasterized at it, so they stay sharp.
pub fn raster_scale() -> f32 {
    ui_scale() * zoom()
}

/// Width of the screen in interface units (of the page being drawn: a
/// larger page has fewer, see [`Ui::page`]).
pub fn vw() -> f32 {
    screen_width() / raster_scale()
}

/// `v` kept between `lo` and `hi`, `lo` winning when there is less room
/// than it asks for. Unlike `f32::clamp` it never stops the game: a window
/// made tiny, or minimised (reported as no pixels at all), leaves `hi`
/// below `lo`.
pub fn clamp_soft(v: f32, lo: f32, hi: f32) -> f32 {
    v.min(hi).max(lo)
}

/// Height of the screen in interface units (of the page being drawn).
pub fn vh() -> f32 {
    screen_height() / raster_scale()
}

/// Works out the interface scale for this frame. `preference` is the
/// player's setting (1.0 = automatic size).
/// How long a finger stays down before a touch screen shows the tip of what
/// it is on (seconds).
const LONG_PRESS: f64 = 0.4;

/// The fewest interface units the window is ever tall (see [`update_scale`]).
const MIN_UI_HEIGHT: f32 = 560.0;

/// How far the interface is slid up (interface units) to keep the field
/// being typed in above the on-screen keyboard (a touch screen; 0 else).
static KEYBOARD_PAN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How far the interface is slid up above the on-screen keyboard.
pub fn keyboard_pan() -> f32 {
    f32::from_bits(KEYBOARD_PAN.load(std::sync::atomic::Ordering::Relaxed))
}

/// The size of second lines and hints: a little larger on a phone, held at
/// arm's length with a screen a few centimetres tall.
pub fn small_text() -> f32 {
    if crate::touch::enabled() { 13.5 } else { 12.0 }
}

pub fn update_scale(preference: f32) {
    let (sw, sh) = (screen_width().max(1.0), screen_height().max(1.0));
    // A touch screen: as large as the screens allow, MIN_UI_HEIGHT units
    // tall (a phone is small and held at arm's length), not sized for 720.
    // A tablet is wide enough to show them at the desktop's size.
    if crate::touch::enabled() {
        let auto = (sw / 1180.0).min(sh / MIN_UI_HEIGHT);
        let scale = (auto * preference.clamp(0.7, 1.5)).min(sh / MIN_UI_HEIGHT).max(0.42);
        UI_SCALE.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
        return;
    }
    // The layout is designed for about 1180×720 interface units.
    // Small windows scale everything down rather than let it overflow.
    let auto = (sw / 1180.0).min(sh / 720.0).clamp(0.45, 4.0);
    // A larger interface stops where the screens no longer fit in the
    // window's height (the menu's last row went below it).
    let scale = (auto * preference.clamp(0.7, 1.5)).min(sh / MIN_UI_HEIGHT).max(0.42);
    UI_SCALE.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Draws the interface from here on in interface units (see [`vw`]).
pub fn begin_ui_camera() {
    motion::reset_xf();
    motion::apply_camera();
}

/// Something drawn on top of the interface at the end of the frame.
struct Overlay {
    tooltip: bool,
    draw: Box<dyn FnOnce(&Ui)>,
}

/// Bold text this size and larger is drawn in the display face (Inter
/// Display, its letters a little closer, made for titles).
pub const DISPLAY_SIZE: f32 = 21.0;

pub struct Ui {
    regular: Font,
    bold: Font,
    /// Big bold titles (see [`DISPLAY_SIZE`]).
    display: Font,
    /// How wide their characters are (see [`AllAdvances`]).
    advances: std::cell::RefCell<AllAdvances>,
    mouse: Vec2,
    pressed: bool,
    released: bool,
    down: bool,
    /// The widget being dragged (sliders, the spin ball).
    active: Option<u64>,
    /// The on-screen keyboard (a touch screen).
    keyboard: crate::touch::Keyboard,
    /// A text field was pressed this frame (on a touch screen, a tap on the
    /// focused field brings back a keyboard put away).
    field_tapped: bool,
    /// The press under way became a two-finger gesture (a touch screen):
    /// letting go of it clicks nothing.
    gesture_press: bool,
    /// Where the text field with the focus was drawn this frame (on the
    /// screen, in interface units): kept above the on-screen keyboard.
    focus_rect: Option<Rect>,
    /// When the latest press began (a touch screen shows a tip on a long
    /// press only).
    press_time: f64,
    /// A touch screen: where the spin ball was pressed, and the point of
    /// contact then.
    spin_from: (Vec2, (f32, f32)),
    /// What can be touched this frame, on the screen (see [`Ui::hit`]), and
    /// last frame's (a fingertip goes to the nearest of them).
    targets: std::cell::RefCell<Vec<Rect>>,
    last_targets: Vec<Rect>,
    /// Where the latest press of the button started.
    press_at: Vec2,
    /// The widget whose drag ended this frame.
    released_active: Option<u64>,
    /// Where a chat's scroll bar was taken, down from the top of its thumb.
    scroll_grab: f32,
    /// The text field with keyboard focus.
    pub focus: Option<u64>,
    /// True if the pointer is over a UI element this frame (blocks game input).
    pub hovered: bool,
    hovered_next: bool,
    /// UI rectangles drawn last frame (so a click is recognised as UI even
    /// when the pointer just moved there).
    blocks: Vec<Rect>,
    prev_blocks: Vec<Rect>,
    pub wants_keyboard: bool,
    /// Caret position in the focused field, in characters.
    cursor: usize,
    /// The other end of the selection in the focused field (the selection
    /// runs from here to the caret).
    anchor: Option<usize>,
    /// The text fields drawn this frame and last frame, in order (Tab moves
    /// between them).
    fields: Vec<u64>,
    prev_fields: Vec<u64>,
    /// A text field took this frame's Esc (to let go of the keyboard): the
    /// screen around it must not take it too (see [`Ui::escape`]).
    escape_taken: bool,
    /// When the caret last moved or text was typed: it stays lit while
    /// typing, and blinks from there.
    caret_at: f64,
    /// Tab (+1) or Shift+Tab (-1) was pressed in a field: the focus moves on
    /// at the start of the next frame, once every field has been drawn.
    tab_move: Option<i32>,
    /// The last click in a field: (field, time, caret), for double clicks.
    last_click: Option<(u64, f64, usize)>,
    /// The editing key being held and when it repeats next.
    repeat: Option<(KeyCode, f64)>,
    /// The field `cursor` belongs to (focus can also be set from outside).
    cursor_owner: Option<u64>,
    /// The focused text area's first line in view: it scrolls only when
    /// the caret would leave it (a click on a line keeps it in place).
    area_first: Option<(u64, usize)>,
    /// The focused single-line field's first character in view, likewise.
    input_first: Option<(u64, usize)>,
    /// The password field whose text is shown, and the frame it was last
    /// drawn in; and, for the one being drawn, the room its eye takes at
    /// the end and whether its text shows.
    revealed: Option<(u64, u64)>,
    password_end: f32,
    password_shown: bool,
    /// A chat log held by a finger: (log, where the press was, its scroll
    /// then, whether it became a drag).
    log_grab: Option<(u64, f32, usize, bool)>,
    /// Hover hints asked for this frame, with the opacity at the time. They
    /// are drawn by [`Ui::draw_overlays`] after everything else, so panels,
    /// chat and toasts drawn later in the frame never cover them.
    overlays: std::cell::RefCell<Vec<(Overlay, f32)>>,
    /// The panels drawn so far this frame: text that starts inside one never
    /// runs past its edge (see [`Ui::text`]).
    panels: std::cell::RefCell<Vec<Rect>>,
    /// What moves, eased frame by frame: how far each widget has lit up
    /// under the pointer, where a tab's underline is, how far a dialog has
    /// come in… (see [`motion`]).
    anims: std::cell::RefCell<motion::Store>,
    frame: u64,
    /// The wheel's turns this frame, and whether a scrolled view took them.
    wheel: f32,
    wheel_taken: bool,
    /// The last tab drawn this frame, which way its run goes (down: true)
    /// and the run's key (see [`Ui::selection_glide`]).
    tab_run: Option<(Rect, bool, u64)>,
    /// Scrolled views drawn this frame and the last (with one alone on
    /// screen, the arrow keys scroll it wherever the pointer is).
    scroll_views: u32,
    last_scroll_views: u32,
    /// A button was pressed this frame (the interface's click is played).
    click: std::cell::Cell<bool>,
    /// The keyboard's focus on buttons and controls (see [`focus`]).
    kb: focus::Nav,
}

impl Ui {
    pub fn new() -> Self {
        let font = |bytes| load_ttf_font_from_bytes(bytes).expect("a bundled font");
        Ui {
            regular: font(crate::fonts::INTER_REGULAR),
            bold: font(crate::fonts::INTER_BOLD),
            display: font(crate::fonts::INTER_DISPLAY),
            advances: Default::default(),
            mouse: Vec2::ZERO,
            pressed: false,
            released: false,
            down: false,
            active: None,
            keyboard: Default::default(),
            field_tapped: false,
            gesture_press: false,
            focus_rect: None,
            press_time: 0.0,
            spin_from: (Vec2::ZERO, (0.0, 0.0)),
            targets: Default::default(),
            last_targets: Vec::new(),
            press_at: Vec2::new(-1.0e6, -1.0e6),
            released_active: None,
            scroll_grab: 0.0,
            focus: None,
            hovered: false,
            hovered_next: false,
            blocks: Vec::new(),
            prev_blocks: Vec::new(),
            wants_keyboard: false,
            cursor: 0,
            anchor: None,
            fields: Vec::new(),
            prev_fields: Vec::new(),
            escape_taken: false,
            caret_at: 0.0,
            tab_move: None,
            last_click: None,
            repeat: None,
            cursor_owner: None,
            area_first: None,
            input_first: None,
            revealed: None,
            password_end: 0.0,
            password_shown: false,
            log_grab: None,
            overlays: std::cell::RefCell::new(Vec::new()),
            panels: std::cell::RefCell::new(Vec::new()),
            anims: Default::default(),
            frame: 0,
            wheel: 0.0,
            wheel_taken: false,
            tab_run: None,
            scroll_views: 0,
            last_scroll_views: 0,
            click: std::cell::Cell::new(false),
            kb: Default::default(),
        }
    }

    /// Call once at the start of each frame.
    pub fn begin(&mut self) {
        // Widgets not drawn lately are gone: their motion with them.
        self.sweep_anims();
        ghost::begin_frame();
        self.frame += 1;
        self.wheel = scroll::wheel_this_frame();
        // A controller's right stick scrolls, as the wheel.
        let pad = crate::gamepad::axis(crate::gamepad::Axis::RightY);
        if pad != 0.0 {
            let units = -pad * pad.abs() * 1100.0 * get_frame_time().min(0.05);
            self.wheel += scroll::raw_from_units(units);
        }
        self.wheel_taken = false;
        self.tab_run = None;
        self.last_scroll_views = std::mem::replace(&mut self.scroll_views, 0);
        self.overlays.get_mut().clear();
        self.panels.get_mut().clear();
        ESC_SEEN.store(false, std::sync::atomic::Ordering::Relaxed);
        self.last_targets = std::mem::take(self.targets.get_mut());
        // A touch screen: with no finger on it there is no pointer, so
        // nothing stays highlighted (or shows its tip) where the last tap was.
        let no_finger = cfg!(target_os = "android") && touches().is_empty();
        self.mouse = if no_finger || POINTER_PARKED.load(std::sync::atomic::Ordering::Relaxed) {
            Vec2::splat(-1.0e4)
        } else {
            Vec2::from(mouse_position()) / ui_scale() + vec2(0.0, keyboard_pan())
        };
        self.pressed = is_mouse_button_pressed(MouseButton::Left);
        self.released = is_mouse_button_released(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        if let Some(i) = motion::scripted_input(self.frame) {
            (self.mouse, self.pressed, self.released, self.down) =
                (i.mouse, i.pressed, i.released, i.down);
            self.wheel += i.wheel;
        }
        // A touch screen: a press that became a two-finger gesture (a pinch
        // over a button, a list) clicks nothing when it ends.
        if crate::touch::enabled() {
            if self.down && touches().len() >= 2 {
                self.gesture_press = true;
            }
            if self.released && std::mem::take(&mut self.gesture_press) {
                self.released = false;
            }
            if !self.down {
                self.gesture_press = false;
            }
        }
        if self.pressed {
            self.press_at = self.mouse;
            self.press_time = get_time();
        }
        self.prev_blocks = std::mem::take(&mut self.blocks);
        let over_ui = self.prev_blocks.iter().any(|r| r.contains(self.mouse));
        self.hovered = over_ui || self.hovered_next || self.active.is_some();
        self.hovered_next = false;
        self.released_active = None;
        if !self.down {
            self.released_active = self.active.take();
        }
        self.prev_fields = std::mem::take(&mut self.fields);
        self.escape_taken = false;
        // The keyboard stays with no field that is gone (a match that ended
        // while its chat had it): Esc and the shortcuts work again. The
        // dialogs' own marks (no field of their own) are left alone.
        if let Some(f) = self.focus
            && f < MODAL_FOCUS
            && !self.prev_fields.contains(&f)
        {
            self.focus = None;
            self.anchor = None;
        }
        // The keyboard's focus: Tab through buttons and fields, Enter…
        self.focus_begin();
        // (Off: Tab in a field goes to the next field of last frame, in
        // drawing order.)
        if let Some(step) = self.tab_move.take()
            && let Some(f) = self.focus
            && let Some(i) = self.prev_fields.iter().position(|&x| x == f)
        {
            let n = self.prev_fields.len() as i32;
            let next = self.prev_fields[(i as i32 + step).rem_euclid(n) as usize];
            self.focus = Some(next);
            self.cursor_owner = None;
        }
        self.wants_keyboard = self.focus.is_some();
        // The on-screen keyboard follows the text fields' focus; put away by
        // the player, the field lets go (a tap on it brings it back).
        if crate::touch::enabled() {
            let field = self.focus.filter(|f| self.prev_fields.contains(f));
            let tapped = std::mem::take(&mut self.field_tapped);
            if self.keyboard.update(field, tapped) {
                self.focus = None;
                self.anchor = None;
                self.cursor_owner = None;
            }
            // The interface slides up just enough for the field being typed
            // in to sit above the keyboard (never so far that its top goes
            // off the screen), and back down when the keyboard goes.
            let rect = std::mem::take(&mut self.focus_rect).filter(|_| self.focus.is_some());
            let covered = self.keyboard.covers() / ui_scale();
            let target = match rect {
                Some(r) if covered > 0.0 => {
                    let room_bottom = screen_height() / ui_scale() - covered;
                    (r.y + r.h + 16.0 - room_bottom).min(r.y - 16.0).max(0.0)
                }
                _ => 0.0,
            };
            let pan = keyboard_pan();
            let pan = pan + (target - pan) * (1.0 - (-get_frame_time().min(0.1) * 14.0).exp());
            let pan = if (pan - target).abs() < 0.5 { target } else { pan };
            KEYBOARD_PAN.store(pan.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
        if self.focus.is_none() {
            self.cursor_owner = None;
            // What is typed with no field to take it (the table's keys, a
            // game's shortcuts) is gone: macroquad keeps it until read, and
            // the next field to take the keyboard typed it all.
            while get_char_pressed().is_some() {}
        }
    }

    /// Marks a rectangle as UI so clicks there don't reach the game.
    pub fn block(&mut self, r: Rect) {
        // Kept where it is on screen (it is checked against next frame's
        // pointer, whatever moves then).
        self.blocks.push(motion::xf().rect(r));
        if r.contains(self.mouse) {
            self.hovered_next = true;
        }
    }

    /// A dialog covers the screen (one blocked the whole of it this frame
    /// or the last): what pops up on its own (an achievement's card) waits.
    pub fn dialog_up(&self) -> bool {
        let (sw, sh) = (vw(), vh());
        self.blocks
            .iter()
            .chain(&self.prev_blocks)
            .any(|r| r.x <= 0.5 && r.y <= 0.5 && r.w >= sw - 1.0 && r.h >= sh - 1.0)
    }

    /// The largest size up to `size` at which bold `text` fits in `width`.
    pub fn fit(&self, size: f32, text: &str, width: f32) -> f32 {
        self.fit_with(size, text, width, true, 10.0)
    }

    fn fit_with(&self, size: f32, text: &str, width: f32, bold: bool, min: f32) -> f32 {
        let mut s = size;
        while s > min && self.text_size(text, s, bold).x > width {
            s = (s - 1.0).max(min);
        }
        s
    }

    /// A label that fits `width`: smaller type first, then cut with "…".
    pub fn fitted(&self, text: &str, size: f32, width: f32, bold: bool) -> (String, f32) {
        self.fitted_with(text, size, width, bold, 10.0)
    }

    fn fitted_with(
        &self,
        text: &str,
        size: f32,
        width: f32,
        bold: bool,
        min: f32,
    ) -> (String, f32) {
        let size = self.fit_with(size, text, width, bold, min.min(size));
        if self.text_size(text, size, bold).x <= width {
            return (text.to_string(), size);
        }
        let s = self.start_that_fits(text, size, width, bold);
        (format!("{}…", s.trim_end()), size)
    }

    /// The longest start of `text` (whole characters and emoji) that is at
    /// most `width` wide with "…" after it; empty when none is. Found by
    /// halving (a few measures, whatever the length: a staff message of a
    /// thousand characters cut one character at a time measured half a
    /// million characters every frame).
    pub fn start_that_fits<'a>(&self, text: &'a str, size: f32, width: f32, bold: bool) -> &'a str {
        let units = emoji::units(text);
        let start = |k: usize| if k == 0 { "" } else { &text[..units[k - 1].1] };
        let fits = |k: usize| self.text_size(&format!("{}…", start(k)), size, bold).x <= width;
        // The answer is in lo..=hi: wider with every unit added.
        let (mut lo, mut hi) = (0, units.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if fits(mid) {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        start(lo)
    }

    /// How much room `text` takes (emoji included: see [`crate::emoji`]).
    pub fn text_size(&self, text: &str, size: f32, bold: bool) -> Vec2 {
        let width = match emoji::pieces(text) {
            None => self.font_width(text, size, bold),
            Some(pieces) => pieces
                .iter()
                .map(|p| match p {
                    Piece::Text(t) => self.font_width(t, size, bold),
                    Piece::Emoji(_) => emoji::advance(size),
                })
                .sum(),
        };
        vec2(width, size)
    }

    /// The width of text without emoji, in the fonts (see [`crate::fonts`]).
    fn font_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        if crate::fonts::simple(text) {
            return self.chars_width(text, None, size, bold);
        }
        crate::fonts::layout(text, bold)
            .runs
            .iter()
            .map(|run| match run {
                Run::Chars { face, text } => self.chars_width(text, Some(*face), size, bold),
                Run::Glyphs { glyphs, units_per_em, .. } => {
                    crate::fonts::glyphs_width(glyphs, *units_per_em, size)
                }
            })
            .sum()
    }

    /// The interface's own font for text of `size`: big bold titles in the
    /// display face, made for large sizes.
    fn main_font(&self, size: f32, bold: bool) -> &Font {
        if !bold {
            &self.regular
        } else if size >= DISPLAY_SIZE {
            &self.display
        } else {
            &self.bold
        }
    }

    /// The font that draws `face` character by character (None and `Main`:
    /// the interface's own).
    fn chars_font(&self, face: Option<Face>, bold: bool) -> Option<Font> {
        match face {
            None | Some(Face::Main) => None,
            Some(face) => crate::fonts::chars_font(face, bold),
        }
    }

    /// The width of characters drawn one by one in `face`.
    fn chars_width(&self, text: &str, face: Option<Face>, size: f32, bold: bool) -> f32 {
        // Fonts are rasterised at the real pixel size, so text stays sharp at
        // any interface scale.
        let k = raster_scale();
        let px = (size * k).round().max(1.0) as u16;
        let font = || match self.chars_font(face, bold) {
            Some(other) => other,
            None => self.main_font(size, bold).clone(),
        };
        let display = bold && size >= DISPLAY_SIZE;
        let key = AdvancesOf { face, bold, display, px, dpi: screen_dpi_scale().to_bits() };
        self.advances.borrow_mut().width(key, text, 1.0 / k, font)
    }

    /// The smallest panel drawn this frame that contains `p`.
    fn panel_at(&self, p: Vec2) -> Option<Rect> {
        self.panels
            .borrow()
            .iter()
            .filter(|r| r.contains(p))
            .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
            .copied()
    }

    /// Text that would run `width` past the room it has is made smaller
    /// (down to 70%), then cut with "…". Returns what to draw, its size and
    /// how far down to move it so it stays centred on the same line.
    fn shrink_to(&self, text: &str, size: f32, room: f32, bold: bool) -> Option<(String, f32)> {
        if room <= 0.0 || self.text_size(text, size, bold).x <= room {
            return None;
        }
        Some(self.fitted_with(text, size, room, bold, (size * 0.7).max(9.0)))
    }

    /// Draws text with its top-left corner at (`x`, `y`). Text that starts
    /// inside a panel never runs past the panel's right edge.
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) {
        if let Some(r) = self.panel_at(vec2(x + 0.5, y + size * 0.5)) {
            let room = r.x + r.w - 6.0 - x;
            if let Some((t, s)) = self.shrink_to(text, size, room, bold) {
                self.draw_text_raw(&t, x, y + (size - s) * 0.5, s, color, bold);
                return;
            }
        }
        self.draw_text_raw(text, x, y, size, color, bold);
    }

    /// Text squeezed (or stretched) sideways by `aspect` (a number seen at
    /// an angle on a ball).
    #[allow(clippy::too_many_arguments)]
    pub fn text_aspect(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        bold: bool,
        aspect: f32,
    ) {
        let font = if bold { &self.bold } else { &self.regular };
        draw_text_ex(
            text,
            x,
            y + size * 0.8,
            TextParams {
                font: Some(font),
                font_size: (size * raster_scale()).round().max(1.0) as u16,
                font_scale: 1.0 / raster_scale(),
                font_scale_aspect: aspect,
                color: crate::paint::fade(color),
                ..Default::default()
            },
        );
    }

    /// Draws text, emoji included, with its top-left corner at (`x`, `y`).
    /// A row of a poll in a chat log (`area`, a row high): an option's bar
    /// (how many chose it, and this player's choice ticked; a click votes,
    /// another takes the vote back), or with `option` none its last row:
    /// how many voted, and "Close the poll" for its author and the staff.
    fn poll_row(
        &mut self,
        area: Rect,
        id: u64,
        poll: &PollView,
        option: Option<u8>,
        may_close: bool,
    ) -> Option<ChatAction> {
        let total = poll.votes.iter().sum::<u32>();
        let Some(k) = option else {
            let text = match (total, poll.closed) {
                (1, false) => crate::i18n::t("1 vote").to_string(),
                (1, true) => crate::i18n::t("1 vote · closed").to_string(),
                (_, false) => crate::i18n::tw("{n} votes", &[("n", &total)]),
                (_, true) => crate::i18n::tw("{n} votes · closed", &[("n", &total)]),
            };
            let c = Color::new(MUTED.r, MUTED.g, MUTED.b, 0.85);
            self.text(&text, area.x + 2.0, area.y + 2.0, 11.5, c, false);
            if may_close && !poll.closed && id > 0 {
                let label = crate::i18n::t("Close the poll");
                let w = self.text_size(label, 11.5, true).x;
                let x = area.x + area.w - w - 4.0;
                let hit = Rect::new(x - 4.0, area.y, w + 8.0, area.h);
                let hover = self.hovering(hit);
                let c = if hover { GOLD } else { Color::new(GOLD.r, GOLD.g, GOLD.b, 0.7) };
                self.text(label, x, area.y + 2.0, 11.5, c, true);
                if self.clicked(hit) {
                    return Some(ChatAction::ClosePoll { id });
                }
            }
            return None;
        };
        let n = poll.votes.get(k as usize).copied().unwrap_or(0);
        let share = if total > 0 { n as f32 / total as f32 } else { 0.0 };
        let chosen = poll.mine == Some(k);
        let bar = Rect::new(area.x, area.y + 1.0, area.w, area.h - 3.0);
        let hover = !poll.closed && id > 0 && self.hovering(bar);
        let back = if hover { 0.10 } else { 0.05 };
        rrect(bar, 5.0, Color::new(1.0, 1.0, 1.0, back));
        // How many chose it (eased as the votes come in).
        let key = motion::mix(motion::id("poll-bar"), id.wrapping_mul(8) + k as u64);
        let shown = self.glide(key, share, 10.0);
        if shown > 0.002 {
            let fill = Rect::new(bar.x, bar.y, (bar.w * shown).max(6.0), bar.h);
            let a = if chosen { 0.42 } else { 0.22 };
            rrect(fill, 5.0, Color::new(GOLD.r, GOLD.g, GOLD.b, a));
        }
        rrect_lines(bar, 5.0, 1.0, if chosen { GOLD } else { HAIRLINE });
        // The tick of this player's choice, or an empty ring.
        let c = vec2(bar.x + 10.0, bar.y + bar.h / 2.0);
        if chosen {
            draw_circle(c.x, c.y, 5.5, GOLD);
            let ink = Color::new(0.1, 0.07, 0.04, 1.0);
            crate::icons::draw(crate::icons::Icon::Check, c, 9.0, ink);
        } else {
            draw_circle_lines(c.x, c.y, 5.0, 1.2, Color::new(1.0, 1.0, 1.0, 0.4));
        }
        let pct = format!("{}%", (share * 100.0).round() as u32);
        let pw = self.text_size(&pct, 11.5, true).x;
        let room = bar.w - 24.0 - pw - 12.0;
        let label = poll.options.get(k as usize).map(String::as_str).unwrap_or("");
        let label = self.ellipsize(label, room, 12.5);
        self.text(&label, bar.x + 21.0, bar.y + 1.5, 12.5, CREAM, chosen);
        let c = if chosen { GOLD } else { Color::new(MUTED.r, MUTED.g, MUTED.b, 0.9) };
        self.text(&pct, bar.x + bar.w - pw - 6.0, bar.y + 2.0, 11.5, c, true);
        if hover && self.clicked(bar) {
            let option = if chosen { None } else { Some(k) };
            return Some(ChatAction::Vote { id, option });
        }
        None
    }

    /// A row of a styled chat line (see [`styled_pieces`]): bold, italic
    /// (slanted), underlined, struck through, coloured; the mentions in
    /// gold (a click gives that player's profile), the links in blue and
    /// underlined (a click gives the link).
    fn styled_row(
        &self,
        pieces: &[(String, snook_legend_proto::chat_style::Style, Mark)],
        at: Vec2,
        size: f32,
        color: Color,
        pending: bool,
    ) -> Option<ChatAction> {
        use snook_legend_proto::chat_style::Ink;
        let mut clicked = None;
        let mut x = at.x;
        let fade = |c: Color| if pending { Color::new(c.r, c.g, c.b, c.a * 0.5) } else { c };
        for (text, style, mark) in pieces {
            let mention = *mark == Mark::Mention;
            let link = matches!(mark, Mark::Link(_));
            let bold = style.bold || mention;
            let w = self.text_size(text, size, bold).x;
            let base = match mark {
                Mark::Mention => GOLD,
                Mark::Link(_) => LINK,
                Mark::Plain => style.ink.map_or(color, |ink| ink_color(ink, x)),
            };
            let plain = *mark == Mark::Plain;
            // Italic: the letters slanted about their baseline.
            let base_y = at.y + size * 0.8;
            if style.italic {
                let m = Mat4::from_translation(vec3(base_y * 0.2, 0.0, 0.0))
                    * Mat4::from_cols(
                        vec4(1.0, 0.0, 0.0, 0.0),
                        vec4(-0.2, 1.0, 0.0, 0.0),
                        vec4(0.0, 0.0, 1.0, 0.0),
                        vec4(0.0, 0.0, 0.0, 1.0),
                    );
                unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
            }
            if style.ink == Some(Ink::Secret) && plain {
                // Letter by letter, each its own hue.
                let mut cx = x;
                for ch in text.chars() {
                    let s = ch.to_string();
                    self.draw_text_raw(&s, cx, at.y, size, fade(ink_color(Ink::Secret, cx)), bold);
                    cx += self.text_size(&s, size, bold).x;
                }
            } else {
                self.draw_text_raw(text, x, at.y, size, fade(base), bold);
            }
            if style.italic {
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            }
            let line = fade(if style.ink == Some(Ink::Secret) && plain {
                ink_color(Ink::Secret, x)
            } else {
                base
            });
            if style.underline && !link {
                draw_line(x, base_y + 2.0, x + w, base_y + 2.0, 1.0, line);
            }
            if style.strike {
                let my = at.y + size * 0.52;
                draw_line(x, my, x + w, my, 1.2, line);
            }
            if !plain {
                let hit = Rect::new(x, at.y - 1.0, w, size + 4.0);
                let hover = self.hovering(hit);
                if link {
                    // Always underlined; brighter under the pointer.
                    let a = if hover { 1.0 } else { 0.55 };
                    draw_line(x, base_y + 2.5, x + w, base_y + 2.5, 1.0, fade(Color { a, ..LINK }));
                } else if hover {
                    draw_line(x, base_y + 3.0, x + w, base_y + 3.0, 1.0, GOLD);
                }
                if hover && self.clicked(hit) {
                    clicked = match mark {
                        Mark::Link(l) => Some(ChatAction::Link(l.clone())),
                        _ => Some(ChatAction::Profile(text.trim_start_matches('@').to_string())),
                    };
                }
            }
            x += w;
        }
        clicked
    }

    /// A row of plain text (`row`, from `start` in its line's `text`) with
    /// the line's `links` lit (see [`link_spans`]): the link clicked.
    #[allow(clippy::too_many_arguments)]
    pub fn linked_row(
        &self,
        text: &str,
        row: &str,
        start: usize,
        links: &[LinkSpan],
        at: Vec2,
        size: f32,
        color: Color,
    ) -> Option<String> {
        if links.is_empty() {
            self.text(row, at.x, at.y, size, color, false);
            return None;
        }
        let pieces = styled_pieces(text, row, start, &[], &[], links);
        match self.styled_row(&pieces, at, size, color, false) {
            Some(ChatAction::Link(l)) => Some(l),
            _ => None,
        }
    }

    fn draw_text_raw(&self, text: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) {
        let Some(pieces) = emoji::pieces(text) else {
            self.draw_font_text(text, x, y, size, color, bold);
            return;
        };
        let mut x = x;
        for p in pieces {
            match p {
                Piece::Text(t) => {
                    self.draw_font_text(t, x, y, size, color, bold);
                    x += self.font_width(t, size, bold);
                }
                Piece::Emoji(cell) => {
                    emoji::draw(cell, x, y, size, color.a);
                    x += emoji::advance(size);
                }
            }
        }
    }

    /// Draws text without emoji, in the fonts (see [`crate::fonts`]).
    fn draw_font_text(&self, text: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) {
        if crate::fonts::simple(text) {
            self.draw_chars(text, None, x, y, size, color, bold);
            return;
        }
        let k = raster_scale();
        let x = (x * k).round() / k;
        let baseline = ((y + size * 0.8) * k).round() / k;
        let mut x = x;
        for run in &crate::fonts::layout(text, bold).runs {
            match run {
                Run::Chars { face, text } => {
                    self.draw_chars(text, Some(*face), x, y, size, color, bold);
                    x += self.chars_width(text, Some(*face), size, bold);
                }
                Run::Glyphs { face, glyphs, units_per_em } => {
                    let c = crate::paint::fade(color);
                    crate::fonts::draw_glyphs(
                        *face,
                        bold,
                        glyphs,
                        *units_per_em,
                        x,
                        baseline,
                        size,
                        c,
                    );
                    x += crate::fonts::glyphs_width(glyphs, *units_per_em, size);
                }
            }
        }
    }

    /// Draws characters one by one in `face`.
    #[allow(clippy::too_many_arguments)]
    fn draw_chars(
        &self,
        text: &str,
        face: Option<Face>,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        bold: bool,
    ) {
        let other = self.chars_font(face, bold);
        let font = other.as_ref().unwrap_or(self.main_font(size, bold));
        let k = raster_scale();
        draw_text_ex(
            text,
            (x * k).round() / k,
            ((y + size * 0.8) * k).round() / k,
            TextParams {
                font: Some(font),
                font_size: (size * k).round().max(1.0) as u16,
                font_scale: 1.0 / k,
                color: crate::paint::fade(color),
                ..Default::default()
            },
        );
    }

    /// Text in two colours (a VIP name style): the second one as a soft
    /// glow around the first.
    #[allow(clippy::too_many_arguments)]
    pub fn styled_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        a: Color,
        b: Color,
        bold: bool,
    ) {
        let glow = Color::new(b.r, b.g, b.b, 0.5);
        for (dx, dy) in [(-0.8, 0.0), (0.8, 0.0), (0.0, 0.8), (0.0, -0.8)] {
            self.text(text, x + dx, y + dy, size, glow, bold);
        }
        self.text(text, x, y, size, a, bold);
    }

    /// Text centred on `cx`; inside a panel it stays within the panel.
    /// Text as it is, wherever it is: not kept inside the panel under it
    /// (what covers the whole screen, over the panels, is written with it).
    /// Forgets the panels drawn so far in this frame: what is drawn next
    /// lies over them all (a full-screen layer), and its texts are not cut
    /// to fit the panel that happens to be under them.
    pub fn forget_panels(&mut self) {
        self.panels.get_mut().clear();
    }

    pub fn text_over(&self, text: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) {
        self.draw_text_raw(text, x, y, size, color, bold);
    }

    pub fn text_centered(&self, text: &str, cx: f32, y: f32, size: f32, color: Color, bold: bool) {
        if let Some(r) = self.panel_at(vec2(cx, y + size * 0.5)) {
            let half = (cx - r.x).min(r.x + r.w - cx) - 8.0;
            if let Some((t, s)) = self.shrink_to(text, size, half * 2.0, bold) {
                let w = self.text_size(&t, s, bold).x;
                self.draw_text_raw(&t, cx - w / 2.0, y + (size - s) * 0.5, s, color, bold);
                return;
            }
        }
        let w = self.text_size(text, size, bold).x;
        self.draw_text_raw(text, cx - w / 2.0, y, size, color, bold);
    }

    /// How far the widget at `r` has lit up under the pointer (0..1): it
    /// eases in and out over a tenth of a second instead of snapping.
    pub fn hover_anim(&self, r: Rect, hover: bool) -> f32 {
        self.anim(motion::rect_key(motion::id("lit"), r), hover as u8 as f32, motion::HOVER_RATE)
    }

    /// Notes that a button was pressed: the interface's click is played.
    pub fn note_click(&self) {
        self.click.set(true);
    }

    /// Whether a button was pressed since the last call.
    pub fn take_click(&self) -> bool {
        self.click.replace(false)
    }

    pub fn panel(&mut self, r: Rect) {
        self.panels.get_mut().push(r);
        ghost::note_panel(motion::xf().rect(r));
        self.block(r);
        // Soft drop shadow, body, a sheen that fades out down the top and a
        // thin gold-brown edge.
        soft_shadow(r, PANEL_RADIUS, 1.8);
        // Opaque: a dialog over another panel must not let its text through.
        let body = Color::new(PANEL.r, PANEL.g, PANEL.b, 1.0);
        rrect_gradient(r, PANEL_RADIUS, shade(body, 0.05), shade(body, -0.25));
        let sheen = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, (r.h * 0.5).min(72.0));
        rrect_gradient(
            sheen,
            PANEL_RADIUS - 1.0,
            Color::new(1.0, 0.85, 0.6, 0.045),
            Color::new(1.0, 0.85, 0.6, 0.0),
        );
        top_light(r, PANEL_RADIUS, 0.07);
        rrect_lines(r, PANEL_RADIUS, 1.0, BORDER);
    }

    /// The colour of a [`Ui::panel`] in `r` at height `y` (to fade a
    /// scrolled list into it).
    pub fn panel_color_at(r: Rect, y: f32) -> Color {
        let body = Color::new(PANEL.r, PANEL.g, PANEL.b, 1.0);
        mix(shade(body, 0.05), shade(body, -0.25), (y - r.y) / r.h.max(1.0))
    }

    /// A scrolled list's edges fade into the panel `panel` (top: when it is
    /// scrolled; bottom: when there is more below), instead of cutting rows
    /// in half.
    pub fn scroll_fades(panel: Rect, view: Rect, top: bool, bottom: bool) {
        let h = 26.0f32.min(view.h / 4.0);
        let clear = |c: Color| Color::new(c.r, c.g, c.b, 0.0);
        if top {
            let c = Self::panel_color_at(panel, view.y);
            rrect_gradient(Rect::new(view.x, view.y, view.w, h), 0.0, c, clear(c));
        }
        if bottom {
            let c = Self::panel_color_at(panel, view.y + view.h);
            let fade = Rect::new(view.x, view.y + view.h - h, view.w, h);
            rrect_gradient(fade, 0.0, clear(c), c);
        }
    }

    /// A panel that lets what is under it show through by `clear` (0: as
    /// [`Ui::panel`]; 1: mostly glass), for one over the table that should
    /// not hide the game while nobody uses it.
    pub fn glass_panel(&mut self, r: Rect, clear: f32) {
        self.panels.get_mut().push(r);
        ghost::note_panel(motion::xf().rect(r));
        self.block(r);
        let clear = clear.clamp(0.0, 1.0);
        soft_shadow(r, PANEL_RADIUS, 1.8 * (1.0 - 0.6 * clear));
        let a = 1.0 - 0.3 * clear;
        let body = Color::new(PANEL.r, PANEL.g, PANEL.b, a);
        rrect_gradient(r, PANEL_RADIUS, shade(body, 0.05), shade(body, -0.25));
        rrect_lines(
            r,
            PANEL_RADIUS,
            1.0,
            Color::new(BORDER.r, BORDER.g, BORDER.b, 1.0 - 0.4 * clear),
        );
    }

    pub fn button(&mut self, r: Rect, label: &str, enabled: bool) -> bool {
        self.block(r);
        let hover = enabled && self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let body = press_rect(r, p);
        if !enabled {
            // Flat and quiet: clearly not something to press.
            rrect(r, BUTTON_RADIUS, Color::new(0.1, 0.075, 0.055, 0.85));
            rrect_lines(r, BUTTON_RADIUS, 1.0, Color::new(1.0, 1.0, 1.0, 0.04));
        } else {
            let lit =
                mix(Color::new(0.23, 0.155, 0.09, 1.0), Color::new(0.33, 0.225, 0.125, 1.0), a);
            let bg = mix(lit, Color::new(0.19, 0.125, 0.075, 1.0), p);
            let edge = mix(HAIRLINE, Color { a: 0.8, ..GOLD }, a);
            raised(body, BUTTON_RADIUS, bg, edge, 1.0);
        }
        let (label, size) = self.fitted(label, (r.h * 0.45).clamp(13.0, 22.0), r.w - 12.0, true);
        let color = if enabled { CREAM } else { Color::new(MUTED.r, MUTED.g, MUTED.b, 0.6) };
        let y = r.y + (r.h - size) / 2.0 + p;
        self.text_centered(&label, r.x + r.w / 2.0, y, size, color, true);
        let clicked = enabled && self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// The one thing a screen is for ("Play now"): a large green button,
    /// glossy, with a light that breathes around it and passes over it now
    /// and then, and `icon` before its label.
    pub fn hero_button(&mut self, r: Rect, icon: Option<crate::icons::Icon>, label: &str) -> bool {
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let body = press_rect(r, p);
        let radius = (r.h * 0.28).min(14.0);
        let still = motion::reduced();
        let time = get_time();
        // The light around it.
        let breath = if still { 0.5 } else { 0.5 + 0.5 * (time * 2.2).sin() as f32 };
        for (grow, alpha) in [(7.0, 0.05), (4.0, 0.08), (2.0, 0.1)] {
            let halo =
                Rect::new(body.x - grow, body.y - grow, body.w + 2.0 * grow, body.h + 2.0 * grow);
            let k = (0.45 + 0.55 * breath + 0.6 * a) * (1.0 - p);
            rrect(halo, radius + grow, Color::new(0.25, 0.95, 0.5, alpha * k));
        }
        // Its foot (it stands out of the panel), then the body.
        let foot = Rect::new(body.x, body.y + 3.0 - 2.0 * p, body.w, body.h);
        rrect(foot, radius, Color::new(0.03, 0.2, 0.1, 1.0));
        let top = mix(Color::new(0.24, 0.72, 0.4, 1.0), Color::new(0.32, 0.84, 0.48, 1.0), a);
        let bottom = mix(Color::new(0.08, 0.44, 0.23, 1.0), Color::new(0.1, 0.52, 0.27, 1.0), a);
        rrect_gradient(body, radius, shade(top, -0.12 * p), shade(bottom, -0.12 * p));
        // Gloss over the top half.
        let gloss = Rect::new(body.x + 2.0, body.y + 2.0, body.w - 4.0, body.h * 0.46);
        rrect_gradient(
            gloss,
            radius - 2.0,
            Color::new(1.0, 1.0, 1.0, 0.2),
            Color::new(1.0, 1.0, 1.0, 0.03),
        );
        rrect_lines(body, radius, 1.2, Color::new(0.7, 1.0, 0.8, 0.5 + 0.4 * a));
        // A light passing over it.
        if !still {
            let period = 4.2f64;
            let phase = ((time % period) / period) as f32 * 3.0;
            if phase < 1.0 {
                let band = (body.w * 0.14).clamp(18.0, 60.0);
                let x = body.x - band + (body.w + band) * phase;
                let (x0, x1) = (x.max(body.x + radius), (x + band).min(body.x + body.w - radius));
                if x1 > x0 {
                    let lit = Rect::new(x0, body.y + 2.0, x1 - x0, body.h - 4.0);
                    rrect(lit, 2.0, Color::new(1.0, 1.0, 1.0, 0.13));
                }
            }
        }
        let size = (r.h * 0.42).clamp(15.0, 24.0);
        let icon_w = if icon.is_some() { size + 10.0 } else { 0.0 };
        let (label, size) = self.fitted(label, size, r.w - 24.0 - icon_w, true);
        let w = self.text_size(&label, size, true).x + icon_w;
        let x = r.x + (r.w - w) / 2.0;
        let y = r.y + (r.h - size) / 2.0 + p;
        if let Some(icon) = icon {
            let c = vec2(x + size / 2.0, r.y + r.h / 2.0 + p);
            crate::icons::draw_filled(icon, c, size * 1.05, WHITE);
        }
        self.text(&label, x + icon_w + 1.0, y + 1.5, size, Color::new(0.0, 0.2, 0.08, 0.55), true);
        self.text(&label, x + icon_w, y, size, WHITE, true);
        let clicked = self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// A button that keeps quiet until the pointer comes (`lit`: its row is
    /// under the pointer, so it shows as a plain button already): an outline
    /// and its label, for what every row of a list offers.
    pub fn quiet_button(&mut self, r: Rect, label: &str, enabled: bool, lit: bool) -> bool {
        if lit || !enabled {
            return self.button(r, label, enabled);
        }
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let body = press_rect(r, p);
        if a > 0.01 {
            let bg = Color::new(0.33, 0.225, 0.125, a);
            rrect(body, BUTTON_RADIUS, bg);
        }
        let edge = mix(Color::new(1.0, 0.86, 0.6, 0.2), Color { a: 0.8, ..GOLD }, a);
        rrect_lines(body, BUTTON_RADIUS, 1.0, edge);
        let (label, size) = self.fitted(label, (r.h * 0.45).clamp(13.0, 22.0), r.w - 12.0, true);
        let color = mix(Color::new(CREAM.r, CREAM.g, CREAM.b, 0.86), CREAM, a);
        let y = r.y + (r.h - size) / 2.0 + p;
        self.text_centered(&label, r.x + r.w / 2.0, y, size, color, true);
        let clicked = self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// The button is held down on `r`: pressed there and the pointer still
    /// on it (a press that began elsewhere and slid over it is not).
    pub fn held(&self, r: Rect) -> bool {
        self.down && self.hit(r, self.press_at) && self.hit(r, self.mouse)
    }

    /// A button styled as the main call to action.
    pub fn primary_button(&mut self, r: Rect, label: &str) -> bool {
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let body = press_rect(r, p);
        let lit = mix(GREEN, Color::new(0.18, 0.58, 0.33, 1.0), a);
        let bg = mix(lit, Color::new(0.09, 0.36, 0.2, 1.0), p);
        rrect(
            Rect::new(body.x, body.y + 2.0 - p, body.w, body.h),
            BUTTON_RADIUS,
            Color::new(0.0, 0.0, 0.0, 0.3 * (1.0 - p)),
        );
        let edge = mix(Color::new(0.45, 0.85, 0.6, 0.45), Color::new(0.62, 0.95, 0.72, 0.85), a);
        raised(body, BUTTON_RADIUS, bg, edge, 1.0);
        let (label, size) = self.fitted(label, (r.h * 0.45).clamp(13.0, 24.0), r.w - 12.0, true);
        let y = r.y + (r.h - size) / 2.0 + p;
        self.text_centered(&label, r.x + r.w / 2.0, y, size, WHITE, true);
        let clicked = self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    pub fn checkbox(&mut self, x: f32, y: f32, label: &str, value: &mut bool) -> bool {
        let r = Rect::new(x, y, 20.0 + self.text_size(label, 15.0, false).x + 10.0, 20.0);
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let lit = self.hover_anim(r, hover);
        let b = Rect::new(x, y, 18.0, 18.0);
        rrect(b, 5.0, Color::new(0.06, 0.04, 0.03, 1.0));
        rrect_lines(b, 5.0, 1.2, mix(HAIRLINE, GOLD, lit));
        // The check mark fades in and out.
        let on = self.anim(motion::rect_key(motion::id("check"), r), *value as u8 as f32, 24.0);
        if on > 0.01 {
            let c = Color { a: on, ..GOLD };
            draw_line(x + 4.0, y + 9.5, x + 7.5, y + 13.0, 2.2, c);
            draw_line(x + 7.5, y + 13.0, x + 14.0, y + 5.0, 2.2, c);
        }
        self.text(label, x + 26.0, y + 1.0, 15.0, CREAM, false);
        if self.activated(r, hover) {
            *value = !*value;
            return true;
        }
        false
    }

    pub fn radio(&mut self, x: f32, y: f32, label: &str, selected: bool) -> bool {
        let r = Rect::new(x, y, 24.0 + self.text_size(label, 15.0, false).x, 20.0);
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let lit = self.hover_anim(r, hover);
        draw_circle(x + 9.0, y + 9.0, 8.0, Color::new(0.06, 0.04, 0.03, 1.0));
        draw_circle_lines(x + 9.0, y + 9.0, 8.0, 1.5, mix(HAIRLINE, GOLD, lit));
        // The dot grows in and out.
        let on = self.glide(motion::rect_key(motion::id("radio"), r), selected as u8 as f32, 24.0);
        if on > 0.01 {
            draw_circle(x + 9.0, y + 9.0, 4.5 * on, GOLD);
        }
        self.text(label, x + 24.0, y + 1.0, 15.0, CREAM, false);
        self.activated(r, hover)
    }

    /// Horizontal slider for `value` in `[min, max]`.
    pub fn slider(&mut self, id: u64, r: Rect, value: &mut f32, min: f32, max: f32) -> bool {
        self.block(r);
        if self.hit(r, self.mouse) && self.pressed {
            self.active = Some(id);
        }
        let mut changed = false;
        if self.active == Some(id) {
            let t = ((self.mouse.x - r.x) / r.w).clamp(0.0, 1.0);
            let v = min + t * (max - min);
            changed = v != *value;
            *value = v;
        }
        let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
        let cy = r.y + r.h / 2.0;
        rrect(Rect::new(r.x, cy - 3.0, r.w, 6.0), 3.0, Color::new(0.06, 0.04, 0.03, 1.0));
        if t > 0.0 {
            rrect(Rect::new(r.x, cy - 3.0, (r.w * t).max(6.0), 6.0), 3.0, GOLD);
        }
        draw_circle(r.x + r.w * t, cy, 8.0, CREAM);
        changed
    }

    /// A press-and-drag area: returns what the pointer is doing with it.
    pub fn drag_area(&mut self, id: u64, r: Rect) -> Drag {
        self.block(r);
        if self.pressed && self.hit(r, self.mouse) {
            self.active = Some(id);
        }
        if self.active == Some(id) {
            Drag::Held(self.mouse)
        } else if self.released_active == Some(id) {
            Drag::Released(self.mouse)
        } else if self.hit(r, self.mouse) {
            Drag::Hover
        } else {
            Drag::Idle
        }
    }

    /// While the HUD is faded out it must not react to the pointer (a drag
    /// that ends over a hidden button is not a click). Returns what to give
    /// back to [`Ui::resume_input`].
    pub fn suspend_input(&mut self) -> (Vec2, bool, bool, bool) {
        let saved = (self.mouse, self.pressed, self.released, self.down);
        // (Nor does it take the keyboard's focus.)
        self.kb.inert.set(self.kb.inert.get() + 1);
        self.mouse = vec2(-1.0e6, -1.0e6);
        self.pressed = false;
        self.released = false;
        self.down = false;
        saved
    }

    pub fn resume_input(&mut self, saved: (Vec2, bool, bool, bool)) {
        (self.mouse, self.pressed, self.released, self.down) = saved;
        self.kb.inert.set(self.kb.inert.get().saturating_sub(1));
    }

    pub fn mouse(&self) -> Vec2 {
        self.mouse
    }

    /// The pointer (a finger, the mouse's button) is down now.
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// It went down this frame.
    pub fn just_pressed(&self) -> bool {
        self.pressed
    }

    /// A press that began on `r` is still held on it.
    pub fn holding(&self, r: Rect) -> bool {
        self.down && self.hit(r, self.press_at) && self.hit(r, self.mouse)
    }

    /// Single-line text input. Returns true when Enter is pressed.
    /// A text field takes the pointer when it is pressed; on a touch screen
    /// when the finger lifts (a tap), so a drag that begins on a field
    /// scrolls what it is in (a dialog, a list) instead of bringing up the
    /// keyboard.
    fn field_press(&self) -> bool {
        if crate::touch::enabled() { self.released } else { self.pressed }
    }

    /// The press [`Ui::field_press`] saw is on `r` (a tap: begun and ended
    /// there; a drag moves where it began far away).
    fn field_hit(&self, r: Rect) -> bool {
        if crate::touch::enabled() {
            self.hit(r, self.press_at) && self.hit(r, self.mouse)
        } else {
            self.hit(r, self.mouse)
        }
    }

    pub fn text_input(&mut self, id: u64, r: Rect, value: &mut String, max_len: usize) -> bool {
        self.input(id, r, value, max_len, false)
    }

    /// Like [`Ui::text_input`], but shows dots instead of the characters,
    /// with an eye at its end to read them (until it is pressed again, the
    /// field is emptied or its screen left).
    pub fn password_input(&mut self, id: u64, r: Rect, value: &mut String, max_len: usize) -> bool {
        let frame = self.frame;
        let shown = self.revealed.is_some_and(|(f, seen)| f == id && frame <= seen + 1)
            && !value.is_empty();
        if shown {
            self.revealed = Some((id, frame));
        }
        self.password_end = if value.is_empty() { 0.0 } else { r.h - 4.0 };
        self.password_shown = shown;
        let enter = self.input(id, r, value, max_len, true);
        if self.password_end > 0.0 {
            let eye = Rect::new(r.x + r.w - r.h + 2.0, r.y + 2.0, r.h - 4.0, r.h - 4.0);
            let tip = if shown {
                crate::i18n::t("Hide password")
            } else {
                crate::i18n::t("Show password")
            };
            if self.icon_button_ex(eye, crate::icons::Icon::Eye, tip, true, true) {
                self.revealed = (!shown).then_some((id, frame));
            }
            if !shown {
                // Struck through: what is there can't be seen.
                let (c, d) = (vec2(eye.x + eye.w / 2.0, eye.y + eye.h / 2.0), eye.h * 0.24);
                draw_line(c.x - d, c.y - d, c.x + d, c.y + d, 1.8, CREAM);
            }
        }
        enter
    }

    /// How tall a [`Ui::text_area`] `width` wide is with `value` in it: a
    /// line more for each line the text wraps to, up to `max_lines`.
    pub fn text_area_height(&self, value: &str, width: f32, max_lines: usize) -> f32 {
        let chars: Vec<char> = value.chars().collect();
        let lines = self.area_lines(&chars, width - 2.0 * AREA_PAD_X).len();
        AREA_LINE * lines.clamp(1, max_lines.max(1)) as f32 + 2.0 * AREA_PAD_Y
    }

    /// A text field that wraps its text over as many lines as it takes
    /// (the caller sizes it with [`Ui::text_area_height`]; past the lines it
    /// has, it scrolls to the caret). Enter sends, as in a single line.
    /// Returns true when Enter is pressed.
    pub fn text_area(&mut self, id: u64, r: Rect, value: &mut String, max_len: usize) -> bool {
        self.block(r);
        self.fields.push(id);
        if self.focus == Some(id) {
            self.focus_rect = Some(motion::xf().rect(r));
        }
        self.focus_item(r, Some(id));
        self.text_cursor(r);
        if self.focus == Some(id) && self.cursor_owner != Some(id) {
            self.cursor_owner = Some(id);
            self.cursor = value.chars().count();
            self.anchor = (self.cursor > 0).then_some(0);
        }
        let room = r.w - 2.0 * AREA_PAD_X;
        let mut submitted = false;
        if self.focus == Some(id) {
            // (The text may have changed under the caret: sent, or set by
            // the page.)
            self.cursor = self.cursor.min(value.chars().count());
            // Up and Down move a line (a single line's field sends them to
            // the start and the end): where the caret stood before.
            let before: Vec<char> = value.chars().collect();
            let lines = self.area_lines(&before, room);
            let (from, shift) =
                (self.cursor, is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift));
            let anchor = self.anchor;
            submitted = self.edit(value, max_len, false);
            let step: i32 = if self.key_fires(KeyCode::Up) {
                -1
            } else if self.key_fires(KeyCode::Down) {
                1
            } else {
                0
            };
            if step != 0 && *value == before.iter().collect::<String>() {
                let line = area_line_of(&lines, from);
                let target = line as i32 + step;
                self.anchor = if shift { anchor.or(Some(from)) } else { None };
                self.cursor = if target < 0 {
                    0
                } else if target as usize >= lines.len() {
                    before.len()
                } else {
                    let x = self.width_between(&before, lines[line].0, from);
                    self.nearest_in(&before, lines[target as usize], x)
                };
            }
        }
        let chars: Vec<char> = value.chars().collect();
        let lines = self.area_lines(&chars, room);
        let shown_lines = (((r.h - 2.0 * AREA_PAD_Y) / AREA_LINE).round() as usize).max(1);
        let caret = if self.focus == Some(id) { self.cursor.min(chars.len()) } else { chars.len() };
        let caret_line = area_line_of(&lines, caret);
        // The lines in view: where they were, moved only as far as the
        // caret needs (it ends a line or starts one past the edge); with
        // no keyboard, the last ones.
        let last_first = lines.len().saturating_sub(shown_lines);
        let kept = self.area_first.filter(|(f, _)| *f == id && self.focus == Some(id));
        let first_line = match kept {
            Some((_, first)) => first
                .min(last_first)
                .min(caret_line)
                .max((caret_line + 1).saturating_sub(shown_lines)),
            None => (caret_line + 1).saturating_sub(shown_lines).min(last_first),
        };
        // Kept for the focused field, or (none has it) for this one: the
        // press that gives it the keyboard lands on what was shown.
        if self.area_first.is_none_or(|(f, _)| f == id || self.focus != Some(f)) {
            self.area_first = Some((id, first_line));
        }
        // A box taller than its text (a single line in a tall field) holds it
        // in the middle.
        let used = lines.len().min(shown_lines) as f32 * AREA_LINE;
        let top = r.y + AREA_PAD_Y + ((r.h - 2.0 * AREA_PAD_Y) - used).max(0.0) / 2.0;
        // The caret stop under the pointer: on the lines in view (a press
        // in the padding takes the nearest), or, dragged past the top or
        // the bottom, the line beyond (the text scrolls to it).
        let at_mouse = |ui: &Ui, dragging: bool| {
            let k = ((ui.mouse.y - top) / AREA_LINE).floor();
            let line = if dragging && k < 0.0 {
                first_line.saturating_sub(1)
            } else {
                let most = if dragging { shown_lines } else { shown_lines - 1 };
                first_line + (k.max(0.0) as usize).min(most)
            };
            let line = line.min(lines.len() - 1);
            ui.nearest_in(&chars, lines[line], ui.mouse.x - r.x - AREA_PAD_X)
        };
        if self.field_press() {
            if self.field_hit(r) {
                self.field_tapped = true;
                if self.focus != Some(id) {
                    while get_char_pressed().is_some() {}
                    self.focus = Some(id);
                    self.cursor_owner = Some(id);
                }
                let at = at_mouse(self, false);
                let now = get_time();
                self.caret_at = now;
                let double = self
                    .last_click
                    .is_some_and(|(f, t, c)| f == id && now - t < 0.4 && c.abs_diff(at) <= 1);
                if double {
                    let mut a = at.min(chars.len());
                    while a > 0 && !chars[a - 1].is_whitespace() {
                        a -= 1;
                    }
                    let mut b = at.min(chars.len());
                    while b < chars.len() && !chars[b].is_whitespace() {
                        b += 1;
                    }
                    self.anchor = (b > a).then_some(a);
                    self.cursor = b;
                    self.last_click = None;
                } else {
                    if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                        self.anchor.get_or_insert(self.cursor);
                    } else {
                        self.anchor = None;
                    }
                    self.cursor = at;
                    self.last_click = Some((id, now, at));
                    // (Dragging selects, with a mouse; a finger lifted
                    // already.)
                    if !crate::touch::enabled() {
                        self.active = Some(id);
                    }
                }
            } else if self.focus == Some(id) {
                self.focus = None;
                self.anchor = None;
            }
        } else if self.down && self.active == Some(id) && self.focus == Some(id) {
            let at = at_mouse(self, true);
            if at != self.cursor {
                self.anchor.get_or_insert(self.cursor);
                self.cursor = at;
                self.caret_at = get_time();
            }
        }
        let focused = self.focus == Some(id);
        field_frame(r, focused, r.contains(self.mouse));
        let selection = if focused { self.selection() } else { None };
        for (k, &(a, b)) in lines.iter().enumerate().skip(first_line).take(shown_lines) {
            let y = top + (k - first_line) as f32 * AREA_LINE;
            if let Some((sa, sb)) = selection {
                let (sa, sb) = (sa.clamp(a, b), sb.clamp(a, b));
                if sb > sa {
                    let x0 = self.width_between(&chars, a, sa);
                    let x1 = self.width_between(&chars, a, sb);
                    draw_rectangle(
                        r.x + AREA_PAD_X + x0,
                        y,
                        x1 - x0 + 1.0,
                        AREA_LINE,
                        Color::new(0.75, 0.55, 0.2, 0.45),
                    );
                }
            }
            let text: String = chars[a..b].iter().collect();
            self.draw_text_raw(
                text.trim_end(),
                r.x + AREA_PAD_X,
                y + (AREA_LINE - AREA_SIZE) / 2.0,
                AREA_SIZE,
                CREAM,
                false,
            );
        }
        if focused && ((get_time() - self.caret_at) * 2.0) as i64 % 2 == 0 {
            let (a, _) = lines[caret_line];
            let x = r.x + AREA_PAD_X + 1.0 + self.width_between(&chars, a, caret);
            let y = top + (caret_line - first_line) as f32 * AREA_LINE;
            draw_line(x, y + 2.0, x, y + AREA_LINE - 2.0, 1.5, CREAM);
        }
        submitted
    }

    /// The lines of a text area's characters `room` wide: (start, end) of
    /// each, breaking after a space when it can and between characters
    /// (never inside an emoji) when a word is longer than the line. At
    /// least one line.
    fn area_lines(&self, chars: &[char], room: f32) -> Vec<(usize, usize)> {
        let stops = caret_stops(chars, false);
        let mut lines = Vec::new();
        let mut start = 0;
        while start < chars.len() {
            let mut end = start;
            let mut last_space = None;
            loop {
                let next = stop_after(&stops, end);
                if next == end || self.width_between(chars, start, next) > room && end > start {
                    break;
                }
                if chars[end].is_whitespace() || crate::fonts::ZWSP == chars[end] {
                    last_space = Some(next);
                }
                end = next;
                if end >= chars.len() {
                    break;
                }
            }
            if end < chars.len() && !chars[end].is_whitespace() {
                // Break after the last space, if the line has one.
                if let Some(sp) = last_space.filter(|&sp| sp > start && sp < end) {
                    end = sp;
                }
            }
            // A space the line ends on stays with it (it takes no room there).
            while end < chars.len() && chars[end].is_whitespace() {
                end += 1;
            }
            lines.push((start, end));
            start = end;
        }
        if lines.is_empty() || chars.last().is_some_and(|c| *c == '\n') {
            lines.push((chars.len(), chars.len()));
        }
        lines
    }

    /// The width of `chars[a..b]` in a text area's type.
    fn width_between(&self, chars: &[char], a: usize, b: usize) -> f32 {
        self.text_size(&chars[a..b].iter().collect::<String>(), AREA_SIZE, false).x
    }

    /// The caret stop in `line` of `chars` nearest `x` from its start.
    fn nearest_in(&self, chars: &[char], line: (usize, usize), x: f32) -> usize {
        let stops = caret_stops(chars, false);
        let (a, b) = line;
        // The end of a wrapped line is the start of the next: stop before it.
        let b = if b > a && b < chars.len() { stop_before(&stops, b).max(a) } else { b };
        stops
            .iter()
            .copied()
            .filter(|&i| (a..=b).contains(&i))
            .min_by(|&i, &j| {
                let di = (self.width_between(chars, a, i) - x).abs();
                let dj = (self.width_between(chars, a, j) - x).abs();
                di.total_cmp(&dj)
            })
            .unwrap_or(a)
    }

    /// Gives field `id` the keyboard back, the caret at `caret` (the end
    /// when None) and nothing selected: a button beside it (the emoji
    /// tray's) took the press, and the focus with it, for a moment. (Focus
    /// set from outside selects the whole text, as Tab does: typing then
    /// replaced the message.)
    pub fn refocus(&mut self, id: u64, caret: Option<usize>) {
        self.focus = Some(id);
        self.cursor_owner = Some(id);
        self.cursor = caret.unwrap_or(usize::MAX);
        self.anchor = None;
        self.caret_at = get_time();
    }

    /// The frames drawn so far.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// Where the caret stands in field `id` while it has the keyboard.
    pub fn caret_in(&self, id: u64) -> Option<usize> {
        (self.focus == Some(id) && self.cursor_owner == Some(id)).then_some(self.cursor)
    }

    /// Puts `text` into field `id`'s `value` at `at` (its end when None), as
    /// typing it would (within `max_len`, never inside an emoji), and gives
    /// the field the keyboard with the caret after it: a picker next to a
    /// field (emoji) types into it.
    pub fn insert_into(
        &mut self,
        id: u64,
        value: &mut String,
        text: &str,
        max_len: usize,
        at: Option<usize>,
    ) -> usize {
        let mut chars: Vec<char> = value.chars().collect();
        let stops = caret_stops(&chars, false);
        let at = stop_at(&stops, at.unwrap_or(chars.len()).min(chars.len()));
        let typed: Vec<char> = text.chars().collect();
        let cursor = insert_typed(&mut chars, at, &typed, max_len, false);
        *value = chars.into_iter().collect();
        self.focus = Some(id);
        self.cursor_owner = Some(id);
        self.cursor = cursor;
        self.anchor = None;
        self.caret_at = get_time();
        cursor
    }

    /// True when `key` was pressed this frame or is held long enough to
    /// repeat (macroquad reports only the first press).
    fn key_fires(&mut self, key: KeyCode) -> bool {
        let now = get_time();
        if key_pressed(key) {
            self.repeat = Some((key, now + 0.45));
            return true;
        }
        match self.repeat {
            Some((k, next)) if k == key && is_key_down(key) && now >= next => {
                self.repeat = Some((key, now + 0.035));
                true
            }
            Some((k, _)) if k == key && !is_key_down(key) => {
                self.repeat = None;
                false
            }
            _ => false,
        }
    }

    fn input(
        &mut self,
        id: u64,
        r: Rect,
        value: &mut String,
        max_len: usize,
        masked: bool,
    ) -> bool {
        self.block(r);
        self.fields.push(id);
        if self.focus == Some(id) {
            self.focus_rect = Some(motion::xf().rect(r));
        }
        self.focus_item(r, Some(id));
        self.text_cursor(r);
        let mut submitted = false;
        let size = (r.h * 0.5).clamp(12.0, 18.0);
        if self.focus == Some(id) && self.cursor_owner != Some(id) {
            // Focus arrived from elsewhere (Tab, or set by the page): the
            // whole text is selected, ready to be replaced, as in a form.
            self.cursor_owner = Some(id);
            self.cursor = value.chars().count();
            self.anchor = (self.cursor > 0).then_some(0);
        }
        if self.focus == Some(id) {
            submitted = self.edit(value, max_len, masked);
        }
        let shown: Vec<char> = if masked && !self.password_shown {
            vec!['•'; value.chars().count()]
        } else {
            value.chars().collect()
        };
        // A password's eye, at the end of its field, is no part of it.
        let end = if masked { self.password_end } else { 0.0 };
        let text_r = Rect::new(r.x, r.y, r.w - end, r.h);
        let stops = caret_stops(&shown, masked);
        // Scroll so the caret stays visible: as much text as fits, ending
        // at the caret when the caret would be off the right edge.
        let room = r.w - 20.0 - end;
        let caret = if self.focus == Some(id) { self.cursor.min(shown.len()) } else { shown.len() };
        let width_of = |ui: &Ui, a: usize, b: usize| {
            ui.text_size(&shown[a..b].iter().collect::<String>(), size, false).x
        };
        // From where it was shown, moved only as far as the caret needs
        // (a click in a long text leaves it where it is).
        let kept = self.input_first.filter(|(f, _)| *f == id);
        let mut first = kept.map_or(0, |(_, f)| stop_at(&stops, f.min(caret)));
        while first < caret && width_of(self, first, caret) > room {
            first = stop_after(&stops, first).min(caret);
        }
        // Room left at the right with text hidden at the left (some was
        // erased): it comes back into view.
        while first > 0 && width_of(self, stop_before(&stops, first), shown.len()) <= room {
            first = stop_before(&stops, first);
        }
        // (Kept for the focused field, or, none having it, for this one.)
        if self.input_first.is_none_or(|(f, _)| f == id || self.focus != Some(f)) {
            self.input_first = Some((id, first));
        }
        let mut last = caret;
        while last < shown.len() && width_of(self, first, stop_after(&stops, last)) <= room {
            last = stop_after(&stops, last);
        }
        // The caret stop nearest the pointer.
        let at_mouse = |ui: &Ui| {
            let mx = ui.mouse.x - (r.x + 8.0);
            let mut best = first;
            let mut best_d = f32::MAX;
            for &i in stops.iter().filter(|&&i| (first..=last).contains(&i)) {
                let d = (width_of(ui, first, i) - mx).abs();
                if d < best_d {
                    best = i;
                    best_d = d;
                }
            }
            // Dragged past an edge: scroll that way.
            if mx < 0.0 {
                best = stop_before(&stops, first);
            } else if mx > room && last < shown.len() {
                best = stop_after(&stops, last);
            }
            best
        };
        // Focus changes after typing is handled, so nothing typed is lost.
        if self.field_press() {
            if self.field_hit(text_r) {
                self.field_tapped = true;
                if self.focus != Some(id) {
                    while get_char_pressed().is_some() {}
                    self.focus = Some(id);
                    self.cursor_owner = Some(id);
                }
                let at = at_mouse(self);
                let now = get_time();
                self.caret_at = now;
                let double = self
                    .last_click
                    .is_some_and(|(f, t, c)| f == id && now - t < 0.4 && c.abs_diff(at) <= 1);
                if double && !masked {
                    // A double click selects the word.
                    let chars: Vec<char> = value.chars().collect();
                    let at = at.min(chars.len());
                    let mut a = at;
                    while a > 0 && !chars[a - 1].is_whitespace() {
                        a -= 1;
                    }
                    let mut b = at;
                    while b < chars.len() && !chars[b].is_whitespace() {
                        b += 1;
                    }
                    self.anchor = (b > a).then_some(a);
                    self.cursor = b;
                    self.last_click = None;
                } else {
                    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                    if shift {
                        self.anchor.get_or_insert(self.cursor);
                    } else {
                        self.anchor = None;
                    }
                    self.cursor = at;
                    self.last_click = Some((id, now, at));
                    // (Dragging selects, with a mouse; a finger lifted
                    // already.)
                    if !crate::touch::enabled() {
                        self.active = Some(id);
                    }
                }
            } else if self.focus == Some(id) && end > 0.0 && self.field_hit(r) {
                // The eye: the field keeps the keyboard.
                self.field_tapped = true;
            } else if self.focus == Some(id) {
                self.focus = None;
                self.anchor = None;
            }
        } else if self.down && self.active == Some(id) && self.focus == Some(id) {
            // Dragging selects.
            let at = at_mouse(self);
            if at != self.cursor {
                self.anchor.get_or_insert(self.cursor);
                self.cursor = at;
                self.caret_at = get_time();
            }
        }
        let focused = self.focus == Some(id);
        field_frame(r, focused, r.contains(self.mouse));
        let visible: String = shown[first..last].iter().collect();
        if focused && let Some((a, b)) = self.selection() {
            let (a, b) = (a.clamp(first, last), b.clamp(first, last));
            if b > a {
                let x0 = width_of(self, first, a);
                let x1 = width_of(self, first, b);
                draw_rectangle(
                    r.x + 8.0 + x0,
                    r.y + 5.0,
                    x1 - x0 + 1.0,
                    r.h - 10.0,
                    Color::new(0.75, 0.55, 0.2, 0.45),
                );
            }
        }
        self.text(&visible, r.x + 8.0, r.y + (r.h - size) / 2.0, size, CREAM, false);
        if focused && ((get_time() - self.caret_at) * 2.0) as i64 % 2 == 0 {
            let caret = self.cursor.min(shown.len()).clamp(first, last);
            let w = width_of(self, first, caret);
            draw_line(r.x + 9.0 + w, r.y + 6.0, r.x + 9.0 + w, r.y + r.h - 6.0, 1.5, CREAM);
        }
        submitted
    }

    /// The selected characters of the focused field: (start, end).
    fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }

    /// The keyboard in the focused field. Returns true when Enter is pressed.
    fn edit(&mut self, value: &mut String, max_len: usize, masked: bool) -> bool {
        // AltGr reaches Windows programs as Ctrl+Alt: with it held the keys
        // type (@, #, €, [ ] on many keyboards), they are no shortcuts.
        let altgr = is_key_down(KeyCode::RightAlt);
        let ctrl = (is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper)
            || is_key_down(KeyCode::RightSuper))
            && !altgr;
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let mut chars: Vec<char> = value.chars().collect();
        // The caret moves and erases a whole emoji at a time.
        let mut stops = caret_stops(&chars, masked);
        self.cursor = stop_at(&stops, self.cursor);
        self.anchor = self.anchor.map(|a| stop_at(&stops, a));
        let mut changed = false;
        let mut typed: Vec<char> = Vec::new();
        typed.extend(motion::scripted_text().chars());
        while let Some(c) = get_char_pressed() {
            if takes_char(c, ON_SCREEN_ERASE) && !ctrl {
                typed.push(c);
            }
        }
        // Android's on-screen keyboard erases with U+0008 and U+007F, in
        // order with what it types (it corrects a word as it composes it):
        // played back one by one.
        if typed.iter().any(|c| is_erase(*c)) {
            let mut cursor = self.cursor;
            if let Some((a, b)) = self.selection() {
                chars.drain(a..b);
                cursor = a;
                self.anchor = None;
            }
            for c in std::mem::take(&mut typed) {
                let stops = caret_stops(&chars, masked);
                match c {
                    '\u{8}' if cursor > 0 => {
                        let from = stop_before(&stops, cursor);
                        chars.drain(from..cursor);
                        cursor = from;
                    }
                    '\u{7f}' if cursor < chars.len() => {
                        let to = stop_after(&stops, cursor);
                        chars.drain(cursor..to);
                    }
                    '\u{8}' | '\u{7f}' => {}
                    c => cursor = insert_typed(&mut chars, cursor, &[c], max_len, masked),
                }
            }
            stops = caret_stops(&chars, masked);
            self.cursor = stop_at(&stops, cursor);
            changed = true;
        }
        if ctrl
            && is_key_pressed(KeyCode::V)
            && let Some(text) = macroquad::miniquad::window::clipboard_get()
        {
            typed.extend(pasted(&text));
        }
        if ctrl && is_key_pressed(KeyCode::A) {
            self.anchor = (!chars.is_empty()).then_some(0);
            self.cursor = chars.len();
        }
        let mut selected = self.selection();
        // Ctrl+C with nothing selected copies the whole text, and Ctrl+X
        // cuts it (it copied it and left it there).
        let cutting = ctrl && is_key_pressed(KeyCode::X) && !masked;
        if cutting && selected.is_none() && !chars.is_empty() {
            selected = Some((0, chars.len()));
        }
        if ctrl && (is_key_pressed(KeyCode::C) || cutting) && !masked {
            let text: String = match selected {
                Some((a, b)) => chars[a..b].iter().collect(),
                None => value.clone(),
            };
            macroquad::miniquad::window::clipboard_set(&text);
        }
        let cut = cutting && selected.is_some();
        let erase_back = self.key_fires(KeyCode::Backspace);
        let erase_fwd = self.key_fires(KeyCode::Delete);
        let mut cursor = self.cursor;
        if let Some((a, b)) = selected
            && (erase_back || erase_fwd || cut || !typed.is_empty())
        {
            // Whatever is selected goes first.
            chars.drain(a..b);
            cursor = a;
            self.anchor = None;
            changed = true;
        } else if erase_back && cursor > 0 {
            let from = if ctrl { word_start(&chars, cursor) } else { stop_before(&stops, cursor) };
            chars.drain(from..cursor);
            cursor = from;
            changed = true;
        } else if erase_fwd && cursor < chars.len() {
            let to = if ctrl { word_end(&chars, cursor) } else { stop_after(&stops, cursor) };
            chars.drain(cursor..to);
            changed = true;
        }
        if !typed.is_empty() {
            let at = insert_typed(&mut chars, cursor, &typed, max_len, masked);
            changed |= at != cursor;
            cursor = at;
        }
        if changed {
            // (Two letters brought together by an erase can make a flag.)
            stops = caret_stops(&chars, masked);
            cursor = stop_at(&stops, cursor);
        }
        // Moving the caret; with Shift, the selection follows it.
        let mut moved_to = None;
        if self.key_fires(KeyCode::Left) {
            moved_to = Some(match (selected, shift, ctrl) {
                (Some((a, _)), false, false) => a,
                (_, _, true) => word_start(&chars, cursor),
                _ => stop_before(&stops, cursor),
            });
        }
        if self.key_fires(KeyCode::Right) {
            moved_to = Some(match (selected, shift, ctrl) {
                (Some((_, b)), false, false) => b,
                (_, _, true) => word_end(&chars, cursor),
                _ => stop_after(&stops, cursor),
            });
        }
        if is_key_pressed(KeyCode::Home) || is_key_pressed(KeyCode::Up) {
            moved_to = Some(0);
        }
        if is_key_pressed(KeyCode::End) || is_key_pressed(KeyCode::Down) {
            moved_to = Some(chars.len());
        }
        if let Some(to) = moved_to {
            if shift {
                self.anchor.get_or_insert(cursor);
            } else {
                self.anchor = None;
            }
            cursor = to;
        }
        if changed {
            *value = chars.into_iter().collect();
        }
        if cursor != self.cursor || changed {
            self.caret_at = get_time();
        }
        self.cursor = cursor;
        let mut submitted = false;
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            submitted = true;
            self.anchor = None;
        }
        if key_pressed(KeyCode::Tab) {
            self.tab_move = Some(if shift || motion::scripted_shift() { -1 } else { 1 });
        }
        if is_key_pressed(KeyCode::Escape) {
            self.focus = None;
            self.anchor = None;
            self.escape_taken = true;
        }
        submitted
    }

    /// Esc, for a screen or a dialog to go back: not while a field or a
    /// dialog over it has the keyboard, and not the Esc a field just used
    /// to let go of it.
    pub fn escape(&self) -> bool {
        esc_pressed() && self.focus.is_none() && !self.escape_taken
    }

    /// A square toggle button with no label (the caller draws its content);
    /// returns true when clicked.
    pub fn toggle(&mut self, r: Rect, on: bool) -> bool {
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let sel =
            self.anim(motion::rect_key(motion::id("on"), r), on as u8 as f32, motion::HOVER_RATE);
        let idle = mix(Color::new(0.12, 0.08, 0.05, 1.0), Color::new(0.25, 0.16, 0.09, 1.0), a);
        let bg = mix(
            mix(idle, Color::new(0.38, 0.25, 0.12, 1.0), sel),
            Color::new(0.16, 0.1, 0.06, 1.0),
            p * 0.6,
        );
        let edge = mix(mix(HAIRLINE, Color { a: 0.7, ..GOLD }, a), GOLD, sel);
        raised(press_rect(r, p), BUTTON_RADIUS, bg, edge, 1.0 + 0.6 * sel);
        let clicked = self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// A tab header; returns true when clicked.
    pub fn tab(&mut self, r: Rect, label: &str, selected: bool) -> bool {
        self.tab_with_count(r, label, "", selected)
    }

    /// A tab with a small count at its right end (e.g. "3/14"); the label
    /// keeps clear of it, shrinking if it must.
    pub fn tab_with_count(&mut self, r: Rect, label: &str, count: &str, selected: bool) -> bool {
        self.tab_full(r, None, label, count, selected)
    }

    /// A tab with an icon before its label (filled while it is chosen).
    pub fn tab_with_icon(
        &mut self,
        r: Rect,
        icon: crate::icons::Icon,
        label: &str,
        selected: bool,
    ) -> bool {
        self.tab_full(r, Some(icon), label, "", selected)
    }

    fn tab_full(
        &mut self,
        r: Rect,
        icon: Option<crate::icons::Icon>,
        label: &str,
        count: &str,
        selected: bool,
    ) -> bool {
        self.block(r);
        let hover = self.hit(r, self.mouse);
        let a = self.hover_anim(r, hover && !selected);
        let sel = self.anim(motion::rect_key(motion::id("tab-on"), r), selected as u8 as f32, 22.0);
        // At rest a tab is its label alone: only the one chosen (and the
        // one under the pointer) has a body, so a row of them reads as one
        // line and not as a row of boxes.
        let lit = sel.max(a * 0.55);
        if lit > 0.01 {
            let bg = mix(Color::new(0.25, 0.16, 0.09, 1.0), Color::new(0.38, 0.25, 0.12, 1.0), sel);
            let bg = Color { a: lit, ..bg };
            rrect_gradient(r, BUTTON_RADIUS, shade(bg, 0.06), shade(bg, -0.15));
        }
        // The gold underline glides from the tab left to the one chosen.
        self.tab_underline(r, selected, 8.0, 1.5);
        // Room for the count on the right; the label is centred when that
        // clears it, else moved left (and shrunk only if it must).
        let reserve = if count.is_empty() {
            0.0
        } else {
            let cw = self.text_size(count, 11.0, false).x;
            self.text(count, r.x + r.w - cw - 10.0, r.y + (r.h - 11.0) / 2.0, 11.0, MUTED, false);
            cw + 14.0
        };
        let icon_w = if icon.is_some() { 24.0 } else { 0.0 };
        let (label, size) = self.fitted(label, 15.0, r.w - 16.0 - reserve - icon_w, true);
        let width = self.text_size(&label, size, true).x + icon_w;
        let centre = (r.x + r.w / 2.0).min(r.x + r.w - reserve - 6.0 - width / 2.0);
        let rest = mix(Color::new(CREAM.r, CREAM.g, CREAM.b, 0.66), CREAM, a);
        let color = mix(rest, GOLD, sel);
        if let Some(icon) = icon {
            let c = vec2(centre - width / 2.0 + 9.0, r.y + r.h / 2.0);
            if selected {
                crate::icons::draw_filled(icon, c, 18.0, color);
            } else {
                crate::icons::draw(icon, c, 18.0, color);
            }
        }
        self.text(
            &label,
            centre - width / 2.0 + icon_w,
            r.y + (r.h - size) / 2.0,
            size,
            color,
            true,
        );
        // One of a row: the arrows go along it.
        let run = self.tab_run_key().unwrap_or_else(|| motion::rect_key(motion::id("tab"), r));
        let hit = self.in_group(run, false, selected, |ui| ui.activated(r, hover));
        let clicked = !selected && hit;
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// The gold underline of a row of tabs, under the tab chosen: it glides
    /// there from the tab chosen before. Each tab draws the part of it over
    /// itself (and half the gap to its neighbours), so the tabs drawn later
    /// never cover it. `inset`: how far in from the tab's sides it stops.
    pub fn tab_underline(&mut self, r: Rect, selected: bool, inset: f32, radius: f32) {
        let Some(p) = self.selection_glide(r, selected, false) else { return };
        let bar = Rect::new(p.x + inset, r.y + r.h - 3.0, p.w - 2.0 * inset, 3.0);
        let mine = Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h);
        if bar.overlaps(&mine) {
            motion::push_clip(mine);
            rrect(bar, radius, GOLD);
            motion::pop_clip();
        }
    }

    /// Splits `text` into lines no wider than `width`: at spaces, and also
    /// between Chinese and Japanese characters and at the zero-width spaces
    /// of Thai (see [`break_points`]).
    pub fn wrap(&self, text: &str, width: f32, size: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for (word, spaced) in break_points(text) {
            let candidate = if line.is_empty() {
                word.to_string()
            } else if spaced {
                format!("{line} {word}")
            } else {
                format!("{line}{word}")
            };
            if self.text_size(&candidate, size, false).x <= width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
            // A single word longer than the line: cut it (between
            // characters, never inside an emoji).
            while self.text_size(&line, size, false).x > width && emoji::units(&line).len() > 1 {
                let mut head = 0;
                for (_, end) in emoji::units(&line) {
                    if self.text_size(&line[..end], size, false).x > width {
                        break;
                    }
                    head = end;
                }
                if head == 0 {
                    break;
                }
                let rest = line[head..].to_string();
                line.truncate(head);
                lines.push(std::mem::replace(&mut line, rest));
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// Shortens `text` with an ellipsis to fit `width`.
    pub fn ellipsize(&self, text: &str, width: f32, size: f32) -> String {
        if self.text_size(text, size, false).x <= width {
            return text.to_string();
        }
        format!("{}…", self.start_that_fits(text, size, width, false))
    }

    /// A scrollable chat log (newest at the bottom, against the field)
    /// mixing player messages and what happened in the game. A player's
    /// lines in a row sit under one name, each author in a colour of their
    /// own (the reader's gold, administrators red); the game's notices are
    /// small, quiet and centred. `scroll` counts rows up from the bottom.
    /// `admin`: the reader may delete anyone's lines. Returns the new scroll
    /// and what the reader asked for. `id` names its scroll bar (dragged
    /// with the pointer, like the wheel turns it).
    pub fn chat_log(
        &mut self,
        id: u64,
        r: Rect,
        lines: &[FeedLine],
        me: Option<&str>,
        admin: bool,
        scroll: usize,
    ) -> (usize, Option<ChatAction>) {
        self.chat_log_with(id, r, lines, me, admin, false, ChatTimes::Hover, scroll)
    }

    /// [`Ui::chat_log`], where the reader may also pin lines (`pin`: the
    /// staff, in the lounge), with the times in a column.
    #[allow(clippy::too_many_arguments)]
    pub fn chat_log_ex(
        &mut self,
        id: u64,
        r: Rect,
        lines: &[FeedLine],
        me: Option<&str>,
        admin: bool,
        pin: bool,
        scroll: usize,
    ) -> (usize, Option<ChatAction>) {
        self.chat_log_with(id, r, lines, me, admin, pin, ChatTimes::Column, scroll)
    }

    #[allow(clippy::too_many_arguments)]
    fn chat_log_with(
        &mut self,
        id: u64,
        r: Rect,
        lines: &[FeedLine],
        me: Option<&str>,
        admin: bool,
        pin: bool,
        times: ChatTimes,
        scroll: usize,
    ) -> (usize, Option<ChatAction>) {
        self.block(r);
        const SIZE: f32 = 14.0;
        const NOTE: f32 = 12.0;
        const LINE: f32 = 19.0;
        const GAP: f32 = 6.0;
        // The scroll bar's room on the right.
        const BAR: f32 = 14.0;
        // The times' size, and their column (as wide as the widest time).
        const TIME: f32 = 10.5;
        let time_w = match times {
            ChatTimes::Column => {
                self.text_size(&crate::localtime::clock(12, 59), TIME, false).x + 12.0
            }
            ChatTimes::Hover => 0.0,
        };
        let inner = Rect::new(r.x + 8.0, r.y + 4.0, r.w - 8.0 - BAR - time_w, r.h - 8.0);
        // Wrap only the newest messages that can be shown (measuring text is
        // the expensive part with a long history); all of them while the
        // scroll bar is dragged, which can reach the oldest at once.
        let dragging = self.active == Some(id);
        let budget =
            if dragging { usize::MAX } else { (inner.h / LINE).ceil() as usize + scroll + 24 };
        let mut rows: Vec<LogRow> = Vec::new();
        // The messages wrapped so far (from the newest).
        let mut wrapped = 0;
        let now = crate::game::unix_now();
        let today = crate::localtime::day_of(now);
        for (index, l) in lines.iter().enumerate().rev() {
            wrapped += 1;
            let older = index.checked_sub(1).map(|i| &lines[i]);
            // A new day begins with this line (the lounge's times): its
            // name over it. Lines of today alone need none.
            let day = (times == ChatTimes::Column && l.at > 0).then(|| {
                let d = crate::localtime::day_of(l.at);
                let before = older.filter(|o| o.at > 0).map(|o| crate::localtime::day_of(o.at));
                match before {
                    Some(b) => (b != d).then_some(d),
                    None => (d != today).then_some(d),
                }
            });
            let player = l.kind == FeedKind::Player;
            let author = l.from.as_ref().map(|(n, _)| n.as_str());
            // A line under the one before it: same author, nothing between.
            // (A poll has its author's name over it.)
            let follows = player
                && l.poll.is_none()
                && older.is_some_and(|o| {
                    o.kind == FeedKind::Player
                        && o.deleted.is_none()
                        && o.from.as_ref().map(|(n, _)| n.as_str()) == author
                });
            let text = match l.deleted {
                Some(snook_legend_proto::Deleted::Author) => {
                    crate::i18n::t("(message deleted by its author)").to_string()
                }
                Some(snook_legend_proto::Deleted::Admin) => {
                    crate::i18n::t("(message deleted by an administrator)").to_string()
                }
                None => l.text.clone(),
            };
            let mut block: Vec<LogRow> = Vec::new();
            match (l.kind, &l.from) {
                (FeedKind::Player, Some((name, _))) => {
                    let follows = follows && day.flatten().is_none();
                    let mine = me.is_some_and(|m| m.eq_ignore_ascii_case(name));
                    let color = if l.admin {
                        ADMIN_RED
                    } else if mine {
                        GOLD
                    } else {
                        author_color(name)
                    };
                    let label = format!("{name}: ");
                    let name_w = self.text_size(&label, SIZE, true).x;
                    // A long name in a narrow chat (the table's) has a row
                    // of its own, the words under it: beside it they had a
                    // sliver of room, and ran out of the panel.
                    let own_row = name_w > inner.w * 0.5;
                    let indent = if own_row { 12.0 } else { name_w };
                    if own_row && !follows {
                        block.push(LogRow {
                            name: Some((label.clone(), color)),
                            text: String::new(),
                            start: 0,
                            option: None,
                            poll_end: false,
                            indent,
                            index,
                            centred: false,
                            gap: true,
                            day: false,
                        });
                    }
                    let first = !follows && !own_row;
                    // (Bold runs, and the mentions, drawn bold, are wider
                    // than the wrap measures.)
                    let bold = l.runs.iter().any(|r| r.style.bold) || !l.mentions.is_empty();
                    let room = (inner.w - indent).max(60.0) * if bold { 0.93 } else { 1.0 };
                    let mut from = 0;
                    for (k, w) in self.wrap(&text, room, SIZE).into_iter().enumerate() {
                        let start =
                            text.get(from..).and_then(|t| t.find(&w)).map_or(from, |i| from + i);
                        from = start + w.len();
                        block.push(LogRow {
                            name: (k == 0 && first).then(|| (label.clone(), color)),
                            text: w,
                            start,
                            option: None,
                            poll_end: false,
                            indent,
                            index,
                            centred: false,
                            gap: k == 0 && first,
                            day: false,
                        });
                    }
                    // A poll: a bar for each option, then its votes.
                    if let Some(poll) = l.poll.as_ref().filter(|_| l.deleted.is_none()) {
                        let rows = (0..poll.options.len()).map(|k| (Some(k as u8), false));
                        for (option, poll_end) in rows.chain(std::iter::once((None, true))) {
                            block.push(LogRow {
                                name: None,
                                text: String::new(),
                                start: 0,
                                option,
                                poll_end,
                                indent,
                                index,
                                centred: false,
                                gap: false,
                                day: false,
                            });
                        }
                    }
                }
                _ => {
                    // (A new VIP's line: crowns at its sides instead of the
                    // star, in bold.)
                    let vip = l.vip && l.kind == FeedKind::Announcement;
                    let text = if vip {
                        text.to_string()
                    } else {
                        format!("{}{text}", notice_prefix(l.kind))
                    };
                    let room = (inner.w - if vip { 80.0 } else { 24.0 }).max(60.0);
                    let mut from = 0;
                    for (k, w) in self.wrap(&text, room, NOTE).into_iter().enumerate() {
                        let start =
                            text.get(from..).and_then(|t| t.find(&w)).map_or(from, |i| from + i);
                        from = start + w.len();
                        block.push(LogRow {
                            name: None,
                            text: w,
                            start,
                            option: None,
                            poll_end: false,
                            indent: 0.0,
                            index,
                            centred: true,
                            gap: k == 0,
                            day: false,
                        });
                    }
                }
            }
            if let Some(Some(_)) = day {
                let label = crate::localtime::day_label(l.at, now);
                block.insert(
                    0,
                    LogRow {
                        name: None,
                        text: label,
                        start: 0,
                        option: None,
                        poll_end: false,
                        indent: 0.0,
                        index,
                        centred: true,
                        gap: true,
                        day: true,
                    },
                );
            }
            block.append(&mut rows);
            rows = block;
            if rows.len() >= budget {
                break;
            }
        }
        // Heights, from the oldest row kept: the first one needs no gap.
        let height =
            |rows: &[LogRow], i: usize| LINE + if rows[i].gap && i > 0 { GAP } else { 0.0 };
        // How far up the log scrolls: until its first row is at the top.
        let mut fit = 0.0;
        let mut top_rows = 0;
        for i in 0..rows.len() {
            fit += height(&rows, i);
            if fit > inner.h {
                break;
            }
            top_rows += 1;
        }
        let max_scroll = rows.len().saturating_sub(top_rows.max(1));
        let mut scroll = scroll.min(max_scroll);
        // The log moves smoothly: how far up it is shown (in units, from
        // the bottom) eases toward where `scroll` puts it. State kept per
        // log: [shown offset, shown rows (the thumb), wheel left over],
        // and how many lines it had.
        let key = motion::mix(motion::id("chat-log"), id);
        let height_of = |rows: &[LogRow], i: usize| LINE + if rows[i].gap { GAP } else { 0.0 };
        let px_of = |rows: &[LogRow], s: usize| -> f32 {
            (rows.len().saturating_sub(s)..rows.len()).map(|i| height_of(rows, i)).sum()
        };
        // (The slot keeps the newest line as it was last frame, and how
        // many lines there were.)
        let newest = lines.last().map_or(0, log_key);
        let (mut shown, mut shown_rows, mut carry, before, before_len) =
            self.with_slot(key, [0.0, scroll as f32, 0.0, 0.0], |slot| {
                let before = (slot.aux, slot.v[3] as usize);
                slot.aux = newest;
                slot.v[3] = lines.len() as f32;
                (slot.v[0], slot.v[1], slot.v[2], before.0, before.1)
            });
        // New lines: those after last frame's newest. A long log drops its
        // oldest as they come, so that one is looked for where it was or
        // a little before (counting the lines went wrong once the log was
        // full, and what was being read jumped at each one). One that is
        // gone (its text replaced, the log cleared) brings none.
        let first_new = if before == i64::MIN || before == newest {
            None
        } else if before == 0 {
            Some(0)
        } else {
            let upto = before_len.min(lines.len());
            lines[..upto].iter().rposition(|l| log_key(l) == before).map(|i| i + 1)
        };
        // At the bottom they slide up into place; further up, what is
        // being read stays where it is.
        if let Some(first_new) = first_new.filter(|&f| f < lines.len()) {
            let added: Vec<usize> =
                (0..rows.len()).filter(|&i| rows[i].index >= first_new).collect();
            let px: f32 = added.iter().map(|&i| height_of(&rows, i)).sum();
            shown += px;
            if scroll > 0 {
                scroll = (scroll + added.len()).min(rows.len().saturating_sub(top_rows.max(1)));
                shown_rows += added.len() as f32;
            }
        }
        if r.contains(self.mouse) && !self.wheel_taken {
            let units = scroll::wheel_units(self.wheel);
            if units != 0.0 {
                self.wheel_taken = true;
                // Rows up (positive) for the wheel turned up; what is left
                // of a touchpad's small steps waits for the next.
                let rows_up = -units * 0.6 / LINE + carry;
                let whole = rows_up.trunc();
                carry = rows_up - whole;
                scroll = (scroll as i64 + whole as i64).clamp(0, max_scroll as i64) as usize;
            }
        }
        // A touch screen: the log follows a finger dragged on it, as any
        // list does (there is no wheel; the bar is thin). A press that
        // doesn't move stays a tap, on a name or a link.
        if crate::touch::enabled() {
            if self.pressed && r.contains(self.mouse) && self.mouse.x < r.x + r.w - BAR {
                self.log_grab = Some((id, self.mouse.y, scroll, false));
            }
            if let Some((grab, y0, from, dragging)) = self.log_grab
                && grab == id
            {
                let dy = self.mouse.y - y0;
                if !self.down {
                    self.log_grab = None;
                } else if dragging || dy.abs() > 8.0 {
                    if !dragging {
                        // The press is a drag now, not a tap on what it hit.
                        self.press_at = vec2(-1.0e6, -1.0e6);
                    }
                    self.log_grab = Some((id, y0, from, true));
                    let rows_up = from as f32 + dy / LINE;
                    scroll = rows_up.round().clamp(0.0, max_scroll as f32) as usize;
                }
            }
        }
        // The scroll bar: its thumb is as long as the part shown, and is
        // dragged (a press on the track brings it there). The rows of the
        // messages not wrapped yet are reckoned from the ones that are.
        let total = if wrapped >= lines.len() || wrapped == 0 {
            rows.len()
        } else {
            rows.len() + (lines.len() - wrapped) * rows.len() / wrapped
        };
        let reach = total.saturating_sub(top_rows.max(1)).max(max_scroll);
        let mut bar = None;
        if reach > 0 {
            let track = Rect::new(r.x + r.w - 10.0, r.y + 6.0, 6.0, r.h - 12.0);
            let hold = Rect::new(r.x + r.w - BAR, r.y, BAR, r.h);
            let thumb_h = (track.h * top_rows as f32 / total.max(1) as f32).max(20.0).min(track.h);
            let travel = (track.h - thumb_h).max(1.0);
            let thumb_y =
                |scroll: f32| track.y + travel * (1.0 - scroll.min(reach as f32) / reach as f32);
            let y = thumb_y(scroll as f32);
            if self.pressed && hold.contains(self.mouse) {
                // Taken where it was pressed; from the track, by its middle.
                self.scroll_grab = if self.mouse.y >= y && self.mouse.y <= y + thumb_h {
                    self.mouse.y - y
                } else {
                    thumb_h / 2.0
                };
            }
            let drag = self.drag_area(id, hold);
            if let Drag::Held(p) = drag {
                let f = ((p.y - self.scroll_grab - track.y) / travel).clamp(0.0, 1.0);
                scroll = (((1.0 - f) * reach as f32).round() as usize).min(max_scroll);
            }
            let lit = matches!(drag, Drag::Held(_) | Drag::Hover);
            bar = Some((track, thumb_h, lit));
        }
        // Eased toward where it should be (at once with reduced motion).
        let dt = motion::dt();
        let target = px_of(&rows, scroll);
        if motion::reduced() {
            shown = target;
            shown_rows = scroll as f32;
        } else {
            shown = motion::follow(shown, target, 16.0, dt, 0.25);
            shown_rows = motion::follow(shown_rows, scroll as f32, 16.0, dt, 0.01);
        }
        self.with_slot(key, [0.0; 4], |slot| {
            slot.v[0] = shown;
            slot.v[1] = shown_rows;
            slot.v[2] = carry;
        });
        if let Some((track, thumb_h, lit)) = bar {
            let travel = (track.h - thumb_h).max(1.0);
            let ty = track.y + travel * (1.0 - shown_rows.clamp(0.0, reach as f32) / reach as f32);
            rrect(track, 3.0, Color::new(1.0, 1.0, 1.0, if lit { 0.10 } else { 0.05 }));
            let thumb = Rect::new(track.x, ty, track.w, thumb_h);
            rrect(thumb, 3.0, Color::new(GOLD.r, GOLD.g, GOLD.b, if lit { 0.9 } else { 0.5 }));
        }
        // Laid out from the bottom up: the newest against the field, the
        // whole moved down by how far up it is shown (rows cut by the
        // edges are clipped there).
        let k = raster_scale();
        let mut bottom = inner.y + inner.h + (shown * k).round() / k;
        let mut placed: Vec<(usize, f32)> = Vec::new();
        for i in (0..rows.len()).rev() {
            let y = bottom - LINE;
            if y + LINE < inner.y - 0.5 {
                break;
            }
            if y < inner.y + inner.h + 0.5 {
                placed.push((i, y));
            }
            bottom = y - if rows[i].gap { GAP } else { 0.0 };
        }
        placed.reverse();
        let view = Rect::new(r.x, inner.y, r.w, inner.h);
        let clipped = shown > 0.01 || rows.len() > top_rows;
        if clipped {
            motion::push_clip(view);
        }
        // The message under the pointer, if it may be deleted by this reader.
        let under = placed
            .iter()
            .find(|(i, y)| {
                !rows[*i].day
                    && view.contains(self.mouse)
                    && self.mouse.y >= *y
                    && self.mouse.y < y + LINE
            })
            .map(|(i, _)| rows[*i].index);
        let hovered = under.filter(|&i| {
            let l = &lines[i];
            let mine =
                me.is_some_and(|m| l.from.as_ref().is_some_and(|(n, _)| n.eq_ignore_ascii_case(m)));
            l.id > 0 && l.deleted.is_none() && l.kind == FeedKind::Player && (mine || admin || pin)
        });
        let mut action = None;
        let mut buttons_drawn = false;
        for &(i, y) in &placed {
            let row = &rows[i];
            let line = &lines[row.index];
            let deleted = line.deleted.is_some();
            let pending = line.pending;
            let soft = |c: Color| if pending { Color::new(c.r, c.g, c.b, c.a * 0.5) } else { c };
            if hovered == Some(row.index) {
                draw_rectangle(
                    r.x + 2.0,
                    y - 1.0,
                    r.w - 4.0,
                    LINE,
                    Color::new(1.0, 1.0, 1.0, 0.05),
                );
            }
            // A line that mentions the reader is lit.
            let mentions_me =
                me.is_some_and(|m| line.mentions.iter().any(|x| x.eq_ignore_ascii_case(m)));
            if mentions_me && !deleted {
                draw_rectangle(r.x + 2.0, y - 1.0, 3.0, LINE, GOLD);
                draw_rectangle(
                    r.x + 2.0,
                    y - 1.0,
                    r.w - 4.0,
                    LINE,
                    Color::new(GOLD.r, GOLD.g, GOLD.b, 0.08),
                );
            }
            if row.day {
                let w = self.text_size(&row.text, 10.5, true).x + 16.0;
                let pill = Rect::new(inner.x + (inner.w + time_w - w) / 2.0, y + 1.0, w, 17.0);
                rrect(pill, 8.5, Color::new(0.13, 0.10, 0.075, 0.96));
                rrect_lines(pill, 8.5, 1.0, HAIRLINE);
                self.text(&row.text, pill.x + 8.0, pill.y + 3.0, 10.5, MUTED, true);
                continue;
            }
            // When it was written: in the column on an author's first line
            // (a clock while it waits for the server), or on the line under
            // the pointer; the buttons of a hovered line take its place.
            let first_row = row.name.is_some();
            // (Hovered, a line under its author's first shows its own time
            // too, on its first row.)
            let line_starts = i == 0 || rows[i - 1].index != row.index;
            let shows_time = match times {
                ChatTimes::Column => first_row && hovered != Some(row.index),
                ChatTimes::Hover => under == Some(row.index) && line_starts,
            };
            if shows_time && line.kind == FeedKind::Player && !deleted {
                let right = r.x + r.w - BAR - 4.0;
                if pending {
                    let at = vec2(right - 13.0, y + 3.0);
                    crate::dm::draw_tick(crate::dm::Tick::Sending, at);
                } else if line.at > 0 {
                    let time = crate::localtime::time_of_day(line.at);
                    let tw = self.text_size(&time, TIME, false).x;
                    let tr = Rect::new(right - tw, y + 2.0, tw, LINE - 2.0);
                    if times == ChatTimes::Hover {
                        let bg = Rect::new(tr.x - 6.0, y - 1.0, tw + 10.0, LINE);
                        rrect(bg, 4.0, Color::new(0.08, 0.055, 0.04, 0.92));
                    }
                    let c = Color::new(MUTED.r, MUTED.g, MUTED.b, 0.7);
                    self.text(&time, tr.x, y + (SIZE - TIME) * 0.5 + 1.0, TIME, c, false);
                    if times == ChatTimes::Column && self.hovering(tr) {
                        self.tooltip(&crate::localtime::when_full(line.at, now), tr);
                    }
                }
            }
            if row.centred && line.vip && line.kind == FeedKind::Announcement {
                // Someone became VIP: a gold band, the text in gold between
                // two crowns.
                let band = Rect::new(inner.x + 2.0, y - 1.0, inner.w - 4.0, LINE);
                rrect(band, 6.0, Color::new(GOLD.r, GOLD.g, GOLD.b, 0.14));
                rrect_lines(band, 6.0, 1.0, Color::new(GOLD.r, GOLD.g, GOLD.b, 0.5));
                let cx = inner.x + inner.w / 2.0;
                let ty = y + (SIZE - NOTE) * 0.5 + 1.0;
                let w = self.text_size(&row.text, NOTE, true).x;
                self.text_centered(&row.text, cx, ty, NOTE, GOLD, true);
                let mid = y + LINE / 2.0 - 1.0;
                for side in [-1.0, 1.0] {
                    let at = vec2(cx + side * (w / 2.0 + 13.0), mid);
                    crate::icons::draw(crate::icons::Icon::Crown, at, NOTE + 2.0, GOLD);
                }
                continue;
            }
            if row.centred {
                let color = match line.kind {
                    FeedKind::Announcement => Color::new(1.0, 0.88, 0.6, 0.95),
                    FeedKind::Alert => Color::new(0.86, 0.66, 0.56, 0.85),
                    _ => Color::new(0.68, 0.63, 0.56, 0.8),
                };
                let cx = inner.x + inner.w / 2.0;
                let ty = y + (SIZE - NOTE) * 0.5 + 1.0;
                // (The staff's announcements may have links.)
                let full = format!("{}{}", notice_prefix(line.kind), line.text);
                let links = link_spans(&full, &line.links);
                if links.is_empty() {
                    self.text_centered(&row.text, cx, ty, NOTE, color, false);
                } else {
                    let w = self.text_size(&row.text, NOTE, false).x;
                    let at = vec2(cx - w / 2.0, ty);
                    if let Some(l) =
                        self.linked_row(&full, &row.text, row.start, &links, at, NOTE, color)
                    {
                        action = Some(ChatAction::Link(l));
                    }
                }
                continue;
            }
            if let Some((name, color)) = &row.name {
                self.text(name, inner.x, y, SIZE, soft(*color), true);
            }
            if (row.option.is_some() || row.poll_end)
                && let Some(poll) = line.poll.as_ref()
            {
                let mine = me.is_some_and(|m| {
                    line.from.as_ref().is_some_and(|(n, _)| n.eq_ignore_ascii_case(m))
                });
                let area = Rect::new(inner.x + row.indent, y, inner.w - row.indent - 4.0, LINE);
                if let Some(a) = self.poll_row(area, line.id, poll, row.option, mine || pin) {
                    action = Some(a);
                }
                continue;
            }
            let color = if deleted { Color::new(0.62, 0.56, 0.5, 0.8) } else { CREAM };
            let size = if deleted { 13.0 } else { SIZE };
            let links = if deleted { Vec::new() } else { link_spans(&line.text, &line.links) };
            if deleted || (line.runs.is_empty() && line.mentions.is_empty() && links.is_empty()) {
                self.text(
                    &row.text,
                    inner.x + row.indent,
                    y + (SIZE - size) * 0.5,
                    size,
                    soft(color),
                    false,
                );
            } else {
                // A VIP's or the staff's styles, the players it mentions in
                // gold (a click opens a profile), its links (a click opens
                // one).
                let at = vec2(inner.x + row.indent, y + (SIZE - size) * 0.5);
                let pieces = styled_pieces(
                    &line.text,
                    &row.text,
                    row.start,
                    &line.runs,
                    &line.mentions,
                    &links,
                );
                if let Some(a) = self.styled_row(&pieces, at, size, color, pending) {
                    action = Some(a);
                }
            }
            // Delete buttons on the hovered message's first row on screen.
            if hovered == Some(row.index) && !buttons_drawn {
                buttons_drawn = true;
                let id = line.id;
                let mut bx = r.x + r.w - BAR - 22.0;
                let b = Rect::new(bx, y - 1.0, 20.0, 18.0);
                let tip = crate::i18n::t("Delete (it shows as deleted)");
                let mine = me.is_some_and(|m| {
                    line.from.as_ref().is_some_and(|(n, _)| n.eq_ignore_ascii_case(m))
                });
                if (mine || admin)
                    && self.icon_button_ex(b, crate::icons::Icon::Close, tip, true, true)
                {
                    action = Some(ChatAction::Delete { id, silent: false });
                }
                if pin {
                    bx -= 24.0;
                    let b = Rect::new(bx, y - 1.0, 20.0, 18.0);
                    let tip = crate::i18n::t("Pin at the top of the chat");
                    if self.icon_button_ex(b, crate::icons::Icon::Star, tip, true, true) {
                        action = Some(ChatAction::Pin { id });
                    }
                }
                if admin {
                    bx -= 24.0;
                    let b = Rect::new(bx, y - 1.0, 20.0, 18.0);
                    let tip = crate::i18n::t("Remove without a trace");
                    if self.icon_button_ex(b, crate::icons::Icon::Minus, tip, true, true) {
                        action = Some(ChatAction::Delete { id, silent: true });
                    }
                }
            }
        }
        // (No fades: a chat lies on its own darker box, or over the table.)
        if clipped {
            motion::pop_clip();
        }
        // Newer lines below: a pill to bring them back.
        if scroll > 0 {
            let label = crate::i18n::t("▼ newer messages");
            let w = self.text_size(label, 12.0, true).x + 20.0;
            let pill = Rect::new(r.x + (r.w - w) / 2.0, r.y + r.h - 26.0, w, 20.0);
            rrect(pill, 10.0, Color::new(0.12, 0.09, 0.06, 0.95));
            rrect_lines(pill, 10.0, 1.0, GOLD);
            self.text_centered(label, pill.x + pill.w / 2.0, pill.y + 4.0, 12.0, GOLD, true);
            if self.hovering(pill) && self.released_in(pill) {
                scroll = 0;
                // (The click is the pill's, not the link or name under it.)
                action = None;
            }
        }
        if rows.is_empty() {
            let msg = crate::i18n::t("No messages yet.");
            self.text_centered(msg, r.x + r.w / 2.0, r.y + r.h / 2.0 - 7.0, 13.0, MUTED, false);
        }
        (scroll, action)
    }

    /// A square button with an icon; `tip` is shown while hovering.
    pub fn icon_button(
        &mut self,
        r: Rect,
        icon: crate::icons::Icon,
        tip: &str,
        enabled: bool,
    ) -> bool {
        self.icon_button_ex(r, icon, tip, enabled, false)
    }

    /// Like [`Ui::icon_button`]; `subtle` draws it without a background until hovered.
    pub fn icon_button_ex(
        &mut self,
        r: Rect,
        icon: crate::icons::Icon,
        tip: &str,
        enabled: bool,
        subtle: bool,
    ) -> bool {
        self.block(r);
        let hover = enabled && self.hit(r, self.mouse);
        let (a, p) = self.hover_press(r, hover, self.held(r));
        let body = press_rect(r, p);
        let rest = if subtle {
            Color::new(0.05, 0.035, 0.025, 0.0)
        } else if !enabled {
            Color::new(0.1, 0.075, 0.055, 0.85)
        } else {
            Color::new(0.21, 0.145, 0.085, 0.95)
        };
        let lit = mix(rest, Color::new(0.33, 0.225, 0.125, 0.97), if enabled { a } else { 0.0 });
        let bg = mix(lit, Color::new(0.19, 0.125, 0.075, 1.0), p);
        let radius = (r.h * 0.26).min(BUTTON_RADIUS);
        if !subtle || a > 0.01 {
            let edge = if enabled {
                mix(
                    if subtle { Color { a: 0.0, ..HAIRLINE } } else { HAIRLINE },
                    Color { a: 0.8, ..GOLD },
                    a,
                )
            } else {
                Color::new(1.0, 1.0, 1.0, 0.04)
            };
            raised(body, radius, bg, edge, 1.0);
        } else {
            rrect(body, radius, bg);
        }
        let rest = if subtle { Color::new(CREAM.r, CREAM.g, CREAM.b, 0.7) } else { CREAM };
        let color = if !enabled { Color::new(0.5, 0.45, 0.4, 0.6) } else { mix(rest, GOLD, a) };
        let size = r.h * 0.52 * (1.0 - 0.06 * p);
        crate::icons::draw(icon, vec2(r.x + r.w / 2.0, r.y + r.h / 2.0 + p * 0.5), size, color);
        // Also when it can't be used now: what it is, all the same.
        if (self.hit(r, self.mouse) || self.focused(r)) && !tip.is_empty() {
            self.tooltip(tip, r);
        }
        let clicked = enabled && self.activated(r, hover);
        if clicked {
            self.note_click();
        }
        clicked
    }

    /// A small dark label under (or above, near the bottom) `anchor`. It is
    /// drawn at the end of the frame, on top of the whole interface; only the
    /// last one asked for in a frame is shown.
    pub fn tooltip(&self, text: &str, anchor: Rect) {
        // A touch screen: the tip of a long press (a tap shows none).
        if crate::touch::enabled() && (!self.down || get_time() - self.press_time < LONG_PRESS) {
            return;
        }
        let text = text.to_string();
        // Where it is on screen: hints are drawn when nothing moves.
        let anchor = motion::xf().rect(anchor);
        let mut list = self.overlays.borrow_mut();
        list.retain(|(o, _)| !o.tooltip);
        list.push((
            Overlay {
                tooltip: true,
                draw: Box::new(move |ui: &Ui| {
                    // One line or several (a line break, or a text wider
                    // than the window), never wider than the window.
                    let room = (vw() - 26.0).max(60.0);
                    let lines: Vec<String> = text
                        .split('\n')
                        .flat_map(|l| {
                            if ui.text_size(l, 13.0, true).x <= room {
                                vec![l.to_string()]
                            } else {
                                // (Measured in regular type: bold is a little wider.)
                                ui.wrap(l, room * 0.9, 13.0)
                            }
                        })
                        .collect();
                    let widest =
                        lines.iter().map(|l| ui.text_size(l, 13.0, true).x).fold(0.0, f32::max);
                    let w = widest + 18.0;
                    let h = 24.0 + 17.0 * (lines.len().max(1) - 1) as f32;
                    let below = anchor.y + anchor.h + h + 6.0 < vh();
                    let y = if below {
                        anchor.y + anchor.h + 6.0
                    } else {
                        (anchor.y - h - 6.0).max(2.0)
                    };
                    let x = clamp_soft(anchor.x + anchor.w / 2.0 - w / 2.0, 4.0, vw() - w - 4.0);
                    let r = Rect::new(x, y, w, h);
                    let radius = if lines.len() > 1 { 9.0 } else { 12.0 };
                    rrect(r, radius, Color::new(0.0, 0.0, 0.0, 0.9));
                    rrect_lines(r, radius, 1.0, Color::new(BORDER.r, BORDER.g, BORDER.b, 0.7));
                    for (k, line) in lines.iter().enumerate() {
                        ui.text(line, r.x + 9.0, r.y + 5.0 + 17.0 * k as f32, 13.0, CREAM, true);
                    }
                }),
            },
            crate::paint::opacity(),
        ));
    }

    /// Draws `f` at the end of the frame, over the whole interface (hover
    /// cards and hints that must never end up under a panel).
    pub fn overlay(&self, f: impl FnOnce(&Ui) + 'static) {
        self.overlays
            .borrow_mut()
            .push((Overlay { tooltip: false, draw: Box::new(f) }, crate::paint::opacity()));
    }

    /// Draws this frame's hover hints over everything drawn so far. Call
    /// once, after the rest of the interface (in interface units).
    pub fn draw_overlays(&self) {
        // Hints float above everything: they are not held to any panel,
        // nor moved with what was drawn last.
        motion::reset_xf();
        motion::apply_cursor();
        // Dialogs closed go out (over everything but the hints); the
        // keyboard's focus is ringed.
        ghost::end_frame();
        self.focus_ring();
        self.panels.borrow_mut().clear();
        let list = std::mem::take(&mut *self.overlays.borrow_mut());
        let before = crate::paint::opacity();
        for (o, alpha) in list {
            crate::paint::set_opacity(alpha);
            (o.draw)(self);
        }
        crate::paint::set_opacity(before);
    }

    /// A player's name as it is written everywhere: their league's emblem,
    /// their flag (if any) and the name in the league's colour. Returns the
    /// width used.
    pub fn player_name(
        &self,
        p: &snook_legend_proto::PlayerInfo,
        x: f32,
        y: f32,
        size: f32,
        max_w: f32,
    ) -> f32 {
        self.player_name_in(p, x, y, size, max_w, name_color(p))
    }

    /// [`Ui::player_name`] in a list where the league's emblem stands by
    /// the name: the name itself in the text's colour (an administrator's
    /// stays red, a style from the shop stays as bought), so a list is not
    /// a column of colours.
    pub fn player_name_quiet(
        &self,
        p: &snook_legend_proto::PlayerInfo,
        x: f32,
        y: f32,
        size: f32,
        max_w: f32,
    ) -> f32 {
        let admin = p.role == snook_legend_proto::Role::Admin;
        self.player_name_in(p, x, y, size, max_w, if admin { ADMIN_RED } else { CREAM })
    }

    #[allow(clippy::too_many_arguments)]
    fn player_name_in(
        &self,
        p: &snook_legend_proto::PlayerInfo,
        x: f32,
        y: f32,
        size: f32,
        max_w: f32,
        color: Color,
    ) -> f32 {
        let crown = if p.vip { size + 4.0 } else { 0.0 };
        let w = match name_style(p) {
            Some((a, b)) => {
                let fh = (size * 0.78).round();
                let mut used = 0.0;
                if self.flag(&p.country, x, y + (size - fh) / 2.0 + 1.0, fh) {
                    used = crate::flags::width(fh) + 6.0;
                }
                let name = self.ellipsize(&p.username, max_w - crown - used, size);
                self.styled_text(&name, x + used, y, size, a, b, true);
                used + self.text_size(&name, size, true).x
            }
            None => self.name_with_flag(&p.username, &p.country, color, x, y, size, max_w - crown),
        };
        // The shop frame: a thin line of its colours under the name.
        if let Some(snook_legend_proto::shop::Look::Frame { a, b, .. }) =
            snook_legend_proto::shop::item(&p.frame).map(|i| i.look)
            && p.frame != "frame_none"
        {
            let ca = Color::from_rgba(a[0], a[1], a[2], 220);
            let cb = Color::from_rgba(b[0], b[1], b[2], 220);
            crate::paint::draw_rectangle(x, y + size + 1.0, w * 0.5, 2.0, ca);
            crate::paint::draw_rectangle(x + w * 0.5, y + size + 1.0, w * 0.5, 2.0, cb);
        }
        if p.vip {
            // VIP members: a small gold crown after the name.
            crate::icons::draw(
                crate::icons::Icon::Crown,
                vec2(x + w + 4.0 + size * 0.45, y + size * 0.55),
                size * 0.8,
                GOLD,
            );
        }
        w + crown
    }

    /// A country's flag (see [`crate::flags::draw`]) that says the
    /// country's name under the pointer: not every flag is known at a
    /// glance. Whether there was one to draw.
    pub fn flag(&self, code: &str, x: f32, y: f32, h: f32) -> bool {
        let drawn = crate::flags::draw(code, x, y, h);
        if drawn {
            let r = Rect::new(x, y, crate::flags::width(h), h);
            if self.hovering(r) {
                let name = crate::flags::name(code);
                if !name.is_empty() {
                    self.tooltip(name, r);
                }
            }
        }
        drawn
    }

    /// A flag and a name in `color`. Returns the width used.
    #[allow(clippy::too_many_arguments)]
    pub fn name_with_flag(
        &self,
        name: &str,
        country: &str,
        color: Color,
        x: f32,
        y: f32,
        size: f32,
        max_w: f32,
    ) -> f32 {
        let fh = (size * 0.78).round();
        let mut used = 0.0;
        if self.flag(country, x, y + (size - fh) / 2.0 + 1.0, fh) {
            used = crate::flags::width(fh) + 6.0;
        }
        let name = self.ellipsize(name, max_w - used, size);
        self.text(&name, x + used, y, size, color, true);
        used + self.text_size(&name, size, true).x
    }

    /// A rounded pill with short text (a tag such as "rated").
    pub fn pill(&self, text: &str, x: f32, y: f32, color: Color) -> f32 {
        let w = self.text_size(text, 11.0, true).x + 12.0;
        let r = Rect::new(x, y, w, 17.0);
        rrect(r, 8.5, Color::new(color.r, color.g, color.b, 0.16));
        rrect_lines(r, 8.5, 1.0, Color::new(color.r, color.g, color.b, 0.6));
        self.text(text, x + 6.0, y + 2.5, 11.0, color, true);
        w
    }

    /// True if the left button was released over `r` this frame (a click).
    /// The button was let go this frame after being pressed inside `r`:
    /// a press that started elsewhere (dragging the power, the spin, the
    /// aim) and ends over a button is not a click on it.
    /// Pressed with the keyboard's focus too (Enter or Space).
    pub fn released_in(&self, r: Rect) -> bool {
        let by_key = self.focus_item(r, None);
        self.clickable(r);
        by_key || (self.released && r.contains(self.press_at))
    }

    /// Clicked: pressed and let go on `r` (or pressed with the keyboard's
    /// focus).
    pub fn clicked(&self, r: Rect) -> bool {
        self.activated(r, r.contains(self.mouse))
    }

    /// Clicked, `hover` saying whether the pointer is on it (a widget that
    /// is lit only in some states passes its own), or pressed with the
    /// keyboard's focus. It takes the focus either way.
    pub fn activated(&self, r: Rect, hover: bool) -> bool {
        let by_key = self.focus_item(r, None);
        self.clickable(r);
        by_key || (hover && self.released && self.hit(r, self.press_at))
    }

    /// The press being let go of began on `r` itself, not on the
    /// fingertip's margin around it (see [`Ui::hit`]): what must never be
    /// pressed by a near miss (the shot) asks it too.
    pub fn began_on(&self, r: Rect) -> bool {
        r.contains(self.press_at)
    }

    /// Over a text field, the pointer is the text cursor.
    fn text_cursor(&self, r: Rect) {
        if r.contains(self.mouse) && self.active.is_none() {
            motion::want_cursor(macroquad::miniquad::CursorIcon::Text);
        }
    }

    /// `r` can be clicked: the pointer is a hand over it.
    pub fn clickable(&self, r: Rect) {
        if r.contains(self.mouse) && self.active.is_none() {
            motion::want_cursor(macroquad::miniquad::CursorIcon::Pointer);
        }
    }

    /// A floating panel or popover (the match's chat, the spin panel)
    /// closes when the button is pressed anywhere outside it: true when it
    /// was pressed this frame outside every one of `keep` (the panel, and
    /// the buttons that open it or belong to it). The press still reaches
    /// what is under it, so a click on the table closes the chat and aims.
    /// Never while the input is suspended (a faded HUD, a dialog above).
    pub fn pressed_outside(&self, keep: &[Rect]) -> bool {
        self.pressed && !keep.iter().any(|r| r.contains(self.mouse))
    }

    /// A dialog over a dimmed screen closes when the dimmed part is
    /// pressed, as with its Cancel or Close: true when the button was
    /// pressed this frame outside `panel`. That press is spent, so nothing
    /// under the dimming acts when it is let go.
    pub fn dismissed(&mut self, panel: Rect) -> bool {
        if self.pressed && !panel.contains(self.mouse) {
            self.pressed = false;
            self.press_at = vec2(-1.0e6, -1.0e6);
            true
        } else {
            false
        }
    }

    pub fn hovering(&self, r: Rect) -> bool {
        self.hit(r, self.mouse)
    }

    /// Whether `p` (the pointer, or where the press began) is on `r`. On a
    /// touch screen a fingertip also takes a small target from around it:
    /// `r` grown to a finger's size (about 7 mm, never more than 16 units
    /// on a side), unless another target is nearer the finger (last
    /// frame's, on the screen). The game looks no different; it only
    /// answers a finger as a phone's own apps do.
    fn hit(&self, r: Rect, p: Vec2) -> bool {
        if !crate::touch::enabled() {
            return r.contains(p);
        }
        let screen = motion::xf().rect(r);
        self.targets.borrow_mut().push(screen);
        if r.contains(p) {
            return true;
        }
        let finger = crate::touch::finger_units();
        let pad = |side: f32| ((finger - side) / 2.0).clamp(0.0, 16.0);
        let (px, py) = (pad(r.w), pad(r.h));
        let grown = Rect::new(r.x - px, r.y - py, r.w + 2.0 * px, r.h + 2.0 * py);
        if !grown.contains(p) {
            return false;
        }
        let at = motion::xf().point(p);
        if !motion::clip_contains(at) {
            return false;
        }
        let ours = rect_distance(screen, at);
        let same = |t: &Rect| {
            (t.x - screen.x).abs() < 1.5
                && (t.y - screen.y).abs() < 1.5
                && (t.w - screen.w).abs() < 1.5
                && (t.h - screen.h).abs() < 1.5
        };
        !self.last_targets.iter().any(|t| !same(t) && rect_distance(*t, at) < ours)
    }

    /// A dense page (the lounge, the shop, a profile…), drawn by `f`: on a
    /// phone it is laid out on a smaller screen and drawn larger, so its
    /// text and buttons are as large as a phone's own apps make theirs
    /// ([`crate::touch::page_zoom`]), never so much that it has less than
    /// `height` units to lay itself out in; everywhere else, as it is. The
    /// page's code needs nothing of its own: [`vw`] and [`vh`] give it the
    /// smaller screen, and the pointer, the clips and the fields follow.
    pub fn page<R>(&mut self, height: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
        let zoom = self.zoom_begin(crate::touch::page_zoom(height));
        let out = f(self);
        self.zoom_end(zoom);
        out
    }

    /// What follows is drawn `z` times larger, from the top left corner,
    /// until [`Ui::zoom_end`]: laid out on a screen as much smaller ([`vw`]
    /// and [`vh`]), its text rasterized sharp, the pointer, the clips and
    /// the fields following (the bars at the table on a phone, see
    /// `crate::hud`; a dense page, see [`Ui::page`]).
    pub fn zoom_begin(&mut self, z: f32) -> Zoom {
        if (z - 1.0).abs() < 1.0e-3 {
            return Zoom(None);
        }
        let fx = self.push_fx(Vec2::ZERO, z, Vec2::ZERO, 1.0);
        let outer = ZOOM.with(|c| c.replace(c.get() * z));
        Zoom(Some((fx, outer)))
    }

    /// Ends what [`Ui::zoom_begin`] began.
    pub fn zoom_end(&mut self, zoom: Zoom) {
        if let Some((fx, outer)) = zoom.0 {
            ZOOM.with(|c| c.set(outer));
            self.pop_fx(fx);
        }
    }

    /// A row of joined toggle buttons; returns the index clicked.
    pub fn segmented(&mut self, r: Rect, options: &[&str], selected: usize) -> Option<usize> {
        self.block(r);
        let n = options.len().max(1) as f32;
        let w = r.w / n;
        rrect(r, BUTTON_RADIUS, Color::new(0.05, 0.035, 0.025, 1.0));
        let cell = |i: usize| Rect::new(r.x + i as f32 * w, r.y, w, r.h);
        let inset = |c: Rect| Rect::new(c.x + 3.0, c.y + 3.0, c.w - 6.0, c.h - 6.0);
        // The chosen one's plate glides to the option clicked.
        if selected < options.len() {
            let key = motion::rect_key(motion::id("segmented"), r);
            let plate = self.glide_rect(key, inset(cell(selected)), 20.0);
            let bg = Color::new(0.36, 0.245, 0.12, 1.0);
            rrect_gradient(plate, BUTTON_RADIUS - 2.5, shade(bg, 0.1), shade(bg, -0.15));
            top_light(plate, BUTTON_RADIUS - 2.5, 0.1);
        }
        let mut clicked = None;
        for (i, label) in options.iter().enumerate() {
            let cell = cell(i);
            let hover = self.hit(cell, self.mouse);
            let a = self.hover_anim(cell, hover && i != selected);
            if a > 0.01 {
                rrect(inset(cell), BUTTON_RADIUS - 2.5, Color::new(1.0, 0.9, 0.75, 0.06 * a));
            }
            let sel = self.anim(
                motion::rect_key(motion::id("seg-on"), cell),
                (i == selected) as u8 as f32,
                20.0,
            );
            let (label, size) = self.fitted(label, (r.h * 0.42).clamp(12.0, 16.0), w - 10.0, true);
            let color = mix(CREAM, GOLD, sel);
            self.text_centered(
                &label,
                cell.x + w / 2.0,
                cell.y + (r.h - size) / 2.0,
                size,
                color,
                true,
            );
            let group = motion::rect_key(motion::id("segmented"), r);
            let hit = self.in_group(group, false, i == selected, |ui| ui.activated(cell, hover));
            if i != selected && hit {
                clicked = Some(i);
                self.note_click();
            }
        }
        rrect_lines(r, BUTTON_RADIUS, 1.0, HAIRLINE);
        clicked
    }

    /// The circular "where does the tip hit the cue ball" control.
    pub fn spin_ball(&mut self, id: u64, center: Vec2, radius: f32, tip: &mut (f32, f32)) {
        let r = Rect::new(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0);
        self.block(r);
        let at = |p: Vec2| {
            let d = (p - center) / radius;
            let d = if d.length() > 1.0 { d.normalize() } else { d };
            (d.x, -d.y)
        };
        let touch = crate::touch::enabled();
        if self.pressed && center.distance(self.mouse) <= radius {
            self.active = Some(id);
            self.spin_from = (self.mouse, *tip);
        }
        if self.active == Some(id) {
            if touch {
                // A touch screen: the point follows the finger's movement at
                // half its speed, from where it was, never jumping under the
                // fingertip (which would hide it, and is less exact than a
                // mouse): as fine a choice as with a mouse.
                let (pressed, from) = self.spin_from;
                let d = vec2(from.0, -from.1) + (self.mouse - pressed) / radius * 0.5;
                let d = if d.length() > 1.0 { d.normalize() } else { d };
                *tip = (d.x, -d.y);
            } else {
                *tip = at(self.mouse);
            }
        } else if touch
            && self.released_active == Some(id)
            && self.mouse.distance(self.spin_from.0) < 6.0
        {
            // A tap: the point goes where the ball was tapped.
            *tip = at(self.spin_from.0);
        }
        draw_circle(center.x, center.y, radius, Color::new(0.96, 0.94, 0.88, 1.0));
        draw_circle_lines(center.x, center.y, radius, 2.0, Color::new(0.5, 0.42, 0.33, 1.0));
        draw_circle_lines(center.x, center.y, radius * 0.5, 1.0, Color::new(0.8, 0.76, 0.68, 1.0));
        let faint = Color::new(0.8, 0.76, 0.68, 1.0);
        draw_line(center.x - radius, center.y, center.x + radius, center.y, 1.0, faint);
        draw_line(center.x, center.y - radius, center.x, center.y + radius, 1.0, faint);
        let dot = center + vec2(tip.0, -tip.1) * radius;
        draw_circle(dot.x, dot.y, 7.0, Color::new(0.78, 0.16, 0.16, 1.0));
        draw_circle_lines(dot.x, dot.y, 7.0, 1.5, Color::new(0.35, 0.04, 0.04, 1.0));
    }
}

const CORNER_STEPS: usize = 6;
const OUTLINE: usize = 4 * (CORNER_STEPS + 1);

/// Outline points of a rounded rectangle, clockwise from the top-left corner
/// (on the stack: these are drawn hundreds of times a frame).
fn rounded_points(r: Rect, radius: f32) -> [Vec2; OUTLINE] {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let corners = [
        (vec2(r.x + rad, r.y + rad), std::f32::consts::PI),
        (vec2(r.x + r.w - rad, r.y + rad), 1.5 * std::f32::consts::PI),
        (vec2(r.x + r.w - rad, r.y + r.h - rad), 0.0),
        (vec2(r.x + rad, r.y + r.h - rad), 0.5 * std::f32::consts::PI),
    ];
    let mut pts = [Vec2::ZERO; OUTLINE];
    let mut i = 0;
    for (c, start) in corners {
        for k in 0..=CORNER_STEPS {
            let a = start + k as f32 / CORNER_STEPS as f32 * std::f32::consts::FRAC_PI_2;
            pts[i] = c + vec2(a.cos(), a.sin()) * rad;
            i += 1;
        }
    }
    pts
}

/// A filled rounded rectangle (one non-overlapping fan, so it blends correctly
/// when translucent).
pub fn rrect(r: Rect, radius: f32, color: Color) {
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let color = crate::paint::fade(color);
    crate::aa::fill_convex(&rounded_points(r, radius), |_| color);
}

/// A rounded rectangle shaded from `top` to `bottom` (a smooth vertical
/// gradient: per-vertex colours, so no banding and no hard edges).
pub fn rrect_gradient(r: Rect, radius: f32, top: Color, bottom: Color) {
    if r.w <= 0.0 || r.h <= 0.0 {
        return;
    }
    let pts = rounded_points(r, radius);
    let at = |y: f32| {
        let k = ((y - r.y) / r.h).clamp(0.0, 1.0);
        crate::paint::fade(Color::new(
            top.r + (bottom.r - top.r) * k,
            top.g + (bottom.g - top.g) * k,
            top.b + (bottom.b - top.b) * k,
            top.a + (bottom.a - top.a) * k,
        ))
    };
    crate::aa::fill_convex(&pts, |p| at(p.y));
}

/// Dots going round: something is on its way. One look everywhere (the
/// dots scale with `radius`).
pub fn spinner(c: Vec2, radius: f32, color: Color) {
    let time = get_time() as f32;
    let n = 10;
    let dot = (radius * 0.2).max(1.4);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + time * 4.5;
        let alpha = 0.15 + 0.85 * k as f32 / n as f32;
        let p = c + Vec2::from_angle(a) * radius;
        draw_circle(p.x, p.y, dot, Color::new(color.r, color.g, color.b, color.a * alpha));
    }
}

/// The same colour, lighter (`k` > 0) or darker (`k` < 0).
pub fn shade(c: Color, k: f32) -> Color {
    let f = |v: f32| if k >= 0.0 { v + (1.0 - v) * k } else { v * (1.0 + k) };
    Color::new(f(c.r), f(c.g), f(c.b), c.a)
}

/// A soft drop shadow under a rounded rectangle (a few widening layers).
pub fn soft_shadow(r: Rect, radius: f32, strength: f32) {
    for (grow, drop, alpha) in
        [(12.0, 10.0, 0.035), (8.0, 7.0, 0.05), (5.0, 5.0, 0.07), (2.5, 3.0, 0.09), (1.0, 1.5, 0.1)]
    {
        rrect(
            Rect::new(r.x - grow, r.y - grow + drop, r.w + 2.0 * grow, r.h + 2.0 * grow),
            radius + grow,
            Color::new(0.0, 0.0, 0.0, alpha * strength),
        );
    }
}

/// `t` of the way from `a` to `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// A button's body pressed in by `p` (0..1): a little smaller.
pub fn press_rect(r: Rect, p: f32) -> Rect {
    if p <= 0.0 {
        return r;
    }
    let dx = (r.w * 0.012).min(2.5) * p + 0.5 * p;
    let dy = 0.75 * p;
    Rect::new(r.x + dx, r.y + dy, r.w - 2.0 * dx, r.h - 2.0 * dy)
}

/// The corners of panels and dialogs.
pub const PANEL_RADIUS: f32 = 12.0;
/// The corners of buttons, fields, tabs and switches.
pub const BUTTON_RADIUS: f32 = 8.0;

/// A faint light along the top edge of a surface (it looks lit from above).
pub fn top_light(r: Rect, radius: f32, alpha: f32) {
    let inset = radius.min(r.w / 2.0);
    draw_line(
        r.x + inset,
        r.y + 1.0,
        r.x + r.w - inset,
        r.y + 1.0,
        1.0,
        Color::new(1.0, 0.92, 0.78, alpha),
    );
}

/// A text field's frame: dark, a faint edge, gold with a soft glow when it
/// has the keyboard.
fn field_frame(r: Rect, focused: bool, hover: bool) {
    rrect(r, BUTTON_RADIUS, Color::new(0.035, 0.025, 0.018, 1.0));
    // Sunk in: a little shade along the top inside.
    draw_line(
        r.x + BUTTON_RADIUS,
        r.y + 1.5,
        r.x + r.w - BUTTON_RADIUS,
        r.y + 1.5,
        1.0,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    if focused {
        let glow = Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
        rrect_lines(glow, BUTTON_RADIUS + 2.0, 3.0, Color { a: 0.16, ..GOLD });
        rrect_lines(r, BUTTON_RADIUS, 1.3, GOLD);
    } else {
        let edge = if hover { Color { a: 0.22, ..HAIRLINE } } else { HAIRLINE };
        rrect_lines(r, BUTTON_RADIUS, 1.0, edge);
    }
}

/// A raised surface: gradient body, a faint highlight along the top edge
/// and an outline. Buttons, tabs and toggles share it.
fn raised(r: Rect, radius: f32, bg: Color, edge: Color, thickness: f32) {
    rrect_gradient(r, radius, shade(bg, 0.07), shade(bg, -0.18));
    let inset = radius.min(r.w / 2.0);
    draw_line(
        r.x + inset,
        r.y + 1.5,
        r.x + r.w - inset,
        r.y + 1.5,
        1.0,
        Color::new(1.0, 0.92, 0.78, 0.10 * bg.a),
    );
    rrect_lines(r, radius, thickness, edge);
}

/// The outline of a rounded rectangle.
pub fn rrect_lines(r: Rect, radius: f32, thickness: f32, color: Color) {
    crate::aa::stroke(&rounded_points(r, radius), true, thickness, crate::paint::fade(color));
}

/// How much of a chat line is used ("180/200"), at the top right of its
/// field, once it is close to the limit.
pub fn chat_counter(ui: &Ui, value: &str, field: Rect) {
    let n = value.chars().count();
    let max = snook_legend_proto::MAX_CHAT_LEN;
    if n + 40 < max {
        return;
    }
    let label = format!("{n}/{max}");
    let w = ui.text_size(&label, 11.0, false).x;
    let color = if n >= max { Color::new(0.95, 0.45, 0.35, 1.0) } else { MUTED };
    rrect(
        Rect::new(field.x + field.w - w - 12.0, field.y - 9.0, w + 8.0, 15.0),
        4.0,
        Color::new(0.04, 0.03, 0.02, 1.0),
    );
    ui.text(&label, field.x + field.w - w - 8.0, field.y - 8.0, 11.0, color, false);
}

/// A text area's type, line height and padding.
const AREA_SIZE: f32 = 14.0;
const AREA_LINE: f32 = 19.0;
const AREA_PAD_X: f32 = 8.0;
const AREA_PAD_Y: f32 = 6.0;

/// The line of a text area's `lines` the caret `at` is on (the end of a
/// wrapped line belongs to the next one).
fn area_line_of(lines: &[(usize, usize)], at: usize) -> usize {
    lines
        .iter()
        .position(|&(a, b)| {
            at >= a && (at < b || (at == b && b == lines.last().map_or(b, |l| l.1)))
        })
        .unwrap_or(lines.len().saturating_sub(1))
}

/// Where the caret may stand in a text field's characters: anywhere but
/// inside an emoji (in a password, anywhere: it shows a dot for each
/// character). From 0 to the end, in order.
fn caret_stops(chars: &[char], masked: bool) -> Vec<usize> {
    if masked { (0..=chars.len()).collect() } else { emoji::stops(chars) }
}

/// The caret stop before `i` (0 at the start).
fn stop_before(stops: &[usize], i: usize) -> usize {
    stops.iter().rev().copied().find(|&s| s < i).unwrap_or(0)
}

/// The caret stop after `i` (the end at the end).
fn stop_after(stops: &[usize], i: usize) -> usize {
    stops.iter().copied().find(|&s| s > i).unwrap_or(stops[stops.len() - 1])
}

/// `i`, or the caret stop after it when it is inside an emoji.
fn stop_at(stops: &[usize], i: usize) -> usize {
    stops.iter().copied().find(|&s| s >= i).unwrap_or(stops[stops.len() - 1])
}

/// How far `p` is from `r` (0 inside it).
fn rect_distance(r: Rect, p: Vec2) -> f32 {
    let dx = (r.x - p.x).max(p.x - (r.x + r.w)).max(0.0);
    let dy = (r.y - p.y).max(p.y - (r.y + r.h)).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// Backspace (U+0008) or Delete (U+007F), as Android's keyboard types them.
fn is_erase(c: char) -> bool {
    matches!(c, '\u{8}' | '\u{7f}')
}

/// Whether a text field takes the typed character `c`. Only Android's
/// on-screen keyboard erases by typing (U+0008, U+007F, see
/// android/java/app/snooklegend/GameInput.java): on a computer those come
/// with the Backspace key itself (Windows and X11 type U+0008, macOS
/// U+007F), which the field already takes as a key, so taking the
/// character as well erased two at a time. Other control characters
/// (Enter, Tab, Esc) are keys too, and so are the arrows and function keys
/// macOS types as characters of its own (U+F700 to U+F8FF).
fn takes_char(c: char, on_screen_erase: bool) -> bool {
    if is_erase(c) {
        on_screen_erase
    } else {
        !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c)
    }
}

/// How many frames a chat log may go undrawn and still know which lines
/// are new when it is drawn again (its state is forgotten after that).
pub const LOG_KEPT_FRAMES: u64 = motion::KEEP_FRAMES;

/// A chat log's line, for knowing it again next frame (see
/// [`Ui::chat_log`]): never `i64::MIN` (a log not drawn before) nor, but
/// by chance, 0 (an empty one).
fn log_key(l: &FeedLine) -> i64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (l.id, l.at, &l.text, l.from.as_ref().map(|f| &f.0), l.pending).hash(&mut h);
    (h.finish() >> 1) as i64
}

/// What a paste types: its line breaks and tabs as one space each (a
/// chat line is one line; the words of two lines were glued together),
/// other control characters left out.
fn pasted(text: &str) -> Vec<char> {
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// Android's on-screen keyboard erases by typing U+0008 and U+007F.
const ON_SCREEN_ERASE: bool = cfg!(target_os = "android");

/// Puts what was typed (or pasted) into a text field's characters at
/// `cursor`, a whole emoji at a time, while it fits in `max_len`
/// characters. Returns where the caret goes: after it, never inside an
/// emoji (a flag's second letter makes one with the first).
fn insert_typed(
    chars: &mut Vec<char>,
    cursor: usize,
    typed: &[char],
    max_len: usize,
    masked: bool,
) -> usize {
    let mut cursor = cursor;
    let stops = caret_stops(typed, masked);
    for unit in stops.windows(2).map(|w| &typed[w[0]..w[1]]) {
        if chars.len() + unit.len() > max_len {
            break;
        }
        chars.splice(cursor..cursor, unit.iter().copied());
        cursor += unit.len();
    }
    stop_at(&caret_stops(chars, masked), cursor)
}

/// Where the word before `i` starts (Ctrl+Left, Ctrl+Backspace).
fn word_start(chars: &[char], mut i: usize) -> usize {
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    while i > 0 && !chars[i - 1].is_whitespace() {
        i -= 1;
    }
    i
}

/// Where the word after `i` ends (Ctrl+Right, Ctrl+Delete).
fn word_end(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    i
}

/// Chinese and Japanese characters (and their punctuation): a line may
/// break before or after any of them.
fn breaks_anywhere(c: char) -> bool {
    matches!(c as u32,
        0x2E80..=0x2FDF | 0x3000..=0x303F | 0x3040..=0x30FF | 0x31F0..=0x31FF
        | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

/// Punctuation a line never starts with (it stays with what it closes).
fn closes(c: char) -> bool {
    matches!(
        c,
        '、' | '。'
            | '，'
            | '．'
            | '：'
            | '；'
            | '！'
            | '？'
            | '）'
            | '」'
            | '』'
            | '】'
            | '〕'
            | '〉'
            | '》'
            | '〟'
            | '’'
            | '”'
            | 'ー'
            | '…'
            | '・'
            | '々'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'っ'
            | 'ゃ'
            | 'ゅ'
            | 'ょ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | ')'
            | ']'
            | '}'
            | ','
            | '.'
            | ':'
            | ';'
            | '!'
            | '?'
            | '%'
    )
}

/// Punctuation a line never ends with (it stays with what it opens).
fn opens(c: char) -> bool {
    matches!(c, '（' | '「' | '『' | '【' | '〔' | '〈' | '《' | '〝' | '‘' | '“' | '(' | '[' | '{')
}

/// The pieces a line may break between, with whether a space stood
/// before each (spaces themselves left out): words, and inside a word,
/// each Chinese or Japanese character and each part between Thai's
/// zero-width spaces.
pub fn break_points(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let mut spaced = true;
        let mut start = 0;
        let mut prev: Option<char> = None;
        for (i, c) in word.char_indices() {
            let cut = if c == crate::fonts::ZWSP {
                true
            } else if let Some(p) = prev {
                (breaks_anywhere(p) || breaks_anywhere(c))
                    && !closes(c)
                    && !opens(p)
                    && p != crate::fonts::ZWSP
            } else {
                false
            };
            if cut && i > start {
                out.push((&word[start..i], spaced));
                spaced = false;
                start = i;
            }
            if c == crate::fonts::ZWSP {
                start = i + c.len_utf8();
            }
            prev = Some(c);
        }
        if start < word.len() {
            out.push((&word[start..], spaced));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the links the server named light, and a link cut by the end of
    /// a row is lit on both, opening the whole of it.
    #[test]
    fn links_light_across_rows() {
        let text = "see snooklegend.app/player/ana and x.com @bob";
        let links = link_spans(text, &["snooklegend.app/player/ana".to_string()]);
        assert_eq!(links, vec![(4, 30, "snooklegend.app/player/ana".to_string())]);
        let link = Mark::Link("snooklegend.app/player/ana".into());
        // Wrapped after "snooklegend.app/": two rows.
        let (a, b) = (&text[..20], &text[20..]);
        assert_eq!(
            marked_spans(text, a, 0, &[], &links),
            vec![("see ".into(), Mark::Plain), ("snooklegend.app/".into(), link.clone())]
        );
        assert_eq!(
            marked_spans(text, b, 20, &["bob".into()], &links),
            vec![
                ("player/ana".into(), link),
                (" and x.com ".into(), Mark::Plain),
                ("@bob".into(), Mark::Mention),
            ]
        );
        // A row not where it says: its words alone.
        assert_eq!(
            marked_spans(text, "elsewhere", 3, &[], &links),
            vec![("elsewhere".into(), Mark::Plain)]
        );
        assert!(link_spans(text, &[]).is_empty());
    }

    /// A styled line's runs cut its links too (each piece keeps its link).
    #[test]
    fn styled_links_keep_their_link() {
        use snook_legend_proto::chat_style::{Run, Style};
        let text = "go snooklegend.app now";
        let links = link_spans(text, &["snooklegend.app".to_string()]);
        let bold = Style { bold: true, ..Default::default() };
        let runs = [Run { start: 0, end: 7, style: bold }];
        let pieces = styled_pieces(text, text, 0, &runs, &[], &links);
        let link = Mark::Link("snooklegend.app".into());
        assert_eq!(
            pieces,
            vec![
                ("go ".into(), bold, Mark::Plain),
                ("snoo".into(), bold, link.clone()),
                ("klegend.app".into(), Style::default(), link),
                (" now".into(), Style::default(), Mark::Plain),
            ]
        );
    }

    /// A fingertip goes to the nearest target: 0 inside one, else how far
    /// out (straight off a side, or to a corner).
    #[test]
    fn distance_to_a_target() {
        let r = Rect::new(10.0, 10.0, 20.0, 10.0);
        assert_eq!(rect_distance(r, vec2(15.0, 15.0)), 0.0);
        assert_eq!(rect_distance(r, vec2(35.0, 15.0)), 5.0);
        assert_eq!(rect_distance(r, vec2(15.0, 4.0)), 6.0);
        assert_eq!(rect_distance(r, vec2(33.0, 24.0)), 5.0);
    }

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn the_caret_steps_over_whole_emoji() {
        // a, the flag (2), b, thumbs up with a skin tone (2), the heart with
        // its selector (2), the family (7).
        let c = chars("a🇧🇷b👍🏽❤\u{FE0F}👨\u{200D}👩\u{200D}👧\u{200D}👦");
        let stops = caret_stops(&c, false);
        assert_eq!(stops, [0, 1, 3, 4, 6, 8, 15]);
        assert_eq!(stop_after(&stops, 1), 3);
        assert_eq!(stop_before(&stops, 3), 1);
        assert_eq!(stop_before(&stops, 15), 8);
        assert_eq!(stop_after(&stops, 15), 15);
        assert_eq!(stop_before(&stops, 0), 0);
        // Inside an emoji: the end of it.
        assert_eq!(stop_at(&stops, 2), 3);
        assert_eq!(stop_at(&stops, 99), 15);
        // A password shows a dot for each character: every one is a stop.
        assert_eq!(caret_stops(&c, true), (0..=15).collect::<Vec<_>>());
        // Without emoji, every character.
        assert_eq!(caret_stops(&chars("olá"), false), [0, 1, 2, 3]);
    }

    #[test]
    fn backspace_erases_once_on_a_computer() {
        // The Backspace key types U+0008 (Windows, X11) or U+007F (macOS)
        // as it is pressed: on a computer the key alone erases.
        for c in ['\u{8}', '\u{7f}'] {
            assert!(!takes_char(c, false));
            assert!(takes_char(c, true), "Android's keyboard erases with {c:?}");
        }
        // Enter, Tab and Esc are keys, and so are macOS' arrows (U+F700…).
        for c in ['\r', '\n', '\t', '\u{1b}', '\u{f700}', '\u{f703}', '\u{f728}'] {
            assert!(!takes_char(c, false) && !takes_char(c, true), "{c:?}");
        }
        for c in ['a', ' ', 'ç', '€', '@', '😀', '\u{200d}', '\u{fe0f}'] {
            assert!(takes_char(c, false), "{c:?}");
        }
    }

    #[test]
    fn a_paste_keeps_its_words_apart() {
        let s = |t: &str| pasted(t).into_iter().collect::<String>();
        assert_eq!(s("line one\r\nline two\nthree\tfour"), "line one line two three four");
        assert_eq!(s("bell\u{7}less"), "bellless");
    }

    #[test]
    fn typing_puts_in_whole_emoji() {
        let mut c = chars("ab");
        // A flag typed a letter at a time becomes one.
        let at = insert_typed(&mut c, 1, &['🇧'], 50, false);
        assert_eq!(at, 2);
        let at = insert_typed(&mut c, at, &['🇷'], 50, false);
        assert_eq!((c.iter().collect::<String>(), at), ("a🇧🇷b".to_string(), 3));
        // U+FE0F after the heart: one unit with it, the caret after both.
        let mut c = chars("x❤");
        let at = insert_typed(&mut c, 2, &['\u{FE0F}'], 50, false);
        assert_eq!(at, 3);
        assert_eq!(caret_stops(&c, false), [0, 1, 3]);
        // Near the limit an emoji goes in whole or not at all.
        let mut c = chars("abcd");
        let at = insert_typed(&mut c, 4, &chars("e🇧🇷f"), 6, false);
        assert_eq!((c.iter().collect::<String>(), at), ("abcde".to_string(), 5));
        let mut c = chars("abcd");
        let at = insert_typed(&mut c, 0, &chars("🇧🇷f"), 6, false);
        assert_eq!((c.iter().collect::<String>(), at), ("🇧🇷abcd".to_string(), 2));
        // A pasted family goes in whole.
        let mut c = Vec::new();
        let family = chars("👨\u{200D}👩\u{200D}👧\u{200D}👦!");
        assert_eq!(insert_typed(&mut c, 0, &family, 200, false), 8);
    }
}
