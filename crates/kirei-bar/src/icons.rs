//! The status island's icons: Wi-Fi (or a cable), the bell — kirei's own
//! drawings ([`kirei_ui::figure`], the same everywhere in the suite) — and
//! the battery, which is the bar's alone: a pill holding its percentage.
//!
//! Here the icons are fitted by their ink rather than placed on their grid:
//! each stands exactly as tall as the next and as the battery, and takes
//! exactly as much width as it has ink, so they line up along the island
//! and the gaps between them are even. Every measure comes from the bar's
//! height (see [`Scale`]), so the island grows and shrinks with the bar.

use std::f32::consts::PI;

use kirei_core::{Figure, Palette, Rgba};
use kirei_ui::{
    Align, Canvas, Rect, Text,
    figure::{self, Look},
};

/// The bar's island height the icons were drawn for; every size scales by
/// the island's own height over this.
const DESIGN_HEIGHT: f32 = 28.0;

/// How much of an unlit part's colour is the ground's: "off" is the icon's
/// colour, faded into the island behind it.
pub const UNLIT: f32 = 0.62;

/// The pen for status icons: a little heavier than elsewhere, because they
/// are small.
const PEN: f32 = figure::PEN * 1.2;

/// Sizes for one bar height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    unit: f32,
}

impl Scale {
    /// For an island `height` logical pixels tall.
    pub fn new(height: f32) -> Self {
        Self {
            unit: (height / DESIGN_HEIGHT).max(0.5),
        }
    }

    /// `px` at the design height, at this one.
    pub fn px(self, px: f32) -> f32 {
        px * self.unit
    }

    /// The height of an icon: half the island's, so the icons sit in it
    /// with room around them rather than filling it.
    pub fn icon(self) -> f32 {
        self.px(14.0).round()
    }

    /// The width a figure takes.
    pub fn width(self, figure: Figure) -> f32 {
        (self.icon() * figure::aspect(figure, PEN)).round()
    }

    /// Space between neighbouring icons.
    pub fn gap(self) -> f32 {
        self.px(10.0).round()
    }

    /// Space between the island's ends and its first and last icon.
    pub fn pad(self) -> f32 {
        self.px(12.0).round()
    }
}

/// The colours an icon is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    /// The parts that are on.
    pub on: Rgba,
    /// What it sits on: the island's colour, as lit as it is, before any
    /// see-through. Unlit parts are the icon's colour faded into it.
    pub ground: Rgba,
}

impl Ink {
    fn look(self) -> Look {
        Look {
            on: self.on,
            off: self.on.mix(self.ground, UNLIT),
            pen: PEN,
        }
    }
}

/// How far a figure is drawn above centre, in whole pixels for an icon
/// `height` tall: an optical correction. Wi-Fi meets its top line at a
/// single point, where the others meet it all along, and centred by its box
/// it reads as hanging low.
fn lift(figure: Figure, height: f32) -> f32 {
    match figure {
        Figure::Wifi(_) | Figure::WifiOff => (height * 0.07).round(),
        _ => 0.0,
    }
}

/// Draw a status figure in `rect` (as wide as [`Scale::width`] said).
pub fn draw(canvas: &mut Canvas<'_>, figure: Figure, rect: Rect, ink: Ink) {
    let rect = Rect {
        y: rect.y - lift(figure, rect.h),
        ..rect
    };
    figure::draw_fitted(canvas, figure, rect, ink.look(), 0.0);
}

/// [`draw`], at `t` seconds: for a figure that moves, the cup's steam.
pub fn draw_at(canvas: &mut Canvas<'_>, figure: Figure, rect: Rect, ink: Ink, t: f32) {
    let live = figure::Live {
        time: Some(t),
        amount: None,
    };
    draw_live(canvas, figure, rect, ink, live);
}

/// [`draw`], at a moment or an amount (see [`figure::Live`]).
pub fn draw_live(
    canvas: &mut Canvas<'_>,
    figure: Figure,
    rect: Rect,
    ink: Ink,
    live: figure::Live,
) {
    let rect = Rect {
        y: rect.y - lift(figure, rect.h),
        ..rect
    };
    figure::draw_fitted_live(canvas, figure, rect, ink.look(), 0.0, live);
}

/// kirei's signal: four square bars stepping up, inked, those the signal
/// reaches filled. `landed` is how far each bar has come up since the
/// signal last changed (`0..=1`, a little past as it settles): they stamp
/// up one after another. `lit` is the bars' fill.
pub fn signal(canvas: &mut Canvas<'_>, rect: Rect, bars: u8, since: f32, lit: Rgba, quiet: Rgba) {
    let ink = kirei_core::look::ink();
    // Four steps, each outlined in ink: those the signal reaches filled,
    // the rest hollow. Whole pixels, so the edges stay crisp.
    let gap = 1.0;
    let w = ((rect.w - 3.0 * gap) / 4.0).floor().max(3.0);
    let left = rect.x + ((rect.w - (4.0 * w + 3.0 * gap)) / 2.0).round();
    for i in 0..4u8 {
        let delay = f32::from(i) * 0.06;
        let p = ((since - delay) / 0.22).clamp(0.0, 1.0);
        let rise = kirei_core::Easing::OutBack.apply(p);
        let full = (rect.h * (0.35 + 0.65 * f32::from(i) / 3.0)).round();
        let h = (full * rise).max(3.0).round();
        let bar = Rect::new(left + f32::from(i) * (w + gap), rect.bottom() - h, w, h);
        let on = i < bars;
        canvas.fill(bar, 0.0, ink);
        let inner = bar.inset(1.0);
        canvas.fill(inner, 0.0, if on { lit } else { quiet.alpha(0.25) });
    }
}

/// A thin ink edge, inside `rect`.
fn outline(canvas: &mut Canvas<'_>, rect: Rect, ink: Rgba) {
    let w = 1.5_f32.min(rect.w / 2.0).min(rect.h / 2.0);
    canvas.fill(Rect::new(rect.x, rect.y, rect.w, w), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.bottom() - w, rect.w, w), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.y, w, rect.h), 0.0, ink);
    canvas.fill(Rect::new(rect.right() - w, rect.y, w, rect.h), 0.0, ink);
}

/// kirei's cell: a chunky inked battery, its charge a solid block, and on
/// power, stripes running through the block at `t` seconds.
pub fn cell(canvas: &mut Canvas<'_>, rect: Rect, percent: u8, plugged: bool, t: f32, fill: Rgba, ground: Rgba) {
    let ink = kirei_core::look::ink();
    let nub_w = (rect.w * 0.09).max(2.0).round();
    let body = Rect::new(rect.x, rect.y, rect.w - nub_w, rect.h);
    let nub = Rect::new(body.right(), rect.y + rect.h * 0.3, nub_w, rect.h * 0.4);
    canvas.fill(body, 0.0, ground.alpha(0.6));
    canvas.fill(nub, 0.0, ink);
    let inner = body.inset(3.0);
    let level = Rect::new(inner.x, inner.y, inner.w * f32::from(percent.min(100)) / 100.0, inner.h);
    canvas.fill(level, 0.0, fill);
    if plugged && level.w > 2.0 {
        // On power: stripes slide through the charge, like a barber's pole.
        let stripe = inner.h * 0.9;
        let shift = (t * 14.0) % (stripe * 2.0);
        canvas.with_clip(level, |canvas| {
            let mut x = level.x - stripe * 2.0 + shift;
            while x < level.right() + stripe {
                let shape = [
                    (x, level.bottom()),
                    (x + stripe * 0.5, level.bottom()),
                    (x + stripe * 0.5 + level.h, level.y),
                    (x + level.h, level.y),
                ];
                canvas.polygon(&shape, ink.alpha(0.35));
                x += stripe * 2.0;
            }
        });
    }
    outline(canvas, body, ink);
    let w = 2.0;
    canvas.fill(Rect::new(body.x, body.y, body.w, w), 0.0, ink);
    canvas.fill(Rect::new(body.x, body.bottom() - w, body.w, w), 0.0, ink);
    canvas.fill(Rect::new(body.x, body.y, w, body.h), 0.0, ink);
    canvas.fill(Rect::new(body.right() - w, body.y, w, body.h), 0.0, ink);
}

/// kirei's bell: a solid dome of `fill`, inked, a lip across its foot and
/// a square clapper under it, swung `swing` radians about its top.
pub fn kirei_bell(canvas: &mut Canvas<'_>, rect: Rect, swing: f32, fill: Rgba, dot: Option<Rgba>) {
    let ink = kirei_core::look::ink();
    let (cx, _) = rect.center();
    let degrees = swing.to_degrees();
    canvas.with_tilt(degrees, cx, rect.y, |canvas| {
        let w = rect.h * 0.78;
        let r = w / 2.0;
        let top = rect.y + rect.h * 0.08;
        let body = Rect::new(cx - r, top + r, w, rect.h * 0.42);
        let lip = Rect::new(cx - r - rect.h * 0.1, body.bottom() - 1.0, w + rect.h * 0.2, rect.h * 0.14);
        let clapper = Rect::new(cx - rect.h * 0.1, lip.bottom(), rect.h * 0.2, rect.h * 0.16);
        // Ink first, a little larger: the outline.
        let e = 1.6;
        canvas.circle(cx, top + r, r + e, ink);
        canvas.fill(body.inset(-e), 0.0, ink);
        canvas.fill(lip.inset(-e), 0.0, ink);
        canvas.fill(clapper.inset(-e), 0.0, ink);
        canvas.circle(cx, top + r, r, fill);
        canvas.fill(body, 0.0, fill);
        canvas.fill(lip, 0.0, fill);
        canvas.fill(clapper, 0.0, fill);
        // A highlight down its shoulder: a printed one, flat.
        canvas.fill(Rect::new(cx - r * 0.55, top + r * 0.7, r * 0.22, body.h * 0.9), 0.0, kirei_core::Rgba::rgb(255, 255, 255).alpha(0.45));
    });
    if let Some(color) = dot {
        let d = Rect::new(rect.right() - rect.h * 0.18, rect.y - rect.h * 0.08, rect.h * 0.36, rect.h * 0.36);
        canvas.fill(d.inset(-1.5), 0.0, ink);
        canvas.fill(d, 0.0, color);
    }
}

/// The bell's ring: a swing that dies away over `t` (`0..=1`), a few times
/// to each side.
pub fn ring(t: f32) -> f32 {
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    0.32 * (t * 3.0 * 2.0 * PI).sin() * (1.0 - t).powi(2)
}

/// How the battery reads: its charge, whether it is on power, and the
/// colour of its figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    pub percent: u8,
    pub plugged: bool,
    /// The figures' colour: the text's, gold as it runs low, love when it
    /// is nearly out.
    pub ink: Rgba,
}

/// The battery's sizes, at a scale: its percentage in words, and a small
/// bolt before it while it is on power.
#[derive(Clone, Copy, Debug)]
pub struct Battery {
    scale: Scale,
}

/// The bolt as a shape in a unit square: a zig-zag, broad at the top.
const BOLT_SHAPE: [(f32, f32); 6] = [
    (0.62, 0.0),
    (0.0, 0.58),
    (0.44, 0.58),
    (0.34, 1.0),
    (1.0, 0.40),
    (0.56, 0.40),
];

impl Battery {
    pub fn new(scale: Scale) -> Self {
        Self { scale }
    }

    /// The bolt's width and height — as tall as a figure — and the space
    /// between it and the figures.
    fn bolt(self) -> (f32, f32, f32) {
        let h = (self.scale.icon() * 0.78).round();
        (h * 0.62, h, (self.scale.icon() * 0.22).round())
    }

    /// The figures' size: the clock's, on a bar of the usual height, and
    /// growing with the bar as the icons do.
    pub fn figures(self) -> f32 {
        self.scale.icon() * 0.86
    }

    /// The whole width, for words this wide.
    pub fn width(self, words: f32, _plugged: bool) -> f32 {
        let (cell, _) = self.cell();
        let (_, _, gap) = self.bolt();
        (cell + gap + words).ceil()
    }

    /// The cell's width and height.
    fn cell(self) -> (f32, f32) {
        let h = (self.scale.icon() * 0.95).round();
        ((h * 1.75).round(), h)
    }

    /// Draw it in `slot`: the bolt (on power) in foam, the figures in their
    /// colour, and the percent sign a step quieter, as a unit is.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        self,
        canvas: &mut Canvas<'_>,
        slot: Rect,
        charge: Charge,
        figures: &Text<'_>,
        glow: f32,
        colors: &Palette,
        t: f32,
    ) {
        let (_, _, gap) = self.bolt();
        let (_, middle) = slot.center();
        let mut x = slot.x;
        let (cw, ch) = self.cell();
        let fill = if charge.plugged {
            colors.foam
        } else if charge.percent <= 15 {
            colors.love
        } else if charge.percent <= 30 {
            colors.gold
        } else {
            colors.foam
        };
        cell(
            canvas,
            Rect::new(x, (middle - ch / 2.0).round(), cw, ch),
            charge.percent,
            charge.plugged,
            t,
            fill,
            colors.base,
        );
        x += cw + gap;
        let _ = BOLT_SHAPE;
        let number = Text {
            color: charge.ink.mix(colors.text, glow * 0.5),
            ..*figures
        };
        let room = Rect::new(x, slot.y, slot.right() - x, slot.h);
        let said = canvas.text_in(&number, room, Align::Start);
        let sign = Text::new("%", figures.size, colors.subtle.mix(colors.text, glow * 0.5));
        let at = x + said.w;
        canvas.text_in(&sign, Rect::new(at, slot.y, slot.right() - at, slot.h), Align::Start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_follow_the_bar() {
        let normal = Scale::new(28.0);
        assert_eq!(normal.icon(), 14.0);
        assert_eq!(normal.gap(), 10.0);
        let tall = Scale::new(56.0);
        assert_eq!(tall.icon(), 28.0);
        // Twice the bar, twice the icon (to the pixel each is rounded to).
        assert!((tall.width(Figure::Wifi(4)) - 2.0 * normal.width(Figure::Wifi(4))).abs() <= 1.0);
        assert!(Battery::new(tall).width(20.0, true) > Battery::new(normal).width(20.0, true));
        // Never smaller than half the design, however small the bar.
        assert_eq!(Scale::new(4.0).icon(), 7.0);
    }

    /// Every status icon's ink fills its box exactly — as tall as the
    /// others, and as wide as it is — so they line up along the island and
    /// the gaps between them are even. Measured from what is drawn.
    #[test]
    fn every_icon_fills_its_box() {
        use kirei_core::{Context, Paths};
        use kirei_ui::{Offscreen, TextEngine};

        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-icons"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        // The ground is clear, so only the icon's own ink is seen.
        let ink = Ink {
            on: Rgba::rgb(255, 255, 255),
            ground: Rgba::new(0, 0, 0, 0),
        };
        let h = 100.0;
        for figure in [
            Figure::Wifi(4),
            Figure::Wifi(1),
            Figure::Ethernet,
            Figure::Bell,
        ] {
            let w = (h * figure::aspect(figure, PEN)).round();
            let rect = Rect::new(40.0, 40.0, w, h);
            let image = Offscreen::render(&mut text, (260, 180), 1, |canvas| {
                draw(canvas, figure, rect, ink);
            });
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
            for y in 0..image.height {
                for x in 0..image.width {
                    if image.pixel(x, y)[3] > 64 {
                        (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y1.max(y + 1));
                    }
                }
            }
            let near = |drawn: u32, wanted: f32| (drawn as f32 - wanted).abs() <= 2.0;
            let lift = lift(figure, h);
            assert!(
                near(x0, rect.x)
                    && near(x1, rect.right())
                    && near(y0, rect.y - lift)
                    && near(y1, rect.bottom() - lift),
                "{figure:?}: ink {x0}..{x1} × {y0}..{y1}, box {rect:?}"
            );
        }
    }

    /// Only Wi-Fi is lifted, by whole pixels, and more on a taller bar.
    #[test]
    fn wifi_is_lifted_a_whole_pixel() {
        assert_eq!(lift(Figure::Wifi(3), 14.0), 1.0);
        assert_eq!(lift(Figure::WifiOff, 28.0), 2.0);
        for figure in [Figure::Ethernet, Figure::Bell] {
            assert_eq!(lift(figure, 14.0), 0.0);
        }
    }

    #[test]
    fn the_ring_dies_away() {
        assert_eq!(ring(0.0), 0.0);
        assert_eq!(ring(1.0), 0.0);
        assert_eq!(ring(-0.5), 0.0);
        let early = (0..20)
            .map(|i| ring(i as f32 / 100.0).abs())
            .fold(0.0, f32::max);
        let late = (80..100)
            .map(|i| ring(i as f32 / 100.0).abs())
            .fold(0.0, f32::max);
        assert!(early > 0.1 && late < 0.02, "{early} {late}");
    }
}
