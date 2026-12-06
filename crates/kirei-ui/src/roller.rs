//! kirei's cat changing what's on screen: the theme switch and the lock.
//! A box drops in at the top, the cat peeks out of it and yawns; it hops
//! out and falls down the screen, and what was there goes with it; it
//! drops back into its box, and is soon off after a butterfly.

use std::f32::consts::PI;

use kirei_core::{Easing, Rgba, Theme};

use crate::{
    Canvas, Rect,
    cat::{Pose, cat},
};

/// Seconds from the start until the cat has yawned and can go.
pub const READY: f32 = 1.3;
/// Seconds from the go until it's all over.
pub const END: f32 = 2.8;

fn ease(x: f32) -> f32 {
    Easing::OutCubic.apply(x.clamp(0.0, 1.0))
}

/// The old screen `still` and the cat with its box over it. `since`:
/// seconds since it began; `after`: seconds since the go (the new screen
/// ready underneath), once given.
pub fn scene(canvas: &mut Canvas<'_>, theme: &Theme, still: &crate::still::Still, since: f32, after: Option<f32>) {
    let bounds = canvas.bounds();
    let (w, h) = (bounds.w, bounds.h);
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let u = (h * 0.0075).clamp(5.0, 9.0);
    let cx = w / 2.0;
    let a = after.unwrap_or(-1.0);

    // The box: dropped in from above; lifted away at the very end.
    let rim = 12.0 * u - (1.0 - ease(since / 0.3)) * 20.0 * u - ease((a - 2.45) / 0.3) * 30.0 * u;
    // The cat's feet, and how it holds itself.
    let mut pose = Pose::default();
    let mut dir = 1.0;
    let mut x = cx;
    let hidden = rim + 10.0 * u;
    let sitting = rim + 3.4 * u;
    let mut y = hidden + (sitting - hidden) * ease((since - 0.3) / 0.3);
    let mut inside = true;
    // The yawn, while it waits.
    let yawn_at = since - 0.65;
    if a < 0.0 && yawn_at > 0.0 {
        pose.yawn = (yawn_at / 0.6 * PI).sin().max(0.0);
        if yawn_at > 0.6 {
            pose.yawn = 0.0;
        }
    }
    // Where the old screen still stands: below this.
    let mut cut = 0.0f32;
    if a >= 0.0 {
        if a < 0.25 {
            // Up and out.
            let up = ease(a / 0.25);
            y = sitting - up * 7.0 * u;
            pose.lift = 0.0;
            inside = up < 0.6;
        } else if a < 0.85 {
            // Falling, the old screen going with it.
            let f = (a - 0.25) / 0.6;
            let apex = sitting - 7.0 * u;
            y = apex + (h + 12.0 * u - apex) * f * f;
            inside = false;
            pose.paw = 1.0;
            pose.crouch = 0.0;
            cut = y - 3.0 * u;
        } else if a < 1.3 {
            // Back down from the top, into the box.
            let f = (a - 0.85) / 0.45;
            y = -8.0 * u + (sitting + 8.0 * u) * f * f;
            inside = f > 0.85;
            cut = h;
        } else {
            cut = h;
            y = sitting;
            // A butterfly; the cat watches, then is off after it.
            let b = a - 1.3;
            let bx = -6.0 * u + (w * 0.5 + 30.0 * u) * ease(b / 1.1) + b.max(0.0) * 90.0 * u * (b > 1.1) as u8 as f32;
            let by = rim - 6.0 * u + (b * 7.0).sin() * 2.0 * u;
            butterfly(canvas, bx, by, u, a, c.rose, c.iris, ink);
            dir = if bx < cx { -1.0 } else { 1.0 };
            if b > 0.15 && b < 0.3 {
                pose.crouch = 0.8;
            }
            if b > 0.75 {
                pose.crouch = ((b - 0.75) / 0.15).clamp(0.0, 1.0);
            }
            if b > 0.9 {
                // Leap, and away to the right.
                let run = (b - 0.9) / 0.5;
                inside = run < 0.15;
                dir = 1.0;
                pose.crouch = 0.0;
                pose.lift = (run.min(0.4) / 0.4 * PI).sin() * 4.0 * u;
                pose.step = a * 24.0;
                x = cx + run * run * (w * 0.6);
                y = sitting - 2.0 * u + run.min(1.0) * 4.0 * u;
            }
        }
    }
    if a >= 0.25 {
        cut = cut.max(0.0);
    }

    // The old screen, below the line.
    if cut < h {
        canvas.with_clip(Rect::new(0.0, cut, w, h - cut), |canvas| {
            canvas.pixels(&still.rgba, still.width, still.height, bounds);
        });
        if cut > 0.0 {
            // The torn edge: ink, and the new theme's colours in a band.
            for (k, color) in [ink, c.rose, c.gold, c.iris].iter().enumerate() {
                canvas.fill(Rect::new(0.0, cut + k as f32 * 3.0, w, 3.0), 0.0, *color);
            }
        }
    }

    // Behind the cat: the box's open flaps and its dark inside.
    let half = 5.5 * u;
    let front = Rect::new(cx - half, rim, half * 2.0, 6.0 * u);
    let card = c.gold.mix(c.base, 0.15);
    let flaps = [
        [(cx - half, rim), (cx - half - 3.0 * u, rim - 2.4 * u), (cx - half - 1.2 * u, rim - 3.4 * u), (cx - half + 2.6 * u, rim)],
        [(cx + half, rim), (cx + half + 3.0 * u, rim - 2.4 * u), (cx + half + 1.2 * u, rim - 3.4 * u), (cx + half - 2.6 * u, rim)],
    ];
    for flap in flaps {
        canvas.polygon(&flap.map(|(x, y)| (x + 0.3 * u, y + 0.3 * u)), ink);
        canvas.polygon(&flap, card.mix(c.base, 0.2));
    }
    canvas.fill(Rect::new(front.x, rim - 1.0 * u, front.w, 1.0 * u), 0.0, card.mix(ink, 0.55));
    if !inside {
        draw_front(canvas, front, card, c.rose, ink, u);
        cat(canvas, x, y, u, dir, since, c.gold, ink, pose);
    } else {
        cat(canvas, x, y, u, dir, since, c.gold, ink, pose);
        draw_front(canvas, front, card, c.rose, ink, u);
    }
}

/// The box's front: card, a strip of tape, a little label; inked, on its
/// shadow.
fn draw_front(canvas: &mut Canvas<'_>, front: Rect, card: Rgba, label: Rgba, ink: Rgba, u: f32) {
    canvas.fill(front.translate(0.6 * u, 0.6 * u), 0.0, ink);
    canvas.fill(front, 0.0, card);
    canvas.fill(Rect::new(front.center().0 - 0.8 * u, front.y, 1.6 * u, front.h), 0.0, card.mix(Rgba::rgb(255, 255, 255), 0.25));
    let tag = Rect::new(front.x + 1.2 * u, front.y + 2.6 * u, 2.6 * u, 1.8 * u);
    canvas.fill(tag, 0.0, label);
    canvas.ink(tag, 0.0);
    canvas.ink(front, 0.0);
}

/// A butterfly at (`x`, `y`), its wings beating.
#[allow(clippy::too_many_arguments)]
fn butterfly(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, t: f32, a: Rgba, b: Rgba, ink: Rgba) {
    let u = u * 1.7;
    let beat = (t * 22.0).sin().abs().max(0.2);
    for (side, color) in [(-1.0f32, a), (1.0, b)] {
        let wing = [(x, y), (x + side * 1.8 * u * beat, y - 1.6 * u), (x + side * 1.6 * u * beat, y + 0.9 * u)];
        canvas.polygon(&wing.map(|(p, q)| (p + 0.25 * u, q + 0.25 * u)), ink);
        canvas.polygon(&wing, color);
    }
    canvas.fill(Rect::new(x - 0.2 * u, y - 0.9 * u, 0.4 * u, 1.8 * u), 0.2 * u, ink);
}

/// Leaving the lock: what was under it shown again from the bottom up,
/// `t` (`0..=1`) of the way, behind a band in the theme's colours.
pub fn lift(canvas: &mut Canvas<'_>, theme: &Theme, still: &crate::still::Still, t: f32) {
    let bounds = canvas.bounds();
    let (w, h) = (bounds.w, bounds.h);
    let c = &theme.colors;
    let line = h * (1.0 - Easing::InOutCubic.apply(t.clamp(0.0, 1.0)));
    if line < h {
        canvas.with_clip(Rect::new(0.0, line, w, h - line), |canvas| {
            canvas.pixels(&still.rgba, still.width, still.height, bounds);
        });
    }
    if t > 0.0 && t < 1.0 {
        for (k, color) in [kirei_core::look::ink(), c.rose, c.gold, c.iris].iter().enumerate() {
            canvas.fill(Rect::new(0.0, line - (k + 1) as f32 * 3.0, w, 3.0), 0.0, *color);
        }
    }
}
