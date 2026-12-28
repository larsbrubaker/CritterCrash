//! critter-crash: the physics prototype (Docs/PROTO_PHYSICS.md). A six-legged spider stands on
//! servo-driven legs in a Box3D world, steered tank style with two sticks, in a yard of
//! things to knock down or along a short course of things to smash, cross and jump. Its desktop
//! window is `critter-crash-native`; its page in a browser is `critter-crash-web` (`/lab/` on the site).
//! A prototype: what proves itself here moves into the shared engine in general terms.
//!
//! - `tuning`: every number, read from `lab.json`.
//! - `b3`: the one place it meets Box3D (glam to Box3D, body builders, the ground probe).
//! - `ik`: a leg's joints from where its foot should be, and back.
//! - `rig`: the spider's bodies and servo joints in the world.
//! - `controller`: what makes the rig walk: the gait, and the legs' joints pushing the ground.
//! - `share`: the push each standing foot makes, from what the whole spider needs.
//! - `moves`: two sticks to a command for the legs, and the tricks read from them.
//! - `steer`: one thumb, or the tilt of the device, to the way to go.
//! - `room`: the course: islands, things to break, a bridge, rollers, a seesaw, the goal.
//! - `yard`: an open yard of things to knock down; `bolts`: what comes apart, and how.
//! - `fight`: the leg spin, the shock wave, grab and throw; `grip`: what is in hand; `combo`: moves in
//!   a row.
//! - `round`: so many seconds in the yard to wreck all you can, for points.
//! - `brawl`: several critters on a deck with no rail, knocking one another off; `rival`: the one the
//!   computer plays.
//! - `seats`: who has which critter.
//! - `effects`: dust, shards and sparks, for the eye.
//! - `camera`: the camera that turns with the spider and pulls back with speed.
//! - `critter`: one critter, and what it is in the middle of.
//! - `lab`: the whole of it, run in fixed steps, and the run from the start to the goal.
//! - `look`: the frame's scene, in the cel style; `spider`: the spider in it, and its face.
//! - `view`: the window's widget: the scene, the player's hands (thumbs, a phone, keys);
//!   `hud`: what is drawn over the scene.

pub mod b3;
pub mod bolts;
pub mod brawl;
pub mod camera;
pub mod combo;
pub mod controller;
pub mod critter;
pub mod effects;
pub mod fight;
pub mod grip;
pub mod hud;
pub mod ik;
pub mod lab;
pub mod look;
pub mod moves;
pub mod rig;
pub mod rival;
pub mod room;
pub mod round;
pub mod seats;
pub mod share;
pub mod spider;
pub mod steer;
pub mod tuning;
pub mod view;
pub mod yard;

pub use lab::{Lab, Place};
pub use moves::Sticks;
pub use tuning::Tuning;
