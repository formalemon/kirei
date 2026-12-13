//! The cat on top of the editor, keeping up with your cursor: it steps
//! along for a short way and bounds for a long one, sits when you stop,
//! pricks up its ears at a key Vim wouldn't take, leaps when you catch the
//! butterfly, and curls up asleep if you leave it long enough.

use std::{f32::consts::PI, time::Instant};

use kirei_ui::{
    Canvas,
    cat::{self, Coat, Pose},
};

/// How far it walks rather than bounds, in pixels.
const STEPS: f32 = 44.0;
/// Walking pace, pixels a second.
const PACE: f32 = 110.0;
/// How long it stands before it sits, and before it sleeps, in seconds.
const SITS: f32 = 0.5;
const SLEEPS: f32 = 25.0;

/// A bound: from, to, when it set off, how long it's in the air, how high.
#[derive(Clone, Copy, Debug)]
struct Bound {
    from: f32,
    to: f32,
    at: f32,
    length: f32,
    height: f32,
}

#[derive(Clone, Debug)]
pub struct Puss {
    /// Where it is along the edge, in pixels; none until it is first put
    /// somewhere.
    x: Option<f32>,
    /// Where it faces: 1 right, −1 left, between them turning round.
    dir: f32,
    /// Its own clock, in seconds.
    t: f32,
    last: Option<Instant>,
    /// Where the legs are in their stride, and how far they swing.
    step: f32,
    stride: f32,
    bound: Option<Bound>,
    /// When it last landed, for the squash.
    landed: Option<f32>,
    /// When it last stopped moving.
    stopped: f32,
    /// When it last heard something wrong.
    huh: Option<f32>,
    /// When it last leapt for joy.
    joy: Option<f32>,
    /// When the person last did anything.
    poked: f32,
    /// How sat down it is, settling as it goes.
    sit: f32,
}

impl Default for Puss {
    fn default() -> Self {
        Self {
            x: None,
            dir: 1.0,
            t: 0.0,
            last: None,
            step: 0.0,
            stride: 0.0,
            bound: None,
            landed: None,
            stopped: 0.0,
            huh: None,
            joy: None,
            poked: 0.0,
            sit: 1.0,
        }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 1 for `length` seconds after `since`, easing in and out over `edge`.
fn held(age: f32, length: f32, edge: f32) -> f32 {
    if !(0.0..length).contains(&age) {
        return 0.0;
    }
    smooth(age / edge).min(smooth((length - age) / edge))
}

impl Puss {
    /// Something was typed: it's awake.
    pub fn poke(&mut self) {
        self.poked = self.t;
    }

    /// A key Vim wouldn't take, or a motion that went nowhere.
    pub fn huh(&mut self) {
        self.poke();
        self.huh = Some(self.t);
    }

    /// The butterfly is caught.
    pub fn joy(&mut self) {
        self.poke();
        self.joy = Some(self.t);
    }

    pub fn asleep(&self) -> bool {
        self.t - self.poked > SLEEPS
    }

    /// Whether it is doing anything that wants every frame.
    pub fn busy(&self) -> bool {
        let x = self.x.unwrap_or(0.0);
        self.bound.is_some()
            || self.stride > 0.01
            || self.landed.is_some_and(|l| self.t - l < 0.3)
            || self.huh.is_some_and(|h| self.t - h < 0.9)
            || self.joy.is_some_and(|j| self.t - j < 1.6)
            || (self.dir.abs() < 1.0 && x.is_finite())
            || (self.sit > 0.01 && self.sit < 0.99)
    }

    /// Move on to `now`, following `goal` (pixels along the edge), `u`
    /// pixels to the cat's unit.
    pub fn update(&mut self, now: Instant, goal: f32, motion: bool) {
        let dt = self.last.map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f32()).min(0.1);
        self.last = Some(now);
        self.t += dt;
        let Some(x) = self.x else {
            self.x = Some(goal);
            self.stopped = self.t;
            return;
        };
        if !motion {
            self.x = Some(goal);
            self.bound = None;
            self.stride = 0.0;
            return;
        }
        let mut x = x;
        if let Some(bound) = self.bound {
            let q = (self.t - bound.at) / bound.length;
            if q >= 1.0 {
                x = bound.to;
                self.bound = None;
                self.landed = Some(self.t);
                self.stopped = self.t;
            } else {
                x = bound.from + (bound.to - bound.from) * smooth(q);
            }
        }
        if self.bound.is_none() {
            let off = goal - x;
            if off.abs() > STEPS {
                // Too far to walk: it bounds there.
                let span = off.abs();
                self.bound = Some(Bound {
                    from: x,
                    to: goal,
                    at: self.t,
                    length: 0.26 + span / 1800.0,
                    height: (8.0 + span * 0.07).min(34.0),
                });
                self.dir = off.signum();
                self.stride = 0.0;
            } else if off.abs() > 0.5 {
                let go = (PACE * dt).min(off.abs());
                x += go * off.signum();
                self.step += go / 9.0 * 2.0 * PI;
                self.stride = (self.stride + dt * 8.0).min(1.0);
                // Turning to face the way it walks.
                self.dir = (self.dir + off.signum() * dt * 9.0).clamp(-1.0, 1.0);
                self.stopped = self.t;
            } else {
                self.stride = (self.stride - dt * 6.0).max(0.0);
                if self.stride == 0.0 {
                    self.step = 0.0;
                }
            }
        }
        let still = self.t - self.stopped;
        let target_sit = if self.bound.is_none() && self.stride == 0.0 && still > SITS { 1.0 } else { 0.0 };
        self.sit += (target_sit - self.sit) * (dt * 7.0).min(1.0);
        if (self.sit - target_sit).abs() < 0.01 {
            self.sit = target_sit;
        }
        // Facing all the way round once it isn't turning.
        if self.dir.abs() < 1.0 && self.stride == 0.0 && self.bound.is_none() {
            let to = if self.dir < 0.0 { -1.0 } else { 1.0 };
            self.dir = (self.dir + (to - self.dir).signum() * dt * 9.0).clamp(-1.0, 1.0);
        }
        self.x = Some(x);
    }

    fn pose(&self) -> Pose {
        let t = self.t;
        let mut p = Pose {
            stride: self.stride,
            step: self.step,
            sit: self.sit,
            tail: 0.4,
            lash: 0.12,
            ..Pose::default()
        };
        if let Some(bound) = self.bound {
            let q = ((t - bound.at) / bound.length).clamp(0.0, 1.0);
            let air = (q * PI).sin();
            p.lift = bound.height * air;
            p.leap = air.powf(0.6);
            p.crouch = 0.5 * (1.0 - q / 0.18).max(0.0);
            p.squash = -0.35 * air;
            p.ears = -0.4 * air;
            p.tail = -0.2;
            p.sit = 0.0;
        }
        if let Some(landed) = self.landed {
            let a = t - landed;
            p.squash += 0.35 * (1.0 - a / 0.18).max(0.0);
        }
        // Sitting, it watches the text below; now and then a blink.
        let sat = self.sit;
        p.turn = 0.55 * sat;
        p.nod = 0.25 * sat;
        let blink = (t * 0.37).fract();
        p.lids = if blink > 0.96 { 1.0 } else { 0.0 } * sat;
        if let Some(huh) = self.huh {
            let a = t - huh;
            let k = held(a, 0.9, 0.15);
            p.ears -= 0.8 * k;
            p.tilt += 0.35 * k;
            p.turn = p.turn.max(0.9 * k);
        }
        if let Some(joy) = self.joy {
            let a = t - joy;
            // Up on its toes, then a leap for it, and pleased with itself.
            let up = held(a - 0.05, 0.55, 0.12);
            let jump = if (0.05..0.6).contains(&a) { ((a - 0.05) / 0.55 * PI).sin() } else { 0.0 };
            p.lift += 22.0 * jump;
            p.leap = p.leap.max(jump.powf(0.7));
            p.sit *= 1.0 - up;
            p.nod -= 0.5 * up;
            p.ears += 0.8 * up;
            p.tail += 0.6 * up;
            let pleased = held(a - 0.5, 1.1, 0.15);
            p.happy = pleased;
            p.turn = p.turn.max(pleased);
            p.lash = 0.12 + 0.5 * pleased;
        }
        // Left alone, down into a loaf, then curled up asleep.
        let idle = t - self.poked;
        let loaf = smooth((idle - SLEEPS + 4.0) / 1.5);
        let curl = smooth((idle - SLEEPS + 1.0) / 1.0);
        if loaf > 0.0 {
            p = p.mix(
                Pose {
                    loaf: 1.0,
                    curl,
                    lids: 1.0,
                    turn: 0.5,
                    ..Pose::default()
                },
                loaf,
            );
        }
        p
    }

    /// Draw it with its feet on `ground`.
    pub fn draw(&self, canvas: &mut Canvas<'_>, ground: f32, u: f32, coat: Coat) {
        let Some(x) = self.x else {
            return;
        };
        cat::cat(canvas, x, ground, u, self.dir, self.t, coat, self.pose());
    }
}
