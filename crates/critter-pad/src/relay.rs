//! The game's end of the phone link when the game runs in a browser: which phone drives, and
//! what its sticks are.
//!
//! A game in a browser cannot serve the controller page itself, so the Great Friends Games site
//! relays between the two (the engine's `gfg-pad`, which has the room, its code and the socket).
//! Each phone that scans the code gets a seat. The newest one drives, as over the home network
//! (`server`). The phone's stick messages and the game's events are the same ones too
//! (`crate::message`).

use std::time::Duration;

use crate::message;
use crate::CONNECTED_WITHIN;

/// The sticks as the game reads them through the relay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// A phone drives and has sent within [`CONNECTED_WITHIN`]. When false, both sticks read zero.
    pub connected: bool,
}

/// Who drives and what they last sent. Times are the caller's own clock, as a duration since any
/// fixed moment.
#[derive(Clone, Debug, Default)]
pub struct HostEnd {
    driver: Option<usize>,
    sticks: message::Sticks,
    heard: Option<Duration>,
}

impl HostEnd {
    /// The phone in `seat` came: it drives.
    pub fn here(&mut self, seat: usize) {
        *self = HostEnd {
            driver: Some(seat),
            ..HostEnd::default()
        };
    }

    /// The phone in `seat` went. Whoever is left and next moves a stick drives.
    pub fn away(&mut self, seat: usize) {
        if self.driver == Some(seat) {
            *self = HostEnd::default();
        }
    }

    /// The phone in `seat` sent `body` at `now`.
    pub fn said(&mut self, seat: usize, body: &[u8], now: Duration) {
        let sticks = std::str::from_utf8(body).ok().and_then(message::parse);
        if let Some(sticks) = sticks.filter(|_| *self.driver.get_or_insert(seat) == seat) {
            self.sticks = sticks;
            self.heard = Some(now);
        }
    }

    /// The sticks at `now`.
    pub fn read(&self, now: Duration) -> Reading {
        let fresh = |at: Duration| now.saturating_sub(at) <= CONNECTED_WITHIN;
        if !self.heard.is_some_and(fresh) {
            return Reading::default();
        }
        let (left, right) = self.sticks;
        Reading {
            left,
            right,
            connected: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICKS: &[u8] = br#"{"l":[0.5,-0.25],"r":[-1,1]}"#;
    const OTHER: &[u8] = br#"{"l":[0,1],"r":[0,1]}"#;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn connected_only_while_a_phone_is_there_and_sending() {
        let mut end = HostEnd::default();
        assert!(!end.read(ms(0)).connected);
        end.here(0);
        assert!(!end.read(ms(20)).connected, "nothing sent yet");
        end.said(0, STICKS, ms(100));
        let reading = end.read(ms(150));
        assert!(reading.connected);
        assert_eq!(reading.left, [0.5, -0.25]);
        assert_eq!(reading.right, [-1.0, 1.0]);
        assert!(end.read(ms(600)).connected, "exactly at the limit");
        assert_eq!(end.read(ms(601)), Reading::default(), "silent");
        end.said(0, STICKS, ms(700));
        assert!(end.read(ms(710)).connected, "sending again");
        end.away(0);
        assert_eq!(end.read(ms(711)), Reading::default(), "gone");
    }

    #[test]
    fn the_newest_phone_drives_and_the_other_has_it_back() {
        let mut end = HostEnd::default();
        end.here(0);
        end.said(0, STICKS, ms(100));
        end.here(1);
        assert!(!end.read(ms(110)).connected, "let go as it changes hands");
        end.said(0, STICKS, ms(120));
        assert!(!end.read(ms(130)).connected, "the first one waits");
        end.said(1, OTHER, ms(140));
        assert_eq!(end.read(ms(150)).left, [0.0, 1.0]);
        end.away(0);
        assert!(
            end.read(ms(160)).connected,
            "the first one leaving is nothing"
        );
        end.away(1);
        end.said(0, STICKS, ms(170));
        assert_eq!(end.read(ms(180)).left, [0.5, -0.25]);
    }

    #[test]
    fn junk_changes_nothing() {
        let mut end = HostEnd::default();
        end.said(3, b"trick:SLAM", ms(1));
        end.said(3, &[255, 0], ms(1));
        assert!(!end.read(ms(2)).connected);
        end.said(0, STICKS, ms(3));
        assert!(end.read(ms(4)).connected);
    }

    #[test]
    fn a_message_fits_the_relay() {
        let longest = r#"{"l":[-1.000,-1.000],"r":[-1.000,-1.000]}"#;
        assert!(longest.len() <= 64 && message::MAX_EVENT_LEN <= 64);
    }
}
