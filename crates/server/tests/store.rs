//! The storage back ends behave the same. The in-memory store is always
//! tested; PostgreSQL when `SNOOK_LEGEND_TEST_DATABASE_URL` points at an empty
//! database (it is wiped first), e.g.
//! `SNOOK_LEGEND_TEST_DATABASE_URL=postgres://snook-legend:snook-legend@localhost/snook_legend_test`.

use snook_legend_core::stats::ShotStats;
use snook_legend_core::{GameOverReason, Shot};
use snook_legend_proto::replay::{Replay, Stroke};
use snook_legend_proto::{PerRules, Role, Rules};
use snook_legend_server::store::{
    AuditSearch, BuyOutcome, ChatRow, FriendOutcome, FriendState, LiveMatch, MatchRecord, NewNote,
    NewNotification, NewReport, NewUser, Payment, Rename, SessionKind, Store, TournamentRecord,
    User, UserFilter, UserSearch, UserSort, day_of,
};

/// A search of the staff's list by name only.
fn named(q: &str) -> UserSearch {
    UserSearch { q: q.into(), ..Default::default() }
}

fn new_user<'a>(name: &'a str) -> NewUser<'a> {
    NewUser {
        username: name,
        password_hash: "h",
        country: "BR",
        rating: 1200,
        role: Role::Player,
        ip: "1.2.3.4",
        minor: None,
    }
}

async fn exercise(store: Store) {
    let t = 1_700_000_000;
    let a = store.create_user(&new_user("Alice")).await.unwrap().unwrap();
    assert!(store.create_user(&new_user("alice")).await.unwrap().is_none(), "case-insensitive");
    let b = store.create_user(&new_user("bob")).await.unwrap().unwrap();
    assert_eq!(store.user_by_name("ALICE").await.unwrap().unwrap().id, a.id);
    // Many at once (the lists' names): those that exist.
    let mut many: Vec<String> = store
        .users_by_ids(&[b.id, a.id, 999_999])
        .await
        .unwrap()
        .into_iter()
        .map(|u| u.username)
        .collect();
    many.sort();
    assert_eq!(many, ["Alice", "bob"]);
    assert!(store.users_by_ids(&[]).await.unwrap().is_empty());

    // Sessions.
    store.create_session("hash1", a.id, SessionKind::Game, t, t + 100).await.unwrap();
    assert!(store.session_user("hash1", SessionKind::Admin, t).await.unwrap().is_none());
    let (u, created) = store.session_user("hash1", SessionKind::Game, t).await.unwrap().unwrap();
    assert_eq!((u.id, created), (a.id, t));
    assert!(store.session_user("hash1", SessionKind::Game, t + 200).await.unwrap().is_none());
    assert_eq!(store.purge_sessions(t + 200).await.unwrap(), 1);

    // The profile picture, kept with the account (and in its session).
    assert_eq!(a.avatar, "");
    store.set_avatar(a.id, "zuri").await.unwrap();
    assert_eq!(store.user_by_id(a.id).await.unwrap().unwrap().avatar, "zuri");
    store.create_session("hash2", a.id, SessionKind::Game, t, t + 100).await.unwrap();
    let (u, _) = store.session_user("hash2", SessionKind::Game, t).await.unwrap().unwrap();
    assert_eq!(u.avatar, "zuri");
    store.set_avatar(a.id, "").await.unwrap();
    assert_eq!(store.user_by_id(a.id).await.unwrap().unwrap().avatar, "");

    // A rated match.
    let m = MatchRecord {
        players: [a.id, b.id],
        winner: 0,
        reason: GameOverReason::PocketedEight,
        rated: true,
        rules: Rules::Brazilian,
        delta: [16, -16],
        ratings_after: [1216, 1184],
        shots: 30,
        tournament: None,
        eight_win: true,
        runout: true,
        shutout: false,
        break_win: false,
        ended_at: t,
        replay: Some(Replay {
            seed: u64::MAX - 5,
            breaker: 1,
            rules: Rules::Brazilian,
            calls: false,
            eight_call: true,
            strokes: vec![
                Stroke::Shot {
                    shot: Shot::new(0.25, 3.5),
                    called: None,
                    cue_ball: None,
                    timeout: false,
                },
                Stroke::TimeFoul,
            ],
        }),
        stats: [
            ShotStats {
                shots: 10,
                potting_shots: 6,
                balls: 7,
                fouls: 1,
                best_run: 4,
                ..Default::default()
            },
            ShotStats {
                shots: 8,
                potting_shots: 2,
                balls: 2,
                fouls: 2,
                best_run: 1,
                ..Default::default()
            },
        ],
        abandoned: None,
        room: None,
        counts: true,
    };
    let ([ua, ub], match_id) = store.record_match(&m).await.unwrap().unwrap();
    let (ua, ub) = (ua.unwrap(), ub.unwrap());
    let record = |u: &User, rules| {
        let r = u.records.get(rules);
        (r.rating, r.peak_rating, r.games, r.wins)
    };
    assert_eq!((record(&ua, Rules::Brazilian), ua.streak), ((1216, 1216, 1, 1), 1));
    assert_eq!((ua.eight_wins, ua.runouts, ua.shutouts), (1, 1, 0));
    assert_eq!((record(&ub, Rules::Brazilian), ub.streak), ((1184, 1200, 1, 0), 0));
    // The other rules' record is untouched.
    assert_eq!(record(&ua, Rules::Official), (1200, 1200, 0, 0));
    let casual = MatchRecord {
        rated: false,
        rules: Rules::Brazilian,
        delta: [0, 0],
        winner: 1,
        replay: None,
        stats: Default::default(),
        abandoned: Some(0),
        room: None,
        counts: true,
        ..m.clone()
    };
    let ([ua, ub], _) = store.record_match(&casual).await.unwrap().unwrap();
    let ua = ua.unwrap();
    assert_eq!((ua.casual_games, ua.abandons), (1, 1));
    // Feats only count in rated games.
    assert_eq!(ub.unwrap().eight_wins, 0);

    // Replays, end-of-game numbers and the rating chart.
    let r = store.replay(match_id).await.unwrap().expect("replay kept");
    assert_eq!(r.replay, m.replay.clone().unwrap());
    assert_eq!((r.players[0].as_str(), r.ratings, r.winner), ("Alice", [1200, 1200], 0));
    assert!(store.replay(match_id + 1).await.unwrap().is_none(), "the casual game has none");
    let c = store.career(a.id).await.unwrap();
    assert_eq!((c.games, c.shots, c.balls, c.best_run, c.pot_rate()), (1, 10, 7, 4, 60));
    assert_eq!(store.rating_history(a.id, Rules::Brazilian, 10).await.unwrap(), vec![(t, 1216)]);
    assert!(store.rating_history(a.id, Rules::Official, 10).await.unwrap().is_empty());

    let history = store.history(b.id, 10).await.unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(
        (history[1].match_id, history[1].replay, history[0].replay),
        (match_id, true, false)
    );
    assert_eq!(history[1].opponent, "Alice");
    assert_eq!((history[1].won, history[1].delta, history[1].rating_after), (false, -16, 1184));
    assert_eq!(history[1].reason, "pocketed_eight");
    assert_eq!(history[1].rules, Rules::Brazilian);

    let lb = store.leaderboard(Rules::Brazilian, 10, t).await.unwrap();
    assert_eq!(lb[0].username, "Alice");
    assert_eq!(lb[0].country, "BR");
    assert!(!lb[0].vip);
    // A country's ranking: its players only, in any case, numbered from 1.
    let br = store.country_leaderboard(Rules::Brazilian, "br", 10, t).await.unwrap();
    assert_eq!((br[0].username.as_str(), br[0].rank), ("Alice", 1));
    assert!(br.iter().all(|e| e.country == "BR"));
    assert!(store.country_leaderboard(Rules::Brazilian, "ZZ", 10, t).await.unwrap().is_empty());
    assert_eq!(store.rank_of(b.id, Rules::Brazilian).await.unwrap(), Some(2));
    // Nobody has played under the official rules yet.
    assert!(store.leaderboard(Rules::Official, 10, t).await.unwrap().is_empty());
    assert_eq!(store.rank_of(b.id, Rules::Official).await.unwrap(), None);

    // A rated game under the official rules: its own rating, peak and
    // ranking, the Brazilian ones left as they were.
    let official = MatchRecord {
        rules: Rules::Official,
        winner: 1,
        delta: [-16, 16],
        ratings_after: [1184, 1216],
        abandoned: None,
        room: None,
        counts: true,
        ended_at: t + 5,
        // Played with the calls of before 0.11.2: kept with the game.
        replay: m.replay.clone().map(|r| Replay {
            rules: Rules::Official,
            calls: true,
            eight_call: false,
            ..r
        }),
        ..m.clone()
    };
    let ([ua, ub], official_id) = store.record_match(&official).await.unwrap().unwrap();
    let (ua, ub) = (ua.unwrap(), ub.unwrap());
    assert_eq!(record(&ua, Rules::Official), (1184, 1200, 1, 0));
    assert_eq!(record(&ub, Rules::Official), (1216, 1216, 1, 1));
    assert_eq!(record(&ua, Rules::Brazilian), (1216, 1216, 1, 1));
    let lb = store.leaderboard(Rules::Official, 10, t).await.unwrap();
    assert_eq!(lb.iter().map(|e| e.username.as_str()).collect::<Vec<_>>(), ["bob", "Alice"]);
    assert_eq!(store.rank_of(b.id, Rules::Official).await.unwrap(), Some(1));
    assert_eq!(store.rank_of(b.id, Rules::Brazilian).await.unwrap(), Some(2));
    assert_eq!(store.rating_history(a.id, Rules::Official, 10).await.unwrap(), vec![(t + 5, 1184)]);
    let r = store.replay(official_id).await.unwrap().expect("replay kept");
    assert_eq!(r.replay.rules, Rules::Official);
    assert!(r.replay.calls && !r.replay.eight_call);
    let r = store.replay(match_id).await.unwrap().expect("replay kept");
    assert!(!r.replay.calls && r.replay.eight_call);
    assert_eq!(store.history(a.id, 10).await.unwrap()[0].rules, Rules::Official);

    // The shop: credits are applied once per reference, purchases never
    // go below zero, refunds are recorded once.
    assert_eq!(store.wallet(a.id).await.unwrap().coins, 0);
    assert_eq!(
        store.buy_item(a.id, "cloth_blue", 400, t).await.unwrap(),
        BuyOutcome::NotEnoughCoins
    );
    assert!(store.credit(a.id, 500, "pack", Some("pay:pi_1"), t).await.unwrap());
    assert!(!store.credit(a.id, 500, "pack", Some("pay:pi_1"), t).await.unwrap(), "same reference");
    assert_eq!(store.wallet(a.id).await.unwrap().coins, 500);
    assert_eq!(store.buy_item(a.id, "cloth_blue", 400, t).await.unwrap(), BuyOutcome::Bought);
    assert_eq!(store.buy_item(a.id, "cloth_blue", 400, t).await.unwrap(), BuyOutcome::AlreadyOwned);
    store.equip(a.id, "cloth", "cloth_blue").await.unwrap();
    store.equip(a.id, "cloth", "cloth_green").await.unwrap();
    let w = store.wallet(a.id).await.unwrap();
    assert_eq!((w.coins, w.owned.clone()), (100, vec!["cloth_blue".to_string()]));
    assert_eq!(w.equipped.get("cloth").map(String::as_str), Some("cloth_green"));
    store.set_vip(a.id, t + 100, false).await.unwrap();
    store.set_vip(a.id, t + 50, false).await.unwrap();
    assert_eq!(store.wallet(a.id).await.unwrap().vip_until, t + 100, "never shortened");
    store.set_vip(a.id, t, true).await.unwrap();
    assert_eq!(store.wallet(a.id).await.unwrap().vip_until, t);
    store.set_stripe_customer(a.id, "cus_1", true).await.unwrap();
    assert_eq!(store.user_by_stripe_customer("cus_1").await.unwrap(), Some(a.id));
    let p = Payment {
        id: "pi_1".into(),
        user_id: a.id,
        kind: "coins".into(),
        coins: 500,
        amount: 490,
        currency: "brl".into(),
        at: t,
        refunded: false,
        test: false,
        email: Some("alice@example.com".into()),
    };
    assert!(store.record_payment(&p).await.unwrap());
    assert!(!store.record_payment(&p).await.unwrap());
    assert!(store.refund_payment("pi_1").await.unwrap());
    assert!(!store.refund_payment("pi_1").await.unwrap());
    assert!(store.payment("pi_1").await.unwrap().unwrap().refunded);
    assert!(store.grant_item(a.id, "cue_ebony", "staff", t).await.unwrap());
    assert!(!store.grant_item(a.id, "cue_ebony", "staff", t).await.unwrap());
    assert_eq!(store.ledger(a.id, 10).await.unwrap().len(), 2);
    assert_eq!(store.payments_of(a.id, 10).await.unwrap().len(), 1);
    assert_eq!(store.payment_email(a.id).await.unwrap().as_deref(), Some("alice@example.com"));
    store.set_vip(a.id, t + 1000, false).await.unwrap();
    assert!(
        store.leaderboard(Rules::Brazilian, 10, t).await.unwrap()[0].vip,
        "the crown shows in the ranking"
    );

    // Coins for playing: the daily bonus once a day, games up to a cap.
    let day = day_of(t);
    let before = store.wallet(a.id).await.unwrap().coins;
    assert!(store.claim_daily(a.id, day, 20).await.unwrap());
    assert!(!store.claim_daily(a.id, day, 20).await.unwrap());
    assert_eq!(store.earn(a.id, day, 25, 40, "win", t).await.unwrap(), 25);
    assert_eq!(store.earn(a.id, day, 25, 40, "win", t).await.unwrap(), 15, "capped");
    assert_eq!(store.earn(a.id, day, 25, 40, "win", t).await.unwrap(), 0);
    assert_eq!(store.earn(a.id, day + 1, 25, 40, "win", t).await.unwrap(), 25, "a new day");
    assert_eq!(store.wallet(a.id).await.unwrap().coins, before + 20 + 25 + 15 + 25);
    // Spending and gifts never go below zero.
    let coins = store.wallet(a.id).await.unwrap().coins;
    assert!(!store.spend(a.id, coins + 1, "fee", Some("tour:1:1"), t).await.unwrap());
    assert!(store.spend(a.id, 10, "fee", Some("tour:1:1"), t).await.unwrap());
    assert_eq!(
        store.gift_item(a.id, b.id, "chalk_red", 1_000_000, t).await.unwrap(),
        BuyOutcome::NotEnoughCoins
    );
    assert_eq!(store.gift_item(a.id, b.id, "chalk_red", 150, t).await.unwrap(), BuyOutcome::Bought);
    // A ledger reference names one change: the same one again is refused,
    // by both stores alike.
    assert!(store.spend(a.id, 1, "fee", Some("tour:1:1"), t).await.is_err());
    assert_eq!(
        store.gift_item(a.id, b.id, "chalk_red", 150, t).await.unwrap(),
        BuyOutcome::AlreadyOwned
    );
    assert!(store.wallet(b.id).await.unwrap().owned.contains(&"chalk_red".to_string()));
    assert_eq!(store.wallet(a.id).await.unwrap().coins, coins - 10 - 150);

    // Games in progress survive a restart.
    let live = LiveMatch {
        id: 1 << 40,
        players: [a.id, b.id],
        partners: None,
        rated: true,
        replay: m.replay.clone().unwrap(),
        updated_at: t,
    };
    store.save_live(&live).await.unwrap();
    let mut later = live.clone();
    later.replay.strokes.push(Stroke::Resign { seat: 0 });
    later.updated_at = t + 5;
    store.save_live(&later).await.unwrap();
    assert_eq!(store.live_match_of(b.id).await.unwrap(), Some(later.clone()));
    assert_eq!(store.purge_live(t).await.unwrap(), 0);
    store.delete_live(live.id).await.unwrap();
    assert!(store.live_match_of(a.id).await.unwrap().is_none());

    // Aim statistics.
    store.add_shot_stats(a.id, &[(14, 10, 9), (2, 5, 5)]).await.unwrap();
    store.add_shot_stats(a.id, &[(14, 10, 8)]).await.unwrap();
    let rows = store.aim_rows(&[11, 14], 5).await.unwrap();
    assert_eq!((rows.len(), rows[0].attempts, rows[0].made), (1, 20, 17));
    assert!(store.aim_rows(&[11, 14], 50).await.unwrap().is_empty());

    // Activity and metrics.
    store.mark_active(a.id, day).await.unwrap();
    store.mark_active(a.id, day).await.unwrap();
    store.mark_active(b.id, day).await.unwrap();
    let metrics = store.metrics(t).await.unwrap();
    assert_eq!(metrics.days.len(), 30);
    assert_eq!(metrics.days.last().unwrap().1, 2);

    // Achievements.
    let new = store.add_achievements(a.id, &["wins_1", "games_1"], t).await.unwrap();
    assert_eq!(new.len(), 2);
    let new = store.add_achievements(a.id, &["wins_1", "eight_10"], t).await.unwrap();
    assert_eq!(new, vec!["eight_10".to_string()]);
    assert_eq!(store.achievements(a.id).await.unwrap().len(), 3);

    // Friends.
    assert_eq!(store.friend_request(a.id, b.id, t).await.unwrap(), FriendOutcome::Sent);
    assert_eq!(store.friend_request(a.id, b.id, t).await.unwrap(), FriendOutcome::AlreadySent);
    let fb = store.friends(b.id).await.unwrap();
    assert_eq!(fb[0].1, FriendState::Incoming);
    assert!(store.friend_accept(b.id, a.id).await.unwrap());
    assert_eq!(store.friend_count(a.id).await.unwrap(), 1);
    assert_eq!(store.friends(a.id).await.unwrap()[0].1, FriendState::Friends);
    store.friend_remove(b.id, a.id).await.unwrap();
    assert_eq!(store.friend_count(a.id).await.unwrap(), 0);
    // Asking someone who already asked you makes you friends.
    store.friend_request(b.id, a.id, t).await.unwrap();
    assert_eq!(store.friend_request(a.id, b.id, t).await.unwrap(), FriendOutcome::Accepted);

    // Blocks, reports, staff.
    store.block(a.id, b.id).await.unwrap();
    assert_eq!(store.blocked(a.id).await.unwrap()[0].id, b.id);
    store.unblock(a.id, b.id).await.unwrap();
    assert!(store.blocked(a.id).await.unwrap().is_empty());
    store
        .create_report(&NewReport {
            reporter: a.id,
            target: b.id,
            reason: "Spam".into(),
            details: "d".into(),
            context: "c".into(),
            at: t,
        })
        .await
        .unwrap();
    let open = store.reports(Some(0), 10).await.unwrap();
    assert_eq!((open.len(), open[0].target.as_str()), (1, "bob"));
    assert!(store.resolve_report(open[0].id, a.id, 2, "ok", t).await.unwrap());
    assert!(store.reports(Some(0), 10).await.unwrap().is_empty());
    assert_eq!(store.reports_about(b.id, 10).await.unwrap().len(), 1);
    store.set_ban(b.id, Some(t + 50), Some("spam")).await.unwrap();
    assert!(store.user_by_id(b.id).await.unwrap().unwrap().is_banned(t));
    // Only a ban still running hides a player from the ranking (this one
    // ended long ago).
    assert!(
        store
            .leaderboard(Rules::Brazilian, 10, snook_legend_server::now())
            .await
            .unwrap()
            .iter()
            .any(|e| e.username == "bob")
    );
    store.set_ban(a.id, Some(i64::MAX), Some("cheating")).await.unwrap();
    assert!(
        !store
            .leaderboard(Rules::Brazilian, 10, snook_legend_server::now())
            .await
            .unwrap()
            .iter()
            .any(|e| e.username == "Alice")
    );
    assert_eq!(store.rank_of(b.id, Rules::Brazilian).await.unwrap(), Some(1));
    store.set_ban(a.id, None, None).await.unwrap();
    assert_eq!(store.rank_of(b.id, Rules::Brazilian).await.unwrap(), Some(2));
    store.set_mute(b.id, Some(t + 50)).await.unwrap();
    store.set_role(a.id, Role::Moderator).await.unwrap();
    assert_eq!(store.user_by_id(a.id).await.unwrap().unwrap().role, Role::Moderator);
    store.audit(a.id, "ban", "bob", "1h", t).await.unwrap();
    assert_eq!(store.audit_log(5).await.unwrap()[0].staff, "Alice");
    let (found, total) = store.search_users(&named("o"), 0, 10).await.unwrap();
    assert_eq!((found.len(), total), (1, 1));
    let (all, total) = store.search_users(&named(""), 0, 1).await.unwrap();
    assert_eq!((all.len(), total), (1, 2));
    let o = store.overview(t).await.unwrap();
    assert_eq!((o.users, o.matches_total), (2, 3));
    assert_eq!(o.matches_24h_by_rules, PerRules::new(2, 1));

    store
        .record_tournament(&TournamentRecord {
            name: "Cup".into(),
            host: Some(a.id),
            size: 4,
            rated: false,
            players: vec![a.id, b.id],
            winner: Some(a.id),
            finished_at: t,
            entry_fee: 50,
            prizes: "Alice:70".into(),
            lounge_id: Some(42),
        })
        .await
        .unwrap();
    // The server's own (the weekly cup, an event) has no host.
    store
        .record_tournament(&TournamentRecord {
            name: "Weekly Cup".into(),
            host: None,
            size: 4,
            rated: true,
            players: vec![a.id, b.id],
            winner: Some(b.id),
            finished_at: t,
            entry_fee: 0,
            prizes: String::new(),
            lounge_id: None,
        })
        .await
        .unwrap();
    let ua = store.user_by_id(a.id).await.unwrap().unwrap();
    assert_eq!((ua.tournaments_played, ua.tournaments_won), (2, 1));
    // The same tournament written again (an answer lost on the way): once.
    let again = TournamentRecord {
        name: "Cup".into(),
        host: Some(a.id),
        size: 4,
        rated: false,
        players: vec![a.id, b.id],
        winner: Some(a.id),
        finished_at: t,
        entry_fee: 50,
        prizes: "Alice:70".into(),
        lounge_id: Some(42),
    };
    assert!(!store.record_tournament(&again).await.unwrap());
    let ua = store.user_by_id(a.id).await.unwrap().unwrap();
    assert_eq!((ua.tournaments_played, ua.tournaments_won), (2, 1));
    // The daily challenge.
    let d = 20_000;
    assert_eq!(store.daily_seed(d, 42).await.unwrap(), 42);
    assert_eq!(store.daily_seed(d, 43).await.unwrap(), 42, "drawn once");
    assert_eq!(
        store.daily_finish(a.id, d, t, Some(3), false, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::NotStarted
    );
    assert!(store.daily_start(a.id, d, t, 2).await.unwrap());
    assert_eq!(store.daily_row(a.id, d).await.unwrap().started_at, t);
    assert_eq!(
        store.daily_finish(a.id, d, t + 61, Some(3), false, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::NotStarted,
        "too late"
    );
    assert!(store.daily_start(a.id, d, t + 100, 2).await.unwrap());
    assert!(!store.daily_start(a.id, d, t + 101, 2).await.unwrap(), "two attempts");
    assert_eq!(
        store.daily_finish(a.id, d, t + 110, Some(4), false, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::Counted { improved: true, first_clear: false }
    );
    assert!(store.daily_start(b.id, d, t, 2).await.unwrap());
    assert_eq!(
        store.daily_finish(b.id, d, t + 5, Some(4), true, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::Counted { improved: true, first_clear: true }
    );
    let (board, players) = store.daily_board(d, 10).await.unwrap();
    assert_eq!(players, 2);
    // A tie: the quicker attempt leads (5 seconds against 10).
    assert_eq!(
        board.iter().map(|r| (r.user_id, r.balls, r.secs)).collect::<Vec<_>>(),
        [(b.id, 4, 5), (a.id, 4, 10)]
    );
    assert_eq!(store.daily_rank(a.id, d).await.unwrap(), Some(2));
    assert_eq!(store.daily_rank(b.id, 999).await.unwrap(), None);
    assert_eq!(store.daily_wins(b.id, d + 1).await.unwrap(), vec![(d, 2)]);
    assert!(store.daily_wins(a.id, d + 1).await.unwrap().is_empty());
    let row = store.daily_row(b.id, d).await.unwrap();
    assert_eq!((row.attempts, row.started_at, row.best, row.cleared), (1, 0, Some(4), true));
    // As many balls more slowly isn't better; more quickly is, and leads
    // although made later.
    assert!(store.daily_start(b.id, d, t + 200, 3).await.unwrap());
    assert_eq!(
        store.daily_finish(b.id, d, t + 230, Some(4), false, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::Counted { improved: false, first_clear: false }
    );
    assert!(store.daily_start(a.id, d, t + 300, 3).await.unwrap());
    assert_eq!(
        store.daily_finish(a.id, d, t + 302, Some(4), false, 60).await.unwrap(),
        snook_legend_server::store::DailyFinish::Counted { improved: true, first_clear: false }
    );
    assert_eq!(store.daily_rank(a.id, d).await.unwrap(), Some(1));
    assert_eq!(store.daily_row(a.id, d).await.unwrap().best_secs, 2);
    assert_eq!(store.daily_wins(a.id, d + 1).await.unwrap(), vec![(d, 2)]);

    // Drills: bests, tables and the challenge rating.
    assert_eq!(store.drill_record(a.id, "cut", 2, t).await.unwrap(), None);
    assert_eq!(store.drill_record(a.id, "cut", 1, t + 1).await.unwrap(), Some(2));
    assert_eq!(store.drill_record(b.id, "cut", 2, t - 5).await.unwrap(), None);
    assert_eq!(store.drill_bests(a.id).await.unwrap(), vec![("cut".to_string(), 2)]);
    let board = store.drill_board("cut", 5).await.unwrap();
    assert_eq!(board.iter().map(|r| r.score).collect::<Vec<_>>(), [2, 2]);
    assert_eq!(board[0].username, "bob", "earlier first on a tie");
    store.set_challenge_rating(a.id, 302, 3, t).await.unwrap();
    store.set_challenge_rating(b.id, 202, 2, t).await.unwrap();
    let (leaders, rank) = store.challenge_board(b.id, 5).await.unwrap();
    assert_eq!(
        (leaders[0].username.as_str(), leaders[0].score, leaders[0].stars),
        ("Alice", 302, 3)
    );
    assert_eq!(rank, Some(2));

    // The trophy shelf: the tournaments won, newest first.
    assert_eq!(store.tournaments_won(a.id, 10).await.unwrap(), vec![("Cup".to_string(), 2, t)]);
    assert_eq!(
        store.tournaments_won(b.id, 10).await.unwrap(),
        vec![("Weekly Cup".to_string(), 2, t)]
    );
    store.set_country(a.id, "PT").await.unwrap();
    assert_eq!(store.user_by_id(a.id).await.unwrap().unwrap().country, "PT");

    // Recovery e-mail, then deleting the account: it is anonymised and the
    // opponent keeps the games.
    store.set_recovery_email(b.id, Some("bob@example.com")).await.unwrap();
    let (found, _) = store.search_users(&named("bob@example.com"), 0, 10).await.unwrap();
    assert_eq!(found[0].id, b.id);
    store.create_session("hash_b", b.id, SessionKind::Game, t, t + 100).await.unwrap();
    store.delete_account(b.id, t).await.unwrap();
    let gone = store.user_by_id(b.id).await.unwrap().unwrap();
    assert_eq!(gone.username, format!("deleted-{}", b.id));
    assert!(
        gone.deleted_at.is_some() && gone.recovery_email.is_none() && gone.password_hash.is_empty()
    );
    assert!(store.session_user("hash_b", SessionKind::Game, t).await.unwrap().is_none());
    assert!(store.user_by_name("bob").await.unwrap().is_none());
    let history = store.history(a.id, 10).await.unwrap();
    assert_eq!(history.len(), 3, "the other player's history stays");
    assert_eq!(history[0].opponent, format!("deleted-{}", b.id));
    for rules in Rules::ALL {
        let board = store.leaderboard(rules, 10, t).await.unwrap();
        assert!(board.iter().all(|e| e.username != gone.username));
    }
    // It leaves the other boards too: their rows, counts and places, and
    // the days it led.
    let (board, players) = store.daily_board(d, 10).await.unwrap();
    assert_eq!((board.len(), players), (1, 1));
    assert_eq!(store.daily_rank(a.id, d).await.unwrap(), Some(1));
    assert_eq!(store.daily_wins(a.id, d + 1).await.unwrap(), vec![(d, 1)]);
    let drills = store.drill_board("cut", 5).await.unwrap();
    assert_eq!(drills.iter().map(|r| r.username.as_str()).collect::<Vec<_>>(), ["Alice"]);
    let (leaders, rank) = store.challenge_board(a.id, 5).await.unwrap();
    assert_eq!((leaders.len(), rank), (1, Some(1)));

    // Missions: progress adds up to the target, per period.
    let day = "d19700".to_string();
    assert_eq!(store.advance_mission(a.id, &day, "d_balls", 9, 15, t + 50).await.unwrap(), 9);
    assert_eq!(store.advance_mission(a.id, &day, "d_balls", 9, 15, t + 50).await.unwrap(), 15);
    assert_eq!(store.advance_mission(a.id, "w2800", "w_win", 1, 10, t + 500).await.unwrap(), 1);
    let mut rows = store.mission_progress(a.id, &[day.clone(), "w2800".into()]).await.unwrap();
    rows.sort();
    assert_eq!(
        rows,
        vec![(day.clone(), "d_balls".into(), 15), ("w2800".into(), "w_win".into(), 1)]
    );
    assert!(store.mission_progress(a.id, &["d1".into()]).await.unwrap().is_empty());
    assert_eq!(store.purge_missions(t + 100).await.unwrap(), 1, "the day is over");
    assert_eq!(store.mission_progress(a.id, &[day]).await.unwrap(), vec![]);

    // The lounge's board: pinned notes first, then the newest.
    let note = |text, at, expires_at, pinned, action| NewNote {
        text,
        author_id: a.id,
        at,
        expires_at,
        kind: "event",
        pinned,
        action,
    };
    let first = store.add_board_note(&note("Rules", t, None, true, None)).await.unwrap();
    let second =
        store.add_board_note(&note("Cup", t + 1, Some(t + 60), false, Some("shop"))).await.unwrap();
    let notes = store.board_notes(t + 10).await.unwrap();
    assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), vec![first, second]);
    assert_eq!(notes[0].author, "Alice");
    assert_eq!((notes[1].kind.as_str(), notes[1].action.as_deref()), ("event", Some("shop")));
    assert!(notes[0].pinned && !notes[1].pinned);
    assert_eq!(store.board_notes(t + 61).await.unwrap().len(), 1, "expired");
    assert!(store.remove_board_note(first).await.unwrap());
    assert!(!store.remove_board_note(first).await.unwrap());
    // Items can be taken back (a refunded pack's), once.
    let owner = store.create_user(&new_user("revoked")).await.unwrap().unwrap();
    store.credit(owner.id, 500, "test", None, t).await.unwrap();
    assert_eq!(store.buy_item(owner.id, "chalk_red", 150, t).await.unwrap(), BuyOutcome::Bought);
    assert_eq!(store.revoke_items(owner.id, &["chalk_red"]).await.unwrap(), 1);
    assert_eq!(store.revoke_items(owner.id, &["chalk_red"]).await.unwrap(), 0);
}

/// Retention, on a store of its own (the accounts are created now).
async fn retention(store: Store) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
        as i64;
    let a = store.create_user(&new_user("ret_a")).await.unwrap().unwrap();
    let b = store.create_user(&new_user("ret_b")).await.unwrap().unwrap();
    let d = day_of(a.created_at);
    store.mark_active(a.id, d + 1).await.unwrap();
    store.mark_active(b.id, d + 7).await.unwrap();
    store.mark_active(a.id, d + 30).await.unwrap();
    let day = 86_400;
    // Two days later: one of the two came back the next day; day 7 hasn't come.
    let m = store.metrics(now + 2 * day).await.unwrap();
    assert_eq!((m.retention_d1, m.retention_d7, m.retention_d30), (50.0, 0.0, 0.0));
    let week = m.cohorts.iter().find(|c| c.accounts > 0).expect("their week");
    assert_eq!((week.accounts, week.d1, week.d7, week.d30), (2, Some(50.0), None, None));
    assert_eq!(m.cohorts.len() as i64, snook_legend_server::store::COHORT_WEEKS);
    // A month later: all three measured.
    let m = store.metrics(now + 31 * day).await.unwrap();
    assert_eq!((m.retention_d7, m.retention_d30), (50.0, 50.0));
    let week = m.cohorts.iter().find(|c| c.accounts > 0).expect("their week");
    assert_eq!((week.d1, week.d7, week.d30), (Some(50.0), Some(50.0), Some(50.0)));
}

/// Username changes: a limited number, and never to someone else's name.
async fn renames(store: &Store) {
    let a = store.create_user(&new_user("ren_a")).await.unwrap().unwrap();
    store.create_user(&new_user("ren_b")).await.unwrap().unwrap();
    assert_eq!(a.name_changes, 0);
    assert_eq!(store.change_username(a.id, "REN_B", 3).await.unwrap(), Rename::Taken);
    assert_eq!(store.change_username(a.id, "ren_c", 3).await.unwrap(), Rename::Done);
    // Only the letter case: the same name to the index, still a change.
    assert_eq!(store.change_username(a.id, "Ren_C", 3).await.unwrap(), Rename::Done);
    let u = store.user_by_name("ren_c").await.unwrap().unwrap();
    assert_eq!((u.id, u.username.as_str(), u.name_changes), (a.id, "Ren_C", 2));
    assert!(store.user_by_name("ren_a").await.unwrap().is_none(), "the old name is free");
    assert_eq!(store.change_username(a.id, "ren_d", 3).await.unwrap(), Rename::Done);
    assert_eq!(store.change_username(a.id, "ren_e", 3).await.unwrap(), Rename::NoChangesLeft);
    assert_eq!(store.user_by_id(a.id).await.unwrap().unwrap().username, "ren_d");
    // The old name is anyone's again.
    assert!(store.create_user(&new_user("ren_a")).await.unwrap().is_some());
    // A deleted account keeps its anonymous name.
    let gone = store.create_user(&new_user("ren_gone")).await.unwrap().unwrap();
    store.delete_account(gone.id, 1).await.unwrap();
    assert_eq!(store.change_username(gone.id, "ren_back", 3).await.unwrap(), Rename::NoChangesLeft);
}

#[tokio::test]
async fn memory_store() {
    exercise(Store::memory()).await;
    retention(Store::memory()).await;
    renames(&Store::memory()).await;
    staff_tools(&Store::memory()).await;
    audit_fixes(&Store::memory()).await;
    match_social(&Store::memory()).await;
    ops_and_modes(&Store::memory()).await;
    account_security(&Store::memory()).await;
    clients(&Store::memory()).await;
    addresses_and_countries(&Store::memory()).await;
    most_active(&Store::memory()).await;
    lounge_chat(&Store::memory()).await;
    forgotten(&Store::memory()).await;
}

#[tokio::test]
async fn postgres_store() {
    let Ok(url) = std::env::var("SNOOK_LEGEND_TEST_DATABASE_URL") else {
        eprintln!("SNOOK_LEGEND_TEST_DATABASE_URL not set: skipping");
        return;
    };
    // Start from an empty database.
    {
        use sqlx::Executor;
        let pool = sqlx::PgPool::connect(&url).await.unwrap();
        pool.execute("DROP SCHEMA public CASCADE; CREATE SCHEMA public;").await.unwrap();
    }
    exercise(Store::postgres(&url, 3).await.unwrap()).await;
    {
        use sqlx::Executor;
        let pool = sqlx::PgPool::connect(&url).await.unwrap();
        pool.execute("DROP SCHEMA public CASCADE; CREATE SCHEMA public;").await.unwrap();
    }
    retention(Store::postgres(&url, 3).await.unwrap()).await;
    renames(&Store::postgres(&url, 3).await.unwrap()).await;
    staff_tools(&Store::postgres(&url, 3).await.unwrap()).await;
    audit_fixes(&Store::postgres(&url, 3).await.unwrap()).await;
    match_social(&Store::postgres(&url, 3).await.unwrap()).await;
    ops_and_modes(&Store::postgres(&url, 3).await.unwrap()).await;
    account_security(&Store::postgres(&url, 3).await.unwrap()).await;
    clients(&Store::postgres(&url, 3).await.unwrap()).await;
    addresses_and_countries(&Store::postgres(&url, 3).await.unwrap()).await;
    most_active(&Store::postgres(&url, 3).await.unwrap()).await;
    lounge_chat(&Store::postgres(&url, 3).await.unwrap()).await;
    forgotten(&Store::postgres(&url, 3).await.unwrap()).await;
}

/// A deleted account leaves nothing written to it or by it (0.14.9): its
/// inbox, the names it had, its place in the credits, its lounge chat. The
/// others' stay.
async fn forgotten(store: &Store) {
    let gone = store.create_user(&new_user("fgt_gone")).await.unwrap().unwrap().id;
    let stays = store.create_user(&new_user("fgt_stays")).await.unwrap().unwrap().id;
    let base = 9_500_000_000_i64;
    for (k, id) in [gone, stays].into_iter().enumerate() {
        let n = NewNotification {
            user_id: id,
            kind: r#"{"kind":"unmuted"}"#,
            text: "hello",
            from_id: None,
            created_at: 5,
            important: false,
            pinned_until: 0,
            action: r#"{"to":"none"}"#,
        };
        store.add_notification(&n, 100).await.unwrap();
        store.add_profile_change(id, "username", "fgt_old", "fgt_new", 5, None).await.unwrap();
        store.set_credits(id, true, 5).await.unwrap();
        let line = ChatRow {
            id: base + k as i64,
            line: "{}".into(),
            author_id: Some(id),
            at: base,
            ..Default::default()
        };
        store.keep_chat(&[line]).await.unwrap();
    }
    assert!(!store.profile_changes(gone, 10).await.unwrap().is_empty());
    store.delete_account(gone, 10).await.unwrap();
    for (id, left) in [(gone, 0), (stays, 1)] {
        assert_eq!(store.notifications_sent(id, 10).await.unwrap().len(), left, "inbox");
        assert_eq!(store.profile_changes(id, 10).await.unwrap().len(), left, "names");
        assert_eq!(store.in_credits(id).await.unwrap(), left == 1, "credits");
    }
    let (lines, _) = store.kept_chat(50).await.unwrap();
    let authors: Vec<_> = lines.iter().filter(|l| l.at == base).map(|l| l.author_id).collect();
    assert_eq!(authors, [Some(stays)]);
    // The daily clean-up leaves the living alone.
    store.purge_old(0, 10).await.unwrap();
    assert_eq!(store.notifications_sent(stays, 10).await.unwrap().len(), 1);
}

/// The lounge's chat kept (0.14.5): a line written again takes its new
/// state, the newest come back oldest first, the pinned one even when
/// older, one pinned at a time, and old lines go (but the pinned one).
async fn lounge_chat(store: &Store) {
    let author = store.create_user(&new_user("chatter")).await.unwrap().unwrap().id;
    let row = |id: i64, at: i64| ChatRow {
        id,
        line: format!("{{\"from\":\"chatter\",\"text\":\"line {id}\",\"at\":{at}}}"),
        author_id: Some(author),
        at,
        ..Default::default()
    };
    let base = 9_000_000_000_i64;
    let rows: Vec<ChatRow> = (1..=5).map(|k| row(base + k, 1_000 + k)).collect();
    store.keep_chat(&rows).await.unwrap();
    // Deleted, then pinned; an account that doesn't exist leaves no author.
    let mut deleted = rows[1].clone();
    deleted.deleted = Some("author".into());
    let mut pinned = rows[0].clone();
    pinned.pinned = true;
    let mut orphan = row(base + 6, 1_006);
    orphan.author_id = Some(-5);
    store.keep_chat(&[deleted, pinned, orphan]).await.unwrap();

    let (newest, pin) = store.kept_chat(3).await.unwrap();
    let ids: Vec<i64> = newest.iter().map(|r| r.id).collect();
    assert_eq!(ids, [base + 4, base + 5, base + 6]);
    assert_eq!(newest[2].author_id, None);
    assert_eq!(pin.as_ref().map(|p| p.id), Some(base + 1), "pinned, older than the newest");
    let (all, pin) = store.kept_chat(10).await.unwrap();
    assert!(pin.is_none(), "among the newest already");
    assert_eq!(all.iter().filter(|r| r.pinned).count(), 1);
    assert_eq!(all[1].deleted.as_deref(), Some("author"));
    assert_eq!(all[0].author_id, Some(author));

    // Another line pinned: the first no longer is.
    let mut other = all[3].clone();
    other.pinned = true;
    store.keep_chat(&[other]).await.unwrap();
    let (all, _) = store.kept_chat(10).await.unwrap();
    let pins: Vec<i64> = all.iter().filter(|r| r.pinned).map(|r| r.id).collect();
    assert_eq!(pins, [base + 4]);

    store.purge_chat(1_005).await.unwrap();
    let (all, _) = store.kept_chat(10).await.unwrap();
    let ids: Vec<i64> = all.iter().map(|r| r.id).collect();
    assert_eq!(ids, [base + 4, base + 5, base + 6]);
}

/// The staff's list of the most active players of a period (0.14.4): the
/// games each account finished in it (those rated, those won, the last),
/// the days it signed in, the hours it was online when they are still kept,
/// the platforms it signed in with, the most games first. In a week far
/// from everything else these tests keep (the days 60 000 to 60 006).
async fn most_active(store: &Store) {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    use snook_legend_server::store::{ActivePeriod, ActivePlayer, hour_of};
    const DAY: i64 = 60_000;
    // `hour` o'clock on the week's day `day` (0 to 6; before 0: earlier).
    let at = |day: i64, hour: i64| (DAY + day) * 86_400 + hour * 3_600;
    let now = at(6, 12);
    // The periods: whole days up to today, and the hours only when kept.
    let week = ActivePeriod::last_days(now, 7, 7);
    assert_eq!(week, ActivePeriod { since: at(0, 0), first_day: DAY, first_hour: Some(DAY * 24) });
    let month = ActivePeriod::last_days(now, 30, 7);
    assert_eq!(month, ActivePeriod { since: at(-23, 0), first_day: DAY - 23, first_hour: None });
    let today = ActivePeriod::last_days(now, 1, 7);
    assert_eq!((today.since, today.first_hour), (at(6, 0), Some(hour_of(at(6, 0)))));
    assert_eq!(store.active_players(week, 50).await.unwrap(), (vec![], 0), "nobody yet");

    let mut ids = Vec::new();
    for name in ["act_a", "act_b", "act_c", "act_d", "act_e", "act_f", "act_g"] {
        ids.push(store.create_user(&new_user(name)).await.unwrap().unwrap().id);
    }
    let [a, b, c, d, e, f, g] = ids[..] else { unreachable!() };
    store.set_role(b, Role::Moderator).await.unwrap();
    // The games: (seat 0, seat 1, the winner's seat, rated, when it ended).
    for (p0, p1, winner, rated, ended_at) in [
        (a, g, 0, true, at(-10, 20)),
        (a, b, 0, true, at(0, 10)),
        (a, b, 1, false, at(2, 21)),
        (e, c, 1, false, at(3, 9)),
        (b, a, 1, false, at(5, 22)),
        (a, c, 1, true, at(6, 9)),
    ] {
        let m = MatchRecord {
            players: [p0, p1],
            winner,
            reason: GameOverReason::PocketedEight,
            rated,
            rules: Rules::Brazilian,
            delta: [0, 0],
            ratings_after: [1200, 1200],
            shots: 20,
            tournament: None,
            eight_win: true,
            runout: false,
            shutout: false,
            break_win: false,
            ended_at,
            replay: None,
            stats: Default::default(),
            abandoned: None,
            room: None,
            counts: true,
        };
        store.record_match(&m).await.unwrap().expect("stored");
    }
    // The days they signed in (twice on one is one day).
    for (id, days) in [
        (a, &[-10, 0, 0, 2, 5, 6][..]),
        (b, &[0, 1, 2, 5]),
        (c, &[3, 6]),
        (d, &[0, 1, 2, 3, 4]),
        (e, &[3]),
        (g, &[-10]),
    ] {
        for day in days {
            store.mark_active(id, DAY + day).await.unwrap();
        }
    }
    // Who was online when the server looked (twice in an hour is one hour).
    for (hour, online) in [
        (at(-1, 23), &[a, d][..]),
        (at(0, 10), &[a, b]),
        (at(0, 10), &[a]),
        (at(0, 11), &[a]),
        (at(1, 14), &[d]),
        (at(1, 15), &[d]),
        (at(1, 16), &[d]),
        (at(1, 17), &[d]),
        (at(6, 9), &[a]),
    ] {
        store.sample_online(hour_of(hour), online, online.len() as u32, 0).await.unwrap();
    }
    // What their games run on, and when each signed in last.
    let game = |platform, channel| ClientInfo {
        platform,
        channel,
        version: "0.14.4".into(),
        arch: "x86_64".into(),
    };
    for (id, platform, channel, when) in [
        (a, Platform::Windows, Channel::Msi, at(0, 10)),
        (a, Platform::Android, Channel::GooglePlay, at(6, 9)),
        (b, Platform::Linux, Channel::Flatpak, at(-10, 8)),
        (d, Platform::Macos, Channel::Archive, at(2, 0)),
        (d, Platform::Windows, Channel::Archive, at(3, 0)),
        (d, Platform::Windows, Channel::Msi, at(4, 0)),
    ] {
        store.record_client(id, &game(platform, channel), when).await.unwrap();
    }
    // When each was last seen.
    for (id, when) in [(a, at(6, 9)), (b, at(5, 22)), (c, at(6, 10)), (d, at(4, 1))] {
        store.touch(id, when).await.unwrap();
    }
    store.delete_account(e, at(6, 0)).await.unwrap();

    // (name, games, rated, wins, days, hours, the last game, platforms)
    type Line = (String, i64, i64, i64, i64, i64, Option<i64>, Vec<String>);
    let lines = |list: Vec<ActivePlayer>| -> Vec<Line> {
        list.into_iter()
            .map(|p| {
                (
                    p.username,
                    p.games,
                    p.rated_games,
                    p.wins,
                    p.days_active,
                    p.hours_online,
                    p.last_game_at,
                    p.platforms,
                )
            })
            .collect()
    };
    let line = |name: &str, n: [i64; 5], last: Option<i64>, platforms: &[&str]| -> Line {
        let platforms = platforms.iter().map(|p| p.to_string()).collect();
        (name.into(), n[0], n[1], n[2], n[3], n[4], last, platforms)
    };
    // The week: the most games first, then the most days. `d` only signed
    // in; `e` is deleted (its game still counts for `c`); `f` did nothing
    // and `g` played before it.
    let (list, total) = store.active_players(week, 50).await.unwrap();
    assert_eq!(total, 4);
    let first = &list[0];
    assert_eq!(
        (first.user_id, first.country.as_str(), first.role, first.last_seen),
        (a, "BR", Role::Player, at(6, 9))
    );
    assert_eq!(list[1].role, Role::Moderator);
    assert_eq!(
        lines(list),
        vec![
            line("act_a", [4, 2, 2, 4, 3], Some(at(6, 9)), &["android", "windows"]),
            line("act_b", [3, 1, 1, 4, 1], Some(at(5, 22)), &[]),
            line("act_c", [2, 1, 2, 2, 0], Some(at(6, 9)), &[]),
            line("act_d", [0, 0, 0, 5, 4], None, &["macos", "windows"]),
        ]
    );
    // Only so many, of all of them.
    let (list, total) = store.active_players(week, 2).await.unwrap();
    assert_eq!(total, 4);
    assert_eq!(list.iter().map(|p| p.username.as_str()).collect::<Vec<_>>(), ["act_a", "act_b"]);
    // The month: the earlier game and days too, and nobody's hours (they
    // are not kept that long).
    let (list, total) = store.active_players(month, 50).await.unwrap();
    assert_eq!(total, 5);
    assert_eq!(
        lines(list),
        vec![
            line("act_a", [5, 3, 3, 5, 0], Some(at(6, 9)), &["android", "windows"]),
            line("act_b", [3, 1, 1, 4, 0], Some(at(5, 22)), &["linux"]),
            line("act_c", [2, 1, 2, 2, 0], Some(at(6, 9)), &[]),
            line("act_g", [1, 1, 0, 1, 0], Some(at(-10, 20)), &[]),
            line("act_d", [0, 0, 0, 5, 0], None, &["macos", "windows"]),
        ]
    );
    // Today: a game and a day each; `a` was seen online, so comes first
    // (though `c` was seen last).
    let (list, total) = store.active_players(today, 50).await.unwrap();
    assert_eq!(total, 2);
    assert_eq!(
        lines(list),
        vec![
            line("act_a", [1, 1, 0, 1, 1], Some(at(6, 9)), &["android"]),
            line("act_c", [1, 1, 1, 1, 0], Some(at(6, 9)), &[]),
        ]
    );
    // And a week in which nothing happened.
    let later = ActivePeriod::last_days(at(40, 0), 7, 7);
    assert_eq!(store.active_players(later, 50).await.unwrap(), (vec![], 0));
    let _ = f;
}

/// The address an account was made from, the accounts made from one
/// address (the staff portal, 0.14.3), and the players of each profile's
/// country: seen lately, and what their games run on.
async fn addresses_and_countries(store: &Store) {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    let now = snook_legend_server::now();
    let make = |name: &'static str, ip: &'static str, country: &'static str| NewUser {
        username: name,
        password_hash: "h",
        country,
        rating: 1200,
        role: Role::Player,
        ip,
        minor: None,
    };
    let x = store.create_user(&make("adr_x", "198.51.100.7", "IS")).await.unwrap().unwrap();
    let y = store.create_user(&make("adr_y", "198.51.100.7", "IS")).await.unwrap().unwrap();
    let z = store.create_user(&make("adr_z", "2001:db8:1:2::", "TV")).await.unwrap().unwrap();
    let gone = store.create_user(&make("adr_gone", "198.51.100.7", "IS")).await.unwrap().unwrap();
    store.delete_account(gone.id, now).await.unwrap();
    assert_eq!(store.register_ip(x.id).await.unwrap(), "198.51.100.7");
    assert_eq!(store.register_ip(z.id).await.unwrap(), "2001:db8:1:2::");
    assert_eq!(store.register_ip(999_999).await.unwrap(), "", "no such account");
    let names = |list: Vec<snook_legend_server::store::LinkedAccount>| -> Vec<String> {
        let mut v: Vec<String> = list.into_iter().map(|a| a.username).collect();
        v.sort();
        v
    };
    // The other accounts from the same address (not deleted ones).
    assert_eq!(names(store.linked_accounts(x.id).await.unwrap()), ["adr_y"]);
    assert!(store.linked_accounts(z.id).await.unwrap().is_empty());
    assert_eq!(names(store.accounts_from("198.51.100.7").await.unwrap()), ["adr_x", "adr_y"]);
    assert!(store.accounts_from("").await.unwrap().is_empty());
    assert!(store.accounts_from("203.0.113.1").await.unwrap().is_empty());

    // Seen 2 and 20 days ago, and now; x's game is the PC's.
    store.touch(x.id, now - 2 * 86_400).await.unwrap();
    store.touch(y.id, now - 20 * 86_400).await.unwrap();
    store.touch(z.id, now).await.unwrap();
    let pc =
        ClientInfo { platform: Platform::Windows, channel: Channel::Msi, ..Default::default() };
    store.record_client(x.id, &pc, now - 2 * 86_400).await.unwrap();
    let rows = store.countries(now).await.unwrap();
    let of = |c: &str| rows.iter().find(|r| r.country == c).cloned().unwrap();
    let is = of("IS");
    assert_eq!((is.players, is.new_players, is.active_7d, is.active_30d), (2, 2, 1, 2), "{is:?}");
    let tv = of("TV");
    assert_eq!((tv.players, tv.active_7d, tv.active_30d), (1, 1, 1));
    // Seen 40 days on: nobody of Iceland's in the last 30 days.
    let later = store.countries(now + 40 * 86_400).await.unwrap();
    let is_later = later.iter().find(|r| r.country == "IS").unwrap();
    assert_eq!((is_later.players, is_later.new_players, is_later.active_30d), (2, 0, 0));
    let mut platforms: Vec<(String, String, i64)> = store
        .country_platforms(now)
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.country == "IS" || r.country == "TV")
        .map(|r| (r.country, r.platform, r.players))
        .collect();
    platforms.sort();
    assert_eq!(
        platforms,
        vec![
            ("IS".into(), "".into(), 1),
            ("IS".into(), "windows".into(), 1),
            ("TV".into(), "".into(), 1)
        ]
    );
}

/// What each player's game last ran on (0.14.0, migration 0039): kept per
/// account, the latest sign-in winning, and counted by platform and
/// channel over a span.
async fn clients(store: &Store) {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    let a = store.create_user(&new_user("cli_a")).await.unwrap().unwrap();
    let b = store.create_user(&new_user("cli_b")).await.unwrap().unwrap();
    assert_eq!(store.last_client(a.id).await.unwrap(), None, "nothing said yet");
    let phone = ClientInfo {
        platform: Platform::Android,
        channel: Channel::GooglePlay,
        version: "0.14.0".into(),
        arch: "aarch64".into(),
    };
    let pc =
        ClientInfo { platform: Platform::Windows, channel: Channel::Msi, ..Default::default() };
    store.record_client(a.id, &pc, 1_000).await.unwrap();
    store.record_client(a.id, &phone, 5_000).await.unwrap();
    store.record_client(b.id, &pc, 2_000).await.unwrap();
    assert_eq!(store.last_client(a.id).await.unwrap(), Some((phone, 5_000)));
    let counts = |rows: Vec<snook_legend_server::store::PlatformRow>| {
        let mut v: Vec<(String, String, i64)> =
            rows.into_iter().map(|r| (r.platform, r.channel, r.players)).collect();
        v.sort();
        v
    };
    assert_eq!(
        counts(store.platforms(0).await.unwrap()),
        vec![("android".into(), "google_play".into(), 1), ("windows".into(), "msi".into(), 1)]
    );
    assert_eq!(
        counts(store.platforms(3_000).await.unwrap()),
        vec![("android".into(), "google_play".into(), 1)],
        "only those signed in since"
    );
    client_history(store, a.id, b.id).await;
}

/// Every game an account has signed in with (0.14.4, migration 0040), not
/// only the last: a line per platform and way of installing, with its
/// first and latest sign-in and how many; the staff's list of who plays
/// where, its filters, orders and totals. `a` signed in with the .msi at
/// 1 000 and a phone from Google Play at 5 000, `b` with the .msi at 2 000,
/// and nobody else with anything.
async fn client_history(store: &Store, a: i64, b: i64) {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    use snook_legend_server::store::{ClientRow, ClientSearch, ClientSort};
    let game = |platform, channel, version: &str| ClientInfo {
        platform,
        channel,
        version: version.into(),
        arch: "x86_64".into(),
    };
    let row = |platform: &str, channel: &str, first_seen, last_seen, sign_ins| ClientRow {
        platform: platform.into(),
        channel: channel.into(),
        version: String::new(),
        arch: String::new(),
        first_seen,
        last_seen,
        sign_ins,
    };
    let phone = |version: &str, first_seen, last_seen, sign_ins| ClientRow {
        version: version.into(),
        arch: "aarch64".into(),
        ..row("android", "google_play", first_seen, last_seen, sign_ins)
    };
    // Both of `a`'s games are kept, the latest first.
    assert_eq!(
        store.client_history(a).await.unwrap(),
        vec![phone("0.14.0", 5_000, 5_000, 1), row("windows", "msi", 1_000, 1_000, 1)]
    );
    assert!(store.client_history(999_999).await.unwrap().is_empty(), "no such account");
    // The phone again, updated: a sign-in more, its new version, the same
    // first time.
    let newer = ClientInfo {
        platform: Platform::Android,
        channel: Channel::GooglePlay,
        version: "0.14.4".into(),
        arch: "aarch64".into(),
    };
    store.record_client(a, &newer, 6_000).await.unwrap();
    assert_eq!(
        store.client_history(a).await.unwrap(),
        vec![phone("0.14.4", 5_000, 6_000, 2), row("windows", "msi", 1_000, 1_000, 1)]
    );
    // A game that doesn't say its platform (before 0.14.0) becomes the
    // account's last, as before, and is none of its games.
    store.record_client(b, &ClientInfo::default(), 7_000).await.unwrap();
    assert_eq!(store.last_client(b).await.unwrap(), Some((ClientInfo::default(), 7_000)));
    assert_eq!(
        store.client_history(b).await.unwrap(),
        vec![row("windows", "msi", 2_000, 2_000, 1)]
    );
    // An account that was never there has none (and nothing breaks).
    store.record_client(999_999, &newer, 7_000).await.unwrap();
    assert!(store.client_history(999_999).await.unwrap().is_empty());

    // `c`: Windows, from the Microsoft Store and the .msi (one platform, two
    // ways). `d`: the archive on Linux and on Windows (two platforms, one
    // way). `e` played on three platforms and deleted the account.
    let c = store.create_user(&new_user("cli_c")).await.unwrap().unwrap().id;
    let d = store.create_user(&new_user("Cli_D")).await.unwrap().unwrap().id;
    let e = store.create_user(&new_user("cli_e")).await.unwrap().unwrap().id;
    for (id, platform, channel, at) in [
        (c, Platform::Windows, Channel::MicrosoftStore, 3_000),
        (c, Platform::Windows, Channel::Msi, 3_500),
        (c, Platform::Windows, Channel::Msi, 3_600),
        (c, Platform::Windows, Channel::Msi, 3_700),
        (d, Platform::Linux, Channel::Archive, 4_000),
        (d, Platform::Windows, Channel::Archive, 8_000),
        (e, Platform::Macos, Channel::Archive, 9_000),
        (e, Platform::Linux, Channel::Flatpak, 9_100),
        (e, Platform::Android, Channel::Apk, 9_200),
    ] {
        store.record_client(id, &game(platform, channel, "0.14.4"), at).await.unwrap();
    }
    assert_eq!(store.client_history(e).await.unwrap().len(), 3);
    store.delete_account(e, 9_500).await.unwrap();
    assert!(store.client_history(e).await.unwrap().is_empty(), "gone with the account");

    // The list: who plays where, the latest sign-in first.
    let names = |search: ClientSearch| async move {
        let (list, total) = store.client_players(&search, 0, 50).await.unwrap();
        assert_eq!(total, list.len() as i64);
        list.into_iter().map(|p| p.username).collect::<Vec<_>>()
    };
    let search = ClientSearch::default;
    assert_eq!(names(search()).await, ["Cli_D", "cli_a", "cli_c", "cli_b"]);
    let (list, total) = store.client_players(&search(), 0, 50).await.unwrap();
    assert_eq!(total, 4);
    let first = &list[0];
    assert_eq!(
        (first.user_id, first.country.as_str(), first.first_seen, first.last_seen, first.sign_ins),
        (d, "BR", 4_000, 8_000, 2)
    );
    let games = |p: &snook_legend_server::store::ClientPlayer| -> Vec<(String, String, i64)> {
        p.clients.iter().map(|g| (g.platform.clone(), g.channel.clone(), g.sign_ins)).collect()
    };
    assert_eq!(
        games(first),
        vec![("windows".into(), "archive".into(), 1), ("linux".into(), "archive".into(), 1)]
    );
    let third = &list[2];
    assert_eq!((third.first_seen, third.last_seen, third.sign_ins), (3_000, 3_700, 4));
    assert_eq!(
        games(third),
        vec![("windows".into(), "msi".into(), 3), ("windows".into(), "microsoft_store".into(), 1)]
    );
    // Pages.
    let (page, total) = store.client_players(&search(), 1, 2).await.unwrap();
    assert_eq!(total, 4);
    assert_eq!(page.iter().map(|p| p.username.as_str()).collect::<Vec<_>>(), ["cli_a", "cli_c"]);
    assert_eq!(store.client_players(&search(), 4, 2).await.unwrap(), (vec![], 4));
    // By platform, by way of installing, and by both (that very game: `a`
    // has a phone and has the .msi, and no phone with an .msi).
    let on = |platform, channel| ClientSearch { platform, channel, ..search() };
    assert_eq!(names(on(Some(Platform::Android), None)).await, ["cli_a"]);
    assert_eq!(
        names(on(Some(Platform::Windows), None)).await,
        ["Cli_D", "cli_a", "cli_c", "cli_b"]
    );
    assert_eq!(names(on(None, Some(Channel::Msi))).await, ["cli_a", "cli_c", "cli_b"]);
    assert_eq!(names(on(Some(Platform::Linux), Some(Channel::Archive))).await, ["Cli_D"]);
    assert!(names(on(Some(Platform::Android), Some(Channel::Msi))).await.is_empty());
    assert!(names(on(Some(Platform::Macos), None)).await.is_empty(), "a deleted account's");
    // In more than one place.
    let multi =
        |multi_platform, multi_channel| ClientSearch { multi_platform, multi_channel, ..search() };
    assert_eq!(names(multi(true, false)).await, ["Cli_D", "cli_a"]);
    assert_eq!(names(multi(false, true)).await, ["cli_a", "cli_c"]);
    assert_eq!(names(multi(true, true)).await, ["cli_a"]);
    assert_eq!(
        names(ClientSearch { platform: Some(Platform::Linux), ..multi(true, false) }).await,
        ["Cli_D"]
    );
    // By name (any case, part of it; `_` and `%` are letters like others).
    let named = |q: &str| ClientSearch { q: q.into(), ..search() };
    assert_eq!(names(named("CLI_d")).await, ["Cli_D"]);
    assert_eq!(names(named(" li_")).await, ["Cli_D", "cli_a", "cli_c", "cli_b"]);
    assert!(names(named("cli%")).await.is_empty());
    assert!(names(named("cli_e")).await.is_empty(), "deleted");
    // The orders.
    let sorted = |sort| ClientSearch { sort, ..search() };
    assert_eq!(names(sorted(ClientSort::Name)).await, ["cli_a", "cli_b", "cli_c", "Cli_D"]);
    assert_eq!(names(sorted(ClientSort::Platforms)).await, ["cli_a", "Cli_D", "cli_c", "cli_b"]);
    assert_eq!(names(sorted(ClientSort::SignIns)).await, ["cli_c", "cli_a", "Cli_D", "cli_b"]);

    // The totals, whatever is searched for: four accounts with a known
    // game, two of them on two platforms, two that installed it two ways.
    let totals = store.client_totals().await.unwrap();
    assert_eq!((totals.accounts, totals.multi_platform, totals.multi_channel), (4, 2, 2));
    assert_eq!(
        totals.combinations,
        vec![
            (vec!["android".to_string(), "windows".to_string()], 1),
            (vec!["linux".to_string(), "windows".to_string()], 1),
        ]
    );
}

/// Confirmed recovery e-mails, one-time links, two-step verification with
/// its recovery codes, and devices kept signed in (0.12.3, migration 0037).
async fn account_security(store: &Store) {
    use snook_legend_server::store::{Device, TokenPurpose};
    let t = 1_800_000_000;
    let a = store.create_user(&new_user("sec_ana")).await.unwrap().unwrap();
    let b = store.create_user(&new_user("sec_bia")).await.unwrap().unwrap();
    let c = store.create_user(&new_user("sec_cid")).await.unwrap().unwrap();

    // An address counts as confirmed while it is the account's.
    assert_eq!(store.confirmed_email(a.id).await.unwrap(), None);
    store.set_recovery_email(a.id, Some("ana@example.com")).await.unwrap();
    store.set_recovery_email(b.id, Some("ana@example.com")).await.unwrap();
    store.set_recovery_email(c.id, Some("cid@example.com")).await.unwrap();
    assert!(store.users_by_confirmed_email("ana@example.com", 5).await.unwrap().is_empty());
    store.confirm_email(a.id, "Ana@Example.com").await.unwrap();
    store.confirm_email(b.id, "ana@example.com").await.unwrap();
    assert_eq!(store.confirmed_email(a.id).await.unwrap().as_deref(), Some("ana@example.com"));
    let mut names: Vec<String> = store
        .users_by_confirmed_email("ANA@example.com", 5)
        .await
        .unwrap()
        .into_iter()
        .map(|u| u.username)
        .collect();
    names.sort();
    assert_eq!(names, ["sec_ana", "sec_bia"]);
    assert_eq!(store.users_by_confirmed_email("ana@example.com", 1).await.unwrap().len(), 1);
    // Changed to another address: no longer found by the confirmed one.
    store.set_recovery_email(b.id, Some("bia@example.com")).await.unwrap();
    let found = store.users_by_confirmed_email("ana@example.com", 5).await.unwrap();
    assert_eq!(found.iter().map(|u| u.id).collect::<Vec<_>>(), [a.id]);

    // One-time links: the latest of each kind works, once, until it expires.
    store
        .replace_account_token(
            "tok1",
            a.id,
            TokenPurpose::PasswordReset,
            "ana@example.com",
            t,
            t + 60,
        )
        .await
        .unwrap();
    store
        .replace_account_token(
            "tok2",
            a.id,
            TokenPurpose::PasswordReset,
            "ana@example.com",
            t,
            t + 60,
        )
        .await
        .unwrap();
    store
        .replace_account_token(
            "tok3",
            a.id,
            TokenPurpose::ConfirmEmail,
            "Ana@example.com",
            t,
            t + 60,
        )
        .await
        .unwrap();
    assert_eq!(
        store.take_account_token("tok1", TokenPurpose::PasswordReset, t).await.unwrap(),
        None
    );
    assert_eq!(
        store.take_account_token("tok3", TokenPurpose::PasswordReset, t).await.unwrap(),
        None
    );
    assert_eq!(
        store.take_account_token("tok2", TokenPurpose::PasswordReset, t).await.unwrap(),
        Some((a.id, "ana@example.com".to_string()))
    );
    assert_eq!(
        store.take_account_token("tok2", TokenPurpose::PasswordReset, t).await.unwrap(),
        None
    );
    assert_eq!(
        store.take_account_token("tok3", TokenPurpose::ConfirmEmail, t + 61).await.unwrap(),
        None,
        "expired"
    );
    store
        .replace_account_token(
            "tok4",
            c.id,
            TokenPurpose::ConfirmEmail,
            "cid@example.com",
            t,
            t + 60,
        )
        .await
        .unwrap();
    assert!(store.purge_sessions(t + 61).await.unwrap() >= 1, "the expired link");
    assert_eq!(
        store.take_account_token("tok4", TokenPurpose::ConfirmEmail, t).await.unwrap(),
        None
    );

    // Two-step verification: each step once, recovery codes once each.
    assert_eq!(store.totp(a.id).await.unwrap(), None);
    let hashes = vec!["h1".to_string(), "h2".to_string()];
    store.enable_totp(a.id, "SECRET", 100, t, &hashes).await.unwrap();
    let totp = store.totp(a.id).await.unwrap().unwrap();
    assert_eq!((totp.secret.as_str(), totp.enabled_at, totp.last_step), ("SECRET", t, 100));
    assert!(!store.use_totp_step(a.id, 100).await.unwrap());
    assert!(!store.use_totp_step(a.id, 99).await.unwrap());
    assert!(store.use_totp_step(a.id, 101).await.unwrap());
    assert!(!store.use_totp_step(b.id, 5).await.unwrap(), "not turned on");
    assert_eq!(store.recovery_codes_left(a.id).await.unwrap(), 2);
    assert!(store.use_recovery_code(a.id, "h1").await.unwrap());
    assert!(!store.use_recovery_code(a.id, "h1").await.unwrap());
    assert!(!store.use_recovery_code(b.id, "h2").await.unwrap());
    assert_eq!(store.recovery_codes_left(a.id).await.unwrap(), 1);
    store.set_recovery_codes(a.id, &["n1".into(), "n2".into(), "n3".into()]).await.unwrap();
    assert!(!store.use_recovery_code(a.id, "h2").await.unwrap());
    assert_eq!(store.recovery_codes_left(a.id).await.unwrap(), 3);
    // Its confirmed e-mail stays when it is turned off.
    store.disable_totp(a.id).await.unwrap();
    assert_eq!(store.totp(a.id).await.unwrap(), None);
    assert_eq!(store.recovery_codes_left(a.id).await.unwrap(), 0);
    assert_eq!(store.confirmed_email(a.id).await.unwrap().as_deref(), Some("ana@example.com"));
    // The confirmed e-mail stays when it is turned on again, too.
    store.enable_totp(a.id, "SECRET2", 7, t, &[]).await.unwrap();
    assert_eq!(store.confirmed_email(a.id).await.unwrap().as_deref(), Some("ana@example.com"));

    // Devices kept signed in.
    let device = |hash: &str, user: i64, used: i64| Device {
        token_hash: hash.into(),
        user_id: user,
        label: "Chrome · Android".into(),
        created_at: t,
        last_used_at: used,
        expires_at: used + 1000,
    };
    store.create_device(&device("dev1", a.id, t)).await.unwrap();
    store.create_device(&device("dev2", a.id, t + 5)).await.unwrap();
    store.create_device(&device("dev3", b.id, t)).await.unwrap();
    let (u, d) = store.device_user("dev1", t).await.unwrap().unwrap();
    assert_eq!((u.id, d.label.as_str()), (a.id, "Chrome · Android"));
    assert!(store.device_user("dev1", t + 1000).await.unwrap().is_none(), "expired");
    store.touch_device("dev1", t + 10, t + 5000).await.unwrap();
    assert!(store.device_user("dev1", t + 1000).await.unwrap().is_some(), "moved on");
    let mine: Vec<String> =
        store.devices(a.id, t).await.unwrap().into_iter().map(|d| d.token_hash).collect();
    assert_eq!(mine, ["dev1", "dev2"], "the latest used first");
    assert!(!store.delete_device(a.id, "dev3").await.unwrap(), "someone else's");
    assert!(store.delete_device(a.id, "dev2").await.unwrap());
    // Signing out of the portal everywhere keeps the game's sessions.
    store.create_session("sec_game", a.id, SessionKind::Game, t, t + 100).await.unwrap();
    store.create_session("sec_admin", a.id, SessionKind::Admin, t, t + 100).await.unwrap();
    store.delete_staff_sessions(a.id).await.unwrap();
    assert!(store.devices(a.id, t).await.unwrap().is_empty());
    assert!(store.session_user("sec_admin", SessionKind::Admin, t).await.unwrap().is_none());
    assert!(store.session_user("sec_game", SessionKind::Game, t).await.unwrap().is_some());
    // A new password signs out everywhere, devices too.
    store.create_device(&device("dev4", a.id, t)).await.unwrap();
    store.delete_user_sessions(a.id).await.unwrap();
    assert!(store.device_user("dev4", t).await.unwrap().is_none());
    assert!(store.session_user("sec_game", SessionKind::Game, t).await.unwrap().is_none());
    assert!(store.device_user("dev3", t).await.unwrap().is_some(), "someone else's stays");

    // A deleted account takes all of it with it.
    store.create_device(&device("dev5", b.id, t)).await.unwrap();
    store.enable_totp(b.id, "S", 1, t, &["x".into()]).await.unwrap();
    store
        .replace_account_token(
            "tok5",
            b.id,
            TokenPurpose::PasswordReset,
            "bia@example.com",
            t,
            t + 60,
        )
        .await
        .unwrap();
    store.delete_account(b.id, t).await.unwrap();
    assert_eq!(store.confirmed_email(b.id).await.unwrap(), None);
    assert_eq!(store.totp(b.id).await.unwrap(), None);
    assert_eq!(store.recovery_codes_left(b.id).await.unwrap(), 0);
    assert!(store.device_user("dev5", t).await.unwrap().is_none());
    assert!(store.device_user("dev3", t).await.unwrap().is_none());
    assert_eq!(
        store.take_account_token("tok5", TokenPurpose::PasswordReset, t).await.unwrap(),
        None
    );
}

/// Settings kept with the account, direct messages (a conversation keeps
/// its newest; each says when it was delivered and read), the chat kept to
/// the quick phrases, weeks of pots and a league's sums (0.12, migrations
/// 0030 and 0038).
async fn match_social(store: &Store) {
    use snook_legend_proto::analysis::{ShotAnalysis, Tally};
    use snook_legend_server::store::{DM_KEPT, DmQuote};
    let make = |name: &'static str| async move { store.create_user(&new_user(name)).await };
    let a = make("ms_a").await.unwrap().unwrap().id;
    let b = make("ms_b").await.unwrap().unwrap().id;
    let c = make("ms_c").await.unwrap().unwrap().id;
    // Settings: the last saved.
    assert_eq!(store.account_settings(a).await.unwrap(), None);
    store.save_account_settings(a, "{}", 1).await.unwrap();
    store.save_account_settings(a, r#"{"a":1}"#, 2).await.unwrap();
    assert_eq!(store.account_settings(a).await.unwrap(), Some((r#"{"a":1}"#.into(), 2)));
    // Conversations.
    for k in 0..(DM_KEPT + 3) {
        store.dm_send(a, b, &format!("m{k}"), 100 + k as i64, None).await.unwrap();
    }
    let from_c = store.dm_send(c, a, "from c", 5000, None).await.unwrap();
    assert_eq!((from_c.from, from_c.to, from_c.read_at, from_c.delivered_at), (c, a, None, None));
    let ab = store.dm_history(b, a, None, 10).await.unwrap();
    assert_eq!(ab.len(), 10);
    assert_eq!(ab[0].text, format!("m{}", DM_KEPT + 2), "newest first");
    let older = store.dm_history(a, b, Some(ab[9].id), 1000).await.unwrap();
    assert_eq!(older.len() + 10, DM_KEPT, "only the newest are kept");
    assert!(older.iter().all(|m| m.id < ab[9].id));
    let threads = store.dm_threads(a).await.unwrap();
    assert_eq!(threads.iter().map(|t| (t.other, t.unread)).collect::<Vec<_>>(), [(c, 1), (b, 0)]);
    assert_eq!(threads[0].last.text, "from c");
    // Delivered: one as it was sent (its receiver was online), once; and
    // everything that waited for b as b signs in, up to the newest.
    assert!(store.dm_delivered(from_c.id, 5001).await.unwrap());
    assert!(!store.dm_delivered(from_c.id, 5002).await.unwrap(), "once");
    assert_eq!(store.dm_history(a, c, None, 1).await.unwrap()[0].delivered_at, Some(5001));
    assert_eq!(store.dm_delivered_to(b, 5500).await.unwrap(), [(a, ab[0].id)]);
    assert!(store.dm_delivered_to(b, 5600).await.unwrap().is_empty(), "nothing waits now");
    let ab_all = store.dm_history(a, b, None, 1000).await.unwrap();
    assert!(ab_all.iter().all(|m| m.delivered_at == Some(5500) && m.read_at.is_none()));
    assert!(store.dm_delivered_to(c, 5500).await.unwrap().is_empty(), "nothing for c");
    // Read: up to the newest, once (it stays delivered when it was).
    assert_eq!(store.dm_read(a, c, 6000).await.unwrap(), Some(from_c.id));
    assert_eq!(store.dm_read(a, c, 6001).await.unwrap(), None);
    let read = &store.dm_history(a, c, None, 1).await.unwrap()[0];
    assert_eq!((read.read_at, read.delivered_at), (Some(6000), Some(5001)));
    assert_eq!(store.dm_threads(a).await.unwrap()[0].unread, 0);
    assert_eq!(store.dm_threads(b).await.unwrap()[0].unread, DM_KEPT as u32);
    // Messages not answered yet, and the conversations started lately.
    let d = make("ms_d").await.unwrap().unwrap().id;
    assert_eq!(store.dm_waiting(a, b).await.unwrap(), DM_KEPT as u32, "b never answered");
    assert_eq!(store.dm_waiting(b, a).await.unwrap(), 0);
    let at_last = store.dm_send(b, a, "at last", 7000, None).await.unwrap();
    assert_eq!(store.dm_waiting(a, b).await.unwrap(), 0);
    store.dm_send(a, b, "!", 7001, None).await.unwrap();
    assert_eq!(store.dm_waiting(a, b).await.unwrap(), 1);
    assert_eq!(store.dm_waiting(c, a).await.unwrap(), 1);
    // a started the one with b (long ago), c the one with a; a writes to d.
    assert_eq!(store.dm_started(a, 0).await.unwrap(), 1);
    assert_eq!(store.dm_started(a, 7000).await.unwrap(), 0);
    assert_eq!(store.dm_started(c, 0).await.unwrap(), 1);
    store.dm_send(a, d, "hello", 8000, None).await.unwrap();
    let hi = store.dm_send(d, a, "hi", 8001, None).await.unwrap();
    assert_eq!(store.dm_started(a, 7500).await.unwrap(), 1);
    assert_eq!(store.dm_started(d, 0).await.unwrap(), 0);
    // a signs in: what b and d wrote waits no more (each is told so).
    let mut waited = store.dm_delivered_to(a, 8500).await.unwrap();
    waited.sort();
    assert_eq!(waited, [(b, at_last.id), (d, hi.id)]);
    // Read before it was delivered (a game reading at once): delivered too.
    let e = make("ms_e").await.unwrap().unwrap().id;
    store.dm_send(e, c, "one", 8600, None).await.unwrap();
    let two = store.dm_send(e, c, "two", 8601, None).await.unwrap();
    assert_eq!(store.dm_read(c, e, 8700).await.unwrap(), Some(two.id));
    let rows = store.dm_history(c, e, None, 10).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|m| (m.read_at, m.delivered_at) == (Some(8700), Some(8700))));
    assert!(store.dm_delivered_to(c, 8800).await.unwrap().is_empty());
    // An answer keeps what it quotes; a message of others isn't found.
    let quote = DmQuote { id: two.id, from: e, text: "two".into() };
    store.dm_send(c, e, "three", 8900, Some(&quote)).await.unwrap();
    assert_eq!(store.dm_history(c, e, None, 1).await.unwrap()[0].reply, Some(quote));
    assert_eq!(store.dm_between(c, e, two.id).await.unwrap().map(|m| m.id), Some(two.id));
    assert_eq!(store.dm_between(a, e, two.id).await.unwrap(), None);
    // The quick phrases only.
    store.set_phrases_only(c, true).await.unwrap();
    assert!(store.user_by_id(c).await.unwrap().unwrap().chat_phrases_only);
    // Weeks of pots, newest first.
    store.add_shot_week(a, 2900, 5, 3).await.unwrap();
    store.add_shot_week(a, 2901, 4, 4).await.unwrap();
    store.add_shot_week(a, 2900, 5, 1).await.unwrap();
    let weeks = store.shot_weeks(a, 12).await.unwrap();
    let weeks: Vec<(i64, u32, u32, u32)> =
        weeks.iter().map(|w| (w.week, w.games, w.attempts, w.made)).collect();
    assert_eq!(weeks, [(2901, 1, 4, 4), (2900, 2, 10, 4)]);
    // A league: its players with rated games, summed. The league is the
    // one of the highest rating a player had, and no higher than Amateur II
    // in the provisional games.
    use snook_legend_proto::Tier;
    let mut x = ShotAnalysis { games: 2, ..Default::default() };
    x.pockets[1] = Tally { attempts: 4, made: 2 };
    for id in [a, b, c] {
        store.add_shot_analysis(id, &x).await.unwrap();
    }
    let (_, players) = store.league_analysis(Rules::Brazilian, Tier::Rookie).await.unwrap();
    assert_eq!(players, 0, "nobody has rated games yet");
    let counts = |rules| async move { store.league_counts(rules, 7000).await.unwrap() };
    let (before, official) = (counts(Rules::Brazilian).await, counts(Rules::Official).await);
    assert_eq!(before.len(), Tier::ALL.len());
    let game = |delta: [i32; 2], after: [i32; 2], at: i64| MatchRecord {
        players: [a, b],
        winner: 0,
        reason: GameOverReason::Resignation,
        rated: true,
        rules: Rules::Brazilian,
        delta,
        ratings_after: after,
        shots: 30,
        tournament: None,
        eight_win: false,
        runout: false,
        shutout: false,
        break_win: false,
        ended_at: at,
        replay: None,
        stats: Default::default(),
        abandoned: None,
        room: None,
        counts: true,
    };
    store.record_match(&game([10, -10], [1210, 1190], 7000)).await.unwrap();
    let (sums, players) = store.league_analysis(Rules::Brazilian, Tier::Rookie).await.unwrap();
    assert_eq!(players, 2);
    assert_eq!((sums.games, sums.pockets[1]), (4, Tally { attempts: 8, made: 4 }));
    let (_, players) = store.league_analysis(Rules::Brazilian, Tier::Amateur1).await.unwrap();
    assert_eq!(players, 0, "the league is the rating's");
    let (_, players) = store.league_analysis(Rules::Official, Tier::Rookie).await.unwrap();
    assert_eq!(players, 0, "the other rules' ratings");
    // How many each league has grew by those two, under these rules only.
    let grown = |now: &[u32], then: &[u32]| -> Vec<(usize, i64)> {
        (0..now.len())
            .map(|i| (i, now[i] as i64 - then[i] as i64))
            .filter(|(_, d)| *d != 0)
            .collect()
    };
    assert_eq!(grown(&counts(Rules::Brazilian).await, &before), [(0, 2)]);
    assert_eq!(counts(Rules::Official).await, official);
    // A rating far up in the second game: a provisional league stops at
    // Amateur II, whatever the peak.
    store.record_match(&game([320, -20], [1530, 1170], 7001)).await.unwrap();
    let league =
        |tier| async move { store.league_analysis(Rules::Brazilian, tier).await.unwrap().1 };
    assert_eq!(
        (league(Tier::Rookie).await, league(Tier::Amateur2).await, league(Tier::Skilled1).await),
        (1, 1, 0)
    );
    let cap = Tier::PROVISIONAL_CAP.index();
    assert_eq!(grown(&counts(Rules::Brazilian).await, &before), [(0, 1), (cap, 1)]);
    // The rating falls back over the games that follow: the league stays
    // the peak's, and from the tenth game it counts whole.
    for n in 0..7 {
        let rating = 1500 - 30 * n;
        store.record_match(&game([-30, 0], [rating, 1170], 7002 + n as i64)).await.unwrap();
    }
    assert_eq!((league(Tier::Amateur2).await, league(Tier::Skilled1).await), (1, 0), "9 games");
    store.record_match(&game([-30, 0], [1290, 1170], 7010)).await.unwrap();
    let user = store.user_by_id(a).await.unwrap().unwrap();
    let record = user.records.get(Rules::Brazilian);
    assert_eq!((record.rating, record.peak_rating, record.games), (1290, 1530, 10));
    assert_eq!(record.tier(), Tier::Skilled1);
    assert_eq!((league(Tier::Amateur2).await, league(Tier::Skilled1).await), (0, 1));
    assert_eq!((league(Tier::Amateur1).await, league(Tier::Rookie).await), (0, 1));
    let skilled = Tier::Skilled1.index();
    assert_eq!(grown(&counts(Rules::Brazilian).await, &before), [(0, 1), (skilled, 1)]);
    // The ranking carries the peak, for the league beside each name.
    let board = store.leaderboard(Rules::Brazilian, 500, 7100).await.unwrap();
    let row = board.iter().find(|e| e.username == "ms_a").unwrap();
    assert_eq!((row.rating, row.peak, row.games), (1290, 1530, 10));
    // A deleted account takes its settings and messages with it.
    store.delete_account(a, 8000).await.unwrap();
    assert_eq!(store.account_settings(a).await.unwrap(), None);
    assert!(store.dm_threads(b).await.unwrap().is_empty());
    assert!(store.dm_history(c, a, None, 10).await.unwrap().is_empty());
}

/// VIP time added and taken back in one step, banned players off the
/// boards, the audit log following a renamed or deleted account, and two
/// friend requests crossing.
async fn audit_fixes(store: &Store) {
    let t = snook_legend_server::now();
    let make = |name: &'static str| async move { store.create_user(&new_user(name)).await };
    let v = make("af_vip").await.unwrap().unwrap();
    // VIP: two months at once add up; what is taken back never ends it
    // before the floor, nor lengthens it.
    let (add1, add2) = tokio::join!(store.add_vip(v.id, t, 100), store.add_vip(v.id, t, 100));
    add1.unwrap();
    add2.unwrap();
    assert_eq!(store.wallet(v.id).await.unwrap().vip_until, t + 200);
    store.take_vip(v.id, 150, t + 10).await.unwrap();
    assert_eq!(store.wallet(v.id).await.unwrap().vip_until, t + 50);
    store.take_vip(v.id, 1000, t + 80).await.unwrap();
    assert_eq!(store.wallet(v.id).await.unwrap().vip_until, t + 50);

    // A banned player is off the boards while the ban lasts.
    let good = make("af_good").await.unwrap().unwrap();
    let bad = make("af_bad").await.unwrap().unwrap();
    let day = day_of(t);
    for (u, score) in [(good.id, 3), (bad.id, 9)] {
        store.drill_record(u, "af_drill", score, t).await.unwrap();
        store.set_challenge_rating(u, 1000 + score, 1, t).await.unwrap();
        assert!(store.daily_start(u, day, t, 5).await.unwrap());
        store.daily_finish(u, day, t, Some(score), false, 600).await.unwrap();
    }
    store.set_ban(bad.id, Some(t + 3600), Some("cheating")).await.unwrap();
    let drill = store.drill_board("af_drill", 10).await.unwrap();
    assert_eq!(drill.iter().map(|r| r.username.as_str()).collect::<Vec<_>>(), ["af_good"]);
    let (challenge, rank) = store.challenge_board(good.id, 100).await.unwrap();
    assert!(challenge.iter().all(|r| r.username != "af_bad"));
    assert!(challenge.iter().any(|r| r.username == "af_good"));
    let above = challenge.iter().position(|r| r.username == "af_good").unwrap() as u32 + 1;
    assert_eq!(rank, Some(above));
    let (daily, players) = store.daily_board(day, 10).await.unwrap();
    assert!(daily.iter().all(|r| r.username != "af_bad"));
    let place = daily.iter().position(|r| r.username == "af_good").unwrap() as u32 + 1;
    assert_eq!(store.daily_rank(good.id, day).await.unwrap(), Some(place));
    assert_eq!(players, daily.len() as u32);
    let won = store.daily_wins(good.id, day + 1).await.unwrap().iter().any(|(d, _)| *d == day);
    assert_eq!(won, place == 1);
    assert_eq!(store.rank_of(good.id, Rules::Brazilian).await.unwrap(), None, "no games");

    // The audit log's entries about a player follow their account.
    let staff = make("af_staff").await.unwrap().unwrap();
    let old = make("af_old").await.unwrap().unwrap();
    store.audit(staff.id, "ban", "af_old", "first", t).await.unwrap();
    store.audit(staff.id, "event", "af_old", "an event named so", t).await.unwrap();
    let about = |name: &str| {
        let search = AuditSearch { target: Some(name.into()), ..Default::default() };
        async move {
            let mut a: Vec<String> = store
                .audit_search(&search, 50)
                .await
                .unwrap()
                .into_iter()
                .map(|e| e.action)
                .collect();
            a.sort();
            a
        }
    };
    assert_eq!(store.change_username(old.id, "af_new", 3).await.unwrap(), Rename::Done);
    assert_eq!(about("af_new").await, ["ban"]);
    assert_eq!(about("af_old").await, ["event"]);
    assert_eq!(store.staff_rename(old.id, "af_newer").await.unwrap(), Rename::Done);
    assert_eq!(about("af_newer").await, ["ban"]);
    // Whoever takes the name next doesn't inherit the history.
    store.delete_account(old.id, t).await.unwrap();
    assert!(about("af_newer").await.is_empty());
    let gone = snook_legend_server::store::deleted_name(old.id);
    assert_eq!(about(&gone).await, ["ban"]);

    // A live game's result is stored once (the write tried again after an
    // answer lost on the way), its saved copy deleted with it; a game that
    // doesn't count gives no win nor streak (the rating still moves).
    let p = make("af_p").await.unwrap().unwrap();
    let q = make("af_q").await.unwrap().unwrap();
    // (A game of 0.11.2 to 0.11.x: no calls, the 8 in any pocket.)
    let replay = Replay {
        seed: 7,
        breaker: 0,
        rules: Rules::Official,
        strokes: vec![],
        calls: false,
        eight_call: false,
    };
    let live = LiveMatch {
        id: 9_000_001,
        players: [p.id, q.id],
        partners: None,
        rated: true,
        replay,
        updated_at: t,
    };
    store.save_live(&live).await.unwrap();
    let saved = store.live_match_of(p.id).await.unwrap().expect("saved").replay;
    assert!(!saved.calls && !saved.eight_call);
    let game = MatchRecord {
        players: [p.id, q.id],
        winner: 0,
        reason: GameOverReason::Resignation,
        rated: true,
        rules: Rules::Brazilian,
        delta: [8, -8],
        ratings_after: [1208, 1192],
        shots: 1,
        tournament: None,
        eight_win: false,
        runout: false,
        shutout: false,
        break_win: false,
        ended_at: t,
        replay: None,
        stats: Default::default(),
        abandoned: None,
        room: Some(live.id),
        counts: false,
    };
    assert!(store.record_match(&game).await.unwrap().is_some());
    assert!(store.record_match(&game).await.unwrap().is_none(), "stored once");
    assert!(store.live_match_of(p.id).await.unwrap().is_none(), "its saved copy is gone");
    let p = store.user_by_id(p.id).await.unwrap().unwrap();
    let r = p.records.get(Rules::Brazilian);
    assert_eq!((r.rating, r.games, r.wins, p.streak), (1208, 1, 0, 0));

    // Two requests sent to each other at once make friends.
    let x = make("af_x").await.unwrap().unwrap();
    let y = make("af_y").await.unwrap().unwrap();
    let (r1, r2) =
        tokio::join!(store.friend_request(x.id, y.id, t), store.friend_request(y.id, x.id, t));
    let mut outcomes = [r1.unwrap(), r2.unwrap()];
    outcomes.sort_by_key(|o| format!("{o:?}"));
    assert_eq!(outcomes, [FriendOutcome::Accepted, FriendOutcome::Sent]);
    let friends = store.friends(x.id).await.unwrap();
    assert!(friends.iter().all(|(u, s)| u.id != y.id || *s == FriendState::Friends), "{friends:?}");
}

/// What the staff portal asks of the store: the list of players filtered
/// and sorted, notes and warnings, the audit log searched, renames by the
/// staff, the economy, the latest payments and the players' countries.
async fn staff_tools(store: &Store) {
    let t = snook_legend_server::now();
    let make = |name: &'static str, rating: i32, country: &'static str| NewUser {
        username: name,
        password_hash: "h",
        country,
        rating,
        role: Role::Player,
        ip: "1.2.3.4",
        minor: None,
    };
    let a = store.create_user(&make("st_ana", 1500, "BR")).await.unwrap().unwrap();
    let b = store.create_user(&make("st_bia", 1700, "BR")).await.unwrap().unwrap();
    let c = store.create_user(&make("st_caio", 1300, "PT")).await.unwrap().unwrap();
    let d = store.create_user(&make("st_dora", 1400, "")).await.unwrap().unwrap();
    store.set_role(a.id, Role::Moderator).await.unwrap();
    store.set_ban(b.id, Some(t + 3600), Some("spam")).await.unwrap();
    store.set_mute(c.id, Some(t + 60)).await.unwrap();
    store.delete_account(d.id, t).await.unwrap();
    let search = |filter, sort| UserSearch { q: "st_".into(), filter, sort, now: t };
    let names = |list: Vec<snook_legend_server::store::User>| {
        list.into_iter().map(|u| u.username).collect::<Vec<_>>()
    };
    // Every live account, newest first; deleted ones apart.
    let (all, total) =
        store.search_users(&search(UserFilter::All, UserSort::Newest), 0, 10).await.unwrap();
    assert_eq!(
        (names(all), total),
        (vec!["st_caio".to_string(), "st_bia".into(), "st_ana".into()], 3)
    );
    let (by_rating, _) = store
        .search_users(&search(UserFilter::All, UserSort::Rating(Rules::Brazilian)), 0, 10)
        .await
        .unwrap();
    assert_eq!(names(by_rating), ["st_bia", "st_ana", "st_caio"]);
    // A rated game under the official rules moves only those ratings: Caio
    // first there, Bia last.
    let official = MatchRecord {
        players: [b.id, c.id],
        winner: 1,
        reason: GameOverReason::PocketedEight,
        rated: true,
        rules: Rules::Official,
        delta: [-500, 500],
        ratings_after: [1200, 1800],
        shots: 20,
        tournament: None,
        eight_win: true,
        runout: false,
        shutout: false,
        break_win: false,
        ended_at: t,
        replay: None,
        stats: Default::default(),
        abandoned: None,
        room: None,
        counts: true,
    };
    store.record_match(&official).await.unwrap();
    let by = |rules| search(UserFilter::All, UserSort::Rating(rules));
    let (official, _) = store.search_users(&by(Rules::Official), 0, 10).await.unwrap();
    assert_eq!(names(official), ["st_caio", "st_ana", "st_bia"]);
    let (brazilian, _) = store.search_users(&by(Rules::Brazilian), 0, 10).await.unwrap();
    assert_eq!(names(brazilian), ["st_bia", "st_ana", "st_caio"]);
    let (by_name, _) =
        store.search_users(&search(UserFilter::All, UserSort::Name), 1, 1).await.unwrap();
    assert_eq!(names(by_name), ["st_bia"], "the second by name");
    for (filter, who) in [
        (UserFilter::Staff, "st_ana"),
        (UserFilter::Banned, "st_bia"),
        (UserFilter::Muted, "st_caio"),
    ] {
        let (list, total) =
            store.search_users(&search(filter, UserSort::Name), 0, 10).await.unwrap();
        assert_eq!((names(list), total), (vec![who.to_string()], 1), "{filter:?}");
    }
    let (gone, _) = store
        .search_users(
            &UserSearch { filter: UserFilter::Deleted, now: t, ..Default::default() },
            0,
            10,
        )
        .await
        .unwrap();
    assert!(gone.iter().any(|u| u.id == d.id));
    // A ban over is no ban.
    let later = UserSearch { now: t + 7200, ..search(UserFilter::Banned, UserSort::Name) };
    assert_eq!(store.search_users(&later, 0, 10).await.unwrap().1, 0);
    // A name with LIKE's wildcards in it is taken as it is.
    assert_eq!(store.search_users(&named("st%a"), 0, 10).await.unwrap().1, 0);

    // Notes and warnings: newest first; warnings shown once, oldest first.
    let n1 = store.add_staff_note(c.id, a.id, "note", "Watch the chat.", t).await.unwrap();
    store.add_staff_note(c.id, a.id, "warning", "First warning.", t + 1).await.unwrap();
    store.add_staff_note(c.id, a.id, "warning", "Second warning.", t + 2).await.unwrap();
    let notes = store.staff_notes(c.id, 10).await.unwrap();
    assert_eq!(notes.len(), 3);
    assert_eq!((notes[0].text.as_str(), notes[0].author.as_str()), ("Second warning.", "st_ana"));
    assert!(notes.iter().all(|n| n.delivered_at.is_none()));
    assert_eq!(
        store.take_warnings(c.id, t + 5).await.unwrap(),
        ["First warning.", "Second warning."]
    );
    assert!(store.take_warnings(c.id, t + 6).await.unwrap().is_empty(), "shown once");
    let notes = store.staff_notes(c.id, 10).await.unwrap();
    assert_eq!(notes.iter().filter(|n| n.delivered_at == Some(t + 5)).count(), 2);
    assert!(store.staff_notes(b.id, 10).await.unwrap().is_empty());
    // Only the author removes a note (or anyone, when no author is given).
    assert!(!store.remove_staff_note(n1, Some(b.id)).await.unwrap());
    assert!(store.remove_staff_note(n1, Some(a.id)).await.unwrap());
    assert!(!store.remove_staff_note(n1, None).await.unwrap());

    // The audit log, searched.
    store.audit(a.id, "mute", "st_caio", "60 min: rude", t).await.unwrap();
    store.audit(a.id, "warn", "ST_CAIO", "First warning.", t).await.unwrap();
    store.audit(a.id, "ban", "st_bia", "1h: spam", t).await.unwrap();
    let find = |q: &str, action: Option<&str>, target: Option<&str>| AuditSearch {
        q: q.into(),
        action: action.map(Into::into),
        target: target.map(Into::into),
        before: None,
    };
    let caio = store.audit_search(&find("", None, Some("st_caio")), 10).await.unwrap();
    assert_eq!(caio.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), ["warn", "mute"]);
    let bans = store.audit_search(&find("", Some("ban"), None), 10).await.unwrap();
    assert!(bans.iter().all(|e| e.action == "ban") && bans.iter().any(|e| e.target == "st_bia"));
    let rude = store.audit_search(&find("RUDE", None, None), 10).await.unwrap();
    assert_eq!(rude.len(), 1);
    let page = store
        .audit_search(
            &AuditSearch { before: Some(caio[0].id), ..find("", None, Some("st_caio")) },
            10,
        )
        .await
        .unwrap();
    assert_eq!(page.iter().map(|e| e.id).collect::<Vec<_>>(), [caio[1].id]);

    // A rename by the staff doesn't count among the player's own.
    assert_eq!(store.staff_rename(c.id, "ST_BIA").await.unwrap(), Rename::Taken);
    assert_eq!(store.staff_rename(c.id, "st_clean").await.unwrap(), Rename::Done);
    let renamed = store.user_by_id(c.id).await.unwrap().unwrap();
    assert_eq!((renamed.username.as_str(), renamed.name_changes), ("st_clean", 0));
    assert_eq!(store.staff_rename(d.id, "st_back").await.unwrap(), Rename::NoChangesLeft);

    // Coins: in wallets, and where they went in the last 30 days.
    store.credit(a.id, 300, "daily bonus", None, t).await.unwrap();
    store.credit(b.id, 1000, "staff: contest prize", None, t).await.unwrap();
    assert_eq!(store.buy_item(b.id, "chalk_red", 150, t).await.unwrap(), BuyOutcome::Bought);
    store.set_vip(a.id, t + 86_400, false).await.unwrap();
    let e = store.economy(t).await.unwrap();
    assert!(e.coins_total >= 1150 && e.wallets >= 2 && e.vip_now >= 1, "{e:?}");
    let flow = |kind: &str| e.flows.iter().find(|f| f.kind == kind).cloned();
    assert!(flow("staff").is_some_and(|f| f.credited >= 1000));
    assert!(flow("buy").is_some_and(|f| f.debited >= 150));
    assert!(e.richest.iter().any(|(n, coins)| n == "st_bia" && *coins == 850));
    assert!(e.richest.windows(2).all(|w| w[0].1 >= w[1].1));

    // The latest payments, with who paid.
    let pay = |id: &str, at| Payment {
        id: id.into(),
        user_id: b.id,
        kind: "coins".into(),
        coins: 500,
        amount: 499,
        currency: "brl".into(),
        at,
        refunded: false,
        email: None,
        test: false,
    };
    store.record_payment(&pay("st_pi_1", t - 10)).await.unwrap();
    store.record_payment(&pay("st_pi_2", t)).await.unwrap();
    let latest = store.recent_payments(1).await.unwrap();
    assert_eq!((latest[0].0.id.as_str(), latest[0].1.as_str()), ("st_pi_2", "st_bia"));

    // Events: kept, listed while not over, called off once.
    let event = |kind: &'static str, title: &'static str, starts_at: i64, ends_at: i64| {
        snook_legend_server::store::NewEvent {
            kind,
            title,
            multiplier: if kind == "tournament" { 1 } else { 2 },
            starts_at,
            ends_at,
            format: if kind == "tournament" { "knockout" } else { "" },
            size: if kind == "tournament" { 8 } else { 0 },
            rated: true,
            rules: snook_legend_proto::Rules::Official,
            entry_fee: 50,
            prize: 1000,
            champion_share: 0,
            item_prize: "",
            created_by: a.id,
            at: t,
        }
    };
    let past = store.add_event(&event("xp", "Old weekend", t - 7200, t - 3600)).await.unwrap();
    let later =
        store.add_event(&event("tournament", "Halloween Cup", t + 7200, t + 9000)).await.unwrap();
    let now_on = store.add_event(&event("coins", "Coins ×2", t - 60, t + 3600)).await.unwrap();
    let coming = store.events_after(t).await.unwrap();
    assert_eq!(coming.iter().map(|e| e.id).collect::<Vec<_>>(), [now_on, later], "soonest first");
    let cup = &coming[1];
    assert_eq!(
        (cup.kind.as_str(), cup.format.as_str(), cup.size, cup.prize),
        ("tournament", "knockout", 8, 1000)
    );
    assert_eq!((cup.entry_fee, cup.rated, cup.created_by.as_str()), (50, true, "st_ana"));
    assert!(store.cancel_event(later, t).await.unwrap());
    assert!(!store.cancel_event(later, t).await.unwrap(), "once");
    assert_eq!(store.events_after(t).await.unwrap().len(), 1);
    let all = store.recent_events(10).await.unwrap();
    assert_eq!(
        all.iter().map(|e| e.id).collect::<Vec<_>>(),
        [later, now_on, past],
        "the latest start first"
    );
    assert_eq!(all[0].cancelled_at, Some(t));

    // Where the active players come from (deleted accounts left out).
    let countries = store.active_countries(t - 86_400).await.unwrap();
    let br = countries.iter().find(|(c, _)| c == "BR").map(|x| x.1).unwrap_or(0);
    assert!(br >= 2);
    assert!(countries.windows(2).all(|w| w[0].1 >= w[1].1));
}

/// Operations, the economy and the new modes of 0.12 (migrations 0028 and
/// 0031) behave the same in memory and in the database: auctions with
/// their held coins, the daily streak, promotions, maintenance, official
/// tournaments, the credits, the staff's analytics and exports, the
/// attempts against the clock and the doubles records.
async fn ops_and_modes(store: &Store) {
    use snook_legend_server::store::{
        AttemptFinish, BidOutcome, DoublesRecord, Export, NewAuction, NewPromotion, OfficialRecord,
    };
    let t = 1_800_000_000;
    let make = |name: &'static str| async move { store.create_user(&new_user(name)).await };
    let a = make("op_a").await.unwrap().unwrap().id;
    let b = make("op_b").await.unwrap().unwrap().id;
    let c = make("op_c").await.unwrap().unwrap().id;
    let e = make("op_e").await.unwrap().unwrap().id;
    for u in [a, b, c] {
        store.credit(u, 1000, "staff: test", None, t).await.unwrap();
    }

    // Auctions: a bid is held, the one outbid gets theirs back, the leader
    // raising puts in only the difference, a late bid moves the end.
    let new = NewAuction {
        code: "cloth_blue",
        starts_at: t - 10,
        ends_at: t + 3600,
        min_bid: 100,
        min_increment: 50,
        by: a,
        at: t,
    };
    let id = store.add_auction(&new).await.unwrap();
    assert_eq!(store.bid(id, a, 50, t, 120, 120).await.unwrap(), BidOutcome::TooLow(100));
    assert_eq!(store.bid(id, a, 5000, t, 120, 120).await.unwrap(), BidOutcome::NotEnoughCoins);
    assert_eq!(store.wallet(a).await.unwrap().coins, 1000, "nothing taken");
    let placed = store.bid(id, a, 100, t, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: None, ends_at: t + 3600 });
    assert_eq!(store.wallet(a).await.unwrap().coins, 900, "held");
    // The leader raises: 1000 in all is enough (900 left plus the 100 held).
    let placed = store.bid(id, a, 1000, t + 1, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: Some((a, 100)), ends_at: t + 3600 });
    assert_eq!(store.wallet(a).await.unwrap().coins, 0);
    let refused = store.bid(id, b, 1100, t + 2, 120, 120).await.unwrap();
    assert_eq!(refused, BidOutcome::NotEnoughCoins);
    assert_eq!(store.wallet(a).await.unwrap().coins, 0, "a refused bid gives nothing back");
    store.credit(b, 500, "staff: test", None, t).await.unwrap();
    let placed = store.bid(id, b, 1100, t + 3550, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: Some((a, 1000)), ends_at: t + 3670 });
    assert_eq!(store.wallet(a).await.unwrap().coins, 1000, "back at once");
    assert_eq!(store.wallet(b).await.unwrap().coins, 400);
    assert!(store.leads_auction(b).await.unwrap() && !store.leads_auction(a).await.unwrap());
    let row = store.auction(id).await.unwrap().unwrap();
    assert_eq!((row.leader.as_str(), row.bid, row.bids, row.ends_at), ("op_b", 1100, 3, t + 3670));
    assert_eq!(store.auction_bids(id, 10).await.unwrap().len(), 3);
    assert_eq!(store.settle_auction(id, t + 3600).await.unwrap(), None, "not over yet");
    let (row, given) = store.settle_auction(id, t + 3670).await.unwrap().expect("settled");
    assert!(given, "the item given");
    assert!(!store.leads_auction(b).await.unwrap(), "over");
    assert_eq!((row.leader.as_str(), row.bid, row.settled_at), ("op_b", 1100, Some(t + 3670)));
    assert!(store.wallet(b).await.unwrap().owned.iter().any(|o| o == "cloth_blue"));
    assert_eq!(store.wallet(b).await.unwrap().coins, 400, "the coins left the economy");
    assert_eq!(store.settle_auction(id, t + 3700).await.unwrap(), None, "once");
    assert_eq!(store.cancel_auction(id, t + 3700).await.unwrap(), None, "settled already");
    // Called off: the leader's coins come back.
    let id2 = store.add_auction(&NewAuction { code: "cloth_red", ..new.clone() }).await.unwrap();
    store.bid(id2, c, 200, t, 120, 120).await.unwrap();
    assert_eq!(store.cancel_auction(id2, t + 1).await.unwrap(), Some(Some((c, 200))));
    assert_eq!(store.wallet(c).await.unwrap().coins, 1000);
    assert_eq!(store.cancel_auction(id2, t + 2).await.unwrap(), None);
    // Won by a player who got the item meanwhile: the bid comes back,
    // nothing is lost.
    let id3 = store.add_auction(&NewAuction { code: "cloth_red", ..new.clone() }).await.unwrap();
    store.bid(id3, c, 300, t, 120, 120).await.unwrap();
    store.grant_item(c, "cloth_red", "staff", t + 5).await.unwrap();
    assert_eq!(store.wallet(c).await.unwrap().coins, 700);
    let (row, given) = store.settle_auction(id3, t + 3600).await.unwrap().expect("settled");
    assert!(!given, "had it already");
    assert_eq!(row.leader_id, Some(c));
    assert_eq!(store.wallet(c).await.unwrap().coins, 1000, "the bid back: they had it already");
    let mut list = store.auctions(10).await.unwrap();
    list.sort_by_key(|r| r.id);
    assert_eq!(list.iter().map(|r| r.id).collect::<Vec<_>>(), [id, id2, id3]);
    assert_eq!(list[0].created_by, "op_a");

    // The daily bonus's streak: once a day, a day in a row adds a step.
    let day = t / 86_400;
    let claim = store.claim_daily_streak(a, day, 50, 10, 7).await.unwrap().unwrap();
    assert_eq!((claim.day, claim.coins), (1, 50));
    assert_eq!(store.claim_daily_streak(a, day, 50, 10, 7).await.unwrap(), None);
    let claim = store.claim_daily_streak(a, day + 1, 50, 10, 7).await.unwrap().unwrap();
    assert_eq!((claim.day, claim.coins), (2, 60));
    let claim = store.claim_daily_streak(a, day + 3, 50, 10, 7).await.unwrap().unwrap();
    assert_eq!((claim.day, claim.coins), (1, 50), "a day missed starts again");

    // Promotions.
    let codes = vec!["cloth_blue".to_string()];
    let p = NewPromotion {
        title: "Sale",
        kind: "discount",
        percent: 30,
        codes: &codes,
        categories: &[],
        starts_at: t,
        ends_at: t + 86_400,
        by: a,
        at: t,
    };
    let pid = store.add_promotion(&p).await.unwrap();
    assert!(store.update_promotion(pid, &NewPromotion { percent: 40, ..p.clone() }).await.unwrap());
    let rows = store.promotions(10).await.unwrap();
    assert_eq!((rows[0].percent, rows[0].codes.clone()), (40, codes.clone()));
    assert_eq!((rows[0].created_by.as_str(), rows[0].created_at), ("op_a", t));
    assert!(store.cancel_promotion(pid, t + 5).await.unwrap());
    assert!(!store.cancel_promotion(pid, t + 6).await.unwrap());
    assert!(!store.update_promotion(pid, &p).await.unwrap(), "called off: kept as it was");

    // Maintenance: started once, then neither started nor called off.
    let m = store.add_maintenance(t + 600, 15, "Update", a, t).await.unwrap();
    assert!(store.start_maintenance(m, t + 600).await.unwrap());
    assert!(!store.start_maintenance(m, t + 601).await.unwrap());
    assert!(!store.cancel_maintenance(m, t + 601).await.unwrap());
    let rows = store.maintenances(5).await.unwrap();
    assert_eq!((rows[0].minutes, rows[0].started_at), (15, Some(t + 600)));
    assert_eq!(rows[0].created_by, "op_a");

    // Official tournaments, kept once.
    let record = OfficialRecord {
        key: "event:1".into(),
        event_id: None,
        name: "Cup".into(),
        rules: Rules::Official,
        format: "knockout".into(),
        size: 4,
        players: 4,
        rated: true,
        entry_fee: 50,
        prize_pool: 180,
        prizes: vec![126, 36],
        item_prize: String::new(),
        champion_id: Some(b),
        runner_up_id: Some(a),
        detail: "{}".into(),
        starts_at: t,
        ends_at: t + 3600,
    };
    let oid = store.record_official(&record).await.unwrap().expect("kept");
    assert_eq!(store.record_official(&record).await.unwrap(), None, "once");
    assert_eq!(store.official(oid).await.unwrap(), Some((oid, record.clone())));
    assert_eq!(store.officials_won(b).await.unwrap(), [(oid, "Cup".to_string(), t + 3600)]);
    assert_eq!(store.officials(10).await.unwrap().len(), 1);

    // The credits: for VIP members, now or before.
    store.add_vip(c, t, 30 * 86_400).await.unwrap();
    store.set_credits(c, true, t).await.unwrap();
    assert!(store.in_credits(c).await.unwrap());
    let sup = store.supporters(t).await.unwrap();
    assert_eq!(sup.iter().map(|s| s.username.as_str()).collect::<Vec<_>>(), ["op_c"]);
    store.set_credits(c, false, t).await.unwrap();
    assert!(store.supporters(t).await.unwrap().is_empty());

    // The analytics and exports read the ledger.
    let days = store.coin_days(day - 1, day + 5).await.unwrap();
    let staff: i64 = days.iter().filter(|d| d.reason == "staff: test").map(|d| d.credited).sum();
    assert_eq!(staff, 3500);
    let bids: i64 =
        days.iter().filter(|d| d.reason.starts_with("auction bid")).map(|d| d.debited).sum();
    assert_eq!(bids, 100 + 1000 + 1100 + 200 + 300);
    store.item_sales(0).await.unwrap();
    store.countries(0).await.unwrap();
    store.hour_samples(0).await.unwrap();
    let vip = store.vip_members(0).await.unwrap();
    assert!(vip.iter().any(|m| m.user_id == c && m.gifted_months == 0));
    for kind in Export::ALL {
        let rows = store.export_page(kind, t - 86_400, t + 4 * 86_400, 0, 2000).await;
        let rows = rows.unwrap_or_else(|e| panic!("export {}: {e}", kind.code()));
        for (_, fields) in &rows {
            assert_eq!(fields.len(), kind.header().len(), "{}", kind.code());
        }
        if kind == Export::Ledger {
            let bid = format!("auction bid #{id}");
            assert!(rows.iter().any(|(_, f)| f[3] == "op_b" && f[4] == "-1100" && f[5] == bid));
        }
        if kind == Export::Daily {
            assert_eq!(rows.len(), 6, "a row a day");
        }
    }
    let players = store.export_page(Export::Players, 0, i64::MAX / 2, 0, 2000).await.unwrap();
    let row = players.iter().find(|(_, f)| f[1] == "op_b").expect("listed");
    assert_eq!((row.1[3].as_str(), row.1[12].as_str()), ("player", "400"));

    // Against the clock: two attempts a day, one at a time, the best of
    // the week, each prize once.
    let week = 2900;
    let first = store.time_attack_start(a, day, 1000, 7, 2).await.unwrap().expect("one left");
    let second = store.time_attack_start(a, day, 2000, 8, 2).await.unwrap().expect("one left");
    assert_eq!(store.time_attack_start(a, day, 3000, 9, 2).await.unwrap(), None);
    assert_eq!(store.time_attack_attempts(a, day).await.unwrap(), 2);
    let open = store.time_attack_open(a).await.unwrap().expect("under way");
    assert_eq!((open.id, open.seed, open.started_ms), (second, 8, 2000));
    let gone = store.time_attack_finish(a, first, 2500, week, t, Some((9000, 9, 0))).await;
    assert_eq!(gone.unwrap(), AttemptFinish::NotStarted, "given up when the next began");
    let done = store.time_attack_finish(a, second, 2500, week, t, Some((60_000, 12, 1))).await;
    assert_eq!(done.unwrap(), AttemptFinish::Counted { best: true });
    assert_eq!(store.time_attack_open(a).await.unwrap(), None);
    let again = store.time_attack_finish(a, second, 2600, week, t, Some((1, 1, 0))).await;
    assert_eq!(again.unwrap(), AttemptFinish::NotStarted, "once");
    let bt = store.time_attack_start(b, day, 1000, 1, 2).await.unwrap().unwrap();
    store.time_attack_finish(b, bt, 1500, week, t + 5, Some((50_000, 9, 0))).await.unwrap();
    let ct = store.time_attack_start(c, day, 1000, 1, 2).await.unwrap().unwrap();
    store.time_attack_finish(c, ct, 1500, week, t + 9, Some((50_000, 9, 0))).await.unwrap();
    let ct = store.time_attack_start(c, day, 1600, 1, 2).await.unwrap().unwrap();
    let worse = store.time_attack_finish(c, ct, 1700, week, t + 20, Some((70_000, 9, 0))).await;
    assert_eq!(worse.unwrap(), AttemptFinish::Counted { best: false });
    let (board, players) = store.time_attack_board(week, 2).await.unwrap();
    let names: Vec<_> = board.iter().map(|r| (r.username.as_str(), r.ms)).collect();
    assert_eq!(names, [("op_b", 50_000), ("op_c", 50_000)], "the earlier first on a tie");
    assert_eq!(players, 3);
    assert_eq!(store.time_attack_best(a, week).await.unwrap(), Some((60_000, Some(3))));
    assert_eq!(store.time_attack_best(a, week + 1).await.unwrap(), None);
    store.set_ban(b, Some(i64::MAX / 4), Some("test")).await.unwrap();
    assert_eq!(store.time_attack_best(b, week).await.unwrap(), Some((50_000, None)), "off it");
    assert_eq!(store.time_attack_best(a, week).await.unwrap(), Some((60_000, Some(2))));
    assert_eq!(store.time_attack_board(week, 10).await.unwrap().1, 2);
    store.set_ban(b, None, None).await.unwrap();
    assert!(store.time_attack_prize(week, 1, b, 300, 50_000, t).await.unwrap());
    assert!(!store.time_attack_prize(week, 1, c, 300, 50_000, t).await.unwrap(), "once");
    // The staff see each attempt, and take one off the ranking: the best
    // of the week is the next one (none left: off the table).
    let tries = store.time_attack_user_attempts(c, 10).await.unwrap();
    assert_eq!(tries.len(), 2);
    assert_eq!((tries[0].ms, tries[0].shots, tries[0].week), (Some(70_000), Some(9), Some(week)));
    assert_eq!(tries[1].username, "op_c");
    let removed = store.time_attack_remove(tries[1].id, "cheating", t + 30).await.unwrap();
    assert_eq!(removed.unwrap().removed_reason.as_deref(), Some("cheating"));
    assert_eq!(store.time_attack_remove(tries[1].id, "again", t).await.unwrap(), None, "once");
    assert_eq!(store.time_attack_best(c, week).await.unwrap().map(|b| b.0), Some(70_000));
    store.time_attack_remove(tries[0].id, "cheating", t + 31).await.unwrap().unwrap();
    assert_eq!(store.time_attack_best(c, week).await.unwrap(), None);
    let open = store.time_attack_user_attempts(a, 10).await.unwrap();
    assert_eq!(store.time_attack_remove(open[1].id, "x", t).await.unwrap(), None, "not counted");
    // The prize's coins: credited once by their reference, however often.
    let coins = store.wallet(b).await.unwrap().coins;
    let prize = format!("time_attack:{week}:1");
    assert!(store.credit(b, 300, "against the clock", Some(&prize), t).await.unwrap());
    assert!(!store.credit(b, 300, "against the clock", Some(&prize), t).await.unwrap());
    assert_eq!(store.wallet(b).await.unwrap().coins, coins + 300);

    // A doubles game in progress is saved with all four (found by any of
    // them), and goes when it is recorded.
    let live = LiveMatch {
        id: 77,
        players: [a, c],
        partners: Some([b, e]),
        rated: true,
        replay: snook_legend_proto::replay::Replay::new(5, 0, Rules::Brazilian),
        updated_at: t,
    };
    store.save_live(&live).await.unwrap();
    assert_eq!(store.live_match_of(e).await.unwrap(), Some(live.clone()), "a partner's");
    assert_eq!(store.live_match_of(a).await.unwrap(), Some(live.clone()));

    // Doubles: each player's record moves with a rated game, once a room.
    let d = DoublesRecord {
        players: [[a, b], [c, e]],
        winner: 0,
        reason: GameOverReason::PocketedEight,
        rated: true,
        rules: Rules::Brazilian,
        deltas: [[10, 12], [-11, -9]],
        shots: 30,
        ended_at: t,
        replay: None,
        room: Some(77),
    };
    assert!(store.record_doubles(&d).await.unwrap());
    assert!(!store.record_doubles(&d).await.unwrap(), "once");
    assert_eq!(store.live_match_of(b).await.unwrap(), None, "the saved copy went");
    let ra = store.doubles_records(a).await.unwrap();
    assert_eq!((ra.brazilian.rating, ra.brazilian.games, ra.brazilian.wins), (1210, 1, 1));
    assert_eq!(ra.official.games, 0);
    let re = store.doubles_records(e).await.unwrap();
    let re = (re.brazilian.rating, re.brazilian.peak_rating, re.brazilian.wins);
    assert_eq!(re, (1191, 1200, 0));
    let board = store.doubles_leaderboard(Rules::Brazilian, 10, t).await.unwrap();
    let names: Vec<_> = board.iter().map(|r| (r.username.as_str(), r.rating)).collect();
    assert_eq!(names, [("op_b", 1212), ("op_a", 1210), ("op_e", 1191), ("op_c", 1189)]);

    // The doubles games read back: a player's, newest first; one with its
    // replay; annulled once, the four records as before it.
    let casual = DoublesRecord {
        rated: false,
        room: Some(78),
        replay: Some(snook_legend_proto::replay::Replay::new(9, 1, Rules::Brazilian)),
        ..d.clone()
    };
    assert!(store.record_doubles(&casual).await.unwrap());
    let games = store.doubles_games(Some(e), None, 10).await.unwrap();
    assert_eq!(games.len(), 2);
    assert_eq!(games[0].record.room, Some(78), "newest first");
    assert_eq!(
        games[0].names,
        [["op_a".to_string(), "op_b".into()], ["op_c".into(), "op_e".into()]]
    );
    assert!(games[0].has_replay && games[0].record.replay.is_none());
    assert_eq!(games[0].place_of(e), Some((1, 1)));
    let older = store.doubles_games(None, Some(games[0].id), 10).await.unwrap();
    assert_eq!(older.len(), 1);
    assert!(store.doubles_games(Some(9_999_999), None, 10).await.unwrap().is_empty());
    let one = store.doubles_game(games[0].id).await.unwrap().expect("there");
    assert_eq!(one.record.replay.map(|r| r.seed), Some(9));
    assert!(!store.void_doubles(games[0].id, t).await.unwrap(), "a casual game");
    let rated = games[1].id;
    assert!(store.void_doubles(rated, t + 1).await.unwrap());
    assert!(!store.void_doubles(rated, t + 2).await.unwrap(), "once");
    assert_eq!(store.doubles_game(rated).await.unwrap().unwrap().voided_at, Some(t + 1));
    let ra = store.doubles_records(a).await.unwrap().brazilian;
    assert_eq!((ra.rating, ra.peak_rating, ra.games, ra.wins), (1200, 1200, 0, 0));
    let re = store.doubles_records(e).await.unwrap().brazilian;
    assert_eq!((re.rating, re.peak_rating, re.games, re.wins), (1200, 1200, 0, 0));
}
