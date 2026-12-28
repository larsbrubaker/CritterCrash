//! The brawl: blows, knock-outs, whose they are, the match, the computer's critter, and who sits where.

use critter_crash::brawl::MOST;
use critter_crash::lab::{Input, STEP};
use critter_crash::seats::{Seats, Who};
use critter_crash::{Lab, Place, Sticks, Tuning};
use glam::{Vec2, Vec3};

fn both(x: f32, y: f32) -> Sticks {
    Sticks {
        left: Vec2::new(x, y),
        right: Vec2::new(x, y),
    }
}

/// Everyone's place now.
fn places(lab: &Lab) -> Vec<Vec3> {
    let hulls = lab.critters().map(|c| c.rig.hull_pose(&lab.world).at);
    hulls.collect()
}

fn points(lab: &Lab) -> Vec<i32> {
    lab.critters().map(|c| c.fighter.points).collect()
}

fn hold(lab: &mut Lab, sticks: &[Sticks], seconds: f32) {
    let inputs: Vec<Input> = sticks.iter().map(|s| (*s).into()).collect();
    for _ in 0..(seconds / STEP).round() as usize {
        lab.step_all(&inputs);
    }
}

/// Two players, the first walked up to the second.
fn face_to_face() -> Lab {
    let mut lab = Lab::brawl(Tuning::embedded(), &[true, true]);
    for _ in 0..1200 {
        let at = places(&lab);
        if (at[0] - at[1]).length() < 2.9 {
            break;
        }
        // The first starts on the screen's left.
        lab.step_all(&[both(0.8, 0.0).into(), Sticks::default().into()]);
    }
    hold(&mut lab, &[Sticks::default(); 2], 0.5);
    let at = places(&lab);
    assert!((at[0] - at[1]).length() < 3.2, "face to face: {at:?}");
    lab
}

#[test]
fn a_leg_spin_sends_a_rival_flying_and_loosens_its_bolts() {
    let mut lab = face_to_face();
    let before = places(&lab)[1];
    hold(&mut lab, &[both(1.0, 0.0), Sticks::default()], 0.1);
    hold(&mut lab, &[Sticks::default(); 2], 1.2);
    let thrown = (places(&lab)[1] - before).truncate();
    assert!(thrown.length() > 1.5, "thrown {thrown}");
    assert!(thrown.y < 0.0, "away from the one who hit it: {thrown}");
    let loose: Vec<f32> = lab.critters().map(|c| c.fighter.loose).collect();
    assert!(loose[0] == 0.0 && loose[1] > 0.1, "{loose:?}");
    assert!(
        lab.take_messages_of(1)
            .iter()
            .any(|m| m.starts_with("hit:")),
        "its phone feels it"
    );
}

#[test]
fn the_looser_it_is_the_further_it_goes() {
    let thrown = |loose: f32| {
        let mut lab = face_to_face();
        lab.loosen(1, loose);
        let before = places(&lab)[1];
        hold(&mut lab, &[both(1.0, 0.0), Sticks::default()], 0.1);
        let mut far: f32 = 0.0;
        for _ in 0..100 {
            hold(&mut lab, &[Sticks::default(); 2], STEP);
            far = far.max((places(&lab)[1] - before).truncate().length());
        }
        far
    };
    let (tight, loose) = (thrown(0.0), thrown(1.5));
    assert!(loose > tight * 1.5, "{tight} and {loose}");
}

#[test]
fn walking_off_gives_the_point_away_and_it_comes_back() {
    let mut lab = Lab::brawl(Tuning::embedded(), &[true, true]);
    // The first starts on the left, and keeps going left.
    for _ in 0..1200 {
        if points(&lab) != [0, 0] {
            break;
        }
        hold(&mut lab, &[both(-1.0, 0.0), Sticks::default()], STEP);
    }
    assert_eq!(points(&lab), [0, 1]);
    let half = lab.tuning.brawl.half;
    let at = places(&lab)[0];
    assert!(at.z > 0.0 && at.y.abs() < half[1], "back on the deck: {at}");
    assert_eq!(lab.critters().next().unwrap().fighter.loose, 0.0);
    assert!(lab.take_messages_of(0).contains(&"out".to_string()));
}

#[test]
fn sticks_point_at_the_screen_when_it_is_shared_and_not_when_alone() {
    let gone = |hands: &[bool]| {
        let mut lab = Lab::brawl(Tuning::embedded(), hands);
        let from = places(&lab)[0];
        for _ in 0..120 {
            lab.step(both(0.0, 0.7));
        }
        places(&lab)[0] - from
    };
    // Up the screen is +x; from its own seat, the first one faces its rival, along -y.
    let shared = gone(&[true, true]);
    assert!(shared.x > 1.0 && shared.y.abs() < 0.6, "{shared}");
    let alone = gone(&[true, false]);
    assert!(alone.y < -1.0 && alone.x.abs() < 0.6, "{alone}");
}

#[test]
fn the_computer_beats_someone_who_only_stands_there() {
    let mut lab = Lab::at(Tuning::embedded(), Place::Brawl);
    // It waits until the player is ready.
    hold(&mut lab, &[Sticks::default()], 2.0);
    let waits = places(&lab);
    hold(&mut lab, &[Sticks::default()], 1.0);
    assert!((places(&lab)[1] - waits[1]).length() < 0.2);
    lab.run.started = true;
    let mut seconds = 0.0;
    while !lab.brawl.as_ref().unwrap().over() && seconds < 130.0 {
        hold(&mut lab, &[Sticks::default()], 1.0);
        seconds += 1.0;
    }
    let brawl = lab.brawl.clone().unwrap();
    assert_eq!(
        brawl.winner,
        Some(1),
        "after {seconds} s: {:?}",
        points(&lab)
    );
}

#[test]
fn a_match_ends_plays_the_same_again_and_starts_afresh() {
    let play = || {
        let mut lab = Lab::brawl(Tuning::embedded(), &[false; MOST]);
        lab.run.started = true;
        let mut seconds = 0;
        while !lab.brawl.as_ref().unwrap().over() && seconds < 300 {
            hold(&mut lab, &[], 1.0);
            seconds += 1;
        }
        lab
    };
    let (mut lab, other) = (play(), play());
    assert_eq!(places(&lab), places(&other), "the same every time");
    let winner = lab.brawl.as_ref().unwrap().winner.expect("a winner");
    let best = points(&lab).into_iter().max();
    assert_eq!(Some(points(&lab)[winner]), best);
    let said = points(&lab);
    hold(&mut lab, &[], 2.0);
    assert_eq!(points(&lab), said, "nothing counts once it is over");
    lab.reset();
    assert_eq!(points(&lab), [0; MOST]);
    assert!(!lab.brawl.as_ref().unwrap().over());
}

#[test]
fn a_critter_can_change_hands_in_the_middle() {
    let mut lab = Lab::brawl(Tuning::embedded(), &[true, true]);
    lab.give(1, false);
    assert_eq!(lab.hands(), [true, false]);
    assert!(
        lab.shared(),
        "the picture stays as it is until the next match"
    );
    hold(&mut lab, &[both(0.3, 0.0)], 0.2);
    let from = places(&lab)[1];
    hold(&mut lab, &[Sticks::default()], 2.0);
    assert!(
        (places(&lab)[1] - from).length() > 0.5,
        "the computer has it"
    );
    lab.give(1, true);
    assert_eq!(lab.hands(), [true, true]);
}

#[test]
fn phones_take_seats_and_keep_them() {
    let mut seats = Seats::default();
    assert!(!seats.see(0.0, false, &[]));
    assert_eq!(
        seats.hands(),
        [true, false],
        "one here, against the computer"
    );
    // Nobody has touched the keys: the first phone is the first player.
    assert!(seats.see(1.0, false, &[7]));
    assert_eq!((seats.who(0), seats.count()), (Some(Who::Phone(7)), 1));
    assert!(seats.see(2.0, false, &[7, 9]));
    assert!(seats.see(3.0, true, &[7, 9, 4]));
    let all = [0, 1, 2, 3].map(|k| seats.who(k).unwrap());
    assert_eq!(
        all,
        [Who::Phone(7), Who::Phone(9), Who::Phone(4), Who::Here]
    );
    assert!(!seats.see(4.0, true, &[7, 9, 4, 5]), "all four are taken");
    // A phone that is quiet for a moment keeps its own.
    seats.see(6.0, true, &[7, 4]);
    assert_eq!(seats.who(1), Some(Who::Phone(9)));
    seats.see(12.0, true, &[7, 4]);
    assert_eq!(seats.hands(), [true, false, true, true]);
    seats.close_up();
    assert_eq!(seats.hands(), [true, true, true]);
    // Left alone, the screen's player is the first again in the next match.
    seats.see(40.0, false, &[]);
    assert_eq!(seats.hands(), [false, false, true]);
    seats.close_up();
    assert_eq!(seats.hands(), [true, false]);
}

#[test]
fn whoever_plays_at_the_screen_is_joined_and_not_replaced() {
    let mut seats = Seats::default();
    seats.see(0.0, true, &[]);
    assert!(seats.see(1.0, false, &[3]));
    assert_eq!(seats.who(0), Some(Who::Here));
    assert_eq!(seats.who(1), Some(Who::Phone(3)));
}
