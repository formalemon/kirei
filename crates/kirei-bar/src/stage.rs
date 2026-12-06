//! The bar's stage: the piece in the middle, there only while something is
//! going on. Music playing: a little equaliser that dances, and the words.
//! Kept awake: a cat batting a ball back and forth.

use kirei_core::Rgba;
use kirei_ui::{Canvas, Rect};

/// A square of `color`, inked.
fn block(canvas: &mut Canvas<'_>, rect: Rect, color: Rgba, ink: Rgba) {
    canvas.fill(rect.inset(-1.5), 0.0, ink);
    canvas.fill(rect, 0.0, color);
}

/// The equaliser: `count` inked bars in `color` bobbing at `t` seconds,
/// each to its own beat.
pub fn equaliser(canvas: &mut Canvas<'_>, rect: Rect, t: f32, color: Rgba, count: usize) {
    let ink = kirei_core::look::ink();
    let gap = 3.0;
    let w = ((rect.w - gap * (count as f32 - 1.0)) / count as f32).floor().max(2.0);
    for i in 0..count {
        let f = i as f32;
        let beat = (t * (5.0 + f * 1.3) + f * 1.7).sin() * 0.5 + 0.5;
        let beat = beat * 0.7 + 0.3 * ((t * 9.0 + f).sin() * 0.5 + 0.5);
        let h = (rect.h * (0.2 + 0.8 * beat)).round().max(3.0);
        let bar = Rect::new(rect.x + f * (w + gap), rect.bottom() - h, w, h);
        block(canvas, bar, color, ink);
    }
}

/// A cat at the left of `rect` batting a ball, `t` seconds in. Drawn of
/// blocks, inked, in `fur`; the ball in `ball`.
pub fn cat(canvas: &mut Canvas<'_>, rect: Rect, t: f32, fur: Rgba, ball: Rgba, eyes: Rgba) {
    let ink = kirei_core::look::ink();
    let u = (rect.h / 6.0).max(1.0);
    let floor = rect.bottom();
    // The ball rolls out and back; the cat reaches when it comes near.
    let swing = (t * 1.6).sin();
    let near = ((swing + 1.0) / 2.0).powf(0.6);
    let cat_x = rect.x + u;
    // Body: a loaf, rising a little with each breath.
    let breath = (t * 2.2).sin() * 0.3 * u;
    let body = Rect::new(cat_x, floor - 5.0 * u - breath, 8.0 * u, 5.0 * u + breath);
    // Tail: three blocks swishing.
    for k in 0..3 {
        let k = k as f32;
        let sway = (t * 3.0 - k * 0.8).sin() * u * (0.6 + k * 0.5);
        let seg = Rect::new(cat_x - u * (1.2 + k * 0.9), floor - u * (2.5 + k * 1.3) + sway * 0.3, 1.4 * u, 1.4 * u);
        block(canvas, seg.translate(sway * 0.4, 0.0), fur, ink);
    }
    block(canvas, body, fur, ink);
    // Head, with two ears, leaning toward the ball.
    let lean = (1.0 - near) * u * 0.8;
    let head = Rect::new(body.right() - 2.5 * u + lean, body.y - 3.0 * u, 4.5 * u, 4.0 * u);
    for ear in [head.x + 0.3 * u, head.right() - 1.6 * u] {
        canvas.polygon(&[(ear - 0.6, head.y + 0.5), (ear + 0.65 * u, head.y - 1.8 * u), (ear + 1.9 * u, head.y + 0.5)], ink);
        canvas.polygon(&[(ear + 0.4, head.y + 0.5), (ear + 0.65 * u, head.y - 1.0 * u), (ear + 1.1 * u, head.y + 0.5)], fur);
    }
    block(canvas, head, fur, ink);
    // Eyes: wide while the ball is near, a contented line otherwise.
    let blink = (t * 0.7).sin() > 0.97;
    let eh = if blink { 0.3 * u } else if near < 0.4 { 1.2 * u } else { 0.5 * u };
    for ex in [head.x + 1.0 * u, head.right() - 1.7 * u] {
        canvas.fill(Rect::new(ex, head.y + 1.6 * u, 0.7 * u, eh), 0.0, eyes);
    }
    // The ball: out toward the right and back, bouncing.
    let reach_x = head.right() + u;
    let far = rect.right() - 2.2 * u;
    let bx = reach_x + (far - reach_x) * (1.0 - near);
    let hop = ((t * 3.2).sin().abs()) * 2.5 * u * (1.0 - near);
    let r = 1.5 * u;
    canvas.circle(bx, floor - r - hop, r + 1.5, ink);
    canvas.circle(bx, floor - r - hop, r, ball);
    canvas.fill(Rect::new(bx - r * 0.5, floor - r - hop - r * 0.5, r * 0.5, r * 0.5), 0.0, Rgba::rgb(255, 255, 255).alpha(0.6));
    // The paw: out to the ball when it is close.
    if near < 0.35 {
        let paw = Rect::new(body.right() - u, floor - 1.4 * u, (bx - r - body.right() + u).max(u), 1.4 * u);
        block(canvas, paw, fur, ink);
    }
}
