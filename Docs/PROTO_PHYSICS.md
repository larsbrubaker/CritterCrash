# Prototype: the physics spider

The test Critter Crash grew from: a physics game with an anime look, where the spider really
stands on six simulated legs and the world is made of objects it smashes, crosses and jumps.
It is on `main` (here and in GFG-Engine) and plays at `greatfriendsgames.com/critter-crash`. It is
still a prototype: what proves itself moves into GFG-Engine in general terms (see "If we keep
it").

## 1. The feel we are testing

- **The spider is a body on legs, not a sprite that slides.** Every leg is three rigid links on
  motorised joints (Box3D, our `box3d-rust`). The feet push on the ground and that push is what
  holds the hull up and moves it. A foot that meets a crate kicks it.
- **Two sticks, tank style** (like skateboarding games' two-stick tricks). Each stick is one
  side's legs. Both forward walks forward; both back walks back; one forward and one back
  turns on the spot. Sideways moves are poses and tricks (below).
- **The spider always faces up the screen.** The world turns around it (Assault's camera), and
  the camera pulls back as it speeds up to show more of what is coming.
- **A yard to knock down.** Things held together by gold bolts, against the clock (section 6). It asks one
  question: is it fun for ten minutes?
- **A course built of objects.** Crates and a brick wall to smash, a rope bridge, rollers that
  come at you, a seesaw, a ramp, a jump, and a goal with a clock.
- **One anime look for everything.** Cel shading (flat bands of light), a dark outline around
  every shape, saturated flat colours, and the spider's own face.

## 2. Our spider: its own silhouette

Not a copy of any film or show's walker. It is a **hex nut with a face** (`spider.rs`):

- **Body**: a white hexagonal hull on a coral trim band and a dark belly, a pale deck, an engine
  dome between two raked fins, a thruster on its back that burns with speed and flares in a
  dash, and an aerial that leans back as it runs.
- **Face**: a dark visor on the deck's front with two cyan eyes whose shape is its mood: round
  when calm, narrowed when rushing or striking, wide in the air, arcs (^ ^) after a smash or at
  the goal, crosses after a hard knock. They blink.
- **Legs**: six, one from each corner, each with a coral shoulder and knee, white armour and a
  round coral boot (a sphere is the friendliest foot for physics).
- **Colours**: white armour, cyan glow and eyes (cyan means "you" across our games), coral trim
  (coral means "a friend": a friend's spider swaps the two), dark joints.

## 3. Controls

A phone starts with **two sticks** (below). Lars tried them on his phone against one thumb and
tilt, and chose them (December 2026). The STEER button, top right, still turns from STICKS to
THUMB to TILT.

**One hand** (`steer.rs`):

| Move | Thumb | Tilt |
|---|---|---|
| Walk; held at full, it speeds up | Drag anywhere. The place it is measured from trails after the thumb | Lean the phone, measured from how it was held when tilt was chosen (AGAIN measures it afresh) |
| Pounce (the dash) | Flick | Flick |
| Wind up, then slam | Hold still, or put down a second finger; let go | Hold the screen; let go |

The spider turns to face the way it is sent, turning back at speed slides, and the camera keeps
looking along the course, so walking back shows its face.

**With two sticks** (STICKS, a phone as the controller, or the keys):

| Input | Touch screen (STICKS) | Phone as controller | Desktop keys |
|---|---|---|---|
| Left legs drive | Left thumb up/down | Left stick | W / S |
| Right legs drive | Right thumb up/down | Right stick | I / K (or Up / Down) |
| Sticks apart / together | Thumbs outward / inward | the same | A + L / D + J |
| Start again | AGAIN, top corner | | R |

With STICKS a stick appears under each thumb wherever it lands on its half of the screen.

Stick sums: **drive** = (left y + right y) / 2, **turn** = (left y − right y) / 2, **spread** =
(right x − left x) / 2 (apart is positive), **crab** = (left x + right x) / 2 (both to one side
walks sideways).

| Move | Do this | What it does |
|---|---|---|
| Walk / turn / crab | as above | Steps on the gait, at a speed set by how far the sticks go |
| Gear up | Hold both sticks fully forward | Speed builds the longer you hold; the steps quicken |
| Dash | Double-tap both forward | A pounce: the legs throw it forward and the thruster burns |
| Slide stop | From speed, snap both sticks back | The legs lock and it skids to a stop |
| Rear up | Hold the sticks apart | The front legs lift as arms and the body tilts back |
| Slam | Rear up, then snap both forward | The arms strike down ahead of it |
| Jump | Pull the sticks apart sharply and let go | All six legs push off at once |
| Launch | Squeeze the sticks together quickly and let go | A stamp that pops whatever is loose close by straight up, to be hit in the air |
| Shock wave | Hold the sticks together, then let go | It sinks and charges; let go, it throws everything round it out and up, further the longer it charged |
| Leg spin | Flick both to one side | Once round on the spot, its front legs out long, batting away what they reach |
| Grab | By something loose, flick both back | It goes onto the spider's back |
| Throw | Holding something, flick both forward | At the nearest bolt that way, or else the nearest loose thing |

**Hold to move, flick to attack, squeeze to charge.** An attack is always a push that is let go again
within `window`, or a charge let go. So whatever is held is only a way to move, and wanting to go
somewhere is never taken for an attack: that was the trouble with the old Spin (below). A leg spin
always ends facing the way it began, and the camera does not go round with it (`fight.rs`,
`tests/fight.rs`).

**Combos** are moves in a row, listed in `lab.json`'s `combos` with what each is worth. One counts when
its last move hits something: METEOR (jump, charge, land), HAMMER THROW (grab, spin, throw: half as
fast again), SKYFALL (launch, jump, charge, land), SKY STOMP (launch, jump), BATTER UP (launch, spin), PINBALL, TORNADO, CANNONBALL.

Tricks are read from the sticks' last moments, like a fighting game's motion inputs (`moves.rs`).

**Turning is one smooth curve** from the gentlest turn to `turn_rate`, however fast the sticks go apart
(`turn_curve`, `turn_accel`; `tests/turn.rs`). There was a Spin, one stick snapped forward and the
other back. Lars found turning "very slow, then SPIN": the snap could not be told from wanting to
turn, and a held turn gave a third of what was asked, in lurches. Spin is gone, and the hull is now
pulled after the heading it should have (`heading_rate`), by the assist's hand (`assist.turn`).

**Phone as the controller.** The game shows a QR code. Scanning it opens a controller page on
the phone (landscape, two thumb sticks). The page streams both sticks to the game about 60
times a second, and the game tells the phone what happens (a trick, a hit, a smash, the goal) so
it can buzz and flash. The desktop window serves the page over the home network; in a browser
the site relays it (section 10).

## 4. How the spider moves (the simulation)

Box3D runs at 120 steps a second (6 sub-steps), z up, deterministic (`box3d-rust` is bit-exact
with the C reference, and the lab's tests check that the same sticks give the same run).

- **Rig** (`rig.rs`): the hull is one body. Each leg is coxa (a yaw joint at the hull), femur (a
  pitch joint) and tibia (a pitch joint at the knee) with a sphere boot. Joint limits keep the
  legs from folding wrong.
- **Feet are planned by our gait** (`gfg_anim::Gait`, the one that keeps legs from ever
  crossing). It is fed the hull's real position and heading each step, and a ray cast down
  tells it the ground under each foothold. A foot that was stopped short of its place, or
  slipped, is reported back (`Gait::stand_at`) so the gait steps on from where it really is.
- **Standing legs push; they are not posed** (`controller.rs`, `share.rs`). Each step the
  controller works out the force and turning force the whole spider needs: to hold its centre
  of mass at its height, stay level, reach the sticks' velocity and turn rate, and stay put
  when asked to. It shares that among the feet that stand (the ground only pushes up, a foot
  grips no harder than its load allows) and each leg's three motors push their joints with
  exactly the torques that make its foot press the ground that hard.
- **Legs in the air are servos**: inverse kinematics (`ik.rs`) turns the foot's target into
  three joint angles and the motors turn toward them. The foot is led along a path no faster than
  `foot_speed`, and the motors turn with it, so a boot stays within about 4 cm of its place as it
  walks. They land softly, and a leg the gait
  lifts keeps carrying until enough of the others are down, so the hull is never dropped
  between steps.
- **Rigid legs** (measured by `--example stiffness`). Three things keep them so: every link has
  the turning inertia of a geared motor (`armature`), without which Box3D could not hold such
  light links and the joints pulled up to 14 cm apart; the steps are short enough that a landing
  boot is caught at the floor and not inside it; and a pose (rearing, hunkering) is eased into.
- **Assist** (0 to 1, `[` and `]` in the window): the share of that same force pushed on the
  hull directly instead of through the legs, only while two or more feet are down. At 0 the
  legs do everything and the walk is rougher. It ships at 0.25.
- **The thruster** is the one other outside force: a short forward burn in a dash, drawn as
  the flame on the hull's back.
- **Tricks** change what the legs are asked for a moment: a leap (push off to a speed upward),
  the front legs taken as arms, every leg braced, stronger motors.

Four small programs check it without a window: `cargo run -p critter-crash --example probe`
(every move on a bare floor, as numbers), `--example stiffness` (how loose it is), `--example trace` (the forces step by step) and
`--example course` (a simple driver that runs the whole course and prints how it went).

**Learned motion later.** Robots in the real world learn to walk with reinforcement learning
(NVIDIA's Isaac Lab, or MuJoCo). If we want moves this controller cannot do, the next step is to
train a small policy that sets the joint targets, in our own Box3D world, headless and many
times faster than real time, so what it learns is what the game runs.

## 5. Camera

- The camera sits behind and above the spider and turns with it, smoothed, so the spider faces
  up the screen and the world turns.
- Steered with one hand it does not turn: it keeps looking along the course, as the hand points
  at the screen.
- In an upright picture it stands further back (`upright`).
- In a wide one it looks lower and further ahead (`wide_pitch`, `wide_ahead`). Lars chose a phone
  held sideways as the way to play with two sticks (December 2026); upright still works.
- Its distance grows with speed, and it shakes with blows and smashes (`feel.shake`).

## 6. The yard, the brawl and the course

The lab opens in the yard. GO TO, under STEER on a phone, or C on a keyboard, goes to the other
place.

### The yard

One open island (`yard.rs`) of things that come apart (`bolts.rs`). **Gold comes off**: every gold
bolt can be knocked out by a boot, by the hull, by leaning on it a moment, by a slam near it, or by
something else falling on what it holds.

| Thing | What happens |
|---|---|
| Crates, wall | Stacked, not bolted: walk through them, run through them, stomp them |
| Tower | Leans away on two bolts. One holds it; with both out it falls on the crates behind it and lands in pieces |
| Logs | Held on a ramp by a gate with two bolts. They roll across the yard |
| Dominoes | Push the first. The last one hits the logs' gate and knocks it open |
| Weight | Hangs over a pile of crates; its cable is tied to a bolt low on the frame |
| Shed | Four walls, each on a bolt, and a roof lying on them |

**A round** (`round.rs`) is 75 seconds of wrecking for points, from the first push of a stick. A chain
runs while things keep breaking, and multiplies what they are worth. A medal and the best score so
far (kept in the browser) are what there is to beat. A gold arrow by the spider points to the nearest
thing still bolted. The first yard had no goal; Lars played it on 27 December 2026 and it was not fun
yet: weak hits, uneven turning, nothing to aim for.

**What makes a hit feel like one**, all of it `lab.json`'s `feel` and `bolts`:

- Run into, a loose piece is thrown faster than the spider came (`kick`); a small one hit at speed
  breaks there and then (`crush`).
- The world stops for up to 0.07 s (`stop`), the camera shakes, and there is a flash.
- A slam, or coming down from a jump, is a blast that throws whatever is loose and knocks bolts out.
- Sound: `web/lab/sound.js` makes every sound from noise and tones; the game says what and how loud
  (`lab::Sound`). It buzzes an Android phone too. The desktop window is silent.

A rail runs round the yard and turns the spider along itself (`rail_turn`), so running flat out is
never punished.

- When a thing's last bolt comes out its name shows and time slows for a moment.
- Pieces burst a few seconds after they are knocked, and at once when the spider walks into them, so
  rubble never holds it up.
- A thing that is all gone stands again a while later, once the spider is away from it. So there is
  always something to break, and no end.
- `bolts.rs` knows nothing of the spider (it is told what strikes, and where), so it can move to
  GFG-Engine once it has proved itself. Its numbers are `lab.json`'s `bolts`; how much pull each
  bolt can hold is given where it is placed.
- `cargo run --release -p critter-crash --example yard` drives round it and prints what came down.

### The course

Floating islands in the sky, left to right (`room.rs`); fall off and you are back at the last
checkpoint:

1. **Start island and walkway**: a field of crates to kick through, then a brick wall across
   the way. A dash goes through it.
2. **Rope bridge**: hinged planks over the first gap. It sags and sways under the spider.
3. **Second island**: three rollers (`Enemy`) that roll at the spider. Each gets one knock:
   it pops when it reaches the hull, when struck hard, or when it falls off.
4. **Seesaw**: a board on a post over the second gap. Its near end rests down; walk past the
   hinge and it tips over to the far side.
5. **Third island**: a pyramid of crates, a ramp up to a ledge, and a jump across a gap.
6. **Goal island**: two more rollers and the goal ring. The clock stops there.

Crates and bricks count as smashed when knocked from their place, and burst a moment later, so
rubble never blocks the way. Dust under the feet, shards, sparks, speed lines and the camera's
shake are in `effects.rs`, `look.rs` and `hud.rs`. The screen shows the clock, what was smashed
and popped, the falls, the trick's name as it starts, and the run's result at the goal.

### The brawl

Two to four critters on a deck with no rail (`brawl.rs`, December 2026). First to five knock-outs
wins, or whoever leads after two minutes; level then, the next one wins.

- **A blow throws a critter and loosens its bolts**, and the looser they are the further the next one
  throws it. Leg spins, shock waves, stomps, being run into at speed and thrown crates all count. For a
  moment after a blow it reels: its legs hold it up and no more, and it cannot be hit again.
- **Off the deck** is a point for whoever hit it last (within six seconds). It comes back with its
  bolts tight, and flickers until it can be hit. Who walks off alone gives the point to a lone rival,
  or loses one of their own among several.
- **Alone**, the camera is behind the critter as elsewhere, an arrow points at the rival, and the
  computer plays it (`rival.rs`): with the same two sticks, so it can do nothing a player cannot.
- **Several on one screen** share a picture that does not turn, so the sticks point at the screen: a
  critter goes and faces where they point, and a dash or a throw turns to the nearest rival by itself.
- **Every phone that scans the code has its own critter** (`seats.rs`), four at the most, and shows
  its name and colour. A second phone starts a brawl from anywhere. Whoever uses the keys is a player
  too. A phone that is gone for five seconds leaves its critter to the computer, and has it back when
  it returns.

All its numbers are under `brawl` in `lab.json`; `cargo run --example brawl [critters] [matches]` has
the computer play itself and says how long the knock-outs take and what a step costs (four critters:
about 0.16 ms on a desktop). It is played on one screen for now. Playing across the internet needs
the simulation to be saved, sent and run the same on every device, which is the next step.

## 7. What we decide after playing it

1. Does standing on real legs feel good, or fiddly? What assist value feels right?
2. Are two tank sticks fun on a phone, on the screen itself and with the phone as a controller?
3. Do combos read, or should tricks be buttons?
4. Does the anime look hold up on a small screen?

## 8. If we keep it

- Its general parts move to GFG-Engine: a physics walker (legs that push, on Box3D, fed by
  `gfg_anim::Gait`), a two-stick and combo reader in `gfg-drive`, the effects, and the phone
  pad link. The cel shading and `Gait::stand_at` are already there.
- Decided 2026-12-26: we keep it. The game is built around it (`Docs/design/index.html`), and the
  tank game it was tested against is gone.

## 9. Where it lives

- `crates/critter-crash`: the prototype (world, rig, controller, tricks, camera, course, look,
  HUD), every number in `lab.json`.
- `crates/critter-crash-native`: its desktop window, which also serves the phone controller page.
- `critter-crash-web`: its page in a browser. `crates/critter-pad`: the phone link.

## 10. On the web

The game also runs in a browser, on greatfriendsgames.com, with a phone as its controller from
anywhere, not only the home network.

- `critter-crash-web` is the browser shell (a wasm build). `web/build.sh` builds it and the page
  around it into `web/dist`, as the site does.
- A game in a browser cannot serve the controller page, so the site relays, through the engine's
  `gfg-pad`: the game opens a room and shows a QR code of its own page's `pad/?pad=<room>`, and the
  phone that opens it takes a seat. The newest phone drives (`critter_pad::relay`).
- The controller page is one file, `web/public/pad/index.html`, for both ways in: the desktop game
  (`critter-pad`) serves the same file over the home network, and the page picks the relay when
  its address has a room and the desktop's `/ws` when it has none.
- The game tells the phone what happens (`trick:SLAM`, `hit:0.42`, `smash`, `goal`), and the
  phone buzzes a pattern for each and shows it. iOS Safari cannot vibrate, so there the screen
  glows instead.
