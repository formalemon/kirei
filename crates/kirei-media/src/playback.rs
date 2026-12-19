//! One file playing: its sound heard, its pictures shown as they fall due
//! by the clock the sound keeps (or, with no sound, a clock of their own).
//! Seeking starts both again from the new point, as another speed does where
//! it is; a new size starts the pictures again. Stepped a frame at a time,
//! the pictures go on alone, and the sound joins them when it plays.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{
    Error, Media,
    clock::Shared,
    frames::{Frame, Frames, Next},
    sound::{How, Sound},
};

/// While playing with no frame in hand, look again this soon.
const POLL: Duration = Duration::from_millis(8);
/// Sound only: the timeline moves on, a few times a second.
const TICK: Duration = Duration::from_millis(250);
/// The most pictures shown in a second.
const MOST: f32 = 60.0;
/// Steps waiting for their frames, at most: a held key stops soon after.
const STEPS: u8 = 3;

/// How to play: as loud as the slider says, and as fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// `0..=1`.
    pub volume: f32,
    pub speed: f32,
    pub muted: bool,
}

impl Default for Manner {
    fn default() -> Self {
        Self {
            volume: 1.0,
            speed: 1.0,
            muted: false,
        }
    }
}

#[derive(Debug)]
pub struct Playback {
    path: PathBuf,
    media: Media,
    timing: Shared,
    sound: Option<Sound>,
    frames: Option<Frames>,
    /// The size pictures are decoded at.
    size: (u32, u32),
    /// How many of them a second.
    rate: f32,
    shown: Option<Frame>,
    next: Option<Frame>,
    /// The pictures have all been decoded.
    pictures_ended: bool,
    /// Just started or moved: the first frame shows whenever it comes.
    fresh: bool,
    /// Frames to go on by, paused, as each comes.
    steps: u8,
    /// Stepped since the sound was last started: it starts again from here.
    apart: bool,
    playing: bool,
    ended: bool,
    muted: bool,
    volume: f32,
    speed: f32,
    /// Why there's no sound, when there should be.
    trouble: Option<Error>,
}

impl Playback {
    /// `path`, which holds `media`, ready to play from its start: paused,
    /// its first frame on its way, decoded `size` pixels.
    pub fn open(path: &Path, media: Media, size: (u32, u32)) -> Self {
        Self::open_with(path, media, size, Manner::default())
    }

    /// The same, to play in this `manner`.
    pub fn open_with(path: &Path, media: Media, size: (u32, u32), manner: Manner) -> Self {
        let now = Instant::now();
        let mut playback = Self {
            path: path.to_path_buf(),
            media,
            timing: Shared::new(Duration::ZERO, 1.0, now),
            sound: None,
            frames: None,
            size,
            rate: 0.0,
            shown: None,
            next: None,
            pictures_ended: false,
            fresh: true,
            steps: 0,
            apart: false,
            playing: false,
            ended: false,
            muted: manner.muted,
            volume: manner.volume.clamp(0.0, 1.0),
            speed: manner.speed.clamp(0.25, 4.0),
            trouble: None,
        };
        playback.restart(Duration::ZERO, now);
        playback
    }

    pub fn media(&self) -> &Media {
        &self.media
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// It played to its end, and stopped there.
    pub fn has_ended(&self) -> bool {
        self.ended
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// What went wrong with the sound or the pictures, if anything did.
    pub fn trouble(&self) -> Option<&Error> {
        self.trouble.as_ref()
    }

    /// Where it is, now.
    pub fn position(&self, now: Instant) -> Duration {
        let at = self.timing.lock().clock.now(now);
        match self.media.duration {
            Some(duration) => at.min(duration),
            None => at,
        }
    }

    pub fn play(&mut self, now: Instant) {
        if self.playing {
            return;
        }
        if self.ended {
            self.ended = false;
            self.playing = true;
            self.restart(Duration::ZERO, now);
            return;
        }
        self.playing = true;
        self.steps = 0;
        if self.rate != self.wanted_rate() {
            self.start_pictures(self.position(now));
        }
        if std::mem::take(&mut self.apart) {
            self.start_sound(self.position(now), now);
            return;
        }
        match &self.sound {
            // The clock starts when the sound is heard.
            Some(sound) => sound.resume(),
            None => self.timing.lock().clock.run(true, now),
        }
    }

    pub fn pause(&mut self, now: Instant) {
        if !self.playing {
            return;
        }
        self.playing = false;
        self.timing.lock().clock.run(false, now);
        if let Some(sound) = &self.sound {
            sound.pause();
        }
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.playing {
            self.pause(now);
        } else {
            self.play(now);
        }
    }

    /// Go to `to`, playing on if it was playing.
    pub fn seek(&mut self, to: Duration, now: Instant) {
        let to = match self.media.duration {
            Some(duration) => to.min(duration.saturating_sub(Duration::from_millis(100))),
            None => to,
        };
        self.ended = false;
        self.restart(to, now);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(sound) = &self.sound {
            sound.mute(muted);
        }
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// How loud, `0..=1`.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(sound) = &self.sound {
            sound.volume(self.volume);
        }
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Play `speed` times as fast from here on, its pitch kept.
    pub fn set_speed(&mut self, speed: f32, now: Instant) {
        let speed = speed.clamp(0.25, 4.0);
        if speed == self.speed {
            return;
        }
        let at = self.position(now);
        self.speed = speed;
        if !self.ended {
            self.restart(at, now);
        }
    }

    /// Go on by one frame, or back by one; pausing, if it was playing.
    pub fn step(&mut self, forward: bool, now: Instant) {
        let Some(full) = self.full_rate() else { return };
        self.pause(now);
        let at = match &self.shown {
            // Played out, it's past the last frame: back is from that one.
            Some(shown) if self.ended => shown.at,
            _ => self.position(now),
        };
        if forward {
            if self.ended || self.frames.is_none() {
                return;
            }
            self.hold(at, now);
            if self.rate != full {
                self.start_pictures(at);
            }
            self.steps = (self.steps + 1).min(STEPS);
        } else {
            let Some(to) = frame_at(at, full).checked_sub(1) else {
                return;
            };
            self.ended = false;
            let to = time_of(to, full);
            self.hold(to, now);
            self.start_pictures(to);
        }
    }

    /// Be at `at`, the sound let go of until it plays again.
    fn hold(&mut self, at: Duration, now: Instant) {
        self.sound = None;
        self.timing = Shared::new(at, self.speed, now);
        self.apart = true;
    }

    /// How many frames a second it has, as far as they're shown.
    fn full_rate(&self) -> Option<f32> {
        let video = self.media.video.as_ref()?;
        Some(video.rate.clamp(1.0, MOST))
    }

    /// How many to decode: all of them, but for those that would go by too
    /// fast to be shown.
    fn wanted_rate(&self) -> f32 {
        let full = self.full_rate().unwrap_or(0.0);
        if self.playing {
            full.min(MOST / self.speed)
        } else {
            full
        }
    }

    /// Decode the pictures `size` pixels from here on.
    pub fn set_size(&mut self, size: (u32, u32), now: Instant) {
        if size == self.size || size.0 < 2 || size.1 < 2 {
            return;
        }
        self.size = size;
        let at = self.position(now);
        self.start_pictures(at);
    }

    /// The size pictures are decoded at.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Bring the pictures up to `now`, and say which to show.
    pub fn frame(&mut self, now: Instant) -> Option<&Frame> {
        let at = self.position(now);
        if let Some(frames) = &self.frames {
            loop {
                if self.next.is_none() {
                    match frames.next() {
                        Next::Frame(frame) => self.next = Some(frame),
                        Next::Waiting => break,
                        Next::Ended => {
                            self.pictures_ended = true;
                            self.steps = 0;
                            break;
                        }
                    }
                }
                let due = self
                    .next
                    .as_ref()
                    .is_some_and(|next| self.fresh || self.steps > 0 || next.at <= at);
                if !due {
                    break;
                }
                if !std::mem::take(&mut self.fresh)
                    && self.steps > 0
                    && let Some(next) = &self.next
                {
                    self.steps -= 1;
                    self.timing.lock().clock.set(next.at, now);
                }
                if let Some(old) = std::mem::replace(&mut self.shown, self.next.take()) {
                    frames.recycle(old);
                }
            }
        }
        self.check_end(now);
        self.shown.as_ref()
    }

    /// How long until something changes on its own: the next frame due,
    /// or the timeline moving on. `None` when nothing will.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        let waiting =
            (self.fresh || self.steps > 0) && self.frames.is_some() && !self.pictures_ended;
        if !self.playing {
            return waiting.then_some(POLL);
        }
        if self.frames.is_none() {
            return Some(TICK);
        }
        let at = self.position(now);
        match &self.next {
            Some(next) => Some(
                next.at
                    .saturating_sub(at)
                    .div_f32(self.speed)
                    .max(Duration::from_millis(1)),
            ),
            None if self.pictures_ended => Some(TICK),
            None => Some(POLL),
        }
    }

    fn check_end(&mut self, now: Instant) {
        if !self.playing {
            return;
        }
        let (sound_ended, sound_lost) = {
            let timing = self.timing.lock();
            (timing.sound_ended, timing.sound_lost)
        };
        let sound_done = self.sound.is_none() || sound_ended || sound_lost;
        let pictures_done = self.frames.is_none() || (self.pictures_ended && self.next.is_none());
        let past = self.media.duration.is_some_and(|duration| {
            self.timing.lock().clock.now(now) >= duration + Duration::from_secs(1)
        });
        // With the sound lost, the pictures (or the length) say when.
        let done = if self.sound.is_some() && !sound_lost {
            sound_done && pictures_done
        } else {
            pictures_done && (self.frames.is_some() || past)
        };
        if done || past {
            self.playing = false;
            self.ended = true;
            {
                let mut timing = self.timing.lock();
                timing.clock.run(false, now);
                if let Some(duration) = self.media.duration {
                    timing.clock.set(duration, now);
                }
            }
            // Played out: let go of the decoders and the sound's stream.
            // The last frame stays on show.
            self.sound = None;
            self.frames = None;
        }
    }

    /// Start the sound and the pictures again from `at`.
    fn restart(&mut self, at: Duration, now: Instant) {
        self.apart = false;
        self.steps = 0;
        self.start_sound(at, now);
        self.start_pictures(at);
    }

    fn start_sound(&mut self, at: Duration, now: Instant) {
        // The old one stops before the new one starts.
        self.sound = None;
        self.timing = Shared::new(at, self.speed, now);
        if self.media.audio.is_some() {
            let how = How {
                playing: self.playing,
                muted: self.muted,
                volume: self.volume,
                speed: self.speed,
                video: self.media.video.is_some(),
            };
            match Sound::start(&self.path, at, how, self.timing.clone()) {
                Ok(sound) => self.sound = Some(sound),
                Err(err) => self.trouble = Some(err),
            }
        }
        if self.sound.is_none() && self.playing {
            self.timing.lock().clock.run(true, now);
        }
    }

    fn start_pictures(&mut self, at: Duration) {
        self.frames = None;
        self.next = None;
        self.pictures_ended = false;
        let Some(full) = self.full_rate() else {
            return;
        };
        self.fresh = true;
        self.rate = self.wanted_rate();
        let from = time_of(frame_at(at, self.rate), self.rate);
        let pace = (self.rate, self.rate < full);
        match Frames::start(&self.path, from, self.size, pace) {
            Ok(frames) => self.frames = Some(frames),
            Err(err) => self.trouble = Some(err),
        }
    }
}

/// Which frame is on show at `at`, counted from the first. A time written
/// down a little short of a frame's own is that frame's.
fn frame_at(at: Duration, rate: f32) -> u64 {
    (at.as_secs_f64() * f64::from(rate) + 0.25) as u64
}

fn time_of(frame: u64, rate: f32) -> Duration {
    Duration::from_secs_f64(frame as f64 / f64::from(rate))
}

/// The size to decode a `width × height` video at to fill `area` (output
/// pixels) without spilling: its own shape, never larger than itself.
pub fn fit(width: u32, height: u32, area: (u32, u32)) -> (u32, u32) {
    let scale = (area.0 as f32 / width.max(1) as f32)
        .min(area.1 as f32 / height.max(1) as f32)
        .min(1.0);
    let even = |side: f32| ((side.round() as u32) & !1).max(2);
    (even(width as f32 * scale), even(height as f32 * scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_without_spilling_or_growing() {
        assert_eq!(fit(1920, 1080, (960, 1000)), (960, 540));
        assert_eq!(fit(1080, 1920, (1000, 960)), (540, 960));
        assert_eq!(fit(640, 360, (1920, 1080)), (640, 360));
    }
}
