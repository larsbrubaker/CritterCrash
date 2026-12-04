//! The test room (Docs/PROTO_PHYSICS.md, "The test room"): every idea in one place, built into a
//! Box3D world of plain boxes. The spider starts on the pad at the origin facing +x.
//!
//! - Ahead (+x): a field of light crates to scatter, a wall of stacked bricks to break through,
//!   then a ramp up to a ledge with a drop off its far side.
//! - Left (+y): a heavy block that stalls the legs and pushes back.
//! - Right (-y): a balance board on a log, a seesaw on a hinge, and a rope bridge of hinged
//!   planks between two blocks, reached by a ramp.
//!
//! Each piece is a `Prop`: its body and how to draw it (a box of a size and colour).

use box3d_rust::joint::create_revolute_joint;
use box3d_rust::types::default_revolute_joint_def;
use box3d_rust::world::World;
use box3d_rust::BodyId;
use glam::{Quat, Vec3};

use crate::b3::{self, Stuff};

/// A piece of the room: one box.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub body: BodyId,
    /// Full size, metres.
    pub size: Vec3,
    /// sRGB, `0xRRGGBB`.
    pub color: u32,
}

/// Wood, crates, bricks: light and grippy.
const LIGHT: Stuff = Stuff {
    density: 25.0,
    friction: 0.6,
    restitution: 0.05,
};
const BRICK: Stuff = Stuff {
    density: 240.0,
    friction: 0.7,
    restitution: 0.0,
};
const STONE: Stuff = Stuff {
    density: 900.0,
    friction: 0.8,
    restitution: 0.0,
};

/// The colours of the room, sRGB.
pub mod colors {
    pub const GROUND: [u32; 2] = [0x6f9a86, 0x679180];
    pub const PAD: u32 = 0x2c3e57;
    pub const CRATE: u32 = 0xf2b134;
    pub const BRICKS: [u32; 2] = [0xe0675a, 0xd2584c];
    pub const STEEL: u32 = 0x6c6f85;
    pub const SLOPE: u32 = 0x9aa6c2;
    pub const WOOD: u32 = 0xe8cf9f;
    pub const LOG: u32 = 0x9a6b4a;
    pub const SEESAW: u32 = 0x4fb6c9;
    pub const PLANK: u32 = 0xc9a46b;
}

/// The room's world and its pieces.
pub struct Room {
    pub props: Vec<Prop>,
    /// The ground's half size (square, top at z = 0).
    pub ground_half: f32,
}

struct Builder<'w> {
    world: &'w mut World,
    props: Vec<Prop>,
}

impl Builder<'_> {
    fn block(
        &mut self,
        at: Vec3,
        size: Vec3,
        turn: Quat,
        stuff: Stuff,
        moving: bool,
        color: u32,
    ) -> BodyId {
        let body = b3::body(self.world, at, turn, moving);
        b3::add_box(self.world, body, size / 2.0, stuff, false);
        self.props.push(Prop { body, size, color });
        body
    }

    /// A static ramp from `from` (its low end on the ground) rising `rise` over `run`, `width`
    /// wide, along +x turned by `yaw`.
    fn ramp(&mut self, from: Vec3, run: f32, rise: f32, width: f32, yaw: f32) {
        let length = (run * run + rise * rise).sqrt();
        let slope = rise.atan2(run);
        let thick = 0.3;
        let turn = Quat::from_rotation_z(yaw) * Quat::from_rotation_y(-slope);
        let mid = from + Quat::from_rotation_z(yaw) * Vec3::new(run / 2.0, 0.0, rise / 2.0);
        let at = mid - turn * Vec3::Z * (thick / 2.0);
        self.block(
            at,
            Vec3::new(length, width, thick),
            turn,
            STONE,
            false,
            colors::SLOPE,
        );
    }

    /// A revolute hinge between two bodies about the world axis `axis` through `at`.
    fn hinge(&mut self, a: BodyId, b: BodyId, at: Vec3, axis: Vec3) {
        // A frame whose z is the hinge axis, in each body's frame.
        let to_axis = Quat::from_rotation_arc(Vec3::Z, axis.normalize());
        let frame = |body: BodyId| {
            let p = crate::rig::Pose::of(self.world, body);
            let inv = p.turn.inverse();
            b3::xf(inv * (at - p.at), inv * to_axis)
        };
        let mut d = default_revolute_joint_def();
        d.base.body_id_a = a;
        d.base.body_id_b = b;
        d.base.local_frame_a = frame(a);
        d.base.local_frame_b = frame(b);
        create_revolute_joint(self.world, &d);
    }
}

impl Room {
    pub fn build(world: &mut World) -> Room {
        let ground_half = 40.0;
        let mut b = Builder {
            world,
            props: Vec::new(),
        };
        let flat = Quat::IDENTITY;
        // The ground, drawn as tiles (`look`), not as a prop.
        let ground = b3::body(b.world, Vec3::new(0.0, 0.0, -0.5), flat, false);
        b3::add_box(
            b.world,
            ground,
            Vec3::new(ground_half, ground_half, 0.5),
            STONE,
            false,
        );

        // Crates ahead, in a loose field.
        for k in 0..14 {
            let (i, j) = (k % 4, k / 4);
            let jitter = ((k * 37) % 7) as f32 * 0.12;
            let at = Vec3::new(6.0 + i as f32 * 1.3 + jitter, -2.4 + j as f32 * 1.4, 0.35);
            let turn = Quat::from_rotation_z(k as f32 * 0.7);
            b.block(at, Vec3::splat(0.7), turn, LIGHT, true, colors::CRATE);
        }

        // A wall of bricks across the way, staggered.
        let (bx, bl, bh, bd) = (14.0, 1.0, 0.5, 0.5);
        for row in 0..5 {
            let shift = if row % 2 == 0 { 0.0 } else { bl / 2.0 };
            for col in 0..7 {
                let y = -3.0 + col as f32 * bl + shift;
                let at = Vec3::new(bx, y, bh / 2.0 + row as f32 * bh);
                let color = colors::BRICKS[(row + col) % 2];
                b.block(at, Vec3::new(bd, bl, bh), flat, BRICK, true, color);
            }
        }

        // A ramp up to a ledge, and a drop off its far end.
        b.ramp(Vec3::new(20.0, 0.0, 0.0), 6.0, 1.2, 4.0, 0.0);
        b.block(
            Vec3::new(30.0, 0.0, 0.6),
            Vec3::new(8.0, 4.0, 1.2),
            flat,
            STONE,
            false,
            colors::SLOPE,
        );

        // A heavy block to the left.
        b.block(
            Vec3::new(4.0, 7.0, 0.6),
            Vec3::new(2.2, 2.2, 1.2),
            flat,
            STONE,
            true,
            colors::STEEL,
        );

        // A balance board on a log, to the right.
        b.block(
            Vec3::new(5.0, -8.0, 0.2),
            Vec3::new(0.4, 2.0, 0.4),
            flat,
            STONE,
            false,
            colors::LOG,
        );
        b.block(
            Vec3::new(5.0, -8.0, 0.48),
            Vec3::new(4.6, 1.8, 0.12),
            flat,
            LIGHT,
            true,
            colors::WOOD,
        );

        // A seesaw on a hinge.
        let post = b.block(
            Vec3::new(12.0, -8.0, 0.35),
            Vec3::new(0.3, 2.0, 0.7),
            flat,
            STONE,
            false,
            colors::LOG,
        );
        let board = b.block(
            Vec3::new(12.0, -8.0, 0.8),
            Vec3::new(6.0, 2.0, 0.16),
            flat,
            LIGHT,
            true,
            colors::SEESAW,
        );
        b.hinge(post, board, Vec3::new(12.0, -8.0, 0.75), Vec3::Y);

        // A rope bridge between two blocks, with a ramp up to the first.
        let (y, top) = (-16.0, 1.4);
        b.ramp(Vec3::new(-2.0, y, 0.0), 5.0, top, 3.0, 0.0);
        let near = b.block(
            Vec3::new(5.0, y, top / 2.0),
            Vec3::new(4.0, 3.0, top),
            flat,
            STONE,
            false,
            colors::SLOPE,
        );
        let far = b.block(
            Vec3::new(17.0, y, top / 2.0),
            Vec3::new(4.0, 3.0, top),
            flat,
            STONE,
            false,
            colors::SLOPE,
        );
        let (count, pl) = (10, 0.8);
        let start = 7.0;
        let mut last = near;
        for k in 0..count {
            let x = start + pl * (k as f32 + 0.5);
            let plank = b.block(
                Vec3::new(x, y, top - 0.06),
                Vec3::new(pl - 0.04, 2.4, 0.12),
                flat,
                LIGHT,
                true,
                colors::PLANK,
            );
            b.hinge(
                last,
                plank,
                Vec3::new(start + pl * k as f32, y, top - 0.06),
                Vec3::Y,
            );
            last = plank;
        }
        b.hinge(
            last,
            far,
            Vec3::new(start + pl * count as f32, y, top - 0.06),
            Vec3::Y,
        );

        Room {
            props: b.props,
            ground_half,
        }
    }
}
