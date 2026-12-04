//! spider-lab: the physics prototype (Docs/PROTO_PHYSICS.md). A six-legged spider stands on
//! servo-driven legs in a Box3D world of objects, steered tank style with two sticks, seen by a
//! camera that turns with it. Throwaway by design: it lives only on the branch
//! `proto/physics-spider`, in this one crate (and its window, `spider-lab-native`).
//!
//! - `tuning`: every number, read from `lab.json`.
//! - `b3`: the one place it meets Box3D (glam to Box3D, body builders, the ground probe).
//! - `ik`: a leg's joints from where its foot should be, and back.
//! - `rig`: the spider's bodies and servo joints in the world.
//! - `controller`: what makes the rig walk: the gait, the leg servos and the balance assist.
//! - `moves`: two sticks to a command for the legs, and the tricks read from them.
//! - `room`: the test room.
//! - `camera`: the camera that turns with the spider and pulls back with speed.
//! - `lab`: the whole of it, run in fixed steps.
//! - `look`: the frame's scene, in the cel style.
//! - `view`: the window's widget: the scene, the HUD and the desktop keys.

pub mod b3;
pub mod camera;
pub mod controller;
pub mod ik;
pub mod lab;
pub mod look;
pub mod moves;
pub mod rig;
pub mod room;
pub mod tuning;
pub mod view;

pub use lab::Lab;
pub use moves::Sticks;
pub use tuning::Tuning;
