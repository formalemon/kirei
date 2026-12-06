//! `kirei-splash <theme>` — turn to a theme with a splash.
//!
//! A curtain of stripes in the new theme's colours sweeps across every
//! screen, over the windows and the bar. On it, kirei's stamp lands, with the
//! theme's name and its emblem: a striped sun for Vapor Sunset, a field of
//! dots and a drop of milk for Strawberry Milk. While the screen is covered
//! the theme is set (`kirei-ctl theme set`), so every part changes out of
//! sight; then the curtain pulls away to the right, and the new theme is
//! there. Clicks pass through it all along.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod splash;
mod switch;
pub mod wallpaper;
pub mod voxel;

use std::process::ExitCode;

use kirei_core::Context;

pub use splash::{LENGTH, Splash};

pub fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(id) = args.next() else {
        eprintln!("Usage: kirei-splash <theme>\n\nTurns to <theme> with a splash; `next` turns to the other of kirei's themes.");
        return ExitCode::from(2);
    };
    if id == "--workspaces" {
        // Stays running: marks each change of workspace.
        let ctx = Context::load();
        let appearance = ctx.config.appearance.clone();
        return match kirei_ui::run_screens(switch::Switch::new(ctx), &appearance) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("kirei-splash: {err}");
                ExitCode::FAILURE
            }
        };
    }
    if id == "--help" || id == "-h" {
        println!("kirei-splash <theme> — turn to <theme> with a splash");
        return ExitCode::SUCCESS;
    }
    let ctx = Context::load();
    // `next`: on to the other of kirei's themes.
    let id = if id == "next" {
        ctx.themes.next_after(&ctx.theme.id).map_or(id, |theme| theme.id.clone())
    } else {
        id
    };
    let Some(theme) = ctx.themes.get(&id).cloned() else {
        eprintln!("kirei-splash: no theme called {id}");
        return ExitCode::FAILURE;
    };
    let appearance = ctx.config.appearance.clone();
    let motion = ctx.motion.is_enabled();
    if !motion {
        // Motion turned down: the switch alone.
        return splash::set_theme(&theme.id);
    }
    match kirei_ui::run_screens(Splash::new(theme, &ctx), &appearance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            // No overlay to draw on: switch all the same.
            eprintln!("kirei-splash: {err}");
            splash::set_theme(&id)
        }
    }
}
