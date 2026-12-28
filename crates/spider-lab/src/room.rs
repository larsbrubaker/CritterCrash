//! The course (Docs/PROTO_PHYSICS.md, "The course"): islands in the sky, built into a Box3D world
//! of plain boxes, run from the start pad to the goal. The spider starts on the pad at the
//! origin facing +x, and the course runs that way:
//!
//! 1. The start island, then a walkway with a field of light crates to scatter and a wall of
//!    bricks to break through.
//! 2. A rope bridge of hinged planks over the first gap.
//! 3. The second island: rollers (`Enemy`) that come at the spider and pop when hit hard or
//!    knocked off the edge.
//! 4. A seesaw over the second gap: its far end is up until the spider's weight crosses the
//!    middle.
//! 5. The third island: a heavy block in the way of a ramp, the ramp up to a ledge, and a gap
//!    to jump down across to the goal island.
//!
//! Each piece is a `Prop`: its body, its size and how to draw it. A spider that falls off comes
//! back at the last of the `checkpoints` it passed (`Lab`). `Room::bare` is open ground with
//! nothing on it, for measuring the walk.

use box3d_rust::joint::create_revolute_joint;
use box3d_rust::types::default_revolute_joint_def;
use box3d_rust::world::World;
use box3d_rust::BodyId;
use glam::{Quat, Vec2, Vec3};

use crate::b3::{self, Stuff};
use crate::bolts::Things;

/// What a prop is, for how it is drawn and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Static ground: an island, a walkway or a ledge. Its top is tiled.
    Ground,
    /// Static, drawn plain: a ramp, a post.
    Fixed,
    /// Static, slippery and too high to step on: it turns the spider back from an edge.
    Rail,
    /// Loose, and counted as smashed the first time it is knocked from its place; a moment
    /// later it bursts and is gone, so the way is never left blocked by rubble.
    Breakable,
    /// Loose: a plank, a board, a heavy block.
    Loose,
}

/// A piece of the course: one box.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub body: BodyId,
    /// Full size, metres.
    pub size: Vec3,
    /// sRGB, `0xRRGGBB`.
    pub color: u32,
    pub kind: Kind,
    /// Where it was built.
    pub home: Vec3,
    /// When a breakable was knocked from its place (the lab's clock), if it has been.
    pub knocked: Option<f32>,
    /// A breakable that has burst: its body is gone and it is no longer drawn.
    pub gone: bool,
}

/// A roller: a ball that rolls at the spider. It pops when something hits it hard, when it
/// reaches the spider's hull (one knock), or when it falls off the course.
#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub body: BodyId,
    pub radius: f32,
    pub alive: bool,
    /// Its velocity after the last step, to see a blow.
    pub velocity: Vec3,
    /// One of the spider's moves reached it.
    pub struck: bool,
}

/// Wood, crates, bricks: light and grippy.
const LIGHT: Stuff = Stuff {
    density: 25.0,
    friction: 0.6,
    restitution: 0.05,
};
const CRATE: Stuff = Stuff {
    density: 14.0,
    friction: 0.5,
    restitution: 0.1,
};
const BRICK: Stuff = Stuff {
    density: 9.0,
    friction: 0.55,
    restitution: 0.0,
};
const STONE: Stuff = Stuff {
    density: 900.0,
    friction: 0.9,
    restitution: 0.0,
};
const ROLLER: Stuff = Stuff {
    density: 18.0,
    friction: 0.9,
    restitution: 0.3,
};

/// How far each joint of the rope bridge bends, radians: it sags and sways underfoot, and holds.
const BRIDGE_BEND: f32 = 0.07;

/// The colours of the course, sRGB.
pub mod colors {
    /// An island's two tile colours, and its sides.
    pub const TILES: [u32; 2] = [0xa9e0c4, 0x98d3b6];
    pub const ISLAND: u32 = 0x5b6fa8;
    pub const PAD: u32 = 0x7fc4ad;
    pub const CRATE: u32 = 0xffc23d;
    pub const BRICKS: [u32; 2] = [0xff7a6b, 0xf06458];
    pub const STEEL: u32 = 0x7c86b8;
    pub const SLOPE: u32 = 0xb7c4ea;
    pub const RAIL: u32 = 0xf4f7ff;
    pub const LOG: u32 = 0x8a5a44;
    pub const SEESAW: u32 = 0x35c9d6;
    pub const BOLT: u32 = 0xffc23d;
    pub const PLANK: u32 = 0xe8b872;
    pub const ROLLER: u32 = 0xff4f79;
    pub const GOAL: u32 = 0x38e8ff;
}

/// The course's world and its pieces.
pub struct Room {
    pub props: Vec<Prop>,
    /// What comes apart, and the ground it stands on (`yard`).
    pub things: Things,
    pub ground: Option<BodyId>,
    /// The corners of the ground inside a rail, if there is one.
    pub pen: Option<(Vec2, Vec2)>,
    pub enemies: Vec<Enemy>,
    /// Where a fallen spider comes back, in the order they are passed: a point on the ground.
    pub checkpoints: Vec<Vec3>,
    /// The goal: a point on the ground and the radius round it that counts, or None on bare
    /// ground.
    pub goal: Option<(Vec3, f32)>,
    /// Below this height a thing has fallen off the course.
    pub floor: f32,
}

pub(crate) struct Builder<'w> {
    world: &'w mut World,
    props: Vec<Prop>,
}

impl<'w> Builder<'w> {
    pub(crate) fn new(world: &'w mut World) -> Builder<'w> {
        Builder {
            world,
            props: Vec::new(),
        }
    }

    pub(crate) fn finish(self) -> Vec<Prop> {
        self.props
    }

    fn block(
        &mut self,
        at: Vec3,
        size: Vec3,
        turn: Quat,
        stuff: Stuff,
        kind: Kind,
        color: u32,
    ) -> BodyId {
        let moving = matches!(kind, Kind::Breakable | Kind::Loose);
        let body = b3::body(self.world, at, turn, moving);
        // What the ground probe must not find: the spider would try to climb it.
        let category = if matches!(kind, Kind::Breakable | Kind::Rail) {
            b3::DEBRIS
        } else {
            b3::WORLD
        };
        b3::add_box(self.world, body, size / 2.0, stuff, category);
        self.props.push(Prop {
            body,
            size,
            color,
            kind,
            home: at,
            knocked: None,
            gone: false,
        });
        body
    }

    /// Static ground from `x0` to `x1`, `width` across, its top at `top`.
    pub(crate) fn ground(&mut self, x0: f32, x1: f32, width: f32, top: f32) -> BodyId {
        let thick = 3.0;
        self.block(
            Vec3::new((x0 + x1) / 2.0, 0.0, top - thick / 2.0),
            Vec3::new(x1 - x0, width, thick),
            Quat::IDENTITY,
            STONE,
            Kind::Ground,
            colors::ISLAND,
        )
    }

    /// A rail round the edge of a ground piece from `x0` to `x1`, `width` across, its top at 0.
    pub(crate) fn rail(&mut self, x0: f32, x1: f32, width: f32) {
        let (thick, high) = (0.5, 1.3);
        let smooth = Stuff {
            density: 100.0,
            friction: 0.02,
            restitution: 0.1,
        };
        let (long, mid, side) = (x1 - x0, (x0 + x1) / 2.0, (width - thick) / 2.0);
        for (at, size) in [
            (Vec3::new(mid, side, 0.0), Vec3::new(long, thick, high)),
            (Vec3::new(mid, -side, 0.0), Vec3::new(long, thick, high)),
            (
                Vec3::new(x0 + thick / 2.0, 0.0, 0.0),
                Vec3::new(thick, width - 2.0 * thick, high),
            ),
            (
                Vec3::new(x1 - thick / 2.0, 0.0, 0.0),
                Vec3::new(thick, width - 2.0 * thick, high),
            ),
        ] {
            let at = at + Vec3::Z * (high / 2.0);
            self.block(at, size, Quat::IDENTITY, smooth, Kind::Rail, colors::RAIL);
        }
    }

    /// A static ramp from `from` (its low end) rising `rise` over `run` along +x, `width` wide.
    fn ramp(&mut self, from: Vec3, run: f32, rise: f32, width: f32) {
        let length = (run * run + rise * rise).sqrt();
        let slope = rise.atan2(run);
        let thick = 0.3;
        let turn = Quat::from_rotation_y(-slope);
        let mid = from + Vec3::new(run / 2.0, 0.0, rise / 2.0);
        let at = mid - turn * Vec3::Z * (thick / 2.0);
        self.block(
            at,
            Vec3::new(length, width, thick),
            turn,
            STONE,
            Kind::Fixed,
            colors::SLOPE,
        );
    }

    /// A revolute hinge between two bodies about the world axis `axis` through `at`, free, or
    /// bending no further than `bend` radians either way.
    fn hinge(&mut self, a: BodyId, b: BodyId, at: Vec3, axis: Vec3, bend: Option<f32>) {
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
        if let Some(bend) = bend {
            d.enable_limit = true;
            d.lower_angle = -bend;
            d.upper_angle = bend;
        }
        create_revolute_joint(self.world, &d);
    }
}

impl Room {
    /// Bare ground and nothing on it, for measuring the walk.
    pub fn bare(world: &mut World) -> Room {
        let mut b = Builder::new(world);
        b.ground(-400.0, 400.0, 800.0, 0.0);
        Room {
            props: b.props,
            things: Things::default(),
            ground: None,
            pen: None,
            enemies: Vec::new(),
            checkpoints: vec![Vec3::ZERO],
            goal: None,
            floor: -8.0,
        }
    }

    /// The course (see the module header).
    pub fn build(world: &mut World) -> Room {
        let mut b = Builder::new(world);
        let flat = Quat::IDENTITY;

        // 1. The start island and the walkway.
        b.ground(-7.0, 7.0, 14.0, 0.0);
        let walkway = b.ground(7.0, 21.0, 9.0, 0.0);
        for k in 0..12 {
            let (i, j) = (k % 3, k / 3);
            let jitter = ((k * 37) % 7) as f32 * 0.07;
            let at = Vec3::new(9.5 + i as f32 * 1.6 + jitter, -2.7 + j as f32 * 1.7, 0.275);
            let turn = Quat::from_rotation_z(k as f32 * 0.7);
            b.block(
                at,
                Vec3::splat(0.55),
                turn,
                CRATE,
                Kind::Breakable,
                colors::CRATE,
            );
        }
        let (bl, bh, bd) = (1.0, 0.5, 0.5);
        for row in 0..5 {
            let shift = if row % 2 == 0 { 0.0 } else { bl / 2.0 };
            for col in 0..8 {
                let y = -3.75 + col as f32 * bl + shift;
                let at = Vec3::new(17.0, y, bh / 2.0 + row as f32 * bh);
                let color = colors::BRICKS[(row + col) % 2];
                b.block(
                    at,
                    Vec3::new(bd, bl, bh),
                    flat,
                    BRICK,
                    Kind::Breakable,
                    color,
                );
            }
        }

        // 2. The rope bridge over the first gap, and 3. the second island with its rollers.
        let second = b.ground(31.0, 45.0, 14.0, 0.0);
        let (count, start) = (12, 21.0);
        let pl = 10.0 / count as f32;
        let mut last = walkway;
        for k in 0..count {
            let x = start + pl * (k as f32 + 0.5);
            let plank = b.block(
                Vec3::new(x, 0.0, -0.06),
                Vec3::new(pl - 0.04, 5.2, 0.12),
                flat,
                LIGHT,
                Kind::Loose,
                colors::PLANK,
            );
            b.hinge(
                last,
                plank,
                Vec3::new(start + pl * k as f32, 0.0, -0.06),
                Vec3::Y,
                Some(BRIDGE_BEND),
            );
            last = plank;
        }
        b.hinge(
            last,
            second,
            Vec3::new(start + pl * count as f32, 0.0, -0.06),
            Vec3::Y,
            Some(BRIDGE_BEND),
        );
        let mut enemies = Vec::new();
        for at in [
            Vec3::new(38.0, 3.5, 0.0),
            Vec3::new(40.5, -3.0, 0.0),
            Vec3::new(42.5, 1.0, 0.0),
            Vec3::new(83.0, 3.0, 0.4),
            Vec3::new(83.5, -3.0, 0.4),
        ] {
            let radius = 0.6;
            let body = b3::body(b.world, at + Vec3::Z * radius, flat, true);
            b3::add_sphere(b.world, body, Vec3::ZERO, radius, ROLLER, b3::DEBRIS);
            enemies.push(Enemy {
                body,
                radius,
                alive: true,
                velocity: Vec3::ZERO,
                struck: false,
            });
        }

        // 4. The seesaw over the second gap: a post from below and the board hinged on it. The
        // hinge is past the board's middle, so the longer near side is the heavier one: left
        // alone the board rests with its near end down on the second island, and it tips over
        // only once the spider is well past the hinge.
        let third = b.ground(53.0, 65.0, 12.0, 0.0);
        let (middle, half, lift, past) = (49.0, 4.35, 0.5, 0.6);
        let pivot = middle + past;
        let post = b.block(
            Vec3::new(pivot, 0.0, lift - 2.1),
            Vec3::new(0.5, 4.6, 4.0),
            flat,
            STONE,
            Kind::Fixed,
            colors::LOG,
        );
        let tip = (lift / (half + past)).asin();
        let turn = Quat::from_rotation_y(-tip);
        let board = b.block(
            Vec3::new(pivot, 0.0, lift) + turn * Vec3::new(-past, 0.0, 0.06),
            Vec3::new(2.0 * half, 5.2, 0.16),
            turn,
            LIGHT,
            Kind::Loose,
            colors::SEESAW,
        );
        b.hinge(post, board, Vec3::new(pivot, 0.0, lift), Vec3::Y, None);
        let _ = third;

        // 5. A pyramid of crates in the way, the ramp up to the ledge, and the goal island
        // beyond a gap, a little lower, with two more rollers on it.
        let side = 0.7;
        for row in 0..4 {
            for col in 0..4 - row {
                let y = (col as f32 - (3 - row) as f32 / 2.0) * (side + 0.04);
                let at = Vec3::new(57.5, y, side / 2.0 + row as f32 * side);
                b.block(
                    at,
                    Vec3::splat(side),
                    flat,
                    CRATE,
                    Kind::Breakable,
                    colors::CRATE,
                );
            }
        }
        let top = 1.4;
        b.ramp(Vec3::new(60.0, 0.0, 0.0), 5.0, top, 7.0);
        b.ground(65.0, 71.0, 8.0, top);
        b.ground(73.0, 86.0, 12.0, 0.4);

        Room {
            props: b.props,
            things: Things::default(),
            ground: None,
            pen: None,
            enemies,
            checkpoints: vec![
                Vec3::ZERO,
                Vec3::new(33.5, 0.0, 0.0),
                Vec3::new(55.0, 0.0, 0.0),
                Vec3::new(67.0, 0.0, top),
            ],
            goal: Some((Vec3::new(80.5, 0.0, 0.4), 2.2)),
            floor: -8.0,
        }
    }
}
