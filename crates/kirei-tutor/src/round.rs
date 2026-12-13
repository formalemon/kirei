//! Where the butterflies go in a lesson: each where the best way there
//! takes one of the motions the lesson teaches, and a fair few keys.

use crate::{
    lessons::{LESSONS, Lesson},
    solve::{self, Allowed},
    vim::{Buffer, Command, Cursor, Pos},
};

/// One butterfly, and the best way to it from where the last was caught.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Butterfly {
    pub at: Pos,
    pub way: Vec<Command>,
}

impl Butterfly {
    pub fn par(&self) -> usize {
        solve::keys(&self.way)
    }
}

/// A little generator, so a lesson is never the same twice.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// How many places to try for each butterfly before taking the best seen…
const TRIES: usize = 120;
/// …or how long.
const BUDGET: std::time::Duration = std::time::Duration::from_millis(60);

/// The butterflies of lesson `index`, in order.
pub fn butterflies(index: usize, dice: &mut Dice) -> Vec<Butterfly> {
    let lesson = &LESSONS[index];
    let buffer = Buffer::new(lesson.text);
    let allowed = Allowed::new(Lesson::allowed(index));
    // Anything but a space; an empty line too, where `{` and `}` stop.
    let places: Vec<Pos> = (0..buffer.lines())
        .flat_map(|line| {
            let chars = buffer.line(line);
            let empty = chars.is_empty().then_some(Pos::new(line, 0));
            (0..chars.len()).filter(move |&col| !chars[col].is_whitespace()).map(move |col| Pos::new(line, col)).chain(empty)
        })
        .collect();
    // Where each new motion lands, from anywhere: the places worth trying
    // first, as most of a line is nowhere `0` or `}` would go.
    let landings = |names: &[&str]| -> Vec<Pos> {
        let mut landings = Vec::new();
        for &p in &places {
            for command in new_commands(names, &buffer, p) {
                let at = buffer.go(&Cursor::at(p), &command).0.at;
                if places.contains(&at) && !landings.contains(&at) {
                    landings.push(at);
                }
            }
        }
        landings
    };
    let everywhere = landings(lesson.new);
    let (least, most) = lesson.par;
    let mut from = Cursor::at(lesson.start);
    let mut flock: Vec<Butterfly> = Vec::new();
    for n in 0..lesson.targets {
        // Each butterfly is for one of the new motions in turn, so each
        // gets its go: a way to it with that one beats any other as short.
        let focus: &[&str] = match lesson.new.len() {
            0 => &[],
            len => std::slice::from_ref(&lesson.new[n % len]),
        };
        let mut likely = landings(focus);
        if likely.is_empty() {
            likely.clone_from(&everywhere);
        }
        if likely.is_empty() {
            likely.clone_from(&places);
        }
        // The best seen, in case nothing is just right: one for the
        // motion in focus beats one for anything new, and a longer way a
        // shorter.
        let mut best: Option<((bool, bool, usize), Butterfly)> = None;
        let began = std::time::Instant::now();
        for _ in 0..TRIES {
            // Out of time: what's been found will do, if it teaches.
            let found = best.as_ref().is_some_and(|((focused, teaches, _), _)| *focused || *teaches);
            if found && began.elapsed() > BUDGET {
                break;
            }
            let at = if dice.roll(5) == 0 { places[dice.roll(places.len())] } else { likely[dice.roll(likely.len())] };
            if at == from.at || flock.iter().any(|b| b.at == at) {
                continue;
            }
            let Some(way) = solve::solve(&buffer, &from, at, &allowed, focus, most) else {
                continue;
            };
            let keys = solve::keys(&way);
            let focused = focus.is_empty() || way.iter().any(|c| uses(focus, c));
            let teaches = lesson.new.is_empty() || way.iter().any(|c| uses(lesson.new, c));
            let rank = (focused, teaches, keys.min(least));
            let butterfly = Butterfly { at, way };
            if focused && keys >= least {
                best = Some((rank, butterfly));
                break;
            }
            if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                best = Some((rank, butterfly));
            }
        }
        let Some((_, butterfly)) = best else {
            break;
        };
        from = Cursor::at(butterfly.at);
        flock.push(butterfly);
    }
    flock
}

/// The new motions, plainly, from `p`: `f` and its kin to each character
/// on the line.
fn new_commands(names: &[&str], buffer: &Buffer, p: Pos) -> Vec<Command> {
    use crate::vim::{Find, Motion};
    let mut commands = Vec::new();
    for &name in names {
        let motion = match name {
            "w" => Motion::Word { big: false },
            "W" => Motion::Word { big: true },
            "b" => Motion::Back { big: false },
            "B" => Motion::Back { big: true },
            "e" => Motion::End { big: false },
            "E" => Motion::End { big: true },
            "ge" => Motion::BackEnd { big: false },
            "gE" => Motion::BackEnd { big: true },
            "0" => Motion::LineStart,
            "^" => Motion::FirstNonBlank,
            "$" => Motion::LineEnd,
            "gg" => Motion::First,
            "G" => Motion::Last,
            "}" => Motion::ParaDown,
            "{" => Motion::ParaUp,
            "%" => Motion::Match,
            "f" | "F" | "t" | "T" => {
                for &ch in buffer.line(p.line) {
                    let find = Find { ch, till: name.eq_ignore_ascii_case("t"), back: name.chars().all(char::is_uppercase) };
                    commands.push(Command::new(Motion::Find(find)));
                }
                continue;
            }
            "*" => Motion::Star,
            "#" => Motion::Hash,
            // Counts, searches and the like go anywhere.
            _ => continue,
        };
        commands.push(Command::new(motion));
    }
    commands
}

/// Whether `command` uses one of `names`.
pub fn uses(names: &[&str], command: &Command) -> bool {
    names.contains(&command.motion.name()) || (command.count.is_some() && names.contains(&"count"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every lesson has all its butterflies, each a fair way off and
    /// reached with something the lesson teaches, quickly enough to set out
    /// as the lesson opens.
    #[test]
    fn every_lesson_has_its_butterflies() {
        for seed in 1..=4u64 {
            for (index, lesson) in LESSONS.iter().enumerate() {
                let started = std::time::Instant::now();
                let flock = butterflies(index, &mut Dice::new(seed * 7919 + index as u64));
                let took = started.elapsed();
                assert_eq!(flock.len(), lesson.targets, "{}", lesson.id);
                let buffer = Buffer::new(lesson.text);
                let mut from = Cursor::at(lesson.start);
                for butterfly in &flock {
                    let par = butterfly.par();
                    assert!(par <= lesson.par.1, "{}: {par}", lesson.id);
                    if !lesson.new.is_empty() {
                        assert!(butterfly.way.iter().any(|c| uses(lesson.new, c)), "{}: {:?}", lesson.id, butterfly.way);
                    }
                    // The way goes there.
                    let mut cursor = from.clone();
                    for command in &butterfly.way {
                        cursor = buffer.go(&cursor, command).0;
                    }
                    assert_eq!(cursor.at, butterfly.at);
                    from = Cursor::at(butterfly.at);
                }
                let ways: Vec<String> = flock
                    .iter()
                    .map(|b| b.way.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "))
                    .collect();
                eprintln!("{:>10} {:>6.1?} {}", lesson.id, took, ways.join(" | "));
            }
        }
    }
}
