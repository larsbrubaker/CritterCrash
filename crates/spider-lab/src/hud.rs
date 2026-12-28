//! What is drawn over the scene (`view` paints it; y is up, as agg-gui draws):
//!
//! - speed lines racing in from the edges while the spider runs flat out or dashes;
//! - top left: the lab's name, and on a desktop the keys and the assist; on a touch screen the
//!   corner button that starts the course again, and on the right the one that changes how it is
//!   steered, over the one that goes to the other place (the yard, the course);
//! - top centre: on the course the clock, what has been smashed and popped; in the yard what has
//!   been smashed, the bolts out and the things brought down;
//! - the trick's name as it starts, and a notice (a checkpoint, a fall) under it;
//! - bottom centre: the speed and the gear;
//! - on a touch screen, what the hands can do, until the run is under way;
//! - the sticks, where there are two: on a touch screen a ring under each thumb (or a hint where a
//!   thumb goes), on a desktop both sticks as rings in the bottom corners;
//! - top right, on a desktop: the QR code a phone scans to become the controller, or that it
//!   is connected;
//! - at the goal: the time and the run's numbers.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::Color;
use glam::Vec2;

use crate::lab::Place;
use crate::moves::Trick;
use crate::steer::Steering;
use crate::view::{LabState, CORNER};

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

/// What the hands can do, over the lower part of the screen until the run is under way.
fn lesson(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64) {
    if s.tilt_missing() {
        fitted(ctx, "tap the screen to allow tilt", w, h * 0.27, 20.0, GOLD);
        return;
    }
    if s.lab.run.clock > 4.0 {
        return;
    }
    let (flick, hold) = ("flick to pounce", "hold still to wind up, let go to slam");
    let lines = match s.steering {
        Steering::Sticks => [
            "both thumbs up to walk, one up to turn",
            "both up twice to dash",
            "pull apart and let go to jump",
        ],
        Steering::Thumb => ["drag anywhere to walk", flick, hold],
        Steering::Tilt => ["tilt to walk", flick, hold],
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
        }
        return;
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
    if s.phone {
        let msg = "PHONE CONNECTED";
        let mw = text_width(ctx, msg, 14.0);
        text(ctx, msg, w - pad - mw, h - pad - 16.0, 14.0, INK);
        return;
    }
    if p.qr_size == 0 {
        return;
    }
    let module = 4.0;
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
    let a = "Scan to drive with your phone";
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

/// Draws the HUD over a widget `w` by `h`.
pub fn draw(ctx: &mut dyn DrawCtx, s: &LabState, w: f64, h: f64) {
    let lab = &s.lab;
    let pad = 16.0;
    let touch = s.touching();

    let dashing = matches!(lab.last_trick(), Some((Trick::Dash, ago)) if ago < 0.5);
    let rush = if dashing {
        1.0
    } else {
        ((lab.moves.gear() - 0.35) / 0.65).clamp(0.0, 1.0)
    };
    if rush > 0.0 {
        speed_lines(ctx, w, h, lab.time(), rush);
    }

    if touch {
        corner(ctx, 0.0, h, None, "AGAIN");
        let right = w - CORNER as f64;
        corner(ctx, right, h, Some("STEER"), s.steering.name());
        let next = lab.place().next().name();
        corner(ctx, right, h - CORNER as f64, Some("GO TO"), next);
    } else {
        text(ctx, "SPIDER LAB", pad, h - pad - 18.0, 20.0, INK);
        let assist = format!(
            "balance assist {:.2}   [ / ] to change",
            lab.controller.assist
        );
        text(ctx, &assist, pad, h - pad - 40.0, 13.0, INK);
        // In a narrow window the keys take two lines, clear of the clock in the middle.
        let keys = [
            "W S / I K: left and right legs",
            "arrows: both   space: apart   R: again   C: yard or course",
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
    let (big, count) = if lab.place() == Place::Yard {
        // Nothing to win here, so no clock: only what has been knocked about.
        let count = format!("bolts {}   brought down {}", run.bolts, run.downed);
        (format!("{}", run.smashed), count)
    } else {
        let count = format!("smashed {}   popped {}", run.smashed, run.popped);
        (clock(run.clock), count)
    };
    banner(ctx, &big, cx, h - pad - 30.0, 30.0, PAPER);
    banner(ctx, &count, cx, h - pad - 52.0, 14.0, PAPER);

    // The trick as it starts, and a notice under it.
    if let Some((trick, ago)) = lab.last_trick() {
        if ago < 0.9 {
            let size = 52.0 * (1.0 + 0.3 * (1.0 - (ago / 0.12).min(1.0) as f64));
            // One hand's moves go by the names it was taught.
            let name = match trick {
                Trick::Dash if s.one_hand() => "POUNCE",
                Trick::Rear if s.one_hand() => "WIND UP",
                _ => trick.name(),
            };
            // Clear of the clock on a low screen.
            let y = (h * 0.72).min(h - pad - 118.0);
            fitted(ctx, &format!("{name}!"), w, y, size, CORAL);
        }
    }
    if let Some((notice, ago)) = lab.notice() {
        if ago < 1.6 {
            fitted(ctx, notice, w, h * 0.62, 22.0, CYAN);
        }
    }

    // Speed and gear.
    let speed = format!("{:.1} m/s", lab.forward_speed().abs());
    banner(ctx, &speed, cx, pad + 22.0, 18.0, PAPER);
    let gw = 160.0;
    ctx.set_fill_color(faded(INK, 0.3));
    ctx.begin_path();
    ctx.rounded_rect((w - gw) / 2.0, pad, gw, 8.0, 3.0);
    ctx.fill();
    ctx.set_fill_color(CORAL);
    ctx.begin_path();
    ctx.rounded_rect((w - gw) / 2.0, pad, gw * lab.moves.gear() as f64, 8.0, 3.0);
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

    if let Some(time) = lab.run.finished {
        finish(ctx, s, w, h, time);
    }
}
