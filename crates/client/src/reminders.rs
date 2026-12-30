//! The reminders a phone shows with the game closed: the daily streak about
//! to end, the weekly cup about to start. At most one a day, at a decent
//! hour, and only for what is really coming: what the player would lose or
//! miss by not opening the game. Settings → Game turns them off.
//!
//! The game works out when each is due while it runs and hands them to the
//! phone's own alarms (`android/java/app/snooklegend/ReminderReceiver.java`):
//! no push service and no server take part.
#![cfg_attr(not(any(test, target_os = "android")), allow(dead_code))]

use crate::i18n::{t, tournament_name, tw};
use crate::localtime::{Local, clock, local};
use snook_legend_proto::{TournamentInfo, TournamentState};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// Before the streak ends, and before the cup starts.
const STREAK_BEFORE: i64 = 3 * HOUR;
const CUP_BEFORE: i64 = HOUR;
/// Local hours a phone may be made to buzz in: from 9:00 to 21:59.
const AWAKE: std::ops::Range<i64> = 9..22;
/// When the streak's hour falls in the night: the evening before it.
const EVENING: i64 = 20;
/// A streak is worth a reminder from this many days in a row.
const STREAK_FROM: u32 = 2;

/// What is due from `now` on: Unix times and texts, soonest first, one a
/// (local) day. `streak`: its days, and the UTC day of the last bonus.
pub fn due(
    now: i64,
    streak: (u32, i64),
    tournaments: &[TournamentInfo],
    local: impl Fn(i64) -> Local,
) -> Vec<(i64, String)> {
    let mut list: Vec<(i64, String)> = tournaments
        .iter()
        .filter(|c| c.state == TournamentState::Registering && !c.private)
        .filter_map(|c| Some((c.starts_at?, c)))
        .map(|(starts, c)| {
            let l = local(starts);
            let text = tw(
                "{name} starts at {t}. Come and play!",
                &[("name", &tournament_name(&c.name)), ("t", &clock(l.hour, l.minute))],
            );
            (starts - CUP_BEFORE, text)
        })
        .filter(|(at, _)| AWAKE.contains(&local(*at).hour))
        .collect();
    let (days, last) = streak;
    if days >= STREAK_FROM {
        // The bonus counts in UTC days: the next day's end is the streak's.
        let ends = (last + 2) * DAY;
        let mut at = ends - STREAK_BEFORE;
        let l = local(at);
        if !AWAKE.contains(&l.hour) {
            let back = (l.hour - EVENING).rem_euclid(24);
            at -= back * HOUR + l.minute * 60;
        }
        let l = local(ends);
        let text = tw(
            "{n} days in a row! Open the game by {t} to keep your streak.",
            &[("n", &days), ("t", &clock(l.hour, l.minute))],
        );
        // First of its day: the streak is what the player would lose.
        list.insert(0, (at, text));
    }
    list.retain(|(at, _)| *at > now);
    let mut days = Vec::new();
    list.retain(|(at, _)| {
        let day = local(*at).days;
        let first = !days.contains(&day);
        days.push(day);
        first
    });
    list.sort_by_key(|(at, _)| *at);
    list
}

/// Keeps the phone's alarms in step with what is due.
#[derive(Default)]
pub struct Reminders {
    /// As last handed over.
    set: Option<String>,
    timer: f32,
}

impl Reminders {
    /// Called every frame; now and then, what to hand over if it changed: a
    /// line for each (its Unix time, a tab, its text).
    pub fn tick(
        &mut self,
        dt: f32,
        on: bool,
        streak: (u32, i64),
        tournaments: &[TournamentInfo],
    ) -> Option<String> {
        self.timer -= dt;
        if self.timer > 0.0 {
            return None;
        }
        self.timer = 3.0;
        let mut text = String::new();
        if on {
            for (at, line) in due(crate::util::unix_now(), streak, tournaments, local) {
                // (A tournament's name comes from the server.)
                let line: String =
                    line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                text.push_str(&format!("{at}\t{line}\n"));
            }
        }
        if self.set.as_ref() == Some(&text) {
            return None;
        }
        self.set = Some(text.clone());
        Some(text)
    }

    /// What the phone's settings call them.
    pub fn channel() -> &'static str {
        t("Reminders")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock `east` hours ahead of UTC.
    fn zone(east: i64) -> impl Fn(i64) -> Local {
        move |at| {
            let t = at + east * HOUR;
            Local {
                year: 2026,
                month: 1,
                day: 1,
                hour: t.rem_euclid(DAY) / HOUR,
                minute: t.rem_euclid(HOUR) / 60,
                weekday: 0,
                days: t.div_euclid(DAY),
            }
        }
    }

    fn cup(starts_at: i64) -> TournamentInfo {
        serde_json::from_value(serde_json::json!({
            "id": 1, "name": "Saturday Cup", "host": "", "size": 16, "rated": false,
            "rules": "official", "private": false, "state": "registering",
            "players": [], "rounds": [], "champion": null, "starts_at": starts_at,
        }))
        .unwrap()
    }

    #[test]
    fn the_streaks_comes_while_it_can_still_be_kept_and_nobody_sleeps() {
        for east in -11..=14 {
            let now = 100 * DAY + 5 * HOUR;
            let list = due(now, (4, 100), &[], zone(east));
            let [(at, text)] = &list[..] else { panic!("{east}: {list:?}") };
            assert!((101 * DAY..102 * DAY).contains(at), "{east}: {at}");
            assert!(AWAKE.contains(&zone(east)(*at).hour), "{east}");
            assert!(text.contains('4'), "{text}");
        }
        // Brazil: three hours before nine in the evening.
        let at = due(100 * DAY, (4, 100), &[], zone(-3))[0].0;
        assert_eq!(zone(-3)(at).hour, 18);
        // One day is no streak yet, and a lost one is gone.
        assert!(due(100 * DAY, (1, 100), &[], zone(-3)).is_empty());
        assert!(due(103 * DAY, (9, 100), &[], zone(-3)).is_empty());
    }

    #[test]
    fn the_cups_comes_an_hour_before_unless_it_is_night() {
        let starts = 101 * DAY + 23 * HOUR; // 20:00 in Brazil.
        let list = due(100 * DAY, (0, 0), &[cup(starts)], zone(-3));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].0, starts - HOUR);
        assert!(due(100 * DAY, (0, 0), &[cup(starts)], zone(5)).is_empty());
        assert!(due(starts - 60, (0, 0), &[cup(starts)], zone(-3)).is_empty());
    }

    #[test]
    fn one_a_day_and_the_streak_goes_first() {
        let starts = 101 * DAY + 23 * HOUR;
        let list = due(100 * DAY, (4, 100), &[cup(starts)], zone(-3));
        assert_eq!(list.len(), 1);
        assert!(!list[0].1.contains("Cup"), "{list:?}");
        // On different days, both.
        let list = due(100 * DAY, (4, 100), &[cup(starts + DAY)], zone(-3));
        assert_eq!(list.len(), 2);
        assert!(list[0].0 < list[1].0);
    }

    #[test]
    fn handed_over_once_and_taken_back_when_turned_off() {
        let today = crate::util::unix_now().div_euclid(DAY);
        let mut r = Reminders::default();
        let first = r.tick(1.0, true, (4, today), &[]).unwrap();
        assert_eq!(first.lines().count(), 1, "{first}");
        assert!(r.tick(5.0, true, (4, today), &[]).is_none());
        assert_eq!(r.tick(5.0, false, (4, today), &[]).as_deref(), Some(""));
    }
}
