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
- **The cat changes the theme.** No curtain, no loading screen. The
  cat's stage opens in the middle of the bar, where it plays while the
  machine is kept awake; the cat peeks up from the sand and yawns while
  everything changes out of sight. Then it hops out, growing as it comes,
  and falls down the screen, taking the old theme with it; it falls back in
  at the top, as if the screen were one rolled sheet, into its sand,
  watches a butterfly, then slips off the side of its sand as the stage
  folds away.
  Locking the screen is the same cat.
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
