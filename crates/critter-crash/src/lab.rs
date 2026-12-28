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
use crate::brawl::{self, Brawl};
use crate::camera::Follow;
use crate::critter::Critter;
use crate::effects::Effects;
use crate::moves::{Sticks, Trick};
use crate::rig::Pose;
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

impl Input {
    /// Whether it asks for anything.
    pub fn pushes(&self) -> bool {
        match self {
            Input::Sticks(s) => s.left.length() + s.right.length() > 0.2,
            Input::Hand(h) => h.toward.length() > 0.1 || h.wind,
        }
    }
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
    /// A deck with no rail, for knocking one another off (`brawl`).
    Brawl,
    /// Bare ground, for measuring the walk.
    Bare,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Yard => "YARD",
            Place::Course => "COURSE",
            Place::Brawl => "BRAWL",
            Place::Bare => "BARE",
        }
    }

    /// The next place to play, round and round.
    pub fn next(self) -> Place {
        match self {
            Place::Yard => Place::Brawl,
            Place::Brawl => Place::Course,
            _ => Place::Yard,
        }
    }

    fn build(self, world: &mut World, t: &Tuning) -> Room {
        match self {
            Place::Yard => yard::build(world),
            Place::Course => Room::build(world),
            Place::Brawl => brawl::build(world, t),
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
    /// A critter knocked out of a brawl.
    Out,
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
            Sound::Out => "out",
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
    pub room: Room,
    /// The critter whose turn it is while a step runs, and the first one between steps; and the
    /// rest of them, in order (`Lab::each`).
    pub me: Critter,
    pub(crate) others: Vec<Critter>,
    pub follow: Follow,
    pub effects: Effects,
    pub run: Run,
    owed: f32,
    pub(crate) time: f32,
    /// The last notice for the screen (a checkpoint, a fall) and when.
    pub(crate) notice: Option<(String, f32)>,
    /// How hard the camera shakes now, 0 to 1.
    pub(crate) shake: f32,
    place: Place,
    /// Seconds of slow time left, after something big came down.
    pub(crate) slow: f32,
    /// Seconds the world still stands still, and seconds before it may again.
    stop: f32,
    stop_again: f32,
    /// The round, in the yard.
    pub round: Option<Round>,
    /// The match, in a brawl.
    pub brawl: Option<Brawl>,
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

    /// The spider in `place`; in a brawl, one player and a computer rival.
    pub fn at(tuning: Tuning, place: Place) -> Lab {
        match place {
            Place::Brawl => Lab::brawl(tuning, &[true, false]),
            _ => Lab::alone(tuning, place),
        }
    }

    pub(crate) fn alone(tuning: Tuning, place: Place) -> Lab {
        let mut world = new_world();
        let room = place.build(&mut world, &tuning);
        let me = Critter::new(&mut world, &tuning, 0, Vec3::ZERO, 0.0);
        let follow = Follow::new(&tuning.camera, 0.0);
        let round = (place == Place::Yard).then(|| Round::new(&tuning.round));
        Lab {
            tuning,
            world,
            room,
            me,
            others: Vec::new(),
            follow,
            effects: Effects::default(),
            run: Run::default(),
            owed: 0.0,
            time: 0.0,
            notice: None,
            shake: 0.0,
            place,
            slow: 0.0,
            stop: 0.0,
            stop_again: 0.0,
            round,
            brawl: None,
            sounds: Vec::new(),
        }
    }

    /// The same place from the start, with the same players, keeping the tuning and the assist's
    /// level.
    pub fn reset(&mut self) {
        match self.brawl.as_ref().map(|_| self.hands()) {
            Some(hands) => self.start_brawl(&hands),
            None => self.go(self.place),
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// Goes to `place`, from its start.
    pub fn go(&mut self, place: Place) {
        let assist = self.me.controller.assist;
        *self = Lab::at(self.tuning.clone(), place);
        self.me.controller.assist = assist;
    }

    /// Moves the spider to checkpoint `index` (the last one if there are fewer), for practising
    /// one stretch of the course.
    pub fn start_at(&mut self, index: usize) {
        self.run.checkpoint = index.min(self.room.checkpoints.len() - 1);
        self.respawn();
    }

    /// Puts the spider back on its feet at the last checkpoint, the course as it is.
    fn respawn(&mut self) {
        let at = self.room.checkpoints[self.run.checkpoint];
        // Whatever it had in hand falls.
        self.room
            .things
            .hurl(&mut self.world, self.me.seat, Vec3::ZERO, self.time);
        self.me.stand(&mut self.world, &self.tuning, at, 0.0);
        self.follow = Follow::new(&self.tuning.camera, 0.0);
    }

    pub(crate) fn hear(&mut self, sound: Sound, loud: f32) {
        if self.sounds.len() < MOST_SOUNDS {
            self.sounds.push((sound, loud.clamp(0.0, 1.0)));
        }
    }

    /// Stops the world for a moment, `strength` 0 to 1, unless it has only just stopped.
    pub(crate) fn hold(&mut self, strength: f32) {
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
        self.advance_all(dt, &[input.into()]);
    }

    /// The same with several players, each critter steered by the input in its place.
    pub fn advance_all(&mut self, dt: f32, inputs: &[Input]) {
        self.each(|lab, k| {
            lab.me.sticks = match inputs.get(k) {
                Some(Input::Sticks(s)) => *s,
                _ => Sticks::default(),
            };
        });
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
            self.step_all(inputs);
        }
        self.effects.update(dt);
    }

    /// Does `f` for every critter in turn, each being `me` while it lasts. `f` is given its place.
    pub(crate) fn each(&mut self, mut f: impl FnMut(&mut Lab, usize)) {
        for k in 0..=self.others.len() {
            self.turn(k, |lab| f(lab, k));
        }
    }

    /// Does `f` with critter `k` as `me`, and the rest as `others`.
    pub(crate) fn turn<R>(&mut self, k: usize, f: impl FnOnce(&mut Lab) -> R) -> R {
        if k == 0 {
            return f(self);
        }
        std::mem::swap(&mut self.me, &mut self.others[k - 1]);
        let given = f(self);
        std::mem::swap(&mut self.me, &mut self.others[k - 1]);
        given
    }

    /// Every critter, in order.
    pub fn critters(&self) -> impl Iterator<Item = &Critter> {
        std::iter::once(&self.me).chain(&self.others)
    }

    /// One physics step.
    pub fn step(&mut self, input: impl Into<Input>) {
        self.step_all(&[input.into()]);
    }

    /// One physics step, each critter steered by the input in its place.
    pub fn step_all(&mut self, inputs: &[Input]) {
        self.time += STEP;
        self.run.started |= inputs.iter().any(Input::pushes);
        if self.run.started && self.run.finished.is_none() {
            self.run.clock += STEP;
        }
        let first = inputs.first().copied().unwrap_or(Sticks::default().into());
        self.each(|lab, k| {
            let given = inputs.get(k).copied();
            let input = lab.fighting_input(given.unwrap_or(Sticks::default().into()));
            lab.steer(input);
        });
        self.rollers();
        self.world.step(STEP, self.tuning.solver.sub_steps);

        self.watch(first);
        let brawling = self.brawl.is_some();
        self.each(|lab, _| {
            let hull = lab.me.rig.hull_pose(&lab.world);
            lab.notice_blows(&hull);
            if !brawling {
                lab.notice_course(&hull);
            }
        });
        self.things();
        self.run_round();
        self.run_brawl();
    }

    /// Moves the camera after them.
    fn watch(&mut self, input: Input) {
        if self.shared() {
            let all: Vec<Vec3> = self
                .critters()
                .map(|c| c.rig.hull_pose(&self.world).at)
                .collect();
            self.follow.frame(&self.tuning.brawl, STEP, &all);
            return;
        }
        // Two sticks steer from the spider's own seat, so the camera turns with it. One hand
        // points at the screen, so the camera keeps looking along the course.
        let yaw = match input {
            // It does not go round with a leg spin.
            Input::Sticks(_) => self
                .me
                .fight
                .whirl
                .map_or_else(|| self.heading(), |w| w.from),
            Input::Hand(_) => 0.0,
        };
        let going = self.going();
        let mut t = self.tuning.camera.clone();
        if self.brawl.is_some() {
            // Further back, for the rival to be in the picture.
            t.near = self.tuning.brawl.solo_near;
        }
        self.follow.update(&t, STEP, yaw, going);
    }

    /// Reads one critter's input and drives its legs for the coming step.
    fn steer(&mut self, input: Input) {
        let speed = self.forward_speed();
        let (mut cmd, started) = match input {
            Input::Sticks(s) if self.me.fighter.by_screen => self.read_by_screen(s),
            Input::Sticks(s) => self.me.moves.read(s, STEP, speed, &self.tuning),
            Input::Hand(h) => {
                let yaw = self.heading();
                self.me.moves.answer(h, STEP, yaw, speed, &self.tuning)
            }
        };
        cmd.yaw_rate += self.glance(cmd.velocity.x);
        if let Some(t) = started {
            self.name_trick(t);
            self.begin_move(t);
            match t {
                Trick::Dash => self.hear(Sound::Dash, 0.8),
                Trick::Jump => self.hear(Sound::Jump, 0.7),
                Trick::Slam => self.me.slam = Some(self.time + self.tuning.feel.slam_lands),
                _ => {}
            }
        }
        self.fight(&mut cmd);
        self.reel(&mut cmd);
        self.me.burn = (cmd.thrust / self.tuning.moves.dash_thrust.max(1e-3)).clamp(0.0, 1.0);
        self.me
            .controller
            .step(&self.tuning, &mut self.world, &self.me.rig, &cmd, STEP);
    }

    /// Has the screen and the phone say a trick's name.
    pub(crate) fn name_trick(&mut self, trick: Trick) {
        self.me.last_trick = Some((trick, self.time));
        self.me.messages.push(format!("trick:{}", trick.name()));
    }

    pub(crate) fn show_combo(&mut self, name: String) {
        self.me.combo = Some((name, self.time));
    }

    /// The last combo won and how many seconds ago.
    pub fn combo(&self) -> Option<(&str, f32)> {
        self.me
            .combo
            .as_ref()
            .map(|(n, at)| (n.as_str(), self.time - at))
    }

    /// The turn a rail close ahead gives a spider going forward at `speed`, so that it runs along the
    /// rail and does not grind against it: radians a second.
    fn glance(&mut self, speed: f32) -> f32 {
        let f = &self.tuning.feel;
        let Some((low, high)) = self.room.pen.filter(|_| speed > 0.5) else {
            self.me.round_by = 0.0;
            return 0.0;
        };
        let at = self.me.rig.hull_pose(&self.world).at.truncate();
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
            self.me.round_by = 0.0;
            return 0.0;
        };
        // It goes on the way it began, or two rails would hold it in their corner.
        if self.me.round_by == 0.0 {
            self.me.round_by = way.signum();
        }
        self.me.round_by * into.sqrt() * f.rail_turn.to_radians()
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
            self.me.messages.push("goal".into());
        } else if tick && !self.round.as_ref().is_some_and(Round::over) {
            self.hear(Sound::Tick, 0.6);
        }
    }

    /// Whether the spider came down on the ground this step, by a slam or from the air: where,
    /// how far that reaches and how hard it throws what is loose.
    pub(crate) fn landing(&mut self, hull: &Pose) -> Option<Blast> {
        let f = &self.tuning.feel;
        let up = b3::g(body_get_linear_velocity(&self.world, self.me.rig.hull)).z;
        let ground = self.me.controller.ground();
        let mut blast = None;
        if self.me.slam.is_some_and(|at| self.time >= at) {
            self.me.slam = None;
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
        self.me.falling = self.me.falling.max(-up);
        if -up < self.me.falling * f.stomp_broken {
            if self.me.falling > f.stomp_from {
                blast = Some(Blast {
                    at: Vec3::new(hull.at.x, hull.at.y, ground + 0.3),
                    radius: f.stomp_reach,
                    throw: f.stomp_throw,
                    lift: 0.5,
                    swirl: 0.0,
                    bolts: f.stomp_reach,
                });
            }
            self.me.falling = 0.0;
        }
        if let Some(b) = blast {
            self.effects.ring(b.at - Vec3::Z * 0.3, 1.2);
            self.shake = 1.0;
            self.hear(Sound::Slam, 1.0);
            self.me.messages.push("hit:1.00".into());
        }
        blast
    }

    /// Their blows on what comes apart, and on one another, and what came of them.
    fn things(&mut self) {
        let mut blows: Vec<(usize, Blast)> = Vec::new();
        let (mut strikers, mut runners) = (Vec::new(), Vec::new());
        self.each(|lab, k| {
            let hull = lab.me.rig.hull_pose(&lab.world);
            blows.extend(lab.blows(&hull).into_iter().map(|b| (k, b)));
            let boots: [Vec3; 6] =
                std::array::from_fn(|i| lab.me.rig.boot(&lab.world, &lab.tuning, i));
            let was = lab.me.boots.replace(boots).unwrap_or(boots);
            strikers.extend((0..6).map(|i| Striker {
                at: boots[i],
                velocity: (boots[i] - was[i]) / STEP,
                radius: lab.tuning.leg.foot,
            }));
            let velocity = lab.me.velocity(&lab.world);
            let radius = lab.tuning.body.radius;
            strikers.push(Striker {
                at: hull.at,
                velocity,
                radius,
            });
            runners.push(Runner {
                at: hull.at,
                radius,
                velocity,
            });
        });
        self.clash(&blows);
        let Some(ground) = self.room.ground else {
            return;
        };
        let blasts: Vec<Blast> = blows.into_iter().map(|b| b.1).collect();
        let events = self.room.things.update(
            &mut self.world,
            ground,
            &self.tuning.bolts,
            (self.time, STEP),
            self.room.floor,
            &strikers,
            &blasts,
            &runners,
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
        // In a brawl only a rival counts (`clash`).
        if self.brawl.is_none() && events.iter().any(hit) {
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
                    self.me.messages.push("smash".into());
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
                    self.me.messages.push("smash".into());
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
        let hull = self.me.rig.hull_pose(&self.world);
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
            self.me.messages.push("smash".into());
        }
    }

    /// Footfalls and blows to the hull, for the eye, the ear and the phone.
    fn notice_blows(&mut self, hull: &Pose) {
        let standing = self.me.controller.standing();
        let loads = self.me.controller.loads();
        let weight = self.me.rig.mass * 9.8;
        for i in 0..6 {
            if standing[i] && !self.me.stood[i] {
                let boot = self.me.rig.boot(&self.world, &self.tuning, i);
                let at = boot - Vec3::Z * self.tuning.leg.foot;
                let load = (loads[i] / weight).clamp(0.0, 1.0);
                self.effects.step(at, load);
                self.hear(Sound::Step, 0.3 + 0.7 * load);
            }
        }
        self.me.stood = standing;

        let v = b3::g(body_get_linear_velocity(&self.world, self.me.rig.hull));
        let blow = (v - self.me.hull_velocity).length();
        self.me.hull_velocity = v;
        let felt = self.tuning.feel.blow;
        if blow > felt {
            let strength = ((blow - felt) / felt).clamp(0.1, 1.0);
            self.shake = self.shake.max(strength * 0.6);
            self.me.messages.push(format!("hit:{strength:.2}"));
            if strength > 0.4 {
                let ground = Vec3::new(hull.at.x, hull.at.y, self.me.controller.ground());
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
        let going = b3::g(body_get_linear_velocity(&self.world, self.me.rig.hull));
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
            self.me.messages.push("smash".into());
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
                self.me.messages.push("goal".into());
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
        self.me.heading(&self.world)
    }

    /// The hull's speed along its heading, metres a second.
    pub fn forward_speed(&self) -> f32 {
        self.me.forward_speed(&self.world)
    }

    /// The hull's velocity over the ground, metres a second.
    pub fn going(&self) -> Vec2 {
        self.me.going(&self.world)
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// How hard the thruster burns now, 0 to 1.
    pub fn burn(&self) -> f32 {
        self.me.burn
    }

    /// The last trick started and how many seconds ago.
    pub fn last_trick(&self) -> Option<(Trick, f32)> {
        self.me.last_trick.map(|(t, at)| (t, self.time - at))
    }

    /// The last notice and how many seconds ago.
    pub fn notice(&self) -> Option<(&str, f32)> {
        self.notice
            .as_ref()
            .map(|(n, at)| (n.as_str(), self.time - at))
    }

    pub fn sticks(&self) -> Sticks {
        self.me.sticks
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
        self.take_messages_of(0)
    }

    /// The same for critter `k`.
    pub fn take_messages_of(&mut self, k: usize) -> Vec<String> {
        self.turn(k, |lab| std::mem::take(&mut lab.me.messages))
    }
}
