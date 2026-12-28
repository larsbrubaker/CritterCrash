//! The spider's fighting moves, as `Lab` carries them out. `moves` says when one was asked for.
//!
//! - **Leg spin**: once round, all the way and no further, so it ends facing the way it began. While it
//!   goes round, everything in reach of the two long legs is batted along.
//! - **Launch**: a stamp that pops everything loose close by up and a
//!   little inward, so it hangs over the spider to be hit in the air.
//! - **Shock wave**: throws everything round the spider outward and up, further the longer it was
//!   charged. Held while coming down from a jump, it goes off as the spider lands.
//! - **Grab and throw**: something loose ahead goes onto the spider's back, and is thrown at the
//!   nearest thing worth hitting the way the spider faces. A leg spin swings it round first, and a
//!   throw straight after that goes harder.
//! - **Combos** (`combo`) are these and the older moves in a row.

use glam::{Vec2, Vec3};

use crate::b3;
use crate::bolts::Blast;
use crate::controller::Command;
use crate::grip::lob;
use crate::ik::wrap;
use crate::lab::{Lab, Sound, STEP};
use crate::moves::{Flicked, Trick};
use crate::rig::Pose;
use crate::room::{colors, Kind};

use std::f32::consts::TAU;

/// A leg spin under way.
#[derive(Clone, Copy, Debug)]
pub struct Whirl {
    began: f32,
    /// The heading on the last step, and how far it has come round since it began, radians.
    heading: f32,
    turned: f32,
    round: f32,
    /// The heading it began with, which the camera keeps.
    pub from: f32,
}

/// What the moves need to remember.
#[derive(Clone, Debug, Default)]
pub struct Fight {
    pub whirl: Option<Whirl>,
    whirled: Option<f32>,
    /// A throw asked for in the middle of a spin.
    throw_next: bool,
    /// How many thirds of a charge have been told.
    charged: u32,
    /// Moves done, to teach the ones that have not been.
    pub grabs: u32,
    pub throws: u32,
}

impl Lab {
    /// A trick has started: what of it is done here.
    pub(crate) fn begin_move(&mut self, trick: Trick) {
        let now = self.time();
        match trick {
            Trick::Spin => {
                let heading = self.heading();
                self.me.fight.whirl = Some(Whirl {
                    began: now,
                    heading,
                    turned: 0.0,
                    round: self.me.moves.round(),
                    from: heading,
                });
                self.hear(Sound::Spin, 0.9);
            }
            Trick::Launch => self.launch(),
            Trick::Shock => {
                let power = self.me.moves.power();
                self.shock(power);
            }
            _ => {}
        }
        self.me.combos.did(trick, now, self.tuning.fight.combo_gap);
    }

    /// Turns the spider through its leg spin, and sees to what it holds. Before the legs are steered.
    pub(crate) fn fight(&mut self, cmd: &mut Command) {
        self.turn_round(cmd);
        self.grip_things();
        self.tell_charge();
    }

    fn turn_round(&mut self, cmd: &mut Command) {
        let Some(mut w) = self.me.fight.whirl else {
            return;
        };
        let f = &self.tuning.fight;
        let heading = self.heading();
        w.turned += wrap(heading - w.heading);
        w.heading = heading;
        // Up to speed and down again over a fifth of the time each, and steady between.
        let t = (self.time() - w.began) / self.tuning.moves.spin_time;
        let ramp = 0.2;
        let (gone, rate) = if t >= 1.0 {
            (1.0, 0.0)
        } else if t < ramp {
            (t * t / (2.0 * ramp), t / ramp)
        } else if t < 1.0 - ramp {
            (t - ramp / 2.0, 1.0)
        } else {
            let left = 1.0 - t;
            (1.0 - ramp - left * left / (2.0 * ramp), left / ramp)
        };
        let gone = if t < 1.0 { gone / (1.0 - ramp) } else { 1.0 };
        let pace = TAU / (self.tuning.moves.spin_time * (1.0 - ramp));
        let off = w.round * TAU * gone - w.turned;
        cmd.yaw_rate = w.round * pace * rate + off * f.spin_pull;
        cmd.whirl = true;
        // It is held there till it stands: landing would knock it off its heading.
        let feet = self.me.controller.standing().iter().filter(|s| **s).count();
        let done = t >= 1.0 && ((off.abs() < 0.04 && feet >= 3) || t > 1.7);
        self.me.fight.whirl = (!done).then_some(w);
        if done {
            self.me.fight.whirled = Some(self.time());
        }
    }

    /// The middle of the spider's back, and the way it faces.
    fn back(&self) -> (Vec3, Vec2) {
        let hull = self.me.rig.hull_pose(&self.world);
        (hull.at, Vec2::from_angle(self.heading()))
    }

    fn grip_things(&mut self) {
        let now = self.time();
        let (at, ahead) = self.back();
        let g = self.tuning.grip.clone();
        let holding = self.room.things.in_hand(&self.world, self.me.seat);
        match (self.me.moves.flicked(), holding) {
            (Some(Flicked::Back), None) => {
                let things = &self.room.things;
                if let Some(which) = things.in_reach(&self.world, &g, at, ahead) {
                    self.room.things.grab(&mut self.world, self.me.seat, which);
                    self.me.fight.grabs += 1;
                    self.do_move(Trick::Grab, g.time);
                    self.hear(Sound::Grab, 0.8);
                }
            }
            (Some(Flicked::Forward), Some(_)) => self.me.fight.throw_next = true,
            _ => {}
        }
        let Some((size, high)) = self.room.things.in_hand(&self.world, self.me.seat) else {
            self.me.fight.throw_next = false;
            return;
        };
        if self.me.fight.throw_next && self.me.fight.whirl.is_none() {
            self.me.fight.throw_next = false;
            let from = at + Vec3::Z * (self.tuning.body.thickness / 2.0 + high);
            let swung = self
                .me
                .fight
                .whirled
                .is_some_and(|t| now - t < self.tuning.fight.combo_gap);
            let speed = g.throw * if swung { g.swung } else { 1.0 };
            let (rival, ahead) = self.throw_at(from, ahead);
            let mark = rival.or_else(|| self.room.things.mark(&self.world, &g, from, ahead));
            let velocity = match mark {
                Some(mark) => lob(from, mark, speed),
                None => (ahead * speed).extend(0.2 * speed),
            };
            self.room
                .things
                .hurl(&mut self.world, self.me.seat, velocity, now);
            self.me.fight.throws += 1;
            self.do_move(Trick::Throw, g.time);
            self.hear(Sound::Throw, 0.9);
            return;
        }
        // On its back; or, going round, out at the end of its legs.
        let whirling = self.me.fight.whirl.is_some();
        let to = if whirling {
            let out = self.tuning.body.radius + 0.9 + size.max_element() / 2.0;
            at + (ahead * out).extend(high * 0.5)
        } else {
            at + (ahead * g.back).extend(self.tuning.body.thickness / 2.0 + 0.35 + high)
        };
        let spin = b3::g(box3d_rust::body::body_get_angular_velocity(
            &self.world,
            self.me.rig.hull,
        ));
        self.room
            .things
            .carry(&mut self.world, &g, self.me.seat, to, spin.z, STEP);
    }

    /// Begins a move that is not `moves`' to begin.
    fn do_move(&mut self, trick: Trick, length: f32) {
        self.me.moves.start(trick, length);
        self.name_trick(trick);
        self.begin_move(trick);
    }

    /// The charge, told in thirds as it grows.
    fn tell_charge(&mut self) {
        let charge = self.me.moves.charge(&self.tuning);
        let thirds = charge.map_or(0, |c| (c * 3.0) as u32);
        if thirds > self.me.fight.charged {
            self.hear(Sound::Charge, thirds as f32 / 3.0);
            self.shake = self.shake.max(0.1 * thirds as f32);
        }
        self.me.fight.charged = thirds;
    }

    /// How far a shock wave of `power` (0 to 1) reaches, metres.
    pub fn shock_reach(&self, power: f32) -> f32 {
        let [least, most] = self.tuning.fight.shock_reach;
        least + (most - least) * power
    }

    /// Lets a shock wave of `power` (0 to 1) go.
    fn shock(&mut self, power: f32) {
        let f = &self.tuning.fight;
        let [least, most] = f.shock_throw;
        let reach = self.shock_reach(power);
        let hull = self.me.rig.hull_pose(&self.world);
        let at = hull.at.truncate().extend(self.me.controller.ground() + 0.3);
        self.me.blasts.push(Blast {
            at,
            radius: reach,
            throw: least + (most - least) * power,
            lift: f.shock_lift,
            swirl: 0.0,
            bolts: reach * f.shock_bolts,
        });
        self.effects.wave(at, reach, colors::GOAL);
        self.effects.ring(at, 0.5 + 0.8 * power);
        self.shake = self.shake.max(0.5 + 0.5 * power);
        self.hear(Sound::Shock, 0.5 + 0.5 * power);
        self.me
            .messages
            .push(format!("hit:{:.2}", 0.4 + 0.6 * power));
    }

    /// Pops what is loose round the spider up into the air.
    fn launch(&mut self) {
        let f = &self.tuning.fight;
        let hull = self.me.rig.hull_pose(&self.world);
        let at = hull.at.truncate().extend(self.me.controller.ground() + 0.3);
        self.me.blasts.push(Blast {
            at,
            radius: f.launch_reach,
            // Backwards: in, not out.
            throw: -f.launch_in,
            lift: -f.launch_up / f.launch_in,
            swirl: 0.0,
            bolts: f.launch_reach * f.shock_bolts,
        });
        self.effects.ring(at, 0.8);
        self.shake = self.shake.max(0.5);
        self.hear(Sound::Launch, 0.9);
        self.me.messages.push("hit:0.50".into());
    }

    /// Every blow over an area this step: a landing, a spin's sweep, a shock wave.
    pub(crate) fn blows(&mut self, hull: &Pose) -> Vec<Blast> {
        let landed = self.landing(hull);
        // Charged as it comes down: it goes off here.
        if landed.is_some() && self.me.moves.go_off(&self.tuning) {
            self.name_trick(Trick::Shock);
            self.begin_move(Trick::Shock);
        }
        let mut all = std::mem::take(&mut self.me.blasts);
        all.extend(landed);
        if let Some(w) = self.me.fight.whirl {
            let f = &self.tuning.fight;
            let held = self.room.things.in_hand(&self.world, self.me.seat);
            let longer = held.map_or(0.0, |(size, _)| 0.5 + 0.5 * size.max_element());
            if self.time() - w.began > self.tuning.moves.spin_push {
                all.push(Blast {
                    at: hull.at,
                    radius: f.spin_reach + longer,
                    throw: f.spin_throw * if held.is_some() { 1.3 } else { 1.0 },
                    lift: 0.45,
                    swirl: w.round,
                    bolts: f.spin_reach + longer,
                });
            }
        }
        self.blow_course(&all);
        all
    }

    /// The course's crates and rollers, which are no `Thing`s, take a blow too.
    fn blow_course(&mut self, blasts: &[Blast]) {
        if blasts.is_empty() {
            return;
        }
        let now = self.time();
        let light = self.tuning.bolts.light;
        for b in blasts {
            let hit = |at: Vec3| (at - b.at).length() < b.radius;
            let crates = self.room.props.iter_mut();
            for p in crates.filter(|p| p.kind == Kind::Breakable && !p.gone) {
                let at = Pose::of(&self.world, p.body).at;
                if p.knocked.is_some() || !hit(at) {
                    continue;
                }
                p.knocked = Some(now);
                self.run.smashed += 1;
                let way = at - b.at;
                let way = way + Vec3::Z.cross(way) * b.swirl;
                crate::bolts::throw(&mut self.world, p.body, way, b.throw, light, b.lift);
            }
            let rollers = self.room.enemies.iter_mut().filter(|e| e.alive);
            for e in rollers {
                e.struck |= hit(Pose::of(&self.world, e.body).at);
            }
        }
    }

    /// Something of the spider's has hit: a combo may be won by it.
    pub(crate) fn combo_hit(&mut self) {
        let (now, gap) = (self.time(), self.tuning.fight.combo_gap);
        let Some(won) = self.me.combos.hit(now, gap, &self.tuning.combos) else {
            return;
        };
        let (name, points) = (won.name.clone(), won.points);
        self.me.combos_won += 1;
        let at = self.me.rig.hull_pose(&self.world).at + Vec3::Z * 1.5;
        self.count(points, at);
        self.show_combo(name);
        self.hear(Sound::Combo, 1.0);
        self.me.messages.push("smash".into());
    }

    /// What could be done right now that has not been done yet, for the screen to say.
    pub fn hint(&self) -> Option<&'static str> {
        if self
            .room
            .things
            .in_hand(&self.world, self.me.seat)
            .is_some()
        {
            return (self.me.fight.throws < 2).then_some("flick both up to throw");
        }
        let (at, ahead) = self.back();
        let g = &self.tuning.grip;
        let near = self.room.things.in_reach(&self.world, g, at, ahead);
        (self.me.fight.grabs < 2 && near.is_some()).then_some("flick both back to grab")
    }
}
