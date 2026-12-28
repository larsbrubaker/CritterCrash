//! One critter: its body, its legs' brain, the moves it is in the middle of, and what the last step
//! left behind to tell what the next one does. `Lab` runs one or several of them in one world.

use box3d_rust::body::body_get_linear_velocity;
use box3d_rust::world::World;
use glam::{Vec2, Vec3};

use crate::b3;
use crate::bolts::Blast;
use crate::brawl::Fighter;
use crate::combo::Combos;
use crate::controller::Controller;
use crate::fight::Fight;
use crate::moves::{Moves, Sticks, Trick};
use crate::rig::Rig;
use crate::tuning::Tuning;

pub struct Critter {
    /// Which of them it is, from 0: its colour, and whose hands steer it.
    pub seat: usize,
    pub rig: Rig,
    pub controller: Controller,
    pub moves: Moves,
    /// The fighting moves, their blows for the coming step, and the moves done in a row.
    pub fight: Fight,
    pub(crate) blasts: Vec<Blast>,
    pub(crate) combos: Combos,
    pub combos_won: u32,
    /// The last combo won and when.
    pub(crate) combo: Option<(String, f32)>,
    /// The last trick and when it started.
    pub(crate) last_trick: Option<(Trick, f32)>,
    /// The thruster's burn this step, 0 to 1 of a dash's.
    pub(crate) burn: f32,
    /// The sticks this frame, for the screen to show.
    pub(crate) sticks: Sticks,
    /// The hull's velocity and which legs stood after the last step, to see blows and footfalls.
    pub(crate) hull_velocity: Vec3,
    pub(crate) stood: [bool; 6],
    /// What its phone is to be told.
    pub(crate) messages: Vec<String>,
    /// The boots after the last step, to know how fast they move.
    pub(crate) boots: Option<[Vec3; 6]>,
    /// When the slam that has started lands.
    pub(crate) slam: Option<f32>,
    /// Which way a rail is turning it, 1 counter-clockwise or -1, while one is.
    pub(crate) round_by: f32,
    /// The fastest it has come down in the fall it is in, metres a second.
    pub(crate) falling: f32,
    /// How it stands in a brawl.
    pub fighter: Fighter,
}

impl Critter {
    /// The critter in `seat`, standing at `at` on the ground and facing `yaw`.
    pub fn new(world: &mut World, t: &Tuning, seat: usize, at: Vec3, yaw: f32) -> Critter {
        let rig = Rig::build(world, t, at, yaw);
        let controller = Controller::new(t, world, &rig);
        Critter {
            seat,
            rig,
            controller,
            moves: Moves::new(),
            fight: Fight::default(),
            blasts: Vec::new(),
            combos: Combos::default(),
            combos_won: 0,
            combo: None,
            last_trick: None,
            burn: 0.0,
            sticks: Sticks::default(),
            hull_velocity: Vec3::ZERO,
            stood: [false; 6],
            messages: Vec::new(),
            boots: None,
            slam: None,
            round_by: 0.0,
            falling: 0.0,
            fighter: Fighter::default(),
        }
    }

    /// Puts it on its feet at `at` facing `yaw`, wherever it was, with nothing under way.
    pub(crate) fn stand(&mut self, world: &mut World, t: &Tuning, at: Vec3, yaw: f32) {
        let assist = self.controller.assist;
        self.rig.remove(world);
        self.rig = Rig::build(world, t, at, yaw);
        self.controller = Controller::new(t, world, &self.rig);
        self.controller.assist = assist;
        self.moves = Moves::new();
        self.fight.whirl = None;
        self.blasts.clear();
        self.hull_velocity = Vec3::ZERO;
        self.stood = [false; 6];
        self.boots = None;
        self.slam = None;
        self.falling = 0.0;
    }

    /// The trick that began on the step that ended at `now`, if one did.
    pub fn trick_begun(&self, now: f32) -> Option<Trick> {
        self.last_trick
            .filter(|(_, at)| now - at < crate::lab::STEP / 2.0)
            .map(|(trick, _)| trick)
    }

    /// Whether it still reels from a blow at `now`.
    pub fn is_reeling(&self, now: f32) -> bool {
        now < self.fighter.reels
    }

    /// The hull's velocity, metres a second.
    pub fn velocity(&self, world: &World) -> Vec3 {
        b3::g(body_get_linear_velocity(world, self.rig.hull))
    }

    /// The same over the ground.
    pub fn going(&self, world: &World) -> Vec2 {
        self.velocity(world).truncate()
    }

    /// The hull's speed along its heading, metres a second.
    pub fn forward_speed(&self, world: &World) -> f32 {
        let hull = self.rig.hull_pose(world);
        self.velocity(world).dot(hull.turn * Vec3::X)
    }

    /// The way the hull faces across the ground, radians from +x.
    pub fn heading(&self, world: &World) -> f32 {
        let f = self.rig.hull_pose(world).turn * Vec3::X;
        f.y.atan2(f.x)
    }
}
