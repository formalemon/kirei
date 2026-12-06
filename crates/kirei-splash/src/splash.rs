//! The splash itself: what is drawn at each moment.

use std::{
    process::{Command, ExitCode},
    time::{Duration, Instant},
};

use kirei_core::{Easing, Rgba, Theme};
use kirei_ui::{Align, Canvas, Cx, Event, Paint, Proxy, Rect, Role, Screen, Screens, Text};

/// The whole splash, in and out.
pub const LENGTH: Duration = Duration::from_millis(1500);
/// When the screen is covered and the theme is set.
const COVERED: f32 = 0.42;
/// When the curtain starts to pull away.
const AWAY: f32 = 1.02;

#[derive(Debug)]
pub enum Message {
    /// Covered: set the theme now.
    Set,
    /// Done: go.
    Done,
}

#[derive(Debug)]
pub struct Splash {
    theme: Theme,
    font: String,
    start: Option<Instant>,
}

impl Splash {
    pub fn new(theme: Theme, ctx: &kirei_core::Context) -> Self {
        Self {
            theme,
            font: ctx.config.appearance.font.clone(),
            start: None,
        }
    }
}

/// Set the theme everywhere, the same as `kirei-ctl theme set`.
pub fn set_theme(id: &str) -> ExitCode {
    let ctl = kirei_core::exe::companion("kirei-ctl");
    match Command::new(ctl).args(["theme", "set", id]).status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("kirei-splash: cannot run kirei-ctl: {err}");
            ExitCode::FAILURE
        }
    }
}

impl Screens for Splash {
    type Message = Message;

    fn role(&self) -> Role {
        Role::Splash {
            namespace: "kirei-splash".to_owned(),
        }
    }

    fn start(&mut self, proxy: Proxy<Message>, cx: &mut Cx<'_>) {
        self.start = Some(Instant::now());
        std::thread::spawn(move || {
            std::thread::sleep(LENGTH.mul_f32(COVERED + 0.04));
            proxy.send(Message::Set);
            std::thread::sleep(LENGTH.mul_f32(1.0 - COVERED - 0.04) + Duration::from_millis(40));
            proxy.send(Message::Done);
        });
        cx.redraw();
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Set) => {
                let id = self.theme.id.clone();
                // Beside the drawing, so the curtain keeps moving.
                std::thread::spawn(move || set_theme(&id));
            }
            Event::Message(Message::Done) => cx.exit(),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, _screen: &Screen, now: Instant) -> Paint {
        let start = *self.start.get_or_insert(now);
        let t = now.saturating_duration_since(start).as_secs_f32();
        frame(canvas, &self.theme, &self.font, t);
        if t < LENGTH.as_secs_f32() { Paint::Animating } else { Paint::Idle }
    }
}

/// The curtain's stripes, back to front: the last is the ground.
fn stripes(theme: &Theme) -> [Rgba; 5] {
    let c = &theme.colors;
    [kirei_core::look::ink(), c.iris, c.gold, c.rose, c.base]
}

/// Draw the splash `t` seconds in.
pub fn frame(canvas: &mut Canvas<'_>, theme: &Theme, font: &str, t: f32) {
    let _ = font;
    let bounds = canvas.bounds();
    canvas.clear(Rgba::new(0, 0, 0, 0));
    let (w, h) = (bounds.w, bounds.h);
    let skew = h * 0.35;
    let colors = stripes(theme);
    let span = w + skew;
    // In: each stripe's leading edge sweeps right, one just behind another.
    // Away: their trailing edges follow, the ground first.
    for (i, color) in colors.iter().enumerate() {
        let f = i as f32;
        let lead = Easing::OutCubic.apply(((t - f * 0.05) / 0.32).clamp(0.0, 1.0));
        let back = Easing::InOutCubic.apply(((t - AWAY - (4.0 - f) * 0.04) / 0.36).clamp(0.0, 1.0));
        let right = lead * (span + skew);
        let left = back * (span + skew);
        if right <= left {
            continue;
        }
        let shape = [
            (left - skew, 0.0),
            (right, 0.0),
            (right - skew, h),
            (left - skew * 2.0, h),
        ];
        let shape = shape.map(|(x, y)| (x + (h - y) / h * 0.0, y));
        canvas.polygon(&shape, *color);
    }
    // The stamp: there while covered, landing with a bounce.
    let shown = ((t - 0.3) / 0.28).clamp(0.0, 1.0);
    let gone = ((t - AWAY + 0.06) / 0.16).clamp(0.0, 1.0);
    if shown <= 0.0 || gone >= 1.0 {
        return;
    }
    let land = Easing::OutBack.apply(shown);
    let fade = 1.0 - gone;
    canvas.with_opacity(fade, |canvas| emblem(canvas, theme, bounds, t));
    let (cx, cy) = bounds.center();
    // Low, over the emblem's foot, so the emblem shows above it.
    let cy = cy + h * 0.2;
    let size = (h * 0.1).clamp(48.0, 140.0) * (1.6 - 0.6 * land);
    let ink = kirei_core::look::ink();
    let c = &theme.colors;
    let word = Text::new("kirei", size, c.base).bold();
    let ww = canvas.measure(&word).w + size * 0.6;
    let tag = Rect::new(cx - ww / 2.0, cy - size * 0.75, ww, size * 1.3);
    canvas.with_opacity(fade * shown.min(1.0), |canvas| {
        canvas.with_tilt(-4.0 * land, cx, cy, |canvas| {
            canvas.fill(tag.translate(size * 0.12, size * 0.12), 0.0, ink);
            canvas.fill(tag, 0.0, c.rose);
            canvas.ink(tag, 0.0);
            canvas.text_in(&word, tag, Align::Center);
        });
        // The theme's name, a sticker under it, landing a beat later.
        let late = Easing::OutBack.apply(((t - 0.42) / 0.25).clamp(0.0, 1.0));
        if late > 0.0 {
            let upper = theme.name.to_uppercase();
            let name = Text::new(&upper, size * 0.3, c.text).bold();
            let nw = canvas.measure(&name).w + size * 0.5;
            let label = Rect::new(cx - nw / 2.0, tag.bottom() + size * 0.35, nw, size * 0.55);
            let label = label.translate(0.0, (1.0 - late) * size * 0.6);
            canvas.with_tilt(3.0 * late, cx, label.y, |canvas| {
                canvas.fill(label.translate(size * 0.06, size * 0.06), 0.0, ink);
                canvas.fill(label, 0.0, c.surface);
                canvas.ink(label, 0.0);
                canvas.text_in(&name, label, Align::Center);
            });
        }
    });
}

/// The theme's emblem, behind the stamp: a striped sun setting over a
/// grid for a dark theme; a field of dots for a light one.
fn emblem(canvas: &mut Canvas<'_>, theme: &Theme, bounds: Rect, t: f32) {
    let c = &theme.colors;
    let (cx, cy) = bounds.center();
    let h = bounds.h;
    if theme.is_dark() {
        // The sun: bands of gold to rose, cut by gaps that widen to its foot,
        // and drifting down.
        let r = h * 0.3;
        let sy = cy - h * 0.04;
        let rise = (t * 12.0) % 10.0;
        let bands = 14;
        for i in 0..bands {
            let f = i as f32 / bands as f32;
            let y0 = sy - r + f * 2.0 * r;
            let y1 = y0 + 2.0 * r / bands as f32;
            let gap = if f > 0.45 { (f - 0.45) * 2.0 * r / bands as f32 * 1.6 } else { 0.0 };
            let color = c.gold.mix(c.rose, f);
            canvas.with_clip(Rect::new(bounds.x, y0 + rise * 0.0, bounds.w, (y1 - y0 - gap).max(0.0)), |canvas| {
                canvas.circle(cx, sy, r, color);
            });
        }
        // The grid along the floor, running toward us.
        let floor = sy + r * 0.55;
        let line = c.iris.alpha(0.55);
        for k in 0..8 {
            let p = ((k as f32 + (t * 2.0) % 1.0) / 8.0).powi(2);
            let y = floor + p * (bounds.bottom() - floor);
            canvas.fill(Rect::new(bounds.x, y, bounds.w, 2.0), 0.0, line);
        }
        for k in -12..=12 {
            let x0 = cx + k as f32 * bounds.w * 0.012;
            let x1 = cx + k as f32 * bounds.w * 0.12;
            canvas.polygon(&[(x0, floor), (x0 + 2.0, floor), (x1 + 3.0, bounds.bottom()), (x1, bounds.bottom())], line);
        }
    } else {
        // Dots in rose on the cream, rows sliding opposite ways.
        let step = (h * 0.075).max(24.0);
        let mut row = 0;
        let mut y = bounds.y + step / 2.0;
        while y < bounds.bottom() {
            let dir = if row % 2 == 0 { 1.0 } else { -1.0 };
            let shift = (t * 60.0 * dir) % step;
            let mut x = bounds.x - step + shift;
            while x < bounds.right() + step {
                canvas.circle(x, y, step * 0.16, c.rose.alpha(0.5));
                x += step;
            }
            y += step;
            row += 1;
        }
        // A big strawberry, inked, behind the stamp: rounded shoulders to a
        // point, seeds, and a crown of leaves, bobbing gently.
        let r = h * 0.2;
        let ink = kirei_core::look::ink();
        let bob = (t * 4.0).sin() * r * 0.04;
        let (sx, sy) = (cx, cy - r * 0.35 + bob);
        let berry = |grow: f32| {
            [
                (sx - r - grow, sy),
                (sx - r * 0.75 - grow, sy - r * 0.55 - grow),
                (sx, sy - r * 0.7 - grow),
                (sx + r * 0.75 + grow, sy - r * 0.55 - grow),
                (sx + r + grow, sy),
                (sx + r * 0.55 + grow * 0.5, sy + r * 0.75),
                (sx, sy + r * 1.25 + grow * 1.6),
                (sx - r * 0.55 - grow * 0.5, sy + r * 0.75),
            ]
        };
        canvas.polygon(&berry(4.0).map(|(x, y)| (x + 8.0, y + 8.0)), ink);
        canvas.polygon(&berry(4.0), ink);
        canvas.polygon(&berry(0.0), c.love.mix(c.rose, 0.35));
        for (u, v) in [(-0.5, -0.2), (0.0, -0.3), (0.5, -0.2), (-0.3, 0.2), (0.3, 0.2), (0.0, 0.6), (-0.6, 0.1), (0.6, 0.1)] {
            canvas.fill(Rect::new(sx + u * r - 3.0, sy + v * r - 4.0, 6.0, 8.0), 0.0, c.gold.mix(c.base, 0.3));
        }
        for k in -2..=2 {
            let a = k as f32 * 0.5;
            let tip = (sx + a.sin() * r * 0.75, sy - r * 0.7 - a.cos() * r * 0.35);
            let leaf = [(sx - r * 0.12, sy - r * 0.62), tip, (sx + r * 0.12, sy - r * 0.62)];
            canvas.polygon(&leaf.map(|(x, y)| (x + 3.0, y + 3.0)), ink);
            canvas.polygon(&leaf, c.foam.mix(c.pine, 0.4));
        }
    }
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// Pictures of the splash, when KIREI_PREVIEW names a folder; and
    /// always: covered at the middle, clear before and after.
    #[test]
    fn covers_the_screen_and_then_is_gone() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-splash"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let dir = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        for id in kirei_core::theme::OFFERED {
            let theme = ctx.themes.get(id).unwrap().clone();
            for (n, ms) in [100u32, 250, 700, 1200, 1490].into_iter().enumerate() {
                let t = ms as f32 / 1000.0;
                let image = Offscreen::render(&mut text, (960, 540), 1, |canvas| {
                    frame(canvas, &theme, "", t);
                });
                if ms == 700 {
                    // Covered, all of it.
                    assert_eq!(image.pixel(2, 2)[3], 255, "{id}");
                    assert_eq!(image.pixel(957, 537)[3], 255, "{id}");
                }
                if ms == 1490 {
                    assert_eq!(image.pixel(2, 2)[3], 0, "{id}: still covered at the end");
                }
                if let Some(dir) = &dir {
                    image.save_png(dir.join(format!("splash-{id}-{n}.png"))).unwrap();
                }
            }
        }
    }
}
