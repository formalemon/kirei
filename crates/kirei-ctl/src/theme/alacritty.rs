//! Alacritty as a theme target: the palette as a file of Alacritty colours.
//!
//! Alacritty reloads its config, and every file that config imports, as soon
//! as one changes. So theming it is one generated file in kirei's state
//! directory and one import in `alacritty.toml`:
//!
//! ```toml
//! [general]
//! import = ["~/.local/state/kirei/alacritty.toml"]
//! ```
//!
//! Alacritty's own config wins over what it imports, so colours a person
//! sets there stay theirs. With `terminal_opacity` under `[appearance]`
//! the file carries the window's opacity too, made right for the theme. An import that did not exist when a terminal
//! started is not watched: terminals opened before the first `theme set`
//! pick the colours up when next started.

use std::{fs, path::PathBuf};

use kirei_core::Palette;

use super::{Job, Outcome, files, mentions};

/// Name of the generated file inside the state directory.
const FILE: &str = "alacritty.toml";

/// How much more of what's behind a light theme lets through. The same few
/// percent of a picture that shows plainly through a dark background all
/// but vanishes into a pale one: measured as the spread of lightness (CIE
/// L*) through Rosé Pine's Moon and Dawn over a busy wallpaper, Dawn shows
/// about three quarters as much. Letting 1.4 times as much through evens
/// it out: 0.95 in a dark theme reads as 0.93 does in a light one.
const LIGHT_SEE_THROUGH: f32 = 1.4;

/// The window's opacity in `job`'s theme, or `None` to leave it alone.
fn opacity(job: &Job<'_>) -> Option<f32> {
    let asked = job.ctx.config.appearance.terminal_opacity.clamp(0.0, 1.0);
    if asked >= 1.0 {
        return None;
    }
    let through = 1.0 - asked;
    let through = if job.theme.is_dark() {
        through
    } else {
        (through * LIGHT_SEE_THROUGH).min(1.0)
    };
    Some(((1.0 - through) * 100.0).round() / 100.0)
}

pub fn apply(job: &Job<'_>) -> Result<Outcome, String> {
    let file = job.generate(FILE, &render(job))?;
    let host = job.host;
    let dir = host.config.join("alacritty");
    // Where Alacritty looks for its config, first found first used.
    let configs = [
        dir.join("alacritty.toml"),
        host.config.join("alacritty.toml"),
        host.home.join(".alacritty.toml"),
    ];
    let config = configs.iter().find(|path| path.is_file());
    if config.is_none() && !dir.is_dir() && !host.has_program("alacritty") {
        return Ok(Outcome::absent("not installed"));
    }

    // An import may sit in a file that is itself imported.
    let mut candidates: Vec<PathBuf> = files(&dir, &["toml"], 0);
    candidates.extend(configs.iter().skip(1).cloned());
    if mentions(&candidates, "#", &format!("kirei/{FILE}")) {
        return Ok(Outcome::done("colours updated"));
    }

    let import = format!("import = [\"{}\"]", host.tilde(&file));
    let config = config.unwrap_or(&configs[0]);
    // A second `[general]` table would be an error: name the one there is.
    let has_general = fs::read_to_string(config)
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "[general]"));
    Ok(if has_general {
        Outcome::done("colours written").step(
            format!(
                "to use them, add under [general] in {}:",
                host.tilde(config)
            ),
            [import],
        )
    } else {
        Outcome::done("colours written").step(
            format!("to use them, add to {}:", host.tilde(config)),
            ["[general]".to_owned(), import],
        )
    })
}

/// The palette as Alacritty's `[colors]`, mapped as Rosé Pine's own
/// Alacritty theme maps it — but for the cursor, which is kirei's caret: the
/// accent, as in the launcher and the control center. Rosé Pine's
/// `highlight-high` suits a block; drawn as a thin beam it all but vanishes.
pub fn render(job: &Job<'_>) -> String {
    let accent = job.accent();
    let Palette {
        base,
        surface,
        overlay,
        muted,
        subtle,
        text,
        love,
        gold,
        rose,
        pine,
        foam,
        iris,
        highlight_med,
        highlight_high,
        ..
    } = job.colors();
    // The eight terminal colours; only black differs between the sets.
    let ansi = |black| {
        format!(
            "black = \"{black}\"\n\
             red = \"{love}\"\n\
             green = \"{pine}\"\n\
             yellow = \"{gold}\"\n\
             blue = \"{foam}\"\n\
             magenta = \"{iris}\"\n\
             cyan = \"{rose}\"\n\
             white = \"{text}\"\n"
        )
    };
    let window = opacity(job)
        .map(|opacity| format!("\n[window]\nopacity = {opacity:.2}\n"))
        .unwrap_or_default();
    format!(
        r##"# {banner}

[colors.primary]
foreground = "{text}"
background = "{base}"
dim_foreground = "{subtle}"
bright_foreground = "{text}"

[colors.cursor]
text = "{base}"
cursor = "{accent}"

[colors.vi_mode_cursor]
text = "{text}"
cursor = "{highlight_high}"

[colors.search.matches]
foreground = "{subtle}"
background = "{overlay}"

[colors.search.focused_match]
foreground = "{base}"
background = "{rose}"

[colors.hints.start]
foreground = "{subtle}"
background = "{surface}"

[colors.hints.end]
foreground = "{muted}"
background = "{surface}"

[colors.line_indicator]
foreground = "None"
background = "None"

[colors.footer_bar]
foreground = "{text}"
background = "{surface}"

[colors.selection]
text = "{text}"
background = "{highlight_med}"

[colors.normal]
{normal}
[colors.bright]
{bright}
[colors.dim]
{dim}{window}"##,
        banner = job.banner(),
        normal = ansi(overlay),
        bright = ansi(muted),
        dim = ansi(muted),
    )
}

#[cfg(test)]
mod tests {
    use kirei_core::Config;

    use super::{super::sandbox::Sandbox, *};

    #[test]
    fn colours_come_from_the_palette() {
        let sandbox = Sandbox::new("alacritty-render");
        let night = render(&sandbox.job("vapor-sunset"));
        let (banner, colors) = night.split_once('\n').unwrap();
        assert_eq!(
            banner,
            "# Written by `kirei-ctl theme set` — Vapor Sunset (vapor-sunset). \
             Edits are overwritten."
        );
        // The base behind, the text on it, and the accent as the cursor.
        assert!(colors.contains("foreground = \"#fbefff\"\nbackground = \"#1b1530\""), "{colors}");
        assert!(colors.contains("[colors.cursor]\ntext = \"#1b1530\"\ncursor = \"#ffb3d9\""), "{colors}");
        let day = render(&sandbox.job("strawberry-milk"));
        assert!(day.contains("background = \"#fff4f5\""), "{day}");
    }

    /// Left at 1.0, nothing about the window; asked for, as asked in a dark
    /// theme and a little more see-through in a light one.
    #[test]
    fn the_window_lets_as_much_through_in_every_theme() {
        let mut sandbox = Sandbox::new("alacritty-opacity");
        assert!(!render(&sandbox.job("vapor-sunset")).contains("[window]"));
        sandbox.ctx.config.appearance.terminal_opacity = 0.95;
        let moon = render(&sandbox.job("vapor-sunset"));
        let dawn = render(&sandbox.job("strawberry-milk"));
        assert!(moon.ends_with("\n[window]\nopacity = 0.95\n"), "{moon}");
        assert!(dawn.ends_with("\n[window]\nopacity = 0.93\n"), "{dawn}");
        Config::parse(&dawn, "strawberry-milk").unwrap();
        // Nothing past what a window can do.
        sandbox.ctx.config.appearance.terminal_opacity = -2.0;
        assert!(render(&sandbox.job("strawberry-milk")).ends_with("opacity = 0.00\n"));
    }

    /// Every theme renders to TOML — which is what Alacritty must parse —
    /// with nothing left unfilled.
    #[test]
    fn every_theme_renders_valid_toml() {
        let sandbox = Sandbox::new("alacritty-toml");
        for theme in sandbox.ctx.themes.iter() {
            let text = render(&sandbox.job(&theme.id));
            // kirei's own config parser keeps unknown tables, so it will do
            // as a TOML parser here.
            Config::parse(&text, &theme.id).unwrap();
            assert!(!text.contains('{'), "{text}");
            assert!(text.contains(&format!("background = \"{}\"", theme.colors.base)));
        }
    }

    #[test]
    fn says_which_lines_to_add_until_it_is_imported() {
        let mut sandbox = Sandbox::new("alacritty-apply");
        let generated = ".local/state/kirei/alacritty.toml";

        // Not installed: written, and nothing to say.
        assert!(apply(&sandbox.job("strawberry-milk")).unwrap().absent);
        assert_eq!(
            sandbox.read(generated),
            render(&sandbox.job("strawberry-milk"))
        );

        // Installed, never configured: the whole table, in the file
        // Alacritty would read.
        sandbox.install("alacritty");
        let step = apply(&sandbox.job("strawberry-milk")).unwrap().step.unwrap();
        assert_eq!(
            step.what,
            "to use them, add to ~/.config/alacritty/alacritty.toml:"
        );
        assert_eq!(
            step.lines,
            [
                "[general]",
                "import = [\"~/.local/state/kirei/alacritty.toml\"]"
            ]
        );

        // A config that already has the table: only the key.
        sandbox.write(
            ".config/alacritty/alacritty.toml",
            "[general]\nlive_config_reload = true\n\
             # import = [\"~/.local/state/kirei/alacritty.toml\"]\n",
        );
        let step = apply(&sandbox.job("strawberry-milk")).unwrap().step.unwrap();
        assert_eq!(
            step.what,
            "to use them, add under [general] in ~/.config/alacritty/alacritty.toml:"
        );
        assert_eq!(
            step.lines,
            ["import = [\"~/.local/state/kirei/alacritty.toml\"]"]
        );

        // Imported, even from a file that is itself imported.
        sandbox.write(
            ".config/alacritty/look.toml",
            "[general]\nimport = [\"~/.local/state/kirei/alacritty.toml\"]\n",
        );
        assert_eq!(
            apply(&sandbox.job("strawberry-milk")).unwrap(),
            Outcome::done("colours updated")
        );
    }
}
