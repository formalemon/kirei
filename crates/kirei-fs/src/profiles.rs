//! Git profiles: who you are, and which account signs in, kept as git's
//! own config files so they hold from a terminal as well as from Files.
//!
//! Git has no profiles, but it can include one config file in another.
//! Each profile is a small file in `~/.config/git/profiles`:
//!
//! ```ini
//! [kirei "profile"]
//!     label = Vector Brief
//!     folder = /home/me/youtube
//! [user]
//!     name = Vector Brief
//!     email = 1234+VectorBrief@users.noreply.github.com
//! [credential "https://github.com"]
//!     username = VectorBriefStudio
//! ```
//!
//! A repository takes a profile by including its file (`include.path` in
//! its own config). A profile's folders take it for every repository under
//! them, made before or after, through `includeIf "gitdir:…"` in the
//! global config. The credential username is what lets one helper (Files',
//! or gh's) give the right account's token on a host with two.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use crate::git::{failure, git, run};

/// The section that marks a file as a profile, and holds its own details.
const OWN: &str = "kirei.profile";

/// A profile, as its file has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Its file's name without `.gitconfig`: a slug of the label.
    pub id: String,
    /// What to call it: "Personal", "Vector Brief".
    pub label: String,
    pub name: String,
    pub email: String,
    /// The account that signs in, on `host`, if one is chosen.
    pub account: Option<String>,
    pub host: String,
    /// Every repository under these takes the profile.
    pub folders: Vec<PathBuf>,
}

impl Profile {
    /// `Vector Brief <me@example.com>`.
    pub fn identity(&self) -> String {
        format!("{} <{}>", self.name, self.email)
    }

    /// Whether `dir` is in one of its folders.
    pub fn covers(&self, dir: &Path) -> bool {
        self.folders.iter().any(|folder| dir.starts_with(folder))
    }
}

/// Where the profiles are, and the global config their folders go in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profiles {
    pub dir: PathBuf,
    pub global: PathBuf,
}

impl Profiles {
    /// The usual places: `$XDG_CONFIG_HOME/git/profiles`, and the global
    /// config git itself writes to (`~/.gitconfig` if it's there, else
    /// `$XDG_CONFIG_HOME/git/config`).
    pub fn new() -> Self {
        let home = crate::places::home();
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let dotfile = home.join(".gitconfig");
        Self {
            dir: config.join("git").join("profiles"),
            global: if dotfile.exists() {
                dotfile
            } else {
                config.join("git").join("config")
            },
        }
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.gitconfig"))
    }

    /// Every profile, by label.
    pub fn list(&self) -> Vec<Profile> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut found: Vec<Profile> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "gitconfig"))
            .filter_map(|path| read(&path))
            .collect();
        found.sort_by_key(|profile| profile.label.to_lowercase());
        found
    }

    /// Write `profile` (a new one if its id is empty, named after its
    /// label), and put its folders in the global config. Returns it as
    /// written.
    pub fn save(&self, profile: &Profile) -> io::Result<Profile> {
        let label = profile.label.trim();
        let (name, email) = (profile.name.trim(), profile.email.trim());
        if label.is_empty() {
            return Err(io::Error::other("a name for the profile, please"));
        }
        if name.is_empty() || !email.contains('@') {
            return Err(io::Error::other("a name, and an email with an @, please"));
        }
        fs::create_dir_all(&self.dir)?;
        let id = if profile.id.is_empty() {
            self.fresh_id(label)
        } else {
            profile.id.clone()
        };
        let mut saved = Profile {
            id,
            label: label.to_owned(),
            name: name.to_owned(),
            email: email.to_owned(),
            account: profile
                .account
                .as_deref()
                .map(str::trim)
                .filter(|account| !account.is_empty())
                .map(str::to_owned),
            host: if profile.host.trim().is_empty() {
                "github.com".to_owned()
            } else {
                profile.host.trim().to_owned()
            },
            folders: Vec::new(),
        };
        for folder in &profile.folders {
            let folder = absolute(folder);
            if !saved.folders.contains(&folder) {
                saved.folders.push(folder);
            }
        }
        // Written whole, beside the old one, then swapped in.
        let file = self.file(&saved.id);
        let fresh = file.with_extension("gitconfig.new");
        fs::write(&fresh, "# A git profile, kept by kirei-files (Settings → Git profiles).\n")?;
        let set = |key: &str, value: &str| {
            run(&self.dir, &["config", "--file", path_str(&fresh)?, "--add", key, value]).map(drop)
        };
        set(&format!("{OWN}.label"), &saved.label)?;
        for folder in &saved.folders {
            set(&format!("{OWN}.folder"), path_str(folder)?)?;
        }
        set("user.name", &saved.name)?;
        set("user.email", &saved.email)?;
        if let Some(account) = &saved.account {
            set(&format!("credential.https://{}.username", saved.host), account)?;
        }
        fs::rename(&fresh, &file)?;
        self.place(&file, &saved.folders)?;
        Ok(saved)
    }

    /// Take a profile away: its file, and its folders from the global
    /// config. Repositories that included it go back to the global
    /// identity (git passes over an include that isn't there).
    pub fn delete(&self, id: &str) -> io::Result<()> {
        let file = self.file(id);
        self.place(&file, &[])?;
        match fs::remove_file(&file) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }

    /// Make the global config include `file` for exactly `folders`.
    fn place(&self, file: &Path, folders: &[PathBuf]) -> io::Result<()> {
        let global = path_str(&self.global)?;
        let target = path_str(file)?;
        if let Some(parent) = self.global.parent() {
            fs::create_dir_all(parent)?;
        }
        // What includes it now.
        let listed = git(
            &self.dir,
            &["config", "--file", global, "--get-regexp", r"^includeif\..*\.path$"],
        )?;
        for line in String::from_utf8_lossy(&listed.stdout).lines() {
            let Some((key, value)) = line.split_once(' ') else {
                continue;
            };
            if value == target {
                let output = git(
                    &self.dir,
                    &["config", "--file", global, "--fixed-value", "--unset-all", key, value],
                )?;
                if !output.status.success() && output.status.code() != Some(5) {
                    return Err(failure(&output));
                }
            }
        }
        for folder in folders {
            // A trailing slash: everything under the folder.
            let key = format!("includeIf.gitdir:{}/.path", path_str(folder)?.trim_end_matches('/'));
            run(&self.dir, &["config", "--file", global, "--add", &key, target])?;
        }
        Ok(())
    }

    fn fresh_id(&self, label: &str) -> String {
        let base = slug(label);
        let mut id = base.clone();
        let mut n = 2;
        while self.file(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }

    /// Have the repository at `root` use `profile`: include its file, in
    /// place of any other profile's, and let go of its own identity and
    /// anything that stops git asking for a token (an empty helper).
    pub fn apply(&self, root: &Path, profile: &Profile) -> io::Result<()> {
        self.clear(root)?;
        let file = self.file(&profile.id);
        run(root, &["config", "--local", "--add", "include.path", path_str(&file)?]).map(drop)
    }

    /// Stop the repository at `root` using any profile of its own (one of
    /// its folders' may still reach it).
    pub fn clear(&self, root: &Path) -> io::Result<()> {
        let unset = |args: &[&str]| -> io::Result<()> {
            let output = git(root, args)?;
            // 5: nothing of the kind was set.
            if output.status.success() || output.status.code() == Some(5) {
                Ok(())
            } else {
                Err(failure(&output))
            }
        };
        let includes = git(root, &["config", "--local", "--get-all", "include.path"])?;
        for value in String::from_utf8_lossy(&includes.stdout).lines() {
            if Path::new(value).starts_with(&self.dir) {
                unset(&["config", "--local", "--fixed-value", "--unset-all", "include.path", value])?;
            }
        }
        unset(&["config", "--local", "--unset-all", "user.name"])?;
        unset(&["config", "--local", "--unset-all", "user.email"])?;
        // An empty helper in the repository forgets the global ones, so
        // no account could be asked for: it goes.
        let helpers = git(
            root,
            &["config", "--local", "--get-regexp", r"^credential\..*\.helper$"],
        )?;
        for line in String::from_utf8_lossy(&helpers.stdout).lines() {
            let (key, value) = line.split_once(' ').unwrap_or((line, ""));
            if value.is_empty() {
                unset(&["config", "--local", "--unset-all", key])?;
            }
        }
        Ok(())
    }

    /// The profile the repository at `root` commits as, if its identity
    /// comes from one: its own include, or one of a profile's folders.
    pub fn in_use(&self, root: &Path, profiles: &[Profile]) -> Option<Profile> {
        let output = run(root, &["config", "--show-origin", "--get", "user.email"]).ok()?;
        let text = String::from_utf8_lossy(&output);
        let origin = text.split('\t').next()?.strip_prefix("file:")?;
        let id = Path::new(origin)
            .strip_prefix(&self.dir)
            .ok()?
            .file_stem()?
            .to_string_lossy()
            .into_owned();
        profiles.iter().find(|profile| profile.id == id).cloned()
    }
}

impl Default for Profiles {
    fn default() -> Self {
        Self::new()
    }
}

/// A profile from its file; `None` for a file that isn't one.
fn read(path: &Path) -> Option<Profile> {
    let output = run(
        path.parent()?,
        &["config", "--file", path.to_str()?, "--includes", "--list"],
    )
    .ok()?;
    let mut profile = Profile {
        id: path.file_stem()?.to_string_lossy().into_owned(),
        host: "github.com".to_owned(),
        ..Profile::default()
    };
    let mut seen = false;
    for line in String::from_utf8_lossy(&output).lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "kirei.profile.label" => {
                seen = true;
                profile.label = value.to_owned();
            }
            "kirei.profile.folder" => profile.folders.push(PathBuf::from(value)),
            "user.name" => profile.name = value.to_owned(),
            "user.email" => profile.email = value.to_owned(),
            _ => {
                if let Some(host) = key
                    .strip_prefix("credential.https://")
                    .and_then(|rest| rest.strip_suffix(".username"))
                {
                    profile.host = host.to_owned();
                    profile.account = Some(value.to_owned());
                }
            }
        }
    }
    if profile.label.is_empty() {
        profile.label = profile.id.clone();
    }
    seen.then_some(profile)
}

/// `Vector Brief` → `vector-brief`.
fn slug(label: &str) -> String {
    let mut slug = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "profile".to_owned()
    } else {
        slug.to_owned()
    }
}

/// `~/youtube` and `youtube/` read as people mean them.
fn absolute(folder: &Path) -> PathBuf {
    let text = folder.to_string_lossy();
    let text = text.trim().trim_end_matches('/');
    let path = match text.strip_prefix('~') {
        Some(rest) => crate::places::home().join(rest.trim_start_matches('/')),
        None => PathBuf::from(text),
    };
    std::path::absolute(&path).unwrap_or(path)
}

fn path_str(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::other(format!("{} isn't UTF-8", path.display())))
}

/// An identity found committing in repositories, to make a profile of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub email: String,
    /// The repositories that commit as it.
    pub repositories: Vec<PathBuf>,
}

impl Found {
    /// The account a GitHub `noreply` address names, if it's one:
    /// `1234+VectorBriefStudio@users.noreply.github.com`.
    pub fn github_login(&self) -> Option<&str> {
        let local = self.email.strip_suffix("@users.noreply.github.com")?;
        Some(local.split_once('+').map_or(local, |(_, login)| login))
    }
}

/// Folders not worth walking into for repositories.
const PASS_OVER: [&str; 4] = ["node_modules", "target", "venv", "__pycache__"];

/// The identities repositories under `home` commit as, at most `depth`
/// folders down, the most used first. Hidden folders are passed over.
pub fn find(home: &Path, depth: usize) -> Vec<Found> {
    let mut repos = Vec::new();
    walk(home, depth, &mut repos);
    let mut by_email: BTreeMap<String, Found> = BTreeMap::new();
    for repo in repos {
        let get = |key: &str| {
            run(&repo, &["config", "--get", key])
                .ok()
                .map(|out| String::from_utf8_lossy(&out).trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let (Some(name), Some(email)) = (get("user.name"), get("user.email")) else {
            continue;
        };
        let found = by_email.entry(email.to_lowercase()).or_insert_with(|| Found {
            name,
            email,
            repositories: Vec::new(),
        });
        found.repositories.push(repo);
    }
    let mut found: Vec<Found> = by_email.into_values().collect();
    found.sort_by_key(|found| std::cmp::Reverse(found.repositories.len()));
    found
}

fn walk(dir: &Path, depth: usize, repos: &mut Vec<PathBuf>) {
    if dir.join(".git").exists() {
        repos.push(dir.to_owned());
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || PASS_OVER.contains(&name.as_ref()) {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(&entry.path(), depth - 1, repos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(test: &str) -> (PathBuf, Profiles) {
        let root = std::env::temp_dir().join(format!("kirei-fs-profiles-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let profiles = Profiles {
            dir: root.join("profiles"),
            global: root.join("gitconfig"),
        };
        (root, profiles)
    }

    fn work(root: &Path, profiles: &Profiles) -> PathBuf {
        let work = root.join("work").join("site");
        fs::create_dir_all(&work).unwrap();
        run(&work, &["init", "--quiet"]).unwrap();
        // Nothing of the machine's own in the way: the test's global config.
        let _ = profiles;
        work
    }

    #[test]
    fn labels_make_file_names() {
        assert_eq!(slug("Vector Brief"), "vector-brief");
        assert_eq!(slug("  Work: V4C!  "), "work-v4c");
        assert_eq!(slug("ä"), "profile");
    }

    #[test]
    fn a_profile_is_written_read_and_taken_away() {
        let (root, profiles) = place("written");
        let made = profiles
            .save(&Profile {
                label: "Vector Brief".into(),
                name: "Vector Brief".into(),
                email: "1+VectorBriefStudio@users.noreply.github.com".into(),
                account: Some("VectorBriefStudio".into()),
                folders: vec![root.join("work")],
                ..Profile::default()
            })
            .unwrap();
        assert_eq!(made.id, "vector-brief");
        assert_eq!(profiles.list(), vec![made.clone()]);
        let global = fs::read_to_string(&profiles.global).unwrap();
        assert!(global.contains("gitdir:") && global.contains("vector-brief.gitconfig"), "{global}");
        // Saved again with no folders: the include goes.
        let again = profiles.save(&Profile { folders: Vec::new(), ..made.clone() }).unwrap();
        assert_eq!(again.id, "vector-brief");
        let global = fs::read_to_string(&profiles.global).unwrap();
        assert!(!global.contains("vector-brief"), "{global}");
        // A second of the same label gets a name of its own.
        let twin = profiles.save(&Profile { id: String::new(), ..made.clone() }).unwrap();
        assert_eq!(twin.id, "vector-brief-2");
        profiles.delete(&twin.id).unwrap();
        profiles.delete(&made.id).unwrap();
        assert!(profiles.list().is_empty());
        assert!(profiles.save(&Profile { label: "x".into(), name: "x".into(), email: "nope".into(), ..Profile::default() }).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_repository_takes_a_profile_and_lets_it_go() {
        let (root, profiles) = place("apply");
        let repo = work(&root, &profiles);
        run(&repo, &["config", "--local", "user.name", "Old"]).unwrap();
        run(&repo, &["config", "--local", "credential.https://github.com.helper", ""]).unwrap();
        let made = profiles
            .save(&Profile {
                label: "Work".into(),
                name: "Work Me".into(),
                email: "me@work.example".into(),
                account: Some("worker".into()),
                ..Profile::default()
            })
            .unwrap();
        profiles.apply(&repo, &made).unwrap();
        let get = |key: &str| String::from_utf8(run(&repo, &["config", "--get", key]).unwrap()).unwrap();
        assert_eq!(get("user.email").trim(), "me@work.example");
        assert_eq!(get("credential.https://github.com.username").trim(), "worker");
        assert!(run(&repo, &["config", "--local", "--get", "credential.https://github.com.helper"]).is_err());
        assert_eq!(profiles.in_use(&repo, std::slice::from_ref(&made)).map(|p| p.id), Some("work".into()));
        profiles.clear(&repo).unwrap();
        assert_eq!(profiles.in_use(&repo, &[made]), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn noreply_addresses_name_their_account() {
        let found = Found {
            email: "359726060+VectorBriefStudio@users.noreply.github.com".into(),
            ..Found::default()
        };
        assert_eq!(found.github_login(), Some("VectorBriefStudio"));
        let plain = Found { email: "me@example.com".into(), ..Found::default() };
        assert_eq!(plain.github_login(), None);
    }

    #[test]
    fn identities_are_found_in_repositories() {
        let (root, profiles) = place("find");
        let repo = work(&root, &profiles);
        run(&repo, &["config", "--local", "user.name", "Finder"]).unwrap();
        run(&repo, &["config", "--local", "user.email", "finder@example.com"]).unwrap();
        fs::create_dir_all(root.join("work/.hidden/.git")).unwrap();
        let found = find(&root, 3);
        let me = found.iter().find(|found| found.email == "finder@example.com").unwrap();
        assert_eq!(me.repositories, vec![repo]);
        assert!(found.iter().all(|found| found.repositories.iter().all(|r| !r.to_string_lossy().contains(".hidden"))));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folders_cover_what_is_under_them() {
        let profile = Profile { folders: vec![PathBuf::from("/home/me/youtube")], ..Profile::default() };
        assert!(profile.covers(Path::new("/home/me/youtube/site")));
        assert!(!profile.covers(Path::new("/home/me/youtube-old")));
    }
}
