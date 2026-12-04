//! Every number the prototype runs on, read from `lab.json` (built in; the desktop window can read
//! a copy from disk instead, so a change shows on the next start with no rebuild). Lengths are
//! metres, masses kilograms, times seconds, angles degrees in the file.

use serde::Deserialize;

/// The whole file.
#[derive(Clone, Debug, Deserialize)]
pub struct Tuning {
    pub body: BodyTuning,
    pub leg: LegTuning,
    pub servo: ServoTuning,
    pub gait: GaitTuning,
    pub drive: DriveTuning,
    pub assist: AssistTuning,
    pub moves: MoveTuning,
    pub camera: CameraTuning,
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
    /// How far from the hull's centre a foot stands at rest.
    pub rest_radius: f32,
    pub foot_friction: f32,
    /// [lower, upper] degrees for each joint.
    pub coxa_limits: [f32; 2],
    pub femur_limits: [f32; 2],
    pub knee_limits: [f32; 2],
}

/// The joints' motors: each turns toward its target at `gain` times the angle still to go,
/// no faster than `max_speed`, pushing with at most its torque.
#[derive(Clone, Debug, Deserialize)]
pub struct ServoTuning {
    pub gain: f32,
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
    /// Full sticks, metres a second.
    pub walk_speed: f32,
    /// Full turn, degrees a second.
    pub turn_rate: f32,
    pub crab_speed: f32,
    /// How fast speed changes, metres a second each second.
    pub accel: f32,
    /// How far ahead of the hull, in seconds of its velocity, the legs aim it.
    pub lead_time: f32,
}

/// The balance assist (see Docs/PROTO_PHYSICS.md): springs on the hull while feet are down.
#[derive(Clone, Debug, Deserialize)]
pub struct AssistTuning {
    /// 0 (the legs do everything) to 1.
    pub level: f32,
    /// How much of the spider's weight the assist holds up at level 1.
    pub weight_share: f32,
    pub height_hertz: f32,
    pub tilt_hertz: f32,
    pub damping: f32,
    /// How fast it steers the hull's velocity toward the sticks', per second.
    pub speed_rate: f32,
    pub turn_rate: f32,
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
    pub dash_speed: f32,
    pub dash_time: f32,
    /// Slide stop: how far the hull drops and how long the skid lasts.
    pub slide_drop: f32,
    pub slide_time: f32,
    /// Rear up: how far the front tilts up (degrees) and the hull rises.
    pub rear_tilt: f32,
    pub rear_rise: f32,
    /// Slam: how hard the front comes down (metres a second) and the motors' boost.
    pub slam_speed: f32,
    pub slam_time: f32,
    /// Jump: the speed up it leaves with.
    pub jump_speed: f32,
    pub jump_time: f32,
    pub hunker_drop: f32,
    /// Spin: degrees a second, for how long.
    pub spin_rate: f32,
    pub spin_time: f32,
    /// Motors' strength while a trick needs it, times their usual torque.
    pub boost: f32,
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
