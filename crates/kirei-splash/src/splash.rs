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

/// How long the peel takes, corner to corner.
const WIPE: f32 = 0.95;
/// The longest the old screen is held while everything changes behind it.
const HOLD_MAX: Duration = Duration::from_millis(1400);

#[derive(Debug)]
pub enum Message {
    /// Changed behind the still: wipe it away.
    Wipe,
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
    /// What each screen showed before: held over the change, then wiped
    /// away by the brush. None taken: the curtain instead.
    stills: Vec<kirei_ui::still::Still>,
    wipe: Option<Instant>,
}

impl Splash {
    pub fn new(theme: Theme, ctx: &kirei_core::Context) -> Self {
        Self {
            theme,
            font: ctx.config.appearance.font.clone(),
            start: None,
            stills: Vec::new(),
            wipe: None,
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
        if !self.stills.is_empty() {
            // The screens are frozen as they were: change everything behind
            // them, give it a moment to redraw, then wipe the old away.
            let id = self.theme.id.clone();
            std::thread::spawn(move || {
                let (done, wait) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = set_theme(&id);
                    let _ = done.send(());
                });
                let _ = wait.recv_timeout(HOLD_MAX);
                std::thread::sleep(Duration::from_millis(220));
                proxy.send(Message::Wipe);
                std::thread::sleep(Duration::from_secs_f32(WIPE) + Duration::from_millis(60));
                proxy.send(Message::Done);
            });
            cx.redraw();
            return;
        }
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
            Event::Message(Message::Wipe) => {
                self.wipe = Some(Instant::now());
                cx.redraw();
            }
            Event::Message(Message::Done) => cx.exit(),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, screen: &Screen, now: Instant) -> Paint {
        if !self.stills.is_empty() {
            let still = self
                .stills
                .iter()
                .find(|still| still.name.is_some() && still.name == screen.name)
                .unwrap_or(&self.stills[0]);
            let t = self.wipe.map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f32() / WIPE);
            wipe(canvas, &self.theme, still, t.min(1.0));
            return if self.wipe.is_none() || t < 1.0 { Paint::Animating } else { Paint::Idle };
        }
        let start = *self.start.get_or_insert(now);
        let t = now.saturating_duration_since(start).as_secs_f32();
        frame(canvas, &self.theme, &self.font, t);
        if t < LENGTH.as_secs_f32() { Paint::Animating } else { Paint::Idle }
    }
}

impl Splash {
    /// Take what the screens show now, to hold over the change.
    pub fn freeze(&mut self) {
        self.stills = kirei_ui::still::stills();
    }
}

/// The old screen \`still\`, peeled away \`t\` (\`0..=1\`) of the way, like a
/// sticker off the page: the corner at the bottom right lifts, then the
/// whole screen comes away on a diagonal fold, its back — printed in the new
/// theme's colours, inked, on a hard shadow — folding over toward the top
/// left. Underneath, the screen as it is now.
pub fn wipe(canvas: &mut Canvas<'_>, theme: &Theme, still: &kirei_ui::still::Still, t: f32) {
    let bounds = canvas.bounds();
    canvas.clear(Rgba::new(0, 0, 0, 0));
    let (w, h) = (bounds.w, bounds.h);
    // The corner lifts a little, a breath, then the rest comes away.
    let p = if t < 0.28 {
        0.07 * Easing::OutCubic.apply(t / 0.28)
    } else {
        0.07 + 0.93 * Easing::InOutCubic.apply((t - 0.28) / 0.72)
    };
    // The fold is the line x + y = d; past it the sticker has come away.
    // It ends past the top left, so not even the shadow is left behind.
    let d = (w + h + 2.0) * (1.0 - p) - 24.0 * p;
    let bands = 72;
    let rows = still.height as usize;
    let stride = still.width as usize * 4;
    for band in 0..bands {
        let r0 = rows * band / bands;
        let r1 = rows * (band + 1) / bands;
        if r1 <= r0 {
            continue;
        }
        let y0 = r0 as f32 * h / rows as f32;
        let y1 = r1 as f32 * h / rows as f32;
        // Kept: left of the fold at this band's lower edge (the step hides
        // under the flap).
        let x = (d - y1).min(w);
        if x <= 0.0 {
            continue;
        }
        canvas.with_clip(Rect::new(0.0, y0, x, y1 - y0), |canvas| {
            canvas.pixels(&still.rgba[r0 * stride..r1 * stride], still.width, (r1 - r0) as u32, Rect::new(0.0, y0, w, y1 - y0));
        });
    }
    if p <= 0.0 {
        return;
    }
    // What has come away: the screen past the fold…
    let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let side = |(x, y): (f32, f32)| x + y - d;
    let mut peeled = Vec::new();
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            peeled.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let k = sa / (sa - sb);
            peeled.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k));
        }
    }
    if peeled.len() < 3 {
        return;
    }
    // …folded back over it: each point mirrored in the fold.
    let flap: Vec<(f32, f32)> = peeled.iter().map(|&(x, y)| (d - y, d - x)).collect();
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let shadow: Vec<(f32, f32)> = flap.iter().map(|&(x, y)| (x + 10.0, y + 10.0)).collect();
    canvas.polygon(&shadow, ink);
    canvas.polygon(&flap, c.surface);
    // The sticker's back: bands in the new theme's colours, running along
    // the fold, the way a backing sheet is printed.
    let reach = (w + h) * p;
    let stripes = [c.rose, c.gold, c.iris, c.foam];
    let width = 26.0;
    let mut k = 0;
    let mut off = 18.0;
    while off < reach {
        // A band between the lines x + y = d - off and d - off - width,
        // cut to the flap: the flap is the triangle (or more) inside the
        // fold, so the band's ends are clamped to where it lies.
        let band = clip(&flap, d - off - width, d - off);
        if band.len() >= 3 {
            canvas.polygon(&band, stripes[k % stripes.len()].alpha(0.9));
        }
        off += width * 2.2;
        k += 1;
    }
    // Inked edges all round the flap, the fold heaviest.
    for i in 0..flap.len() {
        let a = flap[i];
        let b = flap[(i + 1) % flap.len()];
        line(canvas, a, b, 3.0, ink);
    }
}

/// The part of the convex polygon \`shape\` between the lines x + y = lo
/// and x + y = hi.
fn clip(shape: &[(f32, f32)], lo: f32, hi: f32) -> Vec<(f32, f32)> {
    let cut = |points: Vec<(f32, f32)>, keep: &dyn Fn(f32) -> f32| {
        let mut out = Vec::new();
        for i in 0..points.len() {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            let (sa, sb) = (keep(a.0 + a.1), keep(b.0 + b.1));
            if sa >= 0.0 {
                out.push(a);
            }
            if (sa >= 0.0) != (sb >= 0.0) {
                let k = sa / (sa - sb);
                out.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k));
            }
        }
        out
    };
    let above = cut(shape.to_vec(), &|s| s - lo);
    if above.len() < 3 {
        return above;
    }
    cut(above, &|s| hi - s)
}

/// A straight inked line from \`a\` to \`b\`, \`width\` wide.
fn line(canvas: &mut Canvas<'_>, a: (f32, f32), b: (f32, f32), width: f32, color: Rgba) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.5 {
        return;
    }
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    canvas.polygon(&[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], color);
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

/// The theme's emblem, behind the stamp: its own island, the very one on
/// its wallpaper, rising into place and bobbing.
fn emblem(canvas: &mut Canvas<'_>, theme: &Theme, bounds: Rect, t: f32) {
    let (cx, cy) = bounds.center();
    let h = bounds.h;
    let rise = Easing::OutCubic.apply(((t - 0.25) / 0.4).clamp(0.0, 1.0));
    let bob = (t * 3.0).sin() * h * 0.006;
    let size = (h / 70.0).round().max(4.0);
    crate::voxel::place(canvas, &theme.id, &theme.colors, cx, cy - h * 0.12 + (1.0 - rise) * h * 0.15 + bob, size);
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

    /// The peel: the old screen whole at the start, gone at the end, and
    /// partway, gone at the bottom right while the top left still stands.
    #[test]
    fn the_old_screen_peels_away() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-splash"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let dir = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        let theme = ctx.themes.get("strawberry-milk").unwrap().clone();
        // A stand-in for a dark screen: rows of windows on a night ground.
        let (w, h) = (960u32, 540u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let window = (x / 120) % 2 == 0 && (y / 90) % 2 == 1;
                let [r, g, b] = if window { [52, 40, 78] } else { [28, 22, 44] };
                rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        let still = kirei_ui::still::Still { name: None, width: w, height: h, rgba };
        for (n, t) in [0.0f32, 0.15, 0.3, 0.5, 0.7, 0.85, 1.0].into_iter().enumerate() {
            let image = Offscreen::render(&mut text, (w, h), 1, |canvas| wipe(canvas, &theme, &still, t));
            if let Some(dir) = &dir {
                image.save_png(dir.join(format!("peel-{n}.png"))).unwrap();
            }
            if t == 0.0 {
                assert_eq!(image.pixel(w - 2, h - 2)[3], 255);
            }
            if t == 0.5 {
                assert_eq!(image.pixel(w - 2, h - 2)[3], 0, "the corner has come away");
                assert_eq!(image.pixel(2, 2)[3], 255, "the far corner still stands");
            }
            if t == 1.0 {
                assert_eq!(image.pixel(2, 2)[3], 0);
            }
        }
    }
}
