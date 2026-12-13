//! A recording rolling: kept as one small file in the state directory by
//! the recorder (`kirei-shot`), for the bar to show how long it has run.
//! Like keep-awake, neither side needs the other.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Paths, disk};

/// File name inside the state directory.
const FILE: &str = "film";

/// A recording that is rolling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Film {
    /// When it started, in seconds since the Unix epoch.
    pub since: u64,
    /// The file it goes into.
    pub path: PathBuf,
    /// Whether the sound it takes is silenced; `None` when it takes none.
    pub muted: Option<bool>,
}

impl Film {
    /// The recording rolling now, if one is.
    pub fn read(paths: &Paths) -> Option<Self> {
        Self::parse(&fs::read_to_string(paths.state_dir.join(FILE)).ok()?)
    }

    /// Say this recording is rolling.
    pub fn write(&self, paths: &Paths) -> io::Result<()> {
        fs::create_dir_all(&paths.state_dir)?;
        let sound = match self.muted {
            None => "",
            Some(false) => "sound\n",
            Some(true) => "muted\n",
        };
        let text = format!("{}\n{}\n{sound}", self.since, self.path.display());
        disk::write_atomic(&paths.state_dir.join(FILE), text.as_bytes(), 0o644)
    }

    /// Say nothing is rolling.
    pub fn clear(paths: &Paths) {
        let _ = fs::remove_file(paths.state_dir.join(FILE));
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let since = lines.next()?.trim().parse().ok()?;
        let path = Path::new(lines.next().unwrap_or("").trim()).to_owned();
        let muted = match lines.next().map(str::trim) {
            Some("sound") => Some(false),
            Some("muted") => Some(true),
            _ => None,
        };
        Some(Self { since, path, muted })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_written_read_and_cleared() {
        let root = crate::test_dir("film");
        let paths = Paths::rooted(&root);
        assert_eq!(Film::read(&paths), None);
        let film = Film {
            since: 1_765_000_000,
            path: PathBuf::from("/home/me/Videos/Recording.mp4"),
            muted: None,
        };
        film.write(&paths).unwrap();
        assert_eq!(Film::read(&paths), Some(film.clone()));
        for muted in [Some(false), Some(true)] {
            let film = Film { muted, ..film.clone() };
            film.write(&paths).unwrap();
            assert_eq!(Film::read(&paths), Some(film));
        }
        Film::clear(&paths);
        assert_eq!(Film::read(&paths), None);
        let _ = fs::remove_dir_all(&root);
    }
}
