//! Storage for operations and the economy (see `crate::settings`,
//! `crate::promotions`, `crate::official`, `crate::maintenance`,
//! `crate::auction`, `crate::analytics` and migration 0028): what is kept,
//! and the [`Store`] methods (each back end implements them in its
//! `ops.rs`).

use snook_legend_proto::Rules;

use super::{HourRow, Store, StoreResult, day_of, hour_of};

/// A setting changed from the portal.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SettingRow {
    pub key: String,
    /// JSON.
    pub value: String,
    /// Who changed it last (empty: unknown).
    pub updated_by: String,
    pub updated_at: i64,
}

/// A promotion in the shop, as the staff see it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PromotionRow {
    pub id: i64,
    pub title: String,
    /// "discount" or "featured".
    pub kind: String,
    pub percent: u32,
    pub codes: Vec<String>,
    pub categories: Vec<String>,
    pub starts_at: i64,
    pub ends_at: i64,
    pub created_by: String,
    pub created_at: i64,
    pub cancelled_at: Option<i64>,
}

/// A promotion to schedule (or the new terms of one).
#[derive(Debug, Clone)]
pub struct NewPromotion<'a> {
    pub title: &'a str,
    pub kind: &'a str,
    pub percent: u32,
    pub codes: &'a [String],
    pub categories: &'a [String],
    pub starts_at: i64,
    pub ends_at: i64,
    pub by: i64,
    pub at: i64,
}

/// An official tournament once over (see `crate::official`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OfficialRecord {
    /// Unique per tournament: the same one is kept once.
    pub key: String,
    /// The staff's event it came from (none: the weekly cup).
    pub event_id: Option<i64>,
    pub name: String,
    pub rules: Rules,
    /// "knockout" or "arena".
    pub format: String,
    pub size: u32,
    pub players: u32,
    pub rated: bool,
    pub entry_fee: u32,
    pub prize_pool: i64,
    /// Coins paid to the champion and the runner-up.
    pub prizes: Vec<i64>,
    pub item_prize: String,
    pub champion_id: Option<i64>,
    pub runner_up_id: Option<i64>,
    /// JSON: players, rounds and standings, with the players' ids.
    pub detail: String,
    pub starts_at: i64,
    pub ends_at: i64,
}

/// A maintenance window.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MaintenanceRow {
    pub id: i64,
    pub at: i64,
    pub minutes: u32,
    pub message: String,
    pub created_by: String,
    pub created_at: i64,
    pub cancelled_at: Option<i64>,
    /// The server went down for it at this time.
    pub started_at: Option<i64>,
}

/// An auction, as stored.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct AuctionRow {
    pub id: i64,
    pub code: String,
    pub starts_at: i64,
    pub ends_at: i64,
    pub min_bid: i64,
    pub min_increment: i64,
    pub leader_id: Option<i64>,
    /// The leader's name now (empty: nobody).
    pub leader: String,
    pub bid: i64,
    pub bids: u32,
    pub created_by: String,
    pub created_at: i64,
    pub cancelled_at: Option<i64>,
    /// The winner got the item (or it ended without bids) at this time.
    pub settled_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NewAuction<'a> {
    pub code: &'a str,
    pub starts_at: i64,
    pub ends_at: i64,
    pub min_bid: i64,
    pub min_increment: i64,
    pub by: i64,
    pub at: i64,
}

/// What became of a bid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BidOutcome {
    /// Taken: the coins are held. `outbid`: the leader before (their user
    /// id and bid, given back now); `ends_at`: the end now (later when the
    /// bid came at the last moment).
    Placed {
        outbid: Option<(i64, i64)>,
        ends_at: i64,
    },
    /// Under the least the next bid may be (that least).
    TooLow(i64),
    /// Not open (coming, over, called off) or no such auction.
    NotOpen,
    NotEnoughCoins,
}

/// The daily bonus claimed today: the day in a row and its coins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreakClaim {
    pub day: u32,
    pub coins: i64,
}

/// A supporter in the credits.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SupporterRow {
    pub user_id: i64,
    pub username: String,
    pub country: String,
    /// Their first VIP month (0: not known).
    pub since: i64,
    /// VIP months paid or given.
    pub months: u32,
    pub vip_until: i64,
}

/// Coins moved on one day for one reason (as written in the ledger).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CoinDay {
    pub day: i64,
    pub reason: String,
    pub credited: i64,
    /// Coins taken (a positive number).
    pub debited: i64,
    pub entries: i64,
}

/// An item's sales over a period: bought and given (paid with coins).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ItemSales {
    pub code: String,
    pub sales: i64,
    pub coins: i64,
    pub buyers: i64,
    pub last_at: i64,
}

/// Players of one country.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CountryRow {
    /// Empty: not given.
    pub country: String,
    pub players: i64,
    /// Accounts created in the last 7 days.
    pub new_players: i64,
    /// Accounts seen in the last 7 and 30 days.
    pub active_7d: i64,
    pub active_30d: i64,
}

/// Accounts of one country (their profile's) seen in the last 30 days whose
/// game last ran on one platform.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CountryPlatformRow {
    pub country: String,
    /// [`snook_legend_proto::Platform::code`] (empty: not known).
    pub platform: String,
    pub players: i64,
}

/// Accounts whose game last ran on one platform, installed one way.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PlatformRow {
    /// [`snook_legend_proto::Platform::code`].
    pub platform: String,
    /// [`snook_legend_proto::Channel::code`].
    pub channel: String,
    pub players: i64,
}

/// One game an account has signed in with (migration 0040): a platform and
/// a way of installing it, since when, until when and how often.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ClientRow {
    /// [`snook_legend_proto::Platform::code`].
    pub platform: String,
    /// [`snook_legend_proto::Channel::code`].
    pub channel: String,
    /// The game's version and processor the last time it signed in.
    pub version: String,
    pub arch: String,
    /// The first and the latest sign-in with it.
    pub first_seen: i64,
    pub last_seen: i64,
    pub sign_ins: i64,
}

impl ClientRow {
    /// How many platforms an account's games are on, and in how many ways
    /// they were installed.
    pub(super) fn spread(games: &[ClientRow]) -> (usize, usize) {
        let count = |field: fn(&ClientRow) -> &str| {
            games.iter().map(field).collect::<std::collections::BTreeSet<_>>().len()
        };
        (count(|g| &g.platform), count(|g| &g.channel))
    }
}

/// An account in the staff's list of who plays where: every game it has
/// signed in with.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ClientPlayer {
    pub user_id: i64,
    pub username: String,
    pub country: String,
    /// The first and the latest sign-in with any of its games, and the
    /// sign-ins with all of them.
    pub first_seen: i64,
    pub last_seen: i64,
    pub sign_ins: i64,
    /// Its games, the one that signed in last first.
    pub clients: Vec<ClientRow>,
}

/// The order of the staff's list of who plays where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientSort {
    /// Signed in most recently first.
    #[default]
    LastSeen,
    /// Those on the most platforms first (then installed the most ways).
    Platforms,
    /// The most sign-ins first.
    SignIns,
    Name,
}

impl ClientSort {
    pub fn from_code(code: &str) -> ClientSort {
        match code {
            "platforms" => ClientSort::Platforms,
            "sign_ins" => ClientSort::SignIns,
            "name" => ClientSort::Name,
            _ => ClientSort::LastSeen,
        }
    }
}

/// A search of the staff's list of who plays where: part of a name, a
/// platform and a way of installing the account has signed in with (both
/// given: with that very game), and only those seen in more than one
/// place, in an order.
#[derive(Debug, Clone, Default)]
pub struct ClientSearch {
    pub q: String,
    pub platform: Option<snook_legend_proto::Platform>,
    pub channel: Option<snook_legend_proto::Channel>,
    /// Only accounts that have signed in on two platforms or more.
    pub multi_platform: bool,
    /// Only accounts that have installed the game in two ways or more.
    pub multi_channel: bool,
    pub sort: ClientSort,
}

impl ClientSearch {
    /// Whether an account called `username` with these games is one of
    /// those searched for (the memory store's version of the database's
    /// query).
    pub fn matches(&self, username: &str, clients: &[ClientRow]) -> bool {
        let q = self.q.trim().to_lowercase();
        let played = clients.iter().any(|c| {
            self.platform.is_none_or(|p| c.platform == p.code())
                && self.channel.is_none_or(|ch| c.channel == ch.code())
        });
        let (platforms, channels) = ClientRow::spread(clients);
        (q.is_empty() || username.to_lowercase().contains(&q))
            && played
            && (!self.multi_platform || platforms >= 2)
            && (!self.multi_channel || channels >= 2)
    }
}

/// The staff's list of who plays where, as a whole (whatever is searched
/// for): the accounts (not deleted) with a known game.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClientTotals {
    /// Accounts that have signed in with a game that says its platform.
    pub accounts: i64,
    /// Those that have signed in on two platforms or more.
    pub multi_platform: i64,
    /// Those that have installed the game in two ways or more.
    pub multi_channel: i64,
    /// The accounts of each set of two platforms or more (each account
    /// once, under all its platforms: [`snook_legend_proto::Platform::code`],
    /// in alphabetical order), the most common first.
    pub combinations: Vec<(Vec<String>, i64)>,
}

impl ClientTotals {
    /// The totals of accounts counted by their set of platforms:
    /// (platforms, accounts, those of them installed in two ways or more).
    pub(super) fn of(sets: Vec<(Vec<String>, i64, i64)>) -> ClientTotals {
        let mut totals = ClientTotals::default();
        for (platforms, accounts, multi_channel) in sets {
            totals.accounts += accounts;
            totals.multi_channel += multi_channel;
            if platforms.len() >= 2 {
                totals.multi_platform += accounts;
                totals.combinations.push((platforms, accounts));
            }
        }
        totals.combinations.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        totals
    }
}

/// An account in the staff's list of the most active players over a period
/// of whole days (UTC): what it did in it.
#[derive(Debug, Clone, PartialEq)]
pub struct ActivePlayer {
    pub user_id: i64,
    pub username: String,
    pub country: String,
    pub role: snook_legend_proto::Role,
    /// Games against another player (one against one: casual, rated, a
    /// tournament's, by correspondence) that ended in the period; those of
    /// them that were rated; those of them the account won.
    pub games: i64,
    pub rated_games: i64,
    pub wins: i64,
    /// Days of the period on which the account signed in.
    pub days_active: i64,
    /// Hours of the clock, in the period, in which the account was online
    /// when the server looked (it looks every minute). Zero when the period
    /// starts before what is kept of them (see [`ActivePeriod::first_hour`]).
    pub hours_online: i64,
    /// When the last of those games ended.
    pub last_game_at: Option<i64>,
    /// When the account was last seen (ever, not only in the period).
    pub last_seen: i64,
    /// The platforms ([`snook_legend_proto::Platform::code`], in the
    /// alphabet's order) of the games that signed in during the period.
    pub platforms: Vec<String>,
}

impl ActivePlayer {
    /// The order of the list: the most games first, then the most days,
    /// then the most hours, then seen last (the database's order).
    pub(super) fn order(&self) -> impl Ord + use<> {
        use std::cmp::Reverse;
        (
            Reverse(self.games),
            Reverse(self.days_active),
            Reverse(self.hours_online),
            Reverse(self.last_seen),
            self.user_id,
        )
    }
}

/// The period of the staff's list of the most active players: from a
/// moment on (the first second of a day, UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivePeriod {
    /// Games that ended, and games that signed in, from this second on.
    pub since: i64,
    /// Days from this one on ([`day_of`]).
    pub first_day: i64,
    /// Hours online from this one on ([`hour_of`]); `None` when the period
    /// starts before what is kept of who was online (nobody's are counted).
    pub first_hour: Option<i64>,
}

impl ActivePeriod {
    /// The last `days` days (UTC) up to the one of `now`, today included;
    /// with the hours online only when all of the period's are still kept
    /// (`hours_kept` days of them are).
    pub fn last_days(now: i64, days: i64, hours_kept: i64) -> ActivePeriod {
        let first_day = day_of(now) - (days.max(1) - 1);
        let since = first_day * 86_400;
        ActivePeriod { since, first_day, first_hour: (days <= hours_kept).then(|| hour_of(since)) }
    }
}

/// A VIP member, now or lately.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct VipMember {
    pub user_id: i64,
    pub username: String,
    pub country: String,
    pub vip_until: i64,
    /// VIP months paid through Stripe (the subscription), bought in the
    /// Microsoft Store and given by friends.
    pub stripe_months: i64,
    pub store_months: i64,
    pub gifted_months: i64,
    /// Their first and latest VIP payment or gift (0: none: the staff's).
    pub first_at: i64,
    pub last_at: i64,
    /// They pay with a Stripe subscription (a customer is kept).
    pub subscriber: bool,
}

/// What a CSV export holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    Players,
    Matches,
    Purchases,
    Ledger,
    /// One line per day: active players, games, new accounts, coins.
    Daily,
}

impl Export {
    pub const ALL: [Export; 5] =
        [Export::Players, Export::Matches, Export::Purchases, Export::Ledger, Export::Daily];

    pub fn code(self) -> &'static str {
        match self {
            Export::Players => "players",
            Export::Matches => "matches",
            Export::Purchases => "purchases",
            Export::Ledger => "ledger",
            Export::Daily => "daily",
        }
    }

    pub fn parse(code: &str) -> Option<Export> {
        Export::ALL.into_iter().find(|e| e.code() == code)
    }

    /// The CSV's header.
    pub fn header(self) -> &'static [&'static str] {
        match self {
            Export::Players => &[
                "id",
                "username",
                "country",
                "role",
                "created_at",
                "last_seen",
                "rating_brazilian",
                "games_brazilian",
                "rating_official",
                "games_official",
                "casual_games",
                "xp",
                "coins",
                "vip_until",
                "banned_until",
                "deleted_at",
            ],
            Export::Matches => &[
                "id",
                "ended_at",
                "rules",
                "rated",
                "player0",
                "player1",
                "winner_seat",
                "reason",
                "delta0",
                "delta1",
                "shots",
                "tournament",
            ],
            Export::Purchases => &[
                "id", "at", "user_id", "username", "kind", "coins", "amount", "currency",
                "refunded", "test",
            ],
            Export::Ledger => &["id", "at", "user_id", "username", "delta", "reason", "reference"],
            Export::Daily => &[
                "day",
                "date",
                "active_players",
                "games",
                "new_players",
                "coins_created",
                "coins_spent",
            ],
        }
    }
}

/// The item a ledger entry paid for: `buy {code}` (bought) or
/// `gift {code} to {id}` (given to a friend).
pub fn sold_item(reason: &str) -> Option<&str> {
    let rest = reason.strip_prefix("buy ").or_else(|| reason.strip_prefix("gift "))?;
    let code = rest.split(' ').next()?;
    (!code.is_empty()).then_some(code)
}

/// The daily bonus's coins on day `day` in a row: `base` on the first,
/// `step` more each day after, up to day `days` (see
/// `snook_legend_proto::ops::streak_coins`).
pub fn streak_coins(day: u32, base: i64, step: i64, days: u32) -> i64 {
    let d = day.clamp(1, days.max(1)) as i64;
    base.max(0) + step.max(0) * (d - 1)
}

/// Rows a CSV export reads at a time.
pub const EXPORT_PAGE: u32 = 2000;

impl Store {
    // Live settings.

    pub async fn live_settings(&self) -> StoreResult<Vec<SettingRow>> {
        dispatch!(self, s => s.live_settings())
    }
    /// Sets a setting (`None`: back to its default).
    pub async fn set_live_setting(
        &self,
        key: &str,
        value: Option<&str>,
        by: i64,
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, s => s.set_live_setting(key, value, by, at))
    }

    // Promotions.

    pub async fn add_promotion(&self, p: &NewPromotion<'_>) -> StoreResult<i64> {
        dispatch!(self, s => s.add_promotion(p))
    }
    /// New terms for a promotion not called off; false if there is none.
    pub async fn update_promotion(&self, id: i64, p: &NewPromotion<'_>) -> StoreResult<bool> {
        dispatch!(self, s => s.update_promotion(id, p))
    }
    /// The latest promotions (by their end), newest first.
    pub async fn promotions(&self, limit: u32) -> StoreResult<Vec<PromotionRow>> {
        dispatch!(self, s => s.promotions(limit))
    }
    /// Calls a promotion off; false if it was already.
    pub async fn cancel_promotion(&self, id: i64, at: i64) -> StoreResult<bool> {
        dispatch!(self, s => s.cancel_promotion(id, at))
    }

    // Official tournaments.

    /// Keeps an official tournament once over; its id (None: kept already).
    pub async fn record_official(&self, r: &OfficialRecord) -> StoreResult<Option<i64>> {
        dispatch!(self, s => s.record_official(r))
    }
    /// The latest, newest first.
    pub async fn officials(&self, limit: u32) -> StoreResult<Vec<(i64, OfficialRecord)>> {
        dispatch!(self, s => s.officials(limit))
    }
    pub async fn official(&self, id: i64) -> StoreResult<Option<(i64, OfficialRecord)>> {
        dispatch!(self, s => s.official(id))
    }
    /// Those `user_id` won: (id, name, ended at).
    pub async fn officials_won(&self, user_id: i64) -> StoreResult<Vec<(i64, String, i64)>> {
        dispatch!(self, s => s.officials_won(user_id))
    }

    // Maintenance.

    pub async fn add_maintenance(
        &self,
        at: i64,
        minutes: u32,
        message: &str,
        by: i64,
        created_at: i64,
    ) -> StoreResult<i64> {
        dispatch!(self, s => s.add_maintenance(at, minutes, message, by, created_at))
    }
    /// The latest windows (by their time), newest first.
    pub async fn maintenances(&self, limit: u32) -> StoreResult<Vec<MaintenanceRow>> {
        dispatch!(self, s => s.maintenances(limit))
    }
    /// Calls a window off before it started; false otherwise.
    pub async fn cancel_maintenance(&self, id: i64, at: i64) -> StoreResult<bool> {
        dispatch!(self, s => s.cancel_maintenance(id, at))
    }
    /// Marks a window as started; false when it was already (by this
    /// server or another): only one goes down for it.
    pub async fn start_maintenance(&self, id: i64, at: i64) -> StoreResult<bool> {
        dispatch!(self, s => s.start_maintenance(id, at))
    }

    // Auctions.

    pub async fn add_auction(&self, a: &NewAuction<'_>) -> StoreResult<i64> {
        dispatch!(self, s => s.add_auction(a))
    }
    /// The latest auctions (by their end), newest first.
    pub async fn auctions(&self, limit: u32) -> StoreResult<Vec<AuctionRow>> {
        dispatch!(self, s => s.auctions(limit))
    }
    pub async fn auction(&self, id: i64) -> StoreResult<Option<AuctionRow>> {
        dispatch!(self, s => s.auction(id))
    }
    /// A bid, in one step: the bidder's coins are held, the leader before
    /// gets theirs back, a bid in the last `window` seconds moves the end
    /// `extension` seconds later.
    pub async fn bid(
        &self,
        id: i64,
        user_id: i64,
        amount: i64,
        now: i64,
        window: i64,
        extension: i64,
    ) -> StoreResult<BidOutcome> {
        dispatch!(self, s => s.bid(id, user_id, amount, now, window, extension))
    }
    /// Whether `user_id` has the highest bid in an auction not settled yet.
    pub async fn leads_auction(&self, user_id: i64) -> StoreResult<bool> {
        dispatch!(self, s => s.leads_auction(user_id))
    }
    /// Calls an auction off (not settled yet), giving the leader's coins
    /// back: Some(the leader and bid given back), None when it can't be.
    pub async fn cancel_auction(
        &self,
        id: i64,
        at: i64,
    ) -> StoreResult<Option<Option<(i64, i64)>>> {
        dispatch!(self, s => s.cancel_auction(id, at))
    }
    /// Settles an auction that ended: the winner gets the item, in the same
    /// step. The row as settled (None: not over, or settled already), and
    /// whether the item was given: a winner who has it already (got it
    /// meanwhile) gets the bid back instead.
    pub async fn settle_auction(
        &self,
        id: i64,
        at: i64,
    ) -> StoreResult<Option<(AuctionRow, bool)>> {
        dispatch!(self, s => s.settle_auction(id, at))
    }
    /// The bids made, newest first: (bidder, amount, when).
    pub async fn auction_bids(&self, id: i64, limit: u32) -> StoreResult<Vec<(String, i64, i64)>> {
        dispatch!(self, s => s.auction_bids(id, limit))
    }

    // The daily bonus's streak.

    /// The daily bonus of `day` with its streak, once a day: day 1 brings
    /// `base`, each day in a row `step` more, up to day `days`. None if it
    /// was claimed today already.
    pub async fn claim_daily_streak(
        &self,
        user_id: i64,
        day: i64,
        base: i64,
        step: i64,
        days: u32,
    ) -> StoreResult<Option<StreakClaim>> {
        dispatch!(self, s => s.claim_daily_streak(user_id, day, base, step, days))
    }

    // The supporters' credits.

    pub async fn set_credits(&self, user_id: i64, show: bool, at: i64) -> StoreResult<()> {
        dispatch!(self, s => s.set_credits(user_id, show, at))
    }
    pub async fn in_credits(&self, user_id: i64) -> StoreResult<bool> {
        dispatch!(self, s => s.in_credits(user_id))
    }
    /// Those in the credits (VIP now or before, not banned or deleted),
    /// longest supporters first.
    pub async fn supporters(&self, now: i64) -> StoreResult<Vec<SupporterRow>> {
        dispatch!(self, s => s.supporters(now))
    }

    // Analytics.

    /// Coins moved per day and reason, from day `from` to day `to`.
    pub async fn coin_days(&self, from: i64, to: i64) -> StoreResult<Vec<CoinDay>> {
        dispatch!(self, s => s.coin_days(from, to))
    }
    /// Items bought and given with coins since `since`.
    pub async fn item_sales(&self, since: i64) -> StoreResult<Vec<ItemSales>> {
        dispatch!(self, s => s.item_sales(since))
    }
    /// Players per country of their profile (not deleted): all, new in the
    /// 7 days before `now`, seen in the 7 and the 30 days before it.
    pub async fn countries(&self, now: i64) -> StoreResult<Vec<CountryRow>> {
        dispatch!(self, s => s.countries(now))
    }
    /// The platforms of each country's players seen in the 30 days before
    /// `now` (their game's when they last signed in).
    pub async fn country_platforms(&self, now: i64) -> StoreResult<Vec<CountryPlatformRow>> {
        dispatch!(self, s => s.country_platforms(now))
    }
    /// What a player's game said it runs on as they signed in, at `at`: it
    /// becomes the account's last, and (when it says its platform) one of
    /// the games the account has signed in with, a sign-in more.
    pub async fn record_client(
        &self,
        user_id: i64,
        client: &snook_legend_proto::ClientInfo,
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, s => s.record_client(user_id, client, at))
    }
    /// What a player's game last said it runs on, and when (`None`: never
    /// since 0.14.0).
    pub async fn last_client(
        &self,
        user_id: i64,
    ) -> StoreResult<Option<(snook_legend_proto::ClientInfo, i64)>> {
        dispatch!(self, s => s.last_client(user_id))
    }
    /// Accounts (not deleted) by the platform and channel of their game
    /// when they last signed in, among those signed in since `since`.
    pub async fn platforms(&self, since: i64) -> StoreResult<Vec<PlatformRow>> {
        dispatch!(self, s => s.platforms(since))
    }
    /// Every game an account has signed in with (a platform and a way of
    /// installing it), the one that signed in last first.
    pub async fn client_history(&self, user_id: i64) -> StoreResult<Vec<ClientRow>> {
        dispatch!(self, s => s.client_history(user_id))
    }
    /// A page of the accounts (not deleted) with a known game and every
    /// game each has signed in with, and how many accounts match.
    pub async fn client_players(
        &self,
        search: &ClientSearch,
        offset: u32,
        limit: u32,
    ) -> StoreResult<(Vec<ClientPlayer>, i64)> {
        dispatch!(self, s => s.client_players(search, offset, limit))
    }
    /// How many accounts (not deleted) have a known game, play on more than
    /// one platform, installed it in more than one way, and on which
    /// platforms together.
    pub async fn client_totals(&self) -> StoreResult<ClientTotals> {
        dispatch!(self, s => s.client_totals())
    }
    /// The accounts (not deleted) that finished a game or signed in during
    /// a period, the most active first (`limit` of them), and how many
    /// there are.
    pub async fn active_players(
        &self,
        period: ActivePeriod,
        limit: u32,
    ) -> StoreResult<(Vec<ActivePlayer>, i64)> {
        dispatch!(self, s => s.active_players(period, limit))
    }
    /// Who was online hour by hour since hour `from`, oldest first.
    pub async fn hour_samples(&self, from: i64) -> StoreResult<Vec<HourRow>> {
        dispatch!(self, s => s.hour_samples(from))
    }
    /// VIP members now, and those whose VIP ended since `since`.
    pub async fn vip_members(&self, since: i64) -> StoreResult<Vec<VipMember>> {
        dispatch!(self, s => s.vip_members(since))
    }
    /// A page of a CSV export between `from` and `to` (Unix seconds; a day
    /// for [`Export::Daily`]), after the row `after`: (cursor, fields).
    pub async fn export_page(
        &self,
        kind: Export,
        from: i64,
        to: i64,
        after: i64,
        limit: u32,
    ) -> StoreResult<Vec<(i64, Vec<String>)>> {
        dispatch!(self, s => s.export_page(kind, from, to, after, limit))
    }
}
