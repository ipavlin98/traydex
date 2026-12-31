use std::f32::consts::TAU;
use usvg::tiny_skia_path::{PathSegment, Point, Transform};

const NOTICEABLE: f32 = 0.018;
const LIMIT: f32 = 0.05;
const READ_BY_MASS: f32 = 0.5;
const READ_BY_EDGES: f32 = 0.75;
const CURVE_STEPS: u8 = 16;
const PEN_STEPS: u8 = 16;

#[derive(Clone, Copy, Default)]
pub struct Fit {
    pub shift: (f32, f32),
    pub left: f32,
}

pub fn fit(svg: &str) -> Option<Fit> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut ink = Vec::new();
    outline(tree.root(), &mut ink)?;
    let hull = hull(ink);
    let center = centroid(&hull)?;
    let along = |size: f32, center: f32, of: fn(&(f32, f32)) -> f32| {
        let start = hull.iter().map(of).fold(f32::INFINITY, f32::min);
        let end = hull.iter().map(of).fold(f32::NEG_INFINITY, f32::max);
        let limit = size * LIMIT;
        let middle = (start + end) / 2.;
        let filled = (end - start) / size;
        let by_mass = ((READ_BY_EDGES - filled) / (READ_BY_EDGES - READ_BY_MASS)).clamp(0., 1.);
        let off = size / 2. - (middle + (center - middle) * by_mass);
        let shift = if off.abs() < size * NOTICEABLE { 0. } else { off.clamp(-limit, limit) };
        (shift.max(-start.max(0.)).min((size - end).max(0.)), start)
    };
    let (x, left) = along(tree.size().width(), center.0, |point| point.0);
    let (y, _) = along(tree.size().height(), center.1, |point| point.1);
    Some(Fit { shift: (x, y), left: left + x })
}

fn outline(group: &usvg::Group, ink: &mut Vec<(f32, f32)>) -> Option<()> {
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => outline(group, ink)?,
            usvg::Node::Path(path) if path.is_visible() => {
                let pen = path.stroke().map_or(0., |stroke| stroke.width().get() / 2.);
                trace(path.data().segments(), pen, path.abs_transform(), ink);
            }
            usvg::Node::Path(_) => {}
            usvg::Node::Image(_) | usvg::Node::Text(_) => return None,
        }
    }
    Some(())
}

fn trace(segments: impl Iterator<Item = PathSegment>, pen: f32, transform: Transform, ink: &mut Vec<(f32, f32)>) {
    let mut mark = |x: f32, y: f32| {
        for step in 0..if pen > 0. { PEN_STEPS } else { 1 } {
            let (sin, cos) = (TAU * f32::from(step) / f32::from(PEN_STEPS)).sin_cos();
            let mut point = Point::from_xy(x + pen * cos, y + pen * sin);
            transform.map_point(&mut point);
            ink.push((point.x, point.y));
        }
    };
    let steps = || (1..=CURVE_STEPS).map(|step| f32::from(step) / f32::from(CURVE_STEPS));
    let mut last = Point::zero();
    for segment in segments {
        match segment {
            PathSegment::MoveTo(to) | PathSegment::LineTo(to) => {
                mark(to.x, to.y);
                last = to;
            }
            PathSegment::QuadTo(control, to) => {
                for t in steps() {
                    let at = |a: f32, b: f32, c: f32| {
                        let u = 1. - t;
                        u * u * a + 2. * u * t * b + t * t * c
                    };
                    mark(at(last.x, control.x, to.x), at(last.y, control.y, to.y));
                }
                last = to;
            }
            PathSegment::CubicTo(first, second, to) => {
                for t in steps() {
                    let at = |a: f32, b: f32, c: f32, d: f32| {
                        let u = 1. - t;
                        u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
                    };
                    mark(at(last.x, first.x, second.x, to.x), at(last.y, first.y, second.y, to.y));
                }
                last = to;
            }
            PathSegment::Close => {}
        }
    }
}

fn cross(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn hull(mut points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let chain = |points: &mut dyn Iterator<Item = (f32, f32)>| {
        let mut chain: Vec<(f32, f32)> = Vec::new();
        for point in points {
            while let [.., a, b] = chain[..]
                && cross(a, b, point) <= 0.
            {
                chain.pop();
            }
            chain.push(point);
        }
        chain.pop();
        chain
    };
    let mut hull = chain(&mut points.iter().copied());
    hull.extend(chain(&mut points.iter().rev().copied()));
    hull
}

fn centroid(hull: &[(f32, f32)]) -> Option<(f32, f32)> {
    let origin = *hull.first()?;
    let (mut area, mut x, mut y) = (0., 0., 0.);
    for (a, b) in hull.iter().zip(hull.iter().skip(1)) {
        let part = cross(origin, *a, *b);
        area += part;
        x += part * (origin.0 + a.0 + b.0) / 3.;
        y += part * (origin.1 + a.1 + b.1) / 3.;
    }
    (area > 0.).then(|| (x / area, y / area))
}
