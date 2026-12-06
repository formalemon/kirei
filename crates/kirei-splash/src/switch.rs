//! `kirei-splash --workspaces` — the change of workspace, marked.
//!
//! Stays running, following niri. When the focused workspace changes, a
//! quick curtain of the theme's stripes sweeps across that screen in the
//! direction of travel, with the workspace's number stamped on it (and its
//! name, when it has one), and pulls away: the theme splash, in a blink.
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

/// The mark `t` seconds in: stripes sweep across in the direction of
/// travel and back out the far side; the number is stamped while covered.
pub fn frame(canvas: &mut Canvas<'_>, theme: &Theme, idx: u8, name: Option<&str>, down: bool, t: f32) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    let c = &theme.colors;
    let ink = kirei_core::look::ink();
    let stripes = [ink, c.iris, c.gold, c.rose, c.base];
    let p = t / LENGTH;
    let skew = w * 0.18;
    let span = h + skew;
    for (i, color) in stripes.iter().enumerate() {
        let f = i as f32;
        let lead = Easing::OutCubic.apply(((p - f * 0.035) / 0.4).clamp(0.0, 1.0)) * (span + skew);
        let back = Easing::InOutCubic.apply(((p - 0.55 - (4.0 - f) * 0.03) / 0.38).clamp(0.0, 1.0)) * (span + skew);
        if lead <= back {
            continue;
        }
        // Bands slanted across the screen, travelling down (or up).
        let (a, z) = (back - skew, lead);
        let shape = [(0.0, a), (w, a - skew), (w, z - skew), (0.0, z)];
        let shape = if down { shape } else { shape.map(|(x, y)| (x, h - y)) };
        canvas.polygon(&shape, *color);
    }
    // The stamp: the number on the accent, on its ink shadow, landing from
    // up and to the left with no bounce; gone as the curtain goes.
    let shown = ((p - 0.22) / 0.2).clamp(0.0, 1.0);
    let gone = ((p - 0.62) / 0.14).clamp(0.0, 1.0);
    if shown <= 0.0 || gone >= 1.0 {
        return;
    }
    let land = Easing::OutQuint.apply(shown);
    let (cx, cy) = b.center();
    let size = (h * 0.2).clamp(80.0, 260.0);
    let digits = format!("{idx:02}");
    let number = Text::new(&digits, size, ink).bold();
    let nw = canvas.measure(&number).w + size * 0.5;
    let tag = Rect::new(cx - nw / 2.0, cy - size * 0.72, nw, size * 1.25);
    let off = (1.0 - land) * 16.0;
    let tag = tag.translate(-off, -off);
    let drop = size * 0.07;
    canvas.with_opacity(1.0 - gone, |canvas| {
        canvas.fill(tag.translate(drop, drop), 0.0, c.iris);
        canvas.fill(tag, 0.0, c.rose);
        canvas.ink(tag, 0.0);
        canvas.text_in(&number, tag, Align::Center);
        let label = name.map_or_else(|| "WORKSPACE".to_owned(), str::to_uppercase);
        let word = Text::new(&label, size * 0.16, c.text).bold();
        let lw = canvas.measure(&word).w + size * 0.3;
        let sticker = Rect::new(cx - lw / 2.0, tag.bottom() + size * 0.12, lw, size * 0.3);
        canvas.fill(sticker.translate(drop * 0.5, drop * 0.5), 0.0, ink);
        canvas.fill(sticker, 0.0, c.surface);
        canvas.ink(sticker, 0.0);
        canvas.text_in(&word, sticker, Align::Center);
    });
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// Clear before and after; covered in the middle, the number stamped.
    #[test]
    fn covers_quickly_and_is_gone() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-switch"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let theme = ctx.themes.get("vapor-sunset").unwrap().clone();
        let out = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        for (n, t) in [0.0f32, 0.08, 0.16, 0.24, 0.3, 0.36, 0.42].into_iter().enumerate() {
            let image = Offscreen::render(&mut text, (480, 270), 1, |canvas| frame(canvas, &theme, 3, None, true, t));
            let corner = image.pixel(5, 135)[3];
            match n {
                0 | 6 => assert_eq!(corner, 0, "clear at {t}"),
                3 => assert_eq!(corner, 255, "covered at {t}"),
                _ => {}
            }
            if let Some(dir) = &out {
                image.save_png(dir.join(format!("switch-{n}.png"))).unwrap();
            }
        }
    }
}
