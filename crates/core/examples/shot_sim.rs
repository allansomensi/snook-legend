//! One stroke from a position, without the game: what happens and where
//! each ball ends. For trying a stroke before a video records it
//! (`tools/lesson.py`): the balls as "ball:x,y;…" (0 is the cue ball), then
//! the direction in radians, the tip's x and y (-1 to 1), the speed in m/s
//! and, if any, the cue's elevation in radians.
//! `cargo run --release -p snook_legend_core --example shot_sim -- "0:-0.35,-0.15;1:0.19,0.1115" 0.451 0 -0.8 2.8`.
use glam::DVec2;
use snook_legend_core::{Ball, BallId, PhysicsParams, Shot, Simulation, Table};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        eprintln!("shot_sim \"ball:x,y;…\" <yaw> <tip x> <tip y> <speed> [elevation]");
        std::process::exit(2);
    }
    let table = Table::default();
    let r = table.spec.ball_radius;
    let balls: Vec<Ball> = a[0]
        .split(';')
        .map(|b| {
            let (id, at) = b.split_once(':').unwrap();
            let (x, y) = at.split_once(',').unwrap();
            Ball::at_rest(
                BallId(id.parse().unwrap()),
                DVec2::new(x.parse().unwrap(), y.parse().unwrap()),
                r,
            )
        })
        .collect();
    let f = |i: usize| a.get(i).map_or(0.0, |v| v.parse::<f64>().unwrap());
    let mut s = Simulation::new(table, PhysicsParams::default(), balls);
    let shot = Shot::new(f(1), f(4)).with_tip(DVec2::new(f(2), f(3))).with_elevation(f(5));
    s.strike(BallId::CUE, &shot).unwrap();
    let mut n = 0;
    let mut seen = 0;
    while !s.is_settled() && s.time() < 30.0 {
        s.step();
        for e in &s.events()[seen..] {
            println!("t={:.2} {:?}", s.time(), e);
        }
        seen = s.events().len();
        n += 1;
        if n % 200 == 0 {
            let c = s.balls[0].xy();
            println!("t={:.2} cue {:.3},{:.3}", s.time(), c.x, c.y);
        }
    }
    for b in &s.balls {
        println!(
            "end t={:.2} ball {} at {:.3},{:.3} {:?}",
            s.time(),
            b.id.0,
            b.xy().x,
            b.xy().y,
            b.status
        );
    }
}
