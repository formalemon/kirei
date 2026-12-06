# kirei — design language

kirei is one system for Arch and niri: the shell and its configuration. Every surface
follows the rules below, and both palettes use the same rules.

## Palettes

kirei has two, and only two:

- **Vapor Sunset** (dark, the default): crates/kirei-core/themes/vapor-sunset.toml
- **Strawberry Milk** (light): crates/kirei-core/themes/strawberry-milk.toml

## Ink and depth

- Every surface has a 2 px ink outline: near-black #0c0918 in Vapor Sunset,
  cocoa #3d2830 in Strawberry Milk.
- Depth is a solid offset shadow with no blur: 6 px for the control centre,
  3 px for bar pieces and tiles. It is bubblegum pink in
  Vapor Sunset and ink in Strawberry Milk.
- Windows have a 3 px ink border. The focused one's border is the accent,
  and only it casts a shadow: 7 px, in ink, so it shows on either sky.
- Never blur, glow or use grey shadows. What sits behind text (the lock
  screen's wallpaper, the login's scene) is quietened towards the base
  colour, not blurred.

## Shape

- Square by default: corners, dots, ticks and knobs alike.
- The D shape is the mark: square where a surface meets the edge it came
  from, fully round where it points into the screen. It is used for
  notifications, tags, the media row and the primary buttons.

## Type

- Archivo throughout, in three widths:
  - condensed, heavy and uppercase for the clock, numbers and headings
  - wide for names
  - normal width for reading
- JetBrains Mono in the terminal.

## Motion

- The stamp: a popup lands on its own shadow from 16 px up and to the left,
  in 220 ms with cubic-bezier(.2,.8,.2,1) and no bounce. Popups that open
  together follow 80 ms apart (the mockups used a slower 500 ms to show it).
- Hover lifts a surface 4 px and grows its shadow.
- A press pushes a button flat into its shadow.
- Leaving takes 150 ms.
- Every transition is 100 to 220 ms, with no bounce. That is *snappy*, the
  default; *rich* (in the performance power profile, or chosen) takes half
  as long again and adds each part's signature.
- Motion off means still: nothing moves that needn't, not even the theme's
  sweep, the media wave or the charging stripes.
- The cat and its world (the sea, a heart, the bell's ring) are characters,
  not transitions: they keep their own pace and may overshoot.

## Windows

- No title bars. niri asks apps not to draw their own (prefer-no-csd), and
  apps that draw one anyway are configured off where they allow it.
- A title strip will be an option in kirei's config, off by default.

## The bar

Left to right:

1. **Workspace minimaps**: each workspace shows its window columns, read
   from niri. The active one is on the accent colour.
2. **The stage**, in the middle, only while it has something to show: the
   sea while music plays, and the cat while the machine is kept awake. The
   cat wakes, lives there (never the same twice), watches the pointer, and
   curls up asleep when keep-awake ends. It also changes the theme and
   locks the screen.
3. **Readings**: Wi-Fi or a cable, the battery, and anything out of the
   ordinary, on one sticker. Volume and brightness show there for a moment
   as kirei's slider when they change.
4. **The bell**, on a sticker of its own: waiting notifications pile up
   under it as up to three tilted stickers.
5. **Clock**: condensed numerals cut out of a solid accent block.

