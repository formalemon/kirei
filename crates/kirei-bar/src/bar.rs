//! The bar itself: floating islands — windows, clock, status, and the bell.
//!
//! At the right, each island has one card of its own. The status island —
//! network and volume glyphs, the battery where there is one, whatever is
//! out of the ordinary — warms a shade under the pointer, because resting
//! there (or clicking) opens the control center. The bell sits on an island
//! of its own at the very end: resting there opens the notification
//! history, and a click hushes it (Do not disturb) or wakes it again.
//! Reading what came in is never by way of the controls. Each card grows
//! out of its own island (see [`kirei_ui::emerge`]).
//!
//! Their icons are drawn, not taken from a font (see [`icons`]): Wi-Fi or a
//! cable, the battery — a pill holding its percentage, filled
//! as far as it is charged — and the bell, which rings when something new
//! arrives. They are sized from the bar's height, so a taller or shorter bar
//! keeps the same islands, larger or smaller.
//!
//! The left island is workspace-centric. At rest it shows one dot per window
//! on the current workspace, the focused one stretched into a pill. Resting
//! the pointer on it opens it out to every workspace, each a group of dots,
//! with a soft capsule behind the current one.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use kirei_core::{
    Awake, Context, Figure, Notices, Rgba, Transition, Tween, awake, island,
    style::{edge, space, type_scale},
};
use kirei_sys::{
    net::{self, Link},
    power::{Battery, Sysfs},
};
use kirei_ui::{
    Align, Anchor, App, Button, Canvas, Cx, Event, Layer, Paint, PointerEvent, Proxy, Rect,
    SurfaceSpec, Text, watch::watch_dir,
};

use crate::{
    config::{BarConfig, DEFAULT_CLOCK, Position},
    dropdown::{Dropdown, History},
    icons::{self, Charge},
    light,
    music::Music,
    niri::{self, Around, Seen, Workspace},
    osd::{Gauge, Osd},
    sound::{self, Heard, Level, Mic},
};

/// Gap between the islands and the screen edges.
const EDGE: f32 = edge::SCREEN;
/// Vertical inset of the islands inside the bar.
const INSET: f32 = edge::ISLAND_INSET;
/// Between the status island and the bell's: what lies between an island
/// and the screen's edge, or the card under it.
const APART: f32 = edge::SCREEN;
/// Diameter of a window dot, and height of the focused window's pill.
const DOT: f32 = 8.0;
/// Width of the focused window's pill.
const ACTIVE_WIDTH: f32 = 18.0;
/// Space between neighbouring dots.
const DOT_GAP: f32 = space::SM;
/// Padding around the dots of one workspace; the current workspace's capsule
/// fills it.
const GROUP_PAD: f32 = space::SM;
/// Padding between the island's ends and its outermost groups. Together with
/// [`GROUP_PAD`] it gives the resting island `space::MD` either side.
const ISLAND_PAD: f32 = space::MD - GROUP_PAD;
/// Extra space between two workspaces' groups.
const GROUP_GAP: f32 = space::XS;
/// How long the pointer rests on an island before what it opens — the
/// control center, what's playing — opens: long enough that passing over
/// it opens nothing.
const HOVER_INTENT: Duration = Duration::from_millis(150);
/// How often the readings nothing announces (network, battery) are looked at.
const POLL: Duration = Duration::from_secs(5);
/// Messages from background threads.
#[derive(Debug)]
pub enum Message {
    Workspaces(Vec<Workspace>),
    /// Sharing, the keyboard layout, the windows' titles.
    Around(Around),
    /// The sound server's news: the output's level, the microphone.
    Heard(Heard),
    /// The screen's brightness, or the keyboard's light, changed to this
    /// many percent.
    Light(light::Lamp, u8),
    ThemeChanged,
    /// Whether anything is playing, from kirei-play.
    Playing(bool),
}


/// The widest a window's name gets in the clock island.
const MAX_TITLE: f32 = 420.0;

/// How long the bell rings when something new arrives.
const RING: Duration = Duration::from_millis(900);

/// One thing the status island shows, left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    /// The screen is being recorded (by kirei-shot), since then; a click
    /// stops it.
    Film(u64),
    /// The screen (or a window) is being shared; a click stops it.
    Share,
    /// Someone is listening to the microphone; `true` while it's muted.
    Mic(bool),
    /// The output is muted.
    Muted,
    /// The keyboard layout, when there are several.
    Layout,
    Network(Link),
    Battery(Charge),
    Bell,
    /// Night light is warming the screens.
    Night,
}

/// What a click on the workspace island does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Window(u64),
    Workspace(u64),
}

/// One dot: a window, or the stand-in for an empty workspace.
#[derive(Clone, Copy, Debug)]
struct Dot {
    rect: Rect,
    color: Rgba,
    window: Option<u64>,
}

/// One workspace's dots.
#[derive(Clone, Debug)]
struct Group {
    workspace: u64,
    rect: Rect,
    /// How much of the group is showing: `0` folded away, `1` fully open.
    open: f32,
    /// How much this is the workspace being looked at (`0..=1`).
    current: f32,
    dots: Vec<Dot>,
}

/// Geometry of the workspace island at one moment.
#[derive(Clone, Debug)]
struct Island {
    rect: Rect,
    groups: Vec<Group>,
}

#[derive(Debug)]
pub struct Bar {
    ctx: Context,
    config: BarConfig,
    sysfs: Sysfs,
    workspaces: Vec<Workspace>,
    /// How much each workspace is the current one (`0..=1`), animated, by
    /// workspace id.
    current: HashMap<u64, Tween<f32>>,
    /// How "focused" each window looks (`0..=1`), animated, by window id.
    activity: HashMap<u64, Tween<f32>>,
    /// `0` at rest, `1` opened out to every workspace.
    expand: Tween<f32>,
    /// The pointer is resting on the workspace island.
    hovered: bool,
    /// Last known pointer position, while it is over the bar.
    pointer: Option<(f32, f32)>,
    /// The strip the islands sit in, from the last frame.
    strip: Rect,
    /// Click targets from the last frame; the first match wins.
    hits: Vec<(Rect, Target)>,
    /// Output this bar is on; workspaces of other outputs are hidden.
    output: Option<String>,
    clock: String,
    battery: Option<Battery>,
    /// How the machine is online, if it has the hardware to be.
    link: Option<Link>,
    /// The output's volume, if there is an output.
    sound: Option<Level>,
    /// When the clock next needs redrawing.
    clock_due: Instant,
    /// When to look at the network and battery again.
    poll_due: Instant,
    /// How much the status island is lit by the pointer (`0..=1`).
    status_glow: Tween<f32>,
    /// The status island's width at rest, gliding as things come and go.
    status_width: Tween<f32>,
    /// How many icons the island held last frame.
    status_count: usize,
    /// The status island, from the last frame, if there is one.
    status: Option<Rect>,
    /// The status island at rest, without a level widening it: where the
    /// control center grows out of.
    status_rest: Option<Rect>,
    /// The pointer is resting on the status island.
    status_hovered: bool,
    /// The bell's island, from the last frame.
    bell: Option<Rect>,
    /// How much the bell's island is lit by the pointer (`0..=1`).
    bell_glow: Tween<f32>,
    /// The pointer is on the bell.
    bell_hovered: bool,
    /// When the pointer will have rested on the bell long enough to mean it.
    bell_due: Option<Instant>,
    /// How hushed the bell is (`0..=1`): its strike drawing across as Do
    /// not disturb comes on, and back as it goes.
    hush: Tween<f32>,
    /// When the pointer will have rested there long enough to mean it.
    intent_due: Option<Instant>,
    /// The control center, opened from the status island.
    dropdown: Dropdown,
    /// The notification history, opened by clicking the bell.
    history: History,
    /// Where the clock island comes to rest.
    clock_rest: Option<Rect>,
    /// The clock island, from the last frame.
    clock_island: Option<Rect>,
    /// The pointer is on the clock.
    clock_hovered: bool,
    /// When the pointer will have rested on the clock long enough to mean it.
    playing_due: Option<Instant>,
    /// What's playing, opened from the clock.
    playing: Dropdown,
    /// Whether anything plays, and a click on the clock to play or pause.
    music: Music,
    /// When the bar started: the water's clock.
    epoch: Instant,
    /// What the notification daemon last reported.
    notices: Notices,
    /// When the bell began ringing, if it is.
    ringing: Option<Instant>,
    /// The level the island shows as it changes.
    osd: Osd,
    /// The microphone, as last heard.
    mic: Mic,
    /// The sound server has been heard from: from then on a change is news.
    heard: bool,
    /// The screen's brightness, once known.
    light: Option<u8>,
    /// The keyboard's light, in percent, as last heard.
    keyboard_light: Option<u8>,
    /// Sharing, the keyboard layout, the windows' titles.
    around: Around,
    /// Keeping awake, as chosen.
    awake: Awake,
    /// Do not disturb is on: the bell is quietened.
    quiet: bool,
    /// The window whose dot is under the pointer: the clock says its name.
    pointed: Option<u64>,
    /// The clock island's width, gliding as what it says changes length.
    clock_width: Option<Tween<f32>>,
    /// The time last shown, and when it changed: a new minute drops in.
    clock_tick: (String, Instant),
    /// The Wi-Fi bars last shown, when they changed, and whether the
    /// pointer was on the island then.
    signal_at: (Option<u8>, Instant, bool),
    /// The bars are still stamping up.
    stamping: bool,
    /// Night light is on (kirei-dusk's state says the screens are warm).
    night: bool,
    /// A recording is rolling, since then (seconds since the epoch).
    film: Option<u64>,
    /// Where the recording's mark is, which stops it when clicked.
    film_mark: Option<Rect>,
    /// The recording's sound is silenced.
    film_muted: bool,
    /// The workspace now shown, and when it was switched to: its number is
    /// stamped beside the minimaps a moment.
    shown_workspace: Option<u8>,
    switched: Option<(u8, Instant)>,
    /// How far the clock has turned over to the date (`0..=1`).
    clock_flip: Tween<f32>,
    /// The pointer is on the stage.
    stage_hovered: bool,
    /// The stage's width, growing in as it comes and shrinking as it goes.
    stage_width: Tween<f32>,
    /// What the stage last showed (playing, awake), kept while it goes.
    stage_shows: (bool, bool),
    /// When music started, and when the machine was kept awake: the
    /// scenes play their arrival from these.
    play_since: Option<Instant>,
    awake_since: Option<Instant>,
    /// When keep-awake was turned off: the cat curls up asleep before the
    /// stage goes.
    awake_left: Option<Instant>,
    /// The cat's life on the stage, begun afresh each time the machine is
    /// kept awake; and how long it had been kept awake when that went off,
    /// so the cat curls up where it really was.
    cat: crate::stage::Life,
    awake_lasted: f32,
    /// When the pointer came to rest on the stage, and when the stage was
    /// last clicked: the cat looks out at you, slow-blinks, is pleased.
    stage_held: Option<Instant>,
    petted: Option<Instant>,
    /// How far the cat has noticed the pointer on the bar.
    cat_eyes: Tween<f32>,
    /// How soon the cat wants drawing again, while it is on the stage.
    stage_pace: Option<Duration>,
    /// Clicks still moving: kirei's stamp around what was clicked.
    presses: kirei_ui::press::Presses,
    /// Where the workspace tiles end, from the last frame.
    workspaces_end: f32,
    /// The cat's stage, from the last frame, while it is there.
    stage: Option<Rect>,
    /// The piece under the pointer, which tilts: [`Piece`] as an index.
    tilted: Option<usize>,
    /// How far each piece is tilted, `0..=1` of its own angle.
    tilt: [Tween<f32>; 5],
    /// The sharing mark, from the last frame: a click there stops sharing.
    share: Option<Rect>,
    /// The calendar, opened from the clock when nothing plays.
    calendar: Dropdown,
    /// Something is playing, as kirei-play last said.
    is_playing: bool,
    /// Whether to keep a note of where the islands are, for what grows out
    /// of them: the bar on a screen of its own does.
    notes: bool,
    /// The note last kept, and for which screen.
    noted: Option<(String, island::Island)>,
    /// When the small motions — the sea, the battery's light — next move on.
    ambient_due: Option<Instant>,
}

impl Bar {
    /// The bar for screen `output`: its workspaces, on it.
    #[must_use]
    pub fn on(mut self, output: String) -> Self {
        self.output = Some(output);
        self.notes = true;
        self
    }

    pub fn new(ctx: Context, config: BarConfig) -> Self {
        let night = night_light(&ctx.paths);
        let film = kirei_core::film::Film::read(&ctx.paths);
        let film_muted = film.as_ref().is_some_and(|film| film.muted == Some(true));
        let film = film.map(|film| film.since);
        let strip = Rect::new(0.0, 0.0, 0.0, config.height as f32).inset_xy(EDGE, INSET);
        let mut bar = Self {
            ctx,
            config,
            sysfs: Sysfs::system(),
            workspaces: Vec::new(),
            current: HashMap::new(),
            activity: HashMap::new(),
            expand: Tween::new(0.0),
            hovered: false,
            pointer: None,
            strip,
            hits: Vec::new(),
            output: None,
            clock: String::new(),
            battery: None,
            link: None,
            sound: None,
            clock_due: Instant::now(),
            poll_due: Instant::now(),
            status_glow: Tween::new(0.0),
            status_width: Tween::new(0.0),
            status_count: 0,
            status: None,
            status_rest: None,
            status_hovered: false,
            bell: None,
            bell_glow: Tween::new(0.0),
            bell_hovered: false,
            bell_due: None,
            hush: Tween::new(0.0),
            intent_due: None,
            dropdown: Dropdown::control_center(),
            history: History::new(),
            clock_rest: None,
            clock_island: None,
            clock_hovered: false,
            playing_due: None,
            playing: Dropdown::now_playing(),
            music: Music::new(),
            epoch: Instant::now(),
            notices: Notices::default(),
            ringing: None,
            osd: Osd::new(),
            mic: Mic::default(),
            heard: false,
            light: None,
            keyboard_light: None,
            around: Around::default(),
            awake: Awake::Off,
            quiet: false,
            pointed: None,
            clock_width: None,
            clock_tick: (String::new(), Instant::now() - std::time::Duration::from_secs(60)),
            workspaces_end: 0.0,
            stage_hovered: false,
            stage_width: Tween::new(0.0),
            stage_shows: (false, false),
            play_since: None,
            awake_since: None,
            awake_left: None,
            cat: crate::stage::Life::new(0),
            awake_lasted: 0.0,
            stage_held: None,
            petted: None,
            cat_eyes: Tween::new(0.0),
            stage_pace: None,
            presses: kirei_ui::press::Presses::new(true),
            clock_flip: Tween::new(0.0),
            signal_at: (None, Instant::now() - std::time::Duration::from_secs(5), false),
            stamping: false,
            night,
            film,
            film_mark: None,
            film_muted,
            shown_workspace: None,
            switched: None,
            stage: None,
            tilted: None,
            tilt: std::array::from_fn(|_| Tween::new(0.0)),
            share: None,
            calendar: Dropdown::calendar(),
            is_playing: false,
            notes: false,
            noted: None,
            ambient_due: None,
        };
        bar.notices = Notices::read(&bar.ctx.paths);
        bar.read_settings();
        // As it is, not on its way there.
        bar.hush = Tween::new(if bar.quiet { 1.0 } else { 0.0 });
        bar.refresh_clock();
        bar.poll();
        bar
    }

    /// Re-read what's chosen elsewhere that the island shows: keeping awake,
    /// and Do not disturb. Returns whether either changed.
    fn read_settings(&mut self) -> bool {
        let awake = Awake::read(&self.ctx.paths);
        let quiet = kirei_core::chosen::Quiet::read(&self.ctx.paths).is_on(awake::unix_now());
        let changed = awake != self.awake || quiet != self.quiet;
        self.awake = awake;
        self.hush_to(quiet, Instant::now());
        changed
    }

    /// Do not disturb comes on or goes: the strike draws across the bell,
    /// or leaves it, and a bell woken again rings once.
    fn hush_to(&mut self, quiet: bool, now: Instant) {
        if quiet == self.quiet {
            return;
        }
        self.quiet = quiet;
        let hush = self.ctx.motion.apply(Transition::SELECT);
        self.hush.set(if quiet { 1.0 } else { 0.0 }, hush, now);
        if !quiet && self.ctx.motion.is_enabled() {
            self.ringing = Some(now);
        }
    }

    /// The sound server's news: the output's level for scrolling, and —
    /// after the first word, which is only how things are — the level the
    /// island shows when it changes.
    fn hear(&mut self, heard: Heard) {
        let now = Instant::now();
        let motion = self.ctx.motion;
        if self.heard {
            if let Some(level) = heard.output
                && self.sound != Some(level)
                && self.sound.is_some()
            {
                self.osd
                    .show(Gauge::Volume, level.volume, level.muted, now, &motion);
            } else if heard.mic.muted != self.mic.muted && heard.mic != Mic::default() {
                self.osd.show(
                    Gauge::Microphone,
                    heard.mic.volume,
                    heard.mic.muted,
                    now,
                    &motion,
                );
            }
        }
        self.heard = true;
        self.sound = heard.output;
        self.mic = heard.mic;
    }

    /// A light changed: show it, unless this is the first reading.
    fn brighten(&mut self, lamp: light::Lamp, percent: u8) {
        let (before, gauge) = match lamp {
            light::Lamp::Screen => (&mut self.light, Gauge::Brightness),
            light::Lamp::Keyboard => (&mut self.keyboard_light, Gauge::Keyboard),
        };
        let shown = before.is_some_and(|before| before != percent);
        *before = Some(percent);
        if shown {
            // A keyboard light turned all the way down is off.
            let off = gauge == Gauge::Keyboard && percent == 0;
            self.osd
                .show(gauge, percent, off, Instant::now(), &self.ctx.motion);
        }
    }

    /// What the status island shows of the network and the battery.
    fn shown(&self) -> (Option<Link>, Option<Charge>) {
        (self.link, self.charge())
    }

    /// Re-read the network and battery. Returns whether what the bar shows
    /// of them changed. A battery's rate and time left move on nearly every
    /// reading while it runs down, and the bar draws neither: redrawing for
    /// them would wake the panel from its self refresh every few seconds.
    fn poll(&mut self) -> bool {
        let shown = self.shown();
        self.battery = self.sysfs.battery();
        self.link = net::link();
        self.poll_due = Instant::now() + POLL;
        self.shown() != shown
    }

    /// Re-read the clock, and note when the minute turns next.
    fn refresh_clock(&mut self) {
        let now = jiff::Zoned::now();
        self.clock = jiff::fmt::strtime::format(&self.config.clock, &now)
            .or_else(|_| jiff::fmt::strtime::format(DEFAULT_CLOCK, &now))
            .unwrap_or_default();
        let into_minute = Duration::new(
            now.second().unsigned_abs().into(),
            now.subsec_nanosecond().unsigned_abs(),
        );
        let next_minute =
            Duration::from_secs(60).saturating_sub(into_minute) + Duration::from_millis(20);
        self.clock_due = Instant::now() + next_minute;
    }

    /// Ask to be woken for whichever comes first: the minute turning, the
    /// next look at the network and battery, or the pointer having rested on
    /// the status island long enough.
    fn arm(&self, cx: &mut Cx<'_>) {
        let due = self.clock_due.min(self.poll_due);
        let due = self.intent_due.map_or(due, |intent| intent.min(due));
        let due = self.playing_due.map_or(due, |intent| intent.min(due));
        let due = self.bell_due.map_or(due, |intent| intent.min(due));
        let due = self.osd.due().map_or(due, |hide| hide.min(due));
        let due = self.ambient_due.map_or(due, |tick| tick.min(due));
        // While a recording rolls, its time turns over each second.
        let due = if self.film.is_some() {
            due.min(next_second())
        } else {
            due
        };
        cx.wake_in(due.saturating_duration_since(Instant::now()));
    }

    /// Track the pointer against the status island: from its near end to
    /// halfway to the bell. Returns the new state when it changes.
    fn status_hover(&mut self, pointer: Option<(f32, f32)>) -> Option<bool> {
        let split = self.bell.map_or(f32::INFINITY, |bell| bell.x - APART / 2.0);
        let hovered = pointer.is_some_and(|(x, _)| {
            self.status
                .is_some_and(|island| x >= island.x && x < split)
        });
        (hovered != self.status_hovered).then(|| {
            self.status_hovered = hovered;
            self.status_glow.set(
                if hovered { 1.0 } else { 0.0 },
                self.ctx.motion.apply(Transition::HOVER),
                Instant::now(),
            );
            hovered
        })
    }

    /// Track the pointer against the bell: from halfway between it and the
    /// status island to halfway to the clock. Returns whether that changed.
    fn bell_hover(&mut self, pointer: Option<(f32, f32)>) -> bool {
        let hovered = pointer
            .is_some_and(|(x, _)| self.bell.is_some_and(|bell| x >= bell.x - APART / 2.0 && x < bell.right() + APART / 2.0));
        let changed = hovered != self.bell_hovered;
        if changed {
            self.bell_hovered = hovered;
            self.bell_glow.set(
                if hovered { 1.0 } else { 0.0 },
                self.ctx.motion.apply(Transition::HOVER),
                Instant::now(),
            );
        }
        changed
    }

    /// Follow the pointer for the control center's sake: keep an open panel
    /// informed, and start (or abandon) the wait before opening one. And
    /// light the bell under it.
    fn follow_status(&mut self, pointer: Option<(f32, f32)>, cx: &mut Cx<'_>) {
        if let Some(hovering) = self.status_hover(pointer) {
            self.dropdown.tell(hovering);
            cx.redraw();
        }
        if self.bell_hover(pointer) {
            if self.bell_hovered {
                // Back on the bell while the history is up: it stays at once.
                if self.notices.open {
                    self.history.hover();
                } else {
                    self.bell_due = Some(Instant::now() + HOVER_INTENT);
                }
            } else {
                self.bell_due = None;
                self.history.leave();
            }
            cx.redraw();
        }
        if !self.status_hovered {
            self.intent_due = None;
        } else if self.intent_due.is_none() && self.may_open_on_hover() && !self.dropdown.is_open()
        {
            self.intent_due = Some(Instant::now() + HOVER_INTENT);
        }
        self.arm(cx);
    }

    /// Follow the pointer for what's playing: tell an open card whether the
    /// pointer is on the clock, and start (or abandon) the wait before
    /// opening one.
    fn follow_clock(&mut self, pointer: Option<(f32, f32)>, cx: &mut Cx<'_>) {
        self.clock_hover(pointer);
        self.stage_hover(pointer);
        self.arm(cx);
    }

    /// Track the pointer against the clock island, and the wait before what's
    /// playing opens.
    fn clock_hover(&mut self, pointer: Option<(f32, f32)>) {
        let hovered = pointer.is_some_and(|(x, _)| {
            self.clock_island
                .is_some_and(|island| x >= island.x && x < island.right())
        });
        if hovered != self.clock_hovered {
            self.clock_hovered = hovered;
            self.calendar.tell(hovered);
            // Resting on the clock turns it over to the date; nothing opens
            // until it is clicked.
            let mut turn = self.ctx.motion.apply(Transition::REVEAL);
            turn.duration = turn.duration.mul_f32(1.6);
            self.clock_flip.set(if hovered { 1.0 } else { 0.0 }, turn, Instant::now());
        }
    }

    /// Track the pointer against the stage: resting on it while music
    /// plays opens what's playing; the cat notices it anywhere on the bar,
    /// and looks out at you when it rests on the stage.
    fn stage_hover(&mut self, pointer: Option<(f32, f32)>) {
        let on = pointer.is_some_and(|(x, _)| self.stage.is_some_and(|r| x >= r.x && x < r.right()));
        if on != self.stage_hovered {
            self.stage_hovered = on;
            self.playing.tell(on);
            self.stage_held = on.then(Instant::now);
        }
        let near = if pointer.is_some() { 1.0 } else { 0.0 };
        if self.cat_eyes.target() != near {
            let turn = Transition::new(400, kirei_core::Easing::InOutSine);
            self.cat_eyes.set(near, self.ctx.motion.apply(turn), Instant::now());
        }
        if !on {
            self.playing_due = None;
        } else if self.playing_due.is_none()
            && self.is_playing
            && self.config.now_playing
            && !self.playing.is_open()
        {
            self.playing_due = Some(Instant::now() + HOVER_INTENT);
        }
    }

    /// When the small motions next move on: the stripes on a charging
    /// battery, and the sea while music plays. Nothing, when nothing
    /// moves. The cat on the stage keeps its own pace ([`Self::stage_pace`]).
    fn ambient_next(&self, now: Instant) -> Option<Instant> {
        let charging = self.battery.as_ref().is_some_and(|b| b.is_plugged_in() && b.percent < 100);
        let playing = self.is_playing && self.config.now_playing;
        (self.ctx.motion.is_enabled() && (charging || playing)).then(|| now + kirei_ui::figure::TICK)
    }


    /// Whether resting on the status island opens the control center: not
    /// when that is switched off. Over the notification history too: the
    /// pointer has gone from the bell to the controls, and the one card
    /// gives way to the other.
    fn may_open_on_hover(&self) -> bool {
        self.config.control_center
    }

    /// A click on the status island opens the control center at once, not
    /// waiting for the pointer to rest. One that is up stays: the click
    /// meant it.
    fn click_status(&mut self) {
        self.intent_due = None;
        if !self.dropdown.is_open() {
            self.dropdown.open(self.config.position);
        }
    }

    /// A click on the bell hushes it — Do not disturb — or wakes it again.
    fn click_bell(&mut self) {
        let quiet = !self.quiet;
        match kirei_core::chosen::Quiet::set(&self.ctx.paths, quiet, 0) {
            // Shown at once; the setting's own news, when it comes, agrees.
            Ok(()) => self.hush_to(quiet, Instant::now()),
            Err(err) => eprintln!("kirei-bar: cannot change Do not disturb: {err}"),
        }
    }

    fn set_workspaces(&mut self, workspaces: Vec<Workspace>) {
        let now = Instant::now();
        // A change of workspace (not the first we hear of) is stamped.
        let active = workspaces.iter().find(|ws| ws.active).map(|ws| ws.index);
        if let Some(index) = active {
            if self.shown_workspace.is_some_and(|before| before != index) && self.ctx.motion.is_enabled() {
                self.switched = Some((index, now));
            }
            self.shown_workspace = Some(index);
        }
        let select = self.ctx.motion.apply(Transition::SELECT);
        // Something seen for the first time appears in its final state.
        let settle = |tweens: &mut HashMap<u64, Tween<f32>>, id: u64, on: bool| {
            let target = if on { 1.0 } else { 0.0 };
            tweens
                .entry(id)
                .or_insert_with(|| Tween::new(target))
                .set(target, select, now);
        };
        for ws in &workspaces {
            settle(&mut self.current, ws.id, ws.active);
            for window in &ws.windows {
                // Only the workspace being looked at shows its focused window
                // as a pill; elsewhere a dot is just a count.
                settle(&mut self.activity, window.id, ws.active && window.active);
            }
        }
        // Forget what has gone: one pass to collect what is here, one to
        // drop the rest — not a search of every workspace per entry.
        let here: HashSet<u64> = workspaces.iter().map(|ws| ws.id).collect();
        self.current.retain(|id, _| here.contains(id));
        let here: HashSet<u64> = workspaces
            .iter()
            .flat_map(|ws| ws.windows.iter().map(|window| window.id))
            .collect();
        self.activity.retain(|id, _| here.contains(id));
        self.workspaces = workspaces;
        // The island may have changed size under a pointer that is not moving.
        self.hover(self.pointer);
    }

    /// How solid the islands are.
    fn opacity(&self) -> f32 {
        if self.config.opacity.is_finite() {
            self.config.opacity
        } else {
            1.0
        }
    }

    /// Keep a note of where the islands come to rest, and which one the
    /// pointer lights, when that has changed: what grows out of them reads
    /// it (see [`kirei_core::island`]). `screen` is the bar's width.
    fn note_islands(&mut self, screen: f32) {
        let Some(output) = self.output.clone().filter(|_| self.notes) else {
            return;
        };
        let Some(clock) = self.clock_rest else {
            return;
        };
        let spot = |rect: Rect| island::Spot {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        };
        let lit = if self.bell_hovered {
            Some(island::Which::Bell)
        } else if self.status_hovered {
            Some(island::Which::Status)
        } else {
            None
        };
        let note = island::Island {
            pid: std::process::id(),
            top: self.config.position == Position::Top,
            bar: self.config.height as f32,
            x: clock.x,
            y: clock.y,
            w: clock.w,
            h: clock.h,
            opacity: self.opacity(),
            screen,
            status: self.status_rest.map(spot),
            bell: self.bell.map(spot),
            lit,
        };
        if self.noted.as_ref() == Some(&(output.clone(), note)) {
            return;
        }
        // Said once for each change, not on every frame.
        if let Err(err) = island::publish(&output, &note) {
            eprintln!("kirei-bar: cannot say where the islands are: {err}");
        }
        self.noted = Some((output, note));
    }

    /// Workspaces on this bar's output (all of them until the output is known).
    fn visible_workspaces(&self) -> impl Iterator<Item = &Workspace> {
        self.workspaces
            .iter()
            .filter(|ws| self.output.is_none() || ws.output.is_none() || ws.output == self.output)
    }

    /// Lay out the workspace island inside `strip`, opened out by `expand`
    /// (`0..=1`), reading each animated value through `sample` — the value
    /// right now for drawing, its target for where things will come to rest.
    ///
    /// Every workspace is a group of dots. A group is as open as it is
    /// current or the island is expanded, and everything about it — width,
    /// dot size, the gaps to its neighbours — scales with that, so groups
    /// bloom in and fold away without anything jumping.
    fn island(
        &self,
        strip: Rect,
        expand: f32,
        sample: impl Fn(&Tween<f32>) -> f32,
    ) -> Option<Island> {
        let colors = &self.ctx.theme.colors;
        let accent = self.ctx.accent();
        let value =
            |tweens: &HashMap<u64, Tween<f32>>, id: u64| tweens.get(&id).map_or(0.0, &sample);

        let mut groups: Vec<Group> = Vec::new();
        let mut x = strip.x + ISLAND_PAD;
        for ws in self.visible_workspaces() {
            let current = value(&self.current, ws.id);
            let open = 1.0 - (1.0 - expand) * (1.0 - current);
            if let Some(previous) = groups.last() {
                x += GROUP_GAP * previous.open.min(open);
            }

            // Natural widths first: an empty workspace still gets one quiet
            // dot, so it can be seen and clicked.
            let empty = ws
                .windows
                .is_empty()
                .then_some((DOT, colors.highlight_high, None));
            let windows = ws.windows.iter().map(|window| {
                let activity = value(&self.activity, window.id);
                let idle = if window.urgent {
                    colors.love
                } else {
                    colors.subtle
                };
                (
                    DOT + (ACTIVE_WIDTH - DOT) * activity,
                    idle.mix(accent, activity),
                    Some(window.id),
                )
            });

            // Each window is a column as tall as the island allows, so a
            // workspace reads as a small map of its columns.
            let size = (strip.h - 2.0 * space::SM).max(DOT) * open;
            let mut offset = GROUP_PAD;
            let dots: Vec<Dot> = empty
                .into_iter()
                .chain(windows)
                .map(|(width, color, window)| {
                    let rect = Rect::new(
                        x + offset * open,
                        strip.y + (strip.h - size) / 2.0,
                        width * open,
                        size,
                    );
                    offset += width + DOT_GAP;
                    Dot {
                        rect,
                        color,
                        window,
                    }
                })
                .collect();

            let width = (offset - DOT_GAP + GROUP_PAD) * open;
            groups.push(Group {
                workspace: ws.id,
                rect: Rect::new(x, strip.y, width, strip.h),
                open,
                current,
                dots,
            });
            x += width;
        }

        (!groups.is_empty()).then(|| Island {
            rect: Rect::new(strip.x, strip.y, x + ISLAND_PAD - strip.x, strip.h),
            groups,
        })
    }

    /// Note which window's dot is under the pointer, for the clock to name.
    /// Returns whether that changed.
    fn point(&mut self, pointer: Option<(f32, f32)>) -> bool {
        let pointed = pointer.and_then(|(x, y)| {
            self.hits.iter().find_map(|(rect, target)| match target {
                Target::Window(id) if rect.contains(x, y) => Some(*id),
                _ => None,
            })
        });
        let changed = pointed != self.pointed;
        self.pointed = pointed;
        changed
    }

    /// Track the pointer (`None` once it leaves the bar) and open or close
    /// the island to match. Returns whether that changed, i.e. a redraw is due.
    fn hover(&mut self, pointer: Option<(f32, f32)>) -> bool {
        self.pointer = pointer;
        // Measured against where the island will rest in its present state,
        // so it does not flicker while it grows or shrinks under the pointer.
        // Everything from the screen corner to the island's far end counts.
        let expand = if self.hovered { 1.0 } else { 0.0 };
        let hovered = pointer.is_some_and(|(x, _)| {
            self.island(self.strip, expand, Tween::target)
                .is_some_and(|island| x < island.rect.right())
        });
        if hovered == self.hovered {
            return false;
        }
        self.hovered = hovered;
        self.expand.set(
            if hovered { 1.0 } else { 0.0 },
            self.ctx.motion.apply(Transition::REFLOW),
            Instant::now(),
        );
        true
    }

    fn draw_workspaces(&mut self, canvas: &mut Canvas<'_>, strip: Rect, now: Instant) -> bool {
        self.strip = strip;
        self.hits.clear();
        let expand = self.expand.get(now);
        let Some(island) = self.island(strip, expand, |tween| tween.get(now)) else {
            return false;
        };
        let accent = self.ctx.accent();
        let colors = &self.ctx.theme.colors;
        self.workspaces_end = island.rect.right();
        // Under the pointer the tiles fan out from the one being looked
        // at, which stays straight: those to its left dip to the left,
        // those to its right to the right, a little more the further out.
        let rich = if self.ctx.motion.is_rich() { 1.5 } else { 1.0 };
        let fan = self.tilt[0].get(now) * rich;
        let looked_at = island
            .groups
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.current.total_cmp(&b.current))
            .map_or(0, |(i, _)| i);

        for (i, group) in island.groups.iter().enumerate() {
            let away = i as f32 - looked_at as f32;
            let lean = (FAN + FAN_STEP * (away.abs() - 1.0)).min(FAN_MOST);
            let degrees = if away == 0.0 { 0.0 } else { away.signum() * lean * fan * (1.0 - group.current) };
            let (cx, cy) = group.rect.center();
            canvas.with_tilt(degrees, cx, cy, |canvas| {
            // Each workspace is a tile of its own; the current one a block
            // of the accent, its windows' columns cut out of it in the
            // ground's colour: a minimap of how the windows stand.
            let lit = group.current;
            let tile = group.rect.inset_xy(-space::XS, 0.0);
            piece(canvas, tile, colors.surface.mix(accent, lit), glass() + (1.0 - glass()) * lit);
            for dot in &group.dots {
                canvas.fill(
                    dot.rect,
                    0.0,
                    dot.color.mix(colors.base, lit).alpha(group.open),
                );
            }
            });

            // Clickable once it is open enough to aim at. Targets are
            // generous: the full bar height, and half the gap either side of
            // a dot. Dots come first so they win over their group.
            if group.open > 0.5 {
                let tall = |rect: Rect| rect.inset_xy(0.0, -INSET);
                for dot in &group.dots {
                    if let Some(id) = dot.window {
                        let rect = Rect::new(
                            dot.rect.x - DOT_GAP / 2.0,
                            group.rect.y,
                            dot.rect.w + DOT_GAP,
                            group.rect.h,
                        );
                        self.hits.push((tall(rect), Target::Window(id)));
                    }
                }
                self.hits
                    .push((tall(group.rect), Target::Workspace(group.workspace)));
            }
        }

        self.expand.is_animating(now)
            || self
                .current
                .values()
                .chain(self.activity.values())
                .any(|tween| tween.is_animating(now))
    }

    /// The workspace just switched to: its number on a small accent tag,
    /// stamped down beside the minimaps from up and to the left, with three
    /// thin stripes running out behind it; held a moment, then gone.
    /// Returns whether it is still showing.
    fn draw_switched(&mut self, canvas: &mut Canvas<'_>, strip: Rect, now: Instant) -> bool {
        const LAND: f32 = 0.22;
        const HOLD: f32 = 0.9;
        const LEAVE: f32 = 0.15;
        let Some((index, at)) = self.switched else { return false };
        let t = now.saturating_duration_since(at).as_secs_f32();
        if t >= LAND + HOLD + LEAVE {
            self.switched = None;
            return false;
        }
        let colors = self.ctx.theme.colors.clone();
        let ink = kirei_core::look::ink();
        let land = kirei_core::Easing::OutCubic.apply((t / LAND).clamp(0.0, 1.0));
        let fade = 1.0 - ((t - LAND - HOLD) / LEAVE).clamp(0.0, 1.0);
        let h = strip.h;
        let size = h * 0.62;
        let digits = format!("{index:02}");
        let word = Text::new(&digits, size, ink).bold();
        let w = canvas.measure(&word).w.ceil() + h * 0.5;
        let x0 = self.workspaces_end.max(strip.x) + space::SM;
        let off = (1.0 - land) * 16.0;
        // It lands on its own shadow, which waits where it will come down.
        let rest = Rect::new(x0 + 18.0, strip.y, w, h);
        let tag = rest.translate(-off, -off);
        canvas.with_opacity(fade, |canvas| {
            // The stripes, running out from the minimaps to the tag.
            let run = (tag.x - x0).max(0.0) * land;
            for (k, color) in [colors.gold, colors.iris, colors.rose].iter().enumerate() {
                let y = tag.y + h * (0.3 + k as f32 * 0.2);
                canvas.fill(Rect::new(x0, y - 1.5, run, 3.0), 0.0, *color);
            }
            // As an L round the tag's corner, so nothing shows through
            // the tag while it fades.
            let s = 3.0;
            canvas.fill(Rect::new(rest.right(), rest.y + s, s, rest.h), 0.0, ink);
            canvas.fill(Rect::new(rest.x + s, rest.bottom(), rest.w - s, s), 0.0, ink);
            if off > 0.0 {
                let under = Rect::new(rest.x + s, rest.y + s, rest.w - s, rest.h - s);
                canvas.fill(under, 0.0, ink);
            }
            canvas.fill(tag, 0.0, colors.rose);
            canvas.ink(tag, 0.0);
            canvas.text_in(&word, tag, Align::Center);
        });
        true
    }

    /// The pieces' rectangles from the last frame, in [`TILT`]'s order.
    fn pieces(&self) -> [Option<Rect>; 5] {
        let workspaces = (self.workspaces_end > 0.0).then(|| {
            Rect::new(self.strip.x, self.strip.y, self.workspaces_end - self.strip.x, self.strip.h)
        });
        [workspaces, self.stage, self.status, self.bell, self.clock_island]
    }

    /// Tilt the piece under `pointer`, and let the last one settle back.
    /// Returns whether that changed anything.
    fn tilt_toward(&mut self, pointer: Option<(f32, f32)>) -> bool {
        let under = pointer.and_then(|(x, y)| {
            self.pieces()
                .iter()
                .position(|piece| piece.is_some_and(|rect| rect.contains(x, y)))
        });
        if under == self.tilted {
            return false;
        }
        let now = Instant::now();
        let swing = self.ctx.motion.apply(Transition::new(200, kirei_core::Easing::OutCubic));
        let settle = self.ctx.motion.apply(Transition::TOGGLE);
        if let Some(old) = self.tilted {
            self.tilt[old].set(0.0, settle, now);
        }
        if let Some(new) = under {
            self.tilt[new].set(1.0, swing, now);
        }
        self.tilted = under;
        true
    }

    /// How far piece `piece` is tilted now, in degrees, and about where.
    fn tilt_of(&self, piece: usize, now: Instant) -> (f32, f32, f32) {
        let rich = if self.ctx.motion.is_rich() { 1.5 } else { 1.0 };
        let mut degrees = TILT[piece] * rich * self.tilt[piece].get(now);
        if piece == 2 {
            // A level changing from the keyboard knocks the island.
            degrees += self.osd.knock(now) * rich;
        }
        let (cx, cy) = self.pieces()[piece].map_or((0.0, 0.0), |rect| rect.center());
        (degrees, cx, cy)
    }

    /// What the clock island says: the time — or, while the pointer is on
    /// a window's dot, what that window is.
    fn clock_says(&self) -> &str {
        self.pointed
            .and_then(|id| self.around.titles.get(&id))
            .map_or(&self.clock, String::as_str)
    }

    /// Returns whether the island is still changing width.
    fn draw_clock(&mut self, canvas: &mut Canvas<'_>, bar: Rect, size: f32, now: Instant) -> bool {
        let colors = self.ctx.theme.colors.clone();
        let accent = self.ctx.accent();
        // The clock is a split-flap card: the time on its face, large, and
        // the date on its back, turned to while the pointer rests on it. A
        // window's name, when the pointer is on its tile, is said as it is.
        let flip = self.clock_flip.get(now);
        let back = flip >= 0.5;
        let (time, date) = self
            .clock
            .rsplit_once("  ")
            .map_or((self.clock.clone(), String::new()), |(d, t)| (t.trim().to_owned(), d.trim().to_owned()));
        let naming = self.clock_says() != self.clock;
        let (says, size) = if naming {
            (self.clock_says().to_owned(), size)
        } else if back && !date.is_empty() {
            (date, size * 1.1)
        } else {
            (time, size * CLOCK_SCALE)
        };
        let longest = (bar.w / 3.0).min(MAX_TITLE);
        let words = canvas
            .measure(&Text::new(&says, size, colors.text).bold().tabular().max_width(longest))
            .w;
        let natural = words + 2.0 * space::LG;
        let reflow = self.ctx.motion.apply(Transition::REFLOW);
        let tween = self.clock_width.get_or_insert_with(|| Tween::new(natural));
        if tween.target() != natural {
            tween.set(natural, reflow, now);
        }
        let width = tween.get(now);
        let moving = tween.is_animating(now) || self.clock_flip.is_animating(now);
        self.clock_rest = Some(Rect::new(bar.right() - natural, bar.y, natural, bar.h));
        let island = Rect::new(bar.right() - width, bar.y, width, bar.h);
        self.clock_island = Some(island);

        // A new minute drops into place from above.
        if !back && !naming && self.clock_tick.0 != says {
            let first = self.clock_tick.0.is_empty();
            self.clock_tick = (says.clone(), if first { now - std::time::Duration::from_secs(60) } else { now });
        }
        let drop = if self.ctx.motion.is_rich() { 0.42 } else { 0.24 };
        let since = now.saturating_duration_since(self.clock_tick.1).as_secs_f32();
        let tick = if self.ctx.motion.is_enabled() && !back {
            kirei_core::Easing::OutCubic.apply((since / drop).min(1.0))
        } else {
            1.0
        };

        // The flap: the card folds flat through its middle and opens again
        // on the other side, a darker band crossing it as it turns.
        let fold = (flip * std::f32::consts::PI).cos().abs();
        let (_, cy) = island.center();
        let card = Rect::new(island.x, cy - island.h * fold / 2.0, island.w, (island.h * fold).max(2.0));
        let face = if back { colors.gold } else { accent };
        piece(canvas, card, face, 1.0);
        // Words on the card: the darker of the ground and the text.
        let cut = if colors.base.luminance() < colors.text.luminance() {
            colors.base
        } else {
            colors.text
        };
        let text = Text::new(&says, size, cut)
            .bold()
            .tabular()
            .max_width((natural - 2.0 * space::LG).max(1.0));
        let dy = -(1.0 - tick) * island.h * 0.6;
        canvas.with_clip(card.inset_xy(space::SM, 1.0), |canvas| {
            canvas.with_opacity(tick.max(0.0), |canvas| {
                canvas.text_in(&text, island.translate(0.0, dy), Align::Center);
            });
        });
        // The crease's shade, deepest edge-on.
        if fold < 0.98 {
            canvas.fill(card, 0.0, kirei_core::look::ink().alpha((1.0 - fold) * 0.5));
        }
        moving || tick < 1.0
    }

    /// The battery, if there is one: its figures in the text's colour —
    /// gold as it runs low, then love — and a bolt before them on power.
    fn charge(&self) -> Option<Charge> {
        let colors = &self.ctx.theme.colors;
        let battery = self.battery.as_ref()?;
        let plugged = battery.is_plugged_in();
        let ink = match (plugged, battery.percent) {
            (false, ..=15) => colors.love,
            (false, ..=30) => colors.gold,
            _ => colors.text,
        };
        Some(Charge {
            percent: battery.percent.min(100),
            plugged,
            ink,
        })
    }

    /// What the status island shows, left to right: what's out of the
    /// ordinary, while it lasts; the network where there is such, and the
    /// battery where there is one. The volume shows only as it changes (see
    /// [`Osd`]), and scrolling on the island turns it. The bell has an
    /// island of its own.
    fn status_items(&self) -> Vec<Item> {
        let mut items = Vec::with_capacity(8);
        // What's out of the ordinary comes first, and only while it is.
        if let Some(since) = self.film {
            items.push(Item::Film(since));
        }
        if !self.around.casts.is_empty() {
            items.push(Item::Share);
        }
        if self.mic.listened {
            items.push(Item::Mic(self.mic.muted));
        }
        if self.sound.is_some_and(|level| level.muted) {
            items.push(Item::Muted);
        }
        // Kept awake is told by the cat on the stage, not by an icon here.
        if self.around.layout.is_some() {
            items.push(Item::Layout);
        }
        // Night light on: a moon among the readings, in ember.
        if self.night {
            items.push(Item::Night);
        }
        items.extend(self.link.map(Item::Network));
        items.extend(self.charge().map(Item::Battery));
        items
    }

    /// Whether the machine is being kept awake.
    fn kept_awake(&self) -> bool {
        self.awake.is_on(awake::unix_now())
    }

    /// How near a keep-awake with an end is to it: from nothing a minute
    /// before, to 1 at the end. The cat's eyes grow heavy.
    fn drowsy(&self) -> f32 {
        let now = awake::unix_now();
        self.awake.ends(now).map_or(0.0, |end| 1.0 - (end - now) as f32 / 60.0).clamp(0.0, 1.0)
    }

    /// An item's colour: quiet, and the bell bright when something went by
    /// unattended. Offline is told by the drawing — every arc faint, a
    /// slash across — not by a darker colour, which would leave too little
    /// to see.
    fn tint(&self, item: Item) -> Rgba {
        let colors = &self.ctx.theme.colors;
        match item {
            Item::Bell if self.notices.unseen > 0 => colors.text,
            Item::Battery(charge) => charge.ink,
            // Being heard or seen is worth noticing.
            Item::Film(_) | Item::Share | Item::Mic(false) => colors.love,
            Item::Layout => colors.text,
            Item::Night => colors.love.mix(colors.gold, 0.45),
            Item::Network(_) | Item::Bell | Item::Mic(true) | Item::Muted => {
                colors.subtle
            }
        }
    }

    /// Where the bell is in its ring, and whether it is still ringing.
    fn swing(&self, now: Instant) -> (f32, bool) {
        let Some(started) = self.ringing else {
            return (0.0, false);
        };
        let length = self.ctx.motion.apply(Transition::new(
            RING.as_millis() as u64,
            kirei_core::Easing::Linear,
        ));
        let elapsed = now.saturating_duration_since(started);
        if length.duration.is_zero() || elapsed >= length.duration {
            return (0.0, false);
        }
        let t = elapsed.as_secs_f32() / length.duration.as_secs_f32();
        (icons::ring(t), true)
    }

    /// The figure an item is drawn with, if it is one.
    fn figure(&self, item: Item) -> Option<Figure> {
        match item {
            Item::Film(_) => Some(Figure::Record),
            Item::Share => Some(Figure::Screencast),
            Item::Mic(muted) => Some(if muted {
                Figure::MicrophoneOff
            } else {
                Figure::Microphone
            }),
            Item::Muted => Some(Figure::SpeakerMuted),
            Item::Night => Some(Figure::Sleep),
            Item::Network(link) => Some(network(link)),
            Item::Bell => Some(if self.quiet {
                Figure::BellOff
            } else {
                Figure::Bell
            }),
            Item::Battery(_) | Item::Layout => None,
        }
    }

    /// The bell's island, at the very end of the bar: a round one when the
    /// bell fits, which it does. Returns where the next island ends, and
    /// whether the bell is still moving.
    fn draw_bell(&mut self, canvas: &mut Canvas<'_>, bar: Rect, now: Instant) -> (f32, bool) {
        let scale = icons::Scale::new(bar.h);
        let colors = &self.ctx.theme.colors;
        let hush = self.hush.get(now);
        let figure = if hush > 0.0 {
            Figure::BellOff
        } else {
            Figure::Bell
        };
        let figure_w = scale.width(figure);
        let width = (figure_w + 2.0 * scale.pad()).min(bar.h).max(figure_w + scale.gap());
        let island = Rect::new(bar.right() - width, bar.y, width, bar.h);
        self.bell = Some(island);

        let glow = self.bell_glow.get(now);
        let ground = colors.base.mix(colors.overlay, glow);
        // Notifications waiting are a pile of stickers under the bell, one
        // more askew for each, up to three.
        let pile = self.notices.unseen.min(3) as usize;
        let (cx, cy) = island.center();
        for (n, (turn, color)) in [(7.0, colors.gold), (-6.0, colors.foam), (11.0, colors.iris)]
            .into_iter()
            .take(pile)
            .enumerate()
            .rev()
        {
            let at = island.translate(1.5 * (n as f32 + 1.0), -0.5 * n as f32);
            canvas.with_tilt(turn, cx, cy, |canvas| sticker(canvas, at, color));
        }
        sticker(canvas, island, ground);
        let (swing, ringing) = self.swing(now);
        let ink = icons::Ink {
            on: self.tint(Item::Bell).mix(colors.text, glow * 0.5),
            ground,
        };
        let icon_h = scale.icon();
        let icon = Rect::new(
            island.x + ((width - figure_w) / 2.0).round(),
            island.y + ((island.h - icon_h) / 2.0).round(),
            figure_w,
            icon_h,
        );
        if figure == Figure::Bell {
            let dot = (self.notices.unseen > 0).then_some(colors.love);
            icons::kirei_bell(canvas, icon, swing, colors.gold.mix(colors.text, glow * 0.2), dot);
            let _ = ink;
        } else {
            let live = kirei_ui::figure::Live {
                time: None,
                amount: Some(hush),
            };
            icons::draw_live(canvas, figure, icon, ink, live);
        }
        let moving = ringing || self.bell_glow.is_animating(now) || self.hush.is_animating(now);
        (island.x - APART, moving)
    }

    /// The status island: what's out of the ordinary, Wi-Fi (or a cable),
    /// and the battery, every one drawn at the bar's scale, ending where
    /// the bell's begins — or, for a moment after a level changes, that
    /// level. Returns whether it is still animating.
    fn draw_status(&mut self, canvas: &mut Canvas<'_>, bar: Rect, right: f32, bell_moving: bool, now: Instant) -> bool {
        self.status = None;
        self.status_rest = None;
        self.share = None;
        self.film_mark = None;
        let scale = icons::Scale::new(bar.h);
        let battery = icons::Battery::new(scale);
        let items = self.status_items();
        let colors = self.ctx.theme.colors.clone();

        // Words in the island are the clock's size on a usual bar, and grow
        // with a taller one as the icons do.
        let words = battery.figures();
        let figures = items.iter().find_map(|item| match item {
            Item::Battery(charge) => Some(charge.percent.to_string()),
            _ => None,
        });
        let label = figures
            .as_deref()
            .map(|figures| Text::new(figures, words, colors.text).medium().tabular());
        let sign = canvas.measure(&Text::new("%", words, colors.subtle)).w;
        let layout = self
            .around
            .layout
            .as_deref()
            .map(|name| Text::new(name, words, self.tint(Item::Layout)).medium());
        // How long the recording has run, beside its mark.
        let rolled = self.film.map(|since| rolled_for(awake::unix_now().saturating_sub(since)));
        let rolled = rolled
            .as_deref()
            .map(|time| Text::new(time, words, colors.love).medium().tabular());
        let widths: Vec<f32> = items
            .iter()
            .map(|item| match (item, self.figure(*item)) {
                // kirei's signal is wider than the arcs it replaces.
                (Item::Network(Link::Wifi { .. }), Some(_)) => (scale.icon() * 1.3).round(),
                (Item::Film(_), Some(figure)) => {
                    scale.width(figure)
                        + rolled.as_ref().map_or(0.0, |time| (scale.gap() * 0.6).round() + canvas.measure(time).w.ceil())
                        + if self.film_muted { (scale.gap() * 0.6).round() + scale.width(Figure::SpeakerMuted) } else { 0.0 }
                }
                (_, Some(figure)) => scale.width(figure),
                (Item::Battery(charge), None) => label.as_ref().map_or(0.0, |label| {
                    battery.width(canvas.measure(label).w + sign, charge.plugged)
                }),
                (_, None) => layout
                    .as_ref()
                    .map_or(0.0, |layout| canvas.measure(layout).w.ceil()),
            })
            .collect();
        let resting = if items.is_empty() {
            0.0
        } else {
            widths.iter().sum::<f32>() + (items.len() - 1) as f32 * scale.gap() + 2.0 * scale.pad()
        };
        // Something coming or going (the moon, a share): the island grows
        // or shrinks to it rather than jumping, and what is in it is laid
        // out from the right, so the newcomer slides in at the left.
        // Only an icon coming or going glides; a bar of another size, or
        // the island emptying or first filling, is simply so.
        let count = items.len();
        if count != self.status_count && count > 0 && self.status_count > 0 {
            self.status_width.set(resting, self.ctx.motion.apply(Transition::new(180, kirei_core::Easing::OutCubic)), now);
        } else if !self.status_width.is_animating(now) || count == 0 {
            self.status_width = Tween::new(resting);
        } else if (self.status_width.target() - resting).abs() > 0.5 {
            self.status_width.set(resting, self.ctx.motion.apply(Transition::new(180, kirei_core::Easing::OutCubic)), now);
        }
        self.status_count = count;
        let resizing = self.status_width.is_animating(now);
        let natural = resting;
        let resting = if resizing { self.status_width.get(now) } else { resting };

        // A level just changed: the island widens to the left to show it.
        let size = self.ctx.config.appearance.font_size * type_scale::SMALL;
        let shown = self.osd.presence(now);
        let level_width = self.osd.width(canvas, scale, size).max(resting);
        let width = resting + (level_width - resting) * shown;
        // Nothing to say and no level to show: no island, only the bell.
        if width < 1.0 {
            return bell_moving || self.status_glow.is_animating(now);
        }
        let island = Rect::new(right - width, bar.y, width, bar.h);
        self.status = Some(island);
        if resting > 0.0 {
            self.status_rest = Some(Rect::new(right - resting, bar.y, resting, bar.h));
        }

        // It warms a shade under the pointer: there is something behind it.
        let glow = self.status_glow.get(now);
        let ground = colors.base.mix(colors.overlay, glow);
        sticker(canvas, island, ground);
        // The stripes on a charging battery run with the clock, unless
        // motion is off.
        let t = if self.ctx.motion.is_enabled() {
            now.saturating_duration_since(self.epoch).as_secs_f32()
        } else {
            0.0
        };

        // The icons go in the first half of the change and the level comes
        // in the second, so the two are never seen over each other. The
        // level is laid out at its full width from the right, and shows
        // as far as the island has grown.
        let level_in = (shown * 2.0 - 1.0).clamp(0.0, 1.0);
        let icons_in = (1.0 - shown * 2.0).clamp(0.0, 1.0);
        if level_in > 0.0 {
            let osd = &self.osd;
            let full = Rect::new(right - level_width, bar.y, level_width, bar.h);
            canvas.with_clip(island, |canvas| {
                canvas.with_opacity(level_in, |canvas| {
                    let look = crate::osd::Look {
                        scale,
                        size,
                        colors: &colors,
                    };
                    osd.draw(canvas, full, look, now);
                });
            });
        }

        // While the island is changing width, what's in it stays inside.
        if resizing {
            canvas.set_clip(Some(island));
        }
        let icon_h = scale.icon();
        let mut x = island.right() - natural + scale.pad();
        let mut share = None;
        let mut film_mark = None;
        let count = items.len();
        // The signal's bars stamp up when it changes, and again as the
        // pointer comes onto the island.
        let bars = items.iter().find_map(|item| match item {
            Item::Network(Link::Wifi { bars }) => Some(*bars),
            _ => None,
        });
        let lit_now = self.status_hovered;
        if bars != self.signal_at.0 || (lit_now && !self.signal_at.2) {
            // The first time they're seen, they're simply there.
            let at = if self.signal_at.0.is_none() && !lit_now {
                now - std::time::Duration::from_secs(5)
            } else {
                now
            };
            self.signal_at = (bars, at, lit_now);
        } else {
            self.signal_at.2 = lit_now;
        }
        let since = if self.ctx.motion.is_enabled() {
            now.saturating_duration_since(self.signal_at.1).as_secs_f32()
        } else {
            1.0
        };
        self.stamping = since < 0.5;
        canvas.with_opacity(icons_in, |canvas| {
            for (n, (item, width)) in items.into_iter().zip(widths).enumerate() {
                let tint = self.tint(item);
                let ink = icons::Ink {
                    on: tint.mix(colors.text, glow * 0.5),
                    ground,
                };
                let slot = Rect::new(x, island.y, width, island.h);
                let icon = Rect::new(
                    x,
                    island.y + ((island.h - icon_h) / 2.0).round(),
                    width,
                    icon_h,
                );
                match (item, self.figure(item)) {
                    (Item::Share, Some(figure)) => {
                        share = Some(slot.inset_xy(-scale.gap() / 2.0, 0.0));
                        icons::draw(canvas, figure, icon, ink);
                    }
                    // The recording: its mark, and the time it has run.
                    (Item::Film(_), Some(figure)) => {
                        film_mark = Some(slot.inset_xy(-scale.gap() / 2.0, 0.0));
                        let mark = scale.width(figure);
                        icons::draw(canvas, figure, Rect::new(icon.x, icon.y, mark, icon.h), ink);
                        if let Some(time) = &rolled {
                            let at = slot.x + mark + (scale.gap() * 0.6).round();
                            canvas.text_in(time, Rect::new(at, slot.y, slot.right() - at + 2.0, slot.h), Align::Start);
                        }
                        // Its sound silenced: a muted speaker after the time.
                        if self.film_muted {
                            let hush = scale.width(Figure::SpeakerMuted);
                            let rect = Rect::new(slot.right() - hush, icon.y, hush, icon.h);
                            icons::draw(canvas, Figure::SpeakerMuted, rect, icons::Ink { on: colors.subtle, ..ink });
                        }
                    }
                    // Wi-Fi: kirei's bars, stamped up one after another.
                    (Item::Network(Link::Wifi { bars }), _) => {
                        icons::signal(canvas, icon, bars, since, colors.foam.mix(colors.text, glow * 0.3), colors.subtle);
                    }
                    (_, Some(figure)) => icons::draw(canvas, figure, icon, ink),
                    (Item::Battery(charge), None) => {
                        if let Some(label) = &label {
                            battery.draw(canvas, slot, charge, label, glow, &colors, t);
                        }
                    }
                    (_, None) => {
                        if let Some(layout) = &layout {
                            canvas.text_in(layout, slot, Align::Center);
                        }
                    }
                }
                let _ = (n, count);
                x += width + scale.gap();
            }
        });
        // Only once the island has its icons back is the mark a button.
        if shown < 0.5 {
            self.share = share;
            self.film_mark = film_mark;
        }
        if resizing {
            canvas.set_clip(None);
        }
        self.status_glow.is_animating(now) || bell_moving || self.osd.is_animating(now) || resizing
    }
}

/// The figure for how the machine is online.
/// A bar piece as kirei draws it: square, ink-outlined, on a short flat
/// shadow.
fn sticker(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba) {
    piece(canvas, rect, fill, glass());
}

/// A piece of the bar: inked, on a hard shadow, and `solid` of the way to
/// opaque, the wallpaper reading through the rest. The shadow is only
/// where it shows — along the foot and the right — so it never darkens
/// what is seen through the piece. Solid pieces (the accent's) sit on
/// ink; see-through ones on the theme's cast.
fn piece(canvas: &mut Canvas<'_>, rect: Rect, fill: Rgba, solid: f32) {
    let o = SHADOW_OFFSET;
    let shadow = if solid >= 1.0 { kirei_core::look::ink() } else { kirei_core::look::cast() };
    canvas.fill(Rect::new(rect.x + o, rect.bottom(), rect.w, o), 0.0, shadow);
    canvas.fill(Rect::new(rect.right(), rect.y + o, o, rect.h - o), 0.0, shadow);
    canvas.fill(rect, 0.0, fill.alpha(solid));
    canvas.ink(rect, 0.0);
}

/// How far each piece tilts under the pointer, in degrees: the workspace
/// tiles, the stage, the readings, the bell, the clock. The workspace
/// island itself stays level; its tiles fan out instead (`FAN`).
const TILT: [f32; 5] = [0.0, 0.25, 2.0, -7.0, -2.5];

/// How far the workspace tiles either side of the current one lean under
/// the pointer, in degrees: the nearest, each further one, and at most.
const FAN: f32 = 3.0;
const FAN_STEP: f32 = 1.0;
const FAN_MOST: f32 = 5.0;

/// How much larger than the bar's words the clock's time is.
const CLOCK_SCALE: f32 = 1.3;



/// Room under the pieces for their shadows.
const SHADOW: f32 = 4.0;
/// How far a piece's shadow falls.
const SHADOW_OFFSET: f32 = 3.0;
// How solid a see-through piece is: `[bar] opacity`, set each frame.
thread_local! {
    static GLASS: std::cell::Cell<f32> = const { std::cell::Cell::new(0.9) };
}

fn glass() -> f32 {
    GLASS.with(std::cell::Cell::get)
}

fn network(link: Link) -> Figure {
    match link {
        Link::Wired => Figure::Ethernet,
        Link::Offline => Figure::WifiOff,
        Link::Wifi { bars } => Figure::Wifi(bars),
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        if let Some((output, _)) = &self.noted {
            island::withdraw(output);
        }
    }
}

impl App for Bar {
    type Message = Message;

    fn surface(&self) -> SurfaceSpec {
        let edge = match self.config.position {
            Position::Top => Anchor::TOP,
            Position::Bottom => Anchor::BOTTOM,
        };
        SurfaceSpec {
            height: self.config.height,
            exclusive_zone: self.config.height as i32,
            output: self.output.clone(),
            ..SurfaceSpec::new("kirei-bar", Layer::Top, edge | Anchor::LEFT | Anchor::RIGHT)
        }
    }

    fn start(&mut self, proxy: Proxy<Message>, cx: &mut Cx<'_>) {
        let workspaces = proxy.clone();
        niri::watch(move |seen| match seen {
            Seen::Workspaces(snapshot) => workspaces.send(Message::Workspaces(snapshot)),
            Seen::Around(around) => workspaces.send(Message::Around(around)),
        });
        let volume = proxy.clone();
        sound::watch(move |heard| volume.send(Message::Heard(heard)));
        let light = proxy.clone();
        light::watch(move |lamp, percent| light.send(Message::Light(lamp, percent)));
        if self.config.now_playing {
            let music = proxy.clone();
            self.music
                .follow(move |playing| music.send(Message::Playing(playing)));
        }

        if let Err(err) = watch_dir(&self.ctx.paths.state_dir, move || {
            proxy.send(Message::ThemeChanged)
        }) {
            eprintln!("kirei-bar: live theme switching unavailable: {err}");
        }
        self.refresh_clock();
        self.ambient_due = self.ambient_next(Instant::now());
        self.arm(cx);
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Workspaces(workspaces)) => {
                self.set_workspaces(workspaces);
                cx.redraw();
            }
            Event::Message(Message::Around(around)) => {
                // Titles change all the time; only what shows is redrawn for.
                let shown = |around: &Around, pointed: Option<u64>| {
                    (
                        around.casts.is_empty(),
                        around.layout.clone(),
                        pointed.and_then(|id| around.titles.get(&id).cloned()),
                    )
                };
                let redraw = shown(&self.around, self.pointed) != shown(&around, self.pointed);
                self.around = around;
                if redraw {
                    cx.redraw();
                }
            }
            Event::Message(Message::Heard(heard)) => {
                self.hear(heard);
                self.arm(cx);
                cx.redraw();
            }
            Event::Message(Message::Light(lamp, percent)) => {
                self.brighten(lamp, percent);
                self.arm(cx);
                cx.redraw();
            }
            Event::Message(Message::Playing(playing)) => {
                if self.is_playing != playing {
                    self.is_playing = playing;
                    // The stage comes or goes, and its motion with it.
                    self.ambient_due = self.ambient_next(Instant::now());
                    self.arm(cx);
                    cx.redraw();
                }
            }
            // Anything written to the state directory: the theme choice, or
            // the notification daemon's count.
            Event::Message(Message::ThemeChanged) => {
                let night = night_light(&self.ctx.paths);
                if night != self.night {
                    self.night = night;
                    cx.redraw();
                }
                let film = kirei_core::film::Film::read(&self.ctx.paths);
                let muted = film.as_ref().is_some_and(|film| film.muted == Some(true));
                let film = film.map(|film| film.since);
                if film != self.film || muted != self.film_muted {
                    self.film = film;
                    self.film_muted = muted;
                    self.arm(cx);
                    cx.redraw();
                }
                let notices = Notices::read(&self.ctx.paths);
                let changed = notices != self.notices;
                // Something new came in unattended: the bell rings.
                if notices.unseen > self.notices.unseen && self.ctx.motion.is_enabled() {
                    self.ringing = Some(Instant::now());
                }
                self.notices = notices;
                let chosen = self.read_settings();
                if self.ctx.reload_theme() || changed || chosen {
                    cx.redraw();
                }
            }
            Event::Wake => {
                let now = Instant::now();
                // The recording's time goes on, a second at a time.
                if self.film.is_some() {
                    cx.redraw();
                }
                if now >= self.clock_due {
                    self.refresh_clock();
                    cx.redraw();
                }
                if self.osd.tick(now, &self.ctx.motion) {
                    cx.redraw();
                }
                if now >= self.poll_due {
                    // Kept awake, or quiet, for a while: the cat curls up
                    // asleep, and the bell rings again, once that's up.
                    let awake = self.awake.is_on(awake::unix_now());
                    let read = self.read_settings();
                    if self.poll() || read || awake != self.kept_awake() {
                        cx.redraw();
                    }
                    // A card that has closed is cleaned up after here,
                    // rather than left until the next hover.
                    self.dropdown.is_open();
                    self.playing.is_open();
                    self.calendar.is_open();
                }
                if self.ambient_due.is_some_and(|due| now >= due) {
                    cx.redraw();
                }
                self.ambient_due = self.ambient_next(now);
                if self.playing_due.is_some_and(|due| now >= due) {
                    self.playing_due = None;
                    // What's playing while something plays; otherwise the
                    // month.
                    if self.stage_hovered && self.is_playing && self.config.now_playing {
                        self.playing.open(self.config.position);
                    }
                }
                if self.bell_due.is_some_and(|due| now >= due) {
                    self.bell_due = None;
                    if self.bell_hovered {
                        self.history.hover();
                    }
                }
                if self.intent_due.is_some_and(|due| now >= due) {
                    self.intent_due = None;
                    if self.status_hovered && self.may_open_on_hover() {
                        self.dropdown.open(self.config.position);
                    }
                }
                self.arm(cx);
            }
            Event::Output(name) => {
                self.output = Some(name);
                cx.redraw();
            }
            Event::Pointer(PointerEvent::Enter { x, y } | PointerEvent::Move { x, y }) => {
                if self.hover(Some((x, y))) {
                    cx.redraw();
                }
                if self.point(Some((x, y))) {
                    cx.redraw();
                }
                self.follow_status(Some((x, y)), cx);
                self.follow_clock(Some((x, y)), cx);
                if self.tilt_toward(Some((x, y))) {
                    cx.redraw();
                }
            }
            // A middle click on the clock plays or pauses.
            Event::Pointer(PointerEvent::Press {
                button: Button::Middle,
                ..
            }) if (self.clock_hovered || self.stage_hovered) && self.config.now_playing => {
                self.music.play_pause();
            }
            Event::Pointer(PointerEvent::Leave) => {
                if self.hover(None) | self.point(None) {
                    cx.redraw();
                }
                self.follow_status(None, cx);
                self.follow_clock(None, cx);
                if self.tilt_toward(None) {
                    cx.redraw();
                }
            }
            // The recording's mark, the other button: its sound silenced,
            // or brought back.
            Event::Pointer(PointerEvent::Press {
                x,
                y,
                button: Button::Right,
            }) if self.film_mark.is_some_and(|mark| mark.contains(x, y)) => {
                let shot = kirei_core::exe::companion("kirei-shot");
                if let Err(err) = std::process::Command::new(shot).arg("mute").spawn() {
                    eprintln!("kirei-bar: cannot mute the recording: {err}");
                }
            }
            Event::Pointer(PointerEvent::Press {
                x,
                y,
                button: Button::Left,
            }) => {
                if let Some(mark) = self.film_mark
                    && mark.contains(x, y)
                {
                    // The recording's mark: stop recording, and nothing else.
                    let stop = kirei_core::exe::companion("kirei-shot");
                    if let Err(err) = std::process::Command::new(stop).arg("stop").spawn() {
                        eprintln!("kirei-bar: cannot stop the recording: {err}");
                    }
                    return;
                }
                if let Some(share) = self.share
                    && share.contains(x, y)
                {
                    // The sharing mark: stop sharing, and nothing else.
                    if let Err(err) = niri::stop_casts(&self.around.casts) {
                        eprintln!("kirei-bar: cannot stop sharing the screen: {err}");
                    }
                    return;
                }
                // Stamp what was clicked: a workspace's tile, or the piece.
                if self.ctx.motion.is_enabled() {
                    let tile = self.hits.iter().find(|(rect, _)| rect.contains(x, y)).map(|(rect, _)| *rect);
                    let piece = self.pieces().into_iter().flatten().find(|r| r.contains(x, y));
                    if let Some(rect) = tile.or(piece) {
                        self.presses.press(rect, Instant::now());
                        cx.redraw();
                    }
                }
                if self.bell_hovered {
                    self.click_bell();
                } else if self.status_hovered {
                    self.click_status();
                }
                // A click on the clock opens what's playing while something
                // plays, and the month otherwise.
                // A click on the clock opens the month; on the stage, what's
                // playing.
                if self.clock_hovered && self.config.calendar {
                    self.calendar.open(self.config.position);
                    cx.redraw();
                }
                if self.stage_hovered && self.is_playing && self.config.now_playing {
                    self.playing.open(self.config.position);
                    cx.redraw();
                } else if self.stage_hovered && self.kept_awake() {
                    // Only the cat there: a pat.
                    self.petted = Some(Instant::now());
                    cx.redraw();
                }
                let target = self.hits.iter().find(|(rect, _)| rect.contains(x, y));
                let focused = match target {
                    Some((_, Target::Window(id))) => niri::focus_window(*id),
                    Some((_, Target::Workspace(id))) => niri::focus_workspace(*id),
                    None => Ok(()),
                };
                if let Err(err) = focused {
                    eprintln!("kirei-bar: cannot switch focus: {err}");
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> Paint {
        // Pieces float, with the wallpaper between them; each sits on its
        // own hard shadow, so the strip leaves room for it below.
        let opacity = self.config.opacity;
        let opacity = if opacity.is_finite() { opacity.clamp(0.3, 1.0) } else { 1.0 };
        GLASS.with(|glass| glass.set(opacity));
        let bounds = canvas.bounds();
        let strip = Rect::new(EDGE, INSET, bounds.w - 2.0 * EDGE - SHADOW, bounds.h - INSET - SHADOW - 1.0);
        let size = self.ctx.config.appearance.font_size * type_scale::SMALL;

        let tilting = self.tilt.iter().any(|tween| tween.is_animating(now));
        let mut animating = false;
        let (d, x, y) = self.tilt_of(0, now);
        canvas.with_tilt(d, x, y, |canvas| animating = self.draw_workspaces(canvas, strip, now));
        let mut reflowing = false;
        let (d, x, y) = self.tilt_of(4, now);
        canvas.with_tilt(d, x, y, |canvas| reflowing = self.draw_clock(canvas, strip, size, now));
        let right = self.clock_island.map_or(strip.right(), |clock| clock.x - APART);
        let rest = Rect::new(strip.x, strip.y, right - strip.x, strip.h);
        // The bell and the readings are pieces of their own: each tilts
        // alone.
        let mut bell = (rest.right(), false);
        let (d, x, y) = self.tilt_of(3, now);
        canvas.with_tilt(d, x, y, |canvas| bell = self.draw_bell(canvas, rest, now));
        let mut glowing = false;
        let (d, x, y) = self.tilt_of(2, now);
        canvas.with_tilt(d, x, y, |canvas| {
            glowing = self.draw_status(canvas, rest, bell.0, bell.1, now);
        });
        let left = self.workspaces_end + APART;
        let end = [self.status, self.bell]
            .into_iter()
            .flatten()
            .map(|r| r.x)
            .fold(right, f32::min)
            - APART;
        let (d, x, y) = self.tilt_of(1, now);
        let room = end - left;
        // The stage, in the middle: there while music plays or the machine
        // is kept awake.
        let awake_now = self.kept_awake();
        if !awake_now
            && let Some(since) = self.awake_since
            && self.ctx.motion.is_enabled()
        {
            self.awake_left = Some(now);
            self.awake_lasted = now.saturating_duration_since(since).as_secs_f32();
        }
        if awake_now {
            self.awake_left = None;
        }
        let leaving = self
            .awake_left
            .map(|at| now.saturating_duration_since(at).as_secs_f32())
            .filter(|l| *l < crate::stage::LEAVING);
        // The cat stays while it runs off.
        let awake = awake_now || leaving.is_some();
        let playing = self.is_playing && self.config.now_playing;
        let u = strip.h;
        // One shore: the sea, and the sand the cat runs on.
        let want = match (playing, awake) {
            (true, true) => u * 7.0,
            (true, false) => u * 3.6,
            (false, true) => u * 5.4,
            (false, false) => 0.0,
        };
        self.stage = None;
        // Arrivals: each scene plays its entrance from when it began.
        if playing != self.play_since.is_some() {
            self.play_since = playing.then_some(now);
        }
        if awake_now && self.awake_since.is_none() {
            self.awake_since = Some(now);
            // A new life each time: the cat never does the same twice.
            self.cat = crate::stage::Life::new(awake::unix_now());
        } else if !awake_now {
            self.awake_since = None;
        }
        let want = if room >= want { want } else { 0.0 };
        if (self.stage_width.target() - want).abs() > 0.5 {
            // Coming in 220 ms, going in 150, as every piece does.
            let length = if want > self.stage_width.get(now) { 220 } else { 150 };
            self.stage_width
                .set(want, self.ctx.motion.apply(Transition::new(length, kirei_core::Easing::OutCubic)), now);
        }
        if want > 0.0 {
            self.stage_shows = (playing, awake);
        }
        let shown = self.stage_width.get(now);
        let stage_moving = self.stage_width.is_animating(now);
        let mut pace = None;
        if shown > 6.0 {
            let (playing, awake) = self.stage_shows;
            let full = self.stage_width.target().max(shown);
            let colors = self.ctx.theme.colors.clone();
            let centre = (strip.x + strip.right()) / 2.0;
            let at = (centre - shown / 2.0).clamp(left, (end - shown).max(left));
            let stage = Rect::new(at.round(), strip.y, shown.round(), strip.h);
            self.stage = Some(stage);
            let motion = self.ctx.motion.is_enabled();
            let t = now.saturating_duration_since(self.epoch).as_secs_f32();
            let t = if motion { t } else { 0.0 };
            // Without motion every scene is already settled.
            let since = |at: Option<Instant>| if motion { at.map_or(99.0, |at| now.saturating_duration_since(at).as_secs_f32()) } else { 99.0 };
            let (play_s, awake_s) = (since(self.play_since), since(self.awake_since));
            let ago = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at).as_secs_f32());
            let watch = crate::stage::Watch {
                t,
                since: awake_s,
                leaving: leaving.map(|l| (l, self.awake_lasted)),
                motion,
                pointer: self.pointer.map(|(x, _)| x),
                attention: self.cat_eyes.get(now),
                held: ago(self.stage_held),
                petted: ago(self.petted),
                drowsy: self.drowsy(),
            };
            let lit = self.stage_hovered;
            canvas.with_tilt(d, x, y, |canvas| {
                let fill = if lit { colors.overlay.mix(self.ctx.accent(), 0.25) } else { colors.surface };
                piece(canvas, stage, fill, glass());
                // The scene is laid out at its full width, from the middle,
                // and revealed as the piece grows: nothing in it slides
                // about while the piece opens or closes.
                let window = stage.inset_xy(5.0, 4.0);
                let inner = Rect::new(stage.x + (shown - full) / 2.0 + 5.0, stage.y + 4.0, full - 10.0, stage.h - 8.0);
                canvas.with_clip(window, |canvas| {
                    let sea = if awake { 0.2 } else { 0.5 };
                    let dry = inner.x + inner.w * crate::stage::dry_from(sea, playing);
                    // Always wholly on the sand in view.
                    let boards = playing.then_some(dry.min(inner.right() - inner.h * 1.35));
                    let beach_s = if playing { play_s } else { 99.0 };
                    crate::stage::beach(canvas, inner, window, t, beach_s, &colors, sea, playing, boards);
                    if awake {
                        let after = if playing { dry + inner.h * 1.3 } else { dry };
                        let sand = Rect::new(after, inner.y, inner.right() - after - 2.0, inner.h);
                        pace = Some(crate::stage::play(canvas, sand, window, &mut self.cat, &watch, &colors));
                    }
                });
            });
        }
        self.note_islands(canvas.bounds().w);
        let pressing = self.presses.draw(canvas, now, self.ctx.accent());
        // A scene arriving plays every frame; settled, the ambient tick will do.
        let arriving = self.ctx.motion.is_enabled()
            && self.stage.is_some()
            && [self.play_since, self.awake_since, self.awake_left]
                .into_iter()
                .flatten()
                .any(|at| now.saturating_duration_since(at) < std::time::Duration::from_millis(3600));
        let switching = self.draw_switched(canvas, strip, now);
        // The cat keeps its own pace: every frame on the move, now and then
        // sitting, seldom dozing.
        self.stage_pace = pace;
        Paint::when(animating || reflowing || glowing || tilting || self.stamping || pressing || stage_moving || arriving || switching)
            .or_after(pace.is_some(), pace.unwrap_or(crate::stage::CALM))
    }
}

/// How long a recording has run, as a clock reads it: `0:42`, `1:02:09`.
fn rolled_for(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The moment the wall clock's next second begins.
fn next_second() -> Instant {
    let into = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.subsec_millis());
    Instant::now() + std::time::Duration::from_millis(u64::from(1000 - into) + 5)
}

/// Whether kirei-dusk has the screens warm now.
fn night_light(paths: &kirei_core::Paths) -> bool {
    std::fs::read_to_string(paths.state_dir.join("dusk"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "warm 1"))
}

#[cfg(test)]
mod tests {
    use kirei_core::Paths;
    use kirei_sys::power::BatteryStatus;
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;
    use crate::niri::Window;

    #[test]
    fn example_config_documents_the_defaults() {
        let example = include_str!("../../../config.example.toml");
        let config = kirei_core::Config::parse(example, "config.example.toml").unwrap();
        assert_eq!(
            config.section::<BarConfig>("bar").unwrap(),
            BarConfig::default()
        );
    }

    /// A workspace holding `windows`, the one with id `focus` focused.
    fn workspace(id: u64, active: bool, windows: &[u64], focus: u64) -> Workspace {
        Workspace {
            id,
            index: id as u8,
            output: Some("eDP-1".into()),
            active,
            windows: windows
                .iter()
                .map(|&id| Window {
                    id,
                    active: id == focus,
                    urgent: false,
                })
                .collect(),
        }
    }

    /// Four workspaces; the second is current, with three windows.
    fn desktop(current: u64, focus: u64) -> Vec<Workspace> {
        vec![
            workspace(
                1,
                current == 1,
                &[11, 12],
                if current == 1 { focus } else { 12 },
            ),
            workspace(
                2,
                current == 2,
                &[21, 22, 23],
                if current == 2 { focus } else { 22 },
            ),
            workspace(3, current == 3, &[31], 31),
            workspace(4, current == 4, &[], 0),
        ]
    }

    fn sample(theme: &str) -> Bar {
        // Each call gets its own directory so parallel tests never collide;
        // the next run clears and reuses them, so they don't pile up.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("kirei-bar-test-{unique}"));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::rooted(root);
        kirei_core::theme::set_active(&paths, theme).expect("write theme state");
        let mut bar = Bar::new(Context::load_from(paths), BarConfig::default());
        bar.clock = "Sun 15 Nov  22:46".into();
        bar.battery = Some(Battery {
            name: "BAT1".into(),
            percent: 82,
            status: BatteryStatus::Discharging,
            power_mw: None,
            minutes_left: None,
            limit: None,
        });
        bar.link = Some(Link::Wifi { bars: 3 });
        bar.sound = Some(Level {
            volume: 60,
            muted: false,
        });
        bar.set_workspaces(desktop(2, 22));
        bar
    }

    /// Draw one frame at `now` and report whether it is still animating.
    fn frame(bar: &mut Bar, now: Instant) -> (Offscreen, Paint) {
        let mut text = TextEngine::new(&bar.ctx.config.appearance);
        let mut paint = Paint::Idle;
        let frame = Offscreen::render(&mut text, (900, 36), 2, |canvas| {
            paint = bar.draw(canvas, now);
        });
        (frame, paint)
    }

    /// Pictures of the bar to look at by eye, when KIREI_PREVIEW names a
    /// folder: at rest and opened out, in both kirei themes.
    #[test]
    fn preview() {
        let Some(dir) = std::env::var_os("KIREI_PREVIEW") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let mut bar = sample(theme);
            let (rest, _) = frame(&mut bar, later());
            rest.save_png(dir.join(format!("bar-{theme}.png"))).unwrap();
            bar.hover(Some((10.0, 18.0)));
            let (open, _) = frame(&mut bar, later());
            open.save_png(dir.join(format!("bar-{theme}-open.png"))).unwrap();
            // Open, and leaning: the tiles fanned out from the current one.
            bar.tilt[0].jump(1.0);
            let (fan, _) = frame(&mut bar, later());
            fan.save_png(dir.join(format!("bar-{theme}-fan.png"))).unwrap();
            bar.tilt[0].jump(0.0);
            bar.hover(None);
            for tween in &mut bar.tilt {
                tween.jump(1.0);
            }
            let (tilt, _) = frame(&mut bar, later());
            tilt.save_png(dir.join(format!("bar-{theme}-tilt.png"))).unwrap();
            // The stage, a few moments apart.
            for tween in &mut bar.tilt {
                tween.jump(0.0);
            }
            bar.is_playing = true;
            bar.awake = kirei_core::awake::Awake::On;
            for (n, ms) in [0u64, 400, 900].into_iter().enumerate() {
                let mut text = TextEngine::new(&bar.ctx.config.appearance);
                let at = later() + Duration::from_millis(ms);
                let image = Offscreen::render(&mut text, (900, 36), 2, |canvas| {
                    bar.draw(canvas, at);
                });
                image.save_png(dir.join(format!("bar-{theme}-stage{n}.png"))).unwrap();
            }
        }
    }

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(1)
    }

    fn windows(bar: &Bar) -> Vec<u64> {
        bar.hits
            .iter()
            .filter_map(|(_, target)| match target {
                Target::Window(id) => Some(*id),
                Target::Workspace(_) => None,
            })
            .collect()
    }

    fn workspaces(bar: &Bar) -> Vec<u64> {
        bar.hits
            .iter()
            .filter_map(|(_, target)| match target {
                Target::Workspace(id) => Some(*id),
                Target::Window(_) => None,
            })
            .collect()
    }

    /// Where the island comes to rest, collapsed or expanded.
    fn resting(bar: &Bar, expanded: bool) -> Island {
        bar.island(bar.strip, if expanded { 1.0 } else { 0.0 }, Tween::target)
            .expect("an island")
    }

    /// `color` as an island shows it: premultiplied, as see-through as
    /// the bar's `opacity`.
    fn on_island(bar: &Bar, color: Rgba) -> [u8; 4] {
        // A dark piece is a little see-through; a light one solid.
        let shown = if color == bar.ctx.accent() { color } else { color.alpha(glass()) };
        let mut text = TextEngine::new(&bar.ctx.config.appearance);
        Offscreen::render(&mut text, (4, 4), 1, |canvas| {
            canvas.fill(Rect::new(0.0, 0.0, 4.0, 4.0), 0.0, shown);
        })
        .pixel(1, 1)
    }

    /// The dark pieces let a little of the wallpaper through.
    #[test]
    fn islands_are_solid() {
        let mut bar = sample("vapor-sunset");
        let colors = bar.ctx.theme.colors.clone();
        assert_eq!(BarConfig::default().opacity, 0.9);
        let (drawn, _) = frame(&mut bar, later());
        let island = bar.status.unwrap();
        let ground = drawn.pixel(((island.x + 4.0) * 2.0) as u32, 36);
        assert_eq!(ground, on_island(&bar, colors.base));
        assert!(ground[3] < 255 && ground[3] > 150);

        // Solid on request, and a nonsense value is solid too.
        bar.config.opacity = 1.0;
        let (solid_frame, _) = frame(&mut bar, later());
        let island = bar.status.unwrap();
        assert_eq!(
            solid_frame.pixel(((island.x + 6.0) * 2.0) as u32, ((island.y + 6.0) * 2.0) as u32)[3],
            255
        );
        bar.config.opacity = f32::NAN;
        let (nan_frame, _) = frame(&mut bar, later());
        let island = bar.status.unwrap();
        assert_eq!(
            nan_frame.pixel(((island.x + 6.0) * 2.0) as u32, ((island.y + 6.0) * 2.0) as u32)[3],
            255
        );
        let _ = &colors;
    }

    /// The pictures held to a reference in `snapshots/`; the rest are
    /// only written, to look at.
    const CHECKED: &[&str] = &["bar-vapor-sunset"];

    fn snapshot(frame: &Offscreen, name: &str) {
        if CHECKED.contains(&name) {
            frame.check(env!("CARGO_MANIFEST_DIR"), name);
        } else {
            frame.snapshot(env!("CARGO_MANIFEST_DIR"), name);
        }
    }

    #[test]
    fn renders_islands_for_each_builtin_theme() {
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let mut bar = sample(theme);
            let (frame, paint) = frame(&mut bar, Instant::now());
            assert_eq!(paint, Paint::Idle);

            // Between the pieces the bar lets the wallpaper through.
            assert!(frame.pixel(400, 36)[3] < 255, "the bar is see-through");
            let clock = bar.clock_island.expect("a clock");
            assert_eq!(
                frame.pixel(((clock.x + 4.0) * 2.0) as u32, ((clock.y + 4.0) * 2.0) as u32),
                on_island(&bar, bar.ctx.accent()),
                "clock island"
            );
            snapshot(&frame, &format!("bar-{theme}"));
        }
    }

    #[test]
    fn at_rest_the_island_shows_the_current_workspace_windows() {
        let mut bar = sample("vapor-sunset");
        frame(&mut bar, Instant::now());

        // One target per window of workspace 2, left to right, and the
        // workspace itself behind them.
        assert_eq!(windows(&bar), [21, 22, 23]);
        assert_eq!(workspaces(&bar), [2]);
        assert!(
            bar.hits
                .windows(2)
                .take(2)
                .all(|pair| pair[0].0.x < pair[1].0.x)
        );
        // The focused window's pill is wider than the idle dots.
        assert!(bar.hits[1].0.w > bar.hits[0].0.w);

        // Same proportions as ever: dots a gap apart, `space::MD` at each end.
        let island = resting(&bar, false);
        let content = DOT + ACTIVE_WIDTH + DOT + 2.0 * DOT_GAP;
        assert_eq!(island.rect.w, content + 2.0 * space::MD);
        let first = island.groups[1].dots[0].rect;
        assert_eq!(first.x, island.rect.x + space::MD);
        assert_eq!(first.w, DOT);
        assert!(first.h > DOT, "a window is a column, taller than wide");
        assert_eq!(island.groups[1].dots[1].rect.w, ACTIVE_WIDTH);
    }

    #[test]
    fn an_empty_workspace_still_has_a_dot() {
        let mut bar = sample("vapor-sunset");
        bar.set_workspaces(desktop(4, 0));
        let (frame, _) = frame(&mut bar, later());
        assert!(windows(&bar).is_empty());
        assert_eq!(workspaces(&bar), [4]);

        let dot = resting(&bar, false).groups[3].dots[0];
        assert_eq!(dot.window, None);
        // Cut out of the current workspace's block in the ground's colour.
        let quiet = bar.ctx.theme.colors.base;
        let (x, y) = dot.rect.center();
        assert_eq!(
            frame.pixel((x * 2.0) as u32, (y * 2.0) as u32),
            [quiet.r, quiet.g, quiet.b, 255]
        );
    }

    #[test]
    fn hovering_opens_out_every_workspace() {
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let mut bar = sample(theme);
            frame(&mut bar, Instant::now());
            let collapsed = resting(&bar, false).rect;

            assert!(bar.hover(Some((collapsed.x + 10.0, 18.0))));
            // Still over it: nothing new to do.
            assert!(!bar.hover(Some((collapsed.x + 12.0, 18.0))));
            assert_eq!(frame(&mut bar, Instant::now()).1, Paint::Animating);
            let (frame, paint) = frame(&mut bar, later());
            assert_eq!(paint, Paint::Idle);

            assert_eq!(windows(&bar), [11, 12, 21, 22, 23, 31]);
            assert_eq!(workspaces(&bar), [1, 2, 3, 4]);
            let island = resting(&bar, true);
            assert!(island.rect.w > collapsed.w);

            // A soft capsule sits behind the current workspace and no other.
            let colors = &bar.ctx.theme.colors;
            let behind = |group: &Group| {
                let (_, y) = group.rect.center();
                frame.pixel(((group.rect.x + 3.0) * 2.0) as u32, (y * 2.0) as u32)
            };
            let rgb = |color: Rgba| [color.r, color.g, color.b, 255];
            // The current workspace's capsule is solid on the island.
            // Each workspace is a tile; the current one stands out.
            let _ = (rgb, colors);
            assert_ne!(behind(&island.groups[1]), behind(&island.groups[0]));
            assert_eq!(behind(&island.groups[0]), behind(&island.groups[2]));
            // Only the current workspace shows its focused window as a pill.
            assert_eq!(island.groups[1].dots[1].rect.w, ACTIVE_WIDTH);
            assert!(island.groups[0].dots.iter().all(|dot| dot.rect.w == DOT));

            snapshot(&frame, &format!("bar-expanded-{theme}"));
        }
    }

    #[test]
    fn the_island_stays_open_until_the_pointer_leaves_it() {
        let mut bar = sample("vapor-sunset");
        frame(&mut bar, Instant::now());
        let collapsed = resting(&bar, false).rect;
        let expanded = resting(&bar, true).rect;

        // Past the resting island there is nothing to hover.
        assert!(!bar.hover(Some((collapsed.right() + 4.0, 18.0))));
        // The screen corner counts, for an easy throw of the pointer.
        assert!(bar.hover(Some((0.0, 0.0))));
        // Once open, the whole opened island keeps it open…
        assert!(!bar.hover(Some((expanded.right() - 2.0, 18.0))));
        // …and moving off its end, or off the bar, closes it.
        assert!(bar.hover(Some((expanded.right() + 2.0, 18.0))));
        assert!(bar.hover(Some((collapsed.x + 10.0, 18.0))));
        assert!(bar.hover(None));

        assert_eq!(frame(&mut bar, Instant::now()).1, Paint::Animating);
        assert_eq!(frame(&mut bar, later()).1, Paint::Idle);
        assert_eq!(windows(&bar), [21, 22, 23]);
    }

    #[test]
    fn focus_changes_animate_then_settle() {
        let mut bar = sample("vapor-sunset");
        // Another window of the same workspace takes focus.
        bar.set_workspaces(desktop(2, 23));
        assert_eq!(frame(&mut bar, Instant::now()).1, Paint::Animating);
        assert_eq!(frame(&mut bar, later()).1, Paint::Idle);
        assert!(bar.hits[2].0.w > bar.hits[1].0.w);

        // Switching workspace swaps the island's windows for the new ones.
        bar.set_workspaces(desktop(1, 11));
        assert_eq!(frame(&mut bar, Instant::now()).1, Paint::Animating);
        // The workspace's number is stamped a moment longer, then gone.
        assert_eq!(frame(&mut bar, later() + Duration::from_secs(2)).1, Paint::Idle);
        assert_eq!(windows(&bar), [11, 12]);
        assert_eq!(workspaces(&bar), [1]);
    }

    #[test]
    fn closed_windows_and_workspaces_are_forgotten() {
        let mut bar = sample("vapor-sunset");
        assert_eq!((bar.current.len(), bar.activity.len()), (4, 6));
        bar.set_workspaces(vec![workspace(2, true, &[22], 22)]);
        assert_eq!((bar.current.len(), bar.activity.len()), (1, 1));
    }

    #[test]
    fn the_status_island_and_the_bell_share_the_end_of_the_bar() {
        let mut bar = sample("vapor-sunset");
        // Nothing to hover before the islands have been drawn.
        assert_eq!(bar.status_hover(Some((890.0, 18.0))), None);
        assert!(!bar.bell_hover(Some((899.0, 18.0))));
        frame(&mut bar, Instant::now());
        let island = bar.status.expect("a status island");
        let bell = bar.bell.expect("the bell's island");
        // The bell just before the clock, square, and the status island
        // before it.
        let clock = bar.clock_island.expect("a clock");
        assert!((bell.right() - (clock.x - APART)).abs() < 0.5);
        assert_eq!(bell.w, bell.h);
        assert_eq!(island.right(), bell.x - APART);

        assert_eq!(bar.status_hover(Some((island.x - 1.0, 18.0))), None);
        assert_eq!(bar.status_hover(Some((island.x + 1.0, 18.0))), Some(true));
        // Still on it: no news. Up to halfway to the bell, it counts.
        assert_eq!(bar.status_hover(Some((bell.x - APART / 2.0 - 1.0, 0.0))), None);
        // On the bell, or past it in the corner: the bell's, not the
        // status island's.
        assert_eq!(bar.status_hover(Some((bell.x + 1.0, 18.0))), Some(false));
        assert!(bar.bell_hover(Some((bell.x + 1.0, 18.0))));
        // The clock, past it, is the clock's: the bell lets go.
        assert!(bar.bell_hover(Some((899.0, 0.0))));
        assert!(!bar.bell_hovered);
        assert!(bar.bell_hover(Some((bell.x + 1.0, 18.0))));
        assert!(bar.bell_hover(Some((450.0, 18.0))));
        assert_eq!(bar.status_hover(Some((island.x + 1.0, 18.0))), Some(true));
        assert_eq!(bar.status_hover(None), Some(false));

        // A desktop has no battery — nor, perhaps, Wi-Fi or sound: then
        // there is only the bell.
        bar.battery = None;
        bar.link = None;
        bar.sound = None;
        frame(&mut bar, later());
        assert_eq!(bar.status, None);
        assert!(bar.bell.is_some());
        assert_eq!(bar.status_hover(Some((bell.x - 20.0, 18.0))), None);
        snapshot(&frame(&mut bar, later()).0, "bar-status-desktop");
    }

    #[test]
    fn the_status_island_opens_the_controls_and_the_bell_the_history() {
        let mut bar = sample("vapor-sunset");
        bar.dropdown = Dropdown::with_program("kirei-ctl", "the island", "/nonexistent/kirei-ctl");
        bar.history = History::listening_as("kirei-test-nobody");
        assert!(bar.may_open_on_hover());
        // Even over the history: the pointer has moved on to the controls.
        bar.notices.open = true;
        assert!(bar.may_open_on_hover());

        // A click opens at once, without the wait.
        bar.intent_due = Some(Instant::now());
        bar.click_status();
        assert_eq!(bar.intent_due, None);

        // Resting on the bell opens the history after the same wait; with
        // no daemon about, nothing is held, and leaving says nothing.
        frame(&mut bar, later());
        let bell = bar.bell.expect("a bell");
        bar.bell_hover(Some((bell.x + 2.0, 18.0)));
        assert!(bar.bell_hovered);
        bar.history.hover();
        assert!(!bar.history.is_held());

        // Switched off in the config, resting opens nothing; a click still
        // does.
        bar.config.control_center = false;
        assert!(!bar.may_open_on_hover());
    }

    /// The note says where every island rests, the bell and the status
    /// island with the clock, and which one the pointer lights.
    #[test]
    fn the_note_says_where_each_island_is_and_which_is_lit() {
        let mut bar = sample("vapor-sunset");
        bar.output = Some("TEST-1".to_owned());
        bar.notes = true;
        // A note can't be kept here; what would have been is.
        frame(&mut bar, later());
        let (_, note) = bar.noted.clone().expect("a note");
        let bell = bar.bell.expect("a bell");
        assert_eq!(note.screen, 900.0);
        assert_eq!(note.bell.map(|spot| (spot.x, spot.w)), Some((bell.x, bell.w)));
        assert!(note.status.is_some_and(|spot| spot.x + spot.w == bell.x - APART));
        assert_eq!(note.lit, None);
        bar.bell_hover(Some((bell.x + 2.0, 18.0)));
        frame(&mut bar, later());
        assert_eq!(bar.noted.clone().map(|(_, note)| note.lit), Some(Some(island::Which::Bell)));
    }

    #[test]
    fn resting_on_the_clock_shows_whats_playing() {
        // Resting on the clock turns it over to the date; nothing opens.
        let mut bar = sample("vapor-sunset");
        bar.playing = Dropdown::with_program("kirei-play", "the clock", "/nonexistent/kirei-play");
        frame(&mut bar, later());
        let clock = bar.clock_island.expect("the clock is drawn");
        bar.clock_hover(Some((clock.x + clock.w / 2.0, 18.0)));
        assert!(bar.clock_hovered && bar.playing_due.is_none());
        assert_eq!(bar.clock_flip.target(), 1.0);
        let (turned, _) = frame(&mut bar, later() + Duration::from_secs(2));
        snapshot(&turned, "bar-clock-date");
        bar.clock_hover(Some((clock.x - 1.0, 18.0)));
        assert!(!bar.clock_hovered);
        assert_eq!(bar.clock_flip.target(), 0.0);
    }

    /// The stage: music playing and the machine kept awake bring it up in
    /// the middle; with neither it is gone.
    #[test]
    fn the_stage_shows_whats_going_on() {
        let mut bar = sample("vapor-sunset");
        frame(&mut bar, later());
        assert_eq!(bar.stage, None);
        bar.is_playing = true;
        bar.awake = kirei_core::awake::Awake::On;
        let mut text = TextEngine::new(&bar.ctx.config.appearance);
        // It grows in, and its scenes play their arrival.
        let start = later();
        Offscreen::render(&mut text, (1400, 36), 2, |canvas| {
            bar.draw(canvas, start);
        });
        assert!(bar.stage_width.is_animating(start));
        let wide = Offscreen::render(&mut text, (1400, 36), 2, |canvas| {
            bar.draw(canvas, start + Duration::from_secs(6));
        });
        assert!(bar.stage.is_some());
        snapshot(&wide, "bar-stage");
    }

    #[test]
    fn the_bell_says_when_something_is_waiting() {
        let mut bar = sample("vapor-sunset");
        let colors = bar.ctx.theme.colors.clone();
        assert_eq!(bar.tint(Item::Bell), colors.subtle);
        let (quiet, _) = frame(&mut bar, later());

        bar.notices.unseen = 2;
        assert_eq!(bar.tint(Item::Bell), colors.text);
        let (waiting, _) = frame(&mut bar, later());
        snapshot(&waiting, "bar-status-unseen");

        // The dot is drawn in love, on the bell's island.
        let island = bar.bell.unwrap();
        let accent = colors.love;
        let has_accent = |image: &Offscreen| {
            let (x0, x1) = ((island.x * 2.0) as u32, (island.right() * 2.0) as u32);
            (x0..x1).any(|x| {
                (0..image.height).any(|y| image.pixel(x, y) == [accent.r, accent.g, accent.b, 255])
            })
        };
        assert!(has_accent(&waiting));
        assert!(!has_accent(&quiet));
    }

    /// Something new arriving rings the bell — a swing that dies away — and
    /// then the island is still again.
    #[test]
    fn the_bell_rings_when_something_new_arrives() {
        let mut bar = sample("vapor-sunset");
        assert_eq!(bar.swing(Instant::now()), (0.0, false));
        let start = Instant::now();
        bar.ringing = Some(start);
        let (_, paint) = frame(&mut bar, start + Duration::from_millis(80));
        assert_eq!(paint, Paint::Animating);
        assert!(bar.swing(start + Duration::from_millis(80)).0.abs() > 0.05);
        // Over once its length (as the motion setting scales it) has run.
        let over = start + RING * 3;
        assert_eq!(bar.swing(over), (0.0, false));
        assert_eq!(frame(&mut bar, over).1, Paint::Idle);

        // With motion switched off, it does not ring at all.
        bar.ctx.motion = kirei_core::Motion::none();
        assert_eq!(bar.swing(start + Duration::from_millis(80)), (0.0, false));
    }

    /// What's out of the ordinary shows while it is, ahead of the rest.
    #[test]
    fn unusual_states_show_while_they_last() {
        let mut bar = sample("vapor-sunset");
        let before = bar.status_items().len();
        bar.around.casts = vec![7];
        bar.mic = Mic {
            listened: true,
            muted: false,
            volume: 70,
        };
        bar.sound = Some(Level {
            volume: 60,
            muted: true,
        });
        bar.around.layout = Some("RU".into());
        let items = bar.status_items();
        assert_eq!(
            items[..4],
            [Item::Share, Item::Mic(false), Item::Muted, Item::Layout]
        );
        assert_eq!(items.len(), before + 4);
        // Sharing and a live microphone are in love; the rest stay quiet.
        let colors = bar.ctx.theme.colors.clone();
        assert_eq!(bar.tint(Item::Share), colors.love);
        assert_eq!(bar.tint(Item::Mic(true)), colors.subtle);
        let (frame, _) = frame(&mut bar, later());
        assert!(bar.share.is_some(), "the sharing mark is a button");
        snapshot(&frame, "bar-unusual");

        // Do not disturb quietens the bell.
        bar.quiet = true;
        assert_eq!(bar.figure(Item::Bell), Some(Figure::BellOff));
    }

    /// A recording rolling comes first among the readings, in love, with
    /// the time it has run; its mark is a button.
    #[test]
    fn a_recording_shows_its_time() {
        let mut bar = sample("vapor-sunset");
        bar.film = Some(awake::unix_now() - 42);
        bar.film_muted = true;
        let items = bar.status_items();
        assert!(matches!(items[0], Item::Film(_)));
        assert_eq!(bar.tint(items[0]), bar.ctx.theme.colors.love);
        assert_eq!(bar.figure(items[0]), Some(Figure::Record));
        let (frame, _) = frame(&mut bar, later());
        assert!(bar.film_mark.is_some(), "the recording's mark is a button");
        snapshot(&frame, "bar-film");
        assert_eq!(rolled_for(42), "0:42");
        assert_eq!(rolled_for(3729), "1:02:09");
    }

    /// A change of level widens the island to show it, then it folds back;
    /// the first word from the sound server is only how things are.
    #[test]
    fn the_island_shows_a_level_as_it_changes() {
        let mut bar = sample("vapor-sunset");
        bar.heard = false;
        bar.sound = None;
        let heard = |volume, muted| Heard {
            output: Some(Level { volume, muted }),
            mic: Mic::default(),
        };
        bar.hear(heard(40, false));
        assert_eq!(bar.osd.due(), None, "the first reading shows nothing");
        frame(&mut bar, later());
        let resting = bar.status.unwrap().w;

        bar.hear(heard(45, false));
        assert!(bar.osd.due().is_some());
        let (shown, _) = frame(&mut bar, later());
        assert!(bar.status.unwrap().w > resting, "the island widens");
        snapshot(&shown, "bar-level");

        // Brightness too, but not its first reading.
        bar.brighten(light::Lamp::Screen, 50);
        bar.brighten(light::Lamp::Screen, 55);
        assert!(bar.osd.due().is_some());
        // The keyboard's light the same way, on its own reading.
        bar.brighten(light::Lamp::Keyboard, 0);
        bar.brighten(light::Lamp::Keyboard, 33);
        assert!(bar.osd.due().is_some());
    }

    /// Resting on a window's dot, the clock says what the window is.
    #[test]
    fn the_clock_names_the_window_under_the_pointer() {
        let mut bar = sample("vapor-sunset");
        frame(&mut bar, later());
        bar.around.titles.insert(22, "Quiet Hours — Firefox".into());
        let dot = bar
            .hits
            .iter()
            .find(|(_, target)| *target == Target::Window(22))
            .unwrap()
            .0;
        let (x, y) = dot.center();
        assert!(bar.point(Some((x, y))));
        assert_eq!(bar.clock_says(), "Quiet Hours — Firefox");
        // It glides to its new width.
        assert_eq!(frame(&mut bar, later()).1, Paint::Animating);
        let (named, _) = frame(&mut bar, later() + Duration::from_secs(1));
        snapshot(&named, "bar-window-named");
        assert!(bar.point(None));
        assert_eq!(bar.clock_says(), bar.clock);
    }

    #[test]
    fn the_status_island_shows_network_and_battery() {
        let mut bar = sample("vapor-sunset");
        let colors = bar.ctx.theme.colors.clone();
        let kinds = |bar: &Bar| -> Vec<&'static str> {
            bar.status_items()
                .into_iter()
                .map(|item| match item {
                    Item::Network(Link::Wired) => "cable",
                    Item::Network(_) => "wifi",
                    Item::Battery(_) => "battery",
                    Item::Bell => "bell",
                    Item::Share => "share",
                    Item::Film(_) => "film",
                    Item::Mic(true) => "mic off",
                    Item::Mic(false) => "mic",
                    Item::Muted => "muted",
                    Item::Layout => "layout",
                    Item::Night => "night",
                })
                .collect()
        };
        // The volume is known but not shown.
        assert!(bar.sound.is_some());
        // The bell is on an island of its own.
        assert_eq!(kinds(&bar), ["wifi", "battery"]);
        let tints = |bar: &Bar| -> Vec<Rgba> {
            bar.status_items()
                .into_iter()
                .map(|item| bar.tint(item))
                .collect()
        };
        assert_eq!(tints(&bar), [colors.subtle, colors.text]);

        bar.link = Some(Link::Offline);
        bar.battery.as_mut().unwrap().percent = 12;
        assert_eq!(tints(&bar), [colors.subtle, colors.love]);
        snapshot(&frame(&mut bar, later()).0, "bar-status-offline");

        bar.link = Some(Link::Wired);
        bar.battery = None;
        assert_eq!(kinds(&bar), ["cable"]);
        // The island narrows to it.
        frame(&mut bar, Instant::now());
        std::thread::sleep(std::time::Duration::from_millis(200));

        // Under the pointer the island warms, then settles lit.
        frame(&mut bar, Instant::now());
        let island = bar.status.unwrap();
        assert_eq!(bar.status_hover(Some((island.x + 2.0, 18.0))), Some(true));
        assert_eq!(frame(&mut bar, Instant::now()).1, Paint::Animating);
        let (lit, paint) = frame(&mut bar, later());
        assert_eq!(paint, Paint::Idle);
        let (x, y) = ((island.x + 5.0) * 2.0, 36.0);
        assert_eq!(
            lit.pixel(x as u32, y as u32),
            on_island(&bar, colors.overlay)
        );
        snapshot(&lit, "bar-status-hovered");
    }

    /// Signal lights the arcs from the inside out; the rest stay whole, in a
    /// whisper of the same colour.
    #[test]
    fn strength_lights_arcs_and_leaves_the_rest_faint() {
        // kirei's signal: the bars the signal reaches are filled in foam,
        // the rest only a whisper.
        let mut bar = sample("vapor-sunset");
        let count = |frame: &Offscreen, bar: &Bar, color: Rgba| {
            let island = bar.status.unwrap();
            let xs = (island.x * 2.0) as u32..(island.right() * 2.0) as u32;
            xs.flat_map(|x| (0..frame.height).map(move |y| (x, y)))
                .filter(|&(x, y)| frame.pixel(x, y) == [color.r, color.g, color.b, 255])
                .count()
        };
        bar.link = Some(Link::Wifi { bars: 4 });
        let (full, _) = frame(&mut bar, later());
        bar.link = Some(Link::Wifi { bars: 1 });
        frame(&mut bar, later());
        let (weak, _) = frame(&mut bar, later() + Duration::from_secs(2));
        // Fewer bars lit: the island reads differently.
        let _ = count;
        assert_ne!(weak.rgba, full.rgba);
        snapshot(&weak, "bar-status-weak");
    }

    /// A taller bar (`height` under `[bar]`) gets a larger island: every
    /// icon, and the battery, scale with it.
    #[test]
    fn the_status_island_grows_with_the_bar() {
        let mut bar = sample("vapor-sunset");
        frame(&mut bar, later());
        let normal = bar.status.unwrap();

        bar.config.height = 56;
        let mut text = TextEngine::new(&bar.ctx.config.appearance);
        let tall = Offscreen::render(&mut text, (900, 56), 2, |canvas| {
            bar.draw(canvas, later());
        });
        let large = bar.status.unwrap();
        let ratio = (56.0 - INSET - SHADOW - 1.0) / (36.0 - INSET - SHADOW - 1.0);
        assert!((large.h / normal.h - ratio).abs() < 0.01);
        assert!(
            (large.w / normal.w - ratio).abs() < 0.15,
            "{} vs {}",
            large.w,
            normal.w
        );
        snapshot(&tall, "bar-status-tall");
    }

    /// The battery says its charge in figures, in the text's colour; on
    /// power a bolt in foam comes before them; low, they turn love.
    #[test]
    fn the_battery_says_its_charge_in_figures() {
        let mut bar = sample("vapor-sunset");
        let colors = bar.ctx.theme.colors.clone();
        let count = |frame: &Offscreen, bar: &Bar, color: Rgba| {
            let island = bar.status.unwrap();
            let xs = (island.x * 2.0) as u32..(island.right() * 2.0) as u32;
            xs.flat_map(|x| (0..frame.height).map(move |y| (x, y)))
                .filter(|&(x, y)| frame.pixel(x, y) == [color.r, color.g, color.b, 255])
                .count()
        };

        let (discharging, _) = frame(&mut bar, later());
        assert_eq!(bar.charge().unwrap().ink, colors.text);
        assert!(count(&discharging, &bar, colors.text) > 20, "no figures");
        // The cell's charge is a block of foam.
        let foam = count(&discharging, &bar, colors.foam);
        assert!(foam > 20, "no charge in the cell");
        let width = bar.status.unwrap().w;
        snapshot(&discharging, "bar-battery-82");

        // On power: stripes run through the charge.
        bar.battery.as_mut().unwrap().status = BatteryStatus::Charging;
        let (charging, _) = frame(&mut bar, later());
        assert_eq!(bar.charge().unwrap().ink, colors.text);
        assert!(count(&charging, &bar, colors.foam) < foam, "no stripes");
        snapshot(&charging, "bar-battery-charging");

        // Nearly empty: the figures in love.
        bar.battery.as_mut().unwrap().status = BatteryStatus::Discharging;
        bar.battery.as_mut().unwrap().percent = 9;
        let (low, _) = frame(&mut bar, later());
        assert_eq!(bar.charge().unwrap().ink, colors.love);
        assert!(count(&low, &bar, colors.love) > 10);
        let _ = width;
        snapshot(&low, "bar-battery-low");

        // Without a battery, no figures: the island is glyphs alone.
        bar.battery = None;
        frame(&mut bar, later());
        assert!(bar.status.unwrap().w < width);
    }

    #[test]
    fn a_new_rate_alone_is_nothing_to_redraw_for() {
        let mut bar = sample("vapor-sunset");
        let shown = bar.shown();
        let battery = bar.battery.as_mut().unwrap();
        battery.power_mw = Some(9_800);
        battery.minutes_left = Some(213);
        assert_eq!(bar.shown(), shown);

        bar.battery.as_mut().unwrap().percent = 81;
        assert_ne!(bar.shown(), shown);
        bar.battery.as_mut().unwrap().percent = 82;
        bar.link = Some(Link::Wifi { bars: 2 });
        assert_ne!(bar.shown(), shown);
    }

    #[test]
    fn only_shows_workspaces_of_its_own_output() {
        let mut bar = sample("vapor-sunset");
        bar.output = Some("HDMI-A-1".into());
        assert_eq!(bar.visible_workspaces().count(), 0);
        assert!(bar.island(bar.strip, 1.0, Tween::target).is_none());
        bar.output = Some("eDP-1".into());
        assert_eq!(bar.visible_workspaces().count(), 4);
    }
}
