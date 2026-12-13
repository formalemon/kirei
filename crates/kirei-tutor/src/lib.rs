//! `kirei-tutor`: learn Vim's motions by catching butterflies.
//!
//! Each lesson teaches a few motions, and puts butterflies in a little
//! editor for you to land on, in as few keys as you can. Every motion moves
//! as it does in Neovim, with your settings; the fewest keys to each
//! butterfly is worked out, and shown once it's caught.

#![cfg_attr(test, allow(clippy::unwrap_used))]

mod app;
pub mod lessons;
mod progress;
mod puss;
pub mod round;
pub mod solve;
pub mod vim;

use std::process::ExitCode;

use kirei_core::Context;

use crate::lessons::LESSONS;

const HELP: &str = "\
kirei-tutor — learn Vim's motions by catching butterflies

Usage: kirei-tutor [LESSON]

LESSON opens on one lesson, by number or name: 1 to 11, or hjkl, counts,
words, big-words, line, find, far, paragraphs, brackets, search, everything.

In the window: the motions move the cursor; land on the butterfly to catch
it. Tab shows a way there; Ctrl+N and Ctrl+P go between lessons; :q quits.

Options:
  -h, --help       Print this help
  -V, --version    Print the version
";

/// Run this part, reading its arguments from the command line.
pub fn main() -> ExitCode {
    let mut lesson = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("kirei-tutor {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            word => {
                let found = word
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .filter(|i| *i < LESSONS.len())
                    .or_else(|| LESSONS.iter().position(|l| l.id == word));
                match found {
                    Some(index) => lesson = Some(index),
                    None => {
                        eprintln!("kirei-tutor: no lesson called {word}\nTry 'kirei-tutor --help'.");
                        return ExitCode::from(2);
                    }
                }
            }
        }
    }
    let ctx = Context::load();
    ctx.report_warnings("kirei-tutor");
    let appearance = ctx.config.appearance.clone();
    let progress = progress::Progress::load(&ctx.paths);
    match kirei_ui::run(app::Tutor::new(ctx, progress, lesson), &appearance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("kirei-tutor: {err}");
            ExitCode::FAILURE
        }
    }
}
