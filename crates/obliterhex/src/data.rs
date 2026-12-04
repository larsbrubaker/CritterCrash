//! The game's data: `assets/tank.json` (how the tank walks, its legs, and the proxy parts it is
//! drawn with) and `assets/view.json` (the camera, the stick, the light, the ground and the
//! base). `Content::embedded` is the copy built into the game (the browser has no folder to read);
//! `Content::load` reads a folder, so a designer's change shows on the desktop with no rebuild.
//! Both refuse, in words naming the file and the setting, anything that cannot work.

use std::path::Path;

use gfg_anim::legs::{GaitSpec, LegSpec, PostureSpec};
use gfg_drive::{StickSettings, WalkerSpec};
use gfg_scene::{srgb, FollowSpec, Shape};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;

/// A colour as a designer writes it, `"#rrggbb"` sRGB, read into linear light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub Vec3);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let hex = s
            .strip_prefix('#')
            .filter(|h| h.len() == 6)
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| {
                serde::de::Error::custom(format!("a colour is written \"#rrggbb\", not \"{s}\""))
            })?;
        Ok(Color(srgb(hex)))
    }
}

/// The tank's body.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyDef {
    /// The body's centre above the ground standing, metres.
    pub height: f32,
}

/// How the body carries itself over its legs, as `gfg_anim::legs::PostureSpec`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostureDef {
    pub frequency: f32,
    pub damping: f32,
    pub bob: f32,
    pub shift: f32,
    pub pitch_per_accel: f32,
    pub roll_per_turn: f32,
    pub max_tilt: f32,
    pub breath: f32,
    pub breath_period: f32,
}

/// The gait, as `gfg_anim::legs::GaitSpec`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaitDef {
    pub step_time: f32,
    pub step_height: f32,
    pub trigger: f32,
    pub settle: f32,
    pub lead: f32,
}

/// One left leg; the right side mirrors it and steps with the other group.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegDef {
    /// Where it joins the body, from the body's centre, metres (x forward, y left, z up).
    pub hip: [f32; 3],
    /// Where its foot rests on the ground, from under the body's centre.
    pub rest: [f32; 2],
    pub upper: f32,
    pub lower: f32,
    /// 0 or 1: which tripod it steps with.
    pub group: usize,
}

/// How the legs are drawn.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegLook {
    pub upper_thickness: f32,
    pub lower_thickness: f32,
    pub hip_size: [f32; 3],
    pub knee_size: f32,
    pub foot_size: f32,
    pub leg: Color,
    pub joint: Color,
    pub foot: Color,
}

/// A proxy part of the tank's body, in the body's frame.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartDef {
    pub shape: ShapeName,
    pub at: [f32; 3],
    pub size: [f32; 3],
    /// Degrees about x, y and z, applied in that order.
    #[serde(default)]
    pub turn: [f32; 3],
    pub color: Color,
    /// 0 lit, 1 a light of its own.
    #[serde(default)]
    pub glow: f32,
}

impl PartDef {
    /// From the shape's unit frame to the body's frame.
    pub fn local(&self) -> Mat4 {
        let [x, y, z] = self.turn.map(f32::to_radians);
        Mat4::from_scale_rotation_translation(
            Vec3::from(self.size),
            Quat::from_euler(EulerRot::XYZ, x, y, z),
            Vec3::from(self.at),
        )
    }
}

/// A shape's name in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeName {
    Box,
    Cylinder,
    Dome,
}

impl ShapeName {
    pub fn shape(self) -> Shape {
        match self {
            ShapeName::Box => Shape::Box,
            ShapeName::Cylinder => Shape::Cylinder,
            ShapeName::Dome => Shape::Dome,
        }
    }
}

/// A dark patch on the ground under the body, so the tank stands on the ground rather than
/// floating over it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowDef {
    /// Across (forward, sideways), metres.
    pub size: [f32; 2],
    pub color: Color,
}

/// `assets/tank.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TankDef {
    pub walker: WalkerSpec,
    pub body: BodyDef,
    pub posture: PostureDef,
    pub gait: GaitDef,
    pub legs: Vec<LegDef>,
    pub shadow: ShadowDef,
    pub leg_look: LegLook,
    pub parts: Vec<PartDef>,
}

impl TankDef {
    /// The legs for the gait: each left leg and its mirror on the right, which steps with the
    /// other group, so the two tripods alternate.
    pub fn leg_specs(&self) -> Vec<LegSpec> {
        let mut out = Vec::new();
        for l in &self.legs {
            for (mirror, group) in [(1.0, l.group), (-1.0, 1 - l.group.min(1))] {
                out.push(LegSpec {
                    hip: Vec3::new(l.hip[0], l.hip[1] * mirror, l.hip[2] + self.body.height),
                    rest: Vec2::new(l.rest[0], l.rest[1] * mirror),
                    upper: l.upper,
                    lower: l.lower,
                    group,
                });
            }
        }
        out
    }

    /// The gait settings.
    pub fn gait_spec(&self) -> GaitSpec {
        let g = self.gait;
        GaitSpec {
            step_time: g.step_time,
            step_height: g.step_height,
            trigger: g.trigger,
            settle: g.settle,
            lead: g.lead,
        }
    }

    /// The posture settings.
    pub fn posture_spec(&self) -> PostureSpec {
        let p = self.posture;
        PostureSpec {
            frequency: p.frequency,
            damping: p.damping,
            bob: p.bob,
            shift: p.shift,
            pitch_per_accel: p.pitch_per_accel,
            roll_per_turn: p.roll_per_turn,
            max_tilt: p.max_tilt,
            breath: p.breath,
            breath_period: p.breath_period,
        }
    }

    fn check(&self) -> Result<(), String> {
        self.walker.check()?;
        let b = self.body;
        if !positive(b.height) {
            return Err("the body's height must be above 0".into());
        }
        let p = self.posture;
        if !(positive(p.frequency) && positive(p.damping)) {
            return Err("the posture's frequency and damping must be above 0".into());
        }
        if !(not_negative(p.max_tilt) && p.max_tilt < 1.2) {
            return Err("the posture's most tilt must be from 0 up to 1.2 radians".into());
        }
        if [
            p.bob,
            p.shift,
            p.pitch_per_accel,
            p.roll_per_turn,
            p.breath,
            p.breath_period,
        ]
        .iter()
        .any(|v| !not_negative(*v))
        {
            return Err(
                "the posture's bob, shift, pitch, roll and breath settings must not be below 0"
                    .into(),
            );
        }
        let g = self.gait;
        if !(positive(g.step_time)
            && not_negative(g.step_height)
            && positive(g.trigger)
            && positive(g.settle)
            && not_negative(g.lead))
        {
            return Err("the gait's step time, trigger and settle must be above 0, and its step height and lead not below 0".into());
        }
        if self.legs.is_empty() {
            return Err("the tank needs legs".into());
        }
        for (i, l) in self.legs.iter().enumerate() {
            if l.group > 1 {
                return Err(format!(
                    "leg {i}: its group must be 0 or 1 (one of the two tripods)"
                ));
            }
            if !(positive(l.upper) && positive(l.lower)) {
                return Err(format!(
                    "leg {i}: its upper and lower lengths must be above 0"
                ));
            }
            let hip = Vec3::new(l.hip[0], l.hip[1], l.hip[2] + b.height);
            let rest = Vec3::new(l.rest[0], l.rest[1], 0.0);
            if (rest - hip).length() >= l.upper + l.lower {
                return Err(format!("leg {i}: its rest point is out of its reach"));
            }
        }
        for (i, p) in self.parts.iter().enumerate() {
            if p.size.iter().any(|s| !positive(*s)) {
                return Err(format!("part {i}: its size must be above 0 on every axis"));
            }
        }
        Ok(())
    }
}

/// How the stick is drawn.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickLook {
    pub ring: Color,
    pub knob: Color,
}

/// The light.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightDef {
    pub sun_direction: [f32; 3],
    pub sun: Color,
    pub sun_strength: f32,
    pub sky: Color,
    pub ground: Color,
    pub background: Color,
}

/// The endless ground: checker tiles, and rubble scattered by a seed.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundDef {
    /// A tile's side, metres.
    pub tile: f32,
    /// How far from the camera's focus tiles are drawn, metres.
    pub reach: f32,
    pub colors: Vec<Color>,
    /// The share of tiles with a piece of rubble on them, 0 to 1.
    pub rubble_chance: f32,
    pub rubble_colors: Vec<Color>,
    pub seed: u64,
}

/// The home base the tank starts on.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseDef {
    pub radius: f32,
    pub pad: Color,
    pub ring: Color,
    pub posts: u32,
}

/// `assets/view.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewDef {
    /// Simulation ticks a second.
    pub tick_rate: u32,
    pub camera: FollowSpec,
    pub stick: StickSettings,
    pub stick_look: StickLook,
    pub gamepad_dead_zone: f64,
    pub light: LightDef,
    pub ground: GroundDef,
    pub base: BaseDef,
}

impl ViewDef {
    fn check(&self) -> Result<(), String> {
        if !(10..=240).contains(&self.tick_rate) {
            return Err("the tick rate must be from 10 to 240 a second".into());
        }
        self.camera.check()?;
        self.stick.check()?;
        if !(0.0..0.9).contains(&self.gamepad_dead_zone) {
            return Err("the gamepad's dead zone must be from 0 up to 0.9".into());
        }
        let g = &self.ground;
        if !(positive(g.tile) && g.reach >= g.tile) {
            return Err("the ground's tile must be above 0 and its reach at least one tile".into());
        }
        if g.colors.is_empty() || g.rubble_colors.is_empty() {
            return Err("the ground needs at least one tile colour and one rubble colour".into());
        }
        if !(0.0..=1.0).contains(&g.rubble_chance) {
            return Err("the rubble chance must be from 0 to 1".into());
        }
        if !positive(self.base.radius) {
            return Err("the base's radius must be above 0".into());
        }
        Ok(())
    }
}

/// Everything the game reads.
#[derive(Clone, Debug)]
pub struct Content {
    pub tank: TankDef,
    pub view: ViewDef,
}

const TANK: &str = include_str!("../../../assets/tank.json");
const VIEW: &str = include_str!("../../../assets/view.json");

impl Content {
    /// The content built into the game.
    pub fn embedded() -> Result<Content, String> {
        Content::parse(TANK, VIEW)
    }

    /// The content in the folder `assets`.
    pub fn load(assets: &Path) -> Result<Content, String> {
        let read = |name: &str| {
            std::fs::read_to_string(assets.join(name))
                .map_err(|e| format!("{}: {e}", assets.join(name).display()))
        };
        Content::parse(&read("tank.json")?, &read("view.json")?)
    }

    /// Content from the two files' text, checked.
    pub fn parse(tank: &str, view: &str) -> Result<Content, String> {
        let tank: TankDef = serde_json::from_str(tank).map_err(|e| format!("tank.json: {e}"))?;
        tank.check().map_err(|e| format!("tank.json: {e}"))?;
        let view: ViewDef = serde_json::from_str(view).map_err(|e| format!("view.json: {e}"))?;
        view.check().map_err(|e| format!("view.json: {e}"))?;
        Ok(Content { tank, view })
    }
}

/// A number above 0 (not NaN, not infinite): the test every size and rate in the content passes.
fn positive(v: f32) -> bool {
    v.is_finite() && v > 0.0
}

/// 0 or above (not NaN, not infinite).
fn not_negative(v: f32) -> bool {
    v.is_finite() && v >= 0.0
}
