//! The frame's scene, drawn in the cel style with outlines (`gfg_scene::Style::Cel`, set on the
//! renderer by `view`): the ground as tiles around the spider, every piece of the room, and the
//! spider itself (Docs/PROTO_PHYSICS.md, "Our spider"):
//!
//! - the hull: a white hexagonal prism on a coral trim band, with a pale deck and hatch on top;
//! - on its front face a dark visor with one cyan eye whose shape is its mood: round at rest,
//!   a narrow line at speed, wide while airborne, an arc (^) after a slam, flat when hunkered;
//! - six legs, each a dark coxa, a white femur and tibia with dark joints, and a round boot.

use gfg_scene::{srgb, Instance, Light, Scene, Shape};
use glam::{Mat4, Quat, Vec3};

use crate::lab::Lab;
use crate::moves::Trick;
use crate::rig::Pose;

const WHITE: u32 = 0xf4f6fa;
const DECK: u32 = 0xd9dee8;
const CORAL: u32 = 0xff6b6b;
const DARK: u32 = 0x2b2f3a;
const VISOR: u32 = 0x1a1f2e;
const CYAN: u32 = 0x38e8ff;
const SKY: u32 = 0x8ec5ff;

/// A shape filling `size`, centred at `at`, turned by `turn`.
fn placed(at: Vec3, turn: Quat, size: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(size, turn, at)
}

/// The eye's look now: its height, and whether it is the happy arc.
fn mood(lab: &Lab) -> (f32, bool) {
    let feet = lab.controller.feet_down().iter().filter(|d| **d).count();
    match lab.last_trick() {
        Some((Trick::Slam, ago)) if ago < 1.2 => return (0.0, true),
        Some((Trick::Hunker, ago)) if ago < 0.1 => return (0.04, false),
        _ => {}
    }
    if feet == 0 {
        (0.3, false)
    } else if lab.forward_speed() > lab.tuning.drive.walk_speed * 0.9 {
        (0.05, false)
    } else {
        (0.17, false)
    }
}

fn spider(lab: &Lab, out: &mut Vec<Instance>) {
    let t = &lab.tuning;
    let hull = lab.rig.hull_pose(&lab.world);
    let (r, th) = (t.body.radius, t.body.thickness);
    let on_hull = |local: Vec3, size: Vec3| placed(hull.apply(local), hull.turn, size);
    out.push(Instance::new(
        Shape::HexPrism,
        on_hull(Vec3::ZERO, Vec3::new(2.0 * r, 2.0 * r, th)),
        srgb(WHITE),
    ));
    out.push(Instance::new(
        Shape::HexPrism,
        on_hull(
            Vec3::Z * (-th * 0.42),
            Vec3::new(2.1 * r, 2.1 * r, th * 0.2),
        ),
        srgb(CORAL),
    ));
    out.push(Instance::new(
        Shape::HexPrism,
        on_hull(
            Vec3::Z * (th * 0.55),
            Vec3::new(1.4 * r, 1.4 * r, th * 0.18),
        ),
        srgb(DECK),
    ));
    out.push(Instance::new(
        Shape::Dome,
        on_hull(
            Vec3::new(-0.15 * r, 0.0, th * 0.62),
            Vec3::new(0.6 * r, 0.6 * r, 0.3 * th),
        ),
        srgb(DECK),
    ));
    // The visor on the front face (a flat face along +x, √3/2 r out) and its eye.
    let face = r * 3f32.sqrt() / 2.0;
    out.push(Instance::new(
        Shape::Box,
        on_hull(
            Vec3::new(face + 0.02, 0.0, 0.02),
            Vec3::new(0.06, 0.95 * r, 0.62 * th),
        ),
        srgb(VISOR),
    ));
    // The eye, on the top of the front edge where the play camera sees it: a cyan slit whose
    // depth is the mood (`mood`), on a dark visor plate.
    let (open, happy) = mood(lab);
    let top = th / 2.0 + 0.015;
    let eye_x = 0.62 * r;
    out.push(Instance::new(
        Shape::Box,
        on_hull(
            Vec3::new(eye_x, 0.0, top),
            Vec3::new(0.32 * r, 0.9 * r, 0.03),
        ),
        srgb(VISOR),
    ));
    if happy {
        for side in [-1.0f32, 1.0] {
            let tilt = Quat::from_rotation_z(side * 0.55);
            out.push(
                Instance::new(
                    Shape::Box,
                    placed(
                        hull.apply(Vec3::new(eye_x + 0.03, side * 0.13 * r, top + 0.02)),
                        hull.turn * tilt,
                        Vec3::new(0.05, 0.3 * r, 0.03),
                    ),
                    srgb(CYAN),
                )
                .glowing(1.0)
                .without_outline(),
            );
        }
    } else {
        out.push(
            Instance::new(
                Shape::Box,
                on_hull(
                    Vec3::new(eye_x, 0.0, top + 0.02),
                    Vec3::new(open, 0.62 * r, 0.03),
                ),
                srgb(CYAN),
            )
            .glowing(1.0)
            .without_outline(),
        );
    }

    // The legs.
    let lengths = [t.leg.coxa, t.leg.femur, t.leg.tibia];
    let thick = [2.6, 2.2, 1.8].map(|k| k * t.leg.thickness);
    let colors = [DARK, WHITE, WHITE];
    let along_x = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    for links in lab.rig.link_poses(&lab.world) {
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
            if k > 0 {
                out.push(Instance::new(
                    Shape::Sphere,
                    placed(p.at, p.turn, Vec3::splat(thick[k] * 1.5)),
                    srgb(DARK),
                ));
            }
        }
        let tibia: &Pose = &links[2];
        out.push(Instance::new(
            Shape::Sphere,
            placed(
                tibia.apply(Vec3::X * t.leg.tibia),
                tibia.turn,
                Vec3::splat(2.0 * t.leg.foot),
            ),
            srgb(CORAL),
        ));
    }
}

/// The scene for a picture `aspect` wide per unit high.
pub fn scene(lab: &Lab, _aspect: f32) -> Scene {
    let hull = lab.rig.hull_pose(&lab.world);
    let camera = lab.follow.camera(&lab.tuning.camera, hull.at);
    let mut instances = Vec::new();

    // Ground tiles near the spider.
    let tile = 4.0f32;
    let reach = (lab.follow.distance() * 2.2).max(30.0);
    let half = lab.room.ground_half;
    let (cx, cy) = ((hull.at.x / tile).round(), (hull.at.y / tile).round());
    let n = (reach / tile).ceil() as i32;
    for i in -n..=n {
        for j in -n..=n {
            let (x, y) = ((cx + i as f32) * tile, (cy + j as f32) * tile);
            if x.abs() > half - tile / 2.0 || y.abs() > half - tile / 2.0 {
                continue;
            }
            let color = crate::room::colors::GROUND
                [((cx as i32 + i + cy as i32 + j).rem_euclid(2)) as usize];
            instances.push(
                Instance::new(
                    Shape::Box,
                    placed(
                        Vec3::new(x, y, -0.05),
                        Quat::IDENTITY,
                        Vec3::new(tile, tile, 0.1),
                    ),
                    srgb(color),
                )
                .without_outline(),
            );
        }
    }
    instances.push(
        Instance::new(
            Shape::Cylinder,
            placed(
                Vec3::new(0.0, 0.0, 0.01),
                Quat::IDENTITY,
                Vec3::new(4.0, 4.0, 0.02),
            ),
            srgb(crate::room::colors::PAD),
        )
        .without_outline(),
    );

    for prop in &lab.room.props {
        let p = Pose::of(&lab.world, prop.body);
        instances.push(Instance::new(
            Shape::Box,
            placed(p.at, p.turn, prop.size),
            srgb(prop.color),
        ));
    }
    spider(lab, &mut instances);

    Scene {
        camera,
        light: Light {
            sun_direction: Vec3::new(0.4, 0.3, 1.0),
            sun: srgb(0xfff2dc) * 1.25,
            sky: srgb(0xa9cdf5),
            ground: srgb(0x7d8f7a),
        },
        background: srgb(SKY),
        instances,
    }
}
