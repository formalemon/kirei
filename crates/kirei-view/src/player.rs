//! How videos play: how loud, how fast, how far a skip goes, and whether
//! they go round again. Chosen on the panel, the controls, or by the keys,
//! and kept in `viewer.toml` in the state directory for every video after.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use kirei_core::disk;
use serde::{Deserialize, Serialize};

use crate::{style::Row, viewer::Viewer};

/// File name inside the state directory.
pub const FILE: &str = "viewer.toml";
/// One step of the volume, by key or by a wheel's notch.
pub const LOUDER: f32 = 0.05;
/// A change waits this long for the next before it's written: a slider
/// dragged, or a wheel turned, is one change.
pub const SETTLE: Duration = Duration::from_millis(600);

const SPEEDS: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const SKIPS: [u32; 6] = [1, 3, 5, 10, 15, 30];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// `0..=1`.
    pub volume: f32,
    pub speed: f32,
    /// How far a skip goes, in seconds.
    pub skip: u32,
    /// At its end, from the start again.
    pub repeat: bool,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            volume: 1.0,
            speed: 1.0,
            skip: 5,
            repeat: false,
        }
    }
}

impl Player {
    /// What's in `path`; as usual if it's missing or doesn't read.
    pub fn load(path: &Path) -> Self {
        let read: Self = fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        let within = |value: f32, low: f32, high: f32| {
            if value.is_finite() { value.clamp(low, high) } else { 1.0 }
        };
        Self {
            volume: within(read.volume, 0.0, 1.0),
            speed: within(read.speed, 0.25, 4.0),
            skip: read.skip.clamp(1, 600),
            ..read
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let text = format!("# Written by kirei-view's player settings.\n{text}");
        disk::write_atomic(path, text.as_bytes(), disk::SHARED)
    }

    /// Which of `row`'s options it has; none if it's something between.
    pub fn chosen(&self, row: Row) -> Option<usize> {
        match row {
            Row::Speed => SPEEDS.iter().position(|one| (one - self.speed).abs() < 0.005),
            Row::Skip => SKIPS.iter().position(|one| *one == self.skip),
            Row::Repeat => Some(usize::from(self.repeat)),
            _ => None,
        }
    }

    /// Take `row`'s option at `index`.
    pub fn choose(&mut self, row: Row, index: usize) {
        match row {
            Row::Speed => self.speed = SPEEDS[index],
            Row::Skip => self.skip = SKIPS[index],
            Row::Repeat => self.repeat = index == 1,
            _ => {}
        }
    }

    /// The option one along `row`, stopping at the ends; from one written
    /// by hand between them, the nearest that way.
    pub fn step(&mut self, row: Row, forward: bool) {
        let next = |all: &[f32], now: f32| {
            if forward {
                all.iter().position(|one| *one > now + 0.005).unwrap_or(all.len() - 1)
            } else {
                all.iter().rposition(|one| *one < now - 0.005).unwrap_or(0)
            }
        };
        let to = match row {
            Row::Speed => next(&SPEEDS, self.speed),
            Row::Skip => next(&SKIPS.map(|one| one as f32), self.skip as f32),
            _ => usize::from(forward),
        };
        self.choose(row, to);
    }

    /// The speed in words: `1×`, `1.25×`.
    pub fn speed_word(&self) -> String {
        format!("{}×", (self.speed * 100.0).round() / 100.0)
    }
}

impl Viewer {
    fn player_file(&self) -> PathBuf {
        self.ctx.paths.state_dir.join(FILE)
    }

    /// The settings changed: the video takes them up, and they're written
    /// once they've settled.
    pub(crate) fn player_changed(&mut self) {
        let now = Instant::now();
        if let Some(video) = &mut self.video {
            video.playback.set_volume(self.player.volume);
            video.playback.set_muted(self.muted);
            video.set_speed(self.player.speed, now);
        }
        self.unsaved = Some(now);
    }

    /// Write the settings, if they've changed since they were.
    pub(crate) fn save_player(&mut self) {
        if self.unsaved.take().is_some()
            && let Err(err) = self.player.save(&self.player_file())
        {
            self.note(format!("Can't keep the player's settings: {err}"));
        }
    }

    /// How loud, `0..=1`, to the percent; turned up, a muted one is heard.
    pub(crate) fn set_volume(&mut self, volume: f32) {
        self.player.volume = (volume.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        self.muted = false;
        self.player_changed();
        self.note(format!("Volume {:.0}%", self.player.volume * 100.0));
    }

    pub(crate) fn nudge_volume(&mut self, louder: bool) {
        let by = if louder { LOUDER } else { -LOUDER };
        self.set_volume(self.player.volume + by);
    }

    pub(crate) fn toggle_mute(&mut self) {
        if self.video.is_none() {
            return;
        }
        // Turned all the way down: "on" has to be heard.
        if self.player.volume <= 0.0 {
            self.set_volume(0.5);
            return;
        }
        self.muted = !self.muted;
        if let Some(video) = &mut self.video {
            video.playback.set_muted(self.muted);
        }
        self.note(if self.muted { "Sound off" } else { "Sound on" });
    }

    pub(crate) fn nudge_speed(&mut self, faster: bool) {
        self.player.step(Row::Speed, faster);
        self.player_changed();
        self.note(format!("Speed {}", self.player.speed_word()));
    }

    /// On, or back, by as far as a skip goes.
    pub(crate) fn skip(&mut self, forward: bool) {
        let by = Duration::from_secs(self.player.skip.into());
        if let Some(video) = &mut self.video {
            video.seek_by(by, forward, Instant::now());
        }
    }

    /// On, or back, by one frame, paused.
    pub(crate) fn step_frame(&mut self, forward: bool) {
        if let Some(video) = &mut self.video {
            video.step(forward, Instant::now());
        }
    }
}

/// Closed within a moment of the last change, it's kept all the same.
impl Drop for Viewer {
    fn drop(&mut self) {
        if self.unsaved.is_some() {
            let _ = self.player.save(&self.player_file());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_chosen_and_survives_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("kirei-view-player-{}", std::process::id()));
        let path = dir.join(FILE);
        assert_eq!(Player::load(&path), Player::default(), "nothing there yet");
        let player = Player {
            volume: 0.35,
            speed: 1.5,
            skip: 10,
            repeat: true,
        };
        player.save(&path).unwrap();
        assert_eq!(Player::load(&path), player);
        fs::write(&path, "volume = 9.0\nspeed = nan\nskip = 0\n").unwrap();
        let read = Player::load(&path);
        assert_eq!((read.volume, read.speed, read.skip), (1.0, 1.0, 1));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn steps_from_one_written_by_hand_to_the_nearest() {
        let mut player = Player {
            speed: 1.1,
            skip: 7,
            ..Player::default()
        };
        player.step(Row::Speed, false);
        player.step(Row::Skip, true);
        assert_eq!((player.speed, player.skip), (1.0, 10));
        for _ in 0..9 {
            player.step(Row::Speed, true);
        }
        assert_eq!((player.speed, player.speed_word().as_str()), (2.0, "2×"));
        player.choose(Row::Speed, 4);
        assert_eq!(player.speed_word(), "1.25×");
    }
}
