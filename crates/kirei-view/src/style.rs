//! How captions look, and where over the video they go: chosen in the
//! viewer's settings panel (whose pages and lines are here too), kept in `captions.toml` in the state directory
//! for every video after.

use std::{fs, io, path::Path};

use kirei_core::{Rgba, disk};
use serde::{Deserialize, Serialize};

/// File name inside the state directory.
pub const FILE: &str = "captions.toml";

/// What's drawn round the letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edge {
    #[default]
    None,
    Outline,
    Shadow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Face {
    /// The interface's own.
    #[default]
    Sans,
    Serif,
    Mono,
}

impl Face {
    pub fn font(self) -> kirei_ui::Font {
        match self {
            Self::Sans => kirei_ui::Font::Ui,
            Self::Serif => kirei_ui::Font::Serif,
            Self::Mono => kirei_ui::Font::Mono,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Where, of the room they have to move in: `0` at the left or the
    /// top, `1` at the right or the foot.
    pub across: f32,
    pub down: f32,
    /// Times the usual size, which goes with the video's.
    pub size: f32,
    pub color: Rgba,
    /// How solid the ground behind them is: `0` for none.
    pub background: f32,
    pub edge: Edge,
    pub font: Face,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            across: 0.5,
            down: 1.0,
            size: 1.0,
            color: COLORS[0],
            background: 0.75,
            edge: Edge::None,
            font: Face::Sans,
        }
    }
}

/// The panel's two pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Player,
    Captions,
}

pub const TABS: [Tab; 2] = [Tab::Player, Tab::Captions];

impl Tab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Player => "Player",
            Self::Captions => "Captions",
        }
    }

    pub fn rows(self) -> &'static [Row] {
        match self {
            Self::Player => &[
                Row::Volume,
                Row::Speed,
                Row::Skip,
                Row::Frame,
                Row::Repeat,
                Row::Reset,
            ],
            Self::Captions => &[
                Row::Show,
                Row::File,
                Row::Position,
                Row::Size,
                Row::Color,
                Row::Background,
                Row::Edge,
                Row::Font,
                Row::Reset,
            ],
        }
    }
}

/// A line of the panel: how videos play (see [`crate::player`]), or how
/// captions look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Volume,
    Speed,
    Skip,
    Frame,
    Repeat,
    Show,
    File,
    Position,
    Size,
    Color,
    Background,
    Edge,
    Font,
    Reset,
}

const DOWNS: [f32; 3] = [0.0, 0.5, 1.0];
const SIZES: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 2.0];
/// White, yellow, green, cyan, blue, magenta, red, and black: the ones
/// players and broadcasters offer.
pub const COLORS: [Rgba; 8] = [
    Rgba::rgb(255, 255, 255),
    Rgba::rgb(255, 235, 59),
    Rgba::rgb(105, 240, 120),
    Rgba::rgb(80, 225, 255),
    Rgba::rgb(100, 150, 255),
    Rgba::rgb(255, 120, 230),
    Rgba::rgb(255, 95, 95),
    Rgba::rgb(0, 0, 0),
];
const BACKGROUNDS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
const EDGES: [Edge; 3] = [Edge::None, Edge::Outline, Edge::Shadow];
const FACES: [Face; 3] = [Face::Sans, Face::Serif, Face::Mono];

impl Row {
    pub fn label(self) -> &'static str {
        match self {
            Self::Volume => "Volume",
            Self::Speed => "Speed ×",
            Self::Skip => "Skip, seconds",
            Self::Frame => "Frame",
            Self::Repeat => "Repeat",
            Self::Show => "Show",
            Self::File => "File",
            Self::Position => "Position",
            Self::Size => "Size %",
            Self::Color => "Colour",
            Self::Background => "Background %",
            Self::Edge => "Edge",
            Self::Font => "Font",
            Self::Reset => "Reset",
        }
    }

    /// What can be chosen on it, by name; a colour is shown, not named.
    pub fn options(self) -> &'static [&'static str] {
        match self {
            Self::Speed => &[".25", ".5", ".75", "1", "1.25", "1.5", "2"],
            Self::Skip => &["1", "3", "5", "10", "15", "30"],
            Self::Frame => &["Previous", "Next"],
            Self::Repeat => &["Off", "On"],
            Self::Position => &["Top", "Middle", "Bottom"],
            Self::Size => &["75", "100", "125", "150", "200"],
            Self::Color => &[""; COLORS.len()],
            Self::Background => &["Off", "25", "50", "75", "100"],
            Self::Edge => &["None", "Outline", "Shadow"],
            Self::Font => &["Sans", "Serif", "Mono"],
            Self::Volume | Self::Show | Self::File | Self::Reset => &[],
        }
    }
}

impl Style {
    /// What's in `path`; the usual look if it's missing or doesn't read.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str::<Self>(&text).ok())
            .unwrap_or_default()
            .tidy()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let text = format!("# Written by kirei-view's captions panel.\n{text}");
        disk::write_atomic(path, text.as_bytes(), disk::SHARED)
    }

    /// Every number within reason, whatever was written in the file.
    fn tidy(self) -> Self {
        let usual = Self::default();
        let within = |value: f32, low: f32, high: f32, usual: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                usual
            }
        };
        Self {
            across: within(self.across, 0.0, 1.0, usual.across),
            down: within(self.down, 0.0, 1.0, usual.down),
            size: within(self.size, 0.5, 3.0, usual.size),
            background: within(self.background, 0.0, 1.0, usual.background),
            ..self
        }
    }

    /// Which of `row`'s options it has; none if it's something between.
    pub fn chosen(&self, row: Row) -> Option<usize> {
        let near = |all: &[f32], value: f32| all.iter().position(|one| (one - value).abs() < 0.005);
        match row {
            Row::Position if (self.across - 0.5).abs() < 0.005 => near(&DOWNS, self.down),
            Row::Size => near(&SIZES, self.size),
            Row::Color => COLORS.iter().position(|color| *color == self.color),
            Row::Background => near(&BACKGROUNDS, self.background),
            Row::Edge => EDGES.iter().position(|edge| *edge == self.edge),
            Row::Font => FACES.iter().position(|face| *face == self.font),
            _ => None,
        }
    }

    /// Take `row`'s option at `index`.
    pub fn choose(&mut self, row: Row, index: usize) {
        match row {
            Row::Position => (self.across, self.down) = (0.5, DOWNS[index]),
            Row::Size => self.size = SIZES[index],
            Row::Color => self.color = COLORS[index],
            Row::Background => self.background = BACKGROUNDS[index],
            Row::Edge => self.edge = EDGES[index],
            Row::Font => self.font = FACES[index],
            _ => {}
        }
    }

    /// The option one along `row`, stopping at the ends. From somewhere
    /// between, the nearest that way for a number, else the first.
    pub fn step(&mut self, row: Row, forward: bool) {
        let last = row.options().len().saturating_sub(1);
        let to = match self.chosen(row) {
            Some(at) if forward => (at + 1).min(last),
            Some(at) => at.saturating_sub(1),
            None => {
                let (all, value): (&[f32], f32) = match row {
                    Row::Position => (&DOWNS, self.down),
                    Row::Size => (&SIZES, self.size),
                    Row::Background => (&BACKGROUNDS, self.background),
                    _ => (&[], 0.0),
                };
                if forward {
                    all.iter().position(|one| *one >= value)
                } else {
                    all.iter().rposition(|one| *one <= value)
                }
                .unwrap_or(if forward { last } else { 0 })
            }
        };
        self.choose(row, to);
    }

    /// What reads against the letters: for their ground, and their edge.
    pub fn against(&self) -> Rgba {
        if self.color.luminance() < 0.2 {
            Rgba::rgb(255, 255, 255)
        } else {
            Rgba::rgb(0, 0, 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_chosen_and_survives_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("kirei-view-style-{}", std::process::id()));
        let path = dir.join(FILE);
        assert_eq!(Style::load(&path), Style::default(), "nothing there yet");
        let mut style = Style::default();
        for (row, index) in [
            (Row::Position, 0),
            (Row::Size, 3),
            (Row::Color, 1),
            (Row::Background, 0),
            (Row::Edge, 1),
            (Row::Font, 2),
        ] {
            style.choose(row, index);
            assert_eq!(style.chosen(row), Some(index), "{row:?}");
        }
        style.save(&path).unwrap();
        assert_eq!(Style::load(&path), style);
        // Only some of it written, and past what makes sense.
        fs::write(&path, "size = 900.0\ndown = nan\n").unwrap();
        let read = Style::load(&path);
        assert_eq!((read.size, read.down), (3.0, 1.0));
        fs::write(&path, "color = \"no such\"").unwrap();
        assert_eq!(Style::load(&path), Style::default());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn steps_along_a_row_and_stops_at_its_ends() {
        let mut style = Style::default();
        style.step(Row::Size, true);
        assert_eq!(style.size, 1.25);
        for _ in 0..9 {
            style.step(Row::Size, false);
        }
        assert_eq!(style.size, 0.75);
        // Dragged somewhere between: on to the next that way, centred.
        (style.across, style.down) = (0.2, 0.7);
        assert_eq!(style.chosen(Row::Position), None);
        style.step(Row::Position, false);
        assert_eq!((style.across, style.down), (0.5, 0.5));
    }
}
