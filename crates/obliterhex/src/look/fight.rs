//! The fight as drawn: each foe (its model at the place it is moving through between ticks,
//! facing the way it scuttles, bobbing, flashing when hit), each shot a glowing streak along its
//! flight, salvage on the ground as turning amber chips, and the shards of kill bursts shrinking
//! as they fade.

use gfg_combat::Arena;
use gfg_scene::{Instance, Shape};
use glam::{Mat4, Quat, Vec3};

use super::Models;
use crate::game::Game;

/// Between `before` and `now`, `alpha` of the way.
fn between(before: [f64; 2], now: [f64; 2], alpha: f32) -> Vec3 {
    let a = f64::from(alpha);
    Vec3::new(
        (before[0] + (now[0] - before[0]) * a) as f32,
        (before[1] + (now[1] - before[1]) * a) as f32,
        0.0,
    )
}

pub(super) fn fight(game: &Game, models: &Models, out: &mut Vec<Instance>) {
    let arena: &Arena = game.arena();
    let looks = &game.content().fight;
    let alpha = game.alpha();
    let fx = game.effects();
    let fighter = arena.fighter().position;
    for foe in arena.foes() {
        let look = &looks.foe_looks[foe.kind];
        let at = between(foe.before, foe.position, alpha);
        let v = foe.velocity;
        let facing = if v[0] * v[0] + v[1] * v[1] > 0.01 {
            (v[1] as f32).atan2(v[0] as f32)
        } else {
            ((fighter[1] - foe.position[1]) as f32).atan2((fighter[0] - foe.position[0]) as f32)
        };
        let bob = look.bob * (fx.time * 18.0 + foe.id as f32 * 1.7).sin().abs();
        let place = Mat4::from_translation(at + Vec3::Z * bob)
            * Mat4::from_rotation_z(facing)
            * look.model.local();
        let mut instance = Instance::of_model(models.foes[foe.kind], place);
        if fx.flashes.contains_key(&foe.id) {
            instance.color = look.hit.0 * 3.0;
            instance = instance.glowing(0.35);
        }
        out.push(instance);
    }

    let shot = looks.shot;
    for s in arena.shots() {
        let at = between(s.before, s.position, alpha) + Vec3::Z * 1.1;
        let yaw = (s.velocity[1] as f32).atan2(s.velocity[0] as f32);
        out.push(
            Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    Vec3::new(shot.length, shot.width, shot.width),
                    Quat::from_rotation_z(yaw),
                    at,
                ),
                shot.color.0,
            )
            .glowing(1.0),
        );
    }

    let chip = looks.salvage;
    for d in arena.drops() {
        let at = between(d.before, d.position, alpha);
        let turn = fx.time * 2.5 + d.id as f32;
        let hover = chip.size * (0.9 + 0.25 * (fx.time * 4.0 + d.id as f32).sin());
        out.push(
            Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(chip.size),
                    Quat::from_rotation_z(turn) * Quat::from_rotation_x(0.6),
                    at + Vec3::Z * hover,
                ),
                chip.color.0,
            )
            .glowing(0.9),
        );
    }

    let burst = looks.burst;
    for s in &fx.shards {
        let left = (1.0 - s.age / burst.life).max(0.0);
        out.push(
            Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(burst.size * left),
                    Quat::from_rotation_z(s.spin * s.age),
                    s.at,
                ),
                burst.color.0,
            )
            .glowing(1.0),
        );
    }
}
