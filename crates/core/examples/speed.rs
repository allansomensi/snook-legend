//! How long the computer takes to choose a shot and the physics to play one,
//! and a fingerprint of all that happened: a change meant only to make them
//! faster must leave the fingerprint as it was (the server plays every shot
//! again and compares).
//!
//! `cargo run --release -p snook_legend_core --example speed [games] [seed] [threads]`

use std::time::{Duration, Instant};

use snook_legend_core::ai::{self, Difficulty};
use snook_legend_core::personalities::PERSONALITIES;
use snook_legend_core::physics::Event;
use snook_legend_core::rules::{EightBallGame, Rules};

fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<u64>().ok());
    let games = args.next().unwrap_or(6);
    let first = args.next().unwrap_or(0);
    let threads = args.next().unwrap_or(1) as usize;
    let mut print = Fingerprint(0xcbf2_9ce4_8422_2325);
    let (mut thinking, mut playing) = (Duration::ZERO, Duration::ZERO);
    let (mut longest, mut shots) = (Duration::ZERO, 0u32);
    for seed in first..first + games {
        let rules = if seed % 2 == 0 { Rules::Brazilian } else { Rules::Official };
        let mut game = EightBallGame::new(seed, 0, rules);
        let some_one = PERSONALITIES[seed as usize % PERSONALITIES.len()].player;
        let players = [Difficulty::Hard.player(), some_one];
        for turn in 0..60 {
            if game.game_over().is_some() {
                break;
            }
            if let Some(option) = ai::choose(&game) {
                game.choose(option).expect("an option of the choice");
                continue;
            }
            let start = Instant::now();
            let d =
                ai::decide_on(&game, &players[game.current_player()], seed * 1000 + turn, threads);
            let took = start.elapsed();
            thinking += took;
            longest = longest.max(took);
            shots += 1;
            for v in [d.shot.yaw, d.shot.speed, d.shot.tip.x, d.shot.tip.y] {
                print.add(v);
            }
            if let Some(p) = d.cue_ball {
                game.place_cue_ball(p);
            }
            let start = Instant::now();
            let Ok(mut pending) = game.prepare_shot(&d.shot, d.called_pocket) else { break };
            pending.simulation.run_to_rest();
            playing += start.elapsed();
            for e in pending.simulation.events() {
                print.add(e.time());
                if let Event::BallBall { speed, .. } | Event::Cushion { speed, .. } = e {
                    print.add(*speed);
                }
            }
            let report = game.finish_shot(pending);
            print.add(report.pocketed.len() as f64);
            for b in game.balls() {
                print.add(b.position.x);
                print.add(b.position.y);
                print.add(b.orientation.x);
                print.add(b.orientation.w);
            }
        }
    }
    let each = |d: Duration| d.as_secs_f64() * 1000.0 / f64::from(shots.max(1));
    println!("{shots} shots, fingerprint {:016x}", print.0);
    println!("choosing: {:.1} ms each, {:.1} at most", each(thinking), longest.as_secs_f64() * 1e3);
    println!("playing: {:.2} ms each", each(playing));
}

/// FNV-1a over the bits of every number.
struct Fingerprint(u64);

impl Fingerprint {
    fn add(&mut self, v: f64) {
        for byte in v.to_bits().to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
}
