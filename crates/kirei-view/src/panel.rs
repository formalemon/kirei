//! The captions over a video, and the settings panel: how videos play, and
//! how captions look. It comes from the controls, or `s`; while it's on the
//! captions, they can be dragged to where they should go.

use std::time::Instant;

use kirei_core::{Rgba, Transition, style::{icon, space, type_scale}};
use kirei_ui::{
    Align, Canvas, Key, KeyEvent, Rect, Text,
    sticker,
    widget::controls::{self, Interaction, Toggle},
};

use crate::{
    draw::BAR,
    player::Player,
    style::{self, COLORS, Row, Style, TABS, Tab},
    viewer::{Hit, Viewer},
};

const WIDTH: f32 = 344.0;
/// A line of the panel: this tall, less in a small window.
const LINE: f32 = 34.0;
const LEAST_LINE: f32 = 16.0;
/// The labels' column.
const LABEL: f32 = 96.0;
/// Let go this near the middle or an edge, captions settle there.
const SNAP: f32 = 0.04;
/// How far an arrow key moves them.
const NUDGE: f32 = 0.05;
/// Shown while there's nothing else to judge the look by.
const SAMPLE: &str = "Captions look like this";

/// A caption's words, in the look chosen.
fn lettered<'a>(text: &'a str, size: f32, look: &Style) -> Text<'a> {
    Text::new(text, size, look.color)
        .medium()
        .font(look.font.font())
}

/// A level, `0..=1` of the way along `track`: a line and its knob.
pub(crate) fn slider(canvas: &mut Canvas<'_>, track: Rect, level: f32, played: Rgba, rest: Rgba) {
    let y = (track.y + track.h / 2.0 - 2.0).round();
    let at = track.w * level.clamp(0.0, 1.0);
    canvas.fill(Rect::new(track.x, y, track.w, 4.0), 0.0, rest);
    canvas.fill(Rect::new(track.x, y, at, 4.0), 0.0, played);
    canvas.fill(Rect::new(track.x + at - 2.0, y - 5.0, 4.0, 14.0), 0.0, played);
}

impl Viewer {
    pub(crate) fn toggle_panel(&mut self) {
        let open = self.video.is_some() && !self.panel;
        self.set_panel(open);
    }

    /// The panel at `tab`; shut, if it's there already.
    pub(crate) fn open_tab(&mut self, tab: Tab) {
        if self.panel && self.tab == tab {
            self.set_panel(false);
            return;
        }
        if self.tab != tab {
            self.tab = tab;
            self.row = 0;
        }
        if !self.panel {
            self.toggle_panel();
        }
    }

    /// The panel is open on the captions: they show, and can be moved.
    fn arranging(&self) -> bool {
        self.panel && self.tab == Tab::Captions
    }

    /// Which of `row`'s options is chosen.
    fn chosen_on(&self, row: Row) -> Option<usize> {
        match self.tab {
            Tab::Player => self.player.chosen(row),
            Tab::Captions => self.captions_look.chosen(row),
        }
    }

    pub(crate) fn set_panel(&mut self, open: bool) {
        self.panel = open;
        self.grabbed = None;
        let transition = self.transition(if open {
            Transition::REVEAL
        } else {
            crate::draw::LEAVE
        });
        self.panel_shown
            .set(if open { 1.0 } else { 0.0 }, transition, Instant::now());
    }

    fn save_look(&mut self) {
        let path = self.ctx.paths.state_dir.join(style::FILE);
        if let Err(err) = self.captions_look.save(&path) {
            self.note(format!("Can't keep how captions look: {err}"));
        }
    }

    /// `row` was pressed, at `option` if it has them.
    pub(crate) fn press_row(&mut self, row: Row, option: Option<usize>) {
        self.row = self.tab.rows().iter().position(|one| *one == row).unwrap_or(0);
        match (row, option) {
            (Row::Show, _) => self.toggle_captions(),
            (Row::File, _) => self.choose_captions(),
            (Row::Frame, Some(option)) => self.step_frame(option == 1),
            (Row::Reset, _) if self.tab == Tab::Player => {
                self.player = Player::default();
                self.player_changed();
            }
            (Row::Reset, _) => {
                self.captions_look = Style::default();
                self.save_look();
            }
            (_, Some(option)) if self.tab == Tab::Player => {
                self.player.choose(row, option);
                self.player_changed();
            }
            (_, Some(option)) => {
                self.captions_look.choose(row, option);
                self.save_look();
            }
            _ => {}
        }
    }

    /// A key while the panel is open. Whether it was for the panel.
    pub(crate) fn panel_key(&mut self, key: KeyEvent) -> bool {
        let rows = self.tab.rows();
        let row = rows[self.row];
        let arranging = self.arranging();
        let on = key.key == Key::Right;
        let look = &mut self.captions_look;
        match key.key {
            Key::Escape => self.set_panel(false),
            Key::Left | Key::Right | Key::Up | Key::Down if key.mods.shift => {
                // On the player's page they skip, as ever.
                if !arranging {
                    return false;
                }
                match key.key {
                    Key::Left => look.across -= NUDGE,
                    Key::Right => look.across += NUDGE,
                    Key::Up => look.down -= NUDGE,
                    _ => look.down += NUDGE,
                }
                look.across = look.across.clamp(0.0, 1.0);
                look.down = look.down.clamp(0.0, 1.0);
                self.save_look();
            }
            Key::Up => self.row = self.row.checked_sub(1).unwrap_or(rows.len() - 1),
            Key::Down => self.row = (self.row + 1) % rows.len(),
            Key::Tab => self.open_tab(if arranging { Tab::Player } else { Tab::Captions }),
            Key::Left | Key::Right if row == Row::Volume => self.nudge_volume(on),
            Key::Left | Key::Right if row == Row::Frame => self.step_frame(on),
            Key::Left | Key::Right if !arranging && !row.options().is_empty() => {
                self.player.step(row, on);
                self.player_changed();
            }
            Key::Left | Key::Right if !row.options().is_empty() => {
                look.step(row, on);
                self.save_look();
            }
            Key::Left | Key::Right if row == Row::Show => self.toggle_captions(),
            Key::Left | Key::Right => {}
            Key::Enter => self.press_row(row, None),
            _ => return false,
        }
        true
    }

    /// Take hold of the captions at the pointer.
    pub(crate) fn grab_captions(&mut self, x: f32, y: f32) {
        if let Some((block, _)) = self.captions_at {
            self.grabbed = Some((x - block.x, y - block.y));
        }
    }

    /// The pointer moved: the captions held go with it.
    pub(crate) fn drag_captions(&mut self, x: f32, y: f32) {
        let (Some(grab), Some((block, room))) = (self.grabbed, self.captions_at) else {
            return;
        };
        let along = |at: f32, slack: f32, was: f32| {
            if slack < 1.0 {
                return was;
            }
            let to = (at / slack).clamp(0.0, 1.0);
            [0.0, 0.5, 1.0]
                .into_iter()
                .find(|stop| (to - stop).abs() < SNAP)
                .unwrap_or(to)
        };
        let look = &mut self.captions_look;
        look.across = along(x - grab.0 - room.x, room.w - block.w, look.across);
        look.down = along(y - grab.1 - room.y, room.h - block.h, look.down);
    }

    /// Let go of the captions, if they were held.
    pub(crate) fn drop_captions(&mut self) {
        if self.grabbed.take().is_some() {
            self.save_look();
        }
    }

    /// What the captions say now; with the panel open and nothing said, a
    /// few words to see the look by (not between two while it plays).
    fn said(&self, now: Instant) -> Vec<String> {
        let Some(video) = &self.video else {
            return Vec::new();
        };
        let captions = self.captions.get(&video.path);
        let said: Vec<String> = captions
            .map(|captions| captions.at(video.playback.position(now)))
            .unwrap_or_default()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let sample = self.arranging()
            && said.is_empty()
            && captions.is_none_or(|captions| captions.on && !video.playback.is_playing());
        if sample { vec![SAMPLE.to_owned()] } else { said }
    }

    /// The captions over a video at `rect`, sized to it, where and how they
    /// were chosen to be; up out of the controls' way while those show.
    pub(crate) fn draw_captions(&mut self, canvas: &mut Canvas<'_>, rect: Rect, now: Instant) {
        self.captions_at = None;
        let said = self.said(now);
        if said.is_empty() {
            return;
        }
        let look = self.captions_look;
        let size = (rect.h * 0.045).max(13.0) * look.size;
        let (pad, line) = (size * 0.45, (size * 1.4).round());
        let room = rect.inset_xy(rect.w * 0.05, rect.h * 0.05);
        let mut lines: Vec<(String, f32)> = Vec::new();
        for text in said {
            // Too long for the video: broken between words.
            let mut row = String::new();
            for word in text.split_whitespace() {
                let longer = if row.is_empty() {
                    word.to_owned()
                } else {
                    format!("{row} {word}")
                };
                if !row.is_empty() && canvas.measure(&lettered(&longer, size, &look)).w > room.w - 2.0 * pad {
                    let full = std::mem::replace(&mut row, word.to_owned());
                    lines.push((full, 0.0));
                } else {
                    row = longer;
                }
            }
            lines.push((row, 0.0));
        }
        for (text, width) in &mut lines {
            *width = (canvas.measure(&lettered(text, size, &look)).w + 2.0 * pad).ceil();
        }
        let width = lines.iter().fold(0.0_f32, |most, (_, width)| most.max(*width));
        let height = lines.len() as f32 * line;
        let block = Rect::new(
            room.x + (room.w - width) * look.across,
            room.y + (room.h - height).max(0.0) * look.down,
            width,
            height,
        );
        let bar = self.stage.bottom() - space::XL - BAR - space::MD;
        let lift = (block.bottom() - bar).max(0.0) * self.controls.get(now);
        let top = (block.y - lift).round();
        let against = look.against();
        for (index, (text, width)) in lines.iter().enumerate() {
            let ground = Rect::new(
                (block.x + (block.w - width) / 2.0).round(),
                top + index as f32 * line,
                *width,
                line,
            );
            if look.background > 0.0 {
                canvas.fill(ground, 0.0, against.alpha(look.background));
            }
            // Measured already: not cut short by a rounding.
            let text = lettered(text, size, &look).max_width(*width);
            let edge = Text { color: against, ..text };
            let thick = (size * 0.06).max(1.0);
            let round: &[(f32, f32)] = match look.edge {
                style::Edge::None => &[],
                style::Edge::Outline => &[
                    (-1.0, 0.0),
                    (1.0, 0.0),
                    (0.0, -1.0),
                    (0.0, 1.0),
                    (-0.7, -0.7),
                    (0.7, -0.7),
                    (-0.7, 0.7),
                    (0.7, 0.7),
                ],
                style::Edge::Shadow => &[(1.2, 1.2)],
            };
            for (dx, dy) in round {
                canvas.text_in(&edge, ground.translate(dx * thick, dy * thick), Align::Center);
            }
            canvas.text_in(&text, ground, Align::Center);
        }
        self.captions_at = Some((block, room));
        if self.arranging() {
            let held = Rect::new(block.x, top, block.w, block.h);
            canvas.stroke(held.inset(-3.0), 0.0, 1.0, self.ctx.accent());
            self.hits.push((held.inset(-3.0), Hit::Words));
        }
    }

    /// The panel, over the stage's top right corner: away from where
    /// captions usually are. Returns whether it's still arriving or going.
    pub(crate) fn draw_panel(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> bool {
        let shown = self.panel_shown.get(now);
        let animating = self.panel_shown.is_animating(now);
        let Some(video) = self.video.as_ref().filter(|_| shown > 0.01) else {
            return animating;
        };
        let colors = self.ctx.theme.colors.clone();
        let look = self.look();
        let small = (look.size * type_scale::SMALL).round();
        let captions = self.captions.get(&video.path);
        let on = captions.is_some_and(|captions| captions.on);
        let file = captions.map_or("None chosen", |captions| captions.name.as_str());

        let stage = self.stage;
        let pad = space::MD;
        let rows = self.tab.rows();
        // Its lines, under the pages' names.
        let count = rows.len() as f32 + 1.0;
        let line = ((stage.h - 2.0 * space::LG - 2.0 * pad) / count)
            .floor()
            .clamp(LEAST_LINE, LINE);
        let width = WIDTH.min(stage.w - 2.0 * space::SM);
        let card = Rect::new(
            (stage.right() - space::LG - width).max(stage.x + space::SM),
            stage.y + space::LG - (1.0 - shown) * space::SM,
            width,
            count * line + 2.0 * pad,
        );
        let inner = card.inset(pad);
        let mut hits = vec![(card, Hit::Panel)];
        canvas.with_opacity(shown, |canvas| {
            sticker::sticker_on(canvas, card, colors.surface, kirei_core::look::cast());
            let gap = (line * 0.12).round();
            let mut x = inner.x;
            for tab in TABS {
                let here = tab == self.tab;
                let hit = Hit::Tab(tab);
                let ink = if here {
                    colors.text
                } else if self.hover == Some(hit) {
                    colors.subtle
                } else {
                    colors.muted
                };
                let text = Text::new(tab.label(), look.size, ink).bold();
                let name = Rect::new(x, inner.y, canvas.measure(&text).w.ceil(), line - gap);
                canvas.text_in(&text, name, Align::Start);
                if here {
                    canvas.fill(Rect::new(x, name.bottom() - 4.0, name.w, 2.0), 0.0, look.accent);
                }
                hits.push((name.inset_xy(-space::SM, 0.0), hit));
                x = name.right() + space::LG;
            }
            let close = Rect::new(inner.right() - 22.0, inner.y, 22.0, line - gap);
            let ink = if self.hover == Some(Hit::PanelClose) { colors.text } else { colors.muted };
            canvas.icon(icon::CLOSE, 14.0, ink, close, Align::End);
            hits.push((close, Hit::PanelClose));
            for (index, &row) in rows.iter().enumerate() {
                let rect = Rect::new(inner.x, inner.y + (index + 1) as f32 * line, inner.w, line);
                if index == self.row {
                    let mark = Rect::new(card.x + 5.0, rect.y + gap + 2.0, 3.0, line - 2.0 * gap - 4.0);
                    canvas.fill(mark, 0.0, look.accent);
                }
                let label = match row {
                    Row::Reset if self.tab == Tab::Captions => {
                        Text::new("Drag the words, or Shift+arrows", small, colors.muted)
                    }
                    Row::Reset => Text::new("Press ? for the keys", small, colors.muted),
                    _ => Text::new(row.label(), small, colors.subtle),
                };
                canvas.text_in(&label, rect, Align::Start);
                let hovered = |hit: Hit| self.hover == Some(hit);
                let (tw, th) = controls::TOGGLE;
                match row {
                    Row::Show => {
                        let th = th.min(line - 2.0);
                        let at = Rect::new(rect.right() - tw, rect.y + (line - th) / 2.0, tw, th);
                        let hit = Hit::Row(row, None);
                        let state = Interaction {
                            hovered: hovered(hit),
                            ..Interaction::default()
                        };
                        Toggle::new(on).draw(canvas, at, &look, state, now);
                        hits.push((at, hit));
                    }
                    Row::Volume => {
                        let room = Rect::new(inner.x + LABEL, rect.y, inner.w - LABEL, line);
                        let track = Rect::new(room.x + 4.0, room.y, room.w - 52.0, line);
                        let loud = if self.muted { 0.0 } else { self.player.volume };
                        slider(canvas, track, loud, look.accent, colors.highlight_high);
                        let word = if self.muted {
                            "Muted".to_owned()
                        } else {
                            format!("{:.0}%", loud * 100.0)
                        };
                        canvas.text_in(
                            &Text::new(&word, small, colors.text).tabular(),
                            room,
                            Align::End,
                        );
                        hits.push((track, Hit::Volume));
                    }
                    Row::File | Row::Reset => {
                        let word = if row == Row::File { "Choose…" } else { row.label() };
                        let hit = Hit::Row(row, None);
                        let text = Text::new(word, small, colors.text);
                        let wide = canvas.measure(&text).w.ceil() + 2.0 * space::MD;
                        let button = Rect::new(rect.right() - wide, rect.y + gap, wide, line - 2.0 * gap);
                        let fill = if hovered(hit) { colors.highlight_med } else { colors.overlay };
                        canvas.fill(button, 0.0, fill);
                        canvas.text_in(&text, button, Align::Center);
                        hits.push((button, hit));
                        if row == Row::File {
                            let x = inner.x + LABEL;
                            let room = Rect::new(x, rect.y, (button.x - space::SM - x).max(0.0), line);
                            canvas.text_in(&Text::new(file, small, colors.text), room, Align::Start);
                        }
                    }
                    _ => {
                        let options = row.options();
                        let chosen = self.chosen_on(row);
                        let room = Rect::new(inner.x + LABEL, rect.y, inner.w - LABEL, line);
                        let step = (room.w + 4.0) / options.len() as f32;
                        for (at, name) in options.iter().enumerate() {
                            let hit = Hit::Row(row, Some(at));
                            let cell = Rect::new(
                                (room.x + at as f32 * step).round(),
                                rect.y + gap,
                                (step - 4.0).round(),
                                line - 2.0 * gap,
                            );
                            let picked = chosen == Some(at);
                            if row == Row::Color {
                                let side = cell.w.min(cell.h) - 4.0;
                                let swatch = Rect::new(
                                    cell.x + ((cell.w - side) / 2.0).round(),
                                    cell.y + ((cell.h - side) / 2.0).round(),
                                    side,
                                    side,
                                );
                                if picked || hovered(hit) {
                                    let ring = if picked { look.accent } else { colors.muted };
                                    canvas.fill(swatch.inset(-4.0), 0.0, ring);
                                    canvas.fill(swatch.inset(-2.0), 0.0, colors.surface);
                                }
                                canvas.fill(swatch, 0.0, COLORS[at]);
                                // Black on a dark panel, white on a light one.
                                canvas.stroke(swatch, 0.0, 1.0, colors.muted);
                            } else {
                                let (fill, ink) = if picked {
                                    (look.accent, look.base)
                                } else if hovered(hit) {
                                    (colors.highlight_med, colors.text)
                                } else {
                                    (colors.overlay, colors.subtle)
                                };
                                canvas.fill(cell, 0.0, fill);
                                canvas.text_in(&Text::new(name, small, ink), cell, Align::Center);
                            }
                            hits.push((cell, hit));
                        }
                    }
                }
            }
        });
        if self.panel {
            self.hits.extend(hits);
        }
        animating
    }
}
