//! A small isometric voxel renderer, and kirei's two voxel worlds.
//!
//! A world is a set of unit cubes on a grid, each drawn as three faces lit
//! from above and the left, back to front. The same island is the theme's
//! wallpaper and, smaller, the emblem on its splash, so a switch shows the
//! very place it lands in.
//!
//! The wallpaper lives: what stands still (the sky, the island, the
//! clouds) is drawn once into layers, and what moves (stars, birds, the
//! waterfall, petals, sprinkles, the island's slow bob) is drawn over them
//! a few times a second. A still picture of it is the same drawing at
//! time zero.

use std::f32::consts::PI;

use kirei_core::{Palette, Rgba};
use kirei_ui::{Canvas, Offscreen, Picture, Rect, TextEngine};

const WHITE: Rgba = Rgba::rgb(255, 255, 255);
const BLACK: Rgba = Rgba::rgb(0, 0, 0);

#[derive(Clone, Copy, Debug)]
struct Cube {
    x: i32,
    y: i32,
    z: i32,
    color: Rgba,
}

#[derive(Debug, Default)]
struct Scene {
    cubes: Vec<Cube>,
}

impl Scene {
    fn put(&mut self, x: i32, y: i32, z: i32, color: Rgba) {
        self.cubes.push(Cube { x, y, z, color });
    }

    /// Draw it with cubes `size` across, the grid's origin at (`ox`, `oy`).
    /// Lower cubes are a touch darker, for depth; each face has a fine edge.
    fn draw(&mut self, canvas: &mut Canvas<'_>, ox: f32, oy: f32, size: f32) {
        self.cubes.sort_by_key(|c| (c.x + c.y, c.z, c.x));
        let top_z = self.cubes.iter().map(|c| c.z).max().unwrap_or(0) as f32;
        let w = size * 0.866;
        let h = size * 0.5;
        let seam = (size * 0.03).max(0.4);
        for c in &self.cubes {
            let (x, y, z) = (c.x as f32, c.y as f32, c.z as f32);
            let cx = ox + (x - y) * w;
            let cy = oy + (x + y) * h - z * size;
            let low = ((top_z - z) / (top_z + 6.0)).clamp(0.0, 1.0) * 0.18;
            let color = c.color.mix(BLACK, low);
            let top = [(cx, cy - h), (cx + w, cy), (cx, cy + h), (cx - w, cy)];
            let left = [(cx - w, cy), (cx, cy + h), (cx, cy + h + size), (cx - w, cy + size)];
            let right = [(cx, cy + h), (cx + w, cy), (cx + w, cy + size), (cx, cy + h + size)];
            let grow = |shape: [(f32, f32); 4]| {
                let (mx, my) = shape.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0 / 4.0, b + p.1 / 4.0));
                shape.map(|(px, py)| (px + (px - mx).signum() * seam, py + (py - my).signum() * seam))
            };
            canvas.polygon(&grow(left), color.mix(BLACK, 0.14));
            canvas.polygon(&grow(right), color.mix(BLACK, 0.32));
            canvas.polygon(&grow(top), color.mix(WHITE, 0.1));
            // A lit rim along the top's two far edges.
            let rim = color.mix(WHITE, 0.35).alpha(0.6);
            canvas.polygon(&[(cx - w, cy), (cx, cy - h), (cx, cy - h + seam * 2.0), (cx - w + seam * 3.0, cy)], rim);
        }
    }
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_654_435_761);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let top = hash(ix, iy, seed) + (hash(ix + 1, iy, seed) - hash(ix, iy, seed)) * s(fx);
    let bottom = hash(ix, iy + 1, seed) + (hash(ix + 1, iy + 1, seed) - hash(ix, iy + 1, seed)) * s(fx);
    top + (bottom - top) * s(fy)
}

struct Ground {
    water: Rgba,
    foam: Rgba,
    sand: Rgba,
    grass: Rgba,
    grass_light: Rgba,
    soil: Rgba,
    rock: Rgba,
    /// Flowers dotted through the grass.
    flowers: [Rgba; 2],
    /// Set in the underside here and there: crystals, or drips of milk.
    gem: Rgba,
}

/// Land heights, keyed by cell, and where the waterfall goes over.
struct Land {
    cells: std::collections::HashMap<(i32, i32), i32>,
    fall: (i32, i32),
}

impl Land {
    fn at(&self, x: i32, y: i32) -> i32 {
        self.cells.get(&(x, y)).copied().unwrap_or(1)
    }
}

/// What on an island moves, by cell: the waterfall's column, lights that
/// glow, crowns that shed petals, and spots that sparkle.
#[derive(Debug, Default)]
struct Props {
    fall: (i32, i32),
    lights: Vec<(i32, i32, i32)>,
    crowns: Vec<(i32, i32, i32)>,
    sparkles: Vec<(i32, i32, i32)>,
}

/// A floating island `radius` across: terraced grass with flowers, a
/// sandy rim, a pond, and a rocky underside tapering to a point, gems set
/// in it, with a waterfall off its front edge.
fn island(scene: &mut Scene, radius: f32, seed: u32, g: &Ground) -> Land {
    let mut cells = std::collections::HashMap::new();
    let r = radius.ceil() as i32 + 2;
    for y in -r..=r {
        for x in -r..=r {
            let d = ((x * x + y * y) as f32).sqrt();
            let edge = radius + noise(x as f32 * 0.3, y as f32 * 0.3, seed) * 2.0 - 1.0;
            if d >= edge {
                continue;
            }
            let rise = (1.0 - d / edge).powf(0.7);
            let bumps = noise(x as f32 * 0.4 + 40.0, y as f32 * 0.4, seed);
            let height = (1.0 + rise * 3.0 + bumps * rise * 1.5).round().max(1.0) as i32;
            // The underside, deepest in the middle, ragged, gems here and
            // there, and a few stragglers hanging below the edge.
            let depth = ((1.0 - d / edge).powf(0.6) * radius * 0.9 + hash(x, y, seed) * 2.0).round() as i32;
            for z in -depth..0 {
                let roll = hash(x, y + z * 7, seed);
                let color = if roll > 0.965 { g.gem } else if roll > 0.85 { g.soil } else { g.rock };
                scene.put(x, y, z, color);
            }
            if hash(x, y, seed + 9) > 0.93 {
                scene.put(x, y, -depth - 1, g.rock.mix(BLACK, 0.1));
            }
            // A pond in a hollow, off the middle.
            let pond = ((x - 2) * (x - 2) + (y + 2) * (y + 2)) <= 2;
            for z in 0..height {
                let color = if z == height - 1 {
                    let roll = hash(x, y, seed + 3);
                    if pond {
                        g.water
                    } else if d > edge - 1.3 {
                        g.sand
                    } else if roll > 0.94 {
                        g.flowers[0]
                    } else if roll > 0.9 {
                        g.flowers[1]
                    } else if roll > 0.68 {
                        g.grass_light
                    } else {
                        g.grass
                    }
                } else {
                    g.soil
                };
                scene.put(x, y, z, color);
            }
            cells.insert((x, y), height);
        }
    }
    // The waterfall: off the front edge, down past the underside.
    let (mut fx, fy) = (r - 2, 1);
    while cells.contains_key(&(fx + 1, fy)) {
        fx += 1;
    }
    for z in -5..1 {
        let color = if hash(fx, z, seed) > 0.6 { g.foam } else { g.water };
        scene.put(fx + 1, fy, z, color);
    }
    Land { cells, fall: (fx + 1, fy) }
}

/// A blossom tree: a trunk with a bend, a round crown in two pinks.
#[allow(clippy::too_many_arguments)]
fn tree(scene: &mut Scene, x: i32, y: i32, z: i32, trunk: Rgba, leaves: Rgba, light: Rgba, seed: u32) {
    for k in 0..3 {
        scene.put(x, y + i32::from(k == 2), z + k, trunk);
    }
    let (cx, cy, cz) = (x, y + 1, z + 4);
    for dz in -1..=1 {
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                let d = dx * dx + dy * dy + 2 * dz * dz;
                if d > 5 || (d == 5 && hash(dx + x, dy + y + dz, seed) > 0.5) {
                    continue;
                }
                let color = if dz == 1 || hash(dx, dy * 3 + dz, seed + x as u32) > 0.75 { light } else { leaves };
                scene.put(cx + dx, cy + dy, cz + dz, color);
            }
        }
    }
}

/// A stone lantern: base, post, light, cap.
fn lantern(scene: &mut Scene, x: i32, y: i32, z: i32, stone: Rgba, glow: Rgba) {
    scene.put(x, y, z, stone);
    scene.put(x, y, z + 1, stone);
    scene.put(x, y, z + 2, glow);
    scene.put(x, y, z + 3, stone.mix(WHITE, 0.15));
}

/// A low round bush.
fn bush(scene: &mut Scene, x: i32, y: i32, z: i32, color: Rgba) {
    for (dx, dy, dz) in [(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)] {
        scene.put(x + dx, y + dy, z + dz, if dz == 1 { color.mix(WHITE, 0.15) } else { color });
    }
}

/// The places: what each theme's island carries.
fn vapor_world(c: &Palette) -> (Scene, Props) {
    let mut scene = Scene::default();
    let ink = kirei_core::look::ink();
    let g = Ground {
        water: c.foam.mix(c.iris, 0.35),
        foam: c.foam.mix(WHITE, 0.4),
        sand: c.gold.mix(c.rose, 0.3),
        grass: c.iris.mix(c.base, 0.25),
        grass_light: c.iris.mix(c.rose, 0.3),
        soil: c.rose.mix(c.base, 0.5),
        rock: c.base.mix(c.iris, 0.3),
        flowers: [c.gold, c.rose.mix(WHITE, 0.3)],
        gem: c.foam.mix(WHITE, 0.2),
    };
    let land = island(&mut scene, 7.5, 11, &g);
    let mut props = Props { fall: land.fall, ..Props::default() };
    // The torii, slim: two red posts, a red tie-beam, an inked cap with
    // upturned ends.
    let (gx, gy) = (-1, 1);
    let gz = land.at(gx, gy).max(land.at(gx, gy + 3));
    for py in [gy - 1, gy + 3] {
        for k in 0..5 {
            scene.put(gx, py, gz + k, c.love);
        }
    }
    for py in gy - 1..=gy + 3 {
        scene.put(gx, py, gz + 3, c.love);
    }
    for py in gy - 2..=gy + 4 {
        scene.put(gx, py, gz + 5, ink.mix(c.love, 0.25));
    }
    scene.put(gx, gy - 3, gz + 6, ink);
    scene.put(gx, gy + 5, gz + 6, ink);
    // A path of stepping stones up to it.
    for (k, x) in (gx + 1..gx + 6).enumerate() {
        if k % 2 == 0 {
            scene.put(x, gy + 1, land.at(x, gy + 1), c.text.mix(c.base, 0.35));
        }
    }
    // Lanterns either side of the path, glowing gold.
    for (x, y) in [(gx + 3, gy - 1), (gx + 3, gy + 3)] {
        let z = land.at(x, y);
        lantern(&mut scene, x, y, z, c.subtle.mix(c.base, 0.3), c.gold);
        props.lights.push((x, y, z + 2));
    }
    // Two blossom trees, apart, behind, and bushes about.
    for (x, y, seed) in [(-4, -3, 1), (2, -5, 2)] {
        let z = land.at(x, y);
        tree(&mut scene, x, y, z, c.rose.mix(c.base, 0.6), c.rose, c.rose.mix(WHITE, 0.4), seed);
        props.crowns.push((x, y + 1, z + 4));
    }
    for (x, y) in [(4, -2), (1, 6), (4, 4), (-6, -1)] {
        if land.cells.contains_key(&(x, y)) {
            bush(&mut scene, x, y, land.at(x, y), c.iris.mix(c.pine, 0.3));
        }
    }
    // A rock or two by the pond.
    for (x, y) in [(3, 0), (0, -3)] {
        scene.put(x, y, land.at(x, y), c.subtle.mix(c.base, 0.45));
    }
    (scene, props)
}

fn milk_world(c: &Palette) -> (Scene, Props) {
    let mut scene = Scene::default();
    let g = Ground {
        water: c.surface.mix(WHITE, 0.7),
        foam: WHITE,
        sand: c.gold.mix(c.base, 0.5),
        grass: c.rose.mix(c.base, 0.35),
        grass_light: c.rose.mix(c.base, 0.6),
        soil: c.love.mix(c.base, 0.4),
        rock: c.love.mix(c.text, 0.25),
        flowers: [WHITE, c.gold.mix(WHITE, 0.3)],
        gem: WHITE,
    };
    let land = island(&mut scene, 7.5, 29, &g);
    let mut props = Props { fall: land.fall, ..Props::default() };
    // The carton, at the back: white, a rose band with a berry dot, a
    // gabled top.
    let (bx, by) = (-3, -2);
    let gz = land.at(bx, by);
    for z in 0..6 {
        for y in by - 1..=by + 1 {
            for x in bx - 1..=bx + 1 {
                let band = z == 2 || z == 3;
                let dot = band && x == bx + 1 && y == by;
                let color = if dot { c.love } else if band { c.rose } else { WHITE };
                scene.put(x, y, gz + z, color);
            }
        }
    }
    for x in bx - 1..=bx + 1 {
        scene.put(x, by - 1, gz + 6, c.rose.mix(WHITE, 0.3));
        scene.put(x, by, gz + 6, c.rose);
        scene.put(x, by + 1, gz + 6, c.rose.mix(WHITE, 0.3));
        scene.put(x, by, gz + 7, c.love);
    }
    // A straw, leaning out of the top.
    for k in 0..3 {
        scene.put(bx + k, by, gz + 7 + k, if k % 2 == 0 { WHITE } else { c.love });
    }
    // Strawberries, apart: red, two pale seeds, a green crown.
    for (x, y) in [(3, -3), (2, 3), (-3, 3)] {
        let z = land.at(x, y);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            scene.put(x + dx, y + dy, z, c.love);
            scene.put(x + dx, y + dy, z + 1, if (dx + dy) % 2 == 1 { c.love.mix(c.gold, 0.35) } else { c.love.mix(WHITE, 0.1) });
        }
        scene.put(x, y, z + 2, c.foam.mix(c.pine, 0.45));
        scene.put(x + 1, y + 1, z + 2, c.foam.mix(c.pine, 0.45));
        scene.put(x, y + 1, z + 2, c.foam.mix(c.pine, 0.2));
        scene.put(x, y, z + 3, c.foam.mix(c.pine, 0.6));
    }
    // A cupcake: a striped wrapper, cream piled up, a cherry.
    let (ux, uy) = (4, -1);
    if land.cells.contains_key(&(ux, uy)) {
        let uz = land.at(ux, uy);
        for z in 0..2 {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let stripe = (dx + dy + z) % 2 == 0;
                scene.put(ux + dx, uy + dy, uz + z, if stripe { c.rose } else { c.rose.mix(WHITE, 0.5) });
            }
        }
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            scene.put(ux + dx, uy + dy, uz + 2, WHITE);
        }
        scene.put(ux, uy, uz + 3, WHITE);
        scene.put(ux, uy, uz + 4, c.love);
        props.sparkles.push((ux, uy, uz + 4));
    }
    // Sugar cubes scattered, glinting.
    for (x, y) in [(4, 2), (0, 5), (-5, 0)] {
        let z = land.at(x, y);
        scene.put(x, y, z, WHITE);
        props.sparkles.push((x, y, z));
    }
    props.lights.push((bx, by, gz + 7));
    (scene, props)
}

/// Where a cube's top centre lands, with the grid's origin at (`ox`, `oy`).
fn project((x, y, z): (i32, i32, i32), ox: f32, oy: f32, size: f32) -> (f32, f32) {
    let (x, y, z) = (x as f32, y as f32, z as f32);
    (ox + (x - y) * size * 0.866, oy + (x + y) * size * 0.5 - z * size)
}

fn world(id: &str, c: &Palette) -> (Scene, Props) {
    if id == "strawberry-milk" { milk_world(c) } else { vapor_world(c) }
}

/// The theme's island alone, its middle at (`cx`, `cy`), cubes `size`
/// across. For the wallpaper and the splash.
pub fn place(canvas: &mut Canvas<'_>, id: &str, c: &Palette, cx: f32, cy: f32, size: f32) {
    world(id, c).0.draw(canvas, cx, cy, size);
}

/// Little islands far off, a few rocks each.
fn islets(canvas: &mut Canvas<'_>, c: &Palette, top: Rgba, size: f32, spots: &[(f32, f32)]) {
    for (n, &(x, y)) in spots.iter().enumerate() {
        let mut s = Scene::default();
        let seed = n as u32 + 50;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if hash(dx, dy, seed) < 0.25 {
                    continue;
                }
                s.put(dx, dy, 0, top);
                for z in 1..3 {
                    if dx * dx + dy * dy <= 3 - z {
                        s.put(dx, dy, -z, c.base.mix(c.iris, 0.3));
                    }
                }
            }
        }
        s.put(0, 0, -3, c.base.mix(c.iris, 0.3));
        s.draw(canvas, x, y, size);
    }
}

/// Where the parts sit on a canvas of logical `w × h`, and the cube size:
/// whole physical pixels, so the layers and what moves over them agree.
struct Frame {
    w: f32,
    h: f32,
    size: f32,
    scale: f32,
}

impl Frame {
    fn of(canvas: &Canvas<'_>) -> Self {
        let b = canvas.bounds();
        let scale = canvas.scale();
        Self { w: b.w, h: b.h, size: (b.h * scale / 48.0).round() / scale, scale }
    }

    /// The island's middle, bobbing gently with time.
    fn island(&self, t: f32) -> (f32, f32) {
        (self.w * 0.5, self.h * 0.55 + (t * 0.55).sin() * self.h * 0.005)
    }
}

// ── the layers: drawn once ───────────────────────────────────────────────

/// The sky: what never moves.
fn sky(canvas: &mut Canvas<'_>, id: &str, c: &Palette) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    if id == "strawberry-milk" {
        super::wallpaper::sky(canvas, b, &[
            (0.0, c.rose.mix(c.base, 0.7)),
            (0.55, c.base),
            (1.0, c.foam.mix(c.base, 0.65)),
        ]);
        // A pale sun low on the left, in flat rings.
        for (k, a) in [(2.6f32, 0.12f32), (1.8, 0.18)] {
            canvas.circle(w * 0.2, h * 0.3, h * 0.05 * k, WHITE.alpha(a));
        }
        canvas.circle(w * 0.2, h * 0.3, h * 0.05, WHITE.mix(c.gold, 0.15));
    } else {
        super::wallpaper::sky(canvas, b, &[
            (0.0, c.base.mix(BLACK, 0.2)),
            (0.45, c.base.mix(c.iris, 0.3)),
            (0.75, c.iris.mix(c.rose, 0.5)),
            (1.0, c.rose.mix(c.gold, 0.55)),
        ]);
        super::wallpaper::stars(canvas, Rect::new(0.0, 0.0, w, h * 0.55), c.text, 0x5eed);
        // A flat halo round the sun: rings, not a glow.
        for (k, a) in [(1.6f32, 0.06f32), (1.3, 0.08)] {
            canvas.circle(w * 0.5, h * 0.42, h * 0.2 * k, c.gold.alpha(a));
        }
        super::wallpaper::sun(canvas, w * 0.5, h * 0.42, h * 0.2, c);
    }
}

/// The island and what's on it.
fn ground(canvas: &mut Canvas<'_>, id: &str, c: &Palette) {
    let f = Frame::of(canvas);
    let (x, y) = f.island(0.0);
    world(id, c).0.draw(canvas, x, y, f.size);
}

/// Strawberry Milk's clouds, of cubes, puffy: two layers, the upper smaller.
fn clouds(canvas: &mut Canvas<'_>) {
    let f = Frame::of(canvas);
    let mut clouds = Scene::default();
    for (cx, cy, seed) in [(-18, -2, 1u32), (6, -20, 2), (-12, -16, 3), (8, 2, 4), (-26, -12, 5)] {
        for dy in -2..=2i32 {
            for dx in -5..=5i32 {
                if dx * dx + 4 * dy * dy < 26 && hash(cx + dx, cy + dy, seed) > 0.15 {
                    clouds.put(cx + dx, cy + dy, 12, WHITE);
                    if dx * dx + 4 * dy * dy < 9 {
                        clouds.put(cx + dx, cy + dy, 13, WHITE);
                    }
                }
            }
        }
    }
    clouds.draw(canvas, f.w * 0.5, f.h * 0.9, f.size * 0.8);
}

// ── what moves: drawn over the layers ────────────────────────────────────

/// Behind the island: stars twinkling, clouds drifting, the grid rolling,
/// sprinkles falling, islets bobbing, birds crossing.
fn behind(canvas: &mut Canvas<'_>, id: &str, c: &Palette, t: f32, drawn: Option<&[Layer]>) {
    let f = Frame::of(canvas);
    let (w, h) = (f.w, f.h);
    if id == "strawberry-milk" {
        // Sprinkles, drifting down and turning.
        for n in 0..150 {
            let speed = 0.004 + hash(n, 4, 7) * 0.006;
            let x = hash(n, 1, 7) * w + (t * 0.3 + n as f32).sin() * h * 0.004;
            let y = (hash(n, 2, 7) + t * speed).fract() * h * 1.04 - h * 0.02;
            let tint = [c.rose, c.foam, c.gold, c.iris][n as usize % 4].alpha(0.55);
            let a = hash(n, 3, 7) * PI + t * (hash(n, 5, 7) - 0.5) * 0.8;
            let (dx, dy) = (a.cos() * h * 0.007, a.sin() * h * 0.007);
            let s = h * 0.0024;
            canvas.polygon(&[(x - dx, y - dy), (x - dx + s, y - dy + s), (x + dx + s, y + dy + s), (x + dx, y + dy)], tint);
        }
        // Bubbles of milk, rising and swaying.
        for n in 0..14 {
            let r = h * (0.004 + hash(n, 8, 3) * 0.007);
            let x = hash(n, 9, 3) * w + (t * 0.7 + n as f32 * 2.0).sin() * h * 0.012;
            let y = (1.0 - (hash(n, 10, 3) + t * (0.008 + hash(n, 11, 3) * 0.01)).fract()) * h * 1.1 - h * 0.05;
            canvas.circle(x, y, r, WHITE.alpha(0.35));
            canvas.circle(x - r * 0.35, y - r * 0.35, r * 0.3, WHITE.alpha(0.8));
        }
    } else {
        // The brightest stars, twinkling.
        for n in 0..46 {
            let x = hash(n, 1, 21) * w;
            let y = hash(n, 2, 21).powi(2) * h * 0.5;
            let a = 0.5 + 0.5 * (t * (0.6 + hash(n, 3, 21) * 1.4) + n as f32).sin();
            let s = h * (0.0015 + hash(n, 4, 21) * 0.0025) * (0.6 + a * 0.6);
            let star = c.text.mix(c.gold, hash(n, 5, 21) * 0.5).alpha(0.35 + a * 0.6);
            canvas.fill(Rect::new(x - s * 2.0, y - s * 0.4, s * 4.0, s * 0.8), 0.0, star);
            canvas.fill(Rect::new(x - s * 0.4, y - s * 2.0, s * 0.8, s * 4.0), 0.0, star);
        }
        // Now and then a shooting star.
        let p = (t % 13.0) / 1.1;
        if p < 1.0 {
            let (x0, y0) = (w * 0.72, h * 0.06);
            let (x, y) = (x0 - p * w * 0.3, y0 + p * h * 0.12);
            for k in 0..12 {
                let k = k as f32;
                canvas.fill(Rect::new(x + k * w * 0.006, y - k * h * 0.0024, h * 0.004, h * 0.003), 0.0, c.text.alpha((1.0 - k / 12.0) * (1.0 - p) * 0.9));
            }
        }
        // Cloud bands across the sun's foot, drifting.
        for (k, (y, x0, x1)) in [(0.47, 0.18, 0.46), (0.5, 0.55, 0.88), (0.53, 0.3, 0.62), (0.38, 0.62, 0.8), (0.33, 0.12, 0.3)].iter().enumerate() {
            let drift = (t * 0.04 + k as f32 * 1.7).sin() * w * 0.035;
            let tint = c.rose.mix(c.base, 0.35 + k as f32 * 0.08);
            let r = Rect::new(w * x0 + drift, h * y, w * (x1 - x0), h * 0.012);
            canvas.fill(r, r.h / 2.0, tint);
            canvas.fill(Rect::new(r.x + r.w * 0.15, r.y - r.h * 0.9, r.w * 0.5, r.h), r.h / 2.0, tint);
        }
        // The grid far below, rolling toward us, glowing at the horizon.
        let floor = h * 0.8;
        let line = c.rose.alpha(0.35);
        let roll = (t * 0.25).fract();
        for k in 0..10 {
            let p = ((k as f32 + roll) / 10.0).powi(2);
            canvas.fill(Rect::new(0.0, floor + p * (h - floor), w, 2.0), 0.0, line.alpha(0.15 + p * 0.25));
        }
        for k in -14..=14 {
            let x0 = w * 0.5 + k as f32 * w * 0.02;
            let x1 = w * 0.5 + k as f32 * w * 0.11;
            canvas.polygon(&[(x0, floor), (x0 + 1.5, floor), (x1 + 2.5, h), (x1, h)], line);
        }
    }
    // Little islands far off, bobbing each to its own time.
    let (top, spots) = islet_spots(id, c);
    for (n, &(x, y)) in spots.iter().enumerate() {
        let bob = (t * 0.45 + n as f32 * 2.1).sin() * h * 0.006;
        match drawn.and_then(|drawn| drawn.get(n)) {
            // Drawn once; bobbing in whole pixels, as the island does.
            Some(islet) => canvas.layer_native(&islet.picture, islet.at.0, islet.at.1 + (bob * f.scale).round() as i32, false),
            None => islets(canvas, c, top, f.size * 0.6, &[(w * x, h * y + bob)]),
        }
    }
    // Birds, crossing slowly, wings beating.
    let bird = if id == "strawberry-milk" { c.love.mix(c.base, 0.3) } else { c.base.mix(BLACK, 0.3) };
    let across = ((t / 70.0) + if id == "strawberry-milk" { 0.3 } else { 0.66 }).fract();
    birds(canvas, -w * 0.1 + across * w * 1.2, h * 0.22 + (t * 0.2).sin() * h * 0.02, h * 0.012, bird, t);
}

/// Over the island: the waterfall pouring, lanterns breathing, petals or
/// glints, all moving with the island's bob.
fn over(canvas: &mut Canvas<'_>, id: &str, c: &Palette, props: &Props, t: f32) {
    let f = Frame::of(canvas);
    let (ox, oy) = f.island(t);
    let milk = id == "strawberry-milk";
    let (water, foam) = if milk { (c.surface.mix(WHITE, 0.7), WHITE) } else { (c.foam.mix(c.iris, 0.35), c.foam.mix(WHITE, 0.4)) };
    // The waterfall, its foam running down.
    let (fx, fy) = props.fall;
    let mut fall = Scene::default();
    let step = (t * 5.0) as i32;
    for z in -5..1 {
        let color = if hash(fx, z + step, 3) > 0.55 { foam } else { water };
        fall.put(fx, fy, z, color);
    }
    fall.draw(canvas, ox, oy, f.size);
    // Spray where it leaves off, falling and fading.
    let (sx, sy) = project((fx, fy, -6), ox, oy, f.size);
    for n in 0..10 {
        let p = (t * 0.6 + hash(n, 1, 5)).fract();
        let x = sx + (hash(n, 2, 5) - 0.5) * f.size * 1.4;
        let y = sy + f.size * 0.6 + p * f.size * 4.0;
        let s = f.size * 0.22;
        canvas.fill(Rect::new(x, y, s, s), 0.0, foam.alpha(0.8 * (1.0 - p)));
    }
    // Lights flickering: the light's cube brightening and dimming, flat.
    for &light in &props.lights {
        let (x, y) = project(light, ox, oy, f.size);
        let a = 0.25 + 0.25 * (t * 1.6 + light.0 as f32).sin();
        let s = f.size * 0.5;
        canvas.polygon(&[(x, y - s), (x + s * 1.7, y), (x, y + s), (x - s * 1.7, y)], WHITE.alpha(a));
    }
    // Petals off the trees, drifting down and away.
    for (k, &crown) in props.crowns.iter().enumerate() {
        let (x, y) = project(crown, ox, oy, f.size);
        for n in 0..8 {
            let seed = k as i32 * 31 + n;
            let p = (t / (5.0 + hash(seed, 1, 9) * 3.0) + hash(seed, 2, 9)).fract();
            let px = x + (hash(seed, 3, 9) - 0.5) * f.size * 3.0 + p * f.size * 5.0 + (t * 2.0 + n as f32).sin() * f.size * 0.5;
            let py = y + p * f.size * 9.0;
            let s = f.size * 0.28;
            let a = (t * 2.5 + n as f32).sin() * 0.6;
            let petal = c.rose.mix(WHITE, 0.3).alpha(0.9 * (1.0 - p));
            canvas.polygon(&[(px, py - s), (px + s * a.cos(), py), (px, py + s * 0.6), (px - s * a.cos(), py)], petal);
        }
    }
    // Glints: a four-point star, now and then.
    for (k, &spot) in props.sparkles.iter().enumerate() {
        let p = ((t + k as f32 * 1.3) % 3.2) / 0.6;
        if p >= 1.0 {
            continue;
        }
        let (x, y) = project(spot, ox, oy, f.size);
        let s = f.size * 0.9 * (p * PI).sin();
        let glint = WHITE.alpha(0.9);
        canvas.polygon(&[(x, y - s), (x + s * 0.18, y - s * 0.18), (x + s, y), (x + s * 0.18, y + s * 0.18), (x, y + s), (x - s * 0.18, y + s * 0.18), (x - s, y), (x - s * 0.18, y - s * 0.18)], glint);
    }
}

/// The little islands' colour, and where they sit, as parts of the screen.
fn islet_spots(id: &str, c: &Palette) -> (Rgba, &'static [(f32, f32)]) {
    if id == "strawberry-milk" {
        (c.rose.mix(c.base, 0.4), &[(0.15, 0.68), (0.84, 0.62), (0.68, 0.8)])
    } else {
        (c.iris.mix(c.base, 0.3), &[(0.14, 0.62), (0.86, 0.56), (0.74, 0.74)])
    }
}

/// A few birds, little Vs, wings beating at `t`.
fn birds(canvas: &mut Canvas<'_>, x: f32, y: f32, s: f32, color: Rgba, t: f32) {
    for (n, (dx, dy)) in [(0.0, 0.0), (2.6, 1.2), (5.0, -0.6), (1.4, 3.4)].into_iter().enumerate() {
        let (bx, by) = (x + dx * s * 2.0, y + dy * s * 2.0);
        let flap = (t * 5.0 + n as f32 * 1.3).sin() * s * 0.5;
        let th = s * 0.28;
        canvas.polygon(&[(bx - s, by - s * 0.5 + flap), (bx, by + s * 0.2), (bx, by + s * 0.2 + th), (bx - s, by - s * 0.5 + flap + th)], color);
        canvas.polygon(&[(bx, by + s * 0.2), (bx + s, by - s * 0.5 + flap), (bx + s, by - s * 0.5 + flap + th), (bx, by + s * 0.2 + th)], color);
    }
}

// ── whole pictures ────────────────────────────────────────────────────────

/// The wallpaper at time `t`, drawn whole: a still is `t = 0`.
fn whole(canvas: &mut Canvas<'_>, id: &str, c: &Palette, t: f32) {
    sky(canvas, id, c);
    if id == "strawberry-milk" {
        clouds(canvas);
    }
    behind(canvas, id, c, t, None);
    let f = Frame::of(canvas);
    let (x, y) = f.island(t);
    let (mut scene, props) = world(id, c);
    scene.draw(canvas, x, y, f.size);
    over(canvas, id, c, &props, t);
}

/// Vapor Sunset, still: dusk. Stars, the striped sun, drifting cloud
/// bands, a glowing grid far below, little islands, and the torii island
/// with its lanterns.
pub fn vapor(canvas: &mut Canvas<'_>, c: &Palette) {
    whole(canvas, "vapor-sunset", c, 0.0);
}

/// Strawberry Milk, still: a pale pink sky, puffy cube clouds, sprinkles
/// and bubbles, little islands, and the carton island with its strawberries
/// and a cupcake.
pub fn milk(canvas: &mut Canvas<'_>, c: &Palette) {
    whole(canvas, "strawberry-milk", c, 0.0);
}

/// Whether `id` has a living wallpaper.
pub fn lives(id: &str) -> bool {
    matches!(id, "vapor-sunset" | "strawberry-milk")
}

/// A layer drawn once: the picture of what was drawn, cropped to where
/// anything was, and where it goes.
struct Layer {
    picture: Picture,
    at: (i32, i32),
}

impl Layer {
    /// Drawn in physical pixels, as a screen of scale 1: proportions and
    /// the whole-pixel cube size come out the same as at any scale.
    fn draw(text: &mut TextEngine, size: (u32, u32), paint: impl FnOnce(&mut Canvas<'_>)) -> Option<Self> {
        let (pw, ph) = size;
        let image = Offscreen::render(text, size, 1, paint);
        // Crop to what was drawn.
        let (mut x0, mut y0, mut x1, mut y1) = (pw, ph, 0, 0);
        for y in 0..ph {
            for x in 0..pw {
                if image.rgba[((y * pw + x) * 4 + 3) as usize] != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x0 >= x1 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut out = Vec::with_capacity(w as usize * h as usize * 4);
        for y in y0..y1 {
            let from = ((y * pw + x0) * 4) as usize;
            out.extend_from_slice(&image.rgba[from..from + w as usize * 4]);
        }
        Some(Self { picture: Picture::from_rgba(w, h, out)?, at: (x0 as i32, y0 as i32) })
    }
}

/// A theme's wallpaper, living: its still parts drawn once for one screen
/// size, the rest drawn over them frame by frame.
pub struct Living {
    id: String,
    colors: Palette,
    size: (u32, u32),
    sky: Layer,
    clouds: Option<Layer>,
    island: Option<Layer>,
    /// The little islands far off, each its own layer.
    islets: Vec<Layer>,
    props: Props,
    /// Whether the layers are in blue-first order, as the canvas wants.
    bgra: bool,
}

impl std::fmt::Debug for Living {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Living").field("id", &self.id).field("size", &self.size).finish_non_exhaustive()
    }
}

impl Living {
    /// The layers for `id` on a screen of `size` physical pixels. `None` for a theme without a living wallpaper.
    pub fn new(id: &str, colors: &Palette, size: (u32, u32), text: &mut TextEngine) -> Option<Self> {
        if !lives(id) {
            return None;
        }
        let sky = Layer::draw(text, size, |canvas| sky(canvas, id, colors))?;
        let clouds = (id == "strawberry-milk").then(|| Layer::draw(text, size, clouds)).flatten();
        let island = Layer::draw(text, size, |canvas| ground(canvas, id, colors));
        let (top, spots) = islet_spots(id, colors);
        let islets = spots
            .iter()
            .filter_map(|&(x, y)| {
                Layer::draw(text, size, |canvas| {
                    let f = Frame::of(canvas);
                    islets(canvas, colors, top, f.size * 0.6, &[(f.w * x, f.h * y)]);
                })
            })
            .collect();
        Some(Self { id: id.to_owned(), colors: colors.clone(), size, sky, clouds, island, islets, props: world(id, colors).1, bgra: false })
    }

    /// Whether these layers are for `id` in `colors` at `size`.
    pub fn fits(&self, id: &str, colors: &Palette, size: (u32, u32)) -> bool {
        self.id == id && &self.colors == colors && self.size == size
    }

    /// The wallpaper at `t` seconds.
    pub fn draw(&mut self, canvas: &mut Canvas<'_>, t: f32) {
        // The layers into the canvas's byte order, once.
        if canvas.is_bgra() != self.bgra {
            self.bgra = canvas.is_bgra();
            for layer in [Some(&mut self.sky), self.clouds.as_mut(), self.island.as_mut()].into_iter().flatten().chain(&mut self.islets) {
                layer.picture.swap_red_blue();
            }
        }
        let (id, c) = (self.id.as_str(), &self.colors);
        canvas.layer_native(&self.sky.picture, self.sky.at.0, self.sky.at.1, true);
        if let Some(clouds) = &self.clouds {
            // Drifting to and fro, slowly.
            let drift = ((t * 0.03).sin() * self.size.0 as f32 * 0.03) as i32;
            canvas.layer_native(&clouds.picture, clouds.at.0 + drift, clouds.at.1, false);
        }
        behind(canvas, id, c, t, Some(&self.islets));
        if let Some(island) = &self.island {
            let f = Frame::of(canvas);
            let bob = ((f.island(t).1 - f.island(0.0).1) * f.scale).round() as i32;
            canvas.layer_native(&island.picture, island.at.0, island.at.1 + bob, false);
        }
        over(canvas, id, c, &self.props, t);
    }
}

#[cfg(test)]
mod tests {
    use kirei_core::{Context, Paths};

    use super::*;

    /// How long a frame of each living wallpaper takes at 1080p, and its parts.
    #[test]
    #[ignore = "a measurement"]
    fn living_time() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-living"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let size = (1920u32, 1080u32);
        for id in ["vapor-sunset", "strawberry-milk"] {
            let c = ctx.themes.get(id).unwrap().colors.clone();
            let mut living = Living::new(id, &c, size, &mut text).unwrap();
            let mut parts = [std::time::Duration::ZERO; 6];
            let frames = 40;
            for i in 0..frames {
                let t = 5.0 + i as f32 * 0.125;
                let _ = Offscreen::render(&mut text, size, 1, |canvas| {
                    let clock = std::time::Instant::now();
                    canvas.clear(c.base);
                    parts[1] += clock.elapsed();
                    let clock = std::time::Instant::now();
                    living.draw(canvas, t);
                    parts[0] += clock.elapsed();
                    if let Some(clouds) = &living.clouds {
                        let clock = std::time::Instant::now();
                        canvas.layer_native(&clouds.picture, clouds.at.0, clouds.at.1, false);
                        parts[2] += clock.elapsed();
                    }
                    let clock = std::time::Instant::now();
                    behind(canvas, id, &c, t, Some(&living.islets));
                    parts[3] += clock.elapsed();
                    if let Some(island) = &living.island {
                        let clock = std::time::Instant::now();
                        canvas.layer_native(&island.picture, island.at.0, island.at.1, false);
                        parts[4] += clock.elapsed();
                    }
                    let clock = std::time::Instant::now();
                    over(canvas, id, &c, &living.props, t);
                    parts[5] += clock.elapsed();
                });
            }
            let each = parts.map(|p| p / frames);
            eprintln!("{id}: whole {:?} | clear {:?} clouds {:?} behind {:?} island {:?} over {:?}", each[0], each[1], each[2], each[3], each[4], each[5]);
            if let Some(clouds) = &living.clouds { eprintln!("  clouds layer {:?}", clouds.picture.size()); }
            if let Some(island) = &living.island { eprintln!("  island layer {:?}", island.picture.size()); }
        }
    }

    /// Frames of each living wallpaper, to look at in
    /// `$KIREI_PREVIEW`; and drawn living, they match the still at the start.
    #[test]
    fn living_frames() {
        let ctx = Context::load_from(Paths::rooted("/nonexistent/kirei-living"));
        let mut text = TextEngine::new(&ctx.config.appearance);
        let out = std::env::var_os("KIREI_PREVIEW").map(std::path::PathBuf::from);
        let size = if out.is_some() { (1920, 1080) } else { (320, 180) };
        for id in ["vapor-sunset", "strawberry-milk"] {
            let c = ctx.themes.get(id).unwrap().colors.clone();
            let mut living = Living::new(id, &c, size, &mut text).unwrap();
            for (n, t) in [0.0f32, 2.0, 6.5].into_iter().enumerate() {
                let frame = Offscreen::render(&mut text, size, 1, |canvas| living.draw(canvas, t));
                assert_eq!(frame.pixel(0, 0)[3], 255);
                if let Some(dir) = &out {
                    frame.save_png(dir.join(format!("living-{id}-{n}.png"))).unwrap();
                }
            }
        }
    }
}
