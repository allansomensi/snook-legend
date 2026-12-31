//! Private messages: a conversation with each player, kept on the server (a
//! message to someone offline waits for them), with the count of the ones
//! not read yet. The game shows them in the inbox (and over the lounge,
//! from the friends list).
//!
//! The same rules as the chat apply: nobody writes to someone who blocked
//! them (or whom they blocked), and an account whose chat is off (under 18
//! without a parent's or guardian's permission, or no age group given)
//! neither sends nor receives any. Friends write to each other freely.
//! Players who aren't friends write to each other only when both said they
//! are 18 or older, when the one written to takes messages from anyone
//! (Settings → Game, [`MESSAGES_FROM_ANYONE`]), a few messages until they
//! answer ([`UNANSWERED`]) and a few new conversations a day
//! ([`NEW_A_DAY`]).

use serde::{Deserialize, Serialize};

/// The setting (kept with the account's, see `ClientMsg::SaveSettings`)
/// that lets players who aren't friends write: "true" or "false" (on when
/// missing).
pub const MESSAGES_FROM_ANYONE: &str = "messages_from_anyone";
/// Messages to a player who isn't a friend before they answer.
pub const UNANSWERED: u32 = 3;
/// New conversations with players who aren't friends, in a day.
pub const NEW_A_DAY: u32 = 10;

/// The longest message, in characters (as a chat line).
pub const MAX_DM_LEN: usize = crate::MAX_CHAT_LEN;
/// Messages sent in one answer to [`crate::ClientMsg::DmHistory`] (older
/// ones are asked for page by page).
pub const HISTORY_PAGE: usize = 50;

/// While a player types to someone, their game says so at most this often
/// (seconds; [`crate::ClientMsg::DmTyping`]).
pub const TYPING_EVERY: f64 = 3.0;
/// "Typing…" shows this long after the latest notice (seconds): a little
/// longer than [`TYPING_EVERY`], so it doesn't flicker while they type.
pub const TYPING_SHOWN: f64 = 4.5;

/// One message between two players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectMessage {
    /// The server's number for it (later messages have larger numbers).
    pub id: i64,
    pub from: String,
    pub to: String,
    pub text: String,
    /// Unix seconds.
    pub at: i64,
    /// The receiver has read it.
    #[serde(default)]
    pub read: bool,
    /// The receiver's game has it: they were online when it was sent, or
    /// signed in since (false from servers before protocol 26).
    #[serde(default)]
    pub delivered: bool,
    /// The links of its text a game lights and opens (see
    /// [`crate::links`]): the game's own, and other sites' between adult
    /// friends. Filled in by the server; older servers send none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// The message of the conversation it answers, if it does (since 0.15;
    /// older games show the answer alone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<Quote>,
}

/// The message another one answers, as the answer shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    /// The message's number (it may be gone: a conversation keeps its
    /// newest ones, an answer keeps the words it quotes).
    pub id: i64,
    /// Who wrote it.
    pub from: String,
    /// Its first words (see [`quoted`]).
    pub text: String,
}

/// The most characters of a message an answer to it quotes.
pub const MAX_QUOTE_LEN: usize = 140;

/// What an answer to a message saying `text` quotes of it.
pub fn quoted(text: &str) -> String {
    if text.chars().count() <= MAX_QUOTE_LEN {
        return text.to_string();
    }
    let cut: String = text.chars().take(MAX_QUOTE_LEN - 1).collect();
    format!("{}…", cut.trim_end())
}

/// A conversation, as the list of conversations shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DmThread {
    /// The player on the other side.
    pub with: String,
    /// The newest message, either way.
    pub last: DirectMessage,
    /// Messages from them not read yet.
    pub unread: u32,
    /// The other player as they are now (picture, flag, rating, VIP): None
    /// from servers before protocol 26.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<crate::PlayerInfo>,
    /// They are online now.
    #[serde(default)]
    pub online: bool,
}

/// Cleans a direct message (see [`crate::clean_text`]).
pub fn clean_dm(text: &str) -> String {
    crate::clean_text(text, MAX_DM_LEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_message_is_quoted_by_its_first_words() {
        assert_eq!(quoted("good game"), "good game");
        let long = "é".repeat(MAX_QUOTE_LEN + 1);
        let q = quoted(&long);
        assert_eq!(q.chars().count(), MAX_QUOTE_LEN);
        assert!(q.ends_with('…'));
    }

    #[test]
    fn a_message_without_an_answer_reads_as_before() {
        let old = r#"{"id":1,"from":"a","to":"b","text":"hi","at":5}"#;
        let m: DirectMessage = serde_json::from_str(old).unwrap();
        assert_eq!(m.reply, None);
        assert!(!serde_json::to_string(&m).unwrap().contains("reply"));
    }
}
