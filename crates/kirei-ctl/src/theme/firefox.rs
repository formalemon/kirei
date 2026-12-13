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
//! Firefox reads it when it starts. It holds both of kirei's palettes, one
//! for dark and one for light, and Firefox follows the system's scheme as it
//! changes, which kirei sets with the theme: so a switch between Vapor
//! Sunset and Strawberry Milk shows in a running Firefox at once. Anything
//! else (the accent, the font, a new kirei) shows on its next start.
//! Pages are not touched: they are the web's to colour.

use std::path::{Path, PathBuf};

use kirei_core::Variant;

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
        Outcome::done("colours updated; dark and light switch as they run")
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
    format!(
        "/* {banner} */\n\n{palettes}{colours}{shape}",
        banner = job.banner(),
        palettes = palettes(job, ":root"),
        colours = COLOURS,
        shape = with_font(job, SHAPE),
    )
}

/// The palette as CSS variables, `--kirei-base` and so on, for each of dark
/// and light. Firefox follows the system's colour scheme as it changes, and
/// kirei sets that with the theme; so both of kirei's palettes are written —
/// this theme for its own scheme, the offered theme of the other for the
/// other — and a switch between them shows in a running Firefox at once.
fn palettes(job: &Job<'_>, selector: &str) -> String {
    [Variant::Dark, Variant::Light]
        .into_iter()
        .map(|variant| {
            let theme = if job.theme.variant == variant {
                job.theme
            } else {
                job.ctx
                    .themes
                    .offered()
                    .into_iter()
                    .find(|theme| theme.variant == variant)
                    .unwrap_or(job.theme)
            };
            let job = Job { theme, ..*job };
            format!(
                "@media (prefers-color-scheme: {}) {{\n  {selector} {{\n{}  }}\n}}\n",
                variant.name(),
                variables(&job)
            )
        })
        .collect()
}

/// One theme's palette as the variables the sheets are drawn in.
fn variables(job: &Job<'_>) -> String {
    let c = job.colors();
    let accent = job.accent();
    // Words in the accent where it reads on the ground; where it is too pale
    // for that (a light theme's pink), the theme's stronger red.
    let link = if accent.contrast(c.base) >= 3.0 { accent } else { c.love };
    [
        ("base", c.base),
        ("surface", c.surface),
        ("overlay", c.overlay),
        ("muted", c.muted),
        ("subtle", c.subtle),
        ("text", c.text),
        ("love", c.love),
        ("accent", accent),
        ("link", link),
        ("highlight", c.highlight_med),
        ("highlight-high", c.highlight_high),
        ("ink", c_ink(job)),
        ("cast", c.shadow.unwrap_or(c.rose)),
    ]
    .iter()
    .map(|(name, value)| format!("    --kirei-{name}: {value};\n"))
    .collect()
}

/// Firefox's own colours, set from kirei's variables. Firefox has renamed
/// many of them over time (`--toolbox-bgcolor` is `--toolbox-background-color`
/// now), so both names are set where they differ.
const COLOURS: &str = r##"/* ── Firefox's colours, old names and new, from the palette ───────────── */
:root {
  --lwt-accent-color: var(--kirei-base) !important;
  --lwt-accent-color-inactive: var(--kirei-base) !important;
  --lwt-text-color: var(--kirei-text) !important;
  --toolbox-bgcolor: var(--kirei-base) !important;
  --toolbox-bgcolor-inactive: var(--kirei-base) !important;
  --toolbox-background-color: var(--kirei-base) !important;
  --toolbox-background-color-inactive: var(--kirei-base) !important;
  --toolbox-textcolor: var(--kirei-text) !important;
  --toolbox-textcolor-inactive: var(--kirei-subtle) !important;
  --toolbox-text-color: var(--kirei-text) !important;
  --toolbox-text-color-inactive: var(--kirei-subtle) !important;
  --toolbox-text-color-current: var(--kirei-text) !important;
  --tabpanel-background-color: var(--kirei-base) !important;

  --toolbar-bgcolor: var(--kirei-surface) !important;
  --toolbar-background-color: var(--kirei-surface) !important;
  --toolbar-color: var(--kirei-text) !important;
  --toolbar-text-color: var(--kirei-text) !important;
  --toolbarbutton-icon-fill: var(--kirei-subtle) !important;
  --toolbarbutton-icon-fill-attention: var(--kirei-accent) !important;
  --toolbarbutton-hover-background: var(--kirei-overlay) !important;
  --toolbarbutton-background-color-hover: var(--kirei-overlay) !important;
  --toolbarbutton-active-background: var(--kirei-highlight) !important;
  --toolbarbutton-background-color-active: var(--kirei-highlight) !important;
  --toolbarseparator-color: var(--kirei-highlight) !important;
  --tab-selected-bgcolor: var(--kirei-surface) !important;
  --tab-background-color-selected: var(--kirei-surface) !important;
  --tab-selected-textcolor: var(--kirei-text) !important;
  --tab-text-color-selected: var(--kirei-text) !important;
  --tab-text-color: var(--kirei-subtle) !important;
  --tab-text-color-hover: var(--kirei-text) !important;
  --tab-hover-background-color: var(--kirei-overlay) !important;
  --tab-background-color-hover: var(--kirei-overlay) !important;
  --tab-box-shadow-selected: none !important;
  --tab-loading-fill: var(--kirei-accent) !important;
  --tab-attention-dot-color: var(--kirei-accent) !important;
  --tab-dragover-outline-color: var(--kirei-accent) !important;
  --tab-border-color-selected-leading: var(--kirei-accent) !important;
  --tab-border-color-selected-trailing: var(--kirei-accent) !important;
  --chrome-content-separator-color: var(--kirei-ink) !important;
  --tabs-navbar-separator-color: var(--kirei-ink) !important;

  --toolbar-field-background-color: var(--kirei-base) !important;
  --toolbar-field-background-color-focus: var(--kirei-base) !important;
  --toolbar-field-focus-background-color: var(--kirei-base) !important;
  --urlbar-background-color: var(--kirei-base) !important;
  --urlbar-background-color-focus: var(--kirei-base) !important;
  --toolbar-field-color: var(--kirei-text) !important;
  --toolbar-field-focus-color: var(--kirei-text) !important;
  --toolbar-field-text-color-focus: var(--kirei-text) !important;
  --toolbar-field-border-color: var(--kirei-ink) !important;
  --toolbar-field-focus-border-color: var(--kirei-accent) !important;
  --toolbar-field-border-color-focus: var(--kirei-accent) !important;
  --urlbar-box-bgcolor: var(--kirei-overlay) !important;
  --urlbar-box-focus-bgcolor: var(--kirei-overlay) !important;
  --urlbar-box-hover-bgcolor: var(--kirei-highlight) !important;
  --urlbar-box-background-color: var(--kirei-overlay) !important;
  --urlbar-box-background-color-focus: var(--kirei-overlay) !important;
  --urlbar-box-background-color-hover: var(--kirei-highlight) !important;
  --urlbar-box-background-color-active: var(--kirei-highlight-high) !important;
  --urlbar-box-text-color: var(--kirei-text) !important;
  --urlbar-box-text-color-focus: var(--kirei-text) !important;
  --urlbar-box-text-color-hover: var(--kirei-text) !important;
  --urlbar-box-text-color-active: var(--kirei-text) !important;
  --urlbar-popup-url-color: var(--kirei-link) !important;
  --urlbarView-highlight-background: var(--kirei-accent) !important;
  --urlbarView-highlight-color: var(--kirei-ink) !important;
  --urlbarView-hover-background: var(--kirei-overlay) !important;
  --urlbarView-separator-color: var(--kirei-highlight) !important;
  --urlbarview-background-color-selected: var(--kirei-accent) !important;
  --urlbarview-text-color-selected: var(--kirei-ink) !important;
  --urlbarview-background-color-hover: var(--kirei-highlight) !important;
  --urlbarview-separator-color: var(--kirei-highlight) !important;
  --urlbarview-text-color-action: var(--kirei-link) !important;

  --arrowpanel-background: var(--kirei-overlay) !important;
  --arrowpanel-color: var(--kirei-text) !important;
  --arrowpanel-border-color: var(--kirei-ink) !important;
  --arrowpanel-dimmed: var(--kirei-highlight) !important;
  --arrowpanel-dimmed-further: var(--kirei-highlight-high) !important;
  --panel-background-color: var(--kirei-overlay) !important;
  --panel-text-color: var(--kirei-text) !important;
  --panel-border-color: var(--kirei-ink) !important;
  --panel-box-shadow: none !important;
  --panel-separator-color: var(--kirei-highlight) !important;
  --panel-disabled-color: var(--kirei-muted) !important;
  --panel-footer-background-color: var(--kirei-surface) !important;
  --popup-background-color: var(--kirei-overlay) !important;
  --popup-border-color: var(--kirei-ink) !important;
  --menu-background-color: var(--kirei-overlay) !important;
  --menu-color: var(--kirei-text) !important;
  --menu-border-color: var(--kirei-ink) !important;
  --menuitem-hover-background-color: var(--kirei-highlight) !important;
  --menuitem-disabled-color: var(--kirei-muted) !important;
  --text-color-disabled: var(--kirei-muted) !important;

  --sidebar-background-color: var(--kirei-base) !important;
  --sidebar-text-color: var(--kirei-text) !important;
  --sidebar-border-color: var(--kirei-ink) !important;

  --focus-outline-color: var(--kirei-accent) !important;
  --focus-outline: 2px solid var(--kirei-accent) !important;
  --color-accent-primary: var(--kirei-accent) !important;
  --color-accent-primary-hover: var(--kirei-accent) !important;
  --color-accent-primary-active: var(--kirei-accent) !important;
  --border-color-selected: var(--kirei-accent) !important;
  --button-primary-bgcolor: var(--kirei-accent) !important;
  --button-primary-color: var(--kirei-ink) !important;
  --button-background-color-primary: var(--kirei-accent) !important;
  --button-background-color-primary-hover: var(--kirei-accent) !important;
  --button-background-color-primary-active: var(--kirei-accent) !important;
  --button-background-color-primary-selected: var(--kirei-accent) !important;
  --button-text-color-primary: var(--kirei-ink) !important;
  --button-text-color-primary-hover: var(--kirei-ink) !important;
  --button-text-color-primary-active: var(--kirei-ink) !important;
  --button-text-color-primary-selected: var(--kirei-ink) !important;
  --attention-dot-color: var(--kirei-accent) !important;
  --button-attention-dot-color: var(--kirei-accent) !important;
  --uei-button-attention-dot-color: var(--kirei-accent) !important;
  --link-color: var(--kirei-link) !important;
  --text-color-error: var(--kirei-love) !important;
  --input-background-color: var(--kirei-base) !important;
  --input-text-color: var(--kirei-text) !important;
  --input-border-color: var(--kirei-ink) !important;
  --background-color-box: var(--kirei-surface) !important;
  --card-background-color: var(--kirei-surface) !important;
  --dialog-background-color: var(--kirei-surface) !important;
  --table-header-background-color: var(--kirei-accent) !important;
  --table-header-text-color: var(--kirei-ink) !important;
}

#navigator-toolbox {
  background-color: var(--kirei-base) !important;
  color: var(--kirei-text) !important;
  border-bottom-color: var(--kirei-ink) !important;
}

#nav-bar,
#PersonalToolbar,
findbar {
  background-color: var(--kirei-surface) !important;
  color: var(--kirei-text) !important;
}

#sidebar-box,
sidebar-main,
#sidebar-container {
  background-color: var(--kirei-base) !important;
  background-image: none !important;
  color: var(--kirei-text) !important;
}

menupopup,
panel {
  --panel-background: var(--kirei-overlay) !important;
  --panel-color: var(--kirei-text) !important;
  --panel-border-color: var(--kirei-ink) !important;
}

::selection {
  background-color: var(--kirei-accent);
  color: var(--kirei-ink);
}
"##;

/// kirei's shape for Firefox's interface: square, inked, on hard shadows;
/// Archivo for its words; quick, small motion. `FONT` is put in by
/// [`with_font`]; the colours are the variables of [`palettes`].
const SHAPE: &str = r##"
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
  --kirei-quick: 140ms cubic-bezier(0.2, 0.9, 0.3, 1);
}

/* Archivo for the browser's own words, as for the rest of kirei. */
:root, #navigator-toolbox, menupopup, panel, .tab-label, #urlbar-input {
  font-family: "FONT", sans-serif !important;
}

#tabbrowser-tabs[orient="horizontal"] .tab-background { margin-block: 6px !important; }
/* ── the tab strip ──────────────────────────────────────────────────────── */
#TabsToolbar { padding-inline: 6px !important; }
#tabbrowser-tabs[orient="horizontal"] .tabbrowser-tab { padding-inline: 3px !important; }
.tab-background {
  border-radius: 0 !important;
  transition: background-color var(--kirei-quick), box-shadow var(--kirei-quick),
    translate var(--kirei-quick) !important;
}
.tabbrowser-tab:not([selected]):hover .tab-background {
  background-color: var(--kirei-overlay) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
}
/* The tab in front is a sticker, on the accent's shadow. */
.tabbrowser-tab[selected] .tab-background {
  background-color: var(--kirei-surface) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 3px 3px 0 var(--kirei-accent) !important;
}
.tabbrowser-tab[selected] .tab-label { font-weight: 700 !important; color: var(--kirei-text) !important; }
.tabbrowser-tab:not([selected]) .tab-label { color: var(--kirei-subtle) !important; }
/* Pressed: stamped down onto its shadow. */
.tabbrowser-tab:active .tab-background {
  translate: 2px 2px !important;
  box-shadow: 1px 1px 0 var(--kirei-accent) !important;
}
.tab-close-button {
  border-radius: 0 !important;
  width: 20px !important; height: 20px !important; padding: 4px !important;
}
.tab-close-button:hover { background-color: var(--kirei-love) !important; fill: var(--kirei-ink) !important; }
/* A tab playing sound, or wanting attention: a dot of the accent. */
.tab-icon-overlay[soundplaying] { fill: var(--kirei-accent) !important; }
.tabbrowser-tab[attention] .tab-background,
.tabbrowser-tab[titlechanged] .tab-background {
  background-image: linear-gradient(to top, var(--kirei-accent) 0 3px, transparent 3px) !important;
}

/* ── toolbar buttons: square, a sticker under the pointer, stamped when
   pressed ─────────────────────────────────────────────────────────────── */
toolbarbutton .toolbarbutton-icon, toolbarbutton .toolbarbutton-badge-stack,
toolbarbutton .toolbarbutton-text {
  border-radius: 0 !important;
  transition: background-color var(--kirei-quick), box-shadow var(--kirei-quick),
    translate var(--kirei-quick) !important;
}
:is(#nav-bar, #TabsToolbar, #vertical-tabs) toolbarbutton:not([disabled]):hover > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack) {
  background-color: var(--kirei-overlay) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 2px 2px 0 var(--kirei-cast) !important;
}
:is(#nav-bar, #TabsToolbar, #vertical-tabs) toolbarbutton:not([disabled]):is(:active, [open]) > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack) {
  background-color: var(--kirei-accent) !important;
  fill: var(--kirei-ink) !important;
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
  background-color: var(--kirei-base) !important;
  box-shadow: 3px 3px 0 var(--kirei-cast) !important;
  transition: box-shadow var(--kirei-quick) !important;
}
#urlbar[focused] > :is(#urlbar-background, .urlbar-background) {
  outline: none !important;
  box-shadow: 4px 4px 0 var(--kirei-accent) !important;
}
#urlbar[open] > :is(#urlbar-background, .urlbar-background) {
  background-color: var(--kirei-overlay) !important;
  box-shadow: 5px 5px 0 var(--kirei-accent) !important;
}
/* Where the page is from: a little inked chip. */
#identity-box > box, #identity-icon-box, #tracking-protection-icon-container {
  border-radius: 0 !important;
}
#identity-box[pageproxystate="valid"].verifiedDomain > #identity-icon-box,
#identity-box[pageproxystate="valid"] #identity-icon-box:hover {
  background-color: var(--kirei-overlay) !important;
  outline: 1.5px solid var(--kirei-ink) !important;
  outline-offset: -1.5px !important;
}
#urlbar-input::selection { background-color: var(--kirei-accent) !important; color: var(--kirei-ink) !important; }
/* The suggestions: rows square; the chosen one a sticker on the accent. */
.urlbarView-row { border-radius: 0 !important; }
.urlbarView-row-inner { border-radius: 0 !important; }
.urlbarView-row:hover > .urlbarView-row-inner { background-color: var(--kirei-highlight) !important; }
.urlbarView-row[selected] > .urlbarView-row-inner {
  background-color: var(--kirei-accent) !important;
  color: var(--kirei-ink) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
}
.urlbarView-row[selected] .urlbarView-url, .urlbarView-row[selected] .urlbarView-action {
  color: var(--kirei-ink) !important;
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
  background-color: var(--kirei-highlight) !important;
  color: var(--kirei-text) !important;
  box-shadow: inset 3px 0 0 var(--kirei-accent) !important;
}
menuseparator::before, toolbarseparator { border-color: var(--kirei-highlight) !important; }
.panel-header { border-bottom: 2px solid var(--kirei-ink) !important; }
button, .footer-button, .panel-button, .popup-notification-primary-button {
  border-radius: 0 !important;
}
.popup-notification-primary-button, .footer-button[default], button[default] {
  background-color: var(--kirei-accent) !important;
  color: var(--kirei-ink) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
  box-shadow: 2px 2px 0 var(--kirei-cast) !important;
}

/* ── the bookmarks bar, the find bar, the sidebar ───────────────────────── */
#PersonalToolbar toolbarbutton.bookmark-item { border-radius: 0 !important; }
#PersonalToolbar toolbarbutton.bookmark-item:hover {
  background-color: var(--kirei-overlay) !important;
  outline: 1.5px solid var(--kirei-ink) !important;
  outline-offset: -1.5px !important;
}
findbar { border-top: 2px solid var(--kirei-ink) !important; }
.findbar-textbox {
  border-radius: 0 !important;
  border: 2px solid var(--kirei-ink) !important;
  background-color: var(--kirei-base) !important;
}
.findbar-textbox[status="notfound"] { background-color: var(--kirei-love) !important; color: var(--kirei-ink) !important; }
sidebar-main, #sidebar-box { border-inline-end: 2px solid var(--kirei-ink) !important; }
#sidebar-splitter { border: none !important; background: var(--kirei-ink) !important; width: 2px !important; }
/* The sidebar's own expand button keeps no background once it's open. */
#sidebar-button:is([checked], [open], :hover, :active) > :is(.toolbarbutton-icon, .toolbarbutton-badge-stack),
#sidebar-button:is([checked], [open]) {
  background: transparent !important;
  box-shadow: none !important;
  outline: none !important;
  translate: none !important;
}
sidebar-main moz-button, sidebar-main .tools-and-extensions moz-button {
  --button-background-color: transparent !important;
  --button-background-color-hover: transparent !important;
  --button-background-color-active: transparent !important;
  --button-background-color-selected: transparent !important;
}
/* The link shown at the foot while pointing at one. */
#statuspanel-label {
  border-radius: 0 !important;
  border: 2px solid var(--kirei-ink) !important;
  background-color: var(--kirei-overlay) !important;
  color: var(--kirei-text) !important;
  box-shadow: 3px 3px 0 var(--kirei-cast) !important;
}
/* The page sits under an inked edge. */
#tabbrowser-tabbox { border-top: none !important; }

/* ── vertical tabs ─────────────────────────────────────────────────────── */
/* The page's edge: one inked line beside the tabs, as under the toolbar. */
.browserContainer { border: none !important; }
#sidebar-launcher-splitter {
  border: none !important;
  background: linear-gradient(to left, var(--kirei-ink) 2px, transparent 2px) !important;
}
/* The new tab button, under the pointer, is a tab: the whole row a tile,
   not its little icon. */
#vertical-tabs #tabs-newtab-button {
  border-radius: 0 !important;
  transition: background-color var(--kirei-quick) !important;
}
#vertical-tabs #tabs-newtab-button:not([disabled]):hover {
  background-color: var(--kirei-overlay) !important;
  outline: 2px solid var(--kirei-ink) !important;
  outline-offset: -2px !important;
}
#vertical-tabs #tabs-newtab-button > .toolbarbutton-icon {
  background: none !important; outline: none !important; box-shadow: none !important;
}

/* The search engine's chip in the address bar: square, as the rest. */
#urlbar-searchmode-switcher, #searchmode-switcher-chicklet, .searchmode-switcher-chicklet {
  border-radius: 0 !important;
}
"##;

/// kirei's own pages in Firefox: the new tab, the home page, a blank page,
/// the private window's and the settings, in the theme's colours rather than
/// white. `PALETTES` is put in by [`render_content`].
const CONTENT: &str = r##"
@-moz-document url("about:newtab"), url("about:home"), url("about:blank"),
  url("about:privatebrowsing"), url-prefix("about:preferences") {
PALETTES
  :root, :host {
    --background-color-canvas: var(--kirei-base) !important;
    --background-color-box: var(--kirei-surface) !important;
    --background-color-box-info: var(--kirei-overlay) !important;
    --background-color-list-item-hover: var(--kirei-overlay) !important;
    --card-background-color: var(--kirei-surface) !important;
    --card-border-color: var(--kirei-ink) !important;
    --dialog-background-color: var(--kirei-surface) !important;
    --dialog-border-color: var(--kirei-ink) !important;
    --popup-background-color: var(--kirei-overlay) !important;
    --popup-border-color: var(--kirei-ink) !important;
    --text-color: var(--kirei-text) !important;
    --text-color-deemphasized: var(--kirei-subtle) !important;
    --text-color-list-item-hover: var(--kirei-text) !important;
    --icon-color: var(--kirei-text) !important;
    --icon-color-accent-primary-desaturated: var(--kirei-subtle) !important;
    --color-accent-primary: var(--kirei-accent) !important;
    --color-accent-primary-hover: var(--kirei-accent) !important;
    --color-accent-primary-active: var(--kirei-accent) !important;
    --color-accent-primary-selected: var(--kirei-accent) !important;
    --text-color-accent-primary-selected: var(--kirei-ink) !important;
    --border-color: var(--kirei-highlight) !important;
    --border-color-deemphasized: var(--kirei-highlight) !important;
    --border-color-interactive: var(--kirei-ink) !important;
    --border-color-interactive-hover: var(--kirei-ink) !important;
    --border-color-interactive-active: var(--kirei-ink) !important;
    --border-color-selected: var(--kirei-accent) !important;
    --focus-outline-color: var(--kirei-accent) !important;
    --link-color: var(--kirei-link) !important;
    --link-color-hover: var(--kirei-link) !important;
    --link-color-active: var(--kirei-link) !important;
    --link-color-visited: var(--kirei-link) !important;
    --input-background-color: var(--kirei-base) !important;
    --input-text-color: var(--kirei-text) !important;
    --input-border-color: var(--kirei-ink) !important;
    --button-background-color-hover: var(--kirei-overlay) !important;
    --button-background-color-active: var(--kirei-highlight) !important;
    --button-background-color-selected: var(--kirei-highlight) !important;
    --button-text-color: var(--kirei-text) !important;
    --button-text-color-hover: var(--kirei-text) !important;
    --button-text-color-active: var(--kirei-text) !important;
    --button-border-color: var(--kirei-ink) !important;
    --button-border-color-hover: var(--kirei-ink) !important;
    --button-border-color-active: var(--kirei-ink) !important;
    --button-background-color-primary: var(--kirei-accent) !important;
    --button-background-color-primary-hover: var(--kirei-accent) !important;
    --button-background-color-primary-active: var(--kirei-accent) !important;
    --button-background-color-primary-selected: var(--kirei-accent) !important;
    --button-text-color-primary: var(--kirei-ink) !important;
    --button-text-color-primary-hover: var(--kirei-ink) !important;
    --button-text-color-primary-active: var(--kirei-ink) !important;
    --button-text-color-primary-selected: var(--kirei-ink) !important;
    --button-border-color-primary: var(--kirei-ink) !important;
    --card-header-background-color-hover: var(--kirei-overlay) !important;
    --card-header-background-color-active: var(--kirei-highlight) !important;
    --in-content-page-background: var(--kirei-base) !important;
    --in-content-page-color: var(--kirei-text) !important;
    --in-content-box-background: var(--kirei-surface) !important;
    --in-content-primary-button-background: var(--kirei-accent) !important;
    --in-content-primary-button-text-color: var(--kirei-ink) !important;
    --border-radius-small: 0 !important;
    --border-radius-medium: 0 !important;
    --border-radius-large: 0 !important;
    --border-radius-circle: 0 !important;
  }
  :root, body {
    --newtab-background-color: var(--kirei-base) !important;
    --newtab-background-color-secondary: var(--kirei-surface) !important;
    --newtab-text-primary-color: var(--kirei-text) !important;
    --newtab-text-secondary-color: var(--kirei-subtle) !important;
    background-color: var(--kirei-base) !important;
    color: var(--kirei-text) !important;
    font-family: "FONT", sans-serif !important;
  }
  /* The search box: a sticker. */
  .search-handoff-button, .search-inner-wrapper input, .fake-editable {
    border-radius: 0 !important;
    border: 2px solid var(--kirei-ink) !important;
    background-color: var(--kirei-surface) !important;
    box-shadow: 4px 4px 0 var(--kirei-cast) !important;
  }
  /* Shortcuts: inked tiles that stamp down when pressed. */
  .top-site-outer .tile, .top-site-outer .top-site-icon {
    border-radius: 0 !important;
    border: 2px solid var(--kirei-ink) !important;
    background-color: var(--kirei-surface) !important;
    box-shadow: 3px 3px 0 var(--kirei-cast) !important;
    transition: box-shadow 140ms, translate 140ms !important;
  }
  .top-site-outer:hover .tile { box-shadow: 4px 4px 0 var(--kirei-accent) !important; }
  .top-site-outer:active .tile { translate: 2px 2px; box-shadow: 1px 1px 0 var(--kirei-accent) !important; }
  .top-site-outer .title { color: var(--kirei-subtle) !important; }
  /* Cards and widgets: inked squares on the surface. */
  .card-outer, .ds-card, .weather-card, [class*="widget"], .ds-section .card,
  .list-feed, .timer-widget, .clock-widget, .weatherCard {
    border-radius: 0 !important;
  }
  :is(.ds-card, .card-outer, .weather-card, .weatherCard, [class*="widget"]:not([class*="widget"] *)) {
    background-color: var(--kirei-surface) !important;
    border: 2px solid var(--kirei-ink) !important;
    box-shadow: 3px 3px 0 var(--kirei-cast) !important;
  }
  :root {
    --newtab-background-card-color: var(--kirei-surface) !important;
    --newtab-element-secondary-color: var(--kirei-overlay) !important;
    --newtab-element-hover-color: var(--kirei-overlay) !important;
    --newtab-weather-background-color: var(--kirei-surface) !important;
    --newtab-button-background: var(--kirei-overlay) !important;
    --newtab-primary-action-background: var(--kirei-accent) !important;
  }
  button, .button, .primary, moz-button {
    border-radius: 0 !important;
  }
}
"##;

/// `template` with the interface's font put in.
fn with_font(job: &Job<'_>, template: &str) -> String {
    template.replace("FONT", &job.ctx.config.appearance.font)
}

/// The stylesheet for kirei's pages in Firefox (`userContent.css`).
pub fn render_content(job: &Job<'_>) -> String {
    let palettes = palettes(job, ":root")
        .lines()
        .map(|line| format!("  {line}\n"))
        .collect::<String>();
    format!(
        "/* {} */\n{}",
        job.banner(),
        with_font(job, CONTENT).replace("PALETTES\n", &palettes)
    )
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
            for token in ["FONT", "PALETTES"] {
                assert!(!text.contains(token), "{token} left in");
            }
            assert_eq!(text.matches('{').count(), text.matches('}').count());
        }
    }

    #[test]
    fn colours_the_interface_from_the_palette() {
        let sandbox = Sandbox::new("firefox-render");
        let moon = render(&sandbox.job("vapor-sunset"));
        assert!(moon.starts_with("/* Written by `kirei-ctl theme set` — Vapor Sunset"));
        assert!(moon.contains("  --lwt-accent-color: var(--kirei-base) !important;\n"));
        // Old names and new: Firefox renamed them.
        assert!(moon.contains("  --toolbox-bgcolor: var(--kirei-base) !important;\n"));
        assert!(moon.contains("  --toolbox-background-color: var(--kirei-base) !important;\n"));
        let dawn = render(&sandbox.job("strawberry-milk"));
        for text in [&moon, &dawn] {
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            // Every declaration got its colour.
            assert!(!text.contains(": ;") && !text.contains(":  !"), "{text}");
        }
    }

    /// The palette for dark and the palette for light, whichever theme is
    /// set: Firefox picks between them as the system's scheme changes.
    #[test]
    fn holds_both_palettes_so_a_switch_shows_at_once() {
        let sandbox = Sandbox::new("firefox-both");
        for id in ["vapor-sunset", "strawberry-milk"] {
            let job = sandbox.job(id);
            for text in [render(&job), render_content(&job)] {
                let dark = text.find("@media (prefers-color-scheme: dark)").expect("dark");
                let light = text.find("@media (prefers-color-scheme: light)").expect("light");
                assert!(dark < light);
                let (night, day) = (&text[dark..light], &text[light..]);
                assert!(night.contains("--kirei-base: #1b1530;"), "{id}: {night}");
                assert!(night.contains("--kirei-accent: #ffb3d9;"), "{id}");
                assert!(day.contains("--kirei-base: #fff4f5;"), "{id}: {day}");
                assert!(day.contains("--kirei-cast: #3d2830;"), "{id}");
            }
        }
        // The light theme's pink is too pale for words on its ground; its
        // links are in its red instead.
        let day = render(&sandbox.job("strawberry-milk"));
        assert!(day.contains("--kirei-link: #d9667f;"), "{day}");
        assert!(day.contains("--kirei-link: #ffb3d9;"), "{day}");
    }

    /// Rules for the tab strip along the top are kept to it: on vertical
    /// tabs, an inline padding pushed each tab wider than the sidebar and
    /// its sticker off centre against the edge.
    #[test]
    fn keeps_the_horizontal_tab_strip_rules_to_it() {
        let sandbox = Sandbox::new("firefox-vertical");
        let sheet = render(&sandbox.job("vapor-sunset"));
        assert!(!sheet.contains("\n.tabbrowser-tab { padding-inline"), "{sheet}");
        assert!(sheet.contains("#tabbrowser-tabs[orient=\"horizontal\"] .tabbrowser-tab { padding-inline"));
        // The sidebar is `sidebar-main`, an element without an id.
        assert!(!sheet.contains("#sidebar-main"));
    }

    /// With `KIREI_PREVIEW` set to a directory, the sheets for each theme
    /// are written there, to try in a Firefox profile.
    #[test]
    fn preview() {
        let Ok(dir) = std::env::var("KIREI_PREVIEW") else {
            return;
        };
        let sandbox = Sandbox::new("firefox-preview");
        let job = sandbox.job("vapor-sunset");
        let dir = std::path::Path::new(&dir);
        std::fs::write(dir.join("kirei.css"), render(&job)).unwrap();
        std::fs::write(dir.join("kirei-content.css"), render_content(&job)).unwrap();
    }

    #[test]
    fn says_what_to_add_until_a_profile_imports_it() {
        let mut sandbox = Sandbox::new("firefox-apply");
        assert!(apply(&sandbox.job("vapor-sunset")).unwrap().absent);
        assert!(
            sandbox
                .read(".local/state/kirei/firefox.css")
                .contains("#1b1530")
        );

        // Installed, never started.
        sandbox.install("firefox");
        let outcome = apply(&sandbox.job("vapor-sunset")).unwrap();
        assert!(outcome.note.contains("no profile yet"), "{outcome:?}");
        assert_eq!(outcome.step, None);

        // A profile that does not import it.
        sandbox.write(".config/mozilla/firefox/abc.default/prefs.js", "");
        let css = sandbox.root.join(".local/state/kirei/firefox.css");
        let import = format!("@import url(\"file://{}\");", css.display());
        let step = apply(&sandbox.job("vapor-sunset")).unwrap().step.unwrap();
        assert!(step.what.contains("about:config"), "{step:?}");
        assert!(step.what.contains("~/.config/mozilla/firefox"), "{step:?}");
        assert_eq!(step.lines, std::slice::from_ref(&import));

        // Imported by a profile's userChrome.css — and only that counts.
        sandbox.write(".config/mozilla/firefox/abc.default/notes.css", &import);
        assert!(
            apply(&sandbox.job("vapor-sunset"))
                .unwrap()
                .step
                .is_some()
        );
        sandbox.write(
            ".config/mozilla/firefox/abc.default/chrome/userChrome.css",
            &format!("{import}\n"),
        );
        let outcome = apply(&sandbox.job("strawberry-milk")).unwrap();
        assert_eq!(outcome.step, None);
        assert!(outcome.note.starts_with("colours updated"), "{outcome:?}");
    }
}
