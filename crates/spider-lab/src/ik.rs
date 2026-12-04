//! One leg's joints from where its foot should be, and back: the leg is a coxa that swings
//! sideways about the hull's up axis, then a femur and a tibia that swing up and down in the
//! coxa's plane (`LegShape`). Angles are each joint's own: 0 is the leg held straight out level,
//! the coxa's angle is counter-clockwise seen from above, and a femur or knee angle is positive
//! raising the outer end. The knee is always solved above the line from hip to foot (a
//! spider's high knee), so the tibia's angle against the femur is negative when bent.

use glam::{Quat, Vec3};

/// The joints of one leg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angles {
    pub coxa: f32,
    pub femur: f32,
    pub knee: f32,
}

/// One leg's fixed shape, in the hull's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegShape {
    /// Where the coxa joint sits on the hull.
    pub mount: Vec3,
    /// The direction the leg points at rest (coxa angle 0), radians counter-clockwise from +x.
    pub out: f32,
    pub coxa: f32,
    pub femur: f32,
    pub tibia: f32,
}

/// The rotation that tilts a link up by `a` radians about its leg's swing axis.
pub fn pitch(a: f32) -> Quat {
    Quat::from_axis_angle(-Vec3::Y, a)
}

impl LegShape {
    /// The rotation of each link (coxa, femur, tibia) in the hull's frame.
    pub fn link_turns(&self, a: Angles) -> [Quat; 3] {
        let coxa = Quat::from_rotation_z(self.out + a.coxa);
        let femur = coxa * pitch(a.femur);
        let tibia = femur * pitch(a.knee);
        [coxa, femur, tibia]
    }

    /// Where each link starts (coxa joint, femur joint, knee) and where the foot is, in the hull's
    /// frame.
    pub fn joints(&self, a: Angles) -> [Vec3; 4] {
        let [c, f, t] = self.link_turns(a);
        let hip = self.mount + c * Vec3::new(self.coxa, 0.0, 0.0);
        let knee = hip + f * Vec3::new(self.femur, 0.0, 0.0);
        let foot = knee + t * Vec3::new(self.tibia, 0.0, 0.0);
        [self.mount, hip, knee, foot]
    }

    /// The joint angles that put the foot at `foot` (the hull's frame), or as near as the leg
    /// reaches along the same line.
    pub fn solve(&self, foot: Vec3) -> Angles {
        let d = foot - self.mount;
        let coxa = wrap(d.y.atan2(d.x) - self.out);
        let h = (d.x * d.x + d.y * d.y).sqrt() - self.coxa;
        let z = d.z;
        let (f, t) = (self.femur, self.tibia);
        let reach = (h * h + z * z).sqrt();
        let shortest = (f - t).abs() + 1e-3;
        let longest = f + t - 1e-3;
        let r = reach.clamp(shortest, longest);
        let toward = z.atan2(h);
        let lift = ((f * f + r * r - t * t) / (2.0 * f * r))
            .clamp(-1.0, 1.0)
            .acos();
        let femur = toward + lift;
        // The foot as the leg reaches it (on the same line when out of reach).
        let (fh, fz) = (h * r / reach.max(1e-6), z * r / reach.max(1e-6));
        let (kh, kz) = (f * femur.cos(), f * femur.sin());
        let knee = wrap((fz - kz).atan2(fh - kh) - femur);
        Angles { coxa, femur, knee }
    }
}

/// An angle brought within -π..π.
pub fn wrap(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut a = a % tau;
    if a > std::f32::consts::PI {
        a -= tau;
    } else if a < -std::f32::consts::PI {
        a += tau;
    }
    a
}
