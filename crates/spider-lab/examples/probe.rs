//! Runs the spider headless through a few scenes and prints how it holds up: the hull's height,
//! its worst tilt, how far it went and turned, how many feet were down, and its forward speed at
//! the end and averaged over the second half. For tuning `lab.json`
//! without a window: `cargo run -p spider-lab --example probe [assist]` (LAB_JSON names another
//! tuning file to try).

use glam::{Vec2, Vec3};
use spider_lab::lab::STEP;
use spider_lab::{Lab, Sticks, Tuning};

fn scene(name: &str, assist: f32, seconds: f32, sticks: impl Fn(f32) -> Sticks) {
    let tuning = match std::env::var("LAB_JSON") {
        Ok(path) => {
            Tuning::parse(&std::fs::read_to_string(path).expect("LAB_JSON reads")).expect("parses")
        }
        Err(_) => Tuning::embedded(),
    };
    let mut lab = Lab::bare(tuning);
    lab.controller.assist = assist;
    let start = lab.rig.hull_pose(&lab.world);
    let f0 = start.turn * Vec3::X;
    let yaw0 = f0.y.atan2(f0.x);
    let (mut lowest, mut highest, mut worst_tilt, mut feet_sum) =
        (f32::MAX, f32::MIN, 0.0f32, 0usize);
    let mut turned = 0.0f32;
    let mut late_speed = 0.0f32;
    let mut last_yaw = yaw0;
    let steps = (seconds / STEP) as usize;
    for k in 0..steps {
        lab.step(sticks(k as f32 * STEP));
        if k >= steps / 2 {
            late_speed += lab.forward_speed() / (steps - steps / 2) as f32;
        }
        let p = lab.rig.hull_pose(&lab.world);
        let up = p.turn * Vec3::Z;
        let tilt = up.z.clamp(-1.0, 1.0).acos().to_degrees();
        let height = p.at.z - lab.controller.ground();
        lowest = lowest.min(height);
        highest = highest.max(height);
        worst_tilt = worst_tilt.max(tilt);
        feet_sum += lab.controller.feet_down().iter().filter(|d| **d).count();
        let f = p.turn * Vec3::X;
        let yaw = f.y.atan2(f.x);
        turned += spider_lab::ik::wrap(yaw - last_yaw);
        last_yaw = yaw;
    }
    let end = lab.rig.hull_pose(&lab.world);
    let moved = end.at - start.at;
    println!(
        "{name:<22} assist {assist:.1}: height {lowest:.2}..{highest:.2}  tilt≤{worst_tilt:5.1}°  moved ({:6.2},{:6.2})  turned {:7.1}°  feet {:.1}  speed {:.2} (second half {late_speed:.2})",
        moved.x,
        moved.y,
        turned.to_degrees(),
        feet_sum as f32 / steps as f32,
        lab.forward_speed()
    );
}

fn main() {
    let assists: Vec<f32> = match std::env::args().nth(1) {
        Some(a) => vec![a.parse().expect("an assist level")],
        None => vec![0.6, 0.0],
    };
    let both = |y: f32| Sticks {
        left: Vec2::new(0.0, y),
        right: Vec2::new(0.0, y),
    };
    for &a in &assists {
        scene("stand", a, 4.0, |_| Sticks::default());
        scene("walk forward 0.8", a, 4.0, |_| both(0.8));
        scene("walk then stop", a, 4.0, |t| {
            both(if t < 2.0 { 0.8 } else { 0.0 })
        });
        scene("full forward 4s", a, 4.0, |_| both(1.0));
        scene("walk forward 0.5", a, 4.0, |_| both(0.5));
        scene("walk back 0.8", a, 4.0, |_| both(-0.8));
        scene("walk back", a, 3.0, |_| both(-1.0));
        scene("turn right", a, 3.0, |_| Sticks {
            left: Vec2::new(0.0, 1.0),
            right: Vec2::new(0.0, -1.0),
        });
        scene("crab left", a, 3.0, |_| Sticks {
            left: Vec2::new(-1.0, 0.0),
            right: Vec2::new(-1.0, 0.0),
        });
        scene("gear up 6s", a, 6.0, |_| both(1.0));
        let apart = |on: bool| Sticks {
            left: Vec2::new(if on { -1.0 } else { 0.0 }, 0.0),
            right: Vec2::new(if on { 1.0 } else { 0.0 }, 0.0),
        };
        scene("jump", a, 2.0, |t| apart((0.5..0.6).contains(&t)));
        scene("rear up", a, 2.5, |t| apart(t > 0.5));
        scene("rear then slam", a, 3.0, |t| {
            if t < 1.6 {
                apart(t > 0.5)
            } else {
                both(if t < 2.0 { 1.0 } else { 0.0 })
            }
        });
        scene("dash", a, 2.0, |t| {
            both(if (0.5..0.6).contains(&t) || (0.7..1.2).contains(&t) {
                1.0
            } else {
                0.0
            })
        });
        scene("spin", a, 2.0, |t| {
            let on = if (0.5..0.9).contains(&t) { 1.0 } else { 0.0 };
            Sticks {
                left: Vec2::new(0.0, on),
                right: Vec2::new(0.0, -on),
            }
        });
        scene("run then slide", a, 5.0, |t| {
            both(if t < 3.0 {
                1.0
            } else if t < 3.4 {
                -1.0
            } else {
                0.0
            })
        });
    }
}
