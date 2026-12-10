// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_curved.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The curved parts of a STEP file that are read: arcs of circles as edges, and faces on a
//! cylinder or a cone (ISO 10303-42, `CIRCLE`, `CYLINDRICAL_SURFACE` and `CONICAL_SURFACE`).
//!
//! An arc becomes straight pieces, so many for each whole turn; the two faces that share an edge
//! get the same points, so the surface of triangles has no crack. A face on a cylinder or a cone is
//! cut into strips between its lower and its upper outline, laid flat by the angle about the axis
//! and the height along it. The shapes that are read are the whole wall between two circles, a part
//! of it between two arcs and two straight sides, and the point of a cone; anything else is refused
//! and nothing is guessed.

use std::f64::consts::{PI, TAU};

use crate::mesh::P3;

/// How far from its circle, cylinder or cone a corner may be, in nanometres (ten microns).
pub(crate) const ON_NM: f64 = 10_000.0;

/// Angles closer than this are one angle.
const SAME: f64 = 1.0e-7;

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: P3) -> Option<P3> {
    let length = dot(a, a).sqrt();
    (length > 1.0e-9).then(|| a.map(|v| v / length))
}

/// The place and the directions of a circle, a cylinder or a cone (`AXIS2_PLACEMENT_3D`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    origin: P3,
    x: P3,
    y: P3,
    z: P3,
}

impl Frame {
    /// A frame at `origin` (nanometres) with the axis `z` and the direction of the angle zero near
    /// `x`; `None` when the two directions are the same one.
    pub(crate) fn new(origin: P3, z: Option<P3>, x: Option<P3>) -> Option<Frame> {
        let z = unit(z.unwrap_or([0.0, 0.0, 1.0]))?;
        let across = x.unwrap_or(if z[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        });
        let along = dot(across, z);
        let x = unit([0, 1, 2].map(|k| across[k] - along * z[k]))?;
        Some(Frame {
            origin,
            x,
            y: cross(z, x),
            z,
        })
    }

    /// The unit direction of the axis.
    pub(crate) fn axis(&self) -> P3 {
        self.z
    }

    /// The place of the origin, in nanometres.
    pub(crate) fn origin(&self) -> P3 {
        self.origin
    }

    /// The unit directions of the angle zero and of the quarter turn after it, in the plane at
    /// right angles to the axis.
    pub(crate) fn plane_axes(&self) -> (P3, P3) {
        (self.x, self.y)
    }

    /// The angle of a point about the axis, its distance from the axis and its height along it.
    pub(crate) fn coordinates(&self, p: P3) -> (f64, f64, f64) {
        let d = sub(p, self.origin);
        let (x, y) = (dot(d, self.x), dot(d, self.y));
        (y.atan2(x), x.hypot(y), dot(d, self.z))
    }

    fn at(&self, angle: f64, radius: f64) -> P3 {
        let (sine, cosine) = angle.sin_cos();
        [0, 1, 2].map(|k| {
            (self.origin[k] + radius * (cosine * self.x[k] + sine * self.y[k])).round() + 0.0
        })
    }

    /// The point at an angle about the axis, a distance from it and a height along it, rounded to
    /// a whole nanometre.
    pub(crate) fn point(&self, angle: f64, radial: f64, height: f64) -> P3 {
        let (sine, cosine) = angle.sin_cos();
        [0, 1, 2].map(|k| {
            (self.origin[k] + radial * (cosine * self.x[k] + sine * self.y[k]) + height * self.z[k])
                .round()
                + 0.0
        })
    }
}

/// The corners of an arc from `a` to `b` on the circle of a frame: counter-clockwise about the
/// axis when `with_axis`, clockwise otherwise, and a whole turn when the two ends are one point.
/// The ends are the points given; the corners between them are `segments` for each whole turn.
pub(crate) fn arc_points(
    frame: &Frame,
    radius: f64,
    a: P3,
    b: P3,
    with_axis: bool,
    segments: u32,
) -> Result<Vec<P3>, String> {
    if !(radius.is_finite() && radius > ON_NM) {
        return Err("the circle has no radius".to_owned());
    }
    let angle_of = |p: P3| {
        let (angle, radial, height) = frame.coordinates(p);
        if (radial - radius).abs() > ON_NM || height.abs() > ON_NM {
            Err("an end of the edge is not on its circle".to_owned())
        } else {
            Ok(angle)
        }
    };
    let (from, to) = (angle_of(a)?, angle_of(b)?);
    let turned = if with_axis { to - from } else { from - to }.rem_euclid(TAU);
    let sweep = if a == b || turned < SAME || TAU - turned < SAME {
        TAU
    } else {
        turned
    };
    let segments = segments.max(3);
    let pieces = (sweep / TAU * f64::from(segments) - 1.0e-6).ceil().max(1.0) as u32;
    let sign = if with_axis { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(pieces as usize + 1);
    out.push(a);
    for k in 1..pieces {
        let angle = from + sign * sweep * f64::from(k) / f64::from(pieces);
        out.push(frame.at(angle, radius));
    }
    out.push(b);
    Ok(out)
}

/// The corners of an arc from `a` to `b` on the ellipse of a frame, whose semi axis `semi.0` lies
/// along the direction of the angle zero and `semi.1` a quarter turn after it. The ellipse is the
/// circle of the radius `semi.0` squeezed across that direction, so it is walked like one by
/// [`arc_points`]: `segments` pieces for each whole turn of that circle.
pub(crate) fn ellipse_points(
    frame: &Frame,
    semi: (f64, f64),
    a: P3,
    b: P3,
    with_axis: bool,
    segments: u32,
) -> Result<Vec<P3>, String> {
    let (first, second) = semi;
    let real = |r: f64| r.is_finite() && r > ON_NM;
    if !(real(first) && real(second)) {
        return Err("the ellipse has no semi axes".to_owned());
    }
    let squeezed = |p: P3, factor: f64| -> P3 {
        let across = dot(sub(p, frame.origin), frame.y);
        [0, 1, 2].map(|k| p[k] + (factor - 1.0) * across * frame.y[k])
    };
    let round = first / second;
    let mut out = arc_points(
        frame,
        first,
        squeezed(a, round),
        squeezed(b, round),
        with_axis,
        segments,
    )
    .map_err(|_| "an end of the edge is not on its ellipse".to_owned())?;
    for p in &mut out {
        *p = squeezed(*p, second / first).map(|v| v.round() + 0.0);
    }
    if let Some(start) = out.first_mut() {
        *start = a;
    }
    if let Some(end) = out.last_mut() {
        *end = b;
    }
    Ok(out)
}

/// A corner of a bound of a face on a cylinder or a cone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    /// The number of its vertex in the surface.
    pub id: u32,
    /// Its angle about the axis; none for a corner on the axis (the point of a cone).
    pub angle: Option<f64>,
    /// Its height along the axis.
    pub height: f64,
}

/// A corner laid flat.
#[derive(Debug, Clone, Copy)]
struct Flat {
    id: u32,
    u: f64,
    v: f64,
}

const SHAPE: &str = "has a shape that is not read (the wall between two circles, a part of it \
                     between two arcs and two straight sides, or the point of a cone)";

fn shape() -> String {
    SHAPE.to_owned()
}

/// The turn from one angle to the next, the short way.
fn turn(from: f64, to: f64) -> f64 {
    let d = (to - from).rem_euclid(TAU);
    if d > PI {
        d - TAU
    } else {
        d
    }
}

/// The corners of a bound with their angles made continuous from one to the next.
fn unwrap(corners: &[Corner]) -> Result<Vec<Flat>, String> {
    let mut out: Vec<Flat> = Vec::with_capacity(corners.len());
    let mut last: Option<(f64, f64)> = None;
    for c in corners {
        let angle = c.angle.ok_or_else(shape)?;
        let u = match last {
            None => angle,
            Some((before, u)) => u + turn(before, angle),
        };
        last = Some((angle, u));
        out.push(Flat {
            id: c.id,
            u,
            v: c.height,
        });
    }
    Ok(out)
}

/// How many whole turns a closed bound makes about the axis: -1, 0 or 1.
fn turns(flat: &[Flat]) -> i32 {
    match (flat.first(), flat.last()) {
        (Some(first), Some(last)) => {
            let closing = turn(last.u.rem_euclid(TAU), first.u.rem_euclid(TAU));
            ((last.u + closing - first.u) / TAU).round() as i32
        }
        _ => 0,
    }
}

/// A bound that goes once round the axis, in the order of the angle, with its first corner
/// repeated one turn later.
fn ring(mut flat: Vec<Flat>) -> Result<Vec<Flat>, String> {
    match turns(&flat) {
        1 => {}
        -1 => flat.reverse(),
        _ => return Err(shape()),
    }
    let first = *flat.first().ok_or_else(shape)?;
    flat.push(Flat {
        u: first.u + TAU,
        ..first
    });
    Ok(flat)
}

/// Twice the area of a closed outline laid flat, positive when it goes counter-clockwise.
fn area2(points: &[Flat]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        sum += a.u * b.v - b.u * a.v;
    }
    sum
}

/// The triangles between a lower and an upper outline, both in the order of the angle: the one
/// whose next corner comes first goes on. They go counter-clockwise seen with the angle to the
/// right and the height up.
fn zip(lower: &[Flat], upper: &[Flat], widest: f64) -> Result<Vec<[u32; 3]>, String> {
    let rising = |chain: &[Flat]| chain.windows(2).all(|w| w[1].u >= w[0].u - SAME);
    if lower.is_empty() || upper.is_empty() || !rising(lower) || !rising(upper) {
        return Err(shape());
    }
    let outline: Vec<Flat> = lower.iter().chain(upper.iter().rev()).copied().collect();
    let whole = area2(&outline);
    // the area is told apart from nothing against the box of the outline
    let tallest = outline.iter().fold((f64::MAX, f64::MIN), |(low, high), p| {
        (low.min(p.v), high.max(p.v))
    });
    let tolerance = 1.0e-6 * (tallest.1 - tallest.0).abs().max(1.0);
    if whole <= tolerance {
        return Err(shape());
    }
    let (mut i, mut j) = (0, 0);
    let mut sum = 0.0;
    let mut out = Vec::with_capacity(lower.len() + upper.len());
    while i + 1 < lower.len() || j + 1 < upper.len() {
        let below = j + 1 >= upper.len()
            || (i + 1 < lower.len() && lower[i + 1].u <= upper[j + 1].u + SAME);
        let triangle = if below {
            i += 1;
            [lower[i - 1], lower[i], upper[j]]
        } else {
            j += 1;
            [lower[i], upper[j], upper[j - 1]]
        };
        let area = area2(&triangle);
        let (low, high) = triangle
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), p| {
                (low.min(p.u), high.max(p.u))
            });
        if area < -tolerance || high - low > widest {
            return Err(shape());
        }
        sum += area;
        let [a, b, c] = triangle.map(|p| p.id);
        if a != b && b != c && a != c {
            out.push([a, b, c]);
        }
    }
    if (sum - whole).abs() > 1.0e-6 * whole.abs() + tolerance {
        return Err(shape());
    }
    Ok(out)
}

/// The two sides of one bound that does not go round the axis: the lower and the upper outline.
fn sides(mut flat: Vec<Flat>) -> Result<(Vec<Flat>, Vec<Flat>), String> {
    if area2(&flat) < 0.0 {
        flat.reverse();
    }
    let count = flat.len();
    let (left, right) = flat.iter().fold((f64::MAX, f64::MIN), |(low, high), p| {
        (low.min(p.u), high.max(p.u))
    });
    // the lowest or the highest corner of a side
    let corner = |u: f64, highest: bool| {
        (0..count)
            .filter(|&i| (flat[i].u - u).abs() < SAME)
            .reduce(|a, b| {
                if (flat[b].v > flat[a].v) == highest {
                    b
                } else {
                    a
                }
            })
            .ok_or_else(shape)
    };
    let (left_low, left_high) = (corner(left, false)?, corner(left, true)?);
    let (right_low, right_high) = (corner(right, false)?, corner(right, true)?);
    let steps = |from: usize, to: usize| (to + count - from) % count;
    // a side is one straight edge: a corner in its middle would be left out
    if steps(right_low, right_high) > 1 || steps(left_high, left_low) > 1 {
        return Err(shape());
    }
    let walk = |from: usize, to: usize| -> Vec<Flat> {
        (0..=steps(from, to))
            .map(|k| flat[(from + k) % count])
            .collect()
    };
    let lower = walk(left_low, right_low);
    let mut upper = walk(right_high, left_high);
    upper.reverse();
    Ok((lower, upper))
}

/// The triangles of a face on a cylinder or a cone given by its bounds, counter-clockwise seen
/// from away from the axis. No triangle spans more than `widest` radians about the axis.
pub(crate) fn band(bounds: &[Vec<Corner>], widest: f64) -> Result<Vec<[u32; 3]>, String> {
    if let [one] = bounds {
        if let Some(at) = one.iter().position(|c| c.angle.is_none()) {
            // the point of a cone: a fan from it to the rest of the bound
            let point = one[at];
            let rest: Vec<Corner> = (1..one.len()).map(|k| one[(at + k) % one.len()]).collect();
            let mut chain = unwrap(&rest)?;
            if chain
                .first()
                .zip(chain.last())
                .is_some_and(|(a, b)| b.u < a.u)
            {
                chain.reverse();
            }
            let (Some(first), Some(last)) = (chain.first().copied(), chain.last().copied()) else {
                return Err(shape());
            };
            let mean = chain.iter().map(|p| p.v).sum::<f64>() / chain.len() as f64;
            let tip = |u: f64| Flat {
                id: point.id,
                u,
                v: point.height,
            };
            let tips = [tip(first.u), tip(last.u)];
            // the point is one corner: it stands above or below every part of the chain
            let mut out = Vec::new();
            for w in chain.windows(2) {
                let (a, b) = (w[0], w[1]);
                if b.u < a.u - SAME || b.u - a.u > widest {
                    return Err(shape());
                }
                if a.id == b.id || a.id == point.id || b.id == point.id {
                    continue;
                }
                out.push(if tips[0].v > mean {
                    [a.id, b.id, point.id]
                } else {
                    [b.id, a.id, point.id]
                });
            }
            if out.is_empty() {
                return Err(shape());
            }
            return Ok(out);
        }
        let flat = unwrap(one)?;
        if turns(&flat) != 0 {
            return Err(shape());
        }
        let (lower, upper) = sides(flat)?;
        return zip(&lower, &upper, widest);
    }
    let [one, two] = bounds else {
        return Err(shape());
    };
    let (mut lower, mut upper) = (ring(unwrap(one)?)?, ring(unwrap(two)?)?);
    let mean = |c: &[Flat]| c.iter().map(|p| p.v).sum::<f64>() / c.len() as f64;
    if mean(&lower) > mean(&upper) {
        std::mem::swap(&mut lower, &mut upper);
    }
    // the upper ring starts at its corner nearest to where the lower one starts
    let start = lower[0].u;
    let count = upper.len() - 1;
    let from = (0..count)
        .min_by(|&i, &j| {
            turn(start, upper[i].u)
                .abs()
                .total_cmp(&turn(start, upper[j].u).abs())
        })
        .ok_or_else(shape)?;
    let mut turned: Vec<Flat> = Vec::with_capacity(count + 1);
    let mut u = start + turn(start, upper[from].u);
    for k in 0..=count {
        let at = (from + k) % count;
        if k > 0 {
            let before = (from + k - 1) % count;
            u += turn(upper[before].u, upper[at].u);
        }
        turned.push(Flat { u, ..upper[at] });
    }
    zip(&lower, &turned, widest)
}

const SPHERE_SHAPE: &str = "has a shape that is not read (a cap bounded by \
                            one circle about the axis of the sphere, the zone between two such circles, \
                            or a whole sphere with only its seam or one vertex)";

fn sphere_shape() -> String {
    SPHERE_SHAPE.to_owned()
}

/// The height of a bound whose corners all lie on one circle about the axis of a sphere.
fn level(bound: &[Corner]) -> Result<f64, String> {
    let first = bound.first().ok_or_else(sphere_shape)?;
    for c in bound {
        if c.angle.is_none() || (c.height - first.height).abs() > ON_NM {
            return Err(sphere_shape());
        }
    }
    Ok(bound.iter().map(|c| c.height).sum::<f64>() / bound.len() as f64)
}

/// A ring of new corners on a sphere at the polar angle `theta` (from the axis), one for each
/// piece of a whole turn, the first at the angle `start`.
fn sphere_ring(
    frame: &Frame,
    radius: f64,
    (start, theta): (f64, f64),
    pieces: u32,
    vertex: &mut dyn FnMut(P3) -> u32,
) -> Vec<Corner> {
    let (radial, height) = (radius * theta.sin(), radius * theta.cos());
    (0..pieces)
        .map(|i| {
            let angle = start + TAU * f64::from(i) / f64::from(pieces);
            Corner {
                id: vertex(frame.point(angle, radial, height)),
                angle: Some(angle),
                height,
            }
        })
        .collect()
}

/// Whether the bounds of a face on a sphere are the seam of a whole sphere and nothing else: every
/// corner lies on one meridian (a half circle from pole to pole, walked there and back) or at a
/// pole, and both poles are there. Returns the angle of that meridian.
pub(crate) fn whole_sphere(bounds: &[Vec<Corner>], radius: f64) -> Option<f64> {
    let mut meridian: Option<f64> = None;
    let (mut north, mut south) = (false, false);
    for c in bounds.iter().flatten() {
        match c.angle {
            None => {
                if (c.height - radius).abs() <= ON_NM {
                    north = true;
                } else if (c.height + radius).abs() <= ON_NM {
                    south = true;
                } else {
                    return None;
                }
            }
            Some(angle) => match meridian {
                None => meridian = Some(angle),
                Some(first) => {
                    let apart = (angle - first).rem_euclid(TAU);
                    let apart = apart.min(TAU - apart);
                    let across = (radius * radius - c.height * c.height).max(0.0).sqrt();
                    if apart * across > ON_NM {
                        return None;
                    }
                }
            },
        }
    }
    (north && south).then_some(meridian.unwrap_or(0.0))
}

/// The triangles of a whole sphere, counter-clockwise seen from outside: rings of latitude, a
/// new one for each piece of a whole turn, the first corner of each at the angle `start`, closed
/// by a fan at each pole. The corners are made by `vertex`.
pub(crate) fn sphere_whole(
    frame: &Frame,
    radius: f64,
    start: f64,
    segments: u32,
    vertex: &mut dyn FnMut(P3) -> u32,
) -> Vec<[u32; 3]> {
    let pieces = segments.max(3);
    let rows = pieces.div_ceil(2).max(2);
    let rings: Vec<Vec<Corner>> = (1..rows)
        .map(|i| {
            let theta = PI * f64::from(i) / f64::from(rows);
            sphere_ring(frame, radius, (start, theta), pieces, vertex)
        })
        .collect();
    let north = vertex(frame.point(0.0, 0.0, radius));
    let south = vertex(frame.point(0.0, 0.0, -radius));
    let n = pieces as usize;
    let mut out = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        if let Some(first) = rings.first() {
            out.push([first[j].id, first[k].id, north]);
        }
        if let Some(last) = rings.last() {
            out.push([last[k].id, last[j].id, south]);
        }
    }
    for pair in rings.windows(2) {
        let (upper, lower) = (&pair[0], &pair[1]);
        for j in 0..n {
            let k = (j + 1) % n;
            out.push([lower[j].id, lower[k].id, upper[k].id]);
            out.push([lower[j].id, upper[k].id, upper[j].id]);
        }
    }
    out
}

/// The triangles of a face on a sphere given by its bounds, counter-clockwise seen from outside
/// the sphere. The face is a cap bounded by one circle about the axis of the sphere (the side of
/// the circle that it takes is the one on its left when it is walked with the face outward, or
/// on its right when the face is `sense == false`) or the zone between two such circles. The
/// face is cut into rings, a new one for each piece of a whole turn of latitude, whose corners
/// `vertex` makes; the corners that are not on a circle of the bounds lie on the sphere.
pub(crate) fn sphere_band(
    frame: &Frame,
    radius: f64,
    bounds: &[Vec<Corner>],
    sense: bool,
    segments: u32,
    widest: f64,
    vertex: &mut dyn FnMut(P3) -> u32,
) -> Result<Vec<[u32; 3]>, String> {
    let pieces = segments.max(3);
    let polar = |height: f64| (height / radius).clamp(-1.0, 1.0).acos();
    // how many rings to make between two polar angles
    let rings_between = |from: f64, to: f64| -> u32 {
        ((to - from).abs() / (TAU / f64::from(pieces)) - 1.0e-6)
            .ceil()
            .max(1.0) as u32
    };
    let start = bounds
        .first()
        .and_then(|b| b.first())
        .and_then(|c| c.angle)
        .ok_or_else(sphere_shape)?;
    let mut rings: Vec<Vec<Corner>> = Vec::new();
    // the point where a cap ends, with whether it lies above the rings
    let mut pole: Option<(u32, bool)> = None;
    match bounds {
        [one, two] => {
            let (a, b) = (level(one)?, level(two)?);
            if (a - b).abs() <= ON_NM {
                return Err(sphere_shape());
            }
            let (low, high) = if a < b { (one, two) } else { (two, one) };
            let (from, to) = (polar(a.max(b)), polar(a.min(b)));
            let count = rings_between(from, to);
            rings.push(low.clone());
            for i in 1..count {
                let theta = to - (to - from) * f64::from(i) / f64::from(count);
                rings.push(sphere_ring(frame, radius, (start, theta), pieces, vertex));
            }
            rings.push(high.clone());
        }
        [one] => {
            let height = level(one)?;
            if height.abs() >= radius - ON_NM {
                return Err(sphere_shape());
            }
            let counter_clockwise = match turns(&unwrap(one)?) {
                1 => true,
                -1 => false,
                _ => return Err(sphere_shape()),
            };
            let north = counter_clockwise == sense;
            let (from, to) = (polar(height), if north { 0.0 } else { PI });
            let count = rings_between(from, to);
            rings.push(one.clone());
            for i in 1..count {
                let theta = from + (to - from) * f64::from(i) / f64::from(count);
                rings.push(sphere_ring(frame, radius, (start, theta), pieces, vertex));
            }
            let at = frame.point(0.0, 0.0, if north { radius } else { -radius });
            pole = Some((vertex(at), north));
        }
        _ => return Err(sphere_shape()),
    }
    let mut out = Vec::new();
    for pair in rings.windows(2) {
        out.extend(band(pair, widest)?);
    }
    if let (Some((tip, above)), Some(last)) = (pole, rings.last()) {
        let chain = ring(unwrap(last)?)?;
        for w in chain.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b.u < a.u - SAME || b.u - a.u > widest {
                return Err(sphere_shape());
            }
            if a.id == b.id {
                continue;
            }
            out.push(if above {
                [a.id, b.id, tip]
            } else {
                [b.id, a.id, tip]
            });
        }
    }
    if out.is_empty() {
        return Err(sphere_shape());
    }
    Ok(out)
}
