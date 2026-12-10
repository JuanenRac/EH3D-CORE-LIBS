// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_import/spline.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The B-spline curves and surfaces of a STEP file: reading their entities, the corners of an edge
//! that lies on a curve and the triangles of a face that lies on a surface. The mathematics, the
//! limits and the cutting are in [`crate::step_spline`].
//!
//! The entities are the `B_SPLINE_CURVE_WITH_KNOTS` and the `B_SPLINE_SURFACE_WITH_KNOTS`, alone
//! or as the parts of an entity of several names that also holds the `RATIONAL_B_SPLINE_CURVE` or
//! `RATIONAL_B_SPLINE_SURFACE` with the weights (the way programs write a rational B-spline). A
//! B-spline written without its knots (`UNIFORM_`, `QUASI_UNIFORM_` or `BEZIER_` curve or surface)
//! has them made by [`sp::derived_knots`] from its form, as the standard defines them.
//!
//! A surface that closes on itself (a cylinder, a ball, a torus) is told so, and a face whose
//! outline crosses its seam has the parameters of its corners carried round to the side they came
//! from, so that the outline is one piece in the plane of the parameters.

use super::{Arg, Entity, Reader, StepLimits};
use crate::mesh::{Builder, P3};
use crate::step_spline::{self as sp, Corner, Curve, KnotKind, Surface};

const CURVES: [&str; 5] = [
    "B_SPLINE_CURVE_WITH_KNOTS",
    "B_SPLINE_CURVE",
    "BEZIER_CURVE",
    "QUASI_UNIFORM_CURVE",
    "UNIFORM_CURVE",
];

const SURFACES: [&str; 5] = [
    "B_SPLINE_SURFACE_WITH_KNOTS",
    "B_SPLINE_SURFACE",
    "BEZIER_SURFACE",
    "QUASI_UNIFORM_SURFACE",
    "UNIFORM_SURFACE",
];

/// The arguments of the part of an entity that has the name: the entity itself, or the part of an
/// entity of several names.
fn part<'a>(e: &'a Entity, name: &str) -> Option<&'a [Arg]> {
    if e.name == name {
        return Some(&e.args);
    }
    if e.name.is_empty() {
        for a in &e.args {
            if let Arg::Typed(n, v) = a {
                if n == name {
                    return Some(v.as_slice());
                }
            }
        }
    }
    None
}

/// The form of a B-spline written without knots, by the name of its entity or of one of its parts.
fn derived(e: &Entity, names: [&str; 3]) -> Option<KnotKind> {
    let kinds = [KnotKind::Uniform, KnotKind::QuasiUniform, KnotKind::Bezier];
    names
        .iter()
        .zip(kinds)
        .find(|(n, _)| part(e, n).is_some())
        .map(|(_, k)| k)
}

const CURVE_FORMS: [&str; 3] = ["UNIFORM_CURVE", "QUASI_UNIFORM_CURVE", "BEZIER_CURVE"];
const SURFACE_FORMS: [&str; 3] = ["UNIFORM_SURFACE", "QUASI_UNIFORM_SURFACE", "BEZIER_SURFACE"];

/// Where the knots of one direction come from: the multiplicities and the knots written in the
/// file, or the form of the B-spline that makes them.
#[derive(Clone, Copy)]
enum KnotSource<'a> {
    Written(Option<&'a Arg>, Option<&'a Arg>),
    Made(KnotKind),
}

/// Whether the entity is a B-spline curve (or a part of one that has no form to make its knots).
pub(super) fn is_curve(e: &Entity) -> bool {
    CURVES.iter().any(|n| part(e, n).is_some())
}

/// Whether the entity is a B-spline surface (or a part of one that has no form to make its knots).
pub(super) fn is_surface(e: &Entity) -> bool {
    SURFACES.iter().any(|n| part(e, n).is_some())
}

fn named(e: &Entity) -> &str {
    if e.name.is_empty() {
        "an entity of several names"
    } else {
        &e.name
    }
}

/// A whole number that is an argument.
fn whole(arg: Option<&Arg>, what: &str) -> Result<usize, String> {
    match arg {
        Some(Arg::Num(n)) if n.fract() == 0.0 && (0.0..=1.0e9).contains(n) => Ok(*n as usize),
        _ => Err(sp::refused(&format!("{what} is not a whole number"))),
    }
}

/// The items of a list argument, no more than `most`.
fn items<'a>(arg: Option<&'a Arg>, what: &str, most: usize) -> Result<&'a [Arg], String> {
    match arg {
        Some(Arg::List(v)) => {
            if v.len() > most {
                Err(sp::over_limit(&format!(
                    "{} {what}, and the settings allow {most}",
                    v.len()
                )))
            } else {
                Ok(v.as_slice())
            }
        }
        _ => Err(sp::refused(&format!("{what} is not a list"))),
    }
}

fn numbers(arg: Option<&Arg>, what: &str, most: usize) -> Result<Vec<f64>, String> {
    items(arg, what, most)?
        .iter()
        .map(|a| match a {
            Arg::Num(n) => Ok(*n),
            _ => Err(sp::refused(&format!(
                "{what} hold something that is not a number"
            ))),
        })
        .collect()
}

fn wholes(arg: Option<&Arg>, what: &str, most: usize) -> Result<Vec<usize>, String> {
    items(arg, what, most)?
        .iter()
        .map(|a| whole(Some(a), what))
        .collect()
}

/// The control points of a curve as the numbers of their entities.
fn point_refs(arg: Option<&Arg>, most: usize) -> Result<Vec<usize>, String> {
    items(arg, "control points", most)?
        .iter()
        .map(|a| match a {
            Arg::Ref(r) => Ok(*r),
            _ => Err(sp::refused("a control point is not a reference")),
        })
        .collect()
}

/// The net of control points of a surface as the numbers of their entities, row by row; every row
/// has as many points as the first, and the whole net is no more than `most` points.
fn net_refs(arg: Option<&Arg>, most: usize) -> Result<Vec<Vec<usize>>, String> {
    let rows = items(arg, "rows of control points", most)?;
    let mut out: Vec<Vec<usize>> = Vec::with_capacity(rows.len());
    let mut total = 0usize;
    for row in rows {
        let refs = point_refs(Some(row), most)?;
        total += refs.len();
        if total > most {
            return Err(sp::over_limit(&format!(
                "a net of more than {most} control points, and the settings allow {most}"
            )));
        }
        if let Some(first) = out.first() {
            if first.len() != refs.len() {
                return Err(sp::refused(
                    "the rows of the net of control points do not have the same number of points",
                ));
            }
        }
        out.push(refs);
    }
    if out.is_empty() || out[0].is_empty() {
        return Err(sp::refused("the net of control points is empty"));
    }
    Ok(out)
}

struct CurveParts<'a> {
    degree: Option<&'a Arg>,
    points: Option<&'a Arg>,
    knots: KnotSource<'a>,
    weights: Option<&'a Arg>,
}

fn curve_parts(e: &Entity) -> Result<CurveParts<'_>, String> {
    if e.name == "B_SPLINE_CURVE_WITH_KNOTS" {
        return Ok(CurveParts {
            degree: e.args.get(1),
            points: e.args.get(2),
            knots: KnotSource::Written(e.args.get(6), e.args.get(7)),
            weights: None,
        });
    }
    if let Some(kind) = derived(e, CURVE_FORMS).filter(|_| !e.name.is_empty()) {
        return Ok(CurveParts {
            degree: e.args.get(1),
            points: e.args.get(2),
            knots: KnotSource::Made(kind),
            weights: None,
        });
    }
    let base = part(e, "B_SPLINE_CURVE").filter(|_| e.name.is_empty());
    let Some(base) = base else {
        return Err(sp::refused(&format!(
            "{} has no knots and no form (uniform, quasi-uniform or Bezier) to make them",
            named(e)
        )));
    };
    let knots = match (
        part(e, "B_SPLINE_CURVE_WITH_KNOTS"),
        derived(e, CURVE_FORMS),
    ) {
        (Some(k), _) => KnotSource::Written(k.first(), k.get(1)),
        (None, Some(kind)) => KnotSource::Made(kind),
        (None, None) => {
            return Err(sp::refused(&format!(
                "{} has no knots and no form (uniform, quasi-uniform or Bezier) to make them",
                named(e)
            )))
        }
    };
    Ok(CurveParts {
        degree: base.first(),
        points: base.get(1),
        knots,
        weights: part(e, "RATIONAL_B_SPLINE_CURVE").and_then(|w| w.first()),
    })
}

struct SurfaceParts<'a> {
    degrees: (Option<&'a Arg>, Option<&'a Arg>),
    points: Option<&'a Arg>,
    knots: (KnotSource<'a>, KnotSource<'a>),
    weights: Option<&'a Arg>,
}

fn surface_parts(e: &Entity) -> Result<SurfaceParts<'_>, String> {
    if e.name == "B_SPLINE_SURFACE_WITH_KNOTS" {
        return Ok(SurfaceParts {
            degrees: (e.args.get(1), e.args.get(2)),
            points: e.args.get(3),
            knots: (
                KnotSource::Written(e.args.get(8), e.args.get(10)),
                KnotSource::Written(e.args.get(9), e.args.get(11)),
            ),
            weights: None,
        });
    }
    if let Some(kind) = derived(e, SURFACE_FORMS).filter(|_| !e.name.is_empty()) {
        return Ok(SurfaceParts {
            degrees: (e.args.get(1), e.args.get(2)),
            points: e.args.get(3),
            knots: (KnotSource::Made(kind), KnotSource::Made(kind)),
            weights: None,
        });
    }
    let base = part(e, "B_SPLINE_SURFACE").filter(|_| e.name.is_empty());
    let Some(base) = base else {
        return Err(sp::refused(&format!(
            "{} has no knots and no form (uniform, quasi-uniform or Bezier) to make them",
            named(e)
        )));
    };
    let knots = match (
        part(e, "B_SPLINE_SURFACE_WITH_KNOTS"),
        derived(e, SURFACE_FORMS),
    ) {
        (Some(k), _) => (
            KnotSource::Written(k.first(), k.get(2)),
            KnotSource::Written(k.get(1), k.get(3)),
        ),
        (None, Some(kind)) => (KnotSource::Made(kind), KnotSource::Made(kind)),
        (None, None) => {
            return Err(sp::refused(&format!(
                "{} has no knots and no form (uniform, quasi-uniform or Bezier) to make them",
                named(e)
            )))
        }
    };
    Ok(SurfaceParts {
        degrees: (base.first(), base.get(1)),
        points: base.get(2),
        knots,
        weights: part(e, "RATIONAL_B_SPLINE_SURFACE").and_then(|w| w.first()),
    })
}

fn distance(a: P3, b: P3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

impl Reader<'_> {
    /// The B-spline curve of an entity, checked against the limits of the settings.
    pub(super) fn spline_curve(&self, id: usize) -> Result<Curve, String> {
        let e = self.entity(id)?;
        let parts = curve_parts(e)?;
        let lim = &self.spline;
        let max_control = lim.max_control as usize;
        let degree = whole(parts.degree, "the degree of the curve")?;
        let refs = point_refs(parts.points, max_control)?;
        let weights = match parts.weights {
            Some(w) => Some(numbers(Some(w), "the weights", max_control)?),
            None => None,
        };
        let knots = self.knots_of(
            parts.knots,
            "of the curve",
            ("the multiplicities", "the knots"),
            degree,
            refs.len(),
        )?;
        let mut points = Vec::with_capacity(refs.len());
        for r in refs {
            points.push(self.point_nm(r)?);
        }
        let net = sp::homogeneous(&points, weights.as_deref())?;
        Ok(Curve::new(degree, knots, net))
    }

    /// The B-spline surface of an entity, checked against the limits of the settings.
    pub(super) fn spline_surface(&self, id: usize) -> Result<Surface, String> {
        let e = self.entity(id)?;
        let parts = surface_parts(e)?;
        let lim = &self.spline;
        let max_control = lim.max_control as usize;
        let du = whole(parts.degrees.0, "the degree of the surface along u")?;
        let dv = whole(parts.degrees.1, "the degree of the surface along v")?;
        let rows = net_refs(parts.points, max_control)?;
        let (nu, nv) = (rows.len(), rows[0].len());
        let weights = match parts.weights {
            Some(Arg::List(w_rows)) => {
                if w_rows.len() != nu {
                    return Err(sp::refused(&format!(
                        "{} rows of weights for {nu} rows of control points",
                        w_rows.len()
                    )));
                }
                let mut flat = Vec::with_capacity(nu * nv);
                for row in w_rows {
                    flat.extend(numbers(Some(row), "the weights", max_control)?);
                }
                Some(flat)
            }
            Some(_) => return Err(sp::refused("the weights are not a list of rows")),
            None => None,
        };
        let ku = self.knots_of(
            parts.knots.0,
            "along u",
            ("the multiplicities along u", "the knots along u"),
            du,
            nu,
        )?;
        let kv = self.knots_of(
            parts.knots.1,
            "along v",
            ("the multiplicities along v", "the knots along v"),
            dv,
            nv,
        )?;
        let mut points = Vec::with_capacity(nu * nv);
        for row in rows {
            for r in row {
                points.push(self.point_nm(r)?);
            }
        }
        let net = sp::homogeneous(&points, weights.as_deref())?;
        Ok(Surface::new((du, dv), (ku, kv), (nu, nv), net).with_closure(lim.on_nm()))
    }

    /// The curve that a surface of revolution or of linear extrusion sweeps: a B-spline curve, or a
    /// whole circle or ellipse (`CIRCLE`, `ELLIPSE`). A straight line has no ends to sweep from and
    /// is not read, nor is any other curve.
    fn swept_curve(&self, id: usize, surface: usize) -> Result<Curve, String> {
        let e = self.entity(id)?;
        if is_curve(e) {
            return self.spline_curve(id);
        }
        if e.name == "CIRCLE" {
            let placement = Self::reference(&e.args, 1, id, "CIRCLE")?;
            let radius = self.length(&e.args, 2, id)?;
            if !(radius.is_finite() && radius > 0.0) {
                return Err(sp::refused(&format!("#{id}: the circle has no radius")));
            }
            let frame = self.frame(placement)?;
            let (x, y) = frame.plane_axes();
            return Ok(Curve::circle(frame.origin(), x, y, radius));
        }
        if e.name == "ELLIPSE" {
            let placement = Self::reference(&e.args, 1, id, "ELLIPSE")?;
            let first = self.length(&e.args, 2, id)?;
            let second = self.length(&e.args, 3, id)?;
            let real = |r: f64| r.is_finite() && r > 0.0;
            if !(real(first) && real(second)) {
                return Err(sp::refused(&format!("#{id}: the ellipse has no semi axes")));
            }
            let frame = self.frame(placement)?;
            let (x, y) = frame.plane_axes();
            return Ok(Curve::ellipse(frame.origin(), x, y, (first, second)));
        }
        Err(sp::refused(&format!(
            "#{surface} sweeps {} (#{id}), and only a B-spline curve, a circle or an ellipse is read",
            if e.name.is_empty() {
                "a curve of several names"
            } else {
                e.name.as_str()
            }
        )))
    }

    /// The surface of a `SURFACE_OF_REVOLUTION` or of a `SURFACE_OF_LINEAR_EXTRUSION` as the exact
    /// rational B-spline surface of the sweep, checked against the limits of the settings. For an
    /// extrusion `u` runs along the curve and `v` along the vector of the file; for a revolution
    /// `u` is the angle about the axis and `v` runs along the curve (ISO 10303-42), so that the
    /// normal of the surface and the sense of a face are the ones the standard gives.
    pub(super) fn swept_surface(&self, id: usize) -> Result<Surface, String> {
        let e = self.entity(id)?;
        let curve_id = Self::reference(&e.args, 1, id, &e.name)?;
        let curve = self.swept_curve(curve_id, id)?;
        let revolution = e.name == "SURFACE_OF_REVOLUTION";
        let lim = &self.spline;
        let most = lim.max_control as usize;
        let net = curve.control_count() * if revolution { 9 } else { 2 };
        if net > most {
            return Err(sp::over_limit(&format!(
                "a swept surface of {net} control points, and the settings allow {most}"
            )));
        }
        let surface = if revolution {
            let place = Self::reference(&e.args, 2, id, &e.name)?;
            let axis = self.typed(place, &["AXIS1_PLACEMENT"])?;
            let origin =
                self.point_nm(Self::reference(&axis.args, 1, place, "AXIS1_PLACEMENT")?)?;
            let direction = match axis.args.get(2) {
                Some(Arg::Ref(r)) => self.direction(*r)?,
                _ => [0.0, 0.0, 1.0],
            };
            curve.revolved(origin, direction).ok_or_else(|| {
                sp::refused(&format!(
                    "#{place}: the axis of the revolution has no direction"
                ))
            })?
        } else {
            let place = Self::reference(&e.args, 2, id, &e.name)?;
            let vector = self.typed(place, &["VECTOR"])?;
            let direction = self.direction(Self::reference(&vector.args, 1, place, "VECTOR")?)?;
            let magnitude = self.length(&vector.args, 2, place)?;
            if !(magnitude.is_finite() && magnitude > 0.0) {
                return Err(sp::refused(&format!(
                    "#{place}: the vector of the extrusion has no length"
                )));
            }
            curve.extruded(direction.map(|d| d * magnitude))
        };
        Ok(surface.with_closure(lim.on_nm()))
    }

    /// The knots of one direction, written out with their repeats: those the file gives, or those
    /// that the form of the B-spline makes.
    fn knots_of(
        &self,
        source: KnotSource<'_>,
        what: &str,
        words: (&str, &str),
        degree: usize,
        count: usize,
    ) -> Result<Vec<f64>, String> {
        let lim = &self.spline;
        match source {
            KnotSource::Written(multiplicities, knots) => {
                let most = lim.max_knots as usize;
                let multiplicities = wholes(multiplicities, words.0, most)?;
                let knots = numbers(knots, words.1, most)?;
                sp::expand_knots(what, degree, count, &multiplicities, &knots, lim)
            }
            KnotSource::Made(kind) => sp::derived_knots(what, kind, degree, count, lim),
        }
    }

    /// The corners of an edge on a B-spline curve from its first vertex `a` to its second `b`: the
    /// ends are the vertices given, and the corners between them are the pieces whose chords are
    /// nowhere farther from the curve than the tolerance. The edge goes the way of the curve when
    /// `same_sense`, and against it otherwise.
    pub(super) fn spline_edge_points(
        &self,
        curve_id: usize,
        a: P3,
        b: P3,
        same_sense: bool,
    ) -> Result<Vec<P3>, String> {
        let curve = self.spline_curve(curve_id)?;
        let lim = &self.spline;
        let (lo, hi) = curve.domain();
        let on = lim.on_nm();
        let steps = lim.max_pieces as usize;
        let (ta, da) = curve.nearest(a, steps);
        let (tb, db) = curve.nearest(b, steps);
        if da > on || db > on {
            return Err(sp::refused(&format!(
                "a vertex of the edge is {:.0} nm from its curve, and the settings allow {on:.0}",
                da.max(db)
            )));
        }
        let (from, to) = if distance(a, b) <= 1.0 {
            // a whole closed curve: it must start and end at the vertex
            let start = curve.at(lo);
            if distance(start, curve.at(hi)) > on || distance(start, a) > on {
                return Err(sp::refused(
                    "an edge that starts and ends at one vertex lies on a curve that does not close at that vertex",
                ));
            }
            if same_sense {
                (lo, hi)
            } else {
                (hi, lo)
            }
        } else if same_sense {
            if ta >= tb {
                return Err(sp::refused(
                    "the edge runs against the parameters of its curve",
                ));
            }
            (ta, tb)
        } else {
            if tb >= ta {
                return Err(sp::refused(
                    "the edge runs along the parameters of its curve",
                ));
            }
            (ta, tb)
        };
        let parameters = curve.pieces(from, to, lim.tolerance_nm(), lim.max_pieces as usize)?;
        let mut points: Vec<P3> = parameters.iter().map(|t| curve.at(*t)).collect();
        if let Some(first) = points.first_mut() {
            *first = a;
        }
        if let Some(last) = points.last_mut() {
            *last = b;
        }
        Ok(points)
    }
}

/// The parameters `uv` carried round the closed directions of a surface (`periods`) to the place
/// nearest to `from`, so that a step along an outline that crosses a seam is a short one.
fn carried(from: [f64; 2], uv: [f64; 2], periods: (Option<f64>, Option<f64>)) -> [f64; 2] {
    let near = |x: f64, to: f64, period: Option<f64>| match period {
        Some(p) if p > 0.0 => x + ((to - x) / p).round() * p,
        _ => x,
    };
    [
        near(uv[0], from[0], periods.0),
        near(uv[1], from[1], periods.1),
    ]
}

/// Whether a point is inside a polygon in the plane of the parameters (the rule of crossings).
fn inside(polygon: &[Corner], at: [f64; 2]) -> bool {
    let mut crossings = false;
    let n = polygon.len();
    for k in 0..n {
        let (a, b) = (polygon[k].uv, polygon[(k + 1) % n].uv);
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            crossings = !crossings;
        }
    }
    crossings
}

/// Adds the triangles of a face on a B-spline surface: the outlines of its bounds are taken to the
/// parameters of the surface, the region between them is cut, and the sense of the face turns the
/// triangles with or against the normal of the surface. The points of the outlines are the points
/// of the edges, so the face beside has the same points on the same edge.
pub(super) fn add_spline_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surface: usize,
    bounds: &[usize],
    sense: bool,
    limits: &StepLimits,
) -> Result<(), String> {
    let surf = r.spline_surface(surface)?;
    add_surface_face(r, b, id, &surf, bounds, sense, limits)
}

/// Adds the triangles of a face on a surface of revolution (`SURFACE_OF_REVOLUTION`) or of linear
/// extrusion (`SURFACE_OF_LINEAR_EXTRUSION`) of a B-spline curve, a circle or an ellipse: the surface is the
/// exact rational B-spline that the sweep makes (see [`Reader::swept_surface`]), cut like any other.
pub(super) fn add_swept_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surface: usize,
    bounds: &[usize],
    sense: bool,
    limits: &StepLimits,
) -> Result<(), String> {
    let surf = r.swept_surface(surface)?;
    add_surface_face(r, b, id, &surf, bounds, sense, limits)
}

/// The face on a surface of the file, cut into triangles (see [`add_spline_face`]).
fn add_surface_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surf: &Surface,
    bounds: &[usize],
    sense: bool,
    limits: &StepLimits,
) -> Result<(), String> {
    let lim = &r.spline;
    let grid = surf.grid(48);
    let on = lim.on_nm();
    let (ru, rv) = surf.domain();
    let (lu, lv) = surf.lengths();
    let (scale_u, scale_v) = (lu / (ru[1] - ru[0]), lv / (rv[1] - rv[0]));
    let periods = surf.periods();
    let mut outlines: Vec<(bool, f64, Vec<Corner>)> = Vec::new();
    for &bound in bounds {
        let be = r.typed(bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
        let outer = be.name == "FACE_OUTER_BOUND";
        let l = Reader::reference(&be.args, 1, bound, &be.name)?;
        let mut points = r.loop_points(l)?;
        if !Reader::flag(&be.args, 2) {
            points.reverse();
        }
        // a corner repeated, and the corner that closes the loop, are the same corner
        points.dedup();
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 {
            return Err(sp::refused(&format!(
                "#{id}: a bound of the face has fewer than three corners"
            )));
        }
        let mut corners: Vec<Corner> = Vec::with_capacity(points.len());
        let mut previous: Option<[f64; 2]> = None;
        let mut last: Option<[f64; 2]> = None;
        for p in &points {
            let found = surf.find(&grid, *p, previous);
            if found.off_nm > on {
                return Err(sp::refused(&format!(
                    "#{id}: a corner of the face is {:.0} nm from the surface, and the settings allow {on:.0}",
                    found.off_nm
                )));
            }
            if surf.is_pole(found.uv, on) {
                return Err(sp::refused(&format!(
                    "#{id}: the outline of the face goes through a pole of a closed surface (a point where one parameter says nothing), which is not read"
                )));
            }
            // across the seam of a closed surface the corner is taken to the side it came from
            let uv = match last {
                Some(l) => carried(l, found.uv, periods),
                None => found.uv,
            };
            corners.push(Corner {
                uv,
                id: b.vertex(*p),
            });
            previous = Some(found.uv);
            last = Some(uv);
        }
        // an outline that comes back to its first corner on another side of the surface goes
        // round it (a wall bounded by two circles and no seam edge)
        if let (Some(l), Some(first)) = (last, corners.first().map(|c| c.uv)) {
            if carried(l, first, periods) != first {
                return Err(sp::refused(&format!(
                    "#{id}: a bound of the face goes round a closed surface with no seam edge, which is not read"
                )));
            }
        }
        // a step along the outline that is much longer in the parameters than in space has
        // jumped across the surface
        let n = corners.len();
        for k in 0..n {
            let (c, d) = (corners[k], corners[(k + 1) % n]);
            let jump = ((d.uv[0] - c.uv[0]) * scale_u).hypot((d.uv[1] - c.uv[1]) * scale_v);
            let chord = distance(points[k], points[(k + 1) % n]);
            if jump > 4.0 * chord + 10.0 * lim.tolerance_nm() {
                return Err(sp::refused(&format!(
                    "#{id}: a step of the outline of the face is much longer in the parameters of the surface than in space, so it jumps across the surface and is not read"
                )));
            }
        }
        let mut area = 0.0;
        for k in 0..n {
            let (c, d) = (corners[k], corners[(k + 1) % n]);
            area += (c.uv[0] * scale_u) * (d.uv[1] * scale_v)
                - (d.uv[0] * scale_u) * (c.uv[1] * scale_v);
        }
        outlines.push((outer, area.abs(), corners));
    }
    if outlines.is_empty() {
        return Err(sp::refused(&format!("#{id}: the face has no bounds")));
    }
    // the outer bound is the one that says so, or else the one with the most area
    let outer_at = outlines.iter().position(|o| o.0).unwrap_or_else(|| {
        (0..outlines.len())
            .max_by(|&i, &j| outlines[i].1.total_cmp(&outlines[j].1))
            .unwrap_or(0)
    });
    let outer = outlines[outer_at].2.clone();
    let mut holes: Vec<Vec<Corner>> = outlines
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != outer_at)
        .map(|(_, o)| o.2.clone())
        .collect();
    // a hole of a closed surface is carried round to the side of the outer bound that holds it
    if periods.0.is_some() || periods.1.is_some() {
        for hole in &mut holes {
            let count = hole.len() as f64;
            let centre = [
                hole.iter().map(|c| c.uv[0]).sum::<f64>() / count,
                hole.iter().map(|c| c.uv[1]).sum::<f64>() / count,
            ];
            let steps = |period: Option<f64>| -> Vec<f64> {
                match period {
                    Some(p) => vec![0.0, -p, p],
                    None => vec![0.0],
                }
            };
            let mut shift: Option<[f64; 2]> = None;
            'search: for du in steps(periods.0) {
                for dv in steps(periods.1) {
                    if inside(&outer, [centre[0] + du, centre[1] + dv]) {
                        shift = Some([du, dv]);
                        break 'search;
                    }
                }
            }
            let Some(by) = shift else {
                return Err(sp::refused(&format!(
                    "#{id}: a hole of the face is not inside its outer bound in the parameters of the closed surface"
                )));
            };
            for c in hole.iter_mut() {
                c.uv = [c.uv[0] + by[0], c.uv[1] + by[1]];
            }
        }
    }
    let triangles = sp::cut_face(
        surf,
        &outer,
        &holes,
        lim.tolerance_nm(),
        limits.max_triangles,
        &mut |p| b.vertex(p),
    )
    .map_err(|e| format!("#{id}: {e}"))?;
    for t in triangles {
        // the triangles go the way the normal of the surface does; a face of the other sense
        // faces the other way
        let result = if sense {
            b.triangle(t[0], t[1], t[2])
        } else {
            b.triangle(t[0], t[2], t[1])
        };
        result.map_err(|e| e.to_string())?;
    }
    Ok(())
}
