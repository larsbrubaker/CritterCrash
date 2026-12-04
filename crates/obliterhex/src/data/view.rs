//! `assets/view.json`: the camera, the stick, the light, the ground and how the base is drawn.

use gfg_drive::StickSettings;
use gfg_scene::FollowSpec;
use serde::Deserialize;

use super::{positive, Color};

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

/// How the home base is drawn; where it is and how big is the fight's haven (`fight.json`).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseDef {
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
    pub(crate) fn check(&self) -> Result<(), String> {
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
        Ok(())
    }
}
