//! The bar's stage: the piece in the middle, there only while something is
//! going on. Music playing: a beach, its waves rolling in. Kept awake: a cat
//! running a loop after a butterfly.

use kirei_core::Rgba;
use kirei_ui::{Canvas, Rect};

/// A beach in `rect`, `t` seconds in: the sea on the left, its waves
/// rolling in onto the sand and drawing back, a line of foam along their
/// edge and wet sand where they have been.
pub fn beach(canvas: &mut Canvas<'_>, rect: Rect, t: f32, c: &kirei_core::Palette, sea: f32, rolling: bool) {
    canvas.with_clip(rect, |canvas| shore(canvas, rect, t, c, sea, rolling));
}

fn shore(canvas: &mut Canvas<'_>, rect: Rect, t: f32, c: &kirei_core::Palette, sea: f32, rolling: bool) {
    let ink = kirei_core::look::ink();
    // Dry sand everywhere first.
    canvas.fill(rect, 0.0, c.gold.mix(c.base, 0.25));
    // Where the water reaches: in and out, a slow breath with a ripple.
    // Rolling (music playing): waves in and out. Otherwise the sea only
    // laps at the sand.
    let swell = if rolling { sea * 0.38 } else { sea * 0.05 };
    let reach = |t: f32| sea + swell * (t * 1.1).sin() + sea * 0.07 * (t * 2.7).sin();
    let shore = |y: f32, at: f32| {
        let f = (y - rect.y) / rect.h;
        rect.x + rect.w * at + (f * 6.0 + t * 3.0).sin() * rect.h * 0.08 - f * rect.h * 0.25
    };
    let rows = (rect.h / 2.0).ceil() as usize;
    let now = reach(t);
    let before = reach(t - 0.6).max(now);
    for i in 0..rows {
        let y = rect.y + i as f32 * 2.0;
        // Wet sand, where the wave was a moment ago.
        let wet = shore(y, before) - rect.x;
        canvas.fill(Rect::new(rect.x, y, wet.max(0.0), 2.0), 0.0, c.gold.mix(c.base, 0.55));
        // The sea, deepening away from the shore.
        let edge = shore(y, now);
        let sea = edge - rect.x;
        canvas.fill(Rect::new(rect.x, y, sea.max(0.0), 2.0), 0.0, c.foam.mix(c.iris, 0.45));
        canvas.fill(Rect::new(rect.x, y, (sea * 0.55).max(0.0), 2.0), 0.0, c.iris.mix(c.base, 0.35));
        // Foam along the edge.
        canvas.fill(Rect::new(edge - 2.5, y, 3.0, 2.0), 0.0, c.text.alpha(0.9));
    }
    // Crests rolling in toward the shore.
    for k in 0..if rolling { 3 } else { 0 } {
        let k = k as f32;
        let p = ((t * 0.35 + k / 3.0) % 1.0).powf(0.8);
        let x = rect.x + (shore(rect.y, now) - rect.x) * p;
        let y = rect.y + rect.h * (0.25 + 0.25 * k);
        let w = rect.w * 0.12 * (1.0 - p * 0.5);
        let left = (x - w).max(rect.x + 2.0);
        if x > left {
            canvas.fill(Rect::new(left, y, x - left, 1.5), 0.0, c.text.alpha(0.55 * (1.0 - p)));
        }
    }
    // A little sun, low over the water.
    canvas.circle(rect.x + rect.w * 0.12, rect.y + rect.h * 0.28, rect.h * 0.16, c.rose.mix(c.gold, 0.4));
    // Inked all round, like every piece.
    let e = 1.5;
    canvas.fill(Rect::new(rect.x, rect.y, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.bottom() - e, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.y, e, rect.h), 0.0, ink);
    canvas.fill(Rect::new(rect.right() - e, rect.y, e, rect.h), 0.0, ink);
}

/// Where the wet sand ends at its furthest: the sea's reach plus its
/// swell, as a share of the width. The cat keeps to the dry sand past it.
pub fn dry_from(sea: f32, rolling: bool) -> f32 {
    sea + if rolling { sea * 0.38 } else { sea * 0.05 } + sea * 0.07 + 0.04
}

/// A cat running a loop in `rect` after a butterfly, `t` seconds in. The
/// loop is seen from the side, so it is a flat ellipse: on its far side
/// both are a little smaller and drawn first.
pub fn chase(canvas: &mut Canvas<'_>, rect: Rect, t: f32, fur: Rgba, wings: Rgba) {
    let ink = kirei_core::look::ink();
    let (cx, cy) = rect.center();
    let u = (rect.h / 10.0).max(1.0);
    let rx = rect.w / 2.0 - 6.0 * u;
    let ry = rect.h * 0.14;
    let a_cat = t * 1.5;
    let a_fly = a_cat + 0.85;
    let at = |a: f32| (cx + rx * a.cos(), cy + rect.h * 0.26 + ry * a.sin());
    // Depth: the far side (sin < 0) is smaller.
    let scale = |a: f32| 0.82 + 0.18 * (a.sin() * 0.5 + 0.5);
    let facing = |a: f32| if a.sin() < 0.0 { 1.0 } else { -1.0 };
    let draw_cat = |canvas: &mut Canvas<'_>| {
        let (x, y) = at(a_cat);
        cat(canvas, x, y, u * scale(a_cat), facing(a_cat), t, fur, ink);
    };
    let draw_fly = |canvas: &mut Canvas<'_>| {
        let (x, y) = at(a_fly);
        let flutter = (t * 5.0).sin() * u * 1.6;
        butterfly(canvas, x, y - 3.5 * u + flutter, u * scale(a_fly), t, wings, ink);
    };
    if a_cat.sin() < a_fly.sin() {
        draw_cat(canvas);
        draw_fly(canvas);
    } else {
        draw_fly(canvas);
        draw_cat(canvas);
    }
}

/// A chibi cat, its feet at (`x`, `y`), trotting toward `dir` (`1`
/// right, `-1` left): a big round head with pointed ears, shining eyes and
/// a blush, a round little body on stubby legs, and a tail curling up at
/// the tip. Every few seconds it hops, paws up, after the butterfly.
#[allow(clippy::too_many_arguments)]
fn cat(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, dir: f32, t: f32, fur: Rgba, ink: Rgba) {
    let line = (u * 0.35).max(1.0);
    let mx = |ox: f32| x + ox * dir;
    let blush = Rgba::rgb(255, 140, 170);
    let stride = t * 12.0;
    // A hop every 2.4 s, a short arc.
    let hop_p = ((t % 2.4) - 2.0) / 0.4;
    let hop = if (0.0..1.0).contains(&hop_p) { (hop_p * std::f32::consts::PI).sin() * 2.2 * u } else { 0.0 };
    let bob = stride.sin().abs() * 0.35 * u + hop;
    let body_cy = y - 2.2 * u - bob;
    // Tail: a few round beads rising behind, the tip curling.
    for k in 0..5 {
        let k = k as f32;
        let sway = (t * 4.0 - k * 0.7).sin() * 0.3 * k * u;
        let (tx, ty) = (mx(-2.6 * u - k * 0.45 * u + if k > 3.0 { 0.5 * u } else { 0.0 }), body_cy - 0.4 * u - k * 0.8 * u);
        canvas.circle(tx + sway * dir, ty, 0.8 * u + line, ink);
        canvas.circle(tx + sway * dir, ty, 0.8 * u, fur);
    }
    // Legs: stubby, paired, stepping; tucked up in a hop.
    for (k, ox) in [(0.0, -1.5), (1.0, -0.6), (1.0, 0.9), (0.0, 1.8)] {
        let lift = if hop > 0.0 { 0.6 * u } else { (stride + k * std::f32::consts::PI).sin().max(0.0) * 0.6 * u };
        let r = Rect::new(mx(ox * u) - 0.5 * u, body_cy + 0.6 * u, u, 1.6 * u - lift + bob - hop * 0.6);
        canvas.fill(r.inset(-line), 0.5 * u + line, ink);
        canvas.fill(r, 0.5 * u, fur);
    }
    // Body: a round loaf.
    let body = Rect::new(x - 2.8 * u, body_cy - 1.5 * u, 5.6 * u, 3.0 * u);
    canvas.fill(body.inset(-line), 1.5 * u + line, ink);
    canvas.fill(body, 1.5 * u, fur);
    // Head: big and round, ahead and above.
    let (hx, hy) = (mx(2.6 * u), body_cy - 2.4 * u);
    let r = 2.4 * u;
    let ear = |canvas: &mut Canvas<'_>, side: f32, grow: f32, color: Rgba| {
        let bx = hx + side * 1.4 * u * dir;
        canvas.polygon(
            &[(bx - 1.0 * u - grow, hy - 1.2 * u), (bx + side * 0.3 * u * dir, hy - r - 0.7 * u - grow * 1.5), (bx + 1.0 * u + grow, hy - 1.2 * u)],
            color,
        );
    };
    for side in [-1.0, 1.0] {
        ear(canvas, side, line, ink);
        ear(canvas, side, 0.0, fur);
    }
    canvas.circle(hx, hy, r + line, ink);
    canvas.circle(hx, hy, r, fur);
    // Inner ears.
    for side in [-1.0f32, 1.0] {
        let bx = hx + side * 1.4 * u * dir;
        canvas.polygon(&[(bx - 0.45 * u, hy - 1.8 * u), (bx + side * 0.2 * u * dir, hy - r - 0.1 * u), (bx + 0.45 * u, hy - 1.8 * u)], blush.alpha(0.8));
    }
    // Eyes: big, with a shine; a blink now and then.
    let blink = (t % 3.7) > 3.55;
    for ox in [0.1, 1.5] {
        let ex = hx + ox * u * dir;
        let ey = hy - 0.1 * u;
        if blink {
            canvas.fill(Rect::new(ex - 0.45 * u, ey, 0.9 * u, line), 0.0, ink);
        } else {
            canvas.circle(ex, ey, 0.55 * u, ink);
            canvas.circle(ex + 0.2 * u * dir, ey - 0.2 * u, 0.2 * u, Rgba::rgb(255, 255, 255));
        }
    }
    // Blush and a tiny mouth.
    canvas.circle(hx - 0.7 * u * dir, hy + 0.9 * u, 0.45 * u, blush.alpha(0.6));
    canvas.circle(hx + 2.0 * u * dir, hy + 0.9 * u, 0.4 * u, blush.alpha(0.6));
    canvas.fill(Rect::new(hx + 0.8 * u * dir - 0.25 * u, hy + 0.75 * u, 0.5 * u, line * 0.8), 0.0, ink);
}

/// A butterfly at (`x`, `y`), its wings beating at `t`.
fn butterfly(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, t: f32, wings: Rgba, ink: Rgba) {
    let beat = (t * 22.0).sin().abs().max(0.2);
    for side in [-1.0f32, 1.0] {
        let reach = side * 2.2 * u * beat;
        let upper = [(x, y - 0.2 * u), (x + reach, y - 2.0 * u), (x + reach * 0.9, y + 0.1 * u)];
        let lower = [(x, y), (x + reach * 0.75, y + 1.6 * u), (x + reach * 0.3, y + 1.5 * u)];
        let grow = |shape: [(f32, f32); 3]| shape.map(|(a, b)| (x + (a - x) * 1.25 + side * 0.6, y + (b - y) * 1.25));
        canvas.polygon(&grow(upper), ink);
        canvas.polygon(&grow(lower), ink);
        canvas.polygon(&upper, wings);
        canvas.polygon(&lower, wings.mix(Rgba::rgb(255, 255, 255), 0.35));
    }
    canvas.fill(Rect::new(x - 0.35 * u, y - 1.2 * u, 0.7 * u, 2.6 * u), 0.0, ink);
    // Antennae.
    canvas.fill(Rect::new(x - 0.8 * u, y - 2.0 * u, 0.4 * u, 0.8 * u), 0.0, ink);
    canvas.fill(Rect::new(x + 0.4 * u, y - 2.0 * u, 0.4 * u, 0.8 * u), 0.0, ink);
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// Frames of the stage, large, when KIREI_PREVIEW names a folder.
    #[test]
    fn stage_frames() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-stage"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let dir = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        let theme = ctx.themes.get("vapor-sunset").unwrap().clone();
        let c = theme.colors.clone();
        for (n, t) in [0.0f32, 0.5, 1.2, 2.1, 3.0].into_iter().enumerate() {
            let image = Offscreen::render(&mut text, (300, 36), 4, |canvas| {
                canvas.fill(Rect::new(0.0, 0.0, 300.0, 36.0), 0.0, c.surface);
                let scene = Rect::new(4.0, 4.0, 292.0, 28.0);
                beach(canvas, scene, t, &c, 0.22, true);
                let dry = scene.x + scene.w * dry_from(0.22, true);
                chase(canvas, Rect::new(dry, scene.y, scene.right() - dry, scene.h), t, c.gold, c.iris);
            });
            if let Some(dir) = &dir {
                image.save_png(dir.join(format!("stage-{n}.png"))).unwrap();
            }
        }
    }
}
