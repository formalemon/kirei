//! The part of the screen being taken: chosen in logical pixels on the
//! picker, cut in the screen's own.

use kirei_ui::Rect;

/// Smaller than this either way, a drag was a click.
pub const LEAST: f32 = 4.0;

/// The rectangle between two corners, in either order, on whole pixels,
/// kept to `bounds`.
pub fn span(a: (f32, f32), b: (f32, f32), bounds: Rect) -> Rect {
    let keep = |(x, y): (f32, f32)| {
        (
            x.clamp(bounds.x, bounds.right()),
            y.clamp(bounds.y, bounds.bottom()),
        )
    };
    let (a, b) = (keep(a), keep(b));
    let (x0, x1) = (a.0.min(b.0).round(), a.0.max(b.0).round());
    let (y0, y1) = (a.1.min(b.1).round(), a.1.max(b.1).round());
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// `rect` moved by (`dx`, `dy`), on whole pixels, and kept whole on
/// the screen.
pub fn moved(rect: Rect, dx: f32, dy: f32, bounds: Rect) -> Rect {
    let x = (rect.x + dx).round().clamp(bounds.x, (bounds.right() - rect.w).max(bounds.x));
    let y = (rect.y + dy).round().clamp(bounds.y, (bounds.bottom() - rect.h).max(bounds.y));
    Rect::new(x, y, rect.w, rect.h)
}

/// `rect` grown (or shrunk) by (`dw`, `dh`) from its top-left corner,
/// kept on the screen and never smaller than a pixel.
pub fn grown(rect: Rect, dw: f32, dh: f32, bounds: Rect) -> Rect {
    let w = (rect.w + dw).round().clamp(1.0, bounds.right() - rect.x);
    let h = (rect.h + dh).round().clamp(1.0, bounds.bottom() - rect.y);
    Rect::new(rect.x, rect.y, w, h)
}

/// A corner of a region, which a drag can take hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [Self::TopLeft, Self::TopRight, Self::BottomLeft, Self::BottomRight];

    /// Where this corner of `rect` is.
    pub fn of(self, rect: Rect) -> (f32, f32) {
        match self {
            Self::TopLeft => (rect.x, rect.y),
            Self::TopRight => (rect.right(), rect.y),
            Self::BottomLeft => (rect.x, rect.bottom()),
            Self::BottomRight => (rect.right(), rect.bottom()),
        }
    }

    /// The corner across from this one: what stays put while this one is
    /// dragged.
    pub fn opposite(self) -> Self {
        match self {
            Self::TopLeft => Self::BottomRight,
            Self::TopRight => Self::BottomLeft,
            Self::BottomLeft => Self::TopRight,
            Self::BottomRight => Self::TopLeft,
        }
    }

    /// Whether dragging it runs top-left to bottom-right.
    pub fn falls(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomRight)
    }
}

/// The corner of `rect` within `reach` of (`x`, `y`), if any: the
/// nearest, should a small region bring two within reach.
pub fn corner_at(rect: Rect, x: f32, y: f32, reach: f32) -> Option<Corner> {
    Corner::ALL
        .into_iter()
        .map(|corner| {
            let (cx, cy) = corner.of(rect);
            (corner, (cx - x).abs().max((cy - y).abs()))
        })
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(corner, _)| corner)
}

/// A region in the screen's own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Cut {
    /// The pixels of `rect` (logical, on a screen `logical` wide and tall)
    /// on a picture of the screen `pixels` in size: its edges rounded to
    /// the nearest pixel, and never off the picture. `None` for nothing.
    pub fn of(rect: Rect, logical: (f32, f32), pixels: (u32, u32)) -> Option<Self> {
        if logical.0 <= 0.0 || logical.1 <= 0.0 {
            return None;
        }
        let (sx, sy) = (pixels.0 as f32 / logical.0, pixels.1 as f32 / logical.1);
        let edge = |v: f32, s: f32, most: u32| ((v * s).round().max(0.0) as u32).min(most);
        let (x0, x1) = (edge(rect.x, sx, pixels.0), edge(rect.right(), sx, pixels.0));
        let (y0, y1) = (edge(rect.y, sy, pixels.1), edge(rect.bottom(), sy, pixels.1));
        (x1 > x0 && y1 > y0).then_some(Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        })
    }

    /// Cut these rows out of a picture `width` pixels wide of 4 bytes a
    /// pixel.
    pub fn from(&self, rgba: &[u8], width: u32) -> Vec<u8> {
        let row = self.w as usize * 4;
        let mut out = Vec::with_capacity(row * self.h as usize);
        for y in self.y..self.y + self.h {
            let at = (y as usize * width as usize + self.x as usize) * 4;
            out.extend_from_slice(&rgba[at..at + row]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);

    #[test]
    fn a_span_is_the_same_dragged_either_way_and_stays_on_screen() {
        let one = span((100.2, 50.0), (400.0, 300.6), SCREEN);
        let other = span((400.0, 300.6), (100.2, 50.0), SCREEN);
        assert_eq!(one, other);
        assert_eq!(one, Rect::new(100.0, 50.0, 300.0, 251.0));
        let off = span((-40.0, -10.0), (3000.0, 20.0), SCREEN);
        assert_eq!(off, Rect::new(0.0, 0.0, 1920.0, 20.0));
    }

    #[test]
    fn a_moved_region_keeps_its_size_and_the_screen() {
        let rect = Rect::new(100.0, 100.0, 200.0, 100.0);
        assert_eq!(moved(rect, 10.0, -5.0, SCREEN), Rect::new(110.0, 95.0, 200.0, 100.0));
        assert_eq!(moved(rect, -500.0, 5000.0, SCREEN), Rect::new(0.0, 980.0, 200.0, 100.0));
        assert_eq!(grown(rect, -500.0, 5000.0, SCREEN), Rect::new(100.0, 100.0, 1.0, 980.0));
    }

    #[test]
    fn corners_are_found_within_reach() {
        let rect = Rect::new(100.0, 100.0, 200.0, 100.0);
        assert_eq!(corner_at(rect, 103.0, 98.0, 8.0), Some(Corner::TopLeft));
        assert_eq!(corner_at(rect, 300.0, 200.0, 8.0), Some(Corner::BottomRight));
        assert_eq!(corner_at(rect, 200.0, 150.0, 8.0), None);
        assert_eq!(Corner::TopRight.opposite(), Corner::BottomLeft);
        assert_eq!(Corner::BottomLeft.of(rect), (100.0, 200.0));
    }

    #[test]
    fn cuts_are_in_the_screens_own_pixels() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(
            Cut::of(rect, (1920.0, 1080.0), (1920, 1080)),
            Some(Cut { x: 10, y: 20, w: 100, h: 50 })
        );
        // Twice as many pixels as logical ones.
        assert_eq!(
            Cut::of(rect, (1280.0, 720.0), (2560, 1440)),
            Some(Cut { x: 20, y: 40, w: 200, h: 100 })
        );
        // At 1.25, edges land on the nearest pixel.
        assert_eq!(
            Cut::of(Rect::new(1.0, 1.0, 3.0, 3.0), (2048.0, 1280.0), (2560, 1600)),
            Some(Cut { x: 1, y: 1, w: 4, h: 4 })
        );
        assert_eq!(Cut::of(Rect::new(5.0, 5.0, 0.0, 10.0), (100.0, 100.0), (100, 100)), None);
        // Off the edge is cut back to it.
        assert_eq!(
            Cut::of(Rect::new(90.0, 90.0, 50.0, 50.0), (100.0, 100.0), (100, 100)),
            Some(Cut { x: 90, y: 90, w: 10, h: 10 })
        );
    }

    #[test]
    fn a_cut_takes_its_rows() {
        // 3 × 2, each pixel numbered.
        let rgba: Vec<u8> = (0..6u8).flat_map(|n| [n; 4]).collect();
        let cut = Cut { x: 1, y: 0, w: 2, h: 2 };
        assert_eq!(cut.from(&rgba, 3), [[1u8; 4], [2; 4], [4; 4], [5; 4]].concat());
    }
}
