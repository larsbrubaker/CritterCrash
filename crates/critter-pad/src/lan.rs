//! The controller over the home network: the server a desktop game starts, its addresses, the
//! sticks it has read and the events it sends back. Desktop only (it binds a TCP port).

use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::server::{self, Shared};
use crate::{message, QrCode, CONNECTED_WITHIN};

/// The sticks as the phone last sent them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadState {
    /// The left stick `[x, y]`, each −1..1: x right positive, y up (forward) positive.
    pub left: [f32; 2],
    /// The right stick `[x, y]`, as `left`.
    pub right: [f32; 2],
    /// A page is connected and has sent within [`CONNECTED_WITHIN`]. When false, both sticks
    /// read zero.
    pub connected: bool,
    /// Time since the newest page last sent; `Duration::MAX` when no page is connected.
    pub since_last: Duration,
}

/// The running controller server. Drop it to stop it.
pub struct PadServer {
    port: u16,
    lan_ip: Ipv4Addr,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl PadServer {
    /// Binds `port` on every interface (0 picks a free one) and starts serving.
    pub fn start(port: u16) -> Result<PadServer, String> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
            .map_err(|e| format!("critter-pad cannot bind port {port}: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("critter-pad cannot poll its listener: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let accept_thread = {
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("critter-pad".into())
                .spawn(move || server::accept_loop(listener, shared, stop))
                .map_err(|e| format!("critter-pad cannot start its thread: {e}"))?
        };
        Ok(PadServer {
            port,
            lan_ip: lan_ipv4().unwrap_or(Ipv4Addr::LOCALHOST),
            shared,
            stop,
            accept_thread: Some(accept_thread),
        })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The address a phone on the same network opens: `http://<lan-ip>:<port>/`. Falls back to
    /// 127.0.0.1 when no LAN address could be found.
    pub fn url(&self) -> String {
        format!("http://{}:{}/", self.lan_ip, self.port)
    }

    /// The same page on this machine: `http://127.0.0.1:<port>/`.
    pub fn local_url(&self) -> String {
        format!("http://{}:{}/", Ipv4Addr::LOCALHOST, self.port)
    }

    /// A QR code of [`PadServer::url`].
    pub fn qr(&self) -> QrCode {
        // A URL of at most ~30 characters always fits a QR code; an empty code is the fallback
        // only if that ever stops being true.
        QrCode::encode(&self.url()).unwrap_or(QrCode {
            size: 0,
            dark: Vec::new(),
        })
    }

    /// Every page that has sent within [`CONNECTED_WITHIN`]: its number and its sticks, the newest
    /// page last.
    pub fn pads(&self) -> Vec<(u64, message::Sticks)> {
        let shared = server::lock(&self.shared);
        let fresh = |at: Instant| at.elapsed() <= CONNECTED_WITHIN;
        let there = shared.pages.iter().filter(|p| p.heard.is_some_and(fresh));
        there.map(|p| (p.id, p.sticks)).collect()
    }

    /// The newest page's sticks. When no page is connected (or it has been silent longer than
    /// [`CONNECTED_WITHIN`]), `connected` is false and the sticks read zero.
    pub fn state(&self) -> PadState {
        let shared = server::lock(&self.shared);
        let newest = shared.pages.last();
        let since_last = newest.and_then(|p| p.heard).map(|at| at.elapsed());
        match (newest, since_last) {
            (Some(page), Some(since)) if since <= CONNECTED_WITHIN => PadState {
                left: page.sticks.0,
                right: page.sticks.1,
                connected: true,
                since_last: since,
            },
            _ => PadState {
                left: [0.0; 2],
                right: [0.0; 2],
                connected: false,
                since_last: since_last.unwrap_or(Duration::MAX),
            },
        }
    }

    /// How many controller pages have a WebSocket open now.
    pub fn pages(&self) -> usize {
        server::lock(&self.shared).pages.len()
    }

    /// Tells every open controller page that something happened in the game (see `message`:
    /// `trick:SLAM`, `hit:0.40`, `smash`, `goal`). It returns at once: each page's own thread
    /// writes the event within a few milliseconds. An event no page may be sent
    /// ([`message::is_sendable_event`]) is dropped, as is one for a page that has stopped
    /// reading.
    pub fn send(&self, event: &str) {
        self.send_to(None, event);
    }

    /// The same for one page (`pads`), or every one.
    pub fn send_to(&self, page: Option<u64>, event: &str) {
        if message::is_sendable_event(event) {
            server::lock(&self.shared).queue_event(page, event);
        }
    }
}

impl Drop for PadServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.accept_thread.take() {
            let _ = thread.join();
        }
    }
}

/// This machine's LAN IPv4: the source address the OS would route a datagram from. `connect` on
/// a UDP socket sends nothing; it only picks the route.
fn lan_ipv4() -> Option<Ipv4Addr> {
    let probes: [SocketAddr; 2] = [
        (Ipv4Addr::new(192, 168, 0, 1), 9).into(),
        (Ipv4Addr::new(8, 8, 8, 8), 53).into(),
    ];
    probes.iter().find_map(|probe| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect(probe).ok()?;
        match socket.local_addr().ok()? {
            SocketAddr::V4(addr) if !addr.ip().is_unspecified() && !addr.ip().is_loopback() => {
                Some(*addr.ip())
            }
            _ => None,
        }
    })
}
