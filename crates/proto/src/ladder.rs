//! The ladder (the computer tour): fifteen computer opponents of
//! increasing strength, beaten one after the other. Beating the last one,
//! once all the others are beaten, earns an item sold nowhere else.
//!
//! The ladder is played offline, so the game keeps the progress; the reward
//! is the server's to give. The game sends the recorded final game and the
//! server plays it again ([`verify`]): it must be a legal, complete game the
//! player won, and every stroke of the computer must be exactly what
//! [`snook_legend_core::ai::decide_with`] plays on that table with the seed of
//! [`ai_seed`]. The computer's choices are deterministic on every platform,
//! so a genuine game always passes and an edited one never does.

use serde::{Deserialize, Serialize};
use snook_legend_core::ai::{self, AiPlayer};
use snook_legend_core::personalities::{self, Personality};
use snook_legend_core::stats::ShotStats;
use snook_legend_core::{BallId, EightBallGame};

use crate::replay::{Replay, Stroke, apply};

/// The opponents, from the first rung to the last (personality codes).
pub const RUNGS: [&str; 15] = [
    "leo", "nina", "tito", "lola", "bruno", "ines", "marta", "otto", "diego", "rosa", "kenji",
    "amara", "sofia", "yuri", "viktor",
];

/// The ladder before it grew to fifteen (a saved progress from then counts
/// rungs of this list).
pub const RUNGS_OF_TEN: [&str; 10] =
    ["leo", "nina", "lola", "bruno", "marta", "otto", "rosa", "kenji", "sofia", "viktor"];

/// The shop item for beating the whole ladder.
pub const REWARD_ITEM: &str = "cue_ladder";

/// The achievement for beating the whole ladder (it comes with the item).
pub const ACHIEVEMENT: &str = "ladder_champion";

/// The player's seat in a game against the computer (the computer has the
/// other one).
pub const PLAYER_SEAT: usize = 0;

/// More strokes than any real game has: longer claims are refused unplayed.
pub const MAX_STROKES: usize = 400;

/// The opponent on rung `k` (0 is the first).
pub fn rung(k: usize) -> Option<&'static Personality> {
    RUNGS.get(k).and_then(|code| personalities::personality(code))
}

/// The last opponent of the ladder.
pub fn final_opponent() -> &'static Personality {
    rung(RUNGS.len() - 1).expect("the ladder's opponents exist")
}

/// How the opponent of rung `k` plays on the tour: themselves at their
/// best, and more so the further up the tour. Winning the tour is meant to
/// be hard, and its last stage very hard: each of them aims and paces their
/// strokes far more tightly than in a free game (from about half of their
/// usual error on the first rung to about a quarter on the last), looks at
/// every shot, thinks further about where the cue ball goes, and all but
/// the first two play safe when nothing is on. The last opponent also
/// values a safety more than anyone. The style stays their own. The server
/// checks the final game against this very player.
pub fn tour_player(k: usize) -> Option<AiPlayer> {
    Some(tour_form(&rung(k)?.player, k))
}

/// `player` as they play on rung `k` of the tour (see [`tour_player`]).
pub fn tour_form(player: &AiPlayer, k: usize) -> AiPlayer {
    use snook_legend_core::ai::Search;
    let last = RUNGS.len() - 1;
    let up = k.min(last) as f64 / last as f64;
    let mut skill = player.skill;
    skill.aim_noise_deg *= 0.55 - 0.30 * up;
    skill.speed_noise *= 0.55 - 0.25 * up;
    skill.search = match skill.search {
        Search::Narrow if k < 4 => Search::Normal,
        _ => Search::Wide,
    };
    skill.position_weight = skill.position_weight * 1.3 + 80.0 + 250.0 * up;
    skill.plays_safe |= k >= 2;
    skill.banks |= k >= 5;
    let mut style = player.style;
    if k >= last {
        style.safety_value = style.safety_value.max(1.6);
        style.safety_threshold = style.safety_threshold.max(800.0);
    }
    AiPlayer { skill: skill.clamped(), style: style.clamped() }
}

/// `player` in the player's own game of a tournament against the computer:
/// at their best, as the tour's top stages were before 0.7.2 (a tournament
/// is hard to win, the tour's final harder still).
pub fn cup_form(player: &AiPlayer) -> AiPlayer {
    use snook_legend_core::ai::Search;
    let mut skill = player.skill;
    skill.aim_noise_deg *= 0.6;
    skill.speed_noise *= 0.6;
    skill.search = match skill.search {
        Search::Narrow => Search::Normal,
        _ => Search::Wide,
    };
    skill.position_weight = skill.position_weight * 1.3 + 80.0;
    skill.plays_safe = true;
    skill.banks = true;
    AiPlayer { skill: skill.clamped(), ..*player }
}

/// The tour's last opponent, as they play on it.
pub fn final_player() -> AiPlayer {
    tour_player(RUNGS.len() - 1).expect("the ladder's opponents exist")
}

/// The seed of the computer's decision on a table: the game's rack seed and
/// the number of shots taken so far. The game uses it for every game
/// against the computer, so a game can be replayed (and checked) exactly.
pub fn ai_seed(rack_seed: u64, shots_taken: u32) -> u64 {
    rack_seed ^ ((shots_taken as u64) << 32)
}

/// The stroke the computer plays on this table, as the game records it: the
/// shot, the called pocket and, with the cue ball in hand, where it stands;
/// or its answer to the break's choice (the official rules).
pub fn computer_stroke(game: &EightBallGame, player: &AiPlayer, rack_seed: u64) -> Stroke {
    if let Some(option) = ai::choose(game) {
        return Stroke::Choice { option };
    }
    let d = ai::decide_with(game, player, ai_seed(rack_seed, game.shots_taken()));
    let cue_ball =
        game.ball_in_hand().map(|_| d.cue_ball.unwrap_or_else(|| game.ball(BallId::CUE).xy()));
    Stroke::Shot { shot: d.shot, called: d.called_pocket, cue_ball, timeout: false }
}

/// Why a claim for the ladder's reward was not granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimFailure {
    /// More strokes than a game can have.
    TooLong,
    /// A stroke the rules refuse (or one the player can't make).
    Illegal,
    /// The game doesn't end.
    NotFinished,
    /// The player didn't win it.
    NotWon,
    /// A stroke of the computer is not what it plays on that table.
    ComputerMismatch,
    /// The server is checking other games: try again in a moment.
    Busy,
    /// Claimed too often: try again in a minute.
    TooSoon,
    /// Something went wrong on the server.
    ServerError,
    /// The final wasn't one the server dealt to this account (played
    /// signed out, or by an older version): play it again signed in.
    NoTicket,
    /// A reason this version of the game doesn't know.
    #[serde(other)]
    Unknown,
}

/// The server's answer to a claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ClaimResult {
    /// The item is this account's (`already`: it was before this claim).
    Granted {
        already: bool,
    },
    Failed {
        reason: ClaimFailure,
    },
}

/// Bitwise equality of two strokes (a computer stroke must be exactly the
/// one it plays, down to the last bit of every number).
fn same(a: &Stroke, b: &Stroke) -> bool {
    match (a, b) {
        (
            Stroke::Shot { shot: s, called: c, cue_ball: p, timeout: t },
            Stroke::Shot { shot: s2, called: c2, cue_ball: p2, timeout: t2 },
        ) => {
            let bits = |v: f64| v.to_bits();
            bits(s.yaw) == bits(s2.yaw)
                && bits(s.elevation) == bits(s2.elevation)
                && bits(s.speed) == bits(s2.speed)
                && bits(s.tip.x) == bits(s2.tip.x)
                && bits(s.tip.y) == bits(s2.tip.y)
                && c == c2
                && t == t2
                && match (p, p2) {
                    (Some(p), Some(p2)) => bits(p.x) == bits(p2.x) && bits(p.y) == bits(p2.y),
                    (None, None) => true,
                    _ => false,
                }
        }
        (Stroke::Choice { option: a }, Stroke::Choice { option: b }) => a == b,
        _ => false,
    }
}

/// Plays a recorded game of the ladder's final rung again and checks it:
/// legal, complete, won by the player, and every computer stroke exactly
/// what the final opponent plays. Returns the final table.
///
/// This simulates the whole game and asks the computer for every one of
/// its strokes: seconds of CPU time. Run it off the async runtime.
pub fn verify(replay: &Replay) -> Result<EightBallGame, ClaimFailure> {
    verify_against(replay, &final_player())
}

/// [`verify`] against any computer player.
pub fn verify_against(replay: &Replay, opponent: &AiPlayer) -> Result<EightBallGame, ClaimFailure> {
    if replay.strokes.len() > MAX_STROKES {
        return Err(ClaimFailure::TooLong);
    }
    let mut game = replay.start();
    for stroke in &replay.strokes {
        if game.game_over().is_some() {
            // Strokes after the end.
            return Err(ClaimFailure::Illegal);
        }
        if game.current_player() == PLAYER_SEAT {
            // The player shoots, answers the break's choice or runs out of
            // time; resigning loses.
            match stroke {
                Stroke::Shot { timeout: false, .. } | Stroke::TimeFoul | Stroke::Choice { .. } => {}
                _ => return Err(ClaimFailure::Illegal),
            }
        } else {
            let expected = computer_stroke(&game, opponent, replay.seed);
            if !same(stroke, &expected) {
                return Err(ClaimFailure::ComputerMismatch);
            }
        }
        apply(&mut game, stroke).map_err(|_| ClaimFailure::Illegal)?;
    }
    match game.game_over() {
        None => Err(ClaimFailure::NotFinished),
        Some(over) if over.winner != PLAYER_SEAT => Err(ClaimFailure::NotWon),
        Some(_) => Ok(game),
    }
}

/// The computer player behind a code of [`crate::ClientMsg::ComputerGame`]:
/// a classic level (`easy`, `medium`, `hard`), a personality (its code), a
/// personality at a tournament's form (`cup:<code>`) or a rung of the tour
/// (`tour:<k>`). None for one that isn't known (a ghost, for one: its
/// style isn't the server's to rebuild).
pub fn player_of(code: &str) -> Option<AiPlayer> {
    use snook_legend_core::Difficulty;
    if let Some(k) = code.strip_prefix("tour:") {
        return tour_player(k.parse().ok()?);
    }
    if let Some(code) = code.strip_prefix("cup:") {
        return personalities::personality(code).map(|p| cup_form(&p.player));
    }
    match code {
        "easy" => Some(Difficulty::Easy.player()),
        "medium" => Some(Difficulty::Medium.player()),
        "hard" => Some(Difficulty::Hard.player()),
        code => personalities::personality(code).map(|p| p.player),
    }
}

/// How many of the computer's strokes [`check_game`] asks for again.
pub const STROKES_CHECKED: usize = 5;

/// A game against the computer that was played again: who won it and the
/// player's numbers.
#[derive(Debug, Clone, Copy)]
pub struct CheckedGame {
    pub won: bool,
    pub stats: ShotStats,
}

/// Plays a recorded game against `opponent` again: legal and complete, won
/// or lost. Unlike [`verify`] only a few of the computer's strokes are
/// asked for again ([`STROKES_CHECKED`], which ones depends on `salt`, the
/// server's own): what these games bring is small and limited each day, and
/// asking for every one would cost seconds of CPU a game.
pub fn check_game(
    replay: &Replay,
    opponent: &AiPlayer,
    salt: u64,
) -> Result<CheckedGame, ClaimFailure> {
    if replay.strokes.len() > MAX_STROKES {
        return Err(ClaimFailure::TooLong);
    }
    // First the cheap part, noting the tables the computer played from.
    let mut game = replay.start();
    let mut stats = ShotStats::default();
    let mut computers = Vec::new();
    for (k, stroke) in replay.strokes.iter().enumerate() {
        if game.game_over().is_some() {
            return Err(ClaimFailure::Illegal);
        }
        let mine = game.current_player() == PLAYER_SEAT;
        match stroke {
            Stroke::Shot { timeout: false, .. } | Stroke::Choice { .. } => {}
            Stroke::TimeFoul if mine => {}
            _ => return Err(ClaimFailure::Illegal),
        }
        if !mine {
            computers.push((k, game.clone()));
        }
        let in_hand = game.ball_in_hand().is_some();
        let report = apply(&mut game, stroke).map_err(|_| ClaimFailure::Illegal)?;
        if let (true, Some(r)) = (mine, report) {
            stats.add(&r, in_hand);
            if let Stroke::Shot { shot, .. } = stroke {
                stats.add_spin(shot, &r);
            }
        }
    }
    let Some(over) = game.game_over() else { return Err(ClaimFailure::NotFinished) };
    // Then some of the computer's strokes, picked where the player can't
    // know (splitmix64 over the salt).
    let mut x = salt;
    for _ in 0..STROKES_CHECKED {
        if computers.is_empty() {
            break;
        }
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let (k, table) = computers.swap_remove((z % computers.len() as u64) as usize);
        if !same(&replay.strokes[k], &computer_stroke(&table, opponent, replay.seed)) {
            return Err(ClaimFailure::ComputerMismatch);
        }
    }
    Ok(CheckedGame { won: over.winner == PLAYER_SEAT, stats })
}

#[cfg(test)]
mod tests {
    use super::*;
    use snook_legend_core::Difficulty;

    /// A game the player (played by a strong computer here) wins against
    /// `opponent`, recorded as the game records it.
    fn won_game(opponent: &AiPlayer, mut seed: u64) -> Replay {
        let me = Difficulty::Hard.player();
        loop {
            let mut replay = Replay::new(seed, 0, snook_legend_core::Rules::Brazilian);
            let mut game = replay.start();
            while game.game_over().is_none() && replay.strokes.len() < 200 {
                let stroke = if game.current_player() == PLAYER_SEAT {
                    computer_stroke(&game, &me, seed ^ 0x5555)
                } else {
                    computer_stroke(&game, opponent, replay.seed)
                };
                apply(&mut game, &stroke).unwrap();
                replay.strokes.push(stroke);
            }
            if game.game_over().is_some_and(|o| o.winner == PLAYER_SEAT) {
                return replay;
            }
            seed += 1;
        }
    }

    /// How hard the final is: a very good player (steadier than the Hard
    /// computer) against the tour's last opponent, and against the same
    /// opponent as a tournament's games play them. Prints the share won.
    /// `cargo test --release -p snook_legend_proto -- --ignored measure_the_final --nocapture`
    #[test]
    #[ignore]
    fn measure_the_final() {
        use snook_legend_core::ai::{Search, Skill, Style};
        let me = AiPlayer {
            skill: Skill {
                aim_noise_deg: 0.22,
                speed_noise: 0.03,
                break_speed: 7.2,
                search: Search::Wide,
                position_weight: 450.0,
                plays_safe: true,
                banks: true,
            },
            style: Style::NEUTRAL,
        };
        let viktor = final_opponent().player;
        let games: u64 = std::env::var("SNOOK_LEGEND_FINAL_GAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(12);
        let mut perfect = final_player();
        perfect.skill.aim_noise_deg = 0.0;
        perfect.skill.speed_noise = 0.0;
        // Whether the player won, and how many times the opponent left the
        // table to them (a chance: the opponent's turn ended, game on).
        let play = |opponent: AiPlayer, seed: u64| -> (bool, usize) {
            let mut replay = Replay::new(
                seed * 7919 + 13,
                (seed % 2) as usize,
                snook_legend_core::Rules::Brazilian,
            );
            let mut game = replay.start();
            let mut chances = 0;
            while game.game_over().is_none() && replay.strokes.len() < 300 {
                let mine = game.current_player() == PLAYER_SEAT;
                let stroke = if mine {
                    computer_stroke(&game, &me, seed ^ 0x5555)
                } else {
                    computer_stroke(&game, &opponent, replay.seed)
                };
                apply(&mut game, &stroke).unwrap();
                replay.strokes.push(stroke);
                if !mine && game.game_over().is_none() && game.current_player() == PLAYER_SEAT {
                    chances += 1;
                }
            }
            (game.game_over().is_some_and(|o| o.winner == PLAYER_SEAT), chances)
        };
        let configs = [
            ("tournament", cup_form(&viktor)),
            ("tour final", final_player()),
            ("tour final, flawless strokes", perfect),
        ];
        for (name, opponent) in configs {
            let (won, chances) = std::thread::scope(|s| {
                let handles: Vec<_> = (0..4u64)
                    .map(|t| {
                        s.spawn(move || {
                            (0..games)
                                .filter(|g| g % 4 == t)
                                .map(|g| play(opponent, g))
                                .fold((0, 0), |(w, c), (won, chances)| {
                                    (w + won as usize, c + chances)
                                })
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap())
                    .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
            });
            let per_game = chances as f64 / games as f64;
            println!(
                "{name}: the very good player won {won} of {games}; the opponent left them the table {per_game:.2} times a game"
            );
        }
    }

    #[test]
    fn the_ladder_is_fifteen_personalities_getting_stronger() {
        let rungs: Vec<_> = (0..RUNGS.len()).map(|k| rung(k).expect("exists")).collect();
        assert_eq!(rungs.len(), 15);
        assert_eq!(rungs.len(), personalities::PERSONALITIES.len(), "every opponent is on it");
        assert!(rungs.windows(2).all(|w| w[0].strength <= w[1].strength));
        assert_eq!(final_opponent().code, "viktor");
        assert!(rung(15).is_none());
        // The ladder of ten, in its order, inside the new one.
        let old: Vec<_> = RUNGS.iter().filter(|c| RUNGS_OF_TEN.contains(c)).collect();
        assert!(old.iter().zip(RUNGS_OF_TEN.iter()).all(|(a, b)| *a == b));
        assert_ne!(ai_seed(7, 1), ai_seed(7, 2));
    }

    #[test]
    fn genuine_games_pass_and_edited_ones_fail() {
        // A weak opponent keeps the test quick; the check is the same.
        let weak = Difficulty::Easy.player();
        let replay = won_game(&weak, 3);
        assert!(verify_against(&replay, &weak).is_ok());

        // The same game, unfinished.
        let mut cut = replay.clone();
        cut.strokes.pop();
        assert_eq!(verify_against(&cut, &weak).unwrap_err(), ClaimFailure::NotFinished);

        // A computer stroke nudged by the smallest amount.
        let mut edited = replay.clone();
        let k = (0..edited.strokes.len())
            .find(|&k| {
                let (g, _) = replay.play(Some(k)).unwrap();
                g.current_player() != PLAYER_SEAT
            })
            .expect("the computer played");
        if let Stroke::Shot { shot, .. } = &mut edited.strokes[k] {
            shot.yaw = f64::from_bits(shot.yaw.to_bits() + 1);
        }
        assert_eq!(verify_against(&edited, &weak).unwrap_err(), ClaimFailure::ComputerMismatch);

        // Against another opponent than the one it was played against.
        assert_eq!(
            verify_against(&replay, &Difficulty::Hard.player()).unwrap_err(),
            ClaimFailure::ComputerMismatch
        );

        // A resignation in the player's place, and strokes after the end.
        let mut resigned = cut.clone();
        resigned.strokes.push(Stroke::Resign { seat: PLAYER_SEAT });
        assert!(verify_against(&resigned, &weak).is_err());
        let mut extra = replay.clone();
        extra.strokes.push(Stroke::TimeFoul);
        assert_eq!(verify_against(&extra, &weak).unwrap_err(), ClaimFailure::Illegal);

        // Far too long.
        let mut long = Replay::new(1, 0, snook_legend_core::Rules::Brazilian);
        long.strokes = vec![Stroke::TimeFoul; MAX_STROKES + 1];
        assert_eq!(verify_against(&long, &weak).unwrap_err(), ClaimFailure::TooLong);
    }

    #[test]
    fn games_won_or_lost_are_checked() {
        let weak = player_of("easy").unwrap();
        let won = won_game(&weak, 3);
        let checked = check_game(&won, &weak, 1).unwrap();
        assert!(checked.won && checked.stats.balls >= 7, "{checked:?}");
        let lost = (20..40).find_map(|seed| won_game_by_computer(&weak, seed)).unwrap();
        assert!(!check_game(&lost, &weak, 1).unwrap().won);
        // Not finished, going on after the end, and against someone else.
        let mut cut = won.clone();
        cut.strokes.pop();
        assert_eq!(check_game(&cut, &weak, 1).unwrap_err(), ClaimFailure::NotFinished);
        let mut extra = won.clone();
        extra.strokes.push(Stroke::TimeFoul);
        assert_eq!(check_game(&extra, &weak, 1).unwrap_err(), ClaimFailure::Illegal);
        assert_eq!(
            check_game(&won, &player_of("hard").unwrap(), 1).unwrap_err(),
            ClaimFailure::ComputerMismatch
        );
        // Every opponent has a code; nobody else does.
        for p in personalities::PERSONALITIES {
            assert!(player_of(p.code).is_some() && player_of(&format!("cup:{}", p.code)).is_some());
        }
        assert!(player_of("tour:0").is_some() && player_of("tour:15").is_none());
        assert!(player_of("").is_none() && player_of("ghost").is_none());
    }

    #[test]
    fn a_lost_game_is_not_a_win() {
        let weak = Difficulty::Easy.player();
        let lost = (20..40)
            .find_map(|seed| won_game_by_computer(&weak, seed))
            .expect("some game the computer wins");
        assert_eq!(verify_against(&lost, &weak).unwrap_err(), ClaimFailure::NotWon);
    }

    fn won_game_by_computer(opponent: &AiPlayer, seed: u64) -> Option<Replay> {
        // A clumsy player: soft shots straight up the table.
        let mut replay = Replay::new(seed, 1, snook_legend_core::Rules::Brazilian);
        let mut game = replay.start();
        while game.game_over().is_none() && replay.strokes.len() < 300 {
            let stroke = if game.current_player() == PLAYER_SEAT {
                if game.ball_in_hand().is_some() {
                    Stroke::TimeFoul
                } else {
                    let called =
                        game.needs_called_pocket().then_some(snook_legend_core::PocketId::FootLeft);
                    Stroke::Shot {
                        shot: snook_legend_core::Shot::new(1.0, 0.6),
                        called,
                        cue_ball: None,
                        timeout: false,
                    }
                }
            } else {
                computer_stroke(&game, opponent, replay.seed)
            };
            apply(&mut game, &stroke).ok()?;
            replay.strokes.push(stroke);
        }
        game.game_over().filter(|o| o.winner != PLAYER_SEAT).map(|_| replay)
    }
}
