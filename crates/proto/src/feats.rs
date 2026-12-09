//! The feats behind the secret achievements: what a player did in one game,
//! read from its replay once it ends (the server replays every rated game
//! anyway, for the shot analysis). Shared so that a test can play a game
//! and see what it earns.
//!
//! A feat of skill counts whatever the result (three balls with one shot is
//! three balls with one shot); those about turning a game round need the
//! win, on the table (not a resignation nor a game left).

use snook_legend_core::{BallId, Event, GameOverReason, Group, PocketId, Shot};

use crate::replay::{Replay, Stroke, apply_with_events};

/// Six balls behind: the opponent had made six more of their group.
pub const COMEBACK_BEHIND: usize = 6;
/// Balls of one's own group still on the table when the opponent was on
/// the 8, for a last stand.
pub const LAST_STAND_LEFT: usize = 5;
/// Shots (both players') in a marathon.
pub const MARATHON_SHOTS: usize = 60;
/// Fouls of the winner in an ugly win.
pub const UGLY_FOULS: usize = 4;
/// Balls made on the break for a thunder break.
pub const THUNDER_BREAK: usize = 5;
/// Shots of one's own, every one of them a ball made, for a flawless win.
pub const FLAWLESS_SHOTS: usize = 5;
/// A massé: the cue raised this far (degrees), with side spin.
pub const MASSE_ELEVATION: f64 = 30.0;
/// The side spin of a massé (a fraction of the most there is).
pub const MASSE_SIDE: f64 = 0.3;
/// Cushions the 8 goes off before it drops, for a banked eight.
pub const BANK_EIGHT_CUSHIONS: usize = 2;

/// The secret achievements `seat` earned in the game `replay` (codes of
/// [`crate::ACHIEVEMENTS`]). Errors when the replay can't be played back.
pub fn detect(replay: &Replay, seat: usize) -> Result<Vec<&'static str>, String> {
    let seat = seat % 2;
    let other = 1 - seat;
    let mut game = replay.start();
    let mut feats: Vec<&'static str> = Vec::new();
    let add = |code: &'static str, feats: &mut Vec<&'static str>| {
        if !feats.contains(&code) {
            feats.push(code);
        }
    };
    let (mut shots, mut fouls) = (0usize, 0usize);
    let (mut behind, mut stand) = (false, false);
    // The opponent broke, and has not shot since.
    let mut stolen = replay.breaker % 2 == other;
    let mut first = true;
    // Every shot of one's own made a ball (and kept the table, or won).
    let (mut flawless, mut mine) = (true, 0usize);
    for stroke in &replay.strokes {
        let turn = game.current_player();
        if matches!(stroke, Stroke::TimeFoul) && turn == seat {
            flawless = false;
        }
        let Some((report, events)) = apply_with_events(&mut game, stroke)? else { continue };
        shots += 1;
        if report.shooter == seat {
            mine += 1;
            let won = report
                .game_over
                .is_some_and(|o| o.winner == seat && o.reason == GameOverReason::PocketedEight);
            if report.is_foul() || !(report.continues || won) {
                flawless = false;
            }
            if won {
                if eight_cushions(&events) >= BANK_EIGHT_CUSHIONS {
                    add("secret_bank_eight", &mut feats);
                }
                if report.first_contact == Some(BallId::EIGHT) && cue_cushions(&events) > 0 {
                    add("secret_kick_eight", &mut feats);
                }
            }
            if let Stroke::Shot { shot, .. } = stroke
                && !report.was_break
                && is_masse(shot)
                && !report.balls_made().is_empty()
            {
                add("secret_masse", &mut feats);
            }
        }
        if report.shooter == other && !first {
            stolen = false;
        }
        first = false;
        if report.shooter == seat {
            if report.is_foul() {
                fouls += 1;
            }
            let objects: Vec<(BallId, PocketId)> =
                report.pocketed.iter().copied().filter(|(b, _)| b.is_object()).collect();
            if report.was_break {
                if objects.len() >= THUNDER_BREAK {
                    add("secret_thunder_break", &mut feats);
                }
                if replay.rules == snook_legend_core::Rules::Official
                    && objects.iter().any(|(b, _)| *b == BallId::EIGHT)
                {
                    add("secret_spotted_eight", &mut feats);
                }
            } else if !report.is_foul() {
                if report.balls_made().iter().filter(|b| **b != BallId::EIGHT).count() >= 3 {
                    add("secret_three_in_one", &mut feats);
                }
                let mut pockets: Vec<PocketId> = objects.iter().map(|(_, p)| *p).collect();
                pockets.sort();
                pockets.dedup();
                if pockets.len() >= 4 {
                    add("secret_four_corners", &mut feats);
                }
            }
        }
        if let (Some(mine), Some(theirs)) = (game.group_of(seat), game.group_of(other))
            && game.game_over().is_none()
        {
            let (left, their_left) = (left(&game, mine), left(&game, theirs));
            behind |= left >= their_left + COMEBACK_BEHIND;
            stand |= their_left == 0 && left >= LAST_STAND_LEFT;
        }
    }
    let won = game.game_over().is_some_and(|o| {
        o.winner == seat
            && !matches!(o.reason, GameOverReason::Resignation | GameOverReason::Abandoned)
    });
    if won {
        if behind {
            add("secret_comeback", &mut feats);
        }
        if stand {
            add("secret_last_stand", &mut feats);
        }
        if stolen {
            add("secret_steal", &mut feats);
        }
        if shots >= MARATHON_SHOTS {
            add("secret_marathon", &mut feats);
        }
        if fouls >= UGLY_FOULS {
            add("secret_ugly", &mut feats);
        }
        if flawless && mine >= FLAWLESS_SHOTS {
            add("secret_flawless", &mut feats);
        }
    }
    Ok(feats)
}

/// A massé: the cue well raised, with side spin (as the cue can strike
/// it: a shot past what it can do counts as the most it can).
pub fn is_masse(shot: &Shot) -> bool {
    let shot = shot.sanitized(&snook_legend_core::PhysicsParams::default());
    shot.elevation.to_degrees() >= MASSE_ELEVATION - 1e-9 && shot.tip.x.abs() >= MASSE_SIDE
}

/// The cushions a ball was driven into (not a jaw, nor one it lay
/// against) before `until`.
fn cushions(events: &[Event], of: BallId, until: f64) -> usize {
    events
        .iter()
        .filter(|e| {
            matches!(e, Event::Cushion { ball, time, jaw: false, frozen: false, .. }
                if *ball == of && *time < until)
        })
        .count()
}

/// The cushions the 8 went off before it dropped.
fn eight_cushions(events: &[Event]) -> usize {
    let dropped = events.iter().find_map(|e| match e {
        Event::Pocketed { time, ball, .. } if *ball == BallId::EIGHT => Some(*time),
        _ => None,
    });
    dropped.map_or(0, |t| cushions(events, BallId::EIGHT, t))
}

/// The cushions the cue ball went off before it touched a ball.
fn cue_cushions(events: &[Event]) -> usize {
    let contact = events
        .iter()
        .find_map(|e| match e {
            Event::BallBall { time, a, b, .. } if *a == BallId::CUE || *b == BallId::CUE => {
                Some(*time)
            }
            _ => None,
        })
        .unwrap_or(f64::INFINITY);
    cushions(events, BallId::CUE, contact)
}

fn left(game: &snook_legend_core::EightBallGame, group: Group) -> usize {
    game.remaining(group).len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::apply;
    use snook_legend_core::{Rules, Shot};

    /// A whole game played by a simple, deterministic player: it aims at the
    /// first legal ball, a little off at times.
    fn play(seed: u64, rules: Rules) -> Replay {
        let mut replay = Replay::new(seed, 0, rules);
        let mut game = replay.start();
        for k in 0..300 {
            if game.game_over().is_some() {
                break;
            }
            if let Some(choice) = game.pending_choice() {
                let option = choice.options()[0];
                let stroke = Stroke::Choice { option };
                apply(&mut game, &stroke).unwrap();
                replay.strokes.push(stroke);
                continue;
            }
            let target = game.legal_targets().first().copied().unwrap_or(BallId::EIGHT);
            let cue = game.ball(BallId::CUE).xy();
            let to = game.ball(target).xy() - cue;
            let yaw = to.y.atan2(to.x) + ((k * 7919 % 13) as f64 - 6.0) * 0.004;
            let called = game.needs_called_pocket().then(|| game.nearest_pocket(target));
            let stroke =
                Stroke::Shot { shot: Shot::new(yaw, 2.5), called, cue_ball: None, timeout: false };
            if apply(&mut game, &stroke).is_err() {
                break;
            }
            replay.strokes.push(stroke);
        }
        replay
    }

    #[test]
    fn games_are_read_without_error_and_feats_are_rare() {
        let mut found = 0;
        for seed in 0..6 {
            for rules in [Rules::Brazilian, Rules::Official] {
                let replay = play(seed, rules);
                for seat in 0..2 {
                    let feats = detect(&replay, seat).unwrap();
                    found += feats.len();
                    for f in feats {
                        let a = crate::ACHIEVEMENTS.iter().find(|a| a.code == f).unwrap();
                        assert!(a.secret, "{f}");
                    }
                }
            }
        }
        // A clumsy player earns next to nothing.
        assert!(found <= 12, "{found} feats");
    }

    #[test]
    fn a_resigned_game_wins_no_feat_of_winning() {
        let mut replay = Replay::new(3, 1, Rules::Brazilian);
        replay.strokes.push(Stroke::Resign { seat: 1 });
        let feats = detect(&replay, 0).unwrap();
        assert!(!feats.contains(&"secret_steal"), "{feats:?}");
        assert!(feats.is_empty());
    }

    #[test]
    fn the_new_feats_read_the_shot() {
        let cushion = |time: f64, ball: BallId| Event::Cushion {
            time,
            ball,
            speed: 1.0,
            jaw: false,
            frozen: false,
        };
        let jaw = |time: f64, ball: BallId| Event::Cushion {
            time,
            ball,
            speed: 1.0,
            jaw: true,
            frozen: false,
        };
        let eight = BallId::EIGHT;
        let drop = Event::Pocketed { time: 3.0, ball: eight, pocket: PocketId::FootLeft };
        // Two cushions before the 8 drops; a jaw, or a cushion after, doesn't count.
        let banked = [cushion(1.0, eight), cushion(2.0, eight), jaw(2.9, eight), drop];
        assert_eq!(eight_cushions(&banked), 2);
        assert_eq!(eight_cushions(&[cushion(1.0, eight), drop, cushion(4.0, eight)]), 1);
        assert_eq!(eight_cushions(&[cushion(1.0, eight)]), 0, "not made");
        // The cue ball off a cushion before it touches a ball.
        let hit = Event::BallBall { time: 1.0, a: BallId::CUE, b: eight, speed: 1.0 };
        assert_eq!(cue_cushions(&[cushion(0.5, BallId::CUE), hit]), 1);
        assert_eq!(cue_cushions(&[hit, cushion(1.5, BallId::CUE)]), 0);
        // A massé: raised and with side spin; a jump or a swerve isn't one.
        let raised = |deg: f64, side: f64| {
            Shot::new(0.0, 2.0)
                .with_elevation(deg.to_radians())
                .with_tip(glam::DVec2::new(side, 0.0))
        };
        assert!(is_masse(&raised(60.0, -0.8)));
        assert!(!is_masse(&raised(60.0, 0.0)), "a jump");
        assert!(!is_masse(&raised(10.0, 1.0)), "a swerve");
        assert!(is_masse(&raised(30.0, 0.3)) && is_masse(&raised(90.0, 2.0)), "at the limits");
    }
}
