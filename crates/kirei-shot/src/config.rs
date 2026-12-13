//! The `[shot]` table of `config.toml`, and what the picker remembers
//! between one shot and the next.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// The `[shot]` table.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShotConfig {
    /// Where screenshots go; `~` is your home.
    pub pictures: String,
    /// Where recordings go.
    pub videos: String,
    /// Frames a second a recording is made at.
    pub fps: u32,
    /// Seconds counted down before a recording starts; 0 starts at once.
    pub countdown: u32,
    /// How hard ffmpeg's x264 works: a constant-rate factor, lower is
    /// better and bigger (18 is all but lossless, 23 x264's own default).
    pub quality: u32,
}

impl Default for ShotConfig {
    fn default() -> Self {
        Self {
            pictures: "~/Pictures/Screenshots".to_owned(),
            videos: "~/Videos/Recordings".to_owned(),
            fps: 60,
            countdown: 3,
            quality: 20,
        }
    }
}

impl ShotConfig {
    pub fn pictures_dir(&self) -> PathBuf {
        expand(&self.pictures)
    }

    pub fn videos_dir(&self) -> PathBuf {
        expand(&self.videos)
    }

    /// A rate ffmpeg and the screen can both keep to.
    pub fn fps(&self) -> u32 {
        self.fps.clamp(1, 240)
    }
}

/// `~/…` as a path in the home directory.
pub fn expand(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None if path == "~" => home,
        None => PathBuf::from(path),
    }
}

/// What the picker remembers: the last region chosen, on a screen of what
/// size, and whether a recording took the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Remembered {
    /// x, y, width, height, in logical pixels, and the screen's width and
    /// height then.
    pub region: Option<([f32; 4], (u32, u32))>,
    pub sound: bool,
}

/// File name inside the state directory.
const FILE: &str = "shot";

impl Remembered {
    pub fn read(state_dir: &Path) -> Self {
        fs::read_to_string(state_dir.join(FILE))
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn write(&self, state_dir: &Path) {
        let _ = fs::create_dir_all(state_dir);
        let _ = kirei_core::disk::write_atomic(&state_dir.join(FILE), self.render().as_bytes(), 0o644);
    }

    fn parse(text: &str) -> Self {
        let mut remembered = Self::default();
        for line in text.lines() {
            let (key, value) = line.split_once('=').unwrap_or((line, ""));
            match key.trim() {
                "sound" => remembered.sound = value.trim() == "on",
                "region" => {
                    let numbers: Vec<f32> = value
                        .split_whitespace()
                        .filter_map(|word| word.parse().ok())
                        .collect();
                    if let [x, y, w, h, sw, sh] = numbers[..]
                        && w >= 1.0
                        && h >= 1.0
                    {
                        remembered.region = Some(([x, y, w, h], (sw as u32, sh as u32)));
                    }
                }
                _ => {}
            }
        }
        remembered
    }

    fn render(&self) -> String {
        let mut text = format!("sound = {}\n", if self.sound { "on" } else { "off" });
        if let Some(([x, y, w, h], (sw, sh))) = self.region {
            text.push_str(&format!("region = {x} {y} {w} {h} {sw} {sh}\n"));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_remembered_comes_back() {
        let remembered = Remembered {
            region: Some(([10.0, 20.0, 300.0, 200.0], (1920, 1080))),
            sound: true,
        };
        assert_eq!(Remembered::parse(&remembered.render()), remembered);
        assert_eq!(Remembered::parse("nonsense"), Remembered::default());
        // A region of nothing is no region.
        assert_eq!(Remembered::parse("region = 1 2 0 5 10 10").region, None);
    }

    #[test]
    fn the_example_configuration_is_the_default() {
        let example = include_str!("../../../config.example.toml");
        let table: toml::Table = example.parse().unwrap();
        let shot: ShotConfig = table["shot"].clone().try_into().unwrap();
        assert_eq!(shot, ShotConfig::default());
    }

    #[test]
    fn home_is_expanded() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(expand("~/Pictures"), home.join("Pictures"));
        assert_eq!(expand("/tmp/x"), PathBuf::from("/tmp/x"));
    }
}
