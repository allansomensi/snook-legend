//! Camera rig: a behind-the-cue view that keeps a comfortable distance from the
//! table, an overhead view, and a slow orbit for the menu.

use macroquad::prelude::*;

use crate::coords::{TABLE_HEIGHT, to_world};
use crate::game::{Match, Phase};
use crate::gfx::SceneCamera;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Aim,
    Top,
}

pub struct CameraRig {
    pub mode: CameraMode,
    /// Extra yaw added by orbiting with the right mouse button.
    pub orbit: f32,
    pub pitch: f32,
    pub distance: f32,
    frozen: Option<(Vec3, f32)>,
    /// Pull back to a wider, higher view while the balls roll.
    pub follow_shots: bool,
    /// Keep the view still (while the player drags the cue or the cue ball).
    pub hold: bool,
    /// Old behaviour: the view sits behind the cue and turns with the aim.
    /// Off by default: the camera only moves when the player moves it.
    pub follow_cue: bool,
    /// Where the fixed and overhead views look (on the cloth): zooming moves
    /// it towards the mouse pointer.
    pub focus: Vec3,
    eye: Vec3,
    target: Vec3,
    up: Vec3,
    initialised: bool,
    /// The last frame was the overhead view.
    was_top: bool,
    /// Current field of view (narrower overhead, so the table looks flat).
    fovy: f32,
    /// Watching a game: the camera directs itself and cuts between angles
    /// like a television broadcast.
    pub tv: bool,
    /// The viewer moved the camera: the broadcast waits until the view is
    /// reset.
    pub tv_paused: bool,
    /// The player chose to see the table only from above: no 3D view, no
    /// turning (zooming still works).
    pub top_only: bool,
    tv_state: TvState,
    /// In the player's own game: the broadcast's angles while the balls
    /// roll only (see [`CameraRig::tv`]).
    pub tv_rolling: bool,
    /// The first-person view: low behind the cue, turning with the aim.
    pub pov: bool,
    /// How far the player has walked round the cue ball in the first-person
    /// view (yaw) and stood up (pitch), on top of where the aim puts them.
    /// Back to nothing once the shot is under way.
    pub around: Vec2,
    /// How high the butt of the cue on screen is raised (radians): more than
    /// the shot's own elevation where a cushion or a ball is in its way. The
    /// views from behind the cue stay above it.
    pub cue_elevation: f32,
    /// A broadcast camera without the small drift of one held by hand.
    pub steady: bool,
    /// Games open on the view the last one was left with (off: from above).
    pub remember: bool,
    /// The view the player left the last game with.
    kept: View,
    /// How long the view has been as it is now, for [`CameraRig::settled`].
    kept_for: f32,
    /// A game has just opened: its first frame picks the view.
    fresh: bool,
    stroke: Stroke,
    /// What the player's view is showing, and for how long: a change of it
    /// starts gently.
    shows: (u8, f32),
    /// How fast the broadcast's camera is moving: (eye, target, lens).
    drive: (Vec3, Vec3, f32),
}

/// The player's own view of the table, as kept from one game to the next.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum View {
    /// None chosen yet: the one that suits the settings.
    #[default]
    Unset,
    Top,
    Free {
        orbit: f32,
        pitch: f32,
        distance: f32,
        focus: Vec2,
    },
}

impl View {
    /// As in the settings file.
    pub fn to_text(self) -> String {
        match self {
            View::Unset => String::new(),
            View::Top => "top".into(),
            View::Free { orbit, pitch, distance, focus } => {
                format!("{orbit:.3} {pitch:.3} {distance:.3} {:.3} {:.3}", focus.x, focus.y)
            }
        }
    }

    pub fn parse(text: &str) -> View {
        if text.trim() == "top" {
            return View::Top;
        }
        let n: Vec<f32> = text
            .split_whitespace()
            .filter_map(|v| v.parse::<f32>().ok().filter(|v| v.is_finite()))
            .collect();
        match n[..] {
            [orbit, pitch, distance, x, z] => View::Free {
                orbit: orbit.rem_euclid(std::f32::consts::TAU),
                pitch: pitch.clamp(PITCH.0, PITCH.1),
                distance: distance.clamp(0.55, ZOOM_FAR),
                focus: vec2(x.clamp(-1.0, 1.0), z.clamp(-0.55, 0.55)),
            },
            _ => View::Unset,
        }
    }
}

/// The shot being played (or watched again).
#[derive(Debug, Clone, Copy, Default)]
struct Stroke {
    /// The balls were rolling last frame.
    rolling: bool,
    /// It is the last shot, watched again.
    again: bool,
    /// Seconds since the balls started (or came to rest).
    time: f32,
    /// Where the shot was aimed (the yaw as it was struck).
    yaw: f32,
    /// When the cue ball reached something (seconds into the shot).
    hit: Option<f32>,
}

impl Stroke {
    /// Seconds since the stroke was seen whole: the cue ball reached a ball
    /// or a cushion. None until then.
    fn seen(&self) -> Option<f32> {
        let hit = self.hit.filter(|_| self.rolling && self.time >= STROKE_MIN)?;
        Some(self.time - hit.max(STROKE_MIN))
    }
}

/// What the broadcast is showing.
#[derive(Default)]
struct TvState {
    /// Seconds into this turn or shot, for the camera's moves.
    time: f32,
    /// Shots shown so far (picks the angle of the next one).
    shots: u32,
    /// The establishing shot of this turn is over.
    close: bool,
    /// The previous frame's angle (a change is a cut).
    angle: u8,
    /// This shot's cut: to the pocket a ball was heading for. One a shot.
    pocket: Option<PocketView>,
    ahead: Ahead,
}

/// The balls this shot will make, known as soon as it is struck: the shot
/// is played to its end on another thread, as the computer does to choose
/// one. A director who knows cuts to a pocket only for a ball that drops.
#[derive(Default)]
enum Ahead {
    #[default]
    Unknown,
    Working(std::thread::JoinHandle<Vec<Pot>>),
    Known(Vec<Pot>),
}

/// A ball going down in this shot.
#[derive(Debug, Clone, Copy)]
struct Pot {
    ball: snook_legend_core::BallId,
    pocket: snook_legend_core::PocketId,
    /// When it drops, and when it last touched a ball or a cushion before:
    /// from there on it is on its way to the pocket (seconds into the shot).
    time: f64,
    clear: f64,
}

/// A ball watched into its pocket, from behind it.
#[derive(Debug, Clone, Copy)]
struct PocketView {
    /// The pocket's centre (world).
    hole: Vec3,
    ball: snook_legend_core::BallId,
    /// From the ball to the pocket as the camera went there: where the
    /// camera stands doesn't swing with the ball's last steps.
    back: Vec3,
    /// How long since the ball went down (or stopped short).
    over: Option<f32>,
}

/// What the broadcast shows this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum TvShot {
    /// The view it had, still (the stroke is seen whole, from where the
    /// shooter was watched).
    Hold,
    /// The camera moves to `eye` looking at `look`, at `rate` a second; a
    /// change of `angle` is a cut.
    To { eye: Vec3, look: Vec3, fov: f32, rate: f32, angle: u8 },
}

/// The angles (see [`TvShot::To`]).
const ANGLE_TABLE: u8 = 1;
const ANGLE_SHOULDER: u8 = 2;
const ANGLE_POCKET: u8 = 6;

/// The cue ball is watched at least this long before the camera moves, and
/// this long at most when it reaches nothing (seconds).
const STROKE_MIN: f32 = 0.35;
const STROKE_MAX: f32 = 1.6;
/// A cut to a pocket needs the ball this far from it, in seconds: time to
/// see it come, not so long that the rest of the shot is missed.
const POCKET_SOON: f64 = 0.5;
const POCKET_LATE: f64 = 1.5;
/// How low and how high the player can tilt the view (radians).
pub const PITCH: (f32, f32) = (0.12, 1.4);
/// How far the views from behind the cue stay above the stick (radians).
const OVER_THE_CUE: f32 = 0.2;

pub const DEFAULT_PITCH: f32 = 0.42;
pub const DEFAULT_DISTANCE: f32 = 1.75;
/// The fixed view: from behind the head of the table, the whole table in sight.
pub const FIXED_PITCH: f32 = 0.70;
pub const FIXED_DISTANCE: f32 = 3.1;
/// The zoom bar's range of camera distances.
const ZOOM_NEAR: f32 = 0.6;
const ZOOM_FAR: f32 = 4.1;
/// Field of view of the overhead view: narrow, so the table looks flat.
const TOP_FOV: f32 = 0.63;
/// How far above the table the overhead view looks from (m): twice as
/// high as the ceiling allowed, through a lens as much longer. From under
/// the ceiling, the balls at the ends of the table were drawn a sixth
/// longer than wide; from here it is a few hundredths, and the table still
/// has its depth (from much higher it looked like a flat drawing). The
/// hall above the table is cut away by the near plane (see
/// `SceneCamera::matrix`), and the table is lit as seen from under the
/// ceiling (see `Scene::draw`), as it always was.
const TOP_EYE_HEIGHT: f32 = 4.2;
/// The overhead eye never rises above this (m above the floor): the bar's
/// ceiling beams start at about 2.98 m, and one runs right over the table.
const TOP_MAX_EYE_Y: f32 = 2.75;

impl Default for CameraRig {
    fn default() -> Self {
        CameraRig {
            mode: CameraMode::Top,
            orbit: 0.0,
            pitch: DEFAULT_PITCH,
            distance: DEFAULT_DISTANCE,
            frozen: None,
            follow_shots: true,
            hold: false,
            follow_cue: false,
            focus: Vec3::ZERO,
            eye: vec3(-2.6, TABLE_HEIGHT + 1.2, 1.4),
            target: vec3(0.0, TABLE_HEIGHT, 0.0),
            up: Vec3::Y,
            initialised: false,
            was_top: false,
            fovy: 36f32.to_radians(),
            tv: false,
            tv_paused: false,
            top_only: false,
            tv_state: TvState::default(),
            tv_rolling: false,
            pov: false,
            around: Vec2::ZERO,
            cue_elevation: 0.0,
            steady: false,
            remember: false,
            kept: View::Unset,
            kept_for: 0.0,
            fresh: false,
            stroke: Stroke::default(),
            shows: (0, 1.0),
            drive: (Vec3::ZERO, Vec3::ZERO, 0.0),
        }
    }
}

/// Half extents of the table including rails (m), with a little room.
fn table_half() -> Vec2 {
    let spec = snook_legend_core::TableSpec::default();
    let rail = spec.rail_width as f32 + 0.055;
    Vec2::new(spec.length as f32 / 2.0 + rail, spec.width as f32 / 2.0 + rail)
}
/// Never let the eye drop below this height while over the table.
const MIN_HEIGHT_OVER_TABLE: f32 = TABLE_HEIGHT + 0.32;

impl CameraRig {
    /// Zooms by `step` (< 1 is closer) towards `toward`, a point on the cloth
    /// under the mouse pointer, keeping that point roughly where it was.
    pub fn zoom(&mut self, step: f32, toward: Option<Vec3>) {
        let min: f32 = if self.follow_cue && self.mode == CameraMode::Aim { 0.9 } else { 0.55 };
        // (The zoom bar goes a little further out than the wheel: turning
        // the wheel from there doesn't zoom in.)
        let max = self.distance.max(3.8);
        let old = self.distance;
        self.distance = (self.distance * step).clamp(min.min(old), max);
        let k = 1.0 - self.distance / old;
        if self.follow_cue && self.mode == CameraMode::Aim {
            return;
        }
        match toward {
            Some(p) if k > 0.0 => {
                let center = vec3(0.0, TABLE_HEIGHT, 0.0);
                let target = vec3(p.x, TABLE_HEIGHT, p.z) - center;
                self.focus += (target - self.focus) * k;
            }
            _ => {
                // Zooming out drifts back towards the middle of the table.
                let back = (-k).max(0.0) * 1.5;
                self.focus *= (1.0 - back).max(0.0);
            }
        }
        self.focus.x = self.focus.x.clamp(-1.0, 1.0);
        self.focus.z = self.focus.z.clamp(-0.55, 0.55);
        self.focus.y = 0.0;
    }

    /// Zoom as 0 (far) … 1 (close), for the zoom bar.
    pub fn zoom_level(&self) -> f32 {
        let (near, far) = (ZOOM_NEAR.ln(), ZOOM_FAR.ln());
        ((far - self.distance.clamp(ZOOM_NEAR, ZOOM_FAR).ln()) / (far - near)).clamp(0.0, 1.0)
    }

    /// Sets the zoom from the zoom bar (0 far … 1 close).
    pub fn set_zoom_level(&mut self, z: f32) {
        let (near, far) = (ZOOM_NEAR.ln(), ZOOM_FAR.ln());
        let d = (far - z.clamp(0.0, 1.0) * (far - near)).exp();
        let min = if self.follow_cue && self.mode == CameraMode::Aim { 0.9 } else { ZOOM_NEAR };
        self.distance = d.max(min);
        if z < 0.05 {
            self.focus = Vec3::ZERO;
        }
    }

    /// The player drags the view: round the table, or round the cue ball in
    /// the first-person view.
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        if self.top_only {
            return;
        }
        if self.mode == CameraMode::Top {
            self.enter_3d();
        }
        if self.pov {
            self.around.x = (self.around.x + yaw).clamp(-2.6, 2.6);
            self.around.y = (self.around.y + pitch).clamp(-0.15, 1.1);
        } else {
            self.orbit += yaw;
            self.pitch = (self.pitch + pitch).clamp(PITCH.0, PITCH.1);
        }
    }

    /// A game opens (or the last one was left): the default view, until its
    /// first frame knows whose game it is (see [`CameraRig::open`]).
    pub fn begin(&mut self) {
        self.reset();
        self.fresh = true;
    }

    /// The view `m` opens on: the one the player left the last game with,
    /// or the one that suits their settings. Someone else's game opens from
    /// above, as the spectator's buttons say.
    fn open(&mut self, m: &Match) {
        self.fresh = false;
        self.stroke = Stroke::default();
        self.tv_state = TvState::default();
        if self.top_only || m.is_spectating() || m.is_replay() {
            return;
        }
        match self.kept {
            View::Free { orbit, pitch, distance, focus } if self.remember => {
                self.mode = CameraMode::Aim;
                (self.orbit, self.pitch, self.distance) = (orbit, pitch, distance);
                self.focus = vec3(focus.x, 0.0, focus.y);
            }
            View::Top if self.remember => {}
            // Who chose to see the table from behind the cue starts there.
            _ if self.pov || self.follow_cue => self.mode = CameraMode::Aim,
            _ => {}
        }
    }

    /// The view kept from the last game (see [`CameraRig::settled`]).
    pub fn keep(&mut self, view: View) {
        self.kept = view;
    }

    /// The player's view of `m`, once it has been left alone for a moment
    /// and isn't the one already kept: to be written down.
    pub fn settled(&mut self, dt: f32, m: &Match) -> Option<View> {
        /// A camera left alone this long is where the player wants it (s).
        const SETTLED: f32 = 1.5;
        if self.fresh || self.top_only || m.is_spectating() || m.is_replay() {
            return None;
        }
        let now = match self.mode {
            CameraMode::Top => View::Top,
            CameraMode::Aim => View::Free {
                orbit: self.orbit,
                pitch: self.pitch,
                distance: self.distance,
                focus: vec2(self.focus.x, self.focus.z),
            },
        };
        // (As it is written: a hair's turn is not another view. The default
        // view, never touched, is no choice either.)
        let same = now.to_text() == self.kept.to_text()
            || (now == View::Top && self.kept == View::Unset && !self.pov && !self.follow_cue);
        self.kept_for = if same { 0.0 } else { self.kept_for + dt };
        if self.kept_for < SETTLED {
            return None;
        }
        self.kept_for = 0.0;
        self.kept = now;
        Some(now)
    }

    /// From the overhead view to the 3D view, seen from the same side, so a
    /// drag can turn the table straight away. The zoom stays: a table seen
    /// close from above is seen as close in 3D, around the same spot (the
    /// view jumped back to the whole table).
    pub fn enter_3d(&mut self) {
        if self.mode == CameraMode::Top && !self.top_only {
            self.mode = CameraMode::Aim;
            if !self.follow_cue {
                self.orbit = -std::f32::consts::FRAC_PI_2;
                self.pitch = 1.15;
                // (The overhead view frames by the same distance, within
                // its own limits.)
                let zoom = (self.distance / FIXED_DISTANCE).clamp(0.25, 1.3);
                // The whole table is seen from the usual distance; the
                // closer it was, the nearer the 3D view comes to showing
                // what was in the picture (its lens is wider than the one
                // overhead: at the same distance things look a third
                // smaller).
                let close = ((1.0 - zoom) / 0.75).clamp(0.0, 1.0);
                self.distance = (zoom * FIXED_DISTANCE * (1.0 - 0.35 * close)).max(0.55);
            }
        }
    }

    /// Back to the default: the whole table seen from above.
    /// Already where [`CameraRig::reset`] would put it (nothing to reset).
    pub fn is_default(&self) -> bool {
        let (pitch, distance) = if self.follow_cue {
            (DEFAULT_PITCH, DEFAULT_DISTANCE)
        } else {
            (FIXED_PITCH, FIXED_DISTANCE)
        };
        // A paused broadcast: resetting the view brings it back.
        !(self.tv && self.tv_paused)
            && self.mode == CameraMode::Top
            && self.around == Vec2::ZERO
            && self.orbit.abs() < 1e-3
            && self.focus.length() < 1e-3
            && (self.pitch - pitch).abs() < 1e-3
            && (self.distance - distance).abs() < 1e-3
    }

    pub fn reset(&mut self) {
        self.tv_paused = false;
        self.mode = CameraMode::Top;
        self.orbit = 0.0;
        self.around = Vec2::ZERO;
        self.focus = Vec3::ZERO;
        if self.follow_cue {
            self.pitch = DEFAULT_PITCH;
            self.distance = DEFAULT_DISTANCE;
        } else {
            self.pitch = FIXED_PITCH;
            self.distance = FIXED_DISTANCE;
        }
    }

    /// Keeps the eye outside the table, above the floor and inside the room.
    /// Never under the table's top while over it (the eye on its way).
    fn above_the_table(eye: Vec3) -> Vec3 {
        let mut e = eye;
        let over_table = e.x.abs() < table_half().x + 0.25 && e.z.abs() < table_half().y + 0.25;
        if over_table && e.y < MIN_HEIGHT_OVER_TABLE {
            e.y = MIN_HEIGHT_OVER_TABLE;
        }
        e
    }

    fn constrain(eye: Vec3) -> Vec3 {
        let mut e = eye;
        e.x = e.x.clamp(-4.8, 4.8);
        e.z = e.z.clamp(-3.4, 3.4);
        // Under the lowest beams of every hall (the loft's steel beams start
        // at 2.82 m, and one runs across the middle of the room).
        e.y = e.y.clamp(0.9, 2.78);
        let over_table = e.x.abs() < table_half().x + 0.25 && e.z.abs() < table_half().y + 0.25;
        if over_table && e.y < MIN_HEIGHT_OVER_TABLE {
            e.y = MIN_HEIGHT_OVER_TABLE;
        }
        e
    }

    /// Follows the shot on the table: when the balls start, where from, and
    /// when the cue ball reaches something. True as a shot starts.
    fn watch(&mut self, dt: f32, m: &Match) -> bool {
        use snook_legend_core::BallId;
        let again = m.replay.is_some();
        let rolling = balls_roll(m);
        let st = &mut self.stroke;
        let started = rolling && (!st.rolling || again && !st.again);
        if rolling != st.rolling || started {
            st.time = 0.0;
            st.hit = None;
        }
        (st.rolling, st.again) = (rolling, again);
        if started {
            // (The last shot watched again is seen from where it was
            // played, not from the cue ball as it lies now.)
            let (ball, yaw) = match m.last_shot.as_ref().filter(|_| again) {
                Some(last) => (last.start.ball(BallId::CUE).position, last.shot.yaw),
                None => (m.game.ball(BallId::CUE).position, m.aim.yaw),
            };
            st.yaw = -(yaw as f32);
            self.frozen = Some((to_world(ball), st.yaw));
        }
        st.time += dt;
        if rolling && st.hit.is_none() {
            let forward = vec3(st.yaw.cos(), 0.0, st.yaw.sin());
            if st.time > STROKE_MAX || reached_something(m.balls(), forward) {
                st.hit = Some(st.time);
            }
        }
        started
    }

    /// The broadcast's view of `m`, directed as on television. A turn opens
    /// on the whole table, the camera craning slowly down; then over the
    /// shooter's shoulder, pushing in while they aim. The stroke is seen
    /// whole from there: the camera stays until the cue ball reaches a ball
    /// (or a cushion), then rises behind the shot and follows the play in
    /// one movement, closer when it is all in one place. One cut a shot at
    /// the most: to a pocket a ball drops in, in time to see it come; from
    /// there the camera lifts to what is still rolling.
    fn tv_view(&mut self, dt: f32, m: &Match, started: bool, turned: bool) -> TvShot {
        use snook_legend_core::BallId;
        let center = vec3(0.0, TABLE_HEIGHT, 0.0);
        let stroke = self.stroke;
        let rolling = stroke.rolling;
        let st = &mut self.tv_state;
        if started || turned {
            st.time = 0.0;
            st.close = false;
            st.pocket = None;
            st.ahead = Ahead::Unknown;
            if started {
                st.shots += 1;
                st.ahead = Ahead::of(m);
            }
        }
        st.time += dt;
        let t = st.time;
        // A camera held by hand: a slow, small drift.
        let drift = if self.steady {
            Vec3::ZERO
        } else {
            vec3((t * 0.7).sin() * 0.018, (t * 0.9).sin() * 0.008, (t * 0.55).cos() * 0.018)
        };
        let side = if m.game.current_player() == 0 { 1.0 } else { -1.0 };
        // Over the shoulder, never through the cue: where it is raised over
        // a cushion or a ball, the camera is higher still.
        let raised = self.cue_elevation + OVER_THE_CUE;
        let shoulder = |cue: Vec3, yaw: f32, k: f32| {
            let forward = vec3(yaw.cos(), 0.0, yaw.sin());
            let (pitch, dist) = ((0.36 - 0.06 * k).max(raised).min(1.3), 1.45 - 0.35 * k);
            let eye = cue - forward * dist * pitch.cos() + Vec3::Y * dist * pitch.sin() + drift;
            TvShot::To {
                eye: Self::constrain(eye),
                look: cue + forward * 0.55,
                fov: 46f32.to_radians(),
                rate: 3.0,
                angle: ANGLE_SHOULDER,
            }
        };
        if !rolling {
            // While the shooter studies the table: the whole table, the
            // camera craning down.
            if !st.close && t < 2.6 {
                let k = smooth(t / 2.6);
                let high = vec3(-0.45 * side, 1.6, 2.15 * side);
                let low = vec3(-0.3 * side, 1.15, 1.75 * side);
                let eye = center + high.lerp(low, k) + drift;
                let look = center + vec3(0.0, -0.05, 0.0);
                let fov = 44f32.to_radians();
                return TvShot::To { eye, look, fov, rate: 3.0, angle: ANGLE_TABLE };
            }
            st.close = true;
            let cue = to_world(m.game.ball(BallId::CUE).position);
            // Over the shoulder, pushing in slowly.
            return shoulder(cue, -(m.aim.yaw as f32), smooth((t - 2.6) / 5.0));
        }
        let Some(since) = stroke.seen() else {
            // The last shot watched again: from over the shoulder, where the
            // broadcast saw it the first time.
            return match self.frozen.filter(|_| stroke.again) {
                Some((cue, yaw)) => shoulder(cue, yaw, 1.0),
                None => TvShot::Hold,
            };
        };
        let balls = m.balls();
        // The balls in motion: where the action is, the faster the more.
        let moving: Vec<(Vec3, f32)> = balls
            .iter()
            .filter(|b| b.in_play() && b.velocity.length() > 0.02)
            .map(|b| (to_world(b.position), (b.velocity.length() as f32).min(1.5) + 0.1))
            .collect();
        let weight: f32 = moving.iter().map(|(_, w)| w).sum();
        let (action, spread) = if moving.is_empty() {
            (center, 1.0)
        } else {
            let middle = moving.iter().fold(Vec3::ZERO, |a, (p, w)| a + *p * *w) / weight;
            let far = moving.iter().map(|(p, _)| p.distance(middle)).fold(0.0, f32::max);
            (middle, (far / 0.9).min(1.0))
        };
        if st.pocket.is_none() && since > 0.25 {
            st.pocket = st.ahead.pocket(m);
        }
        let look = center.lerp(vec3(action.x, TABLE_HEIGHT, action.z), 0.62 - 0.2 * spread);
        if let Some(p) = st.pocket.as_mut() {
            let ball = balls.iter().find(|b| b.id == p.ball).filter(|b| b.in_play());
            if p.over.is_none() && ball.is_none_or(|b| b.velocity.length() < 0.05) {
                p.over = Some(0.0);
            }
            if let Some(over) = p.over.as_mut() {
                *over += dt;
            }
            // Behind the pocket, low, looking back along the ball's way,
            // until it is down and a moment after.
            if p.over.is_none_or(|over| over < 0.7) {
                let at = ball.map_or(p.hole, |b| to_world(b.position));
                return TvShot::To {
                    eye: p.hole + p.back * 0.55 + Vec3::Y * 0.34,
                    look: at.lerp(p.hole, 0.45) + Vec3::Y * 0.01,
                    fov: 40f32.to_radians(),
                    rate: 3.0,
                    angle: ANGLE_POCKET,
                };
            }
            // Then up from there, to the rest of the shot (no other cut).
            return TvShot::To {
                eye: p.hole + p.back * 1.0 + Vec3::Y * 1.1 + drift,
                look,
                fov: 46f32.to_radians(),
                rate: 1.6,
                angle: ANGLE_POCKET,
            };
        }
        // Up behind the shot, a little to one side or the other in turn.
        let turn = if st.shots.is_multiple_of(2) { 0.32 } else { -0.32 };
        let (sin, cos) = (stroke.yaw + turn).sin_cos();
        let (pitch, dist) = (0.6 + 0.06 * spread, 2.0 + 0.4 * spread);
        let eye =
            look - vec3(cos, 0.0, sin) * dist * pitch.cos() + Vec3::Y * dist * pitch.sin() + drift;
        TvShot::To {
            eye: Self::constrain(eye),
            look,
            fov: 48f32.to_radians(),
            rate: 2.0,
            angle: st.angle,
        }
    }

    /// The first-person view: low behind the cue ball (at `focus`), as if
    /// the player held the cue, looking down the line of the shot (`base`).
    /// Always over the cue: where it is raised, the player stands up. Turned
    /// by hand, they walk round the ball.
    fn pov_view(&self, focus: Vec3, base: f32) -> (Vec3, Vec3) {
        let yaw = base + self.around.x;
        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
        let back = 0.64 * (self.distance / DEFAULT_DISTANCE).clamp(0.6, 1.8);
        // (From the side, the cue is in nobody's way.)
        let behind = self.around.x.cos().max(0.0);
        let low = (0.34 / back).atan().max((self.cue_elevation + OVER_THE_CUE) * behind);
        let pitch = (low + self.around.y).clamp(0.16, 1.35);
        let eye = focus - forward * back * pitch.cos() + Vec3::Y * back * pitch.sin();
        let eye = Self::constrain(eye);
        // Down the table, the cue ball in the lower half of the picture.
        let to_ball = focus - eye;
        let down = (-to_ball.y).atan2(to_ball.with_y(0.0).length());
        let tilt = (down - 0.2).max(0.16);
        (eye, eye + (forward * tilt.cos() - Vec3::Y * tilt.sin()) * 2.0)
    }

    pub fn update(&mut self, dt: f32, m: Option<&Match>, elapsed: f32) -> SceneCamera {
        if self.top_only {
            self.mode = CameraMode::Top;
            self.orbit = 0.0;
        }
        // The broadcast: watching a game, or the player's own while the
        // balls roll.
        if let Some(m) = m.filter(|_| self.fresh) {
            self.open(m);
        }
        let was_rolling = self.stroke.rolling;
        let started = match m {
            Some(m) => self.watch(dt, m),
            None => {
                self.stroke = Stroke::default();
                false
            }
        };
        let rolling = self.stroke.rolling;
        let directed = if (self.tv || (self.tv_rolling && rolling))
            && !self.top_only
            && !self.tv_paused
            && let Some(m) = m
        {
            let shot = self.tv_view(dt, m, started, rolling != was_rolling);
            let own = !self.tv;
            if started && own && self.initialised {
                // The lens the player aimed through, as the broadcast
                // counts it (for the width of a window taller than wide):
                // the picture stays as it is when the balls start.
                self.fovy = 2.0 * ((self.fovy / 2.0).tan() * lens_width()).atan();
            }
            // A player who aims from above has the whole table in sight:
            // they stay there, but for a ball watched into its pocket.
            let above = own && self.mode == CameraMode::Top && self.tv_state.pocket.is_none();
            (!above).then_some(shot)
        } else {
            None
        };
        if let Some(shot) = directed {
            match shot {
                TvShot::Hold if self.initialised => self.drive = (Vec3::ZERO, Vec3::ZERO, 0.0),
                TvShot::Hold => {
                    self.initialised = false;
                }
                TvShot::To { eye, look, fov, rate, angle } => {
                    let cut = angle != self.tv_state.angle || !self.initialised;
                    self.tv_state.angle = angle;
                    // A cut: straight to the new angle, as on television.
                    // Within one angle the camera glides after the play.
                    // (Like a camera with some weight: it gathers speed and
                    // slows down, never starting or stopping dead.)
                    if cut {
                        (self.eye, self.target, self.fovy) = (eye, look, fov);
                        self.drive = (Vec3::ZERO, Vec3::ZERO, 0.0);
                    } else {
                        let (eye_v, look_v, fov_v) = &mut self.drive;
                        self.eye += glide(self.eye - eye, eye_v, rate, dt);
                        self.target += glide(self.target - look, look_v, rate, dt);
                        let mut lens = Vec3::X * *fov_v;
                        self.fovy += glide(Vec3::X * (self.fovy - fov), &mut lens, rate, dt).x;
                        *fov_v = lens.x;
                    }
                    self.initialised = true;
                }
            }
            self.shows = (u8::MAX, 0.0);
            self.up = Vec3::Y;
            let dir = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
            // A window taller than wide (a phone's video) sees across as
            // much of the table as a square one: the angles are framed
            // for their width; from straight above, the table stands up
            // the window, its long side along the long side.
            let aspect = aspect();
            let up = match (dir.cross(Vec3::Y).length() < 1e-3, aspect < 1.0) {
                (true, true) => Vec3::X,
                (true, false) => Vec3::NEG_Z,
                _ => Vec3::Y,
            };
            let fovy = 2.0 * ((self.fovy / 2.0).tan() / lens_width()).atan();
            return SceneCamera { eye: self.eye, target: self.target, up, fovy };
        }
        // Back from the broadcast: the next one starts with a wide shot.
        self.tv_state.angle = 0;
        self.drive = (Vec3::ZERO, Vec3::ZERO, 0.0);
        let center = vec3(0.0, TABLE_HEIGHT, 0.0);
        let mut rate = 7.0;
        let mut top_fov = TOP_FOV;
        let (eye, target, up) = match m {
            None => {
                let t = elapsed * 0.07;
                (center + vec3(t.cos() * 2.6, 0.75, t.sin() * 2.1), center, Vec3::Y)
            }
            Some(m) => {
                let moving = rolling;
                // The player stands up to watch the balls, but only once the
                // stroke has been seen whole.
                let seen = self.stroke.seen().is_some();
                let watches = seen && self.follow_shots && !self.hold;
                if seen {
                    self.around = Vec2::ZERO;
                }
                let cue = to_world(m.game.ball(snook_legend_core::BallId::CUE).position);
                let aim = -(m.aim.yaw as f32);
                let (focus, base) = if moving || self.hold {
                    *self.frozen.get_or_insert((cue, aim))
                } else {
                    self.frozen = None;
                    (cue, aim)
                };
                match self.mode {
                    CameraMode::Top => {
                        // Height that fits the whole table (with the HUD) in the window.
                        // The space between the top and bottom bars of the HUD.
                        let (sw, sh) = (screen_width().max(1.0), screen_height().max(1.0));
                        let k = crate::ui::ui_scale();
                        let (top_px, bottom_px, columns_px) = crate::hud::frame_px(m);
                        let free = (sh - top_px - bottom_px).max(100.0) / sh;
                        let tan = (TOP_FOV / 2.0).tan();
                        let aspect = sw / sh;
                        let fit = (table_half().y + 0.03) / (tan * free);
                        // Room at each side for the zoom bar (it sat on
                        // the rail in a narrow window), or the phone's
                        // columns of controls.
                        let side_px = (44.0 * k).max(columns_px);
                        let free_w = ((sw - 2.0 * side_px) / sw).max(0.5);
                        let fit = fit.max((table_half().x + 0.02) / (tan * aspect * free_w));
                        let zoom = (self.distance / FIXED_DISTANCE).clamp(0.25, 1.3);
                        // Centre the table between the bars.
                        let per_px = 2.0 * fit * zoom * tan / sh;
                        let shift = (bottom_px - top_px) / 2.0 * per_px;
                        let look = center + self.focus + vec3(0.0, 0.0, shift);
                        // The same area framed from high above, through a
                        // lens as much narrower.
                        let height = fit * zoom;
                        top_fov = 2.0 * (tan * height / TOP_EYE_HEIGHT).atan();
                        (look + Vec3::Y * TOP_EYE_HEIGHT, look, Vec3::NEG_Z)
                    }
                    CameraMode::Aim if self.pov && !watches => {
                        // (Turning with the aim at once, as a head would.)
                        rate = if moving { 4.0 } else { 14.0 };
                        let (eye, look) = self.pov_view(focus, base);
                        (eye, look, Vec3::Y)
                    }
                    CameraMode::Aim if !self.follow_cue && !self.pov => {
                        // Fixed view around the middle of the table: it only
                        // moves when the player orbits or zooms.
                        let yaw = self.orbit;
                        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
                        let look = center - forward * 0.12 + self.focus;
                        let eye = look - forward * self.distance * self.pitch.cos()
                            + Vec3::Y * self.distance * self.pitch.sin();
                        rate = 6.0;
                        (Self::constrain(eye), look, Vec3::Y)
                    }
                    CameraMode::Aim if watches => {
                        // A wider, higher view from the shooter's side to watch the balls.
                        rate = 2.2;
                        // (In the first-person view the table isn't turned or
                        // zoomed: a step back from where the player stood.)
                        let (orbit, tilt, zoom) = if self.pov {
                            (0.0, 0.0, 1.0)
                        } else {
                            (self.orbit, self.pitch, self.distance / DEFAULT_DISTANCE)
                        };
                        let yaw = base + orbit;
                        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
                        // (Seen along its length, the table needs a longer
                        // step back to stay whole.)
                        let look = center.lerp(focus, 0.15);
                        let (pitch, dist) =
                            (0.62f32.max(tilt), (2.25 + 0.45 * forward.x.abs()) * zoom);
                        let eye =
                            look - forward * dist * pitch.cos() + Vec3::Y * dist * pitch.sin();
                        (Self::constrain(eye), look, Vec3::Y)
                    }
                    CameraMode::Aim => {
                        rate = if self.frozen.is_none() && self.eye.y > TABLE_HEIGHT + 1.2 {
                            3.5
                        } else {
                            7.0
                        };
                        let yaw = base + self.orbit;
                        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
                        let pitch = if moving {
                            self.pitch
                        } else {
                            self.pitch.max(self.cue_elevation + OVER_THE_CUE)
                        };
                        let eye = focus - forward * self.distance * pitch.cos()
                            + Vec3::Y * self.distance * pitch.sin();
                        // Look a little past the cue ball so the shot line is in view.
                        let look = focus + forward * 0.35 * self.distance;
                        (Self::constrain(eye), look, Vec3::Y)
                    }
                }
            }
        };
        if !self.initialised {
            self.eye = eye;
            self.target = target;
            self.up = up;
            self.initialised = true;
        }
        // Leaving the overhead view: the move to the new view starts from
        // under the ceiling, with the same picture (the lens widened by as
        // much as the eye came down). Starting from high above, the camera
        // seemed to jump up before it came round.
        let top = self.mode == CameraMode::Top && m.is_some();
        if self.was_top && !top && self.eye.y > TOP_MAX_EYE_Y {
            let (high, low) = (self.eye.y - TABLE_HEIGHT, TOP_MAX_EYE_Y - TABLE_HEIGHT);
            self.fovy = 2.0 * ((self.fovy / 2.0).tan() * high / low).atan();
            self.eye.y = TOP_MAX_EYE_Y;
        }
        self.was_top = top;
        // Another view: the camera gathers speed on its way to it, instead
        // of leaving at full speed.
        let showing = match (m, self.mode) {
            (None, _) => 1,
            (_, CameraMode::Top) => 2,
            _ if self.pov || self.follow_cue => 3 + (rolling && self.stroke.seen().is_some()) as u8,
            _ => 5,
        };
        if showing != self.shows.0 {
            self.shows = (showing, 0.0);
        }
        self.shows.1 += dt;
        let rate = rate * smooth(self.shows.1 / 0.4);
        let k = 1.0 - (-dt * rate).exp();
        // Round the point looked at, not straight through it: a quick turn
        // of the aim to a ball behind (the camera following the cue) took
        // the eye in a straight line over the cue ball, so close that the
        // view whipped round; it now swings round at its distance.
        let next_target = self.target.lerp(target, k);
        let (from, to) = (self.eye - self.target, eye - target);
        self.eye = if !top && from.length() > 1e-3 && to.length() > 1e-3 {
            let polar = |v: Vec3| {
                let d = v.length();
                (v.z.atan2(v.x), (v.y / d).clamp(-1.0, 1.0).asin(), d)
            };
            let (yaw0, pitch0, d0) = polar(from);
            let (yaw1, pitch1, d1) = polar(to);
            let turn = (yaw1 - yaw0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            let (yaw, pitch, d) =
                (yaw0 + turn * k, pitch0 + (pitch1 - pitch0) * k, d0 + (d1 - d0) * k);
            let eye = next_target
                + vec3(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()) * d;
            Self::above_the_table(eye)
        } else {
            self.eye.lerp(eye, k)
        };
        self.target = next_target;
        // A bad frame (a window with no size, say) never leaves the view
        // broken for good: it starts again from where it is going.
        if !self.eye.is_finite() || !self.target.is_finite() {
            self.eye = eye;
            self.target = target;
        }
        self.up = self.up.lerp(up, k).normalize_or(Vec3::Y);
        // Avoid a degenerate look-at when the view direction and up align.
        let dir = (self.target - self.eye).normalize_or(Vec3::NEG_Z);
        let up = if dir.cross(self.up).length() < 1e-3 { Vec3::NEG_Z } else { self.up };
        let fov = if matches!(m.map(|_| self.mode), Some(CameraMode::Top)) {
            top_fov
        } else if self.pov && m.is_some() {
            50f32.to_radians()
        } else {
            48f32.to_radians()
        };
        self.fovy += (fov - self.fovy) * k;
        SceneCamera { eye: self.eye, target: self.target, up, fovy: self.fovy }
    }
}

/// Eased at both ends, from 0 to 1.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Takes something `off` by this much, moving at `speed`, back to where it
/// should be: a critically damped spring, about as quick as an easing at
/// `rate` a second. The step to add.
fn glide(off: Vec3, speed: &mut Vec3, rate: f32, dt: f32) -> Vec3 {
    let w = 1.7 * rate;
    let x = w * dt;
    let decay = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let pull = (*speed + off * w) * dt;
    *speed = (*speed - pull * w) * decay;
    (off + pull) * decay - off
}

/// A shot is being played (or watched again): the balls roll, or its result
/// is read.
fn balls_roll(m: &Match) -> bool {
    m.replay.is_some()
        || matches!(m.phase, Phase::Simulating(_) | Phase::Settling(_) | Phase::Pause(_))
}

/// How much of its height the lens is framed for, by the window's width: a
/// window taller than wide sees across as much as a square one.
fn lens_width() -> f32 {
    aspect().min(1.0)
}

/// The window's width over its height (a test has no window).
fn aspect() -> f32 {
    if cfg!(test) {
        return 16.0 / 9.0;
    }
    screen_width().max(1.0) / screen_height().max(1.0)
}

/// The cue ball, struck along `forward`, reached a ball or a cushion:
/// another ball moves, or the cue ball goes another way (a side spin's
/// swerve isn't one) or stopped.
fn reached_something(balls: &[snook_legend_core::Ball], forward: Vec3) -> bool {
    balls.iter().any(|b| {
        let v = b.velocity;
        if b.id != snook_legend_core::BallId::CUE {
            return b.in_play() && v.length() > 0.02;
        }
        let flat = crate::coords::dir_to_world(v).with_y(0.0);
        !b.in_play() || flat.length() < 0.02 || flat.normalize().dot(forward) < 0.8
    })
}

impl Ahead {
    /// Starts looking ahead in the shot on the table.
    fn of(m: &Match) -> Ahead {
        let simulation = match (&m.replay, &m.phase) {
            (Some(r), _) => &r.simulation,
            (_, Phase::Simulating(p)) => &p.simulation,
            _ => return Ahead::Unknown,
        };
        let simulation = simulation.clone();
        let Ok(thread) = std::thread::Builder::new().spawn(move || balls_made(simulation)) else {
            return Ahead::Unknown;
        };
        // (A recording's clock waits for nobody: the same video every time.)
        if cfg!(test) || crate::record::hears() {
            return Ahead::Known(thread.join().unwrap_or_default());
        }
        Ahead::Working(thread)
    }

    /// The pocket to cut to now: a ball is on its last run to it, in time to
    /// be seen coming. The 8, if it goes down in this shot, before any other.
    fn pocket(&mut self, m: &Match) -> Option<PocketView> {
        if matches!(self, Ahead::Working(thread) if thread.is_finished())
            && let Ahead::Working(thread) = std::mem::take(self)
        {
            *self = Ahead::Known(thread.join().unwrap_or_default());
        }
        let Ahead::Known(pots) = self else { return None };
        let now = match (&m.replay, &m.phase) {
            (Some(r), _) => r.simulation.time(),
            (_, Phase::Simulating(p)) => p.simulation.time(),
            _ => return None,
        };
        let eight = pots.iter().any(|p| p.ball == snook_legend_core::BallId::EIGHT);
        let pot = pots
            .iter()
            .filter(|p| !eight || p.ball == snook_legend_core::BallId::EIGHT)
            .find(|p| now >= p.clear && (POCKET_SOON..POCKET_LATE).contains(&(p.time - now)))?;
        let ball = m.balls().iter().find(|b| b.id == pot.ball)?;
        let hole = m.game.table().pockets.iter().find(|p| p.id == pot.pocket)?.hole_center;
        let hole = crate::coords::surface(hole, 0.0);
        let back = (hole - to_world(ball.position)).with_y(0.0).normalize_or(Vec3::X);
        Some(PocketView { hole, ball: pot.ball, back, over: None })
    }
}

/// Plays `simulation` to its end: the balls that go down, in order.
fn balls_made(mut simulation: snook_legend_core::Simulation) -> Vec<Pot> {
    use snook_legend_core::Event;
    simulation.run_to_rest();
    let mut touched = std::collections::HashMap::new();
    let mut pots = Vec::new();
    for e in simulation.events() {
        match *e {
            Event::BallBall { time, a, b, .. } => {
                touched.insert(a, time);
                touched.insert(b, time);
            }
            // (A pocket's jaw is part of going in.)
            Event::Cushion { time, ball, jaw: false, .. } | Event::Slate { time, ball, .. } => {
                touched.insert(ball, time);
            }
            Event::Pocketed { time, ball, pocket } => {
                let clear = touched.get(&ball).copied().unwrap_or(0.0);
                pots.push(Pot { ball, pocket, time, clear });
            }
            _ => {}
        }
    }
    pots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_never_enters_the_table() {
        let e = CameraRig::constrain(vec3(0.5, TABLE_HEIGHT + 0.05, 0.2));
        assert!(e.y >= MIN_HEIGHT_OVER_TABLE);
        let outside = CameraRig::constrain(vec3(2.0, 1.0, 0.0));
        assert_eq!(outside.y, 1.0);
        assert!(CameraRig::constrain(vec3(0.0, -3.0, 0.0)).y >= 0.9);
    }

    /// Zoomed in from above, the 3D view stays close, around the same spot.
    #[test]
    fn the_zoom_is_kept_into_the_3d_view() {
        let mut rig = CameraRig::default();
        rig.reset();
        rig.enter_3d();
        assert_eq!(rig.distance, FIXED_DISTANCE, "the whole table, as ever");
        let mut rig = CameraRig::default();
        rig.reset();
        for _ in 0..6 {
            rig.zoom(0.88, Some(vec3(0.6, TABLE_HEIGHT, 0.2)));
        }
        let (zoomed, focus) = (rig.distance, rig.focus);
        rig.enter_3d();
        assert_eq!(rig.mode, CameraMode::Aim);
        assert!(rig.distance <= zoomed && rig.distance >= 0.55, "{}", rig.distance);
        assert_eq!(rig.focus, focus);
    }

    fn ball(id: u8, x: f64, v: (f64, f64)) -> snook_legend_core::Ball {
        let id = snook_legend_core::BallId(id);
        let mut b = snook_legend_core::Ball::at_rest(id, ::glam::DVec2::new(x, 0.0), 0.028);
        b.velocity = ::glam::DVec3::new(v.0, v.1, 0.0);
        b
    }

    #[test]
    fn the_stroke_lasts_until_the_cue_ball_reaches_something() {
        let along = Vec3::X;
        assert!(!reached_something(&[ball(0, 0.0, (2.0, 0.1)), ball(1, 0.5, (0.0, 0.0))], along));
        assert!(reached_something(&[ball(0, 0.4, (1.0, 0.0)), ball(1, 0.5, (1.0, 0.0))], along));
        assert!(reached_something(&[ball(0, 1.0, (-1.5, 0.0))], along), "off a cushion");
    }

    /// Through whole shots, frame by frame: the view doesn't change as the
    /// ball is struck, and never cuts but once, to a pocket.
    #[test]
    fn a_shot_is_seen_whole_with_one_cut_at_most() {
        let mut pockets = 0;
        for seed in 1..=12u64 {
            let own = seed % 2 == 0;
            let mut m = Match::new(
                &crate::MatchSettings::from_config(
                    crate::MatchMode::HotSeat,
                    &crate::config::Config::default(),
                ),
                seed,
            );
            let mut rig = CameraRig {
                tv: !own,
                tv_rolling: own,
                mode: CameraMode::Aim,
                ..CameraRig::default()
            };
            let dt = 1.0 / 60.0;
            for _ in 0..300 {
                rig.update(dt, Some(&m), 0.0);
            }
            m.aim.power = 0.35 + 0.05 * seed as f32;
            assert!(m.shoot());
            let mut before = (rig.eye, rig.target);
            let mut jumps = Vec::new();
            let mut frame = 0;
            while balls_roll(&m) && frame < 3000 {
                let cam = rig.update(dt, Some(&m), 0.0);
                let struck = rig.stroke.hit.is_none();
                let moved = (cam.eye - before.0).length();
                if struck {
                    assert!(moved < 1e-4, "still while the cue ball is on its way");
                }
                if moved > 0.12 {
                    jumps.push((frame, rig.tv_state.pocket.is_some()));
                }
                before = (cam.eye, cam.target);
                m.update(dt);
                frame += 1;
            }
            assert!(frame > 60, "{frame}");
            assert!(jumps.len() <= 1 && jumps.iter().all(|(_, pocket)| *pocket), "{jumps:?}");
            pockets += jumps.len();
        }
        assert!(pockets > 0, "a ball watched into its pocket now and then");
    }

    fn hot_seat(seed: u64) -> Match {
        let config = crate::config::Config::default();
        Match::new(&crate::MatchSettings::from_config(crate::MatchMode::HotSeat, &config), seed)
    }

    /// The view from one game to the next, and through the settings file.
    #[test]
    fn a_game_opens_on_the_view_the_last_one_was_left_with() {
        let (dt, m) = (1.0 / 60.0, hot_seat(3));
        let mut rig = CameraRig { remember: true, ..Default::default() };
        rig.begin();
        rig.open(&m);
        assert_eq!(rig.mode, CameraMode::Top, "nothing chosen: from above");
        assert!((0..200).all(|_| rig.settled(dt, &m).is_none()), "no choice to keep");
        rig.turn(0.4, -0.3);
        assert!(rig.settled(dt, &m).is_none(), "not while it is being turned");
        let kept = (0..200).find_map(|_| rig.settled(dt, &m)).expect("kept once left alone");
        assert!((0..200).all(|_| rig.settled(dt, &m).is_none()), "once");
        let (orbit, pitch) = (rig.orbit, rig.pitch);
        // Another day.
        let mut rig = CameraRig { remember: true, ..Default::default() };
        rig.keep(View::parse(&kept.to_text()));
        rig.begin();
        rig.open(&m);
        assert_eq!(rig.mode, CameraMode::Aim);
        let turn = (rig.orbit - orbit).rem_euclid(std::f32::consts::TAU);
        assert!(turn < 1e-2 || turn > std::f32::consts::TAU - 1e-2);
        assert!((rig.pitch - pitch).abs() < 1e-2);
        // Not remembered: from above, as ever; behind the cue if that is
        // how the player chose to see the table.
        rig.remember = false;
        for (pov, mode) in [(false, CameraMode::Top), (true, CameraMode::Aim)] {
            rig.pov = pov;
            rig.begin();
            rig.open(&m);
            assert_eq!(rig.mode, mode);
        }
        for bad in ["", "1 2 3", "nan 1 1 0 0", "a b c d e"] {
            assert_eq!(View::parse(bad), View::Unset, "{bad}");
        }
    }

    /// However the cue is raised, the eye behind it is above it.
    #[test]
    fn the_views_from_behind_the_cue_see_over_it() {
        let m = hot_seat(5);
        let cue = to_world(m.game.ball(snook_legend_core::BallId::CUE).position);
        for raised in [0.0f32, 0.3, 0.7, 1.1] {
            for (pov, tv) in [(true, false), (false, false), (false, true)] {
                let mut rig = CameraRig {
                    mode: CameraMode::Aim,
                    follow_cue: !tv,
                    cue_elevation: raised,
                    pov,
                    tv,
                    ..Default::default()
                };
                let mut cam = rig.update(1.0 / 60.0, Some(&m), 0.0);
                for _ in 0..600 {
                    cam = rig.update(1.0 / 60.0, Some(&m), 0.0);
                }
                let off = cam.eye - cue;
                let seen_from = off.y.atan2(off.with_y(0.0).length());
                assert!(seen_from > raised + 0.1, "{raised} {pov} {tv}: {seen_from}");
            }
        }
    }

    /// In the first-person view the stroke is seen from where it is played;
    /// then the player stands up. Watched again, the same.
    #[test]
    fn the_player_stands_up_once_the_stroke_is_seen() {
        let dt = 1.0 / 60.0;
        let mut m = hot_seat(7);
        let mut rig = CameraRig { mode: CameraMode::Aim, pov: true, ..Default::default() };
        for _ in 0..300 {
            rig.update(dt, Some(&m), 0.0);
        }
        let low = rig.eye;
        m.aim.power = 0.6;
        assert!(m.shoot());
        for again in [false, true] {
            if again {
                m.start_replay();
                // (The cue ball lies somewhere else by now.)
                for _ in 0..8 {
                    rig.update(dt, Some(&m), 0.0);
                }
                let (from, _) = rig.frozen.unwrap();
                let start =
                    m.last_shot.as_ref().unwrap().start.ball(snook_legend_core::BallId::CUE);
                assert_eq!(from, to_world(start.position));
            }
            let mut highest = rig.eye.y;
            let mut frame = 0;
            while balls_roll(&m) && frame < 3000 {
                rig.update(dt, Some(&m), 0.0);
                if rig.stroke.hit.is_none() && !again {
                    assert!((rig.eye - low).length() < 0.02, "still during the stroke");
                }
                highest = highest.max(rig.eye.y);
                m.update(dt);
                frame += 1;
            }
            assert!(frame > 60 && highest > low.y + 0.6, "{again}: {highest} from {}", low.y);
            for _ in 0..300 {
                rig.update(dt, Some(&m), 0.0);
            }
        }
    }

    /// The director cuts only to a pocket where a ball really drops.
    #[test]
    fn the_pocket_shown_is_one_a_ball_drops_in() {
        let mut seen = 0;
        for seed in 1..=12 {
            let mut m = hot_seat(seed);
            let mut rig = CameraRig { tv: true, mode: CameraMode::Aim, ..Default::default() };
            m.aim.power = 0.5 + 0.04 * seed as f32;
            assert!(m.shoot());
            let mut shown = None;
            while matches!(m.phase, Phase::Simulating(_)) {
                rig.update(1.0 / 60.0, Some(&m), 0.0);
                shown = rig.tv_state.pocket.map(|p| p.ball).or(shown);
                if let Phase::Simulating(p) = &m.phase
                    && let Some(ball) = shown
                    && !p.simulation.ball(ball).unwrap().in_play()
                {
                    seen += 1;
                    shown = None;
                    rig.tv = false;
                }
                m.update(1.0 / 60.0);
            }
            assert!(shown.is_none(), "{seed}: nothing dropped there");
        }
        assert!(seen > 0);
    }

    #[test]
    fn the_top_view_only_never_goes_3d() {
        let mut rig = CameraRig { top_only: true, ..Default::default() };
        rig.enter_3d();
        assert_eq!(rig.mode, CameraMode::Top);
        // Even if something put it in 3D, the next frame is from above.
        rig.mode = CameraMode::Aim;
        rig.orbit = 1.0;
        rig.tv = true;
        let cam = rig.update(0.016, None, 0.0);
        assert_eq!(rig.mode, CameraMode::Top);
        assert_eq!(rig.orbit, 0.0);
        assert!(cam.eye.is_finite());
    }
}
