//! The fighting moves, asked for with the sticks alone.

use critter_crash::ik::wrap;
use critter_crash::lab::STEP;
use critter_crash::moves::Trick;
use critter_crash::rig::Pose;
use critter_crash::{Lab, Place, Sticks, Tuning};
use glam::{Vec2, Vec3};

const LEFT: Sticks = both(-1.0, 0.0);
const RIGHT: Sticks = both(1.0, 0.0);
const UP: Sticks = both(0.0, 1.0);
const BACK: Sticks = both(0.0, -1.0);
const APART: Sticks = Sticks {
    left: Vec2::NEG_X,
    right: Vec2::X,
};
const TOGETHER: Sticks = Sticks {
    left: Vec2::X,
    right: Vec2::NEG_X,
};

const fn both(x: f32, y: f32) -> Sticks {
    Sticks {
        left: Vec2::new(x, y),
        right: Vec2::new(x, y),
    }
}

fn hold(lab: &mut Lab, sticks: Sticks, seconds: f32) {
    for _ in 0..(seconds / STEP).round() as usize {
        lab.step(sticks);
    }
}

/// Holds the sticks so for a moment and lets go.
fn flick(lab: &mut Lab, sticks: Sticks) {
    hold(lab, sticks, 0.1);
    hold(lab, Sticks::default(), STEP * 2.0);
}

fn rest(lab: &mut Lab, seconds: f32) {
    hold(lab, Sticks::default(), seconds);
}

/// In the yard, walked up to the crates ahead.
fn by_the_crates() -> Lab {
    let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
    while lab.me.rig.hull_pose(&lab.world).at.x < 4.4 {
        lab.step(both(0.0, 0.8));
    }
    rest(&mut lab, 0.4);
    lab
}

fn trick(lab: &Lab) -> Option<Trick> {
    lab.last_trick().filter(|t| t.1 < 0.3).map(|t| t.0)
}

#[test]
fn a_leg_spin_goes_once_round_and_ends_as_it_began() {
    for (sticks, way) in [(LEFT, 1.0), (RIGHT, -1.0)] {
        let mut lab = Lab::bare(Tuning::embedded());
        rest(&mut lab, 0.5);
        let from = lab.heading();
        flick(&mut lab, sticks);
        assert_eq!(trick(&lab), Some(Trick::Spin));
        let (mut turned, mut last, mut highest) = (0.0, lab.heading(), 0.0f32);
        for _ in 0..(1.5 / STEP) as usize {
            lab.step(Sticks::default());
            turned += wrap(lab.heading() - last);
            last = lab.heading();
            highest = highest.max(lab.me.rig.hull_pose(&lab.world).at.z);
        }
        assert!(highest < 1.45, "it hops and does not bounce: {highest}");
        let whole = way * std::f32::consts::TAU;
        assert!((turned - whole).abs() < 0.25, "it turned {turned}");
        assert!(wrap(last - from).abs() < 0.15, "it ends {last} from {from}");
        let up = lab.me.rig.hull_pose(&lab.world).turn * Vec3::Z;
        assert!(up.z > 0.97, "it ends upright: {up}");
    }
}

/// Holding the sticks is only ever a way to move, however quickly they were pushed.
#[test]
fn what_is_held_is_no_attack() {
    for sticks in [LEFT, RIGHT, UP, BACK] {
        let mut lab = Lab::bare(Tuning::embedded());
        rest(&mut lab, 0.3);
        hold(&mut lab, sticks, 1.0);
        rest(&mut lab, 0.3);
        assert_eq!(lab.last_trick(), None, "{sticks:?}");
    }
}

#[test]
fn a_spin_bats_the_crates_away() {
    let mut lab = by_the_crates();
    hold(&mut lab, UP, 0.25);
    flick(&mut lab, LEFT);
    rest(&mut lab, 1.0);
    assert!(lab.run.smashed >= 5, "{} went", lab.run.smashed);
}

#[test]
fn a_longer_charge_reaches_further() {
    let went = |seconds: f32| {
        let mut lab = by_the_crates();
        hold(&mut lab, TOGETHER, seconds);
        lab.step(Sticks::default());
        assert_eq!(trick(&lab), Some(Trick::Shock));
        let power = lab.me.moves.power();
        rest(&mut lab, 1.0);
        (power, lab.shock_reach(power), lab.run.smashed)
    };
    let (little, near, _) = went(0.3);
    let (full, far, smashed) = went(1.3);
    assert!(little < 0.35 && full == 1.0);
    assert!(far > near + 2.0);
    assert!(smashed >= 12, "{smashed} went");
}

/// Something loose is picked up, carried, and thrown at the nearest bolt that way.
#[test]
fn a_crate_is_picked_up_and_thrown() {
    let mut lab = by_the_crates();
    flick(&mut lab, BACK);
    assert_eq!(trick(&lab), Some(Trick::Grab));
    rest(&mut lab, 0.6);
    let (size, _) = lab.room.things.in_hand(&lab.world, 0).expect("a crate");
    assert!(size.max_element() < 1.0);
    // It turns to the tower with it, the crate still on its back.
    let tower = lab.room.things.all.iter().position(|t| t.name == "TOWER");
    let tower = tower.expect("the yard has a tower");
    for _ in 0..(3.0 / STEP) as usize {
        let to = lab.room.things.all[tower].middle - lab.me.rig.hull_pose(&lab.world).at;
        let off = wrap(to.y.atan2(to.x) - lab.heading());
        let turn = (-1.6 * off).clamp(-0.8, 0.8);
        lab.step(Sticks {
            left: Vec2::Y * turn,
            right: Vec2::Y * -turn,
        });
    }
    assert!(lab.room.things.in_hand(&lab.world, 0).is_some());
    rest(&mut lab, 0.3);
    let bolts = lab.run.bolts;
    flick(&mut lab, UP);
    assert_eq!(trick(&lab), Some(Trick::Throw));
    assert!(lab.room.things.in_hand(&lab.world, 0).is_none());
    rest(&mut lab, 1.5);
    assert!(lab.run.bolts > bolts, "it knocks a bolt of the tower out");
}

/// Every combo of lab.json can be done, and says so.
#[test]
fn moves_in_a_row_are_combos() {
    let won = |moves: &[Sticks]| {
        let mut lab = by_the_crates();
        for sticks in moves {
            flick(&mut lab, *sticks);
            // Till the next move may start.
            rest(&mut lab, 0.2);
        }
        for _ in 0..(1.5 / STEP) as usize {
            lab.step(Sticks::default());
            if let Some((name, _)) = lab.combo() {
                return name.to_string();
            }
        }
        String::new()
    };
    assert_eq!(won(&[BACK, LEFT, UP]), "HAMMER THROW");
    assert_eq!(won(&[APART, RIGHT]), "TORNADO");
    // A jump, charged on the way down.
    let mut lab = by_the_crates();
    flick(&mut lab, APART);
    rest(&mut lab, 0.1);
    hold(&mut lab, TOGETHER, 1.6);
    assert_eq!(lab.combo().map(|c| c.0), Some("METEOR"));
}

#[test]
fn a_fall_drops_what_it_holds() {
    let mut lab = by_the_crates();
    flick(&mut lab, BACK);
    assert!(lab.room.things.in_hand(&lab.world, 0).is_some());
    lab.start_at(0);
    assert!(lab.room.things.in_hand(&lab.world, 0).is_none());
    rest(&mut lab, 1.0);
}

/// A quick squeeze pops the crates up, and a jump or a spin meets them there.
#[test]
fn what_is_launched_can_be_hit_in_the_air() {
    let mut lab = by_the_crates();
    let highest = |lab: &Lab| {
        let parts = lab.room.things.all[0].parts.iter().filter(|p| !p.gone);
        let high = parts.map(|p| Pose::of(&lab.world, p.body).at.z);
        high.fold(0.0, f32::max)
    };
    let before = highest(&lab);
    flick(&mut lab, TOGETHER);
    assert_eq!(trick(&lab), Some(Trick::Launch));
    rest(&mut lab, 0.5);
    assert!(highest(&lab) > before + 1.5, "up from {before}");
    for (next, name) in [(APART, "SKY STOMP"), (LEFT, "BATTER UP")] {
        let mut lab = by_the_crates();
        flick(&mut lab, TOGETHER);
        rest(&mut lab, 0.3);
        flick(&mut lab, next);
        rest(&mut lab, 1.5);
        assert_eq!(lab.combo().map(|c| c.0), Some(name));
    }
}
