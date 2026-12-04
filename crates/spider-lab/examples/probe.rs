//! Runs the spider headless through a few scenes and prints how it holds up: the hull's height,
//! its worst tilt, how far it went and turned, and how many feet were down. For tuning `lab.json`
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
    let mut lab = Lab::new(tuning);
    lab.controller.assist = assist;
    let start = lab.rig.hull_pose(&lab.world);
    let f0 = start.turn * Vec3::X;
    let yaw0 = f0.y.atan2(f0.x);
    let (mut lowest, mut highest, mut worst_tilt, mut feet_sum) =
        (f32::MAX, f32::MIN, 0.0f32, 0usize);
    let mut turned = 0.0f32;
    let mut last_yaw = yaw0;
    let steps = (seconds / STEP) as usize;
    for k in 0..steps {
        lab.step(sticks(k as f32 * STEP));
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
        "{name:<22} assist {assist:.1}: height {lowest:.2}..{highest:.2}  tilt≤{worst_tilt:5.1}°  moved ({:6.2},{:6.2})  turned {:7.1}°  feet {:.1}  speed {:.2}",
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
        scene("walk forward", a, 4.0, |_| both(1.0));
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
    }
}
