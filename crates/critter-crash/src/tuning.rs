//! Every number the prototype runs on, read from `lab.json` (built in; the desktop window can read
//! a copy from disk instead, so a change shows on the next start with no rebuild). Lengths are
//! metres, masses kilograms, times seconds, angles degrees in the file.

use serde::Deserialize;

/// The whole file.
#[derive(Clone, Debug, Deserialize)]
pub struct Tuning {
    pub body: BodyTuning,
    pub leg: LegTuning,
    pub solver: SolverTuning,
    pub servo: ServoTuning,
    pub gait: GaitTuning,
    pub drive: DriveTuning,
    pub balance: BalanceTuning,
    pub assist: AssistTuning,
    pub moves: MoveTuning,
    pub rollers: RollerTuning,
    pub feel: FeelTuning,
    pub bolts: BoltTuning,
    pub round: RoundTuning,
    pub brawl: BrawlTuning,
    pub fight: FightTuning,
    pub grip: GripTuning,
    pub combos: Vec<ComboTuning>,
    pub camera: CameraTuning,
    pub hand: HandTuning,
}

/// The hull: a flat hexagonal prism.
#[derive(Clone, Debug, Deserialize)]
pub struct BodyTuning {
    /// Centre to corner.
    pub radius: f32,
    pub thickness: f32,
    pub mass: f32,
    /// The hull's centre above the ground, standing.
    pub height: f32,
    pub friction: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LegTuning {
    /// The coxa joints' distance from the hull's centre (at its corners).
    pub mount_radius: f32,
    pub coxa: f32,
    pub femur: f32,
    pub tibia: f32,
    /// The boot's radius.
    pub foot: f32,
    /// The links' radius.
    pub thickness: f32,
    /// Coxa, femur, tibia (with its boot).
    pub masses: [f32; 3],
    /// Added to every link's resistance to turning, kilogram square metres: what a geared motor's
    /// spinning rotor gives a real robot's joint. The links are so light beside the forces they
    /// carry that without it Box3D cannot hold them straight, and the joints pull apart.
    pub armature: f32,
    /// How far from the hull's centre a foot stands at rest.
    pub rest_radius: f32,
    pub foot_friction: f32,
    /// [lower, upper] degrees for each joint.
    pub coxa_limits: [f32; 2],
    pub femur_limits: [f32; 2],
    pub knee_limits: [f32; 2],
}

/// How rigidly Box3D holds the legs' joints together.
#[derive(Clone, Debug, Deserialize)]
pub struct SolverTuning {
    /// Box3D's sub-steps in one step of the lab. A joint can be held no stiffer than a quarter of
    /// the sub-steps' rate (120 cycles a second at 4, 180 at 6), so more make a more rigid leg.
    pub sub_steps: i32,
    /// How stiffly a joint's two ends are held together, cycles a second, and how damped.
    pub joint_hertz: f32,
    pub joint_damping: f32,
}

/// The joints' motors: each turns with its target (`follow`) and toward it at `gain` times the
/// angle still to go, no faster than `max_speed`, pushing with at most its torque.
#[derive(Clone, Debug, Deserialize)]
pub struct ServoTuning {
    pub gain: f32,
    /// The share of the target's own speed the motor turns at, 0 to 1: at 0 a joint only chases
    /// its target and is always behind it.
    pub follow: f32,
    /// Radians a second.
    pub max_speed: f32,
    /// Newton metres: coxa, femur, knee.
    pub torque: [f32; 3],
}

/// `gfg_anim::GaitSpec`'s numbers.
#[derive(Clone, Debug, Deserialize)]
pub struct GaitTuning {
    pub step_time: f32,
    pub step_height: f32,
    pub trigger: f32,
    pub settle: f32,
    pub lead: f32,
    pub clearance: f32,
    pub min_step_time: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DriveTuning {
    /// Full sticks, metres a second, whichever way they point.
    pub walk_speed: f32,
    /// Full turn, degrees a second, and how fast the turn asked for may change, degrees a second
    /// each second.
    pub turn_rate: f32,
    pub turn_accel: f32,
    /// How the sticks' difference becomes a turn: the first part of it that asks for nothing, and
    /// the power the rest is raised to (over 1, the first half of the travel turns gently and
    /// the last half fast).
    pub turn_dead: f32,
    pub turn_curve: f32,
    /// How fast speed changes, metres a second each second.
    pub accel: f32,
}

/// How the legs carry the hull (`controller`): what the whole spider is asked to do, and the
/// feet's limits.
#[derive(Clone, Debug, Deserialize)]
pub struct BalanceTuning {
    /// How stiffly the hull is held at its height and level (cycles a second), and how damped.
    pub height_hertz: f32,
    pub tilt_hertz: f32,
    pub damping: f32,
    /// How fast a pose is taken: the hull's height, metres a second, and its tilt, degrees a second.
    pub rise_speed: f32,
    pub lean_speed: f32,
    /// How fast the velocity is steered toward the sticks', per second, and the most
    /// acceleration asked for, metres a second each second.
    pub speed_rate: f32,
    pub accel: f32,
    /// Standing: below `rest_speed` it holds its place, pulled back at `hold_rate` per second
    /// squared.
    pub rest_speed: f32,
    pub hold_rate: f32,
    /// How fast a lasting shortfall in speed adds push, per second squared.
    pub learn_rate: f32,
    /// How fast the turn is steered toward the sticks', per second.
    pub turn_rate: f32,
    /// How hard it is pulled to the heading it should have, per second squared, and the furthest
    /// that may run ahead of the one it has, radians.
    pub heading_rate: f32,
    pub most_ahead: f32,
    /// The spider's resistance to tipping and to turning, kilogram square metres.
    pub inertia: [f32; 2],
    /// The most the legs lift with, times the spider's weight.
    pub most_lift: f32,
    /// A leap: how fast the upward speed is driven to the leap's, per second.
    pub leap_rate: f32,
    /// The share of a boot's friction the controller counts on.
    pub grip_share: f32,
    /// The most one foot carries, newtons.
    pub most_load: f32,
    /// A standing leg's motors also hold its joints near where they should be, this weakly
    /// (times their usual torque): it damps the leg.
    pub stance_servo: f32,
    /// A leg coming down to land turns its joints this weakly (times their usual torque).
    pub landing_servo: f32,
    /// The fastest a boot in the air is led to where it is wanted, metres a second, as the hull
    /// sees it.
    pub foot_speed: f32,
    /// A leg the gait lifts keeps carrying while fewer than `least_feet` others have landed,
    /// for at most `hold_time` seconds.
    pub least_feet: usize,
    pub hold_time: f32,
    /// A foot the gait has planted but that touches nothing reaches this far down for ground.
    pub reach_down: f32,
    /// How far a standing foot may be from where the gait planted it, metres, before the
    /// gait is told where it really is.
    pub foot_slip: f32,
    /// Where a front leg's boot is held when raised and when it strikes: forward, out to its
    /// side, up, from the hull's centre.
    pub arm_raise: [f32; 3],
    pub arm_strike: [f32; 3],
    pub arm_swing: [f32; 3],
}

/// The balance assist (`controller`): an outside hand on the hull while feet are down.
#[derive(Clone, Debug, Deserialize)]
pub struct AssistTuning {
    /// The share of what the spider needs that the hand gives: 0 (the legs do everything) to 1.
    pub level: f32,
    /// Its share of the turn, at any level but 0.
    pub turn: f32,
    /// Feet on something before it helps.
    pub min_feet: usize,
}

/// The tricks (Docs/PROTO_PHYSICS.md, "Controls").
#[derive(Clone, Debug, Deserialize)]
pub struct MoveTuning {
    /// Sticks past this count as pushed fully.
    pub full: f32,
    /// A stick counts as moved this far to start or end a gesture.
    pub flick: f32,
    /// Seconds a gesture may take.
    pub window: f32,
    /// Gear up: top speed, and seconds held at full to reach it.
    pub gear_speed: f32,
    pub gear_time: f32,
    /// Dash: the speed it lunges to, for how long, how hard the legs may push for it (times
    /// the usual), and the speed upward it hops with.
    pub dash_speed: f32,
    pub dash_time: f32,
    pub dash_push: f32,
    pub dash_hop: f32,
    /// The thruster's burn in a dash: the acceleration it gives, metres a second each second,
    /// and how long it burns, seconds.
    pub dash_thrust: f32,
    pub dash_burn: f32,
    /// Slide stop: how far the hull drops and how long the skid lasts.
    pub slide_drop: f32,
    pub slide_time: f32,
    /// Rear up: how far the front tilts up (degrees) and the hull rises.
    pub rear_tilt: f32,
    pub rear_rise: f32,
    /// Slam: how long the front legs strike for.
    pub slam_time: f32,
    /// Jump: the speed up the legs push to, how long they push, and how long the trick lasts.
    pub jump_speed: f32,
    pub jump_push: f32,
    pub jump_time: f32,
    pub hunker_drop: f32,
    /// Leg spin: how long once round takes, how long its hop pushes off, how fast up, and how far
    /// its legs are tucked up.
    pub spin_time: f32,
    pub spin_push: f32,
    pub spin_hop: f32,
    pub spin_tuck: f32,
    /// When its legs come down again to land.
    pub spin_legs: f32,
    /// Shock wave: seconds to charge it fully, the least that counts (a shorter squeeze is a launch), how long it lasts and how
    /// fast the spider hops with it.
    pub charge_time: f32,
    pub charge_least: f32,
    pub shock_time: f32,
    pub shock_hop: f32,
    /// Motors' strength while a trick needs it, times their usual torque.
    pub boost: f32,
}

/// The rollers (`room::Enemy`).
#[derive(Clone, Debug, Deserialize)]
pub struct RollerTuning {
    /// How near the spider must be for a roller to come at it, metres.
    pub sight: f32,
    /// The speed it rolls up to, and how fast it gets there.
    pub speed: f32,
    pub accel: f32,
    /// The change of speed in one step that pops it, metres a second.
    pub pop_blow: f32,
    /// It also bursts when it comes this near the hull's rim, metres.
    pub touch: f32,
}

/// Things that come apart (`bolts`).
#[derive(Clone, Debug, Deserialize)]
pub struct BoltTuning {
    /// The size of a bolt's head, and how near a striker must come to it to hit it, metres.
    pub radius: f32,
    pub touch: f32,
    /// How fast a striker must be going to knock one out, metres a second.
    pub strike: f32,
    /// How long a striker must lean on one to work it out, or the runner on a
    /// loose part to shift it, however slowly they came, seconds.
    pub lean: f32,
    /// How far from where a slam lands it knocks them out, metres.
    pub slam_reach: f32,
    /// The change of speed in one step that breaks a free part from its neighbours, metres a second.
    pub shatter: f32,
    /// How far a free part must be moved to count as knocked, metres.
    pub knocked: f32,
    /// How long after that it can be walked into without bursting, seconds.
    pub grace: f32,
    /// How long after a thing comes down whatever of it was left untouched starts to go too, seconds.
    pub linger: f32,
    /// How long after the last of a thing is gone it stands again, seconds.
    pub back_after: f32,
    /// When a thing comes down, time runs at `slow` of its usual rate for `slow_time` seconds.
    pub slow: f32,
    pub slow_time: f32,
    /// A runner that comes at a loose part at `kick_from` metres a second or more throws it, at
    /// `kick` times its own speed; at `crush` or more a part no longer than `crush_size` metres
    /// breaks there and then.
    pub kick_from: f32,
    pub kick: f32,
    pub crush: f32,
    pub crush_size: f32,
    /// The heaviest part that is thrown at the full speed, kilograms: twice as heavy goes half
    /// as fast.
    pub light: f32,
    /// Something thrown has landed when its speed changes this much in a step, metres a second: it
    /// throws what is loose this far from its side, at this speed.
    pub land: f32,
    pub land_reach: f32,
    pub land_throw: f32,
}

/// The fighting moves (`fight`).
#[derive(Clone, Debug, Deserialize)]
pub struct FightTuning {
    /// How hard a leg spin is pulled to where it should be by now, per second.
    pub spin_pull: f32,
    /// How far from the hull's middle it reaches, and how fast it bats things away.
    pub spin_reach: f32,
    pub spin_throw: f32,
    /// A shock wave's reach and the speed it throws at, with the least charge and the most; how much
    /// of that goes up; and how much of the reach knocks bolts out.
    pub shock_reach: [f32; 2],
    pub shock_throw: [f32; 2],
    pub shock_lift: f32,
    pub shock_bolts: f32,
    /// The launch: its reach, and how fast it draws things in and throws them up.
    pub launch_reach: f32,
    pub launch_in: f32,
    pub launch_up: f32,
    /// The most seconds between the moves of a combo, and from its last to what that hits.
    pub combo_gap: f32,
}

/// Grab and throw (`grip`).
#[derive(Clone, Debug, Deserialize)]
pub struct GripTuning {
    /// How far off something may be to be picked up, metres, and the longest and heaviest that can.
    pub reach: f32,
    pub longest: f32,
    pub heaviest: f32,
    /// How far ahead of the hull's middle it is carried.
    pub back: f32,
    /// How fast it is pulled to where it is carried, per second, and at the most, metres a second.
    pub pull: f32,
    pub fastest: f32,
    /// How fast it is thrown over the ground, metres a second, and how many times that after a spin.
    pub throw: f32,
    pub swung: f32,
    /// A throw goes at what is within this much of the way it faces (a cosine) and this near.
    pub cone: f32,
    pub far: f32,
    /// How long the grab and the throw show, seconds.
    pub time: f32,
}

/// Moves in a row that are worth something (`combo`): their names, as `Trick::name` has them.
#[derive(Clone, Debug, Deserialize)]
pub struct ComboTuning {
    pub name: String,
    pub moves: Vec<String>,
    pub points: u32,
}

/// A round in the yard (`round`).
#[derive(Clone, Debug, Deserialize)]
pub struct RoundTuning {
    pub seconds: f32,
    /// Points for a piece knocked, a big piece, a bolt out, and a thing brought down.
    pub piece: u32,
    pub big: u32,
    pub bolt: u32,
    pub down: u32,
    /// A chain lasts this long after the last thing that counted, seconds; every `chain_step`
    /// of them the points are worth one time more, up to `most` times.
    pub chain_time: f32,
    pub chain_step: u32,
    pub most: u32,
    /// The scores for a bronze, a silver and a gold nut.
    pub medals: [u32; 3],
}

/// A brawl (`brawl`). How far a blow throws a critter grows with how loose its bolts are, from 0
/// (all tight) up.
#[derive(Clone, Debug, Deserialize)]
pub struct BrawlTuning {
    /// The match: how long, and the knock-outs that win it before that.
    pub seconds: f32,
    pub win: i32,
    /// The deck: how far it reaches either way of its middle, up the screen and across it, metres.
    pub half: [f32; 2],
    /// A blow throws a rival at its own speed times `blow` times (`least` and how loose it is), and
    /// upward by `lift` of what it does to other things.
    pub blow: f32,
    pub least: f32,
    pub lift: f32,
    /// How much looser a blow of 10 metres a second makes it, and the loosest it gets.
    pub hurt: f32,
    pub most: f32,
    /// Running into a rival faster than this is a blow too, and what share of that speed it is.
    pub ram_from: f32,
    pub ram: f32,
    /// What share of its speed something thrown hits with.
    pub thrown: f32,
    /// How long a blow leaves a critter reeling, all tight and as loose as it gets, seconds, and how
    /// hard its legs push meanwhile.
    pub reel: [f32; 2],
    pub reel_push: f32,
    /// How long before it can be hit again, and after coming back, seconds.
    pub again: f32,
    pub safe: f32,
    /// How long after a blow a fall still counts as its doing, seconds.
    pub credit: f32,
    /// The picture all share: how far back it stands, and more for each metre between them.
    pub camera_near: f32,
    pub camera_wide: f32,
    pub camera_far: f32,
    pub camera_follow: f32,
    /// How far back it stands behind a player who is alone.
    pub solo_near: f32,
    /// The computer's critter: the seconds it waits between attacks, how near the edge it goes,
    /// metres, and how close it comes to hit.
    pub bot_rest: [f32; 2],
    pub bot_edge: f32,
    pub bot_near: f32,
}

/// What counts as an event worth showing and buzzing.
#[derive(Clone, Debug, Deserialize)]
pub struct FeelTuning {
    /// The change of the hull's speed in one step that is a blow, metres a second.
    pub blow: f32,
    /// How far a breakable must be knocked from its place to count as smashed, metres.
    pub knocked: f32,
    /// A breakable whose centre comes this near the hull's is smashed too, metres (about the
    /// hull's rim): nothing wedges under the hull or between it and a leg.
    pub trample: f32,
    /// How long after it is knocked a breakable bursts and is gone, seconds.
    pub burst_after: f32,
    /// The world stops for a moment when something is hit hard, seconds, and not again until
    /// `stop_apart` seconds later.
    pub stop: f32,
    pub stop_apart: f32,
    /// How far a blow shakes the camera, metres at the most, and how fast that dies away (per
    /// second).
    pub shake: f32,
    pub shake_ease: f32,
    /// A slam lands this long after it starts, seconds. It throws loose things this fast.
    pub slam_lands: f32,
    pub slam_throw: f32,
    /// Coming down faster than `stomp_from` metres a second, and then slowed to `stomp_broken` of
    /// that, is a stomp: how far it reaches and
    /// how fast it throws loose things.
    pub stomp_from: f32,
    pub stomp_broken: f32,
    pub stomp_reach: f32,
    pub stomp_throw: f32,
    /// A rail this near ahead turns the spider along itself, metres, and how fast at the most,
    /// degrees a second.
    pub rail_near: f32,
    pub rail_turn: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CameraTuning {
    pub pitch_degrees: f32,
    pub fov_degrees: f32,
    /// Distance at rest and at the top speed.
    pub near: f32,
    pub far: f32,
    /// The speed at which it is all the way out.
    pub far_speed: f32,
    /// How quickly it follows: turn, distance (per second).
    pub turn_follow: f32,
    pub zoom_follow: f32,
    /// How far ahead of the spider it looks, metres at the top speed.
    pub look_ahead: f32,
    /// How much further back it stands in a window half as wide as it is high.
    pub upright: f32,
    /// In a wide picture (1.6 times as wide as high, or more) it looks lower, at `wide_pitch`, and
    /// this much further ahead: a phone held sideways shows little of what is in front otherwise.
    pub wide_pitch: f32,
    pub wide_ahead: f32,
}

/// One hand's steering (`steer`) and how the spider answers it.
#[derive(Clone, Debug, Deserialize)]
pub struct HandTuning {
    /// The first part of a full push that asks for nothing.
    pub dead: f32,
    /// How far a finger may stray and still be holding still, in reaches, and how long it must.
    pub still: f32,
    pub hold_time: f32,
    /// A flick: this far, in reaches, in the last `flick_time` seconds on the screen.
    pub flick_reach: f32,
    pub flick_time: f32,
    /// The lean that asks for nothing, and for a full push, degrees.
    pub tilt_dead: f32,
    pub tilt_full: f32,
    /// How fast it turns to face the way it is sent: its rate for each radian it is off (per
    /// second), and at the most, degrees a second.
    pub turn_gain: f32,
    pub turn_rate: f32,
    /// How fast a pounce may carry it sideways while it is still turning, metres a second.
    pub pounce_side: f32,
}

impl Tuning {
    /// The built-in tuning.
    pub fn embedded() -> Tuning {
        Tuning::parse(include_str!("../lab.json")).expect("the built-in lab.json parses")
    }

    pub fn parse(text: &str) -> Result<Tuning, String> {
        serde_json::from_str(text).map_err(|e| format!("lab.json: {e}"))
    }
}
