//! Picking up a loose part of a thing (`bolts`), carrying it and throwing it. Whoever does it says
//! where the part should be each step (`Things::carry`); while it is carried it goes there whatever
//! it weighs, passes through the carrier and does not burst. Thrown (`Things::hurl`), it flies like
//! anything else until it hits: then it knocks out the bolts it touches, throws what is loose round
//! it, and bursts.

use box3d_rust::body::{
    body_get_linear_velocity, body_get_mass, body_get_shapes, body_set_angular_velocity,
    body_set_linear_velocity,
};
use box3d_rust::shape::{shape_get_filter, shape_set_filter};
use box3d_rust::world::World;
use box3d_rust::BodyId;
use glam::{Vec2, Vec3};

use crate::b3;
use crate::bolts::{off, Blast, Event, Striker, Things};
use crate::rig::Pose;
use crate::tuning::{BoltTuning, GripTuning};

/// Which part: a thing, and a part of it.
type Which = (usize, usize);

/// The most that can each have something in hand.
pub const HANDS: usize = 4;

/// What one of them has in hand.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    which: Option<Which>,
    /// Where the part was to be on the last step.
    to: Option<Vec3>,
}

/// What is in hand and what is in the air. Whoever holds or throws is a number, `who`.
#[derive(Clone, Debug, Default)]
pub struct Grip {
    hands: [Hold; HANDS],
    flying: Vec<Flying>,
}

/// Something thrown, on its way.
#[derive(Clone, Copy, Debug)]
pub struct Thrown {
    pub who: usize,
    pub which: (usize, usize),
    pub at: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug)]
struct Flying {
    who: usize,
    which: Which,
    since: f32,
    velocity: Vec3,
    /// Clear of whoever threw it, so it may touch them again.
    clear: bool,
}

/// Lets a body touch the spider, or not.
fn touches(world: &mut World, body: BodyId, spider: bool) {
    for shape in body_get_shapes(world, body, 8) {
        let mut filter = shape_get_filter(world, shape);
        if spider {
            filter.mask_bits |= b3::SPIDER | b3::HULL;
        } else {
            filter.mask_bits &= !(b3::SPIDER | b3::HULL);
        }
        shape_set_filter(world, shape, filter, true);
    }
}

/// The velocity that takes something from `from` to `to` at `speed` metres a second over the ground,
/// gravity allowed for.
pub fn lob(from: Vec3, to: Vec3, speed: f32) -> Vec3 {
    let flat = (to - from).truncate();
    let time = (flat.length() / speed).max(0.05);
    (flat / time).extend((to.z - from.z) / time + 4.9 * time)
}

impl Things {
    /// The loose part within `g.reach` metres of `at` that is nearest, of those on the side `ahead`
    /// (a way over the ground) that can be lifted.
    pub fn in_reach(
        &self,
        world: &World,
        g: &GripTuning,
        at: Vec3,
        ahead: Vec2,
    ) -> Option<(usize, usize)> {
        let mut best: Option<(f32, Which)> = None;
        for (k, thing) in self.all.iter().enumerate() {
            for (i, p) in thing.parts.iter().enumerate() {
                if p.gone || !p.moving || p.held || p.carried {
                    continue;
                }
                let long = p.size.max_element();
                if long > g.longest || body_get_mass(world, p.body) > g.heaviest {
                    continue;
                }
                let far = off(world, p, at);
                let to = (Pose::of(world, p.body).at - at).truncate();
                let faced = to.normalize_or_zero().dot(ahead) > 0.35;
                if far < g.reach && faced && best.is_none_or(|b| far < b.0) {
                    best = Some((far, (k, i)));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Takes a part in hand.
    pub fn grab(&mut self, world: &mut World, who: usize, which: (usize, usize)) {
        let (k, i) = which;
        let thing = &mut self.all[k];
        thing.cut(world, |l| l.a == Some(i) || l.b == i);
        thing.parts[i].carried = true;
        touches(world, thing.parts[i].body, false);
        self.grip.hands[who] = Hold {
            which: Some(which),
            to: None,
        };
    }

    /// The part in hand: its size, and half its height as it is turned now.
    pub fn in_hand(&self, world: &World, who: usize) -> Option<(Vec3, f32)> {
        let (k, i) = self.grip.hands[who].which?;
        let p = &self.all[k].parts[i];
        let up = Pose::of(world, p.body).turn.inverse() * Vec3::Z;
        Some((p.size, (up.abs() * p.size).element_sum() / 2.0))
    }

    #[allow(clippy::too_many_arguments)]
    /// Takes the part in hand to `to`, turning about the vertical at `spin` radians a second.
    /// Call it before each physics step.
    pub fn carry(
        &mut self,
        world: &mut World,
        g: &GripTuning,
        who: usize,
        to: Vec3,
        spin: f32,
        dt: f32,
    ) {
        let hand = &mut self.grip.hands[who];
        let Some((k, i)) = hand.which else {
            return;
        };
        let body = self.all[k].parts[i].body;
        let at = Pose::of(world, body).at;
        // As fast as the place moves, and faster by how far behind it is.
        let moving = hand.to.map_or(Vec3::ZERO, |last| (to - last) / dt);
        let going = moving + (to - at) * g.pull;
        hand.to = Some(to);
        body_set_linear_velocity(world, body, b3::v(going.clamp_length_max(g.fastest)));
        body_set_angular_velocity(world, body, b3::v(Vec3::Z * spin));
    }

    /// Lets the part in hand go at `velocity`.
    pub fn hurl(&mut self, world: &mut World, who: usize, velocity: Vec3, now: f32) {
        let Some(which) = self.grip.hands[who].which.take() else {
            return;
        };
        let p = &mut self.all[which.0].parts[which.1];
        p.carried = false;
        p.kicked = true;
        p.knocked = Some(now);
        body_set_linear_velocity(world, p.body, b3::v(velocity));
        let tumble = Vec3::Z.cross(velocity) * 0.5;
        body_set_angular_velocity(world, p.body, b3::v(tumble));
        self.grip.flying.push(Flying {
            who,
            which,
            since: now,
            velocity,
            clear: false,
        });
    }

    /// Everything thrown that has not landed.
    pub fn thrown(&self, world: &World) -> Vec<Thrown> {
        let flying = self.grip.flying.iter();
        let still = flying.filter(|f| !self.all[f.which.0].parts[f.which.1].gone);
        still
            .map(|f| {
                let p = &self.all[f.which.0].parts[f.which.1];
                Thrown {
                    who: f.who,
                    which: f.which,
                    at: Pose::of(world, p.body).at,
                    velocity: b3::g(body_get_linear_velocity(world, p.body)),
                    radius: p.size.max_element() / 2.0,
                }
            })
            .collect()
    }

    /// Bursts something thrown on whatever it has hit: its size and colour.
    pub fn burst(&mut self, world: &mut World, which: (usize, usize)) -> (Vec3, u32) {
        self.grip.flying.retain(|f| f.which != which);
        let p = self.all[which.0].parts[which.1];
        self.all[which.0].remove(world, which.1);
        (p.size, p.color)
    }

    /// What a throw from `from` the way `ahead` should hit: a bolt still in, or else something
    /// loose, no further than `g.far` and within `g.cone` of the way (a cosine).
    pub fn mark(&self, world: &World, g: &GripTuning, from: Vec3, ahead: Vec2) -> Option<Vec3> {
        let score = |at: Vec3| {
            let to = (at - from).truncate();
            let faced = to.normalize_or_zero().dot(ahead);
            let fits = faced > g.cone && (2.5..g.far).contains(&to.length());
            fits.then(|| to.length() * (1.0 + 6.0 * (1.0 - faced)))
        };
        let nearest = |all: Vec<Vec3>| {
            let scored = all.into_iter().filter_map(|at| Some((score(at)?, at)));
            scored.min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1)
        };
        let bolts = self.all.iter().flat_map(|t| {
            let left = t.bolts.iter().filter(|b| !b.popped);
            left.map(|b| t.bolt_pose(world, b).0)
        });
        nearest(bolts.collect()).or_else(|| {
            let parts = self.all.iter().flat_map(|t| &t.parts);
            let loose = parts.filter(|p| p.moving && !p.gone && !p.held && !p.carried);
            let whole = loose.filter(|p| p.knocked.is_none());
            nearest(whole.map(|p| Pose::of(world, p.body).at).collect())
        })
    }

    /// Follows what has been thrown: what it strikes with this step, and the blows of what landed.
    pub(crate) fn fly(
        &mut self,
        world: &mut World,
        t: &BoltTuning,
        now: f32,
        floor: f32,
        events: &mut Vec<Event>,
    ) -> (Vec<Striker>, Vec<Blast>) {
        let (mut strikers, mut landed) = (Vec::new(), Vec::new());
        let all = &mut self.all;
        self.grip.flying.retain_mut(|f| {
            let thing = &mut all[f.which.0];
            let p = thing.parts[f.which.1];
            if p.gone {
                return false;
            }
            let at = Pose::of(world, p.body).at;
            let velocity = b3::g(body_get_linear_velocity(world, p.body));
            let ago = now - f.since;
            if !f.clear && ago > 0.35 {
                f.clear = true;
                touches(world, p.body, true);
            }
            let hit = (velocity - f.velocity).length() > t.land && ago > 0.03;
            let was = std::mem::replace(&mut f.velocity, velocity);
            if at.z < floor || ago > 4.0 {
                return false;
            }
            let half = p.size.max_element() / 2.0;
            strikers.push(Striker {
                at,
                velocity: was,
                radius: half,
            });
            if !hit {
                return true;
            }
            events.push(Event::Struck {
                at,
                speed: was.length(),
            });
            landed.push(Blast {
                at,
                radius: half + t.land_reach,
                throw: t.land_throw,
                lift: 0.6,
                swirl: 0.0,
                bolts: half + t.touch + t.radius,
            });
            thing.remove(world, f.which.1);
            events.push(Event::Knocked { at, big: false });
            events.push(Event::Burst {
                at,
                size: p.size,
                color: p.color,
            });
            false
        });
        (strikers, landed)
    }
}
