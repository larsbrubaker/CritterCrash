# art/blender

The Blender scripts XRPG's art tool (`xrpg-art`) runs to bake a Meshy original into a small game
mesh (`bake_meshy.py` and the modules it imports) and to render a check picture beside the
original (`check_meshy.py`). They are copies of XRPG's `art/blender/` at the same names, kept
unchanged so a bake here records the same script hashes; the art tool and these scripts are to
move into GFG-Engine, so both games share one copy.

    ../XRPG/target/debug/xrpg-art meshy bake --item tank_hull --out assets/meshes/tank_hull.glb
    ../XRPG/target/debug/xrpg-art meshy check --item tank_hull --baked assets/meshes/tank_hull.glb
