//! The achievement catalogue, shared by the server (which unlocks them) and
//! the game (which shows them).

use serde::{Deserialize, Serialize};

/// Lifetime numbers of an account, used for achievements and profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats {
    /// Rated games.
    pub games: u32,
    /// Rated wins.
    pub wins: u32,
    /// Rated wins by legally pocketing the 8-ball.
    pub eight_wins: u32,
    pub casual_games: u32,
    pub peak_rating: i32,
    /// Current run of rated wins.
    pub streak: u32,
    pub best_streak: u32,
    /// Games won from the break without the opponent getting a turn.
    pub runouts: u32,
    /// Games won before the opponent pocketed a single ball of their group.
    pub shutouts: u32,
    pub friends: u32,
    pub tournaments_played: u32,
    pub tournaments_won: u32,
    /// Days since the account was created.
    pub account_days: u32,
    /// The date of a rated win just recorded, as month * 100 + day, UTC
    /// (0: none): event achievements need a rated win during the event.
    #[serde(default)]
    pub today: u16,
}

/// Which number an achievement looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Games,
    Wins,
    EightWins,
    CasualGames,
    PeakRating,
    BestStreak,
    Runouts,
    Shutouts,
    Friends,
    TournamentsPlayed,
    TournamentsWon,
    AccountDays,
    /// 1 while today (month * 100 + day) is in this range, both ends
    /// included; a range that wraps (Dec–Jan) works.
    Season(u16, u16),
    /// Never from numbers: the server awards it for a feat it has checked
    /// (beating the computer ladder).
    Awarded,
}

impl Stat {
    /// Event achievements are unlocked by being there, not by numbers.
    pub fn is_event(self) -> bool {
        matches!(self, Stat::Season(..))
    }
}

impl Stats {
    pub fn get(&self, stat: Stat) -> i64 {
        match stat {
            Stat::Games => self.games as i64,
            Stat::Wins => self.wins as i64,
            Stat::EightWins => self.eight_wins as i64,
            Stat::CasualGames => self.casual_games as i64,
            Stat::PeakRating => self.peak_rating as i64,
            Stat::BestStreak => self.best_streak as i64,
            Stat::Runouts => self.runouts as i64,
            Stat::Shutouts => self.shutouts as i64,
            Stat::Friends => self.friends as i64,
            Stat::TournamentsPlayed => self.tournaments_played as i64,
            Stat::TournamentsWon => self.tournaments_won as i64,
            Stat::AccountDays => self.account_days as i64,
            Stat::Season(from, to) => {
                let d = self.today;
                let inside = if from <= to { d >= from && d <= to } else { d >= from || d <= to };
                (d != 0 && inside) as i64
            }
            Stat::Awarded => 0,
        }
    }

    /// Codes of every achievement these numbers have earned.
    pub fn earned(&self) -> impl Iterator<Item = &'static str> + '_ {
        ACHIEVEMENTS.iter().filter(|a| self.get(a.stat) >= a.goal).map(|a| a.code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Achievement {
    pub code: &'static str,
    /// English title and description (translated by the game).
    pub title: &'static str,
    pub description: &'static str,
    pub stat: Stat,
    pub goal: i64,
    /// 0 bronze, 1 silver, 2 gold, 3 diamond, 4 ruby (the near impossible:
    /// a handful of players ever, see [`RUBY`]). The medal says what it
    /// takes: bronze some tens of rated games or a modest feat, silver a
    /// couple of hundred or a feat a good player manages now and then,
    /// gold some five hundred or a strong player's feat, diamond a
    /// thousand and more or a feat few manage. Waiting (the account's age)
    /// and being there (events) never earn more than silver. The XP it
    /// brings follows the medal (see [`crate::xp::for_achievement`]).
    pub level: u8,
    /// A secret: the game shows "???" until it is won (the server sees
    /// the feat in the game's replay, see [`crate::feats`]).
    pub secret: bool,
    /// No longer won: kept by the accounts that have it (with what it
    /// brought), and shown to nobody else.
    pub retired: bool,
}

const fn a(
    code: &'static str,
    title: &'static str,
    description: &'static str,
    stat: Stat,
    goal: i64,
    level: u8,
) -> Achievement {
    Achievement { code, title, description, stat, goal, level, secret: false, retired: false }
}

/// An achievement of the tiers before 0.14.4 (a rating reached): the
/// leagues' own took its place. Whoever won it keeps it.
const fn retired(
    code: &'static str,
    title: &'static str,
    description: &'static str,
    level: u8,
) -> Achievement {
    Achievement {
        code,
        title,
        description,
        stat: Stat::Awarded,
        goal: 1,
        level,
        secret: false,
        retired: true,
    }
}

/// A secret achievement: a feat the server sees in a rated game's replay.
const fn secret(
    code: &'static str,
    title: &'static str,
    description: &'static str,
    level: u8,
) -> Achievement {
    Achievement {
        code,
        title,
        description,
        stat: Stat::Awarded,
        goal: 1,
        level,
        secret: true,
        retired: false,
    }
}

/// Awarded for a rated game won by making only the 8 on the break.
pub const GOLDEN_BREAK: &str = "golden_break";

/// The medal of the near impossible.
pub const RUBY: u8 = 4;

impl Achievement {
    /// Kept dark until it is won: the secrets, and the levels that bring
    /// an item (what a level brings, and how many there are, is for the
    /// player to find out).
    pub fn hidden(&self) -> bool {
        self.secret || crate::xp::MILESTONES.iter().any(|(_, code)| *code == self.code)
    }

    /// The rules it can only be won under (None: either). Only the
    /// Brazilian rules end a game with the 8 alone on the break: the
    /// official ones spot it again.
    pub fn rules(&self) -> Option<snook_legend_core::Rules> {
        (self.code == GOLDEN_BREAK).then_some(snook_legend_core::Rules::Brazilian)
    }
}

pub const ACHIEVEMENTS: &[Achievement] = &[
    a("games_1", "First break", "Play your first rated game.", Stat::Games, 1, 0),
    a("games_10", "Regular", "Play 10 rated games.", Stat::Games, 10, 0),
    a("games_100", "Hustler", "Play 100 rated games.", Stat::Games, 100, 1),
    a("games_500", "Pool hall legend", "Play 500 rated games.", Stat::Games, 500, 2),
    a("games_1000", "Lives at the table", "Play 1,000 rated games.", Stat::Games, 1000, 3),
    a("games_2500", "Institution", "Play 2,500 rated games.", Stat::Games, 2500, 3),
    a("wins_1", "First blood", "Win a rated game.", Stat::Wins, 1, 0),
    a("wins_10", "On a roll", "Win 10 rated games.", Stat::Wins, 10, 0),
    a("wins_50", "Shark", "Win 50 rated games.", Stat::Wins, 50, 1),
    a("wins_100", "Centurion", "Win 100 rated games.", Stat::Wins, 100, 1),
    a("wins_500", "Unstoppable", "Win 500 rated games.", Stat::Wins, 500, 3),
    a("wins_1000", "Living legend", "Win 1,000 rated games.", Stat::Wins, 1000, 3),
    a("eight_10", "Eight is enough", "Win 10 rated games on the 8-ball.", Stat::EightWins, 10, 0),
    a("eight_50", "Black ball", "Win 50 rated games on the 8-ball.", Stat::EightWins, 50, 1),
    a("eight_100", "Closer", "Win 100 rated games on the 8-ball.", Stat::EightWins, 100, 2),
    a("eight_250", "Executioner", "Win 250 rated games on the 8-ball.", Stat::EightWins, 250, 3),
    a("eight_500", "The last word", "Win 500 rated games on the 8-ball.", Stat::EightWins, 500, 3),
    // The leagues: reaching one brings its achievement, with the league's
    // own item (see `Tier::achievement`). The server awards them: a league
    // comes from the peak under one of the rules and from the provisional
    // games, which the numbers here don't tell apart.
    a("league_amateur_1", "Amateur I", "Reach the Amateur I league.", Stat::Awarded, 1, 0),
    a("league_amateur_2", "Amateur II", "Reach the Amateur II league.", Stat::Awarded, 1, 0),
    a("league_skilled_1", "Skilled I", "Reach the Skilled I league.", Stat::Awarded, 1, 1),
    a("league_skilled_2", "Skilled II", "Reach the Skilled II league.", Stat::Awarded, 1, 1),
    a(
        "league_professional_1",
        "Professional I",
        "Reach the Professional I league.",
        Stat::Awarded,
        1,
        2,
    ),
    a(
        "league_professional_2",
        "Professional II",
        "Reach the Professional II league.",
        Stat::Awarded,
        1,
        2,
    ),
    a("league_master_1", "Master I", "Reach the Master I league.", Stat::Awarded, 1, 3),
    a("league_master_2", "Master II", "Reach the Master II league.", Stat::Awarded, 1, 3),
    a(
        "league_grandmaster_1",
        "Grandmaster I",
        "Reach the Grandmaster I league.",
        Stat::Awarded,
        1,
        3,
    ),
    a(
        "league_grandmaster_2",
        "Grandmaster II",
        "Reach the Grandmaster II league.",
        Stat::Awarded,
        1,
        3,
    ),
    a("league_legend", "Legend", "Reach the Legend league.", Stat::Awarded, 1, RUBY),
    // The tiers before 0.14.4: a rating reached. Retired with them.
    retired("rating_1300", "Skilled", "Reach a rating of 1300.", 0),
    retired("rating_1500", "Expert", "Reach a rating of 1500.", 1),
    retired("rating_1700", "Master", "Reach a rating of 1700.", 2),
    retired("rating_1900", "Grandmaster", "Reach a rating of 1900.", 3),
    retired("rating_2100", "Legend", "Reach a rating of 2100.", RUBY),
    a("streak_5", "Hot hand", "Win 5 rated games in a row.", Stat::BestStreak, 5, 0),
    a("streak_10", "On fire", "Win 10 rated games in a row.", Stat::BestStreak, 10, 1),
    a("streak_15", "Unbeatable", "Win 15 rated games in a row.", Stat::BestStreak, 15, 2),
    a("streak_30", "Untouchable", "Win 30 rated games in a row.", Stat::BestStreak, 30, RUBY),
    a(
        "runout_1",
        "Break and run",
        "Win a rated game from the break without your opponent getting a shot.",
        Stat::Runouts,
        1,
        1,
    ),
    a("runout_5", "Clinical", "Break and run 5 times.", Stat::Runouts, 5, 3),
    a("runout_10", "Table runner", "Break and run 10 times.", Stat::Runouts, 10, RUBY),
    a(
        "shutout_1",
        "Shutout",
        "Win a rated game before your opponent sinks a ball of their group.",
        Stat::Shutouts,
        1,
        0,
    ),
    a("shutout_10", "Whitewash", "Win 10 rated shutouts.", Stat::Shutouts, 10, 2),
    a("shutout_25", "Iron curtain", "Win 25 rated shutouts.", Stat::Shutouts, 25, 3),
    a("casual_25", "Just for fun", "Play 25 casual games.", Stat::CasualGames, 25, 0),
    a("friend_1", "Good company", "Make a friend.", Stat::Friends, 1, 0),
    a("friend_10", "Popular", "Have 10 friends.", Stat::Friends, 10, 0),
    a("tournament_play", "Competitor", "Play in a tournament.", Stat::TournamentsPlayed, 1, 0),
    a("tournament_win", "Champion", "Win a tournament.", Stat::TournamentsWon, 1, 2),
    a("tournament_win_5", "Dynasty", "Win 5 tournaments.", Stat::TournamentsWon, 5, 3),
    a("tournament_win_10", "Empire", "Win 10 tournaments.", Stat::TournamentsWon, 10, RUBY),
    a(
        "golden_break",
        "Golden break",
        "Win a rated game by sinking only the 8-ball on the break.",
        Stat::Awarded,
        1,
        RUBY,
    ),
    a("veteran_30", "Familiar face", "Have an account for 30 days.", Stat::AccountDays, 30, 0),
    a("veteran_180", "Half a year", "Have an account for six months.", Stat::AccountDays, 180, 0),
    a("veteran_365", "First anniversary", "Have an account for a year.", Stat::AccountDays, 365, 1),
    a(
        "veteran_730",
        "Second anniversary",
        "Have an account for two years.",
        Stat::AccountDays,
        730,
        1,
    ),
    a(
        "veteran_1095",
        "Third anniversary",
        "Have an account for three years.",
        Stat::AccountDays,
        1095,
        1,
    ),
    a(
        "veteran_1825",
        "Five years at the table",
        "Have an account for five years.",
        Stat::AccountDays,
        1825,
        1,
    ),
    // The account level's milestones: each brings an item (see `xp`).
    a("level_5", "Level 5", "Reach level 5.", Stat::Awarded, 1, 0),
    a("level_10", "Level 10", "Reach level 10.", Stat::Awarded, 1, 1),
    a("level_15", "Level 15", "Reach level 15.", Stat::Awarded, 1, 1),
    a("level_20", "Level 20", "Reach level 20.", Stat::Awarded, 1, 2),
    a("level_30", "Level 30", "Reach level 30.", Stat::Awarded, 1, 2),
    a("level_40", "Level 40", "Reach level 40.", Stat::Awarded, 1, 3),
    // (The last level's milestone: a ruby, as the hardest feats.)
    a("level_50", "Level 50", "Reach level 50.", Stat::Awarded, 1, RUBY),
    a(
        "ladder_champion",
        "Champion of the tour",
        "Beat all fifteen opponents of the computer tour.",
        Stat::Awarded,
        1,
        3,
    ),
    // The drills: the server awards it when the last third star comes.
    a(
        crate::drills::ACHIEVEMENT,
        "Perfectionist",
        "Complete every drill with 3 stars.",
        Stat::Awarded,
        1,
        3,
    ),
    // Events: being online at the right time. Each one unlocks a reaction.
    a(
        "event_halloween",
        "Haunted table",
        "Win a rated game during Halloween (Oct 24 – Nov 2).",
        Stat::Season(1024, 1102),
        1,
        0,
    ),
    a(
        "event_winter",
        "Winter league",
        "Win a rated game over the holidays (Dec 15 – Jan 6).",
        Stat::Season(1215, 106),
        1,
        0,
    ),
    a(
        "event_new_year",
        "Fireworks",
        "Win a rated game at the turn of the year (Dec 31 – Jan 1).",
        Stat::Season(1231, 101),
        1,
        1,
    ),
    a(
        "event_carnival",
        "Carnival",
        "Win a rated game in Carnival season (Feb 1 – Mar 10).",
        Stat::Season(201, 310),
        1,
        0,
    ),
    a(
        "event_festa_junina",
        "June festival",
        "Win a rated game during the June festivals (Jun 1 – Jun 30).",
        Stat::Season(601, 630),
        1,
        0,
    ),
    // Secrets: feats seen in a rated game (see `feats`), "???" until won.
    secret(
        "secret_three_in_one",
        "Three in one",
        "Pocket three of your balls with one shot (not the break).",
        2,
    ),
    secret(
        "secret_four_corners",
        "Four corners",
        "Pocket balls in four different pockets with one shot (not the break).",
        3,
    ),
    secret("secret_thunder_break", "Thunder break", "Pocket five balls on the break.", 2),
    secret(
        "secret_spotted_eight",
        "Spotted",
        "Pocket the 8-ball on the break in a game under the official rules.",
        2,
    ),
    secret(
        "secret_comeback",
        "Back from the dead",
        "Win a rated game after being six balls behind.",
        3,
    ),
    secret(
        "secret_last_stand",
        "Last stand",
        "Win a rated game after your opponent was on the 8-ball while you still had five or more balls.",
        3,
    ),
    secret(
        "secret_steal",
        "Stolen table",
        "Win a rated game from your opponent's break without them getting another shot.",
        2,
    ),
    secret("secret_marathon", "Marathon", "Win a rated game that lasted 60 shots or more.", 1),
    secret(
        "secret_bank_eight",
        "Off the cushions",
        "Win a rated game by sinking the 8-ball off two cushions or more.",
        3,
    ),
    secret(
        "secret_kick_eight",
        "Kick for the win",
        "Win a rated game by sinking the 8-ball with the cue ball off a cushion before it touches the 8.",
        2,
    ),
    secret(
        "secret_flawless",
        "Flawless",
        "Win a rated game in which every one of your shots, five or more, made a ball.",
        2,
    ),
    secret(
        "secret_masse",
        "Curveball",
        "Make a ball of yours with a massé: the cue raised 30° or more, with side spin.",
        2,
    ),
    secret(
        "secret_ugly",
        "Ugly but it counts",
        "Win a rated game in which you fouled four times or more.",
        1,
    ),
];

/// Month * 100 + day of a Unix time, in UTC.
pub fn month_day(unix: i64) -> u16 {
    // Civil-from-days (Howard Hinnant), enough for any date after 1970.
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (m * 100 + d) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_earned_by_numbers() {
        let mut codes: Vec<_> = ACHIEVEMENTS.iter().map(|a| a.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), ACHIEVEMENTS.len());
        let s = Stats { games: 12, wins: 1, peak_rating: 1310, ..Stats::default() };
        let earned: Vec<_> = s.earned().collect();
        assert!(earned.contains(&"games_10"));
        // The leagues' achievements are the server's to award (a league
        // comes from one of the rules' peak and its provisional games),
        // and the tiers' old ones are no longer won.
        assert!(!earned.iter().any(|c| c.starts_with("league_") || c.starts_with("rating_")));
        assert!(!earned.contains(&"games_100"));
        assert!(!earned.iter().any(|c| c.starts_with("event_")));
        // Awarded achievements never come from numbers.
        let all = Stats {
            games: 9999,
            wins: 9999,
            eight_wins: 9999,
            casual_games: 9999,
            peak_rating: 9999,
            streak: 99,
            best_streak: 99,
            runouts: 99,
            shutouts: 99,
            friends: 99,
            tournaments_played: 99,
            tournaments_won: 99,
            account_days: 9999,
            today: 1031,
        };
        assert!(!all.earned().any(|c| c == crate::ladder::ACHIEVEMENT));
        // Secrets never come from numbers either.
        assert!(!all.earned().any(|c| c.starts_with("secret_")));
        assert!(ACHIEVEMENTS.iter().any(|a| a.code == crate::ladder::ACHIEVEMENT));
        assert!(!all.earned().any(|c| c == crate::drills::ACHIEVEMENT));
        assert!(ACHIEVEMENTS.iter().any(|a| a.code == crate::drills::ACHIEVEMENT));
    }

    #[test]
    fn ruby_is_rare_and_the_golden_break_brazilian() {
        // (Retired ones can no longer be earned: they don't make it less rare.)
        let rubies: Vec<_> =
            ACHIEVEMENTS.iter().filter(|a| a.level == RUBY && !a.retired).collect();
        assert!((1..=6).contains(&rubies.len()));
        // The secrets: at least eight, none of them a ruby.
        let secrets: Vec<_> = ACHIEVEMENTS.iter().filter(|a| a.secret).collect();
        assert!(secrets.len() >= 8);
        for s in secrets {
            assert!(s.code.starts_with("secret_") && s.stat == Stat::Awarded, "{}", s.code);
            assert!(s.level >= 1 && s.level < RUBY, "{}", s.code);
        }
        assert!(ACHIEVEMENTS.iter().all(|a| a.level <= RUBY));
        let golden = ACHIEVEMENTS.iter().find(|a| a.code == GOLDEN_BREAK).unwrap();
        assert_eq!(golden.rules(), Some(snook_legend_core::Rules::Brazilian));
        assert_eq!(golden.level, RUBY);
        assert_eq!(ACHIEVEMENTS.iter().filter(|a| a.rules().is_some()).count(), 1);
    }

    /// Rated wins in a row: 5 bronze, 10 silver, 15 gold, 30 ruby.
    #[test]
    fn the_streaks_climb_to_thirty() {
        let streaks: Vec<(i64, u8)> = ACHIEVEMENTS
            .iter()
            .filter(|a| a.stat == Stat::BestStreak)
            .map(|a| (a.goal, a.level))
            .collect();
        assert_eq!(streaks, [(5, 0), (10, 1), (15, 2), (30, RUBY)]);
        let s = Stats { best_streak: 14, ..Stats::default() };
        let earned: Vec<_> = s.earned().filter(|c| c.starts_with("streak_")).collect();
        assert_eq!(earned, ["streak_5", "streak_10"]);
    }

    /// Medals aren't given away: waiting (the account's age) and being
    /// there (events) earn silver at most, and the easy ones are worth
    /// little XP.
    #[test]
    fn waiting_and_events_earn_silver_at_most() {
        for a in ACHIEVEMENTS.iter().filter(|a| a.stat == Stat::AccountDays || a.stat.is_event()) {
            assert!(a.level <= 1, "{}", a.code);
        }
        for (code, xp) in
            [("games_1", 25), ("wins_100", 50), ("streak_15", 100), ("streak_30", 250)]
        {
            assert_eq!(crate::xp::for_achievement(code), xp, "{code}");
        }
        assert_eq!(crate::xp::for_achievement("streak_7"), 0);
        // Everything together is worth less than the 100 XP each brought.
        let all: u32 = ACHIEVEMENTS.iter().map(|a| crate::xp::for_achievement(a.code)).sum();
        assert!(all < 100 * ACHIEVEMENTS.len() as u32, "{all}");
    }

    #[test]
    fn events_follow_the_calendar() {
        // 2026-10-31 and 2027-01-01, noon UTC.
        assert_eq!(month_day(1_793_448_000), 1031);
        assert_eq!(month_day(1_798_804_800), 101);
        assert_eq!(month_day(0), 101);
        let at = |today| Stats { today, ..Stats::default() };
        let has = |s: Stats, code| s.earned().any(|c| c == code);
        assert!(has(at(1031), "event_halloween") && !has(at(1103), "event_halloween"));
        assert!(has(at(1220), "event_winter") && has(at(106), "event_winter"));
        assert!(!has(at(1214), "event_winter") && !has(at(107), "event_winter"));
        assert!(has(at(214), "event_carnival") && !has(at(311), "event_carnival"));
        assert!(has(at(624), "event_festa_junina") && !has(at(701), "event_festa_junina"));
        assert!(has(at(1231), "event_new_year") && !has(at(102), "event_new_year"));
    }
}
