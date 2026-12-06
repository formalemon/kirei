# kirei

A desktop for Arch Linux and niri, built as one piece: the shell (bar,
notifications, control centre, launcher, lock screen and the rest) and
the configuration of everything around it, drawn in one design language.

kirei grew out of two projects, [enso](https://github.com/formalemon/enso)
(the shell) and [sumi](https://github.com/formalemon/sumi) (the dotfiles),
and carries the history of both. Where they kept their distance from each
other so either could be used alone, kirei is one system and assumes
nothing but Arch and niri.

## Layout

- `crates/` — the shell, one Rust workspace
- `config/` — niri, the terminal, the browser, the shell and the rest
- `DESIGN.md` — how kirei looks and moves

## Build

```
cargo build --release
```

One install script, setting up both halves, is on its way.

## Licence

See [LICENSE](LICENSE).
