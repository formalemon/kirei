//! What you've done: the stars each lesson earned, and the lesson you were
//! on, in `tutor.toml` in kirei's state directory.

use std::{collections::BTreeMap, io, path::PathBuf};

use kirei_core::Paths;

const FILE: &str = "tutor.toml";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    path: Option<PathBuf>,
    /// Stars by lesson, the best so far: one to three.
    stars: BTreeMap<String, u8>,
    /// The lesson open when the window was last closed.
    pub last: Option<String>,
}

impl Progress {
    /// Read what's been saved; nothing yet, or anything unreadable, is a
    /// fresh start.
    pub fn load(paths: &Paths) -> Self {
        let path = paths.state_dir.join(FILE);
        let table: toml::Table = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or_default();
        let stars = table
            .get("stars")
            .and_then(toml::Value::as_table)
            .map(|stars| {
                stars
                    .iter()
                    .filter_map(|(id, n)| Some((id.clone(), u8::try_from(n.as_integer()?).ok()?.min(3))))
                    .collect()
            })
            .unwrap_or_default();
        let last = table.get("last").and_then(toml::Value::as_str).map(str::to_owned);
        Self {
            path: Some(path),
            stars,
            last,
        }
    }

    /// Kept only in memory: for tests and previews.
    #[cfg(test)]
    pub fn none() -> Self {
        Self::default()
    }

    pub fn stars(&self, id: &str) -> u8 {
        self.stars.get(id).copied().unwrap_or(0)
    }

    /// A lesson done with `stars`: kept if it's the best yet.
    pub fn record(&mut self, id: &str, stars: u8) -> io::Result<()> {
        if stars > self.stars(id) {
            self.stars.insert(id.to_owned(), stars);
        }
        self.save()
    }

    pub fn set_last(&mut self, id: &str) -> io::Result<()> {
        if self.last.as_deref() == Some(id) {
            return Ok(());
        }
        self.last = Some(id.to_owned());
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut table = toml::Table::new();
        if let Some(last) = &self.last {
            table.insert("last".to_owned(), toml::Value::String(last.clone()));
        }
        let stars: toml::Table = self.stars.iter().map(|(id, n)| (id.clone(), toml::Value::Integer(i64::from(*n)))).collect();
        table.insert("stars".to_owned(), toml::Value::Table(stars));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let staged = path.with_extension("toml.new");
        std::fs::write(&staged, toml::to_string(&table).map_err(io::Error::other)?)?;
        std::fs::rename(staged, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_and_the_last_lesson_are_kept() {
        let root = std::env::temp_dir().join(format!("kirei-tutor-progress-{}", std::process::id()));
        let paths = Paths::rooted(&root);
        let mut progress = Progress::load(&paths);
        assert_eq!(progress.stars("hjkl"), 0);
        progress.record("hjkl", 2).unwrap();
        progress.record("hjkl", 1).unwrap();
        progress.set_last("words").unwrap();
        let again = Progress::load(&paths);
        assert_eq!(again.stars("hjkl"), 2);
        assert_eq!(again.last.as_deref(), Some("words"));
        let _ = std::fs::remove_dir_all(root);
    }
}
