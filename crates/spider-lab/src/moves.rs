//! Two sticks to what the legs should do (Docs/PROTO_PHYSICS.md, "Controls"). Each stick is one
//! side's legs, tank style: their sum walks, their difference turns, both to one side crabs, and
//! pulling them apart or together poses the body. Tricks are read from how the sticks move, like
//! a fighting game's motion inputs: a *snap* is a signal going from rest (under `flick`) to
//! full (over `full`) within `window` seconds.
//!
//! | Trick | Sticks |
//! |---|---|
//! | Gear up | both held fully forward: speed builds to `gear_speed` |
//! | Dash | both snapped forward twice within two windows |
//! | Slide | from speed, both snapped back |
//! | Rear up | held apart longer than a window |
//! | Slam | snapped forward while rearing (or just after) |
//! | Jump | snapped apart and let go within a window |
//! | Hunker | held together |
//!
//! Turning is not a trick: however fast the sticks go apart it is one smooth curve from the
//! gentlest turn to the fastest (`turn_for`), eased at `turn_accel`. A snap that span it round was
//! tried, and could not be told from wanting to turn.
//!
//! One hand (`steer::Hand`) asks for less and gets it more simply (`Moves::answer`): it says
//! which way to go and the spider turns to face it as it goes, a flick is the dash (a pounce), a
//! hold is the rear-up and letting go is the slam. Turning back at speed slides by itself.

use glam::Vec2;

use crate::controller::{Arms, Command};
use crate::ik::wrap;
use crate::steer::Hand;
use crate::tuning::{DriveTuning, Tuning};

/// The two sticks, each -1..1: x right, y forward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    pub left: Vec2,
    pub right: Vec2,
}

impl Sticks {
    /// Both forward: forward.
    pub fn drive(&self) -> f32 {
        (self.left.y + self.right.y) / 2.0
    }
    /// Left forward and right back: positive (a turn to the right).
    pub fn turn(&self) -> f32 {
        (self.left.y - self.right.y) / 2.0
    }
    /// Apart: positive.
    pub fn spread(&self) -> f32 {
        (self.right.x - self.left.x) / 2.0
    }
    /// Both to the right: positive.
    pub fn crab(&self) -> f32 {
        (self.left.x + self.right.x) / 2.0
    }
}

/// A trick, for the screen to name as it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Dash,
    Slide,
    Rear,
    Slam,
    Jump,
    Hunker,
}

impl Trick {
    pub fn name(self) -> &'static str {
        match self {
            Trick::Dash => "DASH",
            Trick::Slide => "SLIDE STOP",
            Trick::Rear => "REAR UP",
            Trick::Slam => "SLAM",
            Trick::Jump => "JUMP",
            Trick::Hunker => "HUNKER",
        }
    }
}

/// When a signal last rested (under `flick`), to tell a snap from a slow push.
#[derive(Clone, Copy, Debug, Default)]
struct Edge {
    rested_at: f32,
    was_full: bool,
}

impl Edge {
    /// Feeds the signal's size now; true the moment it snaps to full.
    fn snap(&mut self, value: f32, now: f32, t: &Tuning) -> bool {
        let m = &t.moves;
        if value < m.flick {
            self.rested_at = now;
        }
        let full = value > m.full;
        let snapped = full && !self.was_full && now - self.rested_at <= m.window;
        self.was_full = full;
        snapped
    }
}

/// The trick reader (see the module header).
#[derive(Clone, Debug, Default)]
pub struct Moves {
    now: f32,
    /// 0 to 1: how far into gear-up.
    gear: f32,
    forward: Edge,
    back: Edge,
    apart: Edge,
    /// When both last snapped forward (for the dash's double tap).
    last_forward_snap: Option<f32>,
    /// When the sticks went apart, while they stay apart.
    apart_since: Option<f32>,
    /// The turn asked for now, radians a second counter-clockwise.
    turning: f32,
    /// The trick running and when it ends; when it started.
    active: Option<(Trick, f32)>,
    began: f32,
    /// Whether the last step was hunkering, so a held hunker is named once.
    hunkering: bool,
    /// When rearing last ended (a slam may follow within a window).
    reared_until: f32,
    /// A pounce asked for and not yet begun, and the way of the one running (world frame).
    pounce: Option<Vec2>,
    aim: Vec2,
}

impl Moves {
    pub fn new() -> Moves {
        Moves {
            reared_until: f32::NEG_INFINITY,
            ..Moves::default()
        }
    }

    /// How far into gear-up, 0 to 1.
    pub fn gear(&self) -> f32 {
        self.gear
    }

    /// The trick running now.
    pub fn active(&self) -> Option<Trick> {
        self.active.map(|(t, _)| t)
    }

    /// The command for this step and the trick that started on it, if any. `speed` is the
    /// hull's forward speed now (metres a second).
    pub fn read(&mut self, s: Sticks, dt: f32, speed: f32, t: &Tuning) -> (Command, Option<Trick>) {
        self.now += dt;
        let now = self.now;
        let m = &t.moves;
        let d = &t.drive;
        if let Some((_, end)) = self.active {
            if now >= end {
                self.active = None;
            }
        }
        let mut started = None;
        let mut begin = |me: &mut Moves, trick: Trick, length: f32| {
            me.active = Some((trick, now + length));
            me.began = now;
            started = Some(trick);
        };

        // Gear up while both are held fully forward.
        let both_full = s.left.y > m.full && s.right.y > m.full;
        self.gear = if both_full {
            (self.gear + dt / m.gear_time).min(1.0)
        } else {
            (self.gear - dt * 3.0).max(0.0)
        };

        let fwd = self.forward.snap(s.left.y.min(s.right.y), now, t);
        let back = self.back.snap((-s.left.y).min(-s.right.y), now, t);
        let spread = s.spread();
        let apart_snap = self.apart.snap(spread, now, t);
        let rearing = matches!(self.active, Some((Trick::Rear, _)));

        if fwd {
            let double = self
                .last_forward_snap
                .is_some_and(|at| now - at <= 2.0 * m.window);
            if rearing || now - self.reared_until <= m.window {
                begin(self, Trick::Slam, m.slam_time);
            } else if double {
                begin(self, Trick::Dash, m.dash_time);
            }
            self.last_forward_snap = Some(now);
        } else if back && speed > d.walk_speed * 0.6 {
            begin(self, Trick::Slide, m.slide_time);
        }

        // Apart: a quick pull and release jumps; held, it rears up.
        if spread > m.flick {
            if apart_snap {
                self.apart_since = Some(now);
            }
            let held = self.apart_since.map_or(0.0, |at| now - at);
            if held > m.window && spread > m.full && self.active.is_none() {
                begin(self, Trick::Rear, f32::INFINITY);
            }
        } else {
            if let Some(at) = self.apart_since.take() {
                if now - at <= m.window && self.active.is_none() {
                    begin(self, Trick::Jump, m.jump_time);
                }
            }
            if rearing {
                self.active = None;
                self.reared_until = now;
            }
        }
        // Held together: it hunkers for as long as they are held, and is named once.
        let hunker = spread < -m.full
            && (self.active.is_none() || matches!(self.active, Some((Trick::Hunker, _))));
        if hunker && self.hunkering {
            self.active = Some((Trick::Hunker, now + dt));
        } else if hunker {
            begin(self, Trick::Hunker, dt);
        }
        self.hunkering = hunker;

        // The plain walk, then the trick on top.
        let top = self.top_speed(t);
        let most = d.turn_accel.to_radians() * dt;
        self.turning += (turn_for(s.turn(), d) - self.turning).clamp(-most, most);
        let mut c = Command {
            velocity: Vec2::new(s.drive() * top, -s.crab() * d.crab_speed),
            yaw_rate: self.turning,
            ..Command::default()
        };
        self.perform(&mut c, t);
        (c, started)
    }

    /// The top speed in the gear it is in.
    fn top_speed(&self, t: &Tuning) -> f32 {
        t.drive.walk_speed + self.gear * (t.moves.gear_speed - t.drive.walk_speed)
    }

    /// Asks for a pounce the way `way` on the screen (x right, y up).
    pub fn pounce(&mut self, way: Vec2) {
        self.pounce = Some(on_ground(way).normalize_or_zero());
    }

    /// The command for this step from one hand, and the trick that started on it, if any. `yaw`
    /// is the hull's heading and `speed` its forward speed.
    pub fn answer(
        &mut self,
        hand: Hand,
        dt: f32,
        yaw: f32,
        speed: f32,
        t: &Tuning,
    ) -> (Command, Option<Trick>) {
        self.now += dt;
        let now = self.now;
        let (m, h) = (&t.moves, &t.hand);
        if self.active.is_some_and(|(_, end)| now >= end) {
            self.active = None;
        }
        let way = on_ground(hand.toward);
        let size = way.length();
        let running = self.active.map(|(trick, _)| trick);

        let begin = if hand.wind && running.is_none() {
            Some((Trick::Rear, f32::INFINITY))
        } else if !hand.wind && running == Some(Trick::Rear) {
            Some((Trick::Slam, m.slam_time))
        } else if self.pounce.is_some() && running != Some(Trick::Dash) {
            self.aim = self.pounce.unwrap_or_default();
            Some((Trick::Dash, m.dash_time))
        } else if running.is_none()
            && self.gear > 0.5
            && speed > t.drive.walk_speed
            && way.dot(Vec2::from_angle(yaw)) < -0.5
        {
            Some((Trick::Slide, m.slide_time))
        } else {
            None
        };
        self.pounce = None;
        if let Some((trick, length)) = begin {
            self.active = Some((trick, now + length));
            self.began = now;
        }

        self.gear = if size > m.full && self.active() != Some(Trick::Slide) {
            (self.gear + dt / m.gear_time).min(1.0)
        } else {
            (self.gear - dt * 3.0).max(0.0)
        };

        // The way it goes and faces: the hand's, or the pounce's while that lasts.
        let pouncing = self.active() == Some(Trick::Dash);
        let (way, top, side) = if pouncing {
            (self.aim, m.dash_speed, h.pounce_side)
        } else {
            (way, self.top_speed(t), t.drive.crab_speed)
        };
        let mut c = Command::default();
        let mut facing = 1.0;
        if way.length() > 0.01 {
            let off = wrap(way.y.atan2(way.x) - yaw);
            facing = off.cos().max(0.0);
            // Nearly there is there, and the hull then holds its heading.
            if off.abs() > 0.03 {
                let most = h.turn_rate.to_radians();
                c.yaw_rate = (off * h.turn_gain).clamp(-most, most);
            }
            // It sets off at once, whichever way it faces, but it is slower going sideways or
            // back than ahead.
            let ahead = if off.cos() > 0.0 {
                top
            } else {
                t.drive.walk_speed
            };
            let fastest = 1.0 / Vec2::new(off.cos() / ahead, off.sin() / side).length();
            c.velocity = Vec2::from_angle(off) * (fastest * way.length());
        }
        let (velocity, yaw_rate) = (c.velocity, c.yaw_rate);
        self.perform(&mut c, t);
        if pouncing {
            c.velocity = velocity;
            c.yaw_rate = yaw_rate;
            // The jet is on its back: it burns only as far as it faces the way it goes.
            c.thrust *= facing;
        }
        (c, begin.map(|(trick, _)| trick))
    }

    /// Lays the running trick over the plain walk `c`.
    fn perform(&self, c: &mut Command, t: &Tuning) {
        let m = &t.moves;
        let now = self.now;
        if let Some((trick, _)) = self.active {
            match trick {
                Trick::Dash => {
                    // A pounce: the legs throw the spider forward and a little up while the
                    // thruster burns, and it lands running.
                    c.velocity.x = m.dash_speed;
                    c.strength = m.boost;
                    c.push = m.dash_push;
                    if now - self.began <= m.jump_push {
                        c.leap = Some(m.dash_hop);
                    }
                    if now - self.began <= m.dash_burn {
                        c.thrust = m.dash_thrust;
                    }
                }
                Trick::Slide => {
                    c.velocity = Vec2::ZERO;
                    c.yaw_rate = 0.0;
                    c.rise = -m.slide_drop;
                    c.brace = true;
                    c.strength = m.boost;
                }
                Trick::Rear => {
                    c.tilt = m.rear_tilt.to_radians();
                    c.rise = m.rear_rise;
                    c.strength = m.boost;
                    c.velocity *= 0.3;
                    c.arms = Some(Arms::Raised);
                }
                Trick::Slam => {
                    c.tilt = -0.12;
                    c.rise = -0.1;
                    c.strength = m.boost;
                    c.velocity *= 0.3;
                    c.arms = Some(Arms::Strike);
                }
                Trick::Jump => {
                    c.strength = m.boost;
                    if now - self.began <= m.jump_push {
                        c.leap = Some(m.jump_speed);
                    } else {
                        c.rise = 0.2;
                    }
                }
                Trick::Hunker => {
                    c.rise = -m.hunker_drop;
                    c.strength = m.boost;
                    c.velocity *= 0.4;
                }
            }
        }
    }
}

/// The turn the sticks' difference `by` asks for (-1 to 1, right positive), radians a second
/// counter-clockwise.
fn turn_for(by: f32, d: &DriveTuning) -> f32 {
    let size = ((by.abs() - d.turn_dead) / (1.0 - d.turn_dead)).clamp(0.0, 1.0);
    -by.signum() * size.powf(d.turn_curve) * d.turn_rate.to_radians()
}

/// A way on the screen as a way over the ground, the camera looking along the course (+x).
fn on_ground(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
