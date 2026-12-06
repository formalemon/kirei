//! The bar's stage: the piece in the middle, there only while something is
//! going on. Music playing: a beach seen from above, surfboards landing on
//! its sand, then its waves rolling in. Kept awake: the cat, living on the
//! dry sand — see [`play`].

use std::{
    f32::consts::{PI, TAU},
    time::Duration,
};

use kirei_core::{Easing, Palette, Rgba};
use kirei_ui::{
    Canvas, Rect, Shape,
    cat::{self, Coat, Pose},
};

fn out_cubic(x: f32) -> f32 {
    Easing::OutCubic.apply(x)
}

/// Where `a` and `b` overlap: a scene keeps to its own rect and to what
/// of it shows, since a clip replaces the one before it.
fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect::new(x, y, (a.right().min(b.right()) - x).max(0.0), (a.bottom().min(b.bottom()) - y).max(0.0))
}

/// Points round a capsule `w` wide and `h` long, standing about
/// (`cx`, `cy`) and turned `degrees`, grown by `grow` on every side.
/// Drawn as a polygon, so a turned board costs no layer of its own.
fn capsule(cx: f32, cy: f32, w: f32, h: f32, degrees: f32, grow: f32) -> Vec<(f32, f32)> {
    let r = (w.min(h) / 2.0 + grow).max(0.0);
    let reach = (h / 2.0 - w.min(h) / 2.0).max(0.0);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut points = Vec::with_capacity(20);
    for end in [-1.0f32, 1.0] {
        for k in 0..=9 {
            let a = PI * k as f32 / 9.0 + if end < 0.0 { PI } else { 0.0 };
            let (x, y) = (a.cos() * r, end * reach + end.signum() * a.sin().abs() * r);
            points.push((cx + x * cos - y * sin, cy + x * sin + y * cos));
        }
    }
    points
}

/// `points` turned `degrees` about (`cx`, `cy`).
fn turned<const N: usize>(points: [(f32, f32); N], degrees: f32, cx: f32, cy: f32) -> [(f32, f32); N] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    points.map(|(x, y)| {
        let (x, y) = (x - cx, y - cy);
        (cx + x * cos - y * sin, cy + x * sin + y * cos)
    })
}

/// A beach seen from above in `rect`: `t` the clock, `since` seconds
/// since it came. The sand first, then surfboards dropping onto it, then the
/// sea rolling in from the left: in and out while `rolling` (music
/// playing), only lapping otherwise.
#[allow(clippy::too_many_arguments)]
pub fn beach(canvas: &mut Canvas<'_>, rect: Rect, view: Rect, t: f32, since: f32, c: &kirei_core::Palette, sea: f32, rolling: bool, boards: Option<f32>) {
    canvas.with_clip(meet(rect, view), |canvas| shore(canvas, rect, t, since, c, sea, rolling, boards));
}

#[allow(clippy::too_many_arguments)]
fn shore(canvas: &mut Canvas<'_>, rect: Rect, t: f32, since: f32, c: &kirei_core::Palette, sea: f32, rolling: bool, boards: Option<f32>) {
    let ink = kirei_core::look::ink();
    canvas.fill(rect, 0.0, c.gold.mix(c.base, 0.25));
    // A few darker grains in the sand.
    for k in 0..14 {
        let f = k as f32;
        let gx = rect.x + rect.w * ((f * 0.618) % 1.0);
        let gy = rect.y + rect.h * ((f * 0.382 + 0.1) % 0.9);
        canvas.fill(Rect::new(gx, gy, 1.5, 1.5), 0.0, c.gold.mix(c.base, 0.5));
    }
    // The sea arrives after the boards.
    let come = out_cubic((since - 1.1) / 1.2);
    let swell = if rolling { sea * 0.38 } else { sea * 0.05 };
    let reach = |t: f32| (sea + swell * (t * 1.1).sin() + sea * 0.07 * (t * 2.7).sin()) * come;
    let shore = |y: f32, at: f32| {
        let f = (y - rect.y) / rect.h;
        rect.x + rect.w * at + (f * 6.0 + t * 3.0).sin() * rect.h * 0.08 * come - f * rect.h * 0.25 * come
    };
    if come > 0.0 {
        let rows = (rect.h / 2.0).ceil() as usize;
        let now = reach(t);
        let before = reach(t - 0.6).max(now);
        for i in 0..rows {
            let y = rect.y + i as f32 * 2.0;
            let wet = shore(y, before) - rect.x;
            canvas.fill(Rect::new(rect.x, y, wet.max(0.0), 2.0), 0.0, c.gold.mix(c.base, 0.55));
            let edge = shore(y, now);
            let water = edge - rect.x;
            if water > 0.0 {
                canvas.fill(Rect::new(rect.x, y, water, 2.0), 0.0, c.foam.mix(c.iris, 0.45));
                canvas.fill(Rect::new(rect.x, y, water * 0.55, 2.0), 0.0, c.iris.mix(c.base, 0.35));
                canvas.fill(Rect::new(edge - 2.5, y, 3.0, 2.0), 0.0, c.text.alpha(0.9));
            }
        }
        for k in 0..if rolling { 3 } else { 0 } {
            let k = k as f32;
            let p = ((t * 0.35 + k / 3.0) % 1.0).powf(0.8);
            let x = rect.x + (shore(rect.y, now) - rect.x) * p;
            let y = rect.y + rect.h * (0.25 + 0.25 * k);
            let w = rect.w * 0.12 * (1.0 - p * 0.5);
            let left = (x - w).max(rect.x + 2.0);
            if x > left {
                canvas.fill(Rect::new(left, y, x - left, 1.5), 0.0, c.text.alpha(0.55 * (1.0 - p)));
            }
        }
    }
    // Surfboards lying on the dry sand, dropping in one after another.
    if let Some(from) = boards {
        let colors = [c.rose, c.foam, c.gold.mix(c.love, 0.4)];
        for (k, color) in colors.iter().enumerate() {
            let p = out_cubic((since - 0.35 - k as f32 * 0.18) / 0.22);
            if p <= 0.08 {
                continue;
            }
            let cx = from + (k as f32 + 0.5) * rect.h * 0.42;
            let cy = rect.y + rect.h * 0.5 + if k % 2 == 0 { -2.0 } else { 2.0 };
            let (bw, bh) = (rect.h * 0.24, rect.h * 0.78 * p);
            let tilt = [-18.0, 12.0, -6.0][k];
            // The shadow falls down and to the right whatever way the
            // board lies.
            let shadow: Vec<_> = capsule(cx, cy, bw, bh, tilt, 1.2).iter().map(|(x, y)| (x + 2.0, y + 2.0)).collect();
            canvas.polygon(&shadow, kirei_core::look::cast());
            canvas.polygon(&capsule(cx, cy, bw, bh, tilt, 1.2), ink);
            canvas.polygon(&capsule(cx, cy, bw, bh, tilt, 0.0), *color);
            // The stripe down its middle.
            let half = (bh / 2.0 - 3.0).max(0.0);
            if half > 0.0 {
                let stripe = [(cx - 0.6, cy - half), (cx + 0.6, cy - half), (cx + 0.6, cy + half), (cx - 0.6, cy + half)];
                canvas.polygon(&turned(stripe, tilt, cx, cy), Rgba::rgb(255, 255, 255).alpha(0.8));
            }
        }
    }
    let e = 1.5;
    canvas.fill(Rect::new(rect.x, rect.y, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.bottom() - e, rect.w, e), 0.0, ink);
    canvas.fill(Rect::new(rect.x, rect.y, e, rect.h), 0.0, ink);
    canvas.fill(Rect::new(rect.right() - e, rect.y, e, rect.h), 0.0, ink);
}

/// Where the sand is the cat's: past the furthest wet sand, and past the
/// surfboards when they are there. A share of the width.
pub fn dry_from(sea: f32, rolling: bool) -> f32 {
    sea + if rolling { sea * 0.38 } else { sea * 0.05 } + sea * 0.07 + 0.04
}

/// How soon the cat wants drawing again: every frame on the move, now and
/// then sitting, seldom dozing.
pub const LIVELY: Duration = Duration::from_millis(16);
pub const CALM: Duration = kirei_ui::figure::TICK;
pub const DOZING: Duration = Duration::from_millis(100);

/// How long the cat takes to wake as the stage opens.
const WAKE: f32 = 3.6;
/// How long it takes to curl up asleep once keep-awake goes off.
pub const LEAVING: f32 = 2.8;
/// How long one act takes to melt into the next.
const BLEND: f32 = 0.4;
/// Walking and dashing pace, in shares of the cat's run a second.
const WALK: f32 = 0.16;
const DASH: f32 = 0.85;
/// How far a pounce carries it, and how far it stands from its ball to
/// bat it: shares of its run.
const POUNCE: f32 = 0.2;
const REACH: f32 = 0.1;

/// What the cat on the stage goes by, besides its own life.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    /// The clock, in seconds: what keeps tails swaying.
    pub t: f32,
    /// Seconds since keep-awake came on.
    pub since: f32,
    /// Seconds since it went off, and how long it had been on by then.
    pub leaving: Option<(f32, f32)>,
    /// Whether anything moves at all.
    pub motion: bool,
    /// The pointer's x, while it is on the bar.
    pub pointer: Option<f32>,
    /// How far the cat has noticed the pointer (`0..=1`).
    pub attention: f32,
    /// Seconds the pointer has rested on the stage.
    pub held: Option<f32>,
    /// Seconds since the stage was last clicked: the cat petted.
    pub petted: Option<f32>,
    /// How near keep-awake is to running out by itself: `0..=1` over its
    /// last minute.
    pub drowsy: f32,
}

/// The cat, on its dry sand in `rect` (only what of it `view` shows),
/// while the machine is kept awake.
///
/// It wakes as the stage opens: curled asleep, an ear, its head, a yawn, a
/// stretch. Then it lives there. It sits and looks about, washes, trots off
/// somewhere else, loafs, stalks a butterfly and pounces, bats its ball of
/// wool and chases it, has a mad dash and skids. Each act is chosen afresh
/// from its `life`'s seed, so it is never the same loop twice, and each
/// melts into the next. It watches the pointer along the bar, slow-blinks
/// at you when you rest on it, and is pleased to be clicked; near the end
/// of a keep-awake with an end, its eyes grow heavy. When keep-awake goes
/// off it yawns and curls up asleep, and the stage folds away: the machine
/// may sleep now, and so may the cat.
///
/// Returns how soon it wants drawing again.
pub fn play(canvas: &mut Canvas<'_>, rect: Rect, view: Rect, life: &mut Life, watch: &Watch, c: &Palette) -> Duration {
    let mut pace = CALM;
    canvas.with_clip(meet(rect, view), |canvas| pace = life.draw(canvas, rect, watch, c));
    pace
}

/// Where the cat is on its run (a share of it, from the left), which way
/// it faces, and where its ball of wool lies.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    x: f32,
    dir: f32,
    ball: f32,
}

/// Where it wakes: right of the middle, facing the sea, its ball by it.
const START: Spot = Spot { x: 0.58, dir: -1.0, ball: 0.2 };

/// One thing the cat does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    /// Waking as the stage opens.
    Wake,
    /// Sitting, looking about.
    Sit,
    /// A paw licked, then drawn over its face.
    Wash,
    /// Lying as a loaf, eyes half shut.
    Loaf,
    /// The big stretch, with a yawn.
    Stretch,
    /// Trotting somewhere else; `ball`: to bat its ball once there.
    Walk { to: f32, ball: bool },
    /// A mad dash to the far end, and a skid.
    Dash { to: f32 },
    /// A butterfly: stalked, pounced at, missed. `way`: which way it leaps.
    Hunt { way: f32 },
    /// Its ball batted, chased, pounced on. `kick`: how far it rolls, and
    /// which way.
    Yarn { kick: f32 },
}

impl Act {
    /// Where things are once this is done.
    fn after(self, at: Spot) -> Spot {
        match self {
            Self::Walk { to, .. } | Self::Dash { to } => Spot { x: to, dir: toward(at.x, to, at.dir), ..at },
            Self::Hunt { way } => Spot { x: at.x + way * POUNCE, dir: way, ..at },
            Self::Yarn { kick } => {
                let (ball, x) = rolled(at, kick);
                Spot { x, dir: kick.signum(), ball }
            }
            _ => at,
        }
    }
}

/// Which way to face, going from `from` to `to`.
fn toward(from: f32, to: f32, dir: f32) -> f32 {
    if (to - from).abs() < 1e-4 { dir } else { (to - from).signum() }
}

/// Where the ball comes to rest after a `kick` (rolling, then squirting
/// on a little from the pounce), and where the cat lands on it.
fn rolled(at: Spot, kick: f32) -> (f32, f32) {
    let side = kick.signum();
    let rest = (at.ball + kick).clamp(0.08, 0.92);
    let end = (rest + side * 0.025).clamp(0.06, 0.94);
    (end, end - side * REACH * 0.75)
}

/// A number in `0..1` for the `salt`-th choice of the `n`-th act: the same
/// every time for the same seed.
fn roll(seed: u64, n: u32, salt: u32) -> f32 {
    let mut h = seed ^ ((u64::from(n) << 20) ^ u64::from(salt)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// The `n`-th act, after `prev`, from `at`, and how long it takes. Some
/// things are likelier after others: a stretch after a loaf; never two
/// walks running, nor two washes.
fn plan(seed: u64, n: u32, prev: Act, at: Spot) -> (Act, f32) {
    let roll = |salt: u32| roll(seed, n, salt);
    // Bat its ball from whichever side sends it toward the middle.
    let side = if at.ball > 0.5 { -1.0 } else { 1.0 };
    let kick = side * (0.16 + 0.14 * roll(5));
    let act = if let Act::Walk { ball: true, .. } = prev {
        Act::Yarn { kick }
    } else {
        let moved = matches!(prev, Act::Walk { .. } | Act::Dash { .. });
        let was = |act: Act| std::mem::discriminant(&act) == std::mem::discriminant(&prev);
        let weights = [
            if moved { 0.0 } else { 3.0 },
            if was(Act::Sit) { 0.5 } else { 2.0 },
            if was(Act::Wash) { 0.0 } else { 1.3 },
            if was(Act::Loaf) { 0.0 } else { 1.0 },
            if was(Act::Loaf) { 2.0 } else if was(Act::Stretch) { 0.0 } else { 0.4 },
            if was(Act::Hunt { way: 0.0 }) { 0.0 } else { 1.2 },
            if was(Act::Yarn { kick: 0.0 }) { 0.0 } else { 1.1 },
            if was(Act::Dash { to: 0.0 }) { 0.0 } else { 0.35 },
        ];
        let mut pick = roll(0) * weights.iter().sum::<f32>();
        let chosen = weights
            .iter()
            .position(|w| {
                pick -= w;
                pick < 0.0
            })
            .unwrap_or(1);
        match chosen {
            0 => {
                let mut to = 0.06 + 0.88 * roll(3);
                if (to - at.x).abs() < 0.2 {
                    to = if at.x > 0.5 { at.x - 0.3 } else { at.x + 0.3 };
                }
                Act::Walk { to: to.clamp(0.06, 0.94), ball: false }
            }
            2 => Act::Wash,
            3 => Act::Loaf,
            4 => Act::Stretch,
            5 => Act::Hunt {
                way: if (0.04..=0.96).contains(&(at.x + at.dir * POUNCE)) { at.dir } else { -at.dir },
            },
            6 => {
                let by = (at.ball - side * REACH).clamp(0.02, 0.98);
                if (at.x - by).abs() < 0.03 { Act::Yarn { kick } } else { Act::Walk { to: by, ball: true } }
            }
            7 => Act::Dash { to: if at.x > 0.5 { 0.06 } else { 0.94 } },
            _ => Act::Sit,
        }
    };
    let length = match act {
        Act::Wake => WAKE,
        Act::Sit => 4.0 + 3.0 * roll(4),
        Act::Wash => 4.6,
        Act::Loaf => 6.0 + 4.0 * roll(4),
        Act::Stretch => 2.8,
        Act::Walk { to, .. } => 0.45 + (to - at.x).abs() / WALK,
        Act::Dash { to } => 0.4 + (to - at.x).abs() / DASH + 0.9,
        Act::Hunt { .. } => 5.4,
        Act::Yarn { .. } => 5.0,
    };
    (act, length)
}

/// The cat's life on the stage: which act is under way, kept from one
/// frame to the next so that finding it costs nothing, however long the
/// machine has been kept awake.
#[derive(Clone, Debug)]
pub struct Life {
    seed: u64,
    now: Turn,
    before: Option<Turn>,
}

/// One act in a life: which it was, when it began and for how long, and
/// where things were then.
#[derive(Clone, Copy, Debug)]
struct Turn {
    n: u32,
    start: f32,
    act: Act,
    length: f32,
    from: Spot,
}

/// What every act goes by: the cat's unit in pixels, and how many of its
/// units long its run is.
struct Cx {
    u: f32,
    run: f32,
}

/// How the cat and its things look at one moment.
#[derive(Clone, Copy, Debug)]
struct Look {
    pose: Pose,
    /// Where the cat is, and its ball: shares of the run.
    x: f32,
    dir: f32,
    ball: f32,
    /// The ball up off the sand, in the cat's units, and how far it has
    /// turned rolling.
    ball_lift: f32,
    ball_spin: f32,
    /// The butterfly: a share of the run across, a share of the stage down.
    fly: Option<(f32, f32)>,
    /// Seconds since the cat began to skid.
    dust: Option<f32>,
    /// Seconds it has been asleep.
    asleep: Option<f32>,
    /// On the move: wants every frame.
    lively: bool,
}

impl Look {
    fn at(spot: Spot) -> Self {
        Self {
            pose: Pose::default(),
            x: spot.x,
            dir: spot.dir,
            ball: spot.ball,
            ball_lift: 0.0,
            ball_spin: 0.0,
            fly: None,
            dust: None,
            asleep: None,
            lively: false,
        }
    }
}

impl Life {
    /// A new life; each seed lives it differently.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            now: Turn {
                n: 0,
                start: 0.0,
                act: Act::Wake,
                length: WAKE,
                from: START,
            },
            before: None,
        }
    }

    /// How the cat looks `s` seconds in: the act under way, melting out of
    /// the one before.
    fn look(&mut self, s: f32, cx: &Cx) -> Look {
        if s < self.now.start {
            *self = Self::new(self.seed);
        }
        while s >= self.now.start + self.now.length {
            let from = self.now.act.after(self.now.from);
            let (act, length) = plan(self.seed, self.now.n + 1, self.now.act, from);
            self.before = Some(self.now);
            self.now = Turn {
                n: self.now.n + 1,
                start: self.now.start + self.now.length,
                act,
                length,
                from,
            };
        }
        let now = self.now;
        let mut look = show(now, s - now.start, self.seed, cx);
        let into = (s - now.start) / BLEND;
        if let Some(before) = self.before
            && into < 1.0
        {
            let was = show(before, before.length, self.seed, cx);
            look.pose = was.pose.mix(look.pose, smooth(into));
            look.lively = true;
        }
        look
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, rect: Rect, w: &Watch, c: &Palette) -> Duration {
        let u = (rect.h / 10.4).max(1.0);
        let ground = rect.bottom() - 0.7 * u;
        let (lo, hi) = (rect.x + 5.2 * u, rect.right() - 5.2 * u);
        let span = (hi - lo).max(1.0);
        let cx = Cx { u, run: span / u };
        let mut look = if !w.motion {
            // Without motion, it sits looking out at you, its ball by it.
            let mut look = Look::at(START);
            look.pose.sit = 1.0;
            look.pose.turn = 1.0;
            look
        } else if let Some((l, lasted)) = w.leaving {
            let from = self.look(lasted, &cx);
            sleep(from, l)
        } else {
            self.look(w.since, &cx)
        };
        let at = |f: f32| lo + f * span;
        let x = at(look.x);
        if w.motion && w.leaving.is_none() {
            notice(&mut look, w, x, u);
        }
        let coat = Coat::of(c);
        let ink = coat.ink;
        let line = (u * 0.35).max(1.0);
        let shade = c.gold.mix(c.base, 0.5);
        // Whichever of the theme's ground and its words is lighter.
        let pale = if c.base.luminance() < c.text.luminance() { c.text } else { c.base };
        let p = look.pose;

        // Flat shadows on the sand: the cat's smaller the higher it goes.
        let high = 1.0 / (1.0 + p.lift / (4.0 * u));
        cat::oval(canvas, (x + 0.2 * u * look.dir, ground - 0.1 * u), 3.3 * u * high, 0.55 * u * high, shade);
        let r = 1.5 * u;
        let bx = at(look.ball);
        cat::oval(canvas, (bx + 0.3 * u, ground - 0.1 * u), r * 1.05, 0.45 * u, shade);
        wool(canvas, (bx, ground - r - look.ball_lift * u), r, look.ball_spin, (bx - x).signum(), u, w.t, c.rose, ink);

        // Sand kicked up by a skid, behind the paws.
        if let Some(d) = look.dust {
            for k in 0..3 {
                let a = d - k as f32 * 0.07;
                if !(0.0..0.6).contains(&a) {
                    continue;
                }
                let f = a / 0.6;
                let (px, py) = (x - look.dir * (1.0 + k as f32 * 1.1 + f * 2.0) * u, ground - (0.6 + f * 1.4) * u);
                let size = u * (0.4 + 0.7 * (f * PI).sin());
                canvas.circle(px, py, size + line * 0.8, ink);
                canvas.circle(px, py, size, c.gold.mix(pale, 0.45));
            }
        }

        cat::cat(canvas, x, ground, u, look.dir, w.t, coat, p);

        if let Some((fx, fy)) = look.fly {
            cat::butterfly(canvas, at(fx), rect.y + fy * rect.h, u, w.t, c.rose, c.iris, ink);
        }
        // Over its head: hearts, z's.
        let head = (x + look.dir * 2.4 * u, ground - (4.8 + 0.7 * p.sit - 1.4 * p.loaf) * u);
        let hearts = hearts(w);
        for age in hearts.iter().flatten() {
            let pop = Easing::OutBack.apply(age / 0.2) * (1.0 - smooth((age - 0.75) / 0.3));
            let (hx, hy) = (head.0 + look.dir * (3.2 + age * 2.0) * u, head.1 - age * 1.6 * u);
            heart(canvas, hx, hy, 0.75 * u * pop, c.love, ink);
        }
        if let Some(asleep) = look.asleep {
            snooze(canvas, (head.0 + look.dir * 2.0 * u, head.1 - 0.4 * u), u, look.dir, asleep, ink);
        }

        let excited = hearts.iter().any(Option::is_some) || w.held.is_some_and(|h| h < 1.0) || w.petted.is_some_and(|s| s < 1.6);
        if look.lively || excited {
            LIVELY
        } else if p.loaf > 0.9 {
            DOZING
        } else {
            CALM
        }
    }
}

/// Up from 0 to 1 between `a` and `b`, gently.
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    smooth((x - a) / (b - a))
}

fn smooth(x: f32) -> f32 {
    Easing::InOutSine.apply(x)
}

/// Up at `a`, held, and down by `b`, each over `edge`.
fn held(x: f32, a: f32, b: f32, edge: f32) -> f32 {
    ramp(x, a, a + edge) * (1.0 - ramp(x, b - edge, b))
}

/// A quick rise and fall about `at`, `half` either side.
fn bump(x: f32, at: f32, half: f32) -> f32 {
    smooth(1.0 - ((x - at) / half).abs())
}

/// A shake of the head from `at`: a few quick turns, dying away.
fn shake(x: f32, at: f32, length: f32) -> f32 {
    let f = (x - at) / length;
    if (0.0..1.0).contains(&f) { 0.28 * (f * 4.0 * TAU).sin() * (1.0 - f) } else { 0.0 }
}

/// A blink every few seconds, at its own times.
fn blinks(t: f32, r: f32) -> f32 {
    bump((t + r * 3.0).rem_euclid(3.3), 0.15, 0.12)
}

/// An ear flicked now and then.
fn twitches(t: f32, r: f32) -> f32 {
    bump((t + r * 4.0).rem_euclid(4.4), 0.1, 0.09)
}

/// Looking about, a new way every so often: ahead, out at you, back over
/// its shoulder; now and then with its head on one side. The turn, and
/// the tilt.
fn glances(t: f32, seed: u64, n: u32) -> (f32, f32) {
    const EVERY: f32 = 1.7;
    const WAYS: [f32; 5] = [0.0, 1.0, 0.35, 2.0, 1.0];
    let i = (t / EVERY) as u32;
    let way = |i: u32| if i == 0 { 0.0 } else { WAYS[(roll(seed, n, 20 + i) * 5.0) as usize % 5] };
    let into = t - i as f32 * EVERY;
    let turn = lerp(way(i.saturating_sub(1)), way(i), smooth(into / 0.35));
    let tilt = if i > 0 && roll(seed, n, 40 + i) < 0.25 { 0.22 * held(into, 0.2, EVERY, 0.3) } else { 0.0 };
    (turn, tilt)
}

fn lerp(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}

/// The cat `at` seconds into a turn.
fn show(turn: Turn, at: f32, seed: u64, cx: &Cx) -> Look {
    let Turn { n, act, length, from, .. } = turn;
    let r = |salt: u32| roll(seed, n, salt);
    let mut look = Look::at(from);
    let p = &mut look.pose;
    let a = at;
    match act {
        Act::Wake => {
            // Curled asleep; an ear; the head up; a yawn; up into a stretch,
            // and a shake.
            p.loaf = 1.0 - ramp(a, 2.4, 2.8);
            p.curl = 1.0 - ramp(a, 0.9, 1.5);
            p.lids = (1.0 - ramp(a, 1.2, 2.3)).max(bump(a, 2.5, 0.1));
            p.twitch = bump(a, 0.55, 0.1) + bump(a, 0.85, 0.08);
            p.yawn = held(a, 1.45, 2.25, 0.3);
            p.nod = -0.3 * p.yawn;
            p.bow = held(a, 2.4, 3.3, 0.35);
            p.tail = p.bow;
            p.tilt = shake(a, 3.25, 0.35);
            look.asleep = (a < 1.0).then_some(a + 2.0);
            look.lively = a > 0.8;
        }
        Act::Sit => {
            p.sit = 1.0;
            (p.turn, p.tilt) = glances(a, seed, n);
            p.lids = blinks(a, r(7));
            p.twitch = twitches(a, r(8));
            p.lash = 0.1;
        }
        Act::Wash => {
            p.sit = 1.0;
            p.lick = held(a, 0.3, 4.1, 0.3);
            let licking = held(a, 0.6, 2.0, 0.1);
            p.tongue = licking * f32::from(u8::from((a * 9.0).sin() > 0.0));
            let wiping = held(a, 2.0, 3.7, 0.15);
            p.wipe = wiping * (0.5 - 0.5 * ((a - 2.0) / 0.85 * TAU).cos());
            p.nod = 0.25 * p.lick + 0.08 * (a * 9.0).sin() * licking + 0.15 * p.wipe;
            p.lids = 0.9 * p.lick;
            p.ears = -0.5 * p.wipe;
            p.tilt = shake(a, 4.15, 0.35);
            look.lively = !(0.7..2.0).contains(&a);
        }
        Act::Loaf => {
            p.loaf = 1.0;
            p.turn = 0.5;
            let slow = held((a + r(7) * 2.0).rem_euclid(4.2), 2.6, 3.5, 0.3);
            p.lids = 0.55 + 0.45 * slow;
            p.twitch = twitches(a, r(8));
            p.lash = 0.05;
        }
        Act::Stretch => {
            p.bow = held(a, 0.1, 1.9, 0.5);
            p.yawn = held(a, 0.6, 1.5, 0.3);
            p.nod = -0.3 * p.yawn;
            p.tail = p.bow;
            p.tilt = shake(a, 2.2, 0.4);
            look.lively = true;
        }
        Act::Walk { to, .. } => {
            look.dir = lerp(from.dir, toward(from.x, to, from.dir), ramp(a, 0.05, 0.3));
            let go = ((a - 0.45) / (length - 0.45)).clamp(0.0, 1.0);
            look.x = lerp(from.x, to, 0.5 - 0.5 * (go * PI).cos());
            p.stride = ((go * PI).sin() * 2.0).min(1.0);
            p.step = (look.x - from.x).abs() * cx.run / 2.6 * TAU;
            p.tail = 0.85 * ramp(a, 0.0, 0.5);
            p.lash = 0.15;
            p.twitch = twitches(a, r(8));
            look.lively = true;
        }
        Act::Dash { to } => {
            // Down, rump wiggling; off like a shot; a skid at the end, sand
            // flying; a look round at you, tail going.
            look.dir = lerp(from.dir, toward(from.x, to, from.dir), ramp(a, 0.0, 0.25));
            let run = length - 1.3;
            let g = ((a - 0.4) / (run + 0.3)).clamp(0.0, 1.0);
            look.x = lerp(from.x, to, 1.0 - (1.0 - g) * (1.0 - g));
            let running = held(a, 0.4, 0.4 + run, 0.08);
            let skid = held(a, 0.4 + run * 0.8, 0.4 + run + 0.5, 0.12);
            p.gallop = 1.0;
            p.stride = running;
            p.step = (look.x - from.x).abs() * cx.run / 5.0 * TAU;
            p.crouch = held(a, 0.0, 0.45, 0.12).max(0.6 * skid);
            p.wiggle = held(a, 0.05, 0.38, 0.05) * 0.25 * (a * 40.0).sin();
            p.squash = 0.25 * skid;
            p.ears = -0.6 * running;
            p.tail = -0.3 * running + 0.6 * ramp(a, 0.4 + run + 0.4, length);
            p.lash = 0.6 * ramp(a, 0.4 + run + 0.3, length);
            p.turn = ramp(a, length - 0.5, length - 0.2);
            look.dust = (a > 0.4 + run * 0.8).then_some(a - 0.4 - run * 0.8);
            look.lively = true;
        }
        Act::Hunt { way } => {
            // A butterfly comes down ahead. Ears up; it turns to it, looks
            // up; down low, rump wiggling; the pounce; missed. It sits and
            // watches it go, tail lashing, then looks out at you.
            look.dir = if way == from.dir { from.dir } else { lerp(from.dir, way, ramp(a, 0.35, 0.6)) };
            let hover = from.x + way * (POUNCE + 0.06);
            let come = out_cubic(a);
            let away = ((a - 2.6) / 1.0).clamp(0.0, 1.0).powi(2);
            let fx = hover + way * 0.15 * (1.0 - come) + 0.03 * (a * 2.3).sin() + way * 0.35 * away;
            let fy = lerp(-0.3, 0.3, come) + 0.07 * (a * 4.1).sin() - 1.2 * away;
            look.fly = (a < 3.7).then_some((fx, fy));
            p.ears = held(a, 0.1, 3.3, 0.2);
            p.nod = -0.4 * held(a, 0.1, 0.9, 0.2) - 0.15 * held(a, 0.9, 2.5, 0.2) - 0.45 * held(a, 3.2, 4.9, 0.3);
            p.crouch = held(a, 0.8, 2.6, 0.3);
            p.wiggle = held(a, 1.6, 2.45, 0.1) * 0.3 * (a * 38.0).sin();
            p.tail = -0.6 * p.crouch;
            p.lash = 0.5 * p.crouch + 0.9 * held(a, 3.4, 5.2, 0.3);
            let q = ((a - 2.5) / 0.5).clamp(0.0, 1.0);
            p.leap = held(a, 2.5, 3.0, 0.12);
            p.lift = (q * PI).sin() * 2.8 * cx.u;
            look.x = from.x + way * POUNCE * smooth(q);
            p.squash = -0.35 * bump(a, 2.5, 0.08) + 0.45 * bump(a, 3.05, 0.1);
            p.sit = ramp(a, 3.25, 3.6);
            p.turn = ramp(a, 4.6, 4.9);
            look.lively = a < 3.7;
        }
        Act::Yarn { kick } => {
            // Two pats, and the ball rolls off from the second; a chase; a
            // pounce, the ball squirting on a little; held down; then up,
            // sitting, looking out at you, pleased.
            let side = kick.signum();
            look.dir = if side == from.dir { from.dir } else { lerp(from.dir, side, ramp(a, 0.0, 0.25)) };
            let rest = (from.ball + kick).clamp(0.08, 0.92);
            let (end, x_end) = rolled(from, kick);
            let pushed = (0.06 * ramp(a, 0.55, 0.7)).max(out_cubic((a - 1.0) / 1.1));
            look.ball = lerp(from.ball, rest, pushed) + (end - rest) * out_cubic((a - 2.85) / 0.3);
            look.ball_lift = 1.2 * bump(a, 2.95, 0.12);
            look.ball_spin = (look.ball - from.ball) * cx.run / 1.5;
            let c = ((a - 1.25) / 1.2).clamp(0.0, 1.0);
            let q = ((a - 2.45) / 0.45).clamp(0.0, 1.0);
            let chased = lerp(from.x, rest - side * REACH * 1.3, 0.5 - 0.5 * (c * PI).cos());
            look.x = lerp(chased, x_end, smooth(q));
            p.paw = bump(a, 0.55, 0.13).max(bump(a, 0.95, 0.13)).max(0.55 * held(a, 2.95, 3.9, 0.2));
            p.crouch = (0.5 * held(a, 0.1, 1.2, 0.2)).max(0.45 * held(a, 2.9, 3.9, 0.2));
            p.nod = 0.2 * held(a, 0.1, 1.2, 0.2);
            p.ears = held(a, 0.1, 2.9, 0.2);
            p.gallop = 0.6;
            p.stride = if c > 0.0 && c < 1.0 { ((c * PI).sin() * 2.0).min(1.0) } else { 0.0 };
            p.step = (chased - from.x).abs() * cx.run / 3.5 * TAU;
            p.leap = 0.8 * held(a, 2.45, 2.9, 0.1);
            p.lift = (q * PI).sin() * 2.2 * cx.u;
            p.squash = 0.4 * bump(a, 2.95, 0.1);
            p.sit = ramp(a, 3.8, 4.15);
            p.turn = ramp(a, 3.9, 4.25);
            p.happy = held(a, 4.15, 4.85, 0.08);
            p.tail = 0.7 * ramp(a, 3.9, 4.4);
            p.lash = 0.3;
            look.lively = a < 3.1;
        }
    }
    look
}

/// Curling up asleep, `l` seconds after keep-awake went off, from how it
/// was then: sitting, a yawn, down into a loaf, round into a ball, eyes
/// shut, and the z's.
fn sleep(from: Look, l: f32) -> Look {
    let mut look = Look { lively: true, fly: None, dust: None, ..from };
    look.dir = lerp(from.dir, if from.dir < 0.0 { -1.0 } else { 1.0 }, ramp(l, 0.0, 0.3));
    look.ball_lift = from.ball_lift * (1.0 - ramp(l, 0.0, 0.2));
    let mut p = Pose {
        sit: held(l, 0.0, 1.35, 0.35),
        yawn: held(l, 0.45, 1.15, 0.25),
        loaf: ramp(l, 1.0, 1.5),
        curl: ramp(l, 1.45, 2.1),
        lids: ramp(l, 1.3, 1.9),
        ..Pose::default()
    };
    p.nod = -0.3 * p.yawn;
    look.pose = from.pose.mix(p, ramp(l, 0.0, 0.4));
    look.asleep = (l > 2.0).then_some(l - 2.0);
    look
}

/// The pointer, on top of whatever the cat is doing, unless it is too busy
/// to look: it turns its head to follow the pointer along the bar; rested
/// on, it looks out at you and slow-blinks, a cat's way of saying it likes
/// you; clicked, it screws its eyes up, pleased. Near the end of a
/// keep-awake that runs out by itself, its eyes grow heavy.
fn notice(look: &mut Look, w: &Watch, x: f32, u: f32) {
    let p = &mut look.pose;
    let calm = 1.0 - p.leap.max(p.crouch).max(p.lick).max(p.stride * p.gallop).max(p.curl).min(1.0);
    if let Some(px) = w.pointer {
        let ahead = (px - x) * look.dir.signum() / (24.0 * u);
        let k = w.attention * calm * 0.85;
        p.turn = lerp(p.turn, 1.0 - ahead.clamp(-1.0, 1.0), k);
        p.nod -= 0.15 * k * (1.0 - ahead.abs().min(1.0));
    }
    if let Some(h) = w.held {
        let k = ramp(h, 0.0, 0.3) * calm;
        p.turn = lerp(p.turn, 1.0, k);
        p.ears = lerp(p.ears, 0.7, k);
        p.lids = lerp(p.lids, 1.0, held((h - 0.9).rem_euclid(6.0), 0.0, 0.9, 0.25) * k);
    }
    if let Some(s) = w.petted {
        let k = held(s, 0.0, 1.5, 0.12);
        p.happy = p.happy.max(k);
        p.ears = lerp(p.ears, -0.4, k);
        p.turn = lerp(p.turn, 1.0, k * calm);
        p.squash += 0.3 * bump(s, 0.1, 0.1);
    }
    if w.drowsy > 0.0 {
        let dip = held((w.t * 0.35).rem_euclid(1.0), 0.55, 0.95, 0.15);
        p.lids = p.lids.max(w.drowsy * (0.45 + 0.5 * dip));
        p.nod += 0.3 * w.drowsy * dip;
        p.ears -= 0.3 * w.drowsy;
    }
}

/// How old each heart over the cat is, if it is there: one a while after
/// the pointer comes to rest on it, and again every few seconds; two when
/// it is clicked.
fn hearts(w: &Watch) -> [Option<f32>; 3] {
    let young = |age: f32| (0.0..1.1).contains(&age).then_some(age);
    [
        w.held.filter(|h| *h >= 1.4).and_then(|h| young((h - 1.4).rem_euclid(6.0))),
        w.petted.and_then(|s| young(s - 0.08)),
        w.petted.and_then(|s| young(s - 0.4)),
    ]
}

/// A heart at (`x`, `y`), `s` across its lobes, inked.
fn heart(canvas: &mut Canvas<'_>, x: f32, y: f32, s: f32, color: Rgba, ink: Rgba) {
    if s <= 0.05 {
        return;
    }
    for (grow, color) in [((s * 0.35).max(0.8), ink), (0.0, color)] {
        canvas.circle(x - s * 0.5, y, s * 0.6 + grow, color);
        canvas.circle(x + s * 0.5, y, s * 0.6 + grow, color);
        canvas.polygon(&[(x - s * 1.05 - grow, y + s * 0.15), (x + s * 1.05 + grow, y + s * 0.15), (x, y + s * 1.3 + grow * 1.4)], color);
    }
}

/// Three z's rising from a sleeping cat, one after another, drifting
/// the way it faces.
fn snooze(canvas: &mut Canvas<'_>, (x, y): (f32, f32), u: f32, dir: f32, asleep: f32, ink: Rgba) {
    for k in 0..3 {
        let a = asleep - k as f32 * 0.6;
        if a < 0.0 {
            continue;
        }
        let f = a.rem_euclid(1.8) / 1.8;
        let s = u * (0.9 + 0.6 * f) * (1.0 - smooth((f - 0.8) / 0.2));
        if s < 0.3 {
            continue;
        }
        let (zx, zy) = (x + dir * f * 4.5 * u, y - f * 2.6 * u + (f * 7.0).sin() * 0.4 * u);
        let mut z = Shape::new();
        z.move_to(zx - s / 2.0, zy - s / 2.0)
            .line_to(zx + s / 2.0, zy - s / 2.0)
            .line_to(zx - s / 2.0, zy + s / 2.0)
            .line_to(zx + s / 2.0, zy + s / 2.0);
        canvas.stroke_shape(&z, (u * 0.4).max(1.0), ink);
    }
}

/// The ball of wool at `centre`, `r` across, turned `spin` by rolling, its
/// loose thread lying off to one `side`.
#[allow(clippy::too_many_arguments)]
fn wool(canvas: &mut Canvas<'_>, (bx, by): (f32, f32), r: f32, spin: f32, side: f32, u: f32, t: f32, color: Rgba, ink: Rgba) {
    let side = if side == 0.0 { 1.0 } else { side };
    for k in 1..9 {
        let k = k as f32;
        let tx = bx + side * (r * 0.6 + k * u * 0.55);
        let ty = by + r - 0.4 * u + (k * 0.9 + t * 1.5).sin() * 0.3 * u;
        canvas.fill(Rect::new(tx - u * 0.27, ty, u * 0.55, u * 0.4), 0.0, color.mix(ink, 0.2));
    }
    canvas.circle(bx, by, r + (u * 0.35).max(1.0), ink);
    canvas.circle(bx, by, r, color);
    for off in [-0.55f32, 0.0, 0.55] {
        let a = spin + 0.9;
        let o = off * r;
        let half = (r * r - o * o).max(0.0).sqrt() * 0.9;
        let (dx, dy) = (a.cos(), a.sin());
        let (nx, ny) = (-dy * o, dx * o);
        let w = 0.35 * u;
        canvas.polygon(
            &[
                (bx + nx - dx * half - dy * w, by + ny - dy * half + dx * w),
                (bx + nx + dx * half - dy * w, by + ny + dy * half + dx * w),
                (bx + nx + dx * half, by + ny + dy * half),
                (bx + nx - dx * half, by + ny - dy * half),
            ],
            color.mix(ink, 0.3),
        );
    }
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    fn cx() -> Cx {
        Cx { u: 1.8, run: 46.0 }
    }

    /// Ten minutes of several lives, sixty times a second: the cat never
    /// jumps from one place or pose to another, between acts or within
    /// them, and never leaves its run.
    #[test]
    fn the_cat_moves_without_jumping() {
        for seed in [1u64, 7, 42, 2026, 0xdead_beef] {
            let mut life = Life::new(seed);
            let mut last: Option<Look> = None;
            let mut acts = std::collections::HashSet::new();
            for frame in 0..(600 * 60) {
                let s = frame as f32 / 60.0;
                let look = life.look(s, &cx());
                acts.insert(std::mem::discriminant(&life.now.act));
                assert!((0.0..=1.0).contains(&look.x), "seed {seed}: off its run at {s}s: {}", look.x);
                assert!((0.0..=1.0).contains(&look.ball), "seed {seed}: ball off the run at {s}s");
                if let Some(was) = last {
                    let (a, b) = (was.pose, look.pose);
                    assert!((look.x - was.x).abs() < 0.03, "seed {seed}: the cat jumped at {s}s ({:?})", life.now.act);
                    assert!((look.ball - was.ball).abs() < 0.03, "seed {seed}: the ball jumped at {s}s");
                    for (name, x, y) in [
                        ("sit", a.sit, b.sit),
                        ("loaf", a.loaf, b.loaf),
                        ("curl", a.curl, b.curl),
                        ("bow", a.bow, b.bow),
                        ("crouch", a.crouch, b.crouch),
                        ("leap", a.leap, b.leap),
                        ("lick", a.lick, b.lick),
                        ("turn", a.turn, b.turn),
                        ("tail", a.tail, b.tail),
                    ] {
                        assert!((x - y).abs() < 0.25, "seed {seed}: {name} jumped {x} -> {y} at {s}s ({:?})", life.now.act);
                    }
                    assert!((look.dir - was.dir).abs() < 0.3, "seed {seed}: turned round at once at {s}s");
                }
                last = Some(look);
            }
            assert!(acts.len() >= 7, "seed {seed}: only {} kinds of act in ten minutes", acts.len());
        }
    }

    /// Going to sleep starts from wherever the cat was when keep-awake went
    /// off, not from somewhere else.
    #[test]
    fn it_falls_asleep_where_it_was() {
        let mut life = Life::new(3);
        for lasted in [5.0f32, 17.3, 61.0, 333.3] {
            let was = life.look(lasted, &cx());
            let first = sleep(life.look(lasted, &cx()), 0.0);
            assert_eq!(first.x, was.x);
            assert_eq!(first.pose, was.pose);
            let asleep = sleep(was, LEAVING);
            assert!(asleep.pose.curl > 0.99 && asleep.pose.lids > 0.99);
            assert!(asleep.asleep.is_some());
        }
    }

    /// Frames of the stage, large and at the bar's own size, when
    /// KIREI_PREVIEW names a folder: the cat waking, at its acts, noticed,
    /// and falling asleep; in both kirei themes.
    #[test]
    fn stage_frames() {
        let Some(dir) = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from) else {
            return;
        };
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-stage"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        for theme in ["vapor-sunset", "strawberry-milk"] {
            let c = ctx.themes.get(theme).unwrap().colors.clone();
            let mut life = Life::new(2026);
            let mut n = 0;
            let shot = |text: &mut TextEngine, w: Watch, life: &mut Life, scale: u32, n: usize, name: &str| {
                let image = Offscreen::render(text, (146, 27), scale, |canvas| {
                    canvas.fill(Rect::new(0.0, 0.0, 146.0, 27.0), 0.0, c.surface);
                    let inner = Rect::new(5.0, 4.0, 136.0, 19.0);
                    let dry = inner.x + inner.w * dry_from(0.2, false);
                    beach(canvas, inner, inner, w.t, 99.0, &c, 0.2, false, None);
                    let sand = Rect::new(dry, inner.y, inner.right() - dry - 2.0, inner.h);
                    play(canvas, sand, inner, life, &w, &c);
                });
                image.save_png(dir.join(format!("cat-{theme}-{scale}x-{n:02}-{name}.png"))).unwrap();
            };
            let base = Watch { motion: true, ..Watch::default() };
            for (s, name) in [(0.4, "asleep"), (1.9, "yawn"), (2.8, "stretch")] {
                for scale in [1, 4] {
                    shot(&mut text, Watch { t: s, since: s, ..base }, &mut life, scale, n, name);
                }
                n += 1;
            }
            // Each act as it comes, at its telling moments.
            let (mut s, mut seen) = (WAKE, 0);
            let mut kinds = std::collections::HashMap::new();
            while n < 44 && s < 900.0 {
                life.look(s, &cx());
                let turn = life.now;
                s += 0.5;
                if turn.n == seen {
                    continue;
                }
                seen = turn.n;
                let name = format!("{:?}", turn.act).split([' ', '{']).next().unwrap_or("act").to_lowercase();
                let times = kinds.entry(name.clone()).or_insert(0);
                *times += 1;
                if *times > 2 {
                    continue;
                }
                let run = turn.length - 1.3;
                let moments = match turn.act {
                    Act::Hunt { .. } => vec![1.0, 2.2, 2.75, 4.0],
                    Act::Yarn { .. } => vec![0.55, 1.6, 2.65, 4.4],
                    Act::Wash => vec![1.2, 2.45],
                    Act::Dash { .. } => vec![0.25, 0.4 + run * 0.5, 0.4 + run + 0.1],
                    Act::Walk { .. } => vec![turn.length * 0.4],
                    _ => vec![1.2],
                };
                for m in moments {
                    let s = turn.start + m;
                    for scale in [1, 4] {
                        shot(&mut text, Watch { t: s, since: s, ..base }, &mut life, scale, n, &name);
                    }
                    n += 1;
                }
            }
            for (w, name) in [
                (Watch { t: 50.0, since: 50.0, pointer: Some(10.0), attention: 1.0, ..base }, "watching"),
                (Watch { t: 50.0, since: 50.0, held: Some(1.3), ..base }, "slow-blink"),
                (Watch { t: 50.0, since: 50.0, petted: Some(0.35), ..base }, "petted"),
                (Watch { t: 50.0, since: 50.0, leaving: Some((0.8, 50.0)), ..base }, "leaving-yawn"),
                (Watch { t: 50.0, since: 50.0, leaving: Some((2.6, 50.0)), ..base }, "leaving-asleep"),
                (Watch { motion: false, ..Watch::default() }, "still"),
            ] {
                for scale in [1, 4] {
                    shot(&mut text, w, &mut life, scale, n, name);
                }
                n += 1;
            }
        }
    }
}
