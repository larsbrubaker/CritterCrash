//! The model files the data names (`.glb`, under `assets/meshes/`), read once with the content
//! and handed to the renderer by name. The browser has no folder to read, so the files the game
//! ships are built in (`EMBEDDED`); the desktop reads them from the assets folder, so a rebaked
//! model shows on the next start.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// The model files built into the game, by their names in the data.
const EMBEDDED: &[(&str, &[u8])] = &[
    (
        "meshes/tank_hull.glb",
        include_bytes!("../../../../assets/meshes/tank_hull.glb"),
    ),
    (
        "meshes/tank_gun.glb",
        include_bytes!("../../../../assets/meshes/tank_gun.glb"),
    ),
    (
        "meshes/tank_upper_leg.glb",
        include_bytes!("../../../../assets/meshes/tank_upper_leg.glb"),
    ),
    (
        "meshes/tank_lower_leg.glb",
        include_bytes!("../../../../assets/meshes/tank_lower_leg.glb"),
    ),
    (
        "meshes/crawler.glb",
        include_bytes!("../../../../assets/meshes/crawler.glb"),
    ),
];

/// Model files by their names in the data.
#[derive(Clone, Debug, Default)]
pub struct Meshes(BTreeMap<String, Arc<[u8]>>);

impl Meshes {
    /// The bytes of the file named `name`.
    pub fn get(&self, name: &str) -> Option<&Arc<[u8]>> {
        self.0.get(name)
    }

    /// The files named, from those built in.
    pub(crate) fn embedded<'a>(names: impl Iterator<Item = &'a str>) -> Result<Meshes, String> {
        Meshes::read(names, |name| {
            EMBEDDED
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, bytes)| bytes.to_vec())
                .ok_or_else(|| format!("{name}: the data names a model the game does not ship"))
        })
    }

    /// The files named, from the folder `assets`.
    pub(crate) fn load<'a>(
        assets: &Path,
        names: impl Iterator<Item = &'a str>,
    ) -> Result<Meshes, String> {
        Meshes::read(names, |name| {
            std::fs::read(assets.join(name))
                .map_err(|e| format!("{}: {e}", assets.join(name).display()))
        })
    }

    fn read<'a>(
        names: impl Iterator<Item = &'a str>,
        mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Meshes, String> {
        let mut out = BTreeMap::new();
        for name in names {
            if !out.contains_key(name) {
                out.insert(name.to_string(), Arc::from(read(name)?));
            }
        }
        Ok(Meshes(out))
    }
}
