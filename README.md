# ObliterHex

A sci-fi arcade action game for phones (and tablets and desktops) in the browser. Pilot a
six-legged hexapod tank: walk it with a joystick, let its weapons fire on their own, haul salvage
home, upgrade, and push into new territory. It is the first game on **greatfriendsgames.com**, built on
the shared Great Friends Games engine (GFG-Engine) in Rust, being split out of [XRPG](../XRPG).

Status: **M1, the fight, works.** The tank walks on six legs (a floating touch stick, WASD or
the arrows, or a gamepad), and its body rises, sinks, pitches and rolls over them
(GFG-Engine's `gfg_anim::legs`). The legs keep clear of each other: when the tank turns hard, it
takes more and shorter steps. Its chin gun fires on its own at the red crawler swarm. A kill drops
salvage, and the tank carries it home to the base to bank. The base heals the tank, and a wrecked
tank is rebuilt there with its hold lost (GFG-Engine's `gfg_combat`). The tank and the crawler are
Meshy models made from concept images, baked to `assets/meshes/` (see `art/`).

## Build and play

```bash
git submodule update --init && scripts/setup.sh   # once: links libs/ to the engine and libraries
web/build.sh && python3 -m http.server -d web 8080   # then open http://localhost:8080
cargo run -p obliterhex-native                        # or a desktop window
web/deploy.sh                                         # build and deploy to https://obliterhex.com
scripts/gates.sh                                      # fmt, clippy, tests, wasm: must pass to land
```

| Crate | What it is |
|---|---|
| `crates/obliterhex` | The game: content (`assets/`), simulation, scene, the view widget |
| `crates/obliterhex-web` | The browser shell |
| `crates/obliterhex-native` | The desktop shell, with `--screenshot` for checking frames |

## Docs

| Doc | What's in it |
|---|---|
| [Docs/PLAN.md](Docs/PLAN.md) | The game, pillars, core loop, world, milestones, open decisions |
| [Docs/HEXAPOD.md](Docs/HEXAPOD.md) | The tank: movement, automatic weapons, charge, shield |
| [Docs/PROGRESSION.md](Docs/PROGRESSION.md) | Resources, upgrades, territories, pacing |
| [Docs/ENGINE.md](Docs/ENGINE.md) | The shared engine for all our games: what goes in it, how we split it out of XRPG |
| [Docs/PLATFORM.md](Docs/PLATFORM.md) | What ObliterHex uses of the Great Friends Games platform |
