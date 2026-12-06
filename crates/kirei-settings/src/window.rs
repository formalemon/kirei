//! The window: a rail of pages down the left, the page on the right.
//!
//! kirei's look, at its loudest: the page you're on is a block of the
//! accent stuck to the rail on its shadow, and each setting is a card. A
//! new page is stamped in: it lands from above and to the left onto its
//! shadow, its cards one after another.

use std::{
    collections::HashMap,
    process::Command,
    time::{Duration, Instant},
};

use kirei_core::{Context, Rgba, Transition, Tween, chosen, exe, look};
use kirei_ui::{
    Align, App, Button, Cx, Event, Key, KeyEvent, Paint, PointerEvent, Proxy, Rect, SurfaceSpec,
    Text, WindowSpec,
    widget::controls::{Interaction, Look, TOGGLE, Toggle},
};

use crate::page::{Control, Lit, PAGES, Setting};

pub const NAME: &str = "kirei-settings";

const RAIL: f32 = 232.0;
const PAD: f32 = 28.0;
const NAV: f32 = 44.0;
const ROW: f32 = 68.0;
const GAP: f32 = 14.0;
/// Between one card landing and the next.
const STAGGER: Duration = Duration::from_millis(35);

#[derive(Debug)]
pub enum Message {
    /// Something in the state directory changed: a theme, a setting.
    Changed,
}

#[derive(Clone, Debug, PartialEq)]
enum Hit {
    Page(usize),
    Theme(String),
    Switch(usize),
    Choice(usize, usize),
}

pub struct Settings {
    ctx: Context,
    page: usize,
    /// When the page on show was opened, for its cards' stamp.
    opened: Instant,
    /// What each part's table says now, chosen over the config file.
    tables: HashMap<&'static str, toml::Table>,
    switches: HashMap<(usize, usize), Toggle>,
    /// The rail's block, sliding to the page on show.
    marker: Tween<f32>,
    hits: Vec<(Rect, Hit)>,
    /// Clicks still moving: kirei's stamp around what was clicked.
    presses: kirei_ui::press::Presses,
    hover: Option<Hit>,
    pointer: Option<(f32, f32)>,
}

impl Settings {
    pub fn new(ctx: Context, page: usize) -> Self {
        let mut settings = Self {
            ctx,
            page,
            opened: Instant::now(),
            tables: HashMap::new(),
            switches: HashMap::new(),
            marker: Tween::new(page as f32),
            hits: Vec::new(),
            presses: kirei_ui::press::Presses::new(true),
            hover: None,
            pointer: None,
        };
        settings.read();
        settings
    }

    /// Read every table again, and set the switches to match.
    fn read(&mut self) {
        let motion = toml::Table::try_from(self.ctx.config.motion).unwrap_or_default();
        self.tables.clear();
        self.tables.insert("motion", motion);
        for page in PAGES {
            for setting in page.settings {
                if !self.tables.contains_key(setting.section) {
                    let table: toml::Table = chosen::section(&self.ctx.paths, setting.section);
                    self.tables.insert(setting.section, table);
                }
            }
        }
        let now = Instant::now();
        let transition = self.ctx.motion.apply(Transition::TOGGLE);
        for (p, page) in PAGES.iter().enumerate() {
            for (s, setting) in page.settings.iter().enumerate() {
                if let Control::Switch = setting.control {
                    let on = matches!(self.current(setting), toml::Value::Boolean(true));
                    let toggle = self.switches.entry((p, s)).or_insert_with(|| Toggle::new(on));
                    if toggle.is_on() != on {
                        toggle.set(on, transition, now);
                    }
                }
            }
        }
    }

    fn current(&self, setting: &Setting) -> toml::Value {
        self.tables
            .get(setting.section)
            .and_then(|table| table.get(setting.key))
            .cloned()
            .unwrap_or_else(|| setting.default.value())
    }

    fn choose(&mut self, setting: &Setting, value: Lit) {
        let result = if setting.section == "notify" && setting.key == "do_not_disturb" {
            chosen::Quiet::set(&self.ctx.paths, value == Lit::Bool(true), 0)
        } else {
            chosen::set(&self.ctx.paths, setting.section, setting.key, value.value())
        };
        if let Err(err) = result {
            eprintln!("kirei-settings: cannot set {}: {err}", setting.label);
        }
        self.ctx = Context::load();
        self.read();
    }

    fn go(&mut self, page: usize) {
        if page == self.page || page >= PAGES.len() {
            return;
        }
        let now = Instant::now();
        self.page = page;
        self.opened = now;
        let slide = self.ctx.motion.apply(Transition::REVEAL);
        self.marker.set(page as f32, slide, now);
    }

    fn press(&mut self, hit: Hit) {
        match hit {
            Hit::Page(page) => self.go(page),
            Hit::Theme(id) => {
                if id == self.ctx.theme.id {
                    return;
                }
                // With a splash, when it can be had; plainly otherwise.
                let splash = self.ctx.motion.is_enabled()
                    && Command::new(exe::companion("kirei-splash")).arg(&id).spawn().is_ok();
                if !splash {
                    let ctl = exe::companion("kirei-ctl");
                    if let Err(err) = Command::new(ctl).args(["theme", "set", &id]).spawn() {
                        eprintln!("kirei-settings: cannot set the theme: {err}");
                    }
                }
            }
            Hit::Switch(s) => {
                let setting = PAGES[self.page].settings[s];
                let on = matches!(self.current(&setting), toml::Value::Boolean(true));
                self.choose(&setting, Lit::Bool(!on));
            }
            Hit::Choice(s, c) => {
                let setting = PAGES[self.page].settings[s];
                if let Control::Choice(choices) = setting.control {
                    self.choose(&setting, choices[c].1);
                }
            }
        }
    }

    fn on_key(&mut self, key: KeyEvent, cx: &mut Cx<'_>) {
        match key.key {
            Key::Escape => cx.exit(),
            Key::Char('q') if key.mods.ctrl => cx.exit(),
            Key::Up | Key::Char('k') => self.go(self.page.saturating_sub(1)),
            Key::Down | Key::Char('j') => self.go(self.page + 1),
            Key::Tab if key.mods.shift => self.go(self.page.saturating_sub(1)),
            Key::Tab => self.go((self.page + 1) % PAGES.len()),
            _ => return,
        }
        cx.redraw();
    }

    /// How far the card `n` of the page has landed, 0 to 1.
    fn landed(&self, n: usize, now: Instant) -> f32 {
        let transition = self.ctx.motion.apply(Transition::REVEAL);
        let start = self.opened + STAGGER * n as u32;
        let length = transition.duration.as_secs_f32().max(1e-3);
        let t = (now.saturating_duration_since(start).as_secs_f32() / length).clamp(0.0, 1.0);
        transition.easing.apply(t)
    }
}

/// The colour of words on `fill`: the darker of the ground and the text
/// on a light fill, the lighter on a dark one.
fn on(fill: Rgba, ground: Rgba, text: Rgba) -> Rgba {
    let (dark, light) = if ground.luminance() < text.luminance() {
        (ground, text)
    } else {
        (text, ground)
    };
    if fill.luminance() > 0.45 { dark } else { light }
}

impl App for Settings {
    type Message = Message;

    fn surface(&self) -> SurfaceSpec {
        SurfaceSpec::window(
            WindowSpec {
                app_id: NAME.to_owned(),
                title: "Settings".to_owned(),
                min_size: (720, 480),
                ..WindowSpec::default()
            },
            960,
            660,
        )
    }

    fn start(&mut self, proxy: Proxy<Message>, _cx: &mut Cx<'_>) {
        if let Err(err) = kirei_ui::watch::watch_dir(&self.ctx.paths.state_dir, move || {
            proxy.send(Message::Changed)
        }) {
            eprintln!("kirei-settings: changes made elsewhere won't show: {err}");
        }
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Changed) => {
                self.ctx.reload_theme();
                self.ctx = Context::load();
                self.read();
                cx.redraw();
            }
            Event::Key(key) => self.on_key(key, cx),
            Event::Close => cx.exit(),
            Event::Pointer(PointerEvent::Move { x, y } | PointerEvent::Enter { x, y }) => {
                self.pointer = Some((x, y));
                let hover = self.hits.iter().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone());
                if hover != self.hover {
                    self.hover = hover;
                    cx.set_cursor(if self.hover.is_some() {
                        kirei_ui::Cursor::Pointer
                    } else {
                        kirei_ui::Cursor::Default
                    });
                    cx.redraw();
                }
            }
            Event::Pointer(PointerEvent::Leave) => {
                self.pointer = None;
                self.hover = None;
                cx.redraw();
            }
            Event::Pointer(PointerEvent::Press { x, y, button: Button::Left }) => {
                if let Some((rect, hit)) = self.hits.iter().find(|(r, _)| r.contains(x, y)).cloned() {
                    if self.ctx.motion.is_enabled() {
                        self.presses.press(rect, Instant::now());
                    }
                    self.press(hit);
                    cx.redraw();
                }
            }
            Event::Resized { .. } | Event::WindowState { .. } => cx.redraw(),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut kirei_ui::Canvas<'_>, now: Instant) -> Paint {
        self.hits.clear();
        let colors = self.ctx.theme.colors.clone();
        let accent = self.ctx.accent();
        let size = self.ctx.config.appearance.font_size;
        let controls = Look::new(&colors, accent, size);
        let bounds = canvas.bounds();
        let mut moving = false;
        canvas.clear(colors.base);

        // The rail.
        let rail = Rect::new(0.0, 0.0, RAIL, bounds.h);
        canvas.fill(rail, 0.0, colors.surface);
        canvas.fill(Rect::new(RAIL - 2.0, 0.0, 2.0, bounds.h), 0.0, look::ink());
        // kirei's D, and the word.
        let mark = Rect::new(PAD - 6.0, PAD, 26.0, 30.0);
        canvas.fill_d(mark.translate(3.0, 3.0), look::ink());
        canvas.fill_d(mark, accent);
        canvas.stroke_d(mark, look::ink());
        canvas.text_in(
            &Text::new("settings", size * 1.9, colors.text).bold().tracking(-0.02),
            Rect::new(mark.right() + 12.0, PAD - 4.0, RAIL - PAD - mark.right(), 38.0),
            Align::Start,
        );
        let top = PAD + 68.0;
        // The block under the page on show slides there.
        let at = self.marker.get(now);
        moving |= self.marker.is_animating(now);
        let block = Rect::new(PAD - 10.0, top + at * NAV, RAIL - 2.0 * PAD + 14.0, NAV - 6.0);
        canvas.fill(block.translate(4.0, 4.0), 0.0, look::ink());
        canvas.fill(block, 0.0, accent);
        canvas.ink(block, 0.0);
        for (i, page) in PAGES.iter().enumerate() {
            let row = Rect::new(PAD - 10.0, top + i as f32 * NAV, block.w, NAV - 6.0);
            let lit = (at - i as f32).abs() < 0.5;
            if !lit && self.hover == Some(Hit::Page(i)) {
                canvas.fill(row, 0.0, colors.overlay);
            }
            let color = if lit { on(accent, colors.base, colors.text) } else { colors.text };
            let words = Text::new(page.title, size * 1.05, color);
            let words = if lit { words.bold() } else { words.medium() };
            canvas.text_in(&words, row.inset_xy(12.0, 0.0), Align::Start);
            self.hits.push((row, Hit::Page(i)));
        }
        canvas.text_in(
            &Text::new(&format!("kirei {}", env!("CARGO_PKG_VERSION")), size * 0.8, colors.muted),
            Rect::new(PAD, bounds.h - PAD - 16.0, RAIL - 2.0 * PAD, 16.0),
            Align::Start,
        );

        // The page.
        let page = &PAGES[self.page];
        let content = Rect::new(RAIL + PAD + 8.0, PAD, bounds.w - RAIL - 2.0 * PAD - 16.0, bounds.h - 2.0 * PAD);
        let heading = self.landed(0, now);
        moving |= heading < 1.0;
        canvas.with_opacity(heading, |canvas| {
            let dx = (1.0 - heading) * -18.0;
            canvas.text_in(
                &Text::new(page.title, size * 2.6, colors.text).bold().tracking(-0.03),
                Rect::new(content.x + dx, content.y - 4.0, content.w, 52.0),
                Align::Start,
            );
            canvas.text_in(
                &Text::new(page.blurb, size, colors.subtle).max_lines(2),
                Rect::new(content.x + dx, content.y + 50.0, content.w, 22.0),
                Align::Start,
            );
        });
        let mut y = content.y + 96.0;
        let mut n = 1;

        if page.themes {
            let current = self.ctx.theme.id.clone();
            let (w, h) = (176.0, 128.0);
            let across = ((content.w + GAP) / (w + GAP)).floor().max(1.0) as usize;
            let themes: Vec<_> = self.ctx.themes.offered().into_iter().cloned().collect();
            for (i, theme) in themes.iter().enumerate() {
                let x = content.x + (i % across) as f32 * (w + GAP);
                let ty = y + (i / across) as f32 * (h + GAP + 8.0);
                let card = Rect::new(x, ty, w, h);
                let p = self.landed(n + i, now);
                moving |= p < 1.0;
                let chosen = theme.id == current;
                let hovered = self.hover == Some(Hit::Theme(theme.id.clone()));
                stamp(canvas, card, p, if chosen { 6.0 } else if hovered { 4.0 } else { 3.0 }, |canvas, card| {
                    let c = &theme.colors;
                    canvas.fill(card, 0.0, c.base);
                    // The palette as a strip of chips along the foot.
                    let chips = [c.love, c.gold, c.rose, c.pine, c.foam, c.iris];
                    let chip = (card.w - 4.0) / chips.len() as f32;
                    for (k, color) in chips.iter().enumerate() {
                        canvas.fill(
                            Rect::new(card.x + 2.0 + k as f32 * chip, card.bottom() - 30.0, chip + 0.5, 28.0),
                            0.0,
                            *color,
                        );
                    }
                    canvas.fill(Rect::new(card.x, card.bottom() - 32.0, card.w, 2.0), 0.0, look::ink());
                    // A little window on it: surface, a line of text.
                    let win = Rect::new(card.x + 14.0, card.y + 40.0, card.w - 28.0, 36.0);
                    canvas.fill(win, 0.0, c.surface);
                    canvas.fill(Rect::new(win.x + 8.0, win.y + 10.0, win.w * 0.55, 5.0), 0.0, c.text);
                    canvas.fill(Rect::new(win.x + 8.0, win.y + 21.0, win.w * 0.35, 5.0), 0.0, c.subtle);
                    canvas.text_in(
                        &Text::new(&theme.name, size * 0.95, c.text).bold(),
                        Rect::new(card.x + 12.0, card.y + 8.0, card.w - 24.0, 24.0),
                        Align::Start,
                    );
                    canvas.ink(card, 0.0);
                });
                if chosen {
                    // A stamp in the corner: this one.
                    let tag = Rect::new(card.right() - 30.0, card.y - 10.0, 40.0, 22.0);
                    canvas.fill(tag.translate(2.0, 2.0), 0.0, look::ink());
                    canvas.fill(tag, 0.0, accent);
                    canvas.ink(tag, 0.0);
                    canvas.text_in(
                        &Text::new("ON", size * 0.75, on(accent, colors.base, colors.text)).bold(),
                        tag,
                        Align::Center,
                    );
                }
                self.hits.push((card, Hit::Theme(theme.id.clone())));
            }
            n += themes.len();
            let rows = themes.len().div_ceil(across);
            y += rows as f32 * (h + GAP + 8.0) + 8.0;
        }

        for (s, setting) in page.settings.iter().enumerate() {
            let card = Rect::new(content.x, y, content.w, ROW);
            let p = self.landed(n + s, now);
            moving |= p < 1.0;
            let value = self.current(setting);
            let page_index = self.page;
            let hover = self.hover.clone();
            let switch = self.switches.get(&(page_index, s)).cloned();
            let mut targets = Vec::new();
            stamp(canvas, card, p, 4.0, |canvas, card| {
                canvas.fill(card, 0.0, colors.surface);
                canvas.ink(card, 0.0);
                let words = card.inset_xy(18.0, 12.0);
                canvas.text_in(
                    &Text::new(setting.label, size * 1.05, colors.text).medium(),
                    Rect::new(words.x, words.y, words.w * 0.5, 22.0),
                    Align::Start,
                );
                canvas.text_in(
                    &Text::new(setting.detail, size * 0.85, colors.subtle),
                    Rect::new(words.x, words.y + 24.0, words.w * 0.55, 18.0),
                    Align::Start,
                );
                match setting.control {
                    Control::Switch => {
                        let (w, h) = (TOGGLE.0 + 8.0, TOGGLE.1 + 4.0);
                        let rect = Rect::new(words.right() - w, card.y + (card.h - h) / 2.0, w, h);
                        if let Some(toggle) = &switch {
                            let state = Interaction {
                                hovered: hover == Some(Hit::Switch(s)),
                                ..Interaction::default()
                            };
                            moving |= toggle.draw(canvas, rect, &controls, state, now);
                        }
                        targets.push((card, Hit::Switch(s)));
                    }
                    Control::Choice(choices) => {
                        // Side by side, one inked strip; the one chosen a
                        // block of the accent pressed into it.
                        let h = 32.0;
                        let widths: Vec<f32> = choices
                            .iter()
                            .map(|(label, _)| canvas.measure(&Text::new(label, size * 0.9, colors.text).medium()).w + 26.0)
                            .collect();
                        let total: f32 = widths.iter().sum();
                        let mut x = words.right() - total;
                        let strip = Rect::new(x, card.y + (card.h - h) / 2.0, total, h);
                        canvas.fill(strip.translate(3.0, 3.0), 0.0, look::ink());
                        canvas.fill(strip, 0.0, colors.base);
                        for (c, ((label, lit), w)) in choices.iter().zip(&widths).enumerate() {
                            let cell = Rect::new(x, strip.y, *w, h);
                            let picked = lit.is(&value);
                            if picked {
                                canvas.fill(cell, 0.0, accent);
                            } else if hover == Some(Hit::Choice(s, c)) {
                                canvas.fill(cell, 0.0, colors.overlay);
                            }
                            if c > 0 {
                                canvas.fill(Rect::new(x - 1.0, strip.y, 2.0, h), 0.0, look::ink());
                            }
                            let color = if picked { on(accent, colors.base, colors.text) } else { colors.text };
                            let text = Text::new(label, size * 0.9, color);
                            let text = if picked { text.bold() } else { text.medium() };
                            canvas.text_in(&text, cell, Align::Center);
                            targets.push((cell, Hit::Choice(s, c)));
                            x += w;
                        }
                        canvas.ink(strip, 0.0);
                    }
                }
            });
            self.hits.extend(targets);
            y += ROW + GAP;
        }
        let pressing = self.presses.draw(canvas, now, self.ctx.accent());
        Paint::when(moving || pressing)
    }
}

/// Draw `body` in `card`, stamped down: it lands from above and to the
/// left onto its shadow (`lift` px of it) as `p` goes from 0 to 1.
fn stamp(
    canvas: &mut kirei_ui::Canvas<'_>,
    card: Rect,
    p: f32,
    lift: f32,
    body: impl FnOnce(&mut kirei_ui::Canvas<'_>, Rect),
) {
    if p <= 0.0 {
        return;
    }
    let off = (1.0 - p) * 14.0;
    canvas.with_opacity(p.min(1.0).powf(0.5), |canvas| {
        let shadow = lift * p;
        canvas.fill(card.translate(shadow, shadow), 0.0, look::ink());
        body(canvas, card.translate(-off, -off));
    });
}
