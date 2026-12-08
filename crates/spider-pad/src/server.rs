//! The pad's HTTP and WebSocket server: one accept thread, one thread per connection. Each
//! connection and request is logged to stderr ("pad: ..."), so a phone that cannot connect shows
//! whether it reached the desktop at all.
//!
//! `GET /` answers with the controller page; `GET /ws` upgrades to a WebSocket the page streams
//! stick messages over (see `message`). The newest WebSocket connection drives: messages from an
//! older one are read and dropped. Events from the game go the other way, to every open page:
//! each connection has a short queue that its own thread empties between reads. Every thread
//! polls a shared stop flag, so dropping the `PadServer` ends them all.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tungstenite::{Message, WebSocket};

use crate::message;

/// The controller page, served at `/`. It is the web build's page too (obliterhex.com/lab/pad/),
/// kept as one file in web/: the page itself picks the relay or this server's `/ws`.
pub const PAGE: &str = include_str!("../../../web/lab/pad/index.html");

/// How often a waiting thread looks at the stop flag.
const POLL: Duration = Duration::from_millis(20);
/// How long a WebSocket read waits before the thread looks at its event queue and the stop
/// flag again. It is the longest an event waits to be written, and a buzz must feel instant.
const WS_READ_TIMEOUT: Duration = Duration::from_millis(5);
/// How long a write may take before the page counts as gone (a phone that left without closing).
const WS_WRITE_TIMEOUT: Duration = Duration::from_secs(1);
/// How many events may wait for one page; more are dropped, as the page is not keeping up.
const EVENT_QUEUE: usize = 32;
/// How long a client has to send its request head.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
/// The largest request head we read.
const MAX_HEAD: usize = 8 * 1024;

/// What the threads share: the latest sticks and who sent them.
#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) left: [f32; 2],
    pub(crate) right: [f32; 2],
    /// When the driving connection last sent a valid message; `None` once it has gone.
    pub(crate) last_message: Option<Instant>,
    /// The id of the newest WebSocket connection, the one that drives.
    driver: u64,
    next_id: u64,
    /// Every open WebSocket connection's id and the way into its event queue.
    pages: Vec<(u64, SyncSender<String>)>,
}

impl Shared {
    /// How many pages have a WebSocket open.
    pub(crate) fn pages(&self) -> usize {
        self.pages.len()
    }

    /// Queues `event` for every open page; a page whose queue is full misses it.
    pub(crate) fn queue_event(&self, event: &str) {
        for (_, queue) in &self.pages {
            let _ = queue.try_send(event.to_string());
        }
    }
}

pub(crate) fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    // A panicking connection thread must not take the pad down with it: the data is plain values.
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Accepts connections until `stop` is set, then waits for every connection thread to end.
pub(crate) fn accept_loop(
    listener: TcpListener,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
) {
    let mut workers: Vec<JoinHandle<()>> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, peer)) => {
                eprintln!("pad: connection from {peer}");
                let shared = Arc::clone(&shared);
                let stop = Arc::clone(&stop);
                workers.push(thread::spawn(move || serve(stream, &shared, &stop)));
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
            Err(_) => thread::sleep(POLL),
        }
        workers.retain(|worker| !worker.is_finished());
    }
    for worker in workers {
        let _ = worker.join();
    }
}

/// Serves one connection: the page, a WebSocket, or a 404.
fn serve(stream: TcpStream, shared: &Mutex<Shared>, stop: &AtomicBool) {
    // An accepted socket inherits the listener's non-blocking mode on some systems.
    if stream.set_nonblocking(false).is_err() || stream.set_nodelay(true).is_err() {
        return;
    }
    let Some(head) = peek_head(&stream, stop) else {
        eprintln!("pad: no readable request (an encrypted https attempt, or nothing sent)");
        return;
    };
    let path = request_path(&head);
    let first = head
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(80)
        .collect::<String>();
    eprintln!("pad: request {first:?}");
    match path.as_deref() {
        Some("/ws") => serve_socket(stream, shared, stop),
        Some("/") | Some("/index.html") => {
            respond(stream, "200 OK", "text/html; charset=utf-8", PAGE)
        }
        Some(_) => respond(
            stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            "not found\n",
        ),
        None => respond(
            stream,
            "400 Bad Request",
            "text/plain; charset=utf-8",
            "bad request\n",
        ),
    }
}

/// Peeks at the request head without consuming it, so a WebSocket handshake can still read it.
fn peek_head(stream: &TcpStream, stop: &AtomicBool) -> Option<String> {
    stream.set_read_timeout(Some(REQUEST_TIMEOUT)).ok()?;
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let mut buffer = vec![0u8; MAX_HEAD];
    loop {
        let seen = stream.peek(&mut buffer).ok()?;
        if seen == 0 {
            return None;
        }
        let text = String::from_utf8_lossy(&buffer[..seen]);
        if text.contains("\r\n\r\n") || seen == MAX_HEAD {
            return Some(text.into_owned());
        }
        if stop.load(Ordering::Relaxed) || Instant::now() > deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// The path of a `GET` request line, without its query, or `None` when it is not one.
fn request_path(head: &str) -> Option<String> {
    let mut parts = head.lines().next()?.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    Some(
        target
            .split(['?', '#'])
            .next()
            .unwrap_or(target)
            .to_string(),
    )
}

/// Reads off the request head and writes a complete response, then closes.
fn respond(mut stream: TcpStream, status: &str, content_type: &str, body: &str) {
    let mut head = [0u8; MAX_HEAD];
    let _ = read_head(&mut stream, &mut head);
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// Consumes the request head (up to its blank line) so closing does not reset the connection.
fn read_head(stream: &mut TcpStream, buffer: &mut [u8]) -> std::io::Result<()> {
    let mut filled = 0;
    while filled < buffer.len() {
        let read = stream.read(&mut buffer[filled..filled + 1])?;
        if read == 0 {
            break;
        }
        filled += read;
        if buffer[..filled].ends_with(b"\r\n\r\n") {
            break;
        }
    }
    Ok(())
}

/// Runs one WebSocket: takes the drive, applies its messages while it is the driver.
fn serve_socket(stream: TcpStream, shared: &Mutex<Shared>, stop: &AtomicBool) {
    let Ok(mut socket) = tungstenite::accept(stream) else {
        eprintln!("pad: the WebSocket handshake failed");
        return;
    };
    eprintln!("pad: a controller connected");
    let stream = socket.get_ref();
    if stream.set_read_timeout(Some(WS_READ_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(WS_WRITE_TIMEOUT)).is_err()
    {
        return;
    }
    let (queue, events) = mpsc::sync_channel(EVENT_QUEUE);
    let id = {
        let mut state = lock(shared);
        state.next_id += 1;
        state.driver = state.next_id;
        let id = state.driver;
        state.pages.push((id, queue));
        id
    };
    run_socket(&mut socket, id, &events, shared, stop);
    let _ = socket.close(None);
    let _ = socket.flush();
    let mut state = lock(shared);
    state.pages.retain(|(page, _)| *page != id);
    if state.driver == id {
        // The driving phone has gone: the sticks let go at once.
        state.left = [0.0; 2];
        state.right = [0.0; 2];
        state.last_message = None;
    }
}

/// Reads the page's stick messages and writes it the game's events, until either end stops.
fn run_socket(
    socket: &mut WebSocket<TcpStream>,
    id: u64,
    events: &Receiver<String>,
    shared: &Mutex<Shared>,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::Relaxed) {
        match socket.read() {
            Ok(Message::Text(text)) => {
                if let Some((left, right)) = message::parse(text.as_str()) {
                    let mut state = lock(shared);
                    if state.driver == id {
                        state.left = left;
                        state.right = right;
                        state.last_message = Some(Instant::now());
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            // Pings are answered by tungstenite on the next write or flush; other frames carry nothing.
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        for event in events.try_iter() {
            if socket.write(Message::text(event)).is_err() {
                return;
            }
        }
        // A flush that fails or times out means the page has gone (a phone that left without
        // closing): stop, so its queue goes too.
        if socket.flush().is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::request_path;

    #[test]
    fn reads_the_path_of_a_get() {
        assert_eq!(
            request_path("GET /ws HTTP/1.1\r\n\r\n").as_deref(),
            Some("/ws")
        );
        assert_eq!(
            request_path("GET /?a=1 HTTP/1.1\r\n\r\n").as_deref(),
            Some("/")
        );
        assert_eq!(request_path("POST / HTTP/1.1\r\n\r\n"), None);
        assert_eq!(request_path(""), None);
    }
}
