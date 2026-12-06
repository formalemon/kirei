//! kirei's cat: a chibi cat in ink, drawn wherever it turns up (on the
//! bar's beach, rolling a new theme down the screen).

use std::f32::consts::PI;

use kirei_core::Rgba;

use crate::{Canvas, Rect};

/// How a cat holds itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    /// Up off the ground.
    pub lift: f32,
    /// Low at the front, rump up, before a pounce (0..1).
    pub crouch: f32,
    /// A front paw out, batting (0..1).
    pub paw: f32,
    /// Legs stepping.
    pub step: f32,
    /// A big yawn: eyes shut, mouth wide (0..1).
    pub yawn: f32,
}

/// A chibi cat, its feet at (`x`, `y`), facing `dir` (`1` right).
#[allow(clippy::too_many_arguments)]
pub fn cat(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, dir: f32, t: f32, fur: Rgba, ink: Rgba, pose: Pose) {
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
    // A pale belly, toward the front.
    let cream = fur.mix(Rgba::rgb(255, 248, 235), 0.6);
    canvas.fill(Rect::new(mx(0.2 * u) - 1.4 * u, body_cy - 0.2 * u, 2.8 * u, 1.5 * u), 0.75 * u, cream);
    // Tabby stripes over the back.
    for k in [-1.4f32, -0.5, 0.4] {
        canvas.fill(Rect::new(mx(k * u) - 0.2 * u, body.y + 0.1 * u, 0.4 * u, 0.9 * u), 0.2 * u, ink.alpha(0.35));
    }
    let (hx, hy) = (mx(2.6 * u), body_cy - 2.2 * u + pose.crouch * 0.9 * u);
    // A big round head: the cute part.
    let r = 2.8 * u;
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
        ear(canvas, side, -0.45 * u, blush.alpha(0.85));
    }
    canvas.circle(hx, hy, r + line, ink);
    canvas.circle(hx, hy, r, fur);
    // A pale muzzle, and three tabby marks on the brow.
    canvas.circle(hx + 0.8 * u * dir, hy + 1.0 * u, 1.25 * u, cream);
    for k in [-0.6f32, 0.0, 0.6] {
        canvas.fill(Rect::new(hx + (0.6 + k) * u * dir - 0.15 * u, hy - r + 0.3 * u, 0.3 * u, 0.9 * u - k.abs() * 0.4 * u), 0.15 * u, ink.alpha(0.4));
    }
    for side in [-1.0f32, 1.0] {
        let bx = hx + side * 1.4 * u * dir;
        canvas.polygon(&[(bx - 0.45 * u, hy - 1.8 * u), (bx + side * 0.2 * u * dir, hy - r - 0.1 * u), (bx + 0.45 * u, hy - 1.8 * u)], blush.alpha(0.8));
    }
    // Big shiny eyes, two sparkles each; a blink now and then.
    let blink = (t % 3.7) > 3.55 || pose.yawn > 0.3;
    for ox in [0.0, 1.6] {
        let ex = hx + ox * u * dir;
        let ey = hy - 0.05 * u;
        if blink {
            canvas.fill(Rect::new(ex - 0.5 * u, ey, 1.0 * u, line), 0.0, ink);
        } else {
            canvas.circle(ex, ey, 0.8 * u, ink);
            canvas.circle(ex + 0.25 * u * dir, ey - 0.28 * u, 0.28 * u, Rgba::rgb(255, 255, 255));
            canvas.circle(ex - 0.25 * u * dir, ey + 0.3 * u, 0.13 * u, Rgba::rgb(255, 255, 255));
        }
    }
    // Whiskers, three, thin, out past the near cheek.
    for side in [1.0f32] {
        let base = hx + (0.8 + side * 2.0) * u * dir;
        for k in [-1.0f32, 0.0, 1.0] {
            let y = hy + (0.75 + k * 0.35) * u;
            let x0 = if side > 0.0 { base } else { base - 1.3 * u };
            canvas.fill(Rect::new(x0.min(x0 + 1.3 * u * dir), y - line * 0.25, 1.3 * u, line * 0.5), 0.0, ink.alpha(0.7));
        }
    }
    canvas.circle(hx - 0.7 * u * dir, hy + 0.9 * u, 0.45 * u, blush.alpha(0.6));
    canvas.circle(hx + 2.0 * u * dir, hy + 0.9 * u, 0.4 * u, blush.alpha(0.6));
    // A little "w" mouth — or, mid-yawn, wide open.
    let my = hy + 0.8 * u;
    let mxc = hx + 0.8 * u * dir;
    if pose.yawn > 0.05 {
        let open = pose.yawn;
        canvas.fill(Rect::new(mxc - 0.55 * u - line, my - 0.1 * u - line, 1.1 * u + 2.0 * line, 1.3 * u * open + 2.0 * line), 0.55 * u, ink);
        canvas.fill(Rect::new(mxc - 0.55 * u, my - 0.1 * u, 1.1 * u, 1.3 * u * open), 0.5 * u, Rgba::rgb(235, 110, 140));
    } else {
        canvas.fill(Rect::new(mxc - 0.45 * u, my, 0.4 * u, line * 0.8), 0.0, ink);
        canvas.fill(Rect::new(mxc + 0.05 * u, my, 0.4 * u, line * 0.8), 0.0, ink);
    }
}

