//! kirei's two themes, compiled into every binary: Vapor Sunset, the
//! night and the default, and Strawberry Milk, the day. There are no
//! others: kirei is drawn for these two, and nothing else is loaded.
//!
//! A theme file (`themes/*.toml` in this crate) is a name, a variant, and
//! a `[colors]` table:
//!
//! ```toml
//! name = "Vapor Sunset"
//! variant = "dark"
//!
//! [colors]
//! base = "#1b1530"
//! # … the other roles, see `Palette`
//! ```
//!
//! The file stem is the theme id (`vapor-sunset.toml` → `vapor-sunset`).

use std::{collections::BTreeMap, fs};

use serde::{Deserialize, Serialize};

use crate::{Error, palette::Palette, paths::Paths};

include!(concat!(env!("OUT_DIR"), "/builtin_themes.rs"));

/// Theme used when nothing else is configured.
pub const DEFAULT_THEME: &str = "vapor-sunset";

/// kirei's themes, in the order it offers them: the night, and the day.
pub const OFFERED: [&str; 2] = ["vapor-sunset", "strawberry-milk"];

/// Whether a theme is dark or light; drives the system colour-scheme preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Dark,
    Light,
}

impl Variant {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// On-disk shape of a theme file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    name: String,
    variant: Variant,
    colors: Palette,
}

/// A loaded theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// Stable identifier (the file stem), used in config and on the CLI.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    pub variant: Variant,
    pub colors: Palette,
}

impl Theme {
    /// Parse theme TOML. `id` is the file stem.
    pub fn parse(id: &str, text: &str) -> Result<Self, Error> {
        let file: ThemeFile = toml::from_str(text).map_err(|err| Error::Parse {
            what: format!("built-in theme `{id}`"),
            message: err.to_string(),
        })?;
        Ok(Self {
            id: id.to_owned(),
            name: file.name,
            variant: file.variant,
            colors: file.colors,
        })
    }

    pub fn is_dark(&self) -> bool {
        self.variant == Variant::Dark
    }
}

/// The themes, keyed by id.
#[derive(Clone, Debug)]
pub struct Registry {
    themes: BTreeMap<String, Theme>,
}

impl Registry {
    /// The themes compiled into the binary. Always contains [`DEFAULT_THEME`].
    pub fn builtin() -> Self {
        let themes = BUILTIN
            .iter()
            .map(|(id, text)| {
                let theme = Theme::parse(id, text)
                    .unwrap_or_else(|err| panic!("built-in themes are validated by tests: {err}"));
                ((*id).to_owned(), theme)
            })
            .collect();
        Self { themes }
    }

    /// The themes to choose between, night first.
    pub fn offered(&self) -> Vec<&Theme> {
        OFFERED.iter().filter_map(|id| self.get(id)).collect()
    }

    /// The offered theme after `id`, round again at the end.
    pub fn next_after(&self, id: &str) -> Option<&Theme> {
        let offered = self.offered();
        let at = offered.iter().position(|theme| theme.id == id).map_or(0, |i| i + 1);
        offered.get(at % offered.len().max(1)).copied()
    }

    pub fn get(&self, id: &str) -> Option<&Theme> {
        self.themes.get(id)
    }

    /// The theme with this id, or the default with a warning if it is unknown.
    pub fn resolve(&self, id: &str) -> (&Theme, Option<String>) {
        match self.get(id) {
            Some(theme) => (theme, None),
            None => (
                self.default_theme(),
                Some(format!(
                    "unknown theme `{id}`, falling back to `{DEFAULT_THEME}`"
                )),
            ),
        }
    }

    pub fn default_theme(&self) -> &Theme {
        self.get(DEFAULT_THEME).expect("default theme is built in")
    }

    /// All themes, ordered by id.
    pub fn iter(&self) -> impl Iterator<Item = &Theme> {
        self.themes.values()
    }

    pub fn len(&self) -> usize {
        self.themes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.themes.is_empty()
    }
}

/// Id recorded by [`set_active`], if any.
pub fn active(paths: &Paths) -> Option<String> {
    let text = fs::read_to_string(paths.active_theme_file()).ok()?;
    let id = text.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

/// Record `id` as the active theme. Running components pick the change up by
/// watching [`Paths::state_dir`]; the write is atomic so they never see a
/// partial file.
pub fn set_active(paths: &Paths, id: &str) -> Result<(), Error> {
    let file = paths.active_theme_file();
    crate::disk::write_atomic(&file, format!("{id}\n").as_bytes(), crate::disk::SHARED)
        .map_err(|source| Error::io(&file, source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    #[test]
    fn builtins_parse_and_include_default() {
        let registry = Registry::builtin();
        assert_eq!(registry.len(), OFFERED.len(), "only kirei's own themes");
        for id in OFFERED {
            assert!(registry.get(id).is_some(), "missing built-in {id}");
        }
        let default = registry.default_theme();
        assert_eq!(default.id, DEFAULT_THEME);
        assert!(default.is_dark());
        assert_eq!(default.colors.base.to_string(), "#1b1530");
        assert!(!registry.get("strawberry-milk").unwrap().is_dark());
        let offered: Vec<&str> = registry.offered().iter().map(|t| t.id.as_str()).collect();
        assert_eq!(offered, OFFERED);
    }

    #[test]
    fn builtin_names_are_distinct() {
        let registry = Registry::builtin();
        let mut names: Vec<&str> = registry.iter().map(|t| t.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), registry.len());
    }

    #[test]
    fn rejects_incomplete_palettes_and_unknown_keys() {
        let moon = BUILTIN
            .iter()
            .find(|(id, _)| *id == DEFAULT_THEME)
            .unwrap()
            .1;
        let missing = moon.replace("iris = \"#a5c8ff\"\n", "");
        assert!(Theme::parse("x", &missing).is_err());
        let extra = format!("{moon}mauve = \"#ffffff\"\n");
        assert!(Theme::parse("x", &extra).is_err());
    }

    #[test]
    fn active_theme_round_trips() {
        let root = test_dir("active");
        let paths = Paths::rooted(&root);
        assert_eq!(active(&paths), None);
        set_active(&paths, "strawberry-milk").unwrap();
        assert_eq!(active(&paths).as_deref(), Some("strawberry-milk"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unknown_ids_resolve_to_default() {
        let registry = Registry::builtin();
        let (theme, warning) = registry.resolve("nope");
        assert_eq!(theme.id, DEFAULT_THEME);
        assert!(warning.is_some());
    }
}
