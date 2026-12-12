//! A print in three dimensions: a picture on a thick board, held in the air
//! in front of a camera and lit by a lamp, for the picker to lay out and
//! throw about.
//!
//! The board is a box: the picture on its front, inside a narrow paper mat;
//! plain paper on its back; and four edges, where the picture's own layer
//! shows as a dark line along the board's core. Each face is a flat
//! four-cornered shape on screen. Where a pixel falls in that shape is
//! found by a homography (a perspective-correct map from the screen back to
//! the face), so the picture is never skewed wrongly however the board
//! turns; and how far it is from each edge gives its coverage, so the
//! outline stays smooth as it sways. The visible faces of a box never
//! overlap, so they need no depth buffer; prints are drawn back to front.
//!
//! Light is computed per pixel from a point lamp above and to the left of
//! the viewer: a broad diffuse term, and on the glossy picture a tight
//! highlight that slides across the surface as the board tilts, with a
//! glare that comes up as it turns edge-on.

use std::ops::{Add, Mul, Neg, Sub};

use kirei_ui::Raw;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn norm(self) -> Self {
        let len = self.dot(self).sqrt().max(1e-6);
        self * (1.0 / len)
    }

    pub fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for V3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// The camera and the lamp. The camera sits at the origin looking along
/// +z, y downwards; a unit at depth `focal` is one pixel on screen.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub focal: f32,
    /// The screen's centre, in pixels.
    pub centre: (f32, f32),
    pub lamp: V3,
}

impl Lens {
    /// The camera for a screen `width × height` pixels.
    pub fn new(width: f32, height: f32) -> Self {
        let focal = height * 1.5;
        Self {
            focal,
            centre: (width / 2.0, height / 2.0),
            lamp: V3::new(-width * 0.55, -height * 0.9, focal * 0.15),
        }
    }

    fn project(&self, p: V3) -> (f32, f32) {
        let z = p.z.max(1.0);
        (
            self.centre.0 + p.x * self.focal / z,
            self.centre.1 + p.y * self.focal / z,
        )
    }

    /// The point at depth `z` that shows at screen pixel (`x`, `y`).
    pub fn unproject(&self, (x, y): (f32, f32), z: f32) -> V3 {
        V3::new(
            (x - self.centre.0) * z / self.focal,
            (y - self.centre.1) * z / self.focal,
            z,
        )
    }
}

/// The board's size, in pixels at the camera's focal depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub width: f32,
    pub height: f32,
    pub thickness: f32,
}

/// Where a print is and how it is turned. It turns about the middle of its
/// bottom edge, as a print stood on a shelf rocks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// The middle of the bottom edge.
    pub at: V3,
    /// About the vertical: positive turns the right side away.
    pub yaw: f32,
    /// About the bottom edge: positive tips the top towards the viewer.
    pub pitch: f32,
    pub roll: f32,
    pub alpha: f32,
    /// How far it is darkened, as one further back in a pile.
    pub dim: f32,
    /// The paper mat around the picture, as a share of the board's height.
    pub mat: f32,
}

impl Pose {
    pub fn lerp(&self, to: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            at: self.at.lerp(to.at, t),
            yaw: mix(self.yaw, to.yaw),
            pitch: mix(self.pitch, to.pitch),
            roll: mix(self.roll, to.roll),
            alpha: mix(self.alpha, to.alpha),
            dim: mix(self.dim, to.dim),
            mat: mix(self.mat, to.mat),
        }
    }

    fn turn(&self, q: V3) -> V3 {
        let (sr, cr) = self.roll.sin_cos();
        let q = V3::new(q.x * cr - q.y * sr, q.x * sr + q.y * cr, q.z);
        let (sp, cp) = self.pitch.sin_cos();
        let q = V3::new(q.x, q.y * cp - q.z * sp, q.y * sp + q.z * cp);
        let (sy, cy) = self.yaw.sin_cos();
        V3::new(q.x * cy + q.z * sy, q.y, -q.x * sy + q.z * cy)
    }

    fn place(&self, q: V3) -> V3 {
        self.turn(q) + self.at
    }
}

/// A picture prepared for drawing at any size: a chain of halvings.
#[derive(Clone, Debug)]
pub struct Texture {
    levels: Vec<Level>,
}

#[derive(Clone, Debug)]
struct Level {
    width: usize,
    height: usize,
    /// Opaque R, G, B, A.
    rgba: Vec<u8>,
}

impl Texture {
    /// From opaque R, G, B, A pixels, `width × height`.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let mut levels = vec![Level {
            width: width as usize,
            height: height as usize,
            rgba,
        }];
        while let Some(last) = levels.last()
            && last.width >= 128
            && last.height >= 64
        {
            let half = last.halved();
            levels.push(half);
        }
        Self { levels }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.levels[0].width as u32, self.levels[0].height as u32)
    }

    /// The smallest level at least `width` pixels across.
    fn level(&self, width: f32) -> &Level {
        self.levels
            .iter()
            .rev()
            .find(|level| level.width as f32 >= width * 0.9)
            .unwrap_or(&self.levels[0])
    }
}

impl Level {
    fn halved(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let mut rgba = vec![255; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                for c in 0..3 {
                    let at = |dx: usize, dy: usize| {
                        u32::from(self.rgba[((y * 2 + dy) * self.width + x * 2 + dx) * 4 + c])
                    };
                    rgba[(y * width + x) * 4 + c] =
                        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    /// The colour at (`u`, `v`), each 0 to 1, blended from the four
    /// nearest pixels; channels 0 to 1.
    fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        let x = (u * self.width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
        let y = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |x: usize, y: usize| &self.rgba[(y * self.width + x) * 4..][..3];
        let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
        let mut out = [0.0; 3];
        for (i, o) in out.iter_mut().enumerate() {
            let top = f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * fx;
            let bottom = f32::from(c[i]) + (f32::from(d[i]) - f32::from(c[i])) * fx;
            *o = (top + (bottom - top) * fy) / 255.0;
        }
        out
    }
}

/// The colours a print is made of, channels 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The mat, the back, the edges.
    pub paper: [f32; 3],
    /// The board's core, seen along its edges.
    pub core: [f32; 3],
    /// What the lamp's highlight is tinted.
    pub sheen: [f32; 3],
    /// Shown while the picture is still being read.
    pub blank: [f32; 3],
}

#[derive(Clone, Copy)]
enum Face {
    Front,
    Back,
    /// An edge; `thickness_v` when its thickness runs along v.
    Edge { thickness_v: bool },
}

/// The map from screen pixels to a face's (u, v), and the face's outline.
struct Quad {
    /// Screen to (u, v): rows of a 3×3 matrix.
    inverse: [[f32; 3]; 3],
}

impl Quad {
    /// `points` are the screen positions of (0,0), (1,0), (1,1), (0,1).
    fn new(points: [(f32, f32); 4]) -> Option<Self> {
        let [p0, p1, p2, p3] = points;
        let sx = p0.0 - p1.0 + p2.0 - p3.0;
        let sy = p0.1 - p1.1 + p2.1 - p3.1;
        let (g, h) = if sx.abs() < 1e-4 && sy.abs() < 1e-4 {
            (0.0, 0.0)
        } else {
            let (dx1, dx2) = (p1.0 - p2.0, p3.0 - p2.0);
            let (dy1, dy2) = (p1.1 - p2.1, p3.1 - p2.1);
            let den = dx1 * dy2 - dx2 * dy1;
            if den.abs() < 1e-6 {
                return None;
            }
            ((sx * dy2 - dx2 * sy) / den, (dx1 * sy - sx * dy1) / den)
        };
        let m = [
            [p1.0 - p0.0 + g * p1.0, p3.0 - p0.0 + h * p3.0, p0.0],
            [p1.1 - p0.1 + g * p1.1, p3.1 - p0.1 + h * p3.1, p0.1],
            [g, h, 1.0],
        ];
        // The adjugate is the inverse up to a scale, which the divide by
        // the third coordinate cancels.
        let inverse = [
            [
                m[1][1] * m[2][2] - m[1][2] * m[2][1],
                m[0][2] * m[2][1] - m[0][1] * m[2][2],
                m[0][1] * m[1][2] - m[0][2] * m[1][1],
            ],
            [
                m[1][2] * m[2][0] - m[1][0] * m[2][2],
                m[0][0] * m[2][2] - m[0][2] * m[2][0],
                m[0][2] * m[1][0] - m[0][0] * m[1][2],
            ],
            [
                m[1][0] * m[2][1] - m[1][1] * m[2][0],
                m[0][1] * m[2][0] - m[0][0] * m[2][1],
                m[0][0] * m[1][1] - m[0][1] * m[1][0],
            ],
        ];
        Some(Self { inverse })
    }

    fn uv(&self, x: f32, y: f32) -> (f32, f32) {
        let r = &self.inverse;
        let w = r[2][0] * x + r[2][1] * y + r[2][2];
        (
            (r[0][0] * x + r[0][1] * y + r[0][2]) / w,
            (r[1][0] * x + r[1][1] * y + r[1][2]) / w,
        )
    }
}

/// The outline of a convex shape as four edge lines, each scaled so that
/// it gives the signed distance in pixels, positive inside.
struct Edges {
    lines: [(f32, f32, f32); 4],
    bounds: (i32, i32, i32, i32),
}

impl Edges {
    fn new(points: &[(f32, f32); 4], grow: f32, width: u32, height: u32) -> Option<Self> {
        let area: f32 = (0..4)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % 4]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum();
        if area.abs() < 0.5 {
            return None;
        }
        let sign = area.signum();
        let mut lines = [(0.0, 0.0, 0.0); 4];
        for (i, line) in lines.iter_mut().enumerate() {
            let (a, b) = (points[i], points[(i + 1) % 4]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-6);
            // Inside is to the left of each edge for a positive area.
            let (nx, ny) = (-dy * sign / len, dx * sign / len);
            *line = (nx, ny, -(nx * a.0 + ny * a.1));
        }
        let xs = points.iter().map(|p| p.0);
        let ys = points.iter().map(|p| p.1);
        let x0 = (xs.clone().fold(f32::MAX, f32::min) - grow - 1.0).floor().max(0.0) as i32;
        let x1 = (xs.fold(f32::MIN, f32::max) + grow + 1.0).ceil().min(width as f32) as i32;
        let y0 = (ys.clone().fold(f32::MAX, f32::min) - grow - 1.0).floor().max(0.0) as i32;
        let y1 = (ys.fold(f32::MIN, f32::max) + grow + 1.0).ceil().min(height as f32) as i32;
        (x0 < x1 && y0 < y1).then_some(Self {
            lines,
            bounds: (x0, y0, x1, y1),
        })
    }

    fn inside(&self, x: f32, y: f32) -> f32 {
        self.lines
            .iter()
            .map(|(a, b, c)| a * x + b * y + c)
            .fold(f32::MAX, f32::min)
    }

    /// The first and last pixel of row `py` that can be inside by more
    /// than `-margin`, so a row skips what is plainly outside.
    fn span(&self, py: i32, margin: f32) -> (i32, i32) {
        let (mut lo, mut hi) = (self.bounds.0 as f32, self.bounds.2 as f32);
        let y = py as f32 + 0.5;
        for &(a, b, c) in &self.lines {
            // a x + b y + c >= -margin
            let rest = b * y + c + margin;
            if a.abs() < 1e-6 {
                if rest < 0.0 {
                    return (0, 0);
                }
            } else if a > 0.0 {
                lo = lo.max(-rest / a - 0.5);
            } else {
                hi = hi.min(-rest / a + 0.5);
            }
        }
        (lo.floor().max(self.bounds.0 as f32) as i32, hi.ceil().min(self.bounds.2 as f32) as i32)
    }
}

/// Put `color` (0 to 1) over the pixel `px` with `alpha`.
fn blend(px: &mut [u8], bgra: bool, color: [f32; 3], alpha: f32) {
    let (r, b) = if bgra { (2, 0) } else { (0, 2) };
    let keep = 1.0 - alpha;
    let over = |dst: u8, src: f32| (src.clamp(0.0, 1.0) * 255.0 * alpha + f32::from(dst) * keep + 0.5) as u8;
    px[r] = over(px[r], color[0]);
    px[1] = over(px[1], color[1]);
    px[b] = over(px[b], color[2]);
    px[3] = (alpha * 255.0 + f32::from(px[3]) * keep + 0.5) as u8;
}

/// Run `row` on each row from `top` to `bottom` (its pixels, and its
/// number), the rows shared out between the machine's cores: a print near
/// the camera covers much of a screen, every pixel of it lit.
fn in_bands(raw: &mut Raw<'_>, (top, bottom): (i32, i32), row: impl Fn(&mut [u8], i32) + Sync) {
    let stride = raw.width as usize * 4;
    let (top, bottom) = (top.max(0) as usize, (bottom.max(0) as usize).min(raw.height as usize));
    if bottom <= top {
        return;
    }
    let rows = &mut raw.pixels[top * stride..bottom * stride];
    let count = bottom - top;
    let cores = std::thread::available_parallelism().map_or(1, usize::from).min(16);
    let per = count.div_ceil(cores).max(24);
    if per >= count {
        for (i, line) in rows.chunks_exact_mut(stride).enumerate() {
            row(line, (top + i) as i32);
        }
        return;
    }
    std::thread::scope(|scope| {
        for (band, lines) in rows.chunks_mut(per * stride).enumerate() {
            let row = &row;
            scope.spawn(move || {
                for (i, line) in lines.chunks_exact_mut(stride).enumerate() {
                    row(line, (top + band * per + i) as i32);
                }
            });
        }
    });
}

/// The board's eight corners, placed.
fn corners(board: &Board, pose: &Pose) -> [V3; 8] {
    let (w, h, t) = (board.width / 2.0, board.height, board.thickness / 2.0);
    let mut out = [V3::default(); 8];
    for (i, corner) in out.iter_mut().enumerate() {
        let x = if i & 1 == 0 { -w } else { w };
        let y = if i & 2 == 0 { -h } else { 0.0 };
        let z = if i & 4 == 0 { -t } else { t };
        *corner = pose.place(V3::new(x, y, z));
    }
    out
}

/// The six faces: corner indices for (0,0), (1,0), (1,1), (0,1), and what
/// each is. Front: z−; back: z+ seen from behind.
const FACES: [([usize; 4], u8); 6] = [
    ([0, 1, 3, 2], 0),
    ([5, 4, 6, 7], 1),
    ([4, 5, 1, 0], 2), // top: v runs from back to front
    ([2, 3, 7, 6], 3), // bottom: v from front to back
    ([4, 0, 2, 6], 4), // left: u from back to front
    ([1, 5, 7, 3], 5), // right: u from front to back
];

/// Where the print shows on screen, if any of it is in front of the camera.
pub fn outline(lens: &Lens, board: &Board, pose: &Pose) -> Option<[(f32, f32); 4]> {
    let c = corners(board, pose);
    if c.iter().any(|p| p.z < lens.focal * 0.05) {
        return None;
    }
    Some([0, 1, 3, 2].map(|i| lens.project(c[i])))
}

/// A soft shadow cast by the print onto what is behind it: its outline,
/// pushed down and away from the lamp, and blurred.
pub fn shadow(raw: &mut Raw<'_>, lens: &Lens, board: &Board, pose: &Pose, strength: f32) {
    let Some(points) = outline(lens, board, pose) else {
        return;
    };
    let tall = (points[3].1 - points[0].1).abs().max((points[2].1 - points[1].1).abs());
    let (dx, dy) = (tall * 0.035, tall * 0.07);
    let soft = (tall * 0.07).max(2.0);
    let points = points.map(|(x, y)| (x + dx, y + dy));
    let Some(edges) = Edges::new(&points, soft, raw.width, raw.height) else {
        return;
    };
    let strength = strength * pose.alpha;
    if strength <= 0.003 {
        return;
    }
    in_bands(raw, (edges.bounds.1, edges.bounds.3), |line, py| {
        let (x0, x1) = edges.span(py, soft);
        for px in x0..x1 {
            let d = edges.inside(px as f32 + 0.5, py as f32 + 0.5);
            let t = ((d + soft) / (2.0 * soft)).clamp(0.0, 1.0);
            let a = t * t * (3.0 - 2.0 * t) * strength;
            if a <= 0.002 {
                continue;
            }
            let pixel = &mut line[px as usize * 4..px as usize * 4 + 4];
            for c in &mut pixel[..3] {
                *c = (f32::from(*c) * (1.0 - a) + 0.5) as u8;
            }
            // Over a transparent canvas the shadow is shade of its own.
            let alpha = f32::from(pixel[3]);
            pixel[3] = (alpha + (255.0 - alpha) * a + 0.5).min(255.0) as u8;
        }
    });
}

/// Draw the print.
///
/// `flat` 1 shows the picture exactly as it is, unlit: as the wallpaper
/// it is about to become.
pub fn draw(raw: &mut Raw<'_>, lens: &Lens, board: &Board, pose: &Pose, picture: Option<&Texture>, look: &Look, flat: f32) {
    if pose.alpha <= 0.003 {
        return;
    }
    let c = corners(board, pose);
    if c.iter().any(|p| p.z < lens.focal * 0.05) {
        return;
    }
    let centre = c.iter().fold(V3::default(), |sum, p| sum + *p) * 0.125;
    for (index, kind) in FACES {
        let world = index.map(|i| c[i]);
        let u = world[1] - world[0];
        let v = world[3] - world[0];
        let normal = V3::new(
            u.y * v.z - u.z * v.y,
            u.z * v.x - u.x * v.z,
            u.x * v.y - u.y * v.x,
        )
        .norm();
        let middle = (world[0] + world[2]) * 0.5;
        // Outwards, away from the middle of the board.
        let normal = if normal.dot(middle - centre) < 0.0 { -normal } else { normal };
        // Only the faces turned towards the camera show.
        if normal.dot(-middle) <= 0.0 {
            continue;
        }
        let face = match kind {
            0 => Face::Front,
            1 => Face::Back,
            2 | 3 => Face::Edge { thickness_v: true },
            _ => Face::Edge { thickness_v: false },
        };
        draw_face(raw, lens, world, normal, face, board, pose, picture, look, flat);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_face(
    raw: &mut Raw<'_>,
    lens: &Lens,
    world: [V3; 4],
    normal: V3,
    face: Face,
    board: &Board,
    pose: &Pose,
    picture: Option<&Texture>,
    look: &Look,
    flat: f32,
) {
    let points = world.map(|p| lens.project(p));
    let (Some(quad), Some(edges)) = (Quad::new(points), Edges::new(&points, 0.0, raw.width, raw.height)) else {
        return;
    };
    let (u_axis, v_axis) = (world[1] - world[0], world[3] - world[0]);
    let across = {
        let d = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        d(points[0], points[1]).max(d(points[3], points[2]))
    };
    // The mat, as a share of each side.
    let mat_v = pose.mat.clamp(0.0, 0.3);
    let mat_u = mat_v * board.height / board.width;
    let level = picture.map(|texture| texture.level(across * (1.0 - 2.0 * mat_u)));
    // The picture keeps its shape inside the mat, cropped as a wallpaper
    // covering a screen is.
    let crop = picture.map_or((1.0, 1.0), |texture| {
        let (tw, th) = texture.size();
        let shown = board.width * (1.0 - 2.0 * mat_u) / (board.height * (1.0 - 2.0 * mat_v));
        let own = tw as f32 / th as f32;
        if shown > own { (1.0, own / shown) } else { (shown / own, 1.0) }
    });
    let lift = 1.0 - pose.dim;
    let bgra = raw.bgra;
    in_bands(raw, (edges.bounds.1, edges.bounds.3), |line, py| {
        let y = py as f32 + 0.5;
        let (x0, x1) = edges.span(py, 0.5);
        // The light changes slowly across a face: worked out every few
        // pixels and blended between, and not at all once it is flat.
        let lighting = |x: f32| -> (f32, f32) {
            if flat >= 0.999 {
                return (1.0, 0.0);
            }
            let (u, v) = quad.uv(x, y);
            let at_world = world[0] + u_axis * u.clamp(0.0, 1.0) + v_axis * v.clamp(0.0, 1.0);
            let to_lamp = (lens.lamp - at_world).norm();
            let to_eye = (-at_world).norm();
            let diffuse = normal.dot(to_lamp).max(0.0);
            let nh = normal.dot((to_lamp + to_eye).norm()).max(0.0);
            let facing = normal.dot(to_eye).max(0.0);
            let lit = 0.8 + 0.3 * diffuse;
            let shine = nh.powi(48) * 0.42 + nh.powi(6) * 0.05 + (1.0 - facing).powi(5) * 0.35;
            (lit + (1.0 - lit) * flat, shine * (1.0 - flat))
        };
        const EVERY: i32 = 8;
        let mut segment = (i32::MIN, (1.0, 0.0), (1.0, 0.0));
        for px in x0..x1 {
            let x = px as f32 + 0.5;
            let cover = (edges.inside(x, y) + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let start = px - (px - x0).rem_euclid(EVERY);
            if segment.0 != start {
                segment = (start, lighting(start as f32 + 0.5), lighting((start + EVERY) as f32 + 0.5));
            }
            let k = (px - start) as f32 / EVERY as f32;
            let (lit, shine) = (
                segment.1.0 + (segment.2.0 - segment.1.0) * k,
                segment.1.1 + (segment.2.1 - segment.1.1) * k,
            );
            let (u, v) = quad.uv(x, y);
            let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
            let (base, gloss) = match face {
                Face::Front => {
                    let in_picture = u > mat_u && u < 1.0 - mat_u && v > mat_v && v < 1.0 - mat_v;
                    if in_picture {
                        let (pu, pv) = (
                            0.5 + ((u - mat_u) / (1.0 - 2.0 * mat_u) - 0.5) * crop.0,
                            0.5 + ((v - mat_v) / (1.0 - 2.0 * mat_v) - 0.5) * crop.1,
                        );
                        (level.map_or(look.blank, |level| level.sample(pu, pv)), 1.0)
                    } else {
                        (look.paper, 0.2)
                    }
                }
                Face::Back => (look.paper.map(|c| c * 0.93), 0.15),
                Face::Edge { thickness_v } => {
                    // Paper either side of a dark core, as a mounted print.
                    let s = if thickness_v { v } else { u };
                    let core = (0.38..0.62).contains(&s);
                    (if core { look.core } else { look.paper }, 0.1)
                }
            };
            let light = lit * lift;
            let spec = gloss * shine * (1.0 - pose.dim * 0.8);
            let color = [
                base[0] * light + spec * look.sheen[0],
                base[1] * light + spec * look.sheen[1],
                base[2] * light + spec * look.sheen[2],
            ];
            blend(&mut line[px as usize * 4..px as usize * 4 + 4], bgra, color, cover * pose.alpha);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(w: u32, h: u32) -> Vec<u8> {
        vec![0; (w * h * 4) as usize]
    }

    #[test]
    fn the_homography_maps_corners_back_to_the_unit_square() {
        let points = [(10.0, 12.0), (90.0, 20.0), (80.0, 70.0), (5.0, 60.0)];
        let quad = Quad::new(points).unwrap();
        for ((x, y), (u, v)) in points.iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
            let got = quad.uv(*x, *y);
            assert!((got.0 - u).abs() < 1e-3 && (got.1 - v).abs() < 1e-3, "{got:?}");
        }
    }

    fn look() -> Look {
        Look {
            paper: [0.9, 0.88, 0.84],
            core: [0.2, 0.2, 0.2],
            sheen: [1.0, 1.0, 1.0],
            blank: [0.5, 0.5, 0.5],
        }
    }

    #[test]
    fn a_print_facing_the_camera_shows_its_picture_and_its_back_when_turned() {
        let (w, h) = (200u32, 120u32);
        let lens = Lens::new(w as f32, h as f32);
        let board = Board {
            width: 100.0,
            height: 60.0,
            thickness: 3.0,
        };
        // A red picture.
        let red = Texture::new(8, 8, [220, 20, 20, 255].repeat(64));
        let pose = Pose {
            at: V3::new(0.0, 30.0, lens.focal),
            alpha: 1.0,
            ..Pose::default()
        };
        let mut pixels = canvas(w, h);
        let mut raw = Raw {
            pixels: &mut pixels,
            width: w,
            height: h,
            bgra: false,
        };
        draw(&mut raw, &lens, &board, &pose, Some(&red), &look(), 0.0);
        let mid = ((60 * w + 100) * 4) as usize;
        assert!(pixels[mid] > 150 && pixels[mid + 1] < 80, "{:?}", &pixels[mid..mid + 4]);
        assert_eq!(pixels[3], 0, "the corner of the screen is untouched");

        // Turned right round: the paper back, not the picture.
        let mut pixels = canvas(w, h);
        let mut raw = Raw {
            pixels: &mut pixels,
            width: w,
            height: h,
            bgra: false,
        };
        let turned = Pose {
            yaw: std::f32::consts::PI,
            ..pose
        };
        draw(&mut raw, &lens, &board, &turned, Some(&red), &look(), 0.0);
        let p = &pixels[mid..mid + 4];
        assert!(p[1] > 150 && p[3] == 255, "{p:?}");
    }
}
