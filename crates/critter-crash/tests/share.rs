//! The feet's shares of what the spider needs add up to it, and keep to what a foot can do:
//! the ground only pushes up, a foot grips no harder than its load allows, and it carries no
//! more than its most.

use critter_crash::share::{share_out, Foot, Wrench};
use glam::Vec3;

/// Six feet in a ring of radius 1.5 m, 0.8 m under the centre of mass.
fn ring() -> Vec<Foot> {
    (0..6)
        .map(|k| {
            let a = (k as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
            Foot {
                at: Vec3::new(1.5 * a.cos(), 1.5 * a.sin(), -0.8),
                grip: 0.8,
                most: 2000.0,
            }
        })
        .collect()
}

fn sums(feet: &[Foot], forces: &[Vec3]) -> (Vec3, Vec3) {
    let force = forces.iter().copied().sum();
    let moment = feet.iter().zip(forces).map(|(f, p)| f.at.cross(*p)).sum();
    (force, moment)
}

#[test]
fn weight_alone_is_shared_evenly_and_straight_up() {
    let feet = ring();
    let wrench = Wrench {
        force: Vec3::Z * 750.0,
        moment: Vec3::ZERO,
    };
    let forces = share_out(&feet, &wrench);
    for f in &forces {
        assert!(
            (f.z - 125.0).abs() < 0.5,
            "each of six carries a sixth: {f}"
        );
        assert!(f.truncate().length() < 0.5, "and pushes straight up: {f}");
    }
}

#[test]
fn the_shares_add_up_to_the_force_and_the_turning_force() {
    let feet = ring();
    let wrench = Wrench {
        force: Vec3::new(200.0, -60.0, 750.0),
        moment: Vec3::new(40.0, -90.0, 120.0),
    };
    let forces = share_out(&feet, &wrench);
    let (force, moment) = sums(&feet, &forces);
    assert!((force - wrench.force).length() < 2.0, "force {force}");
    assert!((moment - wrench.moment).length() < 2.0, "moment {moment}");
}

#[test]
fn three_feet_of_a_tripod_carry_it_too() {
    let feet: Vec<Foot> = ring().into_iter().step_by(2).collect();
    let wrench = Wrench {
        force: Vec3::new(120.0, 0.0, 750.0),
        moment: Vec3::ZERO,
    };
    let forces = share_out(&feet, &wrench);
    let (force, moment) = sums(&feet, &forces);
    assert!((force - wrench.force).length() < 2.0, "force {force}");
    assert!(moment.length() < 2.0, "moment {moment}");
}

#[test]
fn no_foot_pulls_grips_past_its_load_or_carries_past_its_most() {
    let mut feet = ring();
    for f in &mut feet {
        f.most = 300.0;
        f.grip = 0.5;
    }
    // A hard shove sideways and a strong tipping force: more than the feet can give.
    let wrench = Wrench {
        force: Vec3::new(900.0, 400.0, 1500.0),
        moment: Vec3::new(900.0, -700.0, 0.0),
    };
    for f in share_out(&feet, &wrench) {
        assert!(f.z >= 0.0, "the ground only pushes up: {f}");
        assert!(f.z <= 300.0 + 1e-3, "no more than its most: {f}");
        assert!(
            f.truncate().length() <= 0.5 * f.z + 1e-3,
            "no more grip than its load allows: {f}"
        );
    }
}

#[test]
fn nothing_standing_gives_nothing() {
    let wrench = Wrench {
        force: Vec3::Z * 750.0,
        moment: Vec3::ZERO,
    };
    assert!(share_out(&[], &wrench).is_empty());
}

#[test]
fn feet_all_on_one_side_still_answer_with_what_they_can() {
    // Two feet ahead of the centre: they cannot hold it level, but they do push up.
    let feet: Vec<Foot> = ring().into_iter().filter(|f| f.at.x > 1.0).collect();
    assert_eq!(feet.len(), 2);
    let wrench = Wrench {
        force: Vec3::Z * 750.0,
        moment: Vec3::ZERO,
    };
    let forces = share_out(&feet, &wrench);
    assert!(forces.iter().all(|f| f.is_finite() && f.z >= 0.0));
    assert!(forces.iter().map(|f| f.z).sum::<f32>() > 0.0);
}

#[test]
fn the_feet_never_lift_more_than_was_asked() {
    let feet = ring();
    // Asked to turn hard and lift nothing, or little, the feet that push do not raise it.
    for up in [0.0, 100.0] {
        let wrench = Wrench {
            force: Vec3::new(0.0, 0.0, up),
            moment: Vec3::new(400.0, 300.0, 0.0),
        };
        let lift: f32 = share_out(&feet, &wrench).iter().map(|f| f.z).sum();
        assert!(lift <= up + 0.1, "{lift} for {up}");
    }
}
