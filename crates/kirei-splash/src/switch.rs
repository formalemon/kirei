//! `kirei-splash --workspaces` — the change of workspace, marked.
//!
//! Stays running, following niri.
//! When the focused workspace changes, three thin stripes slide through the
//! middle of that screen in the direction of travel with the workspace's
//! number stamped on them (and its name, when it has one), and are gone.
//! Between switches the overlay is clear and still, and clicks always pass
//! through. With motion off it shows nothing.

use std::{
    io,
    time::{Duration, Instant},
};

use kirei_core::{Easing, Rgba, Theme};
use kirei_ui::{Align, Canvas, Cx, Event, Paint, Proxy, Rect, Role, Screen, Screens, Text};
use niri_ipc::{Event as Niri, Request, Response, socket::Socket, state::{EventStreamState, EventStreamStatePart}};

/// The whole mark, in and out: quick, so a run of switches never waits on it.
pub const LENGTH: f32 = 0.42;

#[derive(Debug)]
pub enum Message {
    /// The focused workspace is now `idx` on `output`.
    Switched { output: Option<String>, idx: u8, name: Option<String>, down: bool },
    /// The theme or motion setting may have changed.
    Reload,
}

#[derive(Debug, Clone)]
struct Shown {
    output: Option<String>,
    idx: u8,
    name: Option<String>,
    down: bool,
    start: Instant,
}

#[derive(Debug)]
pub struct Switch {
    ctx: kirei_core::Context,
    shown: Option<Shown>,
}

impl Switch {
    pub fn new(ctx: kirei_core::Context) -> Self {
        Self { ctx, shown: None }
    }
}

/// Follow niri, telling of each change of focused workspace.
fn follow(proxy: &Proxy<Message>) -> io::Result<()> {
    let mut socket = Socket::connect()?;
    match socket.send(Request::EventStream)? {
        Ok(Response::Handled) => {}
        other => return Err(io::Error::other(format!("unexpected reply: {other:?}"))),
    }
    let mut read = socket.read_events();
    let mut state = EventStreamState::default();
    let mut last: Option<(Option<String>, u8)> = None;
    loop {
        let event = read()?;
        let activated = match &event {
            Niri::WorkspaceActivated { id, focused: true } => Some(*id),
            _ => None,
        };
        state.apply(event);
        let Some(id) = activated else { continue };
        let Some(ws) = state.workspaces.workspaces.get(&id) else { continue };
        let here = (ws.output.clone(), ws.idx);
        // The first we hear is where we are, not a move.
        if let Some(before) = last.replace(here.clone())
            && before != here
        {
            let down = before.0 != here.0 || here.1 > before.1;
            proxy.send(Message::Switched { output: here.0, idx: here.1, name: ws.name.clone(), down });
        }
    }
}

impl Screens for Switch {
    type Message = Message;

    fn role(&self) -> Role {
        Role::Splash { namespace: "kirei-switch".to_owned() }
    }

    fn start(&mut self, proxy: Proxy<Message>, _cx: &mut Cx<'_>) {
        let theme_proxy = proxy.clone();
        if let Err(err) = kirei_ui::watch::watch_dir(&self.ctx.paths.state_dir, move || theme_proxy.send(Message::Reload)) {
            eprintln!("kirei-splash: cannot follow theme changes: {err}");
        }
        std::thread::spawn(move || {
            loop {
                if let Err(err) = follow(&proxy) {
                    eprintln!("kirei-splash: lost niri: {err}");
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Reload) => {
                self.ctx.reload_theme();
            }
            Event::Message(Message::Switched { output, idx, name, down }) => {
                if !self.ctx.motion.is_enabled() {
                    return;
                }
                let now = Instant::now();
                // Mid-curtain, the number changes under it; otherwise a new
                // curtain.
                let start = match &self.shown {
                    Some(s) if s.output == output && now.duration_since(s.start).as_secs_f32() < LENGTH * 0.55 => s.start,
                    _ => now,
                };
                self.shown = Some(Shown { output, idx, name, down, start });
                cx.redraw();
            }
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, screen: &Screen, now: Instant) -> Paint {
        canvas.clear(Rgba::new(0, 0, 0, 0));
        let Some(shown) = self.shown.clone() else { return Paint::Idle };
        let t = now.saturating_duration_since(shown.start).as_secs_f32();
        if t >= LENGTH {
            self.shown = None;
            return Paint::Idle;
        }
        if shown.output.is_some() && screen.name.is_some() && shown.output != screen.name {
            return Paint::Animating;
        }
        frame(canvas, &self.ctx.theme, shown.idx, shown.name.as_deref(), shown.down, t);
        Paint::Animating
    }
}

/// The mark `t` seconds in: three thin stripes slide through the middle of
/// the screen in the direction of travel, and the number is stamped on
/// them, small; the rest of the screen is left alone.
pub fn frame(canvas: &mut Canvas<'_>, theme: &Theme, idx: u8, name: Option<&str>, down: bool, t: f32) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let p = t / LENGTH;
    let (cx, cy) = b.center();
    let size = (h * 0.09).clamp(48.0, 120.0);
    let dir = if down { 1.0 } else { -1.0 };
    // In and out: the stripes' run across, sooner for the first.
    let come = |delay: f32| Easing::OutCubic.apply(((p - delay) / 0.35).clamp(0.0, 1.0));
    let go = |delay: f32| Easing::InCubic.apply(((p - 0.62 - delay) / 0.3).clamp(0.0, 1.0));
    let band = size * 0.22;
    for (k, color) in [c.gold, c.iris, c.rose].iter().enumerate() {
        let k = k as f32;
        let (lead, tail) = (come(k * 0.05), go(k * 0.04));
        if lead <= tail {
            continue;
        }
        // A slanted stripe, running across from one side to the other.
        let y = cy + (k - 1.0) * band * 1.4 + size * 0.05;
        let (x0, x1) = (tail * (w + band * 4.0) - band * 2.0, lead * (w + band * 4.0) - band * 2.0);
        let (x0, x1) = if down { (x0, x1) } else { (w - x1, w - x0) };
        let slant = band * 0.8 * dir;
        canvas.polygon(&[(x0 + slant, y - band / 2.0), (x1 + slant, y - band / 2.0), (x1 - slant, y + band / 2.0), (x0 - slant, y + band / 2.0)], color.alpha(0.9));
    }
    // The stamp: the number on the accent, on a hard shadow, landing from
    // 16 px up and to the left with no bounce.
    let shown = ((p - 0.12) / 0.3).clamp(0.0, 1.0);
    let gone = ((p - 0.7) / 0.25).clamp(0.0, 1.0);
    if shown <= 0.0 || gone >= 1.0 {
        return;
    }
    let land = Easing::OutQuint.apply(shown);
    let digits = format!("{idx:02}");
    let number = Text::new(&digits, size, ink).bold();
    let nw = canvas.measure(&number).w + size * 0.5;
    let off = (1.0 - land) * 16.0;
    let tag = Rect::new(cx - nw / 2.0 - off, cy - size * 0.62 - off, nw, size * 1.2);
    let drop = 5.0;
    canvas.with_opacity(land * (1.0 - gone), |canvas| {
        canvas.fill(tag.translate(drop, drop), 0.0, ink);
        canvas.fill(tag, 0.0, c.rose);
        canvas.ink(tag, 0.0);
        canvas.text_in(&number, tag, Align::Center);
        if let Some(name) = name {
            let upper = name.to_uppercase();
            let word = Text::new(&upper, size * 0.22, c.text).bold();
            let lw = canvas.measure(&word).w + size * 0.3;
            let sticker = Rect::new(cx - lw / 2.0, tag.bottom() + size * 0.15, lw, size * 0.38);
            canvas.fill(sticker.translate(3.0, 3.0), 0.0, ink);
            canvas.fill(sticker, 0.0, c.surface);
            canvas.ink(sticker, 0.0);
            canvas.text_in(&word, sticker, Align::Center);
        }
    });
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// Clear before and after; the number stamped in the middle.
    #[test]
    fn covers_quickly_and_is_gone() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-switch"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let theme = ctx.themes.get("vapor-sunset").unwrap().clone();
        let out = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        for (n, t) in [0.0f32, 0.08, 0.16, 0.24, 0.3, 0.36, 0.42].into_iter().enumerate() {
            let image = Offscreen::render(&mut text, (480, 270), 1, |canvas| frame(canvas, &theme, 3, None, true, t));
            // Clear before and after; the corners never covered.
            assert_eq!(image.pixel(5, 5)[3], 0, "corner clear at {t}");
            let middle = image.pixel(240, 135)[3];
            match n {
                0 | 6 => assert_eq!(middle, 0, "clear at {t}"),
                3 => assert_eq!(middle, 255, "stamped at {t}"),
                _ => {}
            }
            if let Some(dir) = &out {
                image.save_png(dir.join(format!("switch-{n}.png"))).unwrap();
            }
        }
    }
}
