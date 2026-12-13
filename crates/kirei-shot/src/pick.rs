//! The picker: the screen held still, quietened towards the theme's base,
//! and what is dragged over brought back to life.
//!
//! Drag to choose a region; drag inside it to move it, or by a corner to
//! change it; a click alone takes the whole screen. Enter, Space, a double
//! click inside, or the toolbar's button takes it. Tab turns between a
//! shot and film.
//!
//! A shot is developed: a flash of the shutter, the region lifted off the
//! screen as a print on its own shadow, and the print carried off to where
//! notifications land, as "Screenshot saved" stamps down there with it.
//! Film goes to the recorder ([`crate::film`]), which counts it in.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use kirei_core::{
    Context, Easing, Figure, Rgba, Transition, Tween,
    style::{space, type_scale},
};
use kirei_ui::{
    Align, App, Button, Canvas, Cursor, Cx, Event, Key, KeyEvent, Paint, Picture, PointerEvent,
    Proxy, Rect, SurfaceSpec, Text, figure, press::Presses, sticker, still::Still,
};

use crate::{
    config::{Remembered, ShotConfig},
    film::Plan,
    region::{self, Corner, Cut},
    save,
};

/// What a take makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Shot,
    Film,
}

/// Something on the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Mode(Mode),
    Sound,
    Take,
}

/// What a drag is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    None,
    /// Drawing a region from `anchor` to the pointer; `moved` once the
    /// pointer has gone further than a click.
    Drawing { anchor: (f32, f32), from: (f32, f32), moved: bool },
    /// Moving the region, held at this offset from its corner.
    Moving { grip: (f32, f32) },
}

#[derive(Debug)]
pub enum Message {
    /// The shot is on the disk (and the clipboard), or isn't.
    Saved(Result<PathBuf, String>),
    /// Run again while open: close.
    Close,
}

/// A shot being developed.
struct Develop {
    start: Instant,
    /// Where the region was, in logical pixels.
    rect: Rect,
    /// The region's pixels, R, G, B, A.
    pixels: Vec<u8>,
    size: (u32, u32),
    /// The same, small, for the flight.
    small: Option<Picture>,
    /// How long each part takes, motion applied.
    shutter: f32,
    lift: f32,
    fly: f32,
    /// Where it was kept, once it is.
    saved: Option<Result<PathBuf, String>>,
    /// The notification has been sent.
    announced: bool,
}

impl Develop {
    fn length(&self) -> f32 {
        self.shutter + self.lift + self.fly
    }

    fn elapsed(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.start).as_secs_f32()
    }
}

/// The toolbar's height, and its pieces'.
const BAR: f32 = 48.0;
const PIECE: f32 = 34.0;
/// How near a corner the pointer must be to take it.
const REACH: f32 = 10.0;
/// Two clicks this close in time are a double click.
const DOUBLE: Duration = Duration::from_millis(400);

pub struct Picker {
    ctx: Context,
    config: ShotConfig,
    remembered: Remembered,
    mode: Mode,
    sound: bool,
    screen: Option<String>,
    still: Option<Still>,
    /// The still, and the still quietened, in the canvas's byte order and
    /// size: made on the first frame.
    clean: Option<Picture>,
    quiet: Option<Picture>,
    bounds: Rect,
    selection: Option<Rect>,
    drag: Drag,
    pointer: Option<(f32, f32)>,
    last_click: Option<(Instant, (f32, f32))>,
    controls: Vec<(Rect, Control)>,
    hovered: Option<Control>,
    /// How far the screen has quietened: 0 as it was, 1 quiet.
    dim: Tween<f32>,
    /// How far the hint, then the toolbar, are shown.
    hint: Tween<f32>,
    develop: Option<Develop>,
    presses: Presses,
    proxy: Option<Proxy<Message>>,
    closing: bool,
    /// What it came to, for whoever ran it to act on once it has gone.
    outcome: Arc<Mutex<Outcome>>,
}

/// What the picker comes to.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Roll film on this plan.
    pub roll: Option<Plan>,
    /// Why nothing could be taken.
    pub problem: Option<String>,
}

impl Picker {
    pub fn new(ctx: Context, config: ShotConfig, mode: Mode, screen: Option<String>, still: Option<Still>) -> Self {
        let remembered = Remembered::read(&ctx.paths.state_dir);
        let presses = Presses::new(ctx.motion.is_enabled());
        Self {
            sound: remembered.sound,
            remembered,
            ctx,
            config,
            mode,
            screen,
            still,
            clean: None,
            quiet: None,
            bounds: Rect::default(),
            selection: None,
            drag: Drag::None,
            pointer: None,
            last_click: None,
            controls: Vec::new(),
            hovered: None,
            dim: Tween::new(0.0),
            hint: Tween::new(0.0),
            develop: None,
            presses,
            proxy: None,
            closing: false,
            outcome: Arc::default(),
        }
    }

    /// Where the outcome will be, once the picker has run.
    pub fn outcome(&self) -> Arc<Mutex<Outcome>> {
        Arc::clone(&self.outcome)
    }

    fn fail(&mut self, problem: String, cx: &mut Cx<'_>) {
        if let Ok(mut outcome) = self.outcome.lock() {
            outcome.problem = Some(problem);
        }
        cx.exit();
    }

    /// The region a take would take: the one chosen, or the whole screen.
    fn target(&self) -> Rect {
        self.selection.unwrap_or(self.bounds)
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Where the toolbar goes: along the foot of the screen, unless the
    /// region reaches down there, then along its head.
    fn toolbar(&self, width: f32) -> Rect {
        let b = self.bounds;
        let foot = Rect::new((b.x + (b.w - width) / 2.0).round(), b.bottom() - space::XXL - BAR, width, BAR);
        let head = Rect::new(foot.x, b.y + 56.0, width, BAR);
        match self.selection {
            Some(sel) if sel.bottom() > foot.y - space::LG && sel.y > head.bottom() + space::LG => head,
            _ => foot,
        }
    }

    fn take(&mut self, cx: &mut Cx<'_>) {
        if self.develop.is_some() || self.closing {
            return;
        }
        let target = self.target();
        // A region is remembered; the whole screen is not, for a picker
        // that opened on it would leave nothing to drag over.
        if let Some(selection) = self.selection
            && selection != self.bounds
        {
            self.remembered.region = Some((
                [selection.x, selection.y, selection.w, selection.h],
                (self.bounds.w as u32, self.bounds.h as u32),
            ));
        }
        self.remembered.sound = self.sound;
        self.remembered.write(&self.ctx.paths.state_dir);
        match self.mode {
            Mode::Film => {
                let whole = self.selection.is_none_or(|sel| sel == self.bounds);
                let plan = Plan {
                    output: self.screen.clone(),
                    region: (!whole).then_some([target.x as i32, target.y as i32, target.w as i32, target.h as i32]),
                    sound: self.sound,
                };
                if let Ok(mut outcome) = self.outcome.lock() {
                    outcome.roll = Some(plan);
                }
                cx.exit();
            }
            Mode::Shot => self.develop(target, cx),
        }
    }

    /// Cut the region out of the still, keep it on another thread, and
    /// start developing the print.
    fn develop(&mut self, rect: Rect, cx: &mut Cx<'_>) {
        let Some(still) = &self.still else {
            return self.fail("the screen could not be read".to_owned(), cx);
        };
        let Some(cut) = Cut::of(rect, (self.bounds.w, self.bounds.h), (still.width, still.height)) else {
            return;
        };
        let pixels = cut.from(&still.rgba, still.width);
        let dir = self.config.pictures_dir();
        let (w, h) = (cut.w, cut.h);
        let keep = pixels.clone();
        if let Some(proxy) = self.proxy.clone() {
            let _ = thread::Builder::new().name("kirei-shot-keep".to_owned()).spawn(move || {
                proxy.send(Message::Saved(save::write(&dir, w, h, &keep)));
            });
        }
        self.begin_develop(rect, pixels, (w, h), Instant::now());
        cx.set_cursor(Cursor::Default);
        cx.redraw();
        // Motion off: no print, only the word.
        let length = self.develop.as_ref().map_or(0.0, Develop::length);
        cx.wake_in(Duration::from_secs_f32(length.max(0.001)));
    }

    /// The print starts developing at `now`.
    fn begin_develop(&mut self, rect: Rect, pixels: Vec<u8>, (w, h): (u32, u32), now: Instant) {
        let motion = &self.ctx.motion;
        let secs = |ms: u64| motion.apply(Transition::new(ms, Easing::Linear)).duration.as_secs_f32();
        // Small enough for the flight, where it is drawn at a fraction of
        // its size each frame.
        let small = Picture::from_rgba(w, h, pixels.clone()).map(|picture| {
            let s = (480.0 / w.max(h) as f32).min(1.0);
            picture.fitted(((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1), kirei_core::wallpaper::Fit::Cover, Rgba::TRANSPARENT)
        });
        self.develop = Some(Develop {
            start: now,
            rect,
            pixels,
            size: (w, h),
            small,
            shutter: secs(110),
            lift: secs(240),
            fly: secs(460),
            saved: None,
            announced: false,
        });
        self.drag = Drag::None;
        self.hint.set(0.0, motion.apply(Transition::DISMISS), now);
    }

    /// Say the shot is kept, once it is and the print has arrived; then go.
    fn settle(&mut self, cx: &mut Cx<'_>) {
        let now = Instant::now();
        let Some(develop) = &mut self.develop else {
            return;
        };
        let arrived = develop.elapsed(now) >= develop.length();
        match (&develop.saved, arrived, develop.announced) {
            (Some(Ok(path)), true, false) => {
                save::announce(path, develop.size.0, develop.size.1);
                develop.announced = true;
                cx.exit();
            }
            (Some(Err(err)), _, _) => {
                let err = err.clone();
                self.fail(err, cx);
            }
            _ => {}
        }
    }

    fn close(&mut self, cx: &mut Cx<'_>) {
        if self.closing {
            return;
        }
        self.closing = true;
        let back = self.ctx.motion.apply(Transition::DISMISS);
        self.dim.set(0.0, back, Instant::now());
        self.hint.set(0.0, back, Instant::now());
        cx.wake_in(back.duration);
        cx.redraw();
    }

    fn key(&mut self, key: KeyEvent, cx: &mut Cx<'_>) {
        let bounds = self.bounds;
        let step = if key.mods.shift { 10.0 } else { 1.0 };
        match key.key {
            Key::Escape if !matches!(self.drag, Drag::None) => {
                self.drag = Drag::None;
                self.selection = None;
            }
            Key::Escape => return self.close(cx),
            Key::Enter | Key::Char(' ') => return self.take(cx),
            Key::Tab => self.set_mode(if self.mode == Mode::Shot { Mode::Film } else { Mode::Shot }),
            Key::Char('s' | 'S') if key.mods.is_plain() => self.set_mode(Mode::Shot),
            Key::Char('f' | 'F' | 'r' | 'R') if key.mods.is_plain() => self.set_mode(Mode::Film),
            Key::Char('m' | 'M') if key.mods.is_plain() => self.sound = !self.sound,
            Key::Char('a' | 'A') => self.selection = Some(bounds),
            Key::Left | Key::Right | Key::Up | Key::Down => {
                let Some(sel) = self.selection else { return };
                let (dx, dy) = match key.key {
                    Key::Left => (-step, 0.0),
                    Key::Right => (step, 0.0),
                    Key::Up => (0.0, -step),
                    _ => (0.0, step),
                };
                self.selection = Some(if key.mods.ctrl || key.mods.alt {
                    region::grown(sel, dx, dy, bounds)
                } else {
                    region::moved(sel, dx, dy, bounds)
                });
            }
            _ => return,
        }
        cx.redraw();
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut Cx<'_>) {
        let bounds = self.bounds;
        match event {
            PointerEvent::Enter { x, y } | PointerEvent::Move { x, y } => {
                self.pointer = Some((x, y));
                match self.drag {
                    Drag::Drawing { anchor, from, moved } => {
                        let moved = moved || (x - from.0).abs() > region::LEAST || (y - from.1).abs() > region::LEAST;
                        self.drag = Drag::Drawing { anchor, from, moved };
                        if moved {
                            self.selection = Some(region::span(anchor, (x, y), bounds));
                        }
                        cx.redraw();
                    }
                    Drag::Moving { grip } => {
                        if let Some(sel) = self.selection {
                            self.selection = Some(region::moved(sel, x - grip.0 - sel.x, y - grip.1 - sel.y, bounds));
                            cx.redraw();
                        }
                    }
                    Drag::None => {
                        let hovered = self.control_at(x, y);
                        if hovered != self.hovered {
                            self.hovered = hovered;
                            cx.redraw();
                        }
                    }
                }
                cx.set_cursor(self.cursor_at(x, y));
            }
            PointerEvent::Leave => self.pointer = None,
            PointerEvent::Press { x, y, button: Button::Left } => {
                if let Some(control) = self.control_at(x, y) {
                    if let Some((rect, _)) = self.controls.iter().find(|(_, c)| *c == control) {
                        self.presses.press(*rect, Instant::now());
                    }
                    match control {
                        Control::Mode(mode) => self.set_mode(mode),
                        Control::Sound => self.sound = !self.sound,
                        Control::Take => return self.take(cx),
                    }
                    return cx.redraw();
                }
                let now = Instant::now();
                let double = self
                    .last_click
                    .is_some_and(|(at, (px, py))| now.duration_since(at) < DOUBLE && (px - x).abs() < 6.0 && (py - y).abs() < 6.0);
                self.last_click = Some((now, (x, y)));
                match self.selection {
                    Some(sel) if double && sel.contains(x, y) => return self.take(cx),
                    // The whole screen chosen: a drag anywhere draws anew.
                    Some(sel) if sel == self.bounds => {
                        self.drag = Drag::Drawing { anchor: (x, y), from: (x, y), moved: false };
                    }
                    Some(sel) => match region::corner_at(sel, x, y, REACH) {
                        Some(corner) => {
                            self.drag = Drag::Drawing { anchor: corner.opposite().of(sel), from: (x, y), moved: true };
                        }
                        None if sel.contains(x, y) => self.drag = Drag::Moving { grip: (x - sel.x, y - sel.y) },
                        None => self.drag = Drag::Drawing { anchor: (x, y), from: (x, y), moved: false },
                    },
                    None if double => return self.take(cx),
                    None => self.drag = Drag::Drawing { anchor: (x, y), from: (x, y), moved: false },
                }
                cx.redraw();
            }
            PointerEvent::Release { button: Button::Left, .. } => {
                // A click alone, drawing nothing: the whole screen.
                if let Drag::Drawing { moved: false, .. } = self.drag {
                    self.selection = Some(bounds);
                }
                if let Some(sel) = self.selection
                    && (sel.w < region::LEAST || sel.h < region::LEAST)
                {
                    self.selection = Some(bounds);
                }
                self.drag = Drag::None;
                cx.redraw();
            }
            PointerEvent::Press { button: Button::Right, .. } => self.close(cx),
            _ => {}
        }
    }

    fn control_at(&self, x: f32, y: f32) -> Option<Control> {
        if !matches!(self.drag, Drag::None) {
            return None;
        }
        self.controls.iter().find(|(rect, _)| rect.contains(x, y)).map(|(_, control)| *control)
    }

    fn cursor_at(&self, x: f32, y: f32) -> Cursor {
        match self.drag {
            Drag::Moving { .. } => return Cursor::Grabbing,
            Drag::Drawing { .. } => return Cursor::Crosshair,
            Drag::None => {}
        }
        if self.control_at(x, y).is_some() {
            return Cursor::Pointer;
        }
        match self.selection {
            Some(sel) if sel != self.bounds => match region::corner_at(sel, x, y, REACH) {
                Some(corner) if corner.falls() => Cursor::NwseResize,
                Some(_) => Cursor::NeswResize,
                None if sel.contains(x, y) => Cursor::Move,
                None => Cursor::Crosshair,
            },
            _ => Cursor::Crosshair,
        }
    }

    /// The still and its quiet copy, for a canvas of this many pixels.
    fn prepare(&mut self, canvas: &Canvas<'_>) {
        let size = (canvas.size().w * canvas.scale(), canvas.size().h * canvas.scale());
        let (pw, ph) = (size.0.round() as u32, size.1.round() as u32);
        if self.clean.as_ref().is_some_and(|clean| clean.size() == (pw, ph)) {
            return;
        }
        let base = self.ctx.theme.colors.base;
        let mut clean = match &self.still {
            Some(still) => Picture::from_rgba(still.width, still.height, still.rgba.clone())
                .map(|picture| {
                    if picture.size() == (pw, ph) {
                        picture
                    } else {
                        picture.fitted(pw, ph, kirei_core::wallpaper::Fit::Cover, base)
                    }
                })
                .unwrap_or_else(|| Picture::solid(pw, ph, base)),
            None => Picture::solid(pw, ph, base),
        };
        let mut quiet = clean.clone().tinted(base, 0.55);
        if canvas.is_bgra() {
            clean.swap_red_blue();
            quiet.swap_red_blue();
        }
        self.clean = Some(clean);
        self.quiet = Some(quiet);
    }
}

impl App for Picker {
    type Message = Message;

    fn surface(&self) -> SurfaceSpec {
        SurfaceSpec {
            exclusive_zone: -1,
            output: self.screen.clone(),
            ..SurfaceSpec::overlay("kirei-shot")
        }
    }

    fn start(&mut self, proxy: Proxy<Message>, cx: &mut Cx<'_>) {
        let heard = proxy.clone();
        let _ = kirei_core::ipc::listen(crate::PICKER, move |word| {
            if word == "close" {
                heard.send(Message::Close);
            }
            true
        });
        self.proxy = Some(proxy);
        let now = Instant::now();
        self.dim.set(1.0, self.ctx.motion.apply(Transition::new(180, Easing::OutCubic)), now);
        self.hint.set(1.0, self.ctx.motion.apply(Transition::REVEAL), now);
        cx.set_cursor(Cursor::Crosshair);
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Resized { width, height } => {
                self.bounds = Rect::new(0.0, 0.0, width as f32, height as f32);
                // The last region, on a screen the same size.
                if self.selection.is_none()
                    && let Some(([x, y, w, h], size)) = self.remembered.region
                    && size == (width, height)
                    && !(x <= 0.0 && y <= 0.0 && w >= width as f32 && h >= height as f32)
                {
                    self.selection = Some(Rect::new(x, y, w, h));
                }
                cx.redraw();
            }
            Event::Message(Message::Saved(saved)) => {
                if let Some(develop) = &mut self.develop {
                    develop.saved = Some(saved);
                }
                self.settle(cx);
            }
            Event::Message(Message::Close) => self.close(cx),
            Event::Wake if self.closing => cx.exit(),
            Event::Wake => self.settle(cx),
            _ if self.develop.is_some() || self.closing => {}
            Event::Key(key) => self.key(key, cx),
            Event::Pointer(event) => self.pointer(event, cx),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> Paint {
        self.prepare(canvas);
        let bounds = canvas.bounds();
        if self.bounds.w <= 0.0 {
            self.bounds = bounds;
        }
        let colors = self.ctx.theme.colors.clone();
        let accent = self.ctx.accent();
        let scale = canvas.scale();
        let mut moving = self.dim.is_animating(now) || self.hint.is_animating(now);

        // What is chosen stays as it was; the rest is quietened.
        let develop_t = self.develop.as_ref().map(|d| d.elapsed(now));
        let mut dim = self.dim.get(now);
        if let (Some(d), Some(t)) = (&self.develop, develop_t) {
            // The screen comes back as the print leaves it.
            let back = ((t - d.shutter) / (d.lift + d.fly).max(0.001)).clamp(0.0, 1.0);
            dim *= 1.0 - Easing::InOutCubic.apply(back);
        }
        if let (Some(clean), Some(quiet)) = (&self.clean, &self.quiet) {
            let mut raw = canvas.raw();
            lay(&mut raw, clean, None);
            if dim > 0.0 {
                mix(&mut raw, quiet, dim);
            }
            let lit = match (&self.develop, self.selection) {
                (Some(d), _) => Some(d.rect),
                (None, Some(sel)) => Some(sel),
                (None, None) => None,
            };
            if let Some(lit) = lit
                && dim > 0.0
            {
                let px = Rect::new(lit.x * scale, lit.y * scale, lit.w * scale, lit.h * scale);
                lay(&mut raw, clean, Some(px));
            }
        }

        self.controls.clear();
        if let Some(t) = develop_t {
            self.draw_develop(canvas, t, &colors);
            let length = self.develop.as_ref().map_or(0.0, Develop::length);
            moving |= t < length;
        } else {
            if let Some(sel) = self.selection {
                // Film is marked in love, as the recording will be.
                let mark = if self.mode == Mode::Film { colors.love } else { accent };
                self.draw_selection(canvas, sel, mark);
            }
            let shown = self.hint.get(now);
            if self.selection.is_none() {
                self.draw_hint(canvas, shown, &colors);
            }
            self.draw_toolbar(canvas, shown, accent, &colors);
        }
        moving |= self.presses.draw(canvas, now, accent);
        Paint::when(moving)
    }
}

impl Picker {
    /// The region's frame: an ink line round it, square knobs at its
    /// corners, and its size on a D-shaped tag.
    fn draw_selection(&self, canvas: &mut Canvas<'_>, sel: Rect, accent: Rgba) {
        let ink = kirei_core::look::ink();
        let whole = sel == self.bounds;
        if !whole {
            canvas.ink(sel.inset(-2.0), 0.0);
            for corner in Corner::ALL {
                let (x, y) = corner.of(sel);
                let knob = Rect::new(x - 5.0, y - 5.0, 10.0, 10.0);
                canvas.fill(knob.inset(-2.0), 0.0, ink);
                canvas.fill(knob, 0.0, accent);
            }
        }
        // The size, in the screen's own pixels.
        let (pw, ph) = self
            .still
            .as_ref()
            .and_then(|still| Cut::of(sel, (self.bounds.w, self.bounds.h), (still.width, still.height)))
            .map_or((sel.w as u32, sel.h as u32), |cut| (cut.w, cut.h));
        let label = format!("{pw} × {ph}");
        let size = self.ctx.config.appearance.font_size * type_scale::SMALL;
        let text = Text::new(&label, size, ink).bold().tabular();
        let w = canvas.measure(&text).w + space::MD + 14.0;
        let h = 24.0;
        let below = sel.bottom() + 8.0;
        let (x, y) = if whole {
            (self.bounds.x + space::LG, self.bounds.y + space::LG)
        } else if below + h + 4.0 < self.bounds.bottom() {
            (sel.x - 2.0, below)
        } else {
            (sel.x + 6.0, sel.bottom() - h - 6.0)
        };
        let tag = Rect::new(x.max(self.bounds.x + 2.0), y, w, h);
        canvas.fill_d(tag.translate(3.0, 3.0), ink);
        canvas.fill_d(tag, accent);
        canvas.stroke_d(tag, ink);
        canvas.text_in(&text, Rect::new(tag.x + space::SM, tag.y, tag.w, tag.h), Align::Start);
    }

    /// What to do, in the middle of a quiet screen, until something is.
    fn draw_hint(&self, canvas: &mut Canvas<'_>, shown: f32, colors: &kirei_core::Palette) {
        if shown <= 0.0 {
            return;
        }
        let base = self.ctx.config.appearance.font_size;
        let title = Text::new("Drag over what to take", base * type_scale::HEADING, colors.text).bold();
        let line = Text::new("Click for the whole screen  ·  Tab: shot or film  ·  Esc: leave", base * type_scale::SMALL, colors.subtle);
        let (tw, lw) = (canvas.measure(&title).w, canvas.measure(&line).w);
        let w = tw.max(lw) + 2.0 * space::XL;
        let h = 84.0;
        let rest = self.bounds.centered(w, h);
        // Stamped down from up and to the left.
        let off = 16.0 * (1.0 - shown);
        let card = rest.translate(-off, -off);
        canvas.with_opacity(shown, |canvas| {
            sticker::sticker(canvas, card, colors.surface);
            canvas.text_in(&title, Rect::new(card.x, card.y + 14.0, card.w, 30.0), Align::Center);
            canvas.text_in(&line, Rect::new(card.x, card.y + 48.0, card.w, 22.0), Align::Center);
        });
    }

    /// The toolbar: shot or film, the sound (for film), and the button
    /// that takes it.
    fn draw_toolbar(&mut self, canvas: &mut Canvas<'_>, shown: f32, accent: Rgba, colors: &kirei_core::Palette) {
        if shown <= 0.0 {
            return;
        }
        let base = self.ctx.config.appearance.font_size;
        let ink = kirei_core::look::ink();
        let pad = (BAR - PIECE) / 2.0;
        let mode_w = 92.0;
        let take_w = 112.0;
        let film = self.mode == Mode::Film;
        let width = pad + 2.0 * mode_w + pad + if film { PIECE + pad } else { 0.0 } + take_w + pad;
        let bar = self.toolbar(width);
        let off = 16.0 * (1.0 - shown);
        let bar = bar.translate(-off, -off);
        canvas.set_opacity(shown);
        sticker::sticker(canvas, bar, colors.surface);
        let mut x = bar.x + pad;
        let y = bar.y + pad;
        for (mode, figure, label) in [(Mode::Shot, Figure::Camera, "Shot"), (Mode::Film, Figure::Record, "Film")] {
            let rect = Rect::new(x, y, mode_w, PIECE);
            let chosen = self.mode == mode;
            let hovered = self.hovered == Some(Control::Mode(mode));
            if chosen {
                sticker::chosen(canvas, rect, colors.overlay, accent);
            } else if hovered {
                canvas.fill(rect, 0.0, colors.overlay.alpha(0.5));
            }
            let tint = if chosen { colors.text } else { colors.subtle };
            let tint = if mode == Mode::Film && chosen { colors.love.mix(colors.text, 0.2) } else { tint };
            let icon = Rect::new(rect.x + 10.0, rect.y + (PIECE - 18.0) / 2.0, 18.0, 18.0);
            figure::draw(canvas, figure, (icon.x, icon.y), 18.0, figure::Look::new(tint));
            let text = Text::new(label, base, if chosen { colors.text } else { colors.subtle }).medium();
            canvas.text_in(&text, Rect::new(icon.right() + 8.0, rect.y, rect.w - 36.0, PIECE), Align::Start);
            self.controls.push((rect, Control::Mode(mode)));
            x += mode_w;
        }
        x += pad;
        if film {
            let rect = Rect::new(x, y, PIECE, PIECE);
            if self.hovered == Some(Control::Sound) {
                canvas.fill(rect, 0.0, colors.overlay.alpha(0.5));
            }
            let figure = if self.sound { Figure::Speaker(3) } else { Figure::SpeakerMuted };
            let tint = if self.sound { colors.text } else { colors.subtle };
            figure::draw(canvas, figure, (rect.x + 8.0, rect.y + 8.0), 18.0, figure::Look::new(tint));
            self.controls.push((rect, Control::Sound));
            x += PIECE + pad;
        }
        // The button: kirei's D, square where it meets the bar, round
        // where it points into the screen.
        let rect = Rect::new(x, y, take_w, PIECE);
        let lift = if self.hovered == Some(Control::Take) { 2.0 } else { 0.0 };
        let face = rect.translate(-lift, -lift);
        let fill = if film { colors.love } else { accent };
        canvas.fill_d(rect.translate(3.0, 3.0), ink);
        canvas.fill_d(face, fill);
        canvas.stroke_d(face, ink);
        let word = if film { "Roll" } else { "Take" };
        let text = Text::new(word, base, ink).bold();
        let hint = Text::new("⏎", base * type_scale::SMALL, ink.alpha(0.6));
        canvas.text_in(&text, Rect::new(face.x + 14.0, face.y, face.w, PIECE), Align::Start);
        canvas.text_in(&hint, Rect::new(face.x, face.y, face.w - 18.0, PIECE), Align::End);
        self.controls.push((rect, Control::Take));
        canvas.set_opacity(1.0);
    }

    /// The print, `t` seconds into its developing: the shutter's flash, the
    /// lift onto its shadow, the flight to where notifications land.
    fn draw_develop(&self, canvas: &mut Canvas<'_>, t: f32, colors: &kirei_core::Palette) {
        let Some(d) = &self.develop else { return };
        let ink = kirei_core::look::ink();
        let paper = colors.base.mix(Rgba::rgb(255, 255, 255), 0.88);
        let margin = 8.0;
        let lifted = ((t - d.shutter) / d.lift.max(0.001)).clamp(0.0, 1.0);
        let lifted = Easing::OutCubic.apply(lifted);
        let flown = ((t - d.shutter - d.lift) / d.fly.max(0.001)).clamp(0.0, 1.0);
        let flown_e = Easing::InOutCubic.apply(flown);
        if t >= d.length() {
            return;
        }

        // Where it flies to: the corner notifications stamp into.
        let (sw, sh) = (d.rect.w.max(1.0), d.rect.h.max(1.0));
        let fit = (240.0 / sw).min(150.0 / sh).min(1.0);
        let (tw, th) = (sw * fit, sh * fit);
        let goal = Rect::new(self.bounds.right() - space::LG - tw - 40.0, 36.0 + space::XL, tw, th);
        let lerp = |a: f32, b: f32| a + (b - a) * flown_e;
        let lift = 6.0 * lifted;
        let start = d.rect.translate(-lift, -lift);
        let at = Rect::new(lerp(start.x, goal.x), lerp(start.y, goal.y), lerp(start.w, goal.w), lerp(start.h, goal.h));
        let edge = margin * lifted * (1.0 - 0.4 * flown_e);
        let print = at.inset(-edge);
        let shadow = 7.0 * lifted;
        // A little turn as it goes, the way a print is tossed.
        let tilt = -4.0 * (std::f32::consts::PI * flown).sin() * lifted;
        // At the very end it fades into the toast that lands under it.
        let fade = 1.0 - ((flown - 0.85) / 0.15).clamp(0.0, 1.0);
        let (cx, cy) = print.center();
        canvas.with_opacity(fade, |canvas| {
            canvas.with_tilt(tilt, cx, cy, |canvas| {
                if lifted > 0.0 {
                    canvas.fill(print.translate(shadow, shadow), 0.0, ink);
                    canvas.fill(print, 0.0, paper);
                }
                let big = at.w * canvas.scale() > 480.0;
                match (&d.small, big) {
                    (Some(small), false) => {
                        let (w, h) = small.size();
                        canvas.pixels(small.rgba(), w, h, at);
                    }
                    _ => {
                        canvas.pixels(&d.pixels, d.size.0, d.size.1, at);
                    }
                }
                if lifted > 0.0 {
                    canvas.ink(print, 0.0);
                }
            });
        });

        // The shutter: a flash over what was taken, gone at once.
        let flash = 1.0 - (t / d.shutter.max(0.001)).clamp(0.0, 1.0);
        if flash > 0.0 {
            canvas.fill(d.rect, 0.0, Rgba::rgb(255, 255, 255).alpha(0.75 * flash * flash));
        }
    }
}

/// Copy `picture` (in the canvas's order and size) onto the canvas: all of
/// it, or only `within` (in the canvas's pixels).
fn lay(raw: &mut kirei_ui::Raw<'_>, picture: &Picture, within: Option<Rect>) {
    let (w, h) = (raw.width as usize, raw.height as usize);
    if picture.size() != (raw.width, raw.height) {
        return;
    }
    let source = picture.rgba();
    let Some(rect) = within else {
        raw.pixels.copy_from_slice(&source[..raw.pixels.len()]);
        return;
    };
    let x0 = (rect.x.round().max(0.0) as usize).min(w);
    let x1 = (rect.right().round().max(0.0) as usize).min(w);
    let y0 = (rect.y.round().max(0.0) as usize).min(h);
    let y1 = (rect.bottom().round().max(0.0) as usize).min(h);
    if x1 <= x0 {
        return;
    }
    for row in y0..y1 {
        let at = (row * w + x0) * 4;
        let end = (row * w + x1) * 4;
        raw.pixels[at..end].copy_from_slice(&source[at..end]);
    }
}

/// Mix `picture` over the canvas, `amount` of the way.
fn mix(raw: &mut kirei_ui::Raw<'_>, picture: &Picture, amount: f32) {
    if picture.size() != (raw.width, raw.height) {
        return;
    }
    let m = (amount.clamp(0.0, 1.0) * 256.0) as u32;
    if m >= 256 {
        raw.pixels.copy_from_slice(&picture.rgba()[..raw.pixels.len()]);
        return;
    }
    for (d, s) in raw.pixels.iter_mut().zip(picture.rgba()) {
        *d = ((u32::from(*d) * (256 - m) + u32::from(*s) * m) >> 8) as u8;
    }
}

#[cfg(test)]
mod tests {
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// A picker on a 1920 × 1080 screen showing `theme`'s wallpaper.
    fn picker(theme: &str, mode: Mode) -> Picker {
        let root = std::env::temp_dir().join(format!("kirei-shot-pick-{}-{theme}", std::process::id()));
        let mut ctx = Context::load_from(kirei_core::Paths::rooted(&root));
        ctx.theme = ctx.themes.get(theme).unwrap().clone();
        kirei_core::look::set(&ctx.theme.colors);
        let wall = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/kirei/wallpapers/");
        let picture = Picture::open(format!("{wall}{theme}.png")).unwrap().fitted(1920, 1080, kirei_core::wallpaper::Fit::Cover, Rgba::TRANSPARENT);
        let still = Still { name: None, width: 1920, height: 1080, rgba: picture.rgba().to_vec() };
        let mut picker = Picker::new(ctx, ShotConfig::default(), mode, None, Some(still));
        picker.bounds = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        picker
    }

    fn render(picker: &mut Picker, now: Instant) -> Offscreen {
        let mut text = TextEngine::new(&picker.ctx.config.appearance);
        Offscreen::render(&mut text, (1920, 1080), 1, |canvas| {
            picker.draw(canvas, now);
        })
    }

    fn preview(frame: &Offscreen, name: &str) {
        if let Some(dir) = std::env::var_os("KIREI_PREVIEW") {
            let _ = std::fs::create_dir_all(&dir);
            frame.save_png(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
        }
    }

    #[test]
    fn the_picker_quietens_all_but_the_region() {
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let mut picker = picker(theme, Mode::Shot);
            let t0 = Instant::now();
            picker.dim.set(1.0, Transition::INSTANT, t0);
            picker.hint.set(1.0, Transition::INSTANT, t0);
            let later = t0 + Duration::from_secs(1);
            let open = render(&mut picker, later);
            preview(&open, &format!("shot-{theme}-open"));
            // Quiet everywhere: nothing chosen yet.
            let still = picker.still.clone().unwrap();
            let at = |x: u32, y: u32| {
                let i = ((y * 1920 + x) * 4) as usize;
                [still.rgba[i], still.rgba[i + 1], still.rgba[i + 2]]
            };
            let base = picker.ctx.theme.colors.base;
            let quiet = open.pixel(40, 1000);
            let was = at(40, 1000);
            let toward = |c: u8, b: u8| (i32::from(c) - i32::from(b)).abs();
            assert!(toward(quiet[0], base.r) <= toward(was[0], base.r), "{quiet:?} not quieter than {was:?}");

            picker.selection = Some(Rect::new(560.0, 300.0, 720.0, 420.0));
            let chosen = render(&mut picker, later);
            preview(&chosen, &format!("shot-{theme}-region"));
            // Inside the region, the screen as it was.
            let inside = chosen.pixel(900, 500);
            assert_eq!(&inside[..3], &at(900, 500), "the region is the screen itself");
            assert!(picker.controls.iter().any(|(_, c)| *c == Control::Take));

            picker.mode = Mode::Film;
            picker.sound = true;
            let film = render(&mut picker, later);
            preview(&film, &format!("film-{theme}-region"));
            assert!(picker.controls.iter().any(|(_, c)| *c == Control::Sound));
        }
    }

    #[test]
    fn a_shot_develops_and_flies_off() {
        let mut picker = picker("vapor-sunset", Mode::Shot);
        let t0 = Instant::now();
        picker.dim.set(1.0, Transition::INSTANT, t0);
        let rect = Rect::new(560.0, 300.0, 720.0, 420.0);
        picker.selection = Some(rect);
        let still = picker.still.clone().unwrap();
        let cut = Cut::of(rect, (1920.0, 1080.0), (1920, 1080)).unwrap();
        picker.begin_develop(rect, cut.from(&still.rgba, 1920), (cut.w, cut.h), t0);
        let length = picker.develop.as_ref().unwrap().length();
        for (i, f) in [0.02f32, 0.1, 0.2, 0.3, 0.45, 0.6, 0.75, 0.9, 0.99].into_iter().enumerate() {
            let frame = render(&mut picker, t0 + Duration::from_secs_f32(length * f));
            preview(&frame, &format!("develop-{i}"));
        }
        // Developed: nothing of it is left, and the screen is itself again.
        let end = render(&mut picker, t0 + Duration::from_secs_f32(length + 0.05));
        let i = ((40 * 1920 + 40) * 4) as usize;
        assert_eq!(&end.pixel(40, 40)[..3], &still.rgba[i..i + 3]);
    }
}
