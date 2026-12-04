# The shared engine

ObliterHex, XRPG's RPG (Lionbane) and our later games all run on **one common library**: the
engine and the game systems more than one game needs: **GFG-Engine** (crates `gfg-*`), in its
own repo, `larsbrubaker/GFG-Engine`.

## 1. How the repos fit

```
GreatFriendsGames/
  GFG-Engine/    the shared library: engine + shared game systems, its own repo
  XRPG/          the RPG: its RPG systems on the engine, plus Lionbane's content
  ObliterHex/    the arcade game: its systems on the engine, plus its content
  site/          the greatfriendsgames.com site and services (the GFG repo; PLATFORM.md)
```

Each game pins GFG-Engine as a **git submodule** at `GFG-Engine/`, reached through
`libs/GFG-Engine` the way XRPG already reaches agg-gui and its siblings (a GFG-Engine checkout
beside the game is used when there is one). Engine fixes go upstream first, then each game moves its pin when it's ready,
so one game's change never breaks another game mid-flight.

## 2. What goes where

The rule: **if two games could use it, it's in the Engine.** A game's repo holds only the
systems unique to its genre, and its content.

| Layer | Engine (shared) | XRPG (the RPG) | ObliterHex (the arcade game) |
|---|---|---|---|
| Simulation | Fixed ticks, `Command`s, seeded randomness, reflection (`Declare`), saves, content catalog, formulas, scripts and triggers | | |
| World | Levels, ground and heights, water, walkable areas, regions, zones, doors, collision | | |
| Movement | Physics (box3d), pathing, bodies, footing | | |
| Combat core | Health, damage, factions, projectiles, loot drops, status effects, abilities (instant, channelled, toggled with a resource drain) | SPECIAL-style rules, dice, talents, spells, stealth, wards, traps | Automatic weapons, weapon evolution, charge and shield as data on the ability system, waves and swarms |
| Progression | Experience, currencies, upgrades, unlocks | Character sheet, races, quests, journal | Hold and salvage, base buildings, territories and barriers |
| People | Items, containers, equipment | Dialogue, conversation, trade, shops, party, mood | |
| Animation | Skinned figures, clips, IK, procedural gaits (now multi-leg too), cloth | Faces, gaze, grips | Hexapod gait |
| Presentation | wgpu renderer, cameras (isometric, top-down follow), particles, audio, HUD toolkit, menus, options, saves panel, fonts | RPG HUD, inventory, sheet, map, dice show | Mobile HUD, joystick, Charge and Shield buttons |
| Input | Keyboard, mouse, gamepad, **touch and virtual joysticks** | | |
| Platforms | Desktop shell, **browser shell (first-class)**, later mobile shells | | |
| Tools | MCP developer tools, level editor, art bridge (Blender, textures), headless test harness, gates | RPG-specific tools | ObliterHex-specific tools |
| Online | **Networking**: P2P rollback sessions (WebRTC), platform client (accounts, cloud saves, leaderboards, rooms, QR) | | |

The `gfg-protocol` crate (shared message, save and API types) lives in the Engine too, so the
Platform server and every game build against the same types.

## 3. How we get there from XRPG

XRPG today has about 230,000 lines of Rust. Its rule that "engine code never names a product"
means the game-specific *content* is already separate, but its RPG *systems* (dialogue, spells,
talents, races, trade, dice and more) live in the same crates as the engine (`xrpg-core` holds
both, about 63,000 lines; `xrpg-app` about 101,000). So the work is a split, done in stages that
each leave Lionbane playing and `scripts/gates.sh` green:

1. **Audit.** Tag every module in `xrpg-core`, `xrpg-app` and `xrpg-render` as *engine*,
   *shared game system* or *RPG*, and list the dependencies that cross the line (for example,
   combat reaching into talents). This produces the cut list. No code changes.
2. **Make the seams.** Inside XRPG, break the cross-line dependencies: the engine side defines
   traits and data hooks, and the RPG side plugs into them (for example, damage asks a
   "modifier" hook instead of reading talents). Still one repo, still green.
3. **Split crates in place.** Move the engine modules into `gfg-*` crates inside XRPG's
   workspace, and the RPG modules into `xrpg-*` crates on top. Still one repo.
4. **Move the engine crates out** into the Engine repo with their history (`git filter-repo`),
   along with the submodules (agg-gui and its siblings), the gates and the art bridge. XRPG
   takes the Engine as a submodule.
5. **Grow the engine for ObliterHex**: browser first, touch, top-down camera, multi-leg gait,
   the ability system with channelled and toggled abilities, automatic weapons on the combat
   core, networking.

ObliterHex doesn't have to wait for stage 4. It can start on XRPG's crates as a submodule and
switch its dependencies to `gfg-*` when the split lands, since the crates keep their APIs
through the move.

## 4. What the Engine must gain (from ObliterHex's needs)

| Gap | Why | Notes |
|---|---|---|
| **The browser is a first-class platform** | ObliterHex is mostly played in mobile browsers. XRPG's rules call the browser "after the first release, if at all". | Needs Lars's say-so; XRPG's CLAUDE.md changes with it. |
| **WebGL2 fallback for the 3D renderer** | The renderer's browser build only enables WebGPU; older phones and some Android browsers lack it. | Depends on the minimum devices we promise. |
| **Touch input** | Floating joystick and buttons, multi-touch. | agg-gui touch events, then an engine input layer. |
| **Mobile performance** | 60 fps on a mid-range phone with hundreds of enemies and projectiles. | Instancing, a mobile quality tier, frame budget tests. |
| **Real-time action combat** | Projectiles, automatic weapons, swarms, on the shared combat core. | |
| **Top-down follow camera** | North-up, look-ahead, portrait. | A camera mode chosen by data. |
| **Multi-leg procedural gait** | The hexapod. | IK in the animation crate. |
| **Networking** | P2P co-op and the platform client. | New crates, wasm and native. |
| **Small downloads** | Playing within seconds on mobile data. | Streamed assets, compressed textures. |

## 5. Decisions for Lars

1. **Is XRPG still the RPG's name** once the engine leaves it, or does that repo become
   "Lionbane"?
2. **Order**: run the split (stages 1 to 4) before ObliterHex's M0, or start ObliterHex on
   XRPG's crates now and split alongside? We recommend starting the **audit (stage 1) now**
   and building ObliterHex's M0 in parallel, because M0 needs mostly engine parts (rendering,
   input, the browser shell) that will clearly land on the engine side.
3. **Minimum devices** (decides WebGL2 and the performance budget).
4. **Native mobile apps later**, or the web only?
