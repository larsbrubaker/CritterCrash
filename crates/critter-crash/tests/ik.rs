//! A leg's joints solved for a foot put the foot there, with the knee above the line from hip
//! to foot, and a foot out of reach is reached toward along the same line.

use critter_crash::ik::{Angles, LegShape};
use glam::Vec3;

fn leg(out_deg: f32) -> LegShape {
    let out = out_deg.to_radians();
    LegShape {
        mount: Vec3::new(out.cos(), out.sin(), 0.0) * 0.8,
        out,
        coxa: 0.2,
        femur: 0.8,
        tibia: 1.0,
    }
}

#[test]
fn a_solved_leg_puts_its_foot_where_asked() {
    for out in [30.0, 90.0, 150.0, -30.0, -90.0, -150.0] {
        let l = leg(out);
        let rest = l.mount + Vec3::new(out.to_radians().cos(), out.to_radians().sin(), 0.0) * 1.1;
        for (dx, dy, z) in [
            (0.0, 0.0, -0.7),
            (0.3, -0.2, -0.6),
            (-0.2, 0.3, -0.3),
            (0.1, 0.1, 0.1),
        ] {
            let want = rest + Vec3::new(dx, dy, z);
            let a = l.solve(want);
            let [_, hip, knee, foot] = l.joints(a);
            assert!(
                (foot - want).length() < 1e-4,
                "leg {out}: {foot} for {want}"
            );
            let mid = (hip + foot) * 0.5;
            assert!(
                knee.z > mid.z,
                "the knee is above the line from hip to foot"
            );
            assert!(a.knee < 0.0, "a bent knee folds down: {a:?}");
        }
    }
}

#[test]
fn straight_out_level_is_all_zero_and_out_of_reach_is_reached_toward() {
    let l = leg(0.0);
    let [_, _, _, foot] = l.joints(Angles {
        coxa: 0.0,
        femur: 0.0,
        knee: 0.0,
    });
    assert!((foot - Vec3::new(0.8 + 0.2 + 0.8 + 1.0, 0.0, 0.0)).length() < 1e-5);
    let far = Vec3::new(9.0, 0.0, -1.0);
    let [_, hip, _, foot] = l.joints(l.solve(far));
    let along = (far - hip).normalize().dot((foot - hip).normalize());
    assert!(along > 0.9999, "it reaches along the line: {along}");
    assert!(((foot - hip).length() - 1.8).abs() < 1e-2);
}
