//! A shot on a table laid out by hand, as numbers: what was hit, what
//! went down, where everything stopped, and where the balls were on the
//! way. For choreographing a trailer's shots (see `tools/trailer/`).
//!
//!     cargo run --release -p snook_legend_core --example shot_lab -- \
//!         "0:-0.6:0,8:0.9:0.2" <yaw°> <speed> <tip x> <tip y> <elevation°> [sample s]
//!
//! Balls are `id:x:y` (table coordinates, metres); `rack` is the racked
//! table (the cue ball on the head spot unless given as `rack,0:x:y`).
//! Several shots can be tried at once: more groups of five numbers.
//! Prints one line of JSON per shot.
use glam::DVec2;
use snook_legend_core::{
    Ball, BallId, EightBallGame, Event, PhysicsParams, Rules, Shot, Simulation, Table,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let table = Table::default();
    let r = table.spec.ball_radius;
    let layout = args.first().cloned().unwrap_or_default();
    let mut balls: Vec<Ball> = Vec::new();
    let mut is_break = false;
    for part in layout.split(',') {
        if part == "rack" {
            let game = EightBallGame::new(1, 0, Rules::Official);
            balls = game.balls().to_vec();
            is_break = true;
            continue;
        }
        let f: Vec<f64> = part.split(':').filter_map(|v| v.parse().ok()).collect();
        if f.len() == 3 {
            let id = BallId(f[0] as u8);
            let ball = Ball::at_rest(id, DVec2::new(f[1], f[2]), r);
            match balls.iter_mut().find(|b| b.id == id) {
                Some(b) => *b = ball,
                None => balls.push(ball),
            }
        }
    }
    let nums: Vec<f64> = args[1..].iter().filter_map(|v| v.parse().ok()).collect();
    let sample = if nums.len() % 5 == 1 { nums[nums.len() - 1] } else { 0.0 };
    let params = PhysicsParams::default();
    for shot in nums.chunks_exact(5) {
        let shot = Shot {
            yaw: shot[0].to_radians(),
            speed: shot[1],
            tip: DVec2::new(shot[2], shot[3]),
            elevation: shot[4].to_radians(),
        }
        .sanitized_for(&params, is_break);
        let mut sim = Simulation::new(table.clone(), params, balls.clone());
        if sim.strike(BallId::CUE, &shot).is_err() {
            println!("{{\"error\":\"strike\"}}");
            continue;
        }
        let mut path = Vec::new();
        let mut next = 0.0;
        let mut moving = true;
        while moving && sim.time() < params.max_shot_duration {
            if sample > 0.0 && sim.time() >= next {
                let row: Vec<String> = sim
                    .balls
                    .iter()
                    .map(|b| {
                        format!(
                            "[{},{:.4},{:.4},{:.4}]",
                            b.id.0, b.position.x, b.position.y, b.position.z
                        )
                    })
                    .collect();
                path.push(format!("[{:.3},[{}]]", sim.time(), row.join(",")));
                next += sample;
            }
            moving = sim.advance(params.time_step);
        }
        let events: Vec<String> = sim
            .events()
            .iter()
            .map(|e| match *e {
                Event::BallBall { time, a, b, speed } => {
                    format!("[\"hit\",{time:.4},{},{},{speed:.3}]", a.0, b.0)
                }
                Event::Cushion { time, ball, speed, jaw, .. } => {
                    format!(
                        "[\"{}\",{time:.4},{},{speed:.3}]",
                        if jaw { "jaw" } else { "rail" },
                        ball.0
                    )
                }
                Event::Slate { time, ball, speed } => {
                    format!("[\"slate\",{time:.4},{},{speed:.3}]", ball.0)
                }
                Event::Pocketed { time, ball, pocket } => {
                    format!("[\"pot\",{time:.4},{},\"{}\"]", ball.0, pocket.name())
                }
                Event::OffTable { time, ball } => format!("[\"off\",{time:.4},{}]", ball.0),
            })
            .collect();
        let rest: Vec<String> = sim
            .balls
            .iter()
            .map(|b| {
                format!("[{},{:.4},{:.4},{}]", b.id.0, b.position.x, b.position.y, b.in_play())
            })
            .collect();
        println!(
            "{{\"time\":{:.3},\"events\":[{}],\"rest\":[{}],\"path\":[{}]}}",
            sim.time(),
            events.join(","),
            rest.join(","),
            path.join(",")
        );
    }
}
