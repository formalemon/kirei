//! kirei's cat with its paint roller, rolling something new down the
//! screen over a still of what was there: the theme switch, and the lock.

use kirei_core::{Easing, Rgba, Theme};

use crate::{Canvas, Rect};

/// How long the cat takes to land on its roller.
pub const ARRIVE: f32 = 0.5;

/// The old screen `still`, and kirei's cat painting the new theme over
/// it. `since`: seconds since it began; `rolled`: how far (`0..=1`) the
/// roll down the screen has gone, once the new theme is ready under it.
///
/// A paint roller in the new theme's colours unrolls across the top, and
/// the cat drops onto it at the middle. It sits, tail going, while the
/// theme changes out of sight; then it runs on the roller as on a log, and
/// the roller rolls down the screen, leaving the new theme behind it.
pub fn roll(canvas: &mut Canvas<'_>, theme: &Theme, still: &crate::still::Still, since: f32, rolled: f32) {
    let bounds = canvas.bounds();
    let (w, h) = (bounds.w, bounds.h);
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let u = (h * 0.0065).clamp(4.5, 8.0);
    let drum = u * 6.0;
    // It starts low enough for the cat on it to show at the top.
    let start = u * 10.0;
    // The roller's top edge: at the top of the screen, then down past the
    // bottom, the cat on it too.
    let p = Easing::InOutCubic.apply(rolled.clamp(0.0, 1.0));
    let top = start + p * (h - start + drum * 2.5);
    // The old screen, below the roller's middle (all of it, until it rolls).
    let cut = if rolled > 0.0 { (top + drum / 2.0).max(0.0) } else { 0.0 };
    if cut < h {
        canvas.with_clip(Rect::new(0.0, cut, w, h - cut), |canvas| {
            canvas.pixels(&still.rgba, still.width, still.height, bounds);
        });
    }
    // The roller unrolls from the middle out.
    let open = Easing::OutCubic.apply((since / 0.3).clamp(0.0, 1.0));
    let span = w * open;
    let body = Rect::new((w - span) / 2.0, top, span, drum);
    if body.w < 1.0 {
        return;
    }
    // Paw prints in the wet paint, down the middle behind the roller:
    // one every so often, left and right in turn, fading as it ends.
    if rolled > 0.0 {
        let fade = 1.0 - ((rolled - 0.85) / 0.15).clamp(0.0, 1.0);
        let gap = u * 4.5;
        let mut y = start + drum + gap;
        let mut k = 0;
        while y < top - gap * 0.5 {
            let x = w / 2.0 + if k % 2 == 0 { -1.3 * u } else { 1.3 * u };
            paw(canvas, x, y, u * 0.55, ink.alpha(0.35 * fade));
            y += gap;
            k += 1;
        }
    }
    canvas.fill(body.translate(0.0, 7.0), 0.0, ink);
    canvas.fill(body, 0.0, c.rose);
    // Bands round the drum, turning as it rolls: each a stripe in the new
    // theme's colours, squeezed toward the drum's edges.
    let turn = top / drum * 1.4;
    for (k, color) in [c.gold, c.iris, c.foam].iter().enumerate() {
        let a = turn + k as f32 * 2.1;
        if a.cos() < 0.0 {
            continue;
        }
        let y = body.y + body.h * (0.5 - 0.42 * a.sin());
        let thick = body.h * 0.16 * a.cos().max(0.2);
        canvas.fill(Rect::new(body.x, y - thick / 2.0, body.w, thick), 0.0, *color);
    }
    canvas.ink(body, 0.0);
    // The cat: dropping onto the roller, then sitting, then running on it.
    let drop = Easing::OutCubic.apply(((since - 0.12) / (ARRIVE - 0.12)).clamp(0.0, 1.0));
    if drop <= 0.0 {
        return;
    }
    let running = rolled > 0.0;
    let pose = crate::cat::Pose {
        lift: (1.0 - drop) * (body.y + 12.0 * u),
        crouch: 0.0,
        paw: if drop >= 1.0 { 1.0 } else { 0.0 },
        step: if running { since * 22.0 } else { 0.0 },
    };
    crate::cat::cat(canvas, w / 2.0, body.y, u, 1.0, since, c.gold, ink, pose);
    // The roller's handle, once the cat is down: a rod up from the drum's
    // axle, bent over to a grip in the cat's raised paw.
    if drop >= 1.0 {
        let post = w / 2.0 + 9.0 * u;
        let (gx, gy) = (w / 2.0 + 5.6 * u, body.y - 2.2 * u);
        let rod = 0.7 * u;
        canvas.fill(Rect::new(post - rod / 2.0, gy - rod / 2.0, rod, body.y + body.h * 0.5 - gy), 0.0, ink);
        canvas.fill(Rect::new(gx, gy - rod / 2.0, post - gx, rod), 0.0, ink);
        let grip = Rect::new(gx - 0.2 * u, gy - 0.8 * u, 2.2 * u, 1.6 * u);
        canvas.fill(grip.inset(-0.35 * u), 0.0, ink);
        canvas.fill(grip, 0.0, c.iris);
    }
}

/// A paw print at (`x`, `y`), `s` across: a pad and four toes.
fn paw(canvas: &mut Canvas<'_>, x: f32, y: f32, s: f32, color: Rgba) {
    canvas.circle(x, y, s, color);
    for (dx, dy) in [(-1.1, -1.3), (-0.4, -1.8), (0.4, -1.8), (1.1, -1.3)] {
        canvas.circle(x + dx * s, y + dy * s, s * 0.42, color);
    }
}

