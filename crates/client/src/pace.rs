//! How many frames a second a phone draws.
//!
//! Drawing the 3D table sixty times a second for as long as the game is
//! open warms a phone up and drains its battery, though most of the time
//! nothing on its screen moves: the player reads, chats or thinks about
//! the next shot. So a phone draws as often as what is on the screen needs
//! ([`Pace`]), up to what the graphics quality allows ([`fps`]), and sleeps
//! the rest of each frame. A touch, rolling balls, the computer or the
//! opponent at the table, the interface moving or the camera turning bring
//! the full rate back at once.
//!
//! While something moves, a phone that can't draw sixty frames a second at
//! the scene's usual resolution gets a scene in fewer pixels, a step at a
//! time, until it can ([`Governor`]); the interface over it stays sharp.
//!
//! A computer draws as its screen does (vertical sync); development builds
//! pace it like a phone with `SNOOK_LEGEND_PACE=1`.

use std::time::{Duration, Instant};

use macroquad::prelude::*;

use crate::config::Quality;
use crate::gfx::SceneCamera;

/// What is on the screen now, for how often it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// A finger on the screen (or just lifted), balls rolling, a player at
    /// the table, the interface moving: drawn as smoothly as the quality
    /// allows.
    Busy,
    /// Nothing moving, the last touch a moment ago.
    Calm,
    /// Nothing moving for a while (the player reading, away, the game left
    /// on the menu).
    Still,
}

/// After a touch (or a key), the game is busy this long (seconds): what the
/// touch started (a screen coming in, a list sliding) is drawn whole.
const BUSY_AFTER_INPUT: f32 = 1.5;
/// Calm this long since the last touch (seconds), and the game is still.
const STILL_AFTER: f32 = 12.0;
/// The most the picture may move between two frames when nothing is busy
/// (pixels): a camera turning faster than this gets more frames. Low, for
/// modest phones, takes slightly larger steps.
fn most_step_px(quality: Quality) -> f32 {
    if quality == Quality::Low { 6.0 } else { 4.0 }
}

/// The pace from the seconds since the last touch and whether something is
/// moving.
pub fn pace(since_input: f32, busy: bool) -> Pace {
    if busy || since_input < BUSY_AFTER_INPUT {
        Pace::Busy
    } else if since_input < STILL_AFTER {
        Pace::Calm
    } else {
        Pace::Still
    }
}

/// The most frames a second at `quality` when busy (`None`: as many as the
/// screen shows). Low is for modest phones: sixty for as long as they can
/// (`low_60`), or thirty, half the work, when the player prefers the
/// battery or the phone can't do better.
fn busy_fps(quality: Quality, low_60: bool) -> Option<u32> {
    match quality {
        Quality::Low if !low_60 => Some(30),
        Quality::Low | Quality::Medium | Quality::High => Some(60),
        Quality::Ultra => None,
    }
}

/// The most frames a second at `quality` and `pace`, with the camera
/// moving the picture `camera_px` pixels a second (`None`: as many as the
/// screen shows). Ultra is for the strongest phones and keeps more.
/// `alive`: the scenery moves by itself (water, fire, snow): slow things,
/// that read as motion at half the rate of a game's.
pub fn fps(quality: Quality, low_60: bool, pace: Pace, camera_px: f32, alive: bool) -> Option<u32> {
    let busy = busy_fps(quality, low_60);
    let base = match (pace, quality) {
        (Pace::Busy, _) => return busy,
        (Pace::Calm, Quality::Ultra) => 60,
        (Pace::Calm, Quality::Low) => 20,
        (Pace::Calm, _) => 30,
        (Pace::Still, Quality::Ultra) => 30,
        (Pace::Still, _) if alive => 24,
        (Pace::Still, _) => 15,
    };
    // A camera turning (the menu's slow orbit) is drawn in steps small
    // enough to read as motion, not as a jerk.
    let needed = camera_px / most_step_px(quality);
    let wanted = [15, 20, 30, 60].into_iter().find(|&f| f as f32 >= needed).unwrap_or(60);
    let fps = base.max(wanted);
    Some(busy.map_or(fps, |b| fps.min(b)))
}

/// How fast the picture moves (pixels a second, roughly) from the camera
/// `before` to `now` in `dt` seconds, on a screen `height` pixels tall.
pub fn camera_px(before: &SceneCamera, now: &SceneCamera, dt: f32, height: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    let per_radian = height / now.fovy.max(0.01);
    let look_before = (before.target - before.eye).normalize_or_zero();
    let look_now = (now.target - now.eye).normalize_or_zero();
    // (atan2: exact for the small angles of a frame, nothing when still.)
    let turned = look_before.cross(look_now).length().atan2(look_before.dot(look_now));
    // Moving sideways or closer, seen against what it looks at.
    let distance = (now.target - now.eye).length().max(0.05);
    let moved = (now.eye - before.eye).length() / distance;
    // Zooming: the edges of the picture move most.
    let zoomed = (now.fovy - before.fovy).abs() / now.fovy.max(0.01) * 0.5;
    // (Circling what it looks at, as the menu does, the far walls move with
    // the turn and the near edge of the table about as much the other way:
    // the larger of the two, not their sum.)
    turned.max(moved) * per_radian / dt + zoomed * height / dt
}

/// The graphics for a computer or a phone (`phone`) that drew `fps` frames
/// a second on the menu at `quality`, the first time the game started
/// (`None`: keep them). A phone's screen shows 60 at most, and a game
/// costs more than the menu: below 40 it goes to Low, and a phone below 55
/// leaves High or Ultra for Medium, or it would warm up.
pub fn graphics_for(fps: f32, quality: Quality, phone: bool) -> Option<Quality> {
    let (low, medium) = if phone { (40.0, 55.0) } else { (22.0, 40.0) };
    if fps < low && quality > Quality::Low {
        Some(Quality::Low)
    } else if fps < medium && quality > Quality::Medium {
        Some(Quality::Medium)
    } else {
        None
    }
}

/// Holds sixty frames a second on a phone by drawing the 3D scene in fewer
/// pixels: how long the frames take while something moves says when to go
/// down a step; going back up is tried now and then, less and less often
/// when it fails. A phone that can't keep up even with the fewest pixels
/// gets a steady thirty instead (Low only): uneven frames look worse.
#[derive(Debug, Clone)]
pub struct Governor {
    /// Steps down from the quality's own resolution.
    step: usize,
    /// The frames of the window being measured: how many, and their time.
    frames: u32,
    time: f32,
    /// Good windows in a row, and how many before trying a step up.
    good: u32,
    patience: u32,
    /// The last change was a step up (still to prove itself).
    trying: bool,
    /// Slow windows in a row on the last step.
    hopeless: u32,
    thirty: bool,
    quality: Option<Quality>,
}

impl Default for Governor {
    fn default() -> Self {
        Governor {
            step: 0,
            frames: 0,
            time: 0.0,
            good: 0,
            patience: FIRST_PATIENCE,
            trying: false,
            hopeless: 0,
            thirty: false,
            quality: None,
        }
    }
}

/// The share of the quality's resolution at each step (each side's).
const STEPS: [f32; 5] = [1.0, 0.88, 0.77, 0.68, 0.6];
/// Frames measured together: a third of a second at sixty.
const WINDOW: u32 = 20;
/// Longer than this a frame, on average, and a window missed sixty (one
/// frame late in eight).
const SLOW: f32 = 1.125 / 60.0;
/// A single frame this long is a hitch (a screen loading), not the pace.
const HITCH: f32 = 0.12;
/// Good windows before the first step up is tried (some fifteen seconds of
/// motion), and the most it grows to.
const FIRST_PATIENCE: u32 = 45;
const MOST_PATIENCE: u32 = 720;
/// Slow windows on the last step before a steady thirty.
const GIVE_UP: u32 = 6;

impl Governor {
    /// The share of the quality's resolution to draw the scene at.
    pub fn scale(&self) -> f32 {
        STEPS[self.step]
    }

    /// Sixty was given up on this phone (until the game is opened again or
    /// the quality changes).
    pub fn gave_up(&self) -> bool {
        self.thirty
    }

    /// A frame drawn while something moves, meant to take a sixtieth of a
    /// second, that took `dt`.
    pub fn frame(&mut self, quality: Quality, dt: f32) {
        if self.quality != Some(quality) {
            *self = Governor { quality: Some(quality), ..Governor::default() };
        }
        if self.thirty || dt <= 0.0 || dt > HITCH {
            return;
        }
        self.frames += 1;
        self.time += dt;
        if self.frames < WINDOW {
            return;
        }
        let slow = self.time / self.frames as f32 > SLOW;
        self.rest();
        if slow {
            self.good = 0;
            if self.trying {
                // One step too many: back, and longer until the next try.
                self.trying = false;
                self.patience = (self.patience * 2).min(MOST_PATIENCE);
            }
            if self.step + 1 < STEPS.len() {
                self.step += 1;
            } else {
                self.hopeless += 1;
                self.thirty = quality == Quality::Low && self.hopeless >= GIVE_UP;
            }
            return;
        }
        self.hopeless = 0;
        self.good += 1;
        if self.good >= 6 {
            self.trying = false;
        }
        if self.step > 0 && self.good >= self.patience {
            self.good = 0;
            self.step -= 1;
            self.trying = true;
        }
    }

    /// Nothing to measure (the pace went down, the screen changed): the
    /// window starts over.
    pub fn rest(&mut self) {
        self.frames = 0;
        self.time = 0.0;
    }
}

/// Paces the frames (see the module's notes).
pub struct Pacer {
    pub governor: Governor,
    /// The input subscriber (macroquad's), to see every touch and key; none
    /// when frames aren't paced (a computer: its events would pile up).
    subscriber: Option<usize>,
    last_input: Instant,
    /// When the last frame's wait was over (when it was due).
    last_frame: Option<Instant>,
    /// When the last frame came to its end (before its wait): the camera
    /// moved over the time from one to the next.
    last_end: Option<Instant>,
    camera: Option<SceneCamera>,
    /// The last frame was one of sixty a second.
    was_60: bool,
}

impl Pacer {
    pub fn new() -> Pacer {
        let on = crate::channel::ANDROID || crate::dev::flag("SNOOK_LEGEND_PACE");
        Pacer {
            governor: Governor::default(),
            subscriber: on.then(macroquad::input::utils::register_input_subscriber),
            last_input: Instant::now(),
            last_frame: None,
            last_end: None,
            camera: None,
            was_60: false,
        }
    }

    /// The end of a frame, before it goes to the screen: waits as long as
    /// the pace leaves to spare. `busy`: something is moving (see
    /// [`Pace::Busy`]); `alive`: the scenery moves (see [`fps`]); `cam`: the scene's camera this frame; `measuring`:
    /// the first start measures the graphics, at full speed; `low_60`: Low
    /// aims for sixty (see `Config::low_at_60`).
    pub fn end_frame(
        &mut self,
        quality: Quality,
        low_60: bool,
        busy: bool,
        alive: bool,
        cam: &SceneCamera,
        measuring: bool,
    ) {
        let Some(subscriber) = self.subscriber else { return };
        if touched(subscriber) || !touches().is_empty() {
            self.last_input = Instant::now();
        }
        let now = Instant::now();
        let dt = self.last_end.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        let camera = self.camera.replace(*cam);
        let camera = camera.map_or(0.0, |c| camera_px(&c, cam, dt, screen_height()));
        let pace = pace(self.last_input.elapsed().as_secs_f32(), busy);
        let low_60 = low_60 && !self.governor.gave_up();
        let target = if measuring { None } else { fps(quality, low_60, pace, camera, alive) };
        // (The whole of a frame at full pace, from one end to the next: the
        // graphics card's share shows as the wait for the screen.)
        if target == Some(60) && pace == Pace::Busy && self.was_60 {
            self.governor.frame(quality, dt);
        } else {
            self.governor.rest();
        }
        self.was_60 = target == Some(60) && pace == Pace::Busy;
        let mut end = Instant::now();
        if let (Some(fps), Some(last)) = (target, self.last_frame) {
            let due = last + Duration::from_secs_f64(1.0 / f64::from(fps));
            if due > end {
                std::thread::sleep(due - end);
                // (From when it was due, not when the sleep ended: frames
                // keep an even beat against the screen's, not one drifting
                // by a sleep's lateness.)
                end = due;
            }
        }
        self.last_frame = Some(end);
    }
}

/// Whether a finger, the mouse or a key did anything since the last call.
fn touched(subscriber: usize) -> bool {
    use macroquad::miniquad::{EventHandler, KeyMods, TouchPhase};
    struct Seen(bool);
    impl EventHandler for Seen {
        fn update(&mut self) {}
        fn draw(&mut self) {}
        fn mouse_motion_event(&mut self, _: f32, _: f32) {
            self.0 = true;
        }
        fn mouse_wheel_event(&mut self, _: f32, _: f32) {
            self.0 = true;
        }
        fn mouse_button_down_event(&mut self, _: MouseButton, _: f32, _: f32) {
            self.0 = true;
        }
        fn mouse_button_up_event(&mut self, _: MouseButton, _: f32, _: f32) {
            self.0 = true;
        }
        fn char_event(&mut self, _: char, _: KeyMods, _: bool) {
            self.0 = true;
        }
        fn key_down_event(&mut self, _: KeyCode, _: KeyMods, _: bool) {
            self.0 = true;
        }
        fn key_up_event(&mut self, _: KeyCode, _: KeyMods) {
            self.0 = true;
        }
        fn touch_event(&mut self, _: TouchPhase, _: u64, _: f32, _: f32) {
            self.0 = true;
        }
    }
    let mut seen = Seen(false);
    macroquad::input::utils::repeat_all_miniquad_input(&mut seen, subscriber);
    seen.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_or_motion_is_busy_then_calm_then_still() {
        assert_eq!(pace(0.0, false), Pace::Busy);
        assert_eq!(pace(1.0, false), Pace::Busy);
        assert_eq!(pace(2.0, false), Pace::Calm);
        assert_eq!(pace(60.0, false), Pace::Still);
        assert_eq!(pace(60.0, true), Pace::Busy);
    }

    #[test]
    fn each_quality_has_its_rates() {
        let still = |q| fps(q, false, Pace::Still, 0.0, false);
        let calm = |q| fps(q, false, Pace::Calm, 0.0, false);
        let busy = |q| fps(q, false, Pace::Busy, 0.0, false);
        assert_eq!(busy(Quality::Low), Some(30));
        assert_eq!(fps(Quality::Low, true, Pace::Busy, 0.0, false), Some(60));
        assert_eq!(fps(Quality::Low, true, Pace::Calm, 0.0, false), Some(20));
        assert_eq!(busy(Quality::Medium), Some(60));
        assert_eq!(busy(Quality::High), Some(60));
        assert_eq!(busy(Quality::Ultra), None);
        assert_eq!(calm(Quality::Low), Some(20));
        assert_eq!(calm(Quality::Medium), Some(30));
        assert_eq!(calm(Quality::Ultra), Some(60));
        assert_eq!(still(Quality::Low), Some(15));
        assert_eq!(still(Quality::High), Some(15));
        assert_eq!(still(Quality::Ultra), Some(30));
    }

    #[test]
    fn living_scenery_keeps_moving_when_all_else_rests() {
        assert_eq!(fps(Quality::High, false, Pace::Still, 0.0, true), Some(24));
        assert_eq!(fps(Quality::High, false, Pace::Calm, 0.0, true), Some(30));
        assert_eq!(fps(Quality::Ultra, false, Pace::Still, 0.0, true), Some(30));
    }

    #[test]
    fn a_turning_camera_gets_frames_but_never_more_than_busy() {
        // The menu's slow orbit (about 100 px a second on a phone): 30 a
        // second, 20 on Low.
        assert_eq!(fps(Quality::Medium, false, Pace::Still, 100.0, false), Some(30));
        assert_eq!(fps(Quality::Low, false, Pace::Still, 100.0, false), Some(20));
        // A fast turn: all the quality allows.
        assert_eq!(fps(Quality::Medium, false, Pace::Still, 1000.0, false), Some(60));
        assert_eq!(fps(Quality::Low, false, Pace::Still, 1000.0, false), Some(30));
        // A camera barely drifting changes nothing.
        assert_eq!(fps(Quality::High, false, Pace::Still, 10.0, false), Some(15));
    }

    /// A phone that takes `ms(scale)` to draw a frame, for `secs` of motion.
    fn play(g: &mut Governor, q: Quality, secs: f32, ms: impl Fn(f32) -> f32) {
        let mut left = secs;
        while left > 0.0 {
            // Never faster than the screen's sixty.
            let target: f32 = if g.gave_up() { 30.0 } else { 60.0 };
            let dt = (ms(g.scale()) / 1000.0).max(1.0 / target);
            g.frame(q, dt);
            left -= dt;
        }
    }

    #[test]
    fn a_slow_phone_gets_fewer_pixels_until_it_keeps_sixty() {
        // 12 ms of its own and 10 for the scene's pixels: 22 ms whole, 16.6
        // at two thirds of each side.
        let phone = |s: f32| 12.0 + 10.0 * s * s;
        let mut g = Governor::default();
        play(&mut g, Quality::Low, 5.0, phone);
        assert!(phone(g.scale()) < 18.8 && g.scale() > 0.6, "{}", g.scale());
        // It stays there: a step up is tried rarely, and taken back.
        let settled = g.scale();
        let (mut low, mut frames) = (0, 0);
        for _ in 0..600 {
            play(&mut g, Quality::Low, 0.5, phone);
            frames += 1;
            low += (g.scale() == settled) as u32;
        }
        assert!(low * 100 / frames >= 95, "{low} of {frames}");
        assert!(!g.gave_up());
        // The phone cools down: the whole resolution comes back.
        play(&mut g, Quality::Low, 900.0, |_| 9.0);
        assert_eq!(g.scale(), 1.0);
    }

    #[test]
    fn a_phone_that_cant_gets_a_steady_thirty_and_a_fast_one_is_left_alone() {
        let mut g = Governor::default();
        play(&mut g, Quality::Low, 10.0, |s| 24.0 + 4.0 * s);
        assert!(g.gave_up());
        // Chosen anew: tried again. Above Low there is no thirty.
        g.frame(Quality::Medium, 0.016);
        assert!(!g.gave_up() && g.scale() == 1.0);
        play(&mut g, Quality::Medium, 10.0, |s| 24.0 + 4.0 * s);
        assert!(!g.gave_up() && g.scale() == 0.6);
        // Fast, with a hitch now and then (a screen loading).
        let mut g = Governor::default();
        for k in 0..5_000 {
            g.frame(Quality::Low, if k % 400 == 0 { 0.4 } else { 1.0 / 60.0 });
        }
        assert_eq!(g.scale(), 1.0);
    }

    #[test]
    fn the_first_measure_picks_the_graphics() {
        // A computer, as before.
        assert_eq!(graphics_for(20.0, Quality::High, false), Some(Quality::Low));
        assert_eq!(graphics_for(30.0, Quality::High, false), Some(Quality::Medium));
        assert_eq!(graphics_for(30.0, Quality::Medium, false), None);
        assert_eq!(graphics_for(60.0, Quality::High, false), None);
        // A phone (starting on Medium): Low below 40.
        assert_eq!(graphics_for(35.0, Quality::Medium, true), Some(Quality::Low));
        assert_eq!(graphics_for(58.0, Quality::Medium, true), None);
        assert_eq!(graphics_for(50.0, Quality::High, true), Some(Quality::Medium));
        assert_eq!(graphics_for(10.0, Quality::Low, true), None);
    }

    #[test]
    fn the_cameras_speed_in_pixels() {
        let cam = |eye: Vec3, target: Vec3| SceneCamera { eye, target, up: Vec3::Y, fovy: 1.0 };
        let a = cam(vec3(0.0, 1.0, 2.0), Vec3::ZERO);
        assert_eq!(camera_px(&a, &a, 1.0 / 30.0, 1000.0), 0.0);
        assert_eq!(camera_px(&a, &a, 0.0, 1000.0), 0.0);
        // Circled by 0.07 rad in a second (the menu's orbit), on a screen
        // 1000 px tall seen through one radian: about 70 px a second.
        let angle: f32 = 0.07;
        let b = cam(vec3(angle.sin() * 2.0, 1.0, angle.cos() * 2.0), Vec3::ZERO);
        let px = camera_px(&a, &b, 1.0, 1000.0);
        assert!((50.0..100.0).contains(&px), "{px}");
        // Turned on the spot by as much: the same.
        let c = SceneCamera { target: vec3(-angle.sin() * 2.2, 0.0, 0.0), ..a };
        let px = camera_px(&a, &c, 1.0, 1000.0);
        assert!((50.0..100.0).contains(&px), "{px}");
    }
}
