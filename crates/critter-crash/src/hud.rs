//! What is drawn over the scene (`view` paints it; y is up, as agg-gui draws):
//!
//! - speed lines racing in from the edges while the spider runs flat out or dashes;
//! - top left: the lab's name, and on a desktop the keys and the assist; on a touch screen the
//!   corner button that starts the place again, beside the one for the sound, and on the right the one that changes how it is
//!   steered, over the one that goes to the other place (the yard, the course);
//! - top centre: on the course the clock, what has been smashed and popped; in the yard the round's
//!   score and the time left, and the chain while one is running;
//! - in the yard, the points won where they were won, and the round's result when the time is up;
//! - the trick's name as it starts, and a notice (a checkpoint, a fall) under it;
//! - bottom centre: the speed and the gear;
//! - on a touch screen, what the hands can do, until the run is under way;
//! - the sticks, where there are two: on a touch screen a ring under each thumb (or a hint where a
//!   thumb goes), on a desktop both sticks as rings in the bottom corners;
//! - top right, on a desktop: the QR code a phone scans to become the controller, or that it
//!   is connected;
//! - in a brawl, a card for each critter beside the clock, a name over each, and who won;
//! - at the goal: the time and the run's numbers.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use glam::{Vec2, Vec3};

use crate::brawl::Brawl;
use crate::critter::Critter;
use crate::lab::Place;
use crate::look;
use crate::moves::Trick;
use crate::round::{Round, SHOWN};
use crate::seats::SEATS;
use crate::spider::COATS;
use crate::steer::Steering;
use crate::view::{LabState, CORNER, NEXT_MATCH};

const CYAN: Color = Color::rgba(0.22, 0.91, 1.0, 1.0);
const CORAL: Color = Color::rgba(1.0, 0.42, 0.42, 1.0);
const GOLD: Color = Color::rgba(1.0, 0.76, 0.24, 1.0);
const INK: Color = Color::rgba(0.06, 0.07, 0.12, 1.0);
const PAPER: Color = Color::rgba(0.97, 0.98, 1.0, 1.0);

fn faded(c: Color, alpha: f32) -> Color {
    Color::rgba(c.r, c.g, c.b, alpha)
}

fn text(ctx: &mut dyn DrawCtx, s: &str, x: f64, y: f64, size: f64, color: Color) {
    ctx.set_fill_color(color);
    ctx.set_font_size(size);
    ctx.fill_text(s, x, y);
}

fn text_width(ctx: &mut dyn DrawCtx, s: &str, size: f64) -> f64 {
    ctx.set_font_size(size);
    ctx.measure_text(s).map_or(0.0, |m| m.width)
}

/// Text centred on `cx`, with a dark copy behind it so it reads over anything.
fn banner(ctx: &mut dyn DrawCtx, s: &str, cx: f64, y: f64, size: f64, color: Color) {
    let x = cx - text_width(ctx, s, size) / 2.0;
    let off = (size / 16.0).max(1.5);
    text(ctx, s, x + off, y - off, size, INK);
    text(ctx, s, x, y, size, color);
}

/// A `banner` no wider than a picture `w` wide.
fn fitted(ctx: &mut dyn DrawCtx, s: &str, w: f64, y: f64, size: f64, color: Color) {
    let wide = text_width(ctx, s, size).max(1.0);
    let size = size * (0.92 * w / wide).min(1.0);
    banner(ctx, s, w / 2.0, y, size, color);
}

/// A corner button on a touch screen, its square's left edge at `x`: a label, and a smaller line
/// over it if it has one.
fn corner(ctx: &mut dyn DrawCtx, x: f64, top: f64, over: Option<&str>, label: &str) {
    let c = CORNER as f64;
    ctx.set_fill_color(faded(INK, 0.35));
    ctx.begin_path();
    ctx.rounded_rect(x + 8.0, top - c + 8.0, c - 16.0, c - 16.0, 12.0);
    ctx.fill();
    let (cx, cy) = (x + c / 2.0, top - c / 2.0);
    match over {
        Some(over) => {
            banner(ctx, over, cx, cy + 6.0, 10.0, PAPER);
            banner(ctx, label, cx, cy - 12.0, 13.0, CYAN);
        }
        None => banner(ctx, label, cx, cy - 5.0, 13.0, PAPER),
    }
}

/// What there is to win, until the first push starts the clock.
fn aim(s: &LabState) -> Option<String> {
    if s.lab.run.started {
        return None;
    }
    if s.lab.brawl.is_some() {
        let win = s.lab.tuning.brawl.win;
        return Some(format!("Knock them off the deck! First to {win} wins."));
    }
    let round = s.lab.round.as_ref()?;
    let seconds = round.left.round();
    Some(match s.best {
        0 => format!("{seconds} seconds. Wreck everything!"),
        best => format!("{seconds} seconds. Beat {best}!"),
    })
}

/// What the hands can do, over the lower part of the screen until the run is under way.
fn lesson(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64) {
    if s.tilt_missing() {
        fitted(ctx, "tap the screen to allow tilt", w, h * 0.27, 20.0, GOLD);
        return;
    }
    let chain = s.lab.round.as_ref().map_or(0, |r| r.chain);
    if s.lab.run.clock > 4.0 || chain > 1 {
        return;
    }
    let (flick, hold) = ("flick to pounce", "hold still to wind up, let go to slam");
    let lines = match s.steering {
        Steering::Sticks => vec![
            "both thumbs to go any way, one up to turn",
            "flick both to attack",
            "squeeze together to charge",
        ],
        Steering::Thumb => vec!["drag anywhere to walk", flick, hold],
        Steering::Tilt => vec!["tilt to walk", flick, hold],
    };
    // Held sideways there is room for one line, under the count and clear of the sticks. A trick's
    // name takes that place while it shows.
    if w > h {
        if s.lab.last_trick().is_none_or(|(_, ago)| ago >= 0.9) {
            let line = lines.join("   ·   ");
            // Between the corner buttons.
            let room = w - 2.4 * CORNER as f64;
            let size = 16.0 * (room / text_width(ctx, &line, 16.0).max(1.0)).min(1.0);
            banner(ctx, &line, w / 2.0, h - 92.0, size, PAPER);
            if let Some(aim) = aim(s) {
                fitted(ctx, &aim, w, h * 0.55, 24.0, GOLD);
            }
        }
        return;
    }
    if let Some(aim) = aim(s) {
        fitted(ctx, &aim, w, h * 0.62, 24.0, GOLD);
    }
    for (k, line) in lines.iter().enumerate() {
        fitted(ctx, line, w, h * 0.2 - 26.0 * k as f64, 18.0, PAPER);
    }
    if s.steering == Steering::Sticks {
        fitted(
            ctx,
            "turn the phone sideways to see more",
            w,
            h * 0.2 - 82.0,
            16.0,
            GOLD,
        );
    }
}

/// A stick as a ring and its knob, the knob `at` (each -1..1) from the centre.
fn stick(ctx: &mut dyn DrawCtx, centre: Vec2, r: f64, at: Vec2, alpha: f32) {
    let (cx, cy) = (centre.x as f64, centre.y as f64);
    ctx.set_fill_color(faded(INK, 0.3 * alpha));
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.fill();
    ctx.set_stroke_color(faded(CYAN, alpha));
    ctx.set_line_width(3.0);
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.stroke();
    ctx.set_fill_color(faded(CYAN, alpha));
    ctx.begin_path();
    ctx.circle(cx + at.x as f64 * r, cy + at.y as f64 * r, r * 0.4);
    ctx.fill();
}

/// Lines racing in from the edges, `strength` 0 to 1.
fn speed_lines(ctx: &mut dyn DrawCtx, w: f64, h: f64, time: f32, strength: f32) {
    let (cx, cy) = (w / 2.0, h * 0.45);
    let far = (w * w + h * h).sqrt() / 2.0;
    ctx.set_line_width(3.0);
    for k in 0..34u32 {
        let seed = (k.wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32;
        let angle = (k as f32 / 34.0 + seed * 0.02) * std::f32::consts::TAU;
        // Each line runs its own beat: long, short, gone.
        let beat = ((time * (2.2 + seed * 2.0) + seed * 7.0) % 1.0) as f64;
        let inner = far * (0.62 + 0.3 * (1.0 - beat));
        let (dx, dy) = (angle.cos() as f64, angle.sin() as f64);
        ctx.set_stroke_color(faded(PAPER, 0.55 * strength * (1.0 - beat as f32)));
        ctx.begin_path();
        ctx.move_to(cx + dx * inner, cy + dy * inner);
        ctx.line_to(cx + dx * far * 1.1, cy + dy * far * 1.1);
        ctx.stroke();
    }
}

fn clock(seconds: f32) -> String {
    let whole = seconds.max(0.0);
    format!("{}:{:04.1}", (whole / 60.0) as u32, whole % 60.0)
}

/// The QR code a phone scans, its corner at the top right.
fn qr(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64, pad: f64) {
    let Some(p) = &s.pad else {
        return;
    };
    if s.phone && s.lab.brawl.is_none() {
        let msg = "PHONE CONNECTED";
        let mw = text_width(ctx, msg, 14.0);
        text(ctx, msg, w - pad - mw, h - pad - 16.0, 14.0, INK);
        return;
    }
    if p.qr_size == 0 || s.seats.count() == SEATS {
        return;
    }
    let module = if s.lab.brawl.is_some() { 3.0 } else { 4.0 };
    let quiet = 4.0 * module;
    let side = p.qr_size as f64 * module + 2.0 * quiet;
    let (x0, y0) = (w - pad - side, h - pad - side);
    ctx.set_fill_color(PAPER);
    ctx.begin_path();
    ctx.rounded_rect(x0, y0, side, side, 6.0);
    ctx.fill();
    ctx.set_fill_color(INK);
    ctx.begin_path();
    for row in 0..p.qr_size {
        for col in 0..p.qr_size {
            if p.qr_dark[row * p.qr_size + col] {
                let x = x0 + quiet + col as f64 * module;
                let y = y0 + side - quiet - (row + 1) as f64 * module;
                ctx.rect(x, y, module, module);
            }
        }
    }
    ctx.fill();
    let a = if s.lab.brawl.is_some() {
        "Scan to join in: up to four"
    } else {
        "Scan to drive; two phones make a brawl"
    };
    let aw = text_width(ctx, a, 12.0);
    text(ctx, a, w - pad - aw, y0 - 16.0, 12.0, INK);
    let uw = text_width(ctx, &p.url, 11.0);
    text(ctx, &p.url, w - pad - uw, y0 - 31.0, 11.0, INK);
}

/// The goal's panel: the time and the run's numbers.
fn finish(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64, time: f32) {
    let run = &s.lab.run;
    let (pw, ph) = (w.min(460.0), 210.0);
    let (x, y) = ((w - pw) / 2.0, (h - ph) / 2.0);
    ctx.set_fill_color(faded(INK, 0.82));
    ctx.begin_path();
    ctx.rounded_rect(x, y, pw, ph, 18.0);
    ctx.fill();
    ctx.set_stroke_color(CYAN);
    ctx.set_line_width(3.0);
    ctx.begin_path();
    ctx.rounded_rect(x, y, pw, ph, 18.0);
    ctx.stroke();
    let cx = w / 2.0;
    banner(ctx, "GOAL!", cx, y + ph - 62.0, 50.0, GOLD);
    banner(ctx, &clock(time), cx, y + ph - 112.0, 36.0, PAPER);
    let numbers = format!(
        "smashed {}   popped {}   falls {}",
        run.smashed, run.popped, run.falls
    );
    banner(ctx, &numbers, cx, y + 58.0, 16.0, CYAN);
    let again = if s.touching() {
        "tap the top left corner to run it again"
    } else {
        "R to run it again"
    };
    banner(ctx, again, cx, y + 26.0, 14.0, PAPER);
}

const MEDALS: [(&str, Color); 4] = [
    ("NO MEDAL YET", PAPER),
    ("BRONZE NUT", Color::rgba(0.93, 0.6, 0.36, 1.0)),
    ("SILVER NUT", Color::rgba(0.86, 0.9, 0.97, 1.0)),
    ("GOLD NUT", GOLD),
];

/// The points just won, each rising from where it was won.
fn gains(ctx: &mut dyn DrawCtx, s: &LabState, round: &Round, w: f64, h: f64) {
    let aspect = (w / h.max(1.0)) as f32;
    let to_screen = look::camera(&s.lab, aspect).view_proj(aspect);
    for g in &round.gains {
        let at = to_screen.project_point3(g.at + Vec3::Z * 0.8);
        if !(0.0..1.0).contains(&at.z) {
            continue;
        }
        let t = g.age / SHOWN;
        let size = (15.0 + (g.points as f64).sqrt() * 0.7).min(40.0);
        let grown = size * (1.0 + 0.5 * (1.0 - (t * 7.0).min(1.0)) as f64);
        let x = (at.x as f64 + 1.0) / 2.0 * w;
        let y = (at.y as f64 + 1.0) / 2.0 * h + 40.0 * t as f64;
        // Never under the score or off the side.
        let (x, y) = (x.clamp(40.0, w - 40.0), y.clamp(40.0, h - 120.0));
        let color = faded(GOLD, 1.0 - t * t);
        banner(ctx, &format!("+{}", g.points), x, y, grown, color);
    }
}

/// The round while it runs: the score, the time left and the chain.
fn round_top(ctx: &mut dyn DrawCtx, s: &LabState, round: &Round, w: f64, top: f64) {
    let t = &s.lab.tuning.round;
    let cx = w / 2.0;
    banner(ctx, &round.score.to_string(), cx, top - 34.0, 36.0, PAPER);
    let last = round.left < 10.0;
    let beat = if last {
        4.0 * (round.left % 1.0) as f64
    } else {
        0.0
    };
    let color = if last { CORAL } else { CYAN };
    let left = clock(round.left.ceil());
    let left = left.trim_end_matches(".0");
    banner(ctx, left, cx, top - 58.0, 18.0 + beat, color);
    let times = round.times(t);
    if round.chain < 2 {
        return;
    }
    let line = format!("CHAIN {}   ×{times}", round.chain);
    let size = 16.0 + 1.5 * times as f64;
    banner(ctx, &line, cx, top - 84.0, size, GOLD);
    let (long, share) = (120.0, (round.chain_left / t.chain_time).clamp(0.0, 1.0));
    ctx.set_fill_color(GOLD);
    ctx.begin_path();
    ctx.rounded_rect(cx - long / 2.0, top - 94.0, long * share as f64, 5.0, 2.0);
    ctx.fill();
}

/// A critter's card in a brawl, its middle at `cx`: its colour, name, knock-outs and how loose its
/// bolts are.
fn card(ctx: &mut dyn DrawCtx, s: &LabState, c: &Critter, cx: f64, top: f64) {
    let t = &s.lab.tuning.brawl;
    let coat = coat(c.seat);
    let (x, y) = (cx - CARD / 2.0 + 4.0, top - 50.0);
    let wide = CARD - 8.0;
    ctx.set_fill_color(faded(INK, 0.55));
    ctx.begin_path();
    ctx.rounded_rect(x, y, wide, 46.0, 10.0);
    ctx.fill();
    ctx.set_fill_color(coat);
    ctx.begin_path();
    ctx.rounded_rect(x, y, 6.0, 46.0, 3.0);
    ctx.fill();
    let points = c.fighter.points.to_string();
    let size = 28.0;
    let from = x + wide - 10.0 - text_width(ctx, &points, size);
    text(ctx, &points, from, y + 17.0, size, PAPER);
    text(ctx, &s.lab.name(c.seat), x + 14.0, y + 26.0, 12.0, PAPER);
    // How loose: the bar fills, and goes from cyan by gold to coral.
    let loose = (c.fighter.loose / t.most).clamp(0.0, 1.0);
    let color = match loose {
        l if l < 0.34 => CYAN,
        l if l < 0.67 => GOLD,
        _ => CORAL,
    };
    let (bx, by, long) = (x + 14.0, y + 9.0, wide - 24.0);
    ctx.set_fill_color(faded(PAPER, 0.25));
    ctx.begin_path();
    ctx.rounded_rect(bx, by, long, 6.0, 3.0);
    ctx.fill();
    if loose > 0.02 {
        ctx.set_fill_color(color);
        ctx.begin_path();
        ctx.rounded_rect(bx, by, long * loose as f64, 6.0, 3.0);
        ctx.fill();
    }
}

/// How wide a card is, pixels.
const CARD: f64 = 118.0;

fn coat(seat: usize) -> Color {
    let c = COATS[seat % COATS.len()];
    let part = |shift: u32| ((c >> shift) & 0xff) as f32 / 255.0;
    Color::rgba(part(16), part(8), part(0), 1.0)
}

/// A brawl while it runs: the time left between the critters' cards, and each one's name over it.
fn brawl_top(ctx: &mut dyn DrawCtx, s: &LabState, brawl: &Brawl, w: f64, h: f64) {
    let lab = &s.lab;
    let all: Vec<&Critter> = lab.critters().collect();
    let aspect = (w / h.max(1.0)) as f32;
    let to_screen = look::camera(lab, aspect).view_proj(aspect);
    for c in all.iter().filter(|c| c.seat > 0 || brawl.shared) {
        let at = to_screen.project_point3(lab.place_of(c) + Vec3::Z * 1.7);
        if (0.0..1.0).contains(&at.z) {
            let x = (at.x as f64 + 1.0) / 2.0 * w;
            let y = (at.y as f64 + 1.0) / 2.0 * h;
            banner(ctx, &lab.name(c.seat), x, y, 14.0, coat(c.seat));
        }
    }
    let cx = w / 2.0;
    let last = brawl.left < 10.0 || brawl.sudden;
    let left = clock(brawl.left.ceil());
    let left = if brawl.sudden {
        "NEXT ONE WINS"
    } else {
        left.trim_end_matches(".0")
    };
    let color = if last { CORAL } else { PAPER };
    let size = if brawl.sudden { 15.0 } else { 26.0 };
    banner(ctx, left, cx, h - 40.0, size, color);
    // Beside the clock where there is room between the corner buttons, and under it where not.
    let half = all.len().div_ceil(2) as f64;
    let gap = if brawl.sudden { 130.0 } else { 84.0 };
    let beside = w / 2.0 - gap / 2.0 - half * CARD > 2.0 * CORNER as f64;
    for (k, c) in all.iter().enumerate() {
        if beside {
            let place = k as f64 + 0.5 - half;
            let side = place.signum();
            card(ctx, s, c, cx + side * gap / 2.0 + place * CARD, h - 8.0);
        } else {
            // Two to a row on a narrow screen, clear of the button on the right.
            let row = (k / 2) as f64;
            let x = (w - CORNER as f64) / 2.0 + ((k % 2) as f64 - 0.5) * CARD;
            card(ctx, s, c, x, h - CORNER as f64 - 4.0 - 52.0 * row);
        }
    }
}

/// Who won the brawl, and the button for the next.
fn brawl_result(ctx: &mut dyn DrawCtx, s: &LabState, brawl: &Brawl, w: f64, h: f64) {
    let (Some((low, size)), Some(winner)) = (s.go_again(), brawl.winner) else {
        return;
    };
    let count = s.lab.critters().count() as f64;
    let (pw, ph) = (w.min(420.0), 150.0 + 24.0 * count);
    let (x, y, cx) = ((w - pw) / 2.0, h / 2.0 - 122.0, w / 2.0);
    ctx.set_fill_color(faded(INK, 0.84));
    ctx.begin_path();
    ctx.rounded_rect(x, y, pw, ph, 18.0);
    ctx.fill();
    let name = s.lab.name(winner);
    let title = if name == "YOU" {
        "YOU WIN!".to_string()
    } else {
        format!("{name} WINS!")
    };
    let wide = text_width(ctx, &title, 34.0).max(1.0);
    let title_size = 34.0 * (0.9 * pw / wide).min(1.0);
    banner(ctx, &title, cx, y + ph - 48.0, title_size, coat(winner));
    for c in s.lab.critters() {
        let line = format!("{}   {}", s.lab.name(c.seat), c.fighter.points);
        let at = y + ph - 80.0 - 24.0 * c.seat as f64;
        banner(ctx, &line, cx, at, 17.0, coat(c.seat));
    }
    ctx.set_fill_color(CORAL);
    ctx.begin_path();
    ctx.rounded_rect(
        low.x as f64,
        low.y as f64,
        size.x as f64,
        size.y as f64,
        14.0,
    );
    ctx.fill();
    let left = (NEXT_MATCH - brawl.since).max(0.0).ceil();
    let again = match (brawl.shared, s.touching()) {
        (true, _) => format!("NEXT IN {left}"),
        (false, true) => "GO AGAIN".into(),
        (false, false) => "R: GO AGAIN".into(),
    };
    banner(ctx, &again, cx, low.y as f64 + 17.0, 20.0, PAPER);
}

/// The round's result, and the button for the next.
fn result(ctx: &mut dyn DrawCtx, s: &LabState, round: &Round, w: f64, h: f64) {
    let t = &s.lab.tuning.round;
    let Some((low, size)) = s.go_again() else {
        return;
    };
    let (pw, ph) = (w.min(440.0), 248.0);
    let (x, y, cx) = ((w - pw) / 2.0, h / 2.0 - 122.0, w / 2.0);
    ctx.set_fill_color(faded(INK, 0.84));
    ctx.begin_path();
    ctx.rounded_rect(x, y, pw, ph, 18.0);
    ctx.fill();
    let (medal, color) = MEDALS[round.medal(t).min(3)];
    banner(ctx, medal, cx, y + ph - 38.0, 24.0, color);
    let score = round.score.to_string();
    banner(ctx, &score, cx, y + ph - 92.0, 50.0, PAPER);
    let best = if s.best_now {
        "YOUR BEST SO FAR!".to_string()
    } else {
        format!("your best {}", s.best)
    };
    banner(ctx, &best, cx, y + ph - 116.0, 16.0, GOLD);
    let numbers = format!(
        "brought down {}   combos {}   longest chain {}",
        s.lab.run.downed, s.lab.me.combos_won, round.longest
    );
    banner(ctx, &numbers, cx, y + ph - 140.0, 14.0, CYAN);
    if let Some(next) = t.medals.get(round.medal(t)) {
        let aim = format!("next medal at {next}");
        banner(ctx, &aim, cx, y + ph - 160.0, 13.0, PAPER);
    }
    let (bx, by) = (low.x as f64, low.y as f64);
    let (bw, bh) = (size.x as f64, size.y as f64);
    ctx.set_fill_color(CORAL);
    ctx.begin_path();
    ctx.rounded_rect(bx, by, bw, bh, 14.0);
    ctx.fill();
    let again = if s.touching() {
        "GO AGAIN"
    } else {
        "R: GO AGAIN"
    };
    banner(ctx, again, cx, by + 17.0, 20.0, PAPER);
}

/// Draws the HUD over a widget `w` by `h`.
pub fn draw(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64) {
    let lab = &s.lab;
    let pad = 16.0;
    let touch = s.touching();

    let dashing = matches!(lab.last_trick(), Some((Trick::Dash, ago)) if ago < 0.5);
    let rush = if dashing {
        1.0
    } else {
        ((lab.me.moves.gear() - 0.35) / 0.65).clamp(0.0, 1.0)
    };
    if rush > 0.0 {
        speed_lines(ctx, w, h, lab.time(), rush);
    }

    if touch {
        corner(ctx, 0.0, h, None, "AGAIN");
        let sound = if s.quiet { "OFF" } else { "ON" };
        corner(ctx, CORNER as f64, h, Some("SOUND"), sound);
        let right = w - CORNER as f64;
        corner(ctx, right, h, Some("STEER"), s.steering.name());
        let next = lab.place().next().name();
        corner(ctx, right, h - CORNER as f64, Some("GO TO"), next);
    } else if lab.brawl.is_some() {
        // The cards have the top: the keys go along the bottom, until it starts.
        text(ctx, "CRITTER CRASH", pad, h - pad - 18.0, 20.0, INK);
        if !lab.run.started {
            let keys = "arrows: go   Q E: leg spin   space: jump   F: shock wave   down, up: grab, throw   R: again   C: place";
            fitted(ctx, keys, w, pad + 64.0, 14.0, PAPER);
        }
    } else {
        text(ctx, "CRITTER CRASH", pad, h - pad - 18.0, 20.0, INK);
        let assist = format!(
            "balance assist {:.2}   [ / ] to change",
            lab.me.controller.assist
        );
        text(ctx, &assist, pad, h - pad - 40.0, 13.0, INK);
        // In a narrow window the keys take two lines, clear of the clock in the middle.
        let keys = [
            "W S / I K: left and right legs",
            "arrows: both   space: jump   Q E: leg spin   F: shock wave   down, up: grab, throw   R: again   C: place   M: sound",
        ];
        if w < 900.0 {
            text(ctx, keys[0], pad, h - pad - 58.0, 12.0, INK);
            text(ctx, keys[1], pad, h - pad - 74.0, 12.0, INK);
        } else {
            let line = format!("{}   {}", keys[0], keys[1]);
            text(ctx, &line, pad, h - pad - 58.0, 12.0, INK);
        }
    }

    // The clock and the count.
    let cx = w / 2.0;
    let run = &lab.run;
    let round = lab.round.as_ref();
    if let Some(round) = round.filter(|r| !r.over()) {
        gains(ctx, s, round, w, h);
        round_top(ctx, s, round, w, h - 6.0);
    } else if let Some(brawl) = lab.brawl.as_ref() {
        if !brawl.over() {
            brawl_top(ctx, s, brawl, w, h);
            if let Some(aim) = aim(s).filter(|_| !touch) {
                fitted(ctx, &aim, w, h * 0.7, 26.0, GOLD);
            }
        }
    } else if lab.place() != Place::Yard {
        let count = format!("smashed {}   popped {}", run.smashed, run.popped);
        banner(ctx, &clock(run.clock), cx, h - pad - 30.0, 30.0, PAPER);
        banner(ctx, &count, cx, h - pad - 52.0, 14.0, PAPER);
    }

    // The trick as it starts, and a notice under it.
    // On a picture several share, each one's phone says it instead.
    let shared = lab.shared();
    let won = lab.combo().filter(|c| c.1 < 1.4 && !shared);
    if let Some((trick, ago)) = lab.last_trick().filter(|_| !shared) {
        // A combo's name takes its place, until the next move.
        if ago < 0.9 && won.is_none_or(|c| ago < c.1) {
            let size = 52.0 * (1.0 + 0.3 * (1.0 - (ago / 0.12).min(1.0) as f64));
            // One hand's moves go by the names it was taught.
            let name = match trick {
                Trick::Dash if s.one_hand() => "POUNCE",
                Trick::Rear if s.one_hand() => "WIND UP",
                _ => trick.name(),
            };
            // Clear of the clock on a low screen.
            let chain = round.map_or(0.0, |r| if r.chain > 1 { 30.0 } else { 0.0 });
            let y = (h * 0.72).min(h - pad - 118.0 - chain);
            // In a brawl the rival is there: it goes low, and small.
            let (y, size) = match lab.brawl {
                Some(_) => (pad + 46.0, size * 0.5),
                None => (y, size),
            };
            fitted(ctx, &format!("{name}!"), w, y, size, CORAL);
        }
    }
    if let Some((name, ago)) = won {
        if lab.last_trick().is_none_or(|t| t.1 >= ago) {
            let size = 40.0 * (1.0 + 0.5 * (1.0 - (ago / 0.15).min(1.0) as f64));
            fitted(ctx, &format!("{name}!"), w, h * 0.55, size, GOLD);
        }
    }
    if touch && !s.one_hand() && round.is_none_or(|r| !r.over()) {
        if let Some(hint) = lab.hint() {
            fitted(ctx, hint, w, pad + 52.0, 18.0, GOLD);
        }
    }
    if let Some((notice, ago)) = lab.notice() {
        if ago < 1.6 {
            fitted(ctx, notice, w, h * 0.62, 22.0, CYAN);
        }
    }

    if let Some(brawl) = lab.brawl.as_ref().filter(|b| b.over()) {
        brawl_result(ctx, s, brawl, w, h);
    }
    if shared {
        // No one critter's speed or sticks: only the way in for whoever wants to join.
        qr(ctx, s, w, h, pad);
        return;
    }

    // Speed and gear.
    let speed = format!("{:.1} m/s", lab.going().length());
    banner(ctx, &speed, cx, pad + 22.0, 18.0, PAPER);
    let gw = 160.0;
    ctx.set_fill_color(faded(INK, 0.3));
    ctx.begin_path();
    ctx.rounded_rect((w - gw) / 2.0, pad, gw, 8.0, 3.0);
    ctx.fill();
    ctx.set_fill_color(CORAL);
    ctx.begin_path();
    ctx.rounded_rect(
        (w - gw) / 2.0,
        pad,
        gw * lab.me.moves.gear() as f64,
        8.0,
        3.0,
    );
    ctx.fill();

    // The sticks.
    let sticks = lab.sticks();
    if touch && !s.phone {
        lesson(ctx, s, w, h);
    }
    if s.one_hand() {
        // The hand is anywhere: there is nothing to draw under it.
    } else if touch {
        let reach = s.reach();
        let hints = [
            Vec2::new(s.size.x * 0.16, s.size.y * 0.3),
            Vec2::new(s.size.x * 0.84, s.size.y * 0.3),
        ];
        for (side, thumb) in s.thumbs.iter().enumerate() {
            match thumb {
                Some(t) => {
                    let at = ((t.at - t.from) / reach).clamp_length_max(1.0);
                    stick(ctx, t.from, reach as f64, at, 0.9);
                }
                None => stick(ctx, hints[side], reach as f64, Vec2::ZERO, 0.3),
            }
        }
    } else {
        let low = (pad + 50.0) as f32;
        stick(ctx, Vec2::new(low, low), 40.0, sticks.left * 0.7, 1.0);
        stick(
            ctx,
            Vec2::new(w as f32 - low, low),
            40.0,
            sticks.right * 0.7,
            1.0,
        );
        qr(ctx, s, w, h, pad);
    }

    if let Some(round) = round.filter(|r| r.over()) {
        result(ctx, s, round, w, h);
    }
    if let Some(time) = lab.run.finished {
        finish(ctx, s, w, h, time);
    }
}
