//! A small isometric voxel renderer, and kirei's two voxel scenes.
//!
//! A scene is a set of unit cubes on a grid. Each is drawn as three faces,
//! lit from above and the left: the top lightest, the right darkest. Cubes
//! are drawn back to front, so nearer ones cover farther ones.

use kirei_core::{Palette, Rgba};
use kirei_ui::{Canvas, Rect};

/// A cube at (`x`, `y`, `z`): `z` is up.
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
    fn draw(&mut self, canvas: &mut Canvas<'_>, ox: f32, oy: f32, size: f32) {
        self.cubes.sort_by_key(|c| (c.x + c.y, c.z, c.x));
        let w = size * 0.866;
        let h = size * 0.5;
        let white = Rgba::rgb(255, 255, 255);
        let black = Rgba::rgb(0, 0, 0);
        for c in &self.cubes {
            let (x, y, z) = (c.x as f32, c.y as f32, c.z as f32);
            // The top face's middle.
            let cx = ox + (x - y) * w;
            let cy = oy + (x + y) * h - z * size;
            let top = [(cx, cy - h), (cx + w, cy), (cx, cy + h), (cx - w, cy)];
            let left = [(cx - w, cy), (cx, cy + h), (cx, cy + h + size), (cx - w, cy + size)];
            let right = [(cx, cy + h), (cx + w, cy), (cx + w, cy + size), (cx, cy + h + size)];
            // A hair larger, so neighbours meet without seams.
            let grow = |shape: [(f32, f32); 4]| {
                let (mx, my) = shape.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0 / 4.0, b + p.1 / 4.0));
                shape.map(|(px, py)| (px + (px - mx).signum() * 0.4, py + (py - my).signum() * 0.4))
            };
            canvas.polygon(&grow(left), c.color.mix(black, 0.12));
            canvas.polygon(&grow(right), c.color.mix(black, 0.3));
            canvas.polygon(&grow(top), c.color.mix(white, 0.12));
        }
    }
}

/// A steady hash of a cell: the same island every time.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

/// Smooth noise: hashes at the corners of a coarse grid, blended.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(ix, iy, seed);
    let b = hash(ix + 1, iy, seed);
    let c = hash(ix, iy + 1, seed);
    let d = hash(ix + 1, iy + 1, seed);
    let top = a + (b - a) * s(fx);
    let bottom = c + (d - c) * s(fx);
    top + (bottom - top) * s(fy)
}

/// The island's colours.
struct Ground {
    sea: Rgba,
    foam: Rgba,
    sand: Rgba,
    grass: Rgba,
    soil: Rgba,
    rock: Rgba,
}

/// An island `radius` cells across in a sea `shore` cells wider, rising
/// in the middle. Returns each land cell's height.
fn island(scene: &mut Scene, radius: f32, shore: f32, seed: u32, g: &Ground) -> Vec<(i32, i32, i32)> {
    let mut land = Vec::new();
    let r = (radius + shore).ceil() as i32;
    for y in -r..=r {
        for x in -r..=r {
            let d = ((x * x + y * y) as f32).sqrt();
            let wobble = noise(x as f32 * 0.25, y as f32 * 0.25, seed) * 3.0 - 1.5;
            let edge = radius + wobble;
            if d < edge {
                let rise = (1.0 - d / edge).powf(0.8);
                let bumps = noise(x as f32 * 0.35 + 40.0, y as f32 * 0.35, seed) * 2.0;
                let height = (1.0 + rise * 5.0 + bumps * rise).round().max(1.0) as i32;
                // An underside, tapering, for the island to float on.
                let depth = ((1.0 - d / edge) * 4.0).round() as i32;
                for z in -depth..0 {
                    scene.put(x, y, z, g.rock);
                }
                for z in 0..height {
                    let color = if z == height - 1 {
                        if height <= 2 { g.sand } else { g.grass }
                    } else if z >= height - 3 {
                        g.soil
                    } else {
                        g.rock
                    };
                    scene.put(x, y, z, color);
                }
                land.push((x, y, height));
            } else if d < edge + shore {
                // The sea: one layer, with foam where it meets the sand.
                let near = d < edge + 1.2;
                let glint = hash(x, y, seed + 7) > 0.93;
                scene.put(x, y, -1, if near || glint { g.foam } else { g.sea });
            }
        }
    }
    land
}

/// The ground at (`x`, `y`), if it is land.
fn height_at(land: &[(i32, i32, i32)], x: i32, y: i32) -> Option<i32> {
    land.iter().find(|&&(a, b, _)| a == x && b == y).map(|&(_, _, h)| h)
}

/// A blossom tree standing at (`x`, `y`) on ground `z`.
fn tree(scene: &mut Scene, x: i32, y: i32, z: i32, trunk: Rgba, leaves: Rgba, light: Rgba, seed: u32) {
    for k in 0..3 {
        scene.put(x, y, z + k, trunk);
    }
    for dz in 0..3 {
        let reach = if dz == 1 { 2 } else { 1 };
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if dx * dx + dy * dy > reach * reach + 1 || hash(x + dx, y + dy + dz * 9, seed) > 0.85 {
                    continue;
                }
                let color = if hash(dx, dy + dz, seed + x as u32) > 0.7 { light } else { leaves };
                scene.put(x + dx, y + dy, z + 3 + dz, color);
            }
        }
    }
}

/// Vapor Sunset: a floating island at dusk, a torii on it among blossom
/// trees, in a dark sea, under the striped sun.
pub fn vapor(canvas: &mut Canvas<'_>, c: &Palette) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    let ink = kirei_core::look::ink();
    super::wallpaper::sky(canvas, b, &[
        (0.0, c.base),
        (0.5, c.base.mix(c.iris, 0.35)),
        (0.85, c.iris.mix(c.rose, 0.55)),
        (1.0, c.rose.mix(c.gold, 0.5)),
    ]);
    super::wallpaper::stars(canvas, Rect::new(0.0, 0.0, w, h * 0.6), c.text, 0x5eed);
    super::wallpaper::sun(canvas, w * 0.5, h * 0.36, h * 0.25, c);

    let mut scene = Scene::default();
    let ground = Ground {
        sea: c.iris.mix(c.base, 0.45),
        foam: c.foam.mix(c.iris, 0.3),
        sand: c.gold.mix(c.rose, 0.25),
        grass: c.iris.mix(c.rose, 0.35),
        soil: c.rose.mix(c.base, 0.45),
        rock: c.base.mix(c.iris, 0.25),
    };
    let land = island(&mut scene, 9.0, 4.0, 11, &ground);
    // The torii, facing us, in the middle.
    let gz = height_at(&land, 1, 1).unwrap_or(3);
    let red = c.love;
    for (px, py) in [(-1, 2), (3, -2)] {
        for k in 0..5 {
            scene.put(px, py, gz + k, red);
        }
    }
    for k in -2..=4 {
        scene.put(k - 1, 3 - k, gz + 5, ink);
        if (-1..=3).contains(&k) {
            scene.put(k - 1, 3 - k, gz + 4, red);
        }
    }
    // Blossom trees where the ground is high enough.
    for (n, &(x, y, z)) in land.iter().enumerate() {
        if z >= 4 && hash(x, y, 3) > 0.9 && (x - 1).abs() + (y - 1).abs() > 4 && n % 2 == 0 {
            tree(&mut scene, x, y, z, c.gold.mix(c.base, 0.55), c.rose, c.rose.mix(c.text, 0.4), 5);
        }
    }
    let size = (h / 34.0).round();
    scene.draw(canvas, w * 0.5, h * 0.52, size);
}

/// Strawberry Milk: a pink island in a sea of milk, a milk carton tower on
/// it among strawberries, and clouds of cubes.
pub fn milk(canvas: &mut Canvas<'_>, c: &Palette) {
    let b = canvas.bounds();
    let (w, h) = (b.w, b.h);
    super::wallpaper::sky(canvas, b, &[
        (0.0, c.rose.mix(c.base, 0.75)),
        (0.6, c.base),
        (1.0, c.foam.mix(c.base, 0.7)),
    ]);
    let white = Rgba::rgb(255, 255, 255);
    let size = (h / 34.0).round();
    // Clouds behind, of cubes.
    let mut clouds = Scene::default();
    for (cx, cy, seed) in [(-14, -6, 1u32), (8, -16, 2), (-4, -20, 3), (16, -4, 4)] {
        for dy in -2..=2 {
            for dx in -4..=4 {
                if hash(cx + dx, cy + dy, seed) > 0.35 && dx * dx + 3 * dy * dy < 20 {
                    clouds.put(cx + dx, cy + dy, 10, white);
                    if hash(dx, dy, seed + 9) > 0.6 {
                        clouds.put(cx + dx, cy + dy, 11, white);
                    }
                }
            }
        }
    }
    clouds.draw(canvas, w * 0.5, h * 0.82, size);

    let mut scene = Scene::default();
    let ground = Ground {
        sea: c.surface.mix(white, 0.6),
        foam: white,
        sand: c.gold.mix(c.base, 0.55),
        grass: c.rose.mix(c.base, 0.25),
        soil: c.love.mix(c.base, 0.35),
        rock: c.love.mix(c.base, 0.55),
    };
    let land = island(&mut scene, 9.0, 4.0, 29, &ground);
    // The milk carton: white, a band of rose, a gabled rose top.
    let gz = height_at(&land, 0, 0).unwrap_or(3);
    for z in 0..7 {
        for y in -1..=1 {
            for x in -1..=1 {
                let color = if z == 3 || z == 4 { c.rose } else { white };
                scene.put(x, y, gz + z, color);
            }
        }
    }
    for x in -1..=1 {
        scene.put(x, 0, gz + 7, c.love);
        scene.put(x, -1, gz + 7, c.rose);
        scene.put(x, 1, gz + 7, c.rose);
        scene.put(x, 0, gz + 8, c.love);
    }
    // Strawberries around it: a red block with a green crown.
    for &(x, y, z) in &land {
        if z >= 3 && hash(x, y, 8) > 0.9 && x.abs() + y.abs() > 3 {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                scene.put(x + dx, y + dy, z, c.love);
            }
            scene.put(x, y, z + 1, c.love);
            scene.put(x + 1, y + 1, z + 1, c.love);
            scene.put(x + 1, y, z + 1, c.love.mix(white, 0.15));
            scene.put(x, y + 1, z + 1, c.love);
            scene.put(x, y, z + 2, c.foam.mix(c.pine, 0.4));
        }
    }
    scene.draw(canvas, w * 0.5, h * 0.52, size);
}
