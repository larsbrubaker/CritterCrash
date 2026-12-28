//! Turning with two sticks is one smooth curve: the further apart they are the faster it turns, it
//! turns as fast as it is asked to, and however quickly they are thrown apart nothing takes over.

use critter_crash::ik::wrap;
use critter_crash::lab::STEP;
use critter_crash::{Lab, Sticks, Tuning};
use glam::Vec2;

/// The steady turn and the fastest moment of it, degrees a second to the right, with the sticks
/// thrown `by` apart in one step.
fn turn(by: f32) -> (f32, f32) {
    let mut lab = Lab::bare(Tuning::embedded());
    for _ in 0..(0.5 / STEP) as usize {
        lab.step(Sticks::default());
    }
    let sticks = Sticks {
        left: Vec2::Y * by,
        right: Vec2::Y * -by,
    };
    let (mut last, mut steady, mut fastest) = (lab.heading(), 0.0f32, 0.0f32);
    let steps = (3.0 / STEP) as usize;
    for k in 0..steps {
        lab.step(sticks);
        let now = lab.heading();
        let rate = -wrap(now - last).to_degrees() / STEP;
        last = now;
        fastest = fastest.max(rate);
        if k >= steps / 2 {
            steady += rate / (steps - steps / 2) as f32;
        }
    }
    (steady, fastest)
}

#[test]
fn it_turns_as_fast_as_the_sticks_are_apart() {
    let full = Tuning::embedded().drive.turn_rate;
    let mut last = 0.0;
    for tenth in 2..=10 {
        let (steady, fastest) = turn(tenth as f32 / 10.0);
        assert!(steady > last + 3.0, "{tenth}: {steady} is more than {last}");
        // No tenth of the stick's way is worth a leap.
        assert!(steady - last < 0.2 * full, "{tenth}: {steady} after {last}");
        assert!(fastest < 1.5 * full, "{tenth}: no spin: {fastest}");
        last = steady;
    }
    assert!((last / full - 1.0).abs() < 0.05, "full is full: {last}");
}

#[test]
fn letting_go_stops_the_turn() {
    let mut lab = Lab::bare(Tuning::embedded());
    let sticks = Sticks {
        left: Vec2::Y * 0.6,
        right: Vec2::Y * -0.6,
    };
    for _ in 0..(1.5 / STEP) as usize {
        lab.step(sticks);
    }
    let there = lab.heading();
    for _ in 0..(1.0 / STEP) as usize {
        lab.step(Sticks::default());
    }
    let on = wrap(lab.heading() - there).to_degrees().abs();
    assert!(on < 12.0, "it goes on by {on} degrees");
}

/// Whichever way both sticks point, it goes that way, and as fast as it goes forward.
#[test]
fn it_goes_as_fast_whichever_way_the_sticks_point() {
    let go = |degrees: f32, size: f32| {
        let mut lab = Lab::bare(Tuning::embedded());
        let way = Vec2::from_angle(degrees.to_radians());
        // Its own forward and left, on the sticks.
        let stick = Vec2::new(-way.y, way.x) * size;
        let sticks = Sticks {
            left: stick,
            right: stick,
        };
        let at = |lab: &Lab| lab.me.rig.hull_pose(&lab.world).at.truncate();
        for _ in 0..(2.0 / STEP) as usize {
            lab.step(sticks);
        }
        let from = at(&lab);
        for _ in 0..(1.0 / STEP) as usize {
            lab.step(sticks);
        }
        let gone = at(&lab) - from;
        let off = wrap(gone.y.atan2(gone.x) - degrees.to_radians()).to_degrees();
        assert!(off.abs() < 8.0, "{degrees} at {size}: {off} degrees off");
        gone.length()
    };
    for size in [0.5, 0.8, 1.0] {
        let ahead = go(0.0, size);
        for eighth in 1..8 {
            let degrees = eighth as f32 * 45.0;
            let share = go(degrees, size) / ahead;
            assert!((0.8..1.25).contains(&share), "{degrees} at {size}: {share}");
        }
    }
}
