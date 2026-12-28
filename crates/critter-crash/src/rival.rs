//! The computer's critter in a brawl. It has the same two sticks as a player, pointing at the screen
//! (`Lab::read_by_screen`), and makes its moves with them: nothing it does is out of a player's
//! reach. Its plan is a player's too: get between the rival and the middle of the deck, and hit it
//! toward the nearest edge. Then it waits a moment, which is when to hit back.

use glam::Vec2;

use crate::moves::Sticks;
use crate::tuning::BrawlTuning;

/// What it knows, on the ground, metres.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub now: f32,
    pub at: Vec2,
    /// How far the deck reaches either way of its middle.
    pub half: Vec2,
    pub rival: Option<Vec2>,
    /// The rival is charging a shock wave.
    pub charging: bool,
}

#[derive(Clone, Debug)]
pub struct Rival {
    seed: u32,
    /// The gestures it is in the middle of, each until when, the next one last.
    doing: Vec<(Sticks, f32)>,
    /// It does not attack before then.
    rests: f32,
}

const fn both(x: f32, y: f32) -> Sticks {
    Sticks {
        left: Vec2::new(x, y),
        right: Vec2::new(x, y),
    }
}
const UP: Sticks = both(0.0, 1.0);
const LET_GO: Sticks = both(0.0, 0.0);
const TOGETHER: Sticks = Sticks {
    left: Vec2::X,
    right: Vec2::NEG_X,
};

/// Both sticks pointing at the way `way` over the ground.
fn toward(way: Vec2) -> Sticks {
    both(-way.y, way.x)
}

impl Rival {
    pub fn new(seed: u32) -> Rival {
        Rival {
            seed: seed.wrapping_mul(2_654_435_761).max(1),
            doing: Vec::new(),
            rests: 0.0,
        }
    }

    /// A number from 0 to 1, the same ones in the same order every time.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Sets about `gestures`, each so many seconds long.
    fn set_about(&mut self, now: f32, gestures: &[(Sticks, f32)]) {
        let mut until = now;
        self.doing = gestures
            .iter()
            .map(|&(s, long)| {
                until += long;
                (s, until)
            })
            .collect();
        self.doing.reverse();
    }

    /// Its sticks for this step.
    pub fn think(&mut self, s: &Sight, t: &BrawlTuning) -> Sticks {
        while self.doing.last().is_some_and(|(_, until)| s.now >= *until) {
            self.doing.pop();
        }
        if let Some((sticks, _)) = self.doing.last() {
            return *sticks;
        }
        // Too near the edge, nothing else matters.
        let room = s.half - s.at.abs();
        if room.min_element() < t.bot_edge {
            return toward(-s.at.normalize_or_zero());
        }
        let Some(rival) = s.rival else {
            return toward(-s.at * 0.2);
        };
        let to = rival - s.at;
        let far = to.length();
        // The rival's nearest edge, and the way there from it.
        let left = s.half - rival.abs();
        let out = if left.x < left.y {
            Vec2::new(rival.x.signum(), 0.0)
        } else {
            Vec2::new(0.0, rival.y.signum())
        };
        let behind = to.normalize_or_zero().dot(out);
        // A shock wave coming: out of its way.
        if s.charging && far < 6.0 && s.now < self.rests {
            return toward(-to.normalize_or_zero());
        }
        if s.now >= self.rests {
            let pick = self.chance();
            let ahead = s.at + to.normalize_or_zero() * (far + 3.0);
            let lands = (s.half - ahead.abs()).min_element() > 0.0;
            let attack: Option<&[(Sticks, f32)]> = if far < t.bot_near {
                Some(if pick < 0.65 {
                    &[(both(1.0, 0.0), 0.1), (LET_GO, 0.1)]
                } else if pick < 0.8 {
                    &[(TOGETHER, 0.12), (LET_GO, 0.1)]
                } else {
                    &[(TOGETHER, 0.6), (LET_GO, 0.1)]
                })
            } else if (3.5..7.5).contains(&far) && behind > 0.4 && lands && pick < 0.02 {
                Some(&[(UP, 0.08), (LET_GO, 0.08), (UP, 0.08), (LET_GO, 0.3)])
            } else {
                None
            };
            if let Some(gestures) = attack {
                self.set_about(s.now, gestures);
                let [least, most] = t.bot_rest;
                self.rests = s.now + least + (most - least) * self.chance();
                return LET_GO;
            }
        }
        // To the rival's inner side, and from there at it. Resting, it keeps its distance.
        let inner = rival - out * 2.4;
        let goal = if s.now < self.rests {
            rival - out * 4.5
        } else if behind > 0.3 || far > 7.0 {
            rival
        } else {
            inner
        };
        toward(((goal - s.at) / 1.5).clamp_length_max(0.95))
    }
}
