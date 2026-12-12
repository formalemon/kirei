//! kirei's cat: a chibi cat in ink, wherever it turns up — on the bar's
//! stage while the machine is kept awake, and rolling a new theme down the
//! screen. It is a few joints (hip, chest, head, four paws and a tail), so
//! the one drawing can stand, walk, gallop, sit, loaf, stretch, wash,
//! stalk, leap and curl up asleep, each pose melting into the next. And it
//! is inked as one sticker: a single outline round the whole cat, not one
//! round each part, which at the bar's size is what keeps it a cat rather
//! than a heap of beads.

use std::f32::consts::{PI, TAU};

use kirei_core::{Palette, Rgba};

use crate::{Canvas, Shape};

/// A point in the cat's own units: x toward where it faces, y down, its
/// feet at the origin.
type P = (f32, f32);

fn lerp(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}

fn mixp(a: P, b: P, f: f32) -> P {
    (lerp(a.0, b.0, f), lerp(a.1, b.1, f))
}

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}

fn scale(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}

/// `p` turned `a` radians about the origin.
fn spin((x, y): P, a: f32) -> P {
    let (s, c) = a.sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// The gentlest S from 0 to 1.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

macro_rules! pose {
    ($($(#[doc = $doc:literal])+ $name:ident,)+) => {
        /// How a cat holds itself. Every part of it is a number, so any two
        /// poses mix, and one thing the cat does melts into the next. All
        /// nought is a cat standing, looking ahead, eyes open, tail easy.
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct Pose {
            $($(#[doc = $doc])+ pub $name: f32,)+
        }

        impl Pose {
            /// Part way, `f`, from this pose to `other`.
            pub fn mix(self, other: Self, f: f32) -> Self {
                Self { $($name: lerp(self.$name, other.$name, f),)+ }
            }
        }
    };
}

pose! {
    /// Up off the ground, in pixels.
    lift,
    /// Low at the front, rump up, stalking (`0..=1`).
    crouch,
    /// The near front paw out, batting (`0..=1`).
    paw,
    /// Where the legs are in their stride, in radians: once round a stride.
    step,
    /// How far the legs swing as they go (`0..=1`); nothing, standing.
    stride,
    /// Walking (0) to galloping (1).
    gallop,
    /// A big yawn: mouth wide, eyes screwed shut (`0..=1`).
    yawn,
    /// Sitting up on its haunches (`0..=1`).
    sit,
    /// Lying with its paws tucked under: a loaf (`0..=1`).
    loaf,
    /// Curled up asleep, tail round its nose (`0..=1`, with `loaf`).
    curl,
    /// The stretch: chest to the ground, rump up, front paws far out.
    bow,
    /// Flying: front paws reaching, back legs trailing (`0..=1`).
    leap,
    /// The near front paw up at its mouth, washing (`0..=1`).
    lick,
    /// That paw drawn up over its face (`0..=1`).
    wipe,
    /// Where its face is turned: 0 ahead, 1 out at you, 2 back over its
    /// shoulder.
    turn,
    /// The head tipped, in radians: chin down (+) or up (−).
    nod,
    /// The head tilted, curious, in radians.
    tilt,
    /// Eyelids: open (0) to shut (1).
    lids,
    /// Eyes squeezed into happy arcs (`0..=1`).
    happy,
    /// The tongue out (`0..=1`).
    tongue,
    /// The tail held low (−1), easy (0), or high with its tip hooked (1).
    tail,
    /// The tail swishing.
    lash,
    /// The tail hanging down over the edge it sits on, swaying (`0..=1`).
    hang,
    /// Ears flat (−1), easy (0) or pricked (1).
    ears,
    /// The near ear flicking (`0..=1`).
    twitch,
    /// Squashed flat (+), landing, or stretched tall (−), taking off.
    squash,
    /// The rump swinging side to side before a pounce, in the cat's units.
    wiggle,
}

/// What a cat wears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    pub fur: Rgba,
    pub ink: Rgba,
    /// Its cheeks, the insides of its ears, its nose.
    pub blush: Rgba,
}

impl Coat {
    /// The cat for `colors`: ginger on a dark theme's sand; white on a
    /// light theme's, where ginger would vanish.
    pub fn of(colors: &Palette) -> Self {
        let fur = if colors.base.luminance() < colors.text.luminance() {
            colors.gold
        } else {
            Rgba::rgb(255, 255, 255)
        };
        Self {
            fur,
            ink: kirei_core::look::ink(),
            blush: Rgba::rgb(255, 140, 170),
        }
    }
}

/// How thick a leg is: half of it.
const LEG: f32 = 0.47;
/// A paw's centre, standing on the ground.
const G: f32 = -LEG;
/// The head: a wide, soft oval — the cute part.
const HEAD: (f32, f32) = (2.75, 2.45);
/// The body: half as thick as it is.
const BODY: f32 = 1.45;
/// How many beads make the tail.
const BEADS: usize = 13;

/// Where a cat's joints are in one of its poses. Paws in order: back far,
/// front far, back near, front near.
#[derive(Clone, Copy)]
struct Frame {
    hip: P,
    chest: P,
    head: P,
    nod: f32,
    paws: [P; 4],
}

impl Frame {
    fn mix(self, other: &Self, f: f32) -> Self {
        Self {
            hip: mixp(self.hip, other.hip, f),
            chest: mixp(self.chest, other.chest, f),
            head: mixp(self.head, other.head, f),
            nod: lerp(self.nod, other.nod, f),
            paws: std::array::from_fn(|i| mixp(self.paws[i], other.paws[i], f)),
        }
    }
}

const STAND: Frame = Frame {
    hip: (-1.6, -2.45),
    chest: (1.2, -2.55),
    head: (2.65, -4.75),
    nod: 0.0,
    paws: [(-1.95, G), (0.85, G), (-1.25, G), (1.5, G)],
};
const SIT: Frame = Frame {
    hip: (-1.05, -1.5),
    chest: (0.5, -3.1),
    head: (1.45, -5.2),
    nod: 0.0,
    paws: [(-0.35, G), (0.5, G), (0.2, G), (1.05, G)],
};
const LOAF: Frame = Frame {
    hip: (-1.5, -1.45),
    chest: (1.2, -1.5),
    head: (2.35, -3.4),
    nod: 0.05,
    paws: [(-1.45, -0.6), (1.55, G), (-0.95, -0.6), (2.0, G)],
};
const CURL: Frame = Frame {
    hip: (-0.95, -1.4),
    chest: (0.8, -1.4),
    head: (1.45, -2.45),
    nod: 0.4,
    paws: [(-0.9, -0.7), (0.9, -0.6), (-0.6, -0.7), (1.2, -0.6)],
};
const BOW: Frame = Frame {
    hip: (-1.75, -3.45),
    chest: (1.3, -1.6),
    head: (2.85, -3.15),
    nod: -0.1,
    paws: [(-2.0, G), (2.55, G), (-1.4, G), (3.25, G)],
};
const CROUCH: Frame = Frame {
    hip: (-1.5, -2.1),
    chest: (1.15, -1.55),
    head: (2.6, -3.2),
    nod: 0.0,
    paws: [(-1.45, G), (0.9, G), (-0.9, G), (1.45, G)],
};
const LEAP: Frame = Frame {
    hip: (-1.9, -2.75),
    chest: (1.6, -3.0),
    head: (3.15, -4.7),
    nod: -0.05,
    paws: [(-3.8, -1.4), (3.0, -2.1), (-3.4, -1.0), (3.6, -2.5)],
};

/// The cat worked out for one pose: where every part of it is.
struct Rig {
    hip: P,
    chest: P,
    head: P,
    /// The head turned, in radians.
    rot: f32,
    /// Where the face is turned: 1 ahead, 0 at you, −1 behind.
    face: f32,
    tops: [P; 4],
    paws: [P; 4],
    /// How much of a sitting haunch shows.
    haunch: f32,
    ears: [[P; 3]; 2],
    tail: [P; BEADS],
    /// The tail is wrapped round in front of the cat, not behind it.
    wrapped: bool,
}

impl Rig {
    fn new(pose: &Pose, t: f32) -> Self {
        let mut f = STAND;
        for (frame, w) in [
            (&SIT, pose.sit),
            (&LOAF, pose.loaf),
            (&CURL, pose.curl),
            (&BOW, pose.bow),
            (&CROUCH, pose.crouch),
            (&LEAP, pose.leap),
        ] {
            if w > 0.0 {
                f = f.mix(frame, w.min(1.0));
            }
        }
        let (mut hip, mut chest, mut head, mut paws) = (f.hip, f.chest, f.head, f.paws);
        hip.0 += pose.wiggle;
        // Stepping: each paw slides back along the ground, then swings
        // forward through the air. A walk puts them down one at a time,
        // round the body; a gallop, front pair and back pair together.
        if pose.stride > 0.0 {
            const WALK: [f32; 4] = [0.5, 0.75, 0.0, 0.25];
            const GALLOP: [f32; 4] = [0.08, 0.55, 0.0, 0.45];
            let reach = lerp(0.55, 1.05, pose.gallop) * pose.stride;
            for (i, paw) in paws.iter_mut().enumerate() {
                let p = (pose.step / TAU + lerp(WALK[i], GALLOP[i], pose.gallop)).rem_euclid(1.0);
                let (dx, up) = if p < 0.6 {
                    (reach * (1.0 - 2.0 * p / 0.6), 0.0)
                } else {
                    let q = (p - 0.6) / 0.4;
                    (reach * (2.0 * smooth(q) - 1.0), (q * PI).sin() * lerp(0.6, 0.9, pose.gallop) * pose.stride)
                };
                *paw = (paw.0 + dx, paw.1 - up);
            }
            // A walk bobs twice a stride; a gallop gathers and stretches
            // the spine, and flies between strides.
            let bob = (pose.step * 2.0).cos() * 0.1 * pose.stride * (1.0 - pose.gallop);
            let flex = pose.step.sin() * 0.35 * pose.gallop * pose.stride;
            let fly = (pose.step + 0.6).sin().max(0.0) * 0.45 * pose.gallop * pose.stride;
            hip = (hip.0 + flex, hip.1 + bob - fly);
            chest = (chest.0 - flex, chest.1 + bob - fly);
            head.1 += (pose.step * 2.0 - 0.6).cos() * 0.08 * pose.stride - fly;
        }
        // Down the body, and square to it, toward the ground.
        let (dx, dy) = (chest.0 - hip.0, chest.1 - hip.1);
        let len = dx.hypot(dy).max(1e-3);
        let (d, n) = ((dx / len, dy / len), (-dy / len, dx / len));
        let on = |at: P, along: f32, down: f32| add(at, add(scale(d, along), scale(n, down)));
        let tops = [on(hip, -0.3, 0.55), on(chest, -0.3, 0.6), on(hip, 0.3, 0.6), on(chest, 0.3, 0.65)];

        head.1 += pose.nod.max(0.0) * 0.5;
        let rot = f.nod + pose.nod + pose.tilt - 0.25 * pose.yawn;
        let face = 1.0 - pose.turn.clamp(0.0, 2.0);
        let at_head = |p: P| add(head, spin(p, rot));
        // Batting: the near front paw out and up. Washing: up at the
        // mouth, then drawn over the face.
        paws[3] = mixp(paws[3], add(chest, (1.55, 0.45)), pose.paw);
        let mouth = at_head((face * 1.05 + 0.2, 1.55));
        let brow = at_head((face * 0.7, -0.35));
        paws[3] = mixp(paws[3], mixp(mouth, brow, pose.wipe), pose.lick);

        // Ears: pricked taller, flattened out sideways, the near one
        // flicking now and then.
        let ears = [-1.0f32, 1.0].map(|side| {
            let base = (side * 1.42 - face * 0.2, -1.55);
            let tall = 1.75 + 0.3 * pose.ears.max(0.0);
            let flat = (-pose.ears - 0.4 * pose.yawn).max(0.0) * 0.9 + if side > 0.0 { pose.twitch * 0.5 } else { 0.0 };
            [(-0.95, 0.25), (side * 0.35, -tall), (0.95, 0.25)].map(|p| at_head(add(base, spin(p, side * flat))))
        });

        // The tail: free, a chain each link turned a little more than the
        // last, swaying, swishing, hooked when high; or wrapped round in
        // front, along the ground or the curled-up body.
        let root = on(hip, -1.15, -0.35);
        let raise = pose.tail.clamp(-1.0, 1.0);
        let base = PI + 0.55 + raise * 0.75;
        let curl = 0.6 + 0.5 * raise.max(0.0);
        let hook = 1.1 * raise.max(0.0);
        let link = 4.6 / (BEADS - 1) as f32;
        let mut free = [root; BEADS];
        for k in 1..BEADS {
            let f = k as f32 / (BEADS - 1) as f32;
            let sway = (0.12 * (t * 1.3 - f * 2.5).sin() + pose.lash * 0.5 * (t * 3.4 - f * 3.0).sin()) * f;
            let a = base + curl * f + hook * smooth((f - 0.6) / 0.4) + sway;
            free[k] = add(free[k - 1], (a.cos() * link, a.sin() * link));
        }
        let wrap = pose.sit.max(pose.loaf).min(1.0);
        let mut tail = if wrap > 0.0 {
            // Laid out on the ground behind it, sitting or lying; round its
            // nose, curled up.
            let [p0, p1, p2, p3]: [P; 4] = {
                let down = [root, (root.0 - 0.7, -0.5), (root.0 - 2.6, -0.5), (root.0 - 3.5, -1.35)];
                let curled = [root, (root.0 - 1.3, -0.45), (head.0 + 0.2, -0.45), (head.0 + 1.1, head.1 + 1.0)];
                std::array::from_fn(|i| mixp(down[i], curled[i], pose.curl.min(1.0)))
            };
            // Its tip flicks up now and then.
            let flick = 0.6 * (t * 1.7).sin().max(0.0).powi(8) * (1.0 - pose.curl.min(1.0));
            std::array::from_fn(|k| {
                let s = k as f32 / (BEADS - 1) as f32;
                let r = 1.0 - s;
                let (a, b, c, e) = (r * r * r, 3.0 * r * r * s, 3.0 * r * s * s, s * s * s);
                let on = (
                    a * p0.0 + b * p1.0 + c * p2.0 + e * p3.0,
                    a * p0.1 + b * p1.1 + c * p2.1 + e * p3.1 - flick * smooth((s - 0.75) / 0.25),
                );
                mixp(free[k], on, wrap)
            })
        } else {
            free
        };
        if pose.hang > 0.0 {
            // Over the edge: out of the rump, then straight down, the tip
            // curling forward, the whole of it swinging slowly as a weight
            // on a string swings.
            let hang = pose.hang.min(1.0);
            let swing = 0.1 * (t * 1.9).sin() + pose.lash * 0.4 * (t * 9.0).sin();
            let mut down = [root; BEADS];
            for k in 1..BEADS {
                let f = k as f32 / (BEADS - 1) as f32;
                let sway = swing * f + 0.08 * (t * 2.6 - f * 3.0).sin() * f;
                let a = PI / 2.0 + 0.75 * (1.0 - smooth(f / 0.35)) - 1.1 * smooth((f - 0.7) / 0.3) + sway;
                down[k] = add(down[k - 1], (a.cos() * link, a.sin() * link));
            }
            for (bead, hung) in tail.iter_mut().zip(down) {
                *bead = mixp(*bead, hung, hang);
            }
        }
        Self {
            hip,
            chest,
            head,
            rot,
            face,
            tops,
            paws,
            haunch: pose.sit.min(1.0) * (1.0 - pose.loaf.min(1.0)),
            ears,
            tail,
            wrapped: pose.curl > 0.5 && pose.hang < 0.5,
        }
    }
}

/// Where the cat stands on the screen and how it is drawn there: its unit
/// in pixels, which way it faces (anything between −1 and 1 squeezes it,
/// turning round), how squashed it is, how far up off its feet, and the
/// lean of the ground it stands on (as a sine and a cosine).
struct View {
    x: f32,
    y: f32,
    u: f32,
    dir: f32,
    sx: f32,
    sy: f32,
    lift: f32,
    lean: (f32, f32),
}

impl View {
    fn at(&self, (px, py): P) -> (f32, f32) {
        let (dx, dy) = (px * self.sx * self.u * self.dir, py * self.sy * self.u - self.lift);
        let (s, c) = self.lean;
        (self.x + dx * c - dy * s, self.y + dx * s + dy * c)
    }
}

/// A piece of the cat, in its own units.
#[derive(Clone, Copy)]
enum Part {
    /// An oval: centre, its two radii, turned.
    Oval(P, f32, f32, f32),
    /// A rod with round ends: from, to, and half its thickness.
    Rod(P, P, f32),
    Tri([P; 3]),
}

/// A quarter of a circle as a cubic: how far along its tangents the
/// controls sit.
const K: f32 = 0.552_284_7;

fn curve(shape: &mut Shape, a: (f32, f32), b: (f32, f32), e: (f32, f32)) {
    shape.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
}

impl Part {
    /// Its outline on the screen, grown by `grow` all round.
    fn shape(self, v: &View, grow: f32) -> Shape {
        let mut s = Shape::new();
        match self {
            Self::Oval(c, rx, ry, rot) => {
                let (rx, ry) = (rx + grow, ry + grow);
                let at = |x: f32, y: f32| v.at(add(c, spin((x * rx, y * ry), rot)));
                let start = at(1.0, 0.0);
                s.move_to(start.0, start.1);
                for [a, b, e] in [
                    [(1.0, K), (K, 1.0), (0.0, 1.0)],
                    [(-K, 1.0), (-1.0, K), (-1.0, 0.0)],
                    [(-1.0, -K), (-K, -1.0), (0.0, -1.0)],
                    [(K, -1.0), (1.0, -K), (1.0, 0.0)],
                ] {
                    curve(&mut s, at(a.0, a.1), at(b.0, b.1), at(e.0, e.1));
                }
            }
            Self::Rod(a, b, r) => {
                let r = r + grow;
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = dx.hypot(dy);
                if len < 1e-3 {
                    return Self::Oval(a, r, r, 0.0).shape(v, 0.0);
                }
                let (d, n) = ((dx / len * r, dy / len * r), (-dy / len * r, dx / len * r));
                let at = |c: P, i: f32, j: f32| v.at((c.0 + d.0 * i + n.0 * j, c.1 + d.1 * i + n.1 * j));
                let start = at(a, 0.0, 1.0);
                s.move_to(start.0, start.1);
                let p = at(b, 0.0, 1.0);
                s.line_to(p.0, p.1);
                curve(&mut s, at(b, K, 1.0), at(b, 1.0, K), at(b, 1.0, 0.0));
                curve(&mut s, at(b, 1.0, -K), at(b, K, -1.0), at(b, 0.0, -1.0));
                let p = at(a, 0.0, -1.0);
                s.line_to(p.0, p.1);
                curve(&mut s, at(a, -K, -1.0), at(a, -1.0, -K), at(a, -1.0, 0.0));
                curve(&mut s, at(a, -1.0, K), at(a, -K, 1.0), at(a, 0.0, 1.0));
            }
            Self::Tri(p) => {
                let [a, b, c] = grown(p, grow).map(|p| v.at(p));
                s.move_to(a.0, a.1);
                s.line_to(b.0, b.1);
                s.line_to(c.0, c.1);
            }
        }
        s.close();
        s
    }
}

/// A triangle grown by `g` all round (shrunk, when it is less than
/// nought): from its incentre, by as much more as its inner circle grows.
fn grown(p: [P; 3], g: f32) -> [P; 3] {
    if g == 0.0 {
        return p;
    }
    let side = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let (la, lb, lc) = (side(p[1], p[2]), side(p[0], p[2]), side(p[0], p[1]));
    let around = la + lb + lc;
    let area = ((p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1)).abs() / 2.0;
    if around < 1e-4 || area < 1e-5 {
        return p;
    }
    let c = (
        (la * p[0].0 + lb * p[1].0 + lc * p[2].0) / around,
        (la * p[0].1 + lb * p[1].1 + lc * p[2].1) / around,
    );
    let inner = 2.0 * area / around;
    let k = ((inner + g) / inner).max(0.0);
    p.map(|q| add(c, scale((q.0 - c.0, q.1 - c.1), k)))
}

/// Parts inked as one sticker: every outline first, then every fill over
/// them, so only the outline round the whole shows. A part with no ink is
/// only filled, in its turn.
fn sticker(canvas: &mut Canvas<'_>, v: &View, parts: &[(Part, Rgba, bool)], grow: f32, ink: Rgba) {
    for (part, _, inked) in parts {
        if *inked {
            canvas.fill_shape(&part.shape(v, grow), ink);
        }
    }
    for (part, color, _) in parts {
        canvas.fill_shape(&part.shape(v, 0.0), *color);
    }
}

/// A line through `points` (in the cat's units), `width` pixels thick: three
/// points make a curve through the middle one's pull.
fn stroke(canvas: &mut Canvas<'_>, v: &View, points: &[P], width: f32, color: Rgba) {
    let Some((&first, rest)) = points.split_first() else {
        return;
    };
    let mut s = Shape::new();
    let a = v.at(first);
    s.move_to(a.0, a.1);
    if let [b, c] = rest {
        let (b, c) = (v.at(*b), v.at(*c));
        s.quad_to(b.0, b.1, c.0, c.1);
    } else {
        for p in rest {
            let p = v.at(*p);
            s.line_to(p.0, p.1);
        }
    }
    canvas.stroke_shape(&s, width, color);
}

/// A chibi cat, its feet at (`x`, `y`), `u` pixels to its unit (about nine
/// units tall, ears and all), facing `dir` (`1` right; between `-1` and `1`
/// it is turning round). `t` keeps its tail swaying.
#[allow(clippy::too_many_arguments)]
pub fn cat(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, dir: f32, t: f32, coat: Coat, pose: Pose) {
    cat_leaning(canvas, x, y, u, dir, 0.0, t, coat, pose);
}

/// [`cat`] on ground that slopes `lean` radians (clockwise on the
/// screen), or turned that far in the air: the whole cat turned about its
/// feet.
#[allow(clippy::too_many_arguments)]
pub fn cat_leaning(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, dir: f32, lean: f32, t: f32, coat: Coat, pose: Pose) {
    let r = Rig::new(&pose, t);
    let v = View {
        x,
        y,
        u,
        dir,
        sx: 1.0 + 0.18 * pose.squash,
        sy: 1.0 - 0.24 * pose.squash,
        lift: pose.lift,
        lean: lean.sin_cos(),
    };
    let line = (u * 0.35).max(1.0);
    let g = line / u;
    let Coat { fur, ink, blush } = coat;
    let shade = fur.mix(ink, 0.3);
    let cream = fur.mix(Rgba::rgb(255, 248, 235), 0.6);
    let beads = |range: std::ops::Range<usize>| -> Vec<(Part, Rgba, bool)> {
        range
            .map(|k| {
                let r0 = lerp(0.5, 0.42, k as f32 / (BEADS - 1) as f32);
                (Part::Oval(r.tail[k], r0, r0, 0.0), fur, true)
            })
            .collect()
    };
    // Behind: the far legs, in shade, and the tail unless it is wrapped
    // round in front.
    let far = [(Part::Rod(r.tops[0], r.paws[0], LEG), shade, true), (Part::Rod(r.tops[1], r.paws[1], LEG), shade, true)];
    sticker(canvas, &v, &far, g, ink);
    let behind = if r.wrapped { 3 } else { BEADS };
    sticker(canvas, &v, &beads(0..behind), g, ink);

    // The cat itself: body, haunch, near legs, ears and head, as one.
    let washing = pose.lick > 0.3;
    let (dx, dy) = (r.chest.0 - r.hip.0, r.chest.1 - r.hip.1);
    let angle = dy.atan2(dx);
    let mut main = Vec::with_capacity(10);
    main.push((Part::Rod(r.hip, r.chest, BODY), fur, true));
    if r.haunch > 0.02 {
        main.push((Part::Oval(add(r.hip, (0.25, 0.35)), 1.25 * r.haunch, 1.05 * r.haunch, -0.3), fur, true));
    }
    main.push((Part::Rod(r.tops[2], r.paws[2], LEG), fur, true));
    if !washing {
        main.push((Part::Rod(r.tops[3], r.paws[3], LEG), fur, true));
    }
    for ear in r.ears {
        main.push((Part::Tri(ear), fur, true));
        main.push((Part::Tri(grown(ear, -0.42)), blush.alpha(0.85), false));
    }
    main.push((Part::Oval(r.head, HEAD.0, HEAD.1, r.rot), fur, true));
    sticker(canvas, &v, &main, g, ink);

    // A pale belly, and tabby stripes over the back.
    let len = dx.hypot(dy).max(1e-3);
    let n = (-dy / len, dx / len);
    canvas.fill_shape(&Part::Oval(add(mixp(r.hip, r.chest, 0.62), scale(n, 0.62)), 1.3, 0.68, angle).shape(&v, 0.0), cream);
    // Sitting or lying, the stripes would crowd it: they fade.
    let stripes = 0.3 * (1.0 - pose.sit.max(pose.loaf).min(1.0) * 0.8);
    for f in [0.18f32, 0.45, 0.72] {
        let top = add(mixp(r.hip, r.chest, f), scale(n, -1.25));
        canvas.fill_shape(&Part::Rod(top, add(top, scale(n, 0.7)), 0.17).shape(&v, 0.0), ink.alpha(stripes));
    }
    face(canvas, &v, &r, &pose, coat, cream, line, u);
    if washing {
        sticker(canvas, &v, &[(Part::Rod(r.tops[3], r.paws[3], LEG), fur, true)], g, ink);
    }
    if r.wrapped {
        sticker(canvas, &v, &beads(3..BEADS), g, ink);
    }
}

/// The face, on the head and turned with it: muzzle, eyes, cheeks, mouth;
/// nose, whiskers and brow marks only where there are pixels enough to
/// show them.
#[allow(clippy::too_many_arguments)]
fn face(canvas: &mut Canvas<'_>, v: &View, r: &Rig, pose: &Pose, coat: Coat, cream: Rgba, line: f32, u: f32) {
    let Coat { ink, blush, .. } = coat;
    let at = |dx: f32, dy: f32| add(r.head, spin((dx, dy), r.rot));
    let oval = |c: P, rx: f32, ry: f32| Part::Oval(c, rx, ry, r.rot);
    let k = r.face;
    let snout = k * 1.05;
    canvas.fill_shape(&oval(at(snout, 0.95), 1.0, 0.68).shape(v, 0.0), cream);
    if u >= 2.4 {
        for side in [-0.6f32, 0.0, 0.6] {
            let top = at(k * 0.45 + side, -2.2);
            let end = at(k * 0.45 + side * 1.1, -1.55 + side.abs() * 0.3);
            canvas.fill_shape(&Part::Rod(top, end, 0.15).shape(v, 0.0), ink.alpha(0.35));
        }
    }
    // Eyes: big and shiny; lidded; shut, a soft curve; or, happy, two
    // little arches.
    let (ex, apart) = (k * 0.95, 1.85 - k.abs() * 0.3);
    let open = ((1.0 - pose.lids) * (1.0 - pose.yawn * 1.6)).clamp(0.0, 1.0);
    let thin = (line * 0.8).max(0.9);
    for side in [-1.0f32, 1.0] {
        let (cx, cy) = (ex + side * apart / 2.0, 0.1);
        if pose.happy > 0.5 {
            stroke(canvas, v, &[at(cx - 0.55, cy + 0.25), at(cx, cy - 0.35), at(cx + 0.55, cy + 0.25)], thin, ink);
        } else if open < 0.3 {
            stroke(canvas, v, &[at(cx - 0.55, cy - 0.05), at(cx, cy + 0.45), at(cx + 0.55, cy - 0.05)], thin, ink);
        } else {
            let c = at(cx, cy + 0.8 * (1.0 - open) * 0.5);
            canvas.fill_shape(&oval(c, 0.74, 0.8 * open).shape(v, 0.0), ink);
            if open > 0.6 {
                canvas.fill_shape(&oval(at(cx + 0.24, cy - 0.28), 0.3, 0.3).shape(v, 0.0), Rgba::rgb(255, 255, 255));
                if u >= 3.0 {
                    canvas.fill_shape(&oval(at(cx - 0.25, cy + 0.32), 0.13, 0.13).shape(v, 0.0), Rgba::rgb(255, 255, 255));
                }
            }
        }
        canvas.fill_shape(&oval(at(cx + side * 0.2, 0.95), 0.45, 0.27).shape(v, 0.0), blush.alpha(0.6));
    }
    // Mouth: a yawn, wide; a little "w"; the tongue, washing.
    let mouth = at(snout, 0.88);
    if pose.yawn > 0.05 {
        let gape = oval(at(snout, 1.0 + 0.25 * pose.yawn), 0.5, 0.15 + 0.55 * pose.yawn);
        canvas.fill_shape(&gape.shape(v, line / u * 0.7), ink);
        canvas.fill_shape(&gape.shape(v, 0.0), Rgba::rgb(235, 110, 140));
    } else if u >= 2.4 {
        stroke(canvas, v, &[add(mouth, (-0.45, -0.05)), add(mouth, (-0.22, 0.3)), mouth], line * 0.6, ink);
        stroke(canvas, v, &[mouth, add(mouth, (0.22, 0.3)), add(mouth, (0.45, -0.05))], line * 0.6, ink);
    }
    if pose.tongue > 0.5 {
        canvas.fill_shape(&oval(at(snout + 0.3, 1.25), 0.32, 0.24).shape(v, 0.0), Rgba::rgb(235, 110, 140));
    }
    if u >= 2.4 {
        canvas.fill_shape(&oval(at(snout, 0.5), 0.22, 0.15).shape(v, 0.0), blush.mix(ink, 0.35));
    }
    if u >= 2.8 {
        // Whiskers, out past whichever cheeks show.
        for side in [-1.0f32, 1.0] {
            if side * k < -0.3 {
                continue;
            }
            for j in [-1.0f32, 0.0, 1.0] {
                let from = at(snout + side * 0.8, 0.85 + j * 0.22);
                stroke(canvas, v, &[from, add(from, (side * 1.4, j * 0.3 - 0.1))], line * 0.45, ink.alpha(0.7));
            }
        }
    }
}

/// A flat oval on the screen, in pixels: a shadow on the sand.
pub fn oval(canvas: &mut Canvas<'_>, (cx, cy): (f32, f32), rx: f32, ry: f32, color: Rgba) {
    let v = View { x: cx, y: cy, u: 1.0, dir: 1.0, sx: 1.0, sy: 1.0, lift: 0.0, lean: (0.0, 1.0) };
    canvas.fill_shape(&Part::Oval((0.0, 0.0), rx, ry, 0.0).shape(&v, 0.0), color);
}

/// A butterfly at (`x`, `y`), `u` pixels to the cat's unit, its wings
/// beating: what the cat chases, on the bar and on the theme's roll.
#[allow(clippy::too_many_arguments)]
pub fn butterfly(canvas: &mut Canvas<'_>, x: f32, y: f32, u: f32, t: f32, a: Rgba, b: Rgba, ink: Rgba) {
    let u = u * 1.7;
    let beat = (t * 22.0).sin().abs().max(0.2);
    for (side, color) in [(-1.0f32, a), (1.0, b)] {
        let wing = [(x, y), (x + side * 1.8 * u * beat, y - 1.6 * u), (x + side * 1.6 * u * beat, y + 0.9 * u)];
        canvas.polygon(&wing.map(|(p, q)| (p + 0.25 * u, q + 0.25 * u)), ink);
        canvas.polygon(&wing, color);
    }
    canvas.fill(crate::Rect::new(x - 0.2 * u, y - 0.9 * u, 0.4 * u, 1.8 * u), 0.2 * u, ink);
}
