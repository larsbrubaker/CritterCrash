//! A round in the yard: so many seconds to wreck all you can. Everything that comes apart is worth
//! points, and more while a chain lasts: each thing that counts keeps the chain going for a moment
//! longer, and the more of them there are the more times over the next is worth. So one tower onto
//! one pile of crates beats the same crates walked through one at a time.
//!
//! The clock starts with the first push and runs with the world, so a slowed moment costs nothing.

use glam::Vec3;

use crate::tuning::RoundTuning;

/// Points as they were won, for the screen to show where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gain {
    pub at: Vec3,
    pub points: u32,
    /// How long ago, seconds.
    pub age: f32,
}

/// How long a gain is shown, seconds, and how soon after one another small ones are shown as one.
pub const SHOWN: f32 = 1.0;
const TOGETHER: f32 = 0.15;
const MOST_SHOWN: usize = 8;

#[derive(Clone, Debug)]
pub struct Round {
    pub left: f32,
    pub score: u32,
    /// What has counted in the chain that is running, and how much longer it lasts, seconds.
    pub chain: u32,
    pub chain_left: f32,
    pub longest: u32,
    pub gains: Vec<Gain>,
}

impl Round {
    pub fn new(t: &RoundTuning) -> Round {
        Round {
            left: t.seconds,
            score: 0,
            chain: 0,
            chain_left: 0.0,
            longest: 0,
            gains: Vec::new(),
        }
    }

    pub fn over(&self) -> bool {
        self.left <= 0.0
    }

    /// How many times over the next thing counts.
    pub fn times(&self, t: &RoundTuning) -> u32 {
        (1 + self.chain / t.chain_step.max(1)).min(t.most)
    }

    /// How many of the medals the score has won, 0 to 3.
    pub fn medal(&self, t: &RoundTuning) -> usize {
        t.medals.iter().filter(|m| self.score >= **m).count()
    }

    /// Something worth `points` happened at `at`. Nothing counts once the time is up.
    pub fn count(&mut self, points: u32, at: Vec3, t: &RoundTuning) {
        if self.over() {
            return;
        }
        let points = points * self.times(t);
        self.score += points;
        self.chain += 1;
        self.chain_left = t.chain_time;
        self.longest = self.longest.max(self.chain);
        match self.gains.last_mut() {
            Some(g) if g.age < TOGETHER => g.points += points,
            _ => {
                if self.gains.len() >= MOST_SHOWN {
                    self.gains.remove(0);
                }
                self.gains.push(Gain {
                    at,
                    points,
                    age: 0.0,
                });
            }
        }
    }

    /// Runs it on by `dt` seconds, its clock too if `running`; true at the moment the time is up.
    pub fn step(&mut self, dt: f32, running: bool) -> bool {
        for g in &mut self.gains {
            g.age += dt;
        }
        self.gains.retain(|g| g.age < SHOWN);
        self.chain_left -= dt;
        if self.chain_left <= 0.0 {
            self.chain = 0;
        }
        if !running || self.over() {
            return false;
        }
        self.left -= dt;
        self.over()
    }
}
