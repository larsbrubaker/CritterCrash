//! Sharing out what the spider needs among the feet that stand (`controller`, step 3). Given
//! the force and turning force wanted on the whole spider about its centre of mass (`Wrench`)
//! and where each standing foot touches (`Foot`, from that centre), `share_out` answers the
//! force the ground should give each foot: together they add up to the wrench as nearly as
//! the feet allow, each as small as it can be.
//!
//! The feet's limits: the ground only pushes up (a foot asked to pull is left out and the rest
//! are shared again), a foot grips sideways with no more than `grip` times its load, and it
//! carries no more than `most`. Together they never lift more than was asked. With too few feet, or all on one side, the wrench is met as
//! nearly as it can be: the sums are solved least-squares with a little slack.

use glam::Vec3;

/// A force and a turning force about the centre of mass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wrench {
    pub force: Vec3,
    pub moment: Vec3,
}

/// A standing foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    /// Where it touches, from the centre of mass.
    pub at: Vec3,
    /// The most sideways force it holds, as a share of its load.
    pub grip: f32,
    /// The most load it carries, newtons.
    pub most: f32,
}

/// Slack on the six sums, so too few feet still give an answer.
const SLACK: f64 = 1e-3;

/// Solves the 6×6 `a x = b` by elimination with pivoting; a column with no pivot gives 0.
fn solve6(mut a: [[f64; 6]; 6], mut b: [f64; 6]) -> [f64; 6] {
    for col in 0..6 {
        let pivot = (col..6)
            .max_by(|&p, &q| a[p][col].abs().total_cmp(&a[q][col].abs()))
            .unwrap_or(col);
        if a[pivot][col].abs() < 1e-12 {
            continue;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let (lead, lead_b) = (a[col], b[col]);
        for (row, (line, rhs)) in a.iter_mut().zip(b.iter_mut()).enumerate() {
            let k = line[col] / lead[col];
            if row == col || k == 0.0 {
                continue;
            }
            for (cell, above) in line.iter_mut().zip(&lead).skip(col) {
                *cell -= k * above;
            }
            *rhs -= k * lead_b;
        }
    }
    std::array::from_fn(|i| {
        if a[i][i].abs() >= 1e-12 {
            b[i] / a[i][i]
        } else {
            0.0
        }
    })
}

/// The least forces at `at` (each from the centre) that sum to the wrench.
fn least(at: &[Vec3], wrench: &Wrench) -> Vec<Vec3> {
    // Each foot's force f adds [f; at × f] to the sums: the columns of A are [I; skew(at)].
    // The least forces are Aᵀ (A Aᵀ + slack)⁻¹ w.
    let mut aat = [[0.0f64; 6]; 6];
    let rows = |p: Vec3| -> [[f64; 3]; 6] {
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, -z, y],
            [z, 0.0, -x],
            [-y, x, 0.0],
        ]
    };
    for p in at {
        let r = rows(*p);
        for (line, ri) in aat.iter_mut().zip(&r) {
            for (cell, rj) in line.iter_mut().zip(&r) {
                *cell += ri[0] * rj[0] + ri[1] * rj[1] + ri[2] * rj[2];
            }
        }
    }
    for (i, row) in aat.iter_mut().enumerate() {
        row[i] += SLACK * at.len().max(1) as f64;
    }
    let w = [
        wrench.force.x as f64,
        wrench.force.y as f64,
        wrench.force.z as f64,
        wrench.moment.x as f64,
        wrench.moment.y as f64,
        wrench.moment.z as f64,
    ];
    let y = solve6(aat, w);
    at.iter()
        .map(|p| {
            let r = rows(*p);
            let f: [f64; 3] = std::array::from_fn(|c| (0..6).map(|i| r[i][c] * y[i]).sum());
            Vec3::new(f[0] as f32, f[1] as f32, f[2] as f32)
        })
        .collect()
}

/// The ground's force on each foot, in the feet's order (see the module header).
pub fn share_out(feet: &[Foot], wrench: &Wrench) -> Vec<Vec3> {
    let mut out = vec![Vec3::ZERO; feet.len()];
    let mut active: Vec<usize> = (0..feet.len()).collect();
    // A foot asked to pull is dropped and the rest shared again, a few times at most.
    for _ in 0..3 {
        if active.is_empty() {
            break;
        }
        let at: Vec<Vec3> = active.iter().map(|&i| feet[i].at).collect();
        let forces = least(&at, wrench);
        let pulling: Vec<usize> = active
            .iter()
            .zip(&forces)
            .filter(|(_, f)| f.z < 0.0)
            .map(|(&i, _)| i)
            .collect();
        for (&i, f) in active.iter().zip(&forces) {
            out[i] = *f;
        }
        if pulling.is_empty() {
            break;
        }
        for i in &pulling {
            out[*i] = Vec3::ZERO;
        }
        active.retain(|i| !pulling.contains(i));
    }
    // The feet that would pull were left out, so the rest may lift more than was asked, to turn the
    // spider: they are eased off to what was asked, or a spider on its way up would be pushed
    // higher for as long as a foot could reach the ground.
    let lift: f32 = out.iter().map(|f| f.z.max(0.0)).sum();
    let ease = (wrench.force.z.max(0.0) / lift.max(1e-6)).min(1.0);
    for (f, foot) in out.iter_mut().zip(feet) {
        *f *= ease;
        f.z = f.z.clamp(0.0, foot.most);
        let side = f.truncate().clamp_length_max(foot.grip * f.z);
        *f = side.extend(f.z);
    }
    out
}
