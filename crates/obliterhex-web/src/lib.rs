//! obliterhex-web: ObliterHex in the browser. The canvas, the frame loop, input (touch, keys,
//! gamepad) and the wgpu surface are agg-gui-web-shell's; the game is `obliterhex`, on the
//! content built into it. `web/build.sh` builds this crate with wasm-pack and `web/play/index.html`
//! loads it. Natively this crate is an empty library, so the workspace builds and tests as one.

#[cfg(target_arch = "wasm32")]
mod browser {
    use agg_gui::App;
    use agg_gui_web_shell::{
        start, Frame, RedrawPolicy, WebShellConfig, WebShellError, WebShellHost,
    };
    use obliterhex::{Content, Game, SharedGame, Visuals};
    use wasm_bindgen::prelude::*;
    use web_time::Instant;

    /// The id of the canvas `web/play/index.html` gives the game.
    const CANVAS_ID: &str = "game";

    struct GameHost {
        game: SharedGame,
        last: Option<Instant>,
    }

    impl WebShellHost for GameHost {
        fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
            let now = Instant::now();
            let elapsed = self
                .last
                .map_or(0.0, |l| now.duration_since(l).as_secs_f64());
            self.last = Some(now);
            // A tab back from the background does not play the time it missed in one lurch.
            obliterhex::advance(&self.game, elapsed.min(0.25));
        }
    }

    /// Called by the browser once the wasm has loaded.
    #[wasm_bindgen(start)]
    pub fn main() -> Result<(), JsValue> {
        let content = Content::embedded().map_err(|e| JsValue::from_str(&e))?;
        let visuals = Visuals::new(&content).map_err(|e| JsValue::from_str(&e))?;
        let config = WebShellConfig::new(CANVAS_ID)
            .with_app_name("ObliterHex".to_string())
            // A game draws every frame: the world moves whether or not anyone touches the page.
            .with_redraw_policy(RedrawPolicy::Continuous)
            .with_device_label("obliterhex");
        start(config, move |_init| {
            let game = obliterhex::share(Game::new(content));
            let app = obliterhex::build_app(game.clone(), visuals);
            Ok::<_, WebShellError>((app, GameHost { game, last: None }))
        })
        // The shell has already put the failure on the page and in the console.
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
