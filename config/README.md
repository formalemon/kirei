# config

Everything around kirei: niri, the shell, the terminal, Neovim, Firefox,
the fonts and the cursor, in kirei's two palettes (Vapor Sunset, the
default, and Strawberry Milk). `./install` at the top of the repository
links it all into place, builds kirei, and wires every part of it into
niri.

Each directory here is one directory of `~/.config`, linked into place.

```
niri/                 the compositor
  config.kdl            entry point: only a list of includes (the few kirei
                        parts that must come first, then core/, then kirei/)
  core/                 niri on its own, needing nothing else
    outputs.kdl           monitors
    input.kdl             keyboard, touchpad, mouse
    layout.kdl            gaps, column widths, ring and shadow geometry
    theme.kdl             colours, from theme/ (kirei-ctl writes the live
                          ones over them)
    rules.kdl             window and layer rules
    session.kdl           cursor behaviour, screenshots, overlays
    binds.kdl             keys (volume through wpctl, media keys through
                          busctl to the first MPRIS player)
  kirei/                what each kirei part adds: what it starts, its keys,
                        its rules — bar, launch, ctl, notify, wall, power,
                        lock, files, auth, keyring, play (Mod+P and the
                        media keys), clip (Mod+Ctrl+V), dusk, settings
                        (Mod+Comma); install includes every one there is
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
theme/                the colours until kirei has written its own
  templates/            alacritty, Firefox, and niri, colours by role
  render                writes their colour files from Vapor Sunset (the
                        theme file kirei is built with, in
                        crates/kirei-core/themes/); install runs it,
                        --check only looks
kirei/                kirei's settings
  config.toml           the fonts, the cursor, the wallpaper
  wallpapers/           pictures kirei-wall shows
system/               how the machine starts, for root to set up by hand:
                      the boot menu, a small initramfs, a quiet boot, the
                      splash, the login screen (install never runs these);
                      ./system/check says what's still to do
```

## Install

```sh
git clone https://github.com/formalemon/kirei ~/kirei
~/kirei/install
```

`install` links each directory into `~/.config` (and the two bash files into
`~`, the only names bash reads), writes the colour files above, makes the
directories the configs expect (`~/Pictures/Screenshots`), and fetches the
cursor and the fonts. Then it builds kirei from this checkout, copies it to
`~/.local/share/kirei/bin/kirei` with a `kirei-<part>` link to it for each
part in `~/.local/bin`, links `kirei/`, writes
`~/.local/state/kirei/niri-kirei.kdl` (the list of `niri/kirei/` parts niri
includes), and has GTK import the control center's colours. It lets
kirei-files set itself up as every app's file chooser and what folders open
in (`kirei-files portal enable`), kirei-view as what pictures and videos
open in, kirei-listen as what sound files open in, and kirei-keyring as the
session's keyring. With kirei-greet it runs `kirei-greet enable`, which
readies the login screen and prints the few lines root has to run; kirei
runs nothing as root. Last it sets the theme: Vapor Sunset, unless
Strawberry Milk is chosen already.

It can be run again at any time. It never overwrites a file that is not its
own, and takes away only what it put there itself: links to files here that
are gone.

The cursor and the fonts come from their authors' own releases, not
packages: [Bibata Modern Ice](https://github.com/ful1e5/Bibata_Cursor/releases)
into `~/.local/share/icons`, and
[Archivo](https://github.com/Omnibus-Type/Archivo) for the interface and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) for the
terminal, both under the SIL Open Font License, into `~/.local/share/fonts`,
with [Noto Color Emoji](https://github.com/googlefonts/noto-emoji) (the font
file of a tagged release, same licence) behind them for emoji. `install`
downloads the pinned versions, checks each against the SHA-256 written in
the script, and unpacks it with `bsdtar` (pacman's own libarchive). kirei
then tells every program to use them (`font`, `mono_font`, and `cursor` in
`kirei/config.toml`). The glyphs (the prompt's, and behind every font)
come from Symbols Nerd Font, which pacman has: `pacman -S
ttf-nerd-fonts-symbols`; `install` says if it's missing.

## Keys worth knowing

With the kirei tools (each key comes with its tool):

| Key | Does |
| --- | --- |
| `Mod+Space` | launcher (`kirei-launch`) |
| `Mod+C` | control center (`kirei-ctl`) |
| `Mod+Comma` | every setting, in one window (`kirei-settings`) |
| `Mod+N` | the notifications that came in (`kirei-notify`) |
| `Mod+P` | what's playing (`kirei-play`) |
| `Mod+Shift+A` | keep awake, or not: the cat wakes on the bar |
| `Mod+Shift+X` | pick a colour from the screen: its hex is copied |
| `Mod+Shift+E` | power menu (`kirei-power`): lock, sleep, log out, restart, shut down |
| `Mod+Ctrl+V` | clipboard history (`kirei-clip`): Enter copies the one chosen |
| `Super+Alt+L` | lock (`kirei-lock`) — also by itself after 5 minutes alone, and before sleep |
| `Mod+E` | files (`kirei-files`) |
| `Mod+T` / `Mod+B` | terminal / browser |
| `Print` / `Mod+Shift+S` | screenshot: drag a box, or click for the whole screen |
| `Shift+Print` / `Mod+Alt+S` | record the screen; again to stop (`Mod+Alt+M` mutes it) |
| Display key | the control center's Displays page (kept for next time) |
| Calculator key | the launcher, ready for a sum |
| Keyboard light keys | the keyboard's light, its level on the bar |
| `Mod+Shift+/` | every binding |

## Changing the look

- **Wallpaper:** drop a picture in `kirei/wallpapers/` and name it in
  `kirei/config.toml`, per theme if you like. `kirei-wall list` shows which
  theme gets which.
- **Colours:** `kirei-ctl theme set vapor-sunset` (or `strawberry-milk`, or
  `kirei-ctl theme next`) recolours kirei, niri, Alacritty, Neovim, GTK
  dialogs, Firefox, and the shell prompt together. Those two are all there
  is. Until kirei has run, the colours are Vapor Sunset's, from
  `theme/render`.
- **Cursor:** `cursor` and `cursor_size` in `kirei/config.toml`, or
  `kirei-ctl cursor set <name> [size]` to try one; `kirei-ctl cursor` lists
  what is installed. niri, GTK, and everything else follow at once.
  niri picks the palette up from `~/.local/state/kirei/niri.kdl`, which
  kirei-ctl writes; `niri/theme.kdl` is the fallback until it exists.

## The prompt

```
~/kirei   main ⇡1 +2 !1 ?3   12s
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
