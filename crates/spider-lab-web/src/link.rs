//! The phone as the controller, for the game in a browser: a WebSocket to the site's relay
//! (web/worker/relay.mjs), as the `PadLink` the lab reads its sticks from and sends its events to.
//!
//! The game makes a room code from the browser's cryptographic random numbers and keeps it for
//! the life of the tab (sessionStorage), so reloading the game does not make the phone scan
//! again. It opens `wss://<site>/pad/ws/<room>?role=host` (`ws://` on a plain-http test site),
//! and shows `https://<site>/lab/pad/?r=<room>` as a QR code for the phone. The relay's names
//! and the game's end of the conversation are `spider_pad::relay`, which is tested natively;
//! this file adds only the socket.
//!
//! The socket is looked after from `read`, which the lab calls every frame: a socket that has
//! closed is opened again after a wait that grows from a quarter second to five. If the relay
//! closes it because another game took the room (a duplicated tab), it stays closed.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use glam::Vec2;
use spider_lab::view::PadLink;
use spider_lab::Sticks;
use spider_pad::relay::{self, HostEnd};
use spider_pad::{message, QrCode};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CloseEvent, MessageEvent, WebSocket, Window};
use web_time::Instant;

/// Where the tab keeps its room code.
const ROOM_KEY: &str = "spider-lab-room";

/// The relay's close code for "another game took this room" (web/worker/rules.mjs, REPLACED).
const REPLACED: u16 = 4001;

/// What the socket's events fill in, for the frame loop to read.
#[derive(Default)]
struct Inbox {
    end: HostEnd,
    /// The relay gave this game's place in the room to another: do not take it back.
    replaced: bool,
}

/// The socket to the relay and what keeps it open.
struct Link {
    address: String,
    /// The clock every time here is measured from.
    started: Instant,
    inbox: Rc<RefCell<Inbox>>,
    socket: Option<WebSocket>,
    on_message: Closure<dyn FnMut(MessageEvent)>,
    on_close: Closure<dyn FnMut(CloseEvent)>,
    /// How many tries in a row have failed, and when the next one is due.
    failures: u32,
    retry_at: Duration,
}

impl Link {
    fn new(address: String) -> Link {
        let started = Instant::now();
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let on_message = {
            let inbox = Rc::clone(&inbox);
            Closure::new(move |event: MessageEvent| {
                if let Some(text) = event.data().as_string() {
                    inbox.borrow_mut().end.on_message(&text, started.elapsed());
                }
            })
        };
        let on_close = {
            let inbox = Rc::clone(&inbox);
            Closure::new(move |event: CloseEvent| {
                if event.code() == REPLACED {
                    inbox.borrow_mut().replaced = true;
                }
            })
        };
        Link {
            address,
            started,
            inbox,
            socket: None,
            on_message,
            on_close,
            failures: 0,
            retry_at: Duration::ZERO,
        }
    }

    /// Looks after the socket: notices one that has closed and opens the next when it is due.
    fn tend(&mut self) {
        let now = self.started.elapsed();
        let state = self.socket.as_ref().map(WebSocket::ready_state);
        match state {
            Some(WebSocket::OPEN) => self.failures = 0,
            Some(WebSocket::CONNECTING) => {}
            Some(_) => {
                if let Some(socket) = self.socket.take() {
                    socket.set_onmessage(None);
                    socket.set_onclose(None);
                }
                self.inbox.borrow_mut().end.on_closed();
                self.wait(now);
            }
            None if now >= self.retry_at && !self.inbox.borrow().replaced => self.open(now),
            None => {}
        }
    }

    fn open(&mut self, now: Duration) {
        match WebSocket::new(&self.address) {
            Ok(socket) => {
                socket.set_onmessage(Some(self.on_message.as_ref().unchecked_ref()));
                socket.set_onclose(Some(self.on_close.as_ref().unchecked_ref()));
                self.socket = Some(socket);
            }
            // The browser refused the address outright; try again later all the same.
            Err(_) => self.wait(now),
        }
    }

    fn wait(&mut self, now: Duration) {
        self.failures += 1;
        self.retry_at = now + relay::retry_delay(self.failures);
    }

    /// The phone's sticks now, and whether a phone is steering.
    fn read(&mut self) -> (Sticks, bool) {
        self.tend();
        let reading = self.inbox.borrow().end.read(self.started.elapsed());
        let sticks = Sticks {
            left: Vec2::from(reading.left),
            right: Vec2::from(reading.right),
        };
        (sticks, reading.connected)
    }

    /// Sends the phone an event, if there is a relay to carry it. Events are of the moment (a
    /// buzz), so one that cannot go now is dropped rather than kept for later.
    fn send(&self, event: &str) {
        if !message::is_sendable_event(event) {
            return;
        }
        if let Some(socket) = &self.socket {
            if socket.ready_state() == WebSocket::OPEN {
                let _ = socket.send_with_str(event);
            }
        }
    }
}

/// The tab's room code: the one it already has, or a new one from the browser's cryptographic
/// random numbers. `None` when the browser has none to give, as a guessable room is no room.
fn room(window: &Window) -> Option<String> {
    let storage = window.session_storage().ok().flatten();
    let kept = storage
        .as_ref()
        .and_then(|s| s.get_item(ROOM_KEY).ok().flatten())
        .filter(|code| relay::is_room_code(code));
    if kept.is_some() {
        return kept;
    }
    let mut random = [0u8; relay::ROOM_LEN];
    window
        .crypto()
        .ok()?
        .get_random_values_with_u8_array(&mut random)
        .ok()?;
    let code = relay::room_code(&random);
    if let Some(storage) = storage {
        // A browser that refuses to keep it only makes the phone scan again after a reload.
        let _ = storage.set_item(ROOM_KEY, &code);
    }
    Some(code)
}

/// Opens the phone link for this page, or `None` when the page has no site to relay through
/// (opened from a file) or no way to make a room code.
pub fn open() -> Option<PadLink> {
    let window = web_sys::window()?;
    let origin = window.location().origin().ok()?;
    let room = room(&window)?;
    let address = relay::host_socket_url(&origin, &room)?;
    let url = relay::pad_page_url(&origin, &room);
    let qr = QrCode::encode(&url).ok()?;
    let link = Rc::new(RefCell::new(Link::new(address)));
    let reader = Rc::clone(&link);
    Some(PadLink {
        url,
        qr_size: qr.size,
        qr_dark: qr.dark,
        read: Box::new(move || reader.borrow_mut().read()),
        send: Box::new(move |event| link.borrow().send(event)),
    })
}
