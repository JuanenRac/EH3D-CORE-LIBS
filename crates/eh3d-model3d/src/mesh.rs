// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/mesh.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Triangles: the surface of a solid as a list of vertices and of triangles of three vertices, built
//! piece by piece, checked to be closed, measured and written as an STL file.
//!
//! A [`Builder`] makes the surface of a solid out of flat regions (an outline with holes in it,
//! cut into triangles by [`crate::triangulate`]) and strips between two outlines of the same
//! number of points (the wall of a hole, of a post, of a fin). Every vertex is kept once, so two
//! pieces that meet at a point share it, and the check that follows can tell an open edge from a
//! closed one: in a closed surface every edge is used by exactly two triangles, one in each way.
//!
//! Lengths are nanometres in `f64` (every whole nanometre up to 2^53 is exact, far above the range
//! of the model). The circles are drawn by [`Circle`] with the sine and the cosine of a series made
//! of sums and products only, so the same model gives the same bytes on every computer.

use crate::triangulate::{self, Pt};
use crate::CadError;
use std::collections::HashMap;

/// A point in nanometres.
pub type P3 = [f64; 3];

const NM_PER_MM: f64 = 1_000_000.0;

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

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A solid that is a prism along one axis (see [`Mesh::as_prism`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Prism {
    /// The axis it is raised along: 0 for x, 1 for y, 2 for z.
    pub axis: usize,
    /// Where the floor lies on that axis, in nanometres.
    pub low: f64,
    /// How high it is, in nanometres.
    pub height: f64,
    /// The area of the floor (the material, holes taken out), in square nanometres.
    pub area_nm2: f64,
    /// The closed outlines of the floor as corners in the other two axes, in order of the axes.
    pub outlines: Vec<Vec<[f64; 2]>>,
}

/// The surface of a solid.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// The vertices, in nanometres.
    pub vertices: Vec<P3>,
    /// The triangles as three vertices each, counter-clockwise as seen from outside the solid.
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub(crate) fn corners(&self, t: &[u32; 3]) -> [P3; 3] {
        [
            self.vertices[t[0] as usize],
            self.vertices[t[1] as usize],
            self.vertices[t[2] as usize],
        ]
    }

    /// The volume in cubic nanometres: the sum of the signed tetrahedra of the triangles with a
    /// corner of the mesh, which is exact for a closed surface.
    pub fn volume_nm3(&self) -> f64 {
        let Some(&origin) = self.vertices.first() else {
            return 0.0;
        };
        let mut total = 0.0;
        for t in &self.triangles {
            let [a, b, c] = self.corners(t);
            total += dot(sub(a, origin), cross(sub(b, origin), sub(c, origin)));
        }
        total / 6.0
    }

    /// The centre of mass of the solid the closed surface bounds, in nanometres: the mean of the
    /// centres of the signed tetrahedra of the triangles with a corner of the mesh, weighted by
    /// their volumes. `None` when the surface holds no volume.
    pub fn centroid_nm(&self) -> Option<P3> {
        let origin = *self.vertices.first()?;
        let mut six_volumes = 0.0;
        let mut moment = [0.0f64; 3];
        for t in &self.triangles {
            let [a, b, c] = self.corners(t);
            let v = dot(sub(a, origin), cross(sub(b, origin), sub(c, origin)));
            six_volumes += v;
            for (k, m) in moment.iter_mut().enumerate() {
                *m += v * (a[k] + b[k] + c[k] + origin[k]);
            }
        }
        if six_volumes.abs() < 1.0 {
            return None;
        }
        Some(moment.map(|m| m / (4.0 * six_volumes)))
    }

    /// The tensor of inertia of the solid the closed surface bounds, about its centre of mass and
    /// for a density of one, in nanometres to the fifth power (a density in kilograms per cubic
    /// metre makes it `density * 1e-45` kilogram square metres): the sums of the signed
    /// tetrahedra of the triangles with a corner of the mesh, moved from that corner to the
    /// centre of mass. `None` when the surface holds no volume. A mesh turned inside out gives
    /// the same tensor as the one turned right.
    pub fn inertia_nm5(&self) -> Option<[[f64; 3]; 3]> {
        let origin = *self.vertices.first()?;
        let mut six_volumes = 0.0f64;
        let mut first = [0.0f64; 3];
        let mut second = [[0.0f64; 3]; 3];
        for t in &self.triangles {
            let [a, b, c] = self.corners(t);
            let (a, b, c) = (sub(a, origin), sub(b, origin), sub(c, origin));
            let det = dot(a, cross(b, c));
            let sum = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
            six_volumes += det;
            for (i, f) in first.iter_mut().enumerate() {
                *f += det * sum[i];
                for (j, cell) in second[i].iter_mut().enumerate() {
                    *cell += det * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + sum[i] * sum[j]);
                }
            }
        }
        if six_volumes.abs() < 6.0 {
            return None;
        }
        let sign = six_volumes.signum();
        let volume = six_volumes.abs() / 6.0;
        let centre = first.map(|f| sign * f / (24.0 * volume));
        let m = |i: usize, j: usize| sign * second[i][j] / 120.0;
        let trace = m(0, 0) + m(1, 1) + m(2, 2);
        let norm2 = dot(centre, centre);
        let mut out = [[0.0f64; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let about_corner = if i == j { trace } else { 0.0 } - m(i, j);
                let shift = volume * (if i == j { norm2 } else { 0.0 } - centre[i] * centre[j]);
                *cell = about_corner - shift;
            }
        }
        Some(out)
    }

    /// Whether the solid is a prism along one of the axes: every vertex lies in one of two planes
    /// across the axis, the triangles between the planes are vertical walls, and the volume is
    /// the area of the floor times the height. The outlines of the floor come back as closed
    /// chains of corners (an outer outline and the holes of the section, in no fixed order).
    pub fn as_prism(&self) -> Result<Prism, String> {
        use std::collections::HashMap;
        let (lo, hi) = self.bounds().ok_or("the solid has no vertices")?;
        let mut reason =
            "the solid has no two parallel planes that hold all its vertices".to_owned();
        for axis in 0..3 {
            if lo[axis] == hi[axis]
                || self
                    .vertices
                    .iter()
                    .any(|v| v[axis] != lo[axis] && v[axis] != hi[axis])
            {
                continue;
            }
            let mut floor: Vec<[u32; 3]> = Vec::new();
            let mut walls_ok = true;
            for t in &self.triangles {
                let corners = self.corners(t);
                let low = corners.iter().filter(|c| c[axis] == lo[axis]).count();
                if low == 3 {
                    floor.push(*t);
                } else if low != 0 {
                    let n = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
                    if n[axis] != 0.0 {
                        walls_ok = false;
                        break;
                    }
                }
            }
            if !walls_ok {
                reason = "a triangle between the two planes is not a vertical wall".to_owned();
                continue;
            }
            let (ia, ib) = ((axis + 1) % 3, (axis + 2) % 3);
            let mut directed: HashMap<(u32, u32), usize> = HashMap::new();
            for t in &floor {
                for k in 0..3 {
                    *directed.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
                }
            }
            let mut next: HashMap<u32, u32> = HashMap::new();
            for &(a, b) in directed.keys() {
                if !directed.contains_key(&(b, a)) && next.insert(a, b).is_some() {
                    return Err("two outlines of the floor touch at a corner".to_owned());
                }
            }
            let mut starts: Vec<u32> = next.keys().copied().collect();
            starts.sort_unstable();
            let mut seen = std::collections::HashSet::new();
            let mut outlines: Vec<Vec<[f64; 2]>> = Vec::new();
            for start in starts {
                if seen.contains(&start) {
                    continue;
                }
                let mut chain = Vec::new();
                let mut at = start;
                loop {
                    if !seen.insert(at) {
                        break;
                    }
                    let v = self.vertices[at as usize];
                    chain.push([v[ia], v[ib]]);
                    match next.get(&at) {
                        Some(&to) => at = to,
                        None => return Err("an outline of the floor is not closed".to_owned()),
                    }
                }
                if at != start {
                    return Err("an outline of the floor is not closed".to_owned());
                }
                outlines.push(chain);
            }
            let area: f64 = floor.iter().map(|t| self.area_nm2(t)).sum();
            let height = hi[axis] - lo[axis];
            let volume = self.volume_nm3();
            if outlines.is_empty()
                || (volume - area * height).abs() > 1.0e-9 * volume.abs().max(1.0)
            {
                reason = "the volume is not the area of the floor times the height".to_owned();
                continue;
            }
            return Ok(Prism {
                axis,
                low: lo[axis],
                height,
                area_nm2: area,
                outlines,
            });
        }
        Err(reason)
    }

    /// The unit normal of a triangle (zero for a triangle with no area).
    pub fn normal(&self, t: &[u32; 3]) -> P3 {
        let [a, b, c] = self.corners(t);
        let n = cross(sub(b, a), sub(c, a));
        let len = dot(n, n).sqrt();
        if len > 0.0 {
            [n[0] / len, n[1] / len, n[2] / len]
        } else {
            [0.0; 3]
        }
    }

    /// The area of a triangle in square nanometres.
    pub fn area_nm2(&self, t: &[u32; 3]) -> f64 {
        let [a, b, c] = self.corners(t);
        let n = cross(sub(b, a), sub(c, a));
        dot(n, n).sqrt() / 2.0
    }

    /// The smallest and the largest corner, or `None` for a mesh with no vertex.
    pub fn bounds(&self) -> Option<(P3, P3)> {
        let first = *self.vertices.first()?;
        let mut lo = first;
        let mut hi = first;
        for v in &self.vertices {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        Some((lo, hi))
    }

    /// How many triangles have no area.
    pub fn flat_triangles(&self) -> usize {
        self.triangles
            .iter()
            .filter(|t| self.area_nm2(t) <= 1.0)
            .count()
    }

    /// Checks that the surface is closed: no triangle uses a vertex twice, every edge is used by
    /// exactly one triangle in each way, and so by exactly two triangles in all. The answer says
    /// how many edges are open and how many are used more than twice.
    pub fn check_closed(&self) -> Result<(), String> {
        let mut edges: HashMap<(u32, u32), u32> = HashMap::with_capacity(self.triangles.len() * 3);
        for t in &self.triangles {
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                return Err("a triangle uses a vertex twice".to_owned());
            }
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        let mut open = 0usize;
        let mut many = 0usize;
        for (&(a, b), &n) in &edges {
            if n != 1 {
                many += 1;
            } else if edges.get(&(b, a)) != Some(&1) {
                open += 1;
            }
        }
        if open == 0 && many == 0 {
            Ok(())
        } else {
            Err(format!(
                "{open} open edges and {many} edges used more than once the same way"
            ))
        }
    }

    /// The mesh with every vertex moved by `f`.
    pub fn mapped(&self, f: impl Fn(P3) -> P3) -> Mesh {
        Mesh {
            vertices: self.vertices.iter().map(|v| f(*v)).collect(),
            triangles: self.triangles.clone(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Circles
// ---------------------------------------------------------------------------------------------

/// The sine and the cosine of an angle from 0 to a quarter turn, by their series (sums and
/// products only, so every computer gets the same bits).
fn sin_cos_quarter(theta: f64) -> (f64, f64) {
    let t2 = theta * theta;
    let mut sin = theta;
    let mut cos = 1.0;
    let mut s_term = theta;
    let mut c_term = 1.0;
    for k in 1..=14u32 {
        let (a, b) = (f64::from(2 * k - 1), f64::from(2 * k));
        c_term *= -t2 / (a * b);
        cos += c_term;
        s_term *= -t2 / (b * (b + 1.0));
        sin += s_term;
    }
    (sin, cos)
}

/// The sine and the cosine of any angle in radians, with the same sums and products as the table
/// of the circles (the angle is brought into the first quarter turn and the result turned back).
pub(crate) fn sin_cos(theta: f64) -> (f64, f64) {
    let quarter = std::f64::consts::FRAC_PI_2;
    let turns = (theta / quarter).floor();
    let (s, c) = sin_cos_quarter(theta - turns * quarter);
    match (turns as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// The points of a circle of `n` sides (a multiple of four), shared by every circle of a solid.
#[derive(Debug, Clone)]
pub struct Circle {
    n: usize,
    unit: Vec<(f64, f64)>,
    scale: f64,
}

impl Circle {
    /// A table for circles of `n` sides: `n` is a multiple of four and at least eight.
    pub fn new(n: u32) -> Circle {
        let n = ((n.max(8) / 4) * 4) as usize;
        let quarter = n / 4;
        let mut unit = Vec::with_capacity(n);
        for k in 0..n {
            let (q, r) = (k / quarter, k % quarter);
            let theta = std::f64::consts::TAU * r as f64 / n as f64;
            let (s, c) = sin_cos_quarter(theta);
            unit.push(match q {
                0 => (c, s),
                1 => (-s, c),
                2 => (-c, -s),
                _ => (s, -c),
            });
        }
        let (side, _) = sin_cos_quarter(std::f64::consts::TAU / n as f64);
        // the radius that gives the polygon the area of the circle
        let scale = (std::f64::consts::TAU / (n as f64 * side)).sqrt();
        Circle { n, unit, scale }
    }

    /// The sides of a circle.
    pub fn sides(&self) -> usize {
        self.n
    }

    /// The point of the circle at the side `k` (the quarter turns are exact), counted from the
    /// positive `x` axis, going counter-clockwise; `k` goes round.
    pub fn at(&self, k: usize) -> (f64, f64) {
        self.unit[k % self.n]
    }

    /// The radius of the polygon that has the area of the circle of radius `r`.
    pub fn radius(&self, r: f64) -> f64 {
        r * self.scale
    }

    /// The polygon of a circle of radius `r` with the same area as the circle.
    pub fn polygon(&self, cx: f64, cy: f64, r: f64) -> Vec<(f64, f64)> {
        let rr = r * self.scale;
        self.unit
            .iter()
            .map(|(c, s)| (cx + rr * c, cy + rr * s))
            .collect()
    }

    /// The points of an arc about `(cx, cy)` from the side `from` to the side `to` (both ends
    /// included, going counter-clockwise) at the radius `r` exactly.
    pub fn arc(&self, cx: f64, cy: f64, r: f64, from: usize, to: usize) -> Vec<(f64, f64)> {
        (from..=to)
            .map(|k| {
                let (c, s) = self.at(k);
                (cx + r * c, cy + r * s)
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------
// The builder
// ---------------------------------------------------------------------------------------------

/// What an outline is in a flat region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The edge of the surface: material inside.
    Boundary,
    /// An opening in the surface: no surface inside (the mouth of a hole or the foot of a post).
    Cut,
    /// A piece of surface inside an opening: the island of a pocket, the inside of a lip.
    Island,
}

/// An outline in a flat region, with the vertices it goes through and a name for the messages.
#[derive(Debug, Clone)]
pub struct Loop {
    /// The vertices, in order round the outline.
    pub ids: Vec<u32>,
    /// What it is in the region.
    pub role: Role,
    /// Said in the message when it does not fit.
    pub label: String,
}

impl Loop {
    /// An outline.
    pub fn new(ids: Vec<u32>, role: Role, label: &str) -> Loop {
        Loop {
            ids,
            role,
            label: label.to_owned(),
        }
    }
}

fn shape_error(why: String) -> CadError {
    CadError::MeshShape(why)
}

fn orient(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn on_segment(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> bool {
    p.0 >= a.0.min(b.0) - 1e-12
        && p.0 <= a.0.max(b.0) + 1e-12
        && p.1 >= a.1.min(b.1) - 1e-12
        && p.1 <= a.1.max(b.1) + 1e-12
}

/// Whether two segments cross or touch.
fn segments_meet(p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), p4: (f64, f64)) -> bool {
    let near = |d: f64| if d.abs() <= 1e-12 { 0.0 } else { d };
    let d1 = near(orient(p3, p4, p1));
    let d2 = near(orient(p3, p4, p2));
    let d3 = near(orient(p1, p2, p3));
    let d4 = near(orient(p1, p2, p4));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    (d1 == 0.0 && on_segment(p3, p4, p1))
        || (d2 == 0.0 && on_segment(p3, p4, p2))
        || (d3 == 0.0 && on_segment(p1, p2, p3))
        || (d4 == 0.0 && on_segment(p1, p2, p4))
}

fn inside_polygon(poly: &[Pt], p: (f64, f64)) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.2 > p.1) != (b.2 > p.1) && p.0 < (b.1 - a.1) * (p.1 - a.2) / (b.2 - a.2) + a.1 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn box_of(poly: &[Pt]) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in poly {
        b = (b.0.min(p.1), b.1.min(p.2), b.2.max(p.1), b.3.max(p.2));
    }
    b
}

/// Makes the vertices and triangles of a surface.
#[derive(Debug)]
pub struct Builder {
    vertices: Vec<P3>,
    lookup: HashMap<[u64; 3], u32>,
    triangles: Vec<[u32; 3]>,
    limit: usize,
}

impl Builder {
    /// A builder that refuses more than `limit` triangles.
    pub fn new(limit: usize) -> Builder {
        Builder {
            vertices: Vec::new(),
            lookup: HashMap::new(),
            triangles: Vec::new(),
            limit,
        }
    }

    /// The number of the vertex at a place; the same place always gives the same vertex.
    pub fn vertex(&mut self, p: P3) -> u32 {
        // adding zero turns -0.0 into 0.0
        let key = [
            (p[0] + 0.0).to_bits(),
            (p[1] + 0.0).to_bits(),
            (p[2] + 0.0).to_bits(),
        ];
        if let Some(&id) = self.lookup.get(&key) {
            return id;
        }
        let id = self.vertices.len() as u32;
        self.vertices.push([p[0] + 0.0, p[1] + 0.0, p[2] + 0.0]);
        self.lookup.insert(key, id);
        id
    }

    /// The vertices of a list of places.
    pub fn ring(&mut self, pts: &[P3]) -> Vec<u32> {
        pts.iter().map(|p| self.vertex(*p)).collect()
    }

    /// The place of a vertex.
    pub fn at(&self, id: u32) -> P3 {
        self.vertices[id as usize]
    }

    /// How many triangles there are so far.
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    fn push(&mut self, t: [u32; 3]) -> Result<(), CadError> {
        if self.triangles.len() >= self.limit {
            return Err(CadError::ExportLimit(format!(
                "more than the {} triangles that the settings allow",
                self.limit
            )));
        }
        self.triangles.push(t);
        Ok(())
    }

    /// One triangle, as given.
    pub fn triangle(&mut self, a: u32, b: u32, c: u32) -> Result<(), CadError> {
        self.push([a, b, c])
    }

    /// The wall between two outlines of the same number of points: for every pair of neighbours a
    /// quad of two triangles. `solid_inside` says whether the material is inside the outlines (a
    /// post) or the space is (a hole); the triangles face away from the material.
    pub fn strip(&mut self, a: &[u32], b: &[u32], solid_inside: bool) -> Result<(), CadError> {
        if a.len() != b.len() || a.len() < 3 {
            return Err(shape_error(
                "the two outlines of a wall do not have the same points".to_owned(),
            ));
        }
        let pa: Vec<P3> = a.iter().map(|&i| self.at(i)).collect();
        let pb: Vec<P3> = b.iter().map(|&i| self.at(i)).collect();
        // the normal of the first outline (Newell) and the way to the second
        let mut n = [0.0; 3];
        for i in 0..pa.len() {
            let (p, q) = (pa[i], pa[(i + 1) % pa.len()]);
            n[0] += (p[1] - q[1]) * (p[2] + q[2]);
            n[1] += (p[2] - q[2]) * (p[0] + q[0]);
            n[2] += (p[0] - q[0]) * (p[1] + q[1]);
        }
        let centre = |ps: &[P3]| {
            let mut c = [0.0; 3];
            for p in ps {
                for k in 0..3 {
                    c[k] += p[k] / ps.len() as f64;
                }
            }
            c
        };
        let away = dot(n, sub(centre(&pb), centre(&pa))) > 0.0;
        let keep = away == solid_inside;
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            let (a0, a1, b0, b1) = (a[i], a[j], b[i], b[j]);
            if keep {
                self.push([a0, a1, b1])?;
                self.push([a0, b1, b0])?;
            } else {
                self.push([a0, b1, a1])?;
                self.push([a0, b0, b1])?;
            }
        }
        Ok(())
    }

    /// A flat region: the outlines in one plane, cut into triangles that face `normal`. The
    /// outlines must not cross or touch; each must be where its role says (a boundary or an island
    /// at an even depth of nesting, an opening at an odd one).
    pub fn plane(&mut self, loops: &[Loop], normal: P3) -> Result<(), CadError> {
        if loops.is_empty() {
            return Ok(());
        }
        let k = (0..3)
            .max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))
            .unwrap_or(2);
        let (ia, ib) = ((k + 1) % 3, (k + 2) % 3);
        let polys: Vec<Vec<Pt>> = loops
            .iter()
            .map(|l| {
                l.ids
                    .iter()
                    .map(|&id| {
                        let v = self.vertices[id as usize];
                        (id, v[ia] / NM_PER_MM, v[ib] / NM_PER_MM)
                    })
                    .collect()
            })
            .collect();
        let boxes: Vec<(f64, f64, f64, f64)> = polys.iter().map(|p| box_of(p)).collect();
        for i in 0..loops.len() {
            if loops[i].ids.len() < 3 {
                return Err(shape_error(format!(
                    "{} has fewer than three points",
                    loops[i].label
                )));
            }
            for j in (i + 1)..loops.len() {
                let (a, b) = (boxes[i], boxes[j]);
                if a.0 > b.2 + 1e-9 || b.0 > a.2 + 1e-9 || a.1 > b.3 + 1e-9 || b.1 > a.3 + 1e-9 {
                    continue;
                }
                let (pi, pj) = (&polys[i], &polys[j]);
                let meet = (0..pi.len()).any(|s| {
                    let (p1, p2) = (pi[s], pi[(s + 1) % pi.len()]);
                    (0..pj.len()).any(|t| {
                        let (p3, p4) = (pj[t], pj[(t + 1) % pj.len()]);
                        segments_meet((p1.1, p1.2), (p2.1, p2.2), (p3.1, p3.2), (p4.1, p4.2))
                    })
                });
                if meet {
                    return Err(shape_error(format!(
                        "{} and {} cross or touch",
                        loops[i].label, loops[j].label
                    )));
                }
            }
        }
        // how many outlines each one lies inside, and the one it lies directly inside
        let n = loops.len();
        let mut depth = vec![0usize; n];
        let mut containers: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let probe = (polys[i][0].1, polys[i][0].2);
            for (j, other) in polys.iter().enumerate() {
                if i != j && inside_polygon(other, probe) {
                    depth[i] += 1;
                    containers[i].push(j);
                }
            }
        }
        for i in 0..n {
            let odd = depth[i] % 2 == 1;
            let wants_odd = loops[i].role == Role::Cut;
            if odd != wants_odd {
                return Err(shape_error(format!(
                    "{} does not lie where its shape can be made: it is outside the surface or inside another shape",
                    loops[i].label
                )));
            }
        }
        let flip = normal[k] < 0.0;
        for e in 0..n {
            if depth[e] % 2 == 1 {
                continue;
            }
            let holes: Vec<Vec<Pt>> = (0..n)
                .filter(|&h| {
                    depth[h] % 2 == 1
                        && containers[h]
                            .iter()
                            .copied()
                            .max_by_key(|&c| depth[c])
                            .is_some_and(|c| c == e)
                })
                .map(|h| polys[h].clone())
                .collect();
            let tris = triangulate::triangulate(&polys[e], &holes).ok_or_else(|| {
                shape_error(format!("the surface of {} cannot be cut", loops[e].label))
            })?;
            for t in tris {
                self.push(if flip { [t[0], t[2], t[1]] } else { t })?;
            }
        }
        Ok(())
    }

    /// The mesh.
    pub fn finish(self) -> Mesh {
        Mesh {
            vertices: self.vertices,
            triangles: self.triangles,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// STL
// ---------------------------------------------------------------------------------------------
