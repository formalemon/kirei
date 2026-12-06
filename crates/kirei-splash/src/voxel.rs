//! A small isometric voxel renderer, and kirei's two voxel worlds.
//!
//! A world is a set of unit cubes on a grid, each drawn as three faces lit
//! from above and the left, back to front. The same island is the theme's
//! wallpaper and, smaller, the emblem on its splash, so a switch shows the
//! very place it lands in.

use kirei_core::{Palette, Rgba};
use kirei_ui::{Canvas, Rect};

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
}

/// Land heights, keyed by cell.
struct Land {
    cells: std::collections::HashMap<(i32, i32), i32>,
}

impl Land {
    fn at(&self, x: i32, y: i32) -> i32 {
        self.cells.get(&(x, y)).copied().unwrap_or(1)
    }
}

/// A floating island `radius` across: terraced grass, a sandy rim, a pond,
/// and a rocky underside tapering to a point, with a waterfall off its
/// front edge.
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
            // The underside, deepest in the middle, ragged.
            let depth = ((1.0 - d / edge).powf(0.6) * radius * 0.9 + hash(x, y, seed) * 2.0).round() as i32;
            for z in -depth..0 {
                let color = if hash(x, y + z * 7, seed) > 0.85 { g.soil } else { g.rock };
                scene.put(x, y, z, color);
            }
            // A pond in a hollow, off the middle.
            let pond = ((x - 2) * (x - 2) + (y + 2) * (y + 2)) <= 2;
            for z in 0..height {
                let color = if z == height - 1 {
                    if pond {
                        g.water
                    } else if d > edge - 1.3 {
                        g.sand
                    } else if hash(x, y, seed + 3) > 0.7 {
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
    let (fx, fy) = (r - 2, 1);
    let (mut fx, fy) = (fx, fy);
    while cells.contains_key(&(fx + 1, fy)) {
        fx += 1;
    }
    for z in -5..1 {
        let color = if hash(fx, z, seed) > 0.6 { g.foam } else { g.water };
        scene.put(fx + 1, fy, z, color);
    }
    Land { cells }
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

/// The places: what each theme's island carries.
fn vapor_world(c: &Palette) -> Scene {
    let mut scene = Scene::default();
    let g = Ground {
        water: c.foam.mix(c.iris, 0.35),
        foam: c.foam.mix(WHITE, 0.4),
        sand: c.gold.mix(c.rose, 0.3),
        grass: c.iris.mix(c.base, 0.25),
        grass_light: c.iris.mix(c.rose, 0.3),
        soil: c.rose.mix(c.base, 0.5),
        rock: c.base.mix(c.iris, 0.3),
    };
    let land = island(&mut scene, 7.5, 11, &g);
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
        scene.put(gx, py, gz + 5, kirei_core::look::ink().mix(c.love, 0.25));
    }
    scene.put(gx, gy - 3, gz + 6, kirei_core::look::ink());
    scene.put(gx, gy + 5, gz + 6, kirei_core::look::ink());
    // A path of stepping stones up to it.
    for (k, x) in (gx + 1..gx + 6).enumerate() {
        if k % 2 == 0 {
            scene.put(x, gy + 1, land.at(x, gy + 1), c.text.mix(c.base, 0.35));
        }
    }
    // Lanterns either side of the path, glowing gold.
    for (x, y) in [(gx + 3, gy - 1), (gx + 3, gy + 3)] {
        lantern(&mut scene, x, y, land.at(x, y), c.subtle.mix(c.base, 0.3), c.gold);
    }
    // Two blossom trees, apart, behind.
    for (x, y, seed) in [(-4, -3, 1), (2, -5, 2)] {
        tree(&mut scene, x, y, land.at(x, y), c.rose.mix(c.base, 0.6), c.rose, c.rose.mix(WHITE, 0.4), seed);
    }
    scene
}

fn milk_world(c: &Palette) -> Scene {
    let mut scene = Scene::default();
    let g = Ground {
        water: c.surface.mix(WHITE, 0.7),
        foam: WHITE,
        sand: c.gold.mix(c.base, 0.5),
        grass: c.rose.mix(c.base, 0.35),
        grass_light: c.rose.mix(c.base, 0.6),
        soil: c.love.mix(c.base, 0.4),
        rock: c.love.mix(c.text, 0.25),
    };
    let land = island(&mut scene, 7.5, 29, &g);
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
    // Sugar cubes scattered.
    for (x, y) in [(4, 1), (0, 5), (-5, 0)] {
        scene.put(x, y, land.at(x, y), WHITE);
    }
    scene
}

/// The theme's island alone, its middle at (`cx`, `cy`), cubes `size`
/// across, with a soft shadow under it. For the wallpaper and the splash.
pub fn place(canvas: &mut Canvas<'_>, id: &str, c: &Palette, cx: f32, cy: f32, size: f32) {
    let mut scene = if id == "strawberry-milk" { milk_world(c) } else { vapor_world(c) };
    scene.draw(canvas, cx, cy, size);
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

/// Vapor Sunset: dusk. Stars, the striped sun, flat retro cloud bands, a
/// glowing grid far below, little islands, and the torii island.
pub fn vapor(canvas: &mut Canvas<'_>, c: &Palette) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    super::wallpaper::sky(canvas, b, &[
        (0.0, c.base.mix(BLACK, 0.2)),
        (0.45, c.base.mix(c.iris, 0.3)),
        (0.75, c.iris.mix(c.rose, 0.5)),
        (1.0, c.rose.mix(c.gold, 0.55)),
    ]);
    super::wallpaper::stars(canvas, Rect::new(0.0, 0.0, w, h * 0.55), c.text, 0x5eed);
    super::wallpaper::sun(canvas, w * 0.5, h * 0.42, h * 0.2, c);
    // Cloud bands across the sun's foot.
    for (k, (y, x0, x1)) in [(0.47, 0.18, 0.46), (0.5, 0.55, 0.88), (0.53, 0.3, 0.62), (0.38, 0.62, 0.8)].iter().enumerate() {
        let tint = c.rose.mix(c.base, 0.35 + k as f32 * 0.08);
        let r = Rect::new(w * x0, h * y, w * (x1 - x0), h * 0.012);
        canvas.fill(r, r.h / 2.0, tint);
        canvas.fill(Rect::new(r.x + r.w * 0.15, r.y - r.h * 0.9, r.w * 0.5, r.h), r.h / 2.0, tint);
    }
    // The grid on the floor far below, glowing toward the horizon.
    let floor = h * 0.8;
    let line = c.rose.alpha(0.35);
    for k in 0..9 {
        let p = (k as f32 / 9.0).powi(2);
        canvas.fill(Rect::new(0.0, floor + p * (h - floor), w, 2.0), 0.0, line);
    }
    for k in -14..=14 {
        let x0 = w * 0.5 + k as f32 * w * 0.02;
        let x1 = w * 0.5 + k as f32 * w * 0.11;
        canvas.polygon(&[(x0, floor), (x0 + 1.5, floor), (x1 + 2.5, h), (x1, h)], line);
    }
    let size = (h / 48.0).round();
    islets(canvas, c, c.iris.mix(c.base, 0.3), size * 0.6, &[(w * 0.14, h * 0.62), (w * 0.86, h * 0.56), (w * 0.74, h * 0.74)]);
    birds(canvas, w * 0.66, h * 0.24, h * 0.012, c.base.mix(BLACK, 0.3));
    place(canvas, "vapor-sunset", c, w * 0.5, h * 0.55, size);
}

/// Strawberry Milk: a pale pink sky, puffy cube clouds, sprinkles drifting,
/// little islands, and the carton island.
pub fn milk(canvas: &mut Canvas<'_>, c: &Palette) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    super::wallpaper::sky(canvas, b, &[
        (0.0, c.rose.mix(c.base, 0.7)),
        (0.55, c.base),
        (1.0, c.foam.mix(c.base, 0.65)),
    ]);
    // Sprinkles.
    for n in 0..140 {
        let x = hash(n, 1, 7) * w;
        let y = hash(n, 2, 7) * h;
        let tint = [c.rose, c.foam, c.gold, c.iris][n as usize % 4].alpha(0.55);
        let a = hash(n, 3, 7) * std::f32::consts::PI;
        let (dx, dy) = (a.cos() * h * 0.007, a.sin() * h * 0.007);
        let t = h * 0.0022;
        canvas.polygon(&[(x - dx - dy * 0.0 , y - dy), (x - dx + t, y - dy + t), (x + dx + t, y + dy + t), (x + dx, y + dy)], tint);
    }
    let size = (h / 48.0).round();
    // Clouds, of cubes, puffy: two layers, the upper smaller.
    let mut clouds = Scene::default();
    for (cx, cy, seed) in [(-18, -2, 1u32), (6, -20, 2), (-12, -16, 3), (8, 2, 4)] {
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
    clouds.draw(canvas, w * 0.5, h * 0.9, size * 0.8);
    islets(canvas, c, c.rose.mix(c.base, 0.4), size * 0.6, &[(w * 0.15, h * 0.68), (w * 0.84, h * 0.62)]);
    birds(canvas, w * 0.3, h * 0.2, h * 0.011, c.love.mix(c.base, 0.3));
    place(canvas, "strawberry-milk", c, w * 0.5, h * 0.55, size);
}

/// A few birds, little Vs.
fn birds(canvas: &mut Canvas<'_>, x: f32, y: f32, s: f32, color: Rgba) {
    for (dx, dy) in [(0.0, 0.0), (2.6, 1.2), (5.0, -0.6), (1.4, 3.4)] {
        let (bx, by) = (x + dx * s * 2.0, y + dy * s * 2.0);
        let t = s * 0.28;
        canvas.polygon(&[(bx - s, by - s * 0.5), (bx, by + s * 0.2), (bx, by + s * 0.2 + t), (bx - s, by - s * 0.5 + t)], color);
        canvas.polygon(&[(bx, by + s * 0.2), (bx + s, by - s * 0.5), (bx + s, by - s * 0.5 + t), (bx, by + s * 0.2 + t)], color);
    }
}
