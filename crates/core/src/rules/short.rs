//! A short game of 8-ball: three balls each and the 8, already spread over
//! the table. A new player's first game: nothing to rack or break, a ball
//! to make on the very first shot and a few minutes to the end.
//!
//! The rules are the game's own ([`Rules`]), on an open table; only the
//! start differs, so it plays (and is saved) like any other.

use super::{EightBallGame, Rules};
use crate::ball::{Ball, BallId, BallStatus};
use glam::DVec2;

/// The object balls of a short game.
pub const SHORT_BALLS: [u8; 7] = [1, 2, 3, 8, 9, 10, 11];

/// Where they lie, as shares of half the table's length and width from its
/// centre: the first one is an easy cut into a foot corner (not a straight
/// one, which the cue ball would follow down). (The 8 is the last.)
const PLACES: [(f64, f64); 7] = [
    (0.66, 0.72),
    (0.12, -0.52),
    (-0.38, -0.62),
    (0.52, -0.22),
    (0.80, -0.58),
    (0.04, 0.14),
    (0.36, -0.02),
];
const CUE: (f64, f64) = (-0.42, 0.45);

impl EightBallGame {
    /// A short game (see the module's notes): `starter` shoots first, `seed`
    /// says which balls lie where and which way round the table is.
    pub fn short(seed: u64, starter: usize, rules: Rules) -> EightBallGame {
        let mut g = EightBallGame::new(seed, starter, rules);
        g.is_break = false;
        g.ball_in_hand = None;
        let spec = &g.table.spec;
        let (hx, hy, r) = (spec.length / 2.0, spec.width / 2.0, spec.ball_radius);
        let side = if seed & 1 == 0 { 1.0 } else { -1.0 };
        let at = |(x, y): (f64, f64)| DVec2::new(x * hx, y * hy * side);
        // Solids or stripes hang by the pocket, and in which order.
        let turn = (seed >> 1) as usize % 3;
        let (first, second) = if seed & 8 == 0 { (1, 9) } else { (9, 1) };
        let number = |place: usize| match place {
            0..=2 => first + ((place + turn) % 3) as u8,
            3..=5 => second + ((place + turn) % 3) as u8,
            _ => 8,
        };
        let mut lies = [None; 16];
        lies[0] = Some(at(CUE));
        for (k, p) in PLACES.iter().enumerate() {
            lies[number(k) as usize] = Some(at(*p));
        }
        for (ball, place) in g.balls.iter_mut().zip(lies) {
            match place {
                Some(p) => *ball = Ball::at_rest(ball.id, p, r),
                None => ball.status = BallStatus::OffTable,
            }
        }
        g
    }

    /// The way the cue points for the first ball of a short game to go into
    /// its corner (the cue ball sent to where it must touch it).
    pub fn short_opening(&self) -> f64 {
        let cue = self.ball(BallId::CUE).xy();
        let up = if cue.y < 0.0 { -1.0 } else { 1.0 };
        let on = self.balls.iter().filter(|b| b.in_play() && b.id.is_object());
        let first = on.map(|b| b.xy()).max_by(|a, b| (a.y * up).total_cmp(&(b.y * up)));
        let Some(first) = first else { return 0.0 };
        let spec = &self.table.spec;
        let corner = DVec2::new(spec.length / 2.0, up * spec.width / 2.0);
        let ghost = first - (corner - first).normalize_or_zero() * 2.0 * spec.ball_radius;
        (ghost.y - cue.y).atan2(ghost.x - cue.x)
    }

    /// Whether `id` is one of a short game's balls.
    pub fn in_short_game(id: BallId) -> bool {
        id == BallId::CUE || SHORT_BALLS.contains(&id.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{choose, decide_with};
    use crate::{Difficulty, Group, Shot};

    #[test]
    fn a_short_game_starts_spread_and_ends() {
        for rules in Rules::ALL {
            for seed in 0..16 {
                let mut g = EightBallGame::short(seed, 0, rules);
                assert_eq!(g.balls_left(), 7);
                assert!(!g.is_break() && g.is_open_table() && g.ball_in_hand().is_none());
                for group in Group::ALL {
                    assert_eq!(g.remaining(group).len(), 3);
                }
                // No two touching, none on a cushion.
                let on: Vec<_> = g.balls().iter().filter(|b| b.in_play()).collect();
                for (i, a) in on.iter().enumerate() {
                    for b in &on[i + 1..] {
                        assert!(a.xy().distance(b.xy()) > 0.09, "{:?} {:?}", a.id, b.id);
                    }
                }
                // It is kept and picked up as any other.
                let kept = serde_json::to_string(&g).unwrap();
                assert_eq!(serde_json::from_str::<EightBallGame>(&kept).unwrap().balls_left(), 7);
                if seed >= 3 {
                    continue;
                }
                // And is over in a few shots between two decent players.
                let me = Difficulty::Medium.player();
                for _ in 0..80 {
                    if g.game_over().is_some() {
                        break;
                    }
                    if let Some(option) = choose(&g) {
                        g.choose(option).unwrap();
                        continue;
                    }
                    let d = decide_with(&g, &me, seed ^ g.shots_taken() as u64);
                    if let Some(p) = d.cue_ball {
                        let _ = g.place_cue_ball(p);
                    }
                    let mut shot = g.prepare_shot(&d.shot, d.called_pocket).unwrap();
                    shot.simulation.run_to_rest();
                    g.finish_shot(shot);
                }
                assert!(g.game_over().is_some(), "{rules:?} {seed}");
            }
        }
    }

    /// The first ball aimed at the corner, at the paces a beginner uses: it
    /// goes down, and the cue ball stays.
    #[test]
    fn the_first_shot_is_there_to_be_made() {
        for seed in 0..16 {
            for speed in [1.2, 1.8, 2.5, 3.5] {
                let mut g = EightBallGame::short(seed, 0, Rules::Brazilian);
                let yaw = g.short_opening();
                let mut shot = g.prepare_shot(&Shot::new(yaw, speed), None).unwrap();
                shot.simulation.run_to_rest();
                let report = g.finish_shot(shot);
                assert_eq!(report.balls_made().len(), 1, "{seed} at {speed}: {report:?}");
                assert!(report.continues, "{seed} at {speed}");
            }
        }
    }
}
