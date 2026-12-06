//! Painting the panel: the card, the first page's tiles and sliders, the
//! list pages, and the small widgets they share.
//!
//! Everything is drawn from the panel's state as it is this frame; the only
//! thing painting writes back is geometry for hit-testing.

use std::time::Instant;

use kirei_core::{
    Icon, Palette, Rgba,
    style::{icon, opacity, radius, space, type_scale},
};
use kirei_sys::{
    bluetooth::Device,
    wifi::{Link, Security},
};
use kirei_ui::{
    Align, Canvas, Paint, Rect, Text,
    widget::{self, secret},
};

use super::{
    DOTS_HEIGHT, Dial, EDGE, Hit, Item, NOTICE_HEIGHT, PAD, Page, Panel, ROW_HEIGHT, SIDE_BY_SIDE,
    HEADER, Section, TILE_HEIGHT, Timer, bluetooth_summary, duration, wifi_summary,
};
use crate::system::Hardware;

/// How far up and to the left the card starts as it opens, in pixels.
const STAMP: f32 = 16.0;
/// Size of the on/off switch.
const SWITCH: (f32, f32) = (34.0, 20.0);
/// Width kept for a chevron at the end of a row.
const CHEVRON: f32 = 18.0;
/// Width kept for a slider's reading.
const READING: f32 = 40.0;
/// Width kept for a time between its arrows.
const TIME: f32 = 56.0;
/// The same for how long Do not disturb lasts: `Until 14:30`.
const UNTIL: f32 = 76.0;

/// What a stepping row shows at its end.
struct Steps<'a> {
    text: &'a str,
    width: f32,
    /// Whether there is a choice before this one, and after it.
    sooner: bool,
    later: bool,
    /// What the arrows do.
    hits: (Hit, Hit),
}

/// A small labelled tile: a reading, or a switch.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tile {
    icon: Icon,
    value: String,
    label: String,
    /// What a click on it does, if anything.
    hit: Option<Hit>,
    /// A switch: lit while on.
    on: Option<bool>,
}

/// What the switches stand at, for their tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Switches {
    /// Do not disturb: on, and when it ends (0: when it's turned off).
    pub quiet: Option<u64>,
    /// Keeping awake: on, and when it ends.
    pub awake: Option<u64>,
}

/// The tiles, in rows of two: the readings the machine has — the battery,
/// how hard it's working — then the two switches everybody reaches for.
pub(super) fn tiles(hardware: &Hardware, switches: Switches) -> Vec<Vec<Tile>> {
    // One row of switches. The battery is the bar's to tell; the machine's
    // heat rides under the power profile.
    let until = |state: Option<u64>| match state {
        None => "Off".to_owned(),
        Some(0) => "On".to_owned(),
        Some(at) => format!("Until {}", crate::commands::clock_at(at)),
    };
    let mut row = Vec::new();
    if let Some(profile) = &hardware.profile {
        let heat = hardware
            .temperature
            .map_or_else(|| "Profile".to_owned(), |temperature| format!("{temperature:.0}°"));
        row.push(Tile {
            icon: icon::POWER_PROFILE,
            value: capitalised(&profile.current),
            label: heat,
            hit: Some(Hit::Profile),
            on: None,
        });
    }
    row.push(Tile {
        icon: if switches.quiet.is_some() {
            icon::BELL_OFF
        } else {
            icon::BELL
        },
        value: "Quiet".to_owned(),
        label: until(switches.quiet),
        hit: Some(Hit::Quiet),
        on: Some(switches.quiet.is_some()),
    });
    row.push(Tile {
        icon: icon::CUP,
        value: "Awake".to_owned(),
        label: until(switches.awake),
        hit: Some(Hit::Awake),
        on: Some(switches.awake.is_some()),
    });
    vec![row]
}


/// The corners of `rect` turned `degrees` about `centre`.
fn tilted(rect: Rect, degrees: f32, (cx, cy): (f32, f32)) -> [(f32, f32); 4] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = |(x, y): (f32, f32)| {
        let (dx, dy) = (x - cx, y - cy);
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    };
    [
        turn((rect.x, rect.y)),
        turn((rect.right(), rect.y)),
        turn((rect.right(), rect.bottom())),
        turn((rect.x, rect.bottom())),
    ]
}

/// `balanced` → `Balanced`.
fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What a frame needs to know about the look, gathered once.
struct Look {
    colors: Palette,
    accent: Rgba,
    /// Body text size.
    base: f32,
    /// Caption text size.
    small: f32,
    /// Icons in rows: drawn on their grid, so their ink is a little
    /// smaller than this, and stands as tall as the row's words.
    icon: f32,
    /// Width of the icon column at the start of a row: the icon and the
    /// breath after it.
    icon_width: f32,
}

/// What a row shows at its far end.
enum Trailing<'a> {
    Nothing,
    /// A quiet word: what selecting the row would do, or what it is doing.
    Word(&'a str),
    /// The row is the one in use.
    Check,
}

impl Panel {
    pub(super) fn paint(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> Paint {
        let presence = self.presence.get(now);
        let warm = if self.night == Some(true) { 1.0 } else { 0.0 };
        let toggle = self.ctx.motion.apply(kirei_core::Transition::TOGGLE);
        match &mut self.warmth {
            Some(warmth) => warmth.set(warm, toggle, now),
            None => self.warmth = Some(kirei_core::Tween::new(warm)),
        }
        let base = self.ctx.config.appearance.font_size;
        let look = Look {
            colors: self.ctx.theme.colors.clone(),
            accent: self.ctx.accent(),
            base,
            small: base * type_scale::SMALL,
            icon: (base * 1.43).round(),
            icon_width: if canvas.glyphs() { 28.0 } else { 38.0 },
        };

        // Opening, the card lands whole, at the size of what it holds as
        // that arrives; once open, it grows and shrinks with it.
        if presence < 1.0 && !self.presence.is_closing() {
            self.height.jump(self.height.target());
        }
        let rest = self.card_rect(canvas.bounds(), self.height.get(now));
        let (card, presence) = if self.perch.island.is_some() {
            // It grows out of the bar's status island; what it holds shows
            // once it is out.
            let card = self.perch.card(canvas, rest, presence, &look.colors);
            (card, self.perch.shown(presence))
        } else {
            // kirei's stamp: the card lands on its shadow from up and to
            // the left, whole from the first frame; a card faded up would
            // show its own shadow through it. Leaving, it fades as it lifts.
            let up = (1.0 - presence) * STAMP;
            let card = rest.translate(-up, -up);
            if self.presence.is_closing() {
                canvas.set_opacity(presence);
                canvas.card(card, look.colors.surface, look.colors.highlight_med);
            } else if presence > 0.0 {
                canvas.lift(rest, radius::CARD, 1.0);
                canvas.fill(card, radius::CARD, look.colors.surface);
                canvas.ink(card, radius::CARD);
            }
            // What it holds comes with it, whole too: faded, each tile
            // would show its shadow through it.
            let shown = if self.presence.is_closing() { presence } else { 1.0 };
            (card, shown)
        };
        self.card = card;
        self.hits.clear();

        // A newly opened page fades in while sliding the last little way.
        let slide = self.slide.get(now);
        let shift = slide * self.slide_from * space::LG;
        canvas.set_opacity(presence * (1.0 - slide));
        let bottom = match self.page {
            Page::Main => self.paint_main(canvas, card, shift, &look, now),
            Page::Settings => self.paint_settings(canvas, card, shift, &look, now),
            _ => self.paint_page(canvas, card, shift, &look, now),
        };
        if let Some(notice) = &self.notice {
            let line = Rect::new(
                card.x + PAD + shift,
                bottom,
                card.w - 2.0 * PAD,
                NOTICE_HEIGHT,
            );
            if line.bottom() <= card.bottom() {
                canvas.text_in(
                    &Text::new(notice, look.small, look.colors.love),
                    line,
                    Align::Start,
                );
            }
        }
        // The first page's foot: Displays, and the settings app for the rest.
        if self.page == Page::Main {
            canvas.set_opacity(presence);
            self.paint_footer(canvas, card, &look);
        }
        canvas.set_opacity(1.0);
        let pressing = self.presses.draw(canvas, now, look.accent);

        Paint::when(
            pressing
                || self.presence.is_animating(now)
                || [
                    &self.highlight,
                    &self.height,
                    &self.slide,
                    &self.wifi_switch,
                    &self.bluetooth_switch,
                    &self.mic_switch,
                    &self.before_sleep_switch,
                    &self.quiet_switch,
                ]
                .into_iter()
                .any(|tween| tween.is_animating(now))
                || self.warmth.is_some_and(|warmth| warmth.is_animating(now))
                || self.levels.iter().any(|(_, level)| level.is_animating(now))
                || self
                    .prompt
                    .as_ref()
                    .is_some_and(|prompt| prompt.field.is_animating(now)),
        )
        // Kept awake, the steam over the cup drifts on: slowly.
        .or_after(self.steaming, kirei_ui::figure::TICK)
    }

    /// The first page. Returns where its content ends.
    fn paint_main(
        &mut self,
        canvas: &mut Canvas<'_>,
        card: Rect,
        shift: f32,
        look: &Look,
        now: Instant,
    ) -> f32 {
        let colors = &look.colors;
        let inner = card.inset_xy(EDGE, 0.0).translate(shift, 0.0);
        let mut y = card.y + EDGE;
        self.steaming = false;

        // The header: kirei's stamp, tilted a little, and the theme's name.
        {
            let ink = kirei_core::look::ink();
            let word = Text::new("kirei", look.small, colors.base).bold();
            let w = canvas.measure(&word).w + 2.0 * space::SM;
            let tag = Rect::new(inner.x, y + 2.0, w, HEADER - 10.0);
            // Turned as shapes, not as a layer: a layer is the size of the
            // surface, the whole screen when the card grows from the bar,
            // and turning it each frame costs more than all the rest. The
            // word stays level; at three degrees it reads as printed on.
            let centre = tag.center();
            let turned = |rect: Rect| tilted(rect, -3.0, centre);
            canvas.polygon(&turned(tag.translate(3.0, 3.0)), ink);
            canvas.polygon(&turned(tag), ink);
            canvas.polygon(&turned(tag.inset(kirei_core::style::depth::INK)), look.accent);
            canvas.text_in(&word, tag, Align::Center);
            let lower = self.ctx.theme.name.to_lowercase();
            let name = Text::new(&lower, look.small, colors.subtle).medium();
            // The theme's name, and a two-way arrow: one click turns to the
            // other theme.
            let said = canvas.text_in(&name, Rect::new(tag.right(), tag.y, inner.right() - tag.right() - 22.0, tag.h), Align::End);
            let arrow = Rect::new(inner.right() - 18.0, tag.y, 18.0, tag.h);
            canvas.text_in(&Text::new("⇄", look.base, look.accent).bold(), arrow, Align::End);
            self.hits.push((
                Rect::new(arrow.right() - said.w - 30.0, y, said.w + 30.0, HEADER),
                Hit::NextTheme,
            ));
            y += HEADER;
        }

        for tiles in tiles(&self.hardware, self.switches()) {
            let gap = space::SM;
            let count = tiles.len().max(1) as f32;
            let width = (inner.w - gap * (count - 1.0)) / count;
            for (i, tile) in tiles.iter().enumerate() {
                let rect = Rect::new(inner.x + i as f32 * (width + gap), y, width, TILE_HEIGHT);
                // A switch that's on is lit in the accent.
                // A switch that's on is a block of the accent on a short
                // shadow; the rest are plain, inked.
                // Each tile has its own colour: a sticker of it when on, a
                // band of it down the edge of a reading, nothing when off.
                let own = match tile.icon.figure {
                    kirei_core::Figure::Bell => colors.iris,
                    kirei_core::Figure::Cup => colors.rose,
                    kirei_core::Figure::Bolt => colors.gold,
                    _ => colors.foam,
                };
                let lit = tile.on == Some(true);
                let fill = if lit { own } else { colors.overlay };
                let ink = kirei_core::look::ink();
                // Every tile sits on a hard shadow: ink under a lit one, the
                // theme's cast under the rest.
                let cast = if lit { ink } else { kirei_core::look::cast() };
                canvas.fill(rect.translate(4.0, 4.0), 0.0, cast);
                canvas.fill(rect, 0.0, fill);
                if tile.on.is_none() {
                    canvas.fill(Rect::new(rect.x, rect.y, 6.0, rect.h), 0.0, own);
                }
                canvas.ink(rect, 0.0);
                let (words, quiet) = if lit {
                    (colors.base, colors.base.mix(own, 0.3))
                } else {
                    (colors.text, colors.subtle)
                };
                // Words in line with the rows' icons below.
                let content = rect.inset_xy(space::SM + 4.0, space::SM);
                let top = Rect::new(content.x, content.y, content.w, content.h / 2.0);
                let bottom = top.translate(0.0, content.h / 2.0);
                // The reading comes first: its glyph is drawn only if there
                // is room beside it, and a long word steps down a size
                // rather than lose its end.
                let value = Text::new(&tile.value, look.base, words).medium().tabular();
                let width = canvas.measure(&value).w;
                let value = if width <= content.w {
                    value
                } else {
                    Text::new(&tile.value, look.small, words).medium().tabular()
                };
                let tile_icon = look.icon - 2.0;
                let tint = match tile.on {
                    Some(false) => colors.subtle,
                    Some(true) => colors.base,
                    None => own,
                };
                if canvas.glyphs() && width + space::SM + tile_icon <= content.w {
                    // Kept awake: the steam over the cup drifts.
                    let steam = tile.icon.figure == kirei_core::Figure::Cup
                        && tile.on == Some(true)
                        && self.ctx.motion.is_enabled();
                    let live = kirei_ui::figure::Live {
                        time: steam.then(|| seconds(now)),
                        amount: None,
                    };
                    self.steaming |= steam;
                    canvas.icon_live(tile.icon, tile_icon, tint, top, Align::End, live);
                }
                canvas.text_in(&value, top, Align::Start);
                // A short label (on, off) is a small stamp, in capitals.
                let label = if tile.label.chars().count() <= 4 {
                    tile.label.to_uppercase()
                } else {
                    tile.label.clone()
                };
                canvas.text_in(
                    &Text::new(&label, look.small * 0.9, quiet).medium(),
                    bottom,
                    Align::Start,
                );
                if let Some(hit) = tile.hit {
                    self.hits.push((rect, hit));
                }
            }
            // A line between rows, and between the last and the list.
            y += TILE_HEIGHT + EDGE;
        }

        let list = Rect::new(card.x + space::SM + shift, y, card.w - 2.0 * space::SM, 0.0);
        let items = self.items();
        self.paint_highlight(canvas, list, look, now);
        for (index, item) in items.iter().enumerate() {
            let row = list.row(index, ROW_HEIGHT, 0.0);
            if row.bottom() > card.bottom() {
                break;
            }
            match *item {
                Item::Slider(dial) => self.paint_slider(canvas, row, index, dial, look, now),
                Item::Open(page) => self.paint_entry(canvas, row, index, page, look, now),
                _ => {}
            }
        }
        y + items.len() as f32 * ROW_HEIGHT
    }

    /// A slider row: a glyph (the mute button, for a volume), the track, and
    /// the reading. The output's volume ends in the chevron that opens it
    /// out; an application's starts with its name.
    fn paint_slider(
        &mut self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        index: usize,
        dial: Dial,
        look: &Look,
        now: Instant,
    ) {
        let Some((percent, muted)) = self.dial(dial) else {
            return;
        };
        let shown = self.level(dial, percent, now);
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        // How far night light has come in: the sun gives way to the moon,
        // and the level warms to ember, together.
        let warmth = if dial == Dial::Brightness {
            self.warmth.as_ref().map_or(0.0, |tween| tween.get(now))
        } else {
            0.0
        };
        let glyph = match dial {
            Dial::Brightness => icon::BRIGHTNESS,
            Dial::Mic if muted => icon::MICROPHONE_OFF,
            Dial::Mic => icon::MICROPHONE,
            _ if muted => icon::VOLUME_MUTED,
            _ if percent < 34 => icon::VOLUME_LOW,
            _ if percent < 67 => icon::VOLUME_MEDIUM,
            _ => icon::VOLUME,
        };
        let size = look.icon;
        let button = Rect::new(content.x, content.y, look.icon_width, content.h);
        // The sun's rays reach as far as the screen is bright.
        let live = kirei_ui::figure::Live {
            time: None,
            amount: (dial == Dial::Brightness).then(|| f32::from(percent.min(100)) / 100.0),
        };
        if warmth < 1.0 {
            canvas.icon_live(glyph, size, colors.subtle.alpha(1.0 - warmth), button, Align::Start, live);
        }
        if warmth > 0.0 {
            canvas.icon(icon::SLEEP, size, look.accent.alpha(warmth), button, Align::Start);
        }

        // Every slider keeps the chevron's room, so the tracks line up.
        let mut right = content.right() - CHEVRON - space::XS;
        let reading = format!("{}%", percent.min(100));
        canvas.text_in(
            &Text::new(&reading, look.small, colors.subtle).tabular(),
            Rect::new(right - READING, content.y, READING, content.h),
            Align::End,
        );
        right -= READING + space::SM;

        let mut left = button.right() + space::SM;
        if let Dial::App(app) = dial {
            const NAME: f32 = 76.0;
            if let Some(app) = self.apps().get(app) {
                canvas.text_in(
                    &Text::new(&app.name, look.small, colors.text),
                    Rect::new(left, content.y, NAME, content.h),
                    Align::Start,
                );
            }
            left += NAME + space::SM;
        }

        // The knob travels the whole track, so its centre stops a radius
        // short of each end.
        // kirei's slider: an inked bar, filled as far as the level, the
        // fill ending in a line of ink. A muted level keeps its place but
        // goes quiet.
        const KNOB: f32 = 0.0;
        const BAR: f32 = 22.0;
        let track = Rect::new(left, content.y + (content.h - BAR) / 2.0, right - left, BAR);
        let knob = track.x + track.w * shown.clamp(0.0, 100.0) / 100.0;
        canvas.fill(track.translate(3.0, 3.0), 0.0, kirei_core::look::cast());
        canvas.fill(track, 0.0, colors.base);
        let fill = if muted {
            colors.muted
        } else if dial == Dial::Brightness {
            // Warmed: the level glows ember, not daylight.
            colors.gold.mix(colors.love.mix(colors.gold, 0.45), warmth)
        } else {
            look.accent
        };
        let level = Rect::new(track.x, track.y, knob - track.x, track.h);
        canvas.fill(level, 0.0, fill);
        if level.w > 1.0 {
            canvas.fill(Rect::new(knob - 2.0, track.y, 2.0, track.h), 0.0, kirei_core::look::ink());
        }
        // Ticks every quarter, printed on the empty part.
        for q in 1..4 {
            let x = (track.x + track.w * q as f32 / 4.0).round();
            if x > knob + 2.0 {
                canvas.fill(Rect::new(x, track.bottom() - 6.0, 1.5, 6.0), 0.0, colors.muted);
            }
        }
        canvas.ink(track, 0.0);
        let travel = track;

        // Specific targets first: the mute button, then the track — a
        // little wider than it, for the knob at either end — which is the
        // slider. The rest of the row only selects it, but the volume's on
        // the first page leads on to the Sound page, its chevron included.
        let target = Rect::new(row.x, row.y, button.right() + space::XS - row.x, row.h);
        if dial != Dial::Brightness {
            self.hits.push((target, Hit::Mute(dial)));
        }
        let grip = Rect::new(track.x - KNOB, row.y, track.w + 2.0 * KNOB, row.h);
        self.hits.push((grip, Hit::Slider(index, dial, travel)));
        // Anywhere else on the screen's row is night light: a tap on the
        // track is too, while a drag there sets the level.
        if dial == Dial::Brightness && self.night.is_some() {
            self.hits.push((row, Hit::NightLight));
        }
        if dial == Dial::Volume && self.page == Page::Main {
            let chevron = Rect::new(content.right() - CHEVRON, content.y, CHEVRON, content.h);
            canvas.icon(
                icon::CHEVRON_RIGHT,
                look.icon,
                colors.muted,
                chevron,
                Align::End,
            );
            self.hits.push((row, Hit::OpenSound(index)));
        } else {
            self.hits.push((row, Hit::Item(index)));
        }
    }

    /// Where `dial`'s level is drawn, its value `percent`: dragged, it
    /// keeps with the pointer; clicked or set elsewhere, it glides there.
    fn level(&mut self, dial: Dial, percent: u8, now: Instant) -> f32 {
        let target = f32::from(percent.min(100));
        let glide = self.ctx.motion.apply(kirei_core::Transition::HOVER);
        let dragged = self.dragging.is_some_and(|(held, _)| held == dial);
        let Some((_, level)) = self.levels.iter_mut().find(|(held, _)| *held == dial) else {
            self.levels.push((dial, kirei_core::Tween::new(target)));
            return target;
        };
        if dragged && !level.is_animating(now) && (level.target() - target).abs() <= 8.0 {
            level.jump(target);
        } else {
            level.set(target, glide, now);
        }
        level.get(now)
    }

    /// A row of the first page that opens another: Wi-Fi, Bluetooth, Theme.
    fn paint_entry(
        &mut self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        index: usize,
        page: Page,
        look: &Look,
        now: Instant,
    ) {
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        let (glyph, title, detail, switch) = match page {
            Page::Wifi => (
                icon::WIFI,
                "Wi-Fi",
                wifi_summary(self.wifi.as_ref()),
                self.wifi.as_ref().map(|_| self.wifi_switch.get(now)),
            ),
            Page::Bluetooth => (
                icon::BLUETOOTH,
                "Bluetooth",
                bluetooth_summary(self.bluetooth.as_ref()),
                self.bluetooth
                    .as_ref()
                    .map(|_| self.bluetooth_switch.get(now)),
            ),
            Page::Displays => (icon::DISPLAY, "Displays", String::new(), None),
            _ => (icon::PALETTE, "Theme", self.ctx.theme.name.clone(), None),
        };
        // A page that cannot be opened is shown, but dimmed.
        let available = match page {
            Page::Wifi => self.wifi.is_some(),
            Page::Bluetooth => self.bluetooth.is_some(),
            _ => true,
        };
        let dim = if available { 1.0 } else { opacity::DISABLED };

        // A sticker row: a strip on a hard shadow, the icon on a chip of
        // the row's own colour.
        let own = match page {
            Page::Wifi => colors.foam,
            Page::Bluetooth => colors.iris,
            Page::Displays => colors.gold,
            _ => colors.rose,
        };
        let strip = row.inset_xy(0.0, 6.0);
        canvas.fill(strip.translate(3.0, 3.0), 0.0, kirei_core::look::cast());
        canvas.fill(strip, 0.0, colors.overlay);
        canvas.ink(strip, 0.0);
        // The chip is the switch: lit in the row's colour while on, hollow
        // while off. The rest of the row opens the page.
        let chip = Rect::new(strip.x, strip.y, look.icon_width + space::SM, strip.h);
        let on = switch.unwrap_or(1.0);
        canvas.fill(chip, 0.0, colors.overlay.mix(own, on).alpha(dim));
        canvas.ink(chip, 0.0);
        canvas.icon(
            glyph,
            look.icon,
            colors.subtle.mix(colors.base, on),
            chip,
            Align::Center,
        );
        if switch.is_some() {
            self.hits.push((chip.inset_xy(-space::XS, -6.0), Hit::Switch(page)));
        }
        let right = content.right();
        let x = content.x + look.icon_width + space::SM;
        let title = Text::new(title, look.base, colors.text.alpha(dim)).medium();
        let used = canvas
            .text_in(
                &title,
                Rect::new(x, content.y, right - x, content.h),
                Align::Start,
            )
            .w;
        let detail_x = x + used + space::MD;
        if right - detail_x > 40.0 {
            canvas.text_in(
                &Text::new(&detail, look.small, colors.subtle.alpha(dim)),
                Rect::new(detail_x, content.y, right - detail_x, content.h),
                Align::Start,
            );
        }
        self.hits.push((row, Hit::Item(index)));
    }

    /// A list page: header, then rows. Returns where its content ends.
    fn paint_page(
        &mut self,
        canvas: &mut Canvas<'_>,
        card: Rect,
        shift: f32,
        look: &Look,
        now: Instant,
    ) -> f32 {
        let colors = &look.colors;
        let header = Rect::new(
            card.x + space::SM + shift,
            card.y + space::SM,
            card.w - 2.0 * space::SM,
            ROW_HEIGHT,
        );
        let content = header.inset_xy(space::SM, 0.0);
        let (title, status, switch) = match self.page {
            Page::Wifi => (
                "Wi-Fi",
                self.wifi
                    .as_ref()
                    .filter(|wifi| wifi.powered && wifi.scanning)
                    .map(|_| "Scanning…"),
                Some(self.wifi_switch.get(now)),
            ),
            Page::Bluetooth => (
                "Bluetooth",
                self.bluetooth
                    .as_ref()
                    .filter(|bluetooth| bluetooth.powered && bluetooth.discovering)
                    .map(|_| "Searching…"),
                Some(self.bluetooth_switch.get(now)),
            ),
            Page::Sound => ("Sound", None, None),
            Page::Displays => ("Displays", None, None),
            _ => ("Theme", None, None),
        };

        canvas.icon(
            icon::CHEVRON_LEFT,
            look.icon,
            colors.subtle,
            content,
            Align::Start,
        );
        let x = content.x + look.icon_width.min(22.0) + space::XS;
        canvas.text_in(
            &Text::new(title, look.base, colors.text).medium(),
            Rect::new(x, content.y, content.w, content.h),
            Align::Start,
        );
        let mut right = content.right();
        if let Some(on) = switch {
            let rect = Rect::new(
                right - SWITCH.0,
                content.y + (content.h - SWITCH.1) / 2.0,
                SWITCH.0,
                SWITCH.1,
            );
            paint_switch(canvas, rect, on, look);
            self.hits.push((
                Rect::new(
                    rect.x - space::SM,
                    header.y,
                    rect.w + 2.0 * space::SM,
                    header.h,
                ),
                Hit::Switch(self.page),
            ));
            right = rect.x - space::MD;
        }
        if let Some(status) = status {
            canvas.text_in(
                &Text::new(status, look.small, colors.muted),
                Rect::new(x, content.y, right - x, content.h),
                Align::End,
            );
        }
        self.hits.push((header, Hit::Back));

        let list = Rect::new(header.x, header.bottom() + space::XS, header.w, 0.0);
        let items = self.items();
        if items.is_empty() {
            let row = list.row(0, ROW_HEIGHT, 0.0).inset_xy(space::SM, 0.0);
            if row.bottom() <= card.bottom() {
                canvas.text_in(
                    &Text::new(self.empty_reason(), look.base, colors.muted),
                    row,
                    Align::Start,
                );
            }
            return list.y + ROW_HEIGHT;
        }

        self.paint_highlight(canvas, list, look, now);
        let prompt = self.prompt_index();
        let rows = self.visible_rows();
        let mut bottom = list.y;
        for (index, item) in items.iter().enumerate().skip(self.offset).take(rows) {
            let row = list.row(self.slot(index), ROW_HEIGHT, 0.0);
            // While the card is still growing, rows below its edge wait.
            if row.bottom() > card.bottom() {
                break;
            }
            let selected = index == self.selected;
            match *item {
                Item::Network(i) => self.paint_network(canvas, row, i, selected, look),
                Item::Device(i) => self.paint_device(canvas, row, i, selected, look),
                Item::Theme(i) => self.paint_theme(canvas, row, i, look),
                Item::Slider(dial) => self.paint_slider(canvas, row, index, dial, look, now),
                Item::Output(i) => self.paint_sound_device(canvas, row, false, i, selected, look),
                Item::Input(i) => self.paint_sound_device(canvas, row, true, i, selected, look),
                Item::Heading(section) => self.paint_heading(canvas, row, section, look, now),
                Item::Silence => {
                    let line = row.inset_xy(space::SM, 0.0);
                    canvas.text_in(
                        &Text::new("Nothing is playing", look.base, look.colors.muted),
                        Rect::new(line.x + look.icon_width + space::SM, line.y, line.w, line.h),
                        Align::Start,
                    );
                }
                Item::Display(display, screen) => {
                    self.paint_display(canvas, row, index, display, screen, look);
                }
                Item::Open(_) | Item::Timer(_) | Item::BeforeSleep | Item::DoNotDisturb => {}
            }
            // Headings are not for choosing; sliders have targets of their own.
            if Self::selectable(*item) && !matches!(item, Item::Slider(_)) {
                self.hits.push((row, Hit::Item(index)));
            }
            bottom = row.bottom();

            if prompt == Some(index) {
                let field = row.translate(0.0, ROW_HEIGHT);
                if field.bottom() <= card.bottom() {
                    self.paint_prompt(canvas, field, look, now);
                    bottom = field.bottom();
                }
            }
        }
        bottom
    }

    /// Settings: the theme, Do not disturb, and the screen's times.
    /// Returns where its content ends.
    fn paint_settings(
        &mut self,
        canvas: &mut Canvas<'_>,
        card: Rect,
        shift: f32,
        look: &Look,
        now: Instant,
    ) -> f32 {
        let colors = &look.colors;
        let list = Rect::new(
            card.x + space::SM + shift,
            card.y + EDGE,
            card.w - 2.0 * space::SM,
            0.0,
        );
        self.paint_highlight(canvas, list, look, now);
        let items = self.items();
        let mut bottom = list.y;
        for (index, item) in items.iter().enumerate() {
            let row = list.row(index, ROW_HEIGHT, 0.0);
            if row.bottom() > card.bottom() {
                break;
            }
            bottom = row.bottom();
            let content = row.inset_xy(space::SM, 0.0);
            let (glyph, title) = match *item {
                Item::Open(page) => {
                    self.paint_entry(canvas, row, index, page, look, now);
                    continue;
                }
                Item::Heading(section) => {
                    self.paint_heading(canvas, row, section, look, now);
                    continue;
                }
                Item::DoNotDisturb if self.quiet => (icon::BELL_OFF, "Do not disturb"),
                Item::DoNotDisturb => (icon::BELL, "Do not disturb"),
                Item::Timer(Timer::Lock) => (icon::LOCK, "Lock after"),
                Item::Timer(Timer::ScreenOff) => (icon::BRIGHTNESS, "Screen off when locked"),
                Item::Timer(Timer::Sleep) => (icon::POWER, "Sleep when locked"),
                _ => (icon::SLEEP, "Lock before sleep"),
            };
            canvas.icon(glyph, look.icon, colors.subtle, content, Align::Start);
            let right = match *item {
                Item::Timer(timer) => self.paint_time(canvas, content, row, index, timer, look),
                Item::DoNotDisturb => {
                    let at = self.quiet_choice(kirei_core::awake::unix_now());
                    let text = match (self.quiet, self.quiet_until) {
                        (false, _) => "Off".to_owned(),
                        (true, 0) => "On".to_owned(),
                        (true, until) => format!("Until {}", crate::commands::clock_at(until)),
                    };
                    let steps = Steps {
                        text: &text,
                        width: UNTIL,
                        sooner: at > 0,
                        later: at + 1 < super::QUIET_CHOICES,
                        hits: (Hit::QuietStep(index, -1), Hit::QuietStep(index, 1)),
                    };
                    self.paint_steps(canvas, content, row, &steps, look)
                }
                _ => {
                    let on = self.before_sleep_switch.get(now);
                    // In line with the switches on the first page.
                    let rect = Rect::new(
                        content.right() - CHEVRON - space::XS - SWITCH.0,
                        content.y + (content.h - SWITCH.1) / 2.0,
                        SWITCH.0,
                        SWITCH.1,
                    );
                    paint_switch(canvas, rect, on, look);
                    rect.x - space::MD
                }
            };
            let x = content.x + look.icon_width + space::SM;
            let title = Text::new(title, look.base, colors.text)
                .medium()
                .max_width(right - x);
            canvas.text_in(
                &title,
                Rect::new(x, content.y, right - x, content.h),
                Align::Start,
            );
            self.hits.push((row, Hit::Item(index)));
        }
        bottom
    }

    /// A time at the end of its row, between the arrows that step it.
    /// Returns where the row's words must end.
    fn paint_time(
        &mut self,
        canvas: &mut Canvas<'_>,
        content: Rect,
        row: Rect,
        index: usize,
        timer: Timer,
        look: &Look,
    ) -> f32 {
        let seconds = self.lock.get(timer);
        let choices = timer.choices();
        let (first, last) = (choices[0], choices[choices.len() - 1]);
        let text = duration(seconds);
        let steps = Steps {
            text: &text,
            width: TIME,
            sooner: seconds != first,
            later: seconds != last,
            hits: (Hit::Step(index, timer, -1), Hit::Step(index, timer, 1)),
        };
        self.paint_steps(canvas, content, row, &steps, look)
    }

    /// A choice at the end of its row, between the arrows that step it.
    /// Returns where the row's words must end.
    fn paint_steps(
        &mut self,
        canvas: &mut Canvas<'_>,
        content: Rect,
        row: Rect,
        steps: &Steps<'_>,
        look: &Look,
    ) -> f32 {
        let colors = &look.colors;
        let later = Rect::new(content.right() - CHEVRON, content.y, CHEVRON, content.h);
        let time = Rect::new(later.x - steps.width, content.y, steps.width, content.h);
        let sooner = Rect::new(time.x - CHEVRON, content.y, CHEVRON, content.h);
        // An arrow with nowhere to go is shown faintly.
        let arrow = |canvas: &mut Canvas<'_>, glyph, rect, live: bool| {
            let tint = if live {
                colors.subtle
            } else {
                colors.highlight_high
            };
            canvas.icon(glyph, look.icon, tint, rect, Align::Center);
        };
        arrow(canvas, icon::CHEVRON_LEFT, sooner, steps.sooner);
        arrow(canvas, icon::CHEVRON_RIGHT, later, steps.later);
        canvas.text_in(
            &Text::new(steps.text, look.small, colors.text),
            time,
            Align::Center,
        );
        // Generous targets, the full height of the row.
        let target = |rect: Rect| Rect::new(rect.x - space::XS, row.y, rect.w + space::SM, row.h);
        self.hits.push((target(sooner), steps.hits.0));
        self.hits.push((target(later), steps.hits.1));
        sooner.x - space::SM
    }

    /// A row about a screen: its name over its rows; on or off and variable
    /// refresh as switches; its size and scale between arrows.
    fn paint_display(
        &mut self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        index: usize,
        display: usize,
        screen: super::Screen,
        look: &Look,
    ) {
        use super::Screen;
        let colors = &look.colors;
        let Some(shown) = self.displays.get(display).cloned() else {
            return;
        };
        let content = row.inset_xy(space::SM, 0.0);
        if screen == Screen::Name {
            let label = Rect::new(
                content.x,
                content.y + space::SM,
                content.w,
                content.h - space::SM,
            );
            canvas.text_in(
                &Text::new(&shown.label, look.small, colors.subtle).medium(),
                label,
                Align::Start,
            );
            return;
        }
        let (glyph, title) = match screen {
            Screen::Power => (icon::POWER, "On"),
            Screen::Mode => (icon::DISPLAY, "Resolution"),
            Screen::Scale => (icon::SEARCH, "Scale"),
            _ => (icon::BRIGHTNESS, "Variable refresh"),
        };
        canvas.icon(glyph, look.icon, colors.subtle, content, Align::Start);
        let right = match screen {
            Screen::Power | Screen::Vrr => {
                let on = if screen == Screen::Power {
                    shown.on
                } else {
                    shown.vrr
                };
                let rect = Rect::new(
                    content.right() - CHEVRON - space::XS - SWITCH.0,
                    content.y + (content.h - SWITCH.1) / 2.0,
                    SWITCH.0,
                    SWITCH.1,
                );
                paint_switch(canvas, rect, if on { 1.0 } else { 0.0 }, look);
                rect.x - space::MD
            }
            _ => {
                let (value, back, on) = if screen == Screen::Mode {
                    (
                        shown.mode_text(),
                        shown.mode_step(-1).is_some(),
                        shown.mode_step(1).is_some(),
                    )
                } else {
                    (
                        shown.scale_text(),
                        shown.scale_step(-1).is_some(),
                        shown.scale_step(1).is_some(),
                    )
                };
                let text = Text::new(&value, look.small, colors.text);
                let width = canvas.measure(&text).w.ceil().max(TIME);
                let later = Rect::new(content.right() - CHEVRON, content.y, CHEVRON, content.h);
                let middle = Rect::new(later.x - width, content.y, width, content.h);
                let sooner = Rect::new(middle.x - CHEVRON, content.y, CHEVRON, content.h);
                let arrow = |canvas: &mut Canvas<'_>, glyph, rect, live: bool| {
                    let tint = if live {
                        colors.subtle
                    } else {
                        colors.highlight_high
                    };
                    canvas.icon(glyph, look.icon, tint, rect, Align::Center);
                };
                arrow(canvas, icon::CHEVRON_LEFT, sooner, back);
                arrow(canvas, icon::CHEVRON_RIGHT, later, on);
                canvas.text_in(&text, middle, Align::Center);
                let target =
                    |rect: Rect| Rect::new(rect.x - space::XS, row.y, rect.w + space::SM, row.h);
                self.hits
                    .push((target(sooner), Hit::DisplayStep(index, -1)));
                self.hits.push((target(later), Hit::DisplayStep(index, 1)));
                sooner.x - space::SM
            }
        };
        let x = content.x + look.icon_width + space::SM;
        canvas.text_in(
            &Text::new(title, look.base, colors.text)
                .medium()
                .max_width(right - x),
            Rect::new(x, content.y, right - x, content.h),
            Align::Start,
        );
    }

    /// The dots at the foot of the pages that sit side by side: the one
    /// showing drawn long, and brighter.
    /// The first page's foot: two sticker buttons, Displays and All
    /// settings.
    fn paint_footer(&mut self, canvas: &mut Canvas<'_>, card: Rect, look: &Look) {
        let colors = &look.colors;
        let ink = kirei_core::look::ink();
        let y = card.bottom() - space::SM - DOTS_HEIGHT;
        let inner = card.inset_xy(EDGE, 0.0);
        let half = (inner.w - space::SM) / 2.0;
        let buttons = [
            (Rect::new(inner.x, y, half, DOTS_HEIGHT - 4.0), "Displays", colors.overlay, colors.text, Hit::Dot(Page::Displays)),
            (Rect::new(inner.x + half + space::SM, y, half, DOTS_HEIGHT - 4.0), "All settings  →", look.accent, colors.base, Hit::AllSettings),
        ];
        for (rect, words, fill, text, hit) in buttons {
            canvas.fill(rect.translate(3.0, 3.0), 0.0, ink);
            canvas.fill(rect, 0.0, fill);
            canvas.ink(rect, 0.0);
            canvas.text_in(&Text::new(words, look.small, text).medium(), rect, Align::Center);
            self.hits.push((rect, hit));
        }
    }

    #[allow(dead_code)]
    fn paint_dots(&mut self, canvas: &mut Canvas<'_>, card: Rect, look: &Look) {
        const DOT: f32 = 6.0;
        const LONG: f32 = 16.0;
        const GAP: f32 = 6.0;
        let width = LONG + (SIDE_BY_SIDE.len() - 1) as f32 * (DOT + GAP);
        let mut x = card.x + (card.w - width) / 2.0;
        let y = card.bottom() - space::SM - DOTS_HEIGHT;
        let middle = y + DOTS_HEIGHT / 2.0;
        for page in SIDE_BY_SIDE {
            let current = page == self.page;
            let w = if current { LONG } else { DOT };
            let dot = Rect::new(x, middle - DOT / 2.0, w, DOT);
            let tint = if current {
                look.colors.subtle
            } else {
                look.colors.highlight_high
            };
            canvas.fill(dot, 0.0, tint);
            if !current {
                self.hits.push((
                    dot.inset_xy(-GAP, -(DOTS_HEIGHT - DOT) / 2.0),
                    Hit::Dot(page),
                ));
            }
            x += w + GAP;
        }
    }

    /// Why a list page has nothing to list.
    fn empty_reason(&self) -> &'static str {
        match self.page {
            Page::Wifi => match &self.wifi {
                Some(wifi) if !wifi.powered => "Wi-Fi is off",
                Some(wifi) if wifi.scanning => "Looking for networks…",
                _ => "No networks in range",
            },
            Page::Bluetooth => match &self.bluetooth {
                Some(bluetooth) if !bluetooth.powered => "Bluetooth is off",
                _ => "Looking for devices…",
            },
            Page::Sound => "No sound devices",
            Page::Displays => "niri isn't saying which screens there are",
            _ => "",
        }
    }

    /// The selection highlight, gliding between rows.
    fn paint_highlight(&self, canvas: &mut Canvas<'_>, list: Rect, look: &Look, now: Instant) {
        if self.items().is_empty() {
            return;
        }
        let highlight = list
            .row(0, ROW_HEIGHT, 0.0)
            .translate(0.0, self.highlight.get(now) * ROW_HEIGHT);
        if highlight.bottom() <= self.card.bottom() {
            if self.page == Page::Main || self.page == Page::Settings {
                canvas.fill(highlight, radius::CONTROL, look.colors.overlay);
            } else if matches!(
                self.items().get(self.selected),
                Some(Item::Network(_) | Item::Device(_) | Item::Output(_) | Item::Input(_) | Item::Theme(_))
            ) {
                // On a list, the chosen row's shadow is the accent's, and
                // slides from row to row.
                let strip = highlight.inset_xy(0.0, 4.0);
                canvas.fill(strip.translate(5.0, 5.0), 0.0, look.accent);
            }
        }
    }

    fn paint_network(
        &self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        index: usize,
        selected: bool,
        look: &Look,
    ) {
        let Some(network) = self.networks().get(index) else {
            return;
        };
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        sticker_row(canvas, row, colors, network.connected.then_some(colors.foam));
        let lit = if network.connected {
            look.accent
        } else {
            colors.text
        };
        // The same fan as everywhere else, lit as far as the signal reaches.
        let (_, middle) = content.center();
        kirei_ui::figure::draw(
            canvas,
            kirei_core::Figure::Wifi(network.bars()),
            (content.x, (middle - look.icon / 2.0).round()),
            look.icon,
            kirei_ui::figure::Look {
                on: lit,
                off: colors.highlight_med,
                pen: kirei_ui::figure::PEN,
            },
        );

        let busy = self.busy.as_deref() == Some(network.id.as_str());
        let connecting = busy
            || network.connected
                && self
                    .wifi
                    .as_ref()
                    .is_some_and(|wifi| wifi.link == Link::Connecting);
        let trailing = match (connecting, selected, network.connected) {
            (true, ..) => Trailing::Word("Connecting…"),
            // Shown only where it applies, so the list stays quiet.
            (false, true, true) => Trailing::Word("Disconnect"),
            (false, true, false) if self.prompt.is_none() => Trailing::Word("Connect"),
            (false, false, true) => Trailing::Check,
            _ => Trailing::Nothing,
        };
        let locked = network.security != Security::Open;
        paint_label(
            canvas,
            content,
            look,
            &network.name,
            network.connected,
            locked.then_some(icon::LOCK),
            None,
            &trailing,
        );
    }

    fn paint_device(
        &self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        index: usize,
        selected: bool,
        look: &Look,
    ) {
        let Some(device) = self.devices().get(index) else {
            return;
        };
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        sticker_row(canvas, row, colors, device.connected.then_some(colors.iris));
        let tint = if device.connected {
            look.accent
        } else {
            colors.subtle
        };
        canvas.icon(icon::BLUETOOTH, look.icon, tint, content, Align::Start);

        let busy = self.busy.as_deref() == Some(device.id.as_str());
        let trailing = match (busy, selected, device.connected, device.paired) {
            (true, ..) => Trailing::Word("Connecting…"),
            (false, true, true, _) => Trailing::Word("Disconnect"),
            (false, true, false, true) => Trailing::Word("Connect"),
            (false, true, false, false) => Trailing::Word("Pair"),
            (false, false, true, _) => Trailing::Check,
            _ => Trailing::Nothing,
        };
        let detail = device_detail(device);
        paint_label(
            canvas,
            content,
            look,
            &device.name,
            device.connected,
            None,
            detail.as_deref(),
            &trailing,
        );
    }

    /// The heading of a part of the Sound page. The microphone's carries
    /// its on/off switch.
    fn paint_heading(
        &mut self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        section: Section,
        look: &Look,
        now: Instant,
    ) {
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        let title = match section {
            Section::Output => "Output",
            Section::Apps => "Applications",
            Section::Microphone => "Microphone",
            Section::Screen => "Screen & sleep",
        };
        // Set low in its row, so it sits with the rows it heads.
        let label = Rect::new(
            content.x,
            content.y + space::SM,
            content.w,
            content.h - space::SM,
        );
        canvas.text_in(
            &Text::new(title, look.small, colors.subtle).medium(),
            label,
            Align::Start,
        );
        if section == Section::Microphone && self.dial(Dial::Mic).is_some() {
            let rect = Rect::new(
                content.right() - SWITCH.0,
                label.y + (label.h - SWITCH.1) / 2.0,
                SWITCH.0,
                SWITCH.1,
            );
            paint_switch(canvas, rect, self.mic_switch.get(now), look);
            self.hits.push((
                Rect::new(rect.x - space::SM, row.y, rect.w + 2.0 * space::SM, row.h),
                Hit::MicSwitch,
            ));
        }
    }

    /// An output device or a microphone: the one in use is marked, and the
    /// selected one says what choosing it does.
    fn paint_sound_device(
        &self,
        canvas: &mut Canvas<'_>,
        row: Rect,
        input: bool,
        index: usize,
        selected: bool,
        look: &Look,
    ) {
        let Some(device) = self.sound_devices(input).get(index) else {
            return;
        };
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        sticker_row(canvas, row, colors, device.current.then_some(look.accent));
        let glyph = if input {
            icon::MICROPHONE
        } else {
            icon::VOLUME
        };
        let tint = if device.current {
            look.accent
        } else {
            colors.subtle
        };
        canvas.icon(glyph, look.icon, tint, content, Align::Start);
        let trailing = match (device.current, selected) {
            (true, _) => Trailing::Check,
            (false, true) => Trailing::Word("Use"),
            (false, false) => Trailing::Nothing,
        };
        paint_label(
            canvas,
            content,
            look,
            &device.name,
            device.current,
            None,
            None,
            &trailing,
        );
    }

    fn paint_theme(&self, canvas: &mut Canvas<'_>, row: Rect, index: usize, look: &Look) {
        let Some(theme) = self.ctx.themes.offered().get(index).copied() else {
            return;
        };
        let colors = &look.colors;
        let content = row.inset_xy(space::SM, 0.0);
        sticker_row(canvas, row, colors, (theme.id == self.ctx.theme.id).then_some(theme.colors.rose));

        // Each theme previews itself with its own colours.
        let (_, cy) = content.center();
        let swatches = [
            theme.colors.base,
            theme.colors.rose,
            theme.colors.foam,
            theme.colors.iris,
        ];
        for (i, swatch) in swatches.into_iter().enumerate() {
            let cx = content.x + 7.0 + i as f32 * 11.0;
            canvas.dot(cx, cy, 6.0, swatch);
            canvas.ink(Rect::new(cx - 6.0, cy - 6.0, 12.0, 12.0), 0.0);
        }

        let active = theme.id == self.ctx.theme.id;
        let name = Text::new(&theme.name, look.base, colors.text);
        let name = if active { name.medium() } else { name };
        canvas.text_in(
            &name,
            Rect::new(
                content.x + 60.0,
                content.y,
                content.w - 60.0 - 28.0,
                content.h,
            ),
            Align::Start,
        );
        if active {
            canvas.icon(icon::CHECK, look.icon, look.accent, content, Align::End);
        }
    }

    /// The passphrase field under the network it is for.
    fn paint_prompt(&self, canvas: &mut Canvas<'_>, row: Rect, look: &Look, now: Instant) {
        let Some(prompt) = &self.prompt else { return };
        let shared = widget::Look::new(&look.colors, look.accent, look.base);
        let hint = if prompt.rejected {
            "Not accepted — try again"
        } else {
            "Password"
        };
        let style = secret::Style {
            complaint: prompt.rejected && prompt.field.is_empty(),
            ..secret::Style::new(&shared, hint)
        };
        prompt
            .field
            .draw(canvas, row.inset_xy(space::SM, 5.0), &style, now);
    }
}

/// What to say next to a Bluetooth device's name.
fn device_detail(device: &Device) -> Option<String> {
    match (device.connected, device.battery, device.paired) {
        (true, Some(percent), _) => Some(format!("{percent}%")),
        (false, _, false) => Some("Nearby".to_owned()),
        _ => None,
    }
}

/// The text part of a list row: name, an optional small glyph and detail
/// after it, and what the row ends with.
#[allow(clippy::too_many_arguments)]
fn paint_label(
    canvas: &mut Canvas<'_>,
    content: Rect,
    look: &Look,
    name: &str,
    emphasised: bool,
    badge: Option<Icon>,
    detail: Option<&str>,
    trailing: &Trailing<'_>,
) {
    let colors = &look.colors;
    let mut right = content.right();
    match trailing {
        Trailing::Nothing => {}
        Trailing::Word(word) => {
            let word = Text::new(word, look.small, colors.subtle);
            right -= canvas.text_in(&word, content, Align::End).w + space::MD;
        }
        Trailing::Check => {
            canvas.icon(icon::CHECK, look.icon, look.accent, content, Align::End);
            right -= look.icon + space::MD;
        }
    }

    let x = content.x + look.icon_width + space::SM;
    let badge = badge.filter(|_| canvas.glyphs());
    let after = if badge.is_some() {
        look.small + space::SM
    } else {
        0.0
    } + detail.map_or(0.0, |_| 56.0);
    let text = Text::new(name, look.base, colors.text).max_width((right - x - after).max(40.0));
    let text = if emphasised { text.medium() } else { text };
    let mut end = x + canvas
        .text_in(
            &text,
            Rect::new(x, content.y, right - x, content.h),
            Align::Start,
        )
        .w;
    if let Some(badge) = badge {
        let slot = Rect::new(end + space::SM, content.y, look.base, content.h);
        canvas.icon(badge, look.base, colors.muted, slot, Align::Start);
        end = slot.right();
    }
    if let Some(detail) = detail
        && right - end > 48.0
    {
        canvas.text_in(
            &Text::new(detail, look.small, colors.subtle),
            Rect::new(
                end + space::MD,
                content.y,
                right - end - space::MD,
                content.h,
            ),
            Align::Start,
        );
    }
}

/// A row of a list page as kirei draws it: a strip on a hard shadow, and
/// the one in use with a band of `active` down its edge.
fn sticker_row(canvas: &mut Canvas<'_>, row: Rect, colors: &kirei_core::Palette, active: Option<kirei_core::Rgba>) {
    let strip = row.inset_xy(0.0, 4.0);
    canvas.fill(strip.translate(3.0, 3.0), 0.0, kirei_core::look::cast());
    canvas.fill(strip, 0.0, colors.overlay);
    if let Some(band) = active {
        canvas.fill(Rect::new(strip.x, strip.y, 5.0, strip.h), 0.0, band);
    }
    canvas.ink(strip, 0.0);
}

/// An on/off switch; `on` runs from `0` to `1` as it slides.
fn paint_switch(canvas: &mut Canvas<'_>, rect: Rect, on: f32, look: &Look) {
    let colors = &look.colors;
    canvas.fill(rect.translate(2.0, 2.0), 0.0, kirei_core::look::ink().alpha(on));
    canvas.fill(rect, 0.0, colors.highlight_med.mix(colors.foam, on));
    canvas.ink(rect, 0.0);
    let knob = rect.h - 8.0;
    let travel = rect.w - knob - 8.0;
    let block = Rect::new(rect.x + 4.0 + travel * on, rect.y + 4.0, knob, knob);
    canvas.fill(block, 0.0, colors.subtle.mix(colors.base, on));
    canvas.ink(block, 0.0);
}

/// Seconds since the panel first drew: the clock small motions keep.
fn seconds(now: Instant) -> f32 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    now.saturating_duration_since(*START.get_or_init(|| now))
        .as_secs_f32()
}
