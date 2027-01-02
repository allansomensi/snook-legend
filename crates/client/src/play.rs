//! Player controls and the per-frame table overlay (cue, aim line, markers).
//!
//! | Action | Mouse | Keyboard (defaults, see `keys.rs`) |
//! |---|---|---|
//! | Aim | left-drag on the table or the cue, click a spot (Shift: fine) | A / D or ← / → |
//! | Spin | spin ball in the panel | ↑ / ↓, Q / E |
//! | Cue elevation | elevation slider | W / S |
//! | Shoot | power slider + Shoot | hold Space, release |
//! | Ball in hand | drag the cue ball | B toggles, Enter confirms |
//! | Call the 8-ball pocket | click a pocket | |
//! | Camera | right-drag turns the table (3D), wheel zoom | Tab 3D/top, C top view, = / - zoom |

use ::glam::DVec2;
use macroquad::prelude::*;
use snook_legend_core::{BallId, BallInHand, PocketId};

use crate::camera::{CameraMode, CameraRig};
use crate::config::AimGuide;
use crate::coords::{TABLE_HEIGHT, surface, to_table};
use crate::game::{Controller, Match, Phase};
use crate::gfx::SceneCamera;
use crate::keys::{self, Action};
use crate::scene::{Guide, Overlay, RAIL_HEIGHT, Scene};

/// Fraction of a full charge gained per second while Space is held.
const CHARGE_RATE: f32 = 0.7;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    #[default]
    None,
    /// Moving the cue ball in hand.
    Place,
    /// Swinging the cue stick itself around the cue ball.
    Cue,
    /// The cue points at the pointer.
    Point,
    /// Shift-drag: very fine rotation.
    Fine,
}

#[derive(Default)]
pub struct Controls {
    drag: f32,
    last_mouse: Vec2,
    mode: DragMode,
    yaw_before: f64,
    /// How long an aim key has been held (keys speed up).
    key_hold: f64,
    /// Fine-aim speed multiplier from the settings.
    pub sensitivity: f32,
    /// The pointer is over the cue (shown with a "move" cursor).
    over_cue: bool,
    /// The cue grabbed by the stick: the height of the point grabbed (the
    /// pointer is followed at that height, so that point stays under it in
    /// any view) and how far the aim is turned from the line pointer → cue
    /// ball at the grab (kept while it swings: no jump).
    cue_grab: (f32, f64),
    /// A right-button drag that turns the camera.
    orbiting: bool,
    /// How far the pointer moved during that drag.
    orbit_drag: f32,
    /// The shoot key went down during this turn (its release may shoot).
    shoot_armed: bool,
    /// The turn the input is about (a new one, also from one person to the
    /// next at the same computer, starts with nothing held).
    turn: u32,
    /// Two fingers on a touch screen: they turn the table or zoom.
    fingers: crate::touch::TwoFingers,
    /// What the two fingers on the screen are doing, once it is clear.
    gesture: Gesture,
    /// A touch screen: the aim during the drag under way, with when (a
    /// finger lifted off moves a little: the aim from just before counts).
    aim_trail: std::collections::VecDeque<(f64, f64)>,
    /// A touch screen: where the finger and the cue ball were when the
    /// ball in hand was taken (it then follows the finger's movement, not
    /// its place, so the finger never hides it).
    place_from: Option<(DVec2, DVec2)>,
}

/// What two fingers on a touch screen do: undecided until they have moved
/// enough to tell a drag (the table turns) from a pinch (the camera zooms).
/// Then that alone, until they lift: a pinch never turns the table round
/// (or takes it out of the top view) by the little its middle moves.
#[derive(Default, Clone, Copy, PartialEq)]
enum Gesture {
    #[default]
    None,
    /// How far their middle moved (interface units) and how much their
    /// spread changed (log), so far.
    Undecided(f32, f32),
    Turn,
    Zoom,
}

impl Controls {
    /// True while the player is aiming with the mouse (dragging the cue or
    /// the aim point, or moving the cue ball): the HUD gets out of the way.
    pub fn aiming(&self) -> bool {
        (self.mode != DragMode::None && is_mouse_button_down(MouseButton::Left) && self.drag > 3.0)
            // Turning the view with the right button: the table, nothing else.
            || (self.orbiting && self.orbit_drag > 4.0)
    }

    /// The table isn't taking input (a menu, the settings, no game): the
    /// pointer goes back to the arrow, and no drag carries on.
    pub fn idle(&mut self) {
        self.mode = DragMode::None;
        self.shoot_armed = false;
        self.set_over_cue(false);
    }

    /// (The interface shows the pointer's shape asked for each frame: see
    /// `ui::motion::want_cursor`.)
    fn set_over_cue(&mut self, over: bool) {
        self.over_cue = over;
        if over {
            crate::ui::motion::want_cursor(macroquad::miniquad::CursorIcon::Move);
        }
    }
}

/// How far the cue tip stands off the cue ball while aiming: drawn back as
/// the stroke is charged.
fn aim_gap(m: &Match) -> f64 {
    0.006 + if m.aim.charging { 0.03 + m.aim.power as f64 * 0.25 } else { 0.03 }
}

/// How high the butt of the cue is raised while aiming (radians): the shot's
/// own elevation, or what it takes to clear the rail and the other balls.
fn cue_elevation(m: &Match, scene: &Scene, gap: f64) -> f64 {
    m.aim.elevation.max(cue_clearance(m, scene, m.aim.yaw, gap))
}

/// The same for the camera, steady while the stroke is drawn back.
pub fn cue_raised(m: &Match, scene: &Scene) -> f64 {
    cue_elevation(m, scene, 0.036)
}

/// The cue as it is drawn while aiming, `gap` off the cue ball: raised just
/// enough to clear the rail and other balls, like a player would, so it
/// never passes through anything.
fn aiming_cue(m: &Match, scene: &Scene, gap: f64) -> crate::scene::CuePose {
    let elevation = cue_elevation(m, scene, gap);
    scene.cue_pose(
        m.game.params(),
        m.game.ball(BallId::CUE).position,
        m.aim.yaw,
        elevation,
        m.aim.tip,
        gap,
    )
}

/// Where the screen point `mouse` is on (or very near) the cue stick, as it
/// is drawn, anywhere from the tip to the butt: the height of the stick
/// there (in the world, for [`pointer_at_height`]).
fn pointer_on_cue(m: &Match, scene: &Scene, cam: &SceneCamera, mouse: Vec2) -> Option<f32> {
    // No cue is drawn while a decision after the break is pending.
    if m.game.pending_choice().is_some() {
        return None;
    }
    let pose = aiming_cue(m, scene, aim_gap(m));
    let (tip, butt) = (pose.tip, pose.butt());
    // Pixels per metre at a point (how thick the stick looks there).
    let scale = screen_height() / (2.0 * (cam.fovy * 0.5).tan());
    // The stick in short pieces: the part behind the camera (from a low
    // view behind the butt) is left out, the rest still counts.
    const PIECES: usize = 32;
    let mut prev: Option<(Vec2, Vec3)> = None;
    for k in 0..=PIECES {
        let t = k as f32 / PIECES as f32;
        let at = tip.lerp(butt, t);
        let Some(p) = cam.project(at) else {
            prev = None;
            continue;
        };
        if let Some((a, from)) = prev {
            let ab = p - a;
            let s = ((mouse - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            // The stick's half thickness (6 mm at the tip to 14 mm at the
            // butt) on the screen, plus a margin for the pointer (a
            // fingertip's on a touch screen).
            let half = (0.006 + 0.008 * t) * scale / at.distance(cam.eye).max(0.05);
            if mouse.distance(a + ab * s) < grab_margin() + half {
                return Some(from.lerp(at, s).y);
            }
        }
        prev = Some((p, at));
    }
    None
}

/// How far from a thing the pointer may be and still take it (pixels): a
/// fingertip is much less exact than a mouse.
fn grab_margin() -> f32 {
    if crate::touch::enabled() { 22.0 * crate::ui::ui_scale() } else { 14.0 }
}

/// How far the pointer moves, pressed, before a click becomes a drag
/// (pixels): a fingertip rolls a little even in a tap.
fn tap_slop() -> f32 {
    if crate::touch::enabled() { 10.0 * crate::ui::ui_scale() } else { 4.0 }
}

/// A touch screen: the table point a tap at `mouse` means, the centre of
/// the ball nearest the fingertip (on the screen) when one is within its
/// reach; the point under it otherwise.
fn finger_target(
    m: &Match,
    cam: &SceneCamera,
    radius: f32,
    mouse: Vec2,
    under: Option<DVec2>,
) -> Option<DVec2> {
    if !crate::touch::enabled() {
        return under;
    }
    let reach = grab_margin();
    m.game
        .balls()
        .iter()
        .filter(|b| b.in_play() && b.id != BallId::CUE)
        .filter_map(|b| {
            let c = b.xy();
            let p = cam.project(surface(c, radius))?;
            let d = p.distance(mouse);
            (d < reach).then_some((c, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
        .or(under)
}

/// Point on the table (in table coordinates) under the screen point
/// `mouse`, on the level plane at the world height `y`.
fn pointer_at_height(cam: &SceneCamera, mouse: Vec2, y: f32) -> Option<DVec2> {
    let (origin, dir) = cam.ray(mouse);
    if dir.y.abs() < 1e-5 {
        return None;
    }
    let t = (y - origin.y) / dir.y;
    (t > 0.0).then(|| to_table(origin + dir * t))
}

/// Point on the table plane (at ball-centre height) under the mouse.
pub fn pointer_on_table(cam: &SceneCamera, radius: f32) -> Option<DVec2> {
    pointer_at_height(cam, mouse_position().into(), TABLE_HEIGHT + radius)
}

impl Controls {
    /// Camera controls (allowed at any time during a match). Dragging with
    /// the left button outside the table (or anywhere while it's not this
    /// player's turn) turns the view, going 3D; the right button always does.
    pub fn camera(
        &mut self,
        rig: &mut CameraRig,
        cam: &SceneCamera,
        ui_hovered: bool,
        typing: bool,
    ) {
        let mouse: Vec2 = mouse_position().into();
        let delta = mouse - self.last_mouse;
        // A touch screen: two fingers dragged together turn the table (as
        // the right button does), pinched or spread they zoom. Moved in the
        // desktop's pixels: a phone has more of them to the inch.
        if let Some(g) = self.fingers.update() {
            let moved = g.moved / crate::ui::ui_scale().max(0.1);
            if let Gesture::None | Gesture::Undecided(..) = self.gesture {
                let (far, spread) = match self.gesture {
                    Gesture::Undecided(f, s) => (f, s),
                    _ => (0.0, 0.0),
                };
                let (far, spread) = (far + moved.length(), spread + g.spread.ln());
                // A drag of 14 units, or the fingers 6% closer or further.
                self.gesture = if spread.abs() > 0.06 {
                    Gesture::Zoom
                } else if far > 14.0 {
                    Gesture::Turn
                } else {
                    Gesture::Undecided(far, spread)
                };
            }
            match self.gesture {
                Gesture::Turn if moved.length_squared() > 0.0 => {
                    rig.tv_paused = true;
                    self.orbit(rig, moved);
                }
                Gesture::Zoom if (g.spread - 1.0).abs() > 0.0005 => {
                    rig.tv_paused = true;
                    // Towards the point between the fingers, as the wheel
                    // zooms towards the pointer.
                    let toward =
                        pointer_at_height(cam, g.middle, TABLE_HEIGHT).map(|p| surface(p, 0.0));
                    rig.zoom(1.0 / g.spread, toward);
                }
                _ => {}
            }
        } else if crate::touch::fingers() < 2 {
            self.gesture = Gesture::None;
        }
        // Only the right button turns the table (going 3D from the top view);
        // the left button is for aiming and never moves the camera.
        if is_mouse_button_pressed(MouseButton::Right) && !ui_hovered {
            self.orbiting = true;
            self.orbit_drag = 0.0;
        }
        if self.orbiting && is_mouse_button_down(MouseButton::Right) {
            self.orbit_drag += delta.length();
            // A few pixels of slack, so a click doesn't nudge the view.
            if self.orbit_drag > 4.0 {
                rig.tv_paused = true;
                self.orbit(rig, delta);
            }
        }
        if !is_mouse_button_down(MouseButton::Right) {
            self.orbiting = false;
        }
        // A game controller: Y switches the view, the right stick (with RB
        // held) turns the table, the right stick's click puts the camera
        // back, the triggers zoom.
        {
            use crate::gamepad::{self as pad, Axis, Button};
            if pad::pressed(Button::North) {
                rig.tv_paused = true;
                if rig.mode == CameraMode::Top {
                    rig.enter_3d();
                } else {
                    rig.reset();
                }
            }
            if pad::pressed(Button::RightStick) {
                rig.reset();
            }
            if pad::down(Button::RightShoulder) {
                let st = pad::stick(false);
                if st.length() > 0.0 {
                    rig.tv_paused = true;
                    let turn = vec2(st.x, -st.y) * 520.0 * get_frame_time();
                    self.orbit(rig, turn);
                }
            }
            let zoom = pad::axis(Axis::RightTrigger) - pad::axis(Axis::LeftTrigger);
            if zoom != 0.0 {
                rig.tv_paused = true;
                rig.zoom(1.8f32.powf(-zoom * get_frame_time()), None);
            }
        }
        if !typing {
            if keys::pressed(Action::ToggleView) {
                rig.tv_paused = true;
                if rig.mode == CameraMode::Top {
                    rig.enter_3d();
                } else {
                    rig.reset();
                }
            }
            if keys::pressed(Action::ResetCamera) {
                rig.reset();
            }
            // Keyboard zoom: steps while held, like the wheel turning.
            let zoom_in = keys::down(Action::ZoomIn);
            if zoom_in != keys::down(Action::ZoomOut) {
                let rate = 1.6f32.powf(get_frame_time());
                rig.tv_paused = true;
                rig.zoom(if zoom_in { 1.0 / rate } else { rate }, None);
            }
        }
        if !ui_hovered {
            let (_, wheel) = mouse_wheel();
            if wheel != 0.0 {
                let step = if wheel > 0.0 { 0.88 } else { 1.0 / 0.88 };
                let toward = pointer_on_table(cam, 0.0).map(|p| surface(p, 0.0));
                rig.tv_paused = true;
                rig.zoom(step, toward);
            }
        }
    }

    /// A touch screen: notes the aim of the drag under way, with when.
    fn trail_aim(&mut self, yaw: f64) {
        if !crate::touch::enabled() {
            return;
        }
        let now = get_time();
        self.aim_trail.push_back((now, yaw));
        while self.aim_trail.front().is_some_and(|(t, _)| now - t > 0.4) {
            self.aim_trail.pop_front();
        }
    }

    /// The aim a fingertip held still on before lifting off, when only the
    /// lift-off moved it (a fingertip rolls as it leaves the glass). A
    /// finger that was still turning the cue keeps what it did.
    fn settled_aim(&self, now_yaw: f64) -> Option<f64> {
        /// The lift-off: the last this-long before the release.
        const LIFT: f64 = 0.07;
        /// Held still: this long before the lift-off…
        const STILL: f64 = 0.15;
        /// …turning less than this (radians, about 0.06°)…
        const STEADY: f64 = 0.001;
        /// …and then the lift-off moved it less than this (about 0.7°;
        /// more was a turn the player meant).
        const NUDGE: f64 = 0.012;
        let turn = |a: f64, b: f64| {
            (a - b + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
        };
        let now = get_time();
        let at = |ago: f64| self.aim_trail.iter().rev().find(|(t, _)| now - t >= ago).map(|e| e.1);
        let (before, earlier) = (at(LIFT)?, at(LIFT + STILL)?);
        let nudge = turn(now_yaw, before).abs();
        (turn(before, earlier).abs() < STEADY && nudge > 1e-9 && nudge < NUDGE).then_some(before)
    }

    fn orbit(&self, rig: &mut CameraRig, delta: Vec2) {
        rig.turn(delta.x * 0.005, delta.y * 0.004);
    }

    /// Shot controls for a human player.
    pub fn player(
        &mut self,
        m: &mut Match,
        scene: &Scene,
        cam: &SceneCamera,
        rig: &mut CameraRig,
        ui_hovered: bool,
        typing: bool,
    ) {
        let mouse: Vec2 = mouse_position().into();
        let delta = mouse - self.last_mouse;
        self.last_mouse = mouse;
        rig.hold = false;
        if self.turn != m.turns_begun {
            self.turn = m.turns_begun;
            self.mode = DragMode::None;
            self.shoot_armed = false;
        }
        if !m.is_human_turn() {
            self.mode = DragMode::None;
            self.set_over_cue(false);
            // A stroke being charged ends with the turn.
            self.shoot_armed = false;
            return;
        }
        if typing {
            // The chat has the keyboard: no shortcut counts, and a stroke
            // charged with Space ends (its release would never be seen).
            // The pointer still works: a click on the table aims.
            self.shoot_armed = false;
            let was = keys::capturing();
            keys::set_capturing(true);
            self.player_controls(m, scene, cam, rig, ui_hovered, (mouse, delta), true);
            keys::set_capturing(was);
            return;
        }
        self.player_controls(m, scene, cam, rig, ui_hovered, (mouse, delta), false);
    }

    /// The body of [`Controls::player`]: `(mouse, delta)` is the pointer
    /// and how far it moved; `typing`: a field has the keyboard, and only
    /// the pointer counts (the shortcuts are held).
    #[allow(clippy::too_many_arguments)]
    fn player_controls(
        &mut self,
        m: &mut Match,
        scene: &Scene,
        cam: &SceneCamera,
        rig: &mut CameraRig,
        ui_hovered: bool,
        (mouse, delta): (Vec2, Vec2),
        typing: bool,
    ) {
        let dt = get_frame_time() as f64;
        let fine = keys::down(Action::FineAim);
        let pointer_free = !ui_hovered;
        let radius = scene.ball_radius();
        let pointer = pointer_on_table(cam, radius);
        let cue = m.game.ball(BallId::CUE).xy();

        use crate::gamepad::{self as pad, Button};
        // Ball in hand: B toggles placing, Enter confirms (a controller's X
        // and A).
        let pad_x = pad::pressed(Button::West);
        let in_hand = m.game.ball_in_hand().is_some();
        // (X calls the 8's pocket when there is one to call and no ball in hand.)
        if pad_x && !in_hand && m.game.may_call_pocket() && m.is_human_turn() {
            pad_call(m, scene);
        }
        let pad_place = pad_x && in_hand;
        if (keys::pressed(Action::BallInHand) || pad_place) && in_hand {
            let placing = m.is_placing_cue_ball();
            m.set_placing(!placing);
        }
        if !typing && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter)) {
            m.set_placing(false);
        }

        // A "move" cursor over the cue says it can be grabbed.
        let hovering_cue = self.mode == DragMode::Cue
            || (self.mode == DragMode::None
                && !ui_hovered
                && !m.is_placing_cue_ball()
                && pointer_on_cue(m, scene, cam, mouse).is_some());
        self.set_over_cue(hovering_cue);

        // Start of a mouse drag: decide what it does.
        let pressed = is_mouse_button_pressed(MouseButton::Left) && pointer_free;
        if pressed {
            self.drag = 0.0;
            self.yaw_before = m.aim.yaw;
            self.aim_trail.clear();
            self.place_from = pointer.map(|p| (p, cue));
            let on_cue_ball = pointer.is_some_and(|p| p.distance(cue) < radius as f64 * 1.8);
            self.mode =
                if m.game.ball_in_hand().is_some() && (m.is_placing_cue_ball() || on_cue_ball) {
                    m.set_placing(true);
                    DragMode::Place
                } else if let Some(height) = (!m.is_placing_cue_ball())
                    .then(|| {
                        // (Or where a mouse was a moment ago, if it crossed
                        // the stick as it clicked. A finger comes down
                        // where it is: before, the pointer was where the
                        // last one lifted.)
                        pointer_on_cue(m, scene, cam, mouse).or_else(|| {
                            (!crate::touch::enabled())
                                .then(|| pointer_on_cue(m, scene, cam, mouse - delta))
                                .flatten()
                        })
                    })
                    .flatten()
                {
                    // Grabbed anywhere along the stick: it swings from there.
                    let turn = pointer_at_height(cam, mouse, height)
                        .filter(|p| p.distance(cue) > radius as f64 * 1.5)
                        .map_or(0.0, |p| {
                            let d = cue - p;
                            let off = m.aim.yaw - d.y.atan2(d.x);
                            (off + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                                - std::f64::consts::PI
                        });
                    self.cue_grab = (height, turn);
                    DragMode::Cue
                } else if fine {
                    DragMode::Fine
                } else {
                    DragMode::Point
                };
        }
        let down = is_mouse_button_down(MouseButton::Left);
        // (Not the press's own move: a finger that comes down somewhere
        // else takes the pointer there in one jump, from where the last
        // finger lifted, and a tap counted as a drag that long aimed at the
        // spot instead of taking what it touched, a pocket to call.)
        if down && !pressed {
            self.drag += delta.length();
        }
        // A touch screen: a press that became a two-finger gesture (turning
        // the table, zooming) undoes what its first finger did and does
        // nothing more, not even when it lifts: the aim and a ball in hand
        // stay exactly where they were before the fingers came down.
        if crate::touch::enabled() && down && crate::touch::fingers() >= 2 {
            match self.mode {
                DragMode::None => {}
                DragMode::Place => {
                    if let Some((_, ball)) = self.place_from {
                        place_near(m, ball);
                    }
                }
                _ => m.aim.yaw = self.yaw_before,
            }
            self.mode = DragMode::None;
        }
        match self.mode {
            DragMode::Place if down => {
                rig.hold = true;
                // A touch screen: the ball follows the finger's movement
                // (wherever it was put down), so the finger never hides it.
                let to = match (crate::touch::enabled(), self.place_from, pointer) {
                    (true, Some((finger, ball)), Some(p)) => Some(ball + (p - finger)),
                    (_, _, p) => p,
                };
                if let Some(p) = to {
                    place_near(m, p);
                }
            }
            DragMode::Point if down => {
                // The cue points at the mouse; the camera waits until release.
                rig.hold = true;
                if let Some(p) = pointer
                    && p.distance(cue) > radius as f64 * 1.5
                    && self.drag > tap_slop() - 1.0
                {
                    let d = p - cue;
                    m.aim.yaw = d.y.atan2(d.x);
                    self.trail_aim(m.aim.yaw);
                }
            }
            DragMode::Cue if down => {
                // The cue swings around the cue ball, following the pointer:
                // the shot goes from the pointer through the ball.
                rig.hold = true;
                let (height, turn) = self.cue_grab;
                if let Some(p) = pointer_at_height(cam, mouse, height)
                    && p.distance(cue) > radius as f64 * 1.5
                {
                    let d = cue - p;
                    m.aim.yaw = d.y.atan2(d.x) + turn;
                    self.trail_aim(m.aim.yaw);
                }
            }
            DragMode::Fine if down => {
                m.aim.yaw -= delta.x as f64 * 0.0002 * self.sensitivity.max(0.1) as f64;
            }
            _ => {}
        }
        if is_mouse_button_released(MouseButton::Left) {
            let tap = self.drag < tap_slop();
            // A tap on a touch screen means the pocket or else the ball
            // nearest the fingertip.
            let tapped = finger_target(m, cam, radius, mouse, pointer);
            let pocket = finger_pocket(m, scene, cam, mouse);
            match self.mode {
                DragMode::Place => m.set_placing(false),
                DragMode::Point | DragMode::Fine if tap && pointer_free => {
                    m.aim.yaw = self.yaw_before;
                    click(m, scene, tapped, pocket);
                }
                // A click on the stick is a click on the ball or the pocket
                // lying under it (on bare cloth it does nothing: the aim
                // isn't turned around by a touch of the cue).
                DragMode::Cue
                    if tap
                        && pointer_free
                        && (pocket.is_some()
                            || tapped.is_some_and(|p| on_ball_or_pocket(m, scene, p))) =>
                {
                    m.aim.yaw = self.yaw_before;
                    click(m, scene, tapped, pocket);
                }
                // A touch screen: a fingertip rolls as it lifts off; the aim
                // it held still on, just before, is the one that stays.
                DragMode::Point | DragMode::Cue if crate::touch::enabled() => {
                    if let Some(yaw) = self.settled_aim(m.aim.yaw) {
                        m.aim.yaw = yaw;
                    }
                }
                _ => {}
            }
            self.mode = DragMode::None;
            self.place_from = None;
        }
        if m.is_placing_cue_ball() {
            // A controller's left stick moves the ball as the camera sees
            // the table; A puts it down.
            let st = pad::stick(true);
            if st.length() > 0.0 {
                let (right, up) = screen_axes(cam);
                let speed = 0.9 * st.length().powf(1.6) as f64 / st.length() as f64;
                let step = (right * st.x as f64 + up * st.y as f64) * speed * dt;
                place_near(m, cue + step);
            }
            if pad::pressed(Button::South) {
                m.set_placing(false);
                return;
            }
            if !keys::pressed(Action::Shoot) {
                return;
            }
            m.set_placing(false);
        }

        // Keyboard aim: starts very fine and speeds up while held.
        let left = keys::down(Action::AimLeft);
        let right = keys::down(Action::AimRight);
        if left || right {
            self.key_hold += dt;
            let rate =
                if fine { 0.012 } else { 0.03 + 0.9 * (self.key_hold - 0.25).clamp(0.0, 1.0) };
            m.aim.yaw += if left { rate * dt } else { -rate * dt };
        } else {
            self.key_hold = 0.0;
        }
        // A controller: the left stick turns the cue (slowly near the
        // middle, for precision; much more slowly with LB held), the d-pad's
        // left and right nudge it by a hair.
        let st = pad::stick(true);
        if st.x != 0.0 {
            let x = st.x as f64;
            let rate = if pad::down(Button::LeftShoulder) || fine {
                0.01 + 0.08 * x.abs()
            } else {
                0.03 + 1.5 * x.abs().powf(2.4)
            };
            m.aim.yaw -= x.signum() * rate * dt;
        }
        if pad::repeat(Button::DpadLeft) {
            m.aim.yaw += NUDGE;
        }
        if pad::repeat(Button::DpadRight) {
            m.aim.yaw -= NUDGE;
        }
        m.aim.yaw = m.aim.yaw.rem_euclid(std::f64::consts::TAU);

        // Spin and elevation.
        let tip_rate = 1.2 * dt;
        let mut tip = m.aim.tip;
        // The right stick moves the tip on the cue ball (not while RB turns
        // the table).
        if !pad::down(Button::RightShoulder) {
            let rs = pad::stick(false);
            tip.x += rs.x as f64 * tip_rate;
            tip.y += rs.y as f64 * tip_rate;
        }
        if keys::down(Action::SpinUp) {
            tip.y += tip_rate;
        }
        if keys::down(Action::SpinDown) {
            tip.y -= tip_rate;
        }
        if keys::down(Action::SpinLeft) {
            tip.x -= tip_rate;
        }
        if keys::down(Action::SpinRight) {
            tip.x += tip_rate;
        }
        m.aim.tip = if tip.length() > 1.0 { tip.normalize() } else { tip };
        let max_elevation = m.game.params().max_elevation;
        if keys::down(Action::ElevationUp) || pad::down(Button::DpadUp) {
            m.aim.elevation = (m.aim.elevation + 0.6 * dt).min(max_elevation);
        }
        if keys::down(Action::ElevationDown) || pad::down(Button::DpadDown) {
            m.aim.elevation = (m.aim.elevation - 0.6 * dt).max(0.0);
        }

        // Power: hold Space (or the shoot key), release to shoot. Only a
        // press seen during this turn counts: a key still held from the
        // opponent's shot charges nothing, and the window losing the focus
        // (which reports every held key as let go) shoots nothing.
        // (A controller's A: held to charge, let go to shoot; B lets it
        // go without shooting.)
        // (Not while the break's choice waits: A is choosing there.)
        let choosing = m.game.pending_choice().is_some();
        let shoot_down = keys::down(Action::Shoot) || (pad::down(Button::South) && !choosing);
        if keys::pressed(Action::Shoot) || (pad::pressed(Button::South) && !choosing) {
            m.aim.charging = true;
            m.aim.power = 0.0;
            self.shoot_armed = true;
        }
        if keys::focus_lost() {
            self.shoot_armed = false;
        }
        if m.aim.charging && self.shoot_armed {
            // Esc cancels a stroke being charged with Space; a power set on
            // the bar is no stroke (Esc opens the menu and keeps it).
            let pad_cancel = pad::pressed(Button::East) && pad::down(Button::South);
            if (!typing && is_key_pressed(KeyCode::Escape) && keys::down(Action::Shoot))
                || pad_cancel
            {
                m.aim.charging = false;
                m.aim.power = 0.0;
                self.shoot_armed = false;
                // This Esc cancelled the stroke: it doesn't open the menu too.
                m.escape_used = true;
            } else if shoot_down {
                m.aim.power = (m.aim.power + CHARGE_RATE * dt as f32).min(1.0);
            } else if keys::released(Action::Shoot) || pad::released(Button::South) {
                self.shoot_armed = false;
                if m.aim.power > 0.01 {
                    // A controller feels the stroke, as hard as it was.
                    crate::gamepad::rumble(0.15 + 0.6 * m.aim.power, 0.08 + 0.12 * m.aim.power);
                    m.shoot();
                } else {
                    m.aim.charging = false;
                }
            }
        }
    }
}

/// Calls pocket `id` for the 8, and says so.
fn call_eight(m: &mut Match, id: PocketId) {
    m.called_pocket = Some(id);
    let name = m.names[m.game.current_player()].clone();
    m.notify(
        crate::i18n::tw(
            "{name} calls the 8-ball in the {pocket} pocket.",
            &[("name", &name), ("pocket", &crate::i18n::pocket(id))],
        ),
        false,
    );
}

/// A controller's X with the 8 to call: the pocket the 8 goes to when hit
/// straight from where the cue ball is, then the next one round the table
/// at each press.
fn pad_call(m: &mut Match, scene: &Scene) {
    let next = match m.called_pocket {
        Some(id) => {
            let i = PocketId::ALL.iter().position(|p| *p == id).unwrap_or(0);
            PocketId::ALL[(i + 1) % PocketId::ALL.len()]
        }
        None => {
            let cue = m.game.ball(BallId::CUE).xy();
            let eight = m.game.ball(BallId::EIGHT).xy();
            let way = (eight - cue).normalize_or_zero();
            PocketId::ALL
                .into_iter()
                .max_by(|a, b| {
                    let s =
                        |p: PocketId| (scene.pocket_center(p) - eight).normalize_or_zero().dot(way);
                    s(*a).total_cmp(&s(*b))
                })
                .unwrap_or(PocketId::ALL[0])
        }
    };
    call_eight(m, next);
}

/// How far a press of the controller's d-pad turns the cue (radians: a
/// hair, for the last adjustment).
const NUDGE: f64 = 0.0012;

/// The table's directions that are right and up on the screen (unit
/// vectors on the table), as the camera sees it: a controller's stick moves
/// the ball in hand that way.
fn screen_axes(cam: &SceneCamera) -> (DVec2, DVec2) {
    let forward = (cam.target - cam.eye).normalize_or_zero();
    let right_world = forward.cross(cam.up).normalize_or_zero();
    // Up on the screen, laid on the table: the camera's up when it looks
    // straight down, else the way it looks.
    let up_world = if forward.y.abs() > 0.95 { cam.up } else { forward };
    let flat = |v: Vec3| {
        let d = DVec2::new(v.x as f64, -v.z as f64);
        if d.length() > 1e-6 { d.normalize() } else { DVec2::X }
    };
    (flat(right_world), flat(up_world))
}

/// Moves the cue ball in hand to `p`, or to the nearest free legal spot.
fn place_near(m: &mut Match, p: DVec2) {
    if m.game.can_place_cue_ball(p) {
        m.game.place_cue_ball(p);
        return;
    }
    let spec = m.game.table().spec;
    let r = spec.ball_radius;
    let mut q = p;
    // Stay on the cloth and, before the break or after a scratch, in the kitchen.
    q.x = q.x.clamp(-spec.length / 2.0 + r, spec.length / 2.0 - r);
    q.y = q.y.clamp(-spec.width / 2.0 + r, spec.width / 2.0 - r);
    if m.game.ball_in_hand() == Some(BallInHand::Kitchen) {
        q.x = q.x.min(m.game.table().head_string_x() - 1e-4);
    }
    for ring in 0..12 {
        let dist = ring as f64 * r * 0.35;
        let steps = if ring == 0 { 1 } else { 16 };
        let mut best: Option<DVec2> = None;
        for k in 0..steps {
            let a = k as f64 / steps as f64 * std::f64::consts::TAU;
            let c = q + DVec2::from_angle(a) * dist;
            if m.game.can_place_cue_ball(c) && best.is_none_or(|b| b.distance(p) > c.distance(p)) {
                best = Some(c);
            }
        }
        if let Some(c) = best {
            m.game.place_cue_ball(c);
            return;
        }
    }
}

/// Whether a pocket may be called now: the 8's, or (a game recorded until
/// 0.11.1) every shot's.
fn pocket_to_call(m: &Match) -> bool {
    (m.game.calls_shots() && m.game.calls()) || m.game.may_call_pocket()
}

/// Whether a click at `p` would aim at a ball or call a pocket.
fn on_ball_or_pocket(m: &Match, scene: &Scene, p: DVec2) -> bool {
    let r = scene.ball_radius() as f64;
    m.game
        .balls()
        .iter()
        .any(|b| b.in_play() && b.id != BallId::CUE && b.xy().distance(p) < r * 1.6)
        || (pocket_to_call(m)
            && PocketId::ALL.into_iter().any(|id| scene.pocket_center(id).distance(p) < 0.12))
}

/// A touch screen, with a pocket to call: the pocket a tap at `mouse`
/// calls (see [`pick_pocket`]).
fn finger_pocket(m: &Match, scene: &Scene, cam: &SceneCamera, mouse: Vec2) -> Option<PocketId> {
    if !crate::touch::enabled() || !pocket_to_call(m) {
        return None;
    }
    // Where the table point `c` is on the screen, and how far from it the
    // point `r` away is (the most of two ways, in a 3D view).
    let on_screen = |c: DVec2, r: f64, height: f32| -> Option<(Vec2, f32)> {
        let at = cam.project(surface(c, height))?;
        let rim = [DVec2::X, DVec2::Y]
            .into_iter()
            .filter_map(|d| cam.project(surface(c + d * r, height)))
            .map(|q| q.distance(at))
            .fold(0.0, f32::max);
        Some((at, rim))
    };
    let pockets: Vec<_> = PocketId::ALL
        .into_iter()
        .filter_map(|id| {
            let (at, rim) = on_screen(
                scene.pocket_center(id),
                scene.pocket_radius(id) as f64,
                POCKET_RING_HEIGHT,
            )?;
            Some((id, at, rim))
        })
        .collect();
    let radius = scene.ball_radius();
    let balls: Vec<_> = m
        .game
        .balls()
        .iter()
        .filter(|b| b.in_play() && b.id != BallId::CUE)
        .filter_map(|b| on_screen(b.xy(), radius as f64, radius))
        .collect();
    pick_pocket(&pockets, &balls, mouse, grab_margin(), m.called_pocket.is_some())
}

/// The pocket a fingertip at `mouse` calls: the nearest whose hole
/// (`pockets`: where each is on the screen and how wide) is within `reach`
/// of it, so a far pocket, small in a 3D view, is as easy to touch as a
/// near one. Until a pocket is `called` the hole wins over a ball lying in
/// its jaws, as the 8 often does in the pocket it is for; once one is, a
/// tap right on a ball (`balls`, likewise) aims at it.
fn pick_pocket(
    pockets: &[(PocketId, Vec2, f32)],
    balls: &[(Vec2, f32)],
    mouse: Vec2,
    reach: f32,
    called: bool,
) -> Option<PocketId> {
    let (pocket, d) = pockets
        .iter()
        .map(|&(id, at, rim)| (id, at.distance(mouse), rim))
        .filter(|&(_, d, rim)| d < rim + reach)
        .map(|(id, d, _)| (id, d))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let on_ball = balls.iter().any(|&(at, rim)| {
        let to = at.distance(mouse);
        to < rim && to < d
    });
    (!called || !on_ball).then_some(pocket)
}

/// A click on the table: calls a pocket for the 8-ball, or points the cue at
/// the clicked spot (a ball, or any point on the cloth). `pocket`: the one a
/// tap on a touch screen called (see [`finger_pocket`]).
fn click(m: &mut Match, scene: &Scene, at: Option<DVec2>, pocket: Option<PocketId>) {
    if !matches!(m.phase, Phase::Turn { .. }) {
        return;
    }
    let Some(p) = at.or_else(|| pocket.map(|id| scene.pocket_center(id))) else { return };
    let r = scene.ball_radius() as f64;
    // A click right on a ball aims at it, even next to a pocket (the 8
    // sitting in the jaws is aimed at, not taken for the pocket's call).
    let on_ball =
        m.game.balls().iter().any(|b| b.in_play() && b.id != BallId::CUE && b.xy().distance(p) < r);
    let nearest = pocket.map(|id| (id, 0.0)).or_else(|| {
        PocketId::ALL
            .into_iter()
            .map(|id| (id, scene.pocket_center(id).distance(p)))
            .filter(|(_, d)| *d < 0.12)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|_| !on_ball)
    });
    // The official rules with every shot called (a game recorded until
    // 0.11.1): a click on a pocket calls it for this shot; on the pocket
    // already called, the call follows the aim again.
    if m.game.calls_shots()
        && m.game.calls()
        && m.is_human_turn()
        && let Some((id, _)) = nearest
    {
        if m.call_locked && m.called_pocket == Some(id) {
            m.call_from_aim();
        } else {
            m.set_call(Some(id));
        }
        return;
    }
    // Calling a pocket for the 8 (the Brazilian rules: until the first shot
    // at it, the call is then binding; the official rules: on each shot at
    // it). Another click on a pocket changes the call before the shot.
    if m.game.may_call_pocket()
        && let Some((id, _)) = nearest
    {
        call_eight(m, id);
        return;
    }
    let cue = m.game.ball(BallId::CUE).xy();
    // Snap to the centre of a ball that was clicked (or nearly).
    let target = m
        .game
        .balls()
        .iter()
        .filter(|b| b.in_play() && b.id != BallId::CUE)
        .map(|b| (b.xy(), b.xy().distance(p)))
        .filter(|(_, d)| *d < r * 1.6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
        .unwrap_or(p);
    let d = target - cue;
    if d.length() > r {
        m.aim.yaw = d.y.atan2(d.x).rem_euclid(std::f64::consts::TAU);
    }
}

/// The smallest cue elevation (radians) that keeps the cue above the rail and
/// the other balls behind the cue ball.
fn cue_clearance(m: &Match, scene: &Scene, yaw: f64, gap: f64) -> f64 {
    let spec = scene.table.spec;
    let r = spec.ball_radius;
    let cue = m.game.ball(BallId::CUE);
    if !cue.in_play() {
        return 0.0;
    }
    let p = cue.xy();
    let back = -DVec2::from_angle(yaw);
    let (hl, hw) = (spec.length / 2.0, spec.width / 2.0);
    // Cue radius grows from ~6 mm at the tip to ~14 mm at the butt.
    let cue_r = |x: f64| 0.0064 + (x - r - gap).clamp(0.0, 1.45) * 0.0055;
    // Height of the cue axis above the cloth at the cue ball is about one radius.
    let base = r + cue.position.z.max(r) - r;
    let mut slope: f64 = 0.0;
    let mut need = |x: f64, height: f64| {
        if x > 0.01 {
            slope = slope.max((height - base) / x);
        }
    };
    // The cushion nose line behind the cue ball (the rail is just behind it).
    let mut wall = f64::MAX;
    for (d, lim, q) in [(back.x, hl, p.x), (back.y, hw, p.y)] {
        if d > 1e-9 {
            wall = wall.min((lim - q) / d);
        } else if d < -1e-9 {
            wall = wall.min((-lim - q) / d);
        }
    }
    if wall < 2.0 {
        let rail = RAIL_HEIGHT as f64 + 0.004;
        need(wall.max(0.01), rail + cue_r(wall));
    }
    // Balls in the way of the cue.
    for b in m.game.balls().iter().filter(|b| b.in_play() && b.id != BallId::CUE) {
        let rel = b.xy() - p;
        let along = rel.dot(back);
        if along <= 0.0 {
            continue;
        }
        let perp = (rel - back * along).length();
        if perp < r + cue_r(along) + 0.003 {
            need((along - r).max(0.01), 2.0 * r + cue_r(along) + 0.003);
        }
    }
    slope.max(0.0).atan().min(1.2)
}

/// Distance along `dir` until a ball of radius `r` at `start` touches one at `other`.
fn ray_ball(start: DVec2, dir: DVec2, other: DVec2, r: f64) -> Option<f64> {
    let rel = other - start;
    let along = rel.dot(dir);
    if along <= 0.0 {
        return None;
    }
    let perp_sq = rel.length_squared() - along * along;
    let reach = 4.0 * r * r;
    (perp_sq <= reach).then(|| along - (reach - perp_sq).sqrt())
}

/// Where the cue ball, sent from `cue` along `dir`, first stops going
/// straight.
struct Stop {
    /// How far the cue ball's centre travels (m).
    t: f64,
    /// The ball it meets there, if it is a ball.
    target: Option<BallId>,
    /// It goes over the lip of a pocket there.
    in_pocket: bool,
}

/// Distance along `dir` from `start` to the circle of `radius` round
/// `centre`: where it is entered (None when already inside, or missed).
fn ray_circle(start: DVec2, dir: DVec2, centre: DVec2, radius: f64) -> Option<f64> {
    let rel = centre - start;
    let along = rel.dot(dir);
    let perp_sq = rel.length_squared() - along * along;
    if along <= 0.0 || perp_sq > radius * radius || rel.length_squared() < radius * radius {
        return None;
    }
    Some(along - (radius * radius - perp_sq).sqrt())
}

/// Distance along `dir` until a ball at `start` comes within `reach` of the
/// segment `a`–`b` (a cushion nose or a pocket facing), moving towards it.
fn ray_segment(start: DVec2, dir: DVec2, a: DVec2, b: DVec2, reach: f64) -> Option<f64> {
    let e = b - a;
    let len = e.length();
    if len < 1e-9 {
        return ray_circle(start, dir, a, reach);
    }
    let n = e.perp() / len;
    let side = (start - a).dot(n);
    let n = if side < 0.0 { -n } else { n };
    let (dist, closing) = (side.abs(), -dir.dot(n));
    let mut best: Option<f64> = None;
    if closing > 1e-9 {
        // Already against it (a ball frozen to the cushion): stopped at once.
        let t = ((dist - reach) / closing).max(0.0);
        let u = (start + dir * t - a).dot(e) / (len * len);
        if (0.0..=1.0).contains(&u) {
            best = Some(t);
        }
    }
    // The rounded ends (a cushion's point at a pocket).
    for end in [a, b] {
        if let Some(t) = ray_circle(start, dir, end, reach)
            && best.is_none_or(|k| t < k)
        {
            best = Some(t);
        }
    }
    best
}

/// The first thing the cue ball meets going straight along `dir`: what the
/// simulation itself would stop it with (the balls, every cushion and
/// pocket facing, the holes), so the guide is right all over the table —
/// in a pocket's mouth, along a facing, frozen to a ball or a cushion.
fn first_stop(game: &snook_legend_core::EightBallGame, cue: DVec2, dir: DVec2) -> Option<Stop> {
    let table = game.table();
    let r = table.spec.ball_radius;
    let mut stop: Option<Stop> = None;
    let mut closer = |t: f64, target: Option<BallId>, in_pocket: bool| {
        if stop.as_ref().is_none_or(|s| t < s.t) {
            stop = Some(Stop { t: t.max(0.0), target, in_pocket });
        }
    };
    for b in game.balls().iter().filter(|b| b.in_play() && b.id != BallId::CUE) {
        if let Some(t) = ray_ball(cue, dir, b.xy(), r) {
            closer(t, Some(b.id), false);
        }
    }
    // A ball touches a cushion's nose below its own widest point.
    let dh = table.spec.cushion_height - r;
    let reach = (r * r - dh * dh).max(0.0).sqrt();
    for seg in &table.cushions {
        if let Some(t) = ray_segment(cue, dir, seg.a, seg.b, reach) {
            closer(t, None, false);
        }
    }
    for p in &table.pockets {
        if let Some(t) = ray_circle(cue, dir, p.hole_center, p.hole_radius) {
            closer(t, None, true);
        }
    }
    stop
}

/// The pocket a shot along `yaw` sends the first ball it hits to, going
/// straight on from the contact (the official rules call it for the player
/// until they pick one): the one its path points into, if a ball they may
/// hit is hit first and a pocket is within reach of that line.
pub fn predicted_pocket(game: &snook_legend_core::EightBallGame, yaw: f64) -> Option<PocketId> {
    let cue = game.ball(BallId::CUE).xy();
    let dir = DVec2::from_angle(yaw);
    let Stop { t, target: Some(id), .. } = first_stop(game, cue, dir)? else { return None };
    if !game.legal_targets().contains(&id) {
        return None;
    }
    let ball = game.ball(id).xy();
    let out = (ball - (cue + dir * t)).normalize_or_zero();
    if out == DVec2::ZERO {
        return None;
    }
    let table = game.table();
    PocketId::ALL
        .into_iter()
        .filter_map(|p| {
            let pocket = table.pocket(p);
            let to = pocket.mouth_center - ball;
            let along = to.dot(out);
            // Wide of the mouth by more than the ball itself: not this one.
            let wide = (to - out * along).length();
            (along > 0.0 && wide < pocket.half_mouth + table.spec.ball_radius)
                .then_some((p, wide / along))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

/// How high above the cloth the ring round a pocket is drawn (m): over the
/// rail and the casting (or leather) on it, which hid most of the ring.
const POCKET_RING_HEIGHT: f32 = RAIL_HEIGHT + 0.012;

/// Builds the cue and the markings for this frame.
pub fn overlay(m: &Match, scene: &Scene, time: f32) -> Overlay {
    let mut out = Overlay {
        cue_look: m.cue_looks[m.game.current_player() % 2].clone(),
        cue_level: m.cue_levels[m.game.current_player() % 2],
        ..Default::default()
    };
    let table = &scene.table;
    let r = table.spec.ball_radius;
    let cue = m.game.ball(BallId::CUE).xy();
    let line_y = 0.0012;

    // Cue stick.
    let remote_waiting = m.current_controller() == Controller::Remote
        && m.online.as_ref().is_some_and(|o| !o.remote_aimed);
    // A choice the break left comes before any shot: no cue until then.
    let choosing = m.game.pending_choice().is_some();
    let gap = match &m.phase {
        Phase::Turn { placing_cue_ball: false, .. } if !remote_waiting && !choosing => {
            Some(aim_gap(m))
        }
        Phase::Simulating(_) if m.shot_time().is_some_and(|t| t < 0.15) => Some(-0.012),
        _ => None,
    };
    // The head string: while the cue ball is placed behind it, or at all
    // times for those who asked for it (Settings → Game), faint then, like
    // a line chalked on the cloth (replays and watching included).
    let kitchen = m.replay.is_none()
        && m.is_placing_cue_ball()
        && m.game.ball_in_hand() == Some(BallInHand::Kitchen);
    if kitchen || m.head_string {
        let x = table.head_string_x();
        let hw = table.spec.width / 2.0;
        let alpha = if kitchen { 0.35 } else { 0.16 };
        out.guides.push(Guide::Line {
            from: surface(DVec2::new(x, -hw), line_y),
            to: surface(DVec2::new(x, hw), line_y),
            width: 0.003,
            color: Color::new(1.0, 1.0, 1.0, alpha),
        });
    }
    if m.replay.is_some() {
        return out;
    }
    if let Some(gap) = gap {
        out.cue = Some(aiming_cue(m, scene, gap));
    }

    // A drill: the pocket to use, and the circle to leave the cue ball in.
    if let Some(run) = &m.drill {
        use snook_legend_proto::drills::Goal;
        let pulse = 0.5 + 0.5 * (time * 3.0).sin();
        let gold = Color::new(1.0, 0.82, 0.25, 0.55 + 0.35 * pulse);
        let pocket = run.drill().goal.pocket();
        if let Some(id) = pocket {
            out.guides.push(Guide::Ring {
                center: surface(scene.pocket_center(id), POCKET_RING_HEIGHT),
                radius: scene.pocket_radius(id) + 0.018,
                width: 0.008,
                color: gold,
            });
        }
        if let Goal::Position { zone, radius, .. } = run.drill().goal {
            let green = Color::new(0.35, 1.0, 0.5, 0.55 + 0.25 * pulse);
            out.guides.push(Guide::Ring {
                center: surface(zone, line_y),
                radius: radius as f32,
                width: 0.006,
                color: green,
            });
        }
    }

    let Phase::Turn { placing_cue_ball, .. } = m.phase else { return out };

    // The cue ball in hand: a small arrowhead on each of its four sides
    // says it can be moved (faint, breathing a little; in the manner of
    // the ghost ball, nothing that takes the eye off the table).
    if m.game.ball_in_hand().is_some() && m.is_human_turn() {
        let breathe = 0.5 + 0.5 * (time * 2.2).sin();
        let color = Color::new(1.0, 1.0, 1.0, 0.30 + 0.16 * breathe);
        let h = r as f32;
        let reach = r * (1.75 + 0.12 * breathe as f64);
        let size = r * 0.42;
        for out_dir in [DVec2::X, DVec2::NEG_X, DVec2::Y, DVec2::NEG_Y] {
            let tip = cue + out_dir * (reach + size);
            let side = out_dir.perp();
            for wing in [side, -side] {
                out.guides.push(Guide::Line {
                    from: surface(tip, h),
                    to: surface(tip - out_dir * size + wing * size, h),
                    width: 0.0022,
                    color,
                });
            }
        }
    }

    if placing_cue_ball {
        let ok = m.game.can_place_cue_ball(cue);
        let color =
            if ok { Color::new(0.3, 1.0, 0.45, 0.9) } else { Color::new(1.0, 0.3, 0.25, 0.9) };
        // At the height of the ball's centre: round it from any view.
        out.guides.push(Guide::Ring {
            center: surface(cue, r as f32),
            radius: r as f32 * 1.4,
            width: 0.004,
            color,
        });
        return out;
    }

    // Pocket call for the 8-ball (both rules): every pocket pulses until
    // one is called, then the called one is lit.
    if m.game.must_call_pocket() {
        let pulse = 0.5 + 0.5 * (time * 4.0).sin();
        for id in PocketId::ALL {
            let called = m.called_pocket == Some(id);
            if called || m.called_pocket.is_none() {
                let alpha = if called { 1.0 } else { 0.3 + 0.5 * pulse };
                out.guides.push(Guide::Ring {
                    center: surface(scene.pocket_center(id), POCKET_RING_HEIGHT),
                    radius: scene.pocket_radius(id) + 0.018,
                    width: 0.008,
                    color: Color::new(1.0, 0.82, 0.25, alpha),
                });
            }
        }
    }

    // The official rules with every shot called: a pocket the player
    // called by clicking it. The call that follows the aim is never shown:
    // it would say where the aim sends the ball (judging that is the shot).
    if m.game.calls_shots()
        && m.game.calls()
        && matches!(m.phase, Phase::Turn { .. })
        && m.replay.is_none()
        && m.call_locked
        && let Some(id) = m.called_pocket
    {
        out.guides.push(Guide::Ring {
            center: surface(scene.pocket_center(id), POCKET_RING_HEIGHT),
            radius: scene.pocket_radius(id) + 0.018,
            width: 0.009,
            color: Color::new(1.0, 0.82, 0.25, 1.0),
        });
    }

    if m.current_controller() != Controller::Human || choosing {
        return out;
    }

    let guide = m.guide_in_use();
    if guide == AimGuide::Off {
        return out;
    }
    // Aim line to the first contact: a ball, a cushion or a pocket's
    // facing, or the hole of a pocket (the cue ball would go in).
    let dir = DVec2::from_angle(m.aim.yaw);
    let Some(Stop { t, target, in_pocket }) = first_stop(&m.game, cue, dir) else {
        return out;
    };
    // White, or the VIP's own colour (see `perks`).
    let white = crate::perks::aim(0.5);
    let start = cue + dir * r;
    // The lines of the aim run at the height of the balls' centres, from
    // centre to centre: on the cloth they passed beside the ghost ball's
    // centre from any view that is not straight above it.
    let line_y = r as f32;
    if guide == AimGuide::Short {
        let len = t.min(0.35);
        if len > r + 0.005 {
            out.guides.push(Guide::Line {
                from: surface(start, line_y),
                to: surface(cue + dir * len, line_y),
                width: 0.0025,
                color: white,
            });
        }
        return out;
    }
    let ghost = cue + dir * t;
    // A fine, discreet line to a see-through "ghost" ball where the cue ball
    // will make contact. Nothing of it is drawn inside either ball: when
    // the contact is closer than a ball's width there is no line, and when
    // the cue ball is already touching what it is aimed at, no ghost
    // either (it would sit on the cue ball itself).
    if t > 2.0 * r {
        out.guides.push(Guide::Line {
            from: surface(start, line_y),
            to: surface(if in_pocket { ghost } else { ghost - dir * r }, line_y),
            width: 0.0012,
            color: crate::perks::aim(0.42),
        });
    }
    if in_pocket || t < 0.004 {
        return out;
    }
    out.ghost = Some(surface(ghost, r as f32));
    if guide != AimGuide::Full {
        return out;
    }
    if let Some(id) = target {
        let obj = m.game.ball(id).xy();
        let n = (obj - ghost).normalize();
        let legal = m.game.legal_targets().contains(&id);
        let color =
            if legal { Color::new(0.45, 1.0, 0.55, 0.9) } else { Color::new(1.0, 0.4, 0.35, 0.9) };
        out.guides.push(Guide::Line {
            from: surface(obj + n * r, line_y),
            to: surface(obj + n * 0.3, line_y),
            width: 0.0025,
            color,
        });
        let tangent = dir - n * dir.dot(n);
        if tangent.length() > 1e-3 {
            let tangent = tangent.normalize();
            out.guides.push(Guide::Line {
                from: surface(ghost + tangent * r, line_y),
                to: surface(ghost + tangent * 0.15, line_y),
                width: 0.002,
                color: Color::new(1.0, 1.0, 1.0, 0.35),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guide stops where the simulation would: on a cushion's nose, on
    /// a pocket's facing, over a hole, or at once against a touching ball.
    #[test]
    fn the_guide_stops_where_the_ball_would() {
        use snook_legend_core::{EightBallGame, PocketId};
        let mut g = EightBallGame::new(1, 0, snook_legend_core::Rules::Brazilian);
        let (spec, r) = (g.table().spec, g.table().spec.ball_radius);
        let cue = DVec2::new(-0.4, 0.1);
        g.set_up_test_position(&[(BallId::CUE, cue), (BallId(3), cue + DVec2::new(2.0 * r, 0.0))]);
        // Straight at a long cushion: the nose is met a little before the
        // ball's own radius (it sits above the ball's widest point).
        let s = first_stop(&g, cue, DVec2::Y).unwrap();
        let gap = spec.width / 2.0 - cue.y - s.t;
        assert!(s.target.is_none() && !s.in_pocket && gap < r && gap > r - 0.003, "{gap}");
        // Into each pocket along its axis: over the lip, no ghost ball.
        for id in PocketId::ALL {
            let p = *g.table().pocket(id);
            let from = p.mouth_center - p.outward * 0.4;
            let s = first_stop(&g, from, p.outward).unwrap();
            assert!(s.in_pocket, "{id:?}");
            let end = from + p.outward * s.t;
            assert!((end.distance(p.hole_center) - p.hole_radius).abs() < 1e-6, "{id:?}");
        }
        // Past a corner pocket's mouth, at its facing: stopped before the
        // rectangle of the cushion lines would say.
        let p = *g.table().pocket(PocketId::FootLeft);
        let from = p.mouth_center - p.outward * 0.3 + p.outward.perp() * 0.03;
        let dir = (p.mouth_center + p.outward.perp() * 0.075 - from).normalize();
        let s = first_stop(&g, from, dir).unwrap();
        assert!(!s.in_pocket && s.target.is_none());
        let end = from + dir * s.t;
        assert!(end.x < spec.length / 2.0 && end.y < spec.width / 2.0, "{end}");
        // Frozen to a ball and aimed at it: stopped at once, on that ball.
        let s = first_stop(&g, cue, DVec2::X).unwrap();
        assert!(s.t < 1e-6 && s.target == Some(BallId(3)));
        // Aimed away from it: the far cushion.
        assert!(first_stop(&g, cue, -DVec2::X).unwrap().target.is_none());
    }

    /// A fingertip calls the pocket it is near, a ball in the jaws
    /// notwithstanding until a pocket is called.
    #[test]
    fn a_fingertip_calls_the_pocket_it_touches() {
        let pockets = [
            (PocketId::FootLeft, Vec2::new(100.0, 100.0), 30.0),
            // A far pocket, small on the screen in a 3D view.
            (PocketId::HeadLeft, Vec2::new(600.0, 100.0), 8.0),
        ];
        // The 8 in the jaws of the near pocket, 25 pixels from its middle.
        let eight = [(Vec2::new(118.0, 118.0), 14.0)];
        let reach = 33.0;
        let at = |x, y| Vec2::new(x, y);
        // On the hole, on the ball, beside them: the pocket, until one is called.
        for p in [at(100.0, 100.0), at(116.0, 116.0), at(60.0, 70.0)] {
            assert_eq!(pick_pocket(&pockets, &eight, p, reach, false), Some(PocketId::FootLeft));
        }
        // Called: right on the ball aims at it; on the hole still calls.
        assert_eq!(pick_pocket(&pockets, &eight, at(120.0, 120.0), reach, true), None);
        assert_eq!(
            pick_pocket(&pockets, &eight, at(98.0, 96.0), reach, true),
            Some(PocketId::FootLeft)
        );
        // The far pocket, touched a fingertip off.
        assert_eq!(
            pick_pocket(&pockets, &[], at(630.0, 110.0), reach, false),
            Some(PocketId::HeadLeft)
        );
        // Out of reach of both.
        assert_eq!(pick_pocket(&pockets, &[], at(350.0, 300.0), reach, false), None);
    }

    #[test]
    fn ray_hits_ball_in_front() {
        let r = 0.028575;
        let t = ray_ball(DVec2::ZERO, DVec2::X, DVec2::new(0.5, 0.0), r).unwrap();
        assert!((t - (0.5 - 2.0 * r)).abs() < 1e-9);
        assert!(ray_ball(DVec2::ZERO, DVec2::X, DVec2::new(-0.5, 0.0), r).is_none());
        assert!(ray_ball(DVec2::ZERO, DVec2::X, DVec2::new(0.5, 0.2), r).is_none());
    }
}
