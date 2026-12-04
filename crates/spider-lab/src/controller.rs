//! What makes the rig walk. Each step:
//!
//! 1. The gait (`gfg_anim::Gait`, the one that keeps legs from crossing) is fed the hull's real
//!    place and heading and the velocity the player asks for, and moves the feet on. A ray cast
//!    down into the world gives it the ground where each foot comes down.
//! 2. The hull's wanted pose is its place a moment ahead along the asked-for velocity, at the
//!    standing height over the planted feet, tilted as a trick asks.
//! 3. Each leg's joints are solved (`ik`) to put its boot on the gait's foot from that wanted
//!    pose, and its servos turn toward them (`Rig::drive`). So the planted legs push the hull
//!    toward where it should be, through the friction of their boots; a leg that meets
//!    something stalls against it or shoves it.
//! 4. The balance assist (`AssistTuning`) adds springs on the hull toward the wanted height,
//!    level and velocity, only while enough feet are down; at level 0 the legs do it all.

use box3d_rust::body::{
    body_apply_force_to_center, body_apply_torque, body_get_angular_velocity,
    body_get_linear_velocity, body_set_linear_velocity,
};
use box3d_rust::world::World;
use gfg_anim::legs::{BodyPose, Gait, GaitSpec, LegSpec};
use glam::{Quat, Vec2, Vec3};

use crate::b3;
use crate::rig::{rest_foot, Rig};
use crate::tuning::Tuning;

const GRAVITY: f32 = 9.8;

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
    /// How much of the assist's steering of the velocity applies (a skid lets go of it).
    pub grip: f32,
    /// A velocity change given to the whole spider this step (a jump or a slam), world frame.
    pub kick: Option<Vec3>,
}

impl Default for Command {
    fn default() -> Command {
        Command {
            velocity: Vec2::ZERO,
            yaw_rate: 0.0,
            rise: 0.0,
            tilt: 0.0,
            strength: 1.0,
            grip: 1.0,
            kick: None,
        }
    }
}

/// The legs' brain (see the module header).
pub struct Controller {
    gait: Gait,
    /// The assist's level now, 0 to 1 (the tuning's at the start; the window can change it).
    pub assist: f32,
    feet_down: [bool; 6],
    /// Where each boot is asked to be, world frame (for drawing a debug view).
    targets: [Vec3; 6],
    ground: f32,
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
            targets: [Vec3::ZERO; 6],
            ground,
        }
    }

    /// Which feet touched something after the last step.
    pub fn feet_down(&self) -> [bool; 6] {
        self.feet_down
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

    /// Steers the legs for the coming physics step of `dt` seconds (see the module header).
    pub fn step(&mut self, t: &Tuning, world: &mut World, rig: &Rig, cmd: &Command, dt: f32) {
        for i in 0..6 {
            self.feet_down[i] = rig.foot_down(world, i);
        }
        let hull = rig.hull_pose(world);
        let yaw = heading(hull.turn);
        let along = Vec2::from_angle(yaw).rotate(cmd.velocity);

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

        // 2. Where the hull should be a moment from now.
        let lead = t.drive.lead_time;
        let want_at = Vec3::new(
            hull.at.x + along.x * lead,
            hull.at.y + along.y * lead,
            self.ground + t.body.height + cmd.rise,
        );
        let want_turn =
            Quat::from_rotation_z(yaw + cmd.yaw_rate * lead) * Quat::from_rotation_y(-cmd.tilt);

        // 3. Every leg toward its foot, from there.
        let inverse = want_turn.inverse();
        for (i, foot) in self.gait.feet().iter().enumerate() {
            let target = foot.at + Vec3::Z * t.leg.foot;
            self.targets[i] = target;
            let local = inverse * (target - want_at);
            let angles = rig.legs[i].shape.solve(local);
            rig.drive(world, i, angles, &t.servo, cmd.strength);
        }

        // A jump or a slam: the whole spider's velocity changes at once.
        if let Some(kick) = cmd.kick {
            let mut bodies = vec![rig.hull];
            bodies.extend(rig.legs.iter().flat_map(|l| l.links));
            for b in bodies {
                let v = b3::g(body_get_linear_velocity(world, b));
                body_set_linear_velocity(world, b, b3::v(v + kick));
            }
        }

        // 4. The assist, while enough feet are down.
        let down = self.feet_down.iter().filter(|d| **d).count();
        if down < t.assist.min_feet || self.assist <= 0.0 {
            return;
        }
        let s = self.assist;
        let a = &t.assist;
        let m = rig.mass;
        let v = b3::g(body_get_linear_velocity(world, rig.hull));
        let w = b3::g(body_get_angular_velocity(world, rig.hull));
        let tau = std::f32::consts::TAU;
        let wh = tau * a.height_hertz;
        let up = wh * wh * (want_at.z - hull.at.z) - 2.0 * a.damping * wh * v.z
            + a.weight_share * GRAVITY;
        let flat = (along - v.truncate()) * a.speed_rate * cmd.grip;
        let force = Vec3::new(flat.x, flat.y, up) * (s * m);
        body_apply_force_to_center(world, rig.hull, b3::v(force), true);

        let inertia = m * 0.6;
        let wt = tau * a.tilt_hertz;
        let tilt_err = (hull.turn * Vec3::Z).cross(want_turn * Vec3::Z);
        let spin = Vec3::new(w.x, w.y, 0.0);
        let level = wt * wt * Vec3::new(tilt_err.x, tilt_err.y, 0.0) - 2.0 * a.damping * wt * spin;
        let yaw_fix = a.turn_rate * (cmd.yaw_rate - w.z);
        let torque = (level + Vec3::Z * yaw_fix) * (s * inertia);
        body_apply_torque(world, rig.hull, b3::v(torque), true);
    }
}
