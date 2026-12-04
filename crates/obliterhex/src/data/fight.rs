//! `assets/fight.json`: the fight (`gfg_combat::ArenaSpec`: the tank's hull and hold, its chin
//! gun, the swarm, salvage pickup and the base as the haven), the seed its chance rolls from, how
//! long a downed tank waits to be rebuilt at the base, and how the fight is drawn: each kind of
//! foe's model, the shots, salvage on the ground and the burst a kill leaves.

use gfg_combat::ArenaSpec;
use serde::Deserialize;

use super::tank::ModelPlace;
use super::{not_negative, positive, Color};

/// How one kind of foe is drawn: its model, turned so its head faces +x, its feet at its
/// origin's height plus `lift`, bobbing `bob` metres as it scuttles; flashing `hit` when shot.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoeLook {
    pub model: ModelPlace,
    pub bob: f32,
    pub hit: Color,
}

/// A shot in flight: a glowing streak `length` long and `width` across.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotLook {
    pub color: Color,
    pub length: f32,
    pub width: f32,
}

/// Salvage on the ground: a glowing, turning chip `size` across.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalvageLook {
    pub color: Color,
    pub size: f32,
}

/// The burst a kill leaves: `pieces` glowing shards thrown out at `speed`, gone after `life`
/// seconds; and the flash at the gun's muzzle when it fires.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurstLook {
    pub color: Color,
    pub pieces: u32,
    pub speed: f32,
    pub life: f32,
    pub size: f32,
    pub muzzle: Color,
}

/// `assets/fight.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FightDef {
    pub seed: u64,
    /// Seconds a downed tank lies wrecked before it is rebuilt at the base.
    pub revive_after: f64,
    pub arena: ArenaSpec,
    /// One per kind of foe, in the arena's order.
    pub foe_looks: Vec<FoeLook>,
    pub shot: ShotLook,
    pub salvage: SalvageLook,
    pub burst: BurstLook,
}

impl FightDef {
    pub(crate) fn check(&self) -> Result<(), String> {
        self.arena.check()?;
        if !(self.revive_after.is_finite() && self.revive_after >= 0.0) {
            return Err("the time before a downed tank is rebuilt must not be below 0".into());
        }
        if self.foe_looks.len() != self.arena.foes.len() {
            return Err(format!(
                "there are {} kinds of foe but {} foe looks: one look for each",
                self.arena.foes.len(),
                self.foe_looks.len()
            ));
        }
        for (i, l) in self.foe_looks.iter().enumerate() {
            l.model.check(&format!("foe {i}"))?;
            if !not_negative(l.bob) {
                return Err(format!("foe {i}'s bob must not be below 0"));
            }
        }
        if !(positive(self.shot.length) && positive(self.shot.width)) {
            return Err("a shot's length and width must be above 0".into());
        }
        if !positive(self.salvage.size) {
            return Err("salvage's size must be above 0".into());
        }
        let b = self.burst;
        if !(not_negative(b.speed) && positive(b.life) && positive(b.size)) {
            return Err(
                "a burst's life and size must be above 0, and its speed not below 0".into(),
            );
        }
        Ok(())
    }

    /// Every model file it names.
    pub fn meshes(&self) -> impl Iterator<Item = &str> {
        self.foe_looks.iter().map(|l| l.model.mesh.as_str())
    }
}
