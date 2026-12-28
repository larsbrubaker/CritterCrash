//! The spider as it is drawn (Docs/PROTO_PHYSICS.md, "Our spider"): a hex nut with a face.
//!
//! - The hull: a white hexagonal prism on a trim band in its own colour (`COATS`) and a dark belly, a pale deck on
//!   top, an engine dome at the back between two raked fins, a thruster on the rear face that
//!   burns brighter and longer the faster it runs (and longest in a dash's burn), and an aerial that leans back with speed.
//! - The face, on a dark visor on the deck's front where the play camera sees it: two cyan eyes
//!   whose shape is its mood (`Mood`), and that blink.
//! - Six legs: a coloured shoulder, a dark coxa, a white femur and tibia with a coloured knee,
//!   and a round coloured boot with a dark ankle.

use gfg_scene::{srgb, Instance, Shape};
use glam::{Quat, Vec3};

use crate::critter::Critter;
use crate::lab::Lab;
use crate::look::placed;
use crate::moves::Trick;

const WHITE: u32 = 0xfbfcff;
const DECK: u32 = 0xdfe6f5;
const DARK: u32 = 0x2b2f3a;
const VISOR: u32 = 0x141a2c;
const CYAN: u32 = 0x38e8ff;
/// Each critter's own colour, by its seat: coral, blue, gold and violet, which stay apart for most
/// who cannot tell red from green, and none of which is the ground's.
pub const COATS: [u32; 4] = [0xff6b6b, 0x2f6bff, 0xffb01f, 0x9a4dff];

/// What the eyes say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Round eyes.
    Calm,
    /// Slanted slits: running, or rearing to strike.
    Fierce,
    /// Wide eyes: off the ground.
    Wide,
    /// Two arcs (^ ^): after a slam, and at the goal.
    Happy,
    /// Screwed shut (> <): just struck hard.
    Ouch,
    /// Shut: a blink.
    Blink,
}

/// The spider's mood now.
pub fn mood(lab: &Lab, c: &Critter) -> Mood {
    let feet = c.controller.feet_down().iter().filter(|d| **d).count();
    if lab.run.finished.is_some() {
        return Mood::Happy;
    }
    let struck = match lab.brawl {
        Some(_) => c.is_reeling(lab.time()),
        None => lab.shake() > 0.35,
    };
    if struck {
        return Mood::Ouch;
    }
    let won = lab.brawl.as_ref().and_then(|b| b.winner);
    if won == Some(c.seat) {
        return Mood::Happy;
    }
    match c.last_trick.map(|(trick, at)| (trick, lab.time() - at)) {
        Some((Trick::Slam, ago)) if ago < 1.2 => return Mood::Happy,
        Some((Trick::Rear | Trick::Dash, ago)) if ago < 0.6 => return Mood::Fierce,
        _ => {}
    }
    if feet == 0 {
        Mood::Wide
    } else if c.going(&lab.world).length() > lab.tuning.drive.walk_speed * 1.1 {
        Mood::Fierce
    } else if lab.time() % 3.4 < 0.12 {
        Mood::Blink
    } else {
        Mood::Calm
    }
}

/// A glowing mark of the face.
fn lit(model: glam::Mat4) -> Instance {
    Instance::new(Shape::Box, model, srgb(CYAN))
        .glowing(1.0)
        .without_outline()
}

/// Adds one of the critters to the scene's instances.
pub fn draw(lab: &Lab, c: &Critter, out: &mut Vec<Instance>) {
    let t = &lab.tuning;
    let coat = COATS[c.seat % COATS.len()];
    let hull = c.rig.hull_pose(&lab.world);
    let (r, th) = (t.body.radius, t.body.thickness);
    let on_hull = |local: Vec3, size: Vec3| placed(hull.apply(local), hull.turn, size);
    let turned =
        |local: Vec3, turn: Quat, size: Vec3| placed(hull.apply(local), hull.turn * turn, size);
    let hex = |z: f32, across: f32, thick: f32, color: u32| {
        Instance::new(
            Shape::HexPrism,
            on_hull(Vec3::Z * z, Vec3::new(across, across, thick)),
            srgb(color),
        )
    };
    out.push(hex(0.0, 2.0 * r, th, WHITE));
    out.push(hex(-th * 0.42, 2.12 * r, th * 0.22, coat));
    out.push(hex(-th * 0.68, 1.5 * r, th * 0.3, DARK));
    out.push(hex(th * 0.56, 1.45 * r, th * 0.16, DECK));

    // The engine dome and its fins.
    let top = th * 0.64;
    out.push(Instance::new(
        Shape::Dome,
        on_hull(
            Vec3::new(-0.3 * r, 0.0, top),
            Vec3::new(0.85 * r, 0.85 * r, 0.6 * th),
        ),
        srgb(WHITE),
    ));
    for side in [-1.0f32, 1.0] {
        let lean = Quat::from_rotation_x(-side * 0.4) * Quat::from_rotation_y(0.55);
        out.push(Instance::new(
            Shape::Box,
            turned(
                Vec3::new(-0.62 * r, side * 0.5 * r, top + 0.2),
                lean,
                Vec3::new(0.62 * r, 0.07, 0.34),
            ),
            srgb(WHITE),
        ));
        out.push(Instance::new(
            Shape::Box,
            turned(
                Vec3::new(-0.86 * r, side * 0.56 * r, top + 0.36),
                lean,
                Vec3::new(0.22 * r, 0.09, 0.2),
            ),
            srgb(coat),
        ));
    }

    // The thruster: brighter and longer with speed.
    let face = r * 3f32.sqrt() / 2.0;
    let run = (c.forward_speed(&lab.world) / t.moves.gear_speed).clamp(0.0, 1.0);
    let burn = run.max(c.burn * 1.6);
    out.push(
        Instance::new(
            Shape::Box,
            on_hull(
                Vec3::new(-face - 0.03, 0.0, 0.0),
                Vec3::new(0.08, 0.8 * r, 0.42 * th),
            ),
            srgb(CYAN),
        )
        .glowing(0.5 + 0.5 * burn),
    );
    if burn > 0.25 {
        let flicker = 1.0 + 0.15 * (lab.time() * 47.0).sin();
        let long = (0.3 + 1.6 * burn) * flicker;
        out.push(
            Instance::new(
                Shape::Sphere,
                on_hull(
                    Vec3::new(-face - long / 2.0, 0.0, 0.0),
                    Vec3::new(long, 0.5 * r, 0.3 * th),
                ),
                srgb(0xbdf6ff),
            )
            .glowing(1.0)
            .without_outline(),
        );
    }

    // The aerial, leaning back with speed.
    let lean = Quat::from_rotation_y(-0.25 - 0.5 * run + 0.06 * (lab.time() * 5.0).sin());
    let root = Vec3::new(-0.1 * r, -0.55 * r, top);
    out.push(Instance::new(
        Shape::Cylinder,
        turned(
            root + lean * Vec3::Z * 0.45,
            lean,
            Vec3::new(0.05, 0.05, 0.9),
        ),
        srgb(DARK),
    ));
    out.push(
        Instance::new(
            Shape::Sphere,
            on_hull(root + lean * Vec3::Z * 0.92, Vec3::splat(0.16)),
            srgb(coat),
        )
        .glowing(0.8),
    );

    // The face: a visor on the deck's front and down the front face, and the eyes.
    let deck = th * 0.64 + 0.012;
    let eye_x = 0.56 * r;
    out.push(Instance::new(
        Shape::Box,
        on_hull(
            Vec3::new(eye_x, 0.0, deck),
            Vec3::new(0.46 * r, 1.02 * r, 0.03),
        ),
        srgb(VISOR),
    ));
    out.push(Instance::new(
        Shape::Box,
        on_hull(
            Vec3::new(face + 0.02, 0.0, 0.03),
            Vec3::new(0.06, 0.95 * r, 0.6 * th),
        ),
        srgb(VISOR),
    ));
    let z = deck + 0.022;
    let stroke = |x: f32, y: f32, angle: f32, long: f32, wide: f32| {
        lit(turned(
            Vec3::new(x, y, z),
            Quat::from_rotation_z(angle),
            Vec3::new(wide, long, 0.02),
        ))
    };
    for side in [-1.0f32, 1.0] {
        let y = side * 0.25 * r;
        match mood(lab, c) {
            Mood::Calm | Mood::Wide => {
                let d = if mood(lab, c) == Mood::Wide {
                    0.34
                } else {
                    0.25
                } * r;
                out.push(
                    Instance::new(
                        Shape::Cylinder,
                        on_hull(Vec3::new(eye_x, y, z), Vec3::new(d, d, 0.02)),
                        srgb(CYAN),
                    )
                    .glowing(1.0)
                    .without_outline(),
                );
            }
            Mood::Blink => out.push(stroke(eye_x, y, 0.0, 0.26 * r, 0.035)),
            Mood::Fierce => out.push(stroke(eye_x, y, -side * 0.45, 0.32 * r, 0.085)),
            Mood::Happy => {
                for half in [-1.0f32, 1.0] {
                    let at = y + half * 0.075 * r;
                    out.push(stroke(eye_x, at, half * 0.7, 0.2 * r, 0.06));
                }
            }
            Mood::Ouch => {
                for half in [-1.0f32, 1.0] {
                    let x = eye_x + half * 0.05 * r;
                    out.push(stroke(x, y, -side * half * 0.5, 0.24 * r, 0.055));
                }
            }
        }
        // A coral cheek beside each eye.
        out.push(
            Instance::new(
                Shape::Box,
                on_hull(
                    Vec3::new(eye_x - 0.13 * r, side * 0.43 * r, z),
                    Vec3::new(0.07 * r, 0.1 * r, 0.02),
                ),
                srgb(coat),
            )
            .glowing(0.6)
            .without_outline(),
        );
    }

    legs(lab, c, coat, out);
}

fn legs(lab: &Lab, c: &Critter, coat: u32, out: &mut Vec<Instance>) {
    let t = &lab.tuning;
    let lengths = [t.leg.coxa, t.leg.femur, t.leg.tibia];
    let thick = [2.8, 2.5, 1.9].map(|k| k * t.leg.thickness);
    let colors = [DARK, WHITE, WHITE];
    let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let ball = |at: Vec3, size: f32, color: u32| {
        Instance::new(
            Shape::Sphere,
            placed(at, Quat::IDENTITY, Vec3::splat(size)),
            srgb(color),
        )
    };
    for links in c.rig.link_poses(&lab.world) {
        for (k, p) in links.iter().enumerate() {
            let len = lengths[k];
            out.push(Instance::new(
                Shape::Cylinder,
                placed(
                    p.apply(Vec3::X * (len / 2.0)),
                    p.turn * along_x,
                    Vec3::new(thick[k], thick[k], len),
                ),
                srgb(colors[k]),
            ));
        }
        out.push(ball(links[0].at, thick[0] * 1.7, coat));
        out.push(ball(links[1].at, thick[1] * 1.35, DARK));
        out.push(ball(links[2].at, thick[2] * 1.9, coat));
        let tibia = &links[2];
        let boot = tibia.apply(Vec3::X * t.leg.tibia);
        out.push(Instance::new(
            Shape::Cylinder,
            placed(
                tibia.apply(Vec3::X * (t.leg.tibia - t.leg.foot * 1.1)),
                tibia.turn * along_x,
                Vec3::new(thick[2] * 1.7, thick[2] * 1.7, 0.1),
            ),
            srgb(DARK),
        ));
        out.push(ball(boot, 2.2 * t.leg.foot, coat));
    }
}
