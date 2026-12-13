//! GTK, and with it the system's dark-or-light preference.
//!
//! Four things, for three kinds of program:
//!
//! - **The colour scheme** — `color-scheme` in dconf, `prefer-dark` or
//!   `prefer-light`. This is the setting the desktop portal hands on, so it
//!   is how GTK 4, libadwaita, Qt 6, Firefox, and Electron all learn whether
//!   the desktop is dark, and they follow it while running.
//! - **GTK 3's theme** — two of kirei's own, `kirei-dark` and `kirei-light`,
//!   in `$XDG_DATA_HOME/themes`: GTK's stock Adwaita, dark or light, under
//!   kirei's stylesheet for GTK 3, and dconf's `gtk-theme` names the one
//!   for the theme. GTK 3 reads a `gtk.css` of the user's own only as it
//!   starts, but loads its theme again whenever that name changes, so it is
//!   as a theme that a switch reaches the GTK 3 programs already running —
//!   Firefox among them, for the colours it takes from GTK.
//! - **GTK 3's settings file** — `gtk-application-prefer-dark-theme` and
//!   `gtk-theme-name` in its `settings.ini`, the two keys of that file
//!   kirei sets, for GTK 3 programs that do not read dconf (those under X).
//! - **GTK 4's palette** — a stylesheet in kirei's state directory, naming
//!   the colours libadwaita builds itself from. A program takes them, as it
//!   starts, once the user's own `gtk.css` imports the file:
//!
//!   ```css
//!   @import url("file:///home/me/.local/state/kirei/gtk-4.0.css");
//!   ```
//!
//! Adwaita's colours for GTK 3 are built in, so naming them is not enough:
//! kirei's stylesheet recolours the stock widgets one by one, enough for a
//! file chooser or a settings dialog to belong to the desktop. Adwaita's
//! rules are often the more specific, and a theme's rules are weighed
//! against each other like any, so every selector of kirei's carries
//! `:not(#kirei)`: every widget matches it, and it counts as an id.
//!
//! A GTK 3 `gtk.css` that imports kirei's stylesheet as well would pin a
//! running program to the colours it started with, over its theme; kirei
//! says to take that line out, and until then restarts the one GTK 3
//! program that lives as long as the session, the GTK portal (a chooser open
//! at that moment closes, as if cancelled).

use std::{fs, path::Path};

use kirei_core::{Palette, Rgba};

use super::{Job, Outcome, files, keyfile, mentions, replace};

/// The generated stylesheets, inside the state directory.
pub const CSS_3: &str = "gtk-3.0.css";
pub const CSS_4: &str = "gtk-4.0.css";

/// Rules that recolour GTK 3's stock widgets from the names above.
const WIDGETS_3: &str = include_str!("gtk3.css");

/// The preference in dconf, as GSettings' `org.gnome.desktop.interface` has it.
const COLOR_SCHEME: &str = "/org/gnome/desktop/interface/color-scheme";
/// GTK's theme name. Running GTK 3 programs load their theme again when it
/// changes; kirei's two differ between its two themes, so every switch is a
/// change and every running GTK 3 program follows.
const GTK_THEME: &str = "/org/gnome/desktop/interface/gtk-theme";
/// GTK 3's own switch and theme, in `[Settings]` of its `settings.ini`.
const PREFER_DARK: &str = "gtk-application-prefer-dark-theme";
const THEME_NAME: &str = "gtk-theme-name";
/// The GTK 3 program that outlives a theme change: the portal's.
const PORTAL: &str = "xdg-desktop-portal-gtk.service";
/// kirei's GTK 3 themes, and the stock themes they are drawn over.
pub const THEMES: [(&str, bool, &str); 2] = [
    ("kirei-dark", true, "gtk-contained-dark.css"),
    ("kirei-light", false, "gtk-contained.css"),
];
/// What makes each of kirei's selectors outweigh Adwaita's.
const WEIGHT: &str = ":not(#kirei)";

pub fn apply(job: &Job<'_>) -> Result<Outcome, String> {
    let css_3 = job.generate(CSS_3, &render_3(job))?;
    let css_4 = job.generate(CSS_4, &render_4(job))?;
    let host = job.host;
    let dark = job.theme.is_dark();
    let scheme = if dark { "dark" } else { "light" };
    // Both themes, so that either name finds one; the stylesheet they share
    // is the active theme's.
    for (name, _, stock) in THEMES {
        replace(
            &host.data.join("themes").join(name).join("gtk-3.0/gtk.css"),
            &theme_3(name, stock, &css_3),
        )?;
    }
    let theme = theme_name(dark);

    // The preference itself, where there is a session to hold it.
    let told = host.session
        && match kirei_sys::dconf::set_strings(&[
            (COLOR_SCHEME, &format!("prefer-{scheme}")),
            (GTK_THEME, theme),
        ]) {
            Ok(()) => true,
            // No dconf on this machine: nothing keeps such a setting.
            Err(err) if err.is_unavailable() => false,
            Err(err) => return Err(format!("dconf: {err}")),
        };

    // GTK 3, if it has ever run here.
    let gtk_3 = host.config.join("gtk-3.0");
    let pinned = mentions(&files(&gtk_3, &["css"], 0), "/*", &format!("kirei/{CSS_3}"));
    if gtk_3.is_dir() {
        settings_3(&gtk_3.join("settings.ini"), dark)?;
        // Best effort: without systemd, or without the portal, there is no
        // long-lived GTK 3 program to bring up to date.
        if pinned && host.session {
            let _ = kirei_sys::systemd::try_restart(PORTAL);
        }
    }

    let gtk_4 = host.config.join("gtk-4.0");
    if !told && !gtk_3.is_dir() && !gtk_4.is_dir() {
        return Ok(Outcome::absent("no dconf and no GTK settings"));
    }
    let outcome = Outcome::done(format!("{scheme} colour scheme and the {theme} theme set"));
    if pinned {
        return Ok(outcome.step(
            format!(
                "take kirei's stylesheet out of {}: the {theme} theme brings it in now, \
                 and running programs keep the colours of an import",
                host.tilde(&gtk_3.join("gtk.css"))
            ),
            Vec::<String>::new(),
        ));
    }
    // The palette is only worth a line to those with GTK 4 programs.
    let imported = mentions(&files(&gtk_4, &["css"], 0), "/*", &format!("kirei/{CSS_4}"));
    Ok(if gtk_4.is_dir() && !imported {
        outcome.step(
            format!(
                "for the palette too, add to {}:",
                host.tilde(&gtk_4.join("gtk.css"))
            ),
            [format!("@import url(\"{}\");", file_url(&css_4))],
        )
    } else {
        outcome
    })
}

/// kirei's GTK 3 theme for a dark theme or a light one.
fn theme_name(dark: bool) -> &'static str {
    THEMES
        .iter()
        .find(|(_, is_dark, _)| *is_dark == dark)
        .map_or("kirei-dark", |(name, ..)| name)
}

/// One of kirei's GTK 3 themes: a stock Adwaita, then kirei's stylesheet.
fn theme_3(name: &str, stock: &str, css: &Path) -> String {
    format!(
        "/* {name}: GTK's Adwaita in kirei's palette. Written by `kirei-ctl theme set`; \
         edits are overwritten. */\n\
         @import url(\"resource:///org/gtk/libgtk/theme/Adwaita/{stock}\");\n\
         @import url(\"{}\");\n",
        file_url(css)
    )
}

/// Set GTK 3's dark switch and theme in its `settings.ini`, touching
/// nothing else.
fn settings_3(file: &Path, dark: bool) -> Result<(), String> {
    let current = fs::read_to_string(file).unwrap_or_default();
    let value = if dark { "true" } else { "false" };
    let text = keyfile::set(&current, "Settings", PREFER_DARK, value);
    replace(
        file,
        &keyfile::set(&text, "Settings", THEME_NAME, theme_name(dark)),
    )
}

/// A path as a `file://` URL, which is what a stylesheet imports.
pub fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                url.push(char::from(byte));
            }
            other => url.push_str(&format!("%{other:02X}")),
        }
    }
    url
}

/// libadwaita's interface colours, each filled from the palette. The names
/// are libadwaita's, written with underscores; the stylesheets spell them
/// both ways.
fn interface(job: &Job<'_>) -> Vec<(&'static str, Rgba)> {
    let Palette {
        base,
        surface,
        overlay,
        text,
        love,
        gold,
        pine,
        ..
    } = job.colors();
    let accent = job.accent();
    vec![
        ("accent_bg_color", accent),
        ("accent_fg_color", job.on(accent)),
        ("accent_color", accent),
        ("destructive_bg_color", love),
        ("destructive_fg_color", job.on(love)),
        ("destructive_color", love),
        ("success_bg_color", pine),
        ("success_fg_color", job.on(pine)),
        ("success_color", pine),
        ("warning_bg_color", gold),
        ("warning_fg_color", job.on(gold)),
        ("warning_color", gold),
        ("error_bg_color", love),
        ("error_fg_color", job.on(love)),
        ("error_color", love),
        ("window_bg_color", base),
        ("window_fg_color", text),
        ("view_bg_color", surface),
        ("view_fg_color", text),
        ("headerbar_bg_color", base),
        ("headerbar_fg_color", text),
        ("headerbar_border_color", text),
        ("headerbar_backdrop_color", base),
        ("sidebar_bg_color", surface),
        ("sidebar_fg_color", text),
        ("sidebar_backdrop_color", surface),
        ("sidebar_border_color", text),
        ("secondary_sidebar_bg_color", surface),
        ("secondary_sidebar_fg_color", text),
        ("secondary_sidebar_backdrop_color", surface),
        ("secondary_sidebar_border_color", text),
        ("card_bg_color", surface),
        ("card_fg_color", text),
        ("dialog_bg_color", surface),
        ("dialog_fg_color", text),
        ("popover_bg_color", overlay),
        ("popover_fg_color", text),
        ("overview_bg_color", surface),
        ("overview_fg_color", text),
        ("thumbnail_bg_color", overlay),
        ("thumbnail_fg_color", text),
    ]
}

/// kirei's shape for GTK, the same for 3 and 4: square corners, an ink
/// outline, and hard shadows.
const SHAPE: &str = r#"
/* kirei's shape: square corners, an ink outline, and a hard shadow of the
   theme's cast under what stands up from the page. */
button:not(.flat):not(.link):not(.titlebutton),
dropdown > button, combobox button, spinbutton, menubutton > button {
  border-radius: 0;
  border: 2px solid INK;
  box-shadow: 3px 3px 0 INK;
}
button:not(.flat):not(.link):not(.titlebutton):hover { box-shadow: 4px 4px 0 INK; }
button:not(.flat):not(.link):not(.titlebutton):active,
button:not(.flat):not(.link):not(.titlebutton):checked { box-shadow: 1px 1px 0 INK; }
button.suggested-action { background: ACCENT; color: ON_ACCENT; }
button.destructive-action { background: LOVE; color: ON_LOVE; }
button.flat, button.image-button.flat { border-radius: 0; }
entry, searchbar entry, textview.view {
  border-radius: 0;
  border: 2px solid INK;
  box-shadow: none;
}
entry:focus-within, entry:focus {
  outline: 2px solid ACCENT;
  outline-offset: 0;
  box-shadow: 3px 3px 0 CAST;
}
popover > contents, popover.menu > contents, menu, .menu, tooltip, .card,
list.boxed-list, .boxed-list, frame > border, messagedialog .dialog-contents {
  border-radius: 0;
  border: 2px solid INK;
  box-shadow: 4px 4px 0 CAST;
}
switch { border-radius: 0; border: 2px solid INK; }
switch > slider, switch slider { border-radius: 0; border: 2px solid INK; box-shadow: none; }
check, checkbutton check { border-radius: 0; border: 2px solid INK; }
scale trough, progressbar trough, progressbar progress, scale highlight,
levelbar trough, levelbar block { border-radius: 0; }
scale slider { border-radius: 0; border: 2px solid INK; }
scrollbar slider { border-radius: 0; }
headerbar, .titlebar { box-shadow: inset 0 -2px INK; border-radius: 0; }
notebook > header tab:checked, tabbar tab:selected { box-shadow: inset 0 -3px ACCENT; }
selection, *:selected { background-color: ACCENT; color: ON_ACCENT; }
"#;

/// [`SHAPE`], in this theme's ink, cast and accent.
pub fn shape(job: &Job<'_>) -> String {
    let c = job.colors();
    let ink = job.ink();
    let cast = c.shadow.unwrap_or(c.rose);
    // The longer names first: ON_ACCENT holds ACCENT.
    SHAPE
        .replace("ON_ACCENT", &job.on(job.accent()).to_string())
        .replace("ON_LOVE", &job.on(c.love).to_string())
        .replace("INK", &ink.to_string())
        .replace("CAST", &cast.to_string())
        .replace("ACCENT", &job.accent().to_string())
        .replace("LOVE", &c.love.to_string())
}

fn define(colors: &[(&str, Rgba)]) -> String {
    colors
        .iter()
        .map(|(name, color)| format!("@define-color {name} {color};\n"))
        .collect()
}

/// The stylesheet for GTK 4: libadwaita's colours as the CSS variables it
/// has read since 1.6, and as the named colours it read before.
pub fn render_4(job: &Job<'_>) -> String {
    let colors = interface(job);
    let variables: String = colors
        .iter()
        .map(|(name, color)| format!("  --{}: {color};\n", name.replace('_', "-")))
        .collect();
    format!(
        "/* {banner} */\n\n:root {{\n{variables}}}\n\n/* libadwaita before 1.6. */\n{named}{shape}",
        banner = job.banner(),
        named = define(&colors),
        shape = shape(job),
    )
}

/// The stylesheet for GTK 3: the colours GTK 3 themes name, and libadwaita's
/// for the themes that follow it.
pub fn render_3(job: &Job<'_>) -> String {
    let mut sheet = colours_3(job);
    // GTK 3 knows no :focus-within.
    sheet.push_str(&shape(job).replace("entry:focus-within, entry:focus", "entry:focus"));
    weigh(&sheet)
}

/// `sheet` with [`WEIGHT`] on every selector, so that each of its rules
/// outweighs a stock theme's that says otherwise. Comments and
/// `@define-color`s pass as they are.
fn weigh(sheet: &str) -> String {
    let mut out = String::with_capacity(sheet.len() + sheet.len() / 4);
    let mut rest = sheet;
    while let Some(i) = rest.find(['/', ';', '{']) {
        let (before, from) = rest.split_at(i);
        if from.starts_with("/*") {
            let end = from.find("*/").map_or(from.len(), |end| end + 2);
            out.push_str(before);
            out.push_str(&from[..end]);
            rest = &from[end..];
        } else if from.starts_with('{') {
            let selectors = before.trim();
            out.push_str(&before[..before.len() - before.trim_start().len()]);
            let weighed: Vec<String> = selectors
                .split(',')
                .map(|selector| format!("{}{WEIGHT}", selector.trim_end()))
                .collect();
            out.push_str(&weighed.join(","));
            out.push(' ');
            // The declarations, as they are: GTK's rules do not nest.
            let end = from.find('}').map_or(from.len(), |end| end + 1);
            out.push_str(&from[..end]);
            rest = &from[end..];
        } else {
            // The end of a statement, or a slash in one (a URL).
            out.push_str(&rest[..=i]);
            rest = &from[1..];
        }
    }
    out.push_str(rest);
    out
}

/// GTK 3's colours, without kirei's shape.
fn colours_3(job: &Job<'_>) -> String {
    let Palette {
        base,
        surface,
        muted,
        text,
        highlight_med,
        ..
    } = job.colors();
    let accent = job.accent();
    // `warning_color`, `error_color`, and `success_color` are names in both
    // vocabularies, and come with libadwaita's below.
    let legacy = [
        ("theme_bg_color", base),
        ("theme_fg_color", text),
        ("theme_base_color", surface),
        ("theme_text_color", text),
        ("theme_selected_bg_color", accent),
        ("theme_selected_fg_color", job.on(accent)),
        ("theme_unfocused_bg_color", base),
        ("theme_unfocused_fg_color", text),
        ("theme_unfocused_base_color", surface),
        ("theme_unfocused_text_color", text),
        ("theme_unfocused_selected_bg_color", accent),
        ("theme_unfocused_selected_fg_color", job.on(accent)),
        ("insensitive_bg_color", base),
        ("insensitive_fg_color", muted),
        ("insensitive_base_color", surface),
        ("borders", highlight_med),
        ("unfocused_borders", highlight_med),
    ];
    // Every role under its own name, for the widget rules and for a
    // `gtk.css` of the user's own.
    let mut roles: Vec<(String, Rgba)> = job
        .colors()
        .iter()
        .map(|(role, color)| (format!("kirei_{}", role.name().replace('-', "_")), color))
        .collect();
    roles.extend([
        ("kirei_accent".to_owned(), accent),
        ("kirei_on_accent".to_owned(), job.on(accent)),
        ("kirei_on_love".to_owned(), job.on(job.colors().love)),
        ("kirei_link".to_owned(), job.link()),
    ]);
    let roles: String = roles
        .iter()
        .map(|(name, color)| format!("@define-color {name} {color};\n"))
        .collect();
    format!(
        "/* {banner} */\n\n{roles}\n{legacy}\n/* libadwaita's names, for themes that follow \
         it. */\n{named}{WIDGETS_3}",
        banner = job.banner(),
        legacy = define(&legacy),
        named = define(&interface(job)),
    )
}

#[cfg(test)]
mod tests {
    use super::{super::sandbox::Sandbox, *};

    /// Both GTKs get kirei's shape, in the theme's own ink and accent.
    #[test]
    fn stylesheets_carry_kireis_shape() {
        let sandbox = Sandbox::new("gtk-shape");
        let job = sandbox.job("vapor-sunset");
        for sheet in [render_4(&job), render_3(&job)] {
            assert!(sheet.contains("box-shadow: 3px 3px 0 #"), "{sheet}");
            assert!(sheet.contains("border-radius: 0;"));
            assert!(!sheet.contains("INK") && !sheet.contains("CAST") && !sheet.contains("ACCENT"));
            assert_eq!(sheet.matches('{').count(), sheet.matches('}').count());
        }
    }

    #[test]
    fn stylesheets_name_the_palette() {
        let sandbox = Sandbox::new("gtk-render");
        let moon = render_4(&sandbox.job("vapor-sunset"));
        assert!(moon.starts_with("/* Written by `kirei-ctl theme set` — Vapor Sunset"));
        assert!(moon.contains("  --window-bg-color: #1b1530;\n"), "{moon}");
        assert!(moon.contains("  --window-fg-color: #fbefff;\n"));
        // The accent is the configured one: rose, unless config says otherwise.
        assert!(moon.contains("  --accent-bg-color: #ffb3d9;\n"));
        assert!(moon.contains("  --secondary-sidebar-bg-color: #261d40;\n"));
        assert!(moon.contains("@define-color window_bg_color #1b1530;\n"));
        assert_eq!(moon.matches('{').count(), moon.matches('}').count());
        // Every colour is said both ways.
        assert_eq!(
            moon.matches("  --").count(),
            moon.matches("@define-color ").count()
        );

        let dawn = render_3(&sandbox.job("strawberry-milk"));
        assert!(
            dawn.contains("@define-color theme_bg_color #fff4f5;\n"),
            "{dawn}"
        );
        assert!(dawn.contains("@define-color theme_selected_bg_color #f4a3b5;\n"));
        // Cream would not read on Strawberry Milk's pink, nor pink as a link.
        assert!(dawn.contains("@define-color theme_selected_fg_color #4a3239;\n"));
        assert!(dawn.contains("@define-color kirei_link #d9667f;\n"));
        // Every rule outweighs Adwaita's.
        let rules = dawn.matches(" {").count();
        assert_eq!(dawn.matches(":not(#kirei) {").count(), rules);
        assert!(dawn.contains("@define-color window_bg_color #fff4f5;\n"));
        // GTK 3 knows no CSS variables.
        assert!(!dawn.contains("--"), "{dawn}");
        // The roles by name, and widget rules that use only names defined.
        assert!(dawn.contains("@define-color kirei_highlight_med #efc3cd;\n"));
        assert!(dawn.contains("@define-color kirei_accent #f4a3b5;\n"));
        for used in dawn
            .split('@')
            .skip(1)
            .filter(|rest| rest.starts_with("kirei_"))
        {
            let name: String = used
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            assert!(dawn.contains(&format!("@define-color {name} ")), "{name}");
        }
        // No name is defined twice.
        let mut names: Vec<&str> = dawn
            .lines()
            .filter_map(|line| line.strip_prefix("@define-color ")?.split(' ').next())
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }

    #[test]
    fn a_machine_without_gtk_is_passed_over() {
        let sandbox = Sandbox::new("gtk-absent");
        let outcome = apply(&sandbox.job("vapor-sunset")).unwrap();
        assert!(outcome.absent, "{outcome:?}");
        // The stylesheets are there for the day it is not.
        assert!(
            sandbox
                .read(".local/state/kirei/gtk-3.0.css")
                .contains("#1b1530")
        );
        assert!(
            sandbox
                .read(".local/state/kirei/gtk-4.0.css")
                .contains("#1b1530")
        );
        assert!(!sandbox.root.join(".config/gtk-3.0").exists());
    }

    #[test]
    fn gtk_3_is_told_in_its_settings_file() {
        let sandbox = Sandbox::new("gtk-3");
        let ini = ".config/gtk-3.0/settings.ini";
        std::fs::create_dir_all(sandbox.root.join(".config/gtk-3.0")).unwrap();

        // No file yet: one is made, holding only the switch.
        let outcome = apply(&sandbox.job("vapor-sunset")).unwrap();
        assert_eq!(
            outcome,
            Outcome::done("dark colour scheme and the kirei-dark theme set")
        );
        assert_eq!(
            sandbox.read(ini),
            "[Settings]\ngtk-application-prefer-dark-theme=true\ngtk-theme-name=kirei-dark\n"
        );

        // A file with settings of the user's own keeps them.
        sandbox.write(
            ini,
            "[Settings]\ngtk-font-name=Inter 11\ngtk-application-prefer-dark-theme=true\n\
             gtk-cursor-theme-size=24\n",
        );
        let outcome = apply(&sandbox.job("strawberry-milk")).unwrap();
        assert_eq!(
            outcome,
            Outcome::done("light colour scheme and the kirei-light theme set")
        );
        assert_eq!(
            sandbox.read(ini),
            "[Settings]\ngtk-font-name=Inter 11\ngtk-application-prefer-dark-theme=false\n\
             gtk-cursor-theme-size=24\ngtk-theme-name=kirei-light\n"
        );
    }

    /// Both of kirei's GTK 3 themes are Adwaita under the one stylesheet.
    #[test]
    fn gtk_3_has_kireis_two_themes() {
        let sandbox = Sandbox::new("gtk-themes");
        apply(&sandbox.job("strawberry-milk")).unwrap();
        let css = sandbox.root.join(".local/state/kirei/gtk-3.0.css");
        let import = format!("@import url(\"file://{}\");\n", css.display());
        let dark = sandbox.read(".local/share/themes/kirei-dark/gtk-3.0/gtk.css");
        let light = sandbox.read(".local/share/themes/kirei-light/gtk-3.0/gtk.css");
        assert!(
            dark.contains("@import url(\"resource:///org/gtk/libgtk/theme/Adwaita/gtk-contained-dark.css\");\n"),
            "{dark}"
        );
        assert!(
            light.contains("@import url(\"resource:///org/gtk/libgtk/theme/Adwaita/gtk-contained.css\");\n"),
            "{light}"
        );
        for theme in [&dark, &light] {
            assert!(theme.ends_with(&import), "{theme}");
        }
    }

    /// A `gtk.css` of GTK 3's that imports the stylesheet itself would hold a
    /// running program to old colours: kirei says to take the line out.
    #[test]
    fn gtk_3_is_told_to_let_go_of_an_import() {
        let sandbox = Sandbox::new("gtk-3-pinned");
        let css = sandbox.root.join(".local/state/kirei/gtk-3.0.css");
        sandbox.write(
            ".config/gtk-3.0/gtk.css",
            &format!("@import url(\"file://{}\");\n", css.display()),
        );
        let step = apply(&sandbox.job("vapor-sunset")).unwrap().step.unwrap();
        assert!(
            step.what.starts_with("take kirei's stylesheet out of ~/.config/gtk-3.0/gtk.css"),
            "{}",
            step.what
        );

        sandbox.write(".config/gtk-3.0/gtk.css", "/* nothing of kirei's */\n");
        assert_eq!(apply(&sandbox.job("vapor-sunset")).unwrap().step, None);
    }

    /// Every selector is weighed; comments, statements, and declarations pass
    /// as they are.
    #[test]
    fn selectors_are_weighed() {
        let sheet = "/* a { b } */\n@define-color x #fff;\n@import url(\"file:///a/b.css\");\n\
                     window, dialog,\n.background { color: @x; }\nentry:focus { a: b; }\n";
        assert_eq!(
            weigh(sheet),
            "/* a { b } */\n@define-color x #fff;\n@import url(\"file:///a/b.css\");\n\
             window:not(#kirei), dialog:not(#kirei),\n.background:not(#kirei) { color: @x; }\n\
             entry:focus:not(#kirei) { a: b; }\n"
        );
    }

    #[test]
    fn gtk_4_is_offered_the_palette_until_it_imports_it() {
        let sandbox = Sandbox::new("gtk-4");
        std::fs::create_dir_all(sandbox.root.join(".config/gtk-4.0")).unwrap();
        let css = sandbox.root.join(".local/state/kirei/gtk-4.0.css");
        let import = format!("@import url(\"file://{}\");", css.display());

        let step = apply(&sandbox.job("vapor-sunset")).unwrap().step.unwrap();
        assert_eq!(
            step.what,
            "for the palette too, add to ~/.config/gtk-4.0/gtk.css:"
        );
        assert_eq!(step.lines, std::slice::from_ref(&import));
        // GTK 4 follows the portal: its settings file is not written.
        assert!(!sandbox.root.join(".config/gtk-4.0/settings.ini").exists());

        sandbox.write(".config/gtk-4.0/gtk.css", &format!("{import}\n"));
        assert_eq!(
            apply(&sandbox.job("vapor-sunset")).unwrap(),
            Outcome::done("dark colour scheme and the kirei-dark theme set")
        );
    }

    #[test]
    fn paths_become_urls() {
        assert_eq!(
            file_url(Path::new("/home/me/.local/state/kirei/gtk-4.0.css")),
            "file:///home/me/.local/state/kirei/gtk-4.0.css"
        );
        assert_eq!(
            file_url(Path::new("/home/a b/é.css")),
            "file:///home/a%20b/%C3%A9.css"
        );
    }
}
