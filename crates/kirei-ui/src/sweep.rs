//! A new theme sweeping down a surface: below a line the old frame stays,
//! above it the new one shows, and the line itself is a band of the new
//! theme's shadow colour edged in its ink. Every kirei surface starts its
//! sweep at the moment the theme changes and measures it against the same
//! height of screen, so across the desktop it reads as one line passing
//! down the whole screen, bar first.

use std::time::{Duration, Instant};

use kirei_core::{Easing, Rgba, look};

/// The height of screen the line crosses, in logical pixels.
const SCREEN: f32 = 1100.0;
/// The band's height, in logical pixels.
const BAND: f32 = 6.0;
/// The ink's height along the band's leading edge.
const EDGE: f32 = 2.0;

/// A sweep under way.
#[derive(Debug)]
pub struct Sweep {
    start: Instant,
    old: Vec<u8>,
}

impl Sweep {
    pub fn new(old: Vec<u8>) -> Self {
        Self {
            start: Instant::now(),
            old,
        }
    }

    fn length() -> Duration {
        Duration::from_millis(if look::rich() { 900 } else { 420 })
    }

    /// Lay the old frame under the line over `pixels` (B, G, R, A rows of
    /// `width`), as far down as the sweep has come at `now`. Returns
    /// whether it is still under way.
    pub fn draw(&self, pixels: &mut [u8], width: usize, height: usize, scale: f32, now: Instant) -> bool {
        let t = now.saturating_duration_since(self.start).as_secs_f32()
            / Self::length().as_secs_f32();
        if t >= 1.0 || self.old.len() != pixels.len() {
            return false;
        }
        let eased = if look::rich() {
            Easing::InOutCubic.apply(t)
        } else {
            Easing::OutCubic.apply(t)
        };
        let line = (eased * (SCREEN + BAND) * scale) as usize;
        let band = (BAND * scale) as usize;
        let edge = (EDGE * scale).max(1.0) as usize;
        let row = width * 4;
        let paint = |pixels: &mut [u8], y: usize, c: Rgba| {
            for px in pixels[y * row..(y + 1) * row].as_chunks_mut::<4>().0 {
                *px = [c.b, c.g, c.r, 255];
            }
        };
        for y in 0..height {
            if y >= line {
                pixels[y * row..(y + 1) * row].copy_from_slice(&self.old[y * row..(y + 1) * row]);
            } else if y + edge >= line {
                paint(pixels, y, look::ink());
            } else if y + band >= line {
                paint(pixels, y, look::cast());
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_frame_stays_below_the_line_until_it_has_passed() {
        let (w, h) = (4, 2000);
        let old = vec![9u8; w * h * 4];
        let sweep = Sweep::new(old);
        let mut new = vec![1u8; w * h * 4];
        let start = sweep.start;
        assert!(sweep.draw(&mut new, w, h, 1.0, start + Duration::from_millis(1)));
        // Near the start, nearly all of it is still the old frame.
        assert_eq!(new[(h - 1) * w * 4], 9);
        let mut done = vec![1u8; w * h * 4];
        assert!(!sweep.draw(&mut done, w, h, 1.0, start + Duration::from_secs(2)));
        assert!(done.iter().all(|b| *b == 1));
    }
}
