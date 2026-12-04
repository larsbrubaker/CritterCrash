//! The game driven the way the view drives it: the content parses and is checked, the keys walk
//! and turn the tank, a thumb on the stick does the same, the body carries itself on its legs,
//! and every frame's scene shows the tank.

use gfg_drive::Direction;
use obliterhex::{look, Content, FrameInput, Game};

const FRAME: f64 = 1.0 / 60.0;

fn game() -> Game {
    let mut g = Game::new(Content::embedded().expect("the shipped content parses"));
    g.set_view_size(400.0, 800.0);
    g
}

fn run(g: &mut Game, frames: usize, input: &FrameInput) {
    for _ in 0..frames {
        g.advance(FRAME, input);
    }
}

#[test]
fn the_shipped_content_parses_and_bad_content_is_refused() {
    let c = Content::embedded().unwrap();
    assert_eq!(c.tank.leg_specs().len(), 6, "a hexapod");
    let tank = include_str!("../../../assets/tank.json");
    let view = include_str!("../../../assets/view.json");
    let broken = tank.replacen("\"frequency\": 1.6", "\"frequency\": 0", 1);
    assert_ne!(broken, tank);
    assert!(
        Content::parse(&broken, view).is_err(),
        "a posture spring with no frequency"
    );
}

#[test]
fn holding_east_walks_east_and_turns_to_face_it_then_stops_on_release() {
    let mut g = game();
    g.keys_mut().press(Direction::East);
    run(&mut g, 120, &FrameInput::default());
    let w = *g.walker();
    assert!(
        w.position[0] > 3.0 && w.position[1].abs() < 0.5,
        "{:?}",
        w.position
    );
    assert_eq!(w.heading.hundredths(), 0, "facing east");
    assert_eq!(g.ticks_run(), 120);
    g.keys_mut().release(Direction::East);
    run(&mut g, 120, &FrameInput::default());
    let stopped = g.walker().position;
    run(&mut g, 10, &FrameInput::default());
    assert_eq!(
        g.walker().position,
        stopped,
        "it stands still with no hands on it"
    );
}

#[test]
fn a_thumb_dragged_up_on_the_stick_walks_north() {
    let mut g = game();
    run(
        &mut g,
        1,
        &FrameInput {
            touches: vec![(7, 200.0, 150.0)],
            pad: None,
        },
    );
    let drag = FrameInput {
        touches: vec![(7, 200.0, 250.0)],
        pad: None,
    };
    run(&mut g, 90, &drag);
    assert!(
        g.stick_pose().is_some(),
        "the stick is drawn under the thumb"
    );
    let w = *g.walker();
    assert!(
        w.position[1] > 2.0 && w.position[0].abs() < 0.5,
        "{:?}",
        w.position
    );
    run(&mut g, 1, &FrameInput::default());
    assert!(
        g.stick_pose().is_none() && g.intent().is_zero(),
        "lifting the thumb lets go"
    );
}

#[test]
fn a_touch_above_the_stick_zone_does_not_move_the_tank() {
    let mut g = game();
    run(
        &mut g,
        1,
        &FrameInput {
            touches: vec![(3, 200.0, 700.0)],
            pad: None,
        },
    );
    run(
        &mut g,
        30,
        &FrameInput {
            touches: vec![(3, 300.0, 700.0)],
            pad: None,
        },
    );
    assert!(g.intent().is_zero());
}

#[test]
fn the_body_rides_its_legs_and_every_leg_reaches_its_foot() {
    let mut g = game();
    let standing = g.body_matrix().w_axis.z;
    g.keys_mut().press(Direction::North);
    let mut moved = false;
    for _ in 0..90 {
        run(&mut g, 1, &FrameInput::default());
        moved |= (g.body_matrix().w_axis.z - standing).abs() > 1e-3;
        let tank = &g.content().tank;
        for (leg, spec) in g.legs().iter().zip(tank.leg_specs()) {
            let reach = (leg.foot - leg.hip).length();
            assert!(
                reach <= spec.upper + spec.lower + 1e-3,
                "a leg stretched past its bones"
            );
            assert!((leg.knee - leg.hip).length() - spec.upper < 1e-3);
        }
    }
    assert!(moved, "walking, the body rises and sinks over its steps");
}

#[test]
fn every_frame_shows_the_tank_and_its_six_legs() {
    let mut g = game();
    let still = look::scene(&g, 0.5).instances.len();
    g.keys_mut().press(Direction::West);
    run(&mut g, 30, &FrameInput::default());
    let walking = look::scene(&g, 0.5);
    assert!(still > 12, "ground, base, body and legs: {still}");
    assert!(walking.instances.len() > 12);
    assert!(walking.instances.iter().all(|i| i.model.is_finite()));
}
