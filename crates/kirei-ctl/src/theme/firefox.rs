//! Firefox as a theme target: the palette for the browser's own interface.
//!
//! Firefox follows dark and light through the settings portal (see
//! [`gtk`](super::gtk)). Its tabs, toolbars, address bar, and menus are
//! coloured by CSS variables, and a profile may restyle them from
//! `chrome/userChrome.css` — once `about:config` has
//! `toolkit.legacyUserProfileCustomizations.stylesheets` set to `true`.
//! kirei writes a stylesheet that sets those variables from the palette; the
//! profile's `userChrome.css` imports it:
//!
//! ```css
//! @import url("file:///home/me/.local/state/kirei/firefox.css");
//! ```
//!
//! Firefox reads it when it starts, so a switch shows on the next start.
//! Pages are not touched: they are the web's to colour.

use std::path::{Path, PathBuf};

use kirei_core::Palette;

use super::{Job, Outcome, files, gtk::file_url, mentions};

/// Name of the generated file inside the state directory.
const FILE: &str = "firefox.css";
/// And for kirei's pages: the new tab, home, blank.
const CONTENT_FILE: &str = "firefox-content.css";

pub fn apply(job: &Job<'_>) -> Result<Outcome, String> {
    let file = job.generate(FILE, &render(job))?;
    job.generate(CONTENT_FILE, &render_content(job))?;
    let host = job.host;
    // Where Firefox keeps profiles: the XDG place, and the one before it.
    let roots = [
        host.config.join("mozilla/firefox"),
        host.home.join(".mozilla/firefox"),
    ];
    let Some(root) = roots.iter().find(|root| root.is_dir()) else {
        return Ok(if host.has_program("firefox") {
            Outcome::done("colours written; Firefox has no profile yet")
        } else {
            Outcome::absent("not installed")
        });
    };
    // Every profile's own stylesheets.
    let sheets: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| files(root, &["css"], 2))
        .filter(|path| path.parent().is_some_and(|dir| dir.ends_with("chrome")))
        .collect();
    let imported = sheets.iter().any(|sheet| imports(sheet, &file));
    Ok(if imported || mentions(&sheets, "/*", &format!("kirei/{FILE}")) {
        Outcome::done("colours updated; shown when Firefox next starts")
    } else {
        Outcome::done("colours written").step(
            format!(
                "to use them, turn on toolkit.legacyUserProfileCustomizations.stylesheets \
                 in about:config, and add to chrome/userChrome.css of a profile in {}:",
                host.tilde(root)
            ),
            [format!("@import url(\"{}\");", file_url(&file))],
        )
    })
}

/// Whether `sheet` imports `target` by any name: a relative `kirei.css`
/// linked to it beside the sheet counts as much as its full path.
fn imports(sheet: &Path, target: &Path) -> bool {
    let (Ok(text), Some(dir), Ok(target)) = (
        std::fs::read_to_string(sheet),
        sheet.parent(),
        target.canonicalize(),
    ) else {
        return false;
    };
    text.lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("@import"))
        .filter_map(|line| {
            let start = line.find(['"', '\''])?;
            let quote = line[start..].chars().next()?;
            let rest = &line[start + 1..];
            Some(rest[..rest.find(quote)?].to_owned())
        })
        .any(|url| {
            let path = url.strip_prefix("file://").unwrap_or(&url);
            dir.join(path)
                .canonicalize()
                .is_ok_and(|path| path == target)
        })
}

/// A `userChrome.css` that colours the browser's interface from the palette.
pub fn render(job: &Job<'_>) -> String {
    let Palette {
        base,
        surface,
        overlay,
        muted,
        subtle,
        text,
        love,
        highlight_med,
        highlight_high,
        ..
    } = job.colors();
    let accent = job.accent();
    format!(
        r##"/* {banner} */

:root {{
  /* The window: the tab strip and what frames the toolbars. */
  --lwt-accent-color: {base} !important;
  --lwt-accent-color-inactive: {base} !important;
  --lwt-text-color: {text} !important;
  --toolbox-bgcolor: {base} !important;
  --toolbox-bgcolor-inactive: {base} !important;
  --toolbox-textcolor: {text} !important;
  --toolbox-textcolor-inactive: {subtle} !important;
  --tabpanel-background-color: {base} !important;

  /* Toolbars and the selected tab, one surface. */
  --toolbar-bgcolor: {surface} !important;
  --toolbar-color: {text} !important;
  --toolbarbutton-icon-fill: {subtle} !important;
  --toolbarbutton-icon-fill-attention: {accent} !important;
  --toolbarbutton-hover-background: {overlay} !important;
  --toolbarbutton-active-background: {highlight_med} !important;
  --tab-selected-bgcolor: {surface} !important;
  --tab-selected-textcolor: {text} !important;
  --tab-hover-background-color: {overlay} !important;
  --tab-loading-fill: {accent} !important;
  --chrome-content-separator-color: {highlight_med} !important;

  /* The address bar and other fields. */
  --toolbar-field-background-color: {base} !important;
  --toolbar-field-color: {text} !important;
  --toolbar-field-border-color: {highlight_med} !important;
  --toolbar-field-focus-background-color: {base} !important;
  --toolbar-field-focus-color: {text} !important;
  --toolbar-field-focus-border-color: {accent} !important;
  --urlbar-box-bgcolor: {overlay} !important;
  --urlbar-box-focus-bgcolor: {overlay} !important;
  --urlbar-box-hover-bgcolor: {highlight_med} !important;
  --urlbar-box-text-color: {text} !important;
  --urlbar-popup-url-color: {accent} !important;
  --urlbarView-highlight-background: {accent} !important;
  --urlbarView-highlight-color: {base} !important;
  --urlbarView-hover-background: {overlay} !important;
  --urlbarView-separator-color: {highlight_med} !important;

  /* Menus and panels. */
  --arrowpanel-background: {overlay} !important;
  --arrowpanel-color: {text} !important;
  --arrowpanel-border-color: {highlight_med} !important;
  --arrowpanel-dimmed: {highlight_med} !important;
  --arrowpanel-dimmed-further: {highlight_high} !important;
  --panel-separator-color: {highlight_med} !important;
  --panel-disabled-color: {muted} !important;
  --menu-background-color: {overlay} !important;
  --menu-color: {text} !important;
  --menu-border-color: {highlight_med} !important;
  --menuitem-hover-background-color: {highlight_med} !important;
  --menuitem-disabled-color: {muted} !important;

  /* The sidebar. */
  --sidebar-background-color: {base} !important;
  --sidebar-text-color: {text} !important;
  --sidebar-border-color: {highlight_med} !important;

  /* What is focused, chosen, or wrong. */
  --focus-outline-color: {accent} !important;
  --color-accent-primary: {accent} !important;
  --color-accent-primary-hover: {accent} !important;
  --color-accent-primary-active: {accent} !important;
  --button-primary-bgcolor: {accent} !important;
  --button-primary-color: {base} !important;
  --attention-dot-color: {accent} !important;
  --link-color: {accent} !important;
  --text-color-error: {love} !important;
}}

#navigator-toolbox {{
  background-color: {base} !important;
  color: {text} !important;
  border-bottom-color: {highlight_med} !important;
}}

#nav-bar,
#PersonalToolbar,
findbar {{
  background-color: {surface} !important;
  color: {text} !important;
}}

#sidebar-box,
#sidebar-main {{
  background-color: {base} !important;
  color: {text} !important;
}}

menupopup,
panel {{
  --panel-background: {overlay} !important;
  --panel-color: {text} !important;
  --panel-border-color: {highlight_med} !important;
}}

::selection {{
  background-color: {accent};
  color: {base};
}}
{shape}"##,
        banner = job.banner(),
        shape = shape(job, SHAPE),
    )
}

/// kirei's shape for Firefox's interface: square, inked, on hard shadows;
/// Archivo for its words; quick, small motion. Tokens in capitals are the
/// palette's colours, put in by [`shape`].
const SHAPE: &str = r#"
/* ── kirei's shape: square, inked, on hard shadows ─────────────────────── */
:root {
  --tab-border-radius: 0 !important;
  --toolbarbutton-border-radius: 0 !important;
  --border-radius-small: 0 !important;
  --border-radius-medium: 0 !important;
  --border-radius-large: 0 !important;
  --border-radius-circle: 0 !important;
  --arrowpanel-border-radius: 0 !important;
  --panel-border-radius: 0 !important;
  --urlbar-container-border-radius: 0 !important;
  --urlbar-icon-border-radius: 0 !important;
  --tab-min-height: 32px !important;
  --tab-block-margin: 6px !important;
  --toolbarbutton-outer-padding: 3px !important;
  --kirei-ink: INK;
  --kirei-cast: CAST;
  --kirei-accent: ACCENT;
  --kirei-quick: 140ms cubic-bezier(0.2, 0.9, 0.3, 1);
}

/* Archivo for the browser's own words, as for the rest of kirei. */
:root, #navigator-toolbox, menupopup, panel, .tab-label, #urlbar-input {
  font-family: "FONT", sans-serif !important;
}

/* ── the tab strip ──────────────────────────────────────────────────────── */
#TabsToolbar { padding-inline: 6px !important; }
.tabbrowser-tab { padding-inline: 3px !important; }
.tab-background {
  border-radius: 0 !important;
  margin-block: 6px !important;
  transition: background-color var(--kirei-quick), box-shadow var(--kirei-quick),
    translate var(--kirei-quick) !important;
}
.tabbrowser-tab:not([selected]):hover .tab-background {
  background-color: OVERLAY !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
}
/* The tab in front is a sticker, on the accent's shadow. */
.tabbrowser-tab[selected] .tab-background {
  background-color: SURFACE !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 3px 3px 0 var(--kirei-accent) !important;
}
.tabbrowser-tab[selected] .tab-label { font-weight: 700 !important; color: TEXT !important; }
.tabbrowser-tab:not([selected]) .tab-label { color: SUBTLE !important; }
/* Pressed: stamped down onto its shadow. */
.tabbrowser-tab:active .tab-background {
  translate: 2px 2px !important;
  box-shadow: 1px 1px 0 var(--kirei-accent) !important;
}
.tab-close-button {
  border-radius: 0 !important;
  width: 20px !important; height: 20px !important; padding: 4px !important;
}
.tab-close-button:hover { background-color: LOVE !important; fill: INK !important; }
/* A tab playing sound, or wanting attention: a dot of the accent. */
.tab-icon-overlay[soundplaying] { fill: ACCENT !important; }
.tabbrowser-tab[attention] .tab-background,
.tabbrowser-tab[titlechanged] .tab-background {
  background-image: linear-gradient(to top, ACCENT 0 3px, transparent 3px) !important;
}
#tabs-newtab-button .toolbarbutton-icon, #new-tab-button .toolbarbutton-icon {
  background-color: OVERLAY !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 2px 2px 0 var(--kirei-cast) !important;
}

/* ── toolbar buttons: square, a sticker under the pointer, stamped when
   pressed ─────────────────────────────────────────────────────────────── */
toolbarbutton .toolbarbutton-icon, toolbarbutton .toolbarbutton-badge-stack,
toolbarbutton .toolbarbutton-text {
  border-radius: 0 !important;
  transition: background-color var(--kirei-quick), box-shadow var(--kirei-quick),
    translate var(--kirei-quick) !important;
}
#nav-bar toolbarbutton:not([disabled]):hover > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack) {
  background-color: OVERLAY !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 2px 2px 0 var(--kirei-cast) !important;
}
#nav-bar toolbarbutton:not([disabled]):is(:active, [open]) > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack) {
  background-color: ACCENT !important;
  fill: INK !important;
  translate: 1px 1px !important;
  box-shadow: 1px 1px 0 var(--kirei-cast) !important;
}

/* ── the address bar ────────────────────────────────────────────────────── */
#nav-bar { padding-block: 4px !important; border-bottom: 2px solid var(--kirei-ink) !important; }
#urlbar, #urlbar-background, .urlbar-background, #searchbar {
  border-radius: 0 !important;
}
#urlbar-background, .urlbar-background, #searchbar {
  border-radius: 0 !important;
  border: 2px solid var(--kirei-ink) !important;
  background-color: BASE !important;
  box-shadow: 3px 3px 0 var(--kirei-cast) !important;
  transition: box-shadow var(--kirei-quick) !important;
}
#urlbar[focused] > :is(#urlbar-background, .urlbar-background) {
  outline: none !important;
  box-shadow: 4px 4px 0 var(--kirei-accent) !important;
}
#urlbar[open] > :is(#urlbar-background, .urlbar-background) {
  background-color: OVERLAY !important;
  box-shadow: 5px 5px 0 var(--kirei-accent) !important;
}
/* Where the page is from: a little inked chip. */
#identity-box > box, #identity-icon-box, #tracking-protection-icon-container {
  border-radius: 0 !important;
}
#identity-box[pageproxystate="valid"].verifiedDomain > #identity-icon-box,
#identity-box[pageproxystate="valid"] #identity-icon-box:hover {
  background-color: OVERLAY !important;
  outline: 1.5px solid var(--kirei-ink) !important;
  outline-offset: -1.5px !important;
}
#urlbar-input::selection { background-color: ACCENT !important; color: INK !important; }
/* The suggestions: rows square; the chosen one a sticker on the accent. */
.urlbarView-row { border-radius: 0 !important; }
.urlbarView-row-inner { border-radius: 0 !important; }
.urlbarView-row:hover > .urlbarView-row-inner { background-color: HIGHLIGHT !important; }
.urlbarView-row[selected] > .urlbarView-row-inner {
  background-color: ACCENT !important;
  color: INK !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
}
.urlbarView-row[selected] .urlbarView-url, .urlbarView-row[selected] .urlbarView-action {
  color: INK !important;
}
.urlbarView-favicon { border-radius: 0 !important; }
.search-one-offs .searchbar-engine-one-off-item { border-radius: 0 !important; }

/* ── menus and panels: an inked card on a hard shadow ───────────────────── */
menupopup, panel {
  --panel-border-radius: 0 !important;
  --panel-shadow-margin: 6px !important;
  --panel-shadow: 4px 4px 0 var(--kirei-cast) !important;
  --panel-border-color: var(--kirei-ink) !important;
}
menupopup::part(content), panel::part(content), .panel-arrowcontent {
  border: 2px solid var(--kirei-ink) !important;
  border-radius: 0 !important;
  box-shadow: 4px 4px 0 var(--kirei-cast) !important;
}
menuitem, menu, .subviewbutton, .toolbarbutton-1.subviewbutton {
  border-radius: 0 !important;
}
menupopup > :is(menuitem, menu)[_moz-menuactive],
.subviewbutton:not([disabled]):hover {
  background-color: HIGHLIGHT !important;
  color: TEXT !important;
  box-shadow: inset 3px 0 0 ACCENT !important;
}
menuseparator::before, toolbarseparator { border-color: HIGHLIGHT !important; }
.panel-header { border-bottom: 2px solid var(--kirei-ink) !important; }
button, .footer-button, .panel-button, .popup-notification-primary-button {
  border-radius: 0 !important;
}
.popup-notification-primary-button, .footer-button[default], button[default] {
  background-color: ACCENT !important;
  color: INK !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 2px 2px 0 var(--kirei-cast) !important;
}

/* ── the bookmarks bar, the find bar, the sidebar ───────────────────────── */
#PersonalToolbar toolbarbutton.bookmark-item { border-radius: 0 !important; }
#PersonalToolbar toolbarbutton.bookmark-item:hover {
  background-color: OVERLAY !important;
  outline: 1.5px solid var(--kirei-ink) !important;
  outline-offset: -1.5px !important;
}
findbar { border-top: 2px solid var(--kirei-ink) !important; }
.findbar-textbox {
  border-radius: 0 !important;
  border: 2px solid var(--kirei-ink) !important;
  background-color: BASE !important;
}
.findbar-textbox[status="notfound"] { background-color: LOVE !important; color: INK !important; }
#sidebar-main, #sidebar-box { border-inline-end: 2px solid var(--kirei-ink) !important; }
#sidebar-splitter { border: none !important; background: var(--kirei-ink) !important; width: 2px !important; }
/* The sidebar's own expand button keeps no background once it's open. */
#sidebar-button:is([checked], [open], :hover, :active) > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack),
#sidebar-button:is([checked], [open]) {
  background: transparent !important;
  box-shadow: none !important;
  outline: none !important;
  translate: none !important;
}
#sidebar-main moz-button, #sidebar-main .tools-and-extensions moz-button {
  --button-background-color: transparent !important;
  --button-background-color-hover: transparent !important;
  --button-background-color-active: transparent !important;
  --button-background-color-selected: transparent !important;
}
/* The link shown at the foot while pointing at one. */
#statuspanel-label {
  border-radius: 0 !important;
  border: 2px solid var(--kirei-ink) !important;
  background-color: OVERLAY !important;
  color: TEXT !important;
  box-shadow: 3px 3px 0 var(--kirei-cast) !important;
}
/* The page sits under an inked edge. */
#tabbrowser-tabbox { border-top: none !important; }
"#;

/// kirei's own pages in Firefox: the new tab, the home page, a blank page
/// and the private window's, in the theme's colours rather than white.
const CONTENT: &str = r#"
@-moz-document url("about:newtab"), url("about:home"), url("about:blank"),
  url("about:privatebrowsing"), url-prefix("about:preferences") {
  :root, body {
    --newtab-background-color: BASE !important;
    --newtab-background-color-secondary: SURFACE !important;
    --newtab-text-primary-color: TEXT !important;
    --newtab-text-secondary-color: SUBTLE !important;
    --in-content-page-background: BASE !important;
    --in-content-page-color: TEXT !important;
    --in-content-box-background: SURFACE !important;
    --in-content-primary-button-background: ACCENT !important;
    --in-content-primary-button-text-color: INK !important;
    --border-radius-small: 0 !important;
    --border-radius-medium: 0 !important;
    --border-radius-large: 0 !important;
    background-color: BASE !important;
    color: TEXT !important;
    font-family: "FONT", sans-serif !important;
  }
  /* The search box: a sticker. */
  .search-handoff-button, .search-inner-wrapper input, .fake-editable {
    border-radius: 0 !important;
    border: 2px solid INK !important;
    background-color: SURFACE !important;
    box-shadow: 4px 4px 0 CAST !important;
  }
  /* Shortcuts: inked tiles that stamp down when pressed. */
  .top-site-outer .tile, .top-site-outer .top-site-icon {
    border-radius: 0 !important;
    border: 2px solid INK !important;
    background-color: SURFACE !important;
    box-shadow: 3px 3px 0 CAST !important;
    transition: box-shadow 140ms, translate 140ms !important;
  }
  .top-site-outer:hover .tile { box-shadow: 4px 4px 0 ACCENT !important; }
  .top-site-outer:active .tile { translate: 2px 2px; box-shadow: 1px 1px 0 ACCENT !important; }
  .top-site-outer .title { color: SUBTLE !important; }
  /* Cards and widgets: inked squares on the surface. */
  .card-outer, .ds-card, .weather-card, [class*="widget"], .ds-section .card,
  .list-feed, .timer-widget, .clock-widget, .weatherCard {
    border-radius: 0 !important;
  }
  :is(.ds-card, .card-outer, .weather-card, .weatherCard, [class*="widget"]:not([class*="widget"] *)) {
    background-color: SURFACE !important;
    border: 2px solid INK !important;
    box-shadow: 3px 3px 0 CAST !important;
  }
  :root {
    --newtab-background-card-color: SURFACE !important;
    --newtab-element-secondary-color: OVERLAY !important;
    --newtab-element-hover-color: OVERLAY !important;
    --newtab-weather-background-color: SURFACE !important;
    --newtab-button-background: OVERLAY !important;
    --newtab-primary-action-background: ACCENT !important;
  }
  button, .button, .primary, moz-button {
    border-radius: 0 !important;
  }
}
"#;

/// `template` with its colour tokens put in from `job`'s palette.
fn shape(job: &Job<'_>, template: &str) -> String {
    let c = job.colors();
    let ink = c_ink(job).to_string();
    let cast = c.shadow.unwrap_or(c.rose).to_string();
    let font = job.ctx.config.appearance.font.clone();
    // Longer names first, so no token is a piece of another.
    [
        ("HIGHLIGHT", c.highlight_med.to_string()),
        ("SURFACE", c.surface.to_string()),
        ("OVERLAY", c.overlay.to_string()),
        ("SUBTLE", c.subtle.to_string()),
        ("ACCENT", job.accent().to_string()),
        ("BASE", c.base.to_string()),
        ("TEXT", c.text.to_string()),
        ("LOVE", c.love.to_string()),
        ("CAST", cast),
        ("FONT", font),
        ("INK", ink),
    ]
    .iter()
    .fold(template.to_owned(), |sheet, (token, value)| sheet.replace(token, value))
}

/// The stylesheet for kirei's pages in Firefox (`userContent.css`).
pub fn render_content(job: &Job<'_>) -> String {
    format!("/* {} */
{}", job.banner(), shape(job, CONTENT))
}

/// The theme's ink: its own, or the darker of its ground and its words.
fn c_ink(job: &Job<'_>) -> kirei_core::Rgba {
    let c = job.colors();
    c.ink.unwrap_or(if job.theme.is_dark() { c.base } else { c.text })
}

#[cfg(test)]
mod tests {
    use super::{super::sandbox::Sandbox, *};

    #[test]
    fn squares_and_inks_the_interface() {
        let sandbox = Sandbox::new("firefox-shape");
        let sheet = render(&sandbox.job("strawberry-milk"));
        assert!(sheet.contains("--tab-border-radius: 0 !important;"));
        assert!(sheet.contains("--kirei-ink: #"), "{sheet}");
        assert!(sheet.contains("box-shadow: 3px 3px 0 var(--kirei-accent)"));
        let content = render_content(&sandbox.job("strawberry-milk"));
        for text in [&sheet, &content] {
            for token in ["INK", "CAST", "ACCENT", "HIGHLIGHT", "SURFACE", "OVERLAY", "SUBTLE", "BASE", "TEXT", "LOVE", "FONT"] {
                assert!(!text.contains(token), "{token} left in");
            }
            assert_eq!(text.matches('{').count(), text.matches('}').count());
        }
    }

    #[test]
    fn colours_the_interface_from_the_palette() {
        let sandbox = Sandbox::new("firefox-render");
        let moon = render(&sandbox.job("rose-pine-moon"));
        assert!(moon.starts_with("/* Written by `kirei-ctl theme set` — Rosé Pine Moon"));
        assert!(
            moon.contains("  --lwt-accent-color: #232136 !important;\n"),
            "{moon}"
        );
        assert!(moon.contains("  --toolbar-bgcolor: #2a273f !important;\n"));
        assert!(moon.contains("  --toolbar-field-focus-border-color: #ea9a97 !important;\n"));
        let dawn = render(&sandbox.job("rose-pine-dawn"));
        assert!(dawn.contains("  --toolbar-color: #464261 !important;\n"));
        for text in [&moon, &dawn] {
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            // Every declaration got its colour.
            assert!(!text.contains(": ;") && !text.contains(":  !"), "{text}");
        }
    }

    #[test]
    fn says_what_to_add_until_a_profile_imports_it() {
        let mut sandbox = Sandbox::new("firefox-apply");
        assert!(apply(&sandbox.job("rose-pine-moon")).unwrap().absent);
        assert!(
            sandbox
                .read(".local/state/kirei/firefox.css")
                .contains("#232136")
        );

        // Installed, never started.
        sandbox.install("firefox");
        let outcome = apply(&sandbox.job("rose-pine-moon")).unwrap();
        assert!(outcome.note.contains("no profile yet"), "{outcome:?}");
        assert_eq!(outcome.step, None);

        // A profile that does not import it.
        sandbox.write(".config/mozilla/firefox/abc.default/prefs.js", "");
        let css = sandbox.root.join(".local/state/kirei/firefox.css");
        let import = format!("@import url(\"file://{}\");", css.display());
        let step = apply(&sandbox.job("rose-pine-moon")).unwrap().step.unwrap();
        assert!(step.what.contains("about:config"), "{step:?}");
        assert!(step.what.contains("~/.config/mozilla/firefox"), "{step:?}");
        assert_eq!(step.lines, std::slice::from_ref(&import));

        // Imported by a profile's userChrome.css — and only that counts.
        sandbox.write(".config/mozilla/firefox/abc.default/notes.css", &import);
        assert!(
            apply(&sandbox.job("rose-pine-moon"))
                .unwrap()
                .step
                .is_some()
        );
        sandbox.write(
            ".config/mozilla/firefox/abc.default/chrome/userChrome.css",
            &format!("{import}\n"),
        );
        let outcome = apply(&sandbox.job("rose-pine-dawn")).unwrap();
        assert_eq!(outcome.step, None);
        assert!(outcome.note.starts_with("colours updated"), "{outcome:?}");
    }
}
