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
