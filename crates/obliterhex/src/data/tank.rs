//! `assets/tank.json`: how the tank walks (its walker, gait and posture), its legs, and how it
//! is drawn (its models, hull, gun and the two leg segments, and the shadow under it).

use gfg_anim::legs::{GaitSpec, LegSpec, PostureSpec};
use gfg_drive::WalkerSpec;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;

use super::{not_negative, positive, Color};

/// The tank's body.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyDef {
    /// The body's centre above the ground standing, metres.
    pub height: f32,
}

/// How the body carries itself over its legs, as `gfg_anim::legs::PostureSpec`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostureDef {
    pub frequency: f32,
    pub damping: f32,
    pub bob: f32,
    pub shift: f32,
    pub pitch_per_accel: f32,
    pub roll_per_turn: f32,
    pub max_tilt: f32,
    pub breath: f32,
    pub breath_period: f32,
}

/// The gait, as `gfg_anim::legs::GaitSpec`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaitDef {
    pub step_time: f32,
    pub step_height: f32,
    pub trigger: f32,
    pub settle: f32,
    pub lead: f32,
    pub clearance: f32,
    pub min_step_time: f32,
}

/// One left leg; the right side mirrors it and steps with the other group.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegDef {
    /// Where it joins the body, from the body's centre, metres (x forward, y left, z up).
    pub hip: [f32; 3],
    /// Where its foot rests on the ground, from under the body's centre.
    pub rest: [f32; 2],
    pub upper: f32,
    pub lower: f32,
    /// 0 or 1: which tripod it steps with.
    pub group: usize,
}

/// A model placed rigidly in a frame (the body's, for the hull and the gun): turned (degrees
/// about x, y and z, in that order), scaled, then moved to `at`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPlace {
    /// The `.glb`, from the assets folder.
    pub mesh: String,
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: [f32; 3],
    pub scale: f32,
}

impl ModelPlace {
    /// From the model's frame to the frame it is placed in.
    pub fn local(&self) -> Mat4 {
        let [x, y, z] = self.turn.map(f32::to_radians);
        Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            Quat::from_euler(EulerRot::XYZ, x, y, z),
            Vec3::from(self.at),
        )
    }

    pub(crate) fn check(&self, what: &str) -> Result<(), String> {
        if !positive(self.scale) {
            return Err(format!("the {what}'s scale must be above 0"));
        }
        Ok(())
    }
}

/// A model that spans between two joints (a leg segment): the two points in the model that go
/// on the joints, and a direction in the model (`side`) kept toward the side the joint asks for
/// (the upper leg's armoured top up, the lower leg's blade bowed outward). It is scaled evenly
/// so its two points land on the joints.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanPlace {
    pub mesh: String,
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub side: [f32; 3],
}

impl SpanPlace {
    fn check(&self, what: &str) -> Result<(), String> {
        let along = Vec3::from(self.to) - Vec3::from(self.from);
        let side = Vec3::from(self.side);
        if along.length() < 1e-3 || side.cross(along).length() < 1e-3 * along.length() {
            return Err(format!(
                "the {what}'s from and to must be apart, and its side not along them"
            ));
        }
        Ok(())
    }

    /// From the model's frame to the world, so its two points land on `from` and `to` and its
    /// side turns as near `side` (a world direction) as it can.
    pub fn between(&self, from: Vec3, to: Vec3, side: Vec3) -> Mat4 {
        let (mf, mt) = (Vec3::from(self.from), Vec3::from(self.to));
        let model = frame(mt - mf, Vec3::from(self.side));
        let world = frame(to - from, side);
        let scale = (to - from).length() / (mt - mf).length();
        Mat4::from_translation(from)
            * Mat4::from_mat3(world * model.transpose())
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_translation(-mf)
    }
}

/// A right-handed frame whose x is along `along` and whose y is `side` made square to it.
fn frame(along: Vec3, side: Vec3) -> Mat3 {
    let x = along.normalize_or(Vec3::X);
    let mut y = side - x * side.dot(x);
    if y.length_squared() < 1e-8 {
        y = x.any_orthonormal_vector();
    }
    let y = y.normalize();
    Mat3::from_cols(x, y, x.cross(y))
}

/// How the tank is drawn: its models.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TankLook {
    /// On the body's centre.
    pub hull: ModelPlace,
    /// On its mount under the body's front, `at`; it turns about the mount to face its target.
    pub gun: ModelPlace,
    /// From hip to knee, and from knee to foot.
    pub upper: SpanPlace,
    pub lower: SpanPlace,
}

impl TankLook {
    fn check(&self) -> Result<(), String> {
        self.hull.check("hull")?;
        self.gun.check("gun")?;
        self.upper.check("upper leg")?;
        self.lower.check("lower leg")
    }

    /// Every model file it names.
    pub fn meshes(&self) -> [&str; 4] {
        [
            &self.hull.mesh,
            &self.gun.mesh,
            &self.upper.mesh,
            &self.lower.mesh,
        ]
    }
}

/// A dark patch on the ground under the body, so the tank stands on the ground rather than
/// floating over it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowDef {
    /// Across (forward, sideways), metres.
    pub size: [f32; 2],
    pub color: Color,
}

/// `assets/tank.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TankDef {
    pub walker: WalkerSpec,
    pub body: BodyDef,
    pub posture: PostureDef,
    pub gait: GaitDef,
    pub legs: Vec<LegDef>,
    pub shadow: ShadowDef,
    pub look: TankLook,
}

impl TankDef {
    /// The legs for the gait: each left leg and its mirror on the right, which steps with the
    /// other group, so the two tripods alternate.
    pub fn leg_specs(&self) -> Vec<LegSpec> {
        let mut out = Vec::new();
        for l in &self.legs {
            for (mirror, group) in [(1.0, l.group), (-1.0, 1 - l.group.min(1))] {
                out.push(LegSpec {
                    hip: Vec3::new(l.hip[0], l.hip[1] * mirror, l.hip[2] + self.body.height),
                    rest: Vec2::new(l.rest[0], l.rest[1] * mirror),
                    upper: l.upper,
                    lower: l.lower,
                    group,
                });
            }
        }
        out
    }

    /// The gait settings.
    pub fn gait_spec(&self) -> GaitSpec {
        let g = self.gait;
        GaitSpec {
            step_time: g.step_time,
            step_height: g.step_height,
            trigger: g.trigger,
            settle: g.settle,
            lead: g.lead,
            clearance: g.clearance,
            min_step_time: g.min_step_time,
        }
    }

    /// The posture settings.
    pub fn posture_spec(&self) -> PostureSpec {
        let p = self.posture;
        PostureSpec {
            frequency: p.frequency,
            damping: p.damping,
            bob: p.bob,
            shift: p.shift,
            pitch_per_accel: p.pitch_per_accel,
            roll_per_turn: p.roll_per_turn,
            max_tilt: p.max_tilt,
            breath: p.breath,
            breath_period: p.breath_period,
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        self.walker.check()?;
        let b = self.body;
        if !positive(b.height) {
            return Err("the body's height must be above 0".into());
        }
        let p = self.posture;
        if !(positive(p.frequency) && positive(p.damping)) {
            return Err("the posture's frequency and damping must be above 0".into());
        }
        if !(not_negative(p.max_tilt) && p.max_tilt < 1.2) {
            return Err("the posture's most tilt must be from 0 up to 1.2 radians".into());
        }
        if [
            p.bob,
            p.shift,
            p.pitch_per_accel,
            p.roll_per_turn,
            p.breath,
            p.breath_period,
        ]
        .iter()
        .any(|v| !not_negative(*v))
        {
            return Err(
                "the posture's bob, shift, pitch, roll and breath settings must not be below 0"
                    .into(),
            );
        }
        let g = self.gait;
        if !(positive(g.step_time)
            && not_negative(g.step_height)
            && positive(g.trigger)
            && positive(g.settle)
            && not_negative(g.lead)
            && not_negative(g.clearance)
            && positive(g.min_step_time)
            && g.min_step_time <= g.step_time)
        {
            return Err("the gait's step time, trigger, settle and quickest step must be above 0 (the quickest step no longer than the step time), and its step height, lead and clearance not below 0".into());
        }
        if self.legs.is_empty() {
            return Err("the tank needs legs".into());
        }
        for (i, l) in self.legs.iter().enumerate() {
            if l.group > 1 {
                return Err(format!(
                    "leg {i}: its group must be 0 or 1 (one of the two tripods)"
                ));
            }
            if !(positive(l.upper) && positive(l.lower)) {
                return Err(format!(
                    "leg {i}: its upper and lower lengths must be above 0"
                ));
            }
            let hip = Vec3::new(l.hip[0], l.hip[1], l.hip[2] + b.height);
            let rest = Vec3::new(l.rest[0], l.rest[1], 0.0);
            if (rest - hip).length() >= l.upper + l.lower {
                return Err(format!("leg {i}: its rest point is out of its reach"));
            }
        }
        self.look.check()
    }
}
