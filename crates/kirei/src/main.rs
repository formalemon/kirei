//! `kirei`: the whole desktop, one program.
//!
//! Every part is a subcommand: `kirei bar`, `kirei play`, `kirei ctl theme
//! set strawberry-milk`. A part still runs as a process of its own, named
//! after it (`kirei-bar`), so one part failing never takes another down,
//! and `ps` says which is which.
//!
//! A part is told apart by the name it was started as: `kirei-bar` runs the
//! bar. `kirei bar` starts itself again under that name, which is also how
//! a part that starts a copy of itself (the lock screen from its watcher)
//! reaches the same part.

use std::{
    env,
    ffi::OsString,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, ExitCode},
};

/// Every part, as `kirei <part>` names it, and what it is.
const PARTS: &[(&str, &str)] = &[
    ("auth", "polkit agent: asks for your password"),
    ("bar", "the bar"),
    ("boot", "the boot menu's pictures"),
    ("clip", "clipboard history"),
    ("ctl", "control centre, theme, volume and brightness"),
    ("dusk", "warmer screen after sunset"),
    ("files", "file manager"),
    ("greet", "login screen"),
    ("keyring", "secret store"),
    ("launch", "launcher"),
    ("listen", "music"),
    ("lock", "lock screen"),
    ("notify", "notifications"),
    ("play", "what's playing"),
    ("power", "power menu"),
    ("settings", "every setting, in one window"),
    ("shot", "screenshots and screen recordings"),
    ("splash", "turn to a theme, with a splash"),
    ("tutor", "learn Vim's motions"),
    ("view", "photos and videos"),
    ("wall", "wallpaper"),
];

fn usage() -> String {
    let mut text = String::from("kirei: a desktop for niri\n\nUsage: kirei <part> [options]\n\nParts:\n");
    for (name, about) in PARTS {
        text.push_str(&format!("  {name:<9} {about}\n"));
    }
    text.push_str("\nkirei <part> --help says more about each.\n");
    text
}

fn run(part: &str) -> Option<ExitCode> {
    Some(match part {
        "auth" => kirei_auth::main(),
        "bar" => kirei_bar::main(),
        "boot" => kirei_boot::main(),
        "clip" => kirei_clip::main(),
        "ctl" => kirei_ctl::main(),
        "dusk" => kirei_dusk::main(),
        "files" => kirei_files::main(),
        "greet" => kirei_greet::main(),
        "keyring" => kirei_keyring::main(),
        "launch" => kirei_launch::main(),
        "listen" => kirei_listen::main(),
        "lock" => kirei_lock::main(),
        "notify" => kirei_notify::main(),
        "play" => kirei_play::main(),
        "power" => kirei_power::main(),
        "settings" => kirei_settings::main(),
        "shot" => kirei_shot::main(),
        "splash" => kirei_splash::main(),
        "tutor" => kirei_tutor::main(),
        "view" => kirei_view::main(),
        "wall" => kirei_wall::main(),
        _ => return None,
    })
}

fn main() -> ExitCode {
    let mut args = env::args_os();
    let started_as = args
        .next()
        .and_then(|arg0| Some(Path::new(&arg0).file_name()?.to_string_lossy().into_owned()))
        .unwrap_or_default();

    // Started as a part: run it.
    if let Some(part) = started_as.strip_prefix("kirei-") {
        return run(part).unwrap_or_else(|| {
            eprintln!("kirei: no part called {part}");
            ExitCode::from(2)
        });
    }

    // `kirei <part> …`: become `kirei-<part> …`.
    let Some(part) = args.next() else {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    };
    let part = part.to_string_lossy().into_owned();
    match part.as_str() {
        "-h" | "--help" | "help" => {
            print!("{}", usage());
            return ExitCode::SUCCESS;
        }
        "-V" | "--version" => {
            println!("kirei {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    if !PARTS.iter().any(|(name, _)| *name == part) {
        eprint!("kirei: no part called {part}\n\n{}", usage());
        return ExitCode::from(2);
    }
    let rest: Vec<OsString> = args.collect();
    let err = Command::new("/proc/self/exe")
        .arg0(format!("kirei-{part}"))
        .args(rest)
        .exec();
    eprintln!("kirei: cannot start {part}: {err}");
    ExitCode::FAILURE
}
