//! kirei's sticker look, for every app: a flat shape outlined in ink on a
//! hard offset shadow. The shadow is the theme's cast for things at rest and
//! the accent for the chosen one.

use kirei_core::{Rgba, look};

use crate::{Canvas, Rect};

/// How far a sticker's shadow falls, right and down.
pub const DROP: f32 = 3.0;

/// A sticker: `fill` outlined in ink on the cast shadow.
pub fn sticker(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba) {
    sticker_on(canvas, rect, fill, look::cast());
}

/// A sticker on a shadow of `shadow`: the accent, for the chosen one.
pub fn sticker_on(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba, shadow: Rgba) {
    canvas.fill(rect.translate(DROP, DROP), 0.0, shadow);
    canvas.fill(rect, 0.0, fill);
    canvas.ink(rect, 0.0);
}

/// A small sticker without a shadow, for chips inside a row: `fill` and
/// its ink.
pub fn chip(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba) {
    canvas.fill(rect, 0.0, fill);
    canvas.ink(rect, 0.0);
}

/// What goes on a chip of a bright fill: the ink.
pub fn on_chip() -> Rgba {
    look::ink()
}

/// The chosen one in a list, over whatever is under it: `fill` (which
/// may be see-through), inked, on the accent's shadow. Only the shadow's
/// visible edges are drawn, so a see-through fill doesn't darken over it.
pub fn chosen(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba, accent: Rgba) {
    canvas.fill(Rect::new(rect.right(), rect.y + DROP, DROP, rect.h), 0.0, accent);
    canvas.fill(Rect::new(rect.x + DROP, rect.bottom(), rect.w - DROP, DROP), 0.0, accent);
    canvas.fill(rect, 0.0, fill);
    canvas.ink(rect, 0.0);
}
