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
//! | Spin | one snapped forward and the other back |

use glam::{Vec2, Vec3};

use crate::controller::Command;
use crate::tuning::Tuning;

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
    Spin,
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
            Trick::Spin => "SPIN",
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
    turn_right: Edge,
    turn_left: Edge,
    apart: Edge,
    /// When both last snapped forward (for the dash's double tap).
    last_forward_snap: Option<f32>,
    /// When the sticks went apart, while they stay apart.
    apart_since: Option<f32>,
    /// The trick running and when it ends; a spin's direction.
    active: Option<(Trick, f32)>,
    spin_sign: f32,
    /// When rearing last ended (a slam may follow within a window).
    reared_until: f32,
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
        let right = self.turn_right.snap(s.left.y.min(-s.right.y), now, t);
        let left = self.turn_left.snap((-s.left.y).min(s.right.y), now, t);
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
        } else if right || left {
            self.spin_sign = if right { -1.0 } else { 1.0 };
            begin(self, Trick::Spin, m.spin_time);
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
        if spread < -m.full && self.active.is_none() {
            begin(self, Trick::Hunker, dt);
        }

        // The plain walk, then the trick on top.
        let top = d.walk_speed + self.gear * (m.gear_speed - d.walk_speed);
        let mut c = Command {
            velocity: Vec2::new(s.drive() * top, -s.crab() * d.crab_speed),
            yaw_rate: -s.turn() * d.turn_rate.to_radians(),
            ..Command::default()
        };
        if let Some((trick, _)) = self.active {
            let first = started == Some(trick);
            match trick {
                Trick::Dash => {
                    c.velocity.x = m.dash_speed;
                    c.strength = m.boost;
                }
                Trick::Slide => {
                    c.velocity = Vec2::ZERO;
                    c.yaw_rate = 0.0;
                    c.rise = -m.slide_drop;
                    c.grip = 0.15;
                }
                Trick::Rear => {
                    c.tilt = m.rear_tilt.to_radians();
                    c.rise = m.rear_rise;
                    c.strength = m.boost;
                    c.velocity *= 0.3;
                }
                Trick::Slam => {
                    c.tilt = -0.15;
                    c.rise = -0.15;
                    c.strength = m.boost;
                    if first {
                        c.kick = Some(Vec3::new(0.0, 0.0, -m.slam_speed));
                    }
                }
                Trick::Jump => {
                    c.rise = 0.4;
                    c.strength = m.boost;
                    if first {
                        c.kick = Some(Vec3::new(0.0, 0.0, m.jump_speed));
                    }
                }
                Trick::Hunker => {
                    c.rise = -m.hunker_drop;
                    c.strength = m.boost;
                    c.velocity *= 0.4;
                }
                Trick::Spin => {
                    c.yaw_rate = self.spin_sign * m.spin_rate.to_radians();
                    c.velocity = Vec2::ZERO;
                    c.strength = m.boost;
                }
            }
        }
        (c, started)
    }
}
