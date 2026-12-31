//! Telling others about the game, and telling the person who makes it
//! (Settings → Game, the "Snook Legend" section): rate it in the store it
//! came from, send a friend its address, write to support.
//!
//! On Android each one hands the phone's own screen what it needs (the
//! game's page on Google Play, the share sheet, the e-mail app); on a
//! computer the link and the address are copied, since a computer may have
//! no mail program.

use crate::i18n::{Lang, lang, tw};
use crate::update::{How, VERSION, how};

/// Where players write (the website shows the same address).
pub const SUPPORT: &str = "support@snooklegend.app";

/// The game's review page in the Microsoft Store.
const MS_STORE_REVIEW: &str = "ms-windows-store://review/?ProductId=9NZ15BNMZPTG";

/// The store this copy came from, where it can be rated: Google Play or
/// the Microsoft Store (elsewhere, none).
pub fn store() -> Option<&'static str> {
    match how() {
        How::GooglePlay => Some("Google Play"),
        How::Store => Some("Microsoft Store"),
        _ => None,
    }
}

/// Opens the store's page for the game, where it is rated.
pub fn rate() {
    match how() {
        How::GooglePlay => crate::util::open_store_page(),
        How::Store => {
            crate::util::open_store_review(MS_STORE_REVIEW);
        }
        _ => {}
    }
}

/// Wins on this device before the first ask, and days between two asks
/// (Google Play limits it too, and decides whether its card shows).
const REVIEW_FROM: u32 = 3;
const REVIEW_EVERY: i64 = 60;
/// Seconds of the result on the screen before the card.
const REVIEW_AFTER: f32 = 2.5;

/// Google Play's own card to rate the game, right after a win: the player
/// is enjoying it. No question of the game's comes before it (Google
/// forbids that), and the button in the settings opens the store instead.
#[derive(Default)]
pub struct Review {
    over: bool,
    wait: Option<f32>,
}

impl Review {
    /// Called every frame. `result`: the player's game on the screen is
    /// over, won or not (none: still playing, or nothing of theirs).
    /// `calm`: nothing else follows it (a tournament's next game). True
    /// once, when the card is to be asked for; `changed` when the settings
    /// are to be saved.
    pub fn tick(
        &mut self,
        dt: f32,
        result: Option<bool>,
        calm: bool,
        config: &mut crate::config::Config,
        today: i64,
    ) -> (bool, bool) {
        let Some(won) = result else {
            *self = Self::default();
            return (false, false);
        };
        let mut changed = false;
        if !std::mem::replace(&mut self.over, true) && won {
            config.wins = config.wins.saturating_add(1);
            changed = true;
            // (A clock set back doesn't silence it for good.)
            let lately = (0..REVIEW_EVERY).contains(&(today - config.review_day));
            if calm && config.wins >= REVIEW_FROM && !lately {
                self.wait = Some(REVIEW_AFTER);
            }
        }
        let Some(wait) = self.wait.as_mut() else { return (false, changed) };
        *wait -= dt;
        if *wait > 0.0 {
            return (false, changed);
        }
        self.wait = None;
        config.review_day = today;
        (true, true)
    }
}

/// Android shows its share sheet; a computer has none, so the message is
/// copied (the button says "Copied.").
pub fn shares_natively() -> bool {
    crate::channel::ANDROID
}

/// What a friend receives: an invitation and the game's website, in the
/// player's language (its page in Portuguese or Spanish when there is one).
pub fn message() -> String {
    let path = match lang() {
        Lang::Portuguese | Lang::EuropeanPortuguese => "/pt/",
        Lang::Spanish => "/es/",
        _ => "/",
    };
    let url = format!("{}{path}", crate::config::SITE_URL);
    tw(
        "Come play 3D pool with me in Snook Legend: real physics, online, on phones and computers. {url}",
        &[("url", &url)],
    )
}

/// Shares [`message`]: the share sheet on Android, the clipboard elsewhere.
pub fn share() {
    let text = message();
    #[cfg(target_os = "android")]
    crate::android::share(&text);
    #[cfg(not(target_os = "android"))]
    macroquad::miniquad::window::clipboard_set(&text);
}

/// The e-mail's subject: the version and the system, so a report says
/// where it happened.
fn subject() -> String {
    let system = match std::env::consts::OS {
        "android" => "Android",
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    format!("Snook Legend {VERSION} ({system})")
}

/// Opens a new e-mail to [`SUPPORT`] in the system's mail app.
pub fn write() {
    let subject = subject();
    #[cfg(target_os = "android")]
    crate::android::send_mail(SUPPORT, &subject);
    #[cfg(not(target_os = "android"))]
    crate::util::open_mail(SUPPORT, &subject);
}

/// Copies [`SUPPORT`] (for whoever writes from a webmail).
pub fn copy_address() {
    macroquad::miniquad::window::clipboard_set(SUPPORT);
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::i18n::{set_lang, t};

    /// The texts of the settings' "Snook Legend" section.
    const TEXTS: [&str; 6] = [
        "Rate the game",
        "On {store}: your stars and a few words help other players find it.",
        "Share the game",
        "Send a friend the link: phones and computers play together.",
        "Send feedback",
        "A bug, an idea, something you'd change: write to {address}, which reaches the person who makes the game.",
    ];

    #[test]
    fn the_review_is_asked_for_after_the_third_win_and_seldom() {
        let mut config = crate::config::Config::default();
        let mut review = Review::default();
        // A game: played, over, its result looked at for `secs`.
        let mut game = |config: &mut crate::config::Config, won, calm, secs: f32, day| {
            review.tick(0.5, None, calm, config, day);
            (0..(secs / 0.5) as u32)
                .filter(|_| review.tick(0.5, Some(won), calm, config, day).0)
                .count()
        };
        assert_eq!(game(&mut config, true, true, 9.0, 1000), 0);
        assert_eq!(game(&mut config, false, true, 9.0, 1000), 0);
        assert_eq!(game(&mut config, true, true, 9.0, 1000), 0);
        assert_eq!(config.wins, 2);
        // The third, left at once or in a tournament: another time.
        assert_eq!(game(&mut config, true, true, 1.0, 1000), 0);
        assert_eq!(game(&mut config, true, false, 9.0, 1000), 0);
        assert_eq!(game(&mut config, true, true, 9.0, 1000), 1);
        assert_eq!(game(&mut config, true, true, 9.0, 1059), 0);
        assert_eq!(game(&mut config, true, true, 9.0, 1060), 1);
        assert_eq!(config.wins, 7);
    }

    #[test]
    fn the_message_links_to_the_site_in_the_players_language() {
        let _lang = crate::i18n::lang_lock();
        let in_lang = |l| {
            set_lang(l);
            message()
        };
        let en = in_lang(Lang::English);
        assert!(en.starts_with("Come play"), "{en}");
        assert!(en.ends_with(" https://snooklegend.app/"), "{en}");
        assert!(in_lang(Lang::Portuguese).ends_with("https://snooklegend.app/pt/"));
        assert!(in_lang(Lang::EuropeanPortuguese).ends_with("https://snooklegend.app/pt/"));
        assert!(in_lang(Lang::Spanish).ends_with("https://snooklegend.app/es/"));
        assert!(in_lang(Lang::Japanese).ends_with("https://snooklegend.app/"));
        set_lang(Lang::English);
    }

    #[test]
    fn rating_sharing_and_feedback_are_translated_everywhere() {
        let _lang = crate::i18n::lang_lock();
        let invitation = "Come play 3D pool with me in Snook Legend: real physics, online, on phones and computers. {url}";
        for l in Lang::translated() {
            set_lang(l);
            for en in TEXTS.into_iter().chain([invitation, "Rate", "Share", "Copy link"]) {
                let tr = t(en);
                assert_ne!(tr, en, "{l:?}: {en}");
                for key in ["{store}", "{address}", "{url}"] {
                    assert_eq!(en.contains(key), tr.contains(key), "{l:?}: {en}");
                }
            }
            assert!(message().contains("https://snooklegend.app/"), "{l:?}");
        }
        set_lang(Lang::English);
    }

    #[test]
    fn the_subject_says_the_version() {
        assert!(subject().starts_with(&format!("Snook Legend {VERSION} (")));
    }
}
