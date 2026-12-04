//! The game driven the way the view drives it: the content parses and is checked and every model
//! it ships reads; the keys walk and turn the tank, a thumb on the stick does the same, the body
//! carries itself on its legs, and every frame's scene shows the tank; the chin gun kills the
//! swarm, kills drop salvage the tank can carry home to bank, and a wrecked tank is rebuilt at
//! the base with its hold lost.

use gfg_combat::Event;
use gfg_drive::Direction;
use gfg_scene::SceneRenderer;
use obliterhex::look::{self, Models};
use obliterhex::{Content, FrameInput, Game, Visuals};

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
    let fight = include_str!("../../../assets/fight.json");
    assert!(Content::parse(tank, view, fight).is_ok());
    let broken = tank.replacen("\"frequency\": 1.6", "\"frequency\": 0", 1);
    assert_ne!(broken, tank);
    assert!(
        Content::parse(&broken, view, fight).is_err(),
        "a posture spring with no frequency"
    );
    let wide = fight.replacen("\"radius\": 1.6", "\"radius\": 2.0", 1);
    assert_ne!(wide, fight);
    let why = Content::parse(tank, view, &wide).unwrap_err();
    assert!(
        why.contains("walker radius"),
        "the fight's body is the walker's: {why}"
    );
}

#[test]
fn every_model_the_game_ships_reads() {
    let c = Content::embedded().unwrap();
    Visuals::new(&c).expect("every shipped model reads");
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
fn every_frame_shows_the_tank_its_twelve_leg_segments_and_the_swarm() {
    let mut g = game();
    let models = Models::register(g.content(), &mut SceneRenderer::new()).unwrap();
    let count = |g: &Game, id| {
        look::scene(g, &models, 0.5)
            .instances
            .iter()
            .filter(|i| i.drawn == id)
            .count()
    };
    assert_eq!(count(&g, models.hull.into()), 1);
    assert_eq!(count(&g, models.upper.into()), 6);
    assert_eq!(count(&g, models.lower.into()), 6);
    g.keys_mut().press(Direction::West);
    run(&mut g, 60 * 12, &FrameInput::default());
    let walking = look::scene(&g, &models, 0.5);
    assert!(walking.instances.iter().all(|i| i.model.is_finite()));
    assert_eq!(count(&g, models.foes[0].into()), g.arena().foes().len());
    assert!(!g.arena().foes().is_empty(), "the swarm has come");
}

/// Every fight event of `frames` frames.
fn events(g: &mut Game, frames: usize, input: &FrameInput) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..frames {
        g.advance(FRAME, input);
        all.extend_from_slice(g.events());
    }
    all
}

#[test]
fn the_chin_gun_kills_the_swarm_and_the_salvage_goes_home_to_the_bank() {
    let mut g = game();
    // Standing on the base, the gun holds off the swarm gathering at its rim.
    let seen = events(&mut g, 60 * 40, &FrameInput::default());
    let kills = seen
        .iter()
        .filter(|e| matches!(e, Event::Killed { .. }))
        .count();
    assert!(kills >= 10, "the gun kills: {kills}");
    assert!(
        !seen.iter().any(|e| matches!(e, Event::Bitten { .. })),
        "the base is safe"
    );
    assert!(
        !g.arena().drops().is_empty(),
        "kills drop salvage at the rim"
    );
    // Walk to the salvage and the hold fills; walk home and it is banked.
    for _ in 0..60 * 30 {
        let Some(d) = g.arena().drops().first().map(|d| d.position) else {
            break;
        };
        let here = g.walker().position;
        let (dx, dy) = (d[0] - here[0], d[1] - here[1]);
        g.keys_mut().clear();
        if dx.abs() > 0.5 {
            g.keys_mut().press(if dx > 0.0 {
                Direction::East
            } else {
                Direction::West
            });
        }
        if dy.abs() > 0.5 {
            g.keys_mut().press(if dy > 0.0 {
                Direction::North
            } else {
                Direction::South
            });
        }
        g.advance(FRAME, &FrameInput::default());
        if g.arena().fighter().hold >= 5.0 {
            break;
        }
    }
    let carried = g.arena().fighter().hold;
    assert!(carried >= 5.0, "salvage in the hold: {carried}");
    g.keys_mut().clear();
    for _ in 0..60 * 20 {
        let here = g.walker().position;
        g.keys_mut().clear();
        if here[0].abs() > 1.0 {
            g.keys_mut().press(if here[0] > 0.0 {
                Direction::West
            } else {
                Direction::East
            });
        }
        if here[1].abs() > 1.0 {
            g.keys_mut().press(if here[1] > 0.0 {
                Direction::South
            } else {
                Direction::North
            });
        }
        g.advance(FRAME, &FrameInput::default());
    }
    let f = *g.arena().fighter();
    assert_eq!(f.hold, 0.0, "unloaded at the base");
    assert!(f.banked >= carried, "banked {} of {carried}", f.banked);
}

#[test]
fn a_wrecked_tank_is_rebuilt_whole_at_the_base_with_its_hold_lost() {
    let mut c = Content::embedded().unwrap();
    c.fight.arena.weapons.clear();
    let mut g = Game::new(c);
    g.set_view_size(400.0, 800.0);
    // Out in the open with no gun, the swarm brings it down.
    g.keys_mut().press(Direction::North);
    run(&mut g, 60 * 6, &FrameInput::default());
    g.keys_mut().release(Direction::North);
    let mut wrecked_at = None;
    for frame in 0..60 * 120 {
        g.advance(FRAME, &FrameInput::default());
        if g.arena().fighter().down {
            wrecked_at = Some((frame, g.walker().position));
            break;
        }
    }
    let (_, at) = wrecked_at.expect("the swarm wrecks an unarmed tank");
    // A wreck does not walk.
    g.keys_mut().press(Direction::East);
    run(&mut g, 60, &FrameInput::default());
    assert_eq!(g.walker().position, at);
    g.keys_mut().release(Direction::East);
    run(&mut g, 60 * 2, &FrameInput::default());
    let f = *g.arena().fighter();
    assert!(!f.down && f.health == 100.0 && f.hold == 0.0, "{f:?}");
    assert_eq!(g.walker().position, [0.0, 0.0], "rebuilt on the base");
    assert!(g.arena().foes().is_empty());
}
