//! One hand's steering: a drag, a flick and a hold are told apart, a thumb that has gone far
//! turns back in one small movement, tilt is measured from how the device was held, and the
//! spider goes where the hand points.

use critter_crash::lab::STEP;
use critter_crash::moves::Trick;
use critter_crash::steer::{Fingers, Hand, Level};
use critter_crash::{Lab, Tuning};
use glam::Vec2;

const REACH: f32 = 50.0;
const FRAME: f32 = 1.0 / 60.0;

/// Moves finger 1 from `from` by `by` over `frames`, then gives the last answer.
fn drag(f: &mut Fingers, from: Vec2, by: Vec2, frames: usize) -> Hand {
    let t = Tuning::embedded().hand;
    let mut hand = Hand::default();
    for k in 0..=frames {
        let at = from + by * (k as f32 / frames as f32);
        hand = f.feed(&[(1, at)], FRAME, REACH, &t).0;
    }
    hand
}

#[test]
fn a_drag_goes_its_way_and_turns_back_in_a_small_movement() {
    let t = Tuning::embedded().hand;
    let mut f = Fingers::default();
    let start = Vec2::new(200.0, 200.0);
    let hand = drag(&mut f, start, Vec2::new(0.0, 300.0), 40);
    assert!((hand.toward - Vec2::Y).length() < 1e-3, "{}", hand.toward);
    assert!(!hand.wind, "a moving thumb is not a hold");
    // It has gone 300 pixels up; two reaches down is already full speed back.
    let back = start + Vec2::new(0.0, 300.0 - 2.0 * REACH);
    let (hand, _) = f.feed(&[(1, back)], FRAME, REACH, &t);
    assert!((hand.toward + Vec2::Y).length() < 1e-3, "{}", hand.toward);
    // Resting, then lifted: no flick, and nothing asked.
    for _ in 0..15 {
        f.feed(&[(1, back)], FRAME, REACH, &t);
    }
    assert_eq!(f.feed(&[], FRAME, REACH, &t), (Hand::default(), None));
}

#[test]
fn a_flick_is_a_pounce_its_way() {
    let t = Tuning::embedded().hand;
    let mut f = Fingers::default();
    drag(&mut f, Vec2::splat(200.0), Vec2::new(-80.0, 0.0), 4);
    let way = f.feed(&[], FRAME, REACH, &t).1.expect("a flick");
    assert!((way + Vec2::X).length() < 1e-3, "{way}");
}

#[test]
fn holding_still_or_a_second_finger_winds_up() {
    let t = Tuning::embedded().hand;
    let mut f = Fingers::default();
    let at = Vec2::splat(200.0);
    assert!(!f.feed(&[(1, at)], FRAME, REACH, &t).0.wind);
    assert!(drag(&mut f, at, Vec2::new(4.0, 0.0), 24).wind, "held");
    assert_eq!(f.feed(&[], FRAME, REACH, &t), (Hand::default(), None));

    drag(&mut f, at, Vec2::new(0.0, 100.0), 10);
    let up = at + Vec2::new(0.0, 100.0);
    let (hand, _) = f.feed(&[(1, up), (2, at)], FRAME, REACH, &t);
    assert!(hand.wind && hand.toward.y > 0.9, "winding up as it walks");
    assert!(!f.feed(&[(1, up)], FRAME, REACH, &t).0.wind);
}

#[test]
fn tilt_is_measured_from_how_it_was_held() {
    let t = Tuning::embedded().hand;
    let mut level = Level::default();
    let held = Vec2::new(2.0, 40.0);
    assert_eq!(level.toward(held, &t), Vec2::ZERO);
    let ahead = level.toward(held - Vec2::new(0.0, 20.0), &t);
    assert!((ahead - Vec2::Y).length() < 1e-3, "its top dipped: {ahead}");
    assert_eq!(level.toward(held + Vec2::new(2.0, 0.0), &t), Vec2::ZERO);
}

fn hand(x: f32, y: f32) -> Hand {
    Hand {
        toward: Vec2::new(x, y),
        wind: false,
    }
}

fn run(lab: &mut Lab, h: Hand, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize {
        lab.step(h);
    }
}

#[test]
fn it_goes_and_faces_where_the_hand_points() {
    for (x, y) in [(0.0, 0.8), (0.8, 0.0), (-0.6, -0.6), (0.0, -0.8)] {
        let mut lab = Lab::bare(Tuning::embedded());
        run(&mut lab, hand(x, y), 3.0);
        let way = Vec2::new(y, -x).normalize();
        let gone = lab.me.rig.hull_pose(&lab.world).at.truncate();
        assert!(gone.dot(way) > 2.5, "({x},{y}) went {gone}");
        let off = gone.normalize().dot(way);
        assert!(off > 0.95, "({x},{y}) went straight there: {gone}");
        let faces = Vec2::from_angle(lab.heading()).dot(way);
        assert!(faces > 0.98, "({x},{y}) faces it: {faces}");
    }
}

#[test]
fn a_flick_pounces_and_a_hold_let_go_slams() {
    let mut lab = Lab::bare(Tuning::embedded());
    run(&mut lab, hand(0.0, 0.0), 0.5);
    lab.me.moves.pounce(Vec2::Y);
    run(&mut lab, hand(0.0, 0.0), 0.7);
    assert_eq!(lab.last_trick().map(|t| t.0), Some(Trick::Dash));
    let gone = lab.me.rig.hull_pose(&lab.world).at;
    assert!(gone.x > 1.5 && gone.y.abs() < 0.5, "it pounced: {gone}");

    run(&mut lab, hand(0.0, 0.0), 1.0);
    let wind = Hand {
        wind: true,
        ..Hand::default()
    };
    run(&mut lab, wind, 0.8);
    assert_eq!(lab.me.moves.active(), Some(Trick::Rear));
    run(&mut lab, hand(0.0, 0.0), 0.1);
    assert_eq!(lab.last_trick().map(|t| t.0), Some(Trick::Slam));
}
