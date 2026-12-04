//! The shot analysis, a VIP feature (see `snook_legend_proto::advanced`):
//! the player's whole analysis, their pots week by week, and the same
//! numbers for the players of their league. Only VIP members get it, and
//! only their own: profiles don't carry it.
//!
//! The weeks are added up when a game's analysis is (see
//! [`crate::analysis::after_match`]); a league's numbers sum many players'
//! analyses, so they are kept for a while (they change slowly).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use snook_legend_proto::advanced::{AdvancedStats, Sums, WEEKS, Week};
use snook_legend_proto::analysis::Tally;
use snook_legend_proto::{Rules, ServerMsg, Tier};

use crate::store::User;
use crate::{Server, now, shop};

/// How long a league's numbers are kept before they are read again.
const LEAGUE_KEPT: Duration = Duration::from_secs(15 * 60);

/// A league's numbers as read: when, the sums, and how many players.
type League = (Instant, Sums, u32);

/// The leagues' numbers read lately, by rules and tier.
#[derive(Default)]
pub struct LeagueCache {
    leagues: Mutex<HashMap<(Rules, Tier), League>>,
    /// How many players each league has, and when that was read.
    players: Mutex<Option<(Instant, snook_legend_proto::PerRules<Vec<u32>>)>>,
}

/// The players of `tier` under `rules`, pooled (read again every
/// [`LEAGUE_KEPT`]).
async fn league(server: &Server, rules: Rules, tier: Tier) -> (Sums, u32) {
    let cache = &server.leagues;
    if let Some((at, sums, players)) =
        cache.leagues.lock().unwrap_or_else(|e| e.into_inner()).get(&(rules, tier))
        && at.elapsed() < LEAGUE_KEPT
    {
        return (sums.clone(), *players);
    }
    match server.store.league_analysis(rules, tier).await {
        Ok((analysis, players)) => {
            let sums = Sums::of(&analysis);
            cache
                .leagues
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((rules, tier), (Instant::now(), sums.clone(), players));
            (sums, players)
        }
        Err(e) => {
            tracing::warn!("the league's analysis ({rules:?}, {tier:?}): {e}");
            (Sums::default(), 0)
        }
    }
}

/// `me`'s advanced statistics under `rules` (only the league and the VIP
/// flag for a player who is not VIP: the game shows a preview).
pub async fn handle(server: &Server, me: &User, rules: Rules, send: &impl Fn(ServerMsg)) {
    let record = me.records.get(rules);
    // Their league: the one of their peak (a game before 0.14.4 reads it
    // as one of its seven tiers, see `AdvancedStats::tier`).
    let tier = (record.games > 0).then(|| record.tier());
    let wallet = server.store.wallet(me.id).await.unwrap_or_default();
    let vip = shop::is_vip(&wallet, now());
    let mut stats = AdvancedStats { rules, vip, tier, reached: tier, ..Default::default() };
    if vip {
        let (analysis, weeks) = tokio::join!(
            server.store.shot_analysis(me.id),
            server.store.shot_weeks(me.id, WEEKS as u32)
        );
        let analysis = analysis.unwrap_or_default();
        stats.games = analysis.games;
        stats.mine = Sums::of(&analysis);
        stats.analysis = Some(Box::new(analysis));
        stats.weeks = weeks
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|w| Week {
                week: w.week,
                pots: Tally { attempts: w.attempts, made: w.made.min(w.attempts) },
                games: w.games,
            })
            .collect();
        // The league of a player without rated games yet: the one they
        // start in.
        let (league, players) = league(server, rules, tier.unwrap_or(record.tier())).await;
        stats.league = league;
        stats.league_players = players;
    }
    send(ServerMsg::AdvancedStats { stats: Box::new(stats) });
}

/// How long the leagues' head counts are kept before they are read again.
const COUNTS_KEPT: Duration = Duration::from_secs(60);

/// How many players each league has under each of the rules (the road of
/// the leagues on a profile), read again every [`COUNTS_KEPT`]. Empty on a
/// local network (no ratings there) and when the database fails.
pub async fn league_players(server: &Server) -> snook_legend_proto::PerRules<Vec<u32>> {
    if server.config.settings.lan {
        return Default::default();
    }
    let cache = &server.leagues.players;
    if let Some((at, counts)) = &*cache.lock().unwrap_or_else(|e| e.into_inner())
        && at.elapsed() < COUNTS_KEPT
    {
        return counts.clone();
    }
    // One reader at a time: the others wait for what it finds instead of
    // all counting the same players when the cache runs out.
    static READING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _reading = READING.lock().await;
    if let Some((at, counts)) = &*cache.lock().unwrap_or_else(|e| e.into_inner())
        && at.elapsed() < COUNTS_KEPT
    {
        return counts.clone();
    }
    let mut counts = snook_legend_proto::PerRules::<Vec<u32>>::default();
    for rules in Rules::ALL {
        match server.store.league_counts(rules, now()).await {
            Ok(n) => *counts.get_mut(rules) = n,
            Err(e) => {
                tracing::warn!("the leagues' players ({rules:?}): {e}");
                return Default::default();
            }
        }
    }
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), counts.clone()));
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leagues_cover_every_rating_once() {
        assert_eq!(Tier::Rookie.range(), (i32::MIN, 1250));
        assert_eq!(Tier::Skilled1.range(), (1500, 1650));
        assert_eq!(Tier::Legend.range(), (3000, i32::MAX));
        for pair in Tier::ALL.windows(2) {
            assert_eq!(pair[0].range().1, pair[1].range().0);
        }
    }
}
