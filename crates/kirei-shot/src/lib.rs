//! `kirei-shot`: screenshots and screen recordings.
//!
//! The screen is held still and quietened; what is dragged over comes back
//! to life. Take it as a shot — developed into a print that is carried off
//! to the notification that says where it went, and on the clipboard — or
//! roll film on it: the seconds counted in, its corners marked, the time
//! it has run on the bar, its sound silenced at will, and an MP4 when
//! it's stopped.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod config;
mod copy;
mod film;
mod pick;
mod region;
mod save;

use std::{path::PathBuf, process::ExitCode};

use kirei_core::{Context, ipc};

use crate::{config::ShotConfig, film::Plan, pick::Mode};

/// The name the picker listens by, and holds its lock as.
pub(crate) const PICKER: &str = "kirei-shot";

const HELP: &str = "\
kirei-shot — screenshots and screen recordings

Usage: kirei-shot [COMMAND]

Commands:
  (none), shot  Hold the screen still and choose what to take
  film          The same, set to record; while recording, stops it
  screen        Take the whole screen with the focus, at once
  window        Take the window with the focus (niri's own shot of it)
  stop          Stop the recording
  mute          Silence the recording's sound, or bring it back
  status        Say whether a recording is rolling

Options:
  --delay SECONDS   Wait this long before holding the screen still
  -h, --help        Print this help
  -V, --version     Print the version

In the picker:
  drag                  choose a region; drag inside to move it, or by
                        a corner to change it
  click                 the whole screen
  Enter, Space, or a double click inside      take it
  Tab                   shot or film       s / f   shot / film
  m                     film with the sound the machine plays, or not
  a                     the whole screen
  arrows                move the region a pixel (Shift: ten);
                        with Ctrl, change its size
  Esc, right click      leave

A shot is a PNG in ~/Pictures/Screenshots, and on the clipboard. Film is
an MP4 in ~/Videos/Recordings (ffmpeg makes it), counted in from 3; the
bar shows how long it has run, stops it when clicked, and silences its
sound (or brings it back) on the other button, as `kirei-shot mute` does.

Configuration is optional: the [shot] table of ~/.config/kirei/config.toml.
  pictures  = \"~/Pictures/Screenshots\"
  videos    = \"~/Videos/Recordings\"
  fps       = 60       frames a second
  countdown = 3        seconds before film rolls; 0 rolls at once
  quality   = 20       x264's constant rate: lower is better, and bigger
";

/// Run this tool, reading its arguments from the command line.
pub fn main() -> ExitCode {
    kirei_core::exe::restore_name();
    let result = match parse(lexopt::Parser::from_env()) {
        Ok(Some(command)) => run(command),
        Ok(None) => return ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("kirei-shot: {message}\nTry 'kirei-shot --help'.");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kirei-shot: {err}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Command {
    /// The picker, after this many seconds.
    Pick(Mode, f32),
    Screen(f32),
    Window,
    Stop,
    Mute,
    Status,
    /// Serve a picture on the clipboard (started by a shot).
    Hold(PathBuf),
    /// Record (started by the picker).
    Roll(Plan),
}

fn parse(mut parser: lexopt::Parser) -> Result<Option<Command>, String> {
    use lexopt::prelude::*;

    let mut command = None;
    let mut plan = Plan::default();
    let mut delay = 0.0f32;
    let mut rest = Vec::new();
    loop {
        match parser.next().map_err(|err| err.to_string())? {
            None => break,
            Some(Short('h') | Long("help")) => {
                print!("{HELP}");
                return Ok(None);
            }
            Some(Short('V') | Long("version")) => {
                println!("kirei-shot {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            Some(Long("output")) => plan.output = Some(parser.value().map_err(|e| e.to_string())?.string().map_err(|e| e.to_string())?),
            Some(Long("region")) => {
                let text = parser.value().map_err(|e| e.to_string())?.string().map_err(|e| e.to_string())?;
                plan.region = Some(film::parse_region(&text).ok_or_else(|| format!("not a region: {text} (X,Y,W,H)"))?);
            }
            Some(Long("sound")) => plan.sound = true,
            Some(Long("delay")) => {
                let text = parser.value().map_err(|e| e.to_string())?.string().map_err(|e| e.to_string())?;
                delay = text
                    .parse::<f32>()
                    .ok()
                    .filter(|delay| (0.0..=600.0).contains(delay))
                    .ok_or_else(|| format!("not a delay in seconds: {text}"))?;
            }
            Some(Value(word)) if command.is_none() => {
                let word = word.string().map_err(|err| err.to_string())?;
                command = Some(word);
            }
            Some(Value(word)) => rest.push(PathBuf::from(word)),
            Some(arg) => return Err(arg.unexpected().to_string()),
        }
    }
    Ok(Some(match command.as_deref() {
        None | Some("shot" | "pick") => Command::Pick(Mode::Shot, delay),
        Some("film" | "record") => Command::Pick(Mode::Film, delay),
        Some("screen") => Command::Screen(delay),
        Some("window") => Command::Window,
        Some("stop") => Command::Stop,
        Some("mute") => Command::Mute,
        Some("status") => Command::Status,
        Some("hold") => Command::Hold(rest.pop().ok_or("hold what?")?),
        Some("roll") => Command::Roll(plan),
        Some(other) => return Err(format!("unknown command `{other}`")),
    }))
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Pick(mode, delay) => pick(mode, delay),
        Command::Screen(delay) => {
            wait(delay);
            screen()
        }
        Command::Window => window(),
        Command::Stop => {
            film::stop();
            Ok(())
        }
        Command::Mute => {
            film::mute();
            Ok(())
        }
        Command::Status => {
            println!("{}", if film::is_rolling() { "rolling" } else { "still" });
            Ok(())
        }
        Command::Hold(path) => save::serve(&path),
        Command::Roll(plan) => film::roll(plan),
    }
}

/// Wait `seconds` before looking at the screen.
fn wait(seconds: f32) {
    if seconds > 0.0 {
        std::thread::sleep(std::time::Duration::from_secs_f32(seconds));
    }
}

/// The picker, on the screen with the focus, after `delay` seconds.
fn pick(mode: Mode, delay: f32) -> Result<(), String> {
    // Film while film rolls: that's the end of it.
    if mode == Mode::Film && film::stop() {
        return Ok(());
    }
    wait(delay);
    let _only = match ipc::only(PICKER) {
        ipc::Only::Mine(guard) => guard,
        ipc::Only::Taken => {
            ipc::tell(PICKER, "close");
            return Ok(());
        }
    };
    let mut ctx = Context::load();
    let config: ShotConfig = ctx.section("shot");
    ctx.report_warnings("kirei-shot");
    let screen = kirei_ui::emerge::focused_output();
    // The screen as it is, before anything of ours is on it.
    let stills = kirei_ui::still::stills();
    let still = stills
        .iter()
        .find(|still| still.name.is_some() && still.name == screen)
        .or(stills.first())
        .cloned();
    let appearance = ctx.config.appearance.clone();
    let picker = pick::Picker::new(ctx, config, mode, screen, still);
    let outcome = picker.outcome();
    kirei_ui::run(picker, &appearance).map_err(|err| err.to_string())?;
    let outcome = std::mem::take(&mut *outcome.lock().map_err(|_| "the picker failed")?);
    if let Some(problem) = outcome.problem {
        let _ = kirei_sys::notify::send(save::APP, "No screenshot", &problem);
        return Err(problem);
    }
    if let Some(plan) = outcome.roll {
        // The recorder goes on alone, out of the way of whoever ran this.
        use std::os::unix::process::CommandExt;
        kirei_core::exe::again()
            .args(plan.args())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|err| format!("cannot start recording: {err}"))?;
    }
    Ok(())
}

/// The whole screen with the focus, at once.
fn screen() -> Result<(), String> {
    let mut ctx = Context::load();
    let config: ShotConfig = ctx.section("shot");
    let screen = kirei_ui::emerge::focused_output();
    let stills = kirei_ui::still::stills();
    let still = stills
        .iter()
        .find(|still| still.name.is_some() && still.name == screen)
        .or(stills.first())
        .ok_or("the screen could not be read")?;
    let path = save::write(&config.pictures_dir(), still.width, still.height, &still.rgba)?;
    save::announce(&path, still.width, still.height);
    println!("{}", path.display());
    Ok(())
}

/// The window with the focus, as niri takes it: the window alone, whatever
/// is over it, into the pictures folder and onto the clipboard.
fn window() -> Result<(), String> {
    use niri_ipc::{Action, Request, Response, socket::Socket};

    let mut ctx = Context::load();
    let config: ShotConfig = ctx.section("shot");
    let dir = config.pictures_dir();
    std::fs::create_dir_all(&dir).map_err(|err| format!("cannot make {}: {err}", dir.display()))?;
    let path = save::name_for(&dir, "Screenshot", "png");
    let reply = Socket::connect()
        .and_then(|mut socket| {
            socket.send(Request::Action(Action::ScreenshotWindow {
                id: None,
                write_to_disk: true,
                show_pointer: false,
                path: Some(path.display().to_string()),
            }))
        })
        .map_err(|err| format!("cannot reach niri: {err}"))?;
    match reply {
        Ok(Response::Handled) => Ok(()),
        Ok(other) => Err(format!("unexpected reply from niri: {other:?}")),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &[&str]) -> Result<Option<Command>, String> {
        parse(lexopt::Parser::from_args(words.iter().copied()))
    }

    #[test]
    fn commands_are_read() {
        assert_eq!(parse_words(&[]), Ok(Some(Command::Pick(Mode::Shot, 0.0))));
        assert_eq!(parse_words(&["film"]), Ok(Some(Command::Pick(Mode::Film, 0.0))));
        assert_eq!(parse_words(&["--delay", "5", "screen"]), Ok(Some(Command::Screen(5.0))));
        assert!(parse_words(&["--delay", "soon"]).is_err());
        assert_eq!(parse_words(&["stop"]), Ok(Some(Command::Stop)));
        assert_eq!(
            parse_words(&["roll", "--output", "eDP-1", "--region", "1,2,30,40", "--sound"]),
            Ok(Some(Command::Roll(Plan {
                output: Some("eDP-1".to_owned()),
                region: Some([1, 2, 30, 40]),
                sound: true,
            })))
        );
        assert!(parse_words(&["juggle"]).is_err());
        assert!(parse_words(&["roll", "--region", "nope"]).is_err());
    }

    #[test]
    fn a_plan_reads_back_as_itself() {
        let plan = Plan {
            output: Some("HDMI-A-1".to_owned()),
            region: Some([5, 6, 70, 80]),
            sound: false,
        };
        let args = plan.args();
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_eq!(parse_words(&words), Ok(Some(Command::Roll(plan))));
    }
}
