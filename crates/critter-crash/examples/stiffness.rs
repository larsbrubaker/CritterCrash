//! Measures how loose the spider is, as numbers, on a bare floor: how far a stepping boot is from
//! where the gait wants it (mean and worst), how far a standing boot slips, how much the hull
//! bobs, tilts and wobbles, how far the joints' ends come apart, and how far a shove to the hull
//! throws it and how long it takes to settle. Smaller is stiffer. For tuning `lab.json`:
//! `cargo run -p critter-crash --example stiffness` (LAB_JSON names another tuning file to try).

use box3d_rust::body::body_apply_linear_impulse_to_center;
use critter_crash::lab::STEP;
use critter_crash::rig::Pose;
use critter_crash::{b3, Lab, Sticks, Tuning};
use glam::{Vec2, Vec3};

/// The first second is the spider getting going, and is not counted.
const WARM_UP: f32 = 1.0;

fn tuning() -> Tuning {
    match std::env::var("LAB_JSON") {
        Ok(path) => {
            Tuning::parse(&std::fs::read_to_string(path).expect("LAB_JSON reads")).expect("parses")
        }
        Err(_) => Tuning::embedded(),
    }
}

fn tilt(lab: &Lab) -> f32 {
    let up = lab.me.rig.hull_pose(&lab.world).turn * Vec3::Z;
    up.z.clamp(-1.0, 1.0).acos().to_degrees()
}

/// The widest gap between the two ends of any leg joint, millimetres.
fn gap(lab: &Lab) -> f32 {
    let hull = lab.me.rig.hull_pose(&lab.world);
    let mut worst = 0.0f32;
    for leg in &lab.me.rig.legs {
        let links = leg.links.map(|b| Pose::of(&lab.world, b));
        let ends = [
            hull.apply(leg.shape.mount),
            links[0].apply(Vec3::X * leg.shape.coxa),
            links[1].apply(Vec3::X * leg.shape.femur),
        ];
        for (end, link) in ends.iter().zip(&links) {
            worst = worst.max((*end - link.at).length() * 1000.0);
        }
    }
    worst
}

fn scene(name: &str, seconds: f32, sticks: Sticks) {
    let mut lab = Lab::bare(tuning());
    let (mut air, mut air_worst, mut air_n) = (0.0f32, 0.0f32, 0u32);
    let (mut slip, mut slip_n) = (0.0f32, 0u32);
    let (mut z, mut zz, mut tilts, mut wobble, mut gaps, mut n) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0u32);
    let mut before: Option<[Vec3; 6]> = None;
    let mut last_tilt = tilt(&lab);
    for k in 0..(seconds / STEP) as usize {
        lab.step(sticks);
        let boots: [Vec3; 6] = std::array::from_fn(|i| lab.me.rig.boot(&lab.world, &lab.tuning, i));
        let now_tilt = tilt(&lab);
        if k as f32 * STEP > WARM_UP {
            for (i, boot) in boots.iter().enumerate() {
                if lab.me.controller.standing()[i] {
                    if let Some(was) = before {
                        slip += (*boot - was[i]).truncate().length() / STEP;
                        slip_n += 1;
                    }
                } else {
                    let off = (*boot - lab.me.controller.targets()[i]).length();
                    air += off;
                    air_worst = air_worst.max(off);
                    air_n += 1;
                }
            }
            let height = lab.me.rig.hull_pose(&lab.world).at.z - lab.me.controller.ground();
            z += height;
            zz += height * height;
            tilts = tilts.max(now_tilt);
            wobble += (now_tilt - last_tilt).abs() / STEP;
            gaps = gaps.max(gap(&lab));
            n += 1;
        }
        last_tilt = now_tilt;
        before = Some(boots);
    }
    let n = n.max(1) as f32;
    let mean = z / n;
    println!(
        "{name:<14} stepping boot off by {:4.0} mm (worst {:4.0})  standing boot slips {:4.2} m/s  hull bobs {:4.1} mm  tilts {tilts:4.1}°  wobbles {:5.1}°/s  joints open {gaps:4.1} mm  speed {:.2}",
        air / air_n.max(1) as f32 * 1000.0,
        air_worst * 1000.0,
        slip / slip_n.max(1) as f32,
        (zz / n - mean * mean).max(0.0).sqrt() * 1000.0,
        wobble / n,
        lab.forward_speed(),
    );
}

/// Shoves the standing spider's hull to a change of speed of `by` and watches it come back.
fn shove(name: &str, by: Vec3) {
    let mut lab = Lab::bare(tuning());
    for _ in 0..(1.0 / STEP) as usize {
        lab.step(Sticks::default());
    }
    let home = lab.me.rig.hull_pose(&lab.world).at;
    let push = by * lab.me.rig.mass;
    body_apply_linear_impulse_to_center(&mut lab.world, lab.me.rig.hull, b3::v(push), true);
    let (mut far, mut lean, mut settled) = (0.0f32, 0.0f32, 0.0f32);
    for k in 0..(3.0 / STEP) as usize {
        lab.step(Sticks::default());
        let off = (lab.me.rig.hull_pose(&lab.world).at - home).length();
        far = far.max(off);
        lean = lean.max(tilt(&lab));
        if off > 0.03 {
            settled = (k + 1) as f32 * STEP;
        }
    }
    println!(
        "{name:<14} moves {:4.0} mm  leans {lean:4.1}°  back within 30 mm after {settled:.2} s",
        far * 1000.0
    );
}

fn main() {
    let sticks = |l: f32, r: f32| Sticks {
        left: Vec2::new(0.0, l),
        right: Vec2::new(0.0, r),
    };
    scene("stand", 4.0, Sticks::default());
    scene("walk", 6.0, sticks(0.8, 0.8));
    scene("run", 8.0, sticks(1.0, 1.0));
    scene("back", 5.0, sticks(-0.8, -0.8));
    scene("turn", 5.0, sticks(0.8, -0.8));
    shove("shoved ahead", Vec3::X * 1.5);
    shove("shoved aside", Vec3::Y * 1.5);
    shove("shoved down", Vec3::Z * -1.5);
}
