//! Drives the spider through the course with a simple hand on the sticks (forward, steering
//! back to the centre line, a dash at whatever stops it, a jump off the ledge) and prints how it goes every two seconds:
//! where the hull is, the checkpoint, what was smashed and popped, the falls, and the time at
//! the goal. For checking that every part of the course can be passed:
//! `cargo run -p critter-crash --example course [stick] [seconds] [checkpoint to start from] [hand]`
//! With `hand` it drives as one thumb does: it points along the course, and flicks (a pounce) off
//! the ledge and at whatever stops it. (LAB_JSON names another tuning file to try).

use critter_crash::lab::STEP;
use critter_crash::steer::Hand;
use critter_crash::{Lab, Sticks, Tuning};
use glam::{Vec2, Vec3};

/// Steps between printed lines.
const EVERY: usize = 30;

fn main() {
    let mut args = std::env::args().skip(1);
    let push: f32 = args
        .next()
        .map_or(0.8, |a| a.parse().expect("a stick value"));
    let seconds: f32 = args.next().map_or(90.0, |a| a.parse().expect("seconds"));
    let from: usize = args.next().map_or(0, |a| a.parse().expect("a checkpoint"));
    let one_hand = args.next().is_some_and(|a| a == "hand");
    let mut lab = Lab::new(match std::env::var("LAB_JSON") {
        Ok(p) => {
            Tuning::parse(&std::fs::read_to_string(p).expect("LAB_JSON reads")).expect("parses")
        }
        Err(_) => Tuning::embedded(),
    });
    lab.start_at(from);
    let mut jump_until = 0.0f32;
    // Stuck against something: back off, then dash at it (two quick pushes forward).
    let (mut mark, mut mark_x, mut ram_from) = (0.0f32, 0.0f32, f32::NEG_INFINITY);
    for k in 0..(seconds / STEP) as usize {
        let t = k as f32 * STEP;
        let p = lab.me.rig.hull_pose(&lab.world);
        let f = p.turn * Vec3::X;
        let yaw = f.y.atan2(f.x);
        let steer = (0.25 * p.at.y + 1.2 * yaw).clamp(-0.5, 0.5);
        let mut sticks = Sticks {
            left: Vec2::new(0.0, (push + steer).clamp(-1.0, 1.0)),
            right: Vec2::new(0.0, (push - steer).clamp(-1.0, 1.0)),
        };
        // Off the ledge: a quick pull apart is the jump.
        if p.at.x > 69.6 && p.at.x < 71.0 && p.at.z > 1.6 && jump_until < t - 1.0 {
            jump_until = t + 0.1;
        }
        if t < jump_until {
            sticks.left.x = -1.0;
            sticks.right.x = 1.0;
        }
        if t - mark > 2.0 {
            if p.at.x - mark_x < 0.3 && t - ram_from > 4.0 {
                ram_from = t;
            }
            (mark, mark_x) = (t, p.at.x);
        }
        let ram = t - ram_from;
        if ram < 2.2 {
            let y = if ram < 1.2 {
                -0.8
            } else if ram < 1.35 || (1.5..1.6).contains(&ram) {
                0.0
            } else {
                1.0
            };
            sticks = Sticks {
                left: Vec2::new(0.0, y),
                right: Vec2::new(0.0, y),
            };
        }
        if one_hand {
            if jump_until == t + 0.1 || ram_from == t {
                lab.me.moves.pounce(Vec2::Y);
            }
            lab.step(Hand {
                toward: Vec2::new((0.3 * p.at.y).clamp(-0.6, 0.6), push).clamp_length_max(1.0),
                wind: false,
            });
        } else {
            lab.step(sticks);
        }
        if k % EVERY == 0 || lab.run.finished.is_some() {
            println!(
                "{t:5.1}s  at ({:6.2},{:6.2},{:5.2})  yaw {:6.1}°  checkpoint {}  smashed {}  popped {}  falls {}",
                p.at.x,
                p.at.y,
                p.at.z,
                yaw.to_degrees(),
                lab.run.checkpoint,
                lab.run.smashed,
                lab.run.popped,
                lab.run.falls
            );
        }
        if let Some(time) = lab.run.finished {
            println!("goal in {time:.1}s");
            return;
        }
    }
    println!("no goal in {seconds}s");
}
