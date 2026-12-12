//! The turn from one theme to the next, as a page of a catalogue turns.
//!
//! The screen as it is pulls back from the glass and becomes a print held
//! up over a blurred wash of itself. It lifts away out of the top, tipping
//! back as it goes, while the next theme's own wallpaper rises from below,
//! lying back, and swings upright into the light with a little overshoot.
//! The wash scrolls up with them. Then the new print comes forward until it is the screen,
//! and the cover fades off the desktop, recoloured behind it. Going back
//! to the previous theme runs it the other way: down, from above.
//!
//! The cat turns it (`crate::cat`): it rides the old print down into view
//! sitting on its top edge, pounces onto the new one as it comes, and its
//! push is what sends the old one spinning away.
//!
//! The theme is set as soon as the screen is covered, so everything has
//! the whole turn to change out of sight.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use kirei_core::{
    Context, Easing, Rgba, Theme,
    wallpaper::{self, Chosen, Fit, WallConfig},
};
use kirei_ui::{Canvas, Cx, Event, Paint, Picture, Proxy, Role, Screen, Screens};

use crate::{
    cat::{self, LAND, LEAP},
    print::{self, Board, Lens, Look, Pose, Texture, V3},
};

/// When the theme is set: the screen is covered from the first frame.
const SET_AT: Duration = Duration::from_millis(90);
/// The whole turn.
pub const TURN: f32 = 2.7;

/// The phases, in seconds.
const PULL: (f32, f32) = (0.0, 0.5);
/// The new print comes into sight past the old one's edge, for the cat to
/// see coming.
const PEEK: (f32, f32) = (0.42, 0.95);
/// The old print, sent off by the cat's leap.
const LEAVE: (f32, f32) = (LEAP, LEAP + 0.52);
/// The new print, swinging into place in time to catch the cat.
const ARRIVE: (f32, f32) = (LEAP + 0.05, LAND + 0.1);
const SCROLL: (f32, f32) = (0.45, 1.5);
const PUSH: (f32, f32) = (1.76, 2.22);
const FADE: (f32, f32) = (2.22, 2.44);
/// How far clear of the old print's edge the new one waits, peeking, as a
/// share of the screen's height.
const CLEAR: f32 = 0.02;

#[derive(Debug)]
pub enum Message {
    Set,
    Done,
}

/// Which way the catalogue turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The next theme: the old leaves upwards, the new rises from below.
    Next,
    Back,
}

impl Way {
    fn sign(self) -> f32 {
        match self {
            Self::Next => 1.0,
            Self::Back => -1.0,
        }
    }

    /// Which way the cat jumps along the prints: right to the next theme,
    /// left back to the one before.
    fn side(self) -> f32 {
        self.sign()
    }
}

/// Which print the cat is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Old,
    New,
    Air,
}

/// The cat at one moment: on what, its feet on the screen, its unit in
/// pixels, the lean of what it stands on, and how it holds itself.
struct Puss {
    on: On,
    x: f32,
    y: f32,
    u: f32,
    lean: f32,
    pose: kirei_ui::cat::Pose,
}

/// A spot on a print's top edge, `along` its width from the middle: where
/// it is on the screen, the cat's unit there, and the edge's slope.
fn feet(stage: &Stage, pose: &Pose, along: f32) -> (f32, f32, f32, f32) {
    let (w, h) = (stage.board.width, stage.board.height);
    let at = |dx: f32| pose.place(V3::new(along * w + dx, -h, 0.0));
    let foot = at(0.0);
    let (x, y) = stage.lens.project(foot);
    let (a, b) = (stage.lens.project(at(-w * 0.04)), stage.lens.project(at(w * 0.04)));
    let u = cat::SIZE * stage.height * stage.lens.focal / foot.z.max(1.0);
    (x, y, u, (b.1 - a.1).atan2(b.0 - a.0))
}

/// What one screen needs, made the first time it is drawn.
#[derive(Debug)]
struct Set {
    name: Option<String>,
    size: (u32, u32),
    old: Texture,
    new: Texture,
    /// Opaque, the screen's size, in the canvas's byte order.
    old_wash: Picture,
    new_wash: Picture,
}

#[derive(Debug)]
pub struct Turn {
    from: Theme,
    to: Theme,
    way: Way,
    stills: Vec<kirei_ui::still::Still>,
    config: WallConfig,
    chosen: Chosen,
    sets: Vec<Set>,
    start: Option<Instant>,
}

impl Turn {
    pub fn new(ctx: &mut Context, to: Theme, way: Way) -> Self {
        let config: WallConfig = ctx.section("wall");
        Self {
            from: ctx.theme.clone(),
            to,
            way,
            stills: Vec::new(),
            chosen: Chosen::load(&ctx.paths),
            config,
            sets: Vec::new(),
            start: None,
        }
    }

    /// Take what the screens show now: the print the old theme leaves as.
    pub fn freeze(&mut self) {
        self.stills = kirei_ui::still::stills();
    }

    /// `theme`'s wallpaper on a screen `size` pixels, or its colour.
    fn wallpaper(&self, theme: &Theme, size: (u32, u32)) -> Picture {
        let base = theme.colors.base;
        wallpaper::resolve(&self.config, &self.chosen, &theme.id)
            .and_then(|(path, _)| open(&path))
            .map_or_else(
                || Picture::solid(size.0, size.1, base),
                |picture| picture.fitted(size.0, size.1, self.config.fit, base),
            )
    }

    fn prepare(&self, name: Option<String>, size: (u32, u32), bgra: bool) -> Set {
        let still = self
            .stills
            .iter()
            .find(|still| still.name.is_some() && still.name == name)
            .or(self.stills.first())
            .filter(|still| (still.width, still.height) == size)
            .and_then(|still| Picture::from_rgba(still.width, still.height, still.rgba.clone()));
        let old = still.unwrap_or_else(|| self.wallpaper(&self.from, size));
        let new = self.wallpaper(&self.to, size);
        let texture = |picture: &Picture| {
            let (w, h) = picture.size();
            Texture::new(w, h, picture.rgba().to_vec())
        };
        let mut old_wash = wash(&old, self.from.colors.base, size);
        let mut new_wash = wash(&new, self.to.colors.base, size);
        if bgra {
            old_wash.swap_red_blue();
            new_wash.swap_red_blue();
        }
        Set {
            name,
            size,
            old: texture(&old),
            new: texture(&new),
            old_wash,
            new_wash,
        }
    }
}

fn open(path: &Path) -> Option<Picture> {
    match Picture::open(path) {
        Ok(picture) => Some(picture),
        Err(err) => {
            eprintln!("kirei-splash: {err}");
            None
        }
    }
}

/// A picture made into a wash: tiny, blurred, quietened towards `base`,
/// brought back up to `size`, darker towards the corners, with a little
/// grain so it doesn't band.
fn wash(picture: &Picture, base: Rgba, size: (u32, u32)) -> Picture {
    let (w, h) = size;
    let mut small = picture.fitted((w / 24).max(4), (h / 24).max(4), Fit::Cover, base);
    blur(&mut small, 2);
    blur(&mut small, 2);
    let small = small.tinted(base, 0.3);
    let mut out = small.fitted(w, h, Fit::Cover, base);
    vignette(&mut out, base);
    out
}

/// A box blur `radius` pixels each way, across and then down.
fn blur(picture: &mut Picture, radius: usize) {
    let (w, h) = picture.size();
    let (w, h) = (w as usize, h as usize);
    let rgba = picture.rgba_mut();
    let mut line = vec![0u32; w.max(h) * 3];
    for pass in 0..2 {
        let (len, lines) = if pass == 0 { (w, h) } else { (h, w) };
        for l in 0..lines {
            let at = |i: usize| if pass == 0 { (l * w + i) * 4 } else { (i * w + l) * 4 };
            for i in 0..len {
                for c in 0..3 {
                    line[i * 3 + c] = u32::from(rgba[at(i) + c]);
                }
            }
            for i in 0..len {
                let (lo, hi) = (i.saturating_sub(radius), (i + radius).min(len - 1));
                for c in 0..3 {
                    let sum: u32 = (lo..=hi).map(|j| line[j * 3 + c]).sum();
                    rgba[at(i) + c] = (sum / (hi - lo + 1) as u32) as u8;
                }
            }
        }
    }
}

fn vignette(picture: &mut Picture, base: Rgba) {
    let (w, h) = picture.size();
    let deep = [base.r, base.g, base.b].map(|c| f32::from(c) * 0.55);
    let rgba = picture.rgba_mut();
    let mut seed = 0x1234_5678u32;
    for y in 0..h {
        let fy = y as f32 / h as f32 - 0.5;
        for x in 0..w {
            let fx = x as f32 / w as f32 - 0.5;
            let r = (fx * fx * 1.4 + fy * fy * 1.9).sqrt();
            let dark = ((r - 0.22) / 0.6).clamp(0.0, 1.0);
            let dark = dark * dark * 0.6;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let grain = (seed % 7) as f32 - 3.0;
            let at = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let v = f32::from(rgba[at + c]);
                rgba[at + c] = (v + (deep[c] - v) * dark + grain).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// How far through the span `(from, to)` the moment `t` is, 0 to 1.
fn span(t: f32, (from, to): (f32, f32)) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// A swing that overshoots once and settles: 0 at the start, 1 at the end.
fn swing(k: f32) -> f32 {
    if k >= 1.0 {
        return 1.0;
    }
    // A damped spring, scaled to land exactly on 1 at k = 1.
    let raw = |k: f32| 1.0 - (-5.5 * k).exp() * (8.0 * k).cos();
    raw(k) / raw(1.0)
}

/// The camera, and the print's size, for one screen.
struct Stage {
    lens: Lens,
    board: Board,
    height: f32,
}

impl Stage {
    fn new(width: f32, height: f32) -> Self {
        let tall = height * 0.54;
        let mut lens = Lens::new(width, height);
        // Closer than the picker's camera: the turn wants depth.
        lens.focal = height * 1.15;
        Self {
            lens,
            board: Board {
                width: tall * width / height,
                height: tall,
                thickness: tall * 0.045,
            },
            height,
        }
    }

    /// Filling the screen exactly, as the desktop it is.
    fn filling(&self) -> Pose {
        let depth = self.lens.focal * self.board.height / self.height;
        Pose {
            at: V3::new(0.0, self.board.height / 2.0, depth),
            alpha: 1.0,
            ..Pose::default()
        }
    }

    /// Held up in the light, turned a little to show its edge.
    fn held(&self, t: f32) -> Pose {
        let h = self.board.height;
        Pose {
            at: V3::new(0.0, h / 2.0 + self.height * 0.045 + h * 0.008 * (t * 2.2).sin(), self.lens.focal),
            yaw: -0.34 + 0.03 * (t * 1.7).sin(),
            pitch: 0.1,
            roll: -0.015,
            alpha: 1.0,
            mat: 0.032,
            ..Pose::default()
        }
    }

    /// `depth` world units at the print's distance that cover the screen.
    fn screenful(&self, z: f32) -> f32 {
        self.height * z / self.lens.focal
    }
}

fn ease(easing: Easing, t: f32) -> f32 {
    easing.apply(t)
}

impl Turn {
    /// The old print at `t`.
    fn old_pose(&self, stage: &Stage, t: f32) -> Pose {
        let pull = ease(Easing::InOutCubic, span(t, PULL));
        let mut pose = stage.filling().lerp(&stage.held(t), pull);
        // Lifted out of the top (or dropped out of the bottom), tipping
        // back and turning as it goes, faster and faster: on its way at
        // once, kicked off.
        let leave = span(t, LEAVE);
        let k = ease(Easing::InCubic, span(t, (LEAVE.0 + 0.1, LEAVE.1)));
        let dir = self.way.sign();
        pose.at.y -= dir * k * stage.screenful(pose.at.z) * 1.25;
        pose.pitch -= dir * 0.55 * ease(Easing::InOutSine, leave);
        pose.yaw += 0.25 * ease(Easing::InOutSine, leave);
        pose.at.z += k * stage.board.height * 0.3;
        // The cat's push: knocked back, away the other way from its leap,
        // and set spinning, all at once.
        let side = self.way.side();
        let shove = 1.0 - (1.0 - leave).powi(3);
        pose.at.z += shove * stage.board.height * 0.45;
        pose.at.x -= side * shove * stage.board.width * 0.2;
        pose.roll -= side * (0.12 * shove + 0.3 * leave * leave);
        pose.alpha = if leave >= 1.0 { 0.0 } else { 1.0 };
        pose
    }

    /// The new print at `t`, and how far it has gone flat (becoming the
    /// screen).
    fn new_pose(&self, stage: &Stage, t: f32) -> (Pose, f32) {
        self.new_pose_peeking(stage, t, self.peeking(stage))
    }

    /// How far past the old print the new one waits, in screenfuls: as close
    /// as it can be, for the cat to see it coming, while still clear of the
    /// old one's edge when they change places at the leap. How far that is
    /// depends on the screen's shape, so it is found by halving.
    fn peeking(&self, stage: &Stage) -> f32 {
        let edges = |pose: &Pose| {
            print::outline(&stage.lens, &stage.board, pose).map(|points| {
                let ys = points.map(|p| p.1);
                (ys.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MIN, f32::max))
            })
        };
        let Some(old) = edges(&self.old_pose(stage, LEAP)) else {
            return 1.0;
        };
        let clear = |away: f32| {
            edges(&self.new_pose_peeking(stage, LEAP, away).0).is_none_or(|new| match self.way {
                Way::Next => new.0 - old.1 >= CLEAR * stage.height,
                Way::Back => old.0 - new.1 >= CLEAR * stage.height,
            })
        };
        let (mut near, mut far) = (0.2f32, 1.2f32);
        for _ in 0..14 {
            let mid = (near + far) / 2.0;
            if clear(mid) {
                far = mid;
            } else {
                near = mid;
            }
        }
        far
    }

    fn new_pose_peeking(&self, stage: &Stage, t: f32, peeking: f32) -> (Pose, f32) {
        let held = stage.held(t);
        let arrive = span(t, ARRIVE);
        let dir = self.way.sign();
        // Into sight past the old print's edge, lying back; then, once the
        // cat is off, up into place, swinging upright as it comes.
        let peek = ease(Easing::OutCubic, span(t, PEEK));
        let rise = ease(Easing::OutCubic, arrive);
        let turn = swing(arrive);
        let mut pose = held;
        let away = (1.2 + (peeking - 1.2) * peek) * (1.0 - rise);
        pose.at.y += dir * away * stage.screenful(held.at.z);
        pose.at.z += (1.0 - rise) * stage.board.height * 0.5;
        pose.pitch += -dir * 1.25 * (1.0 - turn);
        pose.yaw += 0.42 * (1.0 - turn);
        pose.roll += dir * 0.08 * (1.0 - turn);
        // The cat landing on it: pressed down and rocked the way it was
        // going, springing back.
        let landed = t - LAND;
        if landed > 0.0 {
            let give = (-landed * 7.0).exp() * (landed * 18.0).sin();
            pose.at.y += give * stage.board.height * 0.035;
            pose.roll += self.way.side() * give * 0.035;
        }
        pose.alpha = if peek > 0.0 { 1.0 } else { 0.0 };
        // Then forward until it is the screen.
        let push = ease(Easing::InOutCubic, span(t, PUSH));
        (pose.lerp(&stage.filling(), push), push)
    }

    fn look(&self) -> Look {
        let f = |c: Rgba| [f32::from(c.r) / 255.0, f32::from(c.g) / 255.0, f32::from(c.b) / 255.0];
        Look {
            paper: [0.95, 0.93, 0.89],
            core: [0.62, 0.6, 0.57],
            sheen: f(Rgba::rgb(255, 250, 242).mix(self.to.colors.iris, 0.12)),
            blank: f(self.to.colors.base),
        }
    }

    /// Where the cat is at `t`: on the old print until it leaps, then in
    /// the air, then on the new one.
    fn puss(&self, stage: &Stage, t: f32) -> Puss {
        let side = self.way.side();
        let pose = cat::pose(t, self.way.sign());
        let on_old = |t: f32| feet(stage, &self.old_pose(stage, t), cat::ON_OLD * side);
        let on_new = |t: f32| feet(stage, &self.new_pose(stage, t).0, cat::ON_NEW * side);
        let (on, (x, y, u, lean)) = if t < LEAP {
            (On::Old, on_old(t))
        } else if t >= LAND {
            (On::New, on_new(t))
        } else {
            // A leap from where it pushed off to where it will land:
            // across at an even speed, up and down as a thrown thing goes,
            // its nose following its flight.
            let ((ax, ay, au, al), (bx, by, bu, bl)) = (on_old(LEAP), on_new(LAND));
            let s = span(t, (LEAP, LAND));
            let apex = stage.height * match self.way {
                Way::Next => 0.09,
                Way::Back => 0.15,
            };
            let x = ax + (bx - ax) * s;
            let y = ay + (by - ay) * s - 4.0 * apex * s * (1.0 - s);
            let (vx, vy) = (bx - ax, by - ay - 4.0 * apex * (1.0 - 2.0 * s));
            let flight = side * vy.atan2(vx.abs()) * 0.5;
            let ground = al + (bl - al) * s;
            let free = ease(Easing::InOutSine, (s / 0.3).min((1.0 - s) / 0.25).clamp(0.0, 1.0));
            (On::Air, (x, y, au + (bu - au) * s, ground + (flight - ground) * free))
        };
        Puss { on, x, y, u, lean, pose }
    }

    /// Draw the turn `t` seconds in, on a screen called `name`.
    pub fn frame(&mut self, canvas: &mut Canvas<'_>, name: Option<&str>, t: f32) {
        let (width, height, bgra) = {
            let raw = canvas.raw();
            (raw.width, raw.height, raw.bgra)
        };
        let size = (width, height);
        let at = match self.sets.iter().position(|set| set.size == size && set.name.as_deref() == name) {
            Some(at) => at,
            None => {
                let set = self.prepare(name.map(str::to_owned), size, bgra);
                self.sets.push(set);
                self.sets.len() - 1
            }
        };
        let stage = Stage::new(width as f32, height as f32);
        let fade = 1.0 - ease(Easing::OutCubic, span(t, FADE));
        let old = self.old_pose(&stage, t);
        let (new, flat_new) = self.new_pose(&stage, t);
        let flat_old = 1.0 - ease(Easing::InOutCubic, span(t, PULL));
        let look = self.look();
        let puss = self.puss(&stage, t);
        let coat = kirei_ui::cat::Coat::of(&self.from.colors);
        let set = &self.sets[at];
        // The washes, scrolling with the prints.
        let scroll = ease(Easing::InOutCubic, span(t, SCROLL));
        paint_washes(&mut canvas.raw(), &set.old_wash, &set.new_wash, scroll, self.way, fade);
        // Back to front: the new print waits behind the old until the cat
        // knocks the old one back, then comes in front of it. They swap
        // while apart on the screen, so neither cuts across the other.
        let mut prints = [(new, &set.new, flat_new, On::New), (old, &set.old, flat_old, On::Old)];
        if t >= LEAP {
            prints.reverse();
        }
        // Not faded with the cover: once the print is the screen, the cat
        // is on top of it, only its tail hanging down over the desktop
        // until it gets up and goes.
        let cat = |canvas: &mut Canvas<'_>| {
            // Its ink round its paws stands on the edge, rather than over it.
            let mut pose = puss.pose;
            pose.lift += puss.u * 0.4;
            if puss.y > -puss.u * 0.5 {
                kirei_ui::cat::cat_leaning(canvas, puss.x, puss.y, puss.u, self.way.side(), puss.lean, t, coat, pose);
            }
        };
        for (mut pose, texture, flat, on) in prints {
            pose.alpha *= fade;
            if pose.alpha > 0.003 {
                let mut raw = canvas.raw();
                if flat < 0.95 {
                    print::shadow(&mut raw, &stage.lens, &stage.board, &pose, 0.5 * (1.0 - flat));
                }
                print::draw(&mut raw, &stage.lens, &stage.board, &pose, Some(texture), &look, flat);
            }
            if puss.on == on {
                cat(canvas);
            }
        }
        if puss.on == On::Air {
            cat(canvas);
        }
    }
}

/// The old wash and the new, one above the other, scrolled `k` of the way
/// from the one to the other.
fn paint_washes(raw: &mut kirei_ui::Raw<'_>, old: &Picture, new: &Picture, k: f32, way: Way, opacity: f32) {
    let (w, h) = (raw.width as usize, raw.height as usize);
    if old.size() != (raw.width, raw.height) || new.size() != (raw.width, raw.height) {
        return;
    }
    let stride = w * 4;
    let level = (opacity.clamp(0.0, 1.0) * 256.0) as u32;
    // The two stand one above the other on a strip twice the screen's
    // height, joined by a soft band rather than a hard edge.
    let soft = h as f32 * 0.14;
    let travel = k * h as f32;
    for y in 0..h {
        // Where this row is on the strip, measured down from the old's top
        // (next) or up from its foot (back).
        let p = match way {
            Way::Next => y as f32 + travel,
            Way::Back => (h - 1 - y) as f32 + travel,
        };
        let m = ((p - (h as f32 - soft / 2.0)) / soft).clamp(0.0, 1.0);
        let m = m * m * (3.0 - 2.0 * m);
        let row_of = |q: f32| (q.round().max(0.0) as usize).min(h - 1);
        let (old_row, new_row) = match way {
            Way::Next => (row_of(p), row_of(p - h as f32)),
            Way::Back => (row_of(h as f32 - 1.0 - p), row_of(2.0 * h as f32 - 1.0 - p)),
        };
        let to = &mut raw.pixels[y * stride..(y + 1) * stride];
        let old_line = &old.rgba()[old_row * stride..(old_row + 1) * stride];
        let new_line = &new.rgba()[new_row * stride..(new_row + 1) * stride];
        if m <= 0.0 || m >= 1.0 {
            let from = if m <= 0.0 { old_line } else { new_line };
            if level >= 256 {
                to.copy_from_slice(from);
            } else {
                for (d, s) in to.iter_mut().zip(from) {
                    *d = ((u32::from(*s) * level) >> 8) as u8;
                }
            }
            continue;
        }
        let mix = (m * 256.0) as u32;
        for ((d, a), b) in to.iter_mut().zip(old_line).zip(new_line) {
            let v = (u32::from(*a) * (256 - mix) + u32::from(*b) * mix) >> 8;
            *d = ((v * level) >> 8) as u8;
        }
    }
}

impl Screens for Turn {
    type Message = Message;

    fn role(&self) -> Role {
        Role::Splash {
            namespace: "kirei-splash".to_owned(),
        }
    }

    fn start(&mut self, proxy: Proxy<Message>, cx: &mut Cx<'_>) {
        self.start = Some(Instant::now());
        let id = self.to.id.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SET_AT);
            proxy.send(Message::Set);
            std::thread::sleep(Duration::from_secs_f32(TURN) - SET_AT + Duration::from_millis(30));
            proxy.send(Message::Done);
            let _ = id;
        });
        cx.redraw();
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Set) => {
                let id = self.to.id.clone();
                std::thread::spawn(move || crate::set_theme(&id));
            }
            Event::Message(Message::Done) => cx.exit(),
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, screen: &Screen, now: Instant) -> Paint {
        let start = *self.start.get_or_insert(now);
        let t = now.saturating_duration_since(start).as_secs_f32();
        canvas.clear(Rgba::new(0, 0, 0, 0));
        self.frame(canvas, screen.name.as_deref(), t);
        if t < TURN { Paint::Animating } else { Paint::Idle }
    }
}

#[cfg(test)]
mod tests {
    use kirei_core::Paths;
    use kirei_ui::{Offscreen, TextEngine};

    use super::*;

    /// How long the first frame (which makes everything ready) and the
    /// rest take on a 1920 × 1080 screen.
    /// `cargo test --release -p kirei-splash turn_time -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, not a check"]
    fn turn_time() {
        let mut ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-turn"));
        let to = ctx.themes.get("strawberry-milk").unwrap().clone();
        let (w, h) = (1920u32, 1080u32);
        let still = kirei_ui::still::Still { name: None, width: w, height: h, rgba: [40, 30, 60, 255].repeat((w * h) as usize) };
        let mut turn = Turn::new(&mut ctx, to, Way::Next);
        turn.stills = vec![still];
        let mut text = TextEngine::new(&ctx.config.appearance);
        let began = Instant::now();
        let _ = Offscreen::render(&mut text, (w, h), 1, |canvas| turn.frame(canvas, None, 0.0));
        eprintln!("first frame: {:?}", began.elapsed());
        let mut worst = Duration::ZERO;
        for i in 0..(TURN * 60.0) as usize {
            let began = Instant::now();
            let _ = Offscreen::render(&mut text, (w, h), 1, |canvas| turn.frame(canvas, None, i as f32 / 60.0));
            let took = began.elapsed();
            if i % 6 == 0 {
                eprintln!("{:.2}s: {took:?}", i as f32 / 60.0);
            }
            worst = worst.max(took);
        }
        eprintln!("worst frame after: {worst:?}");
    }

    /// With `KIREI_PREVIEW=<dir>`, the whole turn at 30 frames a second on
    /// a 1920 × 1080 screen, both ways, over a pretend desktop on the old
    /// theme's wallpaper (`KIREI_TURN_WALLS`, as for `frames`).
    /// `cargo test --release -p kirei-splash reel -- --nocapture`
    #[test]
    fn reel() {
        let Some(out) = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from) else {
            return;
        };
        let mut ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-turn"));
        if let Ok(home) = std::env::var("KIREI_TURN_WALLS") {
            let wall = |id: &str| format!("{home}/{id}.png");
            ctx.config = kirei_core::Config::parse(
                &format!("[wall]\n[wall.themes]\nvapor-sunset = \"{}\"\nstrawberry-milk = \"{}\"\n", wall("vapor-sunset"), wall("strawberry-milk")),
                "test",
            )
            .unwrap();
        }
        let (w, h) = (1920u32, 1080u32);
        let only = std::env::var("KIREI_REEL_WAY").ok();
        let mut text = TextEngine::new(&ctx.config.appearance);
        std::fs::create_dir_all(&out).unwrap();
        for way in [Way::Next, Way::Back] {
            if only.as_deref().is_some_and(|only| only != format!("{way:?}")) {
                continue;
            }
            let (from, to) = match way {
                Way::Next => ("vapor-sunset", "strawberry-milk"),
                Way::Back => ("strawberry-milk", "vapor-sunset"),
            };
            ctx.theme = ctx.themes.get(from).unwrap().clone();
            let to = ctx.themes.get(to).unwrap().clone();
            let mut turn = Turn::new(&mut ctx, to, way);
            // The old theme's desktop: its wallpaper, two windows, the bar.
            let c = ctx.theme.colors.clone();
            let mut desk = turn.wallpaper(&ctx.theme, (w, h));
            let rgba = desk.rgba_mut();
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let bar = y > 6 && y < 40 && x > 10 && x < w - 10;
                    let window = (x > 40 && x < 1100 && y > 70 && y < 1040) || (x > 1140 && x < 1880 && y > 70 && y < 600);
                    let inked = (x > 37 && x < 1103 && y > 67 && y < 1043) || (x > 1137 && x < 1883 && y > 67 && y < 603);
                    let paint = if bar || window { Some(c.surface) } else if inked { Some(kirei_core::look::ink()) } else { None };
                    if let Some(p) = paint {
                        rgba[i..i + 4].copy_from_slice(&[p.r, p.g, p.b, 255]);
                    }
                }
            }
            turn.stills = vec![kirei_ui::still::Still { name: None, width: w, height: h, rgba: desk.rgba().to_vec() }];
            let frames = (TURN * 30.0).ceil() as u32;
            for n in 0..=frames {
                let t = n as f32 / 30.0;
                let image = Offscreen::render(&mut text, (w, h), 1, |canvas| turn.frame(canvas, None, t));
                image.save_png(out.join(format!("reel-{way:?}-{n:03}.png"))).unwrap();
                // And the cat close, at the size it is on the screen.
                let puss = turn.puss(&Stage::new(w as f32, h as f32), t);
                let (cw, ch) = (300i32, 220i32);
                let (x0, y0) = (puss.x as i32 - cw / 2, puss.y as i32 - ch * 3 / 5);
                let mut ppm = format!("P6 {cw} {ch} 255\n").into_bytes();
                for y in y0..y0 + ch {
                    for x in x0..x0 + cw {
                        let p = if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 { image.pixel(x as u32, y as u32) } else { [0, 0, 0, 255] };
                        let a = u32::from(p[3]).max(1);
                        ppm.extend([p[0], p[1], p[2]].map(|c| (u32::from(c) * 255 / a).min(255) as u8));
                    }
                }
                std::fs::write(out.join(format!("close-{way:?}-{n:03}.ppm")), ppm).unwrap();
            }
        }
    }

    /// When the prints change places, in front and behind, at the cat's
    /// leap, they are apart on the screen: the new one, peeking, clear of
    /// the old one's edge.
    #[test]
    fn the_prints_swap_while_apart() {
        let mut ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-turn"));
        let to = ctx.themes.get("strawberry-milk").unwrap().clone();
        for (w, h) in [(1920.0f32, 1080.0f32), (2560.0, 1440.0), (1280.0, 1024.0), (3440.0, 1440.0)] {
            let stage = Stage::new(w, h);
            for way in [Way::Next, Way::Back] {
                let turn = Turn::new(&mut ctx, to.clone(), way);
                let ys = |pose: &Pose| {
                    let points = print::outline(&stage.lens, &stage.board, pose).unwrap();
                    let ys = points.map(|p| p.1);
                    (ys.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MIN, f32::max))
                };
                for t in [LEAP - 0.02, LEAP, LEAP + 0.02] {
                    let (old, new) = (ys(&turn.old_pose(&stage, t)), ys(&turn.new_pose(&stage, t).0));
                    let gap = match way {
                        Way::Next => new.0 - old.1,
                        Way::Back => old.0 - new.1,
                    };
                    assert!(gap > 2.0, "{way:?} at {t} on {w}×{h}: the prints overlap by {}", -gap);
                }
            }
        }
    }

    /// Frames of the turn, both ways; with `KIREI_PREVIEW=<dir>` written
    /// there. Covered all the way, clear at the end.
    #[test]
    fn frames() {
        let walls = std::env::var("KIREI_TURN_CONFIG").ok();
        let paths = match &walls {
            Some(dir) => Paths::rooted(dir),
            None => Paths::rooted("/nonexistent/kirei-turn"),
        };
        let mut ctx = Context::load_from(paths);
        if let Ok(home) = std::env::var("KIREI_TURN_WALLS") {
            let wall = |id: &str| format!("{home}/{id}.png");
            ctx.config = kirei_core::Config::parse(
                &format!("[wall]\n[wall.themes]\nvapor-sunset = \"{}\"\nstrawberry-milk = \"{}\"\n", wall("vapor-sunset"), wall("strawberry-milk")),
                "test",
            )
            .unwrap();
        }
        let to = ctx.themes.get("strawberry-milk").unwrap().clone();
        let (w, h) = (1280u32, 720u32);
        // A pretend desktop: the old theme's colours, a few windows.
        let base = ctx.theme.colors.base;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let window = (x > 80 && x < 620 && y > 60 && y < 660) || (x > 660 && x < 1200 && y > 60 && y < 340);
                let c = if window { ctx.theme.colors.surface } else { base.mix(ctx.theme.colors.iris, y as f32 / h as f32 * 0.5) };
                rgba[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, 255]);
            }
        }
        let still = kirei_ui::still::Still { name: None, width: w, height: h, rgba };
        let out = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        let mut text = TextEngine::new(&ctx.config.appearance);
        for way in [Way::Next, Way::Back] {
            let mut turn = Turn::new(&mut ctx, to.clone(), way);
            turn.stills = vec![still.clone()];
            for (n, ms) in [0u32, 200, 400, 600, 800, 950, 1050, 1200, 1350, 1500, 1700, 1900, 2100, 2300, 2500, 2700].into_iter().enumerate() {
                let image = Offscreen::render(&mut text, (w, h), 1, |canvas| {
                    turn.frame(canvas, None, ms as f32 / 1000.0);
                });
                if ms < 2200 {
                    assert_eq!(image.pixel(3, 3)[3], 255, "covered at {ms}");
                    assert_eq!(image.pixel(w - 3, h - 3)[3], 255, "covered at {ms}");
                }
                if ms == 2700 {
                    assert!(image.pixel(w / 2, h / 2)[3] < 8, "gone at the end");
                }
                if let Some(out) = &out {
                    std::fs::create_dir_all(out).unwrap();
                    image.save_png(out.join(format!("turn-{way:?}-{n:02}.png"))).unwrap();
                }
            }
        }
    }
}
