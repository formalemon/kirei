# kirei — design language

kirei is one system for Arch and niri: the shell and its configuration. Every surface
follows the rules below, and both palettes use the same rules.

## Palettes

- **Vapor Sunset** (dark): theme/vapor-sunset.toml
- **Strawberry Milk** (light): theme/strawberry-milk.toml

## Ink and depth

- Every surface has a 2 px ink outline: near-black #0c0918 in Vapor Sunset,
  cocoa #3d2830 in Strawberry Milk.
- Depth is a solid offset shadow with no blur: 5 px for windows, 6 px for
  the control centre, 3 px for bar pieces and tiles. It is bubblegum pink in
  Vapor Sunset and ink in Strawberry Milk.
- Windows have a 3 px ink border. The focused one's border is the accent,
  and only it casts a shadow: 7 px, in ink, so it shows on either sky.
- Never blur, glow or use grey shadows.

## Shape

- Square by default.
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
- Every transition is 100 to 220 ms.

## Windows

- No title bars. niri asks apps not to draw their own (prefer-no-csd), and
  apps that draw one anyway are configured off where they allow it.
- A title strip will be an option in kirei's config, off by default.

## The bar

Left to right:

1. **Workspace minimaps**: each workspace shows the outline of its window
   columns, read from niri. The active one is filled with the accent colour.
2. **Day ribbon**: the day from 06:00 to 24:00, with hour ticks, calendar
   events (past ones dimmed), a hatched sunset band, and a "now" line with a
   short note beside it.
3. **Ticket stub**: network, volume and battery as small labels over
   condensed numbers, with dashed tear lines and a punched notch.
4. **Sticker pile**: unread notifications as a stack of tilted stickers with
   the count on top. Opening the list deals them out.
5. **Clock**: condensed numerals on a solid accent block.

