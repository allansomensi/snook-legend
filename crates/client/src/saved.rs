//! The game against the computer, kept on disk between turns so it can be
//! picked up again after the game is closed.

use serde::{Deserialize, Serialize};
use snook_legend_core::{Difficulty, EightBallGame};

use crate::game::{Controller, Match, ShotMark, ShotStats};
use crate::ladder::LadderRun;
use crate::opponents::Opponent;

/// Bumped when the saved fields change (an older file is then ignored).
const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGame {
    version: u32,
    pub names: [String; 2],
    /// The nearest classic level (what versions before the personalities
    /// read).
    pub level: Difficulty,
    /// Who the computer is (none in files from before the personalities:
    /// then `level`).
    #[serde(default)]
    pub opponent: Option<Opponent>,
    /// A ladder game: its rung and the strokes so far.
    #[serde(default)]
    pub ladder: Option<LadderRun>,
    /// Its strokes, for the server (none in a game saved before 0.15).
    #[serde(default)]
    pub computer: Option<crate::game::ComputerRun>,
    /// The short first game of a new player.
    #[serde(default)]
    pub short: bool,
    pub seed: u64,
    pub game: EightBallGame,
    pub stats: [ShotStats; 2],
    /// The shots so far (the end-of-game charts).
    #[serde(default)]
    pub timeline: Vec<ShotMark>,
    pub wins: [u32; 2],
    pub games_played: u32,
    /// Who broke this game (the next one is the other's).
    /// (A game saved before 0.8.2 doesn't say: the break went by the
    /// number of games played.)
    #[serde(default)]
    pub breaker: Option<usize>,
    /// Seconds per shot, if timed.
    pub shot_clock: Option<u32>,
    /// Unix seconds.
    pub saved_at: i64,
}

/// What [`SavedGame::kept`] makes of a game.
pub enum Kept {
    Game(Box<SavedGame>),
    /// Over (or about to be): nothing to keep.
    Over,
    /// Not a game that is kept.
    Not,
}

impl SavedGame {
    /// What to keep of `m`: only a game against the computer, still being
    /// played. A shot being played is kept as it will end: leaving while the
    /// balls roll never takes it back.
    #[cfg(test)]
    pub fn of(m: &Match) -> Option<SavedGame> {
        match Self::kept(m) {
            Kept::Game(s) => Some(*s),
            _ => None,
        }
    }

    /// [`Self::of`], or whether the game is over (the shot being played
    /// ends it): the saved game is then forgotten.
    pub fn kept(m: &Match) -> Kept {
        let Controller::Computer(_) = m.controllers[1] else { return Kept::Not };
        let Some(opponent) = m.opponent.clone() else { return Kept::Not };
        if m.controllers[0] != Controller::Human || m.practice || m.is_online() || m.is_replay() {
            return Kept::Not;
        }
        let (mut stats, mut timeline) = (m.stats, m.timeline.clone());
        let game = match &m.phase {
            crate::game::Phase::Turn { .. } | crate::game::Phase::Pause(_) => m.game.clone(),
            crate::game::Phase::Simulating(p) => {
                let mut game = m.game.clone();
                let mut pending = (**p).clone();
                pending.simulation.run_to_rest();
                let report = game.finish_shot(pending);
                // Its numbers count too.
                let (counted, mark) = m.numbers_after(&report);
                stats = counted;
                timeline.extend(mark);
                game
            }
            _ => return Kept::Not,
        };
        if game.game_over().is_some() {
            return Kept::Over;
        }
        Kept::Game(Box::new(SavedGame {
            version: VERSION,
            names: m.names.clone(),
            level: opponent.level(),
            opponent: Some(opponent),
            ladder: m.ladder.clone(),
            computer: m.computer.clone(),
            short: m.short,
            seed: m.seed(),
            game,
            stats,
            timeline,
            wins: m.wins,
            games_played: m.games_played,
            breaker: Some(m.breaker),
            shot_clock: m.clock.map(|(s, _)| s.round() as u32),
            saved_at: crate::game::unix_now(),
        }))
    }

    /// Who the computer is.
    pub fn opponent(&self) -> Opponent {
        self.opponent.clone().unwrap_or(Opponent::Level { level: self.level })
    }

    /// Object balls still on the table (both groups and the 8).
    pub fn balls_left(&self) -> usize {
        self.game.balls().iter().filter(|b| b.id.is_object() && b.in_play()).count()
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::config::config_dir().map(|d| d.join("saved_game.json"))
}

pub fn load() -> Option<SavedGame> {
    let text = std::fs::read_to_string(path()?).ok()?;
    serde_json::from_str::<SavedGame>(&text).ok().filter(|s| s.version == VERSION)
}

pub fn save(s: &SavedGame) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(s) {
        // Written beside, then moved over: a crash never leaves half a file.
        let _ = crate::util::write_atomically(&p, text.as_bytes());
    }
}

pub fn delete() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MatchMode, MatchSettings};

    #[test]
    fn a_game_against_the_computer_comes_back_as_it_was() {
        let settings = MatchSettings {
            mode: MatchMode::VsComputer(Opponent::Level { level: Difficulty::Medium }),
            names: ["Ana".into(), "CPU".into()],
            guide: crate::config::AimGuide::Standard,
            shot_clock: Some(45),
            ladder: None,
            rules: snook_legend_core::Rules::Brazilian,
        };
        let mut m = Match::new(&settings, 77);
        m.wins = [2, 1];
        m.timeline.push(ShotMark { shooter: 0, cue: (0.5, 0.1), made: 1, foul: false });
        let saved = SavedGame::of(&m).expect("a game at rest is saved");
        let text = serde_json::to_string(&saved).unwrap();
        let back: SavedGame = serde_json::from_str(&text).unwrap();
        assert_eq!(back.balls_left(), 15);
        let r = Match::resume(&back, settings.guide);
        assert_eq!(r.game, m.game);
        assert_eq!(r.timeline, m.timeline);
        assert_eq!((r.wins, r.names.clone()), ([2, 1], m.names.clone()));
        assert_eq!(r.controllers, m.controllers);
        assert_eq!(r.clock.map(|c| c.0), Some(45.0));
        // Two players on one computer: nothing to keep.
        let hot = MatchSettings { mode: MatchMode::HotSeat, ..settings };
        assert!(SavedGame::of(&Match::new(&hot, 1)).is_none());
    }

    /// Leaving while the balls roll keeps the table the shot leaves (not the
    /// one before it: the shot can't be taken back by coming back).
    #[test]
    fn a_shot_being_played_is_kept_as_it_ends() {
        let settings = MatchSettings {
            mode: MatchMode::VsComputer(Opponent::Level { level: Difficulty::Medium }),
            names: ["Ana".into(), "CPU".into()],
            guide: crate::config::AimGuide::Standard,
            shot_clock: None,
            ladder: None,
            rules: snook_legend_core::Rules::Brazilian,
        };
        let mut m = Match::new(&settings, 77);
        let before = m.game.shots_taken();
        assert!(m.shoot(), "a stroke is played");
        assert!(matches!(m.phase, crate::game::Phase::Simulating(_)));
        match SavedGame::kept(&m) {
            Kept::Game(s) => {
                assert_eq!(s.game.shots_taken(), before + 1);
                assert_eq!((s.stats[0].shots + s.stats[1].shots, s.timeline.len()), (1, 1));
            }
            Kept::Over => {}
            Kept::Not => panic!("a shot being played is kept"),
        }
    }

    #[test]
    fn the_personality_and_the_ladder_are_kept() {
        let settings = MatchSettings {
            mode: MatchMode::VsComputer(Opponent::personality("marta")),
            names: ["Ana".into(), String::new()],
            guide: crate::config::AimGuide::Standard,
            shot_clock: None,
            ladder: Some(4),
            rules: snook_legend_core::Rules::Brazilian,
        };
        let mut m = Match::new(&settings, 99);
        assert_eq!(m.names[1], "Marta");
        // A stroke on the record (as if the break had been played).
        m.ladder
            .as_mut()
            .unwrap()
            .record
            .strokes
            .push(snook_legend_proto::replay::Stroke::TimeFoul);
        let saved = SavedGame::of(&m).expect("saved");
        let back: SavedGame =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(back.opponent(), Opponent::personality("marta"));
        let r = Match::resume(&back, settings.guide);
        assert_eq!(r.names[1], "Marta");
        assert_eq!(r.opponent, m.opponent);
        assert_eq!(r.ladder, m.ladder);
        assert_eq!(r.controllers, m.controllers);
        // A file from before the personalities: the level.
        let old = r#"{"version":1,"names":["Ana","Computer (Hard)"],"level":"Hard","seed":5,
            "game":GAME,"stats":[STATS,STATS],"wins":[0,0],"games_played":0,"shot_clock":null,
            "saved_at":0}"#
            .replace("GAME", &serde_json::to_string(&m.game).unwrap())
            .replace("STATS", &serde_json::to_string(&ShotStats::default()).unwrap());
        let old: SavedGame = serde_json::from_str(&old).unwrap();
        assert_eq!(old.opponent(), Opponent::Level { level: Difficulty::Hard });
        assert!(old.ladder.is_none());
    }
}
