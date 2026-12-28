//! Who has which critter in a brawl: whoever is at this screen (the keys, or thumbs on the glass)
//! and every phone that scanned the code. The first to come has the first critter, and so on; the
//! computer plays what is left.
//!
//! A phone that goes quiet for a moment (a call, a lift) keeps its seat for `AWAY` seconds. Whoever
//! is at the screen keeps theirs for `IDLE` after last touching it, so somebody who only started
//! the game and then took up a phone is not left standing there as a second player.

/// The most who can play.
pub const SEATS: usize = crate::brawl::MOST;
const AWAY: f32 = 5.0;
const IDLE: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// At this screen.
    Here,
    /// A phone, by the number its link knows it by.
    Phone(u64),
}

#[derive(Clone, Debug)]
pub struct Seats {
    /// Who has each, and when they were last there.
    held: [Option<(Who, f32)>; SEATS],
}

impl Default for Seats {
    /// One player at this screen, who has not touched anything yet.
    fn default() -> Seats {
        let mut held = [None; SEATS];
        held[0] = Some((Who::Here, f32::NEG_INFINITY));
        Seats { held }
    }
}

impl Seats {
    /// Sees who is there at `now` (seconds): whether the one at this screen is steering, and the
    /// phones connected. True if a phone has come that had no seat.
    pub fn see(&mut self, now: f32, here: bool, phones: &[u64]) -> bool {
        for (who, seen) in self.held.iter_mut().flatten() {
            let there = match who {
                Who::Here => here,
                Who::Phone(id) => phones.contains(id),
            };
            if there {
                *seen = now;
            }
        }
        for seat in &mut self.held {
            let gone = seat.is_some_and(|(who, seen)| match who {
                Who::Here => !phones.is_empty() && now - seen > IDLE,
                Who::Phone(_) => now - seen > AWAY,
            });
            if gone {
                *seat = None;
            }
        }
        let mut came = false;
        for id in phones {
            came |= self.sit(Who::Phone(*id), now);
        }
        if here {
            self.sit(Who::Here, now);
        }
        if self.count() == 0 {
            *self = Seats::default();
        }
        came
    }

    /// Gives `who` the first free seat. False if they had one, or there is none.
    fn sit(&mut self, who: Who, now: f32) -> bool {
        if self.held.iter().flatten().any(|(w, _)| *w == who) {
            return false;
        }
        let free = self.held.iter_mut().find(|s| s.is_none());
        free.map(|seat| *seat = Some((who, now))).is_some()
    }

    /// Moves everybody up, so that no seat before the last one taken is empty: between matches.
    pub fn close_up(&mut self) {
        self.held.sort_by_key(|s| s.is_none());
    }

    pub fn who(&self, seat: usize) -> Option<Who> {
        self.held.get(seat).copied().flatten().map(|(who, _)| who)
    }

    /// How many are playing.
    pub fn count(&self) -> usize {
        self.held.iter().flatten().count()
    }

    /// Which critters of a brawl are players': as many as it takes to seat everybody, two at least.
    pub fn hands(&self) -> Vec<bool> {
        let last = self.held.iter().rposition(|s| s.is_some()).unwrap_or(0);
        let all = self.held.iter().take((last + 1).max(2));
        all.map(|s| s.is_some()).collect()
    }
}
