//! The web relay as the game sees it: room codes, the addresses of a room, and the game's end
//! of the conversation. Builds for the desktop and the browser alike, so it is tested natively;
//! the browser shell (spider-lab-web) adds only the socket.
//!
//! A game in a browser cannot serve the controller page itself, so a relay on the game's own
//! site (web/worker/relay.mjs, a Cloudflare Worker) joins the two: the game opens
//! `wss://<host>/pad/ws/<room>?role=host`, the phone opens the page at
//! `https://<host>/lab/pad/?r=<room>`, which opens `wss://<host>/pad/ws/<room>?role=pad`.
//! The phone's stick messages reach the game, the game's events reach the phone
//! (`crate::message` has both), and the relay tells the game `{"pad":true}` when a phone is in
//! the room and `{"pad":false}` when the last one has left.
//!
//! A room is its code: eight characters from a 32-character alphabet (40 bits), made by the game
//! from the browser's cryptographic random numbers, so a stranger cannot guess a room in use.

use std::time::Duration;

use crate::message::{self, Sticks};
use crate::CONNECTED_WITHIN;

/// The characters of a room code: capitals and digits without I, O, 0 and 1, which read alike.
pub const ROOM_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// How many characters a new room code has.
pub const ROOM_LEN: usize = 8;

/// The shortest and longest room code the relay accepts.
pub const ROOM_LEN_RANGE: std::ops::RangeInclusive<usize> = 6..=12;

/// A room code from eight random bytes, five bits of each. The bytes must come from a
/// cryptographic source: the code is all that keeps a stranger out of the room.
pub fn room_code(random: &[u8; ROOM_LEN]) -> String {
    random
        .iter()
        .map(|byte| char::from(ROOM_ALPHABET[usize::from(byte & 31)]))
        .collect()
}

/// Whether `text` is a room code the relay accepts.
pub fn is_room_code(text: &str) -> bool {
    ROOM_LEN_RANGE.contains(&text.len()) && text.bytes().all(|b| ROOM_ALPHABET.contains(&b))
}

/// The controller page for `room` on the site at `origin` (`https://obliterhex.com`): what the
/// QR code holds.
pub fn pad_page_url(origin: &str, room: &str) -> String {
    format!("{}/lab/pad/?r={room}", origin.trim_end_matches('/'))
}

/// The game's WebSocket address for `room` on the site at `origin`: `wss://` for an `https://`
/// site, `ws://` for an `http://` one (a local test), `None` for anything else.
pub fn host_socket_url(origin: &str, room: &str) -> Option<String> {
    let origin = origin.trim_end_matches('/');
    let address = match origin.strip_prefix("https://") {
        Some(host) => format!("wss://{host}"),
        None => format!("ws://{}", origin.strip_prefix("http://")?),
    };
    Some(format!("{address}/pad/ws/{room}?role=host"))
}

/// How long to wait before the `attempt`-th try (from 1) at reopening a lost socket: a quarter
/// second, doubling to at most five seconds.
pub fn retry_delay(attempt: u32) -> Duration {
    let doublings = attempt.saturating_sub(1).min(5);
    Duration::from_millis((250u64 << doublings).min(5000))
}

/// What the relay sends the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FromRelay {
    /// The phone's sticks.
    Sticks(Sticks),
    /// Whether any phone is in the room.
    Pad(bool),
}

/// Parses one message from the relay, or `None` when it is neither kind.
pub fn parse_from_relay(text: &str) -> Option<FromRelay> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    match compact.as_str() {
        r#"{"pad":true}"# => Some(FromRelay::Pad(true)),
        r#"{"pad":false}"# => Some(FromRelay::Pad(false)),
        other => message::parse(other).map(FromRelay::Sticks),
    }
}

/// The sticks as the game reads them through the relay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// A phone is in the room and has sent within [`CONNECTED_WITHIN`]. When false, both sticks
    /// read zero.
    pub connected: bool,
}

/// The game's end of a room: it is fed what the relay sends and answers what the sticks are.
/// Times are the caller's own clock, as a duration since any fixed moment.
#[derive(Clone, Debug, Default)]
pub struct HostEnd {
    left: [f32; 2],
    right: [f32; 2],
    pad_present: bool,
    last_sticks: Option<Duration>,
}

impl HostEnd {
    pub fn new() -> HostEnd {
        HostEnd::default()
    }

    /// Takes one text message from the relay, received at `now`.
    pub fn on_message(&mut self, text: &str, now: Duration) {
        match parse_from_relay(text) {
            Some(FromRelay::Sticks((left, right))) => {
                self.left = left;
                self.right = right;
                // Sticks can only come from a phone, so one is there even if its join was missed.
                self.pad_present = true;
                self.last_sticks = Some(now);
            }
            Some(FromRelay::Pad(true)) => self.pad_present = true,
            Some(FromRelay::Pad(false)) => self.let_go(),
            None => {}
        }
    }

    /// The socket to the relay closed: whatever phone there was can no longer be heard.
    pub fn on_closed(&mut self) {
        self.let_go();
    }

    /// Whether a phone is in the room, as far as the relay has said.
    pub fn pad_present(&self) -> bool {
        self.pad_present
    }

    /// The sticks at `now`.
    pub fn read(&self, now: Duration) -> Reading {
        let fresh = self
            .last_sticks
            .is_some_and(|at| now.saturating_sub(at) <= CONNECTED_WITHIN);
        if self.pad_present && fresh {
            Reading {
                left: self.left,
                right: self.right,
                connected: true,
            }
        } else {
            Reading {
                left: [0.0; 2],
                right: [0.0; 2],
                connected: false,
            }
        }
    }

    fn let_go(&mut self) {
        *self = HostEnd::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICKS: &str = r#"{"l":[0.5,-0.25],"r":[-1,1]}"#;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn room_codes_use_the_alphabet_and_every_bit_given() {
        assert_eq!(room_code(&[0; 8]), "AAAAAAAA");
        assert_eq!(room_code(&[31; 8]), "99999999");
        // Only the low five bits of a byte count, so no character is likelier than another.
        assert_eq!(room_code(&[0, 1, 2, 31, 32, 33, 255, 8]), "ABC9AB9J");
        let mut letters: Vec<u8> = ROOM_ALPHABET.to_vec();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), 32, "32 different characters");
        for confusable in b"IO01" {
            assert!(!ROOM_ALPHABET.contains(confusable));
        }
    }

    #[test]
    fn knows_a_room_code_from_anything_else() {
        assert!(is_room_code(&room_code(&[7, 99, 250, 3, 64, 18, 200, 31])));
        assert!(is_room_code("ABCDEF"));
        assert!(is_room_code("ABCDEFGHJKLM"));
        for bad in [
            "",
            "ABCDE",
            "ABCDEFGHJKLMN",
            "abcdefgh",
            "ABCD/FGH",
            "ABCDEFG0",
            "ABCDEFGI",
            "ÀBCDEFGH",
        ] {
            assert!(!is_room_code(bad), "{bad:?}");
        }
    }

    #[test]
    fn builds_a_rooms_addresses() {
        assert_eq!(
            pad_page_url("https://obliterhex.com", "ABCDEFGH"),
            "https://obliterhex.com/lab/pad/?r=ABCDEFGH"
        );
        assert_eq!(
            host_socket_url("https://obliterhex.com", "ABCDEFGH").as_deref(),
            Some("wss://obliterhex.com/pad/ws/ABCDEFGH?role=host")
        );
        assert_eq!(
            host_socket_url("http://localhost:8787/", "ABCDEFGH").as_deref(),
            Some("ws://localhost:8787/pad/ws/ABCDEFGH?role=host")
        );
        assert_eq!(host_socket_url("file://", "ABCDEFGH"), None);
    }

    #[test]
    fn the_page_address_fits_a_small_qr_code() {
        let url = pad_page_url("https://obliterhex.com", &room_code(&[9; 8]));
        let qr = crate::QrCode::encode(&url).unwrap();
        assert!(qr.size <= 33, "{} modules a side", qr.size);
    }

    #[test]
    fn waits_longer_between_tries_up_to_five_seconds() {
        let delays: Vec<u64> = (1..=8).map(|n| retry_delay(n).as_millis() as u64).collect();
        assert_eq!(delays, [250, 500, 1000, 2000, 4000, 5000, 5000, 5000]);
        assert_eq!(retry_delay(0), ms(250));
        assert_eq!(retry_delay(u32::MAX), ms(5000));
    }

    #[test]
    fn reads_what_the_relay_sends() {
        assert_eq!(
            parse_from_relay(r#"{"pad":true}"#),
            Some(FromRelay::Pad(true))
        );
        assert_eq!(
            parse_from_relay(r#" { "pad" : false } "#),
            Some(FromRelay::Pad(false))
        );
        assert_eq!(
            parse_from_relay(STICKS),
            Some(FromRelay::Sticks(([0.5, -0.25], [-1.0, 1.0])))
        );
        for other in ["", "trick:SLAM", r#"{"pad":1}"#, r#"{"host":true}"#] {
            assert_eq!(parse_from_relay(other), None, "{other:?}");
        }
    }

    #[test]
    fn connected_only_while_a_phone_is_there_and_sending() {
        let mut end = HostEnd::new();
        assert!(!end.read(ms(0)).connected);
        end.on_message(r#"{"pad":true}"#, ms(10));
        assert!(end.pad_present());
        assert!(
            !end.read(ms(20)).connected,
            "in the room but nothing sent yet"
        );
        end.on_message(STICKS, ms(100));
        let reading = end.read(ms(150));
        assert!(reading.connected);
        assert_eq!(reading.left, [0.5, -0.25]);
        assert_eq!(reading.right, [-1.0, 1.0]);
        assert!(end.read(ms(600)).connected, "exactly at the limit");
        let stale = end.read(ms(601));
        assert!(!stale.connected);
        assert_eq!((stale.left, stale.right), ([0.0; 2], [0.0; 2]));
        end.on_message(STICKS, ms(700));
        assert!(end.read(ms(710)).connected, "sending again");
    }

    #[test]
    fn lets_go_when_the_phone_or_the_socket_leaves() {
        let mut end = HostEnd::new();
        end.on_message(STICKS, ms(100));
        assert!(end.read(ms(110)).connected, "sticks alone show a phone");
        end.on_message(r#"{"pad":false}"#, ms(120));
        assert!(!end.pad_present());
        assert_eq!(
            end.read(ms(121)),
            Reading {
                left: [0.0; 2],
                right: [0.0; 2],
                connected: false
            }
        );
        end.on_message(STICKS, ms(200));
        end.on_closed();
        assert!(!end.read(ms(201)).connected);
        end.on_message("junk", ms(300));
        assert!(!end.read(ms(301)).connected, "junk changes nothing");
    }
}
