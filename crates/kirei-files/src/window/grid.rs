//! The grid: each entry a tile, pictures as their thumbnails, everything
//! else as a large figure in its kind's colour. Four sizes (`Ctrl+=`,
//! `Ctrl+-`, `Ctrl+0`, `Ctrl`+wheel).
//!
//! Thumbnails are asked for as tiles come into view, newest first, and kept
//! in memory while the folder is shown; the freedesktop cache keeps them
//! between runs.

use std::{collections::HashMap, path::PathBuf, time::Instant};

use kirei_core::style::{icon, space, type_scale};
use kirei_fs::thumbs::{Size, Thumb};
use kirei_ui::{Align, Canvas, Image, Rect, Text};

use super::{Files, Hit};
use crate::{config::View, kind::Kind};

/// Tile sizes: the picture's square, in logical pixels.
pub(super) const ZOOMS: [f32; 4] = [88.0, 120.0, 168.0, 232.0];
/// The default size.
pub(super) const ZOOM: usize = 1;
/// How long a tile takes to lift or settle, in seconds.
const LIFT: f32 = 0.14;

/// Thumbnails in memory: each with the size it was made at, or `None` if
/// there's none to be had.
#[derive(Debug, Default)]
pub(super) struct Thumbs {
    ready: HashMap<PathBuf, (Size, Option<Image>)>,
    /// Asked for, not yet back.
    asked: HashMap<PathBuf, Size>,
}

impl Thumbs {
    /// Forget everything not in `folder`: thumbnails are for what's shown.
    pub fn keep_only(&mut self, folder: &std::path::Path) {
        self.ready.retain(|path, _| path.parent() == Some(folder));
        self.asked.clear();
    }

    pub fn get(&self, path: &std::path::Path) -> Option<&Image> {
        self.ready.get(path).and_then(|(_, image)| image.as_ref())
    }

    /// Whether `path` needs asking for at `size`.
    fn wanted(&self, path: &std::path::Path, size: Size) -> bool {
        let made = |have: Size| have.pixels() >= size.pixels();
        !self.asked.get(path).is_some_and(|asked| made(*asked))
            && !self.ready.get(path).is_some_and(|(have, _)| made(*have))
    }

    pub fn arrived(&mut self, path: PathBuf, thumb: Option<Thumb>) {
        let size = self.asked.remove(&path).unwrap_or(Size::Normal);
        let image = thumb.and_then(|thumb| {
            Image::from_raw(
                thumb.width,
                thumb.height,
                thumb.width as usize * 4,
                true,
                &thumb.rgba,
            )
        });
        self.ready.insert(path, (size, image));
    }
}

impl Files {
    pub(super) fn tile(&self) -> (f32, f32) {
        let zoom = ZOOMS[self.zoom];
        (zoom + 24.0, zoom + 56.0)
    }

    /// Tiles across.
    pub(super) fn columns(&self) -> usize {
        let (width, _) = self.tile();
        (((self.list.w - 2.0 * space::LG) / width).floor() as usize).max(1)
    }

    /// Where row `row` is, down the view, and how tall: a list row, or the
    /// grid row the entry is in.
    pub(super) fn span_of(&self, index: usize) -> (f32, f32) {
        match self.config.view {
            View::List | View::Columns => (index as f32 * self.row_height(), self.row_height()),
            View::Grid => {
                let (_, height) = self.tile();
                ((index / self.columns()) as f32 * height + space::SM, height)
            }
        }
    }

    /// How tall everything in the view stands: the list's rows, or the
    /// grid's.
    pub(super) fn content_height(&self) -> f32 {
        match self.config.view {
            View::List | View::Columns => self.pane.len() as f32 * self.row_height(),
            View::Grid => {
                let (_, height) = self.tile();
                self.pane.len().div_ceil(self.columns()) as f32 * height + 2.0 * space::SM
            }
        }
    }

    pub(super) fn zoom_by(&mut self, step: isize) {
        self.zoom = self.zoom.saturating_add_signed(step).min(ZOOMS.len() - 1);
    }

    /// Ask for the thumbnail of `path`, if it's of a kind that has one and
    /// it isn't in hand or on its way.
    fn want_thumb(&mut self, path: PathBuf, kind: Kind) {
        if !matches!(kind, Kind::Image | Kind::Video) {
            return;
        }
        let size = Size::for_pixels(ZOOMS[self.zoom]);
        if !self.thumbs.wanted(&path, size) {
            return;
        }
        // Pictures are made here; for the rest, a thumbnail another program
        // made is used if there is one.
        if let Some(thumbnailer) = &self.thumbnailer {
            self.thumbs.asked.insert(path.clone(), size);
            thumbnailer.request(path, size);
        }
    }

    /// The grid. Returns whether anything is moving.
    pub(super) fn draw_grid(&mut self, canvas: &mut Canvas<'_>, list: Rect, now: Instant) -> bool {
        let colors = self.ctx.theme.colors.clone();
        let accent = self.ctx.accent();
        let small = self.font(type_scale::SMALL);
        let (cell_w, cell_h) = self.tile();
        let columns = self.columns();
        let scroll = self.scroll.get(now);
        let first = ((scroll / cell_h).floor().max(0.0) as usize) * columns;
        let last =
            ((((scroll + list.h) / cell_h).ceil() as usize + 1) * columns).min(self.pane.len());
        // Tiles are spread across the width, the gaps shared out evenly.
        let spare = (list.w - 2.0 * space::LG - columns as f32 * cell_w) / columns as f32;
        let x0 = list.x + space::LG + spare / 2.0;
        let cursor = self.pane.cursor().filter(|_| self.cursor_shown);
        let zoom = ZOOMS[self.zoom];
        let mut wanted = Vec::new();
        let mut hits = Vec::new();
        let renaming = self.renaming.as_ref().map(|renaming| renaming.path.clone());
        let mut rename_at = None;
        let moving = self.ctx.motion.is_enabled();
        let mut lifting = false;
        let mut seen = Vec::new();

        canvas.with_clip(list, |canvas| {
            for index in first..last {
                let (col, row) = (index % columns, index / columns);
                let x = x0 + col as f32 * (cell_w + spare);
                let y = list.y + space::SM + row as f32 * cell_h - scroll;
                let tile = Rect::new(x, y, cell_w, cell_h - space::SM);
                let path = self.pane.path(index);
                let entry = *self.pane.entry(index);
                let selected = self.selection.contains(&path);
                // Each tile a polaroid lying flat; only the one clicked (the
                // cursor's) or chosen lifts, on the accent's shadow (a chosen
                // one's on iris).
                let here = cursor == Some(index) && !self.behind;
                // A tile first seen just lies as it is; a change glides.
                let up = here || selected;
                let settled = now.checked_sub(std::time::Duration::from_secs(1)).unwrap_or(now);
                let (was, since) = *self.lifts.entry(path.clone()).or_insert((up, settled));
                let since = if was == up {
                    since
                } else {
                    let at = if moving { now } else { settled };
                    self.lifts.insert(path.clone(), (up, at));
                    at
                };
                let t = (now.saturating_duration_since(since).as_secs_f32() / LIFT).min(1.0);
                lifting |= t < 1.0;
                let eased = kirei_core::Easing::OutCubic.apply(t);
                let lift = 4.0 * if up { eased } else { 1.0 - eased };
                seen.push(path.clone());
                let card = tile.inset(4.0).translate(-lift, -lift);
                let shadow = if selected {
                    colors.iris
                } else if here {
                    accent
                } else {
                    kirei_core::look::cast()
                };
                // The shadow stays on the table as the card rises off it.
                if lift > 0.0 {
                    canvas.fill(card.translate(2.0 * lift, 2.0 * lift), 0.0, shadow);
                }
                canvas.fill(card, 0.0, if selected { colors.iris.mix(colors.surface, 0.8) } else { colors.surface });
                canvas.ink(card, 0.0);
                // What's on the card lifts with it.
                let (x, y) = (x - lift, y - lift);
                let executable = entry.meta.is_some_and(|meta| meta.mode & 0o111 != 0);
                let full = self.pane.name(index);
                // A gathered list's names are paths: the tile shows its own.
                let name = full.rsplit('/').next().unwrap_or(&full).to_owned();
                let kind = Kind::of(&name, entry.kind.is_dir(), executable);
                let picture = Rect::new(x + (cell_w - zoom) / 2.0, y + space::SM, zoom, zoom);
                match self.thumbs.get(&path) {
                    Some(image) => {
                        // Contained, not cropped: the whole picture shows.
                        let (w, h) = image.size();
                        let scale = (zoom / w as f32).min(zoom / h as f32).min(4.0);
                        let (dw, dh) = (w as f32 * scale, h as f32 * scale);
                        let fitted = Rect::new(
                            picture.x + (zoom - dw) / 2.0,
                            picture.y + (zoom - dh) / 2.0,
                            dw,
                            dh,
                        );
                        canvas.image(image, fitted, 0.0);
                        canvas.stroke(fitted, 0.0, 1.0, kirei_core::look::ink().alpha(0.6));
                    }
                    None => {
                        let figure = if entry.kind.is_dir() {
                            icon::FOLDER
                        } else {
                            icon::FILE
                        };
                        // No picture: the kind's colour as a block, its glyph
                        // in ink on it.
                        let block = picture.inset(zoom * 0.14);
                        canvas.fill(block, 0.0, kind.color(&colors, accent));
                        canvas.ink(block, 0.0);
                        canvas.icon(figure, zoom * 0.34, kirei_core::look::ink(), block, Align::Center);
                    }
                }
                if selected {
                    let check = Rect::new(card.right() - 24.0, card.y + 4.0, 20.0, 20.0);
                    kirei_ui::sticker::chip(canvas, check, colors.iris);
                    canvas.icon(icon::CHECK, 14.0, kirei_ui::sticker::on_chip(), check, Align::Center);
                }
                let label = Rect::new(
                    x + 4.0,
                    picture.bottom() + space::XS,
                    cell_w - 8.0,
                    cell_h - zoom - 2.0 * space::SM,
                );
                if renaming.as_ref() == Some(&path) {
                    // Being renamed: the field takes the name's place, the
                    // tile's width, drawn over it below.
                    rename_at = Some(Rect::new(
                        tile.x + 2.0 * space::SM,
                        label.y - space::XS,
                        tile.w - 3.0 * space::SM,
                        small * 1.4 + 2.0 * space::SM,
                    ));
                } else {
                    let text = Text::new(&name, small, colors.text)
                        .max_width(label.w)
                        .max_lines(2);
                    let size = canvas.measure(&text);
                    canvas.text(&text, label.x + (label.w - size.w) / 2.0, label.y);
                }
                wanted.push((path, kind));
                hits.push((
                    Rect::new(
                        tile.x,
                        tile.y.max(list.y),
                        tile.w,
                        (tile.bottom().min(list.bottom()) - tile.y.max(list.y)).max(0.0),
                    ),
                    Hit::Row(index),
                ));
            }
        });
        if let Some(rect) = rename_at.filter(|rect| list.contains(rect.x, rect.center().1)) {
            self.draw_rename(canvas, rect);
        }
        // Newest last, so the first tiles come first.
        for (path, kind) in wanted.into_iter().rev() {
            self.want_thumb(path, kind);
        }
        self.hits
            .extend(hits.into_iter().filter(|(rect, _)| rect.h > 0.0));
        let hovered_bar = self.hover == Some(Hit::ScrollBar);
        self.scroll
            .draw_bar(canvas, list, colors.subtle, hovered_bar, now);
        if self.scroll.max() > 0.0 {
            self.hits.push((
                Rect::new(list.right() - 14.0, list.y, 14.0, list.h),
                Hit::ScrollBar,
            ));
        }
        // Only the tiles in view are remembered.
        if self.lifts.len() > seen.len() {
            let seen: std::collections::HashSet<_> = seen.into_iter().collect();
            self.lifts.retain(|path, _| seen.contains(path));
        }
        self.scroll.is_animating(now) || lifting
    }
}
