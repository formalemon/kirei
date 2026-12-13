//! The window: the lessons down the left; on the right the lesson, a
//! little editor with a butterfly in it to catch, the keys it teaches
//! beside it, and under it what you typed and the best way there.
//!
//! A lesson is a handful of butterflies, each where the best way to it
//! takes one of the motions the lesson teaches. Catch one by landing the
//! cursor on it; the fewer keys, the better. Every motion moves exactly as
//! it does in Neovim, and the cat on top keeps up with your cursor.

use std::{
    f32::consts::PI,
    thread,
    time::{Duration, Instant, SystemTime},
};

use kirei_core::{Context, Rgba, Transition, Tween, look};
use kirei_ui::{
    Align, App, Button, Canvas, Cx, Event, Key, KeyEvent, Paint, PointerEvent, Proxy, Rect, SurfaceSpec, Text, WindowSpec,
    cat::Coat,
    text::Font,
};

use crate::{
    lessons::{LESSONS, Lesson},
    progress::Progress,
    puss::Puss,
    round::{self, Butterfly, Dice},
    solve::{self, Allowed},
    vim::{Buffer, Command, Cursor, Input, Motion, Parsed, Parser, Pos, Search},
};

pub const NAME: &str = "kirei-tutor";

const RAIL: f32 = 232.0;
const PAD: f32 = 28.0;
const NAV: f32 = 38.0;
const KEYS: f32 = 232.0;
const GAP: f32 = 20.0;
/// Room over the editor for the cat.
const ROOF: f32 = 36.0;
/// Inside the editor, round the text.
const INSIDE: f32 = 14.0;
/// The status line along the editor's foot.
const STATUS: f32 = 28.0;
/// How long a note stays.
const NOTE: Duration = Duration::from_millis(2800);
/// How long a keycap stays lit when its key is used.
const LIT: Duration = Duration::from_millis(260);
/// A butterfly flying in, and one flying off.
const ARRIVE: f32 = 0.6;
const LEAVE: f32 = 0.8;
/// The butterfly's size, in the cat's units.
const WINGS: f32 = 0.95;

#[derive(Debug)]
pub enum Message {
    /// Something in the state directory changed: the theme, say.
    Changed,
    /// A lesson's butterflies, worked out.
    Flock { generation: u64, flock: Vec<Butterfly> },
    /// The best way to the butterfly `n`, from where the cursor really is.
    Way { generation: u64, n: usize, way: Vec<Command> },
    /// A way to it from where the cursor is now, asked for with Tab.
    Hint { generation: u64, n: usize, keys: usize, way: Vec<Command> },
}

/// A motion as it was typed for this butterfly, and whether it went.
#[derive(Clone, Debug)]
struct Typed {
    keys: String,
    ok: bool,
}

/// How a butterfly was caught.
#[derive(Clone, Debug)]
struct Catch {
    keys: usize,
    best: Vec<Command>,
}

impl Catch {
    fn par(&self) -> usize {
        solve::keys(&self.best)
    }
}

pub struct Tutor {
    ctx: Context,
    progress: Progress,
    lesson: usize,
    buffer: Buffer,
    allowed: Allowed,
    cursor: Cursor,
    parser: Parser,
    /// The butterflies, once worked out.
    flock: Option<Vec<Butterfly>>,
    /// Which one is out.
    n: usize,
    /// What was typed for it, and how many keys that took.
    typed: Vec<Typed>,
    keys: usize,
    catches: Vec<Catch>,
    /// When the lesson was done, and the stars it earned.
    done: Option<(Instant, u8)>,
    /// A way there from where the cursor is, shown with Tab: once it's
    /// worked out, and as long as the cursor hasn't moved since.
    hint: Option<Option<Vec<Command>>>,
    note: Option<(String, Instant)>,
    /// Which opening of a lesson answers from other threads are for.
    generation: u64,
    proxy: Option<Proxy<Message>>,
    dice: Dice,
    /// The cursor as drawn, in columns and lines, gliding to where it is.
    shown: Tween<(f32, f32)>,
    shake: Option<Instant>,
    /// A butterfly caught: when, and where it flies off from.
    left: Option<(Instant, Pos)>,
    /// The next one flying in: when, and from where.
    came: Option<(Instant, Pos)>,
    /// Keycaps lit by their keys being used.
    lit: Vec<(&'static str, Instant)>,
    /// The rail's block, sliding to the lesson open.
    marker: Tween<f32>,
    puss: Puss,
    rows: Vec<Rect>,
    hover: Option<usize>,
    /// When the window opened: the butterflies' wings keep time from it.
    born: Instant,
}

impl Tutor {
    pub fn new(ctx: Context, progress: Progress, lesson: Option<usize>) -> Self {
        let lesson = lesson
            .or_else(|| progress.last.as_deref().and_then(|id| LESSONS.iter().position(|l| l.id == id)))
            .or_else(|| LESSONS.iter().position(|l| progress.stars(l.id) == 0))
            .unwrap_or(0);
        let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let mut tutor = Self {
            ctx,
            progress,
            lesson,
            buffer: Buffer::new(""),
            allowed: Allowed::new(Vec::new()),
            cursor: Cursor::default(),
            parser: Parser::default(),
            flock: None,
            n: 0,
            typed: Vec::new(),
            keys: 0,
            catches: Vec::new(),
            done: None,
            hint: None,
            note: None,
            generation: 0,
            proxy: None,
            dice: Dice::new(seed),
            shown: Tween::new((0.0, 0.0)),
            shake: None,
            left: None,
            came: None,
            lit: Vec::new(),
            marker: Tween::new(lesson as f32),
            puss: Puss::default(),
            rows: Vec::new(),
            hover: None,
            born: Instant::now(),
        };
        tutor.open(lesson, Instant::now());
        tutor
    }

    /// Open lesson `index`, afresh.
    fn open(&mut self, index: usize, now: Instant) {
        let lesson = &LESSONS[index];
        self.lesson = index;
        self.buffer = Buffer::new(lesson.text);
        self.allowed = Allowed::new(Lesson::allowed(index));
        self.cursor = Cursor::at(lesson.start);
        self.parser.reset();
        self.flock = None;
        self.n = 0;
        self.typed.clear();
        self.keys = 0;
        self.catches.clear();
        self.done = None;
        self.hint = None;
        self.note = None;
        self.left = None;
        self.came = None;
        self.shake = None;
        self.generation += 1;
        self.shown.jump((lesson.start.col as f32, lesson.start.line as f32));
        self.marker.set(index as f32, self.ctx.motion.apply(Transition::REVEAL), now);
        if let Err(err) = self.progress.set_last(lesson.id) {
            eprintln!("{NAME}: cannot keep your place: {err}");
        }
        // Working out where the butterflies go takes a moment: elsewhere,
        // when there's an elsewhere to send the answer from.
        let mut dice = Dice::new(self.dice.roll(usize::MAX) as u64);
        match &self.proxy {
            Some(proxy) => {
                let (proxy, generation) = (proxy.clone(), self.generation);
                thread::spawn(move || {
                    let flock = round::butterflies(index, &mut dice);
                    proxy.send(Message::Flock { generation, flock });
                });
            }
            None => self.flock = Some(round::butterflies(index, &mut dice)),
        }
    }

    fn butterfly(&self) -> Option<&Butterfly> {
        self.flock.as_ref()?.get(self.n)
    }

    fn note(&mut self, text: impl Into<String>, now: Instant) {
        self.note = Some((text.into(), now));
    }

    /// Something Vim wouldn't take, or a motion that went nowhere.
    fn huh(&mut self, now: Instant) {
        if self.ctx.motion.is_enabled() {
            self.shake = Some(now);
        }
        self.puss.huh();
    }

    fn on_key(&mut self, key: KeyEvent, cx: &mut Cx<'_>) {
        if self.press(key, Instant::now()) {
            cx.exit();
        }
        cx.redraw();
    }

    /// A key, at `now`: true if it closes the window.
    fn press(&mut self, key: KeyEvent, now: Instant) -> bool {
        self.puss.poke();
        if key.mods.ctrl {
            match key.key {
                Key::Char('n') => self.open((self.lesson + 1) % LESSONS.len(), now),
                Key::Char('p') => self.open((self.lesson + LESSONS.len() - 1) % LESSONS.len(), now),
                Key::Char('q') => return true,
                Key::Char('c' | '[') => {
                    self.parser.feed(Input::Escape);
                }
                _ => {}
            }
            return false;
        }
        if self.done.is_some() {
            match key.key {
                Key::Enter => self.open((self.lesson + 1).min(LESSONS.len() - 1), now),
                Key::Char('r') => self.open(self.lesson, now),
                Key::Escape => return true,
                _ => {}
            }
            return false;
        }
        let input = match key.key {
            Key::Char(c) => Input::Char(c),
            Key::Enter => Input::Enter,
            Key::Escape => Input::Escape,
            Key::Backspace => Input::Backspace,
            Key::Tab if !self.parser.typing() => {
                self.toggle_hint();
                return false;
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                self.note("The arrows work in Vim too, but h j k l are under your fingers already", now);
                self.huh(now);
                return false;
            }
            _ => return false,
        };
        match self.parser.feed(input) {
            Parsed::More | Parsed::Cancelled => {}
            Parsed::Unknown(keys) => {
                let what = match keys.as_str() {
                    "" if input == Input::Enter => "Enter".to_owned(),
                    "" if input == Input::Backspace => "Backspace".to_owned(),
                    "" => return false,
                    keys => keys.to_owned(),
                };
                self.note(format!("{what} isn't a motion this tutor teaches"), now);
                self.huh(now);
            }
            Parsed::Ex(command) => return self.ex(command.trim(), now),
            Parsed::Done(command) => self.motion(command, now),
        }
        false
    }

    /// A `:` command: true if it quits.
    fn ex(&mut self, command: &str, now: Instant) -> bool {
        match command {
            "" => {}
            "q" | "q!" | "qa" | "qa!" | "wq" | "x" | "quit" => return true,
            "n" | "next" | "bn" => self.open((self.lesson + 1) % LESSONS.len(), now),
            "N" | "prev" | "previous" | "bp" => self.open((self.lesson + LESSONS.len() - 1) % LESSONS.len(), now),
            line if line.chars().all(|c| c.is_ascii_digit()) => {
                self.note(format!(":{line} goes to line {line} in Vim; here, try {line}G"), now);
            }
            other => {
                self.note(format!("E492: Not an editor command: {other}"), now);
                self.huh(now);
            }
        }
        false
    }

    fn motion(&mut self, command: Command, now: Instant) {
        if !self.allowed.takes(&command) {
            let name = if command.count.is_some() && !self.allowed.has("count") { "count" } else { command.motion.name() };
            let later = Lesson::teaching(name).map(|i| (i + 1, LESSONS[i].title));
            let what = if name == "count" { "Counts".to_owned() } else { name.to_owned() };
            match later {
                Some((n, title)) if n - 1 > self.lesson => self.note(format!("{what} comes later, in lesson {n}: {title}"), now),
                _ => self.note(format!("{what} isn't part of this one"), now),
            }
            self.huh(now);
            return;
        }
        self.keys += command.keys();
        self.hint = None;
        let (next, ok) = self.buffer.go(&self.cursor, &command);
        self.typed.push(Typed { keys: command.to_string(), ok });
        self.lit.retain(|(_, at)| now.saturating_duration_since(*at) < LIT);
        self.lit.push((command.motion.name(), now));
        if command.count.is_some() {
            self.lit.push(("count", now));
        }
        if !ok {
            self.huh(now);
        }
        let moved = next.at != self.cursor.at;
        self.cursor = next;
        let to = (self.cursor.at.col as f32, self.cursor.at.line as f32);
        let glide = Transition::new(if moved { 120 } else { 0 }, kirei_core::Easing::OutCubic);
        self.shown.set(to, self.ctx.motion.apply(glide), now);
        if self.butterfly().is_some_and(|b| b.at == self.cursor.at) {
            self.caught(now);
        }
    }

    fn caught(&mut self, now: Instant) {
        let Some(butterfly) = self.butterfly().cloned() else {
            return;
        };
        self.catches.push(Catch { keys: self.keys, best: butterfly.way.clone() });
        self.left = Some((now, butterfly.at));
        self.puss.joy();
        self.n += 1;
        self.keys = 0;
        self.typed.clear();
        self.hint = None;
        let total = self.flock.as_ref().map_or(0, Vec::len);
        if self.n >= total {
            let stars = stars(&self.catches);
            self.done = Some((now, stars));
            if let Err(err) = self.progress.record(LESSONS[self.lesson].id, stars) {
                eprintln!("{NAME}: cannot keep your stars: {err}");
            }
            return;
        }
        self.came = Some((now, butterfly.at));
        // The way worked out ahead went from a fresh cursor there; yours may
        // aim for another column on the way down. Work it out again from
        // where you really are.
        if self.cursor.want != self.cursor.at.col {
            let Some(next) = self.butterfly().map(|b| b.at) else {
                return;
            };
            let lesson = &LESSONS[self.lesson];
            let (buffer, from, allowed) = (self.buffer.clone(), self.cursor.clone(), self.allowed.clone());
            let (n, generation, most) = (self.n, self.generation, lesson.par.1 + 4);
            let new = lesson.new;
            match &self.proxy {
                Some(proxy) => {
                    let proxy = proxy.clone();
                    thread::spawn(move || {
                        if let Some(way) = solve::solve(&buffer, &from, next, &allowed, new, most) {
                            proxy.send(Message::Way { generation, n, way });
                        }
                    });
                }
                None => {
                    if let Some(way) = solve::solve(&buffer, &from, next, &allowed, new, most) {
                        self.set_way(n, way);
                    }
                }
            }
        }
    }

    /// Tab: a way to the butterfly from here, or not.
    fn toggle_hint(&mut self) {
        if self.hint.is_some() {
            self.hint = None;
            return;
        }
        let Some(butterfly) = self.butterfly().cloned() else {
            return;
        };
        if self.typed.is_empty() {
            self.hint = Some(Some(butterfly.way));
            return;
        }
        self.hint = Some(None);
        let lesson = &LESSONS[self.lesson];
        let (buffer, from, allowed, goal) = (self.buffer.clone(), self.cursor.clone(), self.allowed.clone(), butterfly.at);
        let (n, keys, generation, most, new) = (self.n, self.keys, self.generation, lesson.par.1 + 6, lesson.new);
        let work = move || solve::solve(&buffer, &from, goal, &allowed, new, most).unwrap_or_default();
        match &self.proxy {
            Some(proxy) => {
                let proxy = proxy.clone();
                thread::spawn(move || {
                    proxy.send(Message::Hint { generation, n, keys, way: work() });
                });
            }
            None => self.hint = Some(Some(work())),
        }
    }

    fn set_way(&mut self, n: usize, way: Vec<Command>) {
        if let Some(butterfly) = self.flock.as_mut().and_then(|flock| flock.get_mut(n)) {
            butterfly.way = way;
        }
    }

    /// Whether the keycap for `name` is lit at `now`.
    fn lit(&self, name: &str, now: Instant) -> f32 {
        self.lit
            .iter()
            .filter(|(n, _)| *n == name)
            .map(|(_, at)| 1.0 - now.saturating_duration_since(*at).as_secs_f32() / LIT.as_secs_f32())
            .fold(0.0, f32::max)
            .max(0.0)
    }
}

/// Stars for a lesson: all three for par or better over the lot, two for
/// within a third again, one for finishing.
fn stars(catches: &[Catch]) -> u8 {
    let keys: usize = catches.iter().map(|c| c.keys).sum();
    let par: usize = catches.iter().map(Catch::par).sum();
    if keys <= par {
        3
    } else if keys * 3 <= par * 4 {
        2
    } else {
        1
    }
}

impl App for Tutor {
    type Message = Message;

    fn surface(&self) -> SurfaceSpec {
        SurfaceSpec::window(
            WindowSpec {
                app_id: NAME.to_owned(),
                title: "Vim tutor".to_owned(),
                min_size: (900, 600),
                ..WindowSpec::default()
            },
            1120,
            720,
        )
    }

    fn start(&mut self, proxy: Proxy<Message>, _cx: &mut Cx<'_>) {
        let changed = proxy.clone();
        if let Err(err) = kirei_ui::watch::watch_dir(&self.ctx.paths.state_dir, move || changed.send(Message::Changed)) {
            eprintln!("{NAME}: a change of theme won't show until it's opened again: {err}");
        }
        self.proxy = Some(proxy);
        // Worked out already, without a thread to do it on.
        if self.flock.is_none() {
            self.open(self.lesson, Instant::now());
        }
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Changed) => {
                if self.ctx.reload_theme() {
                    cx.redraw();
                }
            }
            Event::Message(Message::Flock { generation, flock }) => {
                if generation == self.generation {
                    self.flock = Some(flock);
                    self.came = Some((Instant::now(), self.cursor.at));
                    cx.redraw();
                }
            }
            Event::Message(Message::Way { generation, n, way }) => {
                if generation == self.generation {
                    self.set_way(n, way);
                    cx.redraw();
                }
            }
            Event::Message(Message::Hint { generation, n, keys, way }) => {
                // Only if nothing's been typed since it was asked for.
                if generation == self.generation && n == self.n && keys == self.keys && self.hint == Some(None) {
                    self.hint = Some(Some(way));
                    cx.redraw();
                }
            }
            Event::Key(key) => self.on_key(key, cx),
            Event::Close => cx.exit(),
            Event::Pointer(PointerEvent::Move { x, y } | PointerEvent::Enter { x, y }) => {
                let hover = self.rows.iter().position(|r| r.contains(x, y));
                if hover != self.hover {
                    self.hover = hover;
                    cx.set_cursor(if hover.is_some() { kirei_ui::Cursor::Pointer } else { kirei_ui::Cursor::Default });
                    cx.redraw();
                }
            }
            Event::Pointer(PointerEvent::Leave) => {
                self.hover = None;
                cx.redraw();
            }
            Event::Pointer(PointerEvent::Press { x, y, button: Button::Left }) => {
                if let Some(index) = self.rows.iter().position(|r| r.contains(x, y)) {
                    self.puss.poke();
                    self.open(index, Instant::now());
                    cx.redraw();
                }
            }
            Event::Resized { .. } | Event::WindowState { .. } | Event::Focus(_) => cx.redraw(),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> Paint {
        let colors = self.ctx.theme.colors.clone();
        let accent = self.ctx.accent();
        let size = self.ctx.config.appearance.font_size;
        let bounds = canvas.bounds();
        let mut moving = false;
        canvas.clear(colors.base);
        moving |= self.rail(canvas, now);

        let lesson = &LESSONS[self.lesson];
        let content = Rect::new(RAIL + PAD + 6.0, PAD, bounds.w - RAIL - 2.0 * PAD - 6.0, bounds.h - 2.0 * PAD);

        // The editor's measure: wide enough for the longest line. The keys
        // go beside it if there's room, else in a row over it.
        let mono = size * 1.2;
        let cw = canvas.measure(&Text::new("0000000000", mono, colors.text).font(Font::Mono)).w / 10.0;
        let gutter = cw * 3.0 + 18.0;
        let lines = self.buffer.lines();
        let longest = (0..lines).map(|l| self.buffer.line(l).len()).max().unwrap_or(0);
        let needs = gutter + longest as f32 * cw + 2.0 * INSIDE;
        let beside = content.w - KEYS - GAP >= needs;
        let editor_w = if beside { content.w - KEYS - GAP } else { content.w };
        canvas.text_in(
            &Text::new(lesson.title, size * 2.5, colors.text).bold().tracking(-0.03),
            Rect::new(content.x, content.y - 4.0, content.w, 50.0),
            Align::Start,
        );
        canvas.text(&Text::new(lesson.blurb, size, colors.subtle).max_width(editor_w).max_lines(2), content.x, content.y + 50.0);

        // The editor, and the cat on its roof. Lines well apart, for the
        // butterfly to perch between, unless there are too many for that.
        let top = content.y + 92.0 + ROOF + if beside { 0.0 } else { 40.0 };
        let room = bounds.h - top - PAD - 84.0 - 2.0 * INSIDE - STATUS;
        let line_h = (mono * 1.75).round().min((room / lines as f32).floor()).max((mono * 1.3).round());
        let editor = Rect::new(content.x, top, editor_w, lines as f32 * line_h + 2.0 * INSIDE + STATUS);
        canvas.fill(editor.translate(6.0, 6.0), 0.0, look::cast());
        canvas.fill(editor, 0.0, colors.surface);
        let text_x = editor.x + gutter;
        let text_y = editor.y + INSIDE;
        let cell = |p: (f32, f32)| Rect::new(text_x + p.0 * cw, text_y + p.1 * line_h, cw, line_h);

        // What the last search found (hlsearch), or what the one being
        // typed would (incsearch).
        let typing = self.parser.searching().map(|(back, text)| Search { pattern: text.into(), back, word: false });
        let lit_search = typing.clone().or_else(|| self.cursor.search.clone());
        if let Some(search) = &lit_search {
            let len = search.pattern.chars().count() as f32;
            for p in self.buffer.matches(search) {
                let r = cell((p.col as f32, p.line as f32));
                canvas.fill(Rect::new(r.x, r.y + 2.0, cw * len, line_h - 4.0), 0.0, colors.highlight_med);
            }
        }
        let landing = typing.as_ref().filter(|s| !s.pattern.is_empty()).map(|s| {
            let command = Command::new(Motion::Search { back: s.back, pattern: s.pattern.clone() });
            self.buffer.go(&self.cursor, &command).0.at
        });

        // The cursor's line: its number lit, as you have it.
        let (sx, sy) = self.shown.get(now);
        moving |= self.shown.is_animating(now);
        let line = self.cursor.at.line;
        for l in 0..lines {
            let y = text_y + l as f32 * line_h;
            let number = if l == line { (l + 1).to_string() } else { l.abs_diff(line).to_string() };
            let color = if l == line { accent } else { colors.muted };
            let text = Text::new(&number, mono * 0.9, color).font(Font::Mono);
            let text = if l == line { text.bold() } else { text };
            let gut = Rect::new(editor.x + 8.0, y, gutter - 18.0, line_h);
            canvas.text_in(&text, gut, if l == line { Align::Start } else { Align::End });
            let chars: String = self.buffer.line(l).iter().collect();
            canvas.text_in(&Text::new(&chars, mono, colors.text).font(Font::Mono), Rect::new(text_x, y, editor.right() - text_x - 8.0, line_h), Align::Start);
        }
        if let Some(p) = landing {
            let r = cell((p.col as f32, p.line as f32));
            canvas.ink(r.inset(-1.0), 0.0);
        }

        // The butterfly: perched on its letter, flying in, and off again
        // once it's caught.
        let t = self.clock(now);
        let wing = (colors.rose, colors.iris);
        // Where it's perched: a ring round its letter, in a colour that's
        // neither the cursor's nor a search's.
        let mark = if colors.base.luminance() < colors.text.luminance() { colors.foam } else { colors.pine };
        if let Some(butterfly) = self.butterfly() {
            let at = butterfly.at;
            let r = cell((at.col as f32, at.line as f32));
            let ch = self.buffer.char_at(at).map(String::from).unwrap_or_default();
            let ring = r.inset_xy(-2.0, 1.0);
            for side in [
                Rect::new(ring.x, ring.y, ring.w, 2.0),
                Rect::new(ring.x, ring.bottom() - 2.0, ring.w, 2.0),
                Rect::new(ring.x, ring.y, 2.0, ring.h),
                Rect::new(ring.right() - 2.0, ring.y, 2.0, ring.h),
            ] {
                canvas.fill(side, 0.0, mark);
            }
            canvas.text_in(&Text::new(&ch, mono, mark).font(Font::Mono).bold(), r, Align::Center);
            let perch = (r.x + r.w / 2.0, ring.y - 2.0);
            let flying = self.came.map(|(at, from)| (now.saturating_duration_since(at).as_secs_f32() / ARRIVE, from));
            match flying {
                Some((q, from)) if q < 1.0 && self.ctx.motion.is_enabled() => {
                    moving = true;
                    let f = cell((from.col as f32, from.line as f32));
                    let start = (f.x + f.w / 2.0, editor.y - 30.0);
                    let e = 1.0 - (1.0 - q).powi(3);
                    let x = start.0 + (perch.0 - start.0) * e + (q * PI).sin() * 26.0;
                    let y = start.1 + (perch.1 - start.1) * e - (q * PI).sin() * 18.0;
                    draw_butterfly(canvas, x, y, WINGS, flap(t), wing);
                }
                _ => {
                    // Perched: the wings open and close, slowly.
                    let open = 0.62 + 0.38 * (0.5 + 0.5 * (t * 2.2).sin());
                    draw_butterfly(canvas, perch.0, perch.1, WINGS, open, wing);
                }
            }
        }
        if let Some((at, from)) = self.left {
            let q = now.saturating_duration_since(at).as_secs_f32() / LEAVE;
            if q < 1.0 && self.ctx.motion.is_enabled() {
                moving = true;
                let r = cell((from.col as f32, from.line as f32));
                let x = r.x + r.w / 2.0 + q * 60.0 + (q * 9.0).sin() * 6.0;
                let y = r.y - q * q * 90.0;
                canvas.with_opacity(1.0 - q * q, |canvas| {
                    draw_butterfly(canvas, x, y, WINGS, flap(t), wing);
                });
            }
        }

        // The cursor, a block over its letter.
        let shake = self.shake.map_or(0.0, |at| {
            let a = now.saturating_duration_since(at).as_secs_f32();
            if a < 0.3 {
                moving = true;
                (a * 55.0).sin() * 3.0 * (1.0 - a / 0.3)
            } else {
                0.0
            }
        });
        // In reverse, as a terminal draws it: nothing else is that colour.
        let block = cell((sx, sy)).translate(shake, 0.0);
        canvas.fill(block, 0.0, colors.text);
        if !self.shown.is_animating(now) {
            let ch = self.buffer.char_at(self.cursor.at).map(String::from).unwrap_or_default();
            canvas.text_in(&Text::new(&ch, mono, colors.surface).font(Font::Mono).bold(), block, Align::Center);
        }

        // The status line: the mode, or the search being typed; what's
        // pending; where you are; the butterflies.
        let status = Rect::new(editor.x, editor.bottom() - STATUS, editor.w, STATUS);
        canvas.fill(status, 0.0, colors.overlay);
        canvas.fill(Rect::new(status.x, status.y, status.w, 2.0), 0.0, look::ink());
        let small = size * 0.85;
        if self.parser.typing() {
            let shown = self.parser.shown();
            let words = Text::new(&shown, mono * 0.95, colors.text).font(Font::Mono);
            let w = canvas.text_in(&words, status.inset_xy(12.0, 0.0), Align::Start).w;
            canvas.fill(Rect::new(status.x + 12.0 + w + 1.0, status.y + 7.0, cw * 0.9, STATUS - 12.0), 0.0, colors.text);
        } else {
            let mode = Rect::new(status.x, status.y + 2.0, 74.0, STATUS - 2.0);
            canvas.fill(mode, 0.0, accent);
            canvas.text_in(&Text::new("NORMAL", small, accent.legible(colors.base, colors.text)).bold().tracking(0.06), mode, Align::Center);
            let pending = self.parser.shown();
            canvas.text_in(&Text::new(&pending, mono * 0.95, colors.text).font(Font::Mono), Rect::new(mode.right() + 12.0, status.y, 80.0, STATUS), Align::Start);
        }
        let flock = self.flock.as_ref().map_or(0, Vec::len);
        let mut x = status.right() - 12.0;
        for i in (0..flock.max(lesson.targets)).rev() {
            let dot = Rect::new(x - 10.0, status.y + 10.0, 10.0, 10.0);
            if i < self.n {
                canvas.fill(dot, 0.0, colors.rose);
            } else if i == self.n {
                canvas.fill(dot, 0.0, colors.overlay);
                canvas.stroke(dot.inset(1.0), 0.0, 2.0, colors.rose);
            } else {
                canvas.fill(dot.inset(2.5), 0.0, colors.muted);
            }
            x -= 15.0;
        }
        let ruler = format!("{}:{}", self.cursor.at.line + 1, self.cursor.at.col + 1);
        canvas.text_in(&Text::new(&ruler, mono * 0.9, colors.subtle).font(Font::Mono), Rect::new(x - 90.0, status.y, 80.0, STATUS), Align::End);
        canvas.ink(editor, 0.0);

        // The cat, on the roof, over the cursor.
        let u = 3.2;
        let goal = (block.x + block.w / 2.0).clamp(editor.x + 6.0 * u, editor.right() - 6.0 * u);
        self.puss.update(now, goal, self.ctx.motion.is_enabled());
        moving |= self.puss.busy();
        self.puss.draw(canvas, editor.y, u, Coat::of(&colors));

        if beside {
            moving |= self.keys_card(canvas, Rect::new(editor.right() + GAP, top, KEYS, editor.h), now);
        } else {
            moving |= self.keys_row(canvas, Rect::new(content.x, content.y + 92.0, content.w, 30.0), now);
        }
        self.strip(canvas, Rect::new(editor.x, editor.bottom() + 20.0, editor.w, 64.0), now);
        if let Some((at, stars)) = self.done {
            moving |= self.finished(canvas, editor, at, stars, now);
        }
        // A note fading out.
        if self.note.as_ref().is_some_and(|(_, at)| (NOTE.saturating_sub(Duration::from_millis(400))..NOTE).contains(&now.saturating_duration_since(*at))) {
            moving = true;
        }
        if moving {
            Paint::Animating
        } else if self.puss.asleep() {
            Paint::Idle
        } else {
            // Wings, a blink, the tail: a frame now and then.
            Paint::After(Duration::from_millis(80))
        }
    }
}

impl Tutor {
    /// Seconds since the window opened, for the wings to beat by.
    fn clock(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.born).as_secs_f32()
    }

    /// The lessons down the left, the one open on a block of the accent.
    fn rail(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> bool {
        let colors = &self.ctx.theme.colors;
        let accent = self.ctx.accent();
        let size = self.ctx.config.appearance.font_size;
        let bounds = canvas.bounds();
        canvas.fill(Rect::new(0.0, 0.0, RAIL, bounds.h), 0.0, colors.surface);
        canvas.fill(Rect::new(RAIL - 2.0, 0.0, 2.0, bounds.h), 0.0, look::ink());
        let mark = Rect::new(PAD - 6.0, PAD, 26.0, 30.0);
        canvas.fill_d(mark.translate(3.0, 3.0), look::cast());
        canvas.fill_d(mark, accent);
        canvas.stroke_d(mark, look::ink());
        canvas.text_in(
            &Text::new("vim tutor", size * 1.7, colors.text).bold().tracking(-0.02),
            Rect::new(mark.right() + 12.0, PAD - 4.0, RAIL - PAD - mark.right(), 38.0),
            Align::Start,
        );
        let top = PAD + 66.0;
        let at = self.marker.get(now);
        let moving = self.marker.is_animating(now);
        let wide = RAIL - 2.0 * PAD + 14.0;
        let block = Rect::new(PAD - 10.0, top + at * NAV, wide, NAV - 6.0);
        canvas.fill(block.translate(4.0, 4.0), 0.0, look::cast());
        canvas.fill(block, 0.0, accent);
        canvas.ink(block, 0.0);
        self.rows.clear();
        for (i, lesson) in LESSONS.iter().enumerate() {
            let row = Rect::new(PAD - 10.0, top + i as f32 * NAV, wide, NAV - 6.0);
            let lit = (at - i as f32).abs() < 0.5;
            if !lit && self.hover == Some(i) {
                canvas.fill(row, 0.0, colors.overlay);
            }
            let on = if lit { accent.legible(colors.base, colors.text) } else { colors.text };
            let number = format!("{:>2}", i + 1);
            let number = Text::new(&number, size * 0.85, if lit { on } else { colors.muted }).font(Font::Mono);
            canvas.text_in(&number, Rect::new(row.x + 8.0, row.y, 22.0, row.h), Align::End);
            let title = Text::new(lesson.title, size, on);
            let title = if lit { title.bold() } else { title.medium() };
            canvas.text_in(&title, Rect::new(row.x + 38.0, row.y, row.w - 90.0, row.h), Align::Start);
            // Its stars, as three little squares.
            let earned = self.progress.stars(lesson.id);
            for s in 0..3u8 {
                let dot = Rect::new(row.right() - 12.0 - f32::from(3 - s) * 11.0, row.y + row.h / 2.0 - 4.0, 8.0, 8.0);
                if s < earned {
                    canvas.fill(dot, 0.0, if lit { on } else { colors.gold });
                } else {
                    canvas.stroke(dot.inset(0.75), 0.0, 1.5, if lit { on.alpha(0.5) } else { colors.muted });
                }
            }
            self.rows.push(row);
        }
        let help = [("ctrl n  ctrl p", "lessons"), ("tab", "a way there"), (":q", "quit")];
        for (i, (keys, what)) in help.iter().enumerate() {
            let y = bounds.h - PAD - (help.len() - i) as f32 * 20.0;
            canvas.text_in(&Text::new(keys, size * 0.8, colors.subtle).font(Font::Mono), Rect::new(PAD, y, 110.0, 18.0), Align::Start);
            canvas.text_in(&Text::new(what, size * 0.8, colors.muted), Rect::new(PAD + 112.0, y, RAIL - PAD - 120.0, 18.0), Align::Start);
        }
        moving
    }

    /// The keys the lesson teaches, each with what it does; and those
    /// already learned. As tall as the editor, or as it needs.
    fn keys_card(&self, canvas: &mut Canvas<'_>, card: Rect, now: Instant) -> bool {
        let colors = &self.ctx.theme.colors;
        let accent = self.ctx.accent();
        let size = self.ctx.config.appearance.font_size;
        let lesson = &LESSONS[self.lesson];
        let mut moving = false;
        let inner_w = card.w - 32.0;
        let keys = if lesson.keys.is_empty() { &[("all", "every motion so far, anywhere")][..] } else { lesson.keys };
        // Laid out first, to know how tall it is.
        let mut rows = Vec::new();
        let mut y = 40.0;
        for (key, what) in keys {
            let w = canvas.measure(&Text::new(key, size * 1.05, colors.text).font(Font::Mono).bold()).w.max(16.0) + 16.0;
            let words = Text::new(what, size * 0.9, colors.text).max_width(inner_w - w - 12.0).max_lines(2);
            let h = canvas.measure(&words).h;
            rows.push((key, what, w, y, h));
            y += 28.0f32.max(h) + 14.0;
        }
        let before: Vec<&str> = if lesson.new.is_empty() { Vec::new() } else { LESSONS[..self.lesson].iter().flat_map(|l| l.new.iter().copied()).collect() };
        let mut chips = Vec::new();
        if !before.is_empty() {
            y += 30.0;
            let mut x = 0.0;
            for name in before {
                let label = if name == "count" { "1-9" } else { name };
                let w = canvas.measure(&Text::new(label, size * 0.85, colors.text).font(Font::Mono)).w.max(10.0) + 12.0;
                if x + w > inner_w {
                    x = 0.0;
                    y += 28.0;
                }
                chips.push((name, label, x, y, w));
                x += w + 6.0;
            }
            y += 22.0;
        }
        let card = Rect::new(card.x, card.y, card.w, card.h.max(y + 16.0));
        canvas.fill(card.translate(6.0, 6.0), 0.0, look::cast());
        canvas.fill(card, 0.0, colors.surface);
        canvas.ink(card, 0.0);
        let (x0, y0) = (card.x + 16.0, card.y);
        canvas.text_in(&Text::new("NEW KEYS", size * 0.75, colors.subtle).bold().tracking(0.1), Rect::new(x0, y0 + 14.0, inner_w, 16.0), Align::Start);
        for (key, what, w, y, h) in rows {
            let name: &str = if key.starts_with(|c: char| c.is_ascii_digit()) && key.len() > 1 { "count" } else { key };
            let glow = self.lit(name, now);
            moving |= glow > 0.0;
            let cap = Rect::new(x0, y0 + y, w, 28.0);
            keycap(canvas, cap, key, size * 1.05, colors.overlay.mix(accent, glow), colors.text.mix(accent.legible(colors.base, colors.text), glow), glow);
            let words = Text::new(what, size * 0.9, colors.text).max_width(inner_w - w - 12.0).max_lines(2);
            canvas.text(&words, cap.right() + 12.0, cap.y + (28.0 - h).max(0.0) / 2.0);
        }
        if let Some((_, _, _, first, _)) = chips.first() {
            canvas.text_in(&Text::new("ALREADY YOURS", size * 0.75, colors.subtle).bold().tracking(0.1), Rect::new(x0, y0 + first - 26.0, inner_w, 16.0), Align::Start);
        }
        for (name, label, x, y, w) in chips {
            let glow = self.lit(name, now);
            moving |= glow > 0.0;
            let chip = Rect::new(x0 + x, y0 + y, w, 22.0);
            canvas.fill(chip, 0.0, colors.base.mix(accent, glow));
            canvas.stroke(chip.inset(0.75), 0.0, 1.5, colors.highlight_high);
            canvas.text_in(&Text::new(label, size * 0.85, colors.subtle.mix(colors.text, glow)).font(Font::Mono), chip, Align::Center);
        }
        moving
    }

    /// The new keys in a row, when there's no room beside the editor.
    fn keys_row(&self, canvas: &mut Canvas<'_>, row: Rect, now: Instant) -> bool {
        let colors = &self.ctx.theme.colors;
        let accent = self.ctx.accent();
        let size = self.ctx.config.appearance.font_size;
        let mut moving = false;
        let mut x = row.x;
        for (key, what) in LESSONS[self.lesson].keys {
            let name: &str = if key.starts_with(|c: char| c.is_ascii_digit()) && key.len() > 1 { "count" } else { key };
            let glow = self.lit(name, now);
            moving |= glow > 0.0;
            let w = canvas.measure(&Text::new(key, size, colors.text).font(Font::Mono).bold()).w.max(14.0) + 14.0;
            if x + w > row.right() {
                break;
            }
            keycap(canvas, Rect::new(x, row.y, w, 26.0), key, size, colors.overlay.mix(accent, glow), colors.text, glow);
            x += w + 8.0;
            let words = Text::new(what, size * 0.85, colors.subtle);
            let tw = canvas.measure(&words).w.min(150.0);
            if x + tw > row.right() {
                continue;
            }
            canvas.text_in(&words.max_width(150.0), Rect::new(x, row.y, tw, 26.0), Align::Start);
            x += tw + 18.0;
        }
        moving
    }

    /// Under the editor: what was typed for this butterfly, and par; once
    /// one is caught, how it went and the best way; or a note.
    fn strip(&self, canvas: &mut Canvas<'_>, strip: Rect, now: Instant) {
        let colors = &self.ctx.theme.colors;
        let size = self.ctx.config.appearance.font_size;
        let label = |canvas: &mut Canvas<'_>, words: &str, y: f32| {
            canvas.text_in(&Text::new(words, size * 0.75, colors.subtle).bold().tracking(0.1), Rect::new(strip.x, y, 60.0, 26.0), Align::Start);
        };
        let Some(butterfly) = self.butterfly() else {
            if self.flock.is_none() {
                canvas.text_in(&Text::new("The butterflies are on their way…", size, colors.subtle), Rect::new(strip.x, strip.y, strip.w, 26.0), Align::Start);
            }
            return;
        };
        let par = butterfly.par();
        let y = strip.y;
        label(canvas, "YOU", y);
        let mut x = strip.x + 60.0;
        if self.typed.is_empty() {
            canvas.text_in(&Text::new("land on the butterfly", size * 0.95, colors.muted), Rect::new(x, y, 300.0, 26.0), Align::Start);
        }
        for typed in &self.typed {
            let color = if typed.ok { colors.text } else { colors.love };
            x += chip(canvas, x, y, &typed.keys, size, colors.overlay, color) + 6.0;
            if x > strip.right() - 140.0 {
                canvas.text_in(&Text::new("…", size, colors.subtle), Rect::new(x, y, 20.0, 26.0), Align::Start);
                break;
            }
        }
        let keys = format!("{} / par {par}", self.keys);
        let over = self.keys > par;
        canvas.text_in(&Text::new(&keys, size * 0.95, if over { colors.love } else { colors.subtle }).font(Font::Mono), Rect::new(strip.right() - 130.0, y, 130.0, 26.0), Align::End);

        // The line below: a note, the way there (Tab), or how the last one
        // went.
        let y = strip.y + 38.0;
        let note = self.note.as_ref().filter(|(_, at)| now.saturating_duration_since(*at) < NOTE);
        if let Some((text, at)) = note {
            let age = now.saturating_duration_since(*at).as_secs_f32();
            let fade = (1.0 - (age - (NOTE.as_secs_f32() - 0.4)) / 0.4).clamp(0.0, 1.0);
            canvas.with_opacity(fade, |canvas| {
                canvas.fill(Rect::new(strip.x, y + 3.0, 4.0, 20.0), 0.0, colors.gold);
                canvas.text_in(&Text::new(text, size * 0.95, colors.text), Rect::new(strip.x + 14.0, y, strip.w - 14.0, 26.0), Align::Start);
            });
        } else if let Some(hint) = &self.hint {
            label(canvas, "A WAY", y);
            let mut x = strip.x + 60.0;
            match hint {
                Some(way) if way.is_empty() => {
                    canvas.text_in(&Text::new("none in a few keys from here", size * 0.9, colors.muted), Rect::new(x, y, 300.0, 26.0), Align::Start);
                }
                Some(way) => {
                    for command in way {
                        x += chip(canvas, x, y, &command.to_string(), size, colors.base, colors.subtle) + 6.0;
                    }
                }
                None => {
                    canvas.text_in(&Text::new("…", size, colors.muted), Rect::new(x, y, 40.0, 26.0), Align::Start);
                }
            }
        } else if let Some(last) = self.catches.last().filter(|_| self.typed.is_empty()) {
            let par = last.par();
            let (words, color) = match last.keys.cmp(&par) {
                std::cmp::Ordering::Less => (format!("Under par! {} keys, where the best I found was {par}", last.keys), colors.gold),
                std::cmp::Ordering::Equal => (format!("Par: {} keys, as few as it takes", last.keys), colors.pine),
                std::cmp::Ordering::Greater => (format!("Caught in {}; it can be done in {par}:", last.keys), colors.text),
            };
            let w = canvas.text_in(&Text::new(&words, size * 0.95, color), Rect::new(strip.x, y, strip.w, 26.0), Align::Start).w;
            if last.keys > par {
                let mut x = strip.x + w + 10.0;
                for command in &last.best {
                    x += chip(canvas, x, y, &command.to_string(), size, colors.overlay, colors.text) + 6.0;
                }
            }
        } else {
            canvas.text_in(&Text::new("Tab shows a way there", size * 0.9, colors.muted), Rect::new(strip.x, y, strip.w, 26.0), Align::Start);
        }
    }

    /// The lesson done: a card over the editor, its stars stamped down one
    /// after another.
    fn finished(&self, canvas: &mut Canvas<'_>, editor: Rect, at: Instant, stars: u8, now: Instant) -> bool {
        let colors = &self.ctx.theme.colors;
        let size = self.ctx.config.appearance.font_size;
        let still = !self.ctx.motion.is_enabled();
        let age = if still { 10.0 } else { now.saturating_duration_since(at).as_secs_f32() };
        let card = editor.centered(360.0, 200.0);
        let land = (age / 0.22).clamp(0.0, 1.0);
        let land = 1.0 - (1.0 - land).powi(3);
        let off = (1.0 - land) * 16.0;
        canvas.with_opacity(land.sqrt(), |canvas| {
            canvas.fill(card.translate(6.0, 6.0), 0.0, look::cast());
            let card = card.translate(-off, -off);
            canvas.fill(card, 0.0, colors.surface);
            canvas.ink(card, 0.0);
            let last = self.lesson + 1 == LESSONS.len();
            canvas.text_in(&Text::new(if last { "All done" } else { "Lesson done" }, size * 1.7, colors.text).bold(), Rect::new(card.x, card.y + 16.0, card.w, 34.0), Align::Center);
            for s in 0..3u8 {
                let start = 0.25 + f32::from(s) * 0.16;
                let q = ((age - start) / 0.2).clamp(0.0, 1.0);
                let cx = card.x + card.w / 2.0 + (f32::from(s) - 1.0) * 52.0;
                let cy = card.y + 88.0;
                let earned = s < stars;
                let grow = if earned { 1.0 + 0.5 * (1.0 - q) } else { 1.0 };
                let r = 19.0 * grow;
                star(canvas, cx + 3.0, cy + 3.0, r, look::cast(), q);
                star(canvas, cx, cy, r, if earned { colors.gold } else { colors.overlay }, q);
            }
            let keys: usize = self.catches.iter().map(|c| c.keys).sum();
            let par: usize = self.catches.iter().map(Catch::par).sum();
            canvas.text_in(&Text::new(&format!("{keys} keys, par {par}"), size, colors.subtle).font(Font::Mono), Rect::new(card.x, card.y + 120.0, card.w, 22.0), Align::Center);
            let next = if last { "Enter  once more     r  again" } else { "Enter  next lesson     r  again" };
            canvas.text_in(&Text::new(next, size * 0.9, colors.text).font(Font::Mono), Rect::new(card.x, card.y + 154.0, card.w, 22.0), Align::Center);
        });
        age < 1.0
    }
}

/// A butterfly, its body at (`x`, `y`), `k` times its usual size, its
/// wings `open` (`0..=1`): rose above, the second colour below, inked
/// round as one sticker.
fn draw_butterfly(canvas: &mut Canvas<'_>, x: f32, y: f32, k: f32, open: f32, (upper, lower): (Rgba, Rgba)) {
    let open = open.clamp(0.08, 1.0);
    let wings = [(4.8, -3.0, 4.6, upper), (3.4, 2.8, 3.0, lower)];
    let ink = look::ink();
    // Every outline first, then every fill over them.
    for grow in [1.3, 0.0] {
        for side in [-1.0f32, 1.0] {
            for (dx, dy, r, color) in wings {
                let (cx, cy) = (x + side * dx * k * open, y + dy * k);
                let (rx, ry) = (r * k * open.max(0.3) + grow, r * k + grow);
                let fill = if grow > 0.0 { ink } else { color };
                let mut shape = kirei_ui::Shape::new();
                let c = 0.5523;
                shape.move_to(cx + rx, cy);
                shape.cubic_to(cx + rx, cy + ry * c, cx + rx * c, cy + ry, cx, cy + ry);
                shape.cubic_to(cx - rx * c, cy + ry, cx - rx, cy + ry * c, cx - rx, cy);
                shape.cubic_to(cx - rx, cy - ry * c, cx - rx * c, cy - ry, cx, cy - ry);
                shape.cubic_to(cx + rx * c, cy - ry, cx + rx, cy - ry * c, cx + rx, cy);
                shape.close();
                canvas.fill_shape(&shape, fill);
            }
        }
    }
    canvas.fill(Rect::new(x - 1.1 * k, y - 5.5 * k, 2.2 * k, 10.0 * k), 1.1 * k, ink);
    for side in [-1.0f32, 1.0] {
        canvas.fill(Rect::new(x + side * 2.4 * k - 0.9 * k, y - 8.6 * k, 1.8 * k, 1.8 * k), 0.9 * k, ink);
    }
}

/// Wings beating, in flight.
fn flap(t: f32) -> f32 {
    (t * 19.0).sin().abs()
}

/// A keycap: a key on its shadow, pushed down into it as it lights.
fn keycap(canvas: &mut Canvas<'_>, cap: Rect, key: &str, size: f32, fill: Rgba, color: Rgba, press: f32) {
    let sink = 3.0 * press;
    canvas.fill(cap.translate(3.0, 3.0), 0.0, look::cast());
    let cap = cap.translate(sink, sink);
    canvas.fill(cap, 0.0, fill);
    canvas.ink(cap, 0.0);
    canvas.text_in(&Text::new(key, size, color).font(Font::Mono).bold(), cap, Align::Center);
}

/// The keys of one motion as a little tag; its width.
fn chip(canvas: &mut Canvas<'_>, x: f32, y: f32, keys: &str, size: f32, fill: Rgba, color: Rgba) -> f32 {
    let text = Text::new(keys, size * 0.95, color).font(Font::Mono);
    let w = canvas.measure(&text).w + 14.0;
    let r = Rect::new(x, y, w, 26.0);
    canvas.fill(r, 0.0, fill);
    canvas.ink(r, 0.0);
    canvas.text_in(&text, r, Align::Center);
    w
}

/// A five-pointed star, `r` to its points, `q` of the way grown in.
fn star(canvas: &mut Canvas<'_>, cx: f32, cy: f32, r: f32, color: Rgba, q: f32) {
    if q <= 0.0 {
        return;
    }
    let points: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            let k = if i % 2 == 0 { r } else { r * 0.48 };
            (cx + a.cos() * k, cy + a.sin() * k)
        })
        .collect();
    canvas.with_opacity(q.min(1.0), |canvas| {
        let ink: Vec<(f32, f32)> = points
            .iter()
            .map(|(x, y)| (cx + (x - cx) * (1.0 + 4.0 / r), cy + (y - cy) * (1.0 + 4.0 / r)))
            .collect();
        canvas.polygon(&ink, look::ink());
        canvas.polygon(&points, color);
    });
}

#[cfg(test)]
mod tests {
    use kirei_core::Paths;
    use kirei_ui::{Mods, Offscreen, TextEngine};

    use super::*;

    fn open(theme: &str, lesson: usize) -> (Tutor, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("kirei-tutor-{theme}-{lesson}-{}", std::process::id()));
        let paths = Paths::rooted(&root);
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        std::fs::write(paths.active_theme_file(), theme).unwrap();
        let ctx = Context::load_from(paths);
        (Tutor::new(ctx, Progress::none(), Some(lesson)), root)
    }

    fn key(c: char) -> KeyEvent {
        KeyEvent { key: Key::Char(c), mods: Mods::default(), repeat: false }
    }

    fn special(key: Key) -> KeyEvent {
        KeyEvent { key, mods: Mods::default(), repeat: false }
    }

    fn typing(tutor: &mut Tutor, keys: &str, now: Instant) {
        for c in keys.chars() {
            let event = if c == '\r' { special(Key::Enter) } else { key(c) };
            tutor.press(event, now);
        }
    }

    /// Draw frames a tenth of a second apart, for `seconds`; the last one.
    fn settle(tutor: &mut Tutor, text: &mut TextEngine, from: Instant, seconds: f32) -> (Offscreen, Instant) {
        let mut now = from;
        let frames = (seconds * 10.0).ceil() as u32;
        let mut frame = None;
        for _ in 0..frames.max(1) {
            now += Duration::from_millis(100);
            frame = Some(Offscreen::render(text, (1120, 720), 1, |canvas| {
                tutor.draw(canvas, now);
            }));
        }
        (frame.unwrap(), now)
    }

    /// Catching the butterflies one after another, by the best way each
    /// time: the lesson is done with three stars.
    #[test]
    fn the_best_way_catches_every_butterfly() {
        for (lesson, about) in LESSONS.iter().enumerate() {
            let (mut tutor, root) = open("vapor-sunset", lesson);
            let now = Instant::now();
            let flock = tutor.flock.clone().unwrap();
            for butterfly in &flock {
                let way = tutor.butterfly().unwrap().way.clone();
                for command in way {
                    typing(&mut tutor, &command.to_string().replace('\u{23ce}', "\r"), now);
                }
                assert_eq!(tutor.cursor.at, butterfly.at, "{}", about.id);
            }
            assert_eq!(tutor.done.map(|(_, stars)| stars), Some(3), "{}", about.id);
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// What isn't taught yet isn't taken, and says when it will be.
    #[test]
    fn later_motions_wait_for_their_lesson() {
        let (mut tutor, root) = open("vapor-sunset", 0);
        let now = Instant::now();
        let before = tutor.cursor.clone();
        typing(&mut tutor, "w", now);
        assert_eq!(tutor.cursor, before);
        assert_eq!(tutor.keys, 0);
        assert!(tutor.note.as_ref().unwrap().0.contains("lesson 3"));
        typing(&mut tutor, "3j", now);
        assert_eq!(tutor.cursor, before);
        assert!(tutor.note.as_ref().unwrap().0.contains("Counts"));
        typing(&mut tutor, "j", now);
        assert_eq!(tutor.cursor.at, Pos::new(1, 0));
        assert_eq!(tutor.keys, 1);
        assert!(!tutor.press(special(Key::Escape), now));
        typing(&mut tutor, ":q", now);
        assert!(tutor.press(special(Key::Enter), now));
        let _ = std::fs::remove_dir_all(root);
    }

    /// Pictures to look at by eye, when KIREI_PREVIEW names a folder.
    #[test]
    fn preview() {
        let Some(dir) = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from) else {
            return;
        };
        for theme in ["vapor-sunset", "strawberry-milk"] {
            // The first lesson, a move made.
            let (mut tutor, root) = open(theme, 0);
            let mut text = TextEngine::new(&tutor.ctx.config.appearance);
            let start = Instant::now();
            let (_, now) = settle(&mut tutor, &mut text, start, 1.0);
            typing(&mut tutor, "jl", now);
            let (frame, now) = settle(&mut tutor, &mut text, now, 1.5);
            frame.save_png(dir.join(format!("tutor-{theme}-hjkl.png"))).unwrap();
            // Tab: the way there.
            tutor.press(special(Key::Tab), now);
            let (frame, _) = settle(&mut tutor, &mut text, now, 0.3);
            frame.save_png(dir.join(format!("tutor-{theme}-hint.png"))).unwrap();
            let _ = std::fs::remove_dir_all(root);

            // Words: one caught the long way round.
            let (mut tutor, root) = open(theme, 2);
            let (_, now) = settle(&mut tutor, &mut text, start, 0.5);
            let goal = tutor.butterfly().unwrap().at;
            let mut guard = 0;
            while tutor.cursor.at != goal && guard < 60 {
                let c = if tutor.cursor.at.line < goal.line { 'j' } else if tutor.cursor.at.line > goal.line { 'k' } else if tutor.cursor.at.col < goal.col { 'l' } else { 'h' };
                typing(&mut tutor, &c.to_string(), now);
                guard += 1;
            }
            let (frame, now) = settle(&mut tutor, &mut text, now, 0.4);
            frame.save_png(dir.join(format!("tutor-{theme}-caught.png"))).unwrap();
            typing(&mut tutor, "3w", now);
            let (frame, _) = settle(&mut tutor, &mut text, now, 0.05);
            frame.save_png(dir.join(format!("tutor-{theme}-bound.png"))).unwrap();
            let _ = std::fs::remove_dir_all(root);

            // Search, being typed.
            let (mut tutor, root) = open(theme, 9);
            let (_, now) = settle(&mut tutor, &mut text, start, 0.5);
            typing(&mut tutor, "/the\rn/butt", now);
            let (frame, _) = settle(&mut tutor, &mut text, now, 0.5);
            frame.save_png(dir.join(format!("tutor-{theme}-search.png"))).unwrap();
            let _ = std::fs::remove_dir_all(root);

            // Sixteen lines: the tallest lesson.
            let (mut tutor, root) = open(theme, 6);
            let (frame, _) = settle(&mut tutor, &mut text, start, 0.5);
            frame.save_png(dir.join(format!("tutor-{theme}-far.png"))).unwrap();
            let _ = std::fs::remove_dir_all(root);

            // A lesson done.
            let (mut tutor, root) = open(theme, 4);
            let now = start;
            while let Some(way) = tutor.butterfly().map(|b| b.way.clone()) {
                for command in way {
                    typing(&mut tutor, &command.to_string().replace('\u{23ce}', "\r"), now);
                }
            }
            let (frame, _) = settle(&mut tutor, &mut text, now, 1.5);
            frame.save_png(dir.join(format!("tutor-{theme}-done.png"))).unwrap();
            let _ = std::fs::remove_dir_all(root);
        }
    }
}
