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
