//! The tank as drawn: its hull on the body (risen, sunk and tilted by its posture), its gun on
//! the mount under the body's front turned toward its target, each leg's upper segment from hip
//! to knee with its armoured top up and its lower blade from knee to foot bowed outward, the
//! muzzle's flash as it fires, and a shadow on the ground under it.

use gfg_scene::{Instance, Shape};
use glam::{EulerRot, Mat4, Quat, Vec3};

use super::Models;
use crate::game::Game;

pub(super) fn tank(game: &Game, models: &Models, out: &mut Vec<Instance>) {
    let t = &game.content().tank;
    let look = &t.look;
    let pose = game.pose();
    let centre = game.body_matrix() * Mat4::from_translation(Vec3::Z * t.body.height);
    out.push(Instance::of_model(models.hull, centre * look.hull.local()));

    // The gun turns about its mount, in the body's frame, by how far its facing is from the body's.
    let g = &look.gun;
    let [x, y, z] = g.turn.map(f32::to_radians);
    let mount = centre
        * Mat4::from_translation(Vec3::from(g.at))
        * Mat4::from_rotation_z(game.gun_yaw() - pose.yaw);
    out.push(Instance::of_model(
        models.gun,
        mount
            * Mat4::from_scale_rotation_translation(
                Vec3::splat(g.scale),
                Quat::from_euler(EulerRot::XYZ, x, y, z),
                Vec3::ZERO,
            ),
    ));
    let flash = game.effects().muzzle;
    if flash > 0.0 {
        let muzzle = mount.transform_point3(Vec3::X * 0.95 * g.scale);
        let s = 0.8 * flash / 0.06;
        out.push(
            Instance::new(
                Shape::Dome,
                Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::IDENTITY, muzzle),
                game.content().fight.burst.muzzle.0,
            )
            .glowing(1.0),
        );
    }

    let body_centre = centre.transform_point3(Vec3::ZERO);
    for leg in game.legs() {
        out.push(Instance::of_model(
            models.upper,
            look.upper.between(leg.hip, leg.knee, Vec3::Z),
        ));
        let mut outward = leg.hip - body_centre;
        outward.z = 0.0;
        out.push(Instance::of_model(
            models.lower,
            look.lower.between(leg.knee, leg.foot, outward),
        ));
    }

    let [sx, sy] = t.shadow.size;
    out.push(Instance::new(
        Shape::Cylinder,
        Mat4::from_scale_rotation_translation(
            Vec3::new(sx, sy, 0.02),
            Quat::from_rotation_z(pose.yaw),
            pose.position + Vec3::Z * 0.16,
        ),
        t.shadow.color.0,
    ));
}
