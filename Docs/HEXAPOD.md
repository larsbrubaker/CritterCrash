# The hexapod tank

All numbers here are starting values to tune. In the game they live as data under `assets/`,
never as constants in code.

## 1. Look

- **Body**: a low, bulbous armoured shell, a little longer than it is wide, slung between the
  legs. A rounded sensor dome at the front acts as the "face", with a cluster of glowing optics.
- **Legs**: six legs, three per side, each with a high knee and a long lower spike, so the
  body hangs below the knees like a spider's. The feet are narrow points that dig in.
- **Chin gun**: a heavy cannon under the front of the body. It is the first weapon and the
  core of the charge attack.
- **Hardpoints**: mounts on the back and on the leg roots where new weapons appear as you
  unlock them. The tank should look more armed as it grows, so progress shows in the silhouette.
- **Light language**: cyan for the tank's own systems, amber for warnings, white-hot for the
  charge. Enemies use red and magenta. This colour code is what lets a crowded small screen read.

## 2. Movement

- **Joystick**: a floating stick. Touch anywhere in the lower thumb zone and the stick appears
  under your thumb; how far you push sets the speed (with a small dead zone), the direction sets
  the heading. Let go and the tank stops.
- **The body turns, the screen doesn't.** The body turns toward the stick's direction at a set
  turn rate (fast, about 360 degrees a second at the start), so it feels heavy without feeling
  sluggish. A hexapod can walk sideways, so the tank never has to turn to move: it walks
  where you point and turns its body to follow, the gap closing over a fraction of a second.
- **Gait**: procedural. The legs move in two tripods (front-left, middle-right, back-left, then
  the other three). Steps lengthen with speed; each foot plants on the real ground and stays
  planted until it lifts. The body bobs and leans into turns. This is animation only: the
  simulation moves a body with a radius, and the legs follow it.
- **Footfalls** make dust, a thud sound and small screen shake at higher tiers.
- **Collision**: the body is a circle. Small enemies are pushed aside, big ones block.
- **Terrain**: legs let it cross rubble and low walls that wheeled enemies can't (a leg
  upgrade, "Climbers", opens shortcuts later).

## 3. Automatic weapons

- Every mounted weapon picks its own targets and fires on its own cooldown. Turrets turn
  independently of the body, so you can walk away from enemies while still shooting at them.
- **Targeting**: by default, the nearest enemy in range. Some weapons have their own rule
  (missiles go for the toughest target, mortars for the densest group).
- **Slots**: you start with 1 (the chin gun) and unlock up to 6.

| Family | Starts as | Plays like | Evolves into (example) |
|---|---|---|---|
| Chin cannon | Autocannon | Steady single-target bursts | Rail driver (piercing line) |
| Missiles | Twin rack | Homing volleys at the toughest target | Swarm pod (many small missiles) |
| Arc coil | Short-range zap | Chains between nearby enemies | Storm crown (constant aura) |
| Mortar | Lobbed shell | Area damage on the densest group | Carpet barrage |
| Flamer | Short cone | Damage over time, crowd melting | Plasma sweep |
| Drones | One escort drone | Orbiting interceptor | Drone hive |

Each weapon levels up with salvage (damage, rate, range). At a level threshold, with a **Core**
from an elite or Warden, it **evolves** into a new form with a new behaviour, not only bigger
numbers.

## 4. Charge attack ("Hex Lance")

The big risk-for-reward move, inspired by the feel of R-Type's charge shot.

**Hold the Charge button**:

1. The tank stops. The legs splay out, the body **drops to the ground** and the feet dig in
   (about 0.3 seconds).
2. **All automatic weapons go quiet**: the energy is being diverted into the charge.
3. A ring of light grows around the chin cannon and spreads across the ground, and a rising
   whine climbs in pitch and volume. The sound and light have clear tiers so you can feel the
   charge without looking.
4. **You are fully exposed the whole time**: no movement, no shield, no auto-fire.

**Let go to fire**. The tank releases a blast and rises back up.

**Damage**: the blast is worth **twice the damage your automatic weapons would have dealt in the
same time**:

```
release damage = 2 x (sum of the auto weapons' damage per second) x charge time
```

- Charge time is capped (3 seconds to start; upgrades raise it). At full charge the light goes
  white and a final "ready" tone plays, and holding longer adds nothing.
- Below a minimum (0.5 seconds), letting go cancels the charge with no blast.
- Because the blast scales with your total firepower, the charge stays worthwhile as you grow.
- **Shape**: starts as a forward beam that pierces everything in a line. Upgrades add a shape
  choice: a **Nova** (a ring blast all around) or a **Lance** (narrower, longer, more damage).
- Taking damage does not cancel the charge. The risk is that you might not live to release it.

Its role: clearing a dense pack or burning down a Warden in a window, at the cost of being a
sitting target.

## 5. Shield

- **Tap Shield** to raise a hex-pattern bubble. Tap again (or run out of energy) to drop it.
- **It blocks all damage** and pushes small enemies back on contact.
- **The weapons stop while it's up**, so it's for getting through, not for fighting.
- **You can still walk**, at full speed to start; an upgrade, "Ram", turns the bubble into a
  weapon that damages what you walk into.
- **Energy**: raising it costs 10 energy, then it drains 15 a second. It needs 20 energy to
  raise. Energy regenerates 2 a second in the field (none while shielded) and fully at base.
- A 1 second cooldown after it drops stops flickering.

Its role: punching through to a Warden, escaping a swarm, or getting home with a full hold.

## 6. Stats

| Stat | Start | What raises it |
|---|---|---|
| Hull (health) | 100 | Armour plating upgrades |
| Energy | 100 | Capacitor upgrades |
| Hold (salvage capacity) | 50 | Cargo bay upgrades (the main early upgrade) |
| Walk speed | 4 m/s | Leg actuators |
| Turn rate | 360 degrees/s | Leg actuators |
| Pickup radius | 2 m | Magnet upgrades |
| Charge cap | 3 s | Capacitor upgrades |
| Weapon slots | 1 | Unlocked by milestones and Wardens |

## 7. Tuning questions to settle in M2

- Does charging also slow incoming damage a little (to make it less punishing early) or stay
  fully exposed? We start fully exposed, as Lars asked.
- Should the shield stop pickups, or let you vacuum salvage while shielded?
- Does a full hold slow the tank? (A small slowdown is a nice "go home" signal.)
