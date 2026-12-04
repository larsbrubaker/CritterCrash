//! obliterhex: the game. Milestone M0, the walking tank: a proxy hexapod stands on its base, and
//! the player walks it with a floating touch stick, WASD or the arrows, or a gamepad, on an
//! endless ground, seen from above with north always up (Docs/PLAN.md).
//!
//! The shells (obliterhex-web, obliterhex-native) make a `Game` from the content and read its
//! models (`Visuals::new`), share the game, build the app around both (`build_app`) and call
//! `advance` once a frame before the frame is painted.
//!
//! - `data`: the content (`assets/tank.json`, `view.json`, `fight.json` and the models they
//!   name), read and checked.
//! - `game`: `Game`, the walker and the fight at fixed ticks and their presentation (legs,
//!   posture, the gun's aim, camera).
//! - `effects`: what the fight's events leave on screen for a moment (bursts, flashes).
//! - `look`: the scene a frame shows, and the models handed to the renderer.
//! - `hud`: the 2D layer over the scene: hull, hold, salvage banked, the way home.
//! - `view`: `GameView`, the widget: painting, keys and mouse, and the frame's touches and pad.

pub mod data;
pub mod effects;
pub mod game;
pub mod hud;
pub mod look;
pub mod view;

use std::cell::RefCell;
use std::rc::Rc;

pub use data::Content;
pub use game::{FrameInput, Game};
pub use view::Visuals;

/// The game, shared between the shell (which advances it) and the view (which draws it and takes
/// its keys).
pub type SharedGame = Rc<RefCell<Game>>;

/// The game shared.
pub fn share(game: Game) -> SharedGame {
    Rc::new(RefCell::new(game))
}

/// The app: the game's view filling the window, with the keyboard's focus.
pub fn build_app(game: SharedGame, visuals: Visuals) -> agg_gui::App {
    let mut app = agg_gui::App::new(Box::new(view::GameView::new(game, visuals)));
    app.focus_first();
    app
}

/// Moves the game on by a frame that took `elapsed` seconds, with this frame's touches and pad.
pub fn advance(game: &SharedGame, elapsed: f64) {
    let input = view::frame_input();
    game.borrow_mut().advance(elapsed, &input);
}
