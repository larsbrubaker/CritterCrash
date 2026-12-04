//! `Game`: the tank and the player's hands. The simulation is the walker, stepped at fixed ticks
//! (`view.json`'s tick rate) by the move intent the player's hands make: the touch stick first,
//! then a gamepad, then the keys (`gfg_drive::first_moving`). Everything else here is
//! presentation, moved on by each frame's elapsed time: the body drawn between the last two ticks
//! so motion is smooth at any frame rate, its legs (`gfg_anim::legs::Gait`), how it carries
//! itself over them (`gfg_anim::legs::Posture`: rising, sinking, pitching and rolling on
//! springs), and the follow camera.
//!
//! `advance` takes the frame's touches and pad from its caller (`FrameInput`), so tests drive
//! the game exactly as the view does; the view reads them from agg-gui's published state.

use gfg_anim::legs::{BodyPose, Gait, LegPose, Posture};
use gfg_drive::{
    first_moving, FixedTicks, FloatingStick, HeldDirections, MoveIntent, StickPose, Walker,
};
use gfg_math::Angle;
use gfg_scene::FollowCamera;
use glam::{Mat4, Vec2, Vec3};

use crate::data::Content;

/// The id the held mouse button goes by among the touches, so a desktop can use the stick.
pub const MOUSE_ID: u64 = u64::MAX;

/// What a frame's hands are doing beyond the keys and mouse the view keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameInput {
    /// Fingers down: `(id, x, y)` in the view's pixels, y up.
    pub touches: Vec<(u64, f64, f64)>,
    /// A gamepad's left stick, -1 to 1 each way, y down the screen (the Gamepad API's way).
    pub pad: Option<(f64, f64)>,
}

/// The game (see the module header).
pub struct Game {
    content: Content,
    ticks: FixedTicks,
    walker: Walker,
    /// The walker before the last tick, to draw between the two.
    before: Walker,
    ticks_run: u64,
    keys: HeldDirections,
    stick: FloatingStick,
    mouse: Option<(f64, f64)>,
    view_size: (f64, f64),
    intent: MoveIntent,
    gait: Gait,
    camera: FollowCamera,
    pose: BodyPose,
    posture: Posture,
}

impl Game {
    /// The tank standing at the base's centre, facing north.
    pub fn new(content: Content) -> Game {
        let walker = Walker::new([0.0, 0.0], Angle::quarter_turns(1));
        let pose = body_pose(&walker, &walker, 0.0, 0.0);
        let gait = Gait::new(content.tank.leg_specs(), content.tank.gait_spec(), &pose);
        let camera = FollowCamera::new(content.view.camera, pose.position);
        let tick = 1.0 / f64::from(content.view.tick_rate);
        let posture = Posture::new(content.tank.posture_spec());
        Game {
            ticks: FixedTicks::new(tick, 8),
            stick: FloatingStick::new(content.view.stick),
            content,
            walker,
            before: walker,
            ticks_run: 0,
            keys: HeldDirections::default(),
            mouse: None,
            view_size: (1.0, 1.0),
            intent: MoveIntent::ZERO,
            gait,
            camera,
            pose,
            posture,
        }
    }

    /// The data it plays.
    pub fn content(&self) -> &Content {
        &self.content
    }

    /// The direction keys held, which the view presses and releases.
    pub fn keys_mut(&mut self) -> &mut HeldDirections {
        &mut self.keys
    }

    /// The mouse button went down at the view's pixel `(x, y)`.
    pub fn press_mouse(&mut self, x: f64, y: f64) {
        self.mouse = Some((x, y));
    }

    /// The mouse moved to `(x, y)`; only a held button counts.
    pub fn move_mouse(&mut self, x: f64, y: f64) {
        if self.mouse.is_some() {
            self.mouse = Some((x, y));
        }
    }

    /// The mouse button came up.
    pub fn release_mouse(&mut self) {
        self.mouse = None;
    }

    /// The view is `width` by `height` pixels.
    pub fn set_view_size(&mut self, width: f64, height: f64) {
        self.view_size = (width.max(1.0), height.max(1.0));
    }

    /// The view's size in pixels.
    pub fn view_size(&self) -> (f64, f64) {
        self.view_size
    }

    /// Moves the game on by a frame that took `elapsed` seconds.
    pub fn advance(&mut self, elapsed: f64, input: &FrameInput) {
        let (w, h) = self.view_size;
        let mut touches = input.touches.clone();
        if let Some((x, y)) = self.mouse {
            touches.push((MOUSE_ID, x, y));
        }
        self.stick.update(&touches, w, h);
        let pad = input.pad.map_or(MoveIntent::ZERO, |(x, y)| {
            MoveIntent::from_axes(x, -y, self.content.view.gamepad_dead_zone)
        });
        self.intent = first_moving(&[self.stick.intent(), pad, self.keys.intent()]);

        for _ in 0..self.ticks.advance(elapsed) {
            self.before = self.walker;
            self.walker
                .step(&self.content.tank.walker, self.intent, self.ticks.tick());
            self.ticks_run += 1;
        }

        // Presentation, by the frame's own time.
        let dt = elapsed.clamp(0.0, 0.25) as f32;
        let last_yaw = self.pose.yaw;
        let mut pose = body_pose(&self.before, &self.walker, self.ticks.alpha() as f32, 0.0);
        let turn = wrap(pose.yaw - last_yaw);
        let rate = if dt > 0.0 { turn / dt } else { 0.0 };
        // The turn rate is eased, so the lean does not flicker between frames that ran a tick
        // and frames that did not.
        let k = 1.0 - (-12.0 * dt).exp();
        pose.yaw_rate = self.pose.yaw_rate + (rate - self.pose.yaw_rate) * k;
        self.pose = pose;
        self.gait.update(dt, &self.pose);
        self.posture.update(dt, &self.pose, &self.gait);
        self.camera
            .update(dt, self.pose.position, self.pose.velocity);
    }

    /// The walker as the simulation has it.
    pub fn walker(&self) -> &Walker {
        &self.walker
    }

    /// Simulation ticks run so far.
    pub fn ticks_run(&self) -> u64 {
        self.ticks_run
    }

    /// The move intent the last frame's hands made.
    pub fn intent(&self) -> MoveIntent {
        self.intent
    }

    /// Where the stick is drawn, while held.
    pub fn stick_pose(&self) -> Option<StickPose> {
        self.stick.pose()
    }

    /// The camera following the tank.
    pub fn camera(&self) -> &FollowCamera {
        &self.camera
    }

    /// The body as drawn: its origin on the ground under its centre, carried by its posture
    /// (risen or lowered, pitched and rolled about its centre). Parts sit on
    /// `body_matrix() * T(0, 0, height)`.
    pub fn body_matrix(&self) -> Mat4 {
        self.posture.body(&self.pose, self.content.tank.body.height)
    }

    /// How the body carries itself, for a game rule that asks it to crouch or rise.
    pub fn posture_mut(&mut self) -> &mut Posture {
        &mut self.posture
    }

    /// Every leg's joints, for drawing.
    pub fn legs(&self) -> Vec<LegPose> {
        self.gait.poses(self.body_matrix())
    }

    /// The body as the legs see it this frame.
    pub fn pose(&self) -> &BodyPose {
        &self.pose
    }
}

/// The body drawn `alpha` of the way from `before` to `after`.
fn body_pose(before: &Walker, after: &Walker, alpha: f32, yaw_rate: f32) -> BodyPose {
    let a = f64::from(alpha);
    let x = before.position[0] + (after.position[0] - before.position[0]) * a;
    let y = before.position[1] + (after.position[1] - before.position[1]) * a;
    let turn = before.heading.turn_to(after.heading) as f64 * a;
    let yaw = ((before.heading.hundredths() as f64 + turn) / 100.0).to_radians() as f32;
    BodyPose {
        position: Vec3::new(x as f32, y as f32, 0.0),
        yaw,
        velocity: Vec2::new(after.velocity[0] as f32, after.velocity[1] as f32),
        yaw_rate,
    }
}

/// An angle brought into -pi..pi.
fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI
}
