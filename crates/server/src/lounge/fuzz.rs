//! Random play: players who come, go, invite, queue, watch, play, resign
//! and join tournaments in any order. Whatever they do, the lounge never
//! panics, what each game believes is what the server says, nobody is left
//! at a table that is gone, and the entry fees add up.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use snook_legend_proto::TournamentFormat;
use tokio::sync::mpsc::{Receiver, UnboundedReceiver};

use super::*;
use crate::store::{NewUser, Store};

const NAMES: [&str; 8] = ["Ana", "Bia", "Caio", "Davi", "Eva", "Fabio", "Gil", "Hugo"];

/// What one player's game knows, from the messages alone.
struct Player {
    user: User,
    guest: bool,
    conn: u64,
    rx: Option<Receiver<ServerMsg>>,
    /// The table on their screen, and whether they only watch it.
    table: Option<(u64, bool, EightBallGame)>,
    over: bool,
}

struct World {
    l: Lounge,
    effects: UnboundedReceiver<Effect>,
    players: Vec<Player>,
    rng: StdRng,
    /// Shots being simulated.
    shots: Vec<(u64, u32, EightBallGame, Shot, Option<PocketId>, bool)>,
    conns: u64,
    /// Coins taken by each payment's reference.
    fees: HashMap<String, i64>,
    paid_out: HashMap<String, i64>,
    /// Games handed to the next server.
    lives: Vec<LiveMatch>,
    games: usize,
    /// Games of each kind seen: what was tried (see `play`).
    seen: [HashSet<u64>; 4],
    log: VecDeque<String>,
}

impl World {
    async fn new(seed: u64) -> World {
        let store = Store::memory();
        let mut players = Vec::new();
        for (n, username) in NAMES.iter().enumerate() {
            let user = store
                .create_user(&NewUser {
                    username,
                    password_hash: "x",
                    country: "BR",
                    rating: 1200,
                    role: snook_legend_proto::Role::Player,
                    ip: "127.0.0.1",
                    minor: Some(false),
                })
                .await
                .unwrap()
                .unwrap();
            players.push(Player {
                user,
                guest: n == NAMES.len() - 1,
                conn: 0,
                rx: None,
                table: None,
                over: false,
            });
        }
        let (tx, effects) = tokio::sync::mpsc::unbounded_channel();
        World {
            l: Lounge::new(Settings::default(), tx),
            effects,
            players,
            rng: StdRng::seed_from_u64(seed),
            shots: Vec::new(),
            conns: 0,
            fees: HashMap::new(),
            paid_out: HashMap::new(),
            lives: Vec::new(),
            games: 0,
            seen: Default::default(),
            log: VecDeque::new(),
        }
    }

    fn join(&mut self, n: usize) {
        self.conns += 1;
        let (tx, rx) = tokio::sync::mpsc::channel(20_000);
        let p = &mut self.players[n];
        p.conn = self.conns;
        p.rx = Some(rx);
        p.table = None;
        p.over = false;
        let name = p.user.username.clone();
        self.l.join(
            p.conn,
            p.user.clone(),
            p.guest,
            Rules::Official,
            tx,
            Arc::new(Notify::new()),
            String::new(),
            "127.0.0.1".into(),
            HashSet::new(),
        );
        self.l.set_protocol(&name, PROTOCOL_VERSION);
        let friends = NAMES.iter().map(|n| key(n)).filter(|k| *k != key(&name)).collect();
        self.l.sessions.get_mut(&key(&name)).unwrap().friends = friends;
    }

    /// `by` goes by for every clock of the lounge.
    fn age(&mut self, by: Duration) {
        let back = |t: &mut Instant| *t = t.checked_sub(by).unwrap();
        for r in self.l.rooms.values_mut() {
            back(&mut r.deadline);
            back(&mut r.shot_at);
            r.disconnected.iter_mut().flatten().for_each(back);
            r.ended.iter_mut().for_each(back);
            r.grace_until.iter_mut().for_each(back);
            if let Some(d) = r.doubles.as_mut() {
                d.away.iter_mut().flatten().flatten().for_each(back);
            }
        }
        for t in self.l.tournaments.values_mut() {
            t.age(by);
        }
        self.l.queue.iter_mut().for_each(|q| back(&mut q.since));
        self.l.queue_asks.iter_mut().for_each(|q| back(&mut q.at));
        self.l.abandoned.clear();
    }

    /// Two pairs of partners look for a doubles game.
    fn pair_up(&mut self) {
        let mut free: Vec<String> = self.l.sessions.keys().cloned().collect();
        free.sort();
        free.shuffle(&mut self.rng);
        let rules = if self.rng.gen_bool(0.5) { Rules::Official } else { Rules::Brazilian };
        let rated = self.rng.gen_bool(0.5);
        self.note(format!("two pairs: {free:?}"));
        for pair in free.chunks_exact(2).take(2) {
            let [a, b] = [pair[0].clone(), pair[1].clone()];
            for k in pair {
                self.l.sessions.get_mut(k).unwrap().invite_bucket = Bucket::new(6.0, 0.2);
                self.l.handle(k, ClientMsg::DoublesLeave);
            }
            self.l.handle(&a, ClientMsg::DoublesInvite { to: b.clone() });
            self.l.handle(&b, ClientMsg::DoublesAnswer { from: a.clone(), accept: true });
            self.l.sessions.get_mut(&a).unwrap().action_bucket = Bucket::new(6.0, 0.2);
            self.l.handle(&a, ClientMsg::DoublesQueue { rated, rules });
        }
    }

    /// The server restarts: the games go on in the next one.
    fn restart(&mut self) {
        self.note("the server restarts".into());
        while !self.shots.is_empty() {
            self.settle();
            self.read();
        }
        self.l.start_drain(0);
        self.l.tick();
        self.read();
        let (tx, effects) = tokio::sync::mpsc::unbounded_channel();
        let next = self.l.next_id + 1_000_000;
        self.l = Lounge::new(Settings::default(), tx);
        self.l.next_id = self.l.next_id.max(next);
        self.effects = effects;
        for p in &mut self.players {
            p.rx = None;
            p.table = None;
        }
        let mut lives = std::mem::take(&mut self.lives);
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        order.shuffle(&mut self.rng);
        for n in order {
            // (Some are back before their game is rebuilt.)
            if self.rng.gen_bool(0.8) {
                self.join(n);
            }
            if self.rng.gen_bool(0.6)
                && let Some(live) = lives.pop()
            {
                self.restore(live);
            }
        }
        for live in lives {
            self.restore(live);
        }
        self.read();
    }

    fn restore(&mut self, live: LiveMatch) {
        let user = |id: i64| self.players.iter().find(|p| p.user.id == id).unwrap().user.clone();
        let new = PerRules::both(Record::new(1200));
        let partners = live.partners.map(|p| (p.map(user), [[new; 2]; 2]));
        let rebuilt = Rebuilt::from(&live.replay).expect("a game saved plays back");
        assert!(self.l.restore(&live, live.players.map(user), partners, rebuilt));
        self.seen[3].insert(live.id as u64);
    }

    /// A game saved now is the game being played, its numbers too.
    fn check_copies(&self) {
        for r in self.l.rooms.values().filter(|r| !r.finished && r.busy.is_none()) {
            let back = Rebuilt::from(&r.replay).expect("plays back");
            let text = |g: &EightBallGame| serde_json::to_string(g).unwrap();
            // (Moved about, the cue ball in hand isn't a stroke yet.)
            if r.game.ball_in_hand().is_none() {
                assert_eq!(text(&back.game), text(&r.game), "{:?}", r.replay.strokes);
            }
            assert_eq!(back.stats, r.stats, "{:?}", r.replay.strokes);
            assert_eq!(back.turns, r.turns, "{:?}", r.replay.strokes);
            assert_eq!(back.bands, r.bands);
        }
    }

    /// Reads what the server sent, as the game does.
    fn read(&mut self) {
        while let Ok(e) = self.effects.try_recv() {
            match e {
                Effect::Simulate { room, turn, game, shot, called, eight_anywhere } => {
                    self.shots.push((room, turn, *game, shot, called, eight_anywhere))
                }
                Effect::HandOff { live, .. } => self.lives.push(live),
                Effect::Pay { coins, reference, .. } => {
                    assert!(coins > 0);
                    let before = self.paid_out.insert(reference.clone(), coins);
                    assert!(before.is_none(), "paid twice: {reference}");
                }
                _ => {}
            }
        }
        for p in &mut self.players {
            let Some(rx) = p.rx.as_mut() else { continue };
            while let Ok(m) = rx.try_recv() {
                match m {
                    ServerMsg::MatchStarted { match_id, spectating, game, .. } => {
                        p.table = Some((match_id, spectating, game));
                        p.over = false;
                        self.games += usize::from(!spectating);
                    }
                    ServerMsg::ShotResult { end: game, .. }
                    | ServerMsg::TimeFoul { game, .. }
                    | ServerMsg::Chose { game, .. }
                    | ServerMsg::ShotRejected { game, .. } => {
                        if let Some(t) = p.table.as_mut() {
                            t.2 = game;
                        }
                    }
                    ServerMsg::MatchEnded { .. } => p.over = true,
                    ServerMsg::SpectateEnded { .. } => {
                        if p.table.as_ref().is_some_and(|t| t.1) {
                            p.table = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Plays the oldest shot still rolling.
    fn settle(&mut self) {
        if self.shots.is_empty() {
            return;
        }
        let (room, turn, mut game, shot, called, anywhere) = self.shots.remove(0);
        let mut pending = game.prepare_shot(&shot, called).unwrap();
        pending.simulation.run_to_rest();
        if anywhere {
            game.call_the_eight_where_it_went(&mut pending);
        }
        let time = pending.simulation.time();
        let report = game.finish_shot(pending);
        self.l.commit_shot(room, turn, Ok((game, report, time)));
    }

    fn step(&mut self) {
        let n = self.rng.gen_range(0..self.players.len());
        let name = self.players[n].user.username.clone();
        let k = key(&name);
        if self.players[n].rx.is_none() {
            if self.rng.gen_bool(0.3) {
                self.note(format!("{name} joins"));
                self.join(n);
            }
            return;
        }
        // (The rate limits aren't what is tried here.)
        {
            let s = self.l.sessions.get_mut(&k).unwrap();
            [s.chat_bucket, s.invite_bucket, s.action_bucket, s.reaction_bucket, s.seek_bucket] =
                fresh_limits();
        }
        let other = NAMES.choose(&mut self.rng).unwrap().to_string();
        let rated = self.rng.gen_bool(0.5);
        let yes = self.rng.gen_bool(0.8);
        let rules = if self.rng.gen_bool(0.5) { Rules::Official } else { Rules::Brazilian };
        let tid = self.l.tournaments.keys().copied().collect::<Vec<_>>();
        let tid = tid.choose(&mut self.rng).copied().unwrap_or(0);
        let msg = match self.rng.gen_range(0..100) {
            // Two or three in four play on when at a table.
            0..=34 if self.l.my_turn(&k).is_some() => {
                let (id, _) = self.l.my_turn(&k).unwrap();
                let game = &self.l.rooms[&id].game;
                let turn = game.shots_taken();
                if let Some(c) = game.pending_choice() {
                    let option = *c.options().choose(&mut self.rng).unwrap();
                    ClientMsg::Choose { turn, option }
                } else {
                    let shot = Shot {
                        yaw: self.rng.gen_range(-3.2..3.2),
                        elevation: 0.0,
                        tip: DVec2::ZERO,
                        speed: self.rng.gen_range(0.3..8.0),
                    };
                    let called = PocketId::ALL.choose(&mut self.rng).copied();
                    ClientMsg::Shoot { turn, shot, called_pocket: called, cue_ball: None }
                }
            }
            35..=36 => {
                self.note(format!("{name} drops"));
                self.players[n].rx = None;
                self.l.leave(&name, self.players[n].conn);
                return;
            }
            37 => {
                self.note(format!("{name} signs in again"));
                return self.join(n);
            }
            38..=42 => ClientMsg::QueueJoin { rated, rules },
            43 => ClientMsg::QueueLeave,
            44..=49 => ClientMsg::Invite { to: other, rated, rules },
            50 => ClientMsg::CancelInvite { to: other },
            51..=57 => {
                let from = self.l.invites.keys().filter(|(_, to)| *to == k).map(|(f, _)| f.clone());
                let mut from: Vec<String> = from.collect();
                from.sort();
                let from = from.choose(&mut self.rng).cloned().unwrap_or(other);
                ClientMsg::AnswerInvite { from, accept: yes }
            }
            58..=59 => ClientMsg::OpenTable { rated, rules, password: None },
            60..=62 => match self.l.tables.keys().next() {
                Some(id) => ClientMsg::JoinTable { id: *id, password: None },
                None => ClientMsg::CloseTable,
            },
            63..=65 => {
                self.note(format!("{name} watches {other}"));
                return self.l.spectate(&k, &other);
            }
            66 => {
                let Some(id) = self.l.featured.as_ref().map(|f| f.match_id) else { return };
                ClientMsg::WatchMatch { match_id: id }
            }
            67 => {
                if self.players[n].table.as_ref().is_some_and(|t| t.1) {
                    self.players[n].table = None;
                }
                ClientMsg::StopSpectating
            }
            68..=69 => ClientMsg::Resign,
            70..=72 => ClientMsg::Rematch,
            73..=77 => {
                // (The game leaves the screen when the match is over.)
                if self.players[n].over {
                    self.players[n].table = None;
                    self.players[n].over = false;
                }
                ClientMsg::LeaveMatch
            }
            78 => {
                let format = if yes { TournamentFormat::Knockout } else { TournamentFormat::Arena };
                let fee = if rated && !self.players[n].guest { 30 } else { 0 };
                if !self.l.may_create_tournament(&k, "Cup", 4, None, fee, format) {
                    return;
                }
                let paid = (fee > 0).then(|| format!("new{}", self.fees.len()));
                let offer = Offer { rated: rated && !self.players[n].guest, rules };
                self.note(format!("{name} creates {format:?} {fee}"));
                let made =
                    self.l.create_tournament(&k, "Cup", 4, offer, None, fee, format, paid.clone());
                if let (Some(_), Some(p)) = (made, paid) {
                    self.fees.insert(p, fee as i64);
                }
                return;
            }
            79..=86 => {
                if self.players[n].guest {
                    ClientMsg::JoinTournament { id: tid, password: None }
                } else {
                    let Some(fee) = self.l.tournament_entry(&k, tid, None) else { return };
                    let paid = (fee > 0).then(|| format!("join{}", self.fees.len()));
                    self.note(format!("{name} joins {tid} ({fee})"));
                    let joined = self.l.join_tournament(&k, tid, None, paid.clone());
                    if let Some(p) = paid.filter(|_| joined != Joined::No) {
                        self.fees.insert(p, fee as i64);
                    }
                    return;
                }
            }
            87 => ClientMsg::LeaveTournament { id: tid },
            88 => ClientMsg::StartTournament { id: tid },
            89..=90 => ClientMsg::DoublesInvite { to: other },
            91..=94 => {
                let from = self.l.partner_asking(&k).unwrap_or(other);
                ClientMsg::DoublesAnswer { from, accept: yes }
            }
            95 => ClientMsg::DoublesQueue { rated, rules },
            96 => ClientMsg::DoublesOpenTable { rated, rules },
            97 => match self.l.doubles_tables().first() {
                Some(t) => ClientMsg::DoublesJoinTable { id: t.id },
                None => ClientMsg::DoublesQueue { rated, rules },
            },
            98 => ClientMsg::DoublesLeave,
            _ => ClientMsg::SetActivity {
                vs_computer: yes,
                away: false,
                focus: rated,
                pastime: Default::default(),
            },
        };
        // (Searching for a game is done from the lounge, not while watching.)
        let watching = self.players[n].table.as_ref().is_some_and(|t| t.1);
        if watching
            && !matches!(msg, ClientMsg::AnswerInvite { .. } | ClientMsg::SetActivity { .. })
        {
            self.players[n].table = None;
            self.l.handle(&name, ClientMsg::StopSpectating);
        }
        self.note(format!("{name}: {msg:?}"));
        self.l.handle(&name, msg);
    }

    fn note(&mut self, line: String) {
        self.log.push_back(line);
        if self.log.len() > 40 {
            self.log.pop_front();
        }
    }

    /// What must hold whenever nothing is on its way.
    fn check(&mut self, ticked: bool) {
        for r in self.l.rooms.values() {
            if r.doubles.is_some() {
                self.seen[0].insert(r.id);
            }
            if r.tournament.is_some() {
                self.seen[1].insert(r.id);
            }
            if r.finished && r.replay.strokes.len() > 3 {
                self.seen[2].insert(r.id);
            }
        }
        let l = &self.l;
        for p in &self.players {
            let k = key(&p.user.username);
            let Some(s) = l.sessions.get(&k) else {
                assert!(p.rx.is_none(), "{k} lost their session");
                assert!(!l.queue.iter().any(|q| q.key == k), "{k} searches while away");
                assert!(l.tables.values().all(|t| key(&t.host) != k), "{k}'s table stayed");
                continue;
            };
            let playing: Vec<u64> =
                l.rooms.values().filter(|r| !r.finished && r.has(&k)).map(|r| r.id).collect();
            assert!(playing.len() <= 1, "{k} is at two games: {playing:?}");
            // (One who resigned may have left before the shot ended.)
            if let Some(id) = playing.first() {
                assert_eq!(s.room, Some(*id), "{k} isn't at their game");
            }
            if let Some(id) = s.room {
                assert!(l.rooms.get(&id).is_some_and(|r| r.has(&k)), "{k} is at no table");
                assert!(s.table.is_none() && s.watching.is_none(), "{k} plays and waits");
                let (on, watched, game) = p.table.as_ref().expect("a table on the screen");
                assert!(*on == id && !watched, "{k} sees {on}, plays {id}");
                let room = &l.rooms[&id];
                assert_eq!(p.over, room.finished, "{k}: over?");
                if room.busy.is_none() && !room.finished {
                    assert_eq!(game.shots_taken(), room.game.shots_taken(), "{k}");
                    assert_eq!(game.current_player(), room.game.current_player(), "{k}");
                    assert_eq!(game.pending_choice(), room.game.pending_choice(), "{k}");
                }
            } else if let Some((id, watched, _)) = &p.table {
                // (A finished game's table may stay on the screen.)
                assert!(*watched || p.over, "{k} plays {id} alone");
                if *watched && !p.over {
                    assert!(s.watching.is_some(), "{k} watches nobody");
                    assert!(l.spectators(*id).contains(&k), "{k} isn't among who watches {id}");
                }
            }
            if playing.len() == 1 {
                assert!(!l.queue.iter().any(|q| q.key == k), "{k} plays and searches");
                // (A tick takes their pair's search or table away.)
                assert!(!ticked || !l.doubles_waiting(&k), "{k} plays and waits for a pair");
            }
            if let Some(t) = s.table {
                assert!(l.tables.contains_key(&t), "{k}'s table is gone");
            }
        }
        for t in l.tables.values() {
            let host = l.sessions.get(&key(&t.host));
            assert!(host.is_some_and(|s| s.table == Some(t.id)), "table without its host");
        }
        for (a, b) in l.invites.keys() {
            assert!(l.sessions.contains_key(a) && l.sessions.contains_key(b), "{a} -> {b}");
        }
    }
}

async fn play(seed: u64, steps: usize) -> [usize; 5] {
    let mut w = World::new(seed).await;
    let run = std::panic::AssertUnwindSafe(|| {
        for n in 0..w.players.len() {
            w.join(n);
        }
        for _ in 0..steps {
            w.step();
            w.read();
            if w.rng.gen_bool(0.5) {
                w.settle();
                w.read();
            }
            if w.rng.gen_bool(0.1) {
                let secs = *[1, 16, 31, 61, 130, 1900].choose(&mut w.rng).unwrap();
                w.note(format!("{secs} s go by"));
                w.age(Duration::from_secs(secs));
            }
            if w.rng.gen_bool(0.01) {
                w.pair_up();
                w.read();
            }
            if w.rng.gen_bool(0.02) {
                w.check_copies();
            }
            if w.rng.gen_bool(0.003) {
                w.restart();
            }
            let ticked = w.rng.gen_bool(0.2);
            if ticked {
                w.note("tick".into());
                w.l.tick();
                w.read();
            }
            w.check(ticked);
        }
        // Everyone goes home: the games end, the tournaments too.
        for n in 0..w.players.len() {
            let name = w.players[n].user.username.clone();
            w.l.leave(&name, w.players[n].conn);
            w.players[n].rx = None;
        }
        for _ in 0..60 {
            while !w.shots.is_empty() {
                w.settle();
                w.read();
            }
            w.age(Duration::from_secs(1900));
            w.l.tick();
            w.read();
        }
        assert!(w.l.rooms.is_empty(), "{} rooms stayed", w.l.rooms.len());
        assert!(w.l.queue.is_empty() && w.l.tables.is_empty() && w.l.invites.is_empty());
        let open: Vec<_> =
            w.l.tournaments.values().filter(|t| t.state != TournamentState::Finished).collect();
        assert!(open.is_empty(), "{} tournaments never ended", open.len());
        // No more goes out than came in, and a fee goes back once.
        let (taken, out) = (w.fees.values().sum::<i64>(), w.paid_out.values().sum::<i64>());
        assert!(out <= taken, "{out} coins out, {taken} in");
        for r in w.paid_out.keys().filter_map(|r| r.strip_prefix("refund:")) {
            assert!(w.fees.contains_key(r), "a refund of nothing: {r}");
        }
    });
    if let Err(e) = std::panic::catch_unwind(run) {
        for line in &w.log {
            eprintln!("  {line}");
        }
        eprintln!("seed {seed}");
        std::panic::resume_unwind(e);
    }
    let [doubles, cup, long, moved] = w.seen.each_ref().map(HashSet::len);
    [w.games, doubles, cup, long, moved]
}

#[tokio::test]
async fn whatever_players_do_the_lounge_holds() {
    let var = |name: &str, or| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (first, seeds, steps) =
        (var("FUZZ_FIRST", 1), var("FUZZ_SEEDS", 6), var("FUZZ_STEPS", 800) as usize);
    let mut tried = [0; 5];
    for seed in first..first + seeds {
        let t = play(seed, steps).await;
        tried = std::array::from_fn(|i| tried[i] + t[i]);
    }
    println!("games, doubles, tournament games, long ones, moved: {tried:?}");
    assert!(tried.iter().all(|n| *n > 0), "nothing was tried: {tried:?}");
}
