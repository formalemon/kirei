//! The fewest keys from one place to another, with the motions a lesson
//! allows: the par for a butterfly, and the way to show after it is caught.
//!
//! A search over keystrokes, cheapest first: every state of the cursor (where
//! it is, and the column `j` aims for) is reached once, the first time
//! being the cheapest. What `;` and `n` repeat is not part of the state,
//! which would make far too many of them: they are tried straight after
//! what they repeat (`fx;`, `*n`), which is where they're any use.

use std::collections::HashMap;

use crate::vim::{Buffer, Command, Cursor, Find, Motion, Pos};

/// A motion, made.
type Make = fn() -> Motion;

/// Motions that take no character after them, by name.
const PLAIN: &[(&str, Make)] = &[
    ("h", || Motion::Left),
    ("j", || Motion::Down),
    ("k", || Motion::Up),
    ("l", || Motion::Right),
    ("w", || Motion::Word { big: false }),
    ("W", || Motion::Word { big: true }),
    ("b", || Motion::Back { big: false }),
    ("B", || Motion::Back { big: true }),
    ("e", || Motion::End { big: false }),
    ("E", || Motion::End { big: true }),
    ("ge", || Motion::BackEnd { big: false }),
    ("gE", || Motion::BackEnd { big: true }),
    ("0", || Motion::LineStart),
    ("^", || Motion::FirstNonBlank),
    ("$", || Motion::LineEnd),
    ("gg", || Motion::First),
    ("G", || Motion::Last),
    ("}", || Motion::ParaDown),
    ("{", || Motion::ParaUp),
    ("%", || Motion::Match),
    (";", || Motion::Again),
    (",", || Motion::Reverse),
    ("n", || Motion::Next),
    ("N", || Motion::Prev),
    ("*", || Motion::Star),
    ("#", || Motion::Hash),
];

/// The longest search typed for a butterfly.
const LONGEST_SEARCH: usize = 4;

/// The keys a lesson lets you use.
#[derive(Clone, Debug)]
pub struct Allowed {
    names: Vec<&'static str>,
}

impl Allowed {
    pub fn new(names: Vec<&'static str>) -> Self {
        Self { names }
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains(&name)
    }

    /// Whether `command` may be used: its motion, and its count if it has
    /// one.
    pub fn takes(&self, command: &Command) -> bool {
        self.has(command.motion.name()) && (command.count.is_none() || self.has("count"))
    }

    /// The cursor without what it remembers, and without the column `j`
    /// aims for if the lesson can't use it, so states that differ only in
    /// that are one.
    fn trim(&self, mut cursor: Cursor) -> Cursor {
        if !["j", "k", "gg", "G"].iter().any(|name| self.has(name)) {
            cursor.want = 0;
        }
        cursor.find = None;
        cursor.search = None;
        cursor
    }
}

/// Every command worth trying, worked out once for a search: those that
/// go anywhere, `f` and its kin to the characters of each line, and
/// searches for what the goal starts with.
struct Moves {
    anywhere: Vec<Vec<Command>>,
    lines: Vec<Vec<Vec<Command>>>,
}

impl Moves {
    fn new(buffer: &Buffer, goal: Pos, allowed: &Allowed) -> Self {
        let counts = allowed.has("count");
        let lines = buffer.lines();
        let mut anywhere = Vec::new();
        for (name, motion) in PLAIN {
            if !allowed.has(name) {
                continue;
            }
            if [";", ",", "n", "N"].contains(name) {
                // Only ever straight after what they repeat.
                continue;
            }
            anywhere.push(vec![Command::new(motion())]);
            if !counts {
                continue;
            }
            // Lines are counted for you down the side; words and the rest
            // a person counts by eye, which goes as far as five or so.
            let most = match *name {
                "j" | "k" => lines - 1,
                "G" => lines,
                // A count does nothing for these, or something else (N%).
                "0" | "^" | "gg" | "%" => 0,
                "h" | "l" => 9,
                _ => 5,
            };
            let least = if *name == "G" { 1 } else { 2 };
            for count in least..=most {
                anywhere.push(vec![Command::counted(count, motion())]);
            }
        }
        let goal_line = buffer.line(goal.line);
        for len in 1..=LONGEST_SEARCH.min(goal_line.len().saturating_sub(goal.col)) {
            let pattern: String = goal_line[goal.col..goal.col + len].iter().collect();
            // Nothing Vim would read as a pattern rather than as itself, or
            // as the end of the search.
            if pattern.starts_with(' ') || pattern.contains(['.', '*', '[', ']', '~', '^', '$', '\\', '/', '?']) {
                break;
            }
            for (name, back) in [("/", false), ("?", true)] {
                if allowed.has(name) {
                    anywhere.push(vec![Command::new(Motion::Search { back, pattern: pattern.as_str().into() })]);
                }
            }
        }
        // A search, then the next match or the one before.
        let searches: Vec<Command> = anywhere
            .iter()
            .filter(|way| way.len() == 1 && matches!(way[0].motion, Motion::Search { .. } | Motion::Star | Motion::Hash))
            .map(|way| way[0].clone())
            .collect();
        for search in searches {
            for again in again(allowed, "n", "N", Motion::Next, Motion::Prev) {
                anywhere.push([vec![search.clone()], again].concat());
            }
        }
        let kinds: Vec<(bool, bool)> = [("f", false, false), ("F", false, true), ("t", true, false), ("T", true, true)]
            .into_iter()
            .filter(|(name, ..)| allowed.has(name))
            .map(|(_, till, back)| (till, back))
            .collect();
        let lines = (0..lines)
            .map(|line| {
                let mut moves = Vec::new();
                let mut seen = Vec::new();
                for &ch in buffer.line(line) {
                    if seen.contains(&ch) {
                        continue;
                    }
                    seen.push(ch);
                    for &(till, back) in &kinds {
                        let find = Command::new(Motion::Find(Find { ch, till, back }));
                        if counts {
                            for count in 2..=3 {
                                moves.push(vec![Command { count: Some(count), ..find.clone() }]);
                            }
                        }
                        for again in again(allowed, ";", ",", Motion::Again, Motion::Reverse) {
                            moves.push([vec![find.clone()], again].concat());
                        }
                        moves.push(vec![find]);
                    }
                }
                moves
            })
            .collect();
        Self { anywhere, lines }
    }

    fn from(&self, cursor: &Cursor) -> impl Iterator<Item = &Vec<Command>> {
        self.anywhere.iter().chain(&self.lines[cursor.at.line])
    }
}

/// What can follow something repeatable: it again once or twice (`;`,
/// `;;`), or once the other way (`,`), as far as they are allowed.
fn again(allowed: &Allowed, on: &str, back: &str, again: Motion, reverse: Motion) -> Vec<Vec<Command>> {
    let mut ways = Vec::new();
    if allowed.has(on) {
        ways.push(vec![Command::new(again.clone())]);
        ways.push(vec![Command::new(again.clone()), Command::new(again)]);
    }
    if allowed.has(back) {
        ways.push(vec![Command::new(reverse)]);
    }
    ways
}

/// FNV-1a: states are hashed a great many times, and need no defence
/// against anyone.
#[derive(Default)]
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 { 0xcbf2_9ce4_8422_2325 } else { self.0 };
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        self.0 = hash;
    }
}

type Fast = std::hash::BuildHasherDefault<Fnv>;

/// The fewest keys from `from` to `goal`, `most` at most: the commands,
/// or nothing if it takes more. Of the ways that short, one that uses
/// something in `new` if there is one: what the lesson is teaching.
pub fn solve(buffer: &Buffer, from: &Cursor, goal: Pos, allowed: &Allowed, new: &[&str], most: usize) -> Option<Vec<Command>> {
    let start = allowed.trim(from.clone());
    if start.at == goal {
        return Some(Vec::new());
    }
    // A state is where the cursor is and whether the way there used
    // something new; each is kept with how cheaply it was reached, and
    // from where.
    type State = (Cursor, bool);
    /// How cheaply a state was reached, and from which, by what way.
    type Reached = (usize, Option<(State, Vec<Command>)>);
    let moves = Moves::new(buffer, goal, allowed);
    let mut reached: HashMap<State, Reached, Fast> = HashMap::default();
    let mut buckets: Vec<Vec<State>> = vec![Vec::new(); most + 1];
    let start = (start, false);
    reached.insert(start.clone(), (0, None));
    buckets[0].push(start);
    for cost in 0..=most {
        // Every way this cheap is in the bucket before it is gone through
        // (a move costs a key at least), so the best of them can be had.
        let arrived = buckets[cost].iter().filter(|(cursor, _)| cursor.at == goal).max_by_key(|(_, new)| *new).cloned();
        if let Some(mut at) = arrived {
            let mut path = Vec::new();
            while let Some((_, Some((before, way)))) = reached.get(&at) {
                path.extend(way.iter().rev().cloned());
                at = before.clone();
            }
            path.reverse();
            return Some(path);
        }
        for state in std::mem::take(&mut buckets[cost]) {
            if reached.get(&state).is_some_and(|(c, _)| *c < cost) {
                continue;
            }
            for way in moves.from(&state.0) {
                let price = cost + keys(way);
                if price > most {
                    continue;
                }
                let mut next = state.0.clone();
                for command in way {
                    next = buffer.go(&next, command).0;
                }
                let next = allowed.trim(next);
                if next == state.0 {
                    continue;
                }
                let next = (next, state.1 || way.iter().any(|command| crate::round::uses(new, command)));
                let better = reached.get(&next).is_none_or(|(c, _)| price < *c);
                if better {
                    reached.insert(next.clone(), (price, Some((state.clone(), way.clone()))));
                    buckets[price].push(next);
                }
            }
        }
    }
    None
}

/// How many keys `path` takes.
pub fn keys(path: &[Command]) -> usize {
    path.iter().map(Command::keys).sum()
}
