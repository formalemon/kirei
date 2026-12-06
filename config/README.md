# kirei

Dotfiles for `ren@kiri`: Niri on Arch, dressed in Rosé Pine Moon — and,
if you want it, the [kirei](https://github.com/formalemon/kirei) desktop (bar,
launcher, control center, notifications, wallpaper, power menu, lock, file
manager, image viewer, password prompt, keyring, what's playing, clipboard
history, night light, login screen). The dotfiles stand on their own: each kirei tool
adds its part only when it's picked at install.

Each directory here is one directory of `~/.config`, linked into place.

```
niri/                 the compositor
  config.kdl            entry point: only a list of includes (the few kirei
                        parts that must come first, then core/, then kirei/)
  core/                 niri on its own, needing nothing else
    outputs.kdl           monitors
    input.kdl             keyboard, touchpad, mouse
    layout.kdl            gaps, column widths, ring and shadow geometry
    theme.kdl             colours, from theme/ (kirei-ctl, if picked, writes
                          the live ones)
    rules.kdl             window and layer rules
    session.kdl           cursor behaviour, screenshots, overlays
    binds.kdl             keys (volume through wpctl, media keys through
                          busctl to the first MPRIS player)
  kirei/                 what each kirei tool adds: what it starts, its keys,
                        its rules — bar, launch, ctl, notify, wall, power,
                        lock, files, auth, play (Mod+P and the media
                        keys), clip (Mod+Ctrl+V), dusk; included only for
                        the tools picked (keyring and view have none)
    first/                what a tool must say before core/: the screens
                          the control center keeps (niri reads the first
                          section it finds for a screen)
bash/                 the shell, pure bash: nothing to install
  profile               login shells: PATH, editor, INPUTRC (~/.bash_profile)
  rc                    interactive shells: history, colours (~/.bashrc)
  inputrc               editing: Tab cycles completions, Ctrl+arrows by word
  prompt                path, git state, time taken, exit status — see below
  aliases               shorthands
fontconfig/           sans-serif and monospace: the fonts kirei is set to
                      (kirei writes them), then Adwaita for what they lack,
                      then Noto Color Emoji
alacritty/            the terminal: padding, translucency, a blinking bar
                      cursor; colours from theme/, then kirei's over them
nvim/                 Neovim, one module per concern; plugins through vim.pack,
                      pinned in nvim-pack-lock.json
  lua/kirei/             options, keys, autocmds, the theme (rose-pine, from
                        kirei), a statusline of its own, tree-sitter
                        (nvim-treesitter), the working directory following
                        the project, mini.pick, mini.diff, nvim-tree, LSP
                        with built-in completion, key hints when you pause
                        (mini.clue), and a start screen: an ensō and your
                        recent projects
  lsp/                  a file per language server; each starts only when
                        its program is installed
firefox/              Firefox's interface, linked into each profile
  userChrome.css        imports the colours (theme/'s, then kirei's from
                        kirei.css, which install links to where kirei writes
                        them); rules of your own below
  user.js               the preference that lets it be styled
theme/                the colours, without kirei
  rose-pine-moon.toml   the palette, in kirei's own theme format
  templates/            alacritty, Firefox, and niri, colours by role
  render                writes their colour files from the palette (install
                        runs it; --check only looks)
kirei/                 kirei's settings (linked only if a tool is picked)
  config.toml           the fonts, the cursor, the wallpaper
  wallpapers/           pictures kirei-wall shows
system/               how the machine starts, for root to set up by hand:
                      the boot menu, a small initramfs, a quiet boot, the
                      splash, the login screen (install never runs these);
                      ./system/check says what's still to do
```

## Install

```sh
git clone https://github.com/formalemon/kirei ~/dev/kirei
~/dev/kirei/install                     # link everything, then ask about kirei
~/dev/kirei/install --kirei              # …all the kirei tools, without asking
~/dev/kirei/install --kirei=bar,files    # …just these
~/dev/kirei/install --no-kirei           # …none: the dotfiles alone
~/dev/kirei/install --kirei-dev          # kirei built from ~/dev/kirei, for working on it
```

`install` links each directory into `~/.config` (and the two bash files into
`~`, the only names bash reads), makes the directories the configs expect
(`~/Pictures/Screenshots`), and fetches the cursor and the fonts. Then it
asks about kirei: **Y**es, all of it (the default), **n**o, or **s**ome — one
question per tool, your last answers the defaults. For the tools picked it
puts kirei's release on `PATH` — the newest of the series `install` names
(0.7: whichever v0.7.x is newest), fetched into `~/.local/share/kirei/release`
and checked against the checksum published with it — links
`kirei/`, writes
`~/.local/state/kirei/niri-kirei.kdl` (the list of `niri/kirei/` parts niri
includes), has GTK import the control center's colours, and lets kirei-files
set itself up as every app's file chooser and what folders open in
(`kirei-files portal enable`), kirei-view as what pictures and videos open
in (`kirei-view enable`), kirei-listen as what sound files open in
(`kirei-listen enable`), and kirei-keyring as the session's keyring
(`kirei-keyring enable`). With
kirei-greet it runs `kirei-greet enable`, which readies the login screen and
prints the few lines root has to run; kirei runs nothing as root. Tools
dropped on a later run are taken away again. It can be run again at any
time; it never overwrites a file that is not its own.

Working on kirei itself, `--kirei-dev` builds the picked tools from
`~/dev/kirei` (or `$KIREI`) and puts those on `PATH` instead, ahead of the
release; the choice is remembered, and `--kirei-release` goes back. A new
kirei release reaches a machine when the pin in `install` (two lines) moves
to it and `install` runs again.

The cursor and the fonts come from their authors' own GitHub releases, not
packages: [Bibata Modern Ice](https://github.com/ful1e5/Bibata_Cursor/releases)
into `~/.local/share/icons`, and Google Sans —
[Flex](https://github.com/googlefonts/googlesans-flex/releases) for the
interface, [Code](https://github.com/googlefonts/googlesans-code/releases)
for the terminal, both under the SIL Open Font License — into
`~/.local/share/fonts`, with [Noto Color
Emoji](https://github.com/googlefonts/noto-emoji) (the font file of a tagged
release, same licence) behind them for emoji. `install` downloads the pinned versions, checks each
against the SHA-256 written in the script, and unpacks it with `bsdtar`
(pacman's own libarchive). kirei then tells every program to use them
(`font`, `mono_font`, and `cursor` in `kirei/config.toml`).

## Keys worth knowing

With the kirei tools (each key comes with its tool):

| Key | Does |
| --- | --- |
| `Mod+Space` | launcher (`kirei-launch`) |
| `Mod+C` | control center (`kirei-ctl`) |
| `Mod+Shift+E` | power menu (`kirei-power`): lock, sleep, log out, restart, shut down |
| `Mod+Ctrl+V` | clipboard history (`kirei-clip`): Enter copies the one chosen |
| `Super+Alt+L` | lock (`kirei-lock`) — also by itself after 5 minutes alone, and before sleep |
| `Mod+E` | files (`kirei-files`) |
| `Mod+T` / `Mod+B` | terminal / browser |
| `Print` / `Mod+Shift+S` | screenshot: drag a box, Space for the whole screen |
| Display key | the control center's Displays page (kept for next time) |
| Calculator key | the launcher, ready for a sum |
| Keyboard light keys | the keyboard's light, its level on the bar |
| `Mod+Shift+/` | every binding |

## Changing the look

- **Wallpaper:** drop a picture in `kirei/wallpapers/` and name it in
  `kirei/config.toml`, per theme if you like. `kirei-wall list` shows which
  theme gets which.
- **Colours:** `kirei-ctl theme set <id>` recolours kirei, niri, Alacritty,
  Neovim, GTK dialogs, Firefox, and the shell prompt together. Without
  kirei they are `theme/rose-pine-moon.toml`'s: change it and run
  `theme/render` (or install). If it no longer matches kirei's own
  rose-pine-moon, install adds it to kirei as the theme `kirei` and picks it.
- **Cursor:** `cursor` and `cursor_size` in `kirei/config.toml`, or
  `kirei-ctl cursor set <name> [size]` to try one; `kirei-ctl cursor` lists
  what is installed. niri, GTK, and everything else follow at once.
  niri picks the palette up from `~/.local/state/kirei/niri.kdl`, which
  kirei-ctl writes; `niri/theme.kdl` is the fallback until it exists.

## The prompt

```
~/dev/kirei   main ⇡1 +2 !1 ?3   12s
❯
```

The path (the last three directories of a deep one), then — in a git
repository — the branch, commits ahead ⇡ and behind ⇣, staged +, changed !,
untracked ?, stashed ≡, conflicts ✖, and a rebase or merge under way. After
a command that took over two seconds, how long; after one that failed, ✘
and its status or signal, and the ❯ turns red. Over SSH it starts with
user@host; in a Python virtualenv, or with jobs in the background, it says
so.

Every colour is one of the terminal's sixteen, so it follows
`kirei-ctl theme set`. It is pure bash: outside a repository it runs nothing,
inside one a single `git status` (a few milliseconds).
