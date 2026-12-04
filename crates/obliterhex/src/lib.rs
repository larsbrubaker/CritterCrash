//! obliterhex: the game. Milestone M0, the walking tank: a proxy hexapod stands on its base, and
//! the player walks it with a floating touch stick, WASD or the arrows, or a gamepad, on an
//! endless ground, seen from above with north always up (Docs/PLAN.md).
//!
//! The shells (obliterhex-web, obliterhex-native) make a `Game` from the content, share it, build
//! the app around it (`build_app`) and call `advance` once a frame before the frame is painted.
//!
//! - `data`: the content, `assets/tank.json` and `assets/view.json`, read and checked.
//! - `game`: `Game`, the walker at fixed ticks and its presentation (legs, sway, camera).
//! - `look`: the scene a frame shows.
//! - `view`: `GameView`, the widget: painting, keys and mouse, and the frame's touches and pad.

pub mod data;
pub mod game;
pub mod look;
pub mod view;

use std::cell::RefCell;
use std::rc::Rc;

pub use data::Content;
pub use game::{FrameInput, Game};

/// The game, shared between the shell (which advances it) and the view (which draws it and takes
/// its keys).
pub type SharedGame = Rc<RefCell<Game>>;

/// The game shared.
pub fn share(game: Game) -> SharedGame {
    Rc::new(RefCell::new(game))
}

/// The app: the game's view filling the window, with the keyboard's focus.
pub fn build_app(game: SharedGame) -> agg_gui::App {
    let mut app = agg_gui::App::new(Box::new(view::GameView::new(game)));
    app.focus_first();
    app
}

/// Moves the game on by a frame that took `elapsed` seconds, with this frame's touches and pad.
pub fn advance(game: &SharedGame, elapsed: f64) {
    let input = view::frame_input();
    game.borrow_mut().advance(elapsed, &input);
}
