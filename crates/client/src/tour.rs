//! Development aid: walks through halls, tables and cues in one run, saving
//! pictures of each and how long a frame takes there.
//!
//! `SNOOK_LEGEND_TOUR=<file>` names a list of stops, one a line, words apart
//! by spaces (`-` keeps what the settings say):
//!
//! `<name> <hall> <table> <cue> <eye x,y,z,target x,y,z[,fov degrees]> [pictures] [seconds apart]`
//!
//! The pictures go to `SNOOK_LEGEND_TOUR_OUT` (the 3D scene alone), and the
//! game ends after the last stop.

use std::path::PathBuf;
use std::time::Instant;

use macroquad::prelude::*;

use crate::gfx::SceneCamera;

struct Stop {
    name: String,
    hall: Option<String>,
    table: Option<String>,
    cue: Option<String>,
    cam: Vec<f32>,
    shots: u32,
    gap: f32,
}

pub struct Tour {
    stops: std::collections::VecDeque<Stop>,
    out: PathBuf,
    /// Frames since the hall was ready, and when that was.
    settled: u32,
    since: Instant,
    taken: u32,
    last_shot: Instant,
    started: Instant,
    measured: bool,
}

/// Frames drawn before measuring (new textures reaching the card).
const WARM_UP: u32 = 12;
/// How long the frames are measured (seconds).
const MEASURE: f32 = 1.0;

impl Tour {
    pub fn from_env() -> Option<Tour> {
        let text = std::fs::read_to_string(crate::dev::var("SNOOK_LEGEND_TOUR")?).ok()?;
        let out = PathBuf::from(crate::dev::var("SNOOK_LEGEND_TOUR_OUT")?);
        let _ = std::fs::create_dir_all(&out);
        let stops = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let w: Vec<&str> = l.split_whitespace().collect();
                let some = |s: &str| (s != "-").then(|| s.to_string());
                Some(Stop {
                    name: w.first()?.to_string(),
                    hall: some(w.get(1)?),
                    table: some(w.get(2)?),
                    cue: some(w.get(3)?),
                    cam: w.get(4)?.split(',').filter_map(|x| x.parse().ok()).collect(),
                    shots: w.get(5).and_then(|n| n.parse().ok()).unwrap_or(1),
                    gap: w.get(6).and_then(|n| n.parse().ok()).unwrap_or(0.5),
                })
            })
            .collect();
        let now = Instant::now();
        Some(Tour {
            stops,
            out,
            settled: 0,
            since: now,
            taken: 0,
            last_shot: now,
            started: now,
            measured: false,
        })
    }

    /// The hall, table and cue of this stop, over the settings' own.
    pub fn dress(&self, hall: &mut String, table: &mut String) {
        let Some(s) = self.stops.front() else { return };
        if let Some(h) = &s.hall {
            hall.clone_from(h);
        }
        if let Some(t) = &s.table {
            table.clone_from(t);
        }
    }

    pub fn cue(&self) -> Option<&str> {
        self.stops.front()?.cue.as_deref()
    }

    pub fn camera(&self, cam: &mut SceneCamera) {
        let Some(s) = self.stops.front() else { return };
        if let [a, b, c, d, e, f, ..] = s.cam[..] {
            cam.eye = vec3(a, b, c);
            cam.target = vec3(d, e, f);
            cam.up = Vec3::Y;
            cam.fovy = s.cam.get(6).copied().unwrap_or(55.0).to_radians();
        }
    }

    /// After the scene is drawn. False once every stop is done.
    pub fn frame(&mut self, dressing: bool, picture: impl FnOnce() -> Option<Image>) -> bool {
        let Some(s) = self.stops.front() else { return false };
        if dressing {
            self.settled = 0;
            return true;
        }
        if self.settled == 0 {
            eprintln!("{}: ready after {:.1} s", s.name, self.started.elapsed().as_secs_f32());
        }
        self.settled += 1;
        if self.settled == WARM_UP {
            // (All that was asked of the card is done: a fair start.)
            finish_drawing();
            self.since = Instant::now();
        }
        if self.settled <= WARM_UP {
            return true;
        }
        if !self.measured {
            let t = self.since.elapsed().as_secs_f32();
            if t < MEASURE {
                return true;
            }
            finish_drawing();
            let t = self.since.elapsed().as_secs_f32();
            let n = self.settled - WARM_UP;
            println!("{} {:.2} ms {:.1} fps", s.name, t * 1000.0 / n as f32, n as f32 / t);
            self.measured = true;
        }
        if self.taken == 0 || self.last_shot.elapsed().as_secs_f32() >= s.gap {
            // SAFETY: a query of the context the game draws with, on its thread.
            let error = unsafe { miniquad::gl::glGetError() };
            if error != 0 {
                eprintln!("error: graphics card says {error:#x} at {}", s.name);
            }
            let Some(mut image) = picture() else {
                eprintln!("error: no picture of {}", s.name);
                return false;
            };
            for px in image.bytes.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
            let name = if s.shots > 1 {
                format!("{}-{}.png", s.name, self.taken)
            } else {
                format!("{}.png", s.name)
            };
            image.export_png(&self.out.join(name).to_string_lossy());
            self.taken += 1;
            self.last_shot = Instant::now();
        }
        if self.taken >= s.shots {
            self.stops.pop_front();
            self.settled = 0;
            self.taken = 0;
            self.measured = false;
            self.started = Instant::now();
        }
        !self.stops.is_empty()
    }
}

/// Waits until the graphics card has drawn everything asked of it.
fn finish_drawing() {
    // SAFETY: a call on the context the game draws with, on its thread.
    unsafe { miniquad::gl::glFinish() };
}
