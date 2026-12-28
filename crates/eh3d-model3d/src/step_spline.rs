// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_spline.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! B-spline curves and surfaces of a STEP file (ISO 10303-42): the evaluation and the cutting into
//! straight pieces and triangles.
//!
//! The curve `C(t)` and the surface `S(u, v)` are the rational B-splines of the mathematical
//! theory: the sum of the control points, each multiplied by its weight and by the basis functions
//! `N(i, p)` of the degree `p` over the vector of knots, divided by the same sum of the weights
//! alone. The basis functions come from the recurrence of Cox and de Boor; the span of a parameter
//! is found by a binary search over the knots. A curve or a surface with no weights has the weight
//! 1 everywhere.
//!
//! Everything about a curve or a surface of a file is checked before it is evaluated: the degree,
//! the number of control points and of knots against the limits of the settings, the knots (they
//! must increase, each with a multiplicity from 1 to the degree plus one that adds up to the number
//! of control points plus the degree plus one) and the weights (finite and above zero). A
//! refusal has the code `PHOENIX-CAD-072` and one that goes over a limit `PHOENIX-CAD-073`;
//! nothing here panics and every loop is bounded.
//!
//! A curve becomes straight pieces whose chord is nowhere farther from the curve than the
//! tolerance of the settings (`mesh.step_spline_tolerance_um`). A face on a surface is cut by the
//! outline that bounds it, taken to the plane of the parameters `(u, v)`: the region is cut into
//! triangles from its outline alone, and every edge inside it is then split (the two triangles
//! beside it are split with it, so no crack opens) while the surface bends away from a straight
//! piece by more than the tolerance. The outline is never changed, so that the face beside has the
//! same points on the same edge.

use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::P3;
use crate::triangulate::{self, Pt};
use crate::CadError;

/// The highest degree that the settings can allow.
pub const DEGREE_CAP: u32 = 32;

/// The most rounds of splitting the edges of a face.
const ROUNDS: usize = 24;

/// How near two points are for a surface to close on itself or a place to be a pole, in
/// nanometres, whatever the settings allow a corner to be off its surface.
const CLOSE_NM: f64 = 1000.0;

/// The deepest splitting of the parameters of a curve.
const DEPTH: usize = 30;

/// The limits of the B-splines that are read, from the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplineLimits {
    /// The highest degree of a curve or a surface.
    pub max_degree: u32,
    /// The most control points of one curve or one surface.
    pub max_control: u32,
    /// The most knots (counted with their multiplicity) of a curve or of one direction of a surface.
    pub max_knots: u32,
    /// The most straight pieces of one curve, and the most sides of the grid that looks for the
    /// place of a point on a surface.
    pub max_pieces: u32,
    /// How far a chord may be from a curve or a surface, in micrometres.
    pub tolerance_um: u32,
    /// How far from its curve or surface a corner may be, in micrometres.
    pub on_um: u32,
}

impl SplineLimits {
    /// The tolerance of the chords in nanometres.
    pub(crate) fn tolerance_nm(&self) -> f64 {
        f64::from(self.tolerance_um) * 1000.0
    }

    /// How far from its curve or surface a corner may be, in nanometres.
    pub(crate) fn on_nm(&self) -> f64 {
        f64::from(self.on_um) * 1000.0
    }
}

/// The text of a refusal of a B-spline that is not valid, with its code.
pub(crate) fn refused(why: &str) -> String {
    let e = CadError::StepSpline(why.to_owned());
    format!("[{}] {e}", e.code())
}

/// The text of a refusal of a B-spline that goes over a limit, with its code.
pub(crate) fn over_limit(why: &str) -> String {
    let e = CadError::StepSplineLimit(why.to_owned());
    format!("[{}] {e}", e.code())
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: P3, b: P3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// The knots of one direction written out with their repeats, checked against the degree and the
/// number of control points. `what` names the direction in the messages.
pub(crate) fn expand_knots(
    what: &str,
    degree: usize,
    count: usize,
    multiplicities: &[usize],
    knots: &[f64],
    limits: &SplineLimits,
) -> Result<Vec<f64>, String> {
    if degree == 0 {
        return Err(refused(&format!("the degree {what} is 0")));
    }
    if degree > limits.max_degree.min(DEGREE_CAP) as usize {
        return Err(over_limit(&format!(
            "the degree {what} is {degree}, and the settings allow {}",
            limits.max_degree.min(DEGREE_CAP)
        )));
    }
    if count < degree + 1 {
        return Err(refused(&format!(
            "{count} control points {what} are too few for the degree {degree}"
        )));
    }
    if multiplicities.len() != knots.len() || knots.len() < 2 {
        return Err(refused(&format!(
            "the {} multiplicities {what} do not match the {} knots (two at least are needed)",
            multiplicities.len(),
            knots.len()
        )));
    }
    if knots.len() > limits.max_knots as usize {
        return Err(over_limit(&format!(
            "{} distinct knots {what}, and the settings allow {}",
            knots.len(),
            limits.max_knots
        )));
    }
    if knots.windows(2).any(|w| w[1] <= w[0]) || knots.iter().any(|k| !k.is_finite()) {
        return Err(refused(&format!("the knots {what} do not increase")));
    }
    let mut total = 0usize;
    for &m in multiplicities {
        if m == 0 || m > degree + 1 {
            return Err(refused(&format!(
                "a multiplicity {what} is {m}, and it must be from 1 to {} (the degree plus one)",
                degree + 1
            )));
        }
        total += m;
    }
    if total != count + degree + 1 {
        return Err(refused(&format!(
            "the multiplicities {what} add up to {total}, and {count} control points of the degree {degree} need {}",
            count + degree + 1
        )));
    }
    if total > limits.max_knots as usize {
        return Err(over_limit(&format!(
            "{total} knots {what}, and the settings allow {}",
            limits.max_knots
        )));
    }
    let mut out = Vec::with_capacity(total);
    for (k, &m) in knots.iter().zip(multiplicities) {
        for _ in 0..m {
            out.push(*k);
        }
    }
    if out[count] <= out[degree] {
        return Err(refused(&format!("the range of parameters {what} is empty")));
    }
    Ok(out)
}

/// How the knots of a B-spline that is written without them are made (ISO 10303-42): a uniform
/// one has knots at the whole numbers `0, 1, 2, ...` each once, a quasi-uniform one the same but
/// with the first and the last knot `degree + 1` times, and a Bezier one is a single piece (`0`
/// and `1`, each `degree + 1` times) and so has exactly `degree + 1` control points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KnotKind {
    /// `UNIFORM_CURVE` or `UNIFORM_SURFACE`.
    Uniform,
    /// `QUASI_UNIFORM_CURVE` or `QUASI_UNIFORM_SURFACE`.
    QuasiUniform,
    /// `BEZIER_CURVE` or `BEZIER_SURFACE`.
    Bezier,
}

/// The knots of one direction of a B-spline that has none written, made by the form it is of. The
/// degree and the sizes are checked against the limits before anything is made, so that a degree
/// of a billion makes nothing; the knots are then checked as written ones are.
pub(crate) fn derived_knots(
    what: &str,
    kind: KnotKind,
    degree: usize,
    count: usize,
    limits: &SplineLimits,
) -> Result<Vec<f64>, String> {
    if degree == 0 {
        return Err(refused(&format!("the degree {what} is 0")));
    }
    if degree > limits.max_degree.min(DEGREE_CAP) as usize {
        return Err(over_limit(&format!(
            "the degree {what} is {degree}, and the settings allow {}",
            limits.max_degree.min(DEGREE_CAP)
        )));
    }
    if count < degree + 1 {
        return Err(refused(&format!(
            "{count} control points {what} are too few for the degree {degree}"
        )));
    }
    let total = count + degree + 1;
    if total > limits.max_knots as usize {
        return Err(over_limit(&format!(
            "{total} knots {what}, and the settings allow {}",
            limits.max_knots
        )));
    }
    let (multiplicities, knots): (Vec<usize>, Vec<f64>) = match kind {
        KnotKind::Uniform => (vec![1; total], (0..total).map(|k| k as f64).collect()),
        KnotKind::QuasiUniform => {
            let spans = count - degree;
            let mut m = vec![1; spans + 1];
            m[0] = degree + 1;
            m[spans] = degree + 1;
            (m, (0..=spans).map(|k| k as f64).collect())
        }
        KnotKind::Bezier => {
            if count != degree + 1 {
                return Err(refused(&format!(
                    "a Bezier B-spline {what} has {count} control points, and one of the degree {degree} has {}",
                    degree + 1
                )));
            }
            (vec![degree + 1, degree + 1], vec![0.0, 1.0])
        }
    };
    expand_knots(what, degree, count, &multiplicities, &knots, limits)
}

/// The index of the span `[knots[i], knots[i + 1])` that holds `t`, at least `degree` and at most
/// `count - 1`: the last span holds the end of the range.
fn span(knots: &[f64], degree: usize, count: usize, t: f64) -> usize {
    let found = knots[degree..=count].partition_point(|k| *k <= t);
    (degree + found).saturating_sub(1).clamp(degree, count - 1)
}

/// The `degree + 1` basis functions that are not zero in the span `i` (the recurrence of Cox and
/// de Boor), in the first places of the array.
fn basis(knots: &[f64], degree: usize, i: usize, t: f64) -> [f64; DEGREE_CAP as usize + 1] {
    let mut n = [0.0; DEGREE_CAP as usize + 1];
    let mut left = [0.0; DEGREE_CAP as usize + 1];
    let mut right = [0.0; DEGREE_CAP as usize + 1];
    n[0] = 1.0;
    for j in 1..=degree {
        left[j] = t - knots[i + 1 - j];
        right[j] = knots[i + j] - t;
        let mut saved = 0.0;
        for r in 0..j {
            let denominator = right[r + 1] + left[j - r];
            let ratio = if denominator == 0.0 {
                0.0
            } else {
                n[r] / denominator
            };
            n[r] = saved + right[r + 1] * ratio;
            saved = left[j - r] * ratio;
        }
        n[j] = saved;
    }
    n
}

/// A rational B-spline curve: its control points as `(w x, w y, w z, w)`.
#[derive(Debug, Clone)]
pub(crate) struct Curve {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<[f64; 4]>,
}

/// Control points with their weights as the four numbers that the sums are made of.
pub(crate) fn homogeneous(points: &[P3], weights: Option<&[f64]>) -> Result<Vec<[f64; 4]>, String> {
    if let Some(w) = weights {
        if w.len() != points.len() {
            return Err(refused(&format!(
                "{} weights for {} control points",
                w.len(),
                points.len()
            )));
        }
    }
    let mut out = Vec::with_capacity(points.len());
    for (k, p) in points.iter().enumerate() {
        let w = weights.map_or(1.0, |w| w[k]);
        if !(w.is_finite() && w > 0.0) {
            return Err(refused(&format!(
                "the weight of the control point {} is not above zero",
                k + 1
            )));
        }
        out.push([p[0] * w, p[1] * w, p[2] * w, w]);
    }
    Ok(out)
}

impl Curve {
    /// A curve from checked parts: `knots` as `expand_knots` gives them.
    pub(crate) fn new(degree: usize, knots: Vec<f64>, points: Vec<[f64; 4]>) -> Curve {
        Curve {
            degree,
            knots,
            points,
        }
    }

    /// The first and the last parameter.
    pub(crate) fn domain(&self) -> (f64, f64) {
        (self.knots[self.degree], self.knots[self.points.len()])
    }

    /// The point of the curve at a parameter (taken into the range), in nanometres.
    pub(crate) fn at(&self, t: f64) -> P3 {
        let (lo, hi) = self.domain();
        let t = t.clamp(lo, hi);
        let count = self.points.len();
        let i = span(&self.knots, self.degree, count, t);
        let n = basis(&self.knots, self.degree, i, t);
        let mut h = [0.0; 4];
        for (k, nk) in n.iter().enumerate().take(self.degree + 1) {
            let c = &self.points[i - self.degree + k];
            for (hm, cm) in h.iter_mut().zip(c.iter()) {
                *hm += nk * cm;
            }
        }
        [h[0] / h[3], h[1] / h[3], h[2] / h[3]]
    }

    /// How far a point is from the segment between two others.
    fn off_chord(p: P3, a: P3, b: P3) -> f64 {
        let ab = sub(b, a);
        let length2 = dot(ab, ab);
        if length2 <= 0.0 {
            return distance(p, a);
        }
        let k = (dot(sub(p, a), ab) / length2).clamp(0.0, 1.0);
        let foot = [a[0] + k * ab[0], a[1] + k * ab[1], a[2] + k * ab[2]];
        distance(p, foot)
    }

    fn split(
        &self,
        a: f64,
        b: f64,
        depth: usize,
        tolerance: f64,
        max_pieces: usize,
        out: &mut Vec<f64>,
    ) -> Result<(), String> {
        let (pa, pb) = (self.at(a), self.at(b));
        let off = [0.25, 0.5, 0.75]
            .iter()
            .map(|f| Self::off_chord(self.at(a + (b - a) * f), pa, pb))
            .fold(0.0, f64::max);
        if off > tolerance && depth < DEPTH && b - a > f64::EPSILON * b.abs().max(1.0) * 4.0 {
            let m = a + (b - a) / 2.0;
            self.split(a, m, depth + 1, tolerance, max_pieces, out)?;
            self.split(m, b, depth + 1, tolerance, max_pieces, out)
        } else {
            if out.len() >= max_pieces {
                return Err(over_limit(&format!(
                    "a curve needs more than the {max_pieces} straight pieces that the settings allow"
                )));
            }
            out.push(b);
            Ok(())
        }
    }

    /// The parameters of the corners of the straight pieces from `from` to `to` (either may be the
    /// larger), the two ends included; no chord is farther from the curve than `tolerance_nm`.
    pub(crate) fn pieces(
        &self,
        from: f64,
        to: f64,
        tolerance_nm: f64,
        max_pieces: usize,
    ) -> Result<Vec<f64>, String> {
        let (lo, hi) = (from.min(to), from.max(to));
        let mut marks = vec![lo];
        for &k in &self.knots {
            if k > lo && k < hi && marks.last().is_some_and(|last| k > *last) {
                marks.push(k);
            }
        }
        marks.push(hi);
        let mut out = vec![lo];
        for w in marks.windows(2) {
            for j in 0..self.degree {
                let a = w[0] + (w[1] - w[0]) * j as f64 / self.degree as f64;
                let b = if j + 1 == self.degree {
                    w[1]
                } else {
                    w[0] + (w[1] - w[0]) * (j + 1) as f64 / self.degree as f64
                };
                self.split(a, b, 0, tolerance_nm, max_pieces, &mut out)?;
            }
        }
        if from > to {
            out.reverse();
        }
        Ok(out)
    }

    /// The parameter of the point of the curve nearest to `p` and how far it is, found over
    /// `steps` samples of the range and narrowed down from the best of them.
    pub(crate) fn nearest(&self, p: P3, steps: usize) -> (f64, f64) {
        let (lo, hi) = self.domain();
        let n = (self.points.len() * self.degree * 2).clamp(16, steps.max(16));
        let at = |i: usize| lo + (hi - lo) * i as f64 / n as f64;
        let mut best = (0usize, f64::INFINITY);
        for i in 0..=n {
            let d = distance(self.at(at(i)), p);
            if d < best.1 {
                best = (i, d);
            }
        }
        let (mut a, mut b) = (at(best.0.saturating_sub(1)), at((best.0 + 1).min(n)));
        for _ in 0..60 {
            let third = (b - a) / 3.0;
            let (m1, m2) = (a + third, b - third);
            if distance(self.at(m1), p) < distance(self.at(m2), p) {
                b = m2;
            } else {
                a = m1;
            }
        }
        let t = (a + b) / 2.0;
        let d = distance(self.at(t), p);
        if d <= best.1 {
            (t, d)
        } else {
            (at(best.0), best.1)
        }
    }
}

/// The knots of one whole turn of a circle as a rational quadratic B-spline (four arcs of a
/// quarter turn, each between two corners of a square), as the parameters go from 0 to 1.
const TURN_KNOTS: [f64; 12] = [
    0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
];

/// The nine control points of a whole turn of a circle, as the offsets along the two axes of its
/// plane (in units of the radius) and the weight of each: the corners of the square that holds the
/// circle have the weight of a half of the square root of two, the middles of its sides one.
const TURN_NET: [(f64, f64, f64); 9] = [
    (1.0, 0.0, 1.0),
    (1.0, 1.0, std::f64::consts::FRAC_1_SQRT_2),
    (0.0, 1.0, 1.0),
    (-1.0, 1.0, std::f64::consts::FRAC_1_SQRT_2),
    (-1.0, 0.0, 1.0),
    (-1.0, -1.0, std::f64::consts::FRAC_1_SQRT_2),
    (0.0, -1.0, 1.0),
    (1.0, -1.0, std::f64::consts::FRAC_1_SQRT_2),
    (1.0, 0.0, 1.0),
];

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Curve {
    /// How many control points the curve has.
    pub(crate) fn control_count(&self) -> usize {
        self.points.len()
    }

    /// A whole circle of the radius `radius` about `centre`, in the plane of the directions `x`
    /// and `y` (unit, at right angles): an exact rational curve that starts at the point of `x`
    /// and goes round towards `y`, its parameter going from 0 to 1.
    pub(crate) fn circle(centre: P3, x: P3, y: P3, radius: f64) -> Curve {
        Curve::ellipse(centre, x, y, (radius, radius))
    }

    /// A whole ellipse with the semi axis `semi.0` along `x` and `semi.1` along `y`, written like
    /// [`Curve::circle`] (an ellipse is a circle stretched, and so is its exact rational curve).
    pub(crate) fn ellipse(centre: P3, x: P3, y: P3, semi: (f64, f64)) -> Curve {
        let points = TURN_NET
            .iter()
            .map(|&(cx, cy, w)| {
                let p: P3 = [0, 1, 2].map(|k| centre[k] + semi.0 * cx * x[k] + semi.1 * cy * y[k]);
                [p[0] * w, p[1] * w, p[2] * w, w]
            })
            .collect();
        Curve::new(2, TURN_KNOTS.to_vec(), points)
    }

    /// The surface of linear extrusion of the curve along `by` (in nanometres): `u` runs along the
    /// curve and `v` from 0 to 1 along `by`, so that every point of the surface is a point of the
    /// curve moved by `v * by`. It is exact, and rational when the curve is.
    pub(crate) fn extruded(&self, by: P3) -> Surface {
        let mut points = Vec::with_capacity(self.points.len() * 2);
        for h in &self.points {
            points.push(*h);
            points.push([
                h[0] + h[3] * by[0],
                h[1] + h[3] * by[1],
                h[2] + h[3] * by[2],
                h[3],
            ]);
        }
        Surface::new(
            (self.degree, 1),
            (self.knots.clone(), vec![0.0, 0.0, 1.0, 1.0]),
            (self.points.len(), 2),
            points,
        )
    }

    /// The surface of revolution of the curve about the line through `origin` along `axis`: `u`
    /// is the angle, from 0 to 1 for one whole turn counter-clockwise about the axis (the curve is
    /// where `u` is 0), and `v` runs along the curve. It is exact: the circle that each control
    /// point draws is the rational curve of a whole turn. `None` when the axis has no direction.
    pub(crate) fn revolved(&self, origin: P3, axis: P3) -> Option<Surface> {
        let length = dot(axis, axis).sqrt();
        if !(length.is_finite() && length > 0.0) {
            return None;
        }
        let a = axis.map(|v| v / length);
        let mut points = Vec::with_capacity(TURN_NET.len() * self.points.len());
        for &(cx, cy, f) in &TURN_NET {
            for h in &self.points {
                let w = h[3];
                let q: P3 = [h[0] / w, h[1] / w, h[2] / w];
                let along = dot(sub(q, origin), a);
                let foot: P3 = [0, 1, 2].map(|k| origin[k] + along * a[k]);
                let r = sub(q, foot);
                let s = cross(a, r);
                let p: P3 = [0, 1, 2].map(|k| foot[k] + cx * r[k] + cy * s[k]);
                let wf = w * f;
                points.push([p[0] * wf, p[1] * wf, p[2] * wf, wf]);
            }
        }
        Some(Surface::new(
            (2, self.degree),
            (TURN_KNOTS.to_vec(), self.knots.clone()),
            (TURN_NET.len(), self.points.len()),
            points,
        ))
    }
}

/// A rational B-spline surface: a net of control points, `points[i * nv + j]` for the row `i`
/// along `u` and the column `j` along `v`.
#[derive(Debug, Clone)]
pub(crate) struct Surface {
    du: usize,
    dv: usize,
    ku: Vec<f64>,
    kv: Vec<f64>,
    nu: usize,
    nv: usize,
    points: Vec<[f64; 4]>,
    /// Whether the surface closes on itself along `u` and along `v` (its two ends are one line).
    closed: (bool, bool),
}

/// The place of a point in the parameters of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Found {
    /// The parameters `(u, v)`.
    pub uv: [f64; 2],
    /// How far the surface is from the point, in nanometres.
    pub off_nm: f64,
}

impl Surface {
    /// A surface from checked parts.
    pub(crate) fn new(
        degrees: (usize, usize),
        knots: (Vec<f64>, Vec<f64>),
        net: (usize, usize),
        points: Vec<[f64; 4]>,
    ) -> Surface {
        Surface {
            du: degrees.0,
            dv: degrees.1,
            ku: knots.0,
            kv: knots.1,
            nu: net.0,
            nv: net.1,
            points,
            closed: (false, false),
        }
    }

    /// The same surface told whether it closes on itself: along `u` when the points at both ends
    /// of the range of `u` are the same along the whole of `v` (to within `on_nm`), and likewise
    /// along `v`. A parameter outside the range of a closed direction then goes round it.
    pub(crate) fn with_closure(mut self, on_nm: f64) -> Surface {
        let on_nm = on_nm.min(CLOSE_NM);
        let (ru, rv) = self.domain();
        let (mut closed_u, mut closed_v) = (true, true);
        for k in 0..=8u8 {
            let f = f64::from(k) / 8.0;
            let v = rv[0] + (rv[1] - rv[0]) * f;
            let u = ru[0] + (ru[1] - ru[0]) * f;
            if distance(self.at(ru[0], v), self.at(ru[1], v)) > on_nm {
                closed_u = false;
            }
            if distance(self.at(u, rv[0]), self.at(u, rv[1])) > on_nm {
                closed_v = false;
            }
        }
        self.closed = (closed_u, closed_v);
        self
    }

    /// The length of the range of `u` and of `v` when the surface closes on itself along it.
    pub(crate) fn periods(&self) -> (Option<f64>, Option<f64>) {
        let (ru, rv) = self.domain();
        (
            self.closed.0.then_some(ru[1] - ru[0]),
            self.closed.1.then_some(rv[1] - rv[0]),
        )
    }

    /// Whether the parameters are at a pole of a closed surface: a place where the whole of one
    /// parameter is the same point, so that the other parameter says nothing.
    pub(crate) fn is_pole(&self, uv: [f64; 2], on_nm: f64) -> bool {
        let on_nm = on_nm.min(CLOSE_NM);
        let (ru, rv) = self.domain();
        let mut pole = false;
        if self.closed.0 {
            let a = self.at(ru[0], uv[1]);
            pole |= (1..4u8).all(|k| {
                let u = ru[0] + (ru[1] - ru[0]) * f64::from(k) / 4.0;
                distance(a, self.at(u, uv[1])) <= on_nm
            });
        }
        if self.closed.1 {
            let a = self.at(uv[0], rv[0]);
            pole |= (1..4u8).all(|k| {
                let v = rv[0] + (rv[1] - rv[0]) * f64::from(k) / 4.0;
                distance(a, self.at(uv[0], v)) <= on_nm
            });
        }
        pole
    }

    /// The range of `u` and the range of `v`.
    pub(crate) fn domain(&self) -> ([f64; 2], [f64; 2]) {
        (
            [self.ku[self.du], self.ku[self.nu]],
            [self.kv[self.dv], self.kv[self.nv]],
        )
    }

    /// The point of the surface at `(u, v)`, in nanometres: a parameter outside its range is taken
    /// to the end of the range, or round to the other side when the surface closes along it.
    pub(crate) fn at(&self, u: f64, v: f64) -> P3 {
        let (ru, rv) = self.domain();
        let fold = |x: f64, r: [f64; 2], closed: bool| {
            if closed && !(r[0]..=r[1]).contains(&x) {
                r[0] + (x - r[0]).rem_euclid(r[1] - r[0])
            } else {
                x.clamp(r[0], r[1])
            }
        };
        let (u, v) = (fold(u, ru, self.closed.0), fold(v, rv, self.closed.1));
        let iu = span(&self.ku, self.du, self.nu, u);
        let iv = span(&self.kv, self.dv, self.nv, v);
        let bu = basis(&self.ku, self.du, iu, u);
        let bv = basis(&self.kv, self.dv, iv, v);
        let mut h = [0.0; 4];
        for (a, nu) in bu.iter().enumerate().take(self.du + 1) {
            for (b, nv) in bv.iter().enumerate().take(self.dv + 1) {
                let c = &self.points[(iu - self.du + a) * self.nv + (iv - self.dv + b)];
                let weight = nu * nv;
                for (hm, cm) in h.iter_mut().zip(c.iter()) {
                    *hm += weight * cm;
                }
            }
        }
        [h[0] / h[3], h[1] / h[3], h[2] / h[3]]
    }

    /// The two derivatives of the surface at `(u, v)`, by differences about the point.
    fn slopes(&self, uv: [f64; 2]) -> (P3, P3) {
        let (ru, rv) = self.domain();
        let (hu, hv) = ((ru[1] - ru[0]) * 1.0e-6, (rv[1] - rv[0]) * 1.0e-6);
        let along = |lo: [f64; 2], hi: [f64; 2], step: f64| {
            let (a, b) = (self.at(lo[0], lo[1]), self.at(hi[0], hi[1]));
            let spread = step.max(f64::MIN_POSITIVE);
            [
                (b[0] - a[0]) / spread,
                (b[1] - a[1]) / spread,
                (b[2] - a[2]) / spread,
            ]
        };
        let clamp_u = |u: f64| u.clamp(ru[0], ru[1]);
        let clamp_v = |v: f64| v.clamp(rv[0], rv[1]);
        let (u0, u1) = (clamp_u(uv[0] - hu), clamp_u(uv[0] + hu));
        let (v0, v1) = (clamp_v(uv[1] - hv), clamp_v(uv[1] + hv));
        (
            along([u0, uv[1]], [u1, uv[1]], u1 - u0),
            along([uv[0], v0], [uv[0], v1], v1 - v0),
        )
    }

    /// A grid of points of the surface, `sides` pieces of each parameter.
    pub(crate) fn grid(&self, sides: usize) -> Vec<([f64; 2], P3)> {
        let (ru, rv) = self.domain();
        let sides = sides.clamp(2, 128);
        let mut out = Vec::with_capacity((sides + 1) * (sides + 1));
        for i in 0..=sides {
            for j in 0..=sides {
                let u = ru[0] + (ru[1] - ru[0]) * i as f64 / sides as f64;
                let v = rv[0] + (rv[1] - rv[0]) * j as f64 / sides as f64;
                out.push(([u, v], self.at(u, v)));
            }
        }
        out
    }

    /// The `(u, v)` that bring the surface nearest to `p`, from the nearest point of the grid and,
    /// when given, from `hint` (the place of the corner before), by steps of Gauss and Newton
    /// that never go out of the ranges.
    pub(crate) fn find(&self, grid: &[([f64; 2], P3)], p: P3, hint: Option<[f64; 2]>) -> Found {
        let mut starts: Vec<[f64; 2]> = Vec::with_capacity(2);
        if let Some(h) = hint {
            starts.push(h);
        }
        let nearest = grid.iter().map(|(uv, q)| (*uv, distance(*q, p))).fold(
            None::<([f64; 2], f64)>,
            |best, c| match best {
                Some(b) if b.1 <= c.1 => Some(b),
                _ => Some(c),
            },
        );
        if let Some((uv, _)) = nearest {
            starts.push(uv);
        }
        let mut best: Option<Found> = None;
        for start in starts {
            let found = self.refine(p, start);
            if best.is_none_or(|b| found.off_nm < b.off_nm) {
                best = Some(found);
            }
        }
        let (ru, rv) = self.domain();
        let mut found = best.unwrap_or(Found {
            uv: [ru[0], rv[0]],
            off_nm: f64::INFINITY,
        });
        // a parameter within a hair of the end of its range is that end, so that the corners of a
        // side of the range lie on one straight line in the plane of the parameters
        let snap = |value: f64, range: [f64; 2]| {
            let hair = (range[1] - range[0]) * 1.0e-9;
            if (value - range[0]).abs() <= hair {
                range[0]
            } else if (range[1] - value).abs() <= hair {
                range[1]
            } else {
                value
            }
        };
        found.uv = [snap(found.uv[0], ru), snap(found.uv[1], rv)];
        found
    }

    fn refine(&self, p: P3, start: [f64; 2]) -> Found {
        let (ru, rv) = self.domain();
        let mut uv = start;
        let mut current = distance(self.at(uv[0], uv[1]), p);
        for _ in 0..40 {
            let s = self.at(uv[0], uv[1]);
            let r = sub(s, p);
            let (su, sv) = self.slopes(uv);
            let (a, b, c) = (dot(su, su), dot(su, sv), dot(sv, sv));
            let (gu, gv) = (dot(su, r), dot(sv, r));
            let det = a * c - b * b;
            if det.abs() <= 1.0e-24 * (a * c).abs().max(f64::MIN_POSITIVE) || !det.is_finite() {
                break;
            }
            let (du, dv) = (-(c * gu - b * gv) / det, -(a * gv - b * gu) / det);
            let mut step = 1.0;
            let mut improved = false;
            for _ in 0..8 {
                let candidate = [
                    (uv[0] + step * du).clamp(ru[0], ru[1]),
                    (uv[1] + step * dv).clamp(rv[0], rv[1]),
                ];
                let d = distance(self.at(candidate[0], candidate[1]), p);
                if d < current {
                    uv = candidate;
                    current = d;
                    improved = true;
                    break;
                }
                step /= 2.0;
            }
            if !improved
                || ((step * du).abs() < (ru[1] - ru[0]) * 1.0e-12
                    && (step * dv).abs() < (rv[1] - rv[0]) * 1.0e-12)
            {
                break;
            }
        }
        Found {
            uv,
            off_nm: current,
        }
    }

    /// The length of the surface along `u` and along `v`, in nanometres (the mean of three lines
    /// of each), at least one each.
    pub(crate) fn lengths(&self) -> (f64, f64) {
        let (ru, rv) = self.domain();
        let steps = 16;
        let mut along_u = 0.0;
        let mut along_v = 0.0;
        for fixed in [0.0, 0.5, 1.0] {
            let v = rv[0] + (rv[1] - rv[0]) * fixed;
            let u = ru[0] + (ru[1] - ru[0]) * fixed;
            let mut previous_u = self.at(ru[0], v);
            let mut previous_v = self.at(u, rv[0]);
            for k in 1..=steps {
                let t = k as f64 / steps as f64;
                let a = self.at(ru[0] + (ru[1] - ru[0]) * t, v);
                along_u += distance(a, previous_u) / 3.0;
                previous_u = a;
                let b = self.at(u, rv[0] + (rv[1] - rv[0]) * t);
                along_v += distance(b, previous_v) / 3.0;
                previous_v = b;
            }
        }
        (along_u.max(1.0), along_v.max(1.0))
    }
}

/// A corner of the outline of a face: its place in the parameters and the vertex of the mesh.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Corner {
    /// The parameters `(u, v)`.
    pub uv: [f64; 2],
    /// The vertex of the mesh.
    pub id: u32,
}

/// A point of the cut face.
#[derive(Debug, Clone, Copy)]
struct Node {
    uv: [f64; 2],
    /// The point of the surface at `uv`, to measure how much the surface bends.
    on_surface: P3,
    id: u32,
}

fn key(a: usize, b: usize) -> (usize, usize) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

/// The triangles of a face on a surface: its outer outline and the outlines of its holes, as
/// corners with their parameters. The triangles come back as numbers of vertices of the mesh, going
/// counter-clockwise in the plane of the parameters, which is the side that the normal of the
/// surface (`dS/du x dS/dv`) turns to. `new_vertex` makes the vertex of a point that the cutting
/// adds inside the face.
pub(crate) fn cut_face(
    surface: &Surface,
    outer: &[Corner],
    holes: &[Vec<Corner>],
    tolerance_nm: f64,
    max_triangles: usize,
    new_vertex: &mut dyn FnMut(P3) -> u32,
) -> Result<Vec<[u32; 3]>, String> {
    let (ru, rv) = surface.domain();
    let (lu, lv) = surface.lengths();
    let (scale_u, scale_v) = (lu / (ru[1] - ru[0]) / 1.0e6, lv / (rv[1] - rv[0]) / 1.0e6);
    let mut nodes: Vec<Node> = Vec::new();
    let mut ring = |corners: &[Corner]| -> Vec<Pt> {
        corners
            .iter()
            .map(|c| {
                let index = nodes.len() as u32;
                nodes.push(Node {
                    uv: c.uv,
                    on_surface: surface.at(c.uv[0], c.uv[1]),
                    id: c.id,
                });
                (
                    index,
                    (c.uv[0] - ru[0]) * scale_u,
                    (c.uv[1] - rv[0]) * scale_v,
                )
            })
            .collect()
    };
    let outer_ring = ring(outer);
    let hole_rings: Vec<Vec<Pt>> = holes.iter().map(|h| ring(h.as_slice())).collect();
    let cut = triangulate::triangulate(&outer_ring, &hole_rings).ok_or_else(|| {
        refused(
            "the outlines of the face cross or touch in the plane of the parameters of the surface (or they go round a closed surface with no seam edge, which is not read)",
        )
    })?;
    let mut triangles: Vec<[usize; 3]> = cut
        .iter()
        .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
        .collect();
    if triangles.len() > max_triangles {
        return Err(over_limit(
            "the face needs more triangles than the settings allow",
        ));
    }
    for _ in 0..ROUNDS {
        let mut count: BTreeMap<(usize, usize), u32> = BTreeMap::new();
        for t in &triangles {
            for e in 0..3 {
                *count.entry(key(t[e], t[(e + 1) % 3])).or_insert(0) += 1;
            }
        }
        let mut marked: BTreeSet<(usize, usize)> = BTreeSet::new();
        for (&(a, b), &n) in &count {
            if n < 2 {
                continue;
            }
            let (na, nb) = (nodes[a], nodes[b]);
            let m = surface.at((na.uv[0] + nb.uv[0]) / 2.0, (na.uv[1] + nb.uv[1]) / 2.0);
            let flat = [
                (na.on_surface[0] + nb.on_surface[0]) / 2.0,
                (na.on_surface[1] + nb.on_surface[1]) / 2.0,
                (na.on_surface[2] + nb.on_surface[2]) / 2.0,
            ];
            if distance(m, flat) > tolerance_nm {
                marked.insert((a, b));
            }
        }
        for t in &triangles {
            let [a, b, c] = [nodes[t[0]], nodes[t[1]], nodes[t[2]]];
            let centre = surface.at(
                (a.uv[0] + b.uv[0] + c.uv[0]) / 3.0,
                (a.uv[1] + b.uv[1] + c.uv[1]) / 3.0,
            );
            let flat = [
                (a.on_surface[0] + b.on_surface[0] + c.on_surface[0]) / 3.0,
                (a.on_surface[1] + b.on_surface[1] + c.on_surface[1]) / 3.0,
                (a.on_surface[2] + b.on_surface[2] + c.on_surface[2]) / 3.0,
            ];
            if distance(centre, flat) <= tolerance_nm {
                continue;
            }
            let mut longest: Option<((usize, usize), f64)> = None;
            let mut already = false;
            for e in 0..3 {
                let k = key(t[e], t[(e + 1) % 3]);
                if count.get(&k).copied().unwrap_or(0) < 2 {
                    continue;
                }
                if marked.contains(&k) {
                    already = true;
                }
                let length = distance(nodes[k.0].on_surface, nodes[k.1].on_surface);
                if longest.is_none_or(|(_, l)| length > l) {
                    longest = Some((k, length));
                }
            }
            if !already {
                if let Some((k, _)) = longest {
                    marked.insert(k);
                }
            }
        }
        if marked.is_empty() {
            break;
        }
        if triangles.len() + 2 * marked.len() > max_triangles {
            return Err(over_limit(
                "the face needs more triangles than the settings allow",
            ));
        }
        let mut middle: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for &(a, b) in &marked {
            let (na, nb) = (nodes[a], nodes[b]);
            let uv = [(na.uv[0] + nb.uv[0]) / 2.0, (na.uv[1] + nb.uv[1]) / 2.0];
            let on_surface = surface.at(uv[0], uv[1]);
            nodes.push(Node {
                uv,
                on_surface,
                id: new_vertex(on_surface),
            });
            middle.insert((a, b), nodes.len() - 1);
        }
        let mut next: Vec<[usize; 3]> = Vec::with_capacity(triangles.len() * 2);
        for t in &triangles {
            let [a, b, c] = *t;
            let ab = middle.get(&key(a, b)).copied();
            let bc = middle.get(&key(b, c)).copied();
            let ca = middle.get(&key(c, a)).copied();
            match (ab, bc, ca) {
                (None, None, None) => next.push([a, b, c]),
                (Some(m), None, None) => {
                    next.push([a, m, c]);
                    next.push([m, b, c]);
                }
                (None, Some(m), None) => {
                    next.push([a, b, m]);
                    next.push([a, m, c]);
                }
                (None, None, Some(m)) => {
                    next.push([a, b, m]);
                    next.push([m, b, c]);
                }
                (Some(x), Some(y), None) => {
                    next.push([x, b, y]);
                    next.push([a, x, y]);
                    next.push([a, y, c]);
                }
                (None, Some(y), Some(z)) => {
                    next.push([y, c, z]);
                    next.push([a, b, y]);
                    next.push([a, y, z]);
                }
                (Some(x), None, Some(z)) => {
                    next.push([a, x, z]);
                    next.push([x, b, c]);
                    next.push([x, c, z]);
                }
                (Some(x), Some(y), Some(z)) => {
                    next.push([a, x, z]);
                    next.push([x, b, y]);
                    next.push([z, y, c]);
                    next.push([x, y, z]);
                }
            }
        }
        triangles = next;
        if triangles.len() > max_triangles {
            return Err(over_limit(
                "the face needs more triangles than the settings allow",
            ));
        }
    }
    // a triangle with two of its corners at one vertex is a piece of nothing: drop it
    Ok(triangles
        .iter()
        .map(|t| [nodes[t[0]].id, nodes[t[1]].id, nodes[t[2]].id])
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0])
        .collect())
}
