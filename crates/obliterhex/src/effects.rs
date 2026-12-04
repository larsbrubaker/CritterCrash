//! The fight's effects: what the fight's events leave on screen for a moment. A kill throws out
//! a burst of glowing shards that arc, fall and fade; a foe that is hit flashes; the gun's muzzle
//! flashes as it fires; and the gun remembers where it last aimed. Presentation only: moved on by
//! the frame's time, never read by the simulation, so `f32` and the platform's own sines are fine
//! here.

use std::collections::BTreeMap;

use gfg_combat::Event;
use glam::{Vec2, Vec3};

use crate::data::BurstLook;

/// Seconds a hit foe flashes, and a muzzle flash lasts.
const FLASH: f32 = 0.09;
const MUZZLE: f32 = 0.06;
/// How hard shards fall, metres a second squared.
const GRAVITY: f32 = 18.0;

/// One glowing shard of a burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shard {
    pub at: Vec3,
    pub velocity: Vec3,
    /// Seconds since it was thrown.
    pub age: f32,
    /// How it turns as it flies, radians a second about z.
    pub spin: f32,
}

/// The effects on screen (see the module header).
#[derive(Clone, Debug, Default)]
pub struct Effects {
    pub shards: Vec<Shard>,
    /// Seconds of flash left on each foe that was hit, by its id.
    pub flashes: BTreeMap<u64, f32>,
    /// Seconds of muzzle flash left.
    pub muzzle: f32,
    /// Where the gun last aimed, in the world (east, north).
    pub aim: Option<Vec2>,
    /// Seconds since the game began, for turning and bobbing what is drawn.
    pub time: f32,
}

impl Effects {
    /// Moves on by `dt` seconds, adding what this frame's `events` leave.
    pub fn update(&mut self, dt: f32, events: &[Event], burst: &BurstLook) {
        self.time += dt;
        self.muzzle = (self.muzzle - dt).max(0.0);
        self.flashes.retain(|_, left| {
            *left -= dt;
            *left > 0.0
        });
        for s in &mut self.shards {
            s.age += dt;
            s.velocity.z -= GRAVITY * dt;
            s.at += s.velocity * dt;
            if s.at.z < 0.05 {
                s.at.z = 0.05;
                s.velocity *= 0.4;
                s.velocity.z = s.velocity.z.abs() * 0.3;
            }
        }
        self.shards.retain(|s| s.age < burst.life);
        for e in events {
            match *e {
                Event::Fired { .. } => self.muzzle = MUZZLE,
                Event::Hit { foe, .. } => {
                    self.flashes.insert(foe, FLASH);
                }
                Event::Killed { foe, at, .. } => self.burst(foe, at, burst),
                _ => {}
            }
        }
    }

    /// A burst of shards thrown out from a kill at `at`, each in its own direction (from the
    /// foe's id, so two kills never throw the same pattern).
    fn burst(&mut self, foe: u64, at: [f64; 2], look: &BurstLook) {
        let n = look.pieces.max(1);
        let twist = (foe % 97) as f32 * 0.37;
        for i in 0..n {
            let a = twist + i as f32 / n as f32 * std::f32::consts::TAU;
            let up = 0.6 + 0.5 * ((i * 7 + foe as u32 % 5) % 5) as f32 / 4.0;
            let speed = look.speed * (0.6 + 0.4 * ((i * 3) % 4) as f32 / 3.0);
            self.shards.push(Shard {
                at: Vec3::new(at[0] as f32, at[1] as f32, 0.4),
                velocity: Vec3::new(a.cos() * speed, a.sin() * speed, up * look.speed),
                age: 0.0,
                spin: 8.0 + i as f32,
            });
        }
    }
}
