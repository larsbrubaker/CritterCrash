//! spider-pad: a phone as a two-stick controller for a desktop game, over the home network.
//!
//! [`PadServer::start`] serves a controller page over plain HTTP on every interface; the player
//! opens [`PadServer::url`] on a phone on the same network (or scans [`PadServer::qr`]), and the
//! page streams both sticks back over a WebSocket at `/ws`. [`PadServer::state`] reads the
//! latest. Dropping the server stops it and all its threads.
//!
//! The message: one WebSocket text message per update, `{"l":[x,y],"r":[x,y]}`, each number in
//! −1..1 with 3 decimals, x right and y up (forward) positive. The page sends about 60 a second
//! while either stick is off centre, one when both return to centre, and a 4 Hz heartbeat
//! otherwise. Malformed messages are ignored; numbers out of range are clamped.
//!
//! Desktop only: it binds a TCP port. No async runtime: `std::net` plus synchronous
//! `tungstenite` on background threads.

mod message;
mod server;

use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use server::Shared;

/// How recently the phone must have sent for the pad to count as connected.
pub const CONNECTED_WITHIN: Duration = Duration::from_millis(500);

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
    /// Time since the driving page last sent; `Duration::MAX` when no page is connected.
    pub since_last: Duration,
}

/// A QR code as modules: `size` × `size`, row-major from the top-left, `true` for dark.
/// It has no quiet zone: leave four modules of light around it when drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode {
    /// Modules per side: 21 + 4 × (version − 1).
    pub size: usize,
    /// `size * size` modules; `dark[y * size + x]`.
    pub dark: Vec<bool>,
}

impl QrCode {
    /// Encodes `text` (medium error correction), or an error when it is too long for a QR code.
    pub fn encode(text: &str) -> Result<QrCode, String> {
        let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium)
            .map_err(|e| format!("cannot encode a QR code: {e:?}"))?;
        let size = usize::try_from(code.size()).map_err(|e| e.to_string())?;
        let side = code.size();
        let dark = (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .map(|(x, y)| code.get_module(x, y))
            .collect();
        Ok(QrCode { size, dark })
    }

    /// Whether the module at column `x`, row `y` is dark; light outside the code.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.dark[y * self.size + x]
    }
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
            .map_err(|e| format!("spider-pad cannot bind port {port}: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("spider-pad cannot poll its listener: {e}"))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let accept_thread = {
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("spider-pad".into())
                .spawn(move || server::accept_loop(listener, shared, stop))
                .map_err(|e| format!("spider-pad cannot start its thread: {e}"))?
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

    /// The latest sticks. When no page is connected (or it has been silent longer than
    /// [`CONNECTED_WITHIN`]), `connected` is false and the sticks read zero.
    pub fn state(&self) -> PadState {
        let shared = server::lock(&self.shared);
        let since_last = shared.last_message.map(|at| at.elapsed());
        match since_last {
            Some(since) if since <= CONNECTED_WITHIN => PadState {
                left: shared.left,
                right: shared.right,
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
