//! The phone as the controller, for the game in a browser: a room on the site this page is on
//! (the engine's `gfg-pad`), as the `PadLink` the game reads its sticks from and sends its events
//! to. The code it shows leads a phone to `./pad/?pad=<room>` beside this page. Which phones are
//! there, and what the messages say, is `critter_pad`, which is tested natively.

use std::cell::RefCell;
use std::rc::Rc;

use critter_crash::view::PadLink;
use critter_crash::Sticks;
use critter_pad::message;
use critter_pad::relay::{HostEnd, Reading};
use gfg_pad::qr::QrCode;
use gfg_pad::{Heard, Host, SEATS};
use glam::Vec2;
use web_time::Instant;

struct Link {
    host: Host,
    end: HostEnd,
    /// The clock every time here is measured from.
    started: Instant,
}

impl Link {
    /// Every phone's sticks now, the newest phone last. Asked for every frame, which is
    /// also when the room's news is heard.
    fn read(&mut self) -> Vec<(u64, Sticks)> {
        let now = self.started.elapsed();
        for heard in self.host.poll(now.as_secs_f64()) {
            match heard {
                Heard::Here(seat) => self.end.here(seat),
                Heard::Away(seat) => self.end.away(seat),
                Heard::Said(seat, body) => self.end.said(seat, &body, now),
            }
        }
        let sticks = |r: Reading| Sticks {
            left: Vec2::from(r.left),
            right: Vec2::from(r.right),
        };
        let all = self.end.read(now).into_iter();
        all.map(|r| (r.seat as u64, sticks(r))).collect()
    }

    /// Tells one phone, or every one in the room. Events are of the moment (a buzz), so one that cannot go now
    /// is dropped.
    fn send(&mut self, to: Option<u64>, event: &str) {
        if message::is_sendable_event(event) {
            for seat in (0..SEATS).filter(|s| to.is_none_or(|id| id == *s as u64)) {
                self.host.say(seat, event.as_bytes());
            }
        }
    }
}

/// Opens the phone link for this page, or `None` when the page has no site to relay through
/// (opened from a file) or no way to make a room code.
pub fn open() -> Option<PadLink> {
    let location = web_sys::window()?.location();
    let host = Host::open(&location.origin().ok()?)?;
    let path = location.pathname().ok()?;
    let folder = path.rfind('/').map_or("/", |end| &path[..=end]);
    let url = host.page(&format!("{folder}pad/"));
    let qr = QrCode::encode(&url).ok()?;
    let link = Rc::new(RefCell::new(Link {
        host,
        end: HostEnd::default(),
        started: Instant::now(),
    }));
    let reader = Rc::clone(&link);
    Some(PadLink {
        url,
        qr_size: qr.size,
        qr_dark: qr.dark,
        read: Box::new(move || reader.borrow_mut().read()),
        send: Box::new(move |to, event| link.borrow_mut().send(to, event)),
    })
}
