# Changelog

What changed that you would notice, newest first, a line or two each.
Each change worth mentioning adds a line under **Unreleased**; a release
moves those lines under its version and date. The wiki has the details of
every part: <https://github.com/formalemon/kirei/wiki>.

## Unreleased

### Files (`kirei-files`)

- **Git profiles**: who commits and which GitHub account pushes, together,
  under Settings → Git profiles. Kept as git config files in
  `~/.config/git/profiles`, so a terminal's git uses them too. A
  profile's folders take it for every repository in them; Settings lists
  the identities your repositories already use, to make profiles of.
- **A new repository asks who commits** there, unless its folder belongs
  to a profile; **Commit as…** in the branch menu asks the same.
- **Two accounts on one forge**: git's token comes from the account a
  repository's profile names, from Files' own sign-in or the GitHub CLI's.
- **A tidier look**: section headings in capitals with a rule (sidebar
  and Settings), an inked meter for how full a drive is, and the branch and
  *Empty the trash* as D tags.

### The viewer (`kirei-view`)

- **A settings panel** (`s`, or the speed and **CC** buttons on a video's
  controls), with two pages. **Player**: volume, speed from ¼ to 2× with
  voices keeping their pitch, how far a skip goes (1 to 30 seconds),
  repeat, and a frame at a time. **Captions**: position, size, colour,
  background, edge and font. Both are kept for every video, in
  `~/.local/state/kirei/viewer.toml` and `captions.toml`.
- **Captions from an `.srt` file**: `c` turns them on or off (asking for a
  file the first time), `C` chooses another. Drag them, or press
  `Shift`+arrows on the Captions page, to put them anywhere on the video.
- **More keys for videos**: `Shift`+`Left`/`Right` skip, `,` and `.` step
  a frame, `[` `]` (or `<` `>`) change the speed, `Up`/`Down` and the
  wheel the volume, `m` mutes.

## 2026-12-13

- **Screenshots and screen recordings** (`kirei-shot`): one picker for
  both, on `Print` and `Mod+Shift+S` (`Shift+Print` to record). The shot
  is saved and already on the clipboard. Choosing the whole screen no
  longer traps the picker.
- **kirei tutor**: learn Vim's motions by catching butterflies, eleven
  lessons, checked against Neovim itself.
- **The cat turns the page** when the theme changes.
- **Running apps follow a theme switch**: Firefox, GTK 3 and 4, and Qt
  change as they run.
- **Workspace tiles fan out** from the current one on the bar.
- **The battery's charge limit**: an optional udev rule stops charging at
  80 %, and the bar shows the battery as held. See
  `config/system/README.md`.
- The README is the overview and the wiki the deep dive; issues have
  forms (bug, idea, look). Tests run on every push, and a release packs
  `kirei` itself, with a link for every part.

## 2026-12-12

- **Themes turn like pages**: `Mod+Shift+L` and `Mod+Shift+H` (these were
  the monitor focus keys; `Mod+Shift+`arrows still are).
- The living wallpaper does less each frame (a 1080p frame from about 5 ms
  to under 3). The old curtain splash and the default wallpaper go.

## 2026-12-07

- **A new cat** on the bar while the machine is kept awake, never the same
  twice, and asleep where it stood when keep-awake ends.
- **Two themes, and only two**: Vapor Sunset (the default) and Strawberry
  Milk.
- The consoles follow the theme; the boot menu builds again; the wallpaper
  shows behind the workspaces; keys for keep awake (`Mod+Shift+A`) and
  the colour picker (`Mod+Shift+X`).

## 2026-12-06: kirei

enso (the shell) and sumi (the dotfiles) become **kirei**: one repository,
one program with every part a subcommand (`kirei bar`, `kirei view`, …),
one install, and one design language (`DESIGN.md`): ink outlines, hard
shadows, square corners, stickers and stamps, no blur. Settings in one
window (`Mod+Comma`), live voxel wallpapers, the stage on the bar, and
the look carried into GTK, Qt and Firefox.

## Before kirei

Up to enso v0.7.3 (2026-11-29); see
[enso's releases](https://github.com/formalemon/enso/releases) and
[sumi](https://github.com/formalemon/sumi). Their history is kept in this
repository's.
