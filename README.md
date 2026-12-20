# kirei

> "looks so basic"
> — a comment on [my r/unixporn post](https://www.reddit.com/r/unixporn/s/ebY7S8Dy5G)

They had a point. My desktop worked well, but it looked like every other
rice: rounded corners, a soft blurred shadow, a translucent pill bar. Each
part was fine. None of it was mine.

So I started over. **kirei** (綺麗, "beautiful, clean") is a whole desktop
for Arch Linux and niri, built as one piece: the bar, notifications,
control centre, launcher, lock screen, file manager, media viewer and
player, and the configuration of everything around them. It all ships as
one program, in one design language.

**[See it on its page →](https://formalemon.github.io/kirei/)**

[![the showreel: the cat on its stage, lifted off the bar](docs/showreel.png)](docs/showreel.mp4)

**[Watch the showreel](docs/showreel.mp4)** (2:19, with sound): the live
wallpaper, the cat waking and playing on the bar, the control centre,
every page of Settings, a theme rolled down the screen and back, the
launcher, windows stamping down, notifications peeling off, Files and the
viewer. The music is an original score, synthesised in code for the reel.

![the whole desktop, Vapor Sunset, with the control centre open](docs/desktop.png)

![the bar, Vapor Sunset](docs/bar-vapor-sunset.png)
![the bar, Strawberry Milk](docs/bar-strawberry-milk.png)

## What makes it kirei

- **Printed, not rendered.** Every surface has a 2px ink outline and a
  hard, offset shadow in the theme's own colour, like stickers on a page.
  No blur, no glow.
- **Square, with one exception: the D.** Primary buttons, tags and
  notifications have one flat side and one round one. That shape is
  kirei's mark.
- **The stamp.** Nothing fades in. Cards, windows and notifications land
  on their own shadow from the top left.
- **A bar with something to say.** Each workspace is a tiny map of its
  window columns, the clock is cut out of a solid block of the accent, and
  the bell piles up what's waiting.
- **The cat.** It keeps the machine awake on the bar (never the same
  twice), locks the screen, and turns the page from one theme to the next.
- **Screenshots are developed, and film rolls.** Drag over what you want:
  a shot lifts off as a print, already on the clipboard. Switch to film
  for an MP4, with or without the machine's sound, muted whenever you like.
- **Two palettes, and only two.** *Vapor Sunset* (dark, the default) and
  *Strawberry Milk* (light), taken to niri, the terminal, Neovim, GTK, Qt
  and Firefox together.
- **Two motion styles.** *Snappy* by default, *rich* in the performance
  power profile.

The [design language](https://github.com/formalemon/kirei/wiki/Design-Language) explains each rule, and
[the cat](https://github.com/formalemon/kirei/wiki/The-Cat) has a page of its own.

![the control centre](docs/control-centre.png)

![Files, list view](docs/files.png)
![the viewer](docs/viewer.png)

## What's in it

| | |
| --- | --- |
| [The bar](https://github.com/formalemon/kirei/wiki/The-Bar) | workspace maps, the stage, readings, the bell, the clock |
| [Control centre](https://github.com/formalemon/kirei/wiki/Control-Centre) | Wi-Fi, Bluetooth, sound, displays, theme, and a command line for all of it |
| [Launcher](https://github.com/formalemon/kirei/wiki/Launcher) | applications, files, text inside files, sums, windows, commands |
| [Notifications](https://github.com/formalemon/kirei/wiki/Notifications) | toasts, a history, Do not disturb |
| [Screenshots and recording](https://github.com/formalemon/kirei/wiki/Screenshots-and-Recording) | a region, a window or the screen; PNG or MP4 |
| [Files](https://github.com/formalemon/kirei/wiki/Files) | file manager, every app's file chooser, GitHub and GitLab |
| [Viewer, music, now playing](https://github.com/formalemon/kirei/wiki/Viewer,-Music-and-Now-Playing) | pictures and videos, sound files, any MPRIS player |
| [Clipboard](https://github.com/formalemon/kirei/wiki/Clipboard) | history, in memory only |
| [Lock, power and sleep](https://github.com/formalemon/kirei/wiki/Lock,-Power-and-Sleep) | lock screen, power menu, locking when left alone |
| [Night light and keep awake](https://github.com/formalemon/kirei/wiki/Night-Light-and-Keep-Awake) | warmer at night, day and night themes |
| [Passwords and keyring](https://github.com/formalemon/kirei/wiki/Passwords,-Polkit-and-the-Keyring) | polkit prompts, a TPM-sealed Secret Service |
| [Boot and login](https://github.com/formalemon/kirei/wiki/Boot-and-Login) | a boot menu, a splash, a login screen |
| [Vim tutor](https://github.com/formalemon/kirei/wiki/Vim-Tutor) | learn Vim's motions by catching butterflies |

## Install

Arch Linux and niri only. You need `niri`, `rust`, `curl`, `libarchive`
and `ttf-nerd-fonts-symbols`. Recommended: `pipewire`, `iwd`, `bluez`,
`ffmpeg`. See [Installing](https://github.com/formalemon/kirei/wiki/Installing) for the full list.

```sh
git clone https://github.com/formalemon/kirei ~/kirei
cd ~/kirei && ./install
```

Then log in to niri (or `niri msg action load-config-file` and log out and
in).

The install script links the configs, fetches the cursor and fonts (each
pinned and checksummed), builds kirei, puts `kirei` and a `kirei-<part>`
link for each part on your PATH, wires every part into niri, and sets the
theme. It never overwrites anything that isn't its own, never runs
anything as root, and is safe to run again.

**Updating:** `git pull && ./install`, then log out and in.

## First steps

| Key | |
| --- | --- |
| `Mod+Space` | launcher |
| `Mod+C` | control centre |
| `Mod+Comma` | settings |
| `Mod+E` | files |
| `Mod+N` | notifications |
| `Print` / `Shift+Print` | screenshot / record the screen |
| `Mod+Shift+L` | the next theme |
| `Mod+Shift+A` | keep awake: the cat wakes |
| `Mod+Shift+E` | power menu |
| `Mod+Shift+/` | every key |

The rest are in [Keybindings](https://github.com/formalemon/kirei/wiki/Keybindings).

Every part is a subcommand of `kirei` (`kirei bar`, `kirei ctl theme set
strawberry-milk`) and answers `--help`. `kirei help` lists them.

## Configure

Nothing needs configuring. To change something, use **Settings**
(`Mod+Comma`), or copy what you want from
[`config.example.toml`](config.example.toml), which lists every option
with its default, into `~/.config/kirei/config.toml`. See
[Configuration](https://github.com/formalemon/kirei/wiki/Configuration).

## Help and feedback

- [The wiki](https://github.com/formalemon/kirei/wiki): every part in depth, and
  [Troubleshooting](https://github.com/formalemon/kirei/wiki/Troubleshooting)
- [Report a bug, suggest an idea, or point out something that looks off](https://github.com/formalemon/kirei/issues/new/choose)
- [Contributing](https://github.com/formalemon/kirei/wiki/Contributing): building, tests, snapshots, house style

## Layout

- `crates/`: the shell, one Rust workspace, drawn in software with
  tiny-skia on Wayland layer surfaces ([Architecture](https://github.com/formalemon/kirei/wiki/Architecture))
- `config/`: niri, the terminal, the browser, bash, Neovim and the themes
- `DESIGN.md`: how kirei looks and moves, in brief
- `CHANGELOG.md`: what changed, newest first

kirei grew out of [enso](https://github.com/formalemon/enso) (the shell)
and [sumi](https://github.com/formalemon/sumi) (the dotfiles), and keeps the
history of both.

## Licence

See [LICENSE](LICENSE).
