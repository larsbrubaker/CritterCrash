# ObliterHex

A toon-shaded physics game in the browser, for phones, tablets and desktops. You are a loose hex
nut on six real legs. Everything is held up by gold bolts: pop one, bring the thing down, and walk
across the wreck. It is built in Rust on the shared Great Friends Games engine (GFG-Engine) and
belongs to **greatfriendsgames.com**.

Status: **the plan is approved, and the spider lab plays.** The plan is a page:
[Docs/design/index.html](Docs/design/index.html). The lab (`Docs/PROTO_PHYSICS.md`) is the
prototype the game grows from: a spider that stands and walks on six simulated legs, on one short
course with a clock. The bolts, the levels and playing together are not built yet.

The first ObliterHex, a tank that fought swarms and hauled salvage, was removed in December 2026.
It is in git's history, up to commit `eb62c39`.

## Build and play

```bash
git submodule update --init && scripts/setup.sh   # once: links libs/ to the engine and libraries
web/build.sh && python3 -m http.server -d web 8080   # then open http://localhost:8080/lab/
cargo run -p spider-lab-native                        # or a desktop window
web/deploy.sh                                         # build, deploy to https://obliterhex.com and check it
scripts/gates.sh                                      # fmt, clippy, tests, wasm: must pass to land
```

| Crate | What it is |
|---|---|
| `crates/spider-lab` | The lab: world, legs, tricks, camera, course, look and HUD; its numbers are in `lab.json` |
| `crates/spider-lab-web` | Its page in a browser |
| `crates/spider-lab-native` | Its desktop window, which also serves the phone controller |
| `crates/spider-pad` | The phone link |

## Deploying

Every push to `main` deploys itself: once the gates pass, CI (`.github/workflows/ci.yml`) runs
`web/deploy.sh`, which builds the spider lab, deploys the site to
https://obliterhex.com and checks the live site answers with that commit.
https://obliterhex.com/version.txt says which commit is live, and so does the front page's
footer. The front page (`web/index.html`) says what the game is; the spider lab is at
https://obliterhex.com/lab/. The old game's address, https://obliterhex.com/play/, leads there too
(`web/_redirects`) until the new game takes it.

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
| [Docs/design/index.html](Docs/design/index.html) | The plan: the game, its look, controls, levels, worlds, milestones |
| [Docs/PROTO_PHYSICS.md](Docs/PROTO_PHYSICS.md) | The spider lab: how the walking works, controls, the course |
| [Docs/ENGINE.md](Docs/ENGINE.md) | The shared engine for all our games: what goes in it, how we split it out of XRPG |
| [Docs/PLATFORM.md](Docs/PLATFORM.md) | What ObliterHex uses of the Great Friends Games platform |

## License

[MIT](LICENSE).
