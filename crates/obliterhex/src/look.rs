//! The scene a frame shows, built from the game: the ground and the base (`ground`), the tank
//! (`tank`) and the fight (`fight`). Every shape, colour and model placement comes from the data
//! (`data.rs`). The models are read once and handed to the renderer (`Models::register`); the
//! scene names them by the ids it answered.

mod fight;
mod ground;
mod tank;

use gfg_scene::{Light, Model, ModelId, Scene, SceneRenderer};
use glam::Vec3;

use crate::data::Content;
use crate::game::Game;

/// The renderer's ids for the content's models.
#[derive(Clone, Debug)]
pub struct Models {
    pub hull: ModelId,
    pub gun: ModelId,
    pub upper: ModelId,
    pub lower: ModelId,
    /// One per kind of foe, in the fight's order.
    pub foes: Vec<ModelId>,
}

impl Models {
    /// Reads every model the content names and hands each to `renderer`. Refuses, naming the
    /// file, one that does not read.
    pub fn register(content: &Content, renderer: &mut SceneRenderer) -> Result<Models, String> {
        let mut add = |name: &str| -> Result<ModelId, String> {
            let bytes = content
                .meshes
                .get(name)
                .ok_or_else(|| format!("{name}: not read with the content"))?;
            let model = Model::from_glb(bytes).map_err(|e| format!("{name}: {e}"))?;
            Ok(renderer.add_model(model))
        };
        let look = &content.tank.look;
        Ok(Models {
            hull: add(&look.hull.mesh)?,
            gun: add(&look.gun.mesh)?,
            upper: add(&look.upper.mesh)?,
            lower: add(&look.lower.mesh)?,
            foes: content
                .fight
                .foe_looks
                .iter()
                .map(|l| add(&l.model.mesh))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// The scene for the game's current frame, for a picture `aspect` wide per unit high.
pub fn scene(game: &Game, models: &Models, aspect: f32) -> Scene {
    let c = game.content();
    let l = &c.view.light;
    let mut instances = Vec::new();
    ground::ground(c, game.camera().focus(), &mut instances);
    ground::base(c, &mut instances);
    tank::tank(game, models, &mut instances);
    fight::fight(game, models, &mut instances);
    Scene {
        camera: game.camera().camera(aspect),
        light: Light {
            sun_direction: Vec3::from(l.sun_direction),
            sun: l.sun.0 * l.sun_strength,
            sky: l.sky.0,
            ground: l.ground.0,
        },
        background: l.background.0,
        instances,
    }
}
