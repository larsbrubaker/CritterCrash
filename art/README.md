# art

ObliterHex's art is made with GFG-Engine's art bridge, `gfg-art`, run here through
`scripts/art.sh` (from the repository's root). The engine holds the tool and the Blender scripts
every Great Friends game bakes with (`libs/GFG-Engine/crates/gfg-art/blender/`); this folder
holds only ObliterHex's data:

- `bridge.json`: the tool's settings (image model, pinned Blender, reduce tolerance, Meshy's).
- `generated/meshy/<item>/`: each model's recipe (`recipe.json`), its concept picture with its
  origin record, and Meshy's full-detail `original.glb`, which stays on the machine that made it.
- `generated/checks/`: each baked model rendered beside its original.

The game meshes go to `assets/meshes/`, each with its `.origin.json` record. A record names an
engine script as `gfg-engine:crates/gfg-art/blender/<name>.py` with its sha256.

## Recipes

A concept picture, then Meshy's model from it (needs the OpenAI and Meshy keys):

    scripts/art.sh image --prompt "<prompt>" --out art/generated/meshy/<item>/concept.png --env-file ../XRPG/.env
    scripts/art.sh meshy generate --item <item> --env-file ../XRPG/.env

The game mesh and its check picture (no key; Blender 5.3):

    scripts/art.sh meshy bake --item <item> --out assets/meshes/<item>.glb
    scripts/art.sh meshy check --item <item> --baked assets/meshes/<item>.glb

The items are `tank_hull`, `tank_upper_leg`, `tank_lower_leg`, `tank_gun` and `crawler`.
