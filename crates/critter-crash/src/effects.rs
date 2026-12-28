//! The frame's passing effects, drawn in the scene: dust where a boot lands, shards and a
//! burst where something breaks, sparks where a roller pops, a ring across the ground where the
//! spider slams down, confetti at the goal. Each is a handful of `Particle`s that fly, fall and
//! shrink away; `Effects::update` moves them on and `Effects::draw` adds them to the scene.
//! They are for the eye only: nothing in the physics reads them.

use gfg_scene::{srgb, Instance, Shape};
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// A pale ball that swells, then shrinks.
    Puff,
    /// A tumbling box under gravity.
    Shard,
    /// A glowing ball that flies out and shrinks.
    Spark,
    /// A white ball that is there for a blink, where something is hit hard.
    Flash,
    /// A gold nut tumbling away from where it was knocked out.
    Nut,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    look: Look,
    at: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    color: u32,
    spin: f32,
}

/// Every effect alive now.
#[derive(Clone, Debug, Default)]
pub struct Effects {
    particles: Vec<Particle>,
    seed: u32,
}

/// The most particles kept: the oldest go first.
const MOST: usize = 500;

impl Effects {
    /// A number in 0..1, different each call.
    fn roll(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// A direction on the ground, and one over the upper half of a ball.
    fn around(&mut self) -> Vec3 {
        let a = self.roll() * std::f32::consts::TAU;
        Vec3::new(a.cos(), a.sin(), 0.0)
    }

    fn outward(&mut self) -> Vec3 {
        let flat = self.around();
        let up = self.roll();
        (flat * (1.0 - up * up).sqrt() + Vec3::Z * up).normalize()
    }

    fn add(&mut self, p: Particle) {
        if self.particles.len() >= MOST {
            self.particles.remove(0);
        }
        self.particles.push(p);
    }

    /// Dust where a boot comes down, more for a harder landing (`weight` 0 to 1).
    pub fn step(&mut self, at: Vec3, weight: f32) {
        let count = 2 + (weight * 4.0) as usize;
        for _ in 0..count {
            let out = self.around();
            let speed = 0.5 + self.roll() * (0.8 + weight);
            let size = 0.16 + self.roll() * 0.14 + weight * 0.12;
            let p = Particle {
                look: Look::Puff,
                at: at + out * 0.1,
                velocity: out * speed + Vec3::Z * (0.3 + self.roll() * 0.4),
                age: 0.0,
                life: 0.35 + self.roll() * 0.25,
                size,
                color: 0xfffaf0,
                spin: 0.0,
            };
            self.add(p);
        }
    }

    /// Shards of `color` and a puff where something breaks.
    pub fn smash(&mut self, at: Vec3, color: u32) {
        for _ in 0..10 {
            let out = self.outward();
            let speed = 3.0 + self.roll() * 6.0;
            let size = 0.12 + self.roll() * 0.24;
            let spin = (self.roll() - 0.5) * 20.0;
            let p = Particle {
                look: Look::Shard,
                at,
                velocity: out * speed + Vec3::Z * 2.0,
                age: 0.0,
                life: 0.7 + self.roll() * 0.5,
                size,
                color,
                spin,
            };
            self.add(p);
        }
        self.step(at, 1.0);
    }

    /// A flash where something is hit, `strength` 0 to 1.
    pub fn flash(&mut self, at: Vec3, strength: f32) {
        self.add(Particle {
            look: Look::Flash,
            at,
            velocity: Vec3::ZERO,
            age: 0.0,
            life: 0.12,
            size: 1.0 + 1.6 * strength,
            color: 0xffffff,
            spin: 0.0,
        });
    }

    /// A bolt knocked out: a gold nut flying `out`, and sparks.
    pub fn bolt(&mut self, at: Vec3, out: Vec3, size: f32, color: u32) {
        let spin = 14.0 + self.roll() * 10.0;
        let p = Particle {
            look: Look::Nut,
            at,
            velocity: out * 5.0 + Vec3::Z * 7.0,
            age: 0.0,
            life: 1.1,
            size,
            color,
            spin,
        };
        self.add(p);
        self.burst(at, color, 12, 5.0);
    }

    /// Shards over the whole of a piece `size` that breaks.
    pub fn shatter(&mut self, at: Vec3, size: Vec3, color: u32) {
        for _ in 0..((size.x * size.y * size.z).cbrt() * 2.0).clamp(1.0, 4.0) as usize {
            let spread = Vec3::new(self.roll(), self.roll(), self.roll()) - 0.5;
            self.smash(at + spread * size.min_element(), color);
        }
    }

    /// Sparks of `color` flying from a point: a roller popping, or the goal reached.
    pub fn burst(&mut self, at: Vec3, color: u32, count: usize, speed: f32) {
        for _ in 0..count {
            let out = self.outward();
            let fast = speed * (0.5 + self.roll());
            let size = 0.14 + self.roll() * 0.2;
            let p = Particle {
                look: Look::Spark,
                at,
                velocity: out * fast,
                age: 0.0,
                life: 0.4 + self.roll() * 0.5,
                size,
                color,
                spin: 0.0,
            };
            self.add(p);
        }
    }

    /// A ring of dust racing out across the ground from a slam or a hard landing.
    pub fn ring(&mut self, at: Vec3, strength: f32) {
        let count = 22;
        for k in 0..count {
            let a = k as f32 / count as f32 * std::f32::consts::TAU;
            let out = Vec3::new(a.cos(), a.sin(), 0.0);
            let p = Particle {
                look: Look::Puff,
                at: at + out * 0.6 + Vec3::Z * 0.1,
                velocity: out * (3.0 + 5.0 * strength) + Vec3::Z * 0.4,
                age: 0.0,
                life: 0.4 + 0.2 * strength,
                size: 0.3 + 0.25 * strength,
                color: 0xfffaf0,
                spin: 0.0,
            };
            self.add(p);
        }
    }

    /// A wave of glowing balls of `color` racing out over the ground as far as `reach`.
    pub fn wave(&mut self, at: Vec3, reach: f32, color: u32) {
        let count = 28;
        for k in 0..count {
            let a = k as f32 / count as f32 * std::f32::consts::TAU;
            let out = Vec3::new(a.cos(), a.sin(), 0.0);
            self.add(Particle {
                look: Look::Spark,
                at: at + out * 0.8 + Vec3::Z * 0.2,
                // A spark slows as it goes: about a third of its speed is how far it comes.
                velocity: out * (reach * 3.6) + Vec3::Z * 1.2,
                age: 0.0,
                life: 0.5,
                size: 0.55,
                color,
                spin: 0.0,
            });
        }
    }

    /// Moves every particle on by `dt` seconds and drops the spent ones.
    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.age += dt;
            p.at += p.velocity * dt;
            match p.look {
                Look::Flash => {}
                Look::Puff => p.velocity *= (-4.0 * dt).exp(),
                Look::Shard | Look::Nut => p.velocity.z -= 14.0 * dt,
                Look::Spark => {
                    p.velocity *= (-2.5 * dt).exp();
                    p.velocity.z -= 5.0 * dt;
                }
            }
        }
        self.particles.retain(|p| p.age < p.life);
    }

    /// Adds every particle to the scene's instances.
    pub fn draw(&self, out: &mut Vec<Instance>) {
        for p in &self.particles {
            let t = (p.age / p.life).clamp(0.0, 1.0);
            let (shape, scale, glow) = match p.look {
                // Swells quickly, then shrinks away.
                Look::Puff => (Shape::Sphere, (t * 6.0).min(1.0) * (1.0 - t * t), 0.6),
                Look::Flash => (Shape::Sphere, 1.0 - t * t, 1.0),
                Look::Shard => (Shape::Box, 1.0 - t * t, 0.0),
                Look::Spark => (Shape::Sphere, 1.0 - t, 1.0),
                Look::Nut => (Shape::HexPrism, 1.0 - t.powi(4), 0.35),
            };
            let size = p.size * scale;
            if size <= 0.005 {
                continue;
            }
            let turn = Quat::from_axis_angle(Vec3::new(0.6, 0.3, 0.74).normalize(), p.spin * p.age);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, p.at);
            let mut instance = Instance::new(shape, model, srgb(p.color)).glowing(glow);
            if !matches!(p.look, Look::Shard | Look::Nut) {
                instance = instance.without_outline();
            }
            out.push(instance);
        }
    }
}
