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
/// screen shows). Low is for modest phones: thirty is smooth enough for
/// pool, and half the work.
fn busy_fps(quality: Quality) -> Option<u32> {
    match quality {
        Quality::Low => Some(30),
        Quality::Medium | Quality::High => Some(60),
        Quality::Ultra => None,
    }
}

/// The most frames a second at `quality` and `pace`, with the camera
/// moving the picture `camera_px` pixels a second (`None`: as many as the
/// screen shows). Ultra is for the strongest phones and keeps more.
pub fn fps(quality: Quality, pace: Pace, camera_px: f32) -> Option<u32> {
    let busy = busy_fps(quality);
    let base = match (pace, quality) {
        (Pace::Busy, _) => return busy,
        (Pace::Calm, Quality::Ultra) => 60,
        (Pace::Calm, Quality::Low) => 20,
        (Pace::Calm, _) => 30,
        (Pace::Still, Quality::Ultra) => 30,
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

/// Paces the frames (see the module's notes).
pub struct Pacer {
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
}

impl Pacer {
    pub fn new() -> Pacer {
        let on = crate::channel::ANDROID || crate::dev::flag("SNOOK_LEGEND_PACE");
        Pacer {
            subscriber: on.then(macroquad::input::utils::register_input_subscriber),
            last_input: Instant::now(),
            last_frame: None,
            last_end: None,
            camera: None,
        }
    }

    /// The end of a frame, before it goes to the screen: waits as long as
    /// the pace leaves to spare. `busy`: something is moving (see
    /// [`Pace::Busy`]); `cam`: the scene's camera this frame; `measuring`:
    /// the first start measures the graphics, at full speed.
    pub fn end_frame(&mut self, quality: Quality, busy: bool, cam: &SceneCamera, measuring: bool) {
        let Some(subscriber) = self.subscriber else { return };
        if touched(subscriber) || !touches().is_empty() {
            self.last_input = Instant::now();
        }
        let now = Instant::now();
        let dt = self.last_end.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        let camera = self.camera.replace(*cam);
        let camera = camera.map_or(0.0, |c| camera_px(&c, cam, dt, screen_height()));
        let pace = pace(self.last_input.elapsed().as_secs_f32(), busy);
        let target = if measuring { None } else { fps(quality, pace, camera) };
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
        let still = |q| fps(q, Pace::Still, 0.0);
        let calm = |q| fps(q, Pace::Calm, 0.0);
        let busy = |q| fps(q, Pace::Busy, 0.0);
        assert_eq!(busy(Quality::Low), Some(30));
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
    fn a_turning_camera_gets_frames_but_never_more_than_busy() {
        // The menu's slow orbit (about 100 px a second on a phone): 30 a
        // second, 20 on Low.
        assert_eq!(fps(Quality::Medium, Pace::Still, 100.0), Some(30));
        assert_eq!(fps(Quality::Low, Pace::Still, 100.0), Some(20));
        // A fast turn: all the quality allows.
        assert_eq!(fps(Quality::Medium, Pace::Still, 1000.0), Some(60));
        assert_eq!(fps(Quality::Low, Pace::Still, 1000.0), Some(30));
        // A camera barely drifting changes nothing.
        assert_eq!(fps(Quality::High, Pace::Still, 10.0), Some(15));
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
