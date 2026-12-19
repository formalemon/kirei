//! Captions for a video: an `.srt` file, read once when it's chosen, and
//! what it says at each moment.

use std::{fs, path::Path, time::Duration};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Cue {
    from: Duration,
    /// When it goes: no longer shown at this very moment.
    to: Duration,
    text: String,
}

#[derive(Clone, Debug)]
pub struct Captions {
    cues: Vec<Cue>,
    /// The file's name.
    pub name: String,
    pub on: bool,
}

impl Captions {
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|err| err.to_string())?;
        let cues = parse(&String::from_utf8_lossy(&bytes));
        if cues.is_empty() {
            return Err("no captions in it".to_owned());
        }
        let name = crate::viewer::Viewer::name(path);
        Ok(Self {
            cues,
            name,
            on: true,
        })
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    /// The lines to show at `at`, top to bottom: none between captions.
    pub fn at(&self, at: Duration) -> Vec<&str> {
        self.cues
            .iter()
            .filter(|cue| self.on && cue.from <= at && at < cue.to)
            .flat_map(|cue| cue.text.lines())
            .collect()
    }
}

/// Each `from --> to` starts a caption, its text the lines up to the next
/// one's number. Anything that isn't a caption is passed over.
fn parse(text: &str) -> Vec<Cue> {
    let mut cues: Vec<(Duration, Duration, Vec<String>)> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if let Some((from, to)) = times(line) {
            finish(cues.last_mut(), true);
            cues.push((from, to, Vec::new()));
        } else if let Some((_, _, said)) = cues.last_mut() {
            said.push(plain(line));
        }
    }
    finish(cues.last_mut(), false);
    cues.into_iter()
        .map(|(from, to, said)| Cue {
            from,
            to,
            text: said.join("\n"),
        })
        .filter(|cue| !cue.text.is_empty())
        .collect()
}

/// The end of a caption's text: without the number of the one `followed`
/// by, and without blank lines.
fn finish(cue: Option<&mut (Duration, Duration, Vec<String>)>, followed: bool) {
    let Some((_, _, said)) = cue else { return };
    if followed
        && said
            .last()
            .is_some_and(|line| !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()))
    {
        said.pop();
    }
    said.retain(|line| !line.is_empty());
}

/// `00:00:04,967 --> 00:00:08,700`, and whatever placing follows it.
fn times(line: &str) -> Option<(Duration, Duration)> {
    let (from, to) = line.split_once("-->")?;
    Some((time(from.trim())?, time(to.split_whitespace().next()?)?))
}

/// `00:00:04,967`, or with a full stop, as some write it.
fn time(text: &str) -> Option<Duration> {
    let (clock, part) = text.split_once([',', '.']).unwrap_or((text, "0"));
    let mut seconds = 0_u64;
    for field in clock.split(':') {
        seconds = seconds
            .checked_mul(60)?
            .checked_add(field.parse::<u32>().ok()?.into())?;
    }
    let millis: u32 = format!("{part:0<3}").get(..3)?.parse().ok()?;
    Some(Duration::from_secs(seconds) + Duration::from_millis(millis.into()))
}

/// A line without its styling: `<i>`, `<font …>`, `{\an8}`. A `<` that
/// isn't one of those tags is the text's own.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find(['<', '{']) {
        let (before, tag) = rest.split_at(start);
        out.push_str(before);
        let close = if tag.starts_with('<') { '>' } else { '}' };
        let end = tag.find(close).filter(|&end| {
            let inside = &tag[1..end];
            if close == '}' {
                return inside.starts_with('\\');
            }
            let name = inside.trim_start_matches('/');
            let name = name.split_whitespace().next().unwrap_or("");
            ["i", "b", "u", "s", "font"]
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
        });
        match end {
            Some(end) => rest = &tag[end + 1..],
            None => {
                out.push_str(&tag[..1]);
                rest = &tag[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(captions: &Captions, millis: u64) -> Vec<&str> {
        captions.at(Duration::from_millis(millis))
    }

    #[test]
    fn says_each_caption_from_its_start_until_its_end() {
        let mut captions = Captions {
            cues: parse(
                "1\n00:00:00,100 --> 00:00:04,900\nOne line,\nthen another.\n\n\
                 2\n00:00:04,967 --> 00:00:08,700\nThe next.\n",
            ),
            name: String::new(),
            on: true,
        };
        assert_eq!(captions.len(), 2);
        assert!(at(&captions, 99).is_empty());
        assert_eq!(at(&captions, 100), ["One line,", "then another."]);
        assert_eq!(at(&captions, 4899), ["One line,", "then another."]);
        assert!(at(&captions, 4900).is_empty(), "the gap between two");
        assert_eq!(at(&captions, 4967), ["The next."]);
        captions.on = false;
        assert!(at(&captions, 4967).is_empty());
    }

    #[test]
    fn reads_files_as_they_come() {
        // A byte-order mark, Windows line ends, a full stop, placing, tags,
        // a caption that is a number, an empty one, and no last newline.
        let cues = parse(
            "\u{feff}1\r\n01:02:03.5 --> 01:02:04,000 X1:40\r\n{\\an8}<i>a < b</i> <3\r\n\r\n\
             2\r\n01:02:05,000 --> 01:02:06,000\r\n2027\r\n\r\n\
             3\r\n01:02:07,000 --> 01:02:08,000\r\n\r\n\
             4\r\n01:02:09,000 --> 01:02:10,000\r\n42",
        );
        let said: Vec<&str> = cues.iter().map(|cue| cue.text.as_str()).collect();
        assert_eq!(said, ["a < b <3", "2027", "42"]);
        assert_eq!(cues[0].from, Duration::from_millis(3_723_500));
        assert!(parse("Not captions at all.").is_empty());
    }
}
