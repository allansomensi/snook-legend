//! The lounge's chat kept in the store (migration 0041): a restart of the
//! server (every update is one) no longer leaves the chat empty. Each
//! change of a line (written, deleted, taken away, voted on, pinned) writes
//! its row through the effect worker, off the lounge's lock; a server that
//! starts reads the newest lines back.
//!
//! An update runs two servers for a moment: the old one draining (its
//! players still on it, chatting) while the new one takes those who come
//! back first. Line numbers come from each server's clock (see
//! [`first_chat_id`]), so the lines of the two never share a number, and for
//! its first minutes the new server takes in what the old one still writes
//! ([`Lounge::merge_kept_chat`]).

use std::collections::HashMap;

use snook_legend_proto::{ChatKind, ChatLine, Deleted};

use super::{Effect, Lounge};
use crate::store::ChatRow;

/// How long a kept line stays in the store (the lounge shows the newest
/// [`super::Settings::chat_history`] of them; the rest are for reports).
pub const CHAT_KEPT_SECS: i64 = 30 * 86_400;

/// How the notice of a draining server begins ("… 5 min for an
/// update."): a line for that server's last minutes, never kept.
pub(super) const RESTART_NOTICE: &str = "The server restarts in ";

/// The notice of a restart (see [`RESTART_NOTICE`]): not kept, and not
/// taken back from the store (a server before 0.14.6 kept it, and the next
/// one showed a restart that was over).
pub(super) fn is_restart_notice(line: &ChatLine) -> bool {
    line.kind == ChatKind::Announcement && line.text.starts_with(RESTART_NOTICE)
}

/// The first line number of a server started at `now` (Unix seconds): a
/// line of a server started later always has a higher one (at most 65 536
/// lines a second are told apart), and the numbers stay well within what a
/// JavaScript number holds exactly (the staff portal reads them).
pub fn first_chat_id(now: i64) -> u64 {
    (now.max(0) as u64) << 16
}

fn deleted_word(d: Deleted) -> &'static str {
    match d {
        Deleted::Author => "author",
        Deleted::Admin => "admin",
    }
}

fn deleted_of(word: &str) -> Option<Deleted> {
    match word {
        "author" => Some(Deleted::Author),
        "admin" => Some(Deleted::Admin),
        _ => None,
    }
}

impl Lounge {
    /// The row of `line` as the lounge has it now.
    fn chat_row_of(&self, line: &ChatLine) -> Option<ChatRow> {
        let json = serde_json::to_string(line).ok()?;
        let votes = self.poll_votes.get(&line.id).map(|v| {
            let mut v: Vec<(i64, u8)> = v.iter().map(|(&a, &o)| (a, o)).collect();
            v.sort_unstable();
            serde_json::to_string(&v).unwrap_or_default()
        });
        Some(ChatRow {
            id: line.id as i64,
            line: json,
            author_id: self.chat_authors.get(&line.id).copied().filter(|a| *a > 0),
            deleted: self.chat_deleted.get(&line.id).map(|&d| deleted_word(d).to_string()),
            removed: self.chat_removed.contains(&line.id),
            votes,
            pinned: self.moderation.pinned.as_ref().is_some_and(|p| p.id == line.id),
            at: line.at,
        })
    }

    /// Lines `ids` changed: their rows go to the store as they are now.
    pub(super) fn keep_chat(&self, ids: &[u64]) {
        if self.settings.lan || ids.is_empty() {
            return;
        }
        let rows: Vec<ChatRow> = ids
            .iter()
            .filter_map(|&id| {
                let line = self.chat.iter().find(|l| l.id == id).or(self
                    .moderation
                    .pinned
                    .as_ref()
                    .filter(|p| p.id == id))?;
                self.chat_row_of(line)
            })
            .collect();
        if !rows.is_empty() {
            self.effect(Effect::KeepChat(rows));
        }
    }

    /// `line` was pinned and no longer is (it may be gone from the lines
    /// the lounge keeps: the pin is a copy).
    pub(super) fn keep_unpinned(&self, line: &ChatLine) {
        if self.settings.lan {
            return;
        }
        if let Some(row) = self.chat_row_of(line) {
            self.effect(Effect::KeepChat(vec![row]));
        }
    }

    /// The chat kept before this server started (oldest first), back in
    /// the lounge, with the pinned line.
    pub fn restore_chat(&mut self, rows: Vec<ChatRow>, pinned: Option<ChatRow>) {
        for row in rows {
            self.take_row(row);
        }
        if let Some(p) = pinned
            && let Ok(mut line) = serde_json::from_str::<ChatLine>(&p.line)
        {
            line.id = p.id as u64;
            self.moderation.pinned = Some(line);
        }
        while self.chat.len() > self.settings.chat_history {
            self.drop_oldest_chat();
        }
        self.chat_id = self.chat_id.max(self.chat.iter().map(|l| l.id).max().unwrap_or(0));
    }

    /// One kept line into the lounge's (at the end), with its state; false
    /// when it is not one to show again.
    fn take_row(&mut self, row: ChatRow) -> bool {
        let Ok(mut line) = serde_json::from_str::<ChatLine>(&row.line) else { return false };
        if is_restart_notice(&line) {
            return false;
        }
        let id = row.id as u64;
        line.id = id;
        if row.removed {
            self.chat_removed.insert(id);
        } else if let Some(d) = row.deleted.as_deref().and_then(deleted_of) {
            self.chat_deleted.insert(id, d);
        }
        if let Some(a) = row.author_id {
            self.chat_authors.insert(id, a);
        }
        if line.poll.is_some() {
            let votes: Vec<(i64, u8)> =
                row.votes.as_deref().and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default();
            self.poll_votes.insert(id, votes.into_iter().collect::<HashMap<_, _>>());
        }
        if row.pinned {
            self.moderation.pinned = Some(line.clone());
        }
        self.chat.push_back(line);
        true
    }

    /// The oldest line goes, with what is known of it.
    pub(super) fn drop_oldest_chat(&mut self) {
        if let Some(old) = self.chat.pop_front() {
            self.chat_deleted.remove(&old.id);
            self.chat_removed.remove(&old.id);
            self.chat_authors.remove(&old.id);
            self.poll_votes.remove(&old.id);
        }
    }

    /// The newest lines kept, read again during this server's first
    /// minutes: what another server (the one that was draining) wrote
    /// since is taken in, and what it deleted is deleted here too. True when
    /// anything changed (everyone in the lounge then gets the chat again).
    pub fn merge_kept_chat(&mut self, rows: Vec<ChatRow>) -> bool {
        let oldest = self.chat.front().map(|l| (l.at, l.id));
        let mut changed = false;
        for row in rows {
            let id = row.id as u64;
            if self.chat.iter().any(|l| l.id == id) {
                // Deleting goes one way only: a line deleted here and not
                // written yet is not brought back.
                if row.removed && !self.chat_removed.contains(&id) {
                    self.chat_deleted.remove(&id);
                    self.chat_removed.insert(id);
                    changed = true;
                } else if !row.removed
                    && !self.chat_removed.contains(&id)
                    && !self.chat_deleted.contains_key(&id)
                    && let Some(d) = row.deleted.as_deref().and_then(deleted_of)
                {
                    self.chat_deleted.insert(id, d);
                    changed = true;
                }
                continue;
            }
            // Older than what the lounge shows: it has gone already.
            if oldest.is_some_and(|o| (row.at, id) < o) {
                continue;
            }
            changed |= self.take_row(row);
        }
        if changed {
            self.chat.make_contiguous().sort_by_key(|l| (l.at, l.id));
            while self.chat.len() > self.settings.chat_history {
                self.drop_oldest_chat();
            }
            let keys: Vec<String> = self.sessions.keys().cloned().collect();
            for k in keys {
                self.send_chat_history(&k);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Effect, Lounge, Settings};
    use crate::store::{ChatRow, Store};

    /// The rows a lounge sent to be kept, in order.
    fn kept(effects: &mut tokio::sync::mpsc::UnboundedReceiver<Effect>) -> Vec<ChatRow> {
        let mut rows = Vec::new();
        while let Ok(e) = effects.try_recv() {
            if let Effect::KeepChat(r) = e {
                rows.extend(r);
            }
        }
        rows
    }

    /// The chat written on one server is there on the next, with the line
    /// pinned; the next one's lines come after.
    #[tokio::test]
    async fn the_chat_outlives_a_restart() {
        let store = Store::memory();
        let (tx, mut effects) = tokio::sync::mpsc::unbounded_channel();
        let mut old = Lounge::new(Settings::default(), tx);
        old.announce_text("Welcome back!");
        old.announce_text("A second line");
        let ids: Vec<u64> = old.chat.iter().map(|l| l.id).collect();
        old.pin_chat(ids[1]);
        store.keep_chat(&kept(&mut effects)).await.unwrap();

        let (tx, _effects) = tokio::sync::mpsc::unbounded_channel();
        let mut new = Lounge::new(Settings::default(), tx);
        let (rows, pinned) = store.kept_chat(200).await.unwrap();
        new.restore_chat(rows, pinned);
        let texts: Vec<&str> = new.chat.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Welcome back!", "A second line"]);
        assert_eq!(new.chat.iter().map(|l| l.id).collect::<Vec<_>>(), ids);
        assert_eq!(new.pinned_chat().map(|l| l.id), Some(ids[1]));
        // A line written now is numbered after the ones kept.
        new.announce_text("On the new server");
        assert!(new.chat.back().unwrap().id > ids[1]);
    }

    /// While the old server drains, what its players still write reaches
    /// the new one, in the order it was written.
    #[tokio::test]
    async fn the_new_server_takes_in_what_the_old_one_still_writes() {
        let store = Store::memory();
        let (tx, mut old_effects) = tokio::sync::mpsc::unbounded_channel();
        let mut old = Lounge::new(Settings::default(), tx);
        old.announce_text("before");
        store.keep_chat(&kept(&mut old_effects)).await.unwrap();

        let (tx, mut new_effects) = tokio::sync::mpsc::unbounded_channel();
        let mut new = Lounge::new(Settings::default(), tx);
        // (Started a few seconds later: its numbers come after.)
        new.chat_id = super::first_chat_id(crate::now() + 5);
        let (rows, pinned) = store.kept_chat(200).await.unwrap();
        new.restore_chat(rows, pinned);

        old.announce_text("on the old one, draining");
        store.keep_chat(&kept(&mut old_effects)).await.unwrap();
        new.announce_text("on the new one");
        store.keep_chat(&kept(&mut new_effects)).await.unwrap();

        let (rows, _) = store.kept_chat(200).await.unwrap();
        assert!(new.merge_kept_chat(rows.clone()));
        let texts: Vec<&str> = new.chat.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["before", "on the old one, draining", "on the new one"]);
        // Nothing new the second time.
        assert!(!new.merge_kept_chat(rows));
    }

    /// The notice of a restart is for the draining server's players: the
    /// next server doesn't show it, nor one an older server kept.
    #[tokio::test]
    async fn the_restart_notice_stays_with_the_server_that_stops() {
        let store = Store::memory();
        let (tx, mut effects) = tokio::sync::mpsc::unbounded_channel();
        let mut old = Lounge::new(Settings::default(), tx);
        old.announce_text("Welcome back!");
        old.start_drain(240);
        assert!(old.chat.iter().any(super::is_restart_notice), "shown on the old server");
        let rows = kept(&mut effects);
        assert!(rows.iter().all(|r| !r.line.contains(super::RESTART_NOTICE)), "not kept");
        store.keep_chat(&rows).await.unwrap();
        // One kept by a server before this one, among the others.
        let stale = ChatRow {
            id: 1,
            line: serde_json::to_string(&snook_legend_proto::ChatLine {
                kind: snook_legend_proto::ChatKind::Announcement,
                text: "The server restarts in 5 min for an update.".into(),
                at: crate::now() - 600,
                ..Default::default()
            })
            .unwrap(),
            at: crate::now() - 600,
            ..ChatRow::default()
        };
        store.keep_chat(&[stale]).await.unwrap();

        let (tx, _effects) = tokio::sync::mpsc::unbounded_channel();
        let mut new = Lounge::new(Settings::default(), tx);
        let (rows, pinned) = store.kept_chat(200).await.unwrap();
        new.restore_chat(rows.clone(), pinned);
        let texts: Vec<&str> = new.chat.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Welcome back!"]);
        // Read again while the old server drains: nothing new to show.
        assert!(!new.merge_kept_chat(rows));
    }

    /// The lines of servers started at different times never share a
    /// number, and stay exact in a JavaScript number.
    #[test]
    fn line_numbers_of_two_servers_never_meet() {
        let a = super::first_chat_id(1_800_000_000);
        let b = super::first_chat_id(1_800_000_001);
        assert!(a + 60_000 < b);
        assert!(b < (1u64 << 53));
    }
}
