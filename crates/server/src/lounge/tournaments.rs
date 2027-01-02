//! Tournaments: knockout brackets and arenas, entry fees and prizes, and the
//! cup the server organises every week.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use snook_legend_proto::{
    ArenaStanding, MAX_NAME_LEN, PlayerInfo, PlayerStatus, Rules, ServerMsg, TournamentFormat,
    TournamentInfo, TournamentState, clean_text,
};

use super::{
    Effect, Game, HOSTLESS_TOURNAMENT, Lounge, Offer, TOO_MANY_PASSWORDS, UNUSABLE_PASSWORD,
    clean_password, ct_eq, player_info, room_password,
};
use crate::now;
use crate::store::{TournamentRecord, User};
use crate::tournament::Bracket;

/// The round number arena games are filed under (they have no bracket).
pub(super) const ARENA_ROUND: usize = usize::MAX;
/// Most players in an arena.
const ARENA_MAX: usize = 64;
/// How long an arena lasts (the weekly cup sets its own).
const ARENA_LENGTH: Duration = Duration::from_secs(30 * 60);
/// The entry fee goes to the prizes: 70% to the champion, 20% to the
/// runner-up; the rest leaves circulation (the house's share, see
/// [`HOUSE_CUT`]: with another cut these shares of what is left stay).
const PRIZE_SHARES: [u32; 2] = [70, 20];
/// The house's share of the entry fees (percent) unless the staff set
/// another (`tournament_house_cut_percent`, see `crate::settings`).
pub const HOUSE_CUT: u32 = 10;
pub const MAX_ENTRY_FEE: u32 = 1000;
/// The champion's share of a prize the house adds (the runner-up has the rest).
const HOUSE_PRIZE_SHARE: u32 = 70;
/// Players a tournament needs for the house's prize to be paid.
const HOUSE_PRIZE_MIN_PLAYERS: usize = 4;
/// The most coins the house may add to a tournament's prizes.
pub const MAX_HOUSE_PRIZE: u32 = 100_000;
/// Seats a knockout the server organises may have (players' own have 4, 8
/// or 16).
pub const KNOCKOUT_SIZES: [u32; 4] = [4, 8, 16, 32];
/// How long an arena may last (minutes).
pub const ARENA_MINUTES: std::ops::RangeInclusive<u32> = 10..=180;
/// The weekly cup opens for sign-up this long before it starts.
const CUP_SIGN_UP: i64 = 2 * 3600;

/// A themed tournament the staff scheduled (an event): organised by the
/// server like the weekly cup, open for sign-up two hours before it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledTournament {
    pub event_id: i64,
    pub name: String,
    pub format: TournamentFormat,
    /// A knockout's seats.
    pub size: u32,
    pub rated: bool,
    pub rules: Rules,
    pub entry_fee: u32,
    pub house_prize: u32,
    pub starts_at: i64,
    /// An arena closes then.
    pub ends_at: i64,
    /// The champion's share of the prizes, percent (the runner-up has the
    /// rest); 0: the usual shares.
    pub champion_share: u32,
    /// An item the champion wins too (shop code; empty: none).
    pub item_prize: String,
}

/// An official tournament (the weekly cup, the staff's) open for sign-up
/// and starting soon: who to remind (see `crate::official`).
#[derive(Debug, Clone, PartialEq)]
pub struct OfficialStart {
    pub id: u64,
    pub name: String,
    pub starts_at: i64,
    /// The accounts signed up (and waiting for a seat).
    pub players: Vec<i64>,
}

/// The weekly cup: an arena organised by the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Cup {
    pub name: String,
    /// Day of the week (0 = Sunday … 6 = Saturday) and local time.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    /// Local time minus UTC, in minutes (Brasília: -180).
    pub utc_offset: i32,
    pub minutes: u32,
    pub entry_fee: u32,
    pub rules: Rules,
    /// An arena (the usual) or a knockout of `size` seats.
    pub format: TournamentFormat,
    pub size: u32,
    /// Coins the house adds to the prizes.
    pub house_prize: u32,
}

impl Cup {
    /// From `SNOOK_LEGEND_CUP`-style text: `sat 20:00` (optionally `60m`, `fee=100`,
    /// `utc-3`, and `official` for a cup under the official rules: the
    /// Brazilian rules otherwise).
    pub fn parse(text: &str) -> Option<Cup> {
        let mut cup = Cup {
            name: "Saturday Cup".into(),
            weekday: 6,
            hour: 20,
            minute: 0,
            utc_offset: -180,
            minutes: 60,
            entry_fee: 0,
            rules: Rules::Brazilian,
            format: TournamentFormat::Arena,
            size: 16,
            house_prize: 0,
        };
        let days = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
        let names = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        let mut any = false;
        for part in text.split_whitespace() {
            let p = part.to_ascii_lowercase();
            if let Some(d) = days.iter().position(|d| p.starts_with(d)) {
                cup.weekday = d as u32;
                cup.name = format!("{} Cup", names[d]);
                any = true;
            } else if let Some((h, m)) = p.split_once(':') {
                cup.hour = h.parse().ok().filter(|h| *h < 24)?;
                cup.minute = m.parse().ok().filter(|m| *m < 60)?;
                any = true;
            } else if let Some(m) = p.strip_suffix('m') {
                cup.minutes = m.parse().ok().filter(|m| (10..=180).contains(m))?;
            } else if let Some(rules) = Rules::parse(&p) {
                cup.rules = rules;
            } else if let Some(f) = p.strip_prefix("fee=") {
                cup.entry_fee = f.parse().ok().filter(|f| *f <= MAX_ENTRY_FEE)?;
            } else {
                let o = p.strip_prefix("utc")?;
                let hours: i32 = if o.is_empty() { 0 } else { o.parse().ok()? };
                cup.utc_offset = hours * 60;
            }
        }
        any.then_some(cup)
    }

    /// The next start at or after `t` (Unix seconds).
    pub fn next_start(&self, t: i64) -> i64 {
        let local = t + self.utc_offset as i64 * 60;
        let day = local.div_euclid(86_400);
        // 1970-01-01 was a Thursday (4).
        let weekday = (day + 4).rem_euclid(7);
        let ahead = (self.weekday as i64 - weekday).rem_euclid(7);
        let at = |d: i64| {
            (day + d) * 86_400 + self.hour as i64 * 3600 + self.minute as i64 * 60
                - self.utc_offset as i64 * 60
        };
        let start = at(ahead);
        if start >= t { start } else { at(ahead + 7) }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct ArenaScore {
    points: u32,
    games: u32,
    streak: u32,
    /// The last opponent (not paired again straight away).
    last: Option<String>,
    /// Free to play since (waiting for an opponent).
    idle_since: Option<Instant>,
}

/// Two players who just met are paired again only after waiting this long
/// (when nobody else is free).
const ARENA_REMATCH_WAIT: Duration = Duration::from_secs(15);
/// Games between the same two players that score in one arena: two friends
/// can't pile up points by playing each other again and again.
const ARENA_PAIR_GAMES: u32 = 2;

pub(super) struct Tournament {
    pub(super) id: u64,
    name: String,
    /// Empty for the server's own cup.
    host: String,
    size: u32,
    rated: bool,
    pub(super) rules: Rules,
    password: Option<String>,
    pub(super) state: TournamentState,
    /// Lower-case usernames, in sign-up order.
    pub(super) players: Vec<String>,
    /// Profiles of the players (for those who go offline).
    profiles: HashMap<String, (User, bool)>,
    pub(super) bracket: Option<Bracket>,
    missing_since: HashMap<String, Instant>,
    /// When it opened for sign-up.
    opened_at: Instant,
    finished_at: Option<Instant>,
    format: TournamentFormat,
    entry_fee: u32,
    /// Who paid the entry fee, with the ledger reference of that payment
    /// (a refund names it, so each payment is given back once, and a player
    /// who joins again after leaving pays and is refunded again).
    paid: HashMap<String, String>,
    /// Full: who is waiting for a seat (VIP members first).
    pub(super) waitlist: Vec<String>,
    /// Coins the house adds to the prizes (a themed tournament of the
    /// staff's), on top of the entry fees.
    house_prize: u32,
    /// Knockout games each player won at the table (not by walkover):
    /// the house's prize is for games played.
    played_wins: HashMap<String, u32>,
    /// Organised by the server: starts by itself at this time.
    starts_at: Option<i64>,
    /// Arena: closes at this time (Unix seconds).
    ends_at: Option<i64>,
    arena: HashMap<String, ArenaScore>,
    /// Arena players who left (they keep their points).
    withdrawn: HashSet<String>,
    champion: Option<String>,
    /// Arena games each pair played (sorted names).
    met: HashMap<(String, String), u32>,
    /// What everyone was last told about it (unchanged: nothing is sent).
    shown: Option<TournamentInfo>,
    /// The house's share of the entry fees, percent (as set when it opened).
    house_cut: u32,
    /// The champion's share of the prizes, percent (0: the usual shares).
    champion_share: u32,
    /// An item the champion wins too (shop code; empty: none).
    item_prize: String,
    /// The staff's event it came from (official tournaments).
    event_id: Option<i64>,
}

#[cfg(test)]
impl Tournament {
    /// `by` goes by for this tournament (see `fuzz.rs`).
    pub(super) fn age(&mut self, by: Duration) {
        let back = |t: &mut Instant| *t = t.checked_sub(by).unwrap();
        back(&mut self.opened_at);
        self.finished_at.iter_mut().for_each(back);
        self.missing_since.values_mut().for_each(back);
        self.arena.values_mut().filter_map(|a| a.idle_since.as_mut()).for_each(back);
        let secs = by.as_secs() as i64;
        self.starts_at.iter_mut().for_each(|t| *t -= secs);
        self.ends_at.iter_mut().for_each(|t| *t -= secs);
    }
}

impl Tournament {
    /// `k`'s rating under the rules of the tournament (when they joined).
    fn rating_of(&self, k: &str) -> i32 {
        self.profiles.get(k).map_or(0, |(u, _)| u.records.get(self.rules).rating)
    }

    /// Whether `k` plays in it or waits for a seat.
    pub(super) fn has_entered(&self, k: &str) -> bool {
        self.players.iter().chain(&self.waitlist).any(|p| p == k)
    }

    /// The fees of the players in it (not of those still waiting for a
    /// seat: theirs are given back).
    fn pot(&self) -> u32 {
        let seated = self.paid.keys().filter(|k| self.players.contains(k)).count();
        self.entry_fee * seated as u32
    }

    /// The prizes as announced: the fees' and the house's.
    fn prizes(&self) -> [u32; 2] {
        let (fees, house) = (self.fee_prizes(), self.house_prizes());
        [fees[0] + house[0], fees[1] + house[1]]
    }

    /// The fees' prizes: what the house's cut leaves, shared 70:20 (the
    /// usual) or as the staff set.
    fn fee_prizes(&self) -> [u32; 2] {
        let pot = self.pot() as u64;
        let kept = 100 - self.house_cut.min(100) as u64;
        if self.champion_share > 0 {
            let pool = pot * kept / 100;
            let champion = pool * self.champion_share.min(100) as u64 / 100;
            return [champion as u32, (pool - champion) as u32];
        }
        PRIZE_SHARES.map(|share| (pot * share as u64 * kept / 9000) as u32)
    }

    /// The house's prize, paid out whole: 70% and 30% (or as the staff set).
    fn house_prizes(&self) -> [u32; 2] {
        let share = if self.champion_share > 0 { self.champion_share } else { HOUSE_PRIZE_SHARE };
        let champion = self.house_prize * share.min(100) / 100;
        [champion, self.house_prize - champion]
    }

    /// The coins to be won as they stand: the fees less the house's cut,
    /// and the house's prize.
    fn prize_pool(&self) -> u64 {
        let kept = 100 - self.house_cut.min(100) as u64;
        self.pot() as u64 * kept / 100 + self.house_prize as u64
    }

    /// `k` earned their share of the house's prize: the tournament had a
    /// real field, and they won a game at the table (a knockout) or scored
    /// in games played (an arena). Two accounts of one person meeting by
    /// walkover earn nothing from the house.
    fn earns_house_prize(&self, k: &str) -> bool {
        self.players.len() >= HOUSE_PRIZE_MIN_PLAYERS
            && match self.format {
                TournamentFormat::Arena => self.arena.get(k).is_some_and(|s| s.points > 0),
                TournamentFormat::Knockout => self.played_wins.get(k).is_some_and(|n| *n > 0),
            }
    }

    /// Arena standings, best first: by points, then (on the same points)
    /// who played before who never did, then fewer games.
    fn standings(&self, rating: impl Fn(&str) -> i32) -> Vec<(String, ArenaScore)> {
        let mut list: Vec<(String, ArenaScore)> =
            self.arena.iter().map(|(k, s)| (k.clone(), s.clone())).collect();
        list.sort_by(|a, b| {
            b.1.points
                .cmp(&a.1.points)
                .then((a.1.games == 0).cmp(&(b.1.games == 0)))
                .then(a.1.games.cmp(&b.1.games))
                .then(rating(&b.0).cmp(&rating(&a.0)))
                .then(a.0.cmp(&b.0))
        });
        list
    }

    fn is_arena(&self) -> bool {
        self.format == TournamentFormat::Arena
    }

    /// An official tournament (the weekly cup, the staff's) just crowned,
    /// as it is kept and told to its players; `paid`: the coins each
    /// account won. None for a player's own tournament.
    fn official(&self, paid: &[(i64, u32)]) -> Option<crate::official::Finished> {
        use crate::official::{Entrant, Finished};
        if !self.host.is_empty() {
            return None;
        }
        let account = |k: &str| self.profiles.get(k).filter(|(_, guest)| !guest).map(|(u, _)| u);
        let id_of = |k: &Option<String>| k.as_deref().and_then(account).map(|u| u.id);
        // Seeds by rating, as the bracket was drawn.
        let mut seeded: Vec<&String> = self.players.iter().collect();
        seeded.sort_by(|a, b| self.rating_of(b).cmp(&self.rating_of(a)).then(a.cmp(b)));
        let players: Vec<Entrant> = seeded
            .iter()
            .enumerate()
            .filter_map(|(i, k)| {
                let u = account(k)?;
                Some(Entrant {
                    user_id: u.id,
                    username: u.username.clone(),
                    country: u.country.clone(),
                    seed: i as u32 + 1,
                })
            })
            .collect();
        let champion = self.bracket.as_ref().and_then(|b| b.champion()).or(self.champion.as_ref());
        let champion_id = champion.and_then(|c| account(c)).map(|u| u.id);
        let mut places: Vec<(i64, u32)> = Vec::new();
        let mut rounds = Vec::new();
        let mut standings = Vec::new();
        let mut runner_up = None;
        if let Some(b) = &self.bracket {
            let n = b.rounds.len();
            for (r, round) in b.rounds.iter().enumerate() {
                let mut row = Vec::new();
                for slot in round {
                    let [a, c] = [id_of(&slot.players[0]), id_of(&slot.players[1])];
                    let winner = slot.winner.and_then(|w| id_of(&slot.players[w]));
                    row.push([a, c, winner]);
                    // The loser's place: second in the final, third in the
                    // semi-finals, fifth in the quarter-finals…
                    if let Some(w) = slot.winner
                        && let Some(loser) = id_of(&slot.players[1 - w])
                    {
                        let place = (1u32 << (n - 1 - r)) + 1;
                        places.push((loser, place));
                        if r + 1 == n {
                            runner_up = Some(loser);
                        }
                    }
                }
                rounds.push(row);
            }
        } else {
            let list = self.standings(|k| self.rating_of(k));
            for (i, (k, score)) in list.iter().enumerate() {
                let Some(u) = account(k) else { continue };
                standings.push((u.id, score.points, score.games, score.streak));
                if score.games > 0 {
                    places.push((u.id, i as u32 + 1));
                }
            }
            runner_up = list
                .iter()
                .filter(|(_, s)| s.games > 0)
                .nth(1)
                .and_then(|(k, _)| account(k))
                .map(|u| u.id);
        }
        if let Some(c) = champion_id {
            places.retain(|(u, _)| *u != c);
            places.insert(0, (c, 1));
        }
        let coins = |user: i64| paid.iter().find(|(u, _)| *u == user).map_or(0, |(_, c)| *c);
        let prizes = [champion_id.map_or(0, coins), runner_up.map_or(0, coins)];
        let ends_at = now();
        Some(Finished {
            lounge_id: self.id,
            event_id: self.event_id,
            name: self.name.clone(),
            rules: self.rules,
            format: self.format,
            size: if self.is_arena() { self.players.len() as u32 } else { self.size },
            rated: self.rated,
            entry_fee: self.entry_fee,
            prize_pool: self.prize_pool(),
            prizes,
            item_prize: self.item_prize.clone(),
            starts_at: self.starts_at.unwrap_or(ends_at),
            ends_at,
            players,
            rounds,
            standings,
            places: places.into_iter().map(|(u, p)| (u, p, coins(u) as i64)).collect(),
            champion: champion_id,
            runner_up,
        })
    }

    /// Still playing (not knocked out, not withdrawn).
    pub(super) fn alive(&self, k: &str) -> bool {
        if !self.players.iter().any(|p| p == k) {
            return false;
        }
        !self.withdrawn.contains(k)
            && (self.is_arena() || self.bracket.as_ref().is_some_and(|b| b.alive(k)))
    }
}

/// What happened to a request to join a tournament.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    In,
    Waiting,
    No,
}

/// What joining a tournament would be (see [`Lounge::join_check`]).
enum Entry {
    /// Already in it: nothing to do.
    Already,
    /// Back in an arena they had left (the fee was paid then).
    Back,
    /// A new player, who pays `fee`.
    New { fee: u32 },
}

impl Lounge {
    pub(super) fn tournament_info(&self, t: &Tournament) -> TournamentInfo {
        let profile = |k: &String| -> PlayerInfo {
            self.info(k).unwrap_or_else(|| {
                let (u, guest) = &t.profiles[k];
                player_info(u, *guest, PlayerStatus::Available, t.rules)
            })
        };
        let display = |k: &str| {
            t.profiles.get(k).map(|(u, _)| u.username.clone()).unwrap_or_else(|| k.to_string())
        };
        let rating = |k: &str| t.rating_of(k);
        TournamentInfo {
            id: t.id,
            name: t.name.clone(),
            host: if t.host.is_empty() {
                snook_legend_proto::GAME_NAME.into()
            } else {
                display(&t.host)
            },
            size: t.size,
            rated: t.rated,
            rules: t.rules,
            private: t.password.is_some(),
            state: t.state,
            players: t.players.iter().map(profile).collect(),
            rounds: t.bracket.as_ref().map(|b| b.to_info(display)).unwrap_or_default(),
            champion: t
                .bracket
                .as_ref()
                .and_then(|b| b.champion())
                .or(t.champion.as_ref())
                .map(|c| display(c)),
            entry_fee: t.entry_fee,
            prizes: t.prizes(),
            starts_at: t.starts_at,
            format: t.format,
            standings: if t.is_arena() {
                t.standings(rating)
                    .into_iter()
                    .map(|(k, s)| ArenaStanding {
                        username: display(&k),
                        points: s.points,
                        games: s.games,
                        streak: s.streak,
                    })
                    .collect()
            } else {
                Vec::new()
            },
            ends_at: t.ends_at,
            prize_pool: t.prize_pool(),
            item_prize: t.item_prize.clone(),
        }
    }

    /// Tells everyone how tournament `id` stands now, if that changed since
    /// they were last told (a running tournament is looked at every tick).
    pub(super) fn broadcast_tournament(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        let info = self.tournament_info(t);
        if t.shown.as_ref() == Some(&info) {
            return;
        }
        self.broadcast(&ServerMsg::TournamentUpdated { tournament: info.clone() });
        if let Some(t) = self.tournaments.get_mut(&id) {
            t.shown = Some(info);
        }
    }

    /// Whether `k` may create this tournament (they are told why not):
    /// checked before an entry fee is taken, and again when it is made.
    pub fn may_create_tournament(
        &mut self,
        k: &str,
        name: &str,
        size: u32,
        password: Option<&str>,
        entry_fee: u32,
        format: TournamentFormat,
    ) -> bool {
        if self.refuse_if_draining(k) {
            return false;
        }
        let Some(s) = self.sessions.get(k) else { return false };
        let nowt = now();
        // Its name is shown to everyone in the lounge.
        if s.user.is_muted(nowt) {
            let mins = (s.user.muted_until.unwrap_or(nowt) - nowt + 59) / 60;
            self.error(k, format!("You are muted for {mins} more minutes."));
            return false;
        }
        if self.chat_off(s) {
            self.error(
                k,
                "A tournament's name is shown to everyone: with your chat off, you can join tournaments but not create one.",
            );
            return false;
        }
        let (guest, vip) = (s.guest, s.look.vip);
        let name = clean_text(name, MAX_NAME_LEN);
        if name.chars().count() < 3 {
            self.error(k, "Give the tournament a name (at least 3 characters).");
            return false;
        }
        // Shown to everyone: the banned words apply as in the chat.
        if let Some(refusal) = self.text_refusal(k, &name) {
            self.refuse(k, snook_legend_proto::moderation::TextPlace::Chat, refusal);
            return false;
        }
        if room_password(password.map(str::to_string)).is_err() {
            self.error(k, UNUSABLE_PASSWORD);
            return false;
        }
        let arena = format == TournamentFormat::Arena;
        if !arena && ![4, 8, 16].contains(&size) {
            self.error(k, "Tournaments have 4, 8 or 16 players.");
            return false;
        }
        if size == 16 && !arena && !vip && !self.settings.lan {
            self.error(k, "16-player tournaments are for VIP members.");
            return false;
        }
        if entry_fee > MAX_ENTRY_FEE {
            self.error(k, "Entry fees go up to 1000 coins.");
            return false;
        }
        if entry_fee > 0 && guest {
            self.error(k, "Guests can't play for coins.");
            return false;
        }
        if self.in_tournament(k).is_some() {
            self.error(k, "You are already in a tournament.");
            return false;
        }
        let open =
            self.tournaments.values().filter(|t| t.state != TournamentState::Finished).count();
        if open >= self.settings.max_open_tournaments {
            self.error(k, "There are too many tournaments right now. Join one!");
            return false;
        }
        true
    }

    /// Creates a tournament; `paid`: the ledger reference of the host's
    /// entry fee, already taken. Returns its id (None: the fee, if taken,
    /// must be given back).
    #[allow(clippy::too_many_arguments)]
    pub fn create_tournament(
        &mut self,
        k: &str,
        name: &str,
        size: u32,
        offer: Offer,
        password: Option<String>,
        entry_fee: u32,
        format: TournamentFormat,
        paid: Option<String>,
    ) -> Option<u64> {
        if !self.may_create_tournament(k, name, size, password.as_deref(), entry_fee, format) {
            return None;
        }
        // Fees are taken by the connection before it gets here.
        if (entry_fee > 0) != paid.is_some() {
            self.error(k, "Entry fees go up to 1000 coins.");
            return None;
        }
        let name = clean_text(name, MAX_NAME_LEN);
        let arena = format == TournamentFormat::Arena;
        let id = self.new_id();
        let s = self.sessions.get(k)?;
        let mut profiles = HashMap::new();
        profiles.insert(k.to_string(), (s.user.clone(), s.guest));
        let t = Tournament {
            id,
            name,
            host: k.to_string(),
            size: if arena { ARENA_MAX as u32 } else { size },
            rated: offer.rated && !s.guest,
            rules: offer.rules,
            password: room_password(password).ok().flatten(),
            state: TournamentState::Registering,
            players: vec![k.to_string()],
            profiles,
            bracket: None,
            missing_since: HashMap::new(),
            opened_at: Instant::now(),
            finished_at: None,
            format,
            entry_fee,
            paid: paid.map(|r| HashMap::from([(k.to_string(), r)])).unwrap_or_default(),
            waitlist: Vec::new(),
            house_prize: 0,
            played_wins: HashMap::new(),
            starts_at: None,
            ends_at: None,
            arena: HashMap::new(),
            withdrawn: HashSet::new(),
            champion: None,
            met: HashMap::new(),
            shown: None,
            house_cut: self.settings.house_cut,
            champion_share: 0,
            item_prize: String::new(),
            event_id: None,
        };
        self.tournaments.insert(id, t);
        // In a tournament: out of the "Play now" queue.
        self.queue_leave(k, false);
        self.broadcast_tournament(id);
        Some(id)
    }

    /// What `k` pays to join tournament `id`, once everything that can be
    /// checked before paying is (they are told what stops them): None if
    /// they can't join, 0 when there is nothing to pay (a free tournament,
    /// or coming back to an arena paid for already).
    pub fn tournament_entry(&mut self, k: &str, id: u64, password: Option<&str>) -> Option<u32> {
        match self.join_check(k, id, password)? {
            Entry::New { fee } => Some(fee),
            Entry::Already | Entry::Back => Some(0),
        }
    }

    /// Whether `k` may join tournament `id` now, and how (errors are sent).
    fn join_check(&mut self, k: &str, id: u64, password: Option<&str>) -> Option<Entry> {
        let Some(t) = self.tournaments.get(&id) else {
            self.error(k, "That tournament no longer exists.");
            return None;
        };
        let running = t.state == TournamentState::Running;
        let late_arena = t.is_arena() && running && t.ends_at.is_some_and(|e| now() < e - 300);
        if t.state != TournamentState::Registering && !late_arena {
            self.error(k, "That tournament has already started.");
            return None;
        }
        if t.players.iter().any(|p| p == k) || t.waitlist.iter().any(|p| p == k) {
            if !t.withdrawn.contains(k) {
                return Some(Entry::Already);
            }
            // Back in the arena, unless they joined another tournament since.
            if self.in_tournament(k).is_some() {
                self.error(k, "You are already in a tournament.");
                return None;
            }
            return Some(Entry::Back);
        }
        let expected = t.password.clone();
        let (rated, fee) = (t.rated, t.entry_fee);
        // A running arena has no waiting list (nobody leaves it to make room).
        let full = running && t.players.len() >= t.size as usize;
        if let Some(expected) = expected {
            if self.password_locked(k, id) {
                self.error(k, TOO_MANY_PASSWORDS);
                return None;
            }
            if !ct_eq(&expected, &clean_password(password.map(str::to_string)).unwrap_or_default())
            {
                self.password_missed(k, id);
                self.error(k, "Wrong tournament password.");
                return None;
            }
        }
        if self.in_tournament(k).is_some() {
            self.error(k, "You are already in a tournament.");
            return None;
        }
        if self.refuse_if_draining(k) {
            return None;
        }
        let guest = self.sessions.get(k)?.guest;
        if rated && guest {
            self.error(k, "Guests can't play rated tournaments.");
            return None;
        }
        if fee > 0 && guest {
            self.error(k, "Guests can't play for coins.");
            return None;
        }
        if full {
            self.error(k, "That tournament is full.");
            return None;
        }
        Some(Entry::New { fee })
    }

    /// Joins a tournament, `paid` with the ledger reference of the entry
    /// fee taken (when there is one). A full one puts the player on its
    /// waiting list; an arena can be joined while it runs. [`Joined::No`]:
    /// the fee, if taken, must be given back.
    pub fn join_tournament(
        &mut self,
        k: &str,
        id: u64,
        password: Option<String>,
        paid: Option<String>,
    ) -> Joined {
        let Some(entry) = self.join_check(k, id, password.as_deref()) else { return Joined::No };
        let fee = match entry {
            Entry::New { fee } => fee,
            Entry::Back if paid.is_none() => {
                let t = self.tournaments.get_mut(&id).expect("checked");
                t.withdrawn.remove(k);
                t.arena.entry(k.to_string()).or_default();
                // Back in a running arena: away from their table, the
                // queue, invitations and the board, as on a first entry.
                self.queue_leave(k, false);
                self.close_table_of(k);
                self.drop_invites_of(k);
                self.drop_seek(k);
                self.withdraw_doubles(k);
                self.announce(k);
                self.broadcast_tournament(id);
                return Joined::In;
            }
            Entry::Back | Entry::Already => return Joined::No,
        };
        if fee > 0 && paid.is_none() {
            self.error(k, "Not enough coins.");
            return Joined::No;
        }
        if fee == 0 && paid.is_some() {
            return Joined::No;
        }
        let Some(s) = self.sessions.get(k) else { return Joined::No };
        let profile = (s.user.clone(), s.guest);
        let t = self.tournaments.get_mut(&id).expect("checked");
        let full = t.players.len() >= t.size as usize;
        t.profiles.insert(k.to_string(), profile);
        if let Some(reference) = paid {
            t.paid.insert(k.to_string(), reference);
        }
        if full {
            t.waitlist.push(k.to_string());
            self.notify(
                k,
                ServerMsg::Notice {
                    text: "The tournament is full: you are on the waiting list.".into(),
                },
            );
            self.broadcast_tournament(id);
            return Joined::Waiting;
        }
        t.players.push(k.to_string());
        let running = t.state == TournamentState::Running;
        if t.is_arena() && running {
            t.arena.entry(k.to_string()).or_default();
        }
        let now_full = !t.is_arena() && t.players.len() >= t.size as usize;
        let official = t.host.is_empty();
        // In a tournament: out of the "Play now" queue and, once it runs,
        // away from their table and invitations too.
        self.queue_leave(k, false);
        if running {
            self.close_table_of(k);
            self.drop_invites_of(k);
            self.drop_seek(k);
            self.withdraw_doubles(k);
            self.announce(k);
        }
        self.broadcast_tournament(id);
        if now_full && !official {
            self.begin_tournament(id);
        }
        Joined::In
    }

    /// Gives back an entry fee (the player left before the start, waited
    /// for a seat in vain, or the tournament was called off).
    fn refund(&mut self, id: u64, k: &str) {
        let Some(t) = self.tournaments.get_mut(&id) else { return };
        let Some(paid_with) = t.paid.remove(k) else { return };
        let Some((user, _)) = t.profiles.get(k) else { return };
        let pay = Effect::Pay {
            user_id: user.id,
            name: user.username.clone(),
            coins: t.entry_fee as i64,
            reason: "refund".into(),
            reference: format!("refund:{paid_with}"),
        };
        self.effect(pay);
    }

    /// The staff call off a tournament that hasn't started (an offensive
    /// name, a mistake): every fee goes back and the players are told.
    /// Returns its name, or why it can't be called off.
    pub fn staff_cancel_tournament(&mut self, id: u64) -> Result<String, &'static str> {
        let Some(t) = self.tournaments.get(&id) else {
            return Err("No such tournament.");
        };
        if t.state != TournamentState::Registering {
            return Err("Only a tournament that hasn't started can be called off.");
        }
        let name = t.name.clone();
        let everyone: Vec<String> = t.players.iter().chain(&t.waitlist).cloned().collect();
        let cup = self.settings.cup.as_ref().is_some_and(|c| c.name == t.name);
        if t.host.is_empty() && cup {
            self.cup_called_off = t.starts_at;
        }
        self.cancel_tournament(id);
        for k in everyone {
            self.notify(
                &k,
                ServerMsg::Notice {
                    text: "The staff called off the tournament you were in.".into(),
                },
            );
        }
        Ok(name)
    }

    /// Removes a tournament that never started (or can't go on), giving
    /// every fee back.
    pub(super) fn cancel_tournament(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        let everyone: Vec<String> = t.paid.keys().cloned().collect();
        for k in everyone {
            self.refund(id, &k);
        }
        self.tournaments.remove(&id);
        self.broadcast(&ServerMsg::TournamentRemoved { id });
    }

    /// A tournament that ends without a champion (nobody played, or nobody
    /// is left for the final): every fee goes back.
    fn end_without_champion(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        let everyone: Vec<String> = t.paid.keys().cloned().collect();
        for k in everyone {
            self.refund(id, &k);
        }
        if let Some(t) = self.tournaments.get_mut(&id) {
            t.state = TournamentState::Finished;
            t.finished_at = Some(Instant::now());
        }
    }

    /// A seat came free before the start: the first VIP member waiting
    /// gets it, else whoever waited longest (not someone who joined another
    /// tournament meanwhile). A tournament full again starts.
    fn promote_waiting(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        if t.state != TournamentState::Registering || t.players.len() >= t.size as usize {
            return;
        }
        let free = |k: &String| self.in_tournament(k).is_none();
        let vip = |k: &String| self.sessions.get(k).is_some_and(|s| s.look.vip);
        let pick = t
            .waitlist
            .iter()
            .position(|k| free(k) && vip(k))
            .or_else(|| t.waitlist.iter().position(free));
        let Some(pick) = pick else { return };
        let t = self.tournaments.get_mut(&id).expect("checked");
        let k = t.waitlist.remove(pick);
        t.players.push(k.clone());
        let now_full = !t.is_arena() && t.players.len() >= t.size as usize;
        let official = t.host.is_empty();
        self.queue_leave(&k, false);
        self.notify(
            &k,
            ServerMsg::Notice { text: "A seat opened: you are in the tournament!".into() },
        );
        if now_full && !official {
            self.begin_tournament(id);
        }
    }

    /// `name` was banned: out of every tournament not over (a game going on
    /// lost, no standing in an arena, no prize, no crown).
    pub fn disqualify(&mut self, name: &str) {
        let k = super::key(name);
        let ids: Vec<u64> = self
            .tournaments
            .values()
            .filter(|t| t.state != TournamentState::Finished)
            .filter(|t| t.players.contains(&k) || t.waitlist.contains(&k))
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.leave_tournament(&k, id);
            if let Some(t) = self.tournaments.get_mut(&id) {
                t.arena.remove(&k);
            }
            self.broadcast_tournament(id);
        }
    }

    pub(super) fn leave_tournament(&mut self, k: &str, id: u64) {
        let Some(t) = self.tournaments.get_mut(&id) else { return };
        if let Some(i) = t.waitlist.iter().position(|p| p == k) {
            t.waitlist.remove(i);
            self.refund(id, k);
            self.broadcast_tournament(id);
            return;
        }
        if !t.players.iter().any(|p| p == k) {
            return;
        }
        match t.state {
            TournamentState::Registering => {
                if t.host == k {
                    self.cancel_tournament(id);
                    return;
                }
                t.players.retain(|p| p != k);
                self.refund(id, k);
                self.promote_waiting(id);
                self.broadcast_tournament(id);
            }
            TournamentState::Running if t.is_arena() => {
                t.withdrawn.insert(k.to_string());
                // Their game of this arena, if one is on, is lost.
                let game = self
                    .rooms
                    .values()
                    .find(|r| {
                        !r.finished
                            && r.keys.iter().any(|p| p == k)
                            && r.tournament.is_some_and(|x| x.0 == id)
                    })
                    .map(|r| r.id);
                if let Some(rid) = game {
                    self.resign_in(rid, k);
                }
                self.broadcast_tournament(id);
            }
            TournamentState::Running => {
                // Withdrawing: lose the current match (or the next one, when
                // the opponent isn't known yet).
                if !t.alive(k) {
                    return;
                }
                t.withdrawn.insert(k.to_string());
                let withdrawn = t.withdrawn.clone();
                let Some(b) = t.bracket.as_mut() else { return };
                let mut room = None;
                for (r, round) in b.rounds.clone().iter().enumerate() {
                    for (i, slot) in round.iter().enumerate() {
                        if slot.winner.is_none()
                            && let Some(seat) =
                                slot.players.iter().position(|p| p.as_deref() == Some(k))
                        {
                            match slot.room {
                                Some(rid) => room = Some((rid, r, i, seat)),
                                // An opponent who withdrew too doesn't go on.
                                None if slot.players[1 - seat]
                                    .as_ref()
                                    .is_some_and(|o| withdrawn.contains(o)) =>
                                {
                                    b.set_no_winner(r, i)
                                }
                                None if slot.players[1 - seat].is_some() => {
                                    b.set_winner(r, i, 1 - seat)
                                }
                                // The opponent isn't known yet: whoever comes
                                // goes through (if nobody does, no one).
                                None => b.withdraw(r, i, seat),
                            }
                        }
                    }
                }
                // The game being played is lost; a game that is no longer
                // there (or not with them in it) can't be resigned: the
                // match is.
                if let Some((rid, r, i, seat)) = room {
                    let playing = self
                        .rooms
                        .get(&rid)
                        .is_some_and(|room| !room.finished && room.keys.iter().any(|p| p == k));
                    if playing {
                        self.resign_in(rid, k);
                        return;
                    }
                    if let Some(b) = self.tournaments.get_mut(&id).and_then(|t| t.bracket.as_mut())
                    {
                        b.set_winner(r, i, 1 - seat);
                    }
                }
                self.tournament_progress(id);
            }
            TournamentState::Finished => {}
        }
    }

    pub(super) fn start_tournament(&mut self, k: &str, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        if t.host != k {
            return self.error(k, "Only the host can start the tournament.");
        }
        if t.state != TournamentState::Registering {
            return;
        }
        if t.players.len() < 2 {
            return self.error(k, "At least two players are needed.");
        }
        self.begin_tournament(id);
    }

    fn begin_tournament(&mut self, id: u64) {
        if self.draining.is_some() {
            return;
        }
        let ratings: HashMap<String, i32> = {
            let Some(t) = self.tournaments.get(&id) else { return };
            t.players
                .iter()
                .map(|p| {
                    let user = self.sessions.get(p).map_or(&t.profiles[p].0, |s| &s.user);
                    (p.clone(), user.records.get(t.rules).rating)
                })
                .collect()
        };
        // Whoever is still waiting for a seat gets the fee back.
        let waiting: Vec<String> =
            self.tournaments.get(&id).map(|t| t.waitlist.clone()).unwrap_or_default();
        for k in &waiting {
            self.refund(id, k);
        }
        let t = self.tournaments.get_mut(&id).expect("checked");
        t.waitlist.clear();
        let mut seeded = t.players.clone();
        seeded.sort_by(|a, b| ratings[b].cmp(&ratings[a]).then(a.cmp(b)));
        if t.is_arena() {
            let length = match (t.starts_at, t.ends_at) {
                (Some(s), Some(e)) => (e - s).max(600),
                _ => ARENA_LENGTH.as_secs() as i64,
            };
            t.ends_at = Some(now() + length);
            for p in &seeded {
                t.arena.entry(p.clone()).or_default();
            }
        } else {
            t.bracket = Some(Bracket::new(&seeded));
        }
        t.state = TournamentState::Running;
        // (How long the host was away while it filled up isn't time they
        // kept an opponent waiting.)
        t.missing_since.clear();
        // Open tables, invitations and places in the queue of the players
        // are withdrawn.
        for p in seeded {
            self.close_table_of(&p);
            self.drop_invites_of(&p);
            self.queue_leave(&p, false);
            self.drop_seek(&p);
            self.withdraw_doubles(&p);
            self.announce(&p);
        }
        self.tournament_progress(id);
    }

    /// A tournament game ended: the bracket or the arena table moves on.
    /// `scores`: an arena game that was played (not a resignation or a
    /// player leaving after a few shots).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tournament_game_over(
        &mut self,
        tid: u64,
        round: usize,
        index: usize,
        keys: &[String; 2],
        winner: usize,
        scores: bool,
    ) {
        let Some(t) = self.tournaments.get_mut(&tid) else { return };
        if round == ARENA_ROUND {
            let (w, l) = (&keys[winner], &keys[1 - winner]);
            let mut pair = [w.clone(), l.clone()];
            pair.sort();
            let [a, b] = pair;
            let met = t.met.entry((a, b)).or_default();
            *met += 1;
            // Points only for games played, and only for the first games
            // of the same two players: nobody piles up points against a
            // friend who resigns at once.
            let counts = scores && *met <= ARENA_PAIR_GAMES;
            for (k, other, won) in [(w, l, true), (l, w, false)] {
                // Disqualified while their last shot rolled: out of the
                // standings, and the end of the game doesn't bring them back.
                if t.withdrawn.contains(k) && !t.arena.contains_key(k) {
                    continue;
                }
                let s = t.arena.entry(k.clone()).or_default();
                s.last = Some(other.clone());
                if !counts {
                    continue;
                }
                s.games += 1;
                if won {
                    // From the third win in a row a win counts double.
                    s.points += if s.streak >= 2 { 4 } else { 2 };
                    s.streak += 1;
                } else {
                    s.streak = 0;
                }
            }
            self.broadcast_tournament(tid);
        } else if let Some(b) = t.bracket.as_mut() {
            let slot = b.rounds[round][index].players.clone();
            let w = &keys[winner];
            if scores {
                *t.played_wins.entry(w.clone()).or_default() += 1;
            }
            let seat = if slot[1].as_deref() == Some(w.as_str()) { 1 } else { 0 };
            b.set_winner(round, index, seat);
        }
        self.tournament_progress(tid);
    }

    /// Starts every game that can be played, gives walkovers to players
    /// whose opponent didn't show up, and crowns the champion.
    pub(super) fn tournament_progress(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        if t.state != TournamentState::Running {
            return;
        }
        if t.is_arena() {
            return self.arena_progress(id);
        }
        let Some(bracket) = t.bracket.as_ref() else { return };
        // Players whose next match is ready while they still look at the
        // end of their last game go back to the lounge after a moment: the
        // bracket doesn't wait on a screen nobody may be looking at.
        let lingering: Vec<String> = bracket
            .playable()
            .into_iter()
            .filter(|&(r, i)| bracket.rounds[r][i].room.is_none())
            .flat_map(|(r, i)| bracket.rounds[r][i].players.clone())
            .flatten()
            .filter(|p| self.done_looking(p))
            .collect();
        for p in lingering {
            self.leave_finished(&p);
        }
        let Some(t) = self.tournaments.get(&id) else { return };
        let Some(bracket) = t.bracket.as_ref() else { return };
        let no_show = self.settings.tournament_no_show;
        let mut starts = Vec::new();
        let mut walkovers = Vec::new();
        let mut closed = Vec::new();
        let mut missing_now = HashMap::new();
        for (r, i) in bracket.playable() {
            let slot = &bracket.rounds[r][i];
            if slot.room.is_some() {
                continue;
            }
            let players = [
                slot.players[0].clone().expect("playable"),
                slot.players[1].clone().expect("playable"),
            ];
            // A player who withdrew loses at once (both: neither goes on).
            match [t.withdrawn.contains(&players[0]), t.withdrawn.contains(&players[1])] {
                [true, false] => {
                    walkovers.push((r, i, 1));
                    continue;
                }
                [false, true] => {
                    walkovers.push((r, i, 0));
                    continue;
                }
                [true, true] => {
                    closed.push((r, i));
                    continue;
                }
                [false, false] => {}
            }
            // Free to play: online and in no game. A player who isn't (gone,
            // or still in another game) for too long loses the match.
            let free = [self.available(&players[0]), self.available(&players[1])];
            if free[0] && free[1] {
                starts.push((r, i, players));
                continue;
            }
            let mut gone = [false, false];
            for seat in 0..2 {
                if !free[seat] {
                    let since =
                        t.missing_since.get(&players[seat]).copied().unwrap_or_else(Instant::now);
                    missing_now.insert(players[seat].clone(), since);
                    gone[seat] = since.elapsed() > no_show;
                }
            }
            // Neither showed up: neither goes on (as when both withdrew).
            match gone {
                [true, false] => walkovers.push((r, i, 1)),
                [false, true] => walkovers.push((r, i, 0)),
                [true, true] => closed.push((r, i)),
                _ => {}
            }
        }
        let t = self.tournaments.get_mut(&id).expect("checked");
        t.missing_since = missing_now;
        let rated = t.rated;
        if let Some(b) = t.bracket.as_mut() {
            for (r, i, seat) in walkovers {
                b.set_winner(r, i, seat);
            }
            for (r, i) in closed {
                b.set_no_winner(r, i);
            }
        }
        if self.draining.is_none() {
            for (r, i, players) in starts {
                let room_id = self.new_id();
                if let Some(b) = self.tournaments.get_mut(&id).and_then(|t| t.bracket.as_mut()) {
                    b.rounds[r][i].room = Some(room_id);
                }
                self.tournament_room(room_id, players, rated, (id, r, i));
            }
        }
        let t = self.tournaments.get(&id).expect("checked");
        let champion = t.bracket.as_ref().and_then(|b| b.champion()).cloned();
        if let Some(champion) = champion {
            // The runner-up lost the final.
            let runner_up = t.bracket.as_ref().and_then(|b| {
                let last = b.rounds.last()?.first()?;
                let w = last.winner?;
                last.players[1 - w].clone()
            });
            self.crown(id, champion, runner_up);
        } else if t.bracket.as_ref().is_some_and(|b| b.closed()) {
            self.end_without_champion(id);
        }
        self.broadcast_tournament(id);
    }

    /// Whether `k` is still looking at the end of a game that finished a
    /// while ago (see [`super::Settings::tournament_pause`]).
    fn done_looking(&self, k: &str) -> bool {
        let pause = self.settings.tournament_pause;
        self.room_of(k).is_some_and(|r| r.ended.is_some_and(|e| e.elapsed() >= pause))
    }

    /// A knockout game was dropped (both players gone): its match is open
    /// again, and the rule for players who don't show up decides it.
    pub(super) fn tournament_room_gone(&mut self, tid: u64, round: usize, index: usize, room: u64) {
        if round == ARENA_ROUND {
            return;
        }
        let slot = self
            .tournaments
            .get_mut(&tid)
            .and_then(|t| t.bracket.as_mut())
            .and_then(|b| b.rounds.get_mut(round))
            .and_then(|r| r.get_mut(index));
        if let Some(slot) = slot
            && slot.room == Some(room)
        {
            slot.room = None;
        }
        self.tournament_progress(tid);
    }

    fn tournament_room(
        &mut self,
        room_id: u64,
        players: [String; 2],
        rated: bool,
        at: (u64, usize, usize),
    ) {
        let users =
            [self.sessions[&players[0]].user.clone(), self.sessions[&players[1]].user.clone()];
        let guests = [self.sessions[&players[0]].guest, self.sessions[&players[1]].guest];
        for p in &players {
            self.drop_invites_of(p);
            self.close_table_of(p);
            self.queue_leave(p, false);
        }
        let Some(t) = self.tournaments.get(&at.0) else { return };
        // A private tournament's games stay off the lounge's TV.
        let (rules, private) = (t.rules, t.password.is_some());
        let rating = |u: &User| u.records.get(rules).rating;
        let host = players[if rating(&users[0]) >= rating(&users[1]) { 0 } else { 1 }].clone();
        let look = self.table_look_of(&host);
        let breaker = self.first_breaker(&players, rules);
        let game = Game { seed: rand::random(), breaker, rules };
        self.create_room(
            room_id,
            players,
            users,
            guests,
            rated,
            game,
            Some(at),
            look,
            private,
            None,
        );
    }

    /// Arena: pairs the players who are free (closest points, then rating;
    /// not the same opponent twice in a row) until the time is up, then
    /// crowns the best.
    fn arena_progress(&mut self, id: u64) {
        let Some(t) = self.tournaments.get(&id) else { return };
        let open = t.ends_at.is_some_and(|e| now() < e);
        if open && self.draining.is_none() {
            let nowi = Instant::now();
            // Not one who is away from the game, or waiting after leaving a
            // game (one idled out, say): paired, they would only leave the
            // next one too.
            let is_free = |p: &String| {
                !t.withdrawn.contains(p)
                    && self.available(p)
                    && !self.sessions.get(p).is_some_and(|s| s.away)
                    && self.abandon_cooldown(p).is_none()
            };
            let free_now: Vec<String> = t.players.iter().filter(|p| is_free(p)).cloned().collect();
            let t = self.tournaments.get_mut(&id).expect("checked");
            for (k, score) in t.arena.iter_mut() {
                if free_now.contains(k) {
                    score.idle_since.get_or_insert(nowi);
                } else {
                    score.idle_since = None;
                }
            }
            let t = &self.tournaments[&id];
            let waited = |k: &str| {
                t.arena
                    .get(k)
                    .and_then(|s| s.idle_since)
                    .is_some_and(|i| nowi - i >= ARENA_REMATCH_WAIT)
            };
            let mut free: Vec<(String, u32, i32, Option<String>)> = free_now
                .iter()
                .map(|p| {
                    let s = t.arena.get(p).cloned().unwrap_or_default();
                    let rating = self.sessions[p].user.records.get(t.rules).rating;
                    (p.clone(), s.points, rating, s.last)
                })
                .collect();
            free.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
            let rated = t.rated;
            let mut pairs = Vec::new();
            while free.len() >= 2 {
                let a = free.remove(0);
                // The nearest who isn't the last opponent; the last one only
                // after both waited a while.
                // Never two players one of whom blocked the other.
                let pick = free.iter().position(|b| {
                    (a.3.as_deref() != Some(b.0.as_str()) || (waited(&a.0) && waited(&b.0)))
                        && !self.blocks(&a.0, &b.0)
                        && !self.blocks(&b.0, &a.0)
                });
                let Some(pick) = pick else { continue };
                let b = free.remove(pick);
                pairs.push([a.0, b.0]);
            }
            for players in pairs {
                let room_id = self.new_id();
                self.tournament_room(room_id, players, rated, (id, ARENA_ROUND, 0));
            }
            return;
        }
        if open {
            return;
        }
        // Time is up: wait for the games still on, then crown the best.
        let playing =
            self.rooms.values().any(|r| !r.finished && r.tournament.is_some_and(|x| x.0 == id));
        if playing {
            return;
        }
        let t = &self.tournaments[&id];
        let rating = |k: &str| t.rating_of(k);
        let standings = t.standings(rating);
        // The best two who played (one who never did is no runner-up).
        let mut played = standings.iter().filter(|(_, s)| s.games > 0).map(|(k, _)| k.clone());
        let champion = played.next();
        let runner_up = played.next();
        match champion {
            Some(c) => self.crown(id, c, runner_up),
            // Nobody played: no champion, fees back.
            None => self.end_without_champion(id),
        }
        self.broadcast_tournament(id);
    }

    /// The tournament is over: prizes, the record and the announcement.
    fn crown(&mut self, id: u64, champion: String, runner_up: Option<String>) {
        let Some(t) = self.tournaments.get_mut(&id) else { return };
        if t.state == TournamentState::Finished {
            return;
        }
        t.state = TournamentState::Finished;
        t.finished_at = Some(Instant::now());
        t.champion = Some(champion.clone());
        // A player's tournament has a name its host wrote: not a line for
        // the lounge's chat (no one's to block, and read by players with
        // their chat off). The server's cups and the staff's events are.
        let announced = t.host.is_empty();
        let (fees, house) = (t.fee_prizes(), t.house_prizes());
        let mut paid_out = Vec::new();
        for (place, k) in [Some(champion.clone()), runner_up].into_iter().enumerate() {
            let Some(k) = k else { continue };
            let coins = fees[place] + if t.earns_house_prize(&k) { house[place] } else { 0 };
            let Some((user, guest)) = t.profiles.get(&k) else { continue };
            if coins == 0 || *guest {
                continue;
            }
            paid_out.push((user.id, user.username.clone(), coins));
        }
        let players: Vec<i64> = t
            .players
            .iter()
            .filter_map(|p| t.profiles.get(p))
            .filter(|(_, guest)| !guest)
            .map(|(u, _)| u.id)
            .collect();
        let record = TournamentRecord {
            name: t.name.clone(),
            host: t.profiles.get(&t.host).filter(|(_, g)| !g).map(|(u, _)| u.id),
            size: t.size,
            rated: t.rated,
            winner: t.profiles.get(&champion).filter(|(_, g)| !g).map(|(u, _)| u.id),
            players,
            finished_at: now(),
            entry_fee: t.entry_fee,
            prizes: paid_out
                .iter()
                .map(|(_, n, c)| format!("{n}:{c}"))
                .collect::<Vec<_>>()
                .join(", "),
            lounge_id: Some(id as i64),
        };
        let name = t.name.clone();
        let display =
            t.profiles.get(&champion).map(|(u, _)| u.username.clone()).unwrap_or(champion);
        // Whoever still waited for a seat gets the fee back.
        let waiting = t.waitlist.clone();
        for k in waiting {
            self.refund(id, &k);
        }
        let paid: Vec<(i64, u32)> = paid_out.iter().map(|(id, _, c)| (*id, *c)).collect();
        for (user_id, username, coins) in paid_out {
            self.effect(Effect::Pay {
                user_id,
                name: username,
                coins: coins as i64,
                reason: "prize".into(),
                reference: format!("prize:tour:{id}:{user_id}"),
            });
        }
        if !record.players.is_empty() {
            self.effect(Effect::RecordTournament(record));
        }
        if let Some(official) = self.tournaments.get(&id).and_then(|t| t.official(&paid)) {
            self.effect(Effect::RecordOfficial(Box::new(official)));
        }
        if announced {
            self.announce_text(&format!("{display} won the tournament \u{201c}{name}\u{201d}!"));
        }
    }

    /// Called by the ticker: running tournaments move on, tournaments
    /// whose host left are dropped, the weekly cup opens and starts.
    pub(super) fn tournaments_tick(&mut self, nowi: Instant) {
        let running: Vec<u64> = self
            .tournaments
            .values()
            .filter(|t| t.state == TournamentState::Running)
            .map(|t| t.id)
            .collect();
        for id in running {
            self.tournament_progress(id);
        }
        let t_now = now();
        // The server's cup starts by itself.
        let due: Vec<u64> = self
            .tournaments
            .values()
            .filter(|t| t.state == TournamentState::Registering)
            .filter(|t| t.starts_at.is_some_and(|s| t_now >= s))
            .map(|t| t.id)
            .collect();
        for id in due {
            if self.tournaments[&id].players.len() >= 2 {
                self.begin_tournament(id);
            } else {
                // The weekly cup, or one of the staff's events.
                let name = self.tournaments[&id].name.clone();
                self.cancel_tournament(id);
                self.announce_text(&format!(
                    "The {name} was called off: not enough players signed up."
                ));
            }
        }
        // Tournaments still taking names whose host went away and stayed away.
        let mut expired: Vec<u64> = Vec::new();
        for t in self.tournaments.values_mut() {
            if t.state != TournamentState::Registering || t.host.is_empty() {
                continue;
            }
            if nowi.duration_since(t.opened_at) > super::STALE_REGISTRATION {
                expired.push(t.id);
                continue;
            }
            if self.sessions.contains_key(&t.host) {
                t.missing_since.remove(&t.host);
            } else {
                let since = *t.missing_since.entry(t.host.clone()).or_insert(nowi);
                if nowi.duration_since(since) > HOSTLESS_TOURNAMENT {
                    expired.push(t.id);
                }
            }
        }
        for id in expired {
            self.cancel_tournament(id);
        }
        let old: Vec<u64> = self
            .tournaments
            .values()
            .filter(|t| t.finished_at.is_some_and(|f| f.elapsed() > Duration::from_secs(600)))
            .map(|t| t.id)
            .collect();
        for id in old {
            self.tournaments.remove(&id);
            self.broadcast(&ServerMsg::TournamentRemoved { id });
        }
        self.schedule_cup(t_now);
        self.schedule_events(t_now);
    }

    /// The official tournaments (the weekly cup, the staff's) open for
    /// sign-up that start by `until`, with who signed up: they are reminded.
    pub fn official_starting(&self, until: i64) -> Vec<OfficialStart> {
        self.tournaments
            .values()
            .filter(|t| t.host.is_empty() && t.state == TournamentState::Registering)
            .filter(|t| t.starts_at.is_some_and(|s| s <= until))
            .map(|t| OfficialStart {
                id: t.id,
                name: t.name.clone(),
                starts_at: t.starts_at.unwrap_or_default(),
                players: t
                    .players
                    .iter()
                    .chain(&t.waitlist)
                    .filter_map(|k| t.profiles.get(k))
                    .filter(|(_, guest)| !guest)
                    .map(|(u, _)| u.id)
                    .collect(),
            })
            .collect()
    }

    /// The staff's themed tournaments (see `crate::events`): what the server
    /// will organise. One called off (or gone) before it started is called
    /// off here too, every fee back.
    pub fn set_scheduled_tournaments(&mut self, list: Vec<ScheduledTournament>, cancelled: &[i64]) {
        let gone: Vec<(i64, u64)> = self
            .event_tournaments
            .iter()
            .filter(|(event, _)| !list.iter().any(|s| s.event_id == **event))
            .map(|(e, t)| (*e, *t))
            .collect();
        for (event, id) in gone {
            self.event_tournaments.remove(&event);
            match self.tournaments.get_mut(&id) {
                Some(t) if t.state == TournamentState::Registering => {
                    let _ = self.staff_cancel_tournament(id);
                }
                // Started: it plays on, without the house's prize (only
                // when the event was called off; one simply over keeps it).
                Some(t) if t.state == TournamentState::Running && cancelled.contains(&event) => {
                    t.house_prize = 0;
                    self.broadcast_tournament(id);
                }
                _ => {}
            }
        }
        self.scheduled_tournaments = list;
        self.schedule_events(now());
    }

    /// Opens the staff's themed tournaments for sign-up when they are near,
    /// as the weekly cup.
    fn schedule_events(&mut self, t: i64) {
        if self.draining.is_some() || self.settings.lan {
            return;
        }
        let due: Vec<ScheduledTournament> = self
            .scheduled_tournaments
            .iter()
            .filter(|s| s.starts_at > t && s.starts_at - t <= CUP_SIGN_UP)
            .filter(|s| !self.event_tournaments.contains_key(&s.event_id))
            .cloned()
            .collect();
        for s in due {
            let id = self.new_id();
            let arena = s.format == TournamentFormat::Arena;
            self.tournaments.insert(
                id,
                Tournament {
                    id,
                    name: s.name.clone(),
                    host: String::new(),
                    size: if arena { ARENA_MAX as u32 } else { s.size },
                    rated: s.rated,
                    rules: s.rules,
                    password: None,
                    state: TournamentState::Registering,
                    players: Vec::new(),
                    profiles: HashMap::new(),
                    bracket: None,
                    missing_since: HashMap::new(),
                    opened_at: Instant::now(),
                    finished_at: None,
                    format: s.format,
                    entry_fee: s.entry_fee,
                    paid: HashMap::new(),
                    waitlist: Vec::new(),
                    house_prize: s.house_prize,
                    played_wins: HashMap::new(),
                    starts_at: Some(s.starts_at),
                    ends_at: arena.then_some(s.ends_at),
                    arena: HashMap::new(),
                    withdrawn: HashSet::new(),
                    champion: None,
                    met: HashMap::new(),
                    shown: None,
                    house_cut: self.settings.house_cut,
                    champion_share: s.champion_share,
                    item_prize: s.item_prize.clone(),
                    event_id: Some(s.event_id),
                },
            );
            self.event_tournaments.insert(s.event_id, id);
            self.announce_text(&format!(
                "The {} is open for sign-up: it starts soon in Tournaments.",
                s.name
            ));
            self.broadcast_tournament(id);
        }
    }

    /// Opens the weekly cup for sign-up when it is near.
    fn schedule_cup(&mut self, t: i64) {
        let Some(cup) = self.settings.cup.clone() else { return };
        if self.draining.is_some() || self.settings.lan {
            return;
        }
        // The next start after this second: the cup of this very second
        // was started (or called off) already, and is not made again.
        let start = cup.next_start(t + 1);
        if start - t > CUP_SIGN_UP || self.cup_called_off == Some(start) {
            return;
        }
        if self
            .tournaments
            .values()
            .any(|x| x.host.is_empty() && x.starts_at == Some(start) && x.name == cup.name)
        {
            return;
        }
        let id = self.new_id();
        let end = start + cup.minutes as i64 * 60;
        let arena = cup.format == TournamentFormat::Arena;
        self.tournaments.insert(
            id,
            Tournament {
                id,
                name: cup.name.clone(),
                host: String::new(),
                size: if arena { ARENA_MAX as u32 } else { cup.size },
                rated: true,
                rules: cup.rules,
                password: None,
                state: TournamentState::Registering,
                players: Vec::new(),
                profiles: HashMap::new(),
                bracket: None,
                missing_since: HashMap::new(),
                opened_at: Instant::now(),
                finished_at: None,
                format: cup.format,
                entry_fee: cup.entry_fee,
                paid: HashMap::new(),
                waitlist: Vec::new(),
                house_prize: cup.house_prize,
                played_wins: HashMap::new(),
                starts_at: Some(start),
                ends_at: arena.then_some(end),
                arena: HashMap::new(),
                withdrawn: HashSet::new(),
                champion: None,
                met: HashMap::new(),
                shown: None,
                house_cut: self.settings.house_cut,
                champion_share: 0,
                item_prize: String::new(),
                event_id: None,
            },
        );
        self.announce_text(&format!(
            "The {} is open for sign-up: it starts soon in Tournaments.",
            cup.name
        ));
        self.broadcast_tournament(id);
    }
}

#[cfg(test)]
mod tests {
    use super::Cup;
    use crate::lounge::{Lounge, Settings};

    /// The weekly cup nobody signed up for is called off once: it is not
    /// made again (and called off again) in the very second it was due.
    #[test]
    fn a_cup_called_off_is_not_made_again() {
        let cup = Cup::parse("sat 20:00").unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut l = Lounge::new(Settings { cup: Some(cup.clone()), ..Settings::default() }, tx);
        let start = cup.next_start(1_794_484_800);
        l.schedule_cup(start - 60);
        let id = *l.tournaments.keys().next().expect("open for sign-up");
        l.cancel_tournament(id);
        l.schedule_cup(start);
        assert!(l.tournaments.is_empty());
    }

    /// The staff call the cup off hours before its start: it is not opened
    /// again a minute later (the next week's is).
    #[test]
    fn a_cup_the_staff_called_off_stays_off() {
        let cup = Cup::parse("sat 20:00").unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut l = Lounge::new(Settings { cup: Some(cup.clone()), ..Settings::default() }, tx);
        let start = cup.next_start(1_794_484_800);
        l.schedule_cup(start - 3600);
        let id = *l.tournaments.keys().next().expect("open for sign-up");
        assert!(l.staff_cancel_tournament(id).is_ok());
        l.schedule_cup(start - 3540);
        assert!(l.tournaments.is_empty(), "not opened again");
        l.schedule_cup(start + 7 * 86_400 - 3600);
        assert_eq!(l.tournaments.len(), 1, "next week's opens");
    }

    /// A knockout of the house's, running, with players p0, p1…
    fn knockout(n: usize) -> super::Tournament {
        use super::*;
        Tournament {
            id: 1,
            name: "Event".into(),
            host: String::new(),
            size: 8,
            rated: false,
            rules: Rules::Brazilian,
            password: None,
            state: TournamentState::Running,
            players: (0..n).map(|i| format!("p{i}")).collect(),
            profiles: HashMap::new(),
            bracket: None,
            missing_since: HashMap::new(),
            opened_at: Instant::now(),
            finished_at: None,
            format: TournamentFormat::Knockout,
            entry_fee: 0,
            paid: HashMap::new(),
            waitlist: Vec::new(),
            house_prize: 1000,
            played_wins: HashMap::new(),
            starts_at: None,
            ends_at: None,
            arena: HashMap::new(),
            withdrawn: HashSet::new(),
            champion: None,
            met: HashMap::new(),
            shown: None,
            house_cut: HOUSE_CUT,
            champion_share: 0,
            item_prize: String::new(),
            event_id: None,
        }
    }

    /// A player disqualified while their last shot rolled stays out of the
    /// arena's standings when the game ends; one who only withdrew stays in.
    #[tokio::test]
    async fn the_disqualified_stay_out_of_the_standings() {
        use super::*;
        let store = crate::store::Store::memory();
        let mut users = Vec::new();
        for username in ["p0", "p1", "p2"] {
            let new = crate::store::NewUser {
                username,
                password_hash: "x",
                country: "BR",
                rating: 1200,
                role: snook_legend_proto::Role::Player,
                ip: "127.0.0.1",
                minor: Some(false),
            };
            users.push(store.create_user(&new).await.unwrap().unwrap());
        }
        for disqualified in [true, false] {
            let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
            let mut l = Lounge::new(Settings::default(), tx);
            let mut t = knockout(3);
            t.format = TournamentFormat::Arena;
            t.withdrawn.insert("p1".into());
            for u in &users {
                t.profiles.insert(u.username.clone(), (u.clone(), false));
                t.arena.insert(u.username.clone(), ArenaScore::default());
            }
            if disqualified {
                t.arena.remove("p1");
            }
            l.tournaments.insert(1, t);
            l.tournament_game_over(1, ARENA_ROUND, 0, &["p0".into(), "p1".into()], 0, true);
            let arena = &l.tournaments[&1].arena;
            assert_eq!(arena.contains_key("p1"), !disqualified);
            assert_eq!((arena["p0"].points, arena["p0"].games), (2, 1));
        }
    }

    /// The house's prize goes to a real field's players who won at the
    /// table: not to four names of whom only two played, nor to a walkover.
    #[test]
    fn the_house_prize_is_earned_at_the_table() {
        use super::*;
        assert_eq!(knockout(4).house_prizes(), [700, 300]);
        let mut t = knockout(4);
        assert!(!t.earns_house_prize("p0"), "won nothing at the table");
        t.played_wins.insert("p0".into(), 1);
        assert!(t.earns_house_prize("p0"));
        let mut small = knockout(HOUSE_PRIZE_MIN_PLAYERS - 1);
        small.played_wins.insert("p0".into(), 2);
        assert!(!small.earns_house_prize("p0"), "too few players");
        let mut arena = knockout(6);
        arena.format = TournamentFormat::Arena;
        arena.arena.insert("p1".into(), ArenaScore { points: 3, ..Default::default() });
        arena.arena.insert("p2".into(), ArenaScore::default());
        assert!(arena.earns_house_prize("p1") && !arena.earns_house_prize("p2"));
    }

    /// The entry fees less the house's cut make the prizes: the usual 70:20
    /// of the fees with the usual cut, the staff's split of what is left
    /// otherwise; the pool shown is what the cut leaves plus the house's.
    #[test]
    fn prizes_follow_the_cut_and_the_split() {
        use super::*;
        let mut t = Tournament {
            id: 1,
            name: "Cup".into(),
            host: String::new(),
            size: 8,
            rated: true,
            rules: Rules::Official,
            password: None,
            state: TournamentState::Registering,
            players: (0..10).map(|i| format!("p{i}")).collect(),
            profiles: HashMap::new(),
            bracket: None,
            missing_since: HashMap::new(),
            opened_at: Instant::now(),
            finished_at: None,
            format: TournamentFormat::Knockout,
            entry_fee: 100,
            paid: (0..10).map(|i| (format!("p{i}"), format!("ref{i}"))).collect(),
            waitlist: Vec::new(),
            house_prize: 0,
            played_wins: HashMap::new(),
            starts_at: None,
            ends_at: None,
            arena: HashMap::new(),
            withdrawn: HashSet::new(),
            champion: None,
            met: HashMap::new(),
            shown: None,
            house_cut: HOUSE_CUT,
            champion_share: 0,
            item_prize: String::new(),
            event_id: None,
        };
        assert_eq!(t.fee_prizes(), [700, 200]);
        assert_eq!(t.prize_pool(), 900);
        t.house_cut = 20;
        assert_eq!(t.fee_prizes(), [622, 177], "70:20 of what an 80% pool holds");
        assert_eq!(t.prize_pool(), 800);
        t.champion_share = 70;
        t.house_prize = 1000;
        assert_eq!(t.fee_prizes(), [560, 240]);
        assert_eq!(t.house_prizes(), [700, 300]);
        assert_eq!(t.prize_pool(), 1800);
        t.house_cut = 0;
        assert_eq!(t.prize_pool(), 2000, "no cut: every fee is a prize");
    }

    #[test]
    fn cup_schedule() {
        let cup = Cup::parse("sat 20:00").unwrap();
        assert_eq!((cup.weekday, cup.hour, cup.minute, cup.utc_offset), (6, 20, 0, -180));
        // Thursday 2026-11-12 12:00 UTC → Saturday 2026-11-14 20:00 in Brasília (23:00 UTC).
        let t = 1_762_948_800 + 365 * 86_400; // 2026-11-12 12:00 UTC
        let start = cup.next_start(t);
        assert_eq!(start - t, 2 * 86_400 + 11 * 3600);
        // Right after it starts, the next one is a week later.
        assert_eq!(cup.next_start(start + 1), start + 7 * 86_400);
        assert_eq!(cup.next_start(start), start);
        let other = Cup::parse("wed 21:30 45m fee=50 utc+1").unwrap();
        assert_eq!(
            (other.weekday, other.minutes, other.entry_fee, other.utc_offset),
            (3, 45, 50, 60)
        );
        assert!(Cup::parse("whenever").is_none());
    }
}
