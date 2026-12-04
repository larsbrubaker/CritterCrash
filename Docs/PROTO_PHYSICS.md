# Prototype: the physics spider

A test, on the branch `proto/physics-spider` (in ObliterHex and in GFG-Engine), of a different
ObliterHex: a physics puzzler with an anime look, where the spider really stands on six simulated
legs and the world is made of objects it climbs, balances on, shoves and smashes. If we drop
it, we delete the two branches and nothing of it is left on `main`. If we keep it, its general
parts move into GFG-Engine (see "If we keep it").

## 1. The feel we are testing

- **The spider is a body on legs, not a sprite that slides.** Every leg is three rigid links on
  motorised joints (Box3D, our `box3d-rust`). A foot that meets a crate pushes it; a foot that
  meets a wall stalls and the wall pushes the spider back. The body is carried by its feet.
- **Two sticks, tank style** (like skateboarding games' two-stick tricks). Each stick is one
  side's legs. Both forward walks forward; both back walks back; one forward and one back
  turns on the spot. Sideways moves are poses and tricks (below).
- **The spider always faces up the screen.** The world turns around it (Assault's camera), and
  the camera pulls back as it speeds up to show more of what is coming. It closes in when the
  spider slows down for careful work.
- **Puzzle rooms built of objects.** Balance boards, rope bridges, crate stacks to break through,
  heavy blocks to shove, seesaws, ramps and gaps. There is no flat endless plane.
- **One anime look for everything.** Cel shading (two or three flat bands of light), a dark
  outline around every shape, saturated flat colours, and the spider's own face (below).

## 2. Our spider: its own silhouette

Not a copy of any film or show's walker. It is a **hex nut with a face**:

- **Body**: a flat hexagonal hull, a little wider than it is long, with bevelled top edges and a
  raised hatch. It reads as a hexagon from the play camera's top-down view, which ties it to
  the name.
- **Face**: on the front face of the hexagon sits one wide visor "eye". It is a cyan slit whose
  shape is the spider's mood: round when idle, narrowed to a line when rushing, an arc (^)
  after a smash, X when wrecked. This is where the anime character comes from.
- **Legs**: six, one from each corner of the hexagon, each with a high knee and a round boot of
  a foot (good for the anime look, and a sphere is the friendliest foot for physics). The legs
  splay all round, so the silhouette is a star, unlike the four-legged walkers in the
  references.
- **Colours**: white armour plates, cyan glow lines and visor (cyan means "you" across our
  games), coral trim (coral means "a friend": a friend's spider swaps the two), dark grey joints.
- Upgrades later swap parts visibly: a heavier hull, longer legs, spiked boots, a ram.

Enemies get their own shapes, each readable at a glance: they come after this test. The test's
opponents are objects.

## 3. Controls

| Input | Two sticks on the phone (landscape) | Desktop keys |
|---|---|---|
| Left legs drive | Left stick up/down | W / S |
| Right legs drive | Right stick up/down | I / K (or Up / Down) |
| Sticks apart / together | Left stick left with right stick right / both inward | A + L / D + J |

Stick sums: **drive** = (left y + right y) / 2, **turn** = (left y − right y) / 2, **spread** =
(right x − left x) / 2 (apart is positive), **crab** = (left x + right x) / 2 (both to one side
walks sideways).

| Move | Do this | What it does |
|---|---|---|
| Walk / turn / crab | as above | Steps on the gait, at a speed set by how far the sticks go |
| Gear up | Hold both sticks fully forward | Speed builds the longer you hold; the steps quicken |
| Dash | Double-tap both forward | A burst of speed for half a second |
| Slide stop | From speed, snap both sticks back | The body drops, the feet drag, it skids to a stop |
| Rear up | Hold the sticks apart | Front legs lift, the body tilts back to face the obstacle |
| Slam | Rear up, then snap both forward | The front comes down hard: breaks what it lands on |
| Jump | Pull the sticks apart sharply and let go | All six legs straighten at once |
| Hunker | Hold the sticks together | The body sinks low and wide: harder to push over |
| Spin | Snap one stick forward and the other back | A fast half turn on the spot that sweeps the legs |

Combos read the sticks' last half second, like a fighting game's motion inputs, so the list can
grow from data.

**Phone as the controller.** On the desktop, the game shows a QR code. Scanning it opens a
controller page on the phone (landscape, two thumb sticks, one each side). The page streams
both sticks to the game about 60 times a second. In this local test the desktop game serves that
page itself over the home network. Later the platform relays the phone through
greatfriendsgames.com, so it works anywhere.

## 4. How the spider moves (the simulation)

Box3D runs at 60 steps a second (4 sub-steps), z up, deterministic (`box3d-rust` is bit-exact
with the C reference, so a room can be replayed and checked).

- **Rig**: the hull is one body. Each leg is coxa (a yaw joint at the hull), femur (a pitch joint)
  and tibia (a pitch joint at the knee) with a sphere foot. Joint limits keep the legs from
  folding wrong.
- **Feet are planned by our existing gait** (`gfg_anim::Gait`, the one that keeps legs from
  ever crossing). It is fed the hull's real position and heading each step, and a ray cast
  down into the world tells it the ground under each foothold, so feet land on crates, boards
  and planks.
- **Joints are servos**: inverse kinematics turns each foot target into three joint angles; each
  joint's motor turns toward its angle at up to its torque limit. A blocked leg stalls instead
  of passing through; a light object is pushed aside.
- **Balance assist** (0 to 1, tunable live): a spring that holds the hull's height and level and
  steers it toward the sticks' velocity, only while three or more feet are down. At 0 the legs
  do everything. The test starts in between and finds the value that feels best.
- **Tricks** are short changes to the targets: higher or lower body, a tilt, a bigger push,
  stronger motors for a moment.

**Learned motion later.** Robots in the real world learn to walk this way with reinforcement
learning (NVIDIA's Isaac Lab, the successor to Isaac Gym, or MuJoCo). If the servo walker feels
stiff, the next step is to train a small policy that sets the joint targets. We would train it in
our own Box3D world, headless and many times faster than real time, so what it learns is what
the game runs. That is a separate project after this test.

## 5. Camera

- The camera sits behind and above the spider and turns with it, smoothed, so the spider faces
  up the screen and the world turns.
- Its distance grows with speed (dash and gear-up pull back), and it closes in when slow.

## 6. The test room

One room that tries every idea: a start pad; a field of light crates to scatter; a wall of
stacked blocks to break through with a dash or a slam; a heavy block that stalls the legs and
pushes back; a balance board on a pivot; a rope bridge of hinged planks over a gap; a ramp up to
a ledge and a drop off it; a seesaw.

## 7. What we decide after playing it

1. Does standing on real legs feel good, or fiddly? What assist value feels right?
2. Are two tank sticks fun on a phone, and is the phone-as-controller worth the setup?
3. Do combos read, or should tricks be buttons?
4. Does the anime look hold up on a small screen?

## 8. If we keep it

- Its general parts move to GFG-Engine: a physics walker (servo legs on Box3D, fed by
  `gfg_anim::Gait`), a two-stick and combo reader in `gfg-drive`, cel shading and outlines in
  `gfg-scene`, and the phone pad link (relayed by the platform rather than served by the
  desktop).
- `Docs/PLAN.md` and `Docs/HEXAPOD.md` are rewritten for the puzzler. The M1 swarm fight is
  either kept as a mode or dropped.

## 9. Where it lives

- `crates/spider-lab`: the prototype as one crate (world, rig, controller, combos, camera, room,
  HUD), so dropping it is one folder.
- `crates/spider-lab-native`: its desktop window, which also serves the phone controller page.
- The cel shading and outlines are a branch of `gfg-scene`, because they are rendering.
