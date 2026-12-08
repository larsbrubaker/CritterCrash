//! The window's widget: the lab's scene in the cel style, the HUD over it (`hud`), and the
//! player's hands. The sticks come from three places, added together:
//!
//! - **Thumbs on the screen** (a phone or tablet playing on its own): a stick appears under the
//!   first thumb on each half of the screen and follows it (`Thumb`). A touch in the top left
//!   corner starts the course again.
//! - **A phone as the controller** (`PadLink`), which is also told what happens so it can buzz.
//! - **Desktop keys**:
//!
//! | Keys | Stick |
//! |---|---|
//! | W / S, A / D | left stick up/down, left/right |
//! | I / K, J / L | right stick up/down, left/right |
//! | Up / Down | both sticks up / down |
//! | Left / Right | turn: one stick up, the other down |
//! | Space | both sticks apart (tap: jump, hold: rear up) |
//! | R | the course from the start |
//! | [ / ] | balance assist down / up |

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult, Key};
use agg_gui::geometry::Rect;
use agg_gui::text::Font;
use agg_gui::widget::Widget;
use agg_gui::{Color, Size};
use gfg_scene::{paint_scene, SceneRenderer, Style};
use glam::Vec2;

use crate::hud;
use crate::lab::Lab;
use crate::look;
use crate::moves::Sticks;

/// A phone as the controller: where it connects, and its sticks.
pub struct PadLink {
    pub url: String,
    /// The QR code of `url`: its width in modules and which are dark, row by row from the top.
    pub qr_size: usize,
    pub qr_dark: Vec<bool>,
    /// The phone's sticks now, and whether a phone is connected.
    pub read: Box<dyn FnMut() -> (Sticks, bool)>,
    /// Tells the phone something happened, for it to buzz and show: `trick:NAME` as a trick
    /// starts (`Trick::name`), `hit:S` for a blow of strength S (0 to 1, two decimals), `smash`
    /// when something breaks, `goal` at the end of the course.
    pub send: Box<dyn FnMut(&str)>,
}

/// A thumb's stick: the touch that holds it, where it came down and where it is now (the
/// widget's own coordinates, y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    pub id: u64,
    pub from: Vec2,
    pub at: Vec2,
}

/// The lab and what drives it, shared by the window's frame loop and the widget.
pub struct LabState {
    pub lab: Lab,
    held: Vec<Key>,
    pub(crate) pad: Option<PadLink>,
    pub(crate) phone: bool,
    /// The left and right thumbs on the screen.
    pub(crate) thumbs: [Option<Thumb>; 2],
    /// Touches already down that are not a stick's (the corner button's, or a third finger).
    spare: Vec<u64>,
    /// The widget's size, from its last paint.
    pub(crate) size: Vec2,
}

pub type SharedLab = Rc<RefCell<LabState>>;

/// The side of the corner square that starts the course again, pixels.
pub const CORNER: f32 = 72.0;

impl LabState {
    pub fn share(lab: Lab, pad: Option<PadLink>) -> SharedLab {
        Rc::new(RefCell::new(LabState {
            lab,
            held: Vec::new(),
            pad,
            phone: false,
            thumbs: [None; 2],
            spare: Vec::new(),
            size: Vec2::new(1280.0, 720.0),
        }))
    }

    /// A thumb stick's reach, pixels: how far a thumb moves for a full push.
    pub fn reach(&self) -> f32 {
        (self.size.min_element() * 0.13).max(36.0)
    }

    /// Whether the screen is being played by touch.
    pub fn touching(&self) -> bool {
        agg_gui::touch_state::touch_seen_this_session()
    }

    /// Follows the touches on the screen: each half's first touch is that side's stick.
    fn thumb_sticks(&mut self) -> Sticks {
        let touches = agg_gui::touch_points::active();
        let live = |id: u64| touches.iter().any(|t| t.id == id);
        self.spare.retain(|id| live(*id));
        for slot in &mut self.thumbs {
            if slot.is_some_and(|t| !live(t.id)) {
                *slot = None;
            }
        }
        for t in &touches {
            let at = Vec2::new(t.pos.x as f32, t.pos.y as f32);
            if let Some(thumb) = self.thumbs.iter_mut().flatten().find(|h| h.id == t.id) {
                thumb.at = at;
                continue;
            }
            if self.spare.contains(&t.id) {
                continue;
            }
            // A new touch: the corner button, or the stick of the half it is on.
            if at.x < CORNER && at.y > self.size.y - CORNER {
                self.lab.reset();
                self.spare.push(t.id);
                continue;
            }
            let side = usize::from(at.x > self.size.x / 2.0);
            match self.thumbs[side] {
                None => {
                    self.thumbs[side] = Some(Thumb {
                        id: t.id,
                        from: at,
                        at,
                    })
                }
                Some(_) => self.spare.push(t.id),
            }
        }
        let reach = self.reach();
        let stick = |t: Option<Thumb>| {
            t.map_or(Vec2::ZERO, |t| {
                ((t.at - t.from) / reach).clamp_length_max(1.0)
            })
        };
        Sticks {
            left: stick(self.thumbs[0]),
            right: stick(self.thumbs[1]),
        }
    }

    /// The keys' sticks.
    fn key_sticks(&self) -> Sticks {
        let mut s = Sticks::default();
        for k in &self.held {
            match k {
                Key::Char(c) => match c.to_ascii_lowercase() {
                    'w' => s.left.y += 1.0,
                    's' => s.left.y -= 1.0,
                    'a' => s.left.x -= 1.0,
                    'd' => s.left.x += 1.0,
                    'i' => s.right.y += 1.0,
                    'k' => s.right.y -= 1.0,
                    'j' => s.right.x -= 1.0,
                    'l' => s.right.x += 1.0,
                    ' ' => {
                        s.left.x -= 1.0;
                        s.right.x += 1.0;
                    }
                    _ => {}
                },
                Key::ArrowUp => {
                    s.left.y += 1.0;
                    s.right.y += 1.0;
                }
                Key::ArrowDown => {
                    s.left.y -= 1.0;
                    s.right.y -= 1.0;
                }
                Key::ArrowLeft => {
                    s.left.y -= 1.0;
                    s.right.y += 1.0;
                }
                Key::ArrowRight => {
                    s.left.y += 1.0;
                    s.right.y -= 1.0;
                }
                _ => {}
            }
        }
        s
    }

    /// Runs the lab on by a frame of `dt` seconds, and tells the phone what happened.
    pub fn advance(&mut self, dt: f32) {
        let mut s = self.key_sticks();
        let thumbs = self.thumb_sticks();
        s.left += thumbs.left;
        s.right += thumbs.right;
        self.phone = false;
        if let Some(pad) = &mut self.pad {
            let (p, connected) = (pad.read)();
            self.phone = connected;
            s.left += p.left;
            s.right += p.right;
        }
        let clamp = |v: Vec2| v.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
        s.left = clamp(s.left);
        s.right = clamp(s.right);
        self.lab.advance(dt, s);
        let messages = self.lab.take_messages();
        if let Some(pad) = &mut self.pad {
            for m in &messages {
                (pad.send)(m);
            }
        }
    }
}

/// The lab's widget (see the module header).
pub struct LabView {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    state: SharedLab,
    renderer: Rc<RefCell<SceneRenderer>>,
    font: Arc<Font>,
}

impl LabView {
    pub fn new(state: SharedLab) -> LabView {
        let mut renderer = SceneRenderer::new();
        renderer.set_style(Style::cel());
        LabView {
            bounds: Rect::default(),
            children: Vec::new(),
            state,
            renderer: Rc::new(RefCell::new(renderer)),
            font: Arc::new(agg_gui::fonts::standard_ui_font()),
        }
    }
}

impl Widget for LabView {
    fn type_name(&self) -> &'static str {
        "LabView"
    }
    fn bounds(&self) -> Rect {
        self.bounds
    }
    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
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
        self.state.borrow_mut().size = Vec2::new(w as f32, h as f32);
        let state = self.state.borrow();
        let scene = look::scene(&state.lab, (w / h.max(1.0)) as f32);
        self.renderer.borrow_mut().set_scene(scene);
        if !paint_scene(ctx, &self.renderer, w, h) {
            ctx.set_fill_color(Color::rgba(0.44, 0.76, 1.0, 1.0));
            ctx.begin_path();
            ctx.rect(0.0, 0.0, w, h);
            ctx.fill();
        }
        ctx.set_font(Arc::clone(&self.font));
        hud::draw(ctx, &state, w, h);
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        let mut s = self.state.borrow_mut();
        match event {
            Event::KeyDown { key, .. } => {
                match key {
                    Key::Char('r') | Key::Char('R') => s.lab.reset(),
                    Key::Char('[') => {
                        s.lab.controller.assist = (s.lab.controller.assist - 0.1).max(0.0)
                    }
                    Key::Char(']') => {
                        s.lab.controller.assist = (s.lab.controller.assist + 0.1).min(1.0)
                    }
                    _ => {}
                }
                if !s.held.contains(key) {
                    s.held.push(key.clone());
                }
                EventResult::ConsumedQuiet
            }
            Event::KeyUp { key, .. } => {
                s.held.retain(|k| match (k, key) {
                    (Key::Char(a), Key::Char(b)) => !a.eq_ignore_ascii_case(b),
                    (a, b) => a != b,
                });
                EventResult::ConsumedQuiet
            }
            Event::FocusLost => {
                s.held.clear();
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }
}
