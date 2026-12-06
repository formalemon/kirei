//! kirei's ink and cast: the outline every surface wears and the colour of
//! the flat shadow it throws. They come from the theme, and are kept here
//! so drawing code that has no theme at hand (the canvas) can still reach
//! them.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::{Palette, Rgba};

/// Vapor Sunset's, until a theme says otherwise.
static INK: AtomicU32 = AtomicU32::new(pack(Rgba::rgb(0x0c, 0x09, 0x18)));
static CAST: AtomicU32 = AtomicU32::new(pack(Rgba::rgb(0xff, 0xb3, 0xd9)));

const fn pack(c: Rgba) -> u32 {
    u32::from_be_bytes([c.r, c.g, c.b, c.a])
}

fn unpack(v: u32) -> Rgba {
    let [r, g, b, a] = v.to_be_bytes();
    Rgba { r, g, b, a }
}

/// Take the ink and cast from `palette`: its own if it names them, else
/// ones made from its base (ink) and its text (cast), so any theme works.
pub fn set(palette: &Palette) {
    let ink = palette
        .ink
        .unwrap_or_else(|| palette.base.mix(Rgba::rgb(0, 0, 0), 0.6));
    let cast = palette.shadow.unwrap_or(ink);
    INK.store(pack(ink), Ordering::Relaxed);
    CAST.store(pack(cast), Ordering::Relaxed);
}

/// The outline colour.
pub fn ink() -> Rgba {
    unpack(INK.load(Ordering::Relaxed))
}

/// The flat shadow's colour.
pub fn cast() -> Rgba {
    unpack(CAST.load(Ordering::Relaxed))
}
