//! `Lab`: the whole prototype's state: the Box3D world with the course and the spider in it, the
//! spider's brain (`Controller`), the trick reader (`Moves`), the camera, and the run: the clock
//! from the first push of a stick to the goal, the checkpoint a fallen spider comes back to,
//! what it has smashed and popped. `advance` runs it for a frame of any length in fixed physics
//! steps of
//! 1/120 s, so the same sticks give the same walk on any machine's frame rate. `reset` starts the
//! course again.
//!
//! What happens on a step is told three ways: to the eye (`effects`, the camera's `shake`, a moment's
//! stop when something is hit hard), to the ear (`take_sounds`) and to the phone (`take_messages`:
//! the strings `view::PadLink::send` carries, for it to buzz).

use box3d_rust::body::{
    body_apply_force_to_center, body_get_linear_velocity, body_get_mass, destroy_body,
};
use box3d_rust::types::default_world_def;
use box3d_rust::world::World;
use glam::{Vec2, Vec3};

use crate::b3;
use crate::bolts::{throw, Blast, Event, Runner, Striker};
use crate::camera::Follow;
use crate::combo::Combos;
use crate::controller::Controller;
use crate::effects::Effects;
use crate::fight::Fight;
use crate::moves::{Moves, Sticks, Trick};
use crate::rig::{Pose, Rig};
use crate::room::{colors, Kind, Room};
use crate::round::Round;
use crate::steer::Hand;
use crate::tuning::Tuning;
use crate::yard;

/// Seconds of one physics step.
pub const STEP: f32 = 1.0 / 120.0;
/// The most steps one frame runs, so a stall does not spiral.
const MOST_STEPS: u32 = 16;

/// What steers the spider: two sticks, or one hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Sticks(Sticks),
    Hand(Hand),
}

impl From<Sticks> for Input {
    fn from(s: Sticks) -> Input {
        Input::Sticks(s)
    }
}

impl From<Hand> for Input {
    fn from(h: Hand) -> Input {
        Input::Hand(h)
    }
}

/// Where the spider is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Things to knock down (`yard`), for points against the clock (`round`).
    #[default]
    Yard,
    /// The course, from the start to the goal (`room`).
    Course,
    /// Bare ground, for measuring the walk.
    Bare,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Yard => "YARD",
            Place::Course => "COURSE",
            Place::Bare => "BARE",
        }
    }

    /// The other place to play.
    pub fn next(self) -> Place {
        match self {
            Place::Yard => Place::Course,
            _ => Place::Yard,
        }
    }

    fn build(self, world: &mut World) -> Room {
        match self {
            Place::Yard => yard::build(world),
            Place::Course => Room::build(world),
            Place::Bare => Room::bare(world),
        }
    }
}

/// What there is to hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A boot coming down.
    Step,
    /// Something run into.
    Hit,
    /// Something breaking.
    Crack,
    /// A bolt knocked out.
    Bolt,
    /// The spider coming down on the ground: a slam, or from a jump.
    Slam,
    /// A whole thing coming down.
    Down,
    Dash,
    Jump,
    /// The fighting moves (`fight`): a leg spin, a third more of a charge, a launch, a shock wave, something
    /// picked up, and thrown; and a combo won.
    Spin,
    Charge,
    Launch,
    Shock,
    Grab,
    Throw,
    Combo,
    /// The last seconds, one by one, and the end.
    Tick,
    End,
}

impl Sound {
    /// Its name, for whoever plays it.
    pub fn name(self) -> &'static str {
        match self {
            Sound::Step => "step",
            Sound::Hit => "hit",
            Sound::Crack => "crack",
            Sound::Bolt => "bolt",
            Sound::Slam => "slam",
            Sound::Down => "down",
            Sound::Dash => "dash",
            Sound::Jump => "jump",
            Sound::Spin => "spin",
            Sound::Charge => "charge",
            Sound::Launch => "launch",
            Sound::Shock => "shock",
            Sound::Grab => "grab",
            Sound::Throw => "throw",
            Sound::Combo => "combo",
            Sound::Tick => "tick",
            Sound::End => "end",
        }
    }
}

/// The most sounds kept for whoever plays them.
const MOST_SOUNDS: usize = 48;

/// How the run stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Run {
    /// Seconds since the first push of a stick; it stops at the goal.
    pub clock: f32,
    pub started: bool,
    /// The clock when the goal was reached.
    pub finished: Option<f32>,
    /// The last checkpoint passed (an index into `Room::checkpoints`).
    pub checkpoint: usize,
    pub smashed: u32,
    pub popped: u32,
    pub falls: u32,
    /// Bolts knocked out, and things brought down by it.
    pub bolts: u32,
    pub downed: u32,
}

pub struct Lab {
    pub tuning: Tuning,
    pub world: World,
    pub rig: Rig,
    pub room: Room,
    pub controller: Controller,
    pub moves: Moves,
    pub follow: Follow,
    pub effects: Effects,
    pub run: Run,
    owed: f32,
    time: f32,
    /// The last trick and when it started.
    last_trick: Option<(Trick, f32)>,
    /// The thruster's burn this step, 0 to 1 of a dash's.
    burn: f32,
    /// The last notice for the screen (a checkpoint, a fall) and when.
    notice: Option<(String, f32)>,
    /// The sticks this frame, for the screen to show.
    sticks: Sticks,
    /// How hard the camera shakes now, 0 to 1.
    pub(crate) shake: f32,
    /// The hull's velocity and which legs stood after the last step, to see blows and
    /// footfalls.
    hull_velocity: Vec3,
    stood: [bool; 6],
    pub(crate) messages: Vec<String>,
    place: Place,
    /// The boots after the last step, to know how fast they move.
    boots: Option<[Vec3; 6]>,
    /// Seconds of slow time left, after something big came down.
    slow: f32,
    /// Seconds the world still stands still, and seconds before it may again.
    stop: f32,
    stop_again: f32,
    /// When the slam that has started lands.
    slam: Option<f32>,
    /// Which way a rail is turning it, 1 counter-clockwise or -1, while one is.
    round_by: f32,
    /// The fastest it has come down in the fall it is in, metres a second.
    falling: f32,
    /// The round, in the yard.
    pub round: Option<Round>,
    /// The fighting moves, their blows for the coming step, and the moves done in a row.
    pub fight: Fight,
    pub(crate) blasts: Vec<Blast>,
    pub(crate) combos: Combos,
    pub combos_won: u32,
    /// The last combo won and when.
    combo: Option<(String, f32)>,
    sounds: Vec<(Sound, f32)>,
}

/// A fresh world: z up.
fn new_world() -> World {
    let mut d = default_world_def();
    d.gravity = b3::v(Vec3::new(0.0, 0.0, -9.8));
    World::new(&d)
}

impl Lab {
    /// The spider at the start of the course.
    pub fn new(tuning: Tuning) -> Lab {
        Lab::at(tuning, Place::Course)
    }

    /// The spider on bare ground, for measuring the walk.
    pub fn bare(tuning: Tuning) -> Lab {
        Lab::at(tuning, Place::Bare)
    }

    /// The spider in `place`.
    pub fn at(tuning: Tuning, place: Place) -> Lab {
        let mut world = new_world();
        let room = place.build(&mut world);
        let rig = Rig::build(&mut world, &tuning, Vec3::ZERO, 0.0);
        let controller = Controller::new(&tuning, &world, &rig);
        let follow = Follow::new(&tuning.camera, 0.0);
        let round = (place == Place::Yard).then(|| Round::new(&tuning.round));
        Lab {
            tuning,
            world,
            rig,
            room,
            controller,
            moves: Moves::new(),
            follow,
            effects: Effects::default(),
            run: Run::default(),
            owed: 0.0,
            time: 0.0,
            last_trick: None,
            burn: 0.0,
            notice: None,
            sticks: Sticks::default(),
            shake: 0.0,
            hull_velocity: Vec3::ZERO,
            stood: [false; 6],
            messages: Vec::new(),
            place,
            boots: None,
            slow: 0.0,
            stop: 0.0,
            stop_again: 0.0,
            slam: None,
            round_by: 0.0,
            falling: 0.0,
            round,
            fight: Fight::default(),
            blasts: Vec::new(),
            combos: Combos::default(),
            combos_won: 0,
            combo: None,
            sounds: Vec::new(),
        }
    }

    /// The same place from the start, keeping the tuning and the assist's level.
    pub fn reset(&mut self) {
        self.go(self.place);
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// Goes to `place`, from its start.
    pub fn go(&mut self, place: Place) {
        let assist = self.controller.assist;
        *self = Lab::at(self.tuning.clone(), place);
        self.controller.assist = assist;
    }

    /// Moves the spider to checkpoint `index` (the last one if there are fewer), for practising
    /// one stretch of the course.
    pub fn start_at(&mut self, index: usize) {
        self.run.checkpoint = index.min(self.room.checkpoints.len() - 1);
        self.respawn();
    }

    /// Puts the spider back on its feet at the last checkpoint, the course as it is.
    fn respawn(&mut self) {
        let assist = self.controller.assist;
        let at = self.room.checkpoints[self.run.checkpoint];
        // Whatever it had in hand falls.
        self.room
            .things
            .hurl(&mut self.world, Vec3::ZERO, self.time);
        self.fight.whirl = None;
        self.blasts.clear();
        self.rig.remove(&mut self.world);
        self.rig = Rig::build(&mut self.world, &self.tuning, at, 0.0);
        self.controller = Controller::new(&self.tuning, &self.world, &self.rig);
        self.controller.assist = assist;
        self.moves = Moves::new();
        self.follow = Follow::new(&self.tuning.camera, 0.0);
        self.hull_velocity = Vec3::ZERO;
        self.stood = [false; 6];
        self.boots = None;
        self.slam = None;
        self.falling = 0.0;
    }

    pub(crate) fn hear(&mut self, sound: Sound, loud: f32) {
        if self.sounds.len() < MOST_SOUNDS {
            self.sounds.push((sound, loud.clamp(0.0, 1.0)));
        }
    }

    /// Stops the world for a moment, `strength` 0 to 1, unless it has only just stopped.
    fn hold(&mut self, strength: f32) {
        if self.stop_again <= 0.0 {
            self.stop = self.tuning.feel.stop * strength.clamp(0.0, 1.0);
            self.stop_again = self.tuning.feel.stop_apart;
        }
    }

    pub(crate) fn count(&mut self, points: u32, at: Vec3) {
        if let Some(round) = &mut self.round {
            round.count(points, at, &self.tuning.round);
        }
    }

    /// Runs the lab on by `dt` seconds steered by `input`.
    pub fn advance(&mut self, dt: f32, input: impl Into<Input>) {
        let input = input.into();
        self.sticks = match input {
            Input::Sticks(s) => s,
            Input::Hand(_) => Sticks::default(),
        };
        let dt = dt.clamp(0.0, 0.25);
        self.shake *= (-self.tuning.feel.shake_ease * dt).exp();
        self.stop_again -= dt;
        let stopped = self.stop.min(dt);
        self.stop -= stopped;
        let dt = dt - stopped;
        let pace = if self.slow > 0.0 {
            self.tuning.bolts.slow
        } else {
            1.0
        };
        self.slow = (self.slow - dt).max(0.0);
        let dt = dt * pace;
        self.owed = (self.owed + dt).min(STEP * MOST_STEPS as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step(input);
        }
        self.effects.update(dt);
    }

    /// One physics step.
    pub fn step(&mut self, input: impl Into<Input>) {
        let input = input.into();
        self.time += STEP;
        let pushing = match input {
            Input::Sticks(s) => s.left.length() + s.right.length() > 0.2,
            Input::Hand(h) => h.toward.length() > 0.1 || h.wind,
        };
        self.run.started |= pushing;
        if self.run.started && self.run.finished.is_none() {
            self.run.clock += STEP;
        }
        let speed = self.forward_speed();
        let (mut cmd, started) = match input {
            Input::Sticks(s) => self.moves.read(s, STEP, speed, &self.tuning),
            Input::Hand(h) => {
                let yaw = self.heading();
                self.moves.answer(h, STEP, yaw, speed, &self.tuning)
            }
        };
        cmd.yaw_rate += self.glance(cmd.velocity.x);
        if let Some(t) = started {
            self.name_trick(t);
            self.begin_move(t);
            match t {
                Trick::Dash => self.hear(Sound::Dash, 0.8),
                Trick::Jump => self.hear(Sound::Jump, 0.7),
                Trick::Slam => self.slam = Some(self.time + self.tuning.feel.slam_lands),
                _ => {}
            }
        }
        self.fight(&mut cmd);
        self.burn = (cmd.thrust / self.tuning.moves.dash_thrust.max(1e-3)).clamp(0.0, 1.0);
        self.controller
            .step(&self.tuning, &mut self.world, &self.rig, &cmd, STEP);
        self.rollers();
        self.world.step(STEP, self.tuning.solver.sub_steps);

        let hull = self.rig.hull_pose(&self.world);
        // Two sticks steer from the spider's own seat, so the camera turns with it. One hand
        // points at the screen, so the camera keeps looking along the course.
        let yaw = match input {
            // It does not go round with a leg spin.
            Input::Sticks(_) => self.fight.whirl.map_or_else(|| self.heading(), |w| w.from),
            Input::Hand(_) => 0.0,
        };
        let going = self.going();
        self.follow.update(&self.tuning.camera, STEP, yaw, going);
        self.notice_blows(&hull);
        self.notice_course(&hull);
        self.things(&hull);
        self.run_round();
    }

    /// Has the screen and the phone say a trick's name.
    pub(crate) fn name_trick(&mut self, trick: Trick) {
        self.last_trick = Some((trick, self.time));
        self.messages.push(format!("trick:{}", trick.name()));
    }

    pub(crate) fn show_combo(&mut self, name: String) {
        self.combo = Some((name, self.time));
    }

    /// The last combo won and how many seconds ago.
    pub fn combo(&self) -> Option<(&str, f32)> {
        self.combo
            .as_ref()
            .map(|(n, at)| (n.as_str(), self.time - at))
    }

    /// The turn a rail close ahead gives a spider going forward at `speed`, so that it runs along the
    /// rail and does not grind against it: radians a second.
    fn glance(&mut self, speed: f32) -> f32 {
        let f = &self.tuning.feel;
        let Some((low, high)) = self.room.pen.filter(|_| speed > 0.5) else {
            self.round_by = 0.0;
            return 0.0;
        };
        let at = self.rig.hull_pose(&self.world).at.truncate();
        let ahead = Vec2::from_angle(self.heading());
        let sides = [
            (high.x - at.x, Vec2::X),
            (at.x - low.x, -Vec2::X),
            (high.y - at.y, Vec2::Y),
            (at.y - low.y, -Vec2::Y),
        ];
        // How squarely it faces the rail it faces most, of those close by, and the shorter way round.
        let near = sides.iter().filter(|s| s.0 < f.rail_near);
        let facing = near.map(|s| (ahead.dot(s.1), -ahead.perp_dot(s.1)));
        let most = facing.max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((into, way)) = most.filter(|m| m.0 > 0.02) else {
            self.round_by = 0.0;
            return 0.0;
        };
        // It goes on the way it began, or two rails would hold it in their corner.
        if self.round_by == 0.0 {
            self.round_by = way.signum();
        }
        self.round_by * into.sqrt() * f.rail_turn.to_radians()
    }

    /// The round's clock, and its last seconds told one by one.
    fn run_round(&mut self) {
        let started = self.run.started;
        let Some(round) = &mut self.round else {
            return;
        };
        let before = round.left.ceil();
        let ended = round.step(STEP, started);
        let tick = round.left.ceil() < before && round.left < 5.5;
        if ended {
            self.hear(Sound::End, 1.0);
            self.messages.push("goal".into());
        } else if tick && !self.round.as_ref().is_some_and(Round::over) {
            self.hear(Sound::Tick, 0.6);
        }
    }

    /// Whether the spider came down on the ground this step, by a slam or from the air: where,
    /// how far that reaches and how hard it throws what is loose.
    pub(crate) fn landing(&mut self, hull: &Pose) -> Option<Blast> {
        let f = &self.tuning.feel;
        let up = b3::g(body_get_linear_velocity(&self.world, self.rig.hull)).z;
        let ground = self.controller.ground();
        let mut blast = None;
        if self.slam.is_some_and(|at| self.time >= at) {
            self.slam = None;
            let at = hull.apply(Vec3::new(2.0, 0.0, 0.0));
            blast = Some(Blast {
                at: Vec3::new(at.x, at.y, ground + 0.3),
                radius: self.tuning.bolts.slam_reach,
                throw: f.slam_throw,
                lift: 0.5,
                swirl: 0.0,
                bolts: self.tuning.bolts.slam_reach,
            });
        }
        // It has landed when something breaks its fall, be that the ground or the top of a pile. A
        // leg that brushes a crate on the way hardly slows it.
        self.falling = self.falling.max(-up);
        if -up < self.falling * f.stomp_broken {
            if self.falling > f.stomp_from {
                blast = Some(Blast {
                    at: Vec3::new(hull.at.x, hull.at.y, ground + 0.3),
                    radius: f.stomp_reach,
                    throw: f.stomp_throw,
                    lift: 0.5,
                    swirl: 0.0,
                    bolts: f.stomp_reach,
                });
            }
            self.falling = 0.0;
        }
        if let Some(b) = blast {
            self.effects.ring(b.at - Vec3::Z * 0.3, 1.2);
            self.shake = 1.0;
            self.hear(Sound::Slam, 1.0);
            self.messages.push("hit:1.00".into());
        }
        blast
    }

    /// The spider's blows on what comes apart, and what came of them.
    fn things(&mut self, hull: &Pose) {
        let blasts = self.blows(hull);
        let Some(ground) = self.room.ground else {
            return;
        };
        let boots: [Vec3; 6] = std::array::from_fn(|i| self.rig.boot(&self.world, &self.tuning, i));
        let was = self.boots.replace(boots).unwrap_or(boots);
        let mut strikers: Vec<Striker> = (0..6)
            .map(|i| Striker {
                at: boots[i],
                velocity: (boots[i] - was[i]) / STEP,
                radius: self.tuning.leg.foot,
            })
            .collect();
        strikers.push(Striker {
            at: hull.at,
            velocity: b3::g(body_get_linear_velocity(&self.world, self.rig.hull)),
            radius: self.tuning.body.radius,
        });
        let runner = Runner {
            at: hull.at,
            radius: self.tuning.body.radius,
            velocity: b3::g(body_get_linear_velocity(&self.world, self.rig.hull)),
        };
        let events = self.room.things.update(
            &mut self.world,
            ground,
            &self.tuning.bolts,
            (self.time, STEP),
            self.room.floor,
            &strikers,
            &blasts,
            runner,
        );
        let points = self.tuning.round.clone();
        if blasts.iter().any(|b| b.swirl == 0.0) && !events.is_empty() {
            self.hold(1.0);
        }
        let hit = |e: &Event| {
            matches!(
                e,
                Event::Popped { .. } | Event::Struck { .. } | Event::Knocked { .. }
            )
        };
        if events.iter().any(hit) {
            self.combo_hit();
        }
        for event in events {
            match event {
                Event::Popped { at, out } => {
                    self.run.bolts += 1;
                    let size = 2.0 * self.tuning.bolts.radius;
                    self.effects.bolt(at, out, size, colors::BOLT);
                    self.effects.flash(at, 0.6);
                    self.shake = self.shake.max(0.7);
                    self.hold(1.0);
                    self.hear(Sound::Bolt, 1.0);
                    self.count(points.bolt, at);
                    self.messages.push("smash".into());
                }
                Event::Struck { at, speed } => {
                    let hard = (speed / self.tuning.moves.dash_speed).clamp(0.2, 1.0);
                    self.effects.flash(at, hard * 0.5);
                    self.shake = self.shake.max(hard * 0.8);
                    self.hold(hard);
                    self.hear(Sound::Hit, hard);
                }
                Event::Knocked { at, big } => {
                    self.count(if big { points.big } else { points.piece }, at);
                    self.run.smashed += 1;
                    self.effects.burst(at, 0xfffaf0, 4, 3.0);
                    self.shake = self.shake.max(if big { 0.35 } else { 0.2 });
                    self.messages.push("smash".into());
                }
                Event::Burst { at, size, color } => {
                    self.effects.shatter(at, size, color);
                    self.hear(Sound::Crack, (size.max_element() * 0.6).clamp(0.4, 1.0));
                }
                Event::Down { name, at } => {
                    self.count(points.down, at + Vec3::Z * 2.0);
                    self.hear(Sound::Down, 1.0);
                    self.run.downed += 1;
                    self.notice = Some((format!("{name} DOWN!"), self.time));
                    self.slow = self.tuning.bolts.slow_time;
                }
                Event::Back { at, reach } => self.effects.ring(at, reach / 8.0),
            }
        }
    }

    /// The rollers: each comes at the spider while it is near, and pops when struck hard or
    /// when it falls off the course.
    fn rollers(&mut self) {
        let hull = self.rig.hull_pose(&self.world);
        let r = &self.tuning.rollers;
        let mut popped = Vec::new();
        for e in self.room.enemies.iter_mut().filter(|e| e.alive) {
            let p = Pose::of(&self.world, e.body);
            let v = b3::g(body_get_linear_velocity(&self.world, e.body));
            let struck = e.struck || (v - e.velocity).length() > r.pop_blow;
            e.velocity = v;
            // It bursts on the spider too: one knock each, never a shoving match.
            let reach = self.tuning.body.radius + e.radius + r.touch;
            let touched = (p.at - hull.at).length() < reach;
            if struck || touched || p.at.z < self.room.floor {
                e.alive = false;
                destroy_body(&mut self.world, e.body);
                popped.push(p.at);
                continue;
            }
            let to = (hull.at - p.at).truncate();
            let near = to.length() < r.sight && (hull.at.z - p.at.z).abs() < 2.5;
            if near && v.truncate().length() < r.speed {
                let push = to.normalize_or_zero() * (r.accel * body_get_mass(&self.world, e.body));
                body_apply_force_to_center(&mut self.world, e.body, b3::v(push.extend(0.0)), true);
            }
        }
        for at in popped {
            self.run.popped += 1;
            self.effects.burst(at, colors::ROLLER, 26, 6.0);
            self.shake = self.shake.max(0.7);
            self.hold(0.8);
            self.hear(Sound::Bolt, 0.8);
            self.messages.push("smash".into());
        }
    }

    /// Footfalls and blows to the hull, for the eye, the ear and the phone.
    fn notice_blows(&mut self, hull: &Pose) {
        let standing = self.controller.standing();
        let loads = self.controller.loads();
        let weight = self.rig.mass * 9.8;
        for i in 0..6 {
            if standing[i] && !self.stood[i] {
                let boot = self.rig.boot(&self.world, &self.tuning, i);
                let at = boot - Vec3::Z * self.tuning.leg.foot;
                let load = (loads[i] / weight).clamp(0.0, 1.0);
                self.effects.step(at, load);
                self.hear(Sound::Step, 0.3 + 0.7 * load);
            }
        }
        self.stood = standing;

        let v = b3::g(body_get_linear_velocity(&self.world, self.rig.hull));
        let blow = (v - self.hull_velocity).length();
        self.hull_velocity = v;
        let felt = self.tuning.feel.blow;
        if blow > felt {
            let strength = ((blow - felt) / felt).clamp(0.1, 1.0);
            self.shake = self.shake.max(strength * 0.6);
            self.messages.push(format!("hit:{strength:.2}"));
            if strength > 0.4 {
                let ground = Vec3::new(hull.at.x, hull.at.y, self.controller.ground());
                self.effects.ring(ground, strength);
            }
        }
    }

    /// What the spider has done to the course, and where on it the spider is.
    fn notice_course(&mut self, hull: &Pose) {
        let feel = &self.tuning.feel;
        let now = self.time;
        let (mut broken, mut burst) = (Vec::new(), Vec::new());
        for p in self.room.props.iter_mut() {
            if p.kind != Kind::Breakable || p.gone {
                continue;
            }
            let at = Pose::of(&self.world, p.body).at;
            match p.knocked {
                // Knocked from its place, with the spider there to have done it; or under
                // the hull, where it would wedge.
                None => {
                    let from_hull = (at - hull.at).length();
                    let moved = (at - p.home).length() > feel.knocked && from_hull < 6.0;
                    if moved || from_hull < feel.trample {
                        p.knocked = Some(now);
                        broken.push((at, p.body));
                    }
                }
                // A moment to fly, then it bursts and is gone.
                Some(since) => {
                    if now - since > feel.burst_after {
                        p.gone = true;
                        destroy_body(&mut self.world, p.body);
                        burst.push((at, p.color));
                    }
                }
            }
        }
        let going = b3::g(body_get_linear_velocity(&self.world, self.rig.hull));
        let speed = going.truncate().length();
        for (at, body) in broken {
            self.run.smashed += 1;
            if speed > self.tuning.bolts.kick_from {
                let way = going / speed + (at - hull.at).normalize_or_zero();
                let (kick, light) = (self.tuning.bolts.kick, self.tuning.bolts.light);
                throw(&mut self.world, body, way, speed * kick, light, 0.5);
                let hard = (speed / self.tuning.moves.dash_speed).clamp(0.2, 1.0);
                self.hold(hard);
                self.hear(Sound::Hit, hard);
            }
            self.effects.burst(at, 0xfffaf0, 4, 3.0);
            self.shake = self.shake.max(0.25);
            self.messages.push("smash".into());
        }
        for (at, color) in burst {
            self.effects.smash(at, color);
            self.hear(Sound::Crack, 0.6);
        }

        for (i, cp) in self.room.checkpoints.iter().enumerate() {
            let near = (hull.at - *cp).truncate().length() < 3.0 && hull.at.z > cp.z;
            if i > self.run.checkpoint && near {
                self.run.checkpoint = i;
                self.notice = Some(("CHECKPOINT".into(), self.time));
                self.effects.burst(*cp + Vec3::Z, colors::GOAL, 14, 4.0);
            }
        }
        if let (Some((goal, radius)), None) = (self.room.goal, self.run.finished) {
            if (hull.at - goal).truncate().length() < radius && hull.at.z > goal.z {
                self.run.finished = Some(self.run.clock);
                self.messages.push("goal".into());
                self.sounds.push((Sound::End, 1.0));
                for k in 0..4 {
                    let color = [colors::GOAL, colors::CRATE, colors::ROLLER, 0xffffff][k];
                    self.effects.burst(goal + Vec3::Z * 1.5, color, 24, 8.0);
                }
            }
        }
        if hull.at.z < self.room.floor {
            self.run.falls += 1;
            self.notice = Some(("FELL! BACK YOU GO".into(), self.time));
            self.respawn();
        }
    }

    /// The way the hull faces across the ground, radians from +x.
    pub fn heading(&self) -> f32 {
        let f = self.rig.hull_pose(&self.world).turn * Vec3::X;
        f.y.atan2(f.x)
    }

    /// The hull's speed along its heading, metres a second.
    pub fn forward_speed(&self) -> f32 {
        let hull = self.rig.hull_pose(&self.world);
        let v = b3::g(body_get_linear_velocity(&self.world, self.rig.hull));
        v.dot(hull.turn * Vec3::X)
    }

    /// The hull's velocity over the ground, metres a second.
    pub fn going(&self) -> Vec2 {
        b3::g(body_get_linear_velocity(&self.world, self.rig.hull)).truncate()
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// How hard the thruster burns now, 0 to 1.
    pub fn burn(&self) -> f32 {
        self.burn
    }

    /// The last trick started and how many seconds ago.
    pub fn last_trick(&self) -> Option<(Trick, f32)> {
        self.last_trick.map(|(t, at)| (t, self.time - at))
    }

    /// The last notice and how many seconds ago.
    pub fn notice(&self) -> Option<(&str, f32)> {
        self.notice
            .as_ref()
            .map(|(n, at)| (n.as_str(), self.time - at))
    }

    pub fn sticks(&self) -> Sticks {
        self.sticks
    }

    /// How hard the camera shakes now, 0 to 1.
    pub fn shake(&self) -> f32 {
        self.shake
    }

    /// What there has been to hear since the last call, and how loud, 0 to 1.
    pub fn take_sounds(&mut self) -> Vec<(Sound, f32)> {
        std::mem::take(&mut self.sounds)
    }

    /// What has happened since the last call, as the strings the phone is sent
    /// (`view::PadLink::send`).
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }
}
