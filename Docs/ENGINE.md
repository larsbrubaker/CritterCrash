# ObliterHex on XRPG

XRPG is an engine in pure Rust on agg-gui: deterministic fixed-tick simulation (xrpg-core),
physics (xrpg-physics on box3d-rust), animation (xrpg-anim), a wgpu 3D renderer (xrpg-render),
the app and its MCP developer tools (xrpg-app), and shells for the desktop (xrpg-native) and the
browser (xrpg-web). Its rule is that **engine code never names a game**: a game is the content
under `assets/`.

## 1. How the repos fit

```
OneAndDone/
  XRPG/          the engine (moved here from ~/Development/XRPG), its own repo
  ObliterHex/    this game: its own repo
    engine/      XRPG as a git submodule pinned to a commit
    crates/      game-specific code XRPG must not hold (if any; see below)
    assets/      the game: data, levels, meshes, sounds
  Platform/      later: the oneanddone.games server and portal (PLATFORM.md)
```

ObliterHex follows XRPG's own rule: where it can, the game is **data**. Where it needs a new
capability (a twin-stick-style camera, a virtual joystick, procedural leg IK, a charge or shield
ability), that capability is built **in XRPG**, in general terms (a "channelled ability", a
"toggle ability with an energy drain", "procedural multi-leg gait"), so it serves any game.
ObliterHex only adds game crates if something is truly specific to it.

## 2. What we reuse as-is

- **Determinism and Commands.** XRPG's world changes only through `Command`s on fixed ticks with
  seeded randomness. That is exactly what peer-to-peer co-op needs: peers exchange inputs, not
  state, and rollback stays possible. It also lets the server check a leaderboard run by
  replaying it.
- **Physics, pathing, animation, rendering, audio, the developer tools (MCP).**
- **The browser shell** (agg-gui-web-shell), already building to wasm.
- **The art bridge** (xrpg-art) for Blender bakes and textures.

## 3. What XRPG has to gain for ObliterHex

| Gap | Why ObliterHex needs it | Notes |
|---|---|---|
| **The browser is the main platform** | XRPG treats the browser as "after the first release, if at all". ObliterHex is mostly played in mobile browsers. | The biggest change in priority. Needs Lars's say-so in XRPG's CLAUDE.md. |
| **WebGL2 fallback for the 3D renderer** | xrpg-render's wasm build only enables WebGPU. Safari on iOS 26+ and Chrome on Android have WebGPU, but older phones and some Android browsers don't. | Decide the minimum devices, then decide whether WebGL2 is needed. |
| **Touch input** | A floating virtual joystick and on-screen buttons, multi-touch (move and press at once). | Belongs in agg-gui (touch events) plus an XRPG input layer. |
| **Mobile performance budget** | 60 fps on a mid-range phone with hundreds of enemies and projectiles. | Instanced drawing, simple shaders, and a mobile quality tier. |
| **Real-time action combat** | XRPG's rules are an RPG with an action bar and pause. ObliterHex needs automatic weapons, projectiles, waves and swarms. | A new general ruleset in XRPG's data, next to the RPG one. |
| **Top-down follow camera** | Fixed north-up camera with look-ahead, portrait aspect. | A camera mode, chosen by data. |
| **Procedural multi-leg gait** | The hexapod's legs plant on the ground and step in tripods. | Fits xrpg-anim as IK on top of clips. |
| **Networking** | Peer-to-peer co-op (WebRTC) and a client for the platform's accounts and saves. | New library crate, wasm and native. |
| **Small downloads** | A phone on mobile data should be playing in seconds. | Streamed assets, compressed textures, a small first load. |

## 4. Open engine questions

1. Do we keep XRPG one engine for both Lionbane and ObliterHex (recommended: shared fixes, one
   codebase), or fork it?
2. The minimum devices we promise (for example iPhone 12 and a 2021 mid-range Android). This
   decides WebGL2 and the performance budget.
3. Is a native mobile app (App Store, Play Store) wanted later, or is the web enough? It changes
   how much we invest in the native mobile shells now.
