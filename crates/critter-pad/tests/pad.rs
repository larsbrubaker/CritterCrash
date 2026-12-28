//! critter-pad end to end: serves the page, reads sticks over a real WebSocket, lets go when the
//! phone leaves, ignores junk, clamps, sends the game's events to every page, and encodes its QR
//! code.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use critter_pad::message::MAX_EVENT_LEN;
use critter_pad::{PadServer, PadState, QrCode, CONNECTED_WITHIN, PAGE};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

type Client = WebSocket<MaybeTlsStream<TcpStream>>;

fn connect(pad: &PadServer) -> Client {
    let url = format!("{}ws", pad.local_url().replacen("http://", "ws://", 1));
    let (client, _) = tungstenite::connect(url).expect("the pad accepts a WebSocket");
    client
}

/// Polls `state()` until `want` holds or two seconds pass, and returns the last state.
fn wait_for(pad: &PadServer, want: impl Fn(&PadState) -> bool) -> PadState {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let state = pad.state();
        if want(&state) || Instant::now() > deadline {
            return state;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Polls until `want` holds or two seconds pass, and says whether it came to hold.
fn eventually(want: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !want() {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// The next text message the server sends `client`, waiting at most two seconds.
fn next_text(client: &mut Client) -> Option<String> {
    if let MaybeTlsStream::Plain(stream) = client.get_ref() {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
    }
    loop {
        match client.read() {
            Ok(Message::Text(text)) => return Some(text.as_str().to_string()),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

#[test]
fn serves_the_controller_page() {
    let pad = PadServer::start(0).unwrap();
    assert_ne!(pad.port(), 0);
    let mut stream = TcpStream::connect(("127.0.0.1", pad.port())).unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(
        response.starts_with("HTTP/1.1 200 OK\r\n"),
        "{response:.80}"
    );
    assert!(response.contains("text/html"));
    assert!(response.contains("<canvas"));
    assert!(
        response.contains("pointerdown"),
        "the page carries the stick code"
    );
    assert!(response.contains("\"/ws\""), "the page streams to /ws");
    assert!(
        !response.contains("https://") && !response.contains("http://"),
        "the page loads nothing from outside"
    );
    let body = response.split_once("\r\n\r\n").unwrap().1;
    assert_eq!(body, PAGE, "the whole page arrives");
}

#[test]
fn the_page_serves_the_web_too() {
    // One file for both: with a room in its address it talks to the site's relay, and without
    // one to the server that served it.
    assert!(PAGE.contains("\"/api/pads/\""), "the relay's path");
    assert!(PAGE.contains("role=pad"));
    assert!(PAGE.contains("navigator.vibrate") && PAGE.contains("wakeLock"));
}

#[test]
fn counts_its_pages() {
    let pad = PadServer::start(0).unwrap();
    assert_eq!(pad.pages(), 0);
    let first = connect(&pad);
    let mut second = connect(&pad);
    assert!(eventually(|| pad.pages() == 2));
    second.close(None).unwrap();
    while second.read().is_ok() {}
    assert!(eventually(|| pad.pages() == 1));
    drop(first);
    assert!(eventually(|| pad.pages() == 0));
}

#[test]
fn tells_every_page_what_happened() {
    let pad = PadServer::start(0).unwrap();
    pad.send("goal"); // nobody to hear it: nothing happens
    let mut first = connect(&pad);
    let mut second = connect(&pad);
    assert!(eventually(|| pad.pages() == 2));
    let events = ["trick:SLIDE STOP", "hit:0.42", "smash", "goal"];
    for event in events {
        pad.send(event);
    }
    for client in [&mut first, &mut second] {
        for event in events {
            assert_eq!(next_text(client).as_deref(), Some(event));
        }
    }
    // The sticks still come the other way on the same socket.
    second
        .send(Message::text(r#"{"l":[0.5,0],"r":[0,0.5]}"#))
        .unwrap();
    assert_eq!(wait_for(&pad, |s| s.connected).left, [0.5, 0.0]);
}

#[test]
fn an_event_arrives_quickly() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    assert!(eventually(|| pad.pages() == 1));
    let sent = Instant::now();
    pad.send("trick:SLAM");
    assert_eq!(next_text(&mut client).as_deref(), Some("trick:SLAM"));
    assert!(
        sent.elapsed() < Duration::from_millis(100),
        "a buzz must feel instant: {:?}",
        sent.elapsed()
    );
}

#[test]
fn drops_events_no_page_may_be_sent() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    assert!(eventually(|| pad.pages() == 1));
    pad.send("");
    pad.send(&"x".repeat(MAX_EVENT_LEN + 1));
    pad.send("two\nlines");
    pad.send("smash");
    assert_eq!(next_text(&mut client).as_deref(), Some("smash"));
}

#[test]
fn answers_other_paths_with_404() {
    let pad = PadServer::start(0).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", pad.port())).unwrap();
    stream
        .write_all(b"GET /nothing HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 404"), "{response:.80}");
}

#[test]
fn addresses_point_at_the_port() {
    let pad = PadServer::start(0).unwrap();
    let port = pad.port();
    assert_eq!(pad.local_url(), format!("http://127.0.0.1:{port}/"));
    let url = pad.url();
    assert!(
        url.starts_with("http://") && url.ends_with(&format!(":{port}/")),
        "{url}"
    );
    let qr = pad.qr();
    assert_eq!(qr, QrCode::encode(&url).unwrap());
}

#[test]
fn reads_the_sticks_the_phone_sends() {
    let pad = PadServer::start(0).unwrap();
    assert!(!pad.state().connected);
    let mut client = connect(&pad);
    client
        .send(Message::text(r#"{"l":[0.25,-0.5],"r":[1,0.75]}"#))
        .unwrap();
    let state = wait_for(&pad, |s| s.connected);
    assert!(state.connected);
    assert_eq!(state.left, [0.25, -0.5]);
    assert_eq!(state.right, [1.0, 0.75]);
    assert!(state.since_last <= CONNECTED_WITHIN);
}

#[test]
fn lets_go_when_the_phone_leaves() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    client
        .send(Message::text(r#"{"l":[0.5,0.5],"r":[0.5,0.5]}"#))
        .unwrap();
    assert!(wait_for(&pad, |s| s.connected).connected);
    client.close(None).unwrap();
    // Let the close handshake finish so the server sees it.
    while client.read().is_ok() {}
    drop(client);
    let state = wait_for(&pad, |s| !s.connected);
    assert!(!state.connected);
    assert_eq!(state.left, [0.0, 0.0]);
    assert_eq!(state.right, [0.0, 0.0]);
}

#[test]
fn goes_quiet_when_the_phone_stops_sending() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    client
        .send(Message::text(r#"{"l":[0.5,0.5],"r":[0.5,0.5]}"#))
        .unwrap();
    assert!(wait_for(&pad, |s| s.connected).connected);
    // Still open, but silent past the timeout.
    std::thread::sleep(CONNECTED_WITHIN + Duration::from_millis(50));
    let state = pad.state();
    assert!(!state.connected);
    assert_eq!(state.left, [0.0, 0.0]);
    assert!(state.since_last > CONNECTED_WITHIN);
}

#[test]
fn the_latest_phone_drives() {
    let pad = PadServer::start(0).unwrap();
    let mut first = connect(&pad);
    first
        .send(Message::text(r#"{"l":[0.1,0],"r":[0,0]}"#))
        .unwrap();
    assert!(wait_for(&pad, |s| s.left[0] == 0.1).connected);
    let mut second = connect(&pad);
    second
        .send(Message::text(r#"{"l":[0.2,0],"r":[0,0]}"#))
        .unwrap();
    assert_eq!(wait_for(&pad, |s| s.left[0] == 0.2).left[0], 0.2);
    first
        .send(Message::text(r#"{"l":[0.9,0],"r":[0,0]}"#))
        .unwrap();
    second
        .send(Message::text(r#"{"l":[0.3,0],"r":[0,0]}"#))
        .unwrap();
    assert_eq!(wait_for(&pad, |s| s.left[0] == 0.3).left[0], 0.3);
    assert_eq!(pad.state().left[0], 0.3, "the older phone no longer drives");
}

#[test]
fn ignores_malformed_messages() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    for junk in [
        "",
        "hello",
        "{",
        r#"{"l":[1],"r":[2]}"#,
        r#"{"l":[NaN,0],"r":[0,0]}"#,
    ] {
        client.send(Message::text(junk)).unwrap();
    }
    client.send(Message::binary(vec![0xff, 0, 1])).unwrap();
    client
        .send(Message::text(r#"{"l":[-0.125,0.5],"r":[0,-1]}"#))
        .unwrap();
    let state = wait_for(&pad, |s| s.connected);
    assert!(state.connected, "the server survived the junk");
    assert_eq!(state.left, [-0.125, 0.5]);
    assert_eq!(state.right, [0.0, -1.0]);
}

#[test]
fn clamps_out_of_range_values() {
    let pad = PadServer::start(0).unwrap();
    let mut client = connect(&pad);
    client
        .send(Message::text(r#"{"l":[3,-7.5],"r":[-1.001,2]}"#))
        .unwrap();
    let state = wait_for(&pad, |s| s.connected);
    assert_eq!(state.left, [1.0, -1.0]);
    assert_eq!(state.right, [-1.0, 1.0]);
}

#[test]
fn encodes_a_qr_code() {
    let qr = QrCode::encode("http://192.168.1.23:47123/").unwrap();
    assert!(
        qr.size >= 21 && (qr.size - 21).is_multiple_of(4),
        "size {}",
        qr.size
    );
    assert_eq!(qr.dark.len(), qr.size * qr.size);
    assert!(qr.dark.iter().any(|&d| d) && qr.dark.iter().any(|&d| !d));
    // The finder pattern's corner is dark.
    assert!(qr.is_dark(0, 0) && qr.is_dark(qr.size - 1, 0) && qr.is_dark(0, qr.size - 1));
}

#[test]
fn stops_when_dropped() {
    let pad = PadServer::start(0).unwrap();
    let port = pad.port();
    let _client = connect(&pad);
    let started = Instant::now();
    drop(pad);
    assert!(started.elapsed() < Duration::from_secs(1), "drop is prompt");
    assert!(
        TcpStream::connect(("127.0.0.1", port)).is_err(),
        "the port is closed"
    );
}
