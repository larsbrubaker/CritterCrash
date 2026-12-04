//! The scene a frame shows, built from the game: the endless ground around the camera's focus
//! (checker tiles, and rubble scattered by the ground's seed, the same rubble in the same place
//! every time a tile comes into view), the home base, and the tank (its proxy parts on its
//! swaying body, and each leg as an upper and a lower bone with a hip, a knee and a foot).
//! Every shape and colour comes from the data (`data.rs`).

use gfg_scene::{Instance, Light, Scene, Shape};
use glam::{Mat4, Quat, Vec3};

use crate::data::Content;
use crate::game::Game;

/// The scene for the game's current frame, for a picture `aspect` wide per unit high.
pub fn scene(game: &Game, aspect: f32) -> Scene {
    let c = game.content();
    let l = &c.view.light;
    let mut instances = Vec::new();
    ground(c, game.camera().focus(), &mut instances);
    base(c, &mut instances);
    tank(game, &mut instances);
    Scene {
        camera: game.camera().camera(aspect),
        light: Light {
            sun_direction: Vec3::from(l.sun_direction),
            sun: l.sun.0 * l.sun_strength,
            sky: l.sky.0,
            ground: l.ground.0,
        },
        background: l.background.0,
        instances,
    }
}

/// A box from `a` to `b`, `thickness` across, with its top face turned up as far as it can be.
fn bone(a: Vec3, b: Vec3, thickness: f32) -> Mat4 {
    let along = b - a;
    let len = along.length().max(1e-4);
    let x = along / len;
    let side = x.cross(Vec3::Z);
    let y = if side.length_squared() > 1e-6 {
        side.normalize()
    } else {
        Vec3::Y
    };
    let z = x.cross(y);
    let rotation = Quat::from_mat3(&glam::Mat3::from_cols(x, y, z));
    Mat4::from_scale_rotation_translation(
        Vec3::new(len, thickness, thickness),
        rotation,
        (a + b) * 0.5,
    )
}

fn tank(game: &Game, out: &mut Vec<Instance>) {
    let t = &game.content().tank;
    let body = game.body_matrix() * Mat4::from_translation(Vec3::Z * t.body.height);
    for p in &t.parts {
        out.push(Instance::new(p.shape.shape(), body * p.local(), p.color.0).glowing(p.glow));
    }
    let pose = game.pose();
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
    let look = &t.leg_look;
    for leg in game.legs() {
        out.push(Instance::new(
            Shape::Box,
            bone(leg.hip, leg.knee, look.upper_thickness),
            look.leg.0,
        ));
        out.push(Instance::new(
            Shape::Box,
            bone(leg.knee, leg.foot, look.lower_thickness),
            look.leg.0,
        ));
        out.push(Instance::new(
            Shape::Cylinder,
            Mat4::from_scale_rotation_translation(
                Vec3::from(look.hip_size),
                Quat::IDENTITY,
                leg.hip,
            ),
            look.joint.0,
        ));
        out.push(Instance::new(
            Shape::Box,
            Mat4::from_scale_rotation_translation(
                Vec3::splat(look.knee_size),
                Quat::IDENTITY,
                leg.knee,
            ),
            look.joint.0,
        ));
        let f = look.foot_size;
        out.push(Instance::new(
            Shape::Cylinder,
            Mat4::from_scale_rotation_translation(
                Vec3::new(f, f, f * 0.8),
                Quat::IDENTITY,
                leg.foot + Vec3::Z * (f * 0.4),
            ),
            look.foot.0,
        ));
    }
}

/// A number from a tile's place and the seed, the same every time (splitmix64).
fn tile_hash(seed: u64, x: i64, y: i64) -> u64 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A share 0 to 1 from bits `shift..shift+16` of a hash.
fn share(h: u64, shift: u32) -> f32 {
    ((h >> shift) & 0xffff) as f32 / 65535.0
}

fn ground(c: &Content, focus: Vec3, out: &mut Vec<Instance>) {
    let g = &c.view.ground;
    let base_r = c.view.base.radius;
    let n = (g.reach / g.tile).ceil() as i64;
    let (cx, cy) = (
        (focus.x / g.tile).floor() as i64,
        (focus.y / g.tile).floor() as i64,
    );
    for ty in cy - n..=cy + n {
        for tx in cx - n..=cx + n {
            let centre = Vec3::new((tx as f32 + 0.5) * g.tile, (ty as f32 + 0.5) * g.tile, 0.0);
            if (centre - focus).truncate().length() > g.reach + g.tile {
                continue;
            }
            let color = g.colors[(tx + ty).rem_euclid(g.colors.len() as i64) as usize];
            out.push(Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    Vec3::new(g.tile, g.tile, 0.2),
                    Quat::IDENTITY,
                    centre - Vec3::Z * 0.1,
                ),
                color.0,
            ));
            let h = tile_hash(g.seed, tx, ty);
            if share(h, 0) >= g.rubble_chance || centre.truncate().length() < base_r + g.tile {
                continue;
            }
            let size = Vec3::new(
                0.5 + 1.6 * share(h, 16),
                0.5 + 1.6 * share(h, 32),
                0.3 + 1.0 * share(h, 48),
            );
            let at = centre
                + Vec3::new(
                    (share(h, 8) - 0.5) * g.tile * 0.6,
                    (share(h, 24) - 0.5) * g.tile * 0.6,
                    size.z * 0.5,
                );
            let rubble = g.rubble_colors[(h >> 40) as usize % g.rubble_colors.len()];
            out.push(Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    size,
                    Quat::from_rotation_z(share(h, 40) * std::f32::consts::PI),
                    at,
                ),
                rubble.0,
            ));
        }
    }
}

fn base(c: &Content, out: &mut Vec<Instance>) {
    let b = &c.view.base;
    let r = b.radius;
    out.push(Instance::new(
        Shape::Cylinder,
        Mat4::from_scale_rotation_translation(
            Vec3::new(r * 2.0, r * 2.0, 0.1),
            Quat::IDENTITY,
            Vec3::Z * 0.06,
        ),
        b.pad.0,
    ));
    out.push(
        Instance::new(
            Shape::Cylinder,
            Mat4::from_scale_rotation_translation(
                Vec3::new(r * 2.0 - 0.6, r * 2.0 - 0.6, 0.02),
                Quat::IDENTITY,
                Vec3::Z * 0.12,
            ),
            b.ring.0,
        )
        .glowing(0.9),
    );
    out.push(Instance::new(
        Shape::Cylinder,
        Mat4::from_scale_rotation_translation(
            Vec3::new(r * 2.0 - 1.0, r * 2.0 - 1.0, 0.04),
            Quat::IDENTITY,
            Vec3::Z * 0.13,
        ),
        b.pad.0,
    ));
    for i in 0..b.posts {
        let a = i as f32 / b.posts.max(1) as f32 * std::f32::consts::TAU;
        let at = Vec3::new(a.cos() * r, a.sin() * r, 0.6);
        out.push(Instance::new(
            Shape::Box,
            Mat4::from_scale_rotation_translation(
                Vec3::new(0.5, 0.5, 1.2),
                Quat::from_rotation_z(a),
                at,
            ),
            b.pad.0,
        ));
        out.push(
            Instance::new(
                Shape::Box,
                Mat4::from_scale_rotation_translation(
                    Vec3::new(0.3, 0.3, 0.1),
                    Quat::from_rotation_z(a),
                    at + Vec3::Z * 0.65,
                ),
                b.ring.0,
            )
            .glowing(1.0),
        );
    }
}
