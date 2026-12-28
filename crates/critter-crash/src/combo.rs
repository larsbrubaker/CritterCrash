//! Combos: moves done one after another. Each is a line of `lab.json`: a name, the moves in order
//! and what it is worth. It counts when its last move hits something, so an empty yard is no place
//! to earn one, and a longer one that ends the same way counts instead of a shorter.

use crate::moves::Trick;
use crate::tuning::ComboTuning;

/// The moves done lately, and whether the last one may still win something.
#[derive(Clone, Debug, Default)]
pub struct Combos {
    /// Each move and when it was done.
    done: Vec<(Trick, f32)>,
    /// Something is in hand: the line does not lapse.
    open: bool,
    waiting: bool,
}

/// The most moves remembered.
const MOST: usize = 6;

impl Combos {
    /// A move was done. Poses and stops are no part of a combo.
    pub fn did(&mut self, trick: Trick, now: f32, gap: f32) {
        if matches!(trick, Trick::Slide | Trick::Rear | Trick::Hunker) {
            return;
        }
        let lapsed = self.done.last().is_some_and(|(_, at)| now - at > gap);
        if lapsed && !self.open {
            self.done.clear();
        }
        if self.done.len() == MOST {
            self.done.remove(0);
        }
        self.done.push((trick, now));
        self.open = trick == Trick::Grab || (self.open && trick != Trick::Throw);
        self.waiting = true;
    }

    /// Something was hit: the combo that wins, if the last move ended one no longer than `gap`
    /// seconds ago.
    pub fn hit<'t>(
        &mut self,
        now: f32,
        gap: f32,
        all: &'t [ComboTuning],
    ) -> Option<&'t ComboTuning> {
        let fresh = self.done.last().is_some_and(|(_, at)| now - at <= gap);
        if !self.waiting || !fresh {
            return None;
        }
        let ends = |c: &&ComboTuning| {
            let names = self.done.iter().map(|(t, _)| t.name());
            let skipped = self.done.len().checked_sub(c.moves.len());
            skipped.is_some_and(|n| names.skip(n).eq(c.moves.iter().map(String::as_str)))
        };
        let won = all.iter().filter(ends).max_by_key(|c| c.moves.len())?;
        self.waiting = false;
        Some(won)
    }
}
