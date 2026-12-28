//! Things that come apart. A `Thing` is a handful of `Part`s (bodies) joined by links, and some of
//! the links are held by gold `Bolt`s. Knock a bolt out and its links are gone; a part that nothing
//! ties to the ground any more is free, and gravity does the rest. This knows nothing of the spider:
//! whoever strikes is a list of `Striker`s, so any game could use it.
//!
//! - **A bolt pops** when a striker hits it fast enough or leans on it a while, when a `Blast` (a slam) reaches it, or when
//!   its links are pulled harder than it can hold: what falls on a thing can bring it down too.
//! - **A plain link** (a seam) holds until its part is free and takes a hard blow, so a falling
//!   tower lands in pieces.
//! - **A free part** that has been knocked from its place, or leaned on a while, bursts a while later (`Part::lasts`), or
//!   at once when the runner walks into it, so rubble never shuts anyone in.
//! - **A runner at speed** throws the loose part it runs into, or goes straight through a small one;
//!   a blast throws everything loose that it reaches. Harder than physics alone would: a crate that
//!   is only pushed aside does not feel hit.
//! - **A thing all of whose loose parts are gone** stands again after a while, once the runner is
//!   clear of it (`Things::update` builds it afresh from its plan).

use box3d_rust::body::{
    body_get_linear_velocity, body_get_mass, body_set_angular_velocity, body_set_linear_velocity,
    destroy_body,
};
use box3d_rust::joint::{create_weld_joint, destroy_joint, joint_get_constraint_force};
use box3d_rust::types::default_weld_joint_def;
use box3d_rust::world::World;
use box3d_rust::{BodyId, JointId};
use glam::{Quat, Vec3};

use crate::b3::{self, Stuff};
use crate::grip::Grip;
use crate::rig::Pose;
use crate::tuning::BoltTuning;

/// What shape a part is. Its size is the full box it fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Box,
    /// A log lying along its own z axis; its x and y sizes are its diameter.
    Log,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub body: BodyId,
    pub form: Form,
    pub size: Vec3,
    /// sRGB, `0xRRGGBB`.
    pub color: u32,
    /// Whether it can move at all: a frame stands for good.
    pub moving: bool,
    /// Seconds from being knocked from its place to bursting.
    pub lasts: f32,
    pub gone: bool,
    pub(crate) home: Vec3,
    /// Tied to the ground, through whatever links.
    pub(crate) held: bool,
    pub(crate) knocked: Option<f32>,
    /// How long the runner has leaned on it, seconds.
    leaned: f32,
    velocity: Vec3,
    /// The runner has thrown it already.
    pub(crate) kicked: bool,
    /// Somebody has it in hand (`grip`).
    pub(crate) carried: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    /// The part its head is on, and where: a point and the way it faces, in the part's frame.
    on: usize,
    at: Vec3,
    facing: Vec3,
    /// The pull it can hold, newtons.
    pub holds: f32,
    pub popped: bool,
    /// How long something has leaned on it, seconds.
    leaned: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
    joint: JointId,
    /// The parts it joins; None is the ground.
    pub(crate) a: Option<usize>,
    pub(crate) b: usize,
    bolt: Option<usize>,
    live: bool,
}

/// One thing that comes apart.
pub struct Thing {
    pub name: &'static str,
    /// Its middle on the ground, and how far it reaches from there.
    pub middle: Vec3,
    pub reach: f32,
    pub parts: Vec<Part>,
    pub bolts: Vec<Bolt>,
    /// Cables: the bolt each hangs on and the points it runs through. Drawn while that bolt holds.
    pub cables: Vec<(usize, Vec<Vec3>)>,
    links: Vec<Link>,
    /// When its last bolt came out.
    down: Option<f32>,
    cleared: Option<f32>,
    plan: fn(&mut Site),
}

/// Something that can knock a bolt out.
#[derive(Clone, Copy, Debug)]
pub struct Striker {
    pub at: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
}

/// A blow over an area, this step.
#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub radius: f32,
    /// How fast it throws what is loose at its middle, metres a second; half that at its edge. Below
    /// 0 it draws it in.
    pub throw: f32,
    /// How much of that goes upward.
    pub lift: f32,
    /// It goes round, counter-clockwise (1) or clockwise (-1), and not only outward (0): what it
    /// reaches is thrown along the way it goes.
    pub swirl: f32,
    /// How far from it bolts are knocked out, metres.
    pub bolts: f32,
}

/// Who is in among the things: loose parts burst when walked into, and nothing stands up again on top of them.
#[derive(Clone, Copy, Debug)]
pub struct Runner {
    pub at: Vec3,
    pub radius: f32,
    pub velocity: Vec3,
}

/// What happened in a step, to be shown, counted and buzzed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A bolt came out, flying `out`.
    Popped { at: Vec3, out: Vec3 },
    /// The runner ran into a loose part at `speed` metres a second.
    Struck { at: Vec3, speed: f32 },
    /// A part was knocked from its place.
    Knocked { at: Vec3, big: bool },
    /// A part burst.
    Burst { at: Vec3, size: Vec3, color: u32 },
    /// The last bolt of a thing is out.
    Down { name: &'static str, at: Vec3 },
    /// A thing stands again.
    Back { at: Vec3, reach: f32 },
}

/// Where a thing's plan builds it: positions are from the thing's middle on the ground.
pub struct Site<'w> {
    world: &'w mut World,
    ground: BodyId,
    middle: Vec3,
    parts: Vec<Part>,
    bolts: Vec<Bolt>,
    links: Vec<Link>,
    cables: Vec<(usize, Vec<Vec3>)>,
}

/// How a part is made: see `Site::part`.
#[derive(Clone, Copy, Debug)]
pub struct Make {
    pub form: Form,
    pub size: Vec3,
    pub turn: Quat,
    pub stuff: Stuff,
    pub color: u32,
    /// Seconds from being knocked to bursting, or None for a frame that never moves.
    pub lasts: Option<f32>,
}

impl Site<'_> {
    /// Adds a part centred at `at` and returns its number.
    pub fn part(&mut self, at: Vec3, m: Make) -> usize {
        let at = self.middle + at;
        let moving = m.lasts.is_some();
        let body = b3::body(self.world, at, m.turn, moving);
        // Loose parts are waded through and never climbed.
        let category = if moving { b3::DEBRIS } else { b3::WORLD };
        match m.form {
            Form::Box => b3::add_box(self.world, body, m.size / 2.0, m.stuff, category),
            Form::Log => {
                let radius = m.size.x / 2.0;
                let end = Vec3::Z * (m.size.z / 2.0 - radius * 0.5);
                b3::add_capsule(self.world, body, -end, end, radius, m.stuff, category);
            }
        }
        self.parts.push(Part {
            body,
            form: m.form,
            size: m.size,
            color: m.color,
            moving,
            lasts: m.lasts.unwrap_or(f32::INFINITY),
            gone: false,
            home: at,
            held: false,
            knocked: None,
            leaned: 0.0,
            velocity: Vec3::ZERO,
            kicked: false,
            carried: false,
        });
        self.parts.len() - 1
    }

    /// Joins part `b` to part `a` (or the ground) at `at`, with a seam or by a bolt.
    pub fn join(&mut self, a: Option<usize>, b: usize, at: Vec3, bolt: Option<usize>) {
        let at = self.middle + at;
        let body = |p: usize| self.parts[p].body;
        let (body_a, body_b) = (a.map_or(self.ground, body), body(b));
        let frame = |body: BodyId| {
            let p = Pose::of(self.world, body);
            let inv = p.turn.inverse();
            b3::xf(inv * (at - p.at), inv)
        };
        let mut d = default_weld_joint_def();
        d.base.body_id_a = body_a;
        d.base.body_id_b = body_b;
        d.base.local_frame_a = frame(body_a);
        d.base.local_frame_b = frame(body_b);
        let joint = create_weld_joint(self.world, &d);
        self.links.push(Link {
            joint,
            a,
            b,
            bolt,
            live: true,
        });
    }

    /// Puts a bolt's head on part `on` at `at`, facing `facing`, and returns its number. The
    /// links then joined by it stay until it is knocked out, or pulled harder than `holds` newtons.
    pub fn bolt(&mut self, on: usize, at: Vec3, facing: Vec3, holds: f32) -> usize {
        let p = Pose::of(self.world, self.parts[on].body);
        let inv = p.turn.inverse();
        self.bolts.push(Bolt {
            on,
            at: inv * (self.middle + at - p.at),
            facing: inv * facing.normalize(),
            holds,
            popped: false,
            leaned: 0.0,
        });
        self.bolts.len() - 1
    }

    /// A cable that hangs on `bolt` and runs through `points`.
    pub fn cable(&mut self, bolt: usize, points: &[Vec3]) {
        let points = points.iter().map(|p| self.middle + *p).collect();
        self.cables.push((bolt, points));
    }
}

impl Part {
    /// Where it was built.
    pub fn home(&self) -> Vec3 {
        self.home
    }
}

impl Thing {
    fn build(
        world: &mut World,
        ground: BodyId,
        name: &'static str,
        middle: Vec3,
        reach: f32,
        plan: fn(&mut Site),
    ) -> Thing {
        let mut site = Site {
            world,
            ground,
            middle,
            parts: Vec::new(),
            bolts: Vec::new(),
            links: Vec::new(),
            cables: Vec::new(),
        };
        plan(&mut site);
        let Site {
            parts,
            bolts,
            links,
            cables,
            ..
        } = site;
        let mut thing = Thing {
            name,
            middle,
            reach,
            parts,
            bolts,
            cables,
            links,
            down: None,
            cleared: None,
            plan,
        };
        thing.hold();
        thing
    }

    /// Where a bolt's head is now, and the way it faces.
    pub fn bolt_pose(&self, world: &World, bolt: &Bolt) -> (Vec3, Vec3) {
        let p = Pose::of(world, self.parts[bolt.on].body);
        (p.apply(bolt.at), p.turn * bolt.facing)
    }

    /// Works out which parts are still tied to the ground.
    fn hold(&mut self) {
        for p in &mut self.parts {
            p.held = !p.moving;
        }
        loop {
            let mut spread = false;
            for l in self.links.iter().filter(|l| l.live) {
                let a = l.a.is_none_or(|a| self.parts[a].held);
                let b = self.parts[l.b].held;
                if a != b {
                    if let Some(a) = l.a {
                        self.parts[a].held = true;
                    }
                    self.parts[l.b].held = true;
                    spread = true;
                }
            }
            if !spread {
                return;
            }
        }
    }

    /// Breaks the links `which` picks.
    pub(crate) fn cut(&mut self, world: &mut World, which: impl Fn(&Link) -> bool) {
        let mut any = false;
        for l in self.links.iter_mut().filter(|l| l.live) {
            if which(l) {
                l.live = false;
                destroy_joint(world, l.joint, true);
                any = true;
            }
        }
        if any {
            self.hold();
        }
    }

    /// Takes a part out of the world, and whatever joined it.
    pub(crate) fn remove(&mut self, world: &mut World, part: usize) {
        self.cut(world, |l| l.a == Some(part) || l.b == part);
        self.parts[part].gone = true;
        destroy_body(world, self.parts[part].body);
    }

    /// The pull on each bolt now, newtons, for tuning what they hold.
    pub fn pulls(&self, world: &World) -> Vec<f32> {
        (0..self.bolts.len()).map(|i| self.pull(world, i)).collect()
    }

    fn pull(&self, world: &World, bolt: usize) -> f32 {
        let links = self.links.iter();
        links
            .filter(|l| l.live && l.bolt == Some(bolt))
            .map(|l| b3::g(joint_get_constraint_force(world, l.joint)).length())
            .fold(0.0, f32::max)
    }

    /// Whether every bolt it had is out.
    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }
}

/// Throws a body the way `way` over the ground at `speed` metres a second, up by `lift` times that
/// and tumbling;
/// one heavier than `light` kilograms goes slower.
pub fn throw(world: &mut World, body: BodyId, way: Vec3, speed: f32, light: f32, lift: f32) {
    let way = way.truncate().normalize_or_zero().extend(0.0);
    let speed = speed * (light / body_get_mass(world, body).max(1e-3)).min(1.0);
    let going = way * speed + Vec3::Z * (lift * speed);
    body_set_linear_velocity(world, body, b3::v(going));
    let tumble = (Vec3::Z.cross(way) + Vec3::Z * 0.3) * speed;
    body_set_angular_velocity(world, body, b3::v(tumble));
}

/// How far a point is from a part, metres.
pub(crate) fn off(world: &World, part: &Part, point: Vec3) -> f32 {
    let p = Pose::of(world, part.body);
    let local = p.turn.inverse() * (point - p.at);
    let half = part.size / 2.0;
    (local - local.clamp(-half, half)).length()
}

/// Every thing in a place.
#[derive(Default)]
pub struct Things {
    pub all: Vec<Thing>,
    /// What is in hand, and what has been thrown and not landed yet (`grip`).
    pub(crate) grip: Grip,
}

impl Things {
    /// Builds a thing on `ground` around `middle` from its plan.
    pub fn add(
        &mut self,
        world: &mut World,
        ground: BodyId,
        name: &'static str,
        middle: Vec3,
        reach: f32,
        plan: fn(&mut Site),
    ) {
        self.all
            .push(Thing::build(world, ground, name, middle, reach, plan));
    }

    /// Runs them on after a physics step, `dt` long, at the time `now`. `floor` is the height below which a
    /// part has fallen out of the place.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        world: &mut World,
        ground: BodyId,
        t: &BoltTuning,
        (now, dt): (f32, f32),
        floor: f32,
        strikers: &[Striker],
        blasts: &[Blast],
        runners: &[Runner],
    ) -> Vec<Event> {
        let mut events = Vec::new();
        // What was thrown strikes like anyone else, and lands with a blow of its own.
        let (thrown, landed) = self.fly(world, t, now, floor, &mut events);
        let strikers = &[strikers, &thrown].concat();
        let blasts = &[blasts, &landed].concat();
        for thing in &mut self.all {
            thing.pop_bolts(world, t, (now, dt), strikers, blasts, &mut events);
            for blast in blasts {
                thing.blow(world, t, blast, &mut events);
            }
            thing.move_parts(world, t, (now, dt), floor, runners, &mut events);
            let cleared = thing.parts.iter().all(|p| p.gone || !p.moving);
            if cleared && thing.cleared.is_none() {
                thing.cleared = Some(now);
            }
            let clear =
                |r: &Runner| (r.at - thing.middle).truncate().length() - r.radius > thing.reach;
            let away = runners.iter().all(clear);
            if thing.cleared.is_some_and(|at| now - at > t.back_after) && away {
                for p in thing.parts.iter().filter(|p| !p.gone) {
                    destroy_body(world, p.body);
                }
                *thing = Thing::build(
                    world,
                    ground,
                    thing.name,
                    thing.middle,
                    thing.reach,
                    thing.plan,
                );
                events.push(Event::Back {
                    at: thing.middle,
                    reach: thing.reach,
                });
            }
        }
        events
    }
}

impl Thing {
    fn pop_bolts(
        &mut self,
        world: &mut World,
        t: &BoltTuning,
        (now, dt): (f32, f32),
        strikers: &[Striker],
        blasts: &[Blast],
        events: &mut Vec<Event>,
    ) {
        for i in 0..self.bolts.len() {
            let bolt = self.bolts[i];
            if bolt.popped {
                continue;
            }
            let (at, out) = self.bolt_pose(world, &bolt);
            let moving = b3::g(body_get_linear_velocity(world, self.parts[bolt.on].body));
            let near = |s: &&Striker| (s.at - at).length() < s.radius + t.radius + t.touch;
            let mut touching = strikers.iter().filter(near).peekable();
            let leaned = match touching.peek() {
                Some(_) => bolt.leaned + dt,
                None => 0.0,
            };
            self.bolts[i].leaned = leaned;
            let struck =
                leaned > t.lean || touching.any(|s| (s.velocity - moving).length() > t.strike);
            let blown = blasts.iter().any(|b| (b.at - at).length() < b.bolts);
            if !(struck || blown || self.pull(world, i) > bolt.holds) {
                continue;
            }
            self.bolts[i].popped = true;
            self.cut(world, |l| l.bolt == Some(i));
            events.push(Event::Popped { at, out });
        }
        if self.down.is_none() && !self.bolts.is_empty() && self.bolts.iter().all(|b| b.popped) {
            self.down = Some(now);
            events.push(Event::Down {
                name: self.name,
                at: self.middle,
            });
        }
    }

    /// Throws every loose part a blast reaches.
    fn blow(&mut self, world: &mut World, t: &BoltTuning, blast: &Blast, events: &mut Vec<Event>) {
        let loose = |p: &&Part| p.moving && !p.gone && !p.held && !p.carried;
        let mut told = false;
        for p in self.parts.iter().filter(loose) {
            let far = off(world, p, blast.at) / blast.radius;
            if far < 1.0 {
                let at = Pose::of(world, p.body).at;
                let away = (at - blast.at).truncate().normalize_or_zero().extend(0.0);
                let speed = blast.throw * (1.0 - 0.5 * far);
                if blast.swirl != 0.0 {
                    // It lasts longer than a step: what it has thrown already is left to fly.
                    let going = b3::g(body_get_linear_velocity(world, p.body)).length();
                    if going > 0.5 * speed * (t.light / body_get_mass(world, p.body)).min(1.0) {
                        continue;
                    }
                    events.push(Event::Struck { at, speed });
                } else if p.knocked.is_some() && !told {
                    // What was flying already is hit again: told once, there may be many.
                    told = true;
                    events.push(Event::Struck {
                        at,
                        speed: speed.abs(),
                    });
                }
                let way = away + Vec3::Z.cross(away) * (1.3 * blast.swirl);
                throw(world, p.body, way, speed, t.light, blast.lift);
            }
        }
    }

    fn move_parts(
        &mut self,
        world: &mut World,
        t: &BoltTuning,
        (now, dt): (f32, f32),
        floor: f32,
        runners: &[Runner],
        events: &mut Vec<Event>,
    ) {
        let over = self.down.is_some_and(|at| now - at > t.linger);
        for i in 0..self.parts.len() {
            let part = self.parts[i];
            if part.gone || !part.moving || part.carried {
                continue;
            }
            let at = Pose::of(world, part.body).at;
            let velocity = b3::g(body_get_linear_velocity(world, part.body));
            self.parts[i].velocity = velocity;
            if part.held {
                continue;
            }
            // A free part that lands hard comes away from the rest.
            if (velocity - part.velocity).length() > t.shatter {
                self.cut(world, |l| l.bolt.is_none() && (l.a == Some(i) || l.b == i));
            }
            let size = part.size;
            // Of several runners, the one it is nearest to is the one that meets it.
            let far = |r: &&Runner| off(world, &part, r.at);
            let Some(&runner) = runners.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else {
                continue;
            };
            let reach = runner.radius + t.touch;
            // Up and down count too: what is met in a jump is hit like anything else.
            let speed = runner.velocity.length();
            // Run into: thrown, or gone through.
            let ahead = runner.velocity.dot(at - runner.at) > 0.0;
            if speed > t.kick_from
                && ahead
                && !part.kicked
                && off(world, &part, runner.at) < reach + 0.3
            {
                self.parts[i].kicked = true;
                events.push(Event::Struck { at, speed });
                let small = size.max_element() <= t.crush_size;
                if small && speed > t.crush {
                    if part.knocked.is_none() {
                        events.push(Event::Knocked { at, big: false });
                    }
                    self.remove(world, i);
                    let color = part.color;
                    events.push(Event::Burst { at, size, color });
                    continue;
                }
                let away = (at - runner.at).truncate().normalize_or_zero();
                let way = runner.velocity.truncate() / speed + away;
                throw(
                    world,
                    part.body,
                    way.extend(0.0),
                    speed * t.kick,
                    t.light,
                    0.5,
                );
            }
            match part.knocked {
                None => {
                    // Leaned on, it gives way: nothing unbolted holds anyone up by being jammed.
                    let near = off(world, &part, runner.at) < reach;
                    let leaned = if near { part.leaned + dt } else { 0.0 };
                    self.parts[i].leaned = leaned;
                    if (at - part.home).length() > t.knocked || leaned > t.lean {
                        self.parts[i].knocked = Some(now);
                        let big = size.max_element() > 1.2;
                        events.push(Event::Knocked { at, big });
                    } else if over {
                        self.parts[i].knocked = Some(now);
                    }
                }
                Some(since) => {
                    let ago = now - since;
                    let met = ago > t.grace && off(world, &part, runner.at) < reach;
                    if ago > part.lasts || met || at.z < floor {
                        // Met as it flies, it is a hit; crunched underfoot, it is not.
                        let fast = (velocity - runner.velocity).length();
                        if met && velocity.length() > t.kick_from && fast > t.kick_from {
                            events.push(Event::Struck { at, speed: fast });
                        }
                        self.remove(world, i);
                        let color = part.color;
                        events.push(Event::Burst { at, size, color });
                    }
                }
            }
        }
    }
}
