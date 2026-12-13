//! Vim's motions, moved as Neovim moves them with your settings
//! (`ignorecase`, `smartcase`, `nostartofline`): the cursor, the keys that
//! move it, and the text it moves over.
//!
//! Each motion follows Neovim's own code (`fwd_word`, `end_word`,
//! `bck_word`, `bckend_word`, `findpar`, `searchc`, …), down to where a
//! word ends at the end of a line and what `;` does after a `t`, so what
//! works here works the same in the editor. A test drives a real `nvim`
//! alongside, where there is one, and checks they agree.
//!
//! Positions count characters. A line's end (one past its last
//! character) is a place the cursor passes through while it looks for a
//! word, as in Vim, but never rests: it is drawn back onto the last
//! character, as Normal mode does.

use std::{fmt, sync::Arc};

/// Your `ignorecase`: searches ignore case…
const IGNORECASE: bool = true;
/// …unless what you typed has a capital in it (`smartcase`). `*` and `#`
/// don't look at this, as in Vim.
const SMARTCASE: bool = true;

/// A place in the text: a line and a character in it, both from nought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// The column `j` and `k` keep to: where the cursor was put, or the end
/// of every line after `$`.
pub const END: usize = usize::MAX;

/// What `;` and `,` repeat: the last `f`, `F`, `t` or `T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Find {
    pub ch: char,
    /// `t` or `T`: stop a character short.
    pub till: bool,
    /// `F` or `T`: to the left.
    pub back: bool,
}

/// What `n` and `N` repeat: the last search.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Search {
    pub pattern: Arc<str>,
    /// `?` or `#`: towards the top.
    pub back: bool,
    /// From `*` or `#`: a whole word, and `smartcase` not asked.
    pub word: bool,
}

/// Where the cursor is, and what it remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cursor {
    pub at: Pos,
    /// The column `j` and `k` aim for (Vim's `curswant`).
    pub want: usize,
    pub find: Option<Find>,
    pub search: Option<Search>,
}

impl Cursor {
    pub fn at(at: Pos) -> Self {
        Self {
            at,
            want: at.col,
            ..Self::default()
        }
    }
}

/// One motion, without its count.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Left,
    Down,
    Up,
    Right,
    /// `w`, or `W` when `big`.
    Word { big: bool },
    /// `b`, `B`.
    Back { big: bool },
    /// `e`, `E`.
    End { big: bool },
    /// `ge`, `gE`.
    BackEnd { big: bool },
    /// `0`.
    LineStart,
    /// `^`.
    FirstNonBlank,
    /// `$`.
    LineEnd,
    /// `gg`.
    First,
    /// `G`.
    Last,
    /// `}`.
    ParaDown,
    /// `{`.
    ParaUp,
    /// `%`: the bracket's partner; with a count, that far through the text.
    Match,
    /// `f`, `F`, `t`, `T` and a character.
    Find(Find),
    /// `;`.
    Again,
    /// `,`.
    Reverse,
    /// `/` or `?`, what was typed, and Enter.
    Search { back: bool, pattern: Arc<str> },
    /// `n`.
    Next,
    /// `N`.
    Prev,
    /// `*`.
    Star,
    /// `#`.
    Hash,
}

impl Motion {
    /// The motion's name, as a lesson teaches it: `f` for `fx`, `/` for a
    /// search.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Left => "h",
            Self::Down => "j",
            Self::Up => "k",
            Self::Right => "l",
            Self::Word { big: false } => "w",
            Self::Word { big: true } => "W",
            Self::Back { big: false } => "b",
            Self::Back { big: true } => "B",
            Self::End { big: false } => "e",
            Self::End { big: true } => "E",
            Self::BackEnd { big: false } => "ge",
            Self::BackEnd { big: true } => "gE",
            Self::LineStart => "0",
            Self::FirstNonBlank => "^",
            Self::LineEnd => "$",
            Self::First => "gg",
            Self::Last => "G",
            Self::ParaDown => "}",
            Self::ParaUp => "{",
            Self::Match => "%",
            Self::Find(Find { till: false, back: false, .. }) => "f",
            Self::Find(Find { till: false, back: true, .. }) => "F",
            Self::Find(Find { till: true, back: false, .. }) => "t",
            Self::Find(Find { till: true, back: true, .. }) => "T",
            Self::Again => ";",
            Self::Reverse => ",",
            Self::Search { back: false, .. } => "/",
            Self::Search { back: true, .. } => "?",
            Self::Next => "n",
            Self::Prev => "N",
            Self::Star => "*",
            Self::Hash => "#",
        }
    }
}

/// A motion and its count: `3w`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Command {
    pub count: Option<usize>,
    pub motion: Motion,
}

impl Command {
    pub fn new(motion: Motion) -> Self {
        Self { count: None, motion }
    }

    pub fn counted(count: usize, motion: Motion) -> Self {
        Self {
            count: Some(count),
            motion,
        }
    }

    /// How many keys it takes to type.
    pub fn keys(&self) -> usize {
        self.to_string().chars().count()
    }
}

/// The keys, as typed: `3w`, `fx`, `/cat⏎`.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(count) = self.count {
            write!(f, "{count}")?;
        }
        match &self.motion {
            Motion::Find(find) => write!(f, "{}{}", self.motion.name(), find.ch),
            Motion::Search { pattern, .. } => write!(f, "{}{pattern}\u{23ce}", self.motion.name()),
            motion => f.write_str(motion.name()),
        }
    }
}

/// A key, as the parser takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Char(char),
    Enter,
    Escape,
    Backspace,
}

/// What a key did to the command being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// It needs more: a count, `g`, `f` waiting for its character, a
    /// search being typed.
    More,
    Done(Command),
    /// `:` and what was typed after it, Enter pressed.
    Ex(String),
    /// No motion starts like that; what was typed is dropped.
    Unknown(String),
    /// Escape, or Backspace past the start of a search.
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Pending {
    #[default]
    Nothing,
    G,
    Find { till: bool, back: bool },
    Search { back: bool, text: String },
    Ex(String),
}

/// Keys in, commands out, as Normal mode reads them.
#[derive(Clone, Debug, Default)]
pub struct Parser {
    count: Option<usize>,
    pending: Pending,
}

impl Parser {
    /// What has been typed of the command so far, as Vim's `showcmd`
    /// shows it: `3f`, `/cat`.
    pub fn shown(&self) -> String {
        let mut shown = self.count.map(|n| n.to_string()).unwrap_or_default();
        match &self.pending {
            Pending::Nothing => {}
            Pending::G => shown.push('g'),
            Pending::Find { till, back } => shown.push(match (till, back) {
                (false, false) => 'f',
                (false, true) => 'F',
                (true, false) => 't',
                (true, true) => 'T',
            }),
            Pending::Search { back, text } => {
                shown.push(if *back { '?' } else { '/' });
                shown.push_str(text);
            }
            Pending::Ex(text) => {
                shown.push(':');
                shown.push_str(text);
            }
        }
        shown
    }

    /// The search being typed: which way, and what so far.
    pub fn searching(&self) -> Option<(bool, &str)> {
        match &self.pending {
            Pending::Search { back, text } => Some((*back, text)),
            _ => None,
        }
    }

    /// A search or a `:` line is being typed: every key is text.
    pub fn typing(&self) -> bool {
        matches!(self.pending, Pending::Search { .. } | Pending::Ex(_))
    }

    pub fn is_idle(&self) -> bool {
        self.count.is_none() && self.pending == Pending::Nothing
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn feed(&mut self, input: Input) -> Parsed {
        match std::mem::take(&mut self.pending) {
            Pending::Search { back, mut text } => match input {
                Input::Char(c) => {
                    text.push(c);
                    self.pending = Pending::Search { back, text };
                    Parsed::More
                }
                Input::Backspace if !text.is_empty() => {
                    text.pop();
                    self.pending = Pending::Search { back, text };
                    Parsed::More
                }
                Input::Enter => self.done(Motion::Search { back, pattern: text.into() }),
                Input::Backspace | Input::Escape => self.cancel(),
            },
            Pending::Ex(mut text) => match input {
                Input::Char(c) => {
                    text.push(c);
                    self.pending = Pending::Ex(text);
                    Parsed::More
                }
                Input::Backspace if !text.is_empty() => {
                    text.pop();
                    self.pending = Pending::Ex(text);
                    Parsed::More
                }
                Input::Enter => {
                    self.reset();
                    Parsed::Ex(text)
                }
                Input::Backspace | Input::Escape => self.cancel(),
            },
            Pending::Find { till, back } => match input {
                Input::Char(ch) => self.done(Motion::Find(Find { ch, till, back })),
                _ => self.cancel(),
            },
            Pending::G => match input {
                Input::Char('g') => self.done(Motion::First),
                Input::Char('e') => self.done(Motion::BackEnd { big: false }),
                Input::Char('E') => self.done(Motion::BackEnd { big: true }),
                Input::Escape => self.cancel(),
                Input::Char(c) => self.unknown(format!("g{c}")),
                _ => self.unknown("g".to_owned()),
            },
            Pending::Nothing => {
                let Input::Char(c) = input else {
                    return if input == Input::Escape { self.cancel() } else { self.unknown(String::new()) };
                };
                if let Some(digit) = c.to_digit(10).filter(|d| *d > 0 || self.count.is_some()) {
                    let count = self.count.unwrap_or(0).saturating_mul(10).saturating_add(digit as usize);
                    self.count = Some(count.min(9999));
                    return Parsed::More;
                }
                let motion = match c {
                    'h' => Motion::Left,
                    'j' => Motion::Down,
                    'k' => Motion::Up,
                    'l' => Motion::Right,
                    'w' => Motion::Word { big: false },
                    'W' => Motion::Word { big: true },
                    'b' => Motion::Back { big: false },
                    'B' => Motion::Back { big: true },
                    'e' => Motion::End { big: false },
                    'E' => Motion::End { big: true },
                    '0' => Motion::LineStart,
                    '^' => Motion::FirstNonBlank,
                    '$' => Motion::LineEnd,
                    'G' => Motion::Last,
                    '}' => Motion::ParaDown,
                    '{' => Motion::ParaUp,
                    '%' => Motion::Match,
                    ';' => Motion::Again,
                    ',' => Motion::Reverse,
                    'n' => Motion::Next,
                    'N' => Motion::Prev,
                    '*' => Motion::Star,
                    '#' => Motion::Hash,
                    'g' => return self.wait(Pending::G),
                    'f' | 'F' | 't' | 'T' => {
                        return self.wait(Pending::Find {
                            till: c.eq_ignore_ascii_case(&'t'),
                            back: c.is_ascii_uppercase(),
                        });
                    }
                    '/' | '?' => {
                        self.count = None;
                        return self.wait(Pending::Search { back: c == '?', text: String::new() });
                    }
                    ':' => {
                        self.count = None;
                        return self.wait(Pending::Ex(String::new()));
                    }
                    c => return self.unknown(c.to_string()),
                };
                self.done(motion)
            }
        }
    }

    fn wait(&mut self, pending: Pending) -> Parsed {
        self.pending = pending;
        Parsed::More
    }

    fn done(&mut self, motion: Motion) -> Parsed {
        let count = self.count.take();
        self.reset();
        Parsed::Done(Command { count, motion })
    }

    fn cancel(&mut self) -> Parsed {
        self.reset();
        Parsed::Cancelled
    }

    fn unknown(&mut self, keys: String) -> Parsed {
        let typed = format!("{}{keys}", self.count.map(|n| n.to_string()).unwrap_or_default());
        self.reset();
        Parsed::Unknown(typed)
    }
}

/// Letters, digits and `_`: what Vim's default `iskeyword` makes a word
/// of. Everything else that isn't blank makes words of its own.
pub fn is_keyword(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The text the cursor moves over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffer {
    lines: Vec<Vec<char>>,
    /// Every place a character is, in order: what a search goes through.
    places: Vec<Pos>,
}

impl Buffer {
    pub fn new(text: &str) -> Self {
        let mut lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        let places = lines
            .iter()
            .enumerate()
            .flat_map(|(line, chars)| (0..chars.len()).map(move |col| Pos::new(line, col)))
            .collect();
        Self { lines, places }
    }

    pub fn lines(&self) -> usize {
        self.lines.len()
    }

    pub fn line(&self, n: usize) -> &[char] {
        &self.lines[n]
    }

    fn len(&self, line: usize) -> usize {
        self.lines[line].len()
    }

    fn last(&self) -> usize {
        self.lines.len() - 1
    }

    pub fn char_at(&self, p: Pos) -> Option<char> {
        self.lines.get(p.line)?.get(p.col).copied()
    }

    /// Every place a character is, in order.
    pub fn places(&self) -> &[Pos] {
        &self.places
    }

    /// `col` on `line`, drawn back onto the last character as Normal mode
    /// does.
    fn fit(&self, line: usize, col: usize) -> Pos {
        Pos::new(line, col.min(self.len(line).saturating_sub(1)))
    }

    /// The class Vim's `cls()` gives the character at `p`: 0 blank (a
    /// line's end too), 1 punctuation, 2 a keyword; for WORDs, 1 anything
    /// not blank.
    fn class(&self, p: Pos, big: bool) -> u8 {
        match self.char_at(p) {
            None | Some(' ' | '\t') => 0,
            Some(_) if big => 1,
            Some(c) if is_keyword(c) => 2,
            Some(_) => 1,
        }
    }

    fn empty(&self, line: usize) -> bool {
        self.lines[line].is_empty()
    }

    /// Vim's `inc()`: on one character, through a line's end. 0 within the
    /// line, 2 onto its end, 1 onto the next line, -1 at the end of the text.
    fn inc(&self, p: &mut Pos) -> i8 {
        let len = self.len(p.line);
        if p.col < len {
            p.col += 1;
            return if p.col < len { 0 } else { 2 };
        }
        if p.line < self.last() {
            *p = Pos::new(p.line + 1, 0);
            return 1;
        }
        -1
    }

    /// Vim's `dec()`: back one, onto the previous line's end from the start
    /// of a line. 0 within the line, 1 onto another, -1 at the start.
    fn dec(&self, p: &mut Pos) -> i8 {
        if p.col > 0 {
            p.col -= 1;
            return 0;
        }
        if p.line > 0 {
            p.line -= 1;
            p.col = self.len(p.line);
            return 1;
        }
        -1
    }

    /// Vim's `skip_chars()`: on while the class stays `class`; true if the
    /// text ran out.
    fn skip(&self, p: &mut Pos, class: u8, big: bool, forward: bool) -> bool {
        while self.class(*p, big) == class {
            let moved = if forward { self.inc(p) } else { self.dec(p) };
            if moved == -1 {
                return true;
            }
        }
        false
    }

    /// `w`: Vim's `fwd_word()`.
    fn fwd_word(&self, p: &mut Pos, count: usize, big: bool) -> bool {
        for _ in 0..count {
            let start = self.class(*p, big);
            let last_line = p.line == self.last();
            let moved = self.inc(p);
            if moved == -1 || (moved >= 1 && last_line) {
                return false;
            }
            if start != 0 {
                while self.class(*p, big) == start {
                    if self.inc(p) == -1 {
                        return true;
                    }
                }
            }
            while self.class(*p, big) == 0 {
                if p.col == 0 && self.empty(p.line) {
                    break;
                }
                if self.inc(p) == -1 {
                    return true;
                }
            }
        }
        true
    }

    /// `e`: Vim's `end_word()`, which passes over empty lines.
    fn end_word(&self, p: &mut Pos, count: usize, big: bool) -> bool {
        for _ in 0..count {
            let start = self.class(*p, big);
            if self.inc(p) == -1 {
                return false;
            }
            if self.class(*p, big) == start && start != 0 {
                if self.skip(p, start, big, true) {
                    return false;
                }
            } else {
                while self.class(*p, big) == 0 {
                    if self.inc(p) == -1 {
                        return false;
                    }
                }
                if self.skip(p, self.class(*p, big), big, true) {
                    return false;
                }
            }
            self.dec(p);
        }
        true
    }

    /// `b`: Vim's `bck_word()`, which stops at an empty line.
    fn bck_word(&self, p: &mut Pos, count: usize, big: bool) -> bool {
        'words: for _ in 0..count {
            if self.dec(p) == -1 {
                return false;
            }
            while self.class(*p, big) == 0 {
                if p.col == 0 && self.empty(p.line) {
                    continue 'words;
                }
                if self.dec(p) == -1 {
                    return true;
                }
            }
            if self.skip(p, self.class(*p, big), big, false) {
                return true;
            }
            self.inc(p);
        }
        true
    }

    /// `ge`: Vim's `bckend_word()`.
    fn bckend_word(&self, p: &mut Pos, count: usize, big: bool) -> bool {
        for _ in 0..count {
            let start = self.class(*p, big);
            if self.dec(p) == -1 {
                return false;
            }
            if start != 0 {
                while self.class(*p, big) == start {
                    if self.dec(p) == -1 {
                        return true;
                    }
                }
            }
            while self.class(*p, big) == 0 {
                if p.col == 0 && self.empty(p.line) {
                    break;
                }
                if self.dec(p) == -1 {
                    return true;
                }
            }
        }
        true
    }

    /// `{` and `}`: Vim's `findpar()`. An empty line is a paragraph's
    /// edge (one of spaces is not); past the last, the end of the text.
    fn paragraph(&self, p: &mut Pos, count: usize, down: bool) -> bool {
        let mut line = p.line as isize;
        let lines = self.lines() as isize;
        for left in (0..count).rev() {
            let mut skipped = false;
            let mut first = true;
            loop {
                let here = line as usize;
                if !self.empty(here) {
                    skipped = true;
                }
                if !first && skipped && self.empty(here) {
                    break;
                }
                line += if down { 1 } else { -1 };
                if line < 0 || line >= lines {
                    if left > 0 {
                        return false;
                    }
                    line -= if down { 1 } else { -1 };
                    break;
                }
                first = false;
            }
        }
        let line = line as usize;
        *p = if down && line == self.last() {
            self.fit(line, self.len(line))
        } else {
            Pos::new(line, 0)
        };
        true
    }

    /// `%`: the first bracket at or after the cursor on its line, and its
    /// partner, counting only brackets of its own kind.
    fn partner(&self, p: Pos) -> Option<Pos> {
        const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
        let line = &self.lines[p.line];
        let (col, open, close, forward) = (p.col..line.len()).find_map(|col| {
            PAIRS.iter().find_map(|&(open, close)| {
                if line[col] == open {
                    Some((col, open, close, true))
                } else if line[col] == close {
                    Some((col, open, close, false))
                } else {
                    None
                }
            })
        })?;
        let mut at = Pos::new(p.line, col);
        let mut depth = 0usize;
        loop {
            let moved = if forward { self.inc(&mut at) } else { self.dec(&mut at) };
            if moved == -1 {
                return None;
            }
            match self.char_at(at) {
                Some(c) if c == (if forward { open } else { close }) => depth += 1,
                Some(c) if c == (if forward { close } else { open }) => {
                    if depth == 0 {
                        return Some(at);
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
    }

    /// `f` and its kin: Vim's `searchc()`. `again` is `;` or `,`
    /// repeating a `t`, which then never stops where it stands.
    fn find(&self, p: Pos, count: usize, find: Find, again: bool) -> Option<Pos> {
        let line = &self.lines[p.line];
        let len = line.len();
        let mut col = p.col;
        let mut stop = !(again && count == 1 && find.till);
        for _ in 0..count {
            loop {
                if find.back {
                    if col == 0 {
                        return None;
                    }
                    col -= 1;
                } else {
                    col += 1;
                    if col >= len {
                        return None;
                    }
                }
                if line[col] == find.ch && stop {
                    break;
                }
                stop = true;
            }
        }
        if find.till {
            if find.back {
                col += 1;
            } else {
                col -= 1;
            }
        }
        Some(Pos::new(p.line, col))
    }

    /// Whether `pattern` is in the text at `p`.
    fn matches_at(&self, p: Pos, pattern: &[char], fold: bool, word: bool) -> bool {
        let line = &self.lines[p.line];
        if p.col + pattern.len() > line.len() {
            return false;
        }
        let same = |a: char, b: char| if fold { a.to_lowercase().eq(b.to_lowercase()) } else { a == b };
        if !pattern.iter().zip(&line[p.col..]).all(|(a, b)| same(*a, *b)) {
            return false;
        }
        if word {
            let before = p.col.checked_sub(1).map(|c| line[c]);
            let after = line.get(p.col + pattern.len()).copied();
            if before.is_some_and(is_keyword) || after.is_some_and(is_keyword) {
                return false;
            }
        }
        true
    }

    /// How `search` matches: whether it ignores case, and whether it
    /// wants a whole word.
    fn how(search: &Search, pattern: &[char]) -> (bool, bool) {
        let capital = pattern.iter().any(|c| c.is_uppercase());
        let fold = IGNORECASE && (search.word || !(SMARTCASE && capital));
        // `\<` and `\>` only go round a word of keyword characters.
        let word = search.word && pattern.iter().all(|c| is_keyword(*c));
        (fold, word)
    }

    /// Every place `search` matches, to show them all (`hlsearch`).
    pub fn matches(&self, search: &Search) -> Vec<Pos> {
        let pattern: Vec<char> = search.pattern.chars().collect();
        if pattern.is_empty() {
            return Vec::new();
        }
        let (fold, word) = Self::how(search, &pattern);
        self.places.iter().copied().filter(|p| self.matches_at(*p, &pattern, fold, word)).collect()
    }

    /// The next place `search` matches, going its way from `p` round
    /// the end of the text and back (`wrapscan`), `p` itself last.
    fn search(&self, p: Pos, search: &Search, back: bool) -> Option<Pos> {
        let pattern: Vec<char> = search.pattern.chars().collect();
        if pattern.is_empty() {
            return None;
        }
        let (fold, word) = Self::how(search, &pattern);
        let places = &self.places;
        let before = places.partition_point(|q| *q < p);
        let after = places.partition_point(|q| *q <= p);
        let hit = |q: &&Pos| self.matches_at(**q, &pattern, fold, word);
        let found = if back {
            places[..before].iter().rev().chain(places[after..].iter().rev()).find(hit)
        } else {
            places[after..].iter().chain(&places[..before]).find(hit)
        };
        found.or(places[before..after].iter().find(hit)).copied()
    }

    /// The word `*` looks for: the keyword under or after the cursor on
    /// its line, else the run of other marks; and where it starts.
    fn word_at(&self, p: Pos) -> Option<(Pos, String)> {
        let line = &self.lines[p.line];
        let class = |c: char| -> u8 {
            match c {
                ' ' | '\t' => 0,
                c if is_keyword(c) => 2,
                _ => 1,
            }
        };
        let (mut col, kind) = [2u8, 1]
            .into_iter()
            .find_map(|kind| (p.col..line.len()).find(|&c| class(line[c]) == kind).map(|c| (c, kind)))?;
        while col > 0 && class(line[col - 1]) == kind {
            col -= 1;
        }
        let end = (col..line.len()).find(|&c| class(line[c]) != kind).unwrap_or(line.len());
        Some((Pos::new(p.line, col), line[col..end].iter().collect()))
    }

    /// Where `command` takes `cursor`, and whether it went (Vim beeps when
    /// it doesn't; some motions still move as far as they can).
    pub fn go(&self, cursor: &Cursor, command: &Command) -> (Cursor, bool) {
        let mut next = cursor.clone();
        let ok = self.step(&mut next, command);
        (next, ok)
    }

    fn step(&self, cursor: &mut Cursor, command: &Command) -> bool {
        // Some motions take the column `j` aims for from where the cursor
        // is before they look, so even when they fail.
        let fail = |cursor: &mut Cursor| {
            cursor.want = cursor.at.col;
            false
        };
        let n = command.count.unwrap_or(1).max(1);
        let p = cursor.at;
        let last = self.last();
        // Most motions put the column `j` and `k` aim for where they land.
        let mut keep_want = false;
        let to = match &command.motion {
            Motion::Left => {
                if p.col == 0 {
                    return false;
                }
                Pos::new(p.line, p.col.saturating_sub(n))
            }
            Motion::Right => {
                if p.col + 1 >= self.len(p.line) {
                    return false;
                }
                self.fit(p.line, p.col + n)
            }
            Motion::Down | Motion::Up => {
                let down = command.motion == Motion::Down;
                if (down && p.line == last) || (!down && p.line == 0) {
                    return false;
                }
                let line = if down { (p.line + n).min(last) } else { p.line.saturating_sub(n) };
                keep_want = true;
                self.fit(line, cursor.want)
            }
            Motion::Word { big } | Motion::End { big } | Motion::Back { big } | Motion::BackEnd { big } => {
                let mut q = p;
                let ok = match command.motion {
                    Motion::Word { .. } => self.fwd_word(&mut q, n, *big),
                    Motion::End { .. } => self.end_word(&mut q, n, *big),
                    Motion::Back { .. } => self.bck_word(&mut q, n, *big),
                    _ => self.bckend_word(&mut q, n, *big),
                };
                cursor.at = self.fit(q.line, q.col);
                cursor.want = cursor.at.col;
                return ok;
            }
            Motion::LineStart => Pos::new(p.line, 0),
            Motion::FirstNonBlank => {
                let line = &self.lines[p.line];
                self.fit(p.line, line.iter().position(|c| !matches!(c, ' ' | '\t')).unwrap_or(line.len()))
            }
            Motion::LineEnd => {
                // Vim aims for the end before it knows if it can go.
                cursor.want = END;
                if n > 1 && p.line == last {
                    return false;
                }
                let line = (p.line + n - 1).min(last);
                cursor.at = self.fit(line, END);
                cursor.want = END;
                return true;
            }
            Motion::First | Motion::Last => {
                let line = match command.count {
                    Some(count) => count.min(last + 1) - 1,
                    None if command.motion == Motion::First => 0,
                    None => last,
                };
                keep_want = true;
                self.fit(line, cursor.want)
            }
            Motion::Match => match command.count {
                Some(count) => {
                    if count > 100 {
                        return false;
                    }
                    let line = (count * self.lines()).div_ceil(100);
                    keep_want = true;
                    self.fit(line.clamp(1, self.lines()) - 1, cursor.want)
                }
                None => match self.partner(p) {
                    Some(q) => q,
                    None => return false,
                },
            },
            Motion::ParaDown | Motion::ParaUp => {
                let mut q = p;
                if !self.paragraph(&mut q, n, command.motion == Motion::ParaDown) {
                    return fail(cursor);
                }
                q
            }
            Motion::Find(find) => {
                cursor.find = Some(*find);
                match self.find(p, n, *find, false) {
                    Some(q) => q,
                    None => return false,
                }
            }
            Motion::Again | Motion::Reverse => {
                let Some(find) = cursor.find else {
                    return false;
                };
                let find = Find {
                    back: find.back != (command.motion == Motion::Reverse),
                    ..find
                };
                match self.find(p, n, find, true) {
                    Some(q) => q,
                    None => return false,
                }
            }
            Motion::Search { back, pattern } => {
                // Nothing typed: the last search again, this way.
                let search = if pattern.is_empty() {
                    match &cursor.search {
                        Some(last) => Search { back: *back, ..last.clone() },
                        None => return false,
                    }
                } else {
                    Search { pattern: pattern.clone(), back: *back, word: false }
                };
                cursor.search = Some(search.clone());
                match self.search_n(p, &search, *back, n) {
                    Some(q) => q,
                    None => return fail(cursor),
                }
            }
            Motion::Next | Motion::Prev => {
                let Some(search) = cursor.search.clone() else {
                    return fail(cursor);
                };
                let back = search.back != (command.motion == Motion::Prev);
                match self.search_n(p, &search, back, n) {
                    Some(q) => q,
                    None => return fail(cursor),
                }
            }
            Motion::Star | Motion::Hash => {
                let Some((start, word)) = self.word_at(p) else {
                    return false;
                };
                let back = command.motion == Motion::Hash;
                let search = Search { pattern: word.into(), back, word: true };
                cursor.search = Some(search.clone());
                match self.search_n(start, &search, back, n) {
                    Some(q) => q,
                    None => return fail(cursor),
                }
            }
        };
        cursor.at = to;
        if !keep_want {
            cursor.want = to.col;
        }
        true
    }

    fn search_n(&self, p: Pos, search: &Search, back: bool, n: usize) -> Option<Pos> {
        let mut at = p;
        for _ in 0..n {
            at = self.search(at, search, back)?;
        }
        Some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, from: Pos, keys: &str) -> Pos {
        let buffer = Buffer::new(text);
        let mut cursor = Cursor::at(from);
        let mut parser = Parser::default();
        for c in keys.chars() {
            let input = if c == '\r' { Input::Enter } else { Input::Char(c) };
            if let Parsed::Done(command) = parser.feed(input) {
                cursor = buffer.go(&cursor, &command).0;
            }
        }
        cursor.at
    }

    #[test]
    fn words_are_runs_of_one_kind() {
        let text = "cat.wake(); cat.stretch(2);";
        assert_eq!(run(text, Pos::new(0, 0), "w"), Pos::new(0, 3));
        assert_eq!(run(text, Pos::new(0, 0), "ww"), Pos::new(0, 4));
        assert_eq!(run(text, Pos::new(0, 0), "www"), Pos::new(0, 8));
        assert_eq!(run(text, Pos::new(0, 0), "W"), Pos::new(0, 12));
        assert_eq!(run(text, Pos::new(0, 0), "e"), Pos::new(0, 2));
        assert_eq!(run(text, Pos::new(0, 0), "E"), Pos::new(0, 10));
        assert_eq!(run(text, Pos::new(0, 12), "b"), Pos::new(0, 8));
        assert_eq!(run(text, Pos::new(0, 12), "B"), Pos::new(0, 0));
        assert_eq!(run(text, Pos::new(0, 12), "ge"), Pos::new(0, 10));
        // w on the last word goes to its end; e on the last character stays.
        assert_eq!(run("one two", Pos::new(0, 4), "w"), Pos::new(0, 6));
        assert_eq!(run("one two", Pos::new(0, 6), "e"), Pos::new(0, 6));
    }

    #[test]
    fn an_empty_line_is_a_word_to_w_and_b_but_not_e() {
        let text = "one\n\ntwo";
        assert_eq!(run(text, Pos::new(0, 0), "w"), Pos::new(1, 0));
        assert_eq!(run(text, Pos::new(2, 0), "b"), Pos::new(1, 0));
        assert_eq!(run(text, Pos::new(0, 2), "e"), Pos::new(2, 2));
    }

    #[test]
    fn up_and_down_keep_their_column() {
        let text = "a long line\nshort\nanother long line";
        assert_eq!(run(text, Pos::new(0, 8), "j"), Pos::new(1, 4));
        assert_eq!(run(text, Pos::new(0, 8), "jj"), Pos::new(2, 8));
        assert_eq!(run(text, Pos::new(0, 0), "$jj"), Pos::new(2, 16));
        // G keeps the column too, with nostartofline.
        assert_eq!(run(text, Pos::new(0, 8), "G"), Pos::new(2, 8));
        assert_eq!(run(text, Pos::new(0, 0), "9j"), Pos::new(2, 0));
    }

    #[test]
    fn finding_and_finding_again() {
        let text = "a feather, a button and a box";
        assert_eq!(run(text, Pos::new(0, 0), "fa"), Pos::new(0, 4));
        assert_eq!(run(text, Pos::new(0, 0), "fa;"), Pos::new(0, 11));
        assert_eq!(run(text, Pos::new(0, 0), "fa;,"), Pos::new(0, 4));
        assert_eq!(run(text, Pos::new(0, 0), "ta"), Pos::new(0, 3));
        // ; after t doesn't stick in front of the same one.
        assert_eq!(run(text, Pos::new(0, 0), "ta;"), Pos::new(0, 10));
        assert_eq!(run(text, Pos::new(0, 0), "2fa"), Pos::new(0, 11));
        assert_eq!(run(text, Pos::new(0, 0), "fz"), Pos::new(0, 0));
    }

    #[test]
    fn brackets_and_paragraphs() {
        let text = "f(a, [b], (c))\n\nx {\n  y\n}";
        assert_eq!(run(text, Pos::new(0, 0), "%"), Pos::new(0, 13));
        assert_eq!(run(text, Pos::new(0, 13), "%"), Pos::new(0, 1));
        assert_eq!(run(text, Pos::new(2, 0), "%"), Pos::new(4, 0));
        assert_eq!(run(text, Pos::new(0, 3), "}"), Pos::new(1, 0));
        assert_eq!(run(text, Pos::new(0, 3), "}}"), Pos::new(4, 0));
        assert_eq!(run(text, Pos::new(4, 0), "{"), Pos::new(1, 0));
    }

    #[test]
    fn searching() {
        let text = "The cat and the Cat\nthe end";
        assert_eq!(run(text, Pos::new(0, 0), "/the\r"), Pos::new(0, 12));
        assert_eq!(run(text, Pos::new(0, 0), "/the\rn"), Pos::new(1, 0));
        assert_eq!(run(text, Pos::new(0, 0), "/the\rnn"), Pos::new(0, 0));
        // A capital makes it exact.
        assert_eq!(run(text, Pos::new(0, 0), "/Cat\r"), Pos::new(0, 16));
        assert_eq!(run(text, Pos::new(0, 4), "*"), Pos::new(0, 16));
        assert_eq!(run(text, Pos::new(0, 4), "#"), Pos::new(0, 16));
        assert_eq!(run(text, Pos::new(0, 4), "?the\r"), Pos::new(0, 0));
    }

    #[test]
    fn parsing_counts_and_pending_keys() {
        let mut parser = Parser::default();
        assert_eq!(parser.feed(Input::Char('1')), Parsed::More);
        assert_eq!(parser.feed(Input::Char('0')), Parsed::More);
        assert_eq!(parser.shown(), "10");
        assert_eq!(
            parser.feed(Input::Char('j')),
            Parsed::Done(Command::counted(10, Motion::Down))
        );
        assert_eq!(parser.feed(Input::Char('0')), Parsed::Done(Command::new(Motion::LineStart)));
        assert_eq!(parser.feed(Input::Char('f')), Parsed::More);
        assert_eq!(parser.shown(), "f");
        assert!(matches!(parser.feed(Input::Char('x')), Parsed::Done(_)));
        assert_eq!(parser.feed(Input::Char('g')), Parsed::More);
        assert_eq!(parser.feed(Input::Char('x')), Parsed::Unknown("gx".to_owned()));
        assert_eq!(parser.feed(Input::Char(':')), Parsed::More);
        assert_eq!(parser.feed(Input::Char('q')), Parsed::More);
        assert_eq!(parser.feed(Input::Enter), Parsed::Ex("q".to_owned()));
        let search = Command::new(Motion::Search { back: false, pattern: "cat".into() });
        assert_eq!(search.to_string(), "/cat\u{23ce}");
        assert_eq!(search.keys(), 5);
    }

    /// Random motions over every lesson's text, here and in a real Neovim
    /// with your settings: they land in the same places. Skipped where
    /// there is no `nvim`.
    #[test]
    fn agrees_with_neovim() {
        use std::{fmt::Write as _, process::Command as Process};
        if Process::new("nvim").arg("--version").output().is_err() {
            eprintln!("no nvim: not compared");
            return;
        }
        let dir = std::env::temp_dir().join(format!("kirei-tutor-nvim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut checked = 0;
        for (l, lesson) in crate::lessons::LESSONS.iter().enumerate() {
            let buffer = Buffer::new(lesson.text);
            let file = dir.join(format!("{l}.txt"));
            std::fs::write(&file, format!("{}\n", lesson.text)).unwrap();
            let mut cases = Vec::new();
            let mut lua = String::from("local cases = {\n");
            for _ in 0..300 {
                let places = buffer.places();
                let start = places[roll(places.len())];
                let mut cursor = Cursor::at(start);
                let mut keys = Vec::new();
                let mut landed = Vec::new();
                for _ in 0..16 {
                    let command = random_command(&buffer, &cursor, &mut roll);
                    cursor = buffer.go(&cursor, &command).0;
                    keys.push(command.to_string().replace('\u{23ce}', "\r"));
                    landed.push(cursor.at);
                }
                lua.push_str(&format!("  {{ {}, {}, {{", start.line + 1, start.col));
                for key in &keys {
                    let _ = write!(lua, "\"{}\", ", key.escape_default());
                }
                lua.push_str("} },\n");
                cases.push((start, keys, landed));
            }
            lua.push_str(&format!(
                "}}\nvim.o.ignorecase = true\nvim.o.smartcase = true\nlocal out = {{}}\n\
                 for _, case in ipairs(cases) do\n\
                 vim.fn.setreg('/', '')\n\
                 vim.fn.setcharsearch({{ char = '', forward = 1, ['until'] = 0 }})\n\
                 vim.api.nvim_win_set_cursor(0, {{ case[1], case[2] }})\n\
                 local row = {{}}\n\
                 for _, keys in ipairs(case[3]) do\n\
                 pcall(vim.cmd.normal, {{ args = {{ keys }}, bang = true }})\n\
                 local pos = vim.api.nvim_win_get_cursor(0)\n\
                 table.insert(row, (pos[1] - 1) .. ':' .. pos[2])\n\
                 end\n\
                 table.insert(out, table.concat(row, ' '))\n\
                 end\n\
                 vim.fn.writefile(out, '{}')\n\
                 vim.cmd('qa!')\n",
                dir.join(format!("{l}.out")).display()
            ));
            let script = dir.join(format!("{l}.lua"));
            std::fs::write(&script, lua).unwrap();
            let status = Process::new("nvim")
                .args(["--headless", "--clean", "-n", "-i", "NONE"])
                .arg(&file)
                .arg("-c")
                .arg(format!("luafile {}", script.display()))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap();
            assert!(status.success());
            let out = std::fs::read_to_string(dir.join(format!("{l}.out"))).unwrap();
            assert_eq!(out.lines().count(), cases.len(), "Neovim answered every case");
            for ((start, keys, landed), row) in cases.iter().zip(out.lines()) {
                let theirs: Vec<&str> = row.split(' ').collect();
                for (i, (ours, theirs)) in landed.iter().zip(&theirs).enumerate() {
                    let ours = format!("{}:{}", ours.line, ours.col);
                    assert_eq!(
                        &ours, theirs,
                        "lesson {}: from {start:?}, after {:?}; ours {landed:?}, Neovim's {row}",
                        lesson.id,
                        &keys[..=i]
                    );
                    checked += 1;
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(checked, crate::lessons::LESSONS.len() * 300 * 16);
    }

    /// Any motion, sometimes counted; characters and searches mostly ones
    /// that are there.
    fn random_command(buffer: &Buffer, cursor: &Cursor, roll: &mut impl FnMut(usize) -> usize) -> Command {
        let plain = [
            "h", "j", "k", "l", "w", "W", "b", "B", "e", "E", "ge", "gE", "0", "^", "$", "gg", "G", "}", "{", "%", ";", ",", "n",
            "N", "*", "#",
        ];
        let line = buffer.line(cursor.at.line);
        let pick = roll(plain.len() + 6);
        let motion = if pick < plain.len() {
            let mut parser = Parser::default();
            let mut done = None;
            for c in plain[pick].chars() {
                if let Parsed::Done(command) = parser.feed(Input::Char(c)) {
                    done = Some(command.motion);
                }
            }
            done.unwrap()
        } else if pick < plain.len() + 4 {
            let ch = if line.is_empty() || roll(8) == 0 { 'q' } else { line[roll(line.len())] };
            let (till, back) = [(false, false), (false, true), (true, false), (true, true)][pick - plain.len()];
            Motion::Find(Find { ch, till, back })
        } else {
            // A piece of the text, plain letters only (Vim's are patterns).
            let places = buffer.places();
            let at = places[roll(places.len())];
            let text = buffer.line(at.line);
            let len = 1 + roll(4);
            let mut pattern: String = text[at.col..(at.col + len).min(text.len())].iter().collect();
            pattern.retain(|c| c.is_alphanumeric() || c == ' ');
            if pattern.trim().is_empty() {
                pattern = "the".to_owned();
            }
            if roll(4) == 0 {
                pattern = pattern.to_uppercase();
            }
            Motion::Search { back: pick == plain.len() + 5, pattern: pattern.into() }
        };
        let count = match motion {
            Motion::LineStart | Motion::FirstNonBlank | Motion::Search { .. } => None,
            _ if roll(4) == 0 => Some(2 + roll(4)),
            _ => None,
        };
        Command { count, motion }
    }
}
