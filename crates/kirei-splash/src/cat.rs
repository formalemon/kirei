//! The cat who turns the page.
//!
//! It sits on top of the screen as cats sit on top of monitors, tail
//! hanging over the edge, out of sight until the screen pulls back into a
//! print and brings it down into view. It gives you a slow blink, then
//! hears the next page coming: ears up, a look, up off its haunches into a
//! crouch, the rump wiggling. Then it pounces, and its push sends the old
//! page spinning away the other way. It lands on the new one as that swings
//! into place, rocking it, stands proud with its tail up, and sits down
//! there pleased with itself, riding the page up until it is the screen
//! and the cat is on top of the monitor again: only its tail shows, hung
//! over the top edge, until it swishes once and the cat gets up and goes.

use std::f32::consts::TAU;

use kirei_ui::cat::Pose;

/// When it pushes off the old page, and when it lands on the new.
pub const LEAP: f32 = 0.98;
pub const LAND: f32 = 1.36;

/// Where it sits along each page's top edge, as a share of the page's width
/// from the middle, towards the way it jumps.
pub const ON_OLD: f32 = -0.17;
pub const ON_NEW: f32 = 0.15;

/// How tall the cat is, ears and all, as a share of the screen's height,
/// at the distance the pages are held.
pub const SIZE: f32 = 0.0125;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// 0 before `a`, rising to 1 by `b`.
fn ramp(t: f32, a: f32, b: f32) -> f32 {
    smooth((t - a) / (b - a))
}

/// Up from `a` to `b`, held, down from `c` to `d`.
fn bump(t: f32, (a, b): (f32, f32), (c, d): (f32, f32)) -> f32 {
    ramp(t, a, b) * (1.0 - ramp(t, c, d))
}

/// How it holds itself `t` seconds into the turn. `down` is where the new
/// page comes from: 1 below (the next theme), −1 above (the one before).
pub fn pose(t: f32, down: f32) -> Pose {
    let mut p = Pose::default();
    let (leap, land) = (LEAP, LAND);
    let after = t - land;

    // Sitting on the edge, looking out at you; a slow blink, the way cats
    // say they are at ease.
    let up = ramp(t, 0.6, 0.76);
    p.sit = 1.0 - up;
    // The tail flops down over the edge first, the cat announcing itself.
    p.hang = ramp(t, 0.04, 0.22) * (1.0 - ramp(t, 0.56, 0.72));
    p.turn = 1.0 - ramp(t, 0.47, 0.62);
    p.lids = bump(t, (0.2, 0.3), (0.38, 0.5));

    // It hears the page coming: ears up, a curious tilt, then a hard look
    // where it will land.
    let heard = ramp(t, 0.46, 0.58);
    p.ears = heard;
    p.tilt = 0.16 * bump(t, (0.48, 0.56), (0.64, 0.74));
    p.nod = down * 0.4 * heard * (1.0 - ramp(t, leap - 0.06, leap + 0.04));

    // Up off its haunches into a crouch, tail low and twitching, the rump
    // wiggling as it gets its feet under it; down a little further, and go.
    p.crouch = up * (1.0 - ramp(t, leap - 0.04, leap + 0.02));
    p.tail = -up;
    p.lash = 1.0 * bump(t, (0.62, 0.7), (leap - 0.08, leap));
    let wiggle = bump(t, (0.72, 0.76), (leap - 0.12, leap - 0.07));
    p.wiggle = 0.3 * ((t - 0.72) * TAU / 0.12).sin() * wiggle;
    p.squash = 0.3 * bump(t, (leap - 0.1, leap - 0.05), (leap - 0.04, leap - 0.01));
    // Off: hind legs thrown out straight behind, the body drawn out long
    // along its flight, ears back a little, tail out behind to steer; the
    // front paws reach down for the new page as it comes.
    p.squash += 0.2 * bump(t, (leap - 0.03, leap), (leap + 0.04, leap + 0.12));
    let flying = ramp(t, leap - 0.04, leap + 0.03) * (1.0 - ramp(t, land - 0.03, land + 0.06));
    p.leap = flying * (1.0 - 0.45 * ramp(t, land - 0.14, land - 0.04));
    p.ears = p.ears * (1.0 - flying) - 0.35 * flying;
    p.tail = p.tail * (1.0 - flying) - 0.3 * flying;
    p.nod += flying * if down > 0.0 { 0.25 } else { -0.05 };

    if after > -0.05 {
        // Down on all fours, squashing into the landing, then up tall,
        // tail high and hooked: pleased with itself. It turns to you, eyes
        // happy, and sits down where it landed, tail back over the edge.
        p.squash += 0.55 * bump(after, (-0.02, 0.02), (0.05, 0.18));
        p.crouch += 0.65 * bump(after, (-0.02, 0.03), (0.08, 0.24));
        let proud = ramp(after, 0.06, 0.24);
        p.tail = p.tail * (1.0 - proud) + proud * (1.0 - ramp(after, 0.32, 0.5));
        p.ears = p.ears * (1.0 - proud) + proud * 0.7;
        p.turn = ramp(after, 0.1, 0.28);
        p.happy = bump(after, (0.26, 0.27), (0.58, 0.59));
        p.nod = -0.1 * proud;
        let down = ramp(after, 0.3, 0.48);
        p.sit = down;
        p.hang = ramp(after, 0.36, 0.56);
    }
    // On top of the screen again, nothing of it showing but its tail over
    // the edge: a swish, and it gets up and goes, the tail up out of sight.
    p.lash = p.lash.max(bump(t, (2.28, 2.36), (2.44, 2.52)));
    let gone = ramp(t, 2.46, 2.64);
    p.sit *= 1.0 - gone;
    p.hang *= 1.0 - gone;
    p.tail = p.tail * (1.0 - gone) + 0.7 * gone;
    p
}
