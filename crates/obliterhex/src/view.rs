//! `GameView`: the one widget the game is, filling the window. Its paint builds the frame's
//! scene (`look::scene`), queues the 3D renderer for it, and draws over it the HUD (`hud`: the
//! hull and hold bars, the salvage banked, the way home) and the touch stick while a thumb
//! holds it. Its events are the keys and the mouse: WASD and the arrows walk; a held
//! left button acts as a thumb on the stick, so a desktop can try it (only until the page has
//! seen a real touch, since a touch also arrives as an emulated mouse). Touches themselves and
//! the gamepad are read once a frame from agg-gui's published state (`frame_input`).
//!
//! Keys repeat while held, so the view keeps which keys are down and passes each only once to
//! the game, and lets them all go when it loses focus.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult, Key, MouseButton};
use agg_gui::geometry::Rect;
use agg_gui::text::Font;
use agg_gui::widget::Widget;
use agg_gui::{Color, Size};
use gfg_drive::Direction;
use gfg_scene::{paint_scene, SceneRenderer};

use crate::game::FrameInput;
use crate::look::{self, Models};
use crate::{hud, SharedGame};

/// The touches and pad agg-gui has published this frame.
pub fn frame_input() -> FrameInput {
    FrameInput {
        touches: agg_gui::touch_points::active()
            .into_iter()
            .map(|t| (t.id, t.pos.x, t.pos.y))
            .collect(),
        pad: agg_gui::gamepad::state().map(|p| (p.left_x, p.left_y)),
    }
}

/// A key that walks, by what it is, so a repeat or a second press is recognised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WalkKey {
    Letter(char),
    Up,
    Down,
    Left,
    Right,
}

impl WalkKey {
    fn of(key: &Key) -> Option<(WalkKey, Direction)> {
        match key {
            Key::Char(c) => {
                let c = c.to_ascii_lowercase();
                Direction::of_wasd(c).map(|d| (WalkKey::Letter(c), d))
            }
            Key::ArrowUp => Some((WalkKey::Up, Direction::North)),
            Key::ArrowDown => Some((WalkKey::Down, Direction::South)),
            Key::ArrowLeft => Some((WalkKey::Left, Direction::West)),
            Key::ArrowRight => Some((WalkKey::Right, Direction::East)),
            _ => None,
        }
    }
}

/// The game's widget (see the module header).
pub struct GameView {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    game: SharedGame,
    renderer: Rc<RefCell<SceneRenderer>>,
    models: Models,
    font: Arc<Font>,
    held: Vec<(WalkKey, Direction)>,
}

/// The 3D renderer with the content's models already handed to it.
pub struct Visuals {
    renderer: Rc<RefCell<SceneRenderer>>,
    models: Models,
}

impl Visuals {
    /// Reads the content's models into a new renderer; refuses, naming the file, one that does
    /// not read. No GPU is needed yet: the renderer uploads them on its first frame.
    pub fn new(content: &crate::Content) -> Result<Visuals, String> {
        let mut renderer = SceneRenderer::new();
        let models = Models::register(content, &mut renderer)?;
        Ok(Visuals {
            renderer: Rc::new(RefCell::new(renderer)),
            models,
        })
    }
}

impl GameView {
    pub fn new(game: SharedGame, visuals: Visuals) -> GameView {
        GameView {
            bounds: Rect::default(),
            children: Vec::new(),
            game,
            renderer: visuals.renderer,
            models: visuals.models,
            font: Arc::new(agg_gui::fonts::standard_ui_font()),
            held: Vec::new(),
        }
    }

    fn let_go_of_keys(&mut self) {
        self.held.clear();
        self.game.borrow_mut().keys_mut().clear();
    }
}

pub(crate) fn rgba(c: glam::Vec3, a: f32) -> Color {
    // Linear light back to the sRGB the 2D painter takes.
    let e = |v: f32| v.max(0.0).powf(1.0 / 2.2);
    Color::rgba(e(c.x), e(c.y), e(c.z), a)
}

impl Widget for GameView {
    fn type_name(&self) -> &'static str {
        "GameView"
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.game
            .borrow_mut()
            .set_view_size(bounds.width, bounds.height);
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }
    fn layout(&mut self, available: Size) -> Size {
        available
    }
    fn needs_draw(&self) -> bool {
        true
    }
    fn is_focusable(&self) -> bool {
        true
    }

    fn paint(&mut self, ctx: &mut dyn DrawCtx) {
        let (w, h) = (self.bounds.width, self.bounds.height);
        let game = self.game.borrow();
        let scene = look::scene(&game, &self.models, (w / h.max(1.0)) as f32);
        let background = scene.background;
        self.renderer.borrow_mut().set_scene(scene);
        if !paint_scene(ctx, &self.renderer, w, h) {
            ctx.set_fill_color(rgba(background, 1.0));
            ctx.begin_path();
            ctx.rect(0.0, 0.0, w, h);
            ctx.fill();
        }
        hud::paint(ctx, &self.font, &game, w, h);
        if let Some(p) = game.stick_pose() {
            let look = &game.content().view.stick_look;
            ctx.set_fill_color(rgba(look.ring.0, 0.10));
            ctx.begin_path();
            ctx.circle(p.centre.0, p.centre.1, p.radius);
            ctx.fill();
            ctx.set_stroke_color(rgba(look.ring.0, 0.55));
            ctx.set_line_width(2.0);
            ctx.begin_path();
            ctx.circle(p.centre.0, p.centre.1, p.radius);
            ctx.stroke();
            let (dx, dy) = (p.knob.0 - p.centre.0, p.knob.1 - p.centre.1);
            let len = (dx * dx + dy * dy).sqrt();
            let k = if len > p.radius { p.radius / len } else { 1.0 };
            ctx.set_fill_color(rgba(look.knob.0, 0.75));
            ctx.begin_path();
            ctx.circle(p.centre.0 + dx * k, p.centre.1 + dy * k, p.radius * 0.42);
            ctx.fill();
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::KeyDown { key, .. } => {
                let Some((k, d)) = WalkKey::of(key) else {
                    return EventResult::Ignored;
                };
                if !self.held.iter().any(|(h, _)| *h == k) {
                    self.held.push((k, d));
                    self.game.borrow_mut().keys_mut().press(d);
                }
                EventResult::ConsumedQuiet
            }
            Event::KeyUp { key, .. } => {
                let Some((k, _)) = WalkKey::of(key) else {
                    return EventResult::Ignored;
                };
                if let Some(i) = self.held.iter().position(|(h, _)| *h == k) {
                    let (_, d) = self.held.remove(i);
                    self.game.borrow_mut().keys_mut().release(d);
                }
                EventResult::ConsumedQuiet
            }
            Event::FocusLost => {
                self.let_go_of_keys();
                EventResult::Ignored
            }
            Event::MouseDown {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                if !agg_gui::touch_state::touch_seen_this_session() {
                    self.game.borrow_mut().press_mouse(pos.x, pos.y);
                }
                EventResult::ConsumedQuiet
            }
            Event::MouseMove { pos } => {
                self.game.borrow_mut().move_mouse(pos.x, pos.y);
                EventResult::ConsumedQuiet
            }
            Event::MouseUp {
                button: MouseButton::Left,
                ..
            } => {
                self.game.borrow_mut().release_mouse();
                EventResult::ConsumedQuiet
            }
            _ => EventResult::Ignored,
        }
    }
}
