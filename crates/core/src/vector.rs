//! Application icons given as constant path data, drawn in one theme color.
//!
//! This is the `d` attribute of an SVG `<path>` with its paint, not an SVG
//! document: there are no elements, transforms, gradients or colors.

use crate::{Kind, Style, Ui, media::Raster};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash, Hasher},
};

/// How the stroke ends, as SVG `stroke-linecap`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// How stroke segments meet, as SVG `stroke-linejoin`. Miter joins longer
/// than four times the width become bevels, which is the SVG default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VectorPaint {
    /// Nonzero winding, the SVG default.
    Fill,
    EvenOdd,
    /// The width is in view box units.
    Stroke {
        width: f64,
        cap: LineCap,
        join: LineJoin,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorPath {
    /// SVG path data: `M L H V C S Q T A Z`, absolute and relative.
    pub d: &'static str,
    pub paint: VectorPaint,
}

impl VectorPath {
    pub const fn fill(d: &'static str) -> Self {
        Self {
            d,
            paint: VectorPaint::Fill,
        }
    }
    pub const fn even_odd(d: &'static str) -> Self {
        Self {
            d,
            paint: VectorPaint::EvenOdd,
        }
    }
    pub const fn stroke(d: &'static str, width: f64, cap: LineCap, join: LineJoin) -> Self {
        Self {
            d,
            paint: VectorPaint::Stroke { width, cap, join },
        }
    }
}

/// An application icon for [`Ui::icon`] and every option that takes one. It
/// follows the style color of the item and is drawn at the display's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorIcon {
    /// `[min x, min y, width, height]`, as SVG `viewBox`. The icon keeps its
    /// aspect ratio and is centered in the item.
    pub view_box: [f64; 4],
    pub paths: &'static [VectorPath],
}

/// Why an icon cannot be drawn. An invalid icon draws nothing at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorError {
    /// The view box is not finite or has no area.
    ViewBox,
    /// There are no paths.
    Empty,
    /// The stroke width of this path is not a positive number.
    Width { path: usize },
    /// The data of this path cannot be read at this byte.
    Data { path: usize, offset: usize },
}

impl std::fmt::Display for VectorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ViewBox => f.write_str("invalid view box"),
            Self::Empty => f.write_str("no paths"),
            Self::Width { path } => write!(f, "invalid stroke width in path {path}"),
            Self::Data { path, offset } => {
                write!(f, "invalid data in path {path} at byte {offset}")
            }
        }
    }
}

impl std::error::Error for VectorError {}

/// What [`Ui::icon`] accepts: an icon name, an [`Icon`](crate::Icon) or a
/// [`VectorIcon`].
pub trait IconSource {
    #[doc(hidden)]
    fn add_icon(self, ui: &mut Ui, rect: [i32; 4], style: Style);
}

impl<T: AsRef<str>> IconSource for T {
    fn add_icon(self, ui: &mut Ui, rect: [i32; 4], style: Style) {
        ui.named_icon(rect, self.as_ref(), style);
    }
}

impl IconSource for VectorIcon {
    fn add_icon(self, ui: &mut Ui, rect: [i32; 4], style: Style) {
        let name = self.with_key(str::to_owned);
        if ui.vector_icon(&name).is_none() {
            ui.vectors.push(self);
        }
        ui.named_icon(rect, name, style);
    }
}

/// Prefix of the icon names that stand for application vector icons.
const PREFIX: &str = "onbit.vector:";

impl Ui {
    pub(crate) fn named_icon(&mut self, r: [i32; 4], name: impl Into<String>, s: Style) {
        self.add(r, "", crate::Action::none(), Kind::Icon(name.into(), s))
    }
    /// The vector icon behind the name of a [`Kind::Icon`] item.
    pub fn vector_icon(&self, name: &str) -> Option<VectorIcon> {
        if !name.starts_with(PREFIX) {
            return None;
        }
        self.vectors
            .iter()
            .copied()
            .find(|icon| icon.with_key(|key| key == name))
    }
}

pub(crate) fn is_vector_name(name: &str) -> bool {
    name.starts_with(PREFIX)
}

type Point = (f64, f64);

struct Sub {
    points: Vec<Point>,
    closed: bool,
}

// Path slices are immutable and static. Their address and length can
// identify a previously hashed slice on this thread. The public item name
// still depends only on the contents and the exact bits of the view box.
type Source = (*const [VectorPath], [u64; 4]);
thread_local! {
    static NAMES: RefCell<HashMap<Source, String>> = RefCell::default();
}

impl VectorIcon {
    fn with_key<T>(&self, read: impl FnOnce(&str) -> T) -> T {
        NAMES.with_borrow_mut(|names| {
            let source = (
                self.paths as *const [VectorPath],
                self.view_box.map(f64::to_bits),
            );
            if let Some(name) = names.get(&source) {
                return read(name);
            }
            if names.len() >= 256 {
                names.clear();
            }
            read(names.entry(source).or_insert_with(|| self.key()))
        })
    }
    /// The name carries the content, so that items with different icons never
    /// compare equal and native views are replaced when the data changes.
    fn key(&self) -> String {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.view_box.map(f64::to_bits).hash(&mut hash);
        for path in self.paths {
            path.d.hash(&mut hash);
            match path.paint {
                VectorPaint::Fill => 0u8.hash(&mut hash),
                VectorPaint::EvenOdd => 1u8.hash(&mut hash),
                VectorPaint::Stroke { width, cap, join } => {
                    (2u8, width.to_bits(), cap, join).hash(&mut hash)
                }
            }
        }
        format!("{PREFIX}{:016x}", hash.finish())
    }

    /// Check constant data, for example in a test of the application.
    pub fn validate(&self) -> Result<(), VectorError> {
        let [x, y, w, h] = self.view_box;
        if !([x, y, w, h].iter().all(|n| n.is_finite()) && w > 0. && h > 0.) {
            return Err(VectorError::ViewBox);
        }
        if self.paths.is_empty() {
            return Err(VectorError::Empty);
        }
        for (index, path) in self.paths.iter().enumerate() {
            if let VectorPaint::Stroke { width, .. } = path.paint
                && !(width.is_finite() && width > 0.)
            {
                return Err(VectorError::Width { path: index });
            }
            flatten(path.d, 1.).map_err(|offset| VectorError::Data {
                path: index,
                offset,
            })?;
        }
        Ok(())
    }

    /// Anti-aliased pixels of the icon in `rgb`, at a size in device pixels.
    /// Sizes are limited to 1..=1024.
    pub fn rasterize(&self, width: usize, height: usize, rgb: u32) -> Result<Raster, VectorError> {
        self.validate()?;
        let (width, height) = (width.clamp(1, 1024), height.clamp(1, 1024));
        let [vx, vy, vw, vh] = self.view_box;
        let scale = (width as f64 / vw).min(height as f64 / vh);
        let dx = (width as f64 - vw * scale) / 2. - vx * scale;
        let dy = (height as f64 - vh * scale) / 2. - vy * scale;
        let place = |(x, y): Point| (x * scale + dx, y * scale + dy);
        let mut alpha = vec![0f64; width * height];
        for (index, path) in self.paths.iter().enumerate() {
            let subs = flatten(path.d, scale).map_err(|offset| VectorError::Data {
                path: index,
                offset,
            })?;
            let subs = subs.into_iter().map(|sub| Sub {
                points: sub.points.into_iter().map(place).collect(),
                closed: sub.closed,
            });
            let (polygons, even_odd): (Vec<Vec<Point>>, bool) = match path.paint {
                VectorPaint::Fill => (subs.map(|s| s.points).collect(), false),
                VectorPaint::EvenOdd => (subs.map(|s| s.points).collect(), true),
                VectorPaint::Stroke { width, cap, join } => {
                    let mut out = Vec::new();
                    for sub in subs {
                        outline(sub, width * scale / 2., cap, join, &mut out);
                    }
                    (out, false)
                }
            };
            cover(&polygons, even_odd, width, height, &mut alpha);
        }
        let [_, r, g, b] = rgb.to_be_bytes();
        let pixels = alpha
            .into_iter()
            .flat_map(|a| [r, g, b, (a.clamp(0., 1.) * 255.).round() as u8])
            .collect();
        Ok(Raster::from_rgba(width, height, pixels).expect("bounded size"))
    }
}

struct Data<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Data<'_> {
    fn skip(&mut self) {
        while self
            .bytes
            .get(self.at)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b',')
        {
            self.at += 1;
        }
    }
    fn digits(&mut self) -> bool {
        let start = self.at;
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        self.at > start
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }
    fn number(&mut self) -> Result<f64, usize> {
        self.skip();
        let start = self.at;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.at += 1;
        }
        let mut any = self.digits();
        if self.peek() == Some(b'.') {
            self.at += 1;
            any |= self.digits();
        }
        if !any {
            return Err(start);
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !self.digits() {
                return Err(start);
            }
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            // Far outside any view box, and the arithmetic stays finite.
            .filter(|n| n.abs() <= 1e6)
            .ok_or(start)
    }
    /// Arc flags may be written without separators.
    fn flag(&mut self) -> Result<bool, usize> {
        self.skip();
        let flag = match self.peek() {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err(self.at),
        };
        self.at += 1;
        Ok(flag)
    }
}

/// Line segments of the path in view box units. `scale` sets how finely curves
/// are cut. The error is the byte offset of the first unreadable part.
fn flatten(d: &str, scale: f64) -> Result<Vec<Sub>, usize> {
    let mut data = Data {
        bytes: d.as_bytes(),
        at: 0,
    };
    let mut subs: Vec<Sub> = Vec::new();
    let (mut pen, mut start) = ((0., 0.), (0., 0.));
    // The last control point of a cubic or quadratic, for S and T.
    let (mut cubic, mut quad): (Option<Point>, Option<Point>) = (None, None);
    let mut command = 0u8;
    // Whether the next segment opens a new subpath.
    let mut open = false;
    loop {
        data.skip();
        let Some(next) = data.peek() else { break };
        if next.is_ascii_alphabetic() {
            if subs.is_empty() && !matches!(next, b'M' | b'm') {
                return Err(data.at);
            }
            command = next;
            data.at += 1;
        } else if matches!(command, 0 | b'Z' | b'z') {
            return Err(data.at);
        }
        let relative = command.is_ascii_lowercase();
        let origin = if relative { pen } else { (0., 0.) };
        let point = |data: &mut Data| -> Result<Point, usize> {
            let x = data.number()?;
            let y = data.number()?;
            Ok((origin.0 + x, origin.1 + y))
        };
        let kind = command.to_ascii_uppercase();
        if kind == b'M' {
            pen = point(&mut data)?;
            start = pen;
            subs.push(Sub {
                points: vec![pen],
                closed: false,
            });
            open = false;
            (cubic, quad) = (None, None);
            // Further pairs are line segments.
            command = if relative { b'l' } else { b'L' };
            continue;
        }
        if kind == b'Z' {
            if let Some(sub) = subs.last_mut() {
                sub.closed = true;
            }
            pen = start;
            open = true;
            (cubic, quad) = (None, None);
            continue;
        }
        if open {
            subs.push(Sub {
                points: vec![pen],
                closed: false,
            });
            open = false;
        }
        let out = &mut subs.last_mut().expect("M comes first").points;
        let (mut next_cubic, mut next_quad) = (None, None);
        let reflect = |c: Option<Point>| c.map_or(pen, |c| (2. * pen.0 - c.0, 2. * pen.1 - c.1));
        match kind {
            b'L' => {
                pen = point(&mut data)?;
                out.push(pen);
            }
            b'H' => {
                pen.0 = origin.0 + data.number()?;
                out.push(pen);
            }
            b'V' => {
                pen.1 = origin.1 + data.number()?;
                out.push(pen);
            }
            b'C' | b'S' => {
                let a = if kind == b'C' {
                    point(&mut data)?
                } else {
                    reflect(cubic)
                };
                let b = point(&mut data)?;
                let end = point(&mut data)?;
                curve([pen, a, b, end], scale, out);
                next_cubic = Some(b);
                pen = end;
            }
            b'Q' | b'T' => {
                let c = if kind == b'Q' {
                    point(&mut data)?
                } else {
                    reflect(quad)
                };
                let end = point(&mut data)?;
                let toward = |from: Point| {
                    (
                        from.0 + (c.0 - from.0) * 2. / 3.,
                        from.1 + (c.1 - from.1) * 2. / 3.,
                    )
                };
                curve([pen, toward(pen), toward(end), end], scale, out);
                next_quad = Some(c);
                pen = end;
            }
            b'A' => {
                let radii = (data.number()?, data.number()?);
                let turn = data.number()?;
                let large = data.flag()?;
                let sweep = data.flag()?;
                let end = point(&mut data)?;
                arc(pen, end, radii, turn, (large, sweep), scale, out);
                pen = end;
            }
            _ => return Err(data.at.saturating_sub(1)),
        }
        (cubic, quad) = (next_cubic, next_quad);
    }
    if subs.is_empty() {
        return Err(0);
    }
    Ok(subs)
}

/// Steps for a shape of about `length` view box units.
fn steps(length: f64, scale: f64) -> usize {
    ((length * scale / 1.5).ceil() as usize).clamp(4, 96)
}

fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn curve([a, b, c, d]: [Point; 4], scale: f64, out: &mut Vec<Point>) {
    let n = steps(distance(a, b) + distance(b, c) + distance(c, d), scale);
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1. - t;
        let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
        out.push((
            w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0,
            w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1,
        ));
    }
}

/// Endpoint to center conversion of the SVG specification, appendix B.2.4.
fn arc(
    from: Point,
    to: Point,
    (rx, ry): (f64, f64),
    turn: f64,
    (large, sweep): (bool, bool),
    scale: f64,
    out: &mut Vec<Point>,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0. || ry == 0. || from == to {
        out.push(to);
        return;
    }
    let (sin, cos) = turn.to_radians().sin_cos();
    let (hx, hy) = ((from.0 - to.0) / 2., (from.1 - to.1) / 2.);
    let (x, y) = (cos * hx + sin * hy, -sin * hx + cos * hy);
    let grow = (x / rx).powi(2) + (y / ry).powi(2);
    if grow > 1. {
        rx *= grow.sqrt();
        ry *= grow.sqrt();
    }
    let denominator = (rx * y).powi(2) + (ry * x).powi(2);
    let mut k = (((rx * ry).powi(2) - denominator) / denominator)
        .max(0.)
        .sqrt();
    if large == sweep {
        k = -k;
    }
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let center = (
        cos * cx - sin * cy + (from.0 + to.0) / 2.,
        sin * cx + cos * cy + (from.1 + to.1) / 2.,
    );
    let first = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut span = ((-y - cy) / ry).atan2((-x - cx) / rx) - first;
    if sweep && span < 0. {
        span += std::f64::consts::TAU;
    } else if !sweep && span > 0. {
        span -= std::f64::consts::TAU;
    }
    let n = steps(span.abs() * rx.max(ry), scale);
    for i in 1..n {
        let (s, c) = (first + span * i as f64 / n as f64).sin_cos();
        out.push((
            center.0 + cos * rx * c - sin * ry * s,
            center.1 + sin * rx * c + cos * ry * s,
        ));
    }
    out.push(to);
}

/// Add a polygon with positive area, so that the nonzero rule unites them.
fn add(out: &mut Vec<Vec<Point>>, mut polygon: Vec<Point>) {
    let area: f64 = (0..polygon.len())
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    if area < 0. {
        polygon.reverse();
    }
    out.push(polygon);
}

fn disc(center: Point, radius: f64) -> Vec<Point> {
    let n = ((radius * 4.).ceil() as usize).clamp(8, 64);
    (0..n)
        .map(|i| {
            let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
            (center.0 + radius * c, center.1 + radius * s)
        })
        .collect()
}

/// The polygons whose union is the stroke of one subpath.
fn outline(sub: Sub, half: f64, cap: LineCap, join: LineJoin, out: &mut Vec<Vec<Point>>) {
    let mut points = sub.points;
    // A subpath without a segment, as a lone `M`, is not stroked.
    if points.len() < 2 && !sub.closed {
        return;
    }
    points.dedup_by(|a, b| distance(*a, *b) < 1e-6);
    if sub.closed && points.len() > 1 && distance(points[0], points[points.len() - 1]) < 1e-6 {
        points.pop();
    }
    if points.len() == 1 {
        let (x, y) = points[0];
        match cap {
            LineCap::Butt => {}
            LineCap::Round => add(out, disc((x, y), half)),
            LineCap::Square => add(
                out,
                vec![
                    (x - half, y - half),
                    (x + half, y - half),
                    (x + half, y + half),
                    (x - half, y + half),
                ],
            ),
        }
        return;
    }
    let closed = sub.closed;
    let count = points.len();
    let segments = if closed { count } else { count - 1 };
    let direction = |i: usize| {
        let (a, b) = (points[i % count], points[(i + 1) % count]);
        let length = distance(a, b);
        ((b.0 - a.0) / length, (b.1 - a.1) / length)
    };
    for i in 0..segments {
        let (ux, uy) = direction(i);
        let (mut a, mut b) = (points[i], points[(i + 1) % count]);
        if !closed && cap == LineCap::Square {
            if i == 0 {
                a = (a.0 - ux * half, a.1 - uy * half);
            }
            if i + 1 == segments {
                b = (b.0 + ux * half, b.1 + uy * half);
            }
        }
        let (nx, ny) = (-uy * half, ux * half);
        add(
            out,
            vec![
                (a.0 + nx, a.1 + ny),
                (b.0 + nx, b.1 + ny),
                (b.0 - nx, b.1 - ny),
                (a.0 - nx, a.1 - ny),
            ],
        );
    }
    let joints = if closed { 0..count } else { 1..count - 1 };
    for i in joints {
        let v = points[i];
        let (ax, ay) = direction((i + count - 1) % count);
        let (bx, by) = direction(i);
        let cross = ax * by - ay * bx;
        let dot = ax * bx + ay * by;
        if join == LineJoin::Round {
            // Nearly straight joints of a flattened curve need no disc.
            if dot < 0.995 {
                add(out, disc(v, half));
                continue;
            }
        }
        if cross.abs() < 1e-9 {
            continue;
        }
        let side = if cross > 0. { -half } else { half };
        let a = (v.0 - ay * side, v.1 + ax * side);
        let b = (v.0 - by * side, v.1 + bx * side);
        // The miter length over the width is 1 / cos(half the turn).
        if join == LineJoin::Miter && (1. + dot) / 2. >= 1. / 16. {
            let k = side / (1. + dot);
            let tip = (v.0 - (ay + by) * k, v.1 + (ax + bx) * k);
            add(out, vec![v, a, tip, b]);
        } else {
            add(out, vec![v, a, b]);
        }
    }
    if !closed && cap == LineCap::Round {
        add(out, disc(points[0], half));
        add(out, disc(points[count - 1], half));
    }
}

/// Scanline coverage, exact across a row and sampled down it, laid over `alpha`.
fn cover(polygons: &[Vec<Point>], even_odd: bool, width: usize, height: usize, alpha: &mut [f64]) {
    const SAMPLES: usize = 8;
    let mut edges = Vec::new();
    for polygon in polygons {
        for i in 0..polygon.len() {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            if a.1 != b.1 {
                let (top, bottom, wind) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
                edges.push((top, bottom, wind));
            }
        }
    }
    let mut row = vec![0.; width];
    let mut hits: Vec<(f64, i32)> = Vec::new();
    for y in 0..height {
        row.fill(0.);
        for sample in 0..SAMPLES {
            let line = y as f64 + (sample as f64 + 0.5) / SAMPLES as f64;
            hits.clear();
            hits.extend(
                edges
                    .iter()
                    .filter(|(top, bottom, _)| top.1 <= line && line < bottom.1)
                    .map(|&(top, bottom, wind)| {
                        let t = (line - top.1) / (bottom.1 - top.1);
                        (top.0 + (bottom.0 - top.0) * t, wind)
                    }),
            );
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            for pair in hits.windows(2) {
                winding += pair[0].1;
                let inside = if even_odd {
                    winding % 2 != 0
                } else {
                    winding != 0
                };
                let (from, to) = (pair[0].0.max(0.), pair[1].0.min(width as f64));
                if inside && from < to {
                    let first = from as usize;
                    let last = (to.ceil() as usize).min(width);
                    for (x, value) in (first..last).zip(&mut row[first..last]) {
                        let part = to.min(x as f64 + 1.) - from.max(x as f64);
                        *value += part.max(0.) / SAMPLES as f64;
                    }
                }
            }
        }
        for (x, part) in row.iter().enumerate() {
            let under = &mut alpha[y * width + x];
            *under += part.min(1.) * (1. - *under);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Icon, Theme};

    const SQUARE: VectorIcon = VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: &[VectorPath::fill("M6 6h12v12H6z")],
    };
    const RING: VectorIcon = VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: &[VectorPath::even_odd("M2 2h20v20H2zM8 8h8v8H8z")],
    };
    // Flit's computer.svg: its rectangle written as path data.
    const COMPUTER: VectorIcon = VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: &[
            VectorPath::stroke(
                "M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
                1.9,
                LineCap::Butt,
                LineJoin::Miter,
            ),
            VectorPath::stroke("M8 21h8M12 17v4", 1.9, LineCap::Round, LineJoin::Miter),
        ],
    };

    fn alpha(raster: &Raster, x: usize, y: usize) -> u8 {
        raster.rgba()[(y * raster.dimensions().0 + x) * 4 + 3]
    }

    #[test]
    fn the_shape_follows_the_scale_and_the_color() {
        for (side, edge) in [(24, 6), (36, 9), (48, 12)] {
            let raster = SQUARE.rasterize(side, side, 0x123456).unwrap();
            assert_eq!(raster.dimensions(), (side, side));
            assert_eq!(raster.pixel(side / 2, side / 2), Some(0x123456));
            assert_eq!(alpha(&raster, edge, edge), 255, "{side}");
            assert_eq!(alpha(&raster, edge - 1, edge), 0, "{side}");
            assert_eq!(alpha(&raster, side - edge - 1, side - edge - 1), 255);
            assert_eq!(alpha(&raster, side - edge, side - edge), 0);
        }
        // An edge between two pixels is half covered.
        let raster = SQUARE.rasterize(26, 26, 0).unwrap();
        assert!((110..150).contains(&alpha(&raster, 6, 13)));
        // The aspect ratio is kept.
        let wide = SQUARE.rasterize(48, 24, 0).unwrap();
        assert_eq!((alpha(&wide, 17, 12), alpha(&wide, 18, 12)), (0, 255));
    }

    #[test]
    fn holes_strokes_and_caps() {
        let ring = RING.rasterize(24, 24, 0).unwrap();
        assert_eq!((alpha(&ring, 4, 12), alpha(&ring, 12, 12)), (255, 0));
        let icon = COMPUTER.rasterize(48, 48, 0).unwrap();
        // The frame, its empty inside, the stand and the round cap past x = 8.
        assert_eq!(alpha(&icon, 24, 8), 255);
        assert_eq!(alpha(&icon, 24, 20), 0);
        assert_eq!(alpha(&icon, 24, 38), 255);
        assert!(alpha(&icon, 15, 42) > 100);
        const DOT: VectorIcon = VectorIcon {
            view_box: [0., 0., 24., 24.],
            paths: &[VectorPath::stroke(
                "M12 12h.01",
                4.,
                LineCap::Round,
                LineJoin::Round,
            )],
        };
        let dot = DOT.rasterize(24, 24, 0).unwrap();
        assert_eq!((alpha(&dot, 12, 12), alpha(&dot, 12, 7)), (255, 0));
    }

    #[test]
    fn miter_reaches_the_corner_and_bevel_cuts_it() {
        fn corner(join: LineJoin) -> u8 {
            let d = "M4 20V4h16";
            let path = VectorPath::stroke(d, 4., LineCap::Butt, join);
            let paths: &'static [VectorPath] = Box::leak(Box::new([path]));
            let icon = VectorIcon {
                view_box: [0., 0., 24., 24.],
                paths,
            };
            alpha(&icon.rasterize(24, 24, 0).unwrap(), 2, 2)
        }
        assert_eq!(corner(LineJoin::Miter), 255);
        assert_eq!(corner(LineJoin::Bevel), 0);
        assert!(corner(LineJoin::Round) < 255);
    }

    #[test]
    fn every_command_and_compact_number_is_read() {
        for d in [
            "M.5.5L1-1 2 2H3V4Z",
            "m1 1c1 0 2 1 2 2s1 2 2 2q1 0 2 1t2 2a5 5 0 017 0z l1 1",
            "M1e1 2E-1 3,4A1 1 30 1 0 5 5",
            // Flit's files, audio and mac paths.
            "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
            "M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13",
            "M13 23C8 27.5 4.5 33 6 36c1.500 2.500 5-.5 8-4z",
        ] {
            assert!(flatten(d, 2.).is_ok(), "{d}");
        }
    }

    #[test]
    fn invalid_data_is_reported_and_draws_nothing() {
        let error = |d: &'static str| {
            let paths: &'static [VectorPath] = Box::leak(Box::new([VectorPath::fill(d)]));
            let icon = VectorIcon {
                view_box: [0., 0., 24., 24.],
                paths,
            };
            assert!(icon.rasterize(24, 24, 0).is_err());
            icon.validate().unwrap_err()
        };
        let at = |offset| VectorError::Data { path: 0, offset };
        assert_eq!(error(""), at(0));
        assert_eq!(error("L1 1"), at(0));
        assert_eq!(error("M1"), at(2));
        assert_eq!(error("M1 1 R2 2"), at(5));
        assert_eq!(error("M1 1z 2 2"), at(6));
        assert_eq!(error("M1 1A1 1 0 2 0 3 3"), at(11));
        assert_eq!(error("M1e999 0"), at(1));
        assert_eq!(error("M1 1 h 가"), at(7));
        let mut icon = SQUARE;
        icon.view_box[2] = 0.;
        assert_eq!(icon.validate(), Err(VectorError::ViewBox));
        icon = SQUARE;
        icon.paths = &[];
        assert_eq!(icon.validate(), Err(VectorError::Empty));
        const THIN: &[VectorPath] = &[VectorPath::stroke(
            "M0 0h1",
            f64::NAN,
            LineCap::Butt,
            LineJoin::Miter,
        )];
        icon.paths = THIN;
        assert_eq!(icon.validate(), Err(VectorError::Width { path: 0 }));
    }

    #[test]
    fn repeated_lookups_keep_content_names_without_rehashing_paths() {
        NAMES.with_borrow_mut(|names| names.clear());
        let mut ui = Ui::default();
        let icons = [
            SQUARE,
            COMPUTER,
            VectorIcon {
                view_box: [0., 0., 12., 12.],
                ..SQUARE
            },
            VectorIcon {
                paths: &COMPUTER.paths[..1],
                ..COMPUTER
            },
        ];
        for icon in icons {
            ui.icon([0, 0, 24, 24], icon, Style::Body);
        }
        assert_eq!(ui.vectors.len(), 4);
        let names = icons.map(|icon| icon.key());
        for _ in 0..100 {
            for (icon, key) in icons.iter().zip(&names) {
                assert_eq!(ui.vector_icon(key), Some(*icon));
                assert_eq!(Ui::default().vector_icon(key), None);
            }
        }
        NAMES.with_borrow(|cache| assert_eq!(cache.len(), 4));
        for width in 1..=300 {
            let icon = VectorIcon {
                view_box: [0., 0., width as f64, 24.],
                ..SQUARE
            };
            assert_eq!(icon.with_key(str::to_owned), icon.key());
        }
        NAMES.with_borrow(|cache| assert!(cache.len() <= 256));
        assert_eq!(ui.vector_icon(&names[0]), Some(SQUARE));
    }

    #[test]
    fn vector_items_follow_themes_and_never_lend_their_name() {
        let mut ui = Ui::default();
        ui.button(
            [0, 0, 32, 32],
            "",
            Action::none().id("open"),
            crate::Button::Plain,
        );
        ui.icon([4, 4, 24, 24], SQUARE, Style::Body);
        ui.icon([4, 4, 24, 24], SQUARE, Style::Body);
        ui.icon([4, 4, 24, 24], RING, Style::Body);
        ui.icon([4, 4, 24, 24], Icon::Folder, Style::Body);
        assert_eq!(ui.items[1], ui.items[2]);
        assert_ne!(ui.items[1].kind, ui.items[3].kind);
        assert_eq!(ui.vectors.len(), 2);
        let Kind::Icon(name, _) = &ui.items[1].kind else {
            panic!()
        };
        assert_eq!(ui.vector_icon(name), Some(SQUARE));
        assert_eq!(ui.vector_icon("folder"), None);
        ui.items.truncate(2);
        assert_eq!(ui.accessible_name(0), "open");
        ui.apply_theme(Theme::Dark);
        let Kind::Icon(_, style) = ui.items[1].kind else {
            panic!()
        };
        assert_eq!(style.rgb(), Theme::Dark.ink(Style::Body));
    }
}
