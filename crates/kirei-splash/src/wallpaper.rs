//! kirei's two wallpapers, drawn rather than painted: the same emblems as
//! the splash, at rest, filling a screen. `KIREI_WALLPAPERS=<dir> cargo test
//! -p kirei-splash wallpapers` writes them as PNGs.

use kirei_core::{Rgba, Theme};
use kirei_ui::{Canvas, Rect};

/// A small, steady random: the same sky every time.
struct Seed(u32);

impl Seed {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 10_000) as f32 / 10_000.0
    }
}

/// A vertical blend through `stops` (position, colour) in bands.
pub(crate) fn sky(canvas: &mut Canvas<'_>, area: Rect, stops: &[(f32, Rgba)]) {
    let bands = (area.h / 2.0).ceil() as usize;
    for i in 0..bands {
        let f = i as f32 / bands as f32;
        let k = stops.windows(2).find(|w| f >= w[0].0 && f <= w[1].0).unwrap_or(&stops[stops.len() - 2..]);
        let local = ((f - k[0].0) / (k[1].0 - k[0].0).max(1e-3)).clamp(0.0, 1.0);
        let color = k[0].1.mix(k[1].1, local);
        canvas.fill(Rect::new(area.x, area.y + i as f32 * 2.0, area.w, 2.5), 0.0, color);
    }
}

/// Stars across `area`, thinning toward its foot; a few are crosses.
pub(crate) fn stars(canvas: &mut Canvas<'_>, area: Rect, color: Rgba, seed: u32) {
    let mut seed = Seed(seed | 1);
    for _ in 0..(area.w * area.h / 7000.0) as usize {
        let (x, y) = (area.x + seed.next() * area.w, area.y + seed.next().powi(2) * area.h);
        let s = 1.0 + seed.next() * 2.0;
        let a = 0.35 + seed.next() * 0.6;
        canvas.fill(Rect::new(x, y, s, s), 0.0, color.alpha(a));
        if seed.next() > 0.93 {
            canvas.fill(Rect::new(x - s * 2.5, y + s / 2.0 - 0.5, s * 6.0, 1.0), 0.0, color.alpha(a * 0.7));
            canvas.fill(Rect::new(x + s / 2.0 - 0.5, y - s * 2.5, 1.0, s * 6.0), 0.0, color.alpha(a * 0.7));
        }
    }
}

/// The striped sun, `r` across, at (`sx`, `sy`).
pub(crate) fn sun(canvas: &mut Canvas<'_>, sx: f32, sy: f32, r: f32, c: &kirei_core::Palette) {
    let bands = 18;
    for i in 0..bands {
        let f = i as f32 / bands as f32;
        let y0 = sy - r + f * 2.0 * r;
        let step = 2.0 * r / bands as f32;
        let gap = if f > 0.45 { (f - 0.45) * step * 1.3 } else { 0.0 };
        canvas.with_clip(Rect::new(sx - r, y0, 2.0 * r, (step - gap).max(0.0)), |canvas| {
            canvas.circle(sx, sy, r, c.gold.mix(c.rose, f * 1.1));
        });
    }
}

/// Vapor Sunset: a dusk sky with stars, a striped sun going down behind
/// inked mountains, and a grid running to the horizon.
#[allow(dead_code)]
pub fn vapor(canvas: &mut Canvas<'_>, theme: &Theme) {
    let c = &theme.colors;
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    let horizon = h * 0.64;
    let ink = kirei_core::look::ink();
    sky(canvas, Rect::new(0.0, 0.0, w, horizon), &[
        (0.0, c.base),
        (0.45, c.base.mix(c.iris, 0.35)),
        (0.8, c.iris.mix(c.rose, 0.5)),
        (1.0, c.rose.mix(c.gold, 0.4)),
    ]);
    // Stars, thinning toward the horizon; a few are crosses.
    let mut seed = Seed(0x9e37_79b9);
    for _ in 0..(w * h / 9000.0) as usize {
        let (x, y) = (seed.next() * w, seed.next().powi(2) * horizon * 0.8);
        let s = 1.0 + seed.next() * 2.0;
        let a = 0.35 + seed.next() * 0.6;
        canvas.fill(Rect::new(x, y, s, s), 0.0, c.text.alpha(a));
        if seed.next() > 0.93 {
            canvas.fill(Rect::new(x - s * 2.5, y + s / 2.0 - 0.5, s * 6.0, 1.0), 0.0, c.text.alpha(a * 0.7));
            canvas.fill(Rect::new(x + s / 2.0 - 0.5, y - s * 2.5, 1.0, s * 6.0), 0.0, c.text.alpha(a * 0.7));
        }
    }
    // The sun, striped toward its foot, half behind the horizon.
    let r = h * 0.26;
    let (sx, sy) = (w * 0.5, horizon - r * 0.6);
    let bands = 18;
    for i in 0..bands {
        let f = i as f32 / bands as f32;
        let y0 = sy - r + f * 2.0 * r;
        let step = 2.0 * r / bands as f32;
        let gap = if f > 0.25 { (f - 0.25) * step * 1.3 } else { 0.0 };
        let top = y0.min(horizon);
        let bottom = (y0 + step - gap).min(horizon);
        if bottom > top {
            canvas.with_clip(Rect::new(0.0, top, w, bottom - top), |canvas| {
                canvas.circle(sx, sy, r, c.gold.mix(c.rose, f * 1.1));
            });
        }
    }
    // Mountains: two ranges, inked, the near one darker, rose on their ridges.
    let mut seed = Seed(0x1234_5678);
    for (depth, tone, peak) in [(0.0, c.base.mix(c.iris, 0.4), 0.2), (1.0, c.base, 0.12)] {
        let mut ridge = vec![(0.0, horizon)];
        let mut x = 0.0;
        while x < w {
            let step = w * (0.04 + seed.next() * 0.06);
            x = (x + step).min(w);
            let height = h * peak * (0.3 + seed.next() * 0.7);
            // Clear of the sun's middle: the far range is low there.
            let near_sun = ((x - sx).abs() / (r * 1.4)).min(1.0);
            let lift = height * if depth == 0.0 { near_sun.max(0.25) } else { near_sun.max(0.1) };
            ridge.push((x, horizon - lift));
        }
        ridge.push((w, horizon));
        canvas.polygon(&ridge.iter().map(|&(x, y)| (x, y - 3.0)).collect::<Vec<_>>(), ink);
        canvas.polygon(&ridge.iter().map(|&(x, y)| (x, y - 1.0)).collect::<Vec<_>>(), c.rose.alpha(0.8));
        canvas.polygon(&ridge, tone);
    }
    // The floor: deep, with a grid running to the horizon.
    sky(canvas, Rect::new(0.0, horizon, w, h - horizon), &[(0.0, c.base.mix(c.iris, 0.25)), (1.0, c.base)]);
    canvas.fill(Rect::new(0.0, horizon - 1.0, w, 3.0), 0.0, c.rose);
    let line = c.rose.alpha(0.55);
    for k in 1..14 {
        let p = (k as f32 / 13.0).powf(2.2);
        let y = horizon + p * (h - horizon);
        canvas.fill(Rect::new(0.0, y, w, 1.0 + p * 2.5), 0.0, line);
    }
    for k in -24..=24 {
        let x0 = sx + k as f32 * w * 0.012;
        let x1 = sx + k as f32 * w * 0.09;
        canvas.polygon(&[(x0, horizon), (x0 + 1.5, horizon), (x1 + 3.5, h), (x1, h)], line);
    }
}

/// Strawberry Milk: cream gingham, a scatter of inked strawberries, and
/// little sparkles.
#[allow(dead_code)]
pub fn milk(canvas: &mut Canvas<'_>, theme: &Theme) {
    let c = &theme.colors;
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    let ink = kirei_core::look::ink();
    canvas.fill(b, 0.0, c.base);
    // Gingham: rose bands both ways, where they cross a little deeper.
    let check = (h / 14.0).round();
    let band = c.rose.alpha(0.13);
    let mut x = 0.0;
    while x < w {
        canvas.fill(Rect::new(x, 0.0, check / 2.0, h), 0.0, band);
        x += check;
    }
    let mut y = 0.0;
    while y < h {
        canvas.fill(Rect::new(0.0, y, w, check / 2.0), 0.0, band);
        y += check;
    }
    // Strawberries on a loose grid, each turned its own way, some large.
    let mut seed = Seed(0xdead_beef);
    let cell = h / 3.4;
    let mut row = 0;
    let mut y = cell * 0.4;
    while y < h + cell {
        let mut x = if row % 2 == 0 { cell * 0.3 } else { cell * 0.85 };
        while x < w + cell {
            let size = cell * (0.1 + seed.next() * 0.1);
            let jx = (seed.next() - 0.5) * cell * 0.4;
            let jy = (seed.next() - 0.5) * cell * 0.4;
            let tilt = (seed.next() - 0.5) * 50.0;
            let (bx, by) = (x + jx, y + jy);
            berry(canvas, bx, by, size, tilt.to_radians(), c, ink);
            // A sparkle beside some.
            if seed.next() > 0.55 {
                let (px, py) = (bx + size * 1.6, by - size * 1.1);
                let s = size * 0.35;
                canvas.polygon(&[(px, py - s), (px + s * 0.25, py - s * 0.25), (px + s, py), (px + s * 0.25, py + s * 0.25), (px, py + s), (px - s * 0.25, py + s * 0.25), (px - s, py), (px - s * 0.25, py - s * 0.25)], c.gold);
            }
            x += cell * 1.25;
        }
        y += cell * 0.95;
        row += 1;
    }
}

/// One strawberry about (`x`, `y`), `r` across the shoulders, inked.
fn berry(canvas: &mut Canvas<'_>, x: f32, y: f32, r: f32, turn: f32, c: &kirei_core::Palette, ink: Rgba) {
    let (sin, cos) = turn.sin_cos();
    let rot = |(a, b): (f32, f32)| (x + (a - x) * cos - (b - y) * sin, y + (a - x) * sin + (b - y) * cos);
    let shape = |grow: f32| {
        [
            (x - r - grow, y),
            (x - r * 0.75 - grow, y - r * 0.55 - grow),
            (x, y - r * 0.7 - grow),
            (x + r * 0.75 + grow, y - r * 0.55 - grow),
            (x + r + grow, y),
            (x + r * 0.55 + grow * 0.5, y + r * 0.75),
            (x, y + r * 1.25 + grow * 1.6),
            (x - r * 0.55 - grow * 0.5, y + r * 0.75),
        ]
    };
    let e = (r * 0.08).max(2.0);
    canvas.polygon(&shape(e).map(rot).map(|(a, b)| (a + e * 1.6, b + e * 1.6)), ink);
    canvas.polygon(&shape(e).map(rot), ink);
    canvas.polygon(&shape(0.0).map(rot), c.love.mix(c.rose, 0.35));
    let shine = [(x - r * 0.62, y - r * 0.35), (x - r * 0.44, y - r * 0.35), (x - r * 0.44, y + r * 0.15), (x - r * 0.62, y + r * 0.15)];
    canvas.polygon(&shine.map(rot), Rgba::rgb(255, 255, 255).alpha(0.45));
    for (u, v) in [(-0.45, -0.15), (0.05, -0.3), (0.5, -0.15), (-0.2, 0.25), (0.3, 0.25), (0.05, 0.65)] {
        let (sx, sy) = rot((x + u * r, y + v * r));
        canvas.circle(sx, sy, r * 0.06, c.gold.mix(c.base, 0.3));
    }
    for k in -2..=2 {
        let a = k as f32 * 0.55;
        let tip = (x + a.sin() * r * 0.8, y - r * 0.68 - a.cos() * r * 0.38);
        let leaf = [(x - r * 0.14, y - r * 0.6), tip, (x + r * 0.14, y - r * 0.6)];
        canvas.polygon(&leaf.map(rot).map(|(a, b)| (a + e, b + e)), ink);
        canvas.polygon(&leaf.map(rot), c.foam.mix(c.pine, 0.4));
    }
}

/// The wallpaper for a theme: kirei's own two have one.
pub fn draw(canvas: &mut Canvas<'_>, theme: &Theme) -> bool {
    match theme.id.as_str() {
        "vapor-sunset" => crate::voxel::vapor(canvas, &theme.colors),
        "strawberry-milk" => crate::voxel::milk(canvas, &theme.colors),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    #[test]
    fn wallpapers() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-wallpapers"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let out = std::env::var_os("KIREI_WALLPAPERS").map(std::path::PathBuf::from);
        let size = if out.is_some() { (2560, 1440) } else { (320, 180) };
        for id in kirei_core::theme::OFFERED {
            let theme = ctx.themes.get(id).unwrap().clone();
            let image = Offscreen::render(&mut text, size, 1, |canvas| {
                assert!(draw(canvas, &theme));
            });
            // Opaque everywhere: a wallpaper.
            assert_eq!(image.pixel(0, 0)[3], 255);
            assert_eq!(image.pixel(size.0 - 1, size.1 - 1)[3], 255);
            if let Some(dir) = &out {
                image.save_png(dir.join(format!("{id}.png"))).unwrap();
            }
        }
    }
}
