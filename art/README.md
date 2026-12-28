# art

Critter Crash's concept pictures are Blender renders; their sources are in `Docs/design/source/`.

This folder holds only `bridge.json`, the settings (image model, pinned Blender, Meshy) of
GFG-Engine's art bridge, `gfg-art`, which `scripts/art.sh` runs from the repository's root. The
game has no baked models at present.

`generated/meshy/*/original.glb`, on Lars's Mac only, are the first game's five full-detail Meshy
models (about 300 MB). They are not in git and cannot be made again exactly, so nothing deletes
them unless Lars says so. Their recipes, concept pictures and baked models are in git's history, up
to commit `eb62c39`.
