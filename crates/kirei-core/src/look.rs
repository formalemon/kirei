//! kirei's ink and cast: the outline every surface wears and the colour of
//! the flat shadow it throws. They come from the theme, and are kept here
//! so drawing code that has no theme at hand (the canvas) can still reach
//! them.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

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

/// A fingerprint of the palette last set, and how many times it has
/// changed since the first: what a running tool watches to sweep a new
/// theme across what it shows.
static PRINT: AtomicU64 = AtomicU64::new(0);
static EPOCH: AtomicU64 = AtomicU64::new(0);
/// Whether motion is rich (see [`crate::motion::Style`]).
static RICH: AtomicBool = AtomicBool::new(false);
/// Whether motion is off: nothing moves that needn't.
static STILL: AtomicBool = AtomicBool::new(false);

fn fingerprint(palette: &Palette) -> u64 {
    palette.iter().fold(0xcbf2_9ce4_8422_2325, |hash, (_, c)| {
        (hash ^ u64::from(pack(c))).wrapping_mul(0x0100_0000_01b3)
    }) | 1
}

/// How many times the theme has changed while this program ran.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Relaxed)
}

/// Say whether motion is rich.
pub fn set_rich(rich: bool) {
    RICH.store(rich, Ordering::Relaxed);
}

/// Whether motion is rich: longer, fuller, with each part's signature.
pub fn rich() -> bool {
    RICH.load(Ordering::Relaxed)
}

/// Say whether motion is off.
pub fn set_still(still: bool) {
    STILL.store(still, Ordering::Relaxed);
}

/// Whether motion is off, for what draws without a [`crate::Context`]
/// to ask: the theme's sweep, say.
pub fn still() -> bool {
    STILL.load(Ordering::Relaxed)
}

/// Take the ink and cast from `palette`: its own if it names them, else
/// ones made from its base (ink) and its text (cast), so any theme works.
pub fn set(palette: &Palette) {
    let ink = palette
        .ink
        .unwrap_or_else(|| palette.base.mix(Rgba::rgb(0, 0, 0), 0.6));
    let cast = palette.shadow.unwrap_or(ink);
    let print = fingerprint(palette);
    let before = PRINT.swap(print, Ordering::Relaxed);
    if before != 0 && before != print {
        EPOCH.fetch_add(1, Ordering::Relaxed);
    }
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
