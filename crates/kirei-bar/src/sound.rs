//! The output's volume and the microphone, for the status island.
//!
//! A background thread follows the sound server and reports what it hears
//! whenever that changes: the output's level (what the island shows as it
//! turns), and whether anyone is listening
//! to the microphone. Without a sound server the island simply has none of
//! it.

use std::{thread, time::Duration};

use kirei_sys::audio::Mixer;

/// The output's volume in percent, and whether it is muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub volume: u8,
    pub muted: bool,
}

/// The microphone, as far as the island cares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mic {
    /// Some application is listening to it.
    pub listened: bool,
    pub muted: bool,
    /// Its level, in percent.
    pub volume: u8,
}

/// Everything the sound server says that the bar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    /// The output's level (`None`: no output).
    pub output: Option<Level>,
    pub mic: Mic,
}

/// Follow the sound server on a background thread, calling `on_change`
/// with what it hears each time that changes. Keeps trying if the sound
/// server is not up yet, or goes away; stops when `on_change` returns
/// `false`.
pub fn watch(mut on_change: impl FnMut(Heard) -> bool + Send + 'static) {
    let spawned = thread::Builder::new()
        .name("kirei-sound".to_owned())
        .spawn(move || {
            let mut last = None;
            let mut report = |heard: Heard| {
                if last == Some(heard) {
                    return true;
                }
                last = Some(heard);
                on_change(heard)
            };
            loop {
                if let Ok(mixer) = Mixer::connect() {
                    let level = || {
                        let Ok(sound) = mixer.state() else {
                            return Heard::default();
                        };
                        Heard {
                            output: sound.output.map(|output| Level {
                                volume: output.volume,
                                muted: output.muted,
                            }),
                            mic: sound.input.map_or(Mic::default(), |input| Mic {
                                listened: !sound.recording.is_empty(),
                                muted: input.muted,
                                volume: input.volume,
                            }),
                        }
                    };
                    let mut listening = report(level());
                    if listening {
                        // Returns when the listener is gone or the server is.
                        let _ = mixer.watch(|| {
                            listening = report(level());
                            listening
                        });
                    }
                    if !listening {
                        return;
                    }
                }
                if !report(Heard::default()) {
                    return;
                }
                thread::sleep(Duration::from_secs(5));
            }
        });
    if let Err(err) = spawned {
        eprintln!("kirei-bar: cannot follow the volume: {err}");
    }
}
