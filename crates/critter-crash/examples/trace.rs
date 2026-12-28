//! Prints the spider's state ten times a second while both sticks are held at a value, for
//! tuning the walk: `cargo run -p critter-crash --example trace [stick] [seconds]`
//! (LAB_JSON names another tuning file to try). Each line: the
//! time, the forward speed, the hull's height, its pitch and roll in degrees, the forward and upward force asked of the feet and
//! what they gave, then per leg `S`
//! standing (carrying weight), `d` down but not carrying, `^` in the air.

use critter_crash::lab::STEP;
use critter_crash::{Lab, Sticks, Tuning};
use glam::{Vec2, Vec3};

fn main() {
    let mut args = std::env::args().skip(1);
    let stick: f32 = args
        .next()
        .map_or(0.8, |a| a.parse().expect("a stick value"));
    let seconds: f32 = args.next().map_or(3.0, |a| a.parse().expect("seconds"));
    let tuning = match std::env::var("LAB_JSON") {
        Ok(path) => {
            Tuning::parse(&std::fs::read_to_string(path).expect("LAB_JSON reads")).expect("parses")
        }
        Err(_) => Tuning::embedded(),
    };
    // FROM names a checkpoint: the trace then runs on the course from there, not the bare floor.
    let mut lab = match std::env::var("FROM") {
        Ok(from) => {
            let mut lab = Lab::new(tuning);
            lab.start_at(from.parse().expect("FROM is a checkpoint's number"));
            lab
        }
        Err(_) => Lab::bare(tuning),
    };
    let sticks = Sticks {
        left: Vec2::new(0.0, stick),
        right: Vec2::new(0.0, stick),
    };
    for k in 0..(seconds / STEP) as usize {
        lab.step(sticks);
        if k % 6 != 0 {
            continue;
        }
        let p = lab.me.rig.hull_pose(&lab.world);
        let up = p.turn * Vec3::Z;
        let fwd = p.turn * Vec3::X;
        let left = p.turn * Vec3::Y;
        let legs: String = (0..6)
            .map(|i| {
                if lab.me.controller.standing()[i] {
                    'S'
                } else if lab.me.controller.feet_down()[i] {
                    'd'
                } else {
                    '^'
                }
            })
            .collect();
        let (asked, given) = lab.me.controller.forces();
        let fwd_force = format!(
            "ask {:5.0}/{:4.0} got {:5.0}/{:4.0}",
            asked.dot(fwd),
            asked.z,
            given.dot(fwd),
            given.z
        );
        let loads: Vec<String> = lab
            .me
            .controller
            .loads()
            .iter()
            .map(|l| format!("{l:4.0}"))
            .collect();
        println!(
            "{:5.2}s  v {:5.2}  h {:4.2}  pitch {:5.1}  roll {:5.1}  {legs}  {fwd_force}  {}",
            k as f32 * STEP,
            lab.forward_speed(),
            p.at.z - lab.me.controller.ground(),
            fwd.z.asin().to_degrees(),
            left.z.asin().to_degrees(),
            loads.join(" "),
        );
        let _ = up;
    }
}
