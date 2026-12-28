# Critter Crash

![A white six-legged robot bursting through a brick wall](Docs/img/lab-wall.jpg)

A toon-shaded physics game in the browser, for phones, tablets and desktops. Critters on real legs
knock things down: walk, spin, throw and shock-wave your way through a yard held together by gold
bolts. The first critter is a six-legged one, a loose hex nut with a face. It is built in Rust on the
shared Great Friends Games engine (GFG-Engine) and plays at
**[greatfriendsgames.com/critter-crash](https://greatfriendsgames.com/critter-crash)**.

Status: **an early test that plays.** There is a yard to wreck against the clock, a brawl for up to four on one screen (their phones are the controllers) and one short
course, and one critter. Brawls across the internet, and more critters, are planned:
[Docs/design/index.html](Docs/design/index.html).

It was called ObliterHex until December 2026. The first ObliterHex, a tank that fought swarms and
hauled salvage, is in git's history, up to commit `eb62c39`.

## Build and play

```bash
git submodule update --init          # once: the engine and our libraries (libs/ links to them)
web/build.sh && python3 -m http.server -d web/dist 8080   # then open http://localhost:8080
cargo run --profile fast -p critter-crash-native          # or a desktop window
scripts/gates.sh                     # fmt, clippy, tests, wasm: must pass to land
scripts/setup.sh                     # optional: build against working checkouts of the libraries
```

| Crate | What it is |
|---|---|
| `crates/critter-crash` | The game: world, legs, moves, camera, yard, course, look and HUD; its numbers are in `lab.json` |
| `critter-crash-web` | Its page in a browser (`web/` holds the page itself) |
| `crates/critter-crash-native` | Its desktop window, which also serves the phone controller |
| `crates/critter-pad` | The phone link |

## Releasing

Nothing deploys from this repository. The Great Friends Games site builds the game from the commit
its `site/games.toml` names and serves it at `/play/critter-crash/`. To release: push here, wait for
CI, change that commit in the GreatFriendsGames repository and push; staging follows by itself, and
production is promoted from there. The submodules here and the library commits in that entry must be
the same.

`old-domain/` is all that is left at obliterhex.com: a redirect to the site.

## Docs

| Doc | What's in it |
|---|---|
| [Docs/design/index.html](Docs/design/index.html) | The plan: the game, its look, controls, levels, worlds, milestones |
| [Docs/PROTO_PHYSICS.md](Docs/PROTO_PHYSICS.md) | How the walking works, the controls, the yard, the brawl and the course |
| [Docs/ENGINE.md](Docs/ENGINE.md) | The shared engine for all our games: what goes in it, how we split it out of XRPG |
| [Docs/PLATFORM.md](Docs/PLATFORM.md) | What Critter Crash uses of the Great Friends Games platform |

## License

[MIT](LICENSE).
