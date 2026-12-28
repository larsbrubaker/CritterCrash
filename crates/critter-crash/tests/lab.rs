//! The lab as a whole: the spider stands and walks on its legs, the same sticks always give
//! the same run, things on the course break and are gone, and a held trick is named once.

use critter_crash::lab::STEP;
use critter_crash::moves::{Moves, Trick};
use critter_crash::rig::Pose;
use critter_crash::room::Kind;
use critter_crash::{Lab, Sticks, Tuning};
use glam::{Vec2, Vec3};

fn both(y: f32) -> Sticks {
    Sticks {
        left: Vec2::new(0.0, y),
        right: Vec2::new(0.0, y),
    }
}

fn run(lab: &mut Lab, sticks: Sticks, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize {
        lab.step(sticks);
    }
}

fn tilt_degrees(lab: &Lab) -> f32 {
    let up = lab.me.rig.hull_pose(&lab.world).turn * Vec3::Z;
    up.z.clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn it_stands_still_on_six_feet() {
    let mut lab = Lab::bare(Tuning::embedded());
    run(&mut lab, Sticks::default(), 2.0);
    let hull = lab.me.rig.hull_pose(&lab.world).at;
    assert!((0.7..0.9).contains(&hull.z), "at its height: {}", hull.z);
    assert!(hull.truncate().length() < 0.1, "where it started: {hull}");
    assert!(tilt_degrees(&lab) < 1.0, "level");
    assert_eq!(lab.me.controller.feet_down(), [true; 6]);
}

#[test]
fn it_walks_forward_upright() {
    let mut lab = Lab::bare(Tuning::embedded());
    let mut worst = 0.0f32;
    for _ in 0..(4.0 / STEP) as usize {
        lab.step(both(0.8));
        worst = worst.max(tilt_degrees(&lab));
    }
    let hull = lab.me.rig.hull_pose(&lab.world).at;
    assert!(hull.x > 4.0, "it covers ground: {}", hull.x);
    assert!(hull.y.abs() < 0.5, "in a straight line: {}", hull.y);
    assert!(worst < 10.0, "without tipping: {worst}");
}

#[test]
fn the_same_sticks_give_the_same_run() {
    let drive = |lab: &mut Lab| {
        run(lab, both(1.0), 1.5);
        run(
            lab,
            Sticks {
                left: Vec2::new(0.0, 1.0),
                right: Vec2::new(0.0, -1.0),
            },
            1.0,
        );
        lab.me.rig.hull_pose(&lab.world)
    };
    let (mut a, mut b) = (Lab::new(Tuning::embedded()), Lab::new(Tuning::embedded()));
    let (pa, pb) = (drive(&mut a), drive(&mut b));
    assert_eq!(pa.at, pb.at);
    assert_eq!(pa.turn, pb.turn);
}

#[test]
fn crates_it_walks_into_are_smashed_then_gone() {
    let mut lab = Lab::new(Tuning::embedded());
    let mut told = 0u32;
    for _ in 0..(12.0 / STEP) as usize {
        lab.step(both(0.8));
        told += lab.take_messages().iter().filter(|m| *m == "smash").count() as u32;
    }
    assert!(
        lab.run.smashed > 0,
        "it reached the crates and knocked some"
    );
    assert_eq!(told, lab.run.smashed, "each one is told to the phone");
    // Whatever was knocked more than a moment ago has burst and is gone; nothing else is.
    let after = lab.tuning.feel.burst_after;
    let mut gone = 0;
    for p in &lab.room.props {
        let due = p.knocked.is_some_and(|at| lab.time() - at > after + STEP);
        if p.knocked.is_some_and(|at| lab.time() - at < after - STEP) || p.knocked.is_none() {
            assert!(!p.gone, "nothing bursts before its moment");
        }
        if due {
            assert!(p.gone && p.kind == Kind::Breakable);
            gone += 1;
        }
    }
    assert!(gone > 0);
}

#[test]
fn starting_at_a_checkpoint_puts_the_spider_there() {
    let mut lab = Lab::new(Tuning::embedded());
    lab.start_at(2);
    let at = lab.room.checkpoints[2];
    let hull = lab.me.rig.hull_pose(&lab.world).at;
    assert!((hull - at).truncate().length() < 0.01);
    assert_eq!(lab.run.checkpoint, 2);
    // Past the last one is the last one.
    lab.start_at(99);
    assert_eq!(lab.run.checkpoint, lab.room.checkpoints.len() - 1);
    run(&mut lab, Sticks::default(), 1.0);
    assert!(tilt_degrees(&lab) < 2.0, "and it stands there");
}

#[test]
fn a_held_hunker_is_named_once() {
    let tuning = Tuning::embedded();
    let mut moves = Moves::new();
    let together = Sticks {
        left: Vec2::new(1.0, 0.0),
        right: Vec2::new(-1.0, 0.0),
    };
    let mut named = 0;
    for _ in 0..120 {
        let (cmd, started) = moves.read(together, STEP, 0.0, &tuning);
        assert!(cmd.rise < 0.0, "it stays down all the while");
        assert_eq!(moves.active(), Some(Trick::Hunker));
        named += usize::from(started == Some(Trick::Hunker));
    }
    assert_eq!(named, 1);
    // Let go and hold again: a new hunker, named again.
    for _ in 0..10 {
        moves.read(Sticks::default(), STEP, 0.0, &tuning);
    }
    let (_, started) = moves.read(together, STEP, 0.0, &tuning);
    assert_eq!(started, Some(Trick::Hunker));
}

/// The legs hold together and go where they are sent (`Tuning`'s `solver`, `servo`, `armature`).
#[test]
fn its_legs_are_rigid_as_it_walks() {
    let mut lab = Lab::bare(Tuning::embedded());
    run(&mut lab, both(0.8), 1.0);
    for _ in 0..(3.0 / STEP) as usize {
        lab.step(both(0.8));
        let hull = lab.me.rig.hull_pose(&lab.world);
        for (i, leg) in lab.me.rig.legs.iter().enumerate() {
            let links = leg.links.map(|b| Pose::of(&lab.world, b));
            let ends = [
                hull.apply(leg.shape.mount),
                links[0].apply(Vec3::X * leg.shape.coxa),
                links[1].apply(Vec3::X * leg.shape.femur),
            ];
            for (end, link) in ends.iter().zip(&links) {
                let gap = (*end - link.at).length();
                assert!(gap < 0.015, "leg {i}'s joints hold together: {gap}");
            }
            if !lab.me.controller.standing()[i] {
                let boot = lab.me.rig.boot(&lab.world, &lab.tuning, i);
                let off = (boot - lab.me.controller.targets()[i]).length();
                assert!(off < 0.2, "leg {i}'s boot is where it is sent: {off}");
            }
        }
    }
}

#[test]
fn a_dash_is_a_pounce_and_not_a_leap() {
    let mut lab = Lab::bare(Tuning::embedded());
    run(&mut lab, Sticks::default(), 0.5);
    run(&mut lab, both(1.0), 0.1);
    run(&mut lab, Sticks::default(), 0.1);
    let mut highest = 0.0f32;
    for _ in 0..(1.3 / STEP) as usize {
        lab.step(both(1.0));
        highest = highest.max(lab.me.rig.hull_pose(&lab.world).at.z);
    }
    assert!(highest < 1.4, "it stays low: {highest}");
}
