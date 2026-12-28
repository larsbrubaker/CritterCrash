//! One hand's steering (Docs/PROTO_PHYSICS.md, "Controls"): a drag anywhere on the screen, or
//! the tilt of the device, to the way the spider should go, with two moves.
//!
//! - **Drag** (`Fingers`): the spider goes the way the thumb went from where it came down. That
//!   place trails after a thumb that goes further than `reach`, so turning back is always one
//!   small movement and there is no edge to slip off.
//! - **Flick**, a thumb that leaves the screen moving fast: a pounce that way.
//! - **Hold still**, or put a second finger down: it winds up, and lets go with a slam.
//! - **Tilt** (`Level`): the same from the device's lean, measured from how it was held when tilt
//!   was chosen. A flick and a hold work anywhere on the screen.

use std::collections::VecDeque;

use glam::Vec2;

use crate::tuning::HandTuning;

/// How a touch screen steers. Two sticks first: tried on a phone against the other two, they felt
/// the best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Steering {
    /// Tank style, a stick under each thumb.
    #[default]
    Sticks,
    Thumb,
    Tilt,
}

impl Steering {
    pub fn name(self) -> &'static str {
        match self {
            Steering::Thumb => "THUMB",
            Steering::Tilt => "TILT",
            Steering::Sticks => "STICKS",
        }
    }

    /// The one the button turns to.
    pub fn next(self) -> Steering {
        match self {
            Steering::Thumb => Steering::Tilt,
            Steering::Tilt => Steering::Sticks,
            Steering::Sticks => Steering::Thumb,
        }
    }
}

/// What one hand asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// The way to go on the screen (x right, y up) and how hard, 0 to 1.
    pub toward: Vec2,
    /// Winding up, for as long as it is held.
    pub wind: bool,
}

/// `v` with its first `dead` taken off and `full` made 1.
fn push(v: Vec2, dead: f32, full: f32) -> Vec2 {
    let size = v.length();
    v.normalize_or_zero() * ((size - dead) / (full - dead)).clamp(0.0, 1.0)
}

/// The finger that steers.
#[derive(Clone, Debug)]
struct Drag {
    id: u64,
    /// The place its drag is measured from.
    from: Vec2,
    at: Vec2,
    came: f32,
    /// It has gone somewhere, so it is not a hold.
    moved: bool,
    held: bool,
    /// Where it has been in the last `flick_time`.
    trail: VecDeque<(f32, Vec2)>,
}

/// The fingers on the screen, fed once a frame.
#[derive(Clone, Debug, Default)]
pub struct Fingers {
    now: f32,
    drag: Option<Drag>,
    second: Option<u64>,
}

impl Fingers {
    /// Whether the finger `id` is one it is following.
    pub fn has(&self, id: u64) -> bool {
        self.second == Some(id) || self.drag.as_ref().is_some_and(|d| d.id == id)
    }

    /// Feeds the fingers that are down now (id and place, y up) after `dt` seconds. `reach` is
    /// how far a thumb goes for a full push. Gives what they ask for, and the way of a flick
    /// that has just ended.
    pub fn feed(
        &mut self,
        down: &[(u64, Vec2)],
        dt: f32,
        reach: f32,
        t: &HandTuning,
    ) -> (Hand, Option<Vec2>) {
        self.now += dt;
        let now = self.now;
        let mut flick = None;
        if self.second.is_some_and(|id| down.iter().all(|f| f.0 != id)) {
            self.second = None;
        }
        if let Some(d) = &mut self.drag {
            if let Some(&(_, at)) = down.iter().find(|f| f.0 == d.id) {
                d.at = at;
                let gone = at - d.from;
                d.moved |= gone.length() > t.still * reach;
                d.held |= !d.moved && now - d.came > t.hold_time;
                // The place it is measured from trails after it.
                d.from = at - gone.clamp_length_max(reach);
                d.trail.push_back((now, at));
                while d.trail.front().is_some_and(|p| now - p.0 > t.flick_time) {
                    d.trail.pop_front();
                }
            } else {
                // The trail's old end may be from before the finger rested, so only what is
                // recent counts.
                let recent = d.trail.iter().find(|p| now - p.0 <= t.flick_time + dt);
                let way = recent.map_or(Vec2::ZERO, |p| d.at - p.1);
                if !d.held && way.length() > t.flick_reach * reach {
                    flick = Some(way.normalize());
                }
                self.drag = None;
            }
        }
        for &(id, at) in down {
            let steering = self.drag.as_ref().map(|d| d.id);
            if steering == Some(id) || self.second == Some(id) {
                continue;
            }
            if steering.is_none() {
                self.drag = Some(Drag {
                    id,
                    from: at,
                    at,
                    came: now,
                    moved: false,
                    held: false,
                    trail: VecDeque::from([(now, at)]),
                });
            } else if self.second.is_none() {
                self.second = Some(id);
            }
        }
        let toward = self
            .drag
            .as_ref()
            .map_or(Vec2::ZERO, |d| push((d.at - d.from) / reach, t.dead, 1.0));
        let hand = Hand {
            toward,
            wind: self.second.is_some() || self.drag.as_ref().is_some_and(|d| d.held),
        };
        (hand, flick)
    }
}

/// The device's lean, measured from how it was held first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Level(Option<Vec2>);

impl Level {
    /// The way to go, from the lean in degrees (x toward the screen's right edge, y toward its
    /// bottom edge, as `agg_gui::tilt` gives it).
    pub fn toward(&mut self, lean: Vec2, t: &HandTuning) -> Vec2 {
        let level = *self.0.get_or_insert(lean);
        let v = lean - level;
        push(Vec2::new(v.x, -v.y), t.tilt_dead, t.tilt_full)
    }
}
