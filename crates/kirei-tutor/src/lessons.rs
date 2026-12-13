//! The lessons: a few motions each, a text to move about in, and how many
//! butterflies to catch.

use crate::vim::Pos;

/// One lesson.
#[derive(Debug)]
pub struct Lesson {
    pub id: &'static str,
    pub title: &'static str,
    /// What it's about, in a sentence or two.
    pub blurb: &'static str,
    /// The keys it teaches, each with what it does.
    pub keys: &'static [(&'static str, &'static str)],
    /// The motions it adds, by name (`count` for a count before one): a way
    /// to each butterfly takes one of them.
    pub new: &'static [&'static str],
    pub text: &'static str,
    /// Where the cursor starts.
    pub start: Pos,
    /// How many butterflies.
    pub targets: usize,
    /// How many keys the best way to a butterfly takes, at least and at
    /// most.
    pub par: (usize, usize),
}

/// Every motion there is, by name: the last lesson's.
pub const EVERY: &[&str] = &[
    "h", "j", "k", "l", "count", "w", "b", "e", "W", "B", "E", "ge", "gE", "0", "^", "$", "f", "F", "t", "T", ";", ",",
    "gg", "G", "}", "{", "%", "/", "?", "n", "N", "*", "#",
];

pub const LESSONS: &[Lesson] = &[
    Lesson {
        id: "hjkl",
        title: "h j k l",
        blurb: "Your right hand rests on them and never has to leave the keys. Land on the butterfly to catch it.",
        keys: &[("h", "one to the left"), ("j", "one down: it hangs below the line"), ("k", "one up"), ("l", "one to the right")],
        new: &["h", "j", "k", "l"],
        text: "\
The cat sat on the warm sill
and watched the garden below.
A butterfly drifted past the
roses, slow and bright and
very near. Her tail gave one
small flick.",
        start: Pos::new(0, 0),
        targets: 6,
        par: (2, 5),
    },
    Lesson {
        id: "counts",
        title: "Counts",
        blurb: "A number first does a motion that many times. The numbers down the side count from your line: they are the count to type.",
        keys: &[("4j", "four lines down"), ("3k", "three up"), ("6l", "six to the right"), ("2h", "two to the left")],
        new: &["count"],
        text: "\
one: the cat wakes up
two: she stretches
three: she yawns
four: she washes a paw
five: she looks about
six: a butterfly!
seven: she crouches low
eight: she wiggles
nine: she leaps
ten: she misses, again",
        start: Pos::new(0, 0),
        targets: 6,
        par: (2, 4),
    },
    Lesson {
        id: "words",
        title: "Words",
        blurb: "A word is a run of letters, digits and _, or a run of other marks: cat.wake(); is four words.",
        keys: &[("w", "on to the start of the next word"), ("b", "back to the start of a word"), ("e", "on to the end of a word")],
        new: &["w", "b", "e"],
        text: "\
cat.wake(); cat.stretch(2);
let tail = cat.tail_up();
if (butterfly.near) { pounce(); }
nap-time: 3pm, every day.
she'll chase it -- for a while.",
        start: Pos::new(0, 0),
        targets: 6,
        par: (1, 4),
    },
    Lesson {
        id: "big-words",
        title: "WORDS",
        blurb: "A WORD runs from space to space, whatever is in it. The capitals stride over the punctuation; ge goes back to an end.",
        keys: &[
            ("W", "on to the next WORD"),
            ("B", "back to the start of a WORD"),
            ("E", "on to the end of a WORD"),
            ("ge", "back to the end of the word before"),
            ("gE", "back to the end of the WORD before"),
        ],
        new: &["W", "B", "E", "ge", "gE"],
        text: "\
cat.wake(); cat.stretch(2); cat.yawn();
path: ~/.local/state/kirei/nap.toml
mood = sleepy->curious->pounce!
mail: cat@home.example (rarely read)
see https://example.com/cat?nap=long",
        start: Pos::new(0, 0),
        targets: 6,
        par: (1, 4),
    },
    Lesson {
        id: "line",
        title: "The line",
        blurb: "Straight to either end of the line, or to where its words begin.",
        keys: &[
            ("0", "the very start of the line"),
            ("^", "its first character that isn't a space"),
            ("$", "its end; 3$, the end two lines down"),
        ],
        new: &["0", "^", "$"],
        text: "\
fn nap(cat: &mut Cat) {
    cat.curl_up();
    let dreams = cat.dream();
    for fish in dreams {
        cat.purr(fish);
    }
    cat.wake();
}",
        start: Pos::new(0, 0),
        targets: 6,
        par: (1, 3),
    },
    Lesson {
        id: "find",
        title: "Find",
        blurb: "Jump along the line to a character you can see: type the motion, then the character.",
        keys: &[
            ("f", "onto the next one"),
            ("F", "back onto one"),
            ("t", "up to just before it"),
            ("T", "back to just after it"),
            (";", "the same again"),
            (",", "the same again, the other way"),
        ],
        new: &["f", "F", "t", "T", ";", ","],
        text: "\
The cat found a feather, a button and a box.
She batted the button under the sofa.
The feather floated; she pounced, and missed.
The box was best: she sat in it all day.",
        start: Pos::new(0, 0),
        targets: 6,
        par: (2, 4),
    },
    Lesson {
        id: "far",
        title: "Top & bottom",
        blurb: "The first line and the last, from anywhere. With a count, G goes to that line: your own line's number is the real one.",
        keys: &[("gg", "the first line"), ("G", "the last line"), ("9G", "line 9")],
        new: &["gg", "G"],
        text: "\
Monday: the cat sleeps.
Tuesday: the cat sleeps, then eats.
Wednesday: a butterfly. Chaos.
Thursday: the cat sleeps it off.
Friday: a box arrives.
Saturday: the cat is in the box.
Sunday: the cat is still in the box.
Monday: the box is a castle now.
Tuesday: the castle has a hole.
Wednesday: the hole is a door.
Thursday: the cat guards the door.
Friday: nobody comes.
Saturday: she naps in the castle.
Sunday: the butterfly comes back.
Monday: chaos, again.
Tuesday: the cat sleeps.",
        start: Pos::new(7, 0),
        targets: 6,
        par: (1, 3),
    },
    Lesson {
        id: "paragraphs",
        title: "Paragraphs",
        blurb: "A paragraph ends at an empty line. The braces hop from one empty line to the next.",
        keys: &[("}", "on to the next empty line"), ("{", "back to the one before")],
        new: &["}", "{"],
        text: "\
In the morning the cat sleeps
on the end of the bed.

At noon she moves to the window,
where the sun is,
and sleeps there instead.

In the afternoon there is a box.

In the evening the butterfly comes,
and everything is very important
for about four minutes.

At night she sleeps again.",
        start: Pos::new(0, 0),
        targets: 6,
        par: (2, 4),
    },
    Lesson {
        id: "brackets",
        title: "Brackets",
        blurb: "% jumps from a bracket to its partner: (), [] or {}. Off a bracket, it takes the first one along the line.",
        keys: &[("%", "to the partner of a bracket")],
        new: &["%"],
        text: "\
fn pounce(cat: &Cat, at: (f32, f32)) -> bool {
    let reach = [cat.paw(0), cat.paw(1)];
    if near(at, reach[0]) || on(at, reach[1]) {
        return catch(at, Some(cat.tail()));
    }
    false
}",
        start: Pos::new(0, 0),
        targets: 6,
        par: (1, 3),
    },
    Lesson {
        id: "search",
        title: "Search",
        blurb: "Type / and what you're after, then Enter. Lower case finds either case; a capital makes it exact.",
        keys: &[
            ("/", "search on, then Enter"),
            ("?", "search back"),
            ("n", "the next match"),
            ("N", "the match before"),
            ("*", "the word under the cursor, on"),
            ("#", "the same word, back"),
        ],
        new: &["/", "?", "n", "N", "*", "#"],
        text: "\
The cat chases the butterfly round the garden.
The butterfly lands on a rose; the cat waits.
A bee arrives. The cat does not chase the bee.
The butterfly takes off; the cat chases again.
By evening the cat is asleep on the rose bed,
and the butterfly is asleep on the cat.",
        start: Pos::new(0, 0),
        targets: 6,
        par: (2, 6),
    },
    Lesson {
        id: "everything",
        title: "Everything",
        blurb: "Every motion, anywhere. Catch them in as few keys as you can.",
        keys: &[],
        new: &[],
        text: "\
// The cat's day, in brief.
fn day(cat: &mut Cat) {
    cat.sleep(hours(9));
    if let Some(b) = garden.butterfly() {
        cat.chase(&b); // never catches it
    }

    cat.eat(); cat.sleep(hours(4));
    let nest = Box::new(Cardboard);
    cat.sit_in(&nest);
}",
        start: Pos::new(1, 0),
        targets: 10,
        par: (3, 8),
    },
];

impl Lesson {
    /// What may be used here: what this lesson teaches and every one before.
    pub fn allowed(index: usize) -> Vec<&'static str> {
        if LESSONS[index].new.is_empty() {
            return EVERY.to_vec();
        }
        LESSONS[..=index].iter().flat_map(|lesson| lesson.new.iter().copied()).collect()
    }

    /// The lesson that teaches `name`.
    pub fn teaching(name: &str) -> Option<usize> {
        LESSONS.iter().position(|lesson| lesson.new.contains(&name))
    }
}
