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

- **No blur, no glow.** Depth is printed, not rendered. Every surface has
  a 2px ink outline and a hard, offset shadow in the theme's own colour,
  like stickers on a page.
- **Square, with one exception.** Every corner is square except the
  **D**: primary buttons have one flat side and one round one. That shape
  is kirei's mark.
- **A bar with something to say.**
  - Each workspace is a tiny map of its window columns.
  - The clock is a solid block of the accent colour, with the time cut out
    of it.
  - The readings (Wi-Fi, the battery) share one sticker; the bell has its
    own, with waiting notifications piled under it.
- **The stamp.** Cards don't fade in. They're set down from the top left
  onto their own shadow.
- **The cat turns the page.** Mod+Shift+L and H: the screen pulls back
  into a thick print, and the cat comes down with it, sat on its top edge
  as cats sit on monitors, tail hanging over. The next theme's wallpaper
  rises into sight; the cat watches it, wiggles, and pounces, and its push
  sends the old print spinning away. It lands on the new one, rocking it,
  and rides it forward until it is the screen, only its tail left hanging
  over the top. Everything changes behind it, out of sight.
- **The cat locks the screen.** Its stage opens in the middle of the bar;
  it peeks up from the sand and yawns, hops out, growing as it comes, and
  falls down the screen, taking the desktop with it.
- **The cat keeps you awake.** Keep the machine awake and the cat wakes up
  on its stage: an ear, a yawn, a stretch. Then it lives there, never the
  same twice. It sits and looks about, washes, trots off, loafs, stalks a
  butterfly and pounces, bats its ball of wool, has a mad dash and skids.
  It follows the pointer along the bar, slow-blinks at you when you rest
  on it, and is pleased when clicked. Near the end of a timed keep-awake
  its eyes grow heavy; when it's over, it curls up asleep and the stage
  folds away.
- **Everything is stamped.** Windows land on their own ink shadow and lift
  off it when closed; notifications land from the top left and peel off
  to the right; in the viewer, each picture drops onto the mat. Volume and
  brightness show in the bar as kirei's own slider.
- **Workspaces are stamped.** Switch workspace and its number lands on a
  small tag beside the workspace maps, then is gone.
- **Screenshots are developed.** Print holds the screen still and
  quietens it; drag over what you want and it comes back to life, its
  size on a little D tag. Take it and the shutter flashes, the region
  lifts off the screen as a print on its own shadow, and is tossed into
  the corner where "Screenshot saved" lands with it, the picture already
  on the clipboard.
- **And film.** Tab (or Shift+Print) turns the same picker to film, with
  or without the sound the machine plays. The seconds are counted in,
  stamped one after another; the region's corners stay marked just
  outside it, never in the shot; the bar shows a red mark and the time it
  has run, and a click on it stops it. Its sound can be silenced and
  brought back as it rolls (Mod+Alt+M, or the other button on that mark),
  a muted speaker beside the time while it is. Out comes an MP4.
- **Night light without a button.** Tap the brightness row in the control
  centre: the sun turns to a moon, the level goes ember, and a moon sits
  on the bar for as long as it's on.
- **Two motion styles.**
  - *Snappy* (100–220ms, no bounce) is the default.
  - *Rich* is on when the machine is in its performance power profile.
    Rich motion is longer: cards press into their shadow and their outline
    draws itself.
  - Set `[motion] style = "auto" | "snappy" | "rich"` to choose.
- **No title bars.** Windows are inked rectangles with flat shadows, set by
  niri. Never chrome.
- **Two palettes, and only two.**
  - *Vapor Sunset*: dark, with pastel pink, lilac and peach. The default.
  - *Strawberry Milk*: light.

![the control centre](docs/control-centre.png)

### Files

Each folder opens under its ticket: its name, what's in it, and a
fingerprint bar of the kinds of file it holds. Files carry their type as
a little D tag. The grid lays them out as inked cards; the columns show
the folder above, this one, and what's inside the one under the cursor.

![Files, list view](docs/files.png)
![Files, grid view](docs/files-grid.png)
![Files, column view](docs/files-columns.png)

### The viewer

Pictures and videos lie as prints on a dotted cutting mat, with the rest
of the folder as a contact sheet below.

![the viewer](docs/viewer.png)

## Install

Arch and niri only:

```
git clone https://github.com/formalemon/kirei ~/kirei
cd ~/kirei && ./install
```

The install script:

- links the configs
- fetches the cursor and fonts (each pinned and checksummed)
- builds kirei
- puts `kirei` and a `kirei-<part>` link for each part on your PATH
- wires every part into niri
- sets the theme

It never overwrites anything that isn't its own, and it's safe to run
again.

Every part is a subcommand of `kirei`: `kirei bar`, `kirei launch`,
`kirei ctl theme set strawberry-milk`, and so on. Run `kirei help` for
the list.

## Layout

- `crates/`: the shell, one Rust workspace, drawn in software with
  tiny-skia on Wayland layer surfaces
- `config/`: niri, the terminal, the browser, bash, neovim and the themes
- `DESIGN.md`: how kirei looks and moves, and why

kirei grew out of [enso](https://github.com/formalemon/enso) (the shell)
and [sumi](https://github.com/formalemon/sumi) (the dotfiles), and keeps the
history of both.

## Licence

See [LICENSE](LICENSE).
