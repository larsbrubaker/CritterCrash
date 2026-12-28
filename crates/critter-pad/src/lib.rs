//! critter-pad: a phone as a two-stick controller for Critter Crash.
//!
//! **Over the home network (desktop).** [`PadServer::start`] serves the controller page over
//! plain HTTP on every interface; the player opens [`PadServer::url`] on a phone on the same
//! network (or scans [`PadServer::qr`]), and the page streams both sticks back over a WebSocket
//! at `/ws`. [`PadServer::state`] reads the latest, and [`PadServer::send`] tells every open
//! page that something happened in the game, for it to buzz and show. Dropping the server stops
//! it and all its threads. No async runtime: `std::net` plus synchronous `tungstenite` on
//! background threads.
//!
//! **Over the internet (the game in a browser).** A browser cannot run a server, so the Great
//! Friends Games site relays instead, through the engine's `gfg-pad`; `relay` is the game's end of
//! that conversation. The page is the same one either way (`web/public/pad/index.html`).
//!
//! - `message`: the stick message the page sends and the events the game sends back.
//! - `qr`: a QR code as modules, for the game to draw.
//! - `relay`: which phone in a room drives, and what its sticks are.
//! - `lan`, `server`: the desktop server. They need sockets and threads, so they are left out
//!   of a wasm build; everything above builds for both.

pub mod message;
mod qr;
pub mod relay;

#[cfg(not(target_arch = "wasm32"))]
mod lan;
#[cfg(not(target_arch = "wasm32"))]
mod server;

use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
pub use lan::{PadServer, PadState};
pub use qr::QrCode;
#[cfg(not(target_arch = "wasm32"))]
pub use server::PAGE;

/// How recently the phone must have sent for the pad to count as connected.
pub const CONNECTED_WITHIN: Duration = Duration::from_millis(500);
