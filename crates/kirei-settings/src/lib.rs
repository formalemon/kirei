//! `kirei-settings`: every setting kirei has, in one window.
//!
//! What is chosen here goes to the state directory's `settings.toml`, laid
//! over `config.toml` as every part reads it, so the config file stays yours
//! and nothing here ever rewrites it. The parts watch that directory and
//! pick a change up as it is made.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod page;
mod window;

use std::process::ExitCode;

use kirei_core::Context;

const HELP: &str = "\
kirei-settings — every setting kirei has, in one window

Usage: kirei-settings [PAGE]

PAGE opens on one page: look, motion, bar, notifications, lock, night.

Options:
  -h, --help       Print this help
  -V, --version    Print the version
";

/// Run this part, reading its arguments from the command line.
pub fn main() -> ExitCode {
    let mut first = 0;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("kirei-settings {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            word => match page::PAGES.iter().position(|page| page.id == word) {
                Some(index) => first = index,
                None => {
                    eprintln!("kirei-settings: no page called {word}\nTry 'kirei-settings --help'.");
                    return ExitCode::from(2);
                }
            },
        }
    }
    let ctx = Context::load();
    ctx.report_warnings("kirei-settings");
    let appearance = ctx.config.appearance.clone();
    match kirei_ui::run(window::Settings::new(ctx, first), &appearance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kirei-settings: {err}");
            ExitCode::FAILURE
        }
    }
}
