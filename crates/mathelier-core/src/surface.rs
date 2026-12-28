//! Draws surfaces `z = f(x, y)` into an image, in software. A depth buffer
//! makes surfaces hide and cut each other correctly, on every device.

use crate::document::format_number;
use crate::eval::Function2;
use serde::{Deserialize, Serialize};

/// The visible part of the x-y plane and the direction it is seen from. The
/// height follows the surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct View3 {
    pub xmin: f64,
    pub xmax: f64,
    pub ymin: f64,
    pub ymax: f64,
    /// Turn around the vertical axis, in radians.
    pub yaw: f64,
    /// 0 looks from the side, a quarter turn from above.
    pub pitch: f64,
}

impl Default for View3 {
    fn default() -> Self {
        Self { xmin: -5.0, xmax: 5.0, ymin: -5.0, ymax: 5.0, yaw: 0.6, pitch: 0.5 }
    }
}

impl View3 {
    /// The view with sensible angles, or nothing if the range is unusable.
    pub fn checked(mut self) -> Option<Self> {
        let ok = |lo: f64, hi: f64| {
            let far = lo.abs().max(hi.abs());
            (hi - lo).is_finite() && hi - lo > 1e-6 * far && hi - lo > 1e-9 && far < 1e9
        };
        if !ok(self.xmin, self.xmax) || !ok(self.ymin, self.ymax) || !(self.yaw + self.pitch).is_finite() {
            return None;
        }
        self.yaw = self.yaw.rem_euclid(std::f64::consts::TAU);
        self.pitch = self.pitch.clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
        Some(self)
    }
}

pub type Rgb = [u8; 3];

#[derive(Debug, Clone)]
pub struct Theme {
    pub paper: Rgb,
    pub ink: Rgb,
    pub grid: Rgb,
}

/// Everything needed to draw, independent of the document.
#[derive(Debug, Clone)]
pub struct Scene {
    pub view: View3,
    pub surfaces: Vec<(u64, Function2, Rgb)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Label {
    pub text: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pick {
    pub plot: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Cells along each side of a surface.
const CELLS: usize = 72;
/// Lines drawn on a surface along each side.
const LINES: f32 = 18.0;
/// Half the height of the box, whose half width is 1.
const HEIGHT: f64 = 0.75;
/// Distance of the eye; smaller exaggerates the perspective.
const EYE: f64 = 5.0;

type Vec3 = [f64; 3];

struct Camera {
    sin_yaw: f64,
    cos_yaw: f64,
    sin_pitch: f64,
    cos_pitch: f64,
    scale: f64,
    center: (f64, f64),
}

/// A position on the screen; `near` grows towards the eye.
#[derive(Debug, Clone, Copy, Default)]
struct Spot {
    x: f32,
    y: f32,
    near: f32,
}

impl Camera {
    fn new(view: &View3, width: usize, height: usize) -> Self {
        let (sin_yaw, cos_yaw) = view.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = view.pitch.sin_cos();
        let scale = (width as f64 * 0.285).min(height as f64 * 0.31);
        Self { sin_yaw, cos_yaw, sin_pitch, cos_pitch, scale, center: (width as f64 / 2.0, height as f64 * 0.46) }
    }

    fn away(&self, p: Vec3) -> f64 {
        let y = p[0] * self.sin_yaw + p[1] * self.cos_yaw;
        y * self.cos_pitch - p[2] * self.sin_pitch
    }

    fn spot(&self, p: Vec3) -> Spot {
        let right = p[0] * self.cos_yaw - p[1] * self.sin_yaw;
        let y = p[0] * self.sin_yaw + p[1] * self.cos_yaw;
        let up = y * self.sin_pitch + p[2] * self.cos_pitch;
        let near = 1.0 / (EYE + self.away(p));
        let k = self.scale * EYE * near;
        Spot {
            x: (self.center.0 + right * k) as f32,
            y: (self.center.1 - up * k) as f32,
            near: near as f32,
        }
    }
}

/// Heights on a grid, with the range that is worth showing.
struct Heights {
    z: Vec<Vec<f64>>,
    low: f64,
    high: f64,
}

fn at(lo: f64, hi: f64, i: usize) -> f64 {
    lo + (hi - lo) * i as f64 / CELLS as f64
}

fn heights(scene: &Scene) -> Heights {
    let v = &scene.view;
    let z: Vec<Vec<f64>> = scene
        .surfaces
        .iter()
        .map(|(_, f, _)| {
            let mut grid = Vec::with_capacity((CELLS + 1) * (CELLS + 1));
            for j in 0..=CELLS {
                for i in 0..=CELLS {
                    let (x, y) = (at(v.xmin, v.xmax, i), at(v.ymin, v.ymax, j));
                    let mut z = f.value(x, y);
                    if !z.is_finite() {
                        // Beside a single missing point, such as the centre
                        // of sin(r)/r, the value is still right.
                        z = f.value(x + (v.xmax - v.xmin) * 1e-7, y + (v.ymax - v.ymin) * 1e-7);
                    }
                    grid.push(z);
                }
            }
            grid
        })
        .collect();
    let mut all: Vec<f64> = z.iter().flatten().copied().filter(|z| z.is_finite()).collect();
    if all.is_empty() {
        return Heights { z, low: -1.0, high: 1.0 };
    }
    all.sort_by(f64::total_cmp);
    let (first, last) = (all[0], all[all.len() - 1]);
    let (low, high) = (all[all.len() / 50], all[(all.len() - 1) * 49 / 50]);
    // Poles are cut off, unless the extremes are not far out.
    let calm = last - first <= 6.0 * (high - low);
    let (mut low, mut high) = if calm { (first, last) } else { (low, high) };
    if high - low <= 1e-9 * high.abs().max(low.abs()).max(1e-9) {
        let margin = 1.0f64.max(high.abs() * 0.1);
        (low, high) = (low - margin, high + margin);
    }
    Heights { z, low, high }
}

/// Position in the box: x and y from -1 to 1, z from -HEIGHT to HEIGHT.
fn boxed(v: &View3, h: &Heights, x: f64, y: f64, z: f64) -> Vec3 {
    [
        2.0 * (x - v.xmin) / (v.xmax - v.xmin) - 1.0,
        2.0 * (y - v.ymin) / (v.ymax - v.ymin) - 1.0,
        (2.0 * (z - h.low) / (h.high - h.low) - 1.0) * HEIGHT,
    ]
}

#[derive(Clone, Copy, Default)]
struct Corner {
    spot: Spot,
    /// Height in the box, position on the grid of lines, brightness.
    values: [f32; 4],
    ok: bool,
}

fn corners(scene: &Scene, h: &Heights, index: usize, camera: &Camera) -> Vec<Corner> {
    let v = &scene.view;
    let side = CELLS + 1;
    let step = 2.0 / CELLS as f64;
    let grid = &h.z[index];
    // Far outside the box, the exact height no longer matters.
    let height = |i: usize, j: usize| {
        let z = grid[j * side + i];
        ((2.0 * (z - h.low) / (h.high - h.low) - 1.0) * HEIGHT).clamp(-20.0, 20.0)
    };
    let mut result = Vec::with_capacity(side * side);
    for j in 0..side {
        for i in 0..side {
            let z = height(i, j);
            if !z.is_finite() {
                result.push(Corner::default());
                continue;
            }
            let slope = |a: f64, b: f64, cells: usize| {
                let d = (b - a) / (cells as f64 * step);
                if d.is_finite() { d } else { 0.0 }
            };
            let (i0, i1) = (i.saturating_sub(1), (i + 1).min(CELLS));
            let (j0, j1) = (j.saturating_sub(1), (j + 1).min(CELLS));
            let dx = slope(height(i0, j), height(i1, j), i1 - i0);
            let dy = slope(height(i, j0), height(i, j1), j1 - j0);
            let length = (dx * dx + dy * dy + 1.0).sqrt();
            // Light from the upper left, the same for both faces.
            let light = ((0.45 * dx + 0.35 * dy + 0.82) / length).abs();
            let p = boxed(v, h, at(v.xmin, v.xmax, i), at(v.ymin, v.ymax, j), 0.0);
            result.push(Corner {
                spot: camera.spot([p[0], p[1], z]),
                values: [
                    z as f32,
                    i as f32 / CELLS as f32 * LINES,
                    j as f32 / CELLS as f32 * LINES,
                    light as f32,
                ],
                ok: true,
            });
        }
    }
    result
}

/// The triangles of a surface. Leaves out those that would connect the two
/// sides of a pole.
fn triangles(corners: &[Corner]) -> impl Iterator<Item = [Corner; 3]> + '_ {
    let side = CELLS + 1;
    let limit = HEIGHT as f32;
    (0..CELLS * CELLS * 2).filter_map(move |n| {
        let (i, j) = (n / 2 % CELLS, n / 2 / CELLS);
        let k = j * side + i;
        let t = if n % 2 == 0 { [k, k + 1, k + side + 1] } else { [k, k + side + 1, k + side] };
        let t = t.map(|k| corners[k]);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for c in &t {
            low = low.min(c.values[0]);
            high = high.max(c.values[0]);
        }
        let visible = low <= limit && high >= -limit;
        let torn = low < -limit && high > limit;
        (t.iter().all(|c| c.ok) && visible && !torn).then_some(t)
    })
}

/// Weights of the corners as functions of the position: `a*x + b*y + c`.
fn weights(t: &[Corner; 3]) -> Option<[[f32; 3]; 3]> {
    let [p, q, r] = t.map(|c| c.spot);
    let area = (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    if area.abs() < 1e-6 || !area.is_finite() {
        return None;
    }
    let edge = |a: Spot, b: Spot| {
        [(a.y - b.y) / area, (b.x - a.x) / area, (a.x * b.y - a.y * b.x) / area]
    };
    Some([edge(q, r), edge(r, p), edge(p, q)])
}

struct Canvas {
    width: usize,
    height: usize,
    color: Vec<Rgb>,
    near: Vec<f32>,
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t + 0.5) as u8)
}

impl Canvas {
    fn triangle(&mut self, t: &[Corner; 3], base: Rgb, theme: &Theme, line: f32) {
        let Some(w) = weights(t) else { return };
        let bounds = |v: [f32; 3], size: usize| {
            let low = v[0].min(v[1]).min(v[2]).max(0.0) as usize;
            let high = (v[0].max(v[1]).max(v[2]) + 1.0).clamp(0.0, size as f32) as usize;
            (low, high)
        };
        let (x0, x1) = bounds(t.map(|c| c.spot.x), self.width);
        let (y0, y1) = bounds(t.map(|c| c.spot.y), self.height);
        let near = t.map(|c| c.spot.near);
        // Lines keep their width on screen: how fast the grid position changes
        // from pixel to pixel.
        let spread = |k: usize| {
            let g = |axis: usize| (0..3).map(|c| w[c][axis] * t[c].values[k]).sum::<f32>();
            (g(0).powi(2) + g(1).powi(2)).sqrt().max(1e-6)
        };
        let (du, dv) = (spread(1), spread(2));
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            // The part of this row inside all three edges. Steep surfaces give
            // long thin triangles, whose surroundings are mostly empty.
            let (mut from, mut to) = (x0 as f32, x1 as f32);
            for e in &w {
                let rest = e[1] * py + e[2];
                if e[0] > 0.0 {
                    from = from.max(-rest / e[0] - 1.5);
                } else if e[0] < 0.0 {
                    to = to.min(-rest / e[0] + 1.5);
                }
            }
            for x in from as usize..to.max(0.0) as usize {
                let px = x as f32 + 0.5;
                let b: [f32; 3] = std::array::from_fn(|k| w[k][0] * px + w[k][1] * py + w[k][2]);
                if b[0] < -1e-5 || b[1] < -1e-5 || b[2] < -1e-5 {
                    continue;
                }
                let depth = b[0] * near[0] + b[1] * near[1] + b[2] * near[2];
                let at = y * self.width + x;
                if depth <= self.near[at] {
                    continue;
                }
                let value = |k: usize| {
                    (b[0] * near[0] * t[0].values[k] + b[1] * near[1] * t[1].values[k] + b[2] * near[2] * t[2].values[k])
                        / depth
                };
                let z = value(0);
                if z.abs() > HEIGHT as f32 + 1e-4 {
                    continue;
                }
                let light = value(3);
                let high = (z / HEIGHT as f32 + 1.0) / 2.0;
                // Higher is paler, so the shape reads even from above.
                let face = mix(mix([0, 0, 0], base, 0.5 + 0.5 * light), [255, 255, 255], 0.08 + 0.42 * high);
                let distance = |v: f32, d: f32| (v - v.round()).abs() / d;
                let from_line = distance(value(1), du).min(distance(value(2), dv));
                let ink = (line / 2.0 + 0.5 - from_line).clamp(0.0, 1.0) * 0.55;
                self.color[at] = mix(face, mix(base, theme.ink, 0.6), ink);
                self.near[at] = depth;
            }
        }
    }

    /// A smooth line that surfaces in front of it hide.
    fn line(&mut self, a: Spot, b: Spot, color: Rgb, width: f32) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt();
        if !(length > 1e-3) {
            return;
        }
        let reach = width / 2.0 + 1.0;
        let clamp = |v: f32, size: usize| v.clamp(0.0, size as f32) as usize;
        let steep = dy.abs() > dx.abs();
        let (main, cross) = if steep { ((a.y, b.y), self.width) } else { ((a.x, b.x), self.height) };
        let size = if steep { self.height } else { self.width };
        for m in clamp(main.0.min(main.1), size)..clamp(main.0.max(main.1) + 1.0, size) {
            let t = ((m as f32 + 0.5 - main.0) / (main.1 - main.0)).clamp(0.0, 1.0);
            let c = if steep { a.x + t * dx } else { a.y + t * dy };
            let slant = length / if steep { dy.abs() } else { dx.abs() };
            for n in clamp(c - reach * slant, cross)..clamp(c + reach * slant + 1.0, cross) {
                let from = (n as f32 + 0.5 - c).abs() / slant;
                let cover = (width / 2.0 + 0.5 - from).clamp(0.0, 1.0);
                let at = if steep { m * self.width + n } else { n * self.width + m };
                let near = a.near + t * (b.near - a.near);
                if cover > 0.0 && near * 0.999 > self.near[at] {
                    self.color[at] = mix(self.color[at], color, cover);
                }
            }
        }
    }

    /// Averages blocks of `n` by `n` pixels into RGBA bytes.
    fn write(&self, n: usize, out: &mut [u8]) {
        let (w, h) = (self.width / n, self.height / n);
        let count = (n * n) as u32;
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 3];
                for row in 0..n {
                    let start = (y * n + row) * self.width + x * n;
                    for c in &self.color[start..start + n] {
                        for k in 0..3 {
                            sum[k] += c[k] as u32;
                        }
                    }
                }
                let at = 4 * (y * w + x);
                for k in 0..3 {
                    out[at + k] = ((sum[k] + count / 2) / count) as u8;
                }
                out[at + 3] = 255;
            }
        }
    }
}

/// Round values inside a range: multiples of 1, 2 or 5 times a power of ten.
fn ticks(lo: f64, hi: f64) -> Vec<f64> {
    let rough = (hi - lo) / 5.0;
    let power = 10f64.powf(rough.log10().floor());
    let lead = rough / power;
    let step = power * if lead <= 1.0 { 1.0 } else if lead <= 2.0 { 2.0 } else if lead <= 5.0 { 5.0 } else { 10.0 };
    let (first, last) = ((lo / step - 1e-9).ceil() as i64, (hi / step + 1e-9).floor() as i64);
    (first..=last).map(|k| k as f64 * step).collect()
}

/// Draws the scene as RGBA bytes into `out`, which holds `width * height`
/// pixels, and returns the labels to write on top. `smooth` calculates that
/// many times more pixels in each direction; `density` scales the lines.
pub fn render(
    scene: &Scene,
    theme: &Theme,
    width: usize,
    height: usize,
    smooth: usize,
    density: f32,
    out: &mut [u8],
) -> Vec<Label> {
    assert!(out.len() >= width * height * 4 && smooth > 0);
    let (w, h) = (width * smooth, height * smooth);
    let mut canvas = Canvas { width: w, height: h, color: vec![theme.paper; w * h], near: vec![0.0; w * h] };
    let camera = Camera::new(&scene.view, w, h);
    let heights = heights(scene);
    let line = density * smooth as f32;
    for (i, (_, _, color)) in scene.surfaces.iter().enumerate() {
        let corners = corners(scene, &heights, i, &camera);
        for t in triangles(&corners) {
            canvas.triangle(&t, *color, theme, line);
        }
    }
    let labels = axes(scene, &heights, &camera, theme, line, &mut canvas);
    canvas.write(smooth, out);
    let n = smooth as f32;
    labels.into_iter().map(|l| Label { x: l.x / n, y: l.y / n, ..l }).collect()
}

/// The floor with its grid, the edges of the box, and labels along the edges
/// that face the viewer.
fn axes(scene: &Scene, h: &Heights, camera: &Camera, theme: &Theme, line: f32, canvas: &mut Canvas) -> Vec<Label> {
    let v = &scene.view;
    let mut labels = Vec::new();
    // From below, the ceiling takes the place of the floor.
    let floor = if v.pitch >= 0.0 { -HEIGHT } else { HEIGHT };
    let (tx, ty) = (ticks(v.xmin, v.xmax), ticks(v.ymin, v.ymax));
    let px = |x: f64| boxed(v, h, x, v.ymin, 0.0)[0];
    let py = |y: f64| boxed(v, h, v.xmin, y, 0.0)[1];
    for x in &tx {
        canvas.line(camera.spot([px(*x), -1.0, floor]), camera.spot([px(*x), 1.0, floor]), theme.grid, line);
    }
    for y in &ty {
        canvas.line(camera.spot([-1.0, py(*y), floor]), camera.spot([1.0, py(*y), floor]), theme.grid, line);
    }
    for s in [-1.0, 1.0] {
        canvas.line(camera.spot([-1.0, s, floor]), camera.spot([1.0, s, floor]), theme.ink, line);
        canvas.line(camera.spot([s, -1.0, floor]), camera.spot([s, 1.0, floor]), theme.ink, line);
    }

    // The nearer of two opposite edges carries the labels.
    let front_y = if camera.away([0.0, -1.0, floor]) < camera.away([0.0, 1.0, floor]) { -1.0 } else { 1.0 };
    let front_x = if camera.away([-1.0, 0.0, floor]) < camera.away([1.0, 0.0, floor]) { -1.0 } else { 1.0 };
    let mut label = |text: String, p: Vec3| {
        let s = camera.spot(p);
        labels.push(Label { text, x: s.x, y: s.y });
    };
    let out = 1.16;
    for x in &tx {
        label(format_number(*x, 4), [px(*x), front_y * out, floor]);
    }
    for y in &ty {
        label(format_number(*y, 4), [front_x * out, py(*y), floor]);
    }
    label("x".into(), [0.0, front_y * 1.36, floor]);
    label("y".into(), [front_x * 1.36, 0.0, floor]);

    // Heights along the upright edge that is furthest left. From above, it
    // would shrink to a point.
    if camera.cos_pitch > 0.25 {
        let edges = [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]];
        let left = |e: &[f64; 2]| camera.spot([e[0], e[1], 0.0]).x;
        let e = edges.into_iter().min_by(|a, b| left(a).total_cmp(&left(b))).expect("four edges");
        canvas.line(camera.spot([e[0], e[1], -HEIGHT]), camera.spot([e[0], e[1], HEIGHT]), theme.ink, line);
        let mut upright = |text: String, z: f64| {
            let s = camera.spot([e[0], e[1], z]);
            labels.push(Label { text, x: s.x - 0.1 * camera.scale as f32, y: s.y });
        };
        for z in ticks(h.low, h.high) {
            upright(format_number(z, 4), boxed(v, h, 0.0, 0.0, z)[2]);
        }
        upright("z".into(), HEIGHT * 1.2);
    }
    labels
}

/// The point of a surface seen at a pixel.
pub fn pick(scene: &Scene, width: usize, height: usize, x: f32, y: f32) -> Option<Pick> {
    let camera = Camera::new(&scene.view, width, height);
    let heights = heights(scene);
    let v = &scene.view;
    let mut best: Option<(f32, usize, f32, f32)> = None;
    for index in 0..scene.surfaces.len() {
        let corners = corners(scene, &heights, index, &camera);
        for t in triangles(&corners) {
            let Some(w) = weights(&t) else { continue };
            let b: [f32; 3] = std::array::from_fn(|k| w[k][0] * x + w[k][1] * y + w[k][2]);
            if b.iter().any(|b| *b < 0.0) {
                continue;
            }
            let near: f32 = (0..3).map(|k| b[k] * t[k].spot.near).sum();
            let value = |n: usize| (0..3).map(|k| b[k] * t[k].spot.near * t[k].values[n]).sum::<f32>() / near;
            if value(0).abs() <= HEIGHT as f32 && best.is_none_or(|best| near > best.0) {
                best = Some((near, index, value(1) / LINES, value(2) / LINES));
            }
        }
    }
    let (_, index, u, w) = best?;
    let (id, f, _) = &scene.surfaces[index];
    let (x, y) = (v.xmin + u as f64 * (v.xmax - v.xmin), v.ymin + w as f64 * (v.ymax - v.ymin));
    let z = f.value(x, y);
    z.is_finite().then_some(Pick { plot: *id, x, y, z })
}

/// Where a point of the plane at height `z` appears on the screen, unless it
/// is outside the box.
pub fn locate(scene: &Scene, width: usize, height: usize, x: f64, y: f64, z: f64) -> Option<(f32, f32)> {
    let p = boxed(&scene.view, &heights(scene), x, y, z);
    let inside = p[0].abs() <= 1.0001 && p[1].abs() <= 1.0001 && p[2].abs() <= HEIGHT * 1.0001;
    let s = Camera::new(&scene.view, width, height).spot(p);
    inside.then_some((s.x, s.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{compile2, Definitions};

    const RED: Rgb = [200, 40, 30];
    const BLUE: Rgb = [30, 90, 200];
    const N: usize = 400;

    fn theme() -> Theme {
        Theme { paper: [255, 255, 255], ink: [0, 0, 0], grid: [200, 200, 200] }
    }

    fn scene(texts: &[&str], view: View3) -> Scene {
        let colors = [RED, BLUE];
        let surfaces = texts
            .iter()
            .enumerate()
            .map(|(i, t)| (i as u64, compile2(t, &Definitions::new()).unwrap(), colors[i]))
            .collect();
        Scene { view, surfaces }
    }

    fn draw(s: &Scene) -> (Vec<u8>, Vec<Label>) {
        let mut out = vec![0; N * N * 4];
        let labels = render(s, &theme(), N, N, 1, 1.5, &mut out);
        (out, labels)
    }

    /// 'r' for reddish, 'b' for bluish, '.' for neither.
    fn hue(image: &[u8], x: usize, y: usize) -> char {
        let c = &image[4 * (y * N + x)..];
        let (r, b) = (c[0] as i32, c[2] as i32);
        if r > b + 25 { 'r' } else if b > r + 25 { 'b' } else { '.' }
    }

    fn above() -> View3 {
        View3 { yaw: 0.0, pitch: 1.6, ..View3::default() }.checked().unwrap()
    }

    #[test]
    fn nearer_surfaces_hide_others_whatever_the_order() {
        for (texts, top) in [(["1", "0"], 'r'), (["0", "1"], 'b')] {
            assert_eq!(hue(&draw(&scene(&texts, above())).0, N / 2 + 5, N / 2 + 5), top);
            let below = View3 { pitch: -1.6, ..above() }.checked().unwrap();
            assert_ne!(hue(&draw(&scene(&texts, below)).0, N / 2 + 5, N / 2 + 5), top);
        }
    }

    #[test]
    fn crossing_surfaces_cut_each_other() {
        // From above, x > 0 shows the surface z = x, and x < 0 the surface z = -x.
        let image = draw(&scene(&["x", "-x"], above())).0;
        assert_eq!(hue(&image, N * 2 / 3 + 3, N / 2 + 5), 'r');
        assert_eq!(hue(&image, N / 3 + 3, N / 2 + 5), 'b');
    }

    #[test]
    fn picking_finds_the_point_under_the_finger() {
        let v = View3::default();
        for text in ["x^2-y^2", "sin(x)*cos(y)", "3"] {
            let s = scene(&[text], v);
            let p = pick(&s, N, N, 200.0, 190.0).unwrap_or_else(|| panic!("{text}"));
            let (x, y) = locate(&s, N, N, p.x, p.y, p.z).unwrap();
            assert!((x - 200.0).abs() < 2.0 && (y - 190.0).abs() < 2.0, "{text}: {x} {y}");
        }
        assert_eq!(pick(&scene(&["3"], v), N, N, 2.0, 2.0), None);
        // The nearer of two surfaces is picked.
        let p = pick(&scene(&["0", "1"], above()), N, N, 200.0, 184.0).unwrap();
        assert_eq!((p.plot, p.z), (1, 1.0));
        assert!(p.x.abs() < 0.1 && p.y.abs() < 0.1);
    }

    #[test]
    fn poles_are_cut_and_gaps_stay_open() {
        let h = heights(&scene(&["1/(x^2+y^2)"], View3::default()));
        assert!(h.high < 50.0, "{}", h.high);
        let h = heights(&scene(&["100*x"], View3::default()));
        assert_eq!((h.low, h.high), (-500.0, 500.0), "no pole, nothing cut");
        // Only defined for x > 0.
        let image = draw(&scene(&["sqrt(x)"], above())).0;
        assert_eq!(hue(&image, N * 2 / 3 + 3, N / 2 + 5), 'r');
        assert_eq!(hue(&image, N / 3 + 3, N / 2 + 5), '.');
        // No wall between the two sides of 1/x.
        let s = scene(&["1/x"], View3::default());
        let c = corners(&s, &heights(&s), 0, &Camera::new(&s.view, N, N));
        assert!(triangles(&c).all(|t| t.iter().any(|c| c.values[0].abs() < 20.0)));
    }

    #[test]
    fn labels_name_the_axes() {
        let (_, labels) = draw(&scene(&["x*y"], View3::default()));
        let texts: Vec<&str> = labels.iter().map(|l| l.text.as_str()).collect();
        for t in ["x", "y", "z", "-4", "0", "4", "20"] {
            assert!(texts.contains(&t), "{t} in {texts:?}");
        }
        assert!(labels.iter().all(|l| l.x > 0.0 && l.x < N as f32 && l.y > 0.0 && l.y < N as f32), "{labels:?}");
    }

    #[test]
    fn strange_input_does_no_harm() {
        for text in ["0/0", "exp(exp(x*y))", "1e300*x*y", "ln(-1-x^2)", "tan(x*y)", "Gamma(x)*y"] {
            for pitch in [-1.6, 0.0, 0.5, 1.6] {
                draw(&scene(&[text], View3 { pitch, ..View3::default() }.checked().unwrap()));
            }
        }
        draw(&Scene { view: View3::default(), surfaces: vec![] });
        assert!(View3 { xmax: f64::NAN, ..View3::default() }.checked().is_none());
        assert!(View3 { xmax: -5.0, ..View3::default() }.checked().is_none());
        assert!(View3 { yaw: f64::INFINITY, ..View3::default() }.checked().is_none());
    }
}
