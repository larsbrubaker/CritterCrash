//! The window's widget: the lab's scene in the cel style, the HUD over it, and the desktop keys.
//!
//! The sticks come from the keys and, when a phone is connected (`PadLink`), from the phone; the
//! two are added. Desktop keys:
//!
//! | Keys | Stick |
//! |---|---|
//! | W / S, A / D | left stick up/down, left/right |
//! | I / K, J / L | right stick up/down, left/right |
//! | Up / Down | both sticks up / down |
//! | Left / Right | turn: one stick up, the other down |
//! | Space | both sticks apart (tap: jump, hold: rear up) |
//! | R | back to the start |
//! | [ / ] | balance assist down / up |
//!
//! The HUD: the lab's name and the assist at the top left, the trick's name as it starts, the
//! speed and gear at the bottom, both sticks as rings in the bottom corners, and at the top
//! right the QR code a phone scans to become the controller (or that the phone is connected).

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
}

/// The lab and what drives it, shared by the window's frame loop and the widget.
pub struct LabState {
    pub lab: Lab,
    held: Vec<Key>,
    pad: Option<PadLink>,
    phone: bool,
}

pub type SharedLab = Rc<RefCell<LabState>>;

impl LabState {
    pub fn share(lab: Lab, pad: Option<PadLink>) -> SharedLab {
        Rc::new(RefCell::new(LabState {
            lab,
            held: Vec::new(),
            pad,
            phone: false,
        }))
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

    /// Runs the lab on by a frame of `dt` seconds.
    pub fn advance(&mut self, dt: f32) {
        let mut s = self.key_sticks();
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
    }
}

const CYAN: Color = Color::rgba(0.22, 0.91, 1.0, 1.0);
const CORAL: Color = Color::rgba(1.0, 0.42, 0.42, 1.0);
const INK: Color = Color::rgba(0.06, 0.07, 0.12, 1.0);
const PAPER: Color = Color::rgba(0.97, 0.98, 1.0, 1.0);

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

fn text(ctx: &mut dyn DrawCtx, s: &str, x: f64, y: f64, size: f64, color: Color) {
    ctx.set_fill_color(color);
    ctx.set_font_size(size);
    ctx.fill_text(s, x, y);
}

fn text_width(ctx: &mut dyn DrawCtx, s: &str, size: f64) -> f64 {
    ctx.set_font_size(size);
    ctx.measure_text(s).map_or(0.0, |m| m.width)
}

/// A stick as a ring and its knob.
fn stick(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, r: f64, at: Vec2) {
    ctx.set_fill_color(Color::rgba(0.06, 0.07, 0.12, 0.35));
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.fill();
    ctx.set_stroke_color(CYAN);
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.stroke();
    ctx.set_fill_color(CYAN);
    ctx.begin_path();
    ctx.circle(
        cx + at.x as f64 * r * 0.7,
        cy + at.y as f64 * r * 0.7,
        r * 0.35,
    );
    ctx.fill();
}

fn hud(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64) {
    let lab = &s.lab;
    let pad = 16.0;
    text(ctx, "SPIDER LAB", pad, h - pad - 18.0, 20.0, INK);
    let assist = format!(
        "balance assist {:.1}   [ / ] to change",
        lab.controller.assist
    );
    text(ctx, &assist, pad, h - pad - 40.0, 13.0, INK);
    let keys = "WS/IK legs   arrows: both   space: apart   R: reset";
    text(ctx, keys, pad, h - pad - 58.0, 12.0, INK);

    // The trick as it starts.
    if let Some((trick, ago)) = lab.last_trick() {
        if ago < 0.9 {
            let size = 46.0 * (1.0 + 0.25 * (1.0 - (ago / 0.15).min(1.0) as f64));
            let name = format!("{}!", trick.name());
            let tw = text_width(ctx, &name, size);
            let (x, y) = ((w - tw) / 2.0, h * 0.72);
            text(ctx, &name, x + 3.0, y - 3.0, size, INK);
            text(ctx, &name, x, y, size, CORAL);
        }
    }

    // Speed and gear.
    let speed = format!("{:.1} m/s", lab.forward_speed().abs());
    let sw = text_width(ctx, &speed, 18.0);
    text(ctx, &speed, (w - sw) / 2.0, pad + 22.0, 18.0, INK);
    let gw = 160.0;
    ctx.set_fill_color(Color::rgba(0.06, 0.07, 0.12, 0.3));
    ctx.begin_path();
    ctx.rounded_rect((w - gw) / 2.0, pad, gw, 8.0, 3.0);
    ctx.fill();
    ctx.set_fill_color(CORAL);
    ctx.begin_path();
    ctx.rounded_rect((w - gw) / 2.0, pad, gw * lab.moves.gear() as f64, 8.0, 3.0);
    ctx.fill();

    let sticks = lab.sticks();
    stick(ctx, pad + 50.0, pad + 50.0, 40.0, sticks.left);
    stick(ctx, w - pad - 50.0, pad + 50.0, 40.0, sticks.right);

    // The phone.
    if let Some(p) = &s.pad {
        if s.phone {
            let msg = "PHONE CONNECTED";
            let mw = text_width(ctx, msg, 14.0);
            text(ctx, msg, w - pad - mw, h - pad - 16.0, 14.0, CYAN);
        } else {
            let module = 4.0;
            let quiet = 4.0 * module;
            let side = p.qr_size as f64 * module + 2.0 * quiet;
            let (x0, y0) = (w - pad - side, h - pad - side);
            ctx.set_fill_color(PAPER);
            ctx.begin_path();
            ctx.rounded_rect(x0, y0, side, side, 6.0);
            ctx.fill();
            ctx.set_fill_color(INK);
            ctx.begin_path();
            for row in 0..p.qr_size {
                for col in 0..p.qr_size {
                    if p.qr_dark[row * p.qr_size + col] {
                        let x = x0 + quiet + col as f64 * module;
                        let y = y0 + side - quiet - (row + 1) as f64 * module;
                        ctx.rect(x, y, module, module);
                    }
                }
            }
            ctx.fill();
            let a = "Scan to drive with your phone";
            let aw = text_width(ctx, a, 12.0);
            text(ctx, a, w - pad - aw, y0 - 16.0, 12.0, INK);
            let uw = text_width(ctx, &p.url, 11.0);
            text(ctx, &p.url, w - pad - uw, y0 - 31.0, 11.0, INK);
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
        let state = self.state.borrow();
        let scene = look::scene(&state.lab, (w / h.max(1.0)) as f32);
        self.renderer.borrow_mut().set_scene(scene);
        if !paint_scene(ctx, &self.renderer, w, h) {
            ctx.set_fill_color(Color::rgba(0.56, 0.77, 1.0, 1.0));
            ctx.begin_path();
            ctx.rect(0.0, 0.0, w, h);
            ctx.fill();
        }
        ctx.set_font(Arc::clone(&self.font));
        hud(ctx, &state, w, h);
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
