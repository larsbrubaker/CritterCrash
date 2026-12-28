# Critter Crash

A toon-shaded, mobile-first physics game on the shared Great Friends Games engine, GFG-Engine: a submodule
reached through `libs/GFG-Engine` (see `Docs/ENGINE.md`). It was called ObliterHex until December
2026, and is played on greatfriendsgames.com only.
`Docs/design/index.html` is the plan;
`Docs/PROTO_PHYSICS.md` says how the spider walks. XRPG's own `CLAUDE.md` rules apply here too: data-driven, deterministic,
no stubs, no secrets in the repo, permissive licences only.

- **The game is data.** A capability the game needs (a physics walker, one-thumb control,
  things that come apart) is built in the shared engine in general terms, never only here.
- **Phone first.** Every feature is judged held upright on a mid-range phone, at 60 fps, first.
- **Our own designs.** The first critter, the spider, is a hex nut with a face. Other works may inspire it, but no name,
  character, art or audio from them comes in.
- **Done** is `scripts/gates.sh` green.
