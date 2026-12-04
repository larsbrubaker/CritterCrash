//! `Lab`: the whole prototype's state: the Box3D world with the room and the spider in it, the
//! spider's brain (`Controller`), the trick reader (`Moves`) and the camera. `advance` runs it
//! for a frame of any length in fixed physics steps of 1/60 s (4 sub-steps each), so the same
//! sticks give the same walk on any machine's frame rate. `reset` puts the spider back on the
//! pad and rebuilds the room.

use box3d_rust::body::body_get_linear_velocity;
use box3d_rust::types::default_world_def;
use box3d_rust::world::World;
use glam::Vec3;

use crate::b3;
use crate::camera::Follow;
use crate::controller::Controller;
use crate::moves::{Moves, Sticks, Trick};
use crate::rig::Rig;
use crate::room::Room;
use crate::tuning::Tuning;

/// Seconds of one physics step.
pub const STEP: f32 = 1.0 / 60.0;
const SUB_STEPS: i32 = 4;
/// The most steps one frame runs, so a stall does not spiral.
const MOST_STEPS: u32 = 8;

pub struct Lab {
    pub tuning: Tuning,
    pub world: World,
    pub rig: Rig,
    pub room: Room,
    pub controller: Controller,
    pub moves: Moves,
    pub follow: Follow,
    owed: f32,
    time: f32,
    /// The last trick and when it started.
    last_trick: Option<(Trick, f32)>,
    /// The sticks this frame, for the screen to show.
    sticks: Sticks,
}

/// A fresh world: z up.
fn new_world() -> World {
    let mut d = default_world_def();
    d.gravity = b3::v(Vec3::new(0.0, 0.0, -9.8));
    World::new(&d)
}

impl Lab {
    pub fn new(tuning: Tuning) -> Lab {
        let mut world = new_world();
        let room = Room::build(&mut world);
        let rig = Rig::build(&mut world, &tuning, Vec3::ZERO, 0.0);
        let controller = Controller::new(&tuning, &world, &rig);
        let follow = Follow::new(&tuning.camera, 0.0);
        Lab {
            tuning,
            world,
            rig,
            room,
            controller,
            moves: Moves::new(),
            follow,
            owed: 0.0,
            time: 0.0,
            last_trick: None,
            sticks: Sticks::default(),
        }
    }

    /// Back to the start, keeping the tuning and the assist's level.
    pub fn reset(&mut self) {
        let assist = self.controller.assist;
        *self = Lab::new(self.tuning.clone());
        self.controller.assist = assist;
    }

    /// Runs the lab on by `dt` seconds with the sticks held as `sticks`.
    pub fn advance(&mut self, dt: f32, sticks: Sticks) {
        self.sticks = sticks;
        self.owed = (self.owed + dt.clamp(0.0, 0.25)).min(STEP * MOST_STEPS as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step(sticks);
        }
    }

    /// One physics step.
    pub fn step(&mut self, sticks: Sticks) {
        self.time += STEP;
        let speed = self.forward_speed();
        let (cmd, started) = self.moves.read(sticks, STEP, speed, &self.tuning);
        if let Some(t) = started {
            self.last_trick = Some((t, self.time));
        }
        self.controller
            .step(&self.tuning, &mut self.world, &self.rig, &cmd, STEP);
        self.world.step(STEP, SUB_STEPS);
        let hull = self.rig.hull_pose(&self.world);
        let f = hull.turn * Vec3::X;
        let yaw = f.y.atan2(f.x);
        self.follow
            .update(&self.tuning.camera, STEP, yaw, self.forward_speed());
    }

    /// The hull's speed along its heading, metres a second.
    pub fn forward_speed(&self) -> f32 {
        let hull = self.rig.hull_pose(&self.world);
        let v = b3::g(body_get_linear_velocity(&self.world, self.rig.hull));
        v.dot(hull.turn * Vec3::X)
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// The last trick started and how many seconds ago.
    pub fn last_trick(&self) -> Option<(Trick, f32)> {
        self.last_trick.map(|(t, at)| (t, self.time - at))
    }

    pub fn sticks(&self) -> Sticks {
        self.sticks
    }
}
