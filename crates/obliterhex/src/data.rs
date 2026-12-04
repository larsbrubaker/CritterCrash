//! The game's data, one module per file under `assets/`:
//!
//! - `tank`: `tank.json`, how the tank walks (walker, gait, posture, legs) and is drawn (its
//!   models).
//! - `view`: `view.json`, the camera, the stick, the light, the ground and the base's look.
//! - `fight`: `fight.json`, the fight (`gfg_combat`) and how it is drawn.
//! - `meshes`: the model files those name.
//! - `color`: `Color`, a colour as the files write it.
//!
//! `Content::embedded` is the copy built into the game (the browser has no folder to read);
//! `Content::load` reads a folder, so a designer's change shows on the desktop with no rebuild.
//! Both refuse, in words naming the file and the setting, anything that cannot work.

mod color;
pub mod fight;
pub mod meshes;
pub mod tank;
pub mod view;

use std::path::Path;

pub use color::Color;
pub use fight::{BurstLook, FightDef, FoeLook, SalvageLook, ShotLook};
pub use meshes::Meshes;
pub use tank::{
    BodyDef, GaitDef, LegDef, ModelPlace, PostureDef, ShadowDef, SpanPlace, TankDef, TankLook,
};
pub use view::{BaseDef, GroundDef, LightDef, StickLook, ViewDef};

/// Everything the game reads.
#[derive(Clone, Debug)]
pub struct Content {
    pub tank: TankDef,
    pub view: ViewDef,
    pub fight: FightDef,
    pub meshes: Meshes,
}

const TANK: &str = include_str!("../../../assets/tank.json");
const VIEW: &str = include_str!("../../../assets/view.json");
const FIGHT: &str = include_str!("../../../assets/fight.json");

impl Content {
    /// The content built into the game.
    pub fn embedded() -> Result<Content, String> {
        let (tank, view, fight) = Content::parse(TANK, VIEW, FIGHT)?;
        let meshes = Meshes::embedded(tank.look.meshes().into_iter().chain(fight.meshes()))?;
        Ok(Content {
            tank,
            view,
            fight,
            meshes,
        })
    }

    /// The content in the folder `assets`.
    pub fn load(assets: &Path) -> Result<Content, String> {
        let read = |name: &str| {
            std::fs::read_to_string(assets.join(name))
                .map_err(|e| format!("{}: {e}", assets.join(name).display()))
        };
        let (tank, view, fight) = Content::parse(
            &read("tank.json")?,
            &read("view.json")?,
            &read("fight.json")?,
        )?;
        let meshes = Meshes::load(assets, tank.look.meshes().into_iter().chain(fight.meshes()))?;
        Ok(Content {
            tank,
            view,
            fight,
            meshes,
        })
    }

    /// The three files' text, read and checked, each alone and against each other.
    pub fn parse(
        tank: &str,
        view: &str,
        fight: &str,
    ) -> Result<(TankDef, ViewDef, FightDef), String> {
        let tank: TankDef = serde_json::from_str(tank).map_err(|e| format!("tank.json: {e}"))?;
        tank.check().map_err(|e| format!("tank.json: {e}"))?;
        let view: ViewDef = serde_json::from_str(view).map_err(|e| format!("view.json: {e}"))?;
        view.check().map_err(|e| format!("view.json: {e}"))?;
        let fight: FightDef =
            serde_json::from_str(fight).map_err(|e| format!("fight.json: {e}"))?;
        fight.check().map_err(|e| format!("fight.json: {e}"))?;
        let (body, walker) = (fight.arena.fighter.radius, tank.walker.radius);
        if body != walker {
            return Err(format!(
                "fight.json: the fighter's radius ({body}) must be tank.json's walker radius ({walker}): they are the same body"
            ));
        }
        Ok((tank, view, fight))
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
