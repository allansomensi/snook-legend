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
}

/// What the broadcast is showing.
#[derive(Debug, Clone, Copy, Default)]
struct TvState {
    /// The balls were rolling last frame.
    rolling: bool,
    /// Seconds since the last change of what is happening.
    time: f32,
    /// Shots shown so far (picks the angle of the next one).
    shots: u32,
    /// Where the shot was aimed (the yaw as it was struck).
    yaw: f32,
    /// The establishing shot of this turn is over.
    close: bool,
    /// The previous frame's angle (a change is a cut).
    angle: u8,
    /// When this shot's cue ball reached something (seconds into it).
    hit: Option<f32>,
    /// This shot's cut: to the pocket a ball was heading for. One a shot.
    pocket: Option<PocketView>,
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
const POCKET_SOON: f64 = 0.55;
const POCKET_LATE: f64 = 1.9;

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
            && self.orbit.abs() < 1e-3
            && self.focus.length() < 1e-3
            && (self.pitch - pitch).abs() < 1e-3
            && (self.distance - distance).abs() < 1e-3
    }

    pub fn reset(&mut self) {
        self.tv_paused = false;
        self.mode = CameraMode::Top;
        self.orbit = 0.0;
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

    /// The broadcast's view of `m`, directed as on television. A turn opens
    /// on the whole table, the camera craning slowly down; then over the
    /// shooter's shoulder, pushing in while they aim. The stroke is seen
    /// whole from there: the camera stays until the cue ball reaches a ball
    /// (or a cushion), then rises behind the shot and follows the play in
    /// one movement. One cut a shot at the most: to a pocket a ball is
    /// surely heading for, in time to see it come and drop; from there the
    /// camera lifts to what is still rolling.
    fn tv_view(&mut self, dt: f32, m: &Match) -> TvShot {
        use snook_legend_core::BallId;
        let center = vec3(0.0, TABLE_HEIGHT, 0.0);
        let rolling = balls_roll(m);
        let st = &mut self.tv_state;
        if rolling != st.rolling {
            st.rolling = rolling;
            st.time = 0.0;
            st.close = false;
            st.hit = None;
            st.pocket = None;
            if rolling {
                st.shots += 1;
                st.yaw = -(m.aim.yaw as f32);
            }
        }
        st.time += dt;
        let t = st.time;
        // A camera held by hand: a slow, small drift.
        let drift =
            vec3((t * 0.7).sin() * 0.018, (t * 0.9).sin() * 0.008, (t * 0.55).cos() * 0.018);
        let cue = to_world(m.game.ball(BallId::CUE).position);
        let yaw = if rolling { st.yaw } else { -(m.aim.yaw as f32) };
        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
        let side = if m.game.current_player() == 0 { 1.0 } else { -1.0 };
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
            // Over the shoulder, pushing in slowly.
            let k = smooth((t - 2.6) / 5.0);
            let (pitch, dist) = (0.36 - 0.06 * k, 1.45 - 0.35 * k);
            let eye = cue - forward * dist * pitch.cos() + Vec3::Y * dist * pitch.sin() + drift;
            return TvShot::To {
                eye: Self::constrain(eye),
                look: cue + forward * 0.55,
                fov: 46f32.to_radians(),
                rate: 3.0,
                angle: ANGLE_SHOULDER,
            };
        }
        let balls = m.balls();
        if st.hit.is_none() && (reached_something(balls, forward) || t > STROKE_MAX) {
            st.hit = Some(t);
        }
        let Some(hit) = st.hit.filter(|_| t >= STROKE_MIN) else { return TvShot::Hold };
        let since = t - hit.max(STROKE_MIN);
        // The balls in motion: where the action is.
        let moving: Vec<Vec3> = balls
            .iter()
            .filter(|b| b.in_play() && b.velocity.length() > 0.02)
            .map(|b| to_world(b.position))
            .collect();
        let action = if moving.is_empty() {
            center
        } else {
            moving.iter().fold(Vec3::ZERO, |a, p| a + *p) / moving.len() as f32
        };
        let look = center.lerp(vec3(action.x, TABLE_HEIGHT, action.z), 0.45);
        if st.pocket.is_none() && since > 0.25 {
            st.pocket = pocket_ahead(m, balls);
        }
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
                rate: 1.6 * smooth((p.over.unwrap_or(0.7) - 0.7) / 0.6),
                angle: ANGLE_POCKET,
            };
        }
        // Up behind the shot, a little to one side or the other in turn,
        // starting gently.
        let turn = if st.shots.is_multiple_of(2) { 0.32 } else { -0.32 };
        let (sin, cos) = (yaw + turn).sin_cos();
        let (pitch, dist) = (0.66f32, 2.35f32);
        let eye =
            look - vec3(cos, 0.0, sin) * dist * pitch.cos() + Vec3::Y * dist * pitch.sin() + drift;
        TvShot::To {
            eye: Self::constrain(eye),
            look,
            fov: 48f32.to_radians(),
            rate: 2.0 * smooth(since / 0.8),
            angle: st.angle,
        }
    }

    /// The first-person view of `m`: low behind the cue ball, as if the
    /// player held the cue, looking down the line of the shot (raised a
    /// little with the cue's elevation). `focus`/`base` hold it still
    /// while the balls roll.
    fn pov_view(&self, m: &Match, focus: Vec3, base: f32) -> (Vec3, Vec3) {
        let forward = vec3(base.cos(), 0.0, base.sin());
        let elevation = m.aim.elevation as f32;
        let back = 0.62 * (self.distance / DEFAULT_DISTANCE).clamp(0.6, 1.8);
        let eye = focus - forward * back + Vec3::Y * (0.34 + 0.35 * elevation);
        let look = focus + forward * 1.3 + Vec3::Y * 0.02;
        (Self::constrain(eye), look)
    }

    pub fn update(&mut self, dt: f32, m: Option<&Match>, elapsed: f32) -> SceneCamera {
        if self.top_only {
            self.mode = CameraMode::Top;
            self.orbit = 0.0;
        }
        // The broadcast: watching a game, or the player's own while the
        // balls roll.
        let rolling = m.is_some_and(balls_roll);
        let directed = if (self.tv || (self.tv_rolling && rolling))
            && !self.top_only
            && !self.tv_paused
            && let Some(m) = m
        {
            let started = rolling && !self.tv_state.rolling;
            let shot = self.tv_view(dt, m);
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
                TvShot::Hold if self.initialised => {}
                TvShot::Hold => {
                    self.initialised = false;
                }
                TvShot::To { eye, look, fov, rate, angle } => {
                    let cut = angle != self.tv_state.angle || !self.initialised;
                    self.tv_state.angle = angle;
                    // A cut: straight to the new angle, as on television.
                    // Within one angle the camera glides after the play.
                    let k = if cut { 1.0 } else { 1.0 - (-dt * rate).exp() };
                    self.eye = self.eye.lerp(eye, k);
                    self.target = self.target.lerp(look, k);
                    self.fovy += (fov - self.fovy) * k;
                    self.initialised = true;
                }
            }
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
        // Back from the broadcast: the next one starts with a wide shot, and
        // the player's next stroke as a new one.
        self.tv_state.angle = 0;
        self.tv_state.rolling &= rolling;
        let center = vec3(0.0, TABLE_HEIGHT, 0.0);
        let mut rate = 7.0;
        let mut top_fov = TOP_FOV;
        let (eye, target, up) = match m {
            None => {
                let t = elapsed * 0.07;
                (center + vec3(t.cos() * 2.6, 0.75, t.sin() * 2.1), center, Vec3::Y)
            }
            Some(m) => {
                let moving = matches!(m.phase, Phase::Simulating(_) | Phase::Pause(_));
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
                    CameraMode::Aim if self.pov => {
                        // (Turning with the aim at once, as a head would.)
                        rate = if moving { 4.0 } else { 14.0 };
                        let (eye, look) = self.pov_view(m, focus, base);
                        (eye, look, Vec3::Y)
                    }
                    CameraMode::Aim if !self.follow_cue => {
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
                    CameraMode::Aim if moving && self.follow_shots && !self.hold => {
                        // A wider, higher view from the shooter's side to watch the balls.
                        rate = 2.2;
                        let yaw = base + self.orbit;
                        let forward = vec3(yaw.cos(), 0.0, yaw.sin());
                        let look = center.lerp(focus, 0.3);
                        let (pitch, dist) =
                            (0.62f32.max(self.pitch), 2.25 * self.distance / DEFAULT_DISTANCE);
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
                            self.pitch.max(m.aim.elevation as f32 + 0.2)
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

/// A shot is being played: the balls roll, or its result is read.
fn balls_roll(m: &Match) -> bool {
    matches!(m.phase, Phase::Simulating(_) | Phase::Settling(_) | Phase::Pause(_))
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

/// A ball surely on its way to a pocket, in time to be watched there: the
/// first to arrive.
fn pocket_ahead(m: &Match, balls: &[snook_legend_core::Ball]) -> Option<PocketView> {
    let table = m.game.table();
    let mut best: Option<(f64, PocketView)> = None;
    for b in balls.iter().filter(|b| b.in_play() && b.id != snook_legend_core::BallId::CUE) {
        let v = b.velocity.truncate();
        let speed = v.length();
        if speed < 0.25 {
            continue;
        }
        let (dir, at) = (v / speed, b.position.truncate());
        for p in &table.pockets {
            let rel = p.hole_center - at;
            let along = rel.dot(dir);
            let off = (rel - dir * along).length();
            let when = along / speed;
            if !(POCKET_SOON..POCKET_LATE).contains(&when) || off > 0.05 {
                continue;
            }
            // Nothing in its way.
            let blocked = balls.iter().any(|o| {
                let r = o.position.truncate() - at;
                let a = r.dot(dir);
                o.id != b.id
                    && o.in_play()
                    && a > 0.0
                    && a < along
                    && (r - dir * a).length() < 2.0 * table.spec.ball_radius
            });
            if !blocked && best.is_none_or(|(w, _)| when < w) {
                let hole = crate::coords::surface(p.hole_center, 0.0);
                let back = (hole - to_world(b.position)).with_y(0.0).normalize_or(Vec3::X);
                best = Some((when, PocketView { hole, ball: b.id, back, over: None }));
            }
        }
    }
    best.map(|(_, p)| p)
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
                let struck = rig.tv_state.hit.is_none();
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
