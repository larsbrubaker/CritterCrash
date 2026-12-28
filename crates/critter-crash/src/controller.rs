//! What makes the rig walk: the legs carry the hull by the forces their own joints make, with no
//! outside hand on it. Each step:
//!
//! 1. The gait (`gfg_anim::Gait`, the one that keeps legs from crossing) is fed the hull's real
//!    place and heading and the velocity the player asks for, and moves the feet on. A ray cast
//!    down into the world gives it the ground where each foot comes down.
//! 2. The force and turning force the whole spider needs now are worked out (`wanted`): enough
//!    up to hold its weight at the standing height, sideways to reach the asked-for velocity,
//!    and a turn to stay level (or tilted as a trick asks) and to yaw as asked.
//! 3. That is shared out among the feet that are standing on something (`share::share_out`):
//!    each foot's push on the ground, which can only press down and cannot ask more grip than
//!    its boot has.
//! 4. Each standing leg's three joints are given the torques that make its foot push so
//!    (`Rig::push`), within its motors' strength. So a foot on a plank loads the plank, a leg
//!    against a wall is pushed back, and a spider with no feet down has nothing to steer with.
//! 5. A leg in the air is a servo: its joints are solved (`ik`) for where the gait wants the
//!    boot, led along a path no faster than `foot_speed`, and its motors turn with that path
//!    (`Rig::drive`). A trick may take the two front legs as
//!    arms (`Arms`): held up when rearing, struck down in a slam.
//!
//! The balance assist (`AssistTuning`) is an outside hand: at level s (0 to 1) it pushes the
//! hull directly with the share s of what step 2 asks, and the legs are asked for the rest. At
//! 0 the legs do it all; the window can change it to compare.

use box3d_rust::body::{
    body_apply_force_to_center, body_apply_torque, body_get_angular_velocity,
    body_get_linear_velocity, body_get_mass, body_get_world_center,
};
use box3d_rust::world::World;
use gfg_anim::legs::{BodyPose, Gait, GaitSpec, LegSpec};
use glam::{Quat, Vec2, Vec3};

use crate::b3;
use crate::ik::{wrap, Angles};
use crate::rig::{rest_foot, Rig};
use crate::share::{share_out, Foot, Wrench};
use crate::tuning::Tuning;

const GRAVITY: f32 = 9.8;
/// The two front legs: front-left and front-right.
pub const FRONT: [usize; 2] = [0, 5];

/// What a trick does with the two front legs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arms {
    /// Held up and forward, off the ground.
    Raised,
    /// Driven down and forward, to hit what is ahead.
    Strike,
    /// Held out long, to sweep round with the hull.
    Swing,
}

/// What the moves ask of the legs this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    /// Wanted velocity in the hull's frame: forward, left. Metres a second.
    pub velocity: Vec2,
    /// Wanted turn, radians a second counter-clockwise.
    pub yaw_rate: f32,
    /// Added to the standing height, metres.
    pub rise: f32,
    /// Nose-up tilt, radians.
    pub tilt: f32,
    /// The motors' strength, times their usual torque.
    pub strength: f32,
    /// How hard the legs may push sideways to reach the velocity, times the usual.
    pub push: f32,
    /// A leap: the speed upward the legs push the spider to while they still touch the ground.
    pub leap: Option<f32>,
    /// The front legs taken as arms.
    pub arms: Option<Arms>,
    /// Every leg held stiff where it stands (a skid on locked legs).
    pub brace: bool,
    /// Every leg taken off the ground, its boot this far over where it stands, metres (0: not).
    pub tuck: f32,
    /// The turn is given by an outside hand in full, feet down or not: a spin in the air.
    pub whirl: bool,
    /// The thruster's burn: a push on the hull itself, forward, as the acceleration it gives
    /// the whole spider (metres a second each second). The one force that is not the legs'
    /// (or the assist's): it is the jet on the hull's back, and the screen shows it burning.
    pub thrust: f32,
}

impl Default for Command {
    fn default() -> Command {
        Command {
            velocity: Vec2::ZERO,
            yaw_rate: 0.0,
            rise: 0.0,
            tilt: 0.0,
            strength: 1.0,
            push: 1.0,
            leap: None,
            arms: None,
            brace: false,
            tuck: 0.0,
            whirl: false,
            thrust: 0.0,
        }
    }
}

/// The legs' brain (see the module header).
pub struct Controller {
    gait: Gait,
    /// The outside help's level now, 0 to 1 (the tuning's at the start; the window can change
    /// it).
    pub assist: f32,
    feet_down: [bool; 6],
    /// Which legs carried weight on the last step.
    standing: [bool; 6],
    /// Where each boot is asked to be, world frame (for drawing a debug view).
    targets: [Vec3; 6],
    /// Each leg in the air: where on its path the boot is asked to be (the hull's frame), and the
    /// joint angles for it, on the last step.
    paths: [Option<Vec3>; 6],
    aimed: [Option<Angles>; 6],
    ground: f32,
    /// Each foot's lift on the last step, to tell a foot coming down from one going up.
    lifts: [f32; 6],
    /// How far the centre of mass sits below the hull's centre, standing.
    sag: f32,
    /// The heading it should have now: it turns as it is asked to, and stays when it is not.
    heading: f32,
    /// The pose it is in the middle of taking: `Command::rise` and `Command::tilt`, eased.
    rise: f32,
    tilt: f32,
    /// Where it came to rest, while it is asked to stand.
    anchor: Option<Vec2>,
    /// The push that makes up for the legs' drag, learned from the speed's shortfall.
    learned: Vec2,
    /// How long each leg has kept carrying after the gait lifted it, seconds (`step`, 3).
    held: [f32; 6],
    /// The force asked of the feet on the last step and what they could give (for tuning).
    asked: Vec3,
    given: Vec3,
    /// The upward push each foot made on the last step, newtons (for the dust and the sound).
    loads: [f32; 6],
}

/// A joint that is asked to hold still.
const STILL: Angles = Angles {
    coxa: 0.0,
    femur: 0.0,
    knee: 0.0,
};

/// How fast the asked-for angles are turning, radians a second, `most` at the most: still, when
/// nothing was asked on the step before.
fn turning(last: Option<Angles>, now: Angles, dt: f32, most: f32) -> Angles {
    let Some(last) = last else { return STILL };
    let rate = |a: f32, b: f32| (wrap(b - a) / dt).clamp(-most, most);
    Angles {
        coxa: rate(last.coxa, now.coxa),
        femur: rate(last.femur, now.femur),
        knee: rate(last.knee, now.knee),
    }
}

fn heading(turn: Quat) -> f32 {
    let f = turn * Vec3::X;
    f.y.atan2(f.x)
}

/// The legs as the gait sees them: from the femur joint, on the ground under the hull.
pub fn leg_specs(t: &Tuning, rig: &Rig) -> Vec<LegSpec> {
    rig.legs
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let s = l.shape;
            let out = Vec3::new(s.out.cos(), s.out.sin(), 0.0);
            LegSpec {
                hip: s.mount + out * s.coxa + Vec3::Z * t.body.height,
                rest: rest_foot(t, i).truncate(),
                upper: s.femur,
                lower: s.tibia,
                group: l.group,
            }
        })
        .collect()
}

pub fn gait_spec(t: &Tuning) -> GaitSpec {
    let g = &t.gait;
    GaitSpec {
        step_time: g.step_time,
        step_height: g.step_height,
        trigger: g.trigger,
        settle: g.settle,
        lead: g.lead,
        clearance: g.clearance,
        min_step_time: g.min_step_time,
    }
}

impl Controller {
    pub fn new(t: &Tuning, world: &World, rig: &Rig) -> Controller {
        let hull = rig.hull_pose(world);
        let ground = hull.at.z - t.body.height;
        let pose = BodyPose {
            position: Vec3::new(hull.at.x, hull.at.y, ground),
            yaw: heading(hull.turn),
            velocity: Vec2::ZERO,
            yaw_rate: 0.0,
        };
        Controller {
            gait: Gait::new(leg_specs(t, rig), gait_spec(t), &pose),
            assist: t.assist.level,
            feet_down: [false; 6],
            standing: [false; 6],
            targets: [Vec3::ZERO; 6],
            paths: [None; 6],
            aimed: [None; 6],
            ground,
            lifts: [0.0; 6],
            sag: hull.at.z - Self::centre(world, rig).0.z,
            heading: heading(hull.turn),
            rise: 0.0,
            tilt: 0.0,
            anchor: None,
            learned: Vec2::ZERO,
            held: [0.0; 6],
            asked: Vec3::ZERO,
            given: Vec3::ZERO,
            loads: [0.0; 6],
        }
    }

    /// Which feet touched something after the last step.
    pub fn feet_down(&self) -> [bool; 6] {
        self.feet_down
    }

    /// Which legs carried weight on the last step.
    pub fn standing(&self) -> [bool; 6] {
        self.standing
    }

    /// Each foot's upward push on the last step, newtons.
    pub fn loads(&self) -> [f32; 6] {
        self.loads
    }

    /// The force asked of the feet on the last step, and the sum of what they gave, newtons.
    pub fn forces(&self) -> (Vec3, Vec3) {
        (self.asked, self.given)
    }

    pub fn targets(&self) -> [Vec3; 6] {
        self.targets
    }

    /// The ground height the hull stands over.
    pub fn ground(&self) -> f32 {
        self.ground
    }

    pub fn gait(&self) -> &Gait {
        &self.gait
    }

    /// The whole spider's centre of mass and its velocity.
    fn centre(world: &World, rig: &Rig) -> (Vec3, Vec3) {
        let (mut at, mut going, mut mass) = (Vec3::ZERO, Vec3::ZERO, 0.0);
        let bodies = std::iter::once(rig.hull).chain(rig.legs.iter().flat_map(|l| l.links));
        for b in bodies {
            let m = body_get_mass(world, b);
            at += b3::g(body_get_world_center(world, b)) * m;
            going += b3::g(body_get_linear_velocity(world, b)) * m;
            mass += m;
        }
        (at / mass.max(1e-6), going / mass.max(1e-6))
    }

    /// Steers the legs for the coming physics step of `dt` seconds (see the module header).
    pub fn step(&mut self, t: &Tuning, world: &mut World, rig: &Rig, cmd: &Command, dt: f32) {
        // A pose is eased into: legs this stiff would throw the hull if its height or its tilt
        // were asked for all at once.
        let ease =
            |from: f32, to: f32, speed: f32| from + (to - from).clamp(-speed * dt, speed * dt);
        self.rise = ease(self.rise, cmd.rise, t.balance.rise_speed);
        self.tilt = ease(self.tilt, cmd.tilt, t.balance.lean_speed.to_radians());
        let cmd = &Command {
            rise: self.rise,
            tilt: self.tilt,
            ..*cmd
        };
        for i in 0..6 {
            self.feet_down[i] = rig.foot_down(world, i);
        }
        let hull = rig.hull_pose(world);
        let yaw = heading(hull.turn);
        let along = Vec2::from_angle(yaw).rotate(cmd.velocity);

        // A standing foot that is not where the gait planted it (something stopped it short,
        // or it slipped): the gait is told, so it steps on from where the foot really is.
        for (i, foot) in self.gait.feet().iter().enumerate() {
            if foot.lift > 0.0 || !self.standing[i] || !self.feet_down[i] {
                continue;
            }
            let boot = rig.boot(world, t, i);
            if (boot - foot.at).truncate().length() > t.balance.foot_slip {
                let under = b3::down(world, boot + Vec3::Z * 1.5, 6.0).map_or(foot.at.z, |h| h.z);
                self.gait.stand_at(i, Vec3::new(boot.x, boot.y, under));
            }
        }

        // 1. The gait, over the ground its planted feet stand on.
        let planted: Vec<f32> = self
            .gait
            .feet()
            .iter()
            .filter(|f| f.lift == 0.0)
            .map(|f| f.at.z)
            .collect();
        if !planted.is_empty() {
            self.ground = planted.iter().sum::<f32>() / planted.len() as f32;
        }
        let pose = BodyPose {
            position: Vec3::new(hull.at.x, hull.at.y, self.ground),
            yaw,
            velocity: along,
            yaw_rate: cmd.yaw_rate,
        };
        let probe_from = hull.at.z + 1.5;
        let fallback = self.ground;
        {
            let w: &World = world;
            let ground = |p: Vec2| {
                b3::down(w, Vec3::new(p.x, p.y, probe_from), 6.0).map_or(fallback, |h| h.z)
            };
            self.gait.update_on(dt, &pose, &ground);
        }
        let feet = self.gait.feet();

        // 2. What the whole spider needs.
        let b = &t.balance;
        let m = rig.mass;
        // The height and the velocity steered are the whole spider's (its centre of mass), not
        // the hull's: the hull bobs against its legs as they swing, and that is not a fall.
        let (centre, v) = Self::centre(world, rig);
        let w = b3::g(body_get_angular_velocity(world, rig.hull));
        let tau = std::f32::consts::TAU;
        let centre_z = self.ground + t.body.height - self.sag + cmd.rise;
        let want_turn = Quat::from_rotation_z(yaw) * Quat::from_rotation_y(-cmd.tilt);
        let wh = tau * b.height_hertz;
        let up = match cmd.leap {
            Some(speed) => GRAVITY + b.leap_rate * (speed - v.z),
            None => GRAVITY + wh * wh * (centre_z - centre.z) - 2.0 * b.damping * wh * v.z,
        };
        // What the legs' own drag holds back is learned and added: the error, summed.
        let short = along - v.truncate();
        self.learned = if along.length() < 0.05 {
            Vec2::ZERO
        } else {
            (self.learned + short * (b.learn_rate * dt)).clamp_length_max(b.accel)
        };
        // Asked to stand, it holds the place where it came to rest.
        let resting = along.length() < 0.05 && cmd.yaw_rate.abs() < 0.05 && cmd.leap.is_none();
        if !resting {
            self.anchor = None;
        } else if self.anchor.is_none() && v.truncate().length() < b.rest_speed {
            self.anchor = Some(centre.truncate());
        }
        let hold = self
            .anchor
            .map_or(Vec2::ZERO, |a| (a - centre.truncate()) * b.hold_rate);
        let most = b.accel * cmd.push;
        let flat = (short * b.speed_rate + self.learned + hold).clamp_length_max(most);
        let force = Vec3::new(flat.x, flat.y, up.clamp(0.0, b.most_lift * GRAVITY)) * m;
        let wt = tau * b.tilt_hertz;
        let tilt_err = (hull.turn * Vec3::Z).cross(want_turn * Vec3::Z);
        let level = (wt * wt * Vec3::new(tilt_err.x, tilt_err.y, 0.0)
            - 2.0 * b.damping * wt * Vec3::new(w.x, w.y, 0.0))
            * b.inertia[0];
        // The heading it should have goes round at the rate asked for, and the hull is pulled after
        // it: the legs' drag would eat most of a slow turn otherwise, and give it back in lurches.
        // It is never far ahead, so a turn that is let go ends there.
        let ahead = crate::ik::wrap(self.heading + cmd.yaw_rate * dt - yaw);
        let ahead = ahead.clamp(-b.most_ahead, b.most_ahead);
        self.heading = yaw + ahead;
        let turn = (b.turn_rate * (cmd.yaw_rate - w.z) + ahead * b.heading_rate) * b.inertia[1];
        let wrench = Wrench {
            force,
            moment: level + Vec3::Z * turn,
        };
        // The outside help: its share of what is needed is pushed on the hull directly, and the
        // legs are asked for the rest. Only while enough feet are down: it is no jetpack.
        let down = self.feet_down.iter().filter(|d| **d).count();
        let helped = down >= t.assist.min_feet && self.assist > 0.0;
        let help = if helped { self.assist.min(1.0) } else { 0.0 };
        // It holds the turn more firmly than the rest. Three legs swinging round together kick the
        // hull back the other way, just as the feet they leave carry too little to grip.
        let help_turn = if cmd.whirl {
            1.0
        } else if helped {
            t.assist.turn.max(help)
        } else {
            0.0
        };
        let hand = Wrench {
            force: wrench.force * help,
            moment: (wrench.moment.truncate() * help).extend(wrench.moment.z * help_turn),
        };
        let legs_share = Wrench {
            force: wrench.force - hand.force,
            moment: wrench.moment - hand.moment,
        };

        // 3. Who stands, and each one's share.
        let boots: Vec<Vec3> = (0..6).map(|i| rig.boot(world, t, i)).collect();
        let arm = |i: usize| cmd.arms.is_some() && FRONT.contains(&i);
        // A leg the gait has just lifted keeps carrying until enough of the legs coming down
        // have landed (or a moment has passed), so the spider is never dropped between steps.
        let ready = (0..6)
            .filter(|&i| {
                self.feet_down[i]
                    && !arm(i)
                    && (feet[i].lift == 0.0 || feet[i].lift < self.lifts[i])
            })
            .count();
        let was = self.standing;
        let mut carriers = Vec::new();
        let mut late = [false; 6];
        self.standing = [false; 6];
        self.loads = [0.0; 6];
        for i in 0..6 {
            if !self.feet_down[i] || arm(i) || cmd.brace || cmd.tuck > 0.0 {
                self.held[i] = 0.0;
                continue;
            }
            // Planted, or coming down and already touching: it carries from the touch.
            let coming_down = feet[i].lift < self.lifts[i];
            if feet[i].lift == 0.0 || coming_down {
                self.held[i] = 0.0;
            } else if was[i] && ready < b.least_feet && self.held[i] < b.hold_time {
                self.held[i] += dt;
                late[i] = true;
            } else {
                // Lifting: it does not come back to carry until the gait plants it again.
                self.held[i] = f32::INFINITY;
                continue;
            }
            self.standing[i] = true;
            carriers.push(i);
        }
        let stood: Vec<Foot> = carriers
            .iter()
            .map(|&i| Foot {
                at: boots[i] - Vec3::Z * t.leg.foot - centre,
                grip: t.leg.foot_friction * b.grip_share,
                most: b.most_load * cmd.strength,
            })
            .collect();
        let pushes = share_out(&stood, &legs_share);
        self.asked = wrench.force;
        self.given = pushes.iter().copied().sum();

        // 4 and 5. Every leg: pushing, or turning toward its place.
        let inverse = hull.turn.inverse();
        for i in 0..6 {
            let mut target = feet[i].at + Vec3::Z * t.leg.foot;
            if arm(i) {
                let side = if i == FRONT[0] { 1.0 } else { -1.0 };
                let local = match cmd.arms {
                    Some(Arms::Raised) => {
                        Vec3::new(b.arm_raise[0], side * b.arm_raise[1], b.arm_raise[2])
                    }
                    Some(Arms::Swing) => {
                        Vec3::new(b.arm_swing[0], side * b.arm_swing[1], b.arm_swing[2])
                    }
                    _ => Vec3::new(b.arm_strike[0], side * b.arm_strike[1], b.arm_strike[2]),
                };
                target = hull.apply(local);
            } else if cmd.tuck > 0.0 {
                target = hull.apply(rest_foot(t, i) + Vec3::Z * cmd.tuck);
            } else if cmd.brace {
                target = hull.apply(rest_foot(t, i) + Vec3::Z * cmd.rise.min(0.0).abs());
            } else if late[i] {
                target = boots[i];
            } else if feet[i].lift > 0.0 && self.feet_down[i] && !self.standing[i] {
                // Lifting but not yet clear: straight up first, so the boot does not scrub
                // forward along the ground and brake the spider.
                let from = self.paths[i].map_or(boots[i], |p| hull.apply(p));
                target = from.truncate().extend(boots[i].z + t.gait.step_height);
            } else if feet[i].lift == 0.0 && !self.feet_down[i] {
                // Planted by the gait but not yet on anything: reach down for it.
                target.z -= b.reach_down;
            }
            let carries = carriers.contains(&i);
            let mut place = inverse * (target - hull.at);
            if carries {
                self.paths[i] = None;
            } else {
                // Off the ground the boot is led along a path of its own, from where it is and no
                // faster than `foot_speed`: what is wanted of a leg can jump, and stiff motors
                // sent after a jump would wrench the hull and the leg's own joints.
                let from = self.paths[i].unwrap_or_else(|| inverse * (boots[i] - hull.at));
                place = from + (place - from).clamp_length_max(b.foot_speed * dt);
                self.paths[i] = Some(place);
            }
            self.targets[i] = hull.apply(place);
            let angles = rig.legs[i].shape.solve(place);
            // A leg in the air turns with its path. A standing leg does not: its place turns as
            // the hull moves over it, and holding against that is what steadies the hull.
            let rate = turning(self.aimed[i], angles, dt, t.servo.max_speed);
            self.aimed[i] = (!carries).then_some(angles);
            match carriers.iter().position(|&c| c == i) {
                Some(k) => {
                    self.loads[i] = pushes[k].z;
                    let contact = boots[i] - Vec3::Z * t.leg.foot;
                    rig.push(world, i, contact, pushes[k], &t.servo, cmd.strength);
                    // Its motors also hold its joints, weakly, toward where the gait has the
                    // foot: a spring and a damper that keep the standing legs in order.
                    rig.drive(world, i, angles, STILL, &t.servo, b.stance_servo);
                }
                None => {
                    // A foot coming down, or reaching for ground, lands softly: a stiff leg
                    // would vault the hull over it.
                    let landing = !arm(i)
                        && !cmd.brace
                        && cmd.tuck == 0.0
                        && (feet[i].lift < self.lifts[i] || feet[i].lift == 0.0);
                    // Nor does a trick make a landing any harder.
                    let strength = if landing {
                        b.landing_servo
                    } else {
                        cmd.strength
                    };
                    rig.drive(world, i, angles, rate, &t.servo, strength);
                }
            }
            self.lifts[i] = feet[i].lift;
        }

        if helped || cmd.whirl {
            body_apply_force_to_center(world, rig.hull, b3::v(hand.force), true);
            body_apply_torque(world, rig.hull, b3::v(hand.moment), true);
        }
        if cmd.thrust != 0.0 {
            let burn = Vec2::from_angle(yaw).extend(0.0) * (cmd.thrust * m);
            body_apply_force_to_center(world, rig.hull, b3::v(burn), true);
        }
    }
}
