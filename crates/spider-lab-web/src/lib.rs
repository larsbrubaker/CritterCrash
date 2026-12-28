//! spider-lab-web: the physics prototype (Docs/PROTO_PHYSICS.md) in the browser. The canvas, the
//! frame loop, input and the wgpu surface are agg-gui-web-shell's; the lab is `spider_lab`, on
//! the tuning built into it. `web/build.sh` builds this crate with wasm-pack into `web/lab/pkg`
//! and `web/lab/index.html` loads it.
//!
//! A browser cannot serve the phone's controller page as the desktop window does, so the phone
//! reaches the game through the site's relay instead (`link`): the game shows a QR code of
//! `https://<site>/lab/pad/?r=<room>`, and the phone that opens it steers.
//!
//! Natively this crate is an empty library, so the workspace builds and tests as one.

#[cfg(target_arch = "wasm32")]
mod link;

#[cfg(target_arch = "wasm32")]
mod browser {
    use agg_gui::App;
    use agg_gui_web_shell::{
        start, Frame, RedrawPolicy, WebShellConfig, WebShellError, WebShellHost,
    };
    use spider_lab::view::{LabState, LabView, SharedLab};
    use spider_lab::{Lab, Place, Tuning};
    use wasm_bindgen::prelude::*;
    use web_time::Instant;

    /// The id of the canvas `web/lab/index.html` gives the lab.
    const CANVAS_ID: &str = "game";

    struct LabHost {
        state: SharedLab,
        last: Option<Instant>,
    }

    impl WebShellHost for LabHost {
        fn on_frame(&mut self, _app: &mut App, _frame: &Frame) {
            let now = Instant::now();
            let dt = self
                .last
                .map_or(0.0, |l| now.duration_since(l).as_secs_f32());
            self.last = Some(now);
            // A tab back from the background does not play the time it missed in one lurch.
            self.state.borrow_mut().advance(dt.min(0.25));
        }
    }

    /// Called by the browser once the wasm has loaded.
    #[wasm_bindgen(start)]
    pub fn main() -> Result<(), JsValue> {
        let config = WebShellConfig::new(CANVAS_ID)
            .with_app_name("ObliterHex Spider Lab".to_string())
            // The lab draws every frame: the world moves whether or not anyone touches the page.
            .with_redraw_policy(RedrawPolicy::Continuous)
            .with_device_label("spider-lab");
        start(config, move |_init| {
            // No relay (the page was opened from a file, say) leaves the keys, as on the desktop.
            let state = LabState::share(
                Lab::at(Tuning::embedded(), Place::Yard),
                crate::link::open(),
            );
            let mut app = App::new(Box::new(LabView::new(state.clone())));
            app.focus_first();
            Ok::<_, WebShellError>((app, LabHost { state, last: None }))
        })
        // The shell has already put the failure on the page and in the console.
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
