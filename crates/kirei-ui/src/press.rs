//! kirei's click: one motion every kirei surface gives what is clicked.
//!
//! The piece is stamped: an ink frame snaps around it and springs out as
//! it fades, and four square chips fly off its corners. Keep a [`Presses`]
//! beside a surface's hit list, call [`Presses::press`] with the rect that
//! was clicked, and [`Presses::draw`] last in every frame while
//! [`Presses::is_animating`].

use std::time::{Duration, Instant};

use kirei_core::Rgba;

use crate::{canvas::Canvas, geom::Rect};

/// How long a press's motion lasts.
pub const LENGTH: Duration = Duration::from_millis(320);

/// Clicks still moving.
#[derive(Debug, Default)]
pub struct Presses {
    list: Vec<(Rect, Instant)>,
    enabled: bool,
}

impl Presses {
    /// `enabled`: whether motion is on; off, presses are not drawn.
    pub fn new(enabled: bool) -> Self {
        Self { list: Vec::new(), enabled }
    }

    /// `rect` was clicked at `now`.
    pub fn press(&mut self, rect: Rect, now: Instant) {
        if self.enabled {
            self.list.push((rect, now));
        }
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        self.list.iter().any(|(_, at)| now.saturating_duration_since(*at) < LENGTH)
    }

    /// Draw every press still moving, in `color` on ink. Returns whether
    /// any still is.
    pub fn draw(&mut self, canvas: &mut Canvas<'_>, now: Instant, color: Rgba) -> bool {
        self.list.retain(|(_, at)| now.saturating_duration_since(*at) < LENGTH);
        let ink = kirei_core::look::ink();
        for &(rect, at) in &self.list {
            let t = now.saturating_duration_since(at).as_secs_f32() / LENGTH.as_secs_f32();
            stamp(canvas, rect, t, color, ink);
        }
        !self.list.is_empty()
    }
}

/// One press, `t` of the way through (`0..1`).
pub fn stamp(canvas: &mut Canvas<'_>, rect: Rect, t: f32, color: Rgba, ink: Rgba) {
    let out = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).clamp(0.0, 1.0);
    // The frame: snug at first, springing out.
    let frame = rect.inset(-(2.0 + 9.0 * out));
    let w = 2.5 * fade + 0.5;
    for edge in [
        Rect::new(frame.x, frame.y, frame.w, w),
        Rect::new(frame.x, frame.bottom() - w, frame.w, w),
        Rect::new(frame.x, frame.y, w, frame.h),
        Rect::new(frame.right() - w, frame.y, w, frame.h),
    ] {
        canvas.fill(edge, 0.0, color.alpha(fade));
    }
    // The chips off the corners: square, inked, flying out.
    let size = 6.0 * fade + 1.0;
    let reach = 4.0 + 14.0 * out;
    for (cx, cy, dx, dy) in [
        (rect.x, rect.y, -1.0, -1.0),
        (rect.right(), rect.y, 1.0, -1.0),
        (rect.x, rect.bottom(), -1.0, 1.0),
        (rect.right(), rect.bottom(), 1.0, 1.0),
    ] {
        let chip = Rect::new(cx + dx * reach - size / 2.0, cy + dy * reach - size / 2.0, size, size);
        canvas.fill(chip.inset(-1.0), 0.0, ink.alpha(fade));
        canvas.fill(chip, 0.0, color.alpha(fade));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_moves_and_then_is_done() {
        let now = Instant::now();
        let mut presses = Presses::new(true);
        presses.press(Rect::new(0.0, 0.0, 10.0, 10.0), now);
        assert!(presses.is_animating(now + Duration::from_millis(100)));
        assert!(!presses.is_animating(now + LENGTH));
        // With motion off, nothing moves.
        let mut still = Presses::new(false);
        still.press(Rect::new(0.0, 0.0, 10.0, 10.0), now);
        assert!(!still.is_animating(now));
    }
}
