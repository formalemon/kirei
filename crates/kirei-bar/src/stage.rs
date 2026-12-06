//! The bar's stage: the piece in the middle, there only while something is
//! going on. Music playing: a beach seen from above, surfboards landing on
//! its sand, then its waves rolling in. Kept awake: a ball of wool rolls in,
//! a curious cat peeks round the edge, pounces, and plays with it.

use std::f32::consts::{PI, TAU};

use kirei_core::Rgba;
use kirei_ui::{Canvas, Rect};

fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn out_cubic(x: f32) -> f32 {
    1.0 - (1.0 - clamp01(x)).powi(3)
}

fn out_back(x: f32) -> f32 {
    let x = clamp01(x);
    let c = 1.6;
    1.0 + (c + 1.0) * (x - 1.0).powi(3) + c * (x - 1.0).powi(2)
}

/// A beach seen from above in `rect`: `t` the clock, `since` seconds
/// since it came. The sand first, then surfboards dropping onto it, then the
/// sea rolling in from the left: in and out while `rolling` (music
/// playing), only lapping otherwise.
#[allow(clippy::too_many_arguments)]
pub fn beach(canvas: &mut Canvas<'_>, rect: Rect, t: f32, since: f32, c: &kirei_core::Palette, sea: f32, rolling: bool, boards: Option<f32>) {
    canvas.with_clip(rect, |canvas| shore(canvas, rect, t, since, c, sea, rolling, boards));
}

#[allow(clippy::too_many_arguments)]
fn shore(canvas: &mut Canvas<'_>, rect: Rect, t: f32, since: f32, c: &kirei_core::Palette, sea: f32, rolling: bool, boards: Option<f32>) {
    let ink = kirei_core::look::ink();
    canvas.fill(rect, 0.0, c.gold.mix(c.base, 0.25));
    // A few darker grains in the sand.
    for k in 0..14 {
        let f = k as f32;
        let gx = rect.x + rect.w * ((f * 0.618) % 1.0);
        let gy = rect.y + rect.h * ((f * 0.382 + 0.1) % 0.9);
        canvas.fill(Rect::new(gx, gy, 1.5, 1.5), 0.0, c.gold.mix(c.base, 0.5));
    }
    // The sea arrives after the boards.
    let come = out_cubic((since - 1.1) / 1.2);
    let swell = if rolling { sea * 0.38 } else { sea * 0.05 };
    let reach = |t: f32| (sea + swell * (t * 1.1).sin() + sea * 0.07 * (t * 2.7).sin()) * come;
    let shore = |y: f32, at: f32| {
        let f = (y - rect.y) / rect.h;
        rect.x + rect.w * at + (f * 6.0 + t * 3.0).sin() * rect.h * 0.08 * come - f * rect.h * 0.25 * come
    };
    if come > 0.0 {
        let rows = (rect.h / 2.0).ceil() as usize;
        let now = reach(t);
        let before = reach(t - 0.6).max(now);
        for i in 0..rows {
            let y = rect.y + i as f32 * 2.0;
            let wet = shore(y, before) - rect.x;
            canvas.fill(Rect::new(rect.x, y, wet.max(0.0), 2.0), 0.0, c.gold.mix(c.base, 0.55));
            let edge = shore(y, now);
            let water = edge - rect.x;
            if water > 0.0 {
                canvas.fill(Rect::new(rect.x, y, water, 2.0), 0.0, c.foam.mix(c.iris, 0.45));
                canvas.fill(Rect::new(rect.x, y, water * 0.55, 2.0), 0.0, c.iris.mix(c.base, 0.35));
                canvas.fill(Rect::new(edge - 2.5, y, 3.0, 2.0), 0.0, c.text.alpha(0.9));
            }
        }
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
    }
    // Surfboards lying on the dry sand, dropping in one after another.
    if let Some(from) = boards {
        let colors = [c.rose, c.foam, c.gold.mix(c.love, 0.4)];
        for (k, color) in colors.iter().enumerate() {
            let p = out_back((since - 0.35 - k as f32 * 0.18) / 0.4);
            if p <= 0.08 {
                continue;
            }
            let cx = from + (k as f32 + 0.5) * rect.h * 0.42;
            let cy = rect.y + rect.h * 0.5 + if k % 2 == 0 { -2.0 } else { 2.0 };
            let (bw, bh) = (rect.h * 0.24, rect.h * 0.78 * p);
            let tilt = [-18.0, 12.0, -6.0][k];
            canvas.with_tilt(tilt, cx, cy, |canvas| {
                let board = Rect::new(cx - bw / 2.0, cy - bh / 2.0, bw, bh);
                canvas.fill(board.translate(2.0, 2.0), bw / 2.0, kirei_core::look::cast());
                canvas.fill(board.inset(-1.2), bw / 2.0 + 1.2, ink);
                canvas.fill(board, bw / 2.0, *color);
                // The stripe down its middle.
                canvas.fill(Rect::new(cx - 0.6, board.y + 3.0, 1.2, (bh - 6.0).max(0.0)), 0.0, Rgba::rgb(255, 255, 255).alpha(0.8));
            });
        }
    }
    let e = 1.5;
    canvas.fill(Rect::new(rect.x, rect.y, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.bottom() - e, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.y, e, rect.h), 0.0, ink);
    canvas.fill(Rect::new(rect.right() - e, rect.y, e, rect.h), 0.0, ink);
}

/// Where the sand is the cat's: past the furthest wet sand, and past the
/// surfboards when they are there. A share of the width.
pub fn dry_from(sea: f32, rolling: bool) -> f32 {
    sea + if rolling { sea * 0.38 } else { sea * 0.05 } + sea * 0.07 + 0.04
}

/// How a cat holds itself.
#[derive(Clone, Copy, Default)]
struct Pose {
    /// Up off the ground.
    lift: f32,
    /// Low at the front, rump up, before a pounce (0..1).
    crouch: f32,
    /// A front paw out, batting (0..1).
    paw: f32,
    /// Legs stepping.
    step: f32,
}

/// A ball of wool in `rect`'s sand and the cat that finds it.
/// `since`: seconds since the stage came. The ball rolls in; the cat
/// peeks round the right edge, wiggles, pounces, and plays: batting the
/// ball to and fro, running round it, pouncing on it. `leaving`: seconds
/// since keep-awake was turned off: a feather on a fishing rod dangles
/// down, the cat looks, leaps at it, and runs off after it.
#[allow(clippy::too_many_arguments)]
pub fn play(canvas: &mut Canvas<'_>, rect: Rect, t: f32, since: f32, leaving: Option<f32>, fur: Rgba, wool: Rgba) {
    canvas.with_clip(rect, |canvas| scene(canvas, rect, t, since, leaving, fur, wool));
}

/// How long the cat takes to run off after the feather.
pub const LEAVING: f32 = 2.6;

#[allow(clippy::too_many_arguments)]
fn scene(canvas: &mut Canvas<'_>, rect: Rect, t: f32, s: f32, leaving: Option<f32>, fur: Rgba, wool: Rgba) {
    let ink = kirei_core::look::ink();
    let u = (rect.h / 9.0).max(1.0);
    let ground = rect.bottom() - 1.2 * u;
    let r = 1.7 * u;
    let home = rect.x + rect.w * 0.3;
    let roll_in = out_cubic(s / 0.7);
    let settled = s >= 3.3;
    // The play goes round: batting (0-3 s), running round the ball
    // (3-6.5 s), pouncing on it (6.5-9 s).
    let p = if settled { (s - 3.3) % 9.0 } else { 0.0 };
    let swing = if settled && p < 3.0 { (p / 3.0 * TAU).sin() * rect.w * 0.12 } else { 0.0 };
    let mut bx = home - (1.0 - roll_in) * (rect.w * 0.45) + swing;
    let by = ground - r;
    // The cat: peeking at the right edge, out, pouncing in.
    let peek = out_cubic((s - 0.8) / 0.5);
    let out = out_cubic((s - 1.8) / 0.4);
    let pounce = clamp01((s - 2.3) / 0.45);
    let start = rect.right() + 3.2 * u - peek * 2.4 * u - out * 2.5 * u;
    let land = bx + 6.3 * u;
    let mut x = start + (land - start) * out_cubic(pounce);
    let mut y = ground;
    let mut dir = -1.0;
    let mut behind = false;
    let mut pose = Pose { step: t * 10.0, ..Pose::default() };
    if s < 2.3 {
        pose.step = 0.0;
        pose.crouch = clamp01((s - 1.9) / 0.3);
        pose.lift = -((s * 30.0).sin() * 0.25 * u * pose.crouch).abs();
    } else if pounce < 1.0 {
        pose.lift = (pounce * PI).sin() * 1.4 * u;
        pose.paw = 1.0;
    } else if p < 3.0 {
        // Batting it to and fro.
        x = bx + 6.3 * u;
        pose.paw = (p / 3.0 * TAU).cos().max(0.0);
        pose.step = t * 10.0 * (p / 3.0 * TAU).sin().abs();
    } else if p < 6.5 {
        // Round the ball, near side and far, a little smaller far off.
        let a = (p - 3.0) / 3.5 * TAU;
        x = bx + a.cos() * 6.3 * u;
        y = ground - a.sin().max(0.0) * 1.2 * u;
        behind = a.sin() > 0.0;
        dir = if a.sin() > 0.0 { -1.0 } else { 1.0 };
        pose.step = t * 14.0;
    } else {
        // Pouncing on it, again and again, the ball hopping too.
        let q = ((p - 6.5) / 0.8 * PI).sin().abs();
        x = bx + 6.3 * u - q * 1.5 * u;
        pose.lift = q * 1.3 * u;
        pose.paw = q;
        pose.step = 0.0;
        bx += q * 0.4 * u;
    }
    // Leaving: a feather on a rod comes down; the cat looks, leaps, and
    // runs off after it.
    let mut feather = None;
    if let Some(l) = leaving {
        let fx0 = rect.x + rect.w * 0.86;
        let drop = out_back(l / 0.5);
        let yank = clamp01((l - 1.3) / 0.4);
        let fx = fx0 + yank * rect.w * 0.4 + (l * 5.0).sin() * u * 0.6 * (1.0 - yank);
        let fy = rect.y + drop * rect.h * 0.25 - yank * rect.h * 0.3;
        feather = Some((fx, fy));
        let stand = x;
        if l < 1.3 {
            // Looking up at it, then a wiggle.
            dir = 1.0;
            behind = false;
            y = ground;
            pose = Pose {
                crouch: clamp01((l - 0.8) / 0.3),
                lift: -((l * 30.0).sin() * 0.25 * u * clamp01((l - 0.8) / 0.3)).abs(),
                ..Pose::default()
            };
            x = stand;
        } else {
            // A leap, and off out of sight to the right.
            let run = clamp01((l - 1.3) / (LEAVING - 1.3));
            dir = 1.0;
            behind = false;
            y = ground;
            x = stand + run * run * (rect.right() + 8.0 * u - stand);
            pose = Pose { lift: ((l - 1.3) / 0.4 * PI).sin().max(0.0) * 1.6 * u, step: t * 16.0, paw: 1.0 - run, crouch: 0.0 };
        }
    }
    // The thread, trailing behind the ball in a lazy curl.
    let angle = (bx - home) / r;
    for k in 1..12 {
        let k = k as f32;
        let tx = bx - r * 0.6 - k * u * 0.55 - u * 0.55;
        let ty = ground - 0.4 * u + (k * 0.9 + t * 1.5).sin() * 0.5 * u;
        canvas.fill(Rect::new(tx, ty, u * 0.55, u * 0.4), 0.0, wool.mix(ink, 0.2));
    }
    let ball = |canvas: &mut Canvas<'_>| {
        canvas.circle(bx, by, r + 1.2, ink);
        canvas.circle(bx, by, r, wool);
        for off in [-0.55f32, 0.0, 0.55] {
            let a = angle + 0.9;
            let o = off * r;
            let half = (r * r - o * o).max(0.0).sqrt() * 0.9;
            let (dx, dy) = (a.cos(), a.sin());
            let (nx, ny) = (-dy * o, dx * o);
            let w = 0.35 * u;
            canvas.polygon(
                &[
                    (bx + nx - dx * half - dy * w, by + ny - dy * half + dx * w),
                    (bx + nx + dx * half - dy * w, by + ny + dy * half + dx * w),
                    (bx + nx + dx * half, by + ny + dy * half),
                    (bx + nx - dx * half, by + ny - dy * half),
                ],
                wool.mix(ink, 0.3),
            );
        }
    };
    let size = if behind { u * 0.85 } else { u };
    if behind {
        cat(canvas, x, y, size, dir, t, fur, ink, pose);
        ball(canvas);
    } else {
        ball(canvas);
        cat(canvas, x, y, size, dir, t, fur, ink, pose);
    }
    if let Some((fx, fy)) = feather {
        // The line down from out of sight, and the feather on it.
        canvas.fill(Rect::new(fx - 0.2, rect.y, 0.6, (fy - rect.y).max(0.0)), 0.0, ink.alpha(0.7));
        let sway = (t * 6.0).sin() * 0.4;
        canvas.with_tilt(sway * 25.0, fx, fy, |canvas| {
            let shape = [(fx, fy), (fx + 1.5 * u, fy + 2.0 * u), (fx + 0.6 * u, fy + 5.0 * u), (fx - 1.0 * u, fy + 2.4 * u)];
            canvas.polygon(&shape.map(|(a, b)| (a + 0.6, b + 0.6)), ink);
            canvas.polygon(&shape, Rgba::rgb(160, 220, 255));
            canvas.fill(Rect::new(fx - 0.15, fy, 0.3, 3.2 * u), 0.0, ink.alpha(0.6));
        });
    }
    if settled && leaving.is_none() {
        let h = (t % 3.5) / 1.2;
        if h < 1.0 {
            let (hx, hy) = (x - 2.6 * u * dir, rect.y + rect.h * 0.45 - h * rect.h * 0.35);
            heart(canvas, hx, hy, u * 0.55, Rgba::rgb(255, 120, 160).alpha(1.0 - h));
        }
    }
    if (1.1..1.7).contains(&s) && leaving.is_none() {
        let ex = start - 3.9 * u;
        canvas.fill(Rect::new(ex, rect.y + 1.5, 0.5 * u, 1.3 * u), 0.0, ink);
        canvas.fill(Rect::new(ex, rect.y + 1.5 + 1.6 * u, 0.5 * u, 0.5 * u), 0.0, ink);
    }
}

fn heart(canvas: &mut Canvas<'_>, x: f32, y: f32, s: f32, color: Rgba) {
    canvas.circle(x - s * 0.5, y, s * 0.6, color);
    canvas.circle(x + s * 0.5, y, s * 0.6, color);
    canvas.polygon(&[(x - s * 1.05, y + s * 0.15), (x + s * 1.05, y + s * 0.15), (x, y + s * 1.3)], color);
}

/// A chibi cat, its feet at (`x`, `y`), facing `dir` (`1` right).
#[allow(clippy::too_many_arguments)]
fn cat(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, dir: f32, t: f32, fur: Rgba, ink: Rgba, pose: Pose) {
    let line = (u * 0.35).max(1.0);
    let mx = |ox: f32| x + ox * dir;
    let blush = Rgba::rgb(255, 140, 170);
    let bob = pose.step.sin().abs() * 0.3 * u * (pose.step != 0.0) as u8 as f32 + pose.lift;
    let body_cy = y - 2.2 * u - bob + pose.crouch * 0.5 * u;
    // Tail: beads rising, swishing; up high when crouched.
    for k in 0..5 {
        let k = k as f32;
        let sway = (t * 5.0 - k * 0.7).sin() * 0.3 * k * u;
        let (tx, ty) = (mx(-2.6 * u - k * 0.45 * u), body_cy - 0.4 * u - k * (0.8 + pose.crouch * 0.2) * u);
        canvas.circle(tx + sway * dir, ty, 0.8 * u + line, ink);
        canvas.circle(tx + sway * dir, ty, 0.8 * u, fur);
    }
    // Legs: the front two batting or stepping.
    for (k, ox) in [(0.0, -1.5), (1.0, -0.6), (1.0, 0.9), (0.0, 1.8)] {
        let front = ox > 0.0;
        let lift = if pose.lift > 0.5 * u {
            0.6 * u
        } else {
            (pose.step + k * PI).sin().max(0.0) * 0.5 * u * (pose.step != 0.0) as u8 as f32
        };
        let (reach, raise) = if front && ox > 1.0 { (pose.paw * 1.2 * u, pose.paw * 1.4 * u) } else { (0.0, 0.0) };
        let tall = (1.6 * u - lift + bob - pose.lift * 0.6 - pose.crouch * 0.6 * u * front as u8 as f32).max(0.6 * u);
        let r = Rect::new(mx(ox * u + reach) - 0.5 * u, body_cy + 0.6 * u - raise, u, tall);
        canvas.fill(r.inset(-line), 0.5 * u + line, ink);
        canvas.fill(r, 0.5 * u, fur);
    }
    let body = Rect::new(x - 2.8 * u, body_cy - 1.5 * u, 5.6 * u, 3.0 * u);
    canvas.fill(body.inset(-line), 1.5 * u + line, ink);
    canvas.fill(body, 1.5 * u, fur);
    let (hx, hy) = (mx(2.6 * u), body_cy - 2.2 * u + pose.crouch * 0.9 * u);
    let r = 2.4 * u;
    let twitch = if (t % 2.9) > 2.75 { 0.4 * u } else { 0.0 };
    let ear = |canvas: &mut Canvas<'_>, side: f32, grow: f32, color: Rgba| {
        let bx = hx + side * 1.4 * u * dir;
        let tip = if side > 0.0 { twitch } else { 0.0 };
        canvas.polygon(
            &[(bx - 1.0 * u - grow, hy - 1.2 * u), (bx + side * 0.3 * u * dir, hy - r - 0.7 * u - grow * 1.5 + tip), (bx + 1.0 * u + grow, hy - 1.2 * u)],
            color,
        );
    };
    for side in [-1.0, 1.0] {
        ear(canvas, side, line, ink);
        ear(canvas, side, 0.0, fur);
    }
    canvas.circle(hx, hy, r + line, ink);
    canvas.circle(hx, hy, r, fur);
    for side in [-1.0f32, 1.0] {
        let bx = hx + side * 1.4 * u * dir;
        canvas.polygon(&[(bx - 0.45 * u, hy - 1.8 * u), (bx + side * 0.2 * u * dir, hy - r - 0.1 * u), (bx + 0.45 * u, hy - 1.8 * u)], blush.alpha(0.8));
    }
    // Big eyes, looking at the ball; a blink now and then.
    let blink = (t % 3.7) > 3.55;
    for ox in [0.1, 1.5] {
        let ex = hx + ox * u * dir;
        let ey = hy - 0.1 * u;
        if blink {
            canvas.fill(Rect::new(ex - 0.45 * u, ey, 0.9 * u, line), 0.0, ink);
        } else {
            canvas.circle(ex, ey, 0.6 * u, ink);
            canvas.circle(ex + 0.22 * u * dir, ey - 0.22 * u, 0.22 * u, Rgba::rgb(255, 255, 255));
        }
    }
    canvas.circle(hx - 0.7 * u * dir, hy + 0.9 * u, 0.45 * u, blush.alpha(0.6));
    canvas.circle(hx + 2.0 * u * dir, hy + 0.9 * u, 0.4 * u, blush.alpha(0.6));
    // A little "w" mouth.
    let my = hy + 0.8 * u;
    let mxc = hx + 0.8 * u * dir;
    canvas.fill(Rect::new(mxc - 0.45 * u, my, 0.4 * u, line * 0.8), 0.0, ink);
    canvas.fill(Rect::new(mxc + 0.05 * u, my, 0.4 * u, line * 0.8), 0.0, ink);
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
        for (n, s) in [0.3f32, 1.3, 2.5, 4.0, 7.5, 11.0, 5.0].into_iter().enumerate() {
            let image = Offscreen::render(&mut text, (300, 36), 4, |canvas| {
                canvas.fill(Rect::new(0.0, 0.0, 300.0, 36.0), 0.0, c.surface);
                let scene = Rect::new(4.0, 4.0, 292.0, 28.0);
                let dry = scene.x + scene.w * dry_from(0.2, true);
                beach(canvas, scene, s, s, &c, 0.2, true, Some(dry));
                let sand = Rect::new(dry + 28.0 * 1.3, scene.y, scene.right() - dry - 28.0 * 1.3, scene.h);
                let leaving = (n == 6).then_some(0.9);
                play(canvas, sand, s + 6.0 * (n >= 4) as u8 as f32, s, leaving, c.gold, c.rose);
            });
            if let Some(dir) = &dir {
                image.save_png(dir.join(format!("stage-{n}.png"))).unwrap();
            }
        }
    }
}
