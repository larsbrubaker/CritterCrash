//! Two sticks to what the legs should do (Docs/PROTO_PHYSICS.md, "Controls"). Each stick is one
//! side's legs, tank style: their sum walks, their difference turns, both to one side crabs, and
//! pulling them apart or together poses the body. Tricks are read from how the sticks move, like
//! a fighting game's motion inputs: a *snap* is a signal going from rest (under `flick`) to
//! full (over `full`) within `window` seconds.
//!
//! | Trick | Sticks |
//! |---|---|
//! | Gear up | both held fully the same way, whichever: speed builds to `gear_speed` |
//! | Dash | both snapped forward twice within two windows |
//! | Slide | from speed, both snapped back |
//! | Rear up | held apart longer than a window |
//! | Slam | snapped forward while rearing (or just after) |
//! | Jump | snapped apart and let go within a window |
//! | Leg spin | both flicked to one side and let go |
//! | Launch | flicked together and let go |
//! | Hunker, then shock wave | held together, which charges it, then let go |
//! | Grab | both flicked back and let go (`Moves::flicked`, for `fight` to act on) |
//! | Throw | both flicked forward and let go, while holding something |
//!
//! A *flick* is a snap that is let go within another window. An attack is always one, or a charge
//! let go: what is held is only ever a way to move, so wanting to go somewhere is never taken for
//! an attack.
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
    /// The way both go together, 1 at the most: forward, left.
    pub fn way(&self) -> Vec2 {
        Vec2::new(self.drive(), -self.crab()).clamp_length_max(1.0)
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
    Launch,
    Shock,
    Grab,
    Throw,
}

impl Trick {
    pub fn name(self) -> &'static str {
        match self {
            Trick::Dash => "DASH",
            Trick::Slide => "SLIDE STOP",
            Trick::Rear => "REAR UP",
            Trick::Slam => "SLAM",
            Trick::Jump => "JUMP",
            Trick::Hunker => "CHARGE",
            Trick::Spin => "LEG SPIN",
            Trick::Launch => "LAUNCH",
            Trick::Shock => "SHOCK WAVE",
            Trick::Grab => "GRAB",
            Trick::Throw => "THROW",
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

/// A signal's way to a flick: a snap to full that is let go again as quickly.
#[derive(Clone, Copy, Debug, Default)]
struct Flick {
    rested_at: f32,
    full_at: Option<f32>,
}

impl Flick {
    /// Feeds the signal's size now; true the moment a flick of it is let go.
    fn read(&mut self, value: f32, now: f32, t: &Tuning) -> bool {
        let m = &t.moves;
        if value < m.flick {
            self.rested_at = now;
            return self.full_at.take().is_some_and(|at| now - at <= m.window);
        }
        if value > m.full && self.full_at.is_none() && now - self.rested_at <= m.window {
            self.full_at = Some(now);
        }
        false
    }
}

/// A flick of both sticks that is `fight`'s to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flicked {
    Forward,
    Back,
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
    /// Flicks to the left, to the right, forward and back.
    flicks: [Flick; 4],
    flicked: Option<Flicked>,
    /// Which way the leg spin goes round: 1 counter-clockwise, or -1.
    round: f32,
    /// A leg spin asked for while another was on: which way, and when.
    next_spin: Option<(f32, f32)>,
    /// When the charge began, and the charge that was let go, 0 to 1.
    charging: Option<f32>,
    power: f32,
    /// The charge went off by itself (`go_off`): the sticks must be let go before the next.
    spent: bool,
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

    /// A flick that was let go on the last step.
    pub fn flicked(&self) -> Option<Flicked> {
        self.flicked
    }

    /// Which way the leg spin goes round: 1 counter-clockwise, or -1.
    pub fn round(&self) -> f32 {
        self.round
    }

    /// How far the shock wave is charged now, 0 to 1, while it is charging.
    pub fn charge(&self, t: &Tuning) -> Option<f32> {
        let since = self.charging?;
        Some(((self.now - since) / t.moves.charge_time).clamp(0.0, 1.0))
    }

    /// The charge of the shock wave that was let go last, 0 to 1.
    pub fn power(&self) -> f32 {
        self.power
    }

    /// Lets go whatever charge there is, the sticks still held together: true if there was one.
    pub fn go_off(&mut self, t: &Tuning) -> bool {
        let Some(power) = self.charge(t) else {
            return false;
        };
        self.power = power;
        self.charging = None;
        self.spent = true;
        self.start(Trick::Shock, t.moves.shock_time);
        true
    }

    /// Begins a trick from outside, `length` seconds long.
    pub fn start(&mut self, trick: Trick, length: f32) {
        self.active = Some((trick, self.now + length));
        self.began = self.now;
    }

    /// Whether another trick may cut in on the one running: a jump or a dash once it has pushed off,
    /// so moves run into each other.
    fn free(&self, t: &Tuning) -> bool {
        match self.active {
            None | Some((Trick::Grab | Trick::Throw | Trick::Launch | Trick::Shock, _)) => true,
            Some((Trick::Jump | Trick::Dash | Trick::Slide, _)) => {
                self.now - self.began > t.moves.jump_push
            }
            _ => false,
        }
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

        // Gear up while both are held fully the same way, whichever way that is.
        let both_full = s.way().length() > m.full;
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
                let jumping = matches!(self.active, Some((Trick::Jump, _)));
                if now - at <= m.window && self.free(t) && !jumping {
                    begin(self, Trick::Jump, m.jump_time);
                }
            }
            if rearing {
                self.active = None;
                self.reared_until = now;
            }
        }
        // Flicked and let go: a leg spin to that side, or something for `fight`.
        let (l, r) = (s.left, s.right);
        let asked = [
            (-l.x).min(-r.x),
            l.x.min(r.x),
            l.y.min(r.y),
            (-l.y).min(-r.y),
        ];
        let mut let_go = [false; 4];
        for (k, value) in asked.into_iter().enumerate() {
            let_go[k] = self.flicks[k].read(value, now, t);
        }
        self.flicked = match let_go {
            [_, _, true, _] => Some(Flicked::Forward),
            [_, _, _, true] => Some(Flicked::Back),
            _ => None,
        };
        if let_go[0] || let_go[1] {
            self.next_spin = Some((if let_go[0] { 1.0 } else { -1.0 }, now));
        }
        if let Some((round, asked_at)) = self.next_spin {
            if now - asked_at > m.window {
                self.next_spin = None;
            } else if self.free(t) {
                self.next_spin = None;
                self.round = round;
                begin(self, Trick::Spin, m.spin_time);
            }
        }

        // Held together: it hunkers and charges for as long as they are held, and is named once.
        let together = spread < -m.full;
        self.spent &= together;
        let hunker = together
            && !self.spent
            && (self.free(t) || matches!(self.active, Some((Trick::Hunker, _))));
        if hunker && self.hunkering {
            self.active = Some((Trick::Hunker, now + dt));
        } else if hunker {
            begin(self, Trick::Hunker, dt);
            self.charging = Some(now);
        } else if let Some(power) = self.charge(t) {
            self.charging = None;
            if power * m.charge_time >= m.charge_least {
                self.power = power;
                begin(self, Trick::Shock, m.shock_time);
            } else {
                begin(self, Trick::Launch, m.shock_time);
            }
        }
        self.hunkering = hunker;

        // The plain walk, then the trick on top.
        let top = self.top_speed(t);
        let most = d.turn_accel.to_radians() * dt;
        self.turning += (turn_for(s.turn(), d) - self.turning).clamp(-most, most);
        let mut c = Command {
            velocity: s.way() * top,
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
        let (way, ahead, side) = if pouncing {
            (self.aim, m.dash_speed, h.pounce_side)
        } else {
            let top = self.top_speed(t);
            (way, top, top)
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
            // It sets off at once, whichever way it faces, and walks as fast that way; only a
            // pounce is slower to the side.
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
                Trick::Spin => {
                    // A hop, then all legs off the ground and the front two held out long.
                    // `fight` turns it.
                    c.strength = m.boost;
                    if now - self.began <= m.spin_push {
                        c.leap = Some(m.spin_hop);
                    } else if now - self.began <= m.spin_legs {
                        c.tuck = m.spin_tuck;
                        c.arms = Some(Arms::Swing);
                    }
                }
                Trick::Shock | Trick::Launch => {
                    c.strength = m.boost;
                    if now - self.began <= m.spin_push {
                        c.leap = Some(m.shock_hop);
                    }
                }
                Trick::Throw => {
                    c.strength = m.boost;
                    c.tilt = -0.15;
                }
                Trick::Grab => c.velocity *= 0.5,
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
