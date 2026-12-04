//! The HUD over the scene, kept small so a phone's screen stays the fight's: along the top the
//! hull bar (cyan, amber when low) and the hold bar (amber) with the salvage banked, and while
//! the tank is away from the base a compass pointing home with how far it is. A full hold says
//! to go home; a wreck says it is being rebuilt. The screen is north up, so a direction in the
//! world is the same direction on the screen.

use std::sync::Arc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::text::Font;
use glam::Vec3;

use crate::game::Game;
use crate::view::rgba;

const CYAN: Vec3 = Vec3::new(0.039, 0.80, 1.0);
const AMBER: Vec3 = Vec3::new(1.0, 0.45, 0.09);
const DARK: Vec3 = Vec3::new(0.004, 0.006, 0.008);
const WHITE: Vec3 = Vec3::new(1.0, 1.0, 1.0);

/// Draws the HUD for `game` on a view `w` by `h` (y up), its words in `font`.
pub fn paint(ctx: &mut dyn DrawCtx, font: &Arc<Font>, game: &Game, w: f64, h: f64) {
    ctx.set_font(Arc::clone(font));
    let arena = game.arena();
    let spec = arena.spec();
    let f = arena.fighter();
    let pad = 14.0;
    let bar_w = (w * 0.44).min(240.0);
    let top = h - pad;

    let hull = (f.health / spec.fighter.health).clamp(0.0, 1.0);
    let hull_colour = if hull < 0.3 { AMBER } else { CYAN };
    bar(ctx, pad, top - 12.0, bar_w, 12.0, hull, hull_colour);
    label(
        ctx,
        "HULL",
        pad + bar_w + 8.0,
        top - 11.0,
        12.0,
        hull_colour,
    );

    let hold = if spec.fighter.hold > 0.0 {
        (f.hold / spec.fighter.hold).clamp(0.0, 1.0)
    } else {
        0.0
    };
    bar(ctx, pad, top - 30.0, bar_w, 10.0, hold, AMBER);
    label(
        ctx,
        &format!("HOLD {:.0}/{:.0}", f.hold, spec.fighter.hold),
        pad + bar_w + 8.0,
        top - 29.0,
        11.0,
        AMBER,
    );
    label(
        ctx,
        &format!("BANKED {:.0}", f.banked),
        pad,
        top - 50.0,
        11.0,
        WHITE,
    );

    let home = spec.haven.centre;
    let gap = [home[0] - f.position[0], home[1] - f.position[1]];
    let far = (gap[0] * gap[0] + gap[1] * gap[1]).sqrt();
    if !arena.in_haven(f.position) && far > 0.0 {
        compass(ctx, w - pad - 26.0, top - 26.0, 22.0, gap, far);
    }

    let message = if f.down {
        Some(("HULL BREACHED - REBUILDING AT BASE", AMBER))
    } else if hold >= 1.0 {
        Some(("HOLD FULL - RETURN TO BASE", AMBER))
    } else {
        None
    };
    if let Some((text, colour)) = message {
        let size = 15.0;
        let across = width(ctx, text, size);
        label(ctx, text, (w - across) * 0.5, h * 0.62, size, colour);
    }
}

/// A bar `share` full, on a dark track.
fn bar(ctx: &mut dyn DrawCtx, x: f64, y: f64, w: f64, h: f64, share: f64, colour: Vec3) {
    ctx.set_fill_color(rgba(DARK, 0.65));
    ctx.begin_path();
    ctx.rounded_rect(x, y, w, h, h * 0.3);
    ctx.fill();
    if share > 0.0 {
        ctx.set_fill_color(rgba(colour, 0.9));
        ctx.begin_path();
        ctx.rounded_rect(x + 1.5, y + 1.5, (w - 3.0) * share, h - 3.0, h * 0.25);
        ctx.fill();
    }
}

/// `text` with its baseline's left end at `(x, y)`.
fn label(ctx: &mut dyn DrawCtx, text: &str, x: f64, y: f64, size: f64, colour: Vec3) {
    ctx.set_fill_color(rgba(colour, 0.95));
    ctx.set_font_size(size);
    ctx.fill_text(text, x, y);
}

/// How wide `text` is at `size`.
fn width(ctx: &mut dyn DrawCtx, text: &str, size: f64) -> f64 {
    ctx.set_font_size(size);
    ctx.measure_text(text).map_or(0.0, |m| m.width)
}

/// A ring with an arrow from its centre toward `gap` (a world direction), and the distance.
fn compass(ctx: &mut dyn DrawCtx, cx: f64, cy: f64, r: f64, gap: [f64; 2], far: f64) {
    ctx.set_fill_color(rgba(DARK, 0.55));
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.fill();
    ctx.set_stroke_color(rgba(CYAN, 0.7));
    ctx.set_line_width(1.5);
    ctx.begin_path();
    ctx.circle(cx, cy, r);
    ctx.stroke();
    let (dx, dy) = (gap[0] / far, gap[1] / far);
    let (px, py) = (-dy, dx);
    let tip = (cx + dx * r * 0.75, cy + dy * r * 0.75);
    let back = (cx - dx * r * 0.35, cy - dy * r * 0.35);
    ctx.set_fill_color(rgba(CYAN, 0.95));
    ctx.begin_path();
    ctx.move_to(tip.0, tip.1);
    ctx.line_to(back.0 + px * r * 0.4, back.1 + py * r * 0.4);
    ctx.line_to(back.0 - px * r * 0.4, back.1 - py * r * 0.4);
    ctx.close_path();
    ctx.fill();
    let text = format!("{far:.0}m");
    let across = width(ctx, &text, 11.0);
    label(ctx, &text, cx - across * 0.5, cy - r - 14.0, 11.0, CYAN);
}
