//! Daily and weekly missions (the list is in `snook_legend_proto::missions`):
//! progress from rated games that pay coins, from checked games against the
//! computer, the daily challenge and the drills, and the coins a finished
//! mission brings (with something more for all of a day's).

use snook_legend_core::stats::ShotStats;
use snook_legend_proto::ServerMsg;
use snook_legend_proto::missions::{self, Goal, Mission, MissionState};

use crate::store::User;
use crate::{Server, now};

/// Today's and this week's missions with `user`'s progress.
pub async fn message(server: &Server, user: &User) -> ServerMsg {
    let t = now();
    let (daily, weekly) = (missions::daily(t), missions::weekly(t));
    let periods: Vec<String> =
        daily.iter().chain(&weekly).map(|m| missions::period(m, t)).collect();
    let rows = server.store.mission_progress(user.id, &periods).await.unwrap_or_default();
    let state = |list: &[&Mission]| -> Vec<MissionState> {
        list.iter()
            .map(|m| {
                let period = missions::period(m, t);
                let progress = rows
                    .iter()
                    .find(|(p, c, _)| *p == period && c == m.code)
                    .map_or(0, |(_, _, n)| *n);
                MissionState { code: m.code.to_string(), progress }
            })
            .collect()
    };
    ServerMsg::Missions {
        daily: state(&daily),
        weekly: state(&weekly),
        day_ends: missions::day_ends(t),
        week_ends: missions::week_ends(t),
    }
}

/// Sends `user` their missions (when online).
pub async fn push(server: &Server, user: &User) {
    if server.config.settings.lan {
        return;
    }
    let msg = message(server, user).await;
    server.with(|l| l.notify(&user.username, msg));
}

/// A game that counts is over (a rated one that pays coins, or one against
/// the computer): `user` won it or not, with these numbers. Moves the
/// missions on and pays the ones it finished.
pub async fn after_game(server: &Server, user: &User, won: bool, stats: &ShotStats) {
    advance(server, user, |goal| missions::counts(goal, won, stats)).await;
    push(server, user).await;
}

/// `user` did what `goal` asks for, once (the ones that aren't games).
pub async fn after(server: &Server, user: &User, goal: Goal) {
    if advance(server, user, |g| (g == goal) as u32).await {
        push(server, user).await;
    }
}

/// True if any of them moved.
async fn advance(server: &Server, user: &User, by: impl Fn(Goal) -> u32) -> bool {
    if server.config.settings.lan {
        return false;
    }
    let t = now();
    let mut moved = false;
    let mut daily_done = false;
    for m in missions::daily(t).into_iter().chain(missions::weekly(t)) {
        let amount = by(m.goal);
        if amount == 0 {
            continue;
        }
        let period = missions::period(m, t);
        let ends = if m.weekly { missions::week_ends(t) } else { missions::day_ends(t) };
        let progress = match server
            .store
            .advance_mission(user.id, &period, m.code, amount, m.target, ends)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("mission {} of {}: {e}", m.code, user.username);
                continue;
            }
        };
        moved = true;
        if progress < m.target {
            continue;
        }
        daily_done |= !m.weekly;
        // Keyed by the mission and its period: paid once.
        let reference = format!("mission:{}:{period}:{}", user.id, m.code);
        let reason = format!("mission {}", m.code);
        match server.store.credit(user.id, m.reward as i64, &reason, Some(&reference), t).await {
            Ok(true) => server.with(|l| {
                l.notify(
                    &user.username,
                    ServerMsg::CoinsEarned { amount: m.reward, reason: "mission".into() },
                )
            }),
            Ok(false) => {}
            Err(e) => tracing::error!("paying mission {} to {}: {e}", m.code, user.username),
        }
    }
    if daily_done {
        all_daily(server, user, t).await;
    }
    moved
}

/// The bonus for all of the day's missions, once they are complete.
async fn all_daily(server: &Server, user: &User, t: i64) {
    let today = missions::daily(t);
    let period = missions::period(today[0], t);
    let Ok(rows) = server.store.mission_progress(user.id, std::slice::from_ref(&period)).await
    else {
        return;
    };
    let done = |m: &&Mission| rows.iter().any(|(_, c, n)| c == m.code && *n >= m.target);
    if !today.iter().all(|m| done(m)) {
        return;
    }
    // Keyed by the day: paid once.
    let reference = format!("mission:{}:{period}:all", user.id);
    let coins = missions::ALL_DAILY_REWARD;
    match server.store.credit(user.id, coins as i64, "missions", Some(&reference), t).await {
        Ok(true) => {
            server.with(|l| {
                l.notify(
                    &user.username,
                    ServerMsg::CoinsEarned { amount: coins, reason: "missions".into() },
                )
            });
            crate::account::award_xp(server, user, snook_legend_proto::xp::ALL_MISSIONS).await;
        }
        Ok(false) => {}
        Err(e) => tracing::error!("paying the day's missions to {}: {e}", user.username),
    }
}
