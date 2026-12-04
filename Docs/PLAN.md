# ObliterHex: the plan

ObliterHex is a sci-fi arcade action game played mostly on phones, held upright. You pilot a
hexapod tank: a low, armoured, six-legged walker. You leave base, fight through swarms with
weapons that fire on their own, haul salvage home, heal, upgrade and push into the next
territory. It is one continuous world that keeps opening up.

It runs in the browser first (phone, tablet, desktop) at **obliterhex.com**, and is the first
game on the Great Friends Games platform (**greatfriendsgames.com**), which holds the accounts and saves. It is built on the shared Great Friends Games engine (GFG-Engine) (Rust, agg-gui, wgpu, wasm), which we're splitting
out of XRPG so every game uses it.

| Read next | For |
|---|---|
| [HEXAPOD.md](HEXAPOD.md) | The tank: how it moves, fights, charges and shields |
| [PROGRESSION.md](PROGRESSION.md) | Salvage, upgrades, weapon evolution, territories |
| [ENGINE.md](ENGINE.md) | The shared engine for all our games, and how we split it out of XRPG |
| [PLATFORM.md](PLATFORM.md) | What ObliterHex uses of the platform (accounts, saves, P2P, QR) |

---

## 1. Pillars

1. **One thumb plays it.** A joystick at the bottom of the screen moves the tank. Weapons aim
   and fire themselves. Two big buttons, **Charge** and **Shield**, are the only decisions you
   make with your other thumb, and the game is fully playable without them.
2. **Weight.** The tank is heavy. Legs plant, the body sways, the ground shakes when it squats to
   charge. Every shot has a kick. Movement should feel like a machine, never a cursor.
3. **Out and back.** Each sortie is a risk curve. You go out strong. You come back damaged,
   low on energy and full of salvage. The base is where you turn salvage into power.
4. **The map is the progression.** One world, seen as one map, that grows. The next territory is
   always visible past a barrier you can't cross yet.
5. **Short sessions, long arc.** A sortie lasts 2 to 6 minutes. The full game runs for weeks.

## 2. Inspirations (feel, not content)

- **Alien Invasion: RPG Idle Space**: the core loop. You roam, fill a limited hold, return to
  unload, upgrade capacity and power, and unlock new zones. Rare targets respawn on timers.
- **Assault (Namco, 1988 arcade)**: a top-down armoured vehicle that turns and drives under you
  while you push forward through fortified territory. We keep the "tank drives under a fixed
  camera" feel. The screen does **not** rotate.
- **Ghost in the Shell's spider tank**: the silhouette and menace of the hexapod. We take the
  look (low armoured body, insect-like legs, a heavy chin gun, a dome cockpit), not a copy: our
  tank is our own design that someone who knows the film would recognise as a cousin.
- **R-Type's charge shot**: the rising light and sound, and the payoff of holding fire.
- **Survivor-likes (Vampire Survivors and others)**: weapons that fire automatically and evolve
  into new forms.

## 3. The core loop

```
 BASE ──► heal, refuel energy, unload salvage, upgrade, pick a heading
   ▲                                               │
   │                                               ▼
 RETURN ◄── hold full / hull low / energy low ◄── SORTIE: walk out, auto-fight,
   │         (or killed: respawn at base,            collect salvage, charge on big
   │          drop part of the hold)                 packs, shield through danger
   ▼
 UNLOCK ──► spend at base: weapons, slots, hull, hold size, legs, charge, shield
           beat a territory's Warden ──► the next barrier drops
```

What makes you go home:

- **The hold is full.** Salvage beyond capacity is lost, the main reason to return early on
  (the "stomach" of Alien Invasion).
- **The hull is low.** Hull does not regenerate in the field (repair upgrades change that later).
- **Energy is low.** Energy powers the shield. It recovers slowly outside and fully at base.

Dying is never a full loss: you respawn at base and drop half of what you were carrying as a
**wreck** on the spot, which you can walk back to and recover.

## 4. The world

- **One continuous top-down map**, built from territories. The base sits at the bottom. The
  world opens upward first (it suits a phone held upright), then branches left and right.
- **Territories** are themed regions: Scrapyard, Refinery, Drowned Arcology, Glass Desert,
  Neon Ruins, Hive Core. Each has its own enemies, a hazard (acid pools, EMP storms, fog, lava
  vents) and a **Warden** boss guarding the barrier to the next territory.
- **Barriers** are energy walls. You can see through them, so the next territory and its loot
  are always in view. Beating the Warden opens the barrier for good.
- **Forward outposts**: each opened territory has an outpost you can rebuild. It heals and
  unloads like the base, so later sorties can start deeper.
- **Respawning things**: ordinary enemies respawn on a fixed cycle. Elite caches and rare
  convoys respawn every few real hours, so there is always a reason to return to old ground.

## 5. Screen and camera (portrait first)

- The camera looks down at a steep angle (about 60 degrees) with a perspective lens, so the
  legs and height read clearly. North is always up.
- The tank sits slightly below centre, and the camera leans ahead in the direction you move, so
  you see what's coming.
- **Portrait (phone)**: the top bar shows hull, energy and hold. The lower third is the thumb
  zone: the joystick floats on the left two thirds, and Charge and Shield sit at the right.
- **Landscape (tablet, desktop)**: the same world view, wider. The HUD moves to the sides.
  Desktop uses WASD or arrow keys to move, Space to charge and Shift to shield, or a gamepad.

## 6. Milestones

Each one ends with something you can play on a phone at a URL.

| # | Milestone | You can |
|---|---|---|
| M0 | **Walking tank** (done) | Open a URL on a phone, see a proxy hexapod, walk it with the joystick. Desktop keys and gamepad work too. |
| M1 | **Fight** (working) | Kill a swarm with one automatic weapon, take damage, collect salvage, fill the hold, return to base to heal and unload. |
| M2 | **Charge and shield** | Squat and charge with the light and sound ramp, release the double-damage blast; shield through a pack on energy. |
| M3 | **Grow** | Spend salvage on upgrades, unlock a second and third weapon slot, evolve a weapon, beat the first Warden, enter territory 2. |
| M4 | **Platform** | Play at obliterhex.com, sign in, and continue the same save on another device. Leaderboards. |
| M5 | **Together** | Scan a friend's QR code and play co-op peer to peer, relayed when a direct link fails. |
| M6 | **Content** | Six territories, final art for the tank, sound, music, onboarding. |

## 7. Decisions open for Lars

1. **Multiplayer mode.** Co-op in your own world (recommended to start), a friend joining your
   world, or PvP arenas as well?
2. **Business model.** Free with optional cosmetics, premium, or ads? This shapes timers and
   currencies. Our plan avoids "watch an ad for a boost" design unless you want it.
3. **Idle progress.** Alien Invasion earns while you're away. Do we want a base that mines
   salvage offline, or keep it purely active?
4. **Art direction.** Gritty realistic (like the film) or a cleaner stylised look that reads
   better on a small screen at speed? We recommend stylised-realistic with strong silhouettes
   and emissive colour coding.
