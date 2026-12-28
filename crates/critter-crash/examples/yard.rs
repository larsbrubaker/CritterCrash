//! Drives the spider round the yard with a simple hand on the sticks (turn to the next thing, run
//! at it, dash through it) and prints each thing that comes down, then what a frame costs. For
//! checking that the spider itself can bring everything down:
//! `cargo run --release -p critter-crash --example yard [seconds]`

use std::time::Instant;

use critter_crash::ik::wrap;
use critter_crash::lab::STEP;
use critter_crash::{Lab, Place, Sticks, Tuning};
use glam::{Vec2, Vec3};

fn main() {
    let seconds: f32 = std::env::args()
        .nth(1)
        .map_or(60.0, |a| a.parse().expect("seconds"));
    let mut lab = Lab::at(Tuning::embedded(), Place::Yard);
    let (mut target, mut since) = (0usize, 0.0f32);
    let (mut said, mut slowest, mut spent) = (String::new(), 0.0f32, 0.0f32);
    let mut slowest_at = 0.0f32;
    let steps = (seconds / STEP) as usize;
    for k in 0..steps {
        let t = k as f32 * STEP;
        let hull = lab.me.rig.hull_pose(&lab.world);
        // The nearest bolt still in, else the nearest part still standing about.
        let thing = &lab.room.things.all[target];
        let near = |a: &Vec3, b: &Vec3| a.distance(hull.at).total_cmp(&b.distance(hull.at));
        let bolt = thing.bolts.iter().filter(|b| !b.popped);
        let aim = bolt
            .map(|b| thing.bolt_pose(&lab.world, b).0)
            .min_by(near)
            .or_else(|| {
                let left = thing.parts.iter().filter(|p| !p.gone && p.moving);
                left.map(|p| p.home()).min_by(near)
            });
        let Some(aim) = aim.filter(|_| t - since < 14.0) else {
            println!(
                "{t:5.1}s left {:9} bolts {:2} smashed {:3} down {} falls {}",
                thing.name, lab.run.bolts, lab.run.smashed, lab.run.downed, lab.run.falls
            );
            target = (target + 1) % lab.room.things.all.len();
            since = t;
            continue;
        };
        let to = (aim - hull.at).truncate();
        let off = wrap(to.y.atan2(to.x) - lab.heading());
        let turn = (-1.6 * off).clamp(-1.0, 1.0);
        let push = if off.abs() < 0.5 { 0.9 } else { 0.1 };
        // Close and pointed at it: two quick pushes, the dash.
        let beat = (t - since) % 1.6;
        let dash = to.length() < 3.5 && off.abs() < 0.3 && (0.1..0.2).contains(&beat);
        let y = |side: f32| (push + side * turn).clamp(-1.0, 1.0);
        let sticks = if dash {
            Sticks::default()
        } else {
            Sticks {
                left: Vec2::new(0.0, y(1.0)),
                right: Vec2::new(0.0, y(-1.0)),
            }
        };
        let start = Instant::now();
        lab.step(sticks);
        let took = start.elapsed().as_secs_f32() * 1000.0;
        spent += took;
        if took > slowest {
            slowest = took;
            slowest_at = t;
        }
        if let Some((notice, ago)) = lab.notice() {
            if ago < STEP * 1.5 && notice != said {
                println!("{t:5.1}s {notice}  spider at {:.1}", hull.at);
                said = notice.to_string();
            }
        }
    }
    println!(
        "{seconds}s: {:?}\nscore {} and longest chain {}\na step: {:.2} ms on average, {slowest:.2} at worst (at {slowest_at:.1}s)",
        lab.run,
        lab.round.as_ref().map_or(0, |r| r.score),
        lab.round.as_ref().map_or(0, |r| r.longest),
        spent / steps as f32
    );
}
