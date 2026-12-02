//! Development aid: directs the recorder (`record.rs`) for a trailer's
//! shots, from a script (`SNOOK_LEGEND_DIRECTOR=<file>`, see
//! `tools/trailer/`).
//!
//! The script is plain text, a setting per line:
//!
//! - `row <dt> <eye x y z> <target x y z> <fov°> <focus> <aperture> <roll°>`:
//!   one line per frame of the video: the game's time that frame takes
//!   (1/60 s is real time, less is slow motion), the camera (world
//!   coordinates, metres), the distance in focus and the radius of the lens
//!   (0: everything sharp). Without rows the game's own camera films.
//! - `fps <n>`: frames a second of the video (60 unless said).
//! - `sub <n>`: pictures drawn per frame of the video and averaged (in
//!   linear light): each from another point of the lens and a moment later
//!   while the shutter is open, which gives depth of field, motion blur and
//!   smooth edges, as a film camera would.
//! - `shutter <0..1>`: the part of a frame's time the shutter is open.
//! - `clean 1`: films the table without the interface over it.
//! - `dry 1`: nothing is drawn or filmed, only the log is written (to find
//!   when things happen).
//! - `log <file>`: where every ball is at each frame, and what was heard.
//! - `pitch <e>`: sounds in slow motion are lowered by speed^e (0: not).
//! - `cue 0`: no cue stick; `guides 0`: no aiming guides.
//! - `rack`: the balls racked (a break); `ball <id> <x> <y>`: a table laid
//!   out by hand (table coordinates, metres; the other balls are off it).
//! - `current <seat>`, `groups <solids|stripes>` (seat 0's group).
//! - `stroke <yaw°> <speed> <tip x> <tip y> <elevation°> [pocket|-] [cue x y]`:
//!   the strokes played on it, in order.
//!
//! Release builds ignore all of it.

use macroquad::prelude::*;
use snook_legend_core::{PocketId, Shot};
use snook_legend_proto::replay::Stroke;

use crate::gfx::SceneCamera;

/// One frame of the video.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// The game's time this frame takes (s).
    pub dt: f64,
    pub eye: Vec3,
    pub target: Vec3,
    /// Vertical field of view (radians).
    pub fovy: f32,
    /// Distance from the eye of what is sharp (m).
    pub focus: f32,
    /// Radius of the lens (m).
    pub aperture: f32,
    /// Roll about the line of sight (radians).
    pub roll: f32,
}

#[derive(Debug, Default)]
pub struct Director {
    pub rows: Vec<Row>,
    /// Frames a second of the video (none: the recorder's own).
    pub fps: Option<f64>,
    pub sub: u32,
    pub shutter: f32,
    pub clean: bool,
    pub dry: bool,
    pub log: Option<String>,
    pub pitch: f32,
    pub hide_cue: bool,
    pub hide_guides: bool,
    /// A table laid out by hand (or the rack) and what is played on it.
    pub table: Option<Layout>,
}

#[derive(Debug, Default, Clone)]
pub struct Layout {
    /// None: the rack.
    pub balls: Option<Vec<(u8, f64, f64)>>,
    pub strokes: Vec<Stroke>,
    pub current: usize,
    /// Seat 0 plays the stripes.
    pub stripes: bool,
}

fn pocket(name: &str) -> Option<PocketId> {
    Some(match name {
        "head_left" | "hl" => PocketId::HeadLeft,
        "head_right" | "hr" => PocketId::HeadRight,
        "side_left" | "sl" => PocketId::SideLeft,
        "side_right" | "sr" => PocketId::SideRight,
        "foot_left" | "fl" => PocketId::FootLeft,
        "foot_right" | "fr" => PocketId::FootRight,
        _ => return None,
    })
}

impl Director {
    /// The script `SNOOK_LEGEND_DIRECTOR` names, if any.
    pub fn from_env() -> Option<Director> {
        let path = crate::dev::var("SNOOK_LEGEND_DIRECTOR").filter(|p| !p.is_empty())?;
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("director: {path}: {e}");
                return None;
            }
        };
        Some(Director::parse(&text))
    }

    pub fn parse(text: &str) -> Director {
        let mut d = Director { sub: 1, shutter: 0.5, pitch: 0.5, ..Default::default() };
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let mut words = line.split_whitespace();
            let Some(key) = words.next() else { continue };
            let rest: Vec<&str> = words.collect();
            let nums: Vec<f64> = rest.iter().filter_map(|w| w.parse().ok()).collect();
            let on = || nums.first().is_none_or(|v| *v != 0.0);
            match key {
                "row" if nums.len() >= 11 => {
                    let f = |i: usize| nums[i] as f32;
                    d.rows.push(Row {
                        dt: nums[0],
                        eye: vec3(f(1), f(2), f(3)),
                        target: vec3(f(4), f(5), f(6)),
                        fovy: f(7).to_radians(),
                        focus: f(8),
                        aperture: f(9),
                        roll: f(10).to_radians(),
                    });
                }
                "fps" => d.fps = nums.first().copied().filter(|v| *v >= 1.0),
                "sub" => d.sub = nums.first().map_or(1, |v| *v as u32).clamp(1, 256),
                "shutter" => d.shutter = nums.first().map_or(0.5, |v| *v as f32).clamp(0.0, 1.0),
                "clean" => d.clean = on(),
                "dry" => d.dry = on(),
                "pitch" => d.pitch = nums.first().map_or(0.5, |v| *v as f32),
                "cue" => d.hide_cue = !on(),
                "guides" => d.hide_guides = !on(),
                "log" => d.log = rest.first().map(|s| s.to_string()),
                "rack" => {
                    d.table.get_or_insert_with(Layout::default).balls = None;
                }
                "ball" if nums.len() >= 3 => {
                    let t = d.table.get_or_insert_with(Layout::default);
                    t.balls.get_or_insert_with(Vec::new).push((nums[0] as u8, nums[1], nums[2]));
                }
                "current" => {
                    d.table.get_or_insert_with(Layout::default).current =
                        nums.first().map_or(0, |v| *v as usize) % 2;
                }
                "groups" => {
                    d.table.get_or_insert_with(Layout::default).stripes =
                        rest.first().is_some_and(|w| *w == "stripes");
                }
                "stroke" if nums.len() >= 5 => {
                    let shot = Shot {
                        yaw: nums[0].to_radians(),
                        speed: nums[1],
                        tip: ::glam::DVec2::new(nums[2], nums[3]),
                        elevation: nums[4].to_radians(),
                    };
                    let called = rest.get(5).and_then(|w| pocket(w));
                    // (The cue ball's place when it is in hand: the last two.)
                    let cue_ball = match (rest.get(6), rest.get(7)) {
                        (Some(x), Some(y)) => match (x.parse(), y.parse()) {
                            (Ok(x), Ok(y)) => Some(::glam::DVec2::new(x, y)),
                            _ => None,
                        },
                        _ => None,
                    };
                    d.table.get_or_insert_with(Layout::default).strokes.push(Stroke::Shot {
                        shot,
                        called,
                        cue_ball,
                        timeout: false,
                    });
                }
                _ => eprintln!("director: ignoring `{line}`"),
            }
        }
        d
    }

    /// The camera of frame `at` (and a part of the next: the shutter is
    /// open for a while), seen from point `k` of `n` of the lens. `turn`
    /// turns the points on the lens (another per frame: what is left of
    /// the pattern is fine grain, not ghosts).
    pub fn camera(&self, at: f64, k: u32, n: u32, turn: u32) -> Option<SceneCamera> {
        let last = self.rows.len().checked_sub(1)?;
        let i = (at.floor().max(0.0) as usize).min(last);
        let j = (i + 1).min(last);
        let f = (at - i as f64).clamp(0.0, 1.0) as f32;
        let (a, b) = (&self.rows[i], &self.rows[j]);
        let eye = a.eye.lerp(b.eye, f);
        let target = a.target.lerp(b.target, f);
        let fovy = a.fovy + (b.fovy - a.fovy) * f;
        let focus = a.focus + (b.focus - a.focus) * f;
        let aperture = a.aperture + (b.aperture - a.aperture) * f;
        let roll = a.roll + (b.roll - a.roll) * f;
        let dir = (target - eye).try_normalize().unwrap_or(Vec3::NEG_Z);
        let right = dir.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up0 = right.cross(dir);
        // Rolled about the line of sight.
        let (s, c) = roll.sin_cos();
        let up = up0 * c + right * s;
        let right = dir.cross(up);
        if n <= 1 {
            return Some(SceneCamera { eye, target, up, fovy });
        }
        // What is in focus stays where it is, seen from another point of
        // the lens, and a fraction of a pixel aside (smooth edges).
        let focus = if focus > 0.0 { focus } else { eye.distance(target) };
        let sharp = eye + dir * focus;
        let (lx, ly) = lens_point(k, n, turn);
        let (jx, jy) = (halton(k + 1 + turn * 7, 5) - 0.5, halton(k + 1 + turn * 7, 7) - 0.5);
        let pixel = 2.0 * focus * (fovy * 0.5).tan() / screen_height().max(1.0);
        Some(SceneCamera {
            eye: eye + (right * lx + up * ly) * aperture,
            target: sharp + (right * jx + up * jy) * pixel,
            up,
            fovy,
        })
    }
}

/// The radical inverse of `i` in `base`.
fn halton(mut i: u32, base: u32) -> f32 {
    let (mut f, mut r) = (1.0f32, 0.0f32);
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// Point `k` of `n` on the unit disc, evenly spread (a sunflower), the
/// whole pattern turned by `turn` golden angles.
fn lens_point(k: u32, n: u32, turn: u32) -> (f32, f32) {
    const GOLDEN: f32 = 2.399_963_2;
    let r = ((k as f32 + 0.5) / n as f32).sqrt();
    let a = k as f32 * GOLDEN + turn as f32 * std::f32::consts::FRAC_PI_3 * GOLDEN;
    (r * a.cos(), r * a.sin())
}
