//! kirei's cat changing what's on screen: the theme switch and the lock.
//! The cat comes out of its place on the bar, yawns, hops out and falls
//! down the screen — what was there goes with it — leaps back up, and is
//! soon off after a butterfly.

use std::f32::consts::PI;

use kirei_core::{Easing, Theme};

use crate::{
    Canvas, Rect,
    cat::{Coat, Pose, butterfly, cat},
};

/// Seconds from the start until the cat has yawned and can go.
pub const READY: f32 = 1.7;
/// Seconds from the go until it's all over.
pub const END: f32 = 2.8;

fn ease(x: f32) -> f32 {
    Easing::OutCubic.apply(x.clamp(0.0, 1.0))
}

/// The bar's stage, where the cat lives while the machine is kept awake:
/// in the middle of a bar `bar_height` tall, on a screen `width` wide.
pub fn home(width: f32, bar_height: f32) -> Rect {
    use kirei_core::style::edge;
    let strip_h = (bar_height - edge::ISLAND_INSET - 5.0).max(12.0);
    let wide = strip_h * 5.4;
    let centre = edge::SCREEN + (width - 2.0 * edge::SCREEN - 4.0) / 2.0;
    Rect::new((centre - wide / 2.0).round(), edge::ISLAND_INSET, wide.round(), strip_h)
}

/// The old screen `still` and the cat over it. `home`: the bar's stage, where
/// the cat starts and ends; `since`: seconds since it began; `after`:
/// seconds since the go (the new screen ready underneath), once given.
///
/// The stage opens in the bar and the cat peeks up from its sand and
/// yawns. Then it hops out, growing as it comes, and falls down the screen,
/// the old screen going with it; it comes back in at the top, dropping into its
/// sand, and is soon off after a butterfly along the bar.
pub fn scene(canvas: &mut Canvas<'_>, theme: &Theme, still: &crate::still::Still, home: Rect, since: f32, after: Option<f32>) {
    let bounds = canvas.bounds();
    let (w, h) = (bounds.w, bounds.h);
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let a = after.unwrap_or(-1.0);
    let sand = home.inset_xy(5.0, 4.0);
    let small = (sand.h / 9.0).max(1.5);
    let big = (h * 0.0075).clamp(5.0, 9.0);
    let ground = sand.bottom() - 1.2 * small;
    let cx = sand.center().0;

    let mut u = small;
    let mut x = cx;
    let mut y = sand.bottom() + 8.0 * small + (ground - sand.bottom() - 8.0 * small) * ease((since - 0.25) / 0.3);
    let mut dir = 1.0;
    let mut pose = Pose::default();
    let mut clipped = true;
    let mut cut = 0.0f32;
    let mut fly = None;
    if a < 0.0 {
        // Peeking up out at you, then a yawn.
        pose.turn = 1.0;
        let yawn = since - 0.6;
        if (0.0..1.0).contains(&yawn) {
            pose.yawn = (yawn / 1.0 * PI).sin().min(0.85) / 0.85;
            pose.nod = -0.2 * pose.yawn;
        }
    } else if a < 0.25 {
        // A hop up out of the sand, growing as it comes: down on its
        // haunches, then stretched tall as it goes.
        let up = ease(a / 0.25);
        y = ground - up * 5.0 * small;
        u = small + (big - small) * up * 0.5;
        clipped = up < 0.3;
        pose.crouch = (1.0 - up) * 0.6;
        pose.squash = 0.5 * (1.0 - up / 0.3).max(0.0) - 0.45 * (up * PI).sin();
        pose.turn = 1.0 - up;
        pose.tail = up;
    } else if a < 0.85 {
        // Falling down the screen, splayed, ears blown back; the old
        // screen goes with it.
        let f = (a - 0.25) / 0.6;
        let apex = ground - 5.0 * small;
        y = apex + (h + 14.0 * big - apex) * f * f;
        u = small + (big - small) * (0.5 + 0.5 * ease(f / 0.4));
        clipped = false;
        pose.leap = ease(f / 0.25) * 0.85;
        pose.ears = -0.7 * ease(f / 0.3);
        pose.tail = 1.0;
        pose.lash = 1.2;
        pose.nod = -0.2;
        cut = y - 2.0 * u;
    } else if a < 1.35 {
        // Out of the bottom, back in at the top, as though the screen were
        // one sheet rolled round: falling into the sand.
        let f = (a - 0.85) / 0.5;
        // Coming in fast, as it left, so it is in sight soon after the
        // change rather than a long beat of empty screen.
        let from = -9.0 * big;
        y = from + (ground - from) * f * (1.6 - 0.6 * f);
        u = big + (small - big) * ease(f);
        clipped = f > 0.97;
        pose.leap = 0.85 * (1.0 - f);
        pose.ears = -0.7 * (1.0 - f);
        pose.tail = 1.0 - f;
        cut = h;
    } else {
        cut = h;
        y = ground;
        // Landed, a little squash; then a butterfly along the bar.
        let b = a - 1.35;
        pose.crouch = (1.0 - b / 0.15).clamp(0.0, 1.0) * 0.7;
        pose.squash = 0.45 * (1.0 - b / 0.12).clamp(0.0, 1.0);
        pose.ears = (b / 0.2).clamp(0.0, 1.0);
        pose.nod = -0.3 * (b / 0.2).clamp(0.0, 1.0);
        let bx = home.x - 20.0 + (cx - home.x + 20.0 + home.w * 0.3) * ease(b / 0.7) + (b - 0.7).max(0.0) * 500.0;
        let by = home.y + home.h * 0.35 + (b * 9.0).sin() * home.h * 0.18;
        fly = Some((bx, by));
        dir = if bx < x { -1.0 } else { 1.0 };
        if b > 0.55 {
            pose.crouch = ((b - 0.55) / 0.15).clamp(0.0, 1.0);
        }
        if b > 0.7 {
            // Off after it, out of sight past the side of its sand; then
            // the stage folds away behind it.
            let run = b - 0.7;
            dir = 1.0;
            pose.crouch = 1.0 - ease(run / 0.08);
            pose.nod = 0.0;
            pose.stride = 1.0;
            pose.gallop = 1.0;
            pose.tail = -0.2;
            x = cx + run * run * 900.0;
            pose.step = (x - cx) / (5.0 * u) * std::f32::consts::TAU;
        }
    }

    // The old screen, below the line, its edge inked and banded.
    if cut < h {
        canvas.with_clip(Rect::new(0.0, cut, w, h - cut), |canvas| {
            canvas.pixels(&still.rgba, still.width, still.height, bounds);
        });
        if cut > 0.0 {
            for (k, color) in [ink, c.rose, c.gold, c.iris].iter().enumerate() {
                canvas.fill(Rect::new(0.0, cut + k as f32 * 3.0, w, 3.0), 0.0, *color);
            }
        }
    }

    // The stage, as the bar draws it: opening from the middle at first,
    // folding away at the end.
    let open = ease(since / 0.3) * (1.0 - ease((a - 2.45) / 0.3));
    if open > 0.02 {
        let wide = home.w * open;
        let stage = Rect::new(home.center().0 - wide / 2.0, home.y, wide, home.h);
        let o = 3.0;
        canvas.fill(Rect::new(stage.x + o, stage.bottom(), stage.w, o), 0.0, ink);
        canvas.fill(Rect::new(stage.right(), stage.y + o, o, stage.h - o), 0.0, ink);
        canvas.fill(stage, 0.0, c.surface);
        canvas.ink(stage, 0.0);
        let inner = stage.inset_xy(5.0, 4.0);
        if inner.w > 2.0 {
            canvas.fill(inner, 0.0, c.gold.mix(c.base, 0.25));
            for k in 0..10 {
                let f = k as f32;
                let gx = inner.x + inner.w * ((f * 0.618) % 1.0);
                let gy = inner.y + inner.h * ((f * 0.382 + 0.1) % 0.9);
                canvas.fill(Rect::new(gx, gy, 1.5, 1.5), 0.0, c.gold.mix(c.base, 0.5));
            }
        }
    }
    if let Some((bx, by)) = fly {
        butterfly(canvas, bx, by, small, a, c.rose, c.iris, ink);
    }
    let coat = Coat::of(c);
    // The sand hides the cat below its floor and past its sides, never
    // above: so its head stays whole as it rises, and nothing pops when
    // it leaves the clip or drops back into it.
    if clipped {
        canvas.with_clip(Rect::new(sand.x, 0.0, sand.w, sand.bottom()), |canvas| cat(canvas, x, y, u, dir, since, coat, pose));
    } else {
        cat(canvas, x, y, u, dir, since, coat, pose);
    }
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

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};

    use super::*;
    use crate::{Offscreen, TextEngine, still::Still};

    /// The cat's roll at moments along it, when KIREI_PREVIEW names a
    /// folder: peeking, yawning, hopping out, falling, back in, landed, off
    /// after the butterfly.
    #[test]
    fn roll_frames() {
        let Some(dir) = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from) else {
            return;
        };
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-roller"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let (w, h) = (960u32, 540u32);
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let theme = ctx.themes.get(theme).expect("a built-in theme").clone();
            let c = theme.colors.clone();
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for _ in 0..w {
                    let k = c.overlay.mix(c.iris, y as f32 / h as f32 * 0.5);
                    rgba.extend_from_slice(&[k.r, k.g, k.b, 255]);
                }
            }
            let still = Still { name: None, width: w, height: h, rgba };
            for (n, (since, after)) in [(0.5, None), (1.2, None), (1.8, Some(0.12)), (2.3, Some(0.5)), (2.85, Some(1.05)), (3.1, Some(1.4)), (3.6, Some(1.95))].into_iter().enumerate() {
                let image = Offscreen::render(&mut text, (w, h), 1, |canvas| {
                    canvas.fill(Rect::new(0.0, 0.0, w as f32, h as f32), 0.0, c.base);
                    scene(canvas, &theme, &still, home(w as f32, 36.0), since, after);
                });
                image.save_png(dir.join(format!("roll-{}-{n}.png", theme.name.to_lowercase().replace(' ', "-")))).expect("the preview is written");
            }
        }
    }
}
