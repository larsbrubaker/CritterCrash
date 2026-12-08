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
web/build.sh && python3 -m http.server -d web 8080   # then open http://localhost:8080/play/
cargo run -p obliterhex-native                        # or a desktop window
web/deploy.sh                                         # build, deploy to https://obliterhex.com and check it
scripts/gates.sh                                      # fmt, clippy, tests, wasm: must pass to land
```

| Crate | What it is |
|---|---|
| `crates/obliterhex` | The game: content (`assets/`), simulation, scene, the view widget |
| `crates/obliterhex-web` | The browser shell |
| `crates/obliterhex-native` | The desktop shell, with `--screenshot` for checking frames |

## Deploying

Every push to `main` deploys itself: once the gates pass, CI (`.github/workflows/ci.yml`) runs
`web/deploy.sh`, which builds the game and the spider lab, deploys them to
https://obliterhex.com and checks the live site answers with that commit.
https://obliterhex.com/version.txt says which commit is live, and so does the front page's
footer. The front page (`web/index.html`) says what the game is; the game is at
https://obliterhex.com/play/ and the spider lab (`Docs/PROTO_PHYSICS.md`) at
https://obliterhex.com/lab/.

CI signs in to Cloudflare with two repository secrets, set once:

```bash
gh secret set CLOUDFLARE_API_TOKEN    # a token from Cloudflare's "Edit Cloudflare Workers" template,
                                      # for this account and the obliterhex.com zone
gh secret set CLOUDFLARE_ACCOUNT_ID   # the account's id, from the Cloudflare dashboard
```

Each command asks for the value, so it is never written in a file or a shell history.
`web/deploy.sh` by hand does the same deploy from this machine (`npx wrangler login` once).

## Docs

| Doc | What's in it |
|---|---|
| [Docs/PLAN.md](Docs/PLAN.md) | The game, pillars, core loop, world, milestones, open decisions |
| [Docs/HEXAPOD.md](Docs/HEXAPOD.md) | The tank: movement, automatic weapons, charge, shield |
| [Docs/PROGRESSION.md](Docs/PROGRESSION.md) | Resources, upgrades, territories, pacing |
| [Docs/ENGINE.md](Docs/ENGINE.md) | The shared engine for all our games: what goes in it, how we split it out of XRPG |
| [Docs/PLATFORM.md](Docs/PLATFORM.md) | What ObliterHex uses of the Great Friends Games platform |
