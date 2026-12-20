//! Git profiles in the window: Settings → Git profiles lists them, makes
//! and changes them (or one from an identity found in your repositories),
//! and a new repository, or "Commit as…", asks which one — unless the
//! folder belongs to one already. The profiles themselves are git config
//! files ([`kirei_fs::profiles`]), so a terminal's git sees the same.

use std::{path::PathBuf, thread};

use kirei_core::style::{opacity, space, type_scale};
use kirei_fs::profiles::{Found, Profile, Profiles};
use kirei_ui::{
    Align, Canvas, Clip, Cx, Key, KeyEvent, Rect, TEXT_TYPES, Text,
    widget::{Form, Interaction, Kind, Note, Part, TextField, field, field::Frame},
};

use super::overlay::{Overlay, Reach};
use super::{Files, Hit, vcs::Vcs};
use crate::jobs::Message;

/// How far below home repositories are looked for.
const DEPTH: usize = 4;
/// A line of the chooser.
const ROW: f32 = 36.0;

/// What's known of the people who commit here, learned on a worker.
#[derive(Clone, Debug, Default)]
pub(super) struct People {
    /// Identities in your repositories.
    pub found: Vec<Found>,
    /// The accounts the GitHub CLI is signed in to.
    pub gh: Vec<String>,
    /// Whether they've been looked for this session.
    pub looked: bool,
}

/// Making or changing a profile.
#[derive(Debug)]
pub(super) struct ProfileForm {
    /// The profile being changed; empty for a new one.
    pub id: String,
    pub label: TextField,
    pub name: TextField,
    pub email: TextField,
    /// The folders whose repositories take it, as typed: `~/youtube, ~/work`.
    pub folders: TextField,
    /// Which of [`Files::logins`] signs in; 0 is none.
    pub account: usize,
    /// 0 label, 1 name, 2 email, 3 the account, 4 folders.
    pub focus: usize,
    pub error: Option<String>,
}

impl ProfileForm {
    fn field(&mut self) -> Option<&mut TextField> {
        match self.focus {
            0 => Some(&mut self.label),
            1 => Some(&mut self.name),
            2 => Some(&mut self.email),
            4 => Some(&mut self.folders),
            _ => None,
        }
    }
}

/// Which profile a repository commits as.
#[derive(Debug)]
pub(super) struct Chooser {
    pub root: PathBuf,
    pub pick: usize,
    /// It was just made.
    pub fresh: bool,
}

/// A line of the chooser, after the profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Other {
    Global,
    JustHere,
}

impl Files {
    /// The accounts a profile can sign in as on GitHub: the one signed in
    /// to here, the GitHub CLI's, and any a profile names.
    pub(super) fn logins(&self) -> Vec<String> {
        let mut logins: Vec<String> = Vec::new();
        let named = self
            .git_facts
            .profiles
            .iter()
            .filter_map(|profile| profile.account.clone());
        for login in self
            .overrides
            .github_account
            .iter()
            .cloned()
            .chain(self.people.gh.iter().cloned())
            .chain(named)
        {
            if !logins.iter().any(|known| known.eq_ignore_ascii_case(&login)) {
                logins.push(login);
            }
        }
        logins
    }

    /// `folder`, with home as `~`.
    pub(super) fn tilde(&self, folder: &std::path::Path) -> String {
        match folder.strip_prefix(&self.home) {
            Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => folder.display().to_string(),
        }
    }

    /// Identities found in your repositories that no profile has yet.
    pub(super) fn unclaimed(&self) -> Vec<&Found> {
        self.people
            .found
            .iter()
            .filter(|found| {
                !self
                    .git_facts
                    .profiles
                    .iter()
                    .any(|profile| profile.email.eq_ignore_ascii_case(&found.email))
            })
            .collect()
    }

    /// Look, on a worker, for who commits in your repositories and which
    /// accounts the GitHub CLI has: once a session.
    pub(super) fn look_for_people(&mut self) {
        if self.people.looked || !self.git_on() {
            return;
        }
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        self.people.looked = true;
        let home = self.home.clone();
        let _ = thread::Builder::new()
            .name("kirei-files-people".to_owned())
            .spawn(move || {
                let gh = crate::forge::gh_accounts("github.com");
                let found = kirei_fs::profiles::find(&home, DEPTH);
                proxy.send(Message::People { found, gh });
            });
    }

    pub(super) fn people_arrived(&mut self, found: Vec<Found>, gh: Vec<String>, cx: &mut Cx<'_>) {
        self.people.found = found;
        self.people.gh = gh;
        cx.redraw();
    }

    /// The form for profile `index`, or a new one (from `found`, if it's
    /// made of an identity found).
    pub(super) fn edit_profile(&mut self, index: Option<usize>, found: Option<Found>) {
        let logins = self.logins();
        let account_of = |login: Option<&str>| {
            login
                .and_then(|login| logins.iter().position(|known| known.eq_ignore_ascii_case(login)))
                .map_or(0, |at| at + 1)
        };
        let shown = |folder: &PathBuf| self.tilde(folder);
        let form = match index.and_then(|index| self.git_facts.profiles.get(index)) {
            Some(profile) => ProfileForm {
                id: profile.id.clone(),
                label: TextField::new(&profile.label),
                name: TextField::new(&profile.name),
                email: TextField::new(&profile.email),
                folders: TextField::new(
                    &profile.folders.iter().map(shown).collect::<Vec<_>>().join(", "),
                ),
                account: account_of(profile.account.as_deref()),
                focus: 0,
                error: None,
            },
            None => {
                let found = found.unwrap_or_default();
                ProfileForm {
                    id: String::new(),
                    label: TextField::new(&found.name),
                    name: TextField::new(&found.name),
                    email: TextField::new(&found.email),
                    folders: TextField::default(),
                    account: account_of(found.github_login()),
                    focus: 0,
                    error: None,
                }
            }
        };
        let mut form = form;
        form.label.select_all();
        self.overlay = Some(Overlay::Vcs(Vcs::Profile(Box::new(form))));
    }

    fn save_profile(&mut self, cx: &mut Cx<'_>) {
        let logins = self.logins();
        let Some(Vcs::Profile(form)) = self.overlay.vcs_mut() else {
            return;
        };
        let profile = Profile {
            id: form.id.clone(),
            label: form.label.text().to_owned(),
            name: form.name.text().to_owned(),
            email: form.email.text().to_owned(),
            account: form.account.checked_sub(1).and_then(|at| logins.get(at).cloned()),
            host: "github.com".to_owned(),
            folders: form
                .folders
                .text()
                .split(',')
                .map(str::trim)
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
                .collect(),
        };
        match Profiles::new().save(&profile) {
            Ok(saved) => {
                self.overlay = None;
                self.learn_git();
                let reach = match saved.folders.len() {
                    0 => String::new(),
                    1 => " · its folder takes it".to_owned(),
                    n => format!(" · its {n} folders take it"),
                };
                self.toast(format!("Profile {} kept{reach}", saved.label), cx);
            }
            Err(err) => form.error = Some(err.to_string()),
        }
        cx.redraw();
    }

    fn delete_profile(&mut self, cx: &mut Cx<'_>) {
        let Some(Vcs::Profile(form)) = self.overlay.vcs_mut() else {
            return;
        };
        if form.id.is_empty() {
            return;
        }
        match Profiles::new().delete(&form.id) {
            Ok(()) => {
                let label = form.label.text().to_owned();
                self.overlay = None;
                self.learn_git();
                self.toast(format!("Profile {label} taken away · its repositories commit as the global identity"), cx);
            }
            Err(err) => form.error = Some(err.to_string()),
        }
        cx.redraw();
    }

    /// Ask who commits in the repository at `root`.
    pub(super) fn choose_profile(&mut self, root: PathBuf, fresh: bool) {
        self.learn_git();
        let profiles = &self.git_facts.profiles;
        let in_use = Profiles::new().in_use(&root, profiles);
        let pick = in_use
            .as_ref()
            .or_else(|| {
                let last = self.overrides.last_profile.as_ref()?;
                profiles.iter().find(|profile| &profile.id == last)
            })
            .and_then(|chosen| profiles.iter().position(|profile| profile.id == chosen.id))
            .unwrap_or(0);
        self.overlay = Some(Overlay::Vcs(Vcs::Choose(Chooser { root, pick, fresh })));
    }

    /// The chooser's lines after the profiles.
    fn others(&self) -> [Other; 2] {
        [Other::Global, Other::JustHere]
    }

    fn choose_line(&mut self, index: usize, cx: &mut Cx<'_>) {
        let Some(Vcs::Choose(chooser)) = self.overlay.vcs() else {
            return;
        };
        let root = chooser.root.clone();
        let place = root
            .file_name()
            .map_or_else(|| root.display().to_string(), |name| name.to_string_lossy().into_owned());
        let profiles = Profiles::new();
        let count = self.git_facts.profiles.len();
        if let Some(profile) = self.git_facts.profiles.get(index).cloned() {
            match profiles.apply(&root, &profile) {
                Ok(()) => {
                    self.overlay = None;
                    self.overrides.last_profile = Some(profile.id.clone());
                    self.save_overrides(cx);
                    let signs = profile
                        .account
                        .as_ref()
                        .map(|login| format!(" · {login} signs in"))
                        .unwrap_or_default();
                    self.toast(format!("Commits in {place} as {}{signs}", profile.label), cx);
                }
                Err(err) => self.toast(format!("Can't set the profile: {err}"), cx),
            }
        } else {
            match self.others().get(index - count) {
                Some(Other::Global) => match profiles.clear(&root) {
                    Ok(()) => {
                        self.overlay = None;
                        let whom = self.git_facts.global.label();
                        self.toast(format!("Commits in {place} as {whom}, the global identity"), cx);
                    }
                    Err(err) => self.toast(format!("Can't change it: {err}"), cx),
                },
                Some(Other::JustHere) => {
                    self.overlay = None;
                    self.edit_identity(kirei_fs::git::Scope::Repository(root));
                }
                None => {}
            }
        }
        self.learn_git();
        cx.redraw();
    }

    /// Keys for the profile form and the chooser. Returns whether one was
    /// open.
    pub(super) fn profile_key(&mut self, key: &KeyEvent, cx: &mut Cx<'_>) -> bool {
        let lines = self.git_facts.profiles.len() + self.others().len();
        let logins = self.logins().len();
        match self.overlay.vcs_mut() {
            Some(Vcs::Choose(chooser)) => match key.key {
                Key::Up | Key::Char('k') => chooser.pick = chooser.pick.checked_sub(1).unwrap_or(lines - 1),
                Key::Down | Key::Char('j') | Key::Tab => chooser.pick = (chooser.pick + 1) % lines,
                Key::Enter => {
                    let pick = chooser.pick;
                    self.choose_line(pick, cx);
                }
                Key::Escape => self.overlay = None,
                _ => {}
            },
            Some(Vcs::Profile(form)) => {
                if key.key == Key::Tab {
                    form.focus = if key.mods.shift { (form.focus + 4) % 5 } else { (form.focus + 1) % 5 };
                } else if form.focus == 3 {
                    // The account: a row of choices.
                    match key.key {
                        Key::Left | Key::Char('h') => form.account = form.account.checked_sub(1).unwrap_or(logins),
                        Key::Right | Key::Char('l') | Key::Char(' ') => form.account = (form.account + 1) % (logins + 1),
                        Key::Enter => form.focus = 4,
                        Key::Escape => self.overlay = None,
                        _ => {}
                    }
                } else if let Some(field) = form.field() {
                    match field.key(key) {
                        field::Response::Submit if form.focus < 4 => form.focus += 1,
                        field::Response::Submit => self.save_profile(cx),
                        field::Response::Cancel => self.overlay = None,
                        field::Response::Copy(text) | field::Response::Cut(text) => cx.copy(Clip::text(&text)),
                        field::Response::Paste => cx.paste(&TEXT_TYPES),
                        _ => form.error = None,
                    }
                }
            }
            _ => return false,
        }
        cx.redraw();
        true
    }

    /// Text pasted into the profile form.
    pub(super) fn profile_paste(&mut self, text: &str) -> bool {
        match self.overlay.vcs_mut() {
            Some(Vcs::Profile(form)) => {
                if let Some(field) = form.field() {
                    field.insert(text);
                }
                true
            }
            _ => false,
        }
    }

    /// A press on the profile form or the chooser. Returns whether one was
    /// open.
    pub(super) fn profile_press(&mut self, hit: Option<&Hit>, cx: &mut Cx<'_>) -> bool {
        match (self.overlay.vcs_mut(), hit) {
            (Some(Vcs::Choose(_)), Some(Hit::FormRow(index))) => {
                let index = *index;
                self.choose_line(index, cx);
            }
            (Some(Vcs::Choose(chooser)), Some(Hit::FormSave)) => {
                let pick = chooser.pick;
                self.choose_line(pick, cx);
            }
            (Some(Vcs::Profile(form)), Some(Hit::FormField(index))) => form.focus = *index,
            (Some(Vcs::Profile(form)), Some(Hit::FormChoice(index))) => {
                form.account = *index;
                form.focus = 3;
            }
            (Some(Vcs::Profile(_)), Some(Hit::FormSave)) => self.save_profile(cx),
            (Some(Vcs::Profile(_)), Some(Hit::FormDelete)) => self.delete_profile(cx),
            (Some(Vcs::Profile(_) | Vcs::Choose(_)), Some(Hit::FormCard)) => {}
            (Some(Vcs::Profile(_) | Vcs::Choose(_)), _) => self.overlay = None,
            _ => return false,
        }
        cx.redraw();
        true
    }

    /// Draw the profile form or the chooser. Returns whether one was up.
    pub(super) fn draw_profiles(&mut self, canvas: &mut Canvas<'_>, bounds: Rect) -> bool {
        match self.overlay.vcs() {
            Some(Vcs::Profile(_)) => self.draw_profile_form(canvas, bounds),
            Some(Vcs::Choose(_)) => self.draw_chooser(canvas, bounds),
            _ => return false,
        }
        true
    }

    fn draw_profile_form(&mut self, canvas: &mut Canvas<'_>, bounds: Rect) {
        let look = self.look();
        let logins = self.logins();
        let mut options: Vec<&str> = vec!["None"];
        options.extend(logins.iter().map(String::as_str));
        let hover = self.hover.clone();
        let Some(Vcs::Profile(form)) = self.overlay.vcs() else {
            return;
        };
        let editing = !form.id.is_empty();
        let title = if editing {
            format!("Profile: {}", form.label.text())
        } else {
            "New profile".to_owned()
        };
        let error = form.error.clone();
        let hint = "Every repository in these folders commits as it, those there now too.";
        let mut card = Form::new(&title)
            .width(560.0)
            .about("Who commits, and which GitHub account pushes and pulls. Kept as a git config file, so git in a terminal uses it too.")
            .part(Part::Field { label: Some("Profile") })
            .part(Part::Field { label: Some("Name") })
            .part(Part::Field { label: Some("Email") })
            .part(Part::Choices {
                label: Some("Signs in as"),
                options: &options,
                chosen: form.account.min(options.len() - 1),
                hovered: match hover {
                    Some(Hit::FormChoice(index)) => Some(index),
                    _ => None,
                },
                enabled: true,
            })
            .part(Part::Field { label: Some("Folders") })
            .note(error.as_deref().map_or(Note::Says(hint), Note::Complains));
        let mut buttons = Vec::new();
        if editing {
            buttons.push(("Delete", Kind::Danger, Hit::FormDelete));
        }
        buttons.push(("Cancel", Kind::Secondary, Hit::FormCancel));
        buttons.push(("Save", Kind::Primary, Hit::FormSave));
        for (label, kind, hit) in &buttons {
            card = card.button(
                label,
                *kind,
                Interaction {
                    hovered: hover.as_ref() == Some(hit),
                    ..Interaction::default()
                },
            );
        }
        let placed = card.draw(canvas, bounds, &look, 1.0);
        let mut hits = vec![(placed.inner.inset(-space::XL), Hit::FormCard)];
        let Some(Vcs::Profile(form)) = self.overlay.vcs_mut() else {
            return;
        };
        let focus = form.focus;
        let fields: [(usize, &mut TextField, &str); 4] = [
            (0, &mut form.label, "Personal, Work…"),
            (1, &mut form.name, "Your name"),
            (2, &mut form.email, "you@example.com"),
            (4, &mut form.folders, "~/work, ~/clients"),
        ];
        for (index, field, hint) in fields {
            let place = placed.parts[index];
            let frame = Frame {
                focused: focus == index,
                filled: !field.is_empty(),
                ..Frame::default()
            };
            let text = frame.draw(canvas, place, &look, look.base);
            field.draw(canvas, text, &field::Style::new(&look, hint), focus == index);
            hits.push((place, Hit::FormField(index)));
        }
        if focus == 3 {
            // The choices have the keyboard: their row is inked.
            canvas.stroke(placed.parts[3].inset(-3.0), 0.0, 2.0, look.accent);
        }
        for &(_, index, pill) in &placed.choices {
            hits.push((pill, Hit::FormChoice(index)));
        }
        self.hits.extend(hits);
        for (rect, (_, _, hit)) in placed.buttons.iter().zip(buttons) {
            self.hits.push((*rect, hit));
        }
    }

    fn draw_chooser(&mut self, canvas: &mut Canvas<'_>, bounds: Rect) {
        let look = self.look();
        let small = self.font(type_scale::SMALL);
        let body = self.font(type_scale::BODY);
        let Some(Vcs::Choose(chooser)) = self.overlay.vcs() else {
            return;
        };
        let place = chooser
            .root
            .file_name()
            .map_or_else(|| chooser.root.display().to_string(), |name| name.to_string_lossy().into_owned());
        let title = format!("Who commits in {place}?");
        let about = if chooser.fresh {
            "A new repository, in a folder no profile has. Choose who commits here, and which account pushes."
        } else {
            "Choose a profile for this repository, or set who commits here alone."
        };
        let pick = chooser.pick;
        let global = self.git_facts.global.label();
        let mut lines: Vec<(String, String)> = self
            .git_facts
            .profiles
            .iter()
            .map(|profile| {
                let note = profile.account.clone().unwrap_or_else(|| profile.email.clone());
                (profile.label.clone(), note)
            })
            .collect();
        lines.push(("The global identity".to_owned(), global));
        lines.push(("Just this repository…".to_owned(), "a name and an email for here alone".to_owned()));
        let hover = self.hover.clone();
        let mut card = Form::new(&title)
            .width(560.0)
            .about(about)
            .part(Part::Space(lines.len() as f32 * ROW));
        for (label, kind, hit) in [("Not now", Kind::Secondary, Hit::FormCancel), ("Use it", Kind::Primary, Hit::FormSave)] {
            card = card.button(label, kind, Interaction { hovered: hover.as_ref() == Some(&hit), ..Interaction::default() });
        }
        let placed = card.draw(canvas, bounds, &look, 1.0);
        let list = placed.parts[0];
        let mut hits = vec![(placed.inner.inset(-space::XL), Hit::FormCard)];
        for (index, (label, note)) in lines.iter().enumerate() {
            let rect = Rect::new(list.x, list.y + index as f32 * ROW, list.w, ROW - 4.0);
            if index == pick {
                kirei_ui::sticker::chosen(canvas, rect.inset(2.0), look.accent.alpha(opacity::TINT), look.accent);
            } else if hover == Some(Hit::FormRow(index)) {
                canvas.fill(rect.inset(2.0), 0.0, look.text.alpha(0.06));
            }
            let inner = rect.inset_xy(space::MD, 0.0);
            canvas.text_in(&Text::new(label, body, look.text).max_width(inner.w * 0.45), inner, Align::Start);
            canvas.text_in(&Text::new(note, small, look.muted).max_width(inner.w * 0.55), inner, Align::End);
            hits.push((rect, Hit::FormRow(index)));
        }
        self.hits.extend(hits);
        for (rect, hit) in placed.buttons.iter().zip([Hit::FormCancel, Hit::FormSave]) {
            self.hits.push((*rect, hit));
        }
    }
}
