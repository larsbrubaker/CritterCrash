//! The yard: one open island of things that come apart (`bolts`), with a rail round it, for a round
//! against the clock (`round`). It first had neither: Lars found it dull with nothing to win.
//!
//! The spider starts in the middle facing +x. Round it: a pyramid of crates straight ahead; a tower
//! that leans away on two bolts, with crates where it will land; logs held on a ramp by a bolted
//! gate, which roll across the yard; a row of dominoes that ends at that gate; a heavy weight hung
//! over a pile of crates, its cable tied to a bolt low on the frame; a shed bolted at its corners;
//! and a brick wall. What is brought down stands again once the spider is somewhere else.

use box3d_rust::world::World;
use box3d_rust::BodyId;
use glam::{Quat, Vec2, Vec3};

use crate::b3::Stuff;
use crate::bolts::{Form, Make, Site, Things};
use crate::room::{colors, Builder, Room};

/// Light enough for the spider to knock about, heavy enough to fall like something.
const fn stuff(density: f32, friction: f32) -> Stuff {
    Stuff {
        density,
        friction,
        restitution: 0.05,
    }
}

const PANEL: u32 = 0x5fc9f0;
const PANEL_DARK: u32 = 0x3fa6dd;
const ROOF: u32 = 0xff8f5a;
const WOOD: u32 = 0xc98a5a;
const DOMINOES: [u32; 2] = [0xfff3d6, 0xb59cff];

/// Seconds small and big pieces lie about before they burst.
const SMALL: f32 = 2.5;
const BIG: f32 = 6.0;

fn piece(size: Vec3, density: f32, color: u32, lasts: f32) -> Make {
    Make {
        form: Form::Box,
        size,
        turn: Quat::IDENTITY,
        stuff: stuff(density, 0.55),
        color,
        lasts: Some(lasts),
    }
}

fn frame(size: Vec3, color: u32) -> Make {
    Make {
        lasts: None,
        ..piece(size, 100.0, color, 0.0)
    }
}

/// A pyramid of crates `rows` high across y, `side` metres each, at `at`.
fn heap(s: &mut Site, at: Vec3, rows: usize, side: f32) {
    for row in 0..rows {
        for col in 0..rows - row {
            let y = (col as f32 - (rows - 1 - row) as f32 / 2.0) * (side + 0.04);
            let z = side / 2.0 + row as f32 * side;
            s.part(
                at + Vec3::new(0.0, y, z),
                piece(Vec3::splat(side), 14.0, colors::CRATE, SMALL),
            );
        }
    }
}

fn pyramid(s: &mut Site) {
    heap(s, Vec3::ZERO, 5, 0.75);
}

fn landing(s: &mut Site) {
    heap(s, Vec3::new(0.0, 0.0, 0.0), 3, 0.75);
    heap(s, Vec3::new(1.2, 0.3, 0.0), 2, 0.75);
}

/// Six blocks in one leaning column, bolted to the ground on the near side.
fn tower(s: &mut Site) {
    let lean = Quat::from_rotation_y(0.32);
    let (wide, high) = (1.5, 1.15);
    let mut last = None;
    for k in 0..6 {
        let up = 0.3 + (k as f32 + 0.5) * high;
        let size = Vec3::new(wide - 0.06 * k as f32, wide - 0.06 * k as f32, high - 0.03);
        let at = lean * Vec3::new(0.0, 0.0, up);
        let color = if k == 5 {
            ROOF
        } else {
            [PANEL, PANEL_DARK][k % 2]
        };
        let block = s.part(
            at,
            Make {
                turn: lean,
                ..piece(size, 30.0, color, BIG)
            },
        );
        match last {
            None => {
                for y in [-0.42f32, 0.42] {
                    let bolt = s.bolt(
                        block,
                        lean * Vec3::new(-wide / 2.0 - 0.1, y, 0.65),
                        -Vec3::X,
                        7000.0,
                    );
                    s.join(None, block, Vec3::new(-0.5, y, 0.24), Some(bolt));
                }
            }
            Some(below) => s.join(
                Some(below),
                block,
                lean * Vec3::new(0.0, 0.0, up - high / 2.0),
                None,
            ),
        }
        last = Some(block);
    }
}

/// Logs on a ramp that slopes toward -y, held by a gate on two bolts.
fn logs(s: &mut Site) {
    let slope = 0.3f32;
    let tilt = Quat::from_rotation_x(slope);
    // The ramp starts a little behind the gate, clear of it.
    let (length, thick) = (5.0, 0.25);
    let along = |d: f32, up: f32| tilt * Vec3::new(0.0, d, up) + Vec3::Z * 0.15;
    s.part(
        along(0.4 + length / 2.0, -thick / 2.0),
        Make {
            turn: tilt,
            ..frame(Vec3::new(3.6, length, thick), colors::SLOPE)
        },
    );
    for x in [-1.5f32, 1.5] {
        s.part(
            Vec3::new(x, length * 0.85, 0.55),
            frame(Vec3::new(0.3, 0.3, 1.1), colors::LOG),
        );
    }
    let r = 0.45;
    for k in 0..4 {
        s.part(
            along(0.47 + r + k as f32 * (2.0 * r + 0.02), r + 0.01),
            Make {
                form: Form::Log,
                size: Vec3::new(2.0 * r, 2.0 * r, 3.2),
                turn: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                stuff: stuff(22.0, 0.7),
                color: WOOD,
                lasts: Some(BIG),
            },
        );
    }
    let gate = s.part(
        Vec3::new(0.0, 0.15, 0.6),
        piece(Vec3::new(3.9, 0.22, 1.1), 14.0, colors::STEEL, BIG),
    );
    for x in [-1.5f32, 1.5] {
        let bolt = s.bolt(gate, Vec3::new(x, -0.06, 0.6), -Vec3::Y, 2000.0);
        s.join(None, gate, Vec3::new(x, 0.15, 0.1), Some(bolt));
    }
}

/// A row of tall slabs running along +x.
fn dominoes(s: &mut Site) {
    for k in 0..9 {
        let size = Vec3::new(0.32, 1.5, 2.3);
        s.part(
            Vec3::new(-5.2 + 1.3 * k as f32, 0.0, size.z / 2.0),
            piece(size, 24.0, DOMINOES[k % 2], BIG),
        );
    }
}

/// A weight on a cable over a pile of crates; the cable is tied to a bolt low on the frame.
fn weight(s: &mut Site) {
    let high = 5.4;
    let post = s.part(
        Vec3::new(-3.4, 0.0, high / 2.0),
        frame(Vec3::new(0.45, 0.45, high), colors::STEEL),
    );
    let beam = s.part(
        Vec3::new(-1.4, 0.0, high + 0.2),
        frame(Vec3::new(4.6, 0.45, 0.4), colors::STEEL),
    );
    let block = s.part(
        Vec3::new(0.4, 0.0, 3.7),
        piece(Vec3::new(1.7, 1.7, 1.3), 45.0, ROOF, BIG),
    );
    let bolt = s.bolt(post, Vec3::new(-3.4, 0.33, 0.65), Vec3::Y, 5000.0);
    s.join(Some(beam), block, Vec3::new(0.4, 0.0, high), Some(bolt));
    s.cable(
        bolt,
        &[
            Vec3::new(-3.4, 0.33, 0.65),
            Vec3::new(-3.4, 0.33, high + 0.45),
            Vec3::new(0.4, 0.0, high + 0.45),
            Vec3::new(0.4, 0.0, 4.3),
        ],
    );
    for row in 0..2 {
        for k in 0..4 {
            let at = Vec3::new(
                (k % 2) as f32 * 0.8,
                (k / 2) as f32 * 0.8 - 0.4,
                0.375 + 0.75 * row as f32,
            );
            s.part(at, piece(Vec3::splat(0.75), 14.0, colors::CRATE, SMALL));
        }
    }
}

/// Four walls bolted to the ground at the corners, and a roof lying on them.
fn shed(s: &mut Site) {
    let (half, high, thick) = (1.7f32, 2.1, 0.22);
    for (k, side) in [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y].iter().enumerate() {
        let size = if side.x == 0.0 {
            Vec3::new(2.0 * half - thick - 0.05, thick, high)
        } else {
            Vec3::new(thick, 2.0 * half + thick, high)
        };
        let wall = s.part(
            *side * half + Vec3::Z * (high / 2.0 + 0.02),
            piece(size, 13.0, [PANEL, PANEL_DARK][k % 2], BIG),
        );
        let bolt = s.bolt(
            wall,
            *side * (half + thick / 2.0 + 0.06) + Vec3::Z * 0.7,
            *side,
            3000.0,
        );
        s.join(None, wall, *side * half, Some(bolt));
    }
    s.part(
        Vec3::Z * (high + 0.2),
        piece(Vec3::new(4.4, 4.4, 0.3), 9.0, ROOF, BIG),
    );
}

/// Bricks five rows high, every other row starting and ending with a half.
fn wall(s: &mut Site) {
    let (long, high, wide) = (1.0f32, 0.5, 5.0f32);
    for row in 0..5 {
        let first = if row % 2 == 0 { long } else { long / 2.0 };
        let (mut from, mut length, mut col) = (0.0f32, first, 0);
        while from < wide - 0.01 {
            length = length.min(wide - from);
            s.part(
                Vec3::new(
                    0.0,
                    from + length / 2.0 - wide / 2.0,
                    high / 2.0 + row as f32 * high,
                ),
                piece(
                    Vec3::new(0.5, length - 0.01, high),
                    9.0,
                    colors::BRICKS[(row + col) % 2],
                    SMALL,
                ),
            );
            from += length;
            length = long;
            col += 1;
        }
    }
}

/// Builds the yard's world.
pub fn build(world: &mut World) -> Room {
    let mut b = Builder::new(world);
    let ground = b.ground(-21.0, 25.0, 36.0, 0.0);
    b.rail(-21.0, 25.0, 36.0);
    let props = b.finish();
    let mut things = Things::default();
    let at = |x: f32, y: f32| Vec3::new(x, y, 0.0);
    let mut add = |name, middle, reach, plan: fn(&mut Site)| {
        things.add(world, ground, name, middle, reach, plan);
    };
    add("CRATES", at(8.0, 0.0), 4.0, pyramid);
    add("TOWER", at(13.0, -8.0), 5.0, tower);
    add("CRATES", at(19.0, -8.0), 4.0, landing);
    add("LOGS", at(11.0, 9.0), 6.5, logs);
    add("DOMINOES", at(2.3, 9.2), 8.0, dominoes);
    add("WEIGHT", at(1.0, -11.0), 6.0, weight);
    add("SHED", at(-11.0, -7.0), 5.0, shed);
    add("WALL", at(-10.0, 4.0), 5.0, wall);
    Room {
        props,
        things,
        ground: Some(ground),
        pen: Some((Vec2::new(-20.5, -17.5), Vec2::new(24.5, 17.5))),
        enemies: Vec::new(),
        checkpoints: vec![Vec3::ZERO],
        goal: None,
        floor: -8.0,
    }
}

/// What stands on the deck of a brawl that reaches `half` either way of its middle: walls to hide
/// behind and crates to throw, clear of where the critters start.
pub(crate) fn for_a_brawl(things: &mut Things, world: &mut World, ground: BodyId, half: [f32; 2]) {
    let [up, across] = half;
    let at = |x: f32, y: f32| Vec3::new(up * x, across * y, 0.0);
    let mut add = |name, middle, reach, plan: fn(&mut Site)| {
        things.add(world, ground, name, middle, reach, plan);
    };
    add("WALL", at(0.62, -0.55), 4.0, wall);
    add("WALL", at(-0.62, 0.55), 4.0, wall);
    add("CRATES", at(0.6, 0.55), 3.0, landing);
    add("CRATES", at(-0.6, -0.55), 3.0, landing);
}
