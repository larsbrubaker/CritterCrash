//! The frame's scene, drawn in the cel style with outlines (`gfg_scene::Style::Cel`, set on the
//! renderer by `view`): the course's islands with their tiled tops over a sea of cloud, every
//! loose piece, the rollers, the checkpoints and the goal, the frame's effects (`effects`), and
//! the spider itself (`spider`, Docs/PROTO_PHYSICS.md, "Our spider").
//!
//! Nothing here casts a shadow, so the spider and the rollers each get a dark blob on the
//! ground under them, which also shows how high a jump is.

use gfg_scene::{srgb, Camera, Instance, Light, Scene, Shape};
use glam::{Mat4, Quat, Vec3};

use crate::bolts::Form;
use crate::critter::Critter;
use crate::lab::Lab;
use crate::rig::Pose;
use crate::room::{colors, Kind};
use crate::spider;

const SKY: u32 = 0x6fc3ff;
const CLOUD: u32 = 0xffffff;
const SHADE: u32 = 0x4d7f86;

/// A shape filling `size`, centred at `at`, turned by `turn`.
pub fn placed(at: Vec3, turn: Quat, size: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(size, turn, at)
}

/// A flat disc lying on the ground at `at`.
fn disc(at: Vec3, radius: f32, color: u32) -> Instance {
    Instance::new(
        Shape::Cylinder,
        placed(
            at,
            Quat::IDENTITY,
            Vec3::new(2.0 * radius, 2.0 * radius, 0.02),
        ),
        srgb(color),
    )
    .without_outline()
}

/// A number in 0..1 from a whole number, the same every time.
fn scatter(n: u32) -> f32 {
    let x = n.wrapping_mul(2_654_435_761).rotate_left(13) ^ 0x9e37_79b9;
    (x.wrapping_mul(2_246_822_519) >> 8) as f32 / (1u32 << 24) as f32
}

/// The clouds below the course: flattened balls, drifting slowly along it.
fn clouds(lab: &Lab, out: &mut Vec<Instance>) {
    for n in 0..30u32 {
        let drift = (lab.time() * 0.25 + scatter(n * 7) * 160.0) % 160.0;
        let at = Vec3::new(
            -40.0 + drift,
            -55.0 + scatter(n * 7 + 1) * 110.0,
            -22.0 - scatter(n * 7 + 2) * 20.0,
        );
        let size = 9.0 + scatter(n * 7 + 3) * 14.0;
        out.push(
            Instance::new(
                Shape::Sphere,
                placed(at, Quat::IDENTITY, Vec3::new(size * 1.6, size, size * 0.45)),
                srgb(CLOUD),
            )
            .glowing(0.4)
            .without_outline(),
        );
    }
}

/// The course's pieces. A ground piece's top is tiled, near the camera only.
fn course(lab: &Lab, centre: Vec3, reach: f32, out: &mut Vec<Instance>) {
    let tile = 2.0f32;
    for prop in lab.room.props.iter().filter(|p| !p.gone) {
        let p = Pose::of(&lab.world, prop.body);
        out.push(Instance::new(
            Shape::Box,
            placed(p.at, p.turn, prop.size),
            srgb(prop.color),
        ));
        if prop.kind != Kind::Ground {
            continue;
        }
        let top = p.at.z + prop.size.z / 2.0;
        let (lo, hi) = (
            p.at.truncate() - prop.size.truncate() / 2.0,
            p.at.truncate() + prop.size.truncate() / 2.0,
        );
        let from = lo.max(centre.truncate() - reach);
        let to = hi.min(centre.truncate() + reach);
        let (i0, i1) = ((from.x / tile).floor() as i32, (to.x / tile).ceil() as i32);
        let (j0, j1) = ((from.y / tile).floor() as i32, (to.y / tile).ceil() as i32);
        for i in i0..i1 {
            for j in j0..j1 {
                // Each tile is cut to the ground it lies on, a little in from its edge.
                let a = glam::Vec2::new(i as f32 * tile, j as f32 * tile).max(lo + 0.08);
                let b =
                    glam::Vec2::new((i + 1) as f32 * tile, (j + 1) as f32 * tile).min(hi - 0.08);
                if b.x - a.x < 0.05 || b.y - a.y < 0.05 {
                    continue;
                }
                let color = colors::TILES[(i + j).rem_euclid(2) as usize];
                out.push(
                    Instance::new(
                        Shape::Box,
                        placed(
                            ((a + b) / 2.0).extend(top + 0.005),
                            Quat::IDENTITY,
                            (b - a).extend(0.03),
                        ),
                        srgb(color),
                    )
                    .without_outline(),
                );
            }
        }
    }
}

/// A rod from `a` to `b`, `thick` across.
fn rod(a: Vec3, b: Vec3, thick: f32, color: u32) -> Instance {
    let along = b - a;
    Instance::new(
        Shape::Cylinder,
        placed(
            (a + b) / 2.0,
            Quat::from_rotation_arc(Vec3::Z, along.normalize_or(Vec3::Z)),
            Vec3::new(thick, thick, along.length()),
        ),
        srgb(color),
    )
}

/// The things that come apart: their parts, the cables that still hold, and the gold bolts, which
/// swell and shine a little so the eye finds them.
fn things(lab: &Lab, out: &mut Vec<Instance>) {
    let beat = 1.0 + 0.07 * (lab.time() * 5.0).sin();
    let head = 2.0 * lab.tuning.bolts.radius * beat;
    for thing in &lab.room.things.all {
        for part in thing.parts.iter().filter(|p| !p.gone) {
            let p = Pose::of(&lab.world, part.body);
            let shape = match part.form {
                Form::Box => Shape::Box,
                Form::Log => Shape::Cylinder,
            };
            out.push(Instance::new(
                shape,
                placed(p.at, p.turn, part.size),
                srgb(part.color),
            ));
        }
        for (_, points) in thing.cables.iter().filter(|c| !thing.bolts[c.0].popped) {
            for pair in points.windows(2) {
                out.push(rod(pair[0], pair[1], 0.12, 0x2b2f3a));
            }
        }
        for bolt in thing.bolts.iter().filter(|b| !b.popped) {
            let (at, facing) = thing.bolt_pose(&lab.world, bolt);
            let turn = Quat::from_rotation_arc(Vec3::Z, facing);
            out.push(
                Instance::new(
                    Shape::HexPrism,
                    placed(at, turn, Vec3::new(head, head, 0.26)),
                    srgb(colors::BOLT),
                )
                .glowing(0.45),
            );
            out.push(
                Instance::new(
                    Shape::Cylinder,
                    placed(
                        at + facing * 0.14,
                        turn,
                        Vec3::new(head * 0.45, head * 0.45, 0.06),
                    ),
                    srgb(0x8a5a1a),
                )
                .without_outline(),
            );
        }
    }
}

/// The rollers: a ball with a dark belt and two bright studs, so its rolling shows.
fn rollers(lab: &Lab, out: &mut Vec<Instance>) {
    for e in lab.room.enemies.iter().filter(|e| e.alive) {
        let p = Pose::of(&lab.world, e.body);
        let d = 2.0 * e.radius;
        out.push(Instance::new(
            Shape::Sphere,
            placed(p.at, p.turn, Vec3::splat(d)),
            srgb(colors::ROLLER),
        ));
        out.push(
            Instance::new(
                Shape::Cylinder,
                placed(p.at, p.turn, Vec3::new(d * 1.03, d * 1.03, d * 0.22)),
                srgb(0x2b2f3a),
            )
            .without_outline(),
        );
        for side in [-1.0f32, 1.0] {
            out.push(
                Instance::new(
                    Shape::Sphere,
                    placed(
                        p.apply(Vec3::Z * (side * e.radius * 0.92)),
                        p.turn,
                        Vec3::splat(d * 0.3),
                    ),
                    srgb(0xfff2a8),
                )
                .glowing(1.0)
                .without_outline(),
            );
        }
        if let Some(ground) = b3_ground(lab, p.at) {
            out.push(disc(ground + Vec3::Z * 0.03, e.radius * 0.9, SHADE));
        }
    }
}

/// The ground straight under `at`.
fn b3_ground(lab: &Lab, at: Vec3) -> Option<Vec3> {
    crate::b3::down(&lab.world, at + Vec3::Z * 0.2, 12.0)
}

/// The start pad, the checkpoints (a post with a pennant, lit once passed) and the goal (a
/// glowing pad under a turning ring of pillars and a hexagon).
fn marks(lab: &Lab, out: &mut Vec<Instance>) {
    out.push(disc(Vec3::new(0.0, 0.0, 0.03), 2.6, colors::PAD));
    for (i, cp) in lab.room.checkpoints.iter().enumerate().skip(1) {
        let passed = lab.run.checkpoint >= i;
        let color = if passed { colors::GOAL } else { 0x9aa6c2 };
        let glow = if passed { 1.0 } else { 0.0 };
        for side in [-1.0f32, 1.0] {
            let base = *cp + Vec3::new(0.0, side * 2.8, 0.0);
            out.push(Instance::new(
                Shape::Cylinder,
                placed(
                    base + Vec3::Z * 1.1,
                    Quat::IDENTITY,
                    Vec3::new(0.14, 0.14, 2.2),
                ),
                srgb(0x2b2f3a),
            ));
            out.push(
                Instance::new(
                    Shape::Box,
                    placed(
                        base + Vec3::new(0.0, -side * 0.45, 1.9),
                        Quat::IDENTITY,
                        Vec3::new(0.06, 0.8, 0.5),
                    ),
                    srgb(color),
                )
                .glowing(glow),
            );
        }
    }
    let Some((goal, radius)) = lab.room.goal else {
        return;
    };
    let done = lab.run.finished.is_some();
    out.push(disc(goal + Vec3::Z * 0.03, radius, colors::GOAL).glowing(0.8));
    let spin = lab.time() * if done { 3.0 } else { 0.8 };
    for k in 0..6 {
        let a = spin + k as f32 * std::f32::consts::TAU / 6.0;
        let at = goal + Vec3::new(a.cos(), a.sin(), 0.0) * radius;
        out.push(
            Instance::new(
                Shape::Cylinder,
                placed(
                    at + Vec3::Z * 1.6,
                    Quat::IDENTITY,
                    Vec3::new(0.16, 0.16, 3.2),
                ),
                srgb(colors::GOAL),
            )
            .glowing(1.0)
            .without_outline(),
        );
    }
    let bob = (lab.time() * 2.0).sin() * 0.2;
    out.push(
        Instance::new(
            Shape::HexPrism,
            placed(
                goal + Vec3::Z * (3.4 + bob),
                Quat::from_rotation_z(-spin) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                Vec3::new(1.5, 1.5, 0.35),
            ),
            srgb(colors::CRATE),
        )
        .glowing(0.5),
    );
}

/// An arrow on the ground by the spider: gold, at the nearest thing still bolted; or in a brawl one
/// player sees from their own seat, at the rival, in its colour.
fn pointer(lab: &Lab, hull: Vec3, out: &mut Vec<Instance>) {
    if lab.brawl.as_ref().is_some_and(|b| !b.over() && !b.shared) {
        let at = |c: &Critter| c.rig.hull_pose(&lab.world).at;
        let far = |c: &Critter| (at(c) - hull).truncate().length();
        let rivals = lab.critters().skip(1).filter(|c| at(c).z > 0.0);
        let nearest = rivals.min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(rival) = nearest.filter(|c| far(c) > 5.0) {
            let coat = spider::COATS[rival.seat % spider::COATS.len()];
            arrow(lab, hull, at(rival), coat, out);
        }
        return;
    }
    if lab.round.as_ref().is_none_or(|r| r.over()) {
        return;
    }
    let far = |at: Vec3| (at - hull).truncate().length();
    let things = lab.room.things.all.iter();
    let standing = things.filter(|t| !t.bolts.is_empty() && !t.is_down());
    let nearest = standing.min_by(|a, b| far(a.middle).total_cmp(&far(b.middle)));
    let Some(thing) = nearest else {
        return;
    };
    // Close by, the bolts themselves show the way.
    if far(thing.middle) < thing.reach + 2.0 {
        return;
    }
    arrow(lab, hull, thing.middle, colors::BOLT, out);
}

/// An arrow by `hull` that points at `to`.
fn arrow(lab: &Lab, hull: Vec3, to: Vec3, color: u32, out: &mut Vec<Instance>) {
    let Some(ground) = b3_ground(lab, hull) else {
        return;
    };
    let way = (to - hull).truncate().normalize_or_zero();
    let out_to = 3.3 + 0.15 * (lab.time() * 5.0).sin();
    let heading = way.y.atan2(way.x);
    let tip = (hull.truncate() + way * out_to).extend(ground.z + 0.08);
    // The shaft, then the head's two sides, each from the tip back.
    for (turn, long) in [(0.0, 1.1f32), (0.65, 0.75), (-0.65, 0.75)] {
        let turn = Quat::from_rotation_z(heading + turn);
        let at = tip - turn * Vec3::X * (long / 2.0);
        out.push(
            Instance::new(
                Shape::Box,
                placed(at, turn, Vec3::new(long, 0.22, 0.08)),
                srgb(color),
            )
            .glowing(0.7)
            .without_outline(),
        );
    }
}

/// While the shock wave charges, a ring of lights on the ground as far out as it will reach.
fn charge(lab: &Lab, c: &Critter, out: &mut Vec<Instance>) {
    let hull = c.rig.hull_pose(&lab.world).at;
    let Some(power) = c.moves.charge(&lab.tuning) else {
        return;
    };
    let Some(ground) = b3_ground(lab, hull) else {
        return;
    };
    let reach = lab.shock_reach(power);
    let full = power >= 1.0;
    let color = if full { colors::BOLT } else { colors::GOAL };
    let count = 26;
    for k in 0..count {
        let a = k as f32 / count as f32 * std::f32::consts::TAU + lab.time() * 1.5;
        let at = ground + Vec3::new(a.cos(), a.sin(), 0.0) * reach + Vec3::Z * 0.12;
        let size = 0.2
            + 0.2 * power
            + if full {
                0.08 * (lab.time() * 20.0).sin()
            } else {
                0.0
            };
        out.push(
            Instance::new(
                Shape::Sphere,
                placed(at, Quat::IDENTITY, Vec3::splat(size)),
                srgb(color),
            )
            .glowing(1.0)
            .without_outline(),
        );
    }
}

/// One of the critters, what its moves show on the ground, and its shadow.
fn critter(lab: &Lab, c: &Critter, out: &mut Vec<Instance>) {
    charge(lab, c, out);
    let at = c.rig.hull_pose(&lab.world).at;
    if let Some(ground) = b3_ground(lab, at) {
        // The shadow is smaller the higher it is off the ground. In a brawl it lies on a disc of the
        // critter's own colour, which is how it is told from the others from far away.
        let high = (at.z - ground.z - lab.tuning.body.height).max(0.0);
        let radius = 1.7 / (1.0 + high * 0.5);
        if lab.brawl.is_some() {
            let coat = spider::COATS[c.seat % spider::COATS.len()];
            out.push(disc(ground + Vec3::Z * 0.035, 2.1, coat).glowing(0.4));
        }
        out.push(disc(ground + Vec3::Z * 0.05, radius, SHADE));
    }
    // Back from a knock-out it flickers until it can be hit.
    if !lab.is_safe(c) || lab.time() % 0.16 < 0.1 {
        spider::draw(lab, c, out);
    }
}

/// The camera for a picture `aspect` wide per unit high.
pub fn camera(lab: &Lab, aspect: f32) -> Camera {
    let hull = lab.me.rig.hull_pose(&lab.world);
    let mut camera = lab.follow.camera(&lab.tuning.camera, hull.at, aspect);
    // A blow shakes the picture: a quick wobble of where the camera stands.
    let shake = lab.shake() * lab.tuning.feel.shake;
    // It goes on shaking while the world is stopped, so it is timed by its own fading too.
    let t = lab.time() + lab.shake();
    let wobble = Vec3::new((t * 71.0).sin(), (t * 93.0).cos(), (t * 57.0).sin()) * shake;
    camera.eye += wobble;
    camera.target += wobble * 0.5;
    camera
}

/// The scene for a picture `aspect` wide per unit high.
pub fn scene(lab: &Lab, aspect: f32) -> Scene {
    let hull = lab.me.rig.hull_pose(&lab.world);
    let camera = camera(lab, aspect);
    let mut instances = Vec::new();
    clouds(lab, &mut instances);
    let reach = (lab.follow.distance(&lab.tuning.camera, aspect) * 2.4).max(34.0);
    course(lab, hull.at, reach, &mut instances);
    things(lab, &mut instances);
    marks(lab, &mut instances);
    pointer(lab, hull.at, &mut instances);
    rollers(lab, &mut instances);

    for c in lab.critters() {
        critter(lab, c, &mut instances);
    }
    lab.effects.draw(&mut instances);

    Scene {
        camera,
        light: Light {
            sun_direction: Vec3::new(0.45, 0.3, 1.0),
            sun: srgb(0xfff4e0) * 1.05,
            sky: srgb(0xb4d6ff),
            ground: srgb(0x8f9ac4),
        },
        background: srgb(SKY),
        instances,
    }
}
