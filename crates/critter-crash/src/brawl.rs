//! A brawl: two to four critters on a deck with no rail, each trying to knock the others off it.
//!
//! - **A blow** (`fight`'s moves, a landing, a rival run into, something thrown) sends a critter
//!   flying and leaves it reeling for a moment, its legs no help. It also shakes its bolts loose
//!   (`Fighter::loose`), and the looser it is the further the next blow sends it. So nobody is knocked out by
//!   the first touch, and nobody can hang on for ever.
//! - **Off the deck** is a knock-out for whoever hit it last. It comes back with its bolts tight, and
//!   nothing can touch it for a moment. A critter that walks off by itself gives the point to its
//!   rival, or with several rivals loses one.
//! - **The match** ends at so many knock-outs, or when the time is up; level then, the next one wins.
//! - **One player** has the camera behind their critter and steers from its seat, as everywhere else.
//!   **Several** share one picture that does not turn, so there the sticks point at the screen
//!   (`read_by_screen`): a critter goes and faces where they point, and an attack that has a front
//!   turns to the nearest rival by itself.
//! - **A seat nobody has** is played by the computer (`rival`), and anyone who comes may take it over.

use box3d_rust::world::World;
use glam::{Vec2, Vec3};

use crate::bolts::{Blast, Things};
use crate::camera::Follow;
use crate::controller::Command;
use crate::critter::Critter;
use crate::grip::HANDS;
use crate::ik::wrap;
use crate::lab::{Input, Lab, Place, Sound, STEP};
use crate::moves::{Moves, Sticks, Trick};
use crate::rival::{Rival, Sight};
use crate::room::{colors, Builder, Room};
use crate::tuning::Tuning;
use crate::yard;

/// The most critters in a brawl.
pub const MOST: usize = HANDS;

/// How a critter stands in a brawl. Times are the lab's clock.
#[derive(Clone, Debug, Default)]
pub struct Fighter {
    /// How loose its bolts are: 0 is all tight.
    pub loose: f32,
    /// The knock-outs it has made.
    pub points: i32,
    /// The computer's, when nobody has this seat.
    pub rival: Option<Rival>,
    /// Its sticks point at the screen, and not from its own seat.
    pub(crate) by_screen: bool,
    /// It reels, and cannot be hit, until then.
    pub(crate) reels: f32,
    safe: f32,
    /// Who hit it last, and when.
    hit_by: Option<(usize, f32)>,
    /// The way of the dash it is in.
    aim: f32,
}

/// The match.
#[derive(Clone, Debug)]
pub struct Brawl {
    pub left: f32,
    /// The time is up and it is level: the next knock-out wins.
    pub sudden: bool,
    pub winner: Option<usize>,
    /// Seconds since it was won.
    pub since: f32,
    /// Several players have one picture between them.
    pub shared: bool,
}

impl Brawl {
    pub fn over(&self) -> bool {
        self.winner.is_some()
    }
}

/// Where they start and come back, and the way they face there: across the deck from one another.
fn spots(t: &Tuning) -> [(Vec3, f32); MOST] {
    let [up, across] = t.brawl.half;
    let quarter = std::f32::consts::FRAC_PI_2;
    [
        (Vec3::new(0.0, across * 0.5, 0.0), -quarter),
        (Vec3::new(0.0, -across * 0.5, 0.0), quarter),
        (Vec3::new(-up * 0.55, 0.0, 0.0), 0.0),
        (Vec3::new(up * 0.55, 0.0, 0.0), 2.0 * quarter),
    ]
}

/// Builds the deck, with a few things on it to throw and to hide behind.
pub fn build(world: &mut World, t: &Tuning) -> Room {
    let [up, across] = t.brawl.half;
    let mut b = Builder::new(world);
    let ground = b.ground(-up, up, 2.0 * across, 0.0);
    let props = b.finish();
    let mut things = Things::default();
    yard::for_a_brawl(&mut things, world, ground, t.brawl.half);
    Room {
        props,
        things,
        ground: Some(ground),
        pen: None,
        enemies: Vec::new(),
        checkpoints: vec![Vec3::ZERO],
        goal: None,
        floor: -6.0,
    }
}

impl Lab {
    /// A brawl of as many critters as `hands`, two to four: a player's where it is true, and the
    /// computer's where it is not.
    pub fn brawl(tuning: Tuning, hands: &[bool]) -> Lab {
        let mut lab = Lab::alone(tuning, Place::Brawl);
        let places = spots(&lab.tuning);
        let count = hands.len().clamp(2, MOST);
        let (world, t) = (&mut lab.world, &lab.tuning);
        lab.me.stand(world, t, places[0].0, places[0].1);
        for (k, (at, yaw)) in places.into_iter().enumerate().take(count).skip(1) {
            lab.others.push(Critter::new(world, t, k, at, yaw));
        }
        lab.follow = Follow::new(&t.camera, places[0].1);
        lab.brawl = Some(Brawl {
            left: t.brawl.seconds,
            sudden: false,
            winner: None,
            since: 0.0,
            // One player who has the first critter sits behind it.
            shared: hands.iter().filter(|h| **h).count() != 1 || hands.first() != Some(&true),
        });
        for k in 0..count {
            lab.give(k, hands.get(k).copied().unwrap_or(false));
        }
        lab
    }

    /// Starts a new brawl in place of whatever is on, keeping the tuning and the assist's level.
    pub fn start_brawl(&mut self, hands: &[bool]) {
        let assist = self.me.controller.assist;
        *self = Lab::brawl(self.tuning.clone(), hands);
        self.each(|lab, _| lab.me.controller.assist = assist);
    }

    /// Which critters a player has.
    pub fn hands(&self) -> Vec<bool> {
        self.critters().map(|c| c.fighter.rival.is_none()).collect()
    }

    /// Gives critter `k` to a player, or to the computer.
    pub fn give(&mut self, k: usize, player: bool) {
        self.turn(k, |lab| {
            let rival = Rival::new(k as u32 + 1);
            lab.me.fighter.rival = (!player).then_some(rival);
            lab.me.moves = Moves::new();
        });
        let shared = self.shared();
        self.turn(k, |lab| lab.me.fighter.by_screen = shared || !player);
    }

    /// Makes critter `k`'s bolts this loose.
    pub fn loosen(&mut self, k: usize, loose: f32) {
        self.turn(k, |lab| lab.me.fighter.loose = loose);
    }

    /// Whether several players share the picture.
    pub fn shared(&self) -> bool {
        self.brawl.as_ref().is_some_and(|b| b.shared)
    }

    /// What `me` is really steered by this step: the computer's sticks where nobody has them, and
    /// none at all while it reels or when the match is not on.
    pub(crate) fn fighting_input(&mut self, given: Input) -> Input {
        let Some(brawl) = &self.brawl else {
            return given;
        };
        let still = Input::Sticks(Sticks::default());
        if brawl.over() || self.reeling() {
            return still;
        }
        if self.me.fighter.rival.is_none() {
            return given;
        }
        if !self.run.started {
            return still;
        }
        let nearest = self.nearest_rival();
        let rival = nearest.map(|k| &self.others[k]);
        let sight = Sight {
            now: self.time,
            at: self.place_of(&self.me).truncate(),
            half: Vec2::from(self.tuning.brawl.half),
            rival: rival.map(|r| self.place_of(r).truncate()),
            charging: rival.is_some_and(|r| r.moves.charge(&self.tuning).is_some()),
        };
        let t = &self.tuning.brawl;
        let mind = self.me.fighter.rival.as_mut();
        mind.map_or(still, |mind| Input::Sticks(mind.think(&sight, t)))
    }

    pub(crate) fn place_of(&self, c: &Critter) -> Vec3 {
        c.rig.hull_pose(&self.world).at
    }

    pub(crate) fn reeling(&self) -> bool {
        self.me.is_reeling(self.time)
    }

    /// Whether `c` cannot be hit now, having only just come back.
    pub fn is_safe(&self, c: &Critter) -> bool {
        self.time < c.fighter.safe
    }

    /// The rival nearest to `me` that is still on the deck: its place among `others`.
    fn nearest_rival(&self) -> Option<usize> {
        let at = self.place_of(&self.me);
        let all = self.others.iter().enumerate();
        let up = all.filter(|(_, c)| self.place_of(c).z > -0.5);
        let far = |c: &Critter| (self.place_of(c) - at).length();
        up.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map(|(k, _)| k)
    }

    /// The way over the ground from `me` to the nearest rival, radians from +x.
    fn to_rival(&self) -> Option<f32> {
        let rival = &self.others[self.nearest_rival()?];
        let to = (self.place_of(rival) - self.place_of(&self.me)).truncate();
        Some(to.y.atan2(to.x))
    }

    /// Where a throw from `from` should hit a rival, if it should, and the way it goes: ahead of a
    /// critter steered from its seat, and at the nearest one for one steered by the screen.
    pub(crate) fn throw_at(&self, from: Vec3, ahead: Vec2) -> (Option<Vec3>, Vec2) {
        let Some(rival) = self.nearest_rival().map(|k| self.place_of(&self.others[k])) else {
            return (None, ahead);
        };
        let to = (rival - from).truncate();
        let way = to.normalize_or(ahead);
        if self.me.fighter.by_screen {
            return (Some(rival), way);
        }
        let faced = way.dot(ahead) > self.tuning.grip.cone;
        (faced.then_some(rival), ahead)
    }

    /// Reads sticks that point at the screen, whose top is the +x way.
    pub(crate) fn read_by_screen(&mut self, s: Sticks) -> (Command, Option<Trick>) {
        let yaw = self.heading();
        // Pulled back against the way it runs up the screen, it slides.
        let speed = self.going().x;
        let (mut c, started) = self.me.moves.read(s, STEP, speed, &self.tuning);
        let way = s.way();
        if started == Some(Trick::Dash) {
            self.me.fighter.aim = self.to_rival().unwrap_or(yaw);
        }
        let trick = self.me.moves.active();
        let face = match trick {
            Some(Trick::Dash) => Some(self.me.fighter.aim),
            Some(Trick::Slide) => None,
            Some(Trick::Rear | Trick::Slam | Trick::Throw) => self.to_rival(),
            _ => (way.length() > 0.1).then(|| way.y.atan2(way.x)),
        };
        let off = face.map_or(0.0, |f| wrap(f - yaw));
        let h = &self.tuning.hand;
        let most = h.turn_rate.to_radians();
        c.yaw_rate += (off * h.turn_gain).clamp(-most, most);
        c.velocity = if trick == Some(Trick::Dash) {
            // The jet is on its back: it burns only as far as it faces the way it goes.
            c.thrust *= off.cos().max(0.0);
            Vec2::from_angle(off) * self.tuning.moves.dash_speed
        } else {
            Vec2::from_angle(-yaw).rotate(c.velocity)
        };
        (c, started)
    }

    /// While `me` reels its legs only keep it up.
    pub(crate) fn reel(&self, c: &mut Command) {
        if self.brawl.is_some() && self.reeling() {
            c.velocity = Vec2::ZERO;
            c.yaw_rate = 0.0;
            c.push = self.tuning.brawl.reel_push;
        }
    }

    /// What this step's blows (each with whose it is), the hulls and what has been thrown do to the critters.
    pub(crate) fn clash(&mut self, blows: &[(usize, Blast)]) {
        if self.brawl.as_ref().is_none_or(Brawl::over) {
            return;
        }
        let mut hits: Vec<(usize, usize, Vec3, f32)> = Vec::new();
        let t = self.tuning.brawl.clone();
        let radius = self.tuning.body.radius;
        let all: Vec<(Vec3, Vec3)> = self
            .critters()
            .map(|c| (self.place_of(c), c.velocity(&self.world)))
            .collect();
        for &(by, b) in blows {
            for (k, &(at, _)) in all.iter().enumerate() {
                let far = ((at - b.at).length() - 0.6 * radius).max(0.0) / b.radius;
                if k == by || far >= 1.0 {
                    continue;
                }
                let away = (at - b.at).truncate();
                let away = away.normalize_or(Vec2::X).extend(0.0);
                let way = away + Vec3::Z.cross(away) * (0.3 * b.swirl);
                let hard = 1.0 - 0.4 * far;
                let up = (b.throw * b.lift * t.lift).max(2.0);
                let flung = (way * b.throw + Vec3::Z * up) * hard;
                hits.push((by, k, flung, (b.throw.abs().max(up)) * hard));
            }
        }
        // Run into: whoever is faster toward the other is the one who hit.
        for (a, &(from, going)) in all.iter().enumerate() {
            for (b, &(to, coming)) in all.iter().enumerate() {
                let way = (to - from).truncate();
                let close = way.length() < 2.0 * radius + 0.3 && (to.z - from.z).abs() < 0.9;
                let way = way.normalize_or_zero();
                let (fast, back) = (going.truncate().dot(way), -coming.truncate().dot(way));
                if a != b && close && fast > t.ram_from && fast > back {
                    let flung = (way * fast * t.ram).extend(3.0);
                    hits.push((a, b, flung, fast));
                }
            }
        }
        for thrown in self.room.things.thrown(&self.world) {
            let speed = thrown.velocity.length();
            let struck = all
                .iter()
                .position(|(at, _)| (*at - thrown.at).length() < radius + thrown.radius);
            let Some(k) = struck.filter(|k| *k != thrown.who && speed > 5.0) else {
                continue;
            };
            let way = thrown.velocity.truncate() * t.thrown;
            hits.push((thrown.who, k, way.extend(4.0), speed * t.thrown));
            let (size, color) = self.room.things.burst(&mut self.world, thrown.which);
            self.effects.shatter(thrown.at, size, color);
            self.hear(Sound::Crack, 1.0);
        }
        for (by, k, flung, hard) in hits {
            if self.turn(k, |lab| lab.take(by, flung, hard)) {
                self.turn(by, Lab::combo_hit);
            }
        }
    }

    /// `me` takes a blow from critter `by` that would throw it at `flung` with its bolts half tight,
    /// `hard` metres a second hard. False if it could not be hit.
    fn take(&mut self, by: usize, flung: Vec3, hard: f32) -> bool {
        let (now, t) = (self.time, self.tuning.brawl.clone());
        let f = &mut self.me.fighter;
        let lately = f.hit_by.is_some_and(|(_, at)| now - at < t.again);
        if now < f.safe || lately {
            return false;
        }
        let velocity = flung * (t.blow * (t.least + f.loose));
        f.hit_by = Some((by, now));
        f.loose = (f.loose + t.hurt * hard / 10.0).min(t.most);
        let how = f.loose / t.most;
        f.reels = now + t.reel[0] + (t.reel[1] - t.reel[0]) * how;
        self.me.rig.fling(&mut self.world, velocity);
        // Whatever it was at is over, and what it held falls.
        self.me.moves = Moves::new();
        self.me.fight.whirl = None;
        self.me.slam = None;
        let seat = self.me.seat;
        self.room
            .things
            .hurl(&mut self.world, seat, Vec3::ZERO, now);
        let at = self.place_of(&self.me);
        let strength = (velocity.length() / 14.0).clamp(0.25, 1.0);
        self.effects.flash(at + Vec3::Z * 0.4, strength);
        // The bolts it is losing.
        for side in [-1.0f32, 1.0] {
            let out = Vec3::new(-velocity.y, velocity.x, 0.0).normalize_or_zero() * side;
            self.effects
                .bolt(at, out + Vec3::Z * 0.6, 0.3, colors::BOLT);
        }
        self.shake = self.shake.max(strength * 0.8);
        self.hold(strength);
        self.hear(Sound::Hit, strength);
        self.me.messages.push(format!("hit:{strength:.2}"));
        true
    }

    /// Knock-outs, the clock and the end of the match.
    pub(crate) fn run_brawl(&mut self) {
        let Some(brawl) = &mut self.brawl else {
            return;
        };
        if brawl.over() {
            brawl.since += STEP;
            // The loser may still be on its way down: it comes back to watch.
            self.each(|lab, _| {
                if lab.place_of(&lab.me).z < lab.room.floor {
                    lab.come_back();
                }
            });
            return;
        }
        for k in 0..=self.others.len() {
            let fell = self.turn(k, |lab| lab.place_of(&lab.me).z < lab.room.floor);
            if fell {
                self.knocked_out(k);
            }
        }
        let win = self.tuning.brawl.win;
        let started = self.run.started;
        let points: Vec<i32> = self.critters().map(|c| c.fighter.points).collect();
        let best = points.iter().copied().max().unwrap_or(0);
        let leader = points.iter().position(|p| *p == best);
        let alone = points.iter().filter(|p| **p == best).count() == 1;
        let Some(brawl) = self.brawl.as_mut().filter(|_| started) else {
            return;
        };
        let before = brawl.left.ceil();
        brawl.left = (brawl.left - STEP).max(0.0);
        let tick = brawl.left.ceil() < before && (0.5..5.5).contains(&brawl.left);
        if best >= win || (brawl.left <= 0.0 && alone) {
            brawl.winner = leader;
            self.hear(Sound::End, 1.0);
            let won = leader.unwrap_or(0);
            self.turn(won, |lab| lab.me.messages.push("win".into()));
        } else if brawl.left <= 0.0 && !brawl.sudden {
            brawl.sudden = true;
            self.notice = Some(("LEVEL! NEXT ONE WINS".into(), self.time));
        } else if tick {
            self.hear(Sound::Tick, 0.6);
        }
    }

    /// Critter `k` is off the deck: whose point that is, and back it comes.
    fn knocked_out(&mut self, k: usize) {
        let (now, credit) = (self.time, self.tuning.brawl.credit);
        let two = self.others.len() == 1;
        let hit_by = self.turn(k, |lab| lab.me.fighter.hit_by);
        let by = hit_by.filter(|h| now - h.1 < credit).map(|h| h.0);
        let by = by.or(two.then(|| 1 - k));
        match by {
            Some(by) => self.turn(by, |lab| {
                lab.me.fighter.points += 1;
                lab.me.messages.push("smash".into());
            }),
            None => self.turn(k, |lab| {
                let points = &mut lab.me.fighter.points;
                *points = (*points - 1).max(0);
            }),
        }
        let name = self.name(k);
        let said = match (by, hit_by.is_some()) {
            (Some(_), true) if name == "YOU" => "YOU'RE OUT!".into(),
            (Some(_), true) => format!("{name} IS OUT!"),
            _ => format!("{name} FELL OFF!"),
        };
        self.notice = Some((said, now));
        self.slow = self.tuning.bolts.slow_time;
        self.shake = 1.0;
        self.hear(Sound::Out, 1.0);
        self.turn(k, Lab::come_back);
    }

    /// `me` stands on the deck again, as far from its rivals as it can, its bolts tight.
    fn come_back(&mut self) {
        let far = |at: Vec3| {
            let all = self.others.iter().map(|c| (self.place_of(c) - at).length());
            all.fold(f32::INFINITY, f32::min)
        };
        let places = spots(&self.tuning);
        let best = places
            .into_iter()
            .max_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        let (at, yaw) = best.unwrap_or(places[0]);
        let seat = self.me.seat;
        self.room
            .things
            .hurl(&mut self.world, seat, Vec3::ZERO, self.time);
        self.me.stand(&mut self.world, &self.tuning, at, yaw);
        let f = &mut self.me.fighter;
        f.loose = 0.0;
        f.hit_by = None;
        f.reels = 0.0;
        f.safe = self.time + self.tuning.brawl.safe;
        self.me.messages.push("out".into());
        if seat == 0 && !self.shared() {
            self.follow = Follow::new(&self.tuning.camera, yaw);
        }
        // What lies about there makes room.
        self.me.blasts.push(Blast {
            at: at + Vec3::Z * 0.3,
            radius: 3.0,
            throw: 5.0,
            lift: 0.4,
            swirl: 0.0,
            bolts: 0.0,
        });
        self.effects.wave(at + Vec3::Z * 0.1, 3.0, colors::GOAL);
    }

    /// What critter `k` is called on the screen.
    pub fn name(&self, k: usize) -> String {
        let hands = self.hands();
        let players = hands.iter().filter(|h| **h).count();
        match (hands[k], players) {
            (true, 1) => "YOU".into(),
            (true, _) => format!("PLAYER {}", k + 1),
            (false, _) if hands.len() - players == 1 => "ROBO".into(),
            (false, _) => format!("ROBO {}", k + 1),
        }
    }
}
