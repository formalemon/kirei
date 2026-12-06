//! Niri as a theme target: the palette, written as a piece of Niri config.
//!
//! Niri reads its colours from its own config file, and reloads that file —
//! and everything it includes — when any of them changes. So theming Niri is
//! one generated file in kirei's state directory and one line in Niri's
//! config that includes it:
//!
//! ```kdl
//! include optional=true "~/.local/state/kirei/niri.kdl"
//! ```
//!
//! Put the line after any colours of your own: later settings win, and
//! `optional` keeps the config valid before the first `theme set`.
//!
//! The file carries the cursor too, when one is chosen and installed (see
//! [`cursor`](super::cursor)): Niri draws it, and hands it on to every
//! program it starts. Niri merges the `cursor` section across files, so a
//! `hide-when-typing` of your own stays — but an `xcursor-theme` of your own
//! included after this file wins over it.
//!
//! And it carries Qt's platform theme, when there is one to name (see
//! [`qt`](super::qt)): an `environment` section, which Niri gives every
//! program it starts from then on.

use std::path::Path;

use kirei_core::{Theme, style::radius};

use super::{Job, Outcome, cursor, files, mentions, qt};

/// Name of the generated file inside the state directory.
const FILE: &str = "niri.kdl";

pub fn apply(job: &Job<'_>) -> Result<Outcome, String> {
    let file = job.generate(FILE, &render(job))?;
    let host = job.host;
    let dir = host.config.join("niri");
    Ok(if includes(&dir) {
        Outcome::done("colours updated")
    } else if dir.is_dir() {
        Outcome::done("colours written").step(
            format!(
                "to use them, add to {}:",
                host.tilde(&dir.join("config.kdl"))
            ),
            [format!("include optional=true \"{}\"", host.tilde(&file))],
        )
    } else if host.has_program("niri") {
        // Niri is running on its built-in config; a config holding only an
        // include would take its key bindings away, so none is suggested.
        Outcome::done(format!(
            "no Niri config found; colours written to {}",
            host.tilde(&file)
        ))
    } else {
        Outcome::absent("not installed")
    })
}

/// Whether some file of Niri's config already includes the generated one —
/// in the folder or in folders under it, where a config split into parts
/// keeps them.
fn includes(dir: &Path) -> bool {
    mentions(&files(dir, &["kdl"], 2), "//", &format!("kirei/{FILE}"))
}

/// The palette as Niri config: only colours (and the cursor, and Qt's
/// platform theme), so that gaps, widths, and everything else stay the
/// user's own.
pub fn render(job: &Job<'_>) -> String {
    let theme: &Theme = job.theme;
    let c = job.colors();
    let (base, accent, quiet, urgent) = (c.base, c.iris, c.highlight_med, c.love);
    // kirei's windows: a border of ink; the focused one's in the accent,
    // standing on a hard shadow of ink, which shows on any sky.
    let ink = c.ink.unwrap_or(if theme.is_dark() { c.base } else { c.text });
    let lit = job.accent();
    let rose = c.rose;
    let clear = "#00000000";
    let corner = radius::PANEL;
    let pointer = cursor::usable(job).map_or_else(String::new, |cursor| {
        format!(
            "\ncursor {{\n    xcursor-theme \"{}\"\n    xcursor-size {}\n}}\n",
            cursor.name.replace('\\', "\\\\").replace('"', "\\\""),
            cursor.size
        )
    });
    let environment = qt::platform_theme(job).map_or_else(String::new, |name| {
        format!("\nenvironment {{\n    QT_QPA_PLATFORMTHEME \"{name}\"\n}}\n")
    });
    format!(
        r#"// {banner}

layout {{
    background-color "{base}"

    focus-ring {{
        active-color "{accent}"
        inactive-color "{quiet}"
        urgent-color "{urgent}"
    }}

    border {{
        active-color "{lit}"
        inactive-color "{ink}"
        urgent-color "{urgent}"
    }}

    shadow {{
        color "{ink}"
        inactive-color "{clear}"
    }}

    tab-indicator {{
        active-color "{accent}"
        inactive-color "{quiet}"
        urgent-color "{urgent}"
    }}

    insert-hint {{
        color "{accent}66"
    }}
}}

overview {{
    backdrop-color "{base}"
}}

animations {{
    // A window is set down like a sticker: quick in, quicker out.
    window-open {{
        duration-ms 200
        curve "ease-out-expo"
        // Stamped down: it lands from above and to the left onto its own
        // hard shadow, which shows in ink where it hasn't landed yet.
        custom-shader r"
            vec4 open_color(vec3 coords_geo, vec3 size_geo) {{
                float p = niri_clamped_progress;
                vec2 off = (1.0 - p) * vec2(22.0) / size_geo.xy;
                vec3 c = coords_geo + vec3(off, 0.0);
                float shown = min(p * 3.0, 1.0);
                if (coords_geo.x < 0.0 || coords_geo.x > 1.0 || coords_geo.y < 0.0 || coords_geo.y > 1.0) return vec4(0.0);
                if (c.x > 1.0 || c.y > 1.0) return {shadow} * shown;
                return texture2D(niri_tex, (niri_geo_to_tex * c).st) * shown;
            }}
        "
    }}

    window-close {{
        duration-ms 140
        curve "ease-out-quad"
        // Peeled up off its shadow, up and to the left, and gone.
        custom-shader r"
            vec4 close_color(vec3 coords_geo, vec3 size_geo) {{
                float p = niri_clamped_progress;
                vec2 off = p * vec2(22.0) / size_geo.xy;
                vec3 c = coords_geo + vec3(off, 0.0);
                float left = 1.0 - p;
                if (coords_geo.x < 0.0 || coords_geo.x > 1.0 || coords_geo.y < 0.0 || coords_geo.y > 1.0) return vec4(0.0);
                if (c.x > 1.0 || c.y > 1.0) return {shadow} * left;
                return texture2D(niri_tex, (niri_geo_to_tex * c).st) * left;
            }}
        "
    }}
}}

recent-windows {{
    highlight {{
        active-color "{rose}"
        urgent-color "{urgent}"
        corner-radius {corner}
    }}
}}
{pointer}{environment}"#,
        banner = job.banner(),
        shadow = glsl(ink),
    )
}

/// A colour as GLSL writes it, opaque.
fn glsl(color: kirei_core::Rgba) -> String {
    let f = |v: u8| f32::from(v) / 255.0;
    format!("vec4({:.3}, {:.3}, {:.3}, 1.0)", f(color.r), f(color.g), f(color.b))
}

#[cfg(test)]
mod tests {
    use super::{super::sandbox::Sandbox, *};

    #[test]
    fn renders_the_palette() {
        let sandbox = Sandbox::new("niri-render");
        let moon = render(&sandbox.job("rose-pine-moon"));
        assert!(moon.starts_with("// Written by `kirei-ctl theme set` — Rosé Pine Moon"));
        assert!(moon.contains(r##"background-color "#232136""##), "{moon}");
        assert!(moon.contains(r##"active-color "#c4a7e7""##));
        assert!(moon.contains(r##"color "#c4a7e766""##));
        assert!(moon.contains(r##"inactive-color "#00000000""##));
        let dawn = render(&sandbox.job("rose-pine-dawn"));
        assert!(dawn.contains(r##"background-color "#faf4ed""##), "{dawn}");
        // Windows land on the theme's own ink.
        assert!(moon.contains("custom-shader") && moon.contains("vec4(0."), "{moon}");
        // Balanced braces: the cheapest check that Niri can read it.
        assert_eq!(moon.matches('{').count(), moon.matches('}').count());
        // No Qt plugin in the sandbox: no environment.
        assert!(!moon.contains("environment"));
    }

    #[test]
    fn carries_qt_platform_theme_when_there_is_one() {
        let mut sandbox = Sandbox::new("niri-qt");
        for (plugin, name) in [("libqgtk3.so", "gtk3"), ("libqt6ct.so", "qt6ct")] {
            qt::tests::install_plugin(&mut sandbox, plugin);
            let text = render(&sandbox.job("rose-pine-moon"));
            let tail = format!("\nenvironment {{\n    QT_QPA_PLATFORMTHEME \"{name}\"\n}}\n");
            assert!(text.ends_with(&tail), "{text}");
            assert_eq!(text.matches('{').count(), text.matches('}').count());
        }
    }

    #[test]
    fn an_include_in_a_part_of_the_config_counts() {
        let sandbox = Sandbox::new("niri-nested");
        let dir = sandbox.root.join(".config/niri");
        std::fs::create_dir_all(dir.join("kirei")).unwrap();
        std::fs::write(dir.join("config.kdl"), "include \"kirei/ctl.kdl\"\n").unwrap();
        assert!(!includes(&dir));
        std::fs::write(
            dir.join("kirei/ctl.kdl"),
            "include optional=true \"~/.local/state/kirei/niri.kdl\"\n",
        )
        .unwrap();
        assert!(includes(&dir));
    }

    #[test]
    fn writes_the_file_and_says_what_is_left_to_do() {
        let mut sandbox = Sandbox::new("niri-apply");
        let generated = ".local/state/kirei/niri.kdl";

        // No Niri at all: the file is written all the same, and nothing said.
        let outcome = apply(&sandbox.job("rose-pine-dawn")).unwrap();
        assert!(outcome.absent);
        assert_eq!(
            sandbox.read(generated),
            render(&sandbox.job("rose-pine-dawn"))
        );

        // Niri without a config of the user's own: nowhere to add a line.
        sandbox.install("niri");
        let outcome = apply(&sandbox.job("rose-pine-dawn")).unwrap();
        assert!(
            outcome.note.starts_with("no Niri config found"),
            "{outcome:?}"
        );
        assert_eq!(outcome.step, None);

        // A config that does not include it yet: say which line to add. A
        // commented-out include is not one.
        sandbox.write(
            ".config/niri/config.kdl",
            "// include \"~/.local/state/kirei/niri.kdl\"\n",
        );
        let outcome = apply(&sandbox.job("rose-pine-dawn")).unwrap();
        let step = outcome.step.unwrap();
        assert_eq!(step.what, "to use them, add to ~/.config/niri/config.kdl:");
        assert_eq!(
            step.lines,
            ["include optional=true \"~/.local/state/kirei/niri.kdl\""]
        );

        // Included from any file of the config: nothing more to say.
        sandbox.write(
            ".config/niri/theme.kdl",
            "include optional=true \"~/.local/state/kirei/niri.kdl\"\n",
        );
        assert_eq!(
            apply(&sandbox.job("rose-pine-dawn")).unwrap(),
            Outcome::done("colours updated")
        );
    }
}
