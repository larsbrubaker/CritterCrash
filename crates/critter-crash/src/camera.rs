//! The camera (Docs/PROTO_PHYSICS.md, "Camera"): behind and above the spider, turning with it so
//! the spider always faces up the screen and the world turns around it; pulled back as it speeds
//! up and closed in as it slows, and looking a little the way it is going at speed.

use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::ik::wrap;
use crate::tuning::{BrawlTuning, CameraTuning};

#[derive(Clone, Copy, Debug)]
pub struct Follow {
    /// The way the camera looks across the ground, radians from +x.
    yaw: f32,
    distance: f32,
    /// How far ahead of the spider it looks, over the ground.
    ahead: Vec2,
    /// The place it looks at when several share the picture.
    middle: Option<Vec3>,
}

impl Follow {
    pub fn new(t: &CameraTuning, yaw: f32) -> Follow {
        Follow {
            yaw,
            distance: t.near,
            ahead: Vec2::ZERO,
            middle: None,
        }
    }

    /// Follows a spider facing `yaw` and moving over the ground at `velocity`, for `dt` seconds. It
    /// shows more of whatever is coming, whichever way that is.
    pub fn update(&mut self, t: &CameraTuning, dt: f32, yaw: f32, velocity: Vec2) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        self.yaw += wrap(yaw - self.yaw) * ease(t.turn_follow);
        let fast = (velocity / t.far_speed).clamp_length_max(1.0);
        let want = t.near + (t.far - t.near) * fast.length();
        self.distance += (want - self.distance) * ease(t.zoom_follow);
        self.ahead += (fast * t.look_ahead - self.ahead) * ease(t.zoom_follow);
    }

    /// Keeps `all` of them in one picture that does not turn, over `dt` seconds: up the screen is
    /// always the same way (+x).
    pub fn frame(&mut self, t: &BrawlTuning, dt: f32, all: &[Vec3]) {
        let ease = 1.0 - (-t.camera_follow * dt).exp();
        let (low, high) = all.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(low, high), at| (low.min(*at), high.max(*at)),
        );
        // One who has gone over the edge does not take the picture along.
        let want = ((low + high) / 2.0).truncate().extend(0.0);
        let middle = self.middle.get_or_insert(want);
        *middle += (want - *middle) * ease;
        self.yaw = 0.0;
        self.ahead = Vec2::ZERO;
        let size = (high - low).truncate();
        // Further back for the depth than for the width: the picture is wider than it is high.
        let wide = size.y.max(size.x * 1.7);
        let want = (t.camera_near + wide * t.camera_wide).min(t.camera_far);
        self.distance += (want - self.distance) * ease;
    }

    /// The camera for a picture `aspect` wide per unit high: in an upright one it stands further
    /// back, or the spider would fill it from side to side.
    pub fn camera(&self, t: &CameraTuning, subject: Vec3, aspect: f32) -> Camera {
        let distance = self.distance * Follow::upright(t, aspect);
        let wide = ((aspect - 1.0) / 0.6).clamp(0.0, 1.0);
        let forward = Vec2::from_angle(self.yaw);
        let target = self.middle.unwrap_or_else(|| {
            subject + (self.ahead + forward * (wide * t.wide_ahead)).extend(0.0)
        });
        let pitch = (t.pitch_degrees + (t.wide_pitch - t.pitch_degrees) * wide).to_radians();
        let back = forward * (-distance * pitch.cos());
        let eye = target + Vec3::new(back.x, back.y, distance * pitch.sin());
        Camera {
            eye,
            target,
            fov_y: t.fov_degrees.to_radians(),
            near: 0.3,
            far: 200.0,
        }
    }

    fn upright(t: &CameraTuning, aspect: f32) -> f32 {
        1.0 + (t.upright - 1.0) * ((1.0 - aspect) * 2.0).clamp(0.0, 1.0)
    }

    /// How far back it stands, for that picture.
    pub fn distance(&self, t: &CameraTuning, aspect: f32) -> f32 {
        self.distance * Follow::upright(t, aspect)
    }
}
