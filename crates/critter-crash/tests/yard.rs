//! The yard: it stands until it is struck, each thing comes down when its bolts are knocked out,
//! a blow travels from one thing to the next, and what is gone comes back.

use box3d_rust::types::default_world_def;
use box3d_rust::world::World;
use critter_crash::b3;
use critter_crash::bolts::{Event, Runner, Striker};
use critter_crash::lab::{Sound, STEP};
use critter_crash::rig::Pose;
use critter_crash::room::Room;
use critter_crash::round::Round;
use critter_crash::{yard, Lab, Place, Sticks, Tuning};
use glam::{Vec2, Vec3};

/// The yard with nobody in it.
struct Empty {
    world: World,
    room: Room,
    tuning: Tuning,
    now: f32,
}

impl Empty {
    fn new() -> Empty {
        let mut d = default_world_def();
        d.gravity = b3::v(Vec3::new(0.0, 0.0, -9.8));
        let mut world = World::new(&d);
        let room = yard::build(&mut world);
        Empty {
            world,
            room,
            tuning: Tuning::embedded(),
            now: 0.0,
        }
    }

    fn step(&mut self, strikers: &[Striker]) -> Vec<Event> {
        self.now += STEP;
        self.world.step(STEP, self.tuning.solver.sub_steps);
        let nobody = Runner {
            at: Vec3::new(0.0, 0.0, 200.0),
            radius: 0.9,
            velocity: Vec3::ZERO,
        };
        let ground = self.room.ground.expect("the yard has ground");
        self.room.things.update(
            &mut self.world,
            ground,
            &self.tuning.bolts,
            (self.now, STEP),
            self.room.floor,
            strikers,
            &[],
            &[nobody],
        )
    }

    fn run(&mut self, seconds: f32) -> Vec<Event> {
        (0..(seconds / STEP) as usize)
            .flat_map(|_| self.step(&[]))
            .collect()
    }

    fn find(&self, name: &str) -> usize {
        let all = &self.room.things.all;
        all.iter()
            .position(|t| t.name == name)
            .expect("it is in the yard")
    }

    /// Knocks one bolt of a thing out.
    fn strike(&mut self, thing: usize, bolt: usize) -> Vec<Event> {
        let t = &self.room.things.all[thing];
        let (at, facing) = t.bolt_pose(&self.world, &t.bolts[bolt]);
        self.step(&[Striker {
            at,
            velocity: facing * -5.0,
            radius: 0.1,
        }])
    }
}

fn downed(events: &[Event]) -> Vec<&'static str> {
    let name = |e: &Event| match e {
        Event::Down { name, .. } => Some(*name),
        _ => None,
    };
    events.iter().filter_map(name).collect()
}

#[test]
fn it_stands_until_it_is_struck() {
    let mut yard = Empty::new();
    for _ in 0..(20.0 / STEP) as usize {
        assert_eq!(yard.step(&[]), vec![], "nothing falls by itself");
        for thing in &yard.room.things.all {
            for (bolt, pull) in thing.bolts.iter().zip(thing.pulls(&yard.world)) {
                let name = thing.name;
                let spare = pull < bolt.holds / 1.5;
                assert!(spare, "{name} has some to spare: {pull} of {}", bolt.holds);
            }
        }
    }
}

#[test]
fn one_bolt_holds_the_tower_and_none_does_not() {
    let mut yard = Empty::new();
    let tower = yard.find("TOWER");
    yard.run(0.5);
    yard.strike(tower, 0);
    let events = yard.run(3.0);
    assert_eq!(events, vec![], "the other bolt holds it");
    let mut events = yard.strike(tower, 1);
    events.extend(yard.run(3.5));
    assert_eq!(downed(&events), ["TOWER"]);
    let t = &yard.room.things.all[tower];
    let top = t.parts.last().expect("it has blocks");
    let far = Pose::of(&yard.world, top.body).at - t.middle;
    assert!(far.x > 4.0, "it falls away from its bolts: {far}");
    assert!(far.z < 3.5, "onto the crates: {far}");
    let landed = yard
        .room
        .things
        .all
        .iter()
        .filter(|t| t.name == "CRATES")
        .any(|t| t.parts.iter().any(|p| p.gone) || !yard_is_whole(&yard.world, t));
    assert!(landed, "and onto the crates behind it");
}

fn yard_is_whole(world: &World, thing: &critter_crash::bolts::Thing) -> bool {
    thing
        .parts
        .iter()
        .all(|p| Pose::of(world, p.body).at.distance(p.home()) < 0.4)
}

#[test]
fn every_bolted_thing_comes_down_and_stands_again() {
    for name in ["TOWER", "LOGS", "WEIGHT", "SHED"] {
        let mut yard = Empty::new();
        let thing = yard.find(name);
        yard.run(0.5);
        let mut events = Vec::new();
        for bolt in 0..yard.room.things.all[thing].bolts.len() {
            events.extend(yard.strike(thing, bolt));
        }
        assert!(yard.room.things.all[thing].is_down());
        events.extend(yard.run(25.0));
        assert!(downed(&events).contains(&name), "{name} came down");
        let back = events.iter().any(
            |e| matches!(e, Event::Back { at, .. } if *at == yard.room.things.all[thing].middle),
        );
        assert!(back, "{name} stands again");
        assert!(!yard.room.things.all[thing].is_down());
    }
}

#[test]
fn the_dominoes_let_the_logs_go() {
    let mut yard = Empty::new();
    let row = yard.find("DOMINOES");
    yard.run(0.5);
    let first = yard.room.things.all[row].parts[0].body;
    let push = b3::v(Vec3::new(200.0, 0.0, 0.0));
    let mut events = Vec::new();
    for _ in 0..(0.6 / STEP) as usize {
        box3d_rust::body::body_apply_force_to_center(&mut yard.world, first, push, true);
        events.extend(yard.step(&[]));
    }
    let logs = yard.find("LOGS");
    let mut most = 0.0f32;
    for _ in 0..(6.0 / STEP) as usize {
        events.extend(yard.step(&[]));
        let pulls = yard.room.things.all[logs].pulls(&yard.world);
        most = pulls.into_iter().fold(most, f32::max);
    }
    println!("the gate is pulled with {most:.0} N");
    assert!(
        downed(&events).contains(&"LOGS"),
        "the last one knocks the gate out"
    );
}

/// Running straight on through the crates, it is never held up by what it has knocked down.
#[test]
fn rubble_does_not_hold_the_spider() {
    let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
    let forward = Sticks {
        left: Vec2::Y,
        right: Vec2::Y,
    };
    for _ in 0..(7.0 / STEP) as usize {
        lab.step(forward);
    }
    let at = lab.me.rig.hull_pose(&lab.world).at;
    assert!(at.x > 11.0, "it is through the crates and beyond: {at}");
}

#[test]
fn the_same_sticks_wreck_the_same_yard() {
    let wreck = || {
        let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
        let forward = Sticks {
            left: Vec2::Y,
            right: Vec2::Y * 0.96,
        };
        for _ in 0..(5.0 / STEP) as usize {
            lab.step(forward);
        }
        (lab.run, lab.me.rig.hull_pose(&lab.world).at)
    };
    let (a, b) = (wreck(), wreck());
    assert!(a.0.smashed > 5, "it went through the crates: {:?}", a.0);
    assert_eq!(a, b);
}

/// Whatever is done with the sticks on foot, the rail keeps it in the yard.
#[test]
fn the_rail_keeps_the_spider_in() {
    for lean in [0.55f32, 0.75, 0.9, 1.0] {
        let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
        let sticks = Sticks {
            left: Vec2::Y * lean,
            right: Vec2::Y,
        };
        let mut quick = 0;
        let steps = (20.0 / STEP) as usize;
        for _ in 0..steps {
            lab.step(sticks);
            quick += usize::from(lab.forward_speed() > 2.0);
        }
        assert_eq!(lab.run.falls, 0, "leaning {lean}");
        // Nor does it grind to a stop there.
        let share = quick as f32 / steps as f32;
        println!("leaning {lean}: at speed {share:.2} of the time");
        assert!(lean < 0.8 || share > 0.7, "leaning {lean}: {share}");
    }
}

/// Coming down from a jump beside a pile throws it about, and that is worth points, from
/// nearly wherever it jumps, also when it comes down on the pile. Not from every spot: now and then
/// it slides down the pile too gently to stomp, or hits twice.
#[test]
fn a_jump_lands_with_a_stomp() {
    let both = |x: f32, y: f32| Sticks {
        left: Vec2::new(-x, y),
        right: Vec2::new(x, y),
    };
    let mut landed = 0;
    for spot in 0..12 {
        let from = 4.4 + 0.12 * spot as f32;
        let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
        while lab.me.rig.hull_pose(&lab.world).at.x < from {
            lab.step(both(0.0, 0.8));
        }
        for _ in 0..(0.4 / STEP) as usize {
            lab.step(Sticks::default());
        }
        lab.take_sounds();
        let mut stomps = 0;
        for k in 0..(2.0 / STEP) as usize {
            let pull = (k as f32 * STEP) < 0.1;
            lab.step(both(if pull { 1.0 } else { 0.0 }, 0.0));
            let sounds = lab.take_sounds();
            stomps += sounds.iter().filter(|s| s.0 == Sound::Slam).count();
        }
        assert!(stomps <= 2, "one jump from {from} stomps {stomps} times");
        let score = lab.round.expect("the yard has a round").score;
        landed += usize::from(stomps > 0 && lab.run.smashed >= 3 && score > 0);
    }
    assert!(landed >= 10, "{landed} of 12 jumps throw the pile");
}

#[test]
fn a_chain_is_worth_more_and_nothing_counts_after_time() {
    let t = Tuning::embedded().round;
    let mut round = Round::new(&t);
    for _ in 0..t.chain_step {
        round.count(10, Vec3::ZERO, &t);
    }
    assert_eq!(round.score, 10 * t.chain_step, "the first few count once");
    round.count(10, Vec3::ZERO, &t);
    assert_eq!(round.score, 10 * t.chain_step + 20, "then twice");
    round.step(t.chain_time + 0.01, true);
    assert_eq!(round.times(&t), 1, "a chain left alone ends");
    assert!(round.step(t.seconds, true), "the time is up");
    let score = round.score;
    round.count(10, Vec3::ZERO, &t);
    assert_eq!(round.score, score);
}
