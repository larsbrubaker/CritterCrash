//! The game's end of the phone link when the game runs in a browser: which phones are there, and
//! what their sticks are.
//!
//! A game in a browser cannot serve the controller page itself, so the Great Friends Games site
//! relays between the two (the engine's `gfg-pad`, which has the room, its code and the socket).
//! Each phone that scans the code gets a seat. The phone's stick messages and the game's events are
//! the same ones as over the home network (`server`, `crate::message`).

use std::time::Duration;

use crate::message;
use crate::CONNECTED_WITHIN;

/// One phone's sticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub seat: usize,
    pub left: [f32; 2],
    pub right: [f32; 2],
}

/// The phones in the room and what they last sent. Times are the caller's own clock, as a duration
/// since any fixed moment.
#[derive(Clone, Debug, Default)]
pub struct HostEnd {
    /// In the order they came.
    pads: Vec<Pad>,
}

#[derive(Clone, Debug)]
struct Pad {
    seat: usize,
    sticks: message::Sticks,
    heard: Option<Duration>,
}

impl HostEnd {
    /// The phone in `seat` came: it is the newest.
    pub fn here(&mut self, seat: usize) {
        self.away(seat);
        self.pads.push(Pad {
            seat,
            sticks: message::Sticks::default(),
            heard: None,
        });
    }

    /// The phone in `seat` went.
    pub fn away(&mut self, seat: usize) {
        self.pads.retain(|p| p.seat != seat);
    }

    /// The phone in `seat` sent `body` at `now`.
    pub fn said(&mut self, seat: usize, body: &[u8], now: Duration) {
        let Some(sticks) = std::str::from_utf8(body).ok().and_then(message::parse) else {
            return;
        };
        if self.pads.iter().all(|p| p.seat != seat) {
            self.here(seat);
        }
        for pad in self.pads.iter_mut().filter(|p| p.seat == seat) {
            pad.sticks = sticks;
            pad.heard = Some(now);
        }
    }

    /// The sticks at `now` of every phone that has sent within [`CONNECTED_WITHIN`], the newest
    /// phone last.
    pub fn read(&self, now: Duration) -> Vec<Reading> {
        let fresh = |at: Duration| now.saturating_sub(at) <= CONNECTED_WITHIN;
        let there = self.pads.iter().filter(|p| p.heard.is_some_and(fresh));
        there
            .map(|p| Reading {
                seat: p.seat,
                left: p.sticks.0,
                right: p.sticks.1,
            })
            .collect()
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

    fn seats(end: &HostEnd, now: u64) -> Vec<usize> {
        end.read(ms(now)).iter().map(|r| r.seat).collect()
    }

    #[test]
    fn a_phone_counts_only_while_it_is_there_and_sending() {
        let mut end = HostEnd::default();
        assert!(seats(&end, 0).is_empty());
        end.here(0);
        assert!(seats(&end, 20).is_empty(), "nothing sent yet");
        end.said(0, STICKS, ms(100));
        let reading = end.read(ms(150))[0];
        assert_eq!(reading.left, [0.5, -0.25]);
        assert_eq!(reading.right, [-1.0, 1.0]);
        assert_eq!(seats(&end, 600), [0], "exactly at the limit");
        assert!(seats(&end, 601).is_empty(), "silent");
        end.said(0, STICKS, ms(700));
        assert_eq!(seats(&end, 710), [0], "sending again");
        end.away(0);
        assert!(seats(&end, 711).is_empty(), "gone");
    }

    #[test]
    fn each_phone_has_its_own_sticks_and_the_newest_is_last() {
        let mut end = HostEnd::default();
        end.here(1);
        end.said(1, STICKS, ms(100));
        end.here(0);
        end.said(0, OTHER, ms(110));
        end.said(1, STICKS, ms(120));
        assert_eq!(seats(&end, 130), [1, 0]);
        let both = end.read(ms(130));
        assert_eq!((both[0].left, both[1].left), ([0.5, -0.25], [0.0, 1.0]));
        end.here(1);
        assert_eq!(seats(&end, 140), [0], "back, and yet to send");
        end.said(1, OTHER, ms(150));
        assert_eq!(seats(&end, 160), [0, 1], "the newest now");
    }

    #[test]
    fn junk_changes_nothing() {
        let mut end = HostEnd::default();
        end.said(3, b"trick:SLAM", ms(1));
        end.said(3, &[255, 0], ms(1));
        assert!(seats(&end, 2).is_empty());
        end.said(0, STICKS, ms(3));
        assert_eq!(seats(&end, 4), [0]);
    }

    #[test]
    fn a_message_fits_the_relay() {
        let longest = r#"{"l":[-1.000,-1.000],"r":[-1.000,-1.000]}"#;
        assert!(longest.len() <= 64 && message::MAX_EVENT_LEN <= 64);
    }
}
