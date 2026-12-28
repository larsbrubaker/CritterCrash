//! The window's widget: the lab's scene in the cel style, the HUD over it (`hud`), and the
//! player's hands. These come from three places; the keys and a phone steer with two sticks:
//!
//! - **Fingers on the screen** (a phone or tablet playing on its own): one thumb dragged
//!   anywhere, the tilt of the device, or a stick under each thumb (`steer::Steering`). The top
//!   right corner's button turns from one to the next, to compare them; the top left one's starts
//!   the course again.
//! - **Phones as controllers** (`PadLink`), which are also told what happens so they can buzz. The
//!   newest one steers the one critter; in a brawl each has its own (`seats`).
//! - **Desktop keys**:
//!
//! | Keys | Stick |
//! |---|---|
//! | W / S, A / D | left stick up/down, left/right |
//! | I / K, J / L | right stick up/down, left/right |
//! | Up / Down | both sticks up / down |
//! | Left / Right | turn: one stick up, the other down (in a brawl several share: go that way) |
//! | Space | both sticks apart (tap: jump, hold: rear up) |
//! | Q / E | both sticks left / right (tap: leg spin) |
//! | F | both sticks together (hold, let go: shock wave) |
//! | Up / Down tapped | throw / grab |
//! | R | start again |
//! | C | the yard, the brawl, or the course |
//! | M | sound off or on |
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
use crate::lab::{Input, Lab, Place};
use crate::look;
use crate::moves::{Moves, Sticks};
use crate::seats::{Seats, Who, SEATS};
use crate::spider;
use crate::steer::{Fingers, Hand, Level, Steering};

/// A phone as the controller: where it connects, and its sticks.
pub struct PadLink {
    pub url: String,
    /// The QR code of `url`: its width in modules and which are dark, row by row from the top.
    pub qr_size: usize,
    pub qr_dark: Vec<bool>,
    /// The sticks of every phone that is connected now, each with a number that stays its own; the
    /// newest phone last.
    pub read: Box<dyn FnMut() -> Vec<(u64, Sticks)>>,
    /// Tells one phone, or all of them, something happened, for it to buzz and show: `trick:NAME` as a trick
    /// starts (`Trick::name`), `hit:S` for a blow of strength S (0 to 1, two decimals), `smash`
    /// when something breaks, `goal` at the end of the course; and in a brawl `you:NAME:#rrggbb`,
    /// `out` and `win`.
    pub send: Tell,
}

/// Tells one phone, or every one, something.
pub type Tell = Box<dyn FnMut(Option<u64>, &str)>;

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
    /// Who has which critter in a brawl, the seconds they are timed by, and when the phones were
    /// last told which is theirs.
    pub(crate) seats: Seats,
    clock: f32,
    told: f32,
    /// The left and right thumbs on the screen.
    pub(crate) thumbs: [Option<Thumb>; 2],
    /// Touches already down that steer nothing (a corner button's, or a third finger).
    spare: Vec<u64>,
    /// How the touch screen steers, and what one hand is doing.
    pub(crate) steering: Steering,
    fingers: Fingers,
    level: Level,
    /// The widget's size, from its last paint.
    pub(crate) size: Vec2,
    /// Plays a sound by its name (`lab::Sound::name`), this loud, 0 to 1.
    pub hear: Option<Hear>,
    pub(crate) quiet: bool,
    /// The best score of a round so far, whether the last round made it, and who keeps it for
    /// the next time.
    pub best: u32,
    pub(crate) best_now: bool,
    pub keep_best: Option<Box<dyn FnMut(u32)>>,
    /// Whether the round that is over has been looked at for that.
    counted: bool,
}

/// Plays a sound: its name, and how loud.
pub type Hear = Box<dyn FnMut(&str, f32)>;

pub type SharedLab = Rc<RefCell<LabState>>;

/// The side of the corner squares that are buttons on a touch screen, pixels: start again (left)
/// and the steering (right).
pub const CORNER: f32 = 72.0;
/// How long a brawl's result shows before several players are in the next, seconds.
pub(crate) const NEXT_MATCH: f32 = 9.0;

impl LabState {
    pub fn share(lab: Lab, pad: Option<PadLink>) -> SharedLab {
        Rc::new(RefCell::new(LabState {
            lab,
            held: Vec::new(),
            pad,
            phone: false,
            seats: Seats::default(),
            clock: 0.0,
            told: f32::NEG_INFINITY,
            thumbs: [None; 2],
            spare: Vec::new(),
            steering: Steering::default(),
            fingers: Fingers::default(),
            level: Level::default(),
            size: Vec2::new(1280.0, 720.0),
            hear: None,
            quiet: false,
            best: 0,
            best_now: false,
            keep_best: None,
            counted: false,
        }))
    }

    /// A thumb stick's reach, pixels: how far a thumb moves for a full push.
    pub fn reach(&self) -> f32 {
        (self.size.min_element() * 0.17).max(44.0)
    }

    /// Whether this is played by touch: a phone or a tablet, or a screen that has been touched.
    pub fn touching(&self) -> bool {
        agg_gui::input_profile::is_mobile_touch() || agg_gui::touch_state::touch_seen_this_session()
    }

    /// The button that starts the next round, while the last one's result shows: its corner and
    /// its size, y up.
    pub(crate) fn go_again(&self) -> Option<(Vec2, Vec2)> {
        let round = self.lab.round.as_ref().is_some_and(|r| r.over());
        let over = round || self.lab.brawl.as_ref().is_some_and(|b| b.over());
        let size = Vec2::new(190.0, 50.0);
        let low = Vec2::new((self.size.x - size.x) / 2.0, self.size.y / 2.0 - 108.0);
        over.then_some((low, size))
    }

    /// Starts the place again.
    fn again(&mut self) {
        if self.lab.brawl.is_some() {
            self.seats.close_up();
            self.lab.start_brawl(&self.seats.hands());
            self.told = f32::NEG_INFINITY;
        } else {
            self.lab.reset();
        }
        self.level = Level::default();
    }

    /// Whether one hand steers now: on a touch screen, unless it is set to two sticks or a phone
    /// or the keys have the sticks.
    pub(crate) fn one_hand(&self) -> bool {
        self.touching() && self.steering != Steering::Sticks && !self.phone && self.held.is_empty()
    }

    /// Whether tilt is chosen and the device has not said how it leans: the browser may still
    /// be waiting for a tap before it asks for permission.
    pub(crate) fn tilt_missing(&self) -> bool {
        self.steering == Steering::Tilt && agg_gui::tilt::reading().is_none()
    }

    /// Steers another way from now on.
    pub fn steer_by(&mut self, steering: Steering) {
        self.steering = steering;
        self.lab.me.moves = Moves::new();
        self.thumbs = [None; 2];
        self.fingers = Fingers::default();
        self.level = Level::default();
        if steering == Steering::Tilt && !agg_gui::tilt::is_enabled() {
            agg_gui::tilt::request_enable();
        }
    }

    /// Goes to the next place: the yard, the brawl, the course.
    pub fn go_on(&mut self) {
        self.go(self.lab.place().next());
    }

    /// Goes to `place`; a brawl starts with whoever is there.
    pub fn go(&mut self, place: Place) {
        self.lab.go(place);
        self.again();
    }

    /// Sees who is there. A second phone starts a brawl, wherever the first one was; anyone who
    /// comes to a brawl has a critter of it, and one that is left goes to the computer.
    fn seat(&mut self, here: bool, phones: &[(u64, Sticks)]) {
        let ids: Vec<u64> = phones.iter().map(|p| p.0).collect();
        let came = self.seats.see(self.clock, here, &ids);
        if came {
            self.told = f32::NEG_INFINITY;
        }
        if came && ids.len() > 1 && self.lab.place() != Place::Brawl {
            self.go(Place::Brawl);
        }
        let Some(brawl) = &self.lab.brawl else {
            return;
        };
        let (hands, had) = (self.seats.hands(), self.lab.hands());
        if hands.len() > had.len() || (self.seats.count() > 1 && !brawl.shared) {
            return self.again();
        }
        // With several on one picture nobody need go to the screen for the next match.
        if brawl.shared && brawl.since > NEXT_MATCH {
            return self.again();
        }
        for (k, was) in had.into_iter().enumerate() {
            let player = hands.get(k).copied().unwrap_or(false);
            if player != was {
                self.lab.give(k, player);
            }
        }
    }

    /// Tells each phone what happened to its critter, and which that is.
    fn tell(&mut self, phones: &[(u64, Sticks)]) {
        let Some(pad) = &mut self.pad else {
            return;
        };
        // Said again now and then: a phone that comes back has forgotten.
        let again = self.clock - self.told > 2.0;
        if again {
            self.told = self.clock;
        }
        if self.lab.brawl.is_none() {
            for m in self.lab.take_messages() {
                (pad.send)(None, &m);
            }
            if again {
                (pad.send)(None, "you::");
            }
            return;
        }
        for k in 0..self.lab.critters().count() {
            let messages = self.lab.take_messages_of(k);
            let Some(Who::Phone(id)) = self.seats.who(k) else {
                continue;
            };
            for m in &messages {
                (pad.send)(Some(id), m);
            }
            if again {
                let you = format!("you:PLAYER {}:#{:06x}", k + 1, spider::COATS[k]);
                (pad.send)(Some(id), &you);
            }
        }
        for (id, _) in phones.iter().filter(|_| again) {
            if (0..SEATS).all(|k| self.seats.who(k) != Some(Who::Phone(*id))) {
                (pad.send)(Some(*id), "you:ALL FOUR ARE TAKEN:#c9d4f2");
            }
        }
    }

    /// Presses the corner buttons, and gives the touches that are for steering.
    fn touches(&mut self) -> Vec<(u64, Vec2)> {
        let all: Vec<(u64, Vec2)> = agg_gui::touch_points::active()
            .iter()
            .map(|t| (t.id, Vec2::new(t.pos.x as f32, t.pos.y as f32)))
            .collect();
        self.spare.retain(|id| all.iter().any(|t| t.0 == *id));
        let known = |s: &LabState, id: u64| {
            s.spare.contains(&id)
                || s.thumbs.iter().flatten().any(|t| t.id == id)
                || s.fingers.has(id)
        };
        for &(id, at) in &all {
            if known(self, id) {
                continue;
            }
            if let Some((low, size)) = self.go_again() {
                let within = at - low;
                if within.cmpge(Vec2::ZERO).all() && within.cmple(size).all() {
                    self.again();
                    self.spare.push(id);
                    continue;
                }
            }
            if at.y < self.size.y - 2.0 * CORNER {
                continue;
            }
            if at.y < self.size.y - CORNER {
                // Under the steering, the button to the other place.
                if at.x > self.size.x - CORNER {
                    self.go_on();
                    self.spare.push(id);
                }
                continue;
            }
            if at.x < CORNER {
                self.again();
                self.spare.push(id);
            } else if at.x < 2.0 * CORNER {
                self.quiet = !self.quiet;
                self.spare.push(id);
            } else if at.x > self.size.x - CORNER {
                self.steer_by(self.steering.next());
                self.spare.push(id);
            }
        }
        all.into_iter()
            .filter(|t| !self.spare.contains(&t.0))
            .collect()
    }

    /// What one hand asks for, from its touches and the device's lean.
    fn hand(&mut self, touches: &[(u64, Vec2)], dt: f32) -> Hand {
        let reach = self.reach();
        let t = &self.lab.tuning.hand;
        let (mut hand, flick) = self.fingers.feed(touches, dt, reach, t);
        if self.steering == Steering::Tilt {
            hand.toward = agg_gui::tilt::reading().map_or(Vec2::ZERO, |(x, y)| {
                self.level.toward(Vec2::new(x as f32, y as f32), t)
            });
        }
        if let Some(way) = flick {
            self.lab.me.moves.pounce(way);
        }
        hand
    }

    /// The two thumbs' sticks: each half's first touch is that side's.
    fn thumb_sticks(&mut self, touches: &[(u64, Vec2)]) -> Sticks {
        let live = |id: u64| touches.iter().any(|t| t.0 == id);
        for slot in &mut self.thumbs {
            if slot.is_some_and(|t| !live(t.id)) {
                *slot = None;
            }
        }
        for &(id, at) in touches {
            if let Some(thumb) = self.thumbs.iter_mut().flatten().find(|h| h.id == id) {
                thumb.at = at;
                continue;
            }
            let side = usize::from(at.x > self.size.x / 2.0);
            match self.thumbs[side] {
                None => {
                    self.thumbs[side] = Some(Thumb { id, from: at, at });
                }
                Some(_) => self.spare.push(id),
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
                    // Both to one side (a tap is the leg spin), and together (the shock wave).
                    'q' => {
                        s.left.x -= 1.0;
                        s.right.x -= 1.0;
                    }
                    'e' => {
                        s.left.x += 1.0;
                        s.right.x += 1.0;
                    }
                    'f' => {
                        s.left.x += 1.0;
                        s.right.x -= 1.0;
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
                // On a picture several share there is no turning: the sticks point at the screen.
                Key::ArrowLeft if self.lab.shared() => {
                    s.left.x -= 1.0;
                    s.right.x -= 1.0;
                }
                Key::ArrowRight if self.lab.shared() => {
                    s.left.x += 1.0;
                    s.right.x += 1.0;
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

    /// Keeps the score of a round that has just ended, if it is the best.
    fn look_at_score(&mut self) {
        let over = self.lab.round.as_ref().filter(|r| r.over());
        let Some(score) = over.map(|r| r.score) else {
            self.counted = false;
            return;
        };
        if self.counted {
            return;
        }
        self.counted = true;
        self.best_now = score > self.best;
        if self.best_now {
            self.best = score;
            if let Some(keep) = &mut self.keep_best {
                keep(score);
            }
        }
    }

    /// Runs the lab on by a frame of `dt` seconds, and tells the phone what happened.
    pub fn advance(&mut self, dt: f32) {
        let mut s = self.key_sticks();
        let touches = self.touches();
        let thumbs = if self.steering == Steering::Sticks {
            self.thumb_sticks(&touches)
        } else {
            Sticks::default()
        };
        s.left += thumbs.left;
        s.right += thumbs.right;
        let phones = self.pad.as_mut().map_or_else(Vec::new, |pad| (pad.read)());
        self.phone = !phones.is_empty();
        self.clock += dt;
        let clamp = |v: Vec2| v.clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
        let clamp = |s: Sticks| Sticks {
            left: clamp(s.left),
            right: clamp(s.right),
        };
        let one_hand = self.one_hand();
        let here: Input = if one_hand {
            self.hand(&touches, dt).into()
        } else {
            clamp(s).into()
        };
        self.seat(here.pushes(), &phones);
        if self.lab.brawl.is_some() {
            let inputs: Vec<Input> = (0..SEATS)
                .map(|k| match self.seats.who(k) {
                    Some(Who::Here) => here,
                    Some(Who::Phone(id)) => {
                        let phone = phones.iter().find(|p| p.0 == id);
                        phone.map_or(Sticks::default(), |p| p.1).into()
                    }
                    None => Sticks::default().into(),
                })
                .collect();
            self.lab.advance_all(dt, &inputs);
        } else if let (false, Some((_, phone))) = (one_hand, phones.last()) {
            // One critter: the newest phone has it, and the keys still work.
            s.left += phone.left;
            s.right += phone.right;
            self.lab.advance(dt, clamp(s));
        } else {
            self.lab.advance(dt, here);
        }
        for (sound, loud) in self.lab.take_sounds() {
            if let Some(hear) = self.hear.as_mut().filter(|_| !self.quiet) {
                hear(sound.name(), loud);
            }
        }
        self.look_at_score();
        self.tell(&phones);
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
                    Key::Char('r') | Key::Char('R') => s.again(),
                    Key::Char('m') | Key::Char('M') => s.quiet = !s.quiet,
                    Key::Char('c') | Key::Char('C') => s.go_on(),
                    Key::Char('[') => {
                        s.lab.me.controller.assist = (s.lab.me.controller.assist - 0.1).max(0.0)
                    }
                    Key::Char(']') => {
                        s.lab.me.controller.assist = (s.lab.me.controller.assist + 0.1).min(1.0)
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
