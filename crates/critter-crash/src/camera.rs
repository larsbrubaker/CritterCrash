//! The camera (Docs/PROTO_PHYSICS.md, "Camera"): behind and above the spider, turning with it so
//! the spider always faces up the screen and the world turns around it; pulled back as it speeds
//! up and closed in as it slows, and looking a little ahead of it at speed.

use gfg_scene::Camera;
use glam::{Vec2, Vec3};

use crate::ik::wrap;
use crate::tuning::CameraTuning;

#[derive(Clone, Copy, Debug)]
pub struct Follow {
    /// The way the camera looks across the ground, radians from +x.
    yaw: f32,
    distance: f32,
    ahead: f32,
}

impl Follow {
    pub fn new(t: &CameraTuning, yaw: f32) -> Follow {
        Follow {
            yaw,
            distance: t.near,
            ahead: 0.0,
        }
    }

    /// Follows a spider facing `yaw` and moving forward at `speed`, over `dt` seconds.
    pub fn update(&mut self, t: &CameraTuning, dt: f32, yaw: f32, speed: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        self.yaw += wrap(yaw - self.yaw) * ease(t.turn_follow);
        let fast = (speed.max(0.0) / t.far_speed).clamp(0.0, 1.0);
        let want = t.near + (t.far - t.near) * fast;
        self.distance += (want - self.distance) * ease(t.zoom_follow);
        self.ahead += (fast * t.look_ahead - self.ahead) * ease(t.zoom_follow);
    }

    /// The camera for a picture `aspect` wide per unit high: in an upright one it stands further
    /// back, or the spider would fill it from side to side.
    pub fn camera(&self, t: &CameraTuning, subject: Vec3, aspect: f32) -> Camera {
        let distance = self.distance * Follow::upright(t, aspect);
        let wide = ((aspect - 1.0) / 0.6).clamp(0.0, 1.0);
        let forward = Vec2::from_angle(self.yaw);
        let target = subject + (forward * (self.ahead + wide * t.wide_ahead)).extend(0.0);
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
