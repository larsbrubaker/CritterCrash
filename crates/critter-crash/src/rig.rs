//! The spider's body in the physics world: a hexagonal hull and six legs, one from each corner,
//! each a coxa, a femur and a tibia with its boot, joined by revolute joints whose motors are
//! the leg's servos (`Rig::drive`). Legs are in two step groups, the tripods: front-left,
//! back-left and right-middle, then the other three.
//!
//! The legs are built standing, on the angles `ik` gives for the rest stance, so the spider
//! starts on its feet. A joint's angle reads 0 with its leg straight out level, as in `ik`.

use box3d_rust::body::{
    body_apply_torque, body_get_contact_data, body_get_transform, body_set_linear_velocity,
    destroy_body,
};
use box3d_rust::joint::create_revolute_joint;
use box3d_rust::joint::{
    revolute_joint_get_angle, revolute_joint_set_max_motor_torque, revolute_joint_set_motor_speed,
};
use box3d_rust::types::default_revolute_joint_def;
use box3d_rust::world::World;
use box3d_rust::{BodyId, JointId};
use glam::{Quat, Vec3};

use crate::b3::{self, Stuff};
use crate::ik::{wrap, Angles, LegShape};
use crate::tuning::{ServoTuning, Tuning};

/// The legs' directions from the hull's centre, degrees: front-left round to front-right.
pub const OUT_DEGREES: [f32; 6] = [30.0, 90.0, 150.0, -150.0, -90.0, -30.0];
/// The step group of each leg (the two tripods).
pub const GROUPS: [usize; 6] = [0, 1, 0, 1, 0, 1];

/// One leg's bodies and joints.
#[derive(Clone, Copy, Debug)]
pub struct Leg {
    /// Coxa, femur, tibia.
    pub links: [BodyId; 3],
    /// Coxa (to the hull), femur (to the coxa), knee (tibia to femur).
    pub joints: [JointId; 3],
    pub shape: LegShape,
    pub group: usize,
}

/// The spider in the world.
#[derive(Clone, Debug)]
pub struct Rig {
    pub hull: BodyId,
    pub legs: Vec<Leg>,
    /// Hull and legs together.
    pub mass: f32,
}

/// A body's pose in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
}

impl Pose {
    pub fn of(world: &World, body: BodyId) -> Pose {
        let t = body_get_transform(world, body);
        Pose {
            at: b3::g(t.p),
            turn: b3::gq(t.q),
        }
    }

    /// A point in this pose's frame, in the world.
    pub fn apply(&self, local: Vec3) -> Vec3 {
        self.at + self.turn * local
    }
}

/// The hull's corners (z = 0), counter-clockwise from the front-left one.
pub fn hull_corners(radius: f32) -> [Vec3; 6] {
    OUT_DEGREES.map(|d| {
        let a = d.to_radians();
        Vec3::new(a.cos(), a.sin(), 0.0) * radius
    })
}

/// The shape of leg `i`.
pub fn leg_shape(t: &Tuning, i: usize) -> LegShape {
    let out = OUT_DEGREES[i].to_radians();
    LegShape {
        mount: Vec3::new(out.cos(), out.sin(), 0.0) * t.leg.mount_radius,
        out,
        coxa: t.leg.coxa,
        femur: t.leg.femur,
        tibia: t.leg.tibia,
    }
}

/// Where leg `i`'s boot centre rests, in the hull's frame, standing at the usual height.
pub fn rest_foot(t: &Tuning, i: usize) -> Vec3 {
    let out = OUT_DEGREES[i].to_radians();
    Vec3::new(out.cos(), out.sin(), 0.0) * t.leg.rest_radius
        + Vec3::new(0.0, 0.0, t.leg.foot - t.body.height)
}

fn capsule_volume(length: f32, radius: f32) -> f32 {
    let pi = std::f32::consts::PI;
    pi * radius * radius * length + 4.0 / 3.0 * pi * radius.powi(3)
}

impl Rig {
    /// The spider standing with its hull's centre over `ground` (a point on the ground), facing
    /// `yaw` radians counter-clockwise from +x.
    pub fn build(world: &mut World, t: &Tuning, ground: Vec3, yaw: f32) -> Rig {
        let hull_pose = Pose {
            at: ground + Vec3::new(0.0, 0.0, t.body.height),
            turn: Quat::from_rotation_z(yaw),
        };
        let hull = b3::body(world, hull_pose.at, hull_pose.turn, true);
        let half = t.body.thickness / 2.0;
        let corners = hull_corners(t.body.radius);
        let points: Vec<Vec3> = corners
            .iter()
            .flat_map(|c| [*c + Vec3::Z * half, *c - Vec3::Z * half])
            .collect();
        let area = 1.5 * 3f32.sqrt() * t.body.radius * t.body.radius;
        let hull_stuff = Stuff {
            density: t.body.mass / (area * t.body.thickness),
            friction: t.body.friction,
            restitution: 0.0,
        };
        b3::add_hull(world, hull, &points, hull_stuff, b3::SPIDER | b3::HULL);

        let r = t.leg.thickness;
        let mut legs = Vec::new();
        for (i, &group) in GROUPS.iter().enumerate() {
            let shape = leg_shape(t, i);
            let angles = shape.solve(rest_foot(t, i));
            let turns = shape.link_turns(angles);
            let joints = shape.joints(angles);
            let lengths = [t.leg.coxa, t.leg.femur, t.leg.tibia];
            let mut links = [hull; 3];
            for k in 0..3 {
                let at = hull_pose.apply(joints[k]);
                let turn = hull_pose.turn * turns[k];
                let body = b3::body(world, at, turn, true);
                let mut volume = capsule_volume(lengths[k], r);
                if k == 2 {
                    volume += 4.0 / 3.0 * std::f32::consts::PI * t.leg.foot.powi(3);
                }
                let stuff = Stuff {
                    density: t.leg.masses[k] / volume,
                    friction: if k == 2 { t.leg.foot_friction } else { 0.5 },
                    restitution: 0.0,
                };
                b3::add_capsule(
                    world,
                    body,
                    Vec3::ZERO,
                    Vec3::X * lengths[k],
                    r,
                    stuff,
                    b3::SPIDER,
                );
                if k == 2 {
                    b3::add_sphere(
                        world,
                        body,
                        Vec3::X * lengths[k],
                        t.leg.foot,
                        stuff,
                        b3::SPIDER,
                    );
                }
                b3::add_inertia(world, body, t.leg.armature);
                links[k] = body;
            }
            let sideways = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            let limits = [t.leg.coxa_limits, t.leg.femur_limits, t.leg.knee_limits];
            let mut ids = [JointId::default(); 3];
            for k in 0..3 {
                let mut d = default_revolute_joint_def();
                if k == 0 {
                    d.base.body_id_a = hull;
                    d.base.local_frame_a = b3::xf(shape.mount, Quat::from_rotation_z(shape.out));
                    d.base.local_frame_b = b3::xf(Vec3::ZERO, Quat::IDENTITY);
                } else {
                    d.base.body_id_a = links[k - 1];
                    d.base.local_frame_a = b3::xf(Vec3::X * lengths[k - 1], sideways);
                    d.base.local_frame_b = b3::xf(Vec3::ZERO, sideways);
                }
                d.base.body_id_b = links[k];
                d.base.constraint_hertz = t.solver.joint_hertz;
                d.base.constraint_damping_ratio = t.solver.joint_damping;
                d.enable_limit = true;
                d.lower_angle = limits[k][0].to_radians();
                d.upper_angle = limits[k][1].to_radians();
                d.enable_motor = true;
                d.max_motor_torque = t.servo.torque[k];
                d.motor_speed = 0.0;
                ids[k] = create_revolute_joint(world, &d);
            }
            legs.push(Leg {
                links,
                joints: ids,
                shape,
                group,
            });
        }
        let mass = t.body.mass + 6.0 * t.leg.masses.iter().sum::<f32>();
        Rig { hull, legs, mass }
    }

    /// Takes the spider out of the world (its joints go with its bodies).
    pub fn remove(&self, world: &mut World) {
        for leg in &self.legs {
            for link in leg.links {
                destroy_body(world, link);
            }
        }
        destroy_body(world, self.hull);
    }

    /// Sends the whole of it off at `velocity`, metres a second.
    pub fn fling(&self, world: &mut World, velocity: Vec3) {
        let links = self.legs.iter().flat_map(|l| l.links);
        for body in std::iter::once(self.hull).chain(links) {
            body_set_linear_velocity(world, body, b3::v(velocity));
        }
    }

    pub fn hull_pose(&self, world: &World) -> Pose {
        Pose::of(world, self.hull)
    }

    /// Leg `i`'s joint angles now.
    pub fn angles(&self, world: &World, i: usize) -> Angles {
        let j = self.legs[i].joints;
        Angles {
            coxa: revolute_joint_get_angle(world, j[0]),
            femur: revolute_joint_get_angle(world, j[1]),
            knee: revolute_joint_get_angle(world, j[2]),
        }
    }

    /// Whether leg `i`'s tibia or boot is touching anything.
    pub fn foot_down(&self, world: &World, i: usize) -> bool {
        body_get_contact_data(world, self.legs[i].links[2], 8)
            .iter()
            .any(|c| c.manifolds.iter().any(|m| m.point_count > 0))
    }

    /// Turns leg `i`'s motors toward `target`, which is itself turning at `rate` (radians a
    /// second), at `strength` times their usual torque.
    pub fn drive(
        &self,
        world: &mut World,
        i: usize,
        target: Angles,
        rate: Angles,
        servo: &ServoTuning,
        strength: f32,
    ) {
        let now = self.angles(world, i);
        let goals = [
            (target.coxa, now.coxa, rate.coxa),
            (target.femur, now.femur, rate.femur),
            (target.knee, now.knee, rate.knee),
        ];
        for (k, (want, at, rate)) in goals.into_iter().enumerate() {
            let joint = self.legs[i].joints[k];
            let speed = (servo.follow * rate + servo.gain * wrap(want - at))
                .clamp(-servo.max_speed, servo.max_speed);
            revolute_joint_set_motor_speed(world, joint, speed);
            revolute_joint_set_max_motor_torque(world, joint, servo.torque[k] * strength);
        }
    }

    /// The centre of leg `i`'s boot, in the world.
    pub fn boot(&self, world: &World, t: &Tuning, i: usize) -> Vec3 {
        Pose::of(world, self.legs[i].links[2]).apply(Vec3::X * t.leg.tibia)
    }

    /// Makes leg `i` push on the ground: its three joints are given the torques that hold the
    /// ground's force `force` on its foot at `contact` (both in the world), each within its
    /// motor's torque times `strength`. A joint's torque turns the link beyond it one way and
    /// the link before it the other, as a motor does, so nothing outside the spider pushes it.
    pub fn push(
        &self,
        world: &mut World,
        i: usize,
        contact: Vec3,
        force: Vec3,
        servo: &ServoTuning,
        strength: f32,
    ) {
        let leg = &self.legs[i];
        let hull = Pose::of(world, self.hull);
        let links = leg.links.map(|b| Pose::of(world, b));
        // Each joint: where it is, its axis, the body before it and the body beyond it.
        let joints = [
            (links[0].at, hull.turn * Vec3::Z, self.hull, leg.links[0]),
            (
                links[1].at,
                links[0].turn * -Vec3::Y,
                leg.links[0],
                leg.links[1],
            ),
            (
                links[2].at,
                links[1].turn * -Vec3::Y,
                leg.links[1],
                leg.links[2],
            ),
        ];
        for (k, (at, axis, before, beyond)) in joints.into_iter().enumerate() {
            let most = servo.torque[k] * strength;
            let torque = (-axis.dot((contact - at).cross(force))).clamp(-most, most);
            body_apply_torque(world, beyond, b3::v(axis * torque), true);
            body_apply_torque(world, before, b3::v(axis * -torque), true);
        }
    }

    /// Every link's pose, leg by leg (coxa, femur, tibia), for drawing.
    pub fn link_poses(&self, world: &World) -> Vec<[Pose; 3]> {
        self.legs
            .iter()
            .map(|l| l.links.map(|b| Pose::of(world, b)))
            .collect()
    }
}
