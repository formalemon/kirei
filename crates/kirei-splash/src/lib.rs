//! `kirei-splash <theme>` — turn to a theme like a page.
//!
//! The screen as it is pulls back into a print, lifts away, and the new
//! theme's wallpaper rises in its place and comes forward until it is the
//! screen (`turn`); behind it the theme is set (`kirei-ctl theme set`), so
//! every part changes out of sight. `next` and `prev` turn to the theme
//! after or before this one (Mod+Shift+L and H). Clicks pass through.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod cat;
pub mod print;
mod turn;
pub mod wallpaper;
pub mod voxel;

use std::process::{Command, ExitCode};

use kirei_core::Context;

pub use turn::{Turn, Way};

pub fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(id) = args.next() else {
        eprintln!("Usage: kirei-splash <theme>\n\nTurns to <theme> like a page; `next` and `prev` turn to the theme after or before this one.");
        return ExitCode::from(2);
    };
    if id == "--help" || id == "-h" {
        println!("kirei-splash <theme> — turn to <theme> like a page");
        return ExitCode::SUCCESS;
    }
    let mut ctx = Context::load();
    let offered: Vec<String> = ctx.themes.offered().iter().map(|theme| theme.id.clone()).collect();
    let here = offered.iter().position(|offered| *offered == ctx.theme.id);
    // `next` and `prev`: on to the theme after this one, or back to the
    // one before, round again at either end.
    let (id, way) = match id.as_str() {
        "next" => (ctx.themes.next_after(&ctx.theme.id).map_or(id, |theme| theme.id.clone()), Way::Next),
        "prev" | "previous" => {
            let n = offered.len().max(1);
            let back = here.map_or(0, |at| (at + n - 1) % n);
            (offered.get(back).cloned().unwrap_or(id), Way::Back)
        }
        _ => {
            // Named: forwards if it comes after this one.
            let there = offered.iter().position(|offered| *offered == id);
            let way = match (here, there) {
                (Some(here), Some(there)) if there < here => Way::Back,
                _ => Way::Next,
            };
            (id, way)
        }
    };
    if id == ctx.theme.id {
        return ExitCode::SUCCESS;
    }
    let Some(theme) = ctx.themes.get(&id).cloned() else {
        eprintln!("kirei-splash: no theme called {id}");
        return ExitCode::FAILURE;
    };
    let appearance = ctx.config.appearance.clone();
    let motion = ctx.motion.is_enabled();
    if !motion {
        // Motion turned down: the switch alone.
        return set_theme(&theme.id);
    }
    let mut turn = Turn::new(&mut ctx, theme, way);
    turn.freeze();
    match kirei_ui::run_screens(turn, &appearance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            // No overlay to draw on: switch all the same.
            eprintln!("kirei-splash: {err}");
            set_theme(&id)
        }
    }
}

/// Set the theme everywhere, the same as `kirei-ctl theme set`.
pub(crate) fn set_theme(id: &str) -> ExitCode {
    let ctl = kirei_core::exe::companion("kirei-ctl");
    match Command::new(ctl).args(["theme", "set", id]).status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("kirei-splash: cannot run kirei-ctl: {err}");
            ExitCode::FAILURE
        }
    }
}
