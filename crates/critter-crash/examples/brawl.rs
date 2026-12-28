//! A brawl the computer plays against itself, told in lines: `cargo run --example brawl [critters]
//! [matches]`. How long the knock-outs take and how they come about is what the numbers under
//! "brawl" in `lab.json` are tuned by, and the time a step takes is what several critters cost.

use std::time::Instant;

use critter_crash::lab::STEP;
use critter_crash::moves::Trick;
use critter_crash::{Lab, Place, Tuning};

fn main() {
    let mut numbers = std::env::args().skip(1).filter_map(|a| a.parse().ok());
    let critters: usize = numbers.next().unwrap_or(2).clamp(2, 4);
    let matches: usize = numbers.next().unwrap_or(1);
    for game in 0..matches {
        let mut lab = Lab::at(Tuning::embedded(), Place::Brawl);
        lab.start_brawl(&vec![false; critters]);
        // Another start for the clock, so that each match goes its own way.
        for _ in 0..game * 37 {
            lab.step_all(&[]);
        }
        lab.run.started = true;
        let began = Instant::now();
        let mut said = None;
        let mut worst: f32 = 0.0;
        let (mut steps, mut spins, mut dashes) = (0, 0, 0);
        while lab.brawl.as_ref().is_some_and(|b| !b.over()) && steps < 36_000 {
            let one = Instant::now();
            lab.step_all(&[]);
            worst = worst.max(one.elapsed().as_secs_f32());
            steps += 1;
            for c in lab.critters() {
                spins += (c.trick_begun(lab.time()) == Some(Trick::Spin)) as u32;
                dashes += (c.trick_begun(lab.time()) == Some(Trick::Dash)) as u32;
            }
            let notice = lab
                .notice()
                .map(|(text, ago)| (text.to_owned(), lab.time() - ago));
            if let Some((text, at)) = notice {
                if said.is_none_or(|s: f32| at - s > STEP) {
                    said = Some(at);
                    let points: Vec<_> = lab.critters().map(|c| c.fighter.points).collect();
                    println!("{:6.1}s  {text:24} {points:?}", lab.run.clock);
                }
            }
        }
        let loose: Vec<_> = lab.critters().map(|c| c.fighter.loose).collect();
        println!(
            "over at {:.1}s, winner {:?}; {spins} spins, {dashes} dashes, loose {loose:.2?}; a step takes {:.3} ms, {:.2} at worst",
            lab.run.clock,
            lab.brawl.as_ref().and_then(|b| b.winner),
            began.elapsed().as_secs_f32() * 1000.0 / steps as f32,
            worst * 1000.0,
        );
    }
}
