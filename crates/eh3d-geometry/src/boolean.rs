// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/src/boolean.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Union, intersection, difference and exclusive or of regions with holes.
//!
//! The method: the points are moved to a grid of whole numbers (`BooleanOptions::grid`), every edge is cut where it
//! meets another edge with exact integer arithmetic, each piece is kept or dropped by asking whether its middle is
//! inside the other region, and the kept pieces are joined into rings. There is no dependency and no floating
//! point decision: whether a piece is inside is decided on whole numbers.
//!
//! # Meaning
//!
//! * The input regions follow the even-odd rule of [`crate::polygon`]: rings that are inside a ring are holes. Rings of
//!   one region must not cross each other or themselves; they may touch.
//! * Rings that are no wider than one grid step on average (slivers that the rounding leaves where two edges were meant
//!   to coincide) are dropped.
//! * An input ring whose signed area is zero is dropped too, without an error. This includes a ring that crosses
//!   itself into two lobes of the same area (a figure of eight): the lobes turn opposite ways and cancel. A crossing
//!   ring is not valid input and it is **not** detected: with lobes of different areas the result follows the even-odd
//!   rule or is refused with [`BooleanError::Unjoinable`]. A caller that reads rings from files has to check them.
//! * The result is a region whose rings do not cross, with the outer rings counterclockwise and the holes
//!   clockwise (the filled side is always on the left), the corners that lie on a straight line removed, and the
//!   rings in an order that depends only on their points (the smallest point first), so the same input always gives
//!   the same output.
//! * Two regions that only touch along an edge are merged by a union (the shared edge disappears) and give no area in
//!   an intersection.
//!
//! # Precision
//!
//! A point is moved by at most half a grid step, and so is a crossing point; the area of the result differs from the
//! exact area by about the perimeter times the grid. With the default grid of one millionth of a unit that is far
//! below what a board needs. A coordinate whose distance to the origin is more than 2^40 grids is refused with
//! [`BooleanError::OutOfRange`].
//!
//! # Limits
//!
//! Edges are only compared with the ones near them (a grid of cells), so a copper plane with thousands of holes is
//! worked out; edges that are long next to the others are still compared with all of them. A pair of regions with more
//! than [`BooleanOptions::max_edges`] edges is refused with [`BooleanError::TooComplex`], which says both figures,
//! before anything else is done with them; an operation that takes longer than [`BooleanOptions::max_ms`] is refused
//! with [`BooleanError::TooSlow`]. There is no partial result in either case: a caller must not show the first region
//! as if it were the result.

use crate::polygon::{Pt, Region};
use std::collections::BTreeMap;
use std::time::Instant;

/// What to do with two regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Everything in either.
    Union,
    /// What is in both.
    Intersection,
    /// What is in the first and not in the second.
    Difference,
    /// What is in one and not in the other.
    Xor,
}

/// How the operations round and how far they go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BooleanOptions {
    /// The size of the grid the points are moved to, in the units of the points. Must be above zero.
    pub grid: f64,
    /// The most edges of the two regions together.
    pub max_edges: usize,
    /// The most milliseconds one operation may take, its new tries on other grids included (`u64::MAX` takes the
    /// limit away).
    pub max_ms: u64,
}

impl Default for BooleanOptions {
    fn default() -> Self {
        BooleanOptions {
            grid: 1e-6,
            max_edges: 100_000,
            max_ms: 30_000,
        }
    }
}

/// Why an operation was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanError {
    /// The grid is not a number above zero.
    BadGrid,
    /// A point is not finite or is farther from the origin than 2^40 grids.
    OutOfRange,
    /// More edges than the limit: `edges` is the number that was reached and `limit` the most allowed. For an
    /// operation on two regions they are the edges of both and `max_edges`; an offset also counts the points of its
    /// contours and the pieces they are cut into, against multiples of `max_edges`.
    TooComplex { edges: usize, limit: usize },
    /// The operation took longer than `max_ms` milliseconds.
    TooSlow { max_ms: u64 },
    /// Some edges of the result could not be joined into closed rings, which happens when the rings of an input cross
    /// each other or themselves. [`combine`] returns the rings that did close and counts the others in
    /// [`Combined::dropped_edges`]; the four short functions refuse instead.
    Unjoinable,
}

impl std::fmt::Display for BooleanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BooleanError::BadGrid => f.write_str("the grid must be a number above zero"),
            BooleanError::OutOfRange => {
                f.write_str("a point is not finite or is too far from the origin for the grid")
            }
            BooleanError::TooComplex { edges, limit } => write!(
                f,
                "the regions need {edges} edges and the limit is {limit} (max_edges)"
            ),
            BooleanError::TooSlow { max_ms } => {
                write!(f, "the operation took longer than {max_ms} ms (max_ms)")
            }
            BooleanError::Unjoinable => f.write_str(
                "edges of the result could not be joined into rings: the rings of an input cross",
            ),
        }
    }
}

impl std::error::Error for BooleanError {}

/// The result of an operation and what was left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Combined {
    /// The region.
    pub region: Region,
    /// How many edges could not be joined into a closed ring and were dropped. Zero for any input whose
    /// rings do not cross; above zero only when the input was not valid (or after a very rare rounding of a
    /// crossing).
    pub dropped_edges: usize,
}

type IPt = (i64, i64);

const LIMIT: i64 = 1 << 40;

fn to_grid(p: Pt, anchor: Pt, grid: f64) -> Result<IPt, BooleanError> {
    let (x, y) = ((p.0 - anchor.0) / grid, (p.1 - anchor.1) / grid);
    if !x.is_finite() || !y.is_finite() || x.abs() > LIMIT as f64 || y.abs() > LIMIT as f64 {
        return Err(BooleanError::OutOfRange);
    }
    Ok((x.round() as i64, y.round() as i64))
}

fn cross(o: IPt, a: IPt, b: IPt) -> i128 {
    (i128::from(a.0) - i128::from(o.0)) * (i128::from(b.1) - i128::from(o.1))
        - (i128::from(a.1) - i128::from(o.1)) * (i128::from(b.0) - i128::from(o.0))
}

fn ring_area2(ring: &[IPt]) -> i128 {
    let mut sum: i128 = 0;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        sum += i128::from(a.0) * i128::from(b.1) - i128::from(b.0) * i128::from(a.1);
    }
    sum
}

/// A point against all the rings by the even-odd rule, on doubled coordinates so the middle of an edge is exact.
/// A point exactly on an edge counts as outside (the callers only ask about the middle of a piece that no other
/// edge touches).
fn inside2(rings: &[Vec<IPt>], m: IPt) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            let a = (ring[i].0 * 2, ring[i].1 * 2);
            let b = (ring[(i + 1) % n].0 * 2, ring[(i + 1) % n].1 * 2);
            if (a.1 > m.1) != (b.1 > m.1) {
                let c = cross(a, b, m);
                let upward = b.1 > a.1;
                if (c > 0) == upward && c != 0 {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

/// The time an operation started and how long it may take.
#[derive(Debug, Clone, Copy)]
struct Deadline {
    started: Instant,
    max_ms: u64,
}

impl Deadline {
    fn new(max_ms: u64) -> Deadline {
        Deadline {
            started: Instant::now(),
            max_ms,
        }
    }

    fn check(&self) -> Result<(), BooleanError> {
        if self.started.elapsed().as_millis() > u128::from(self.max_ms) {
            Err(BooleanError::TooSlow {
                max_ms: self.max_ms,
            })
        } else {
            Ok(())
        }
    }
}

/// The most cells a box is written into, or looked for in, before it is taken to be everywhere.
const WIDE: i64 = 64;

/// Boxes sorted into a grid of cells, so that what is near a box is found without looking at all of them.
struct Cells {
    low: IPt,
    size: IPt,
    side: i64,
    cells: Vec<Vec<usize>>,
    wide: Vec<usize>,
    len: usize,
}

impl Cells {
    /// Boxes `[min x, min y, max x, max y]`.
    fn new(boxes: &[[i64; 4]]) -> Cells {
        let all = boxes
            .iter()
            .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            });
        let all = if boxes.is_empty() { [0; 4] } else { all };
        let side = ((boxes.len() as f64).sqrt() as i64).clamp(1, 1024);
        let mut grid = Cells {
            low: (all[0], all[1]),
            size: ((all[2] - all[0]) / side + 1, (all[3] - all[1]) / side + 1),
            side,
            cells: vec![Vec::new(); (side * side) as usize],
            wide: Vec::new(),
            len: boxes.len(),
        };
        for (i, b) in boxes.iter().enumerate() {
            let [x0, y0, x1, y1] = grid.span(*b);
            if (x1 - x0 + 1) * (y1 - y0 + 1) > WIDE {
                grid.wide.push(i);
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.cells[(y * side + x) as usize].push(i);
                }
            }
        }
        grid
    }

    /// The cells a box covers, `[first x, first y, last x, last y]`.
    fn span(&self, b: [i64; 4]) -> [i64; 4] {
        let at = |v: i64, low: i64, size: i64| ((v - low) / size).clamp(0, self.side - 1);
        [
            at(b[0], self.low.0, self.size.0),
            at(b[1], self.low.1, self.size.1),
            at(b[2], self.low.0, self.size.0),
            at(b[3], self.low.1, self.size.1),
        ]
    }

    /// Puts in `out`, in order and once each, the boxes that can meet `query`.
    fn near(&self, query: [i64; 4], out: &mut Vec<usize>) {
        out.clear();
        let [x0, y0, x1, y1] = self.span(query);
        if (x1 - x0 + 1) * (y1 - y0 + 1) > WIDE {
            out.extend(0..self.len);
            return;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                out.extend_from_slice(&self.cells[(y * self.side + x) as usize]);
            }
        }
        out.extend_from_slice(&self.wide);
        out.sort_unstable();
        out.dedup();
    }
}

/// Rings snapped to the grid, without repeated points, closing points or rings of no area.
fn snap(region: &Region, anchor: Pt, grid: f64) -> Result<Vec<Vec<IPt>>, BooleanError> {
    let mut rings: Vec<Vec<IPt>> = Vec::new();
    for ring in &region.rings {
        let mut pts: Vec<IPt> = Vec::with_capacity(ring.len());
        for p in ring {
            let q = to_grid(*p, anchor, grid)?;
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        while pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        if pts.len() >= 3 && ring_area2(&pts) != 0 {
            rings.push(pts);
        }
    }
    Ok(rings)
}

/// Turns the rings so the filled side is on the left (outer rings counterclockwise, holes clockwise).
fn orient(rings: &mut [Vec<IPt>], deadline: &Deadline) -> Result<(), BooleanError> {
    // the depth of each ring decides the way it turns; a ring whose box does not hold the probe cannot hold the ring
    let boxes: Vec<[i64; 4]> = rings.iter().map(|r| ring_box(r)).collect();
    let cells = Cells::new(&boxes);
    let mut near = Vec::new();
    let mut depths = Vec::with_capacity(rings.len());
    for i in 0..rings.len() {
        deadline.check()?;
        let probe = clear_probe(rings, &boxes, &cells, i);
        cells.near(point_box(probe), &mut near);
        let depth = near
            .iter()
            .filter(|&&j| {
                j != i && in_box(boxes[j], probe) && inside2(std::slice::from_ref(&rings[j]), probe)
            })
            .count();
        depths.push(depth);
    }
    for (ring, depth) in rings.iter_mut().zip(depths) {
        let ccw = ring_area2(ring) > 0;
        if ccw != depth.is_multiple_of(2) {
            ring.reverse();
        }
    }
    Ok(())
}

/// The box of a point given in doubled coordinates, for the cells of boxes in grid coordinates.
fn point_box(m: IPt) -> [i64; 4] {
    let p = (m.0.div_euclid(2), m.1.div_euclid(2));
    [p.0, p.1, p.0, p.1]
}

/// Whether the doubled point `m` lies on an edge of a ring.
fn on_ring(ring: &[IPt], m: IPt) -> bool {
    (0..ring.len()).any(|i| {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let a = (p.0 * 2, p.1 * 2);
        let b = (q.0 * 2, q.1 * 2);
        cross(a, b, m) == 0
            && m.0 >= a.0.min(b.0)
            && m.0 <= a.0.max(b.0)
            && m.1 >= a.1.min(b.1)
            && m.1 <= a.1.max(b.1)
    })
}

/// The most edges of a ring whose middle is tried as its probe.
const PROBE_TRIES: usize = 64;

/// The doubled middle of an edge of ring `i` that lies on no other ring: the longest edge, or the first of the
/// others when rings share that one.
fn clear_probe(rings: &[Vec<IPt>], boxes: &[[i64; 4]], cells: &Cells, i: usize) -> IPt {
    let ring = &rings[i];
    let longest = probe_point(ring);
    let others = (0..ring.len().min(PROBE_TRIES)).map(|k| {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        (a.0 + b.0, a.1 + b.1)
    });
    let mut near = Vec::new();
    std::iter::once(longest)
        .chain(others)
        .find(|&m| {
            cells.near(point_box(m), &mut near);
            !near
                .iter()
                .any(|&j| j != i && in_box(boxes[j], m) && on_ring(&rings[j], m))
        })
        .unwrap_or(longest)
}

/// The box `[min x, min y, max x, max y]` of a ring that has points.
fn ring_box(ring: &[IPt]) -> [i64; 4] {
    ring.iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
            [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]
        })
}

/// Whether a point in doubled coordinates is in a box.
fn in_box(b: [i64; 4], m: IPt) -> bool {
    m.0 >= b[0] * 2 && m.1 >= b[1] * 2 && m.0 <= b[2] * 2 && m.1 <= b[3] * 2
}

/// Segments sorted into horizontal strips, so that a ray along x only looks at the segments near its height.
struct Strips {
    segs: Vec<(IPt, IPt, i32)>,
    low: i64,
    height: i64,
    strips: Vec<Vec<usize>>,
}

impl Strips {
    /// Segments `(from, to, weight)` on the grid.
    fn new(segs: Vec<(IPt, IPt, i32)>) -> Strips {
        let (mut low, mut high) = (i64::MAX, i64::MIN);
        let (mut total, mut count) = (0i128, 0i128);
        for (a, b, _) in &segs {
            // a horizontal segment never crosses a ray along x
            if a.1 != b.1 {
                low = low.min(a.1.min(b.1));
                high = high.max(a.1.max(b.1));
                total += i128::from((b.1 - a.1).abs());
                count += 1;
            }
        }
        if count == 0 {
            return Strips {
                segs,
                low: 0,
                height: 1,
                strips: Vec::new(),
            };
        }
        // as many strips as keep the entries near twice the segments
        let range = (high - low).max(1);
        let wanted = (count * i128::from(range) / total.max(1)).clamp(1, 4096) as i64;
        let height = range / wanted + 1;
        let mut strips = vec![Vec::new(); (range / height) as usize + 1];
        for (i, (a, b, _)) in segs.iter().enumerate() {
            if a.1 == b.1 {
                continue;
            }
            let first = ((a.1.min(b.1) - low) / height) as usize;
            let last = ((a.1.max(b.1) - low) / height) as usize;
            for strip in &mut strips[first..=last] {
                strip.push(i);
            }
        }
        Strips {
            segs,
            low,
            height,
            strips,
        }
    }

    /// The winding number just above the point `m` (doubled coordinates) and, on a segment that is not horizontal,
    /// just to the right of it: the weights of the segments the ray to +x crosses, upward ones added and downward
    /// ones taken away. The segment `skip` is left out.
    fn winding(&self, m: IPt, skip: usize) -> i32 {
        let y = m.1.div_euclid(2);
        if y < self.low {
            return 0;
        }
        let Some(strip) = self.strips.get(((y - self.low) / self.height) as usize) else {
            return 0;
        };
        let mut sum = 0;
        for &i in strip {
            if i == skip {
                continue;
            }
            let (from, to, weight) = self.segs[i];
            let a = (from.0 * 2, from.1 * 2);
            let b = (to.0 * 2, to.1 * 2);
            if (a.1 > m.1) != (b.1 > m.1) {
                let c = cross(a, b, m);
                let upward = b.1 > a.1;
                if c != 0 && (c > 0) == upward {
                    sum += if upward { weight } else { -weight };
                }
            }
        }
        sum
    }

    /// The edges of some rings.
    fn of_rings(rings: &[Vec<IPt>]) -> Strips {
        Strips::new(
            rings
                .iter()
                .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()], 1)))
                .collect(),
        )
    }

    /// The same answer as [`inside2`]: the even-odd rule.
    fn inside(&self, m: IPt) -> bool {
        self.winding(m, usize::MAX) % 2 != 0
    }
}

/// A point (in doubled coordinates) just inside a ring, from the middle of its longest edge nudged to the left, used
/// to ask which other rings hold this one. It is the middle of an edge of the ring itself, which no edge of a ring
/// that does not cross it can contain, so the answer is exact.
fn probe_point(ring: &[IPt]) -> IPt {
    let n = ring.len();
    let mut best = (0usize, -1i128);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let (dx, dy) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
        let len2 = dx * dx + dy * dy;
        if len2 > best.1 {
            best = (i, len2);
        }
    }
    let (a, b) = (ring[best.0], ring[(best.0 + 1) % n]);
    (a.0 + b.0, a.1 + b.1)
}

#[derive(Clone, Copy)]
struct Seg {
    a: IPt,
    b: IPt,
    source: u8,
}

/// The point where two segments that cross at one interior point meet, rounded to the grid, or the shared point
/// of two that touch.
fn split_points(s: &Seg, t: &Seg, out_s: &mut Vec<IPt>, out_t: &mut Vec<IPt>) {
    let (a, b, c, d) = (s.a, s.b, t.a, t.b);
    let d1 = cross(a, b, c);
    let d2 = cross(a, b, d);
    let d3 = cross(c, d, a);
    let d4 = cross(c, d, b);
    let strictly_inside = |p: IPt, u: IPt, v: IPt| {
        p != u
            && p != v
            && p.0 >= u.0.min(v.0)
            && p.0 <= u.0.max(v.0)
            && p.1 >= u.1.min(v.1)
            && p.1 <= u.1.max(v.1)
    };
    if d1 == 0 && d2 == 0 {
        // on one line: each end that is inside the other segment cuts it
        for p in [c, d] {
            if strictly_inside(p, a, b) {
                out_s.push(p);
            }
        }
        for p in [a, b] {
            if strictly_inside(p, c, d) {
                out_t.push(p);
            }
        }
        return;
    }
    if d1 == 0 && strictly_inside(c, a, b) {
        out_s.push(c);
    }
    if d2 == 0 && strictly_inside(d, a, b) {
        out_s.push(d);
    }
    if d3 == 0 && strictly_inside(a, c, d) {
        out_t.push(a);
    }
    if d4 == 0 && strictly_inside(b, c, d) {
        out_t.push(b);
    }
    if ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0)) && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0)) {
        // a proper crossing: a + (b - a) * t with t = (c - a) x (d - c) / (b - a) x (d - c)
        let (rx, ry) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
        let (sx, sy) = (i128::from(d.0 - c.0), i128::from(d.1 - c.1));
        let den = rx * sy - ry * sx;
        let num = (i128::from(c.0 - a.0)) * sy - (i128::from(c.1 - a.1)) * sx;
        if den != 0 {
            let round_div = |n: i128, d: i128| -> i128 {
                let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
                (2 * n + d).div_euclid(2 * d)
            };
            let x = i128::from(a.0) + round_div(rx * num, den);
            let y = i128::from(a.1) + round_div(ry * num, den);
            let p = (x as i64, y as i64);
            if p != a && p != b {
                out_s.push(p);
            }
            if p != c && p != d {
                out_t.push(p);
            }
        }
    }
}

/// Each corner and cut point mapped to the smallest point of the group of points that touch (one grid step apart
/// in either direction, counting steps of a chain).
fn cluster_map(mut pts: Vec<IPt>) -> BTreeMap<IPt, IPt> {
    pts.sort_unstable();
    pts.dedup();
    let index: BTreeMap<IPt, usize> = pts.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let mut parent: Vec<usize> = (0..pts.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (i, p) in pts.iter().enumerate() {
        for dx in -1..=1i64 {
            for dy in -1..=1i64 {
                if (dx, dy) == (0, 0) {
                    continue;
                }
                if let Some(&j) = index.get(&(p.0 + dx, p.1 + dy)) {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    if ri != rj {
                        // the smaller point is the root, so the answer does not depend on the order
                        let (lo, hi) = if pts[ri] < pts[rj] {
                            (ri, rj)
                        } else {
                            (rj, ri)
                        };
                        parent[hi] = lo;
                    }
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    for (i, p) in pts.iter().enumerate() {
        let root = find(&mut parent, i);
        out.insert(*p, pts[root]);
    }
    out
}

fn sort_along(a: IPt, b: IPt, pts: &mut Vec<IPt>) {
    let (dx, dy) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
    pts.sort_by_key(|p| (dx * i128::from(p.0 - a.0) + dy * i128::from(p.1 - a.1), *p));
    pts.dedup();
}

/// Does `op` on two regions.
pub fn combine(
    op: Operation,
    a: &Region,
    b: &Region,
    options: &BooleanOptions,
) -> Result<Combined, BooleanError> {
    combine_by(op, a, b, options, &Deadline::new(options.max_ms))
}

fn combine_by(
    op: Operation,
    a: &Region,
    b: &Region,
    options: &BooleanOptions,
    deadline: &Deadline,
) -> Result<Combined, BooleanError> {
    if options.grid.is_nan() || options.grid <= 0.0 || !options.grid.is_finite() {
        return Err(BooleanError::BadGrid);
    }
    // the points are moved to the grid round the middle of the two regions, so a board far from the origin keeps
    // its digits
    let all: Vec<Pt> = a
        .rings
        .iter()
        .chain(b.rings.iter())
        .flatten()
        .copied()
        .collect();
    let anchor = match crate::polygon::bounds(&all) {
        Some(bx) if bx.iter().all(|v| v.is_finite()) => {
            ((bx[0] + bx[2]) / 2.0, (bx[1] + bx[3]) / 2.0)
        }
        Some(_) => return Err(BooleanError::OutOfRange),
        None => (0.0, 0.0),
    };
    let mut ra = snap(a, anchor, options.grid)?;
    let mut rb = snap(b, anchor, options.grid)?;
    let edge_count: usize = ra.iter().chain(rb.iter()).map(Vec::len).sum();
    if edge_count > options.max_edges {
        return Err(BooleanError::TooComplex {
            edges: edge_count,
            limit: options.max_edges,
        });
    }
    orient(&mut ra, deadline)?;
    orient(&mut rb, deadline)?;
    let mut segs: Vec<Seg> = Vec::with_capacity(edge_count);
    for (source, rings) in [(0u8, &ra), (1u8, &rb)] {
        for ring in rings {
            for i in 0..ring.len() {
                segs.push(Seg {
                    a: ring[i],
                    b: ring[(i + 1) % ring.len()],
                    source,
                });
            }
        }
    }
    // cut every edge where another edge meets it; only the edges of the cells near it are looked at
    let mut cuts: Vec<Vec<IPt>> = vec![Vec::new(); segs.len()];
    let boxes: Vec<[i64; 4]> = segs.iter().map(|s| ring_box(&[s.a, s.b])).collect();
    let cells = Cells::new(&boxes);
    let mut near = Vec::new();
    let (mut ci, mut cj) = (Vec::new(), Vec::new());
    for (i, si) in segs.iter().enumerate() {
        deadline.check()?;
        let b = boxes[i];
        cells.near(b, &mut near);
        for &j in &near {
            let o = boxes[j];
            if j <= i || o[0] > b[2] || o[2] < b[0] || o[1] > b[3] || o[3] < b[1] {
                continue;
            }
            split_points(si, &segs[j], &mut ci, &mut cj);
            cuts[i].append(&mut ci);
            cuts[j].append(&mut cj);
        }
    }
    // snap rounding: a corner of any ring that lies within one grid step of an edge cuts that edge, so edges that
    // were meant to meet at a point still meet at the same whole-number point and no sliver is left between them
    let mut corners: Vec<IPt> = segs.iter().map(|s| s.a).collect();
    corners.sort_unstable();
    corners.dedup();
    let corner_boxes: Vec<[i64; 4]> = corners.iter().map(|c| [c.0, c.1, c.0, c.1]).collect();
    let corner_cells = Cells::new(&corner_boxes);
    for (i, s) in segs.iter().enumerate() {
        deadline.check()?;
        let (lo, hi) = (boxes[i][0] - 1, boxes[i][2] + 1);
        let (ylo, yhi) = (boxes[i][1] - 1, boxes[i][3] + 1);
        let (dx, dy) = (i128::from(s.b.0 - s.a.0), i128::from(s.b.1 - s.a.1));
        let len2 = dx * dx + dy * dy;
        corner_cells.near([lo, ylo, hi, yhi], &mut near);
        for &k in &near {
            let v = corners[k];
            if v.0 < lo || v.0 > hi || v.1 < ylo || v.1 > yhi || v == s.a || v == s.b {
                continue;
            }
            let c = cross(s.a, s.b, v).abs();
            let along = dx * i128::from(v.0 - s.a.0) + dy * i128::from(v.1 - s.a.1);
            if c <= dx.abs() + dy.abs() && along > 0 && along < len2 {
                cuts[i].push(v);
            }
        }
    }
    // the pieces, each as a canonical (smaller point first) key with the direction it was written in
    struct Entry {
        net: [i32; 2],
    }
    let mut pieces: BTreeMap<(IPt, IPt), Entry> = BTreeMap::new();
    // points that are one grid step apart are the same point: every corner and every cut is moved to the
    // smallest point of its cluster, so two edges that meet near a point meet at exactly one point
    let snapped = cluster_map(
        segs.iter()
            .flat_map(|s| [s.a, s.b])
            .chain(cuts.iter().flatten().copied())
            .collect(),
    );
    for (i, s) in segs.iter().enumerate() {
        let (a, b) = (snapped[&s.a], snapped[&s.b]);
        if a == b {
            continue;
        }
        let mut points: Vec<IPt> = std::mem::take(&mut cuts[i])
            .into_iter()
            .map(|p| snapped[&p])
            .collect();
        sort_along(a, b, &mut points);
        let mut chain = vec![a];
        chain.extend(points.into_iter().filter(|p| *p != a && *p != b));
        chain.push(b);
        for w in chain.windows(2) {
            let (p, q) = (w[0], w[1]);
            if p == q {
                continue;
            }
            let (key, dir) = if p < q { ((p, q), 1) } else { ((q, p), -1) };
            let e = pieces.entry(key).or_insert(Entry { net: [0, 0] });
            e.net[usize::from(s.source)] += dir;
        }
    }
    // keep or drop each piece
    let (in_ra, in_rb) = (Strips::of_rings(&ra), Strips::of_rings(&rb));
    let mut kept: Vec<(IPt, IPt)> = Vec::new();
    for (n, ((p, q), e)) in pieces.iter().enumerate() {
        if n % 256 == 0 {
            deadline.check()?;
        }
        let (da, db) = (e.net[0].signum(), e.net[1].signum());
        let mid = (p.0 + q.0, p.1 + q.1);
        let direction: i32; // 1 = from p to q
        let keep = match (da != 0, db != 0) {
            (true, true) => {
                if da == db {
                    direction = da;
                    matches!(op, Operation::Union | Operation::Intersection)
                } else {
                    direction = da;
                    op == Operation::Difference
                }
            }
            (true, false) => {
                let in_b = in_rb.inside(mid);
                match op {
                    Operation::Union | Operation::Difference => {
                        direction = da;
                        !in_b
                    }
                    Operation::Intersection => {
                        direction = da;
                        in_b
                    }
                    Operation::Xor => {
                        direction = if in_b { -da } else { da };
                        true
                    }
                }
            }
            (false, true) => {
                let in_a = in_ra.inside(mid);
                match op {
                    Operation::Union => {
                        direction = db;
                        !in_a
                    }
                    Operation::Intersection => {
                        direction = db;
                        in_a
                    }
                    Operation::Difference => {
                        direction = -db;
                        in_a
                    }
                    Operation::Xor => {
                        direction = if in_a { -db } else { db };
                        true
                    }
                }
            }
            (false, false) => {
                direction = 1;
                false
            }
        };
        if keep {
            kept.push(if direction > 0 { (*p, *q) } else { (*q, *p) });
        }
    }
    Ok(stitch(kept, anchor, options.grid))
}

fn turn_key(prev: IPt, at: IPt, next: IPt) -> f64 {
    // the angle to turn left from the way we came to the way we go, in (-pi, pi]
    let incoming = ((at.1 - prev.1) as f64).atan2((at.0 - prev.0) as f64);
    let outgoing = ((next.1 - at.1) as f64).atan2((next.0 - at.0) as f64);
    let mut t = outgoing - incoming;
    while t > std::f64::consts::PI {
        t -= std::f64::consts::TAU;
    }
    while t <= -std::f64::consts::PI {
        t += std::f64::consts::TAU;
    }
    t
}

fn stitch(edges: Vec<(IPt, IPt)>, anchor: Pt, grid: f64) -> Combined {
    let mut from: BTreeMap<IPt, Vec<usize>> = BTreeMap::new();
    for (i, (p, _)) in edges.iter().enumerate() {
        from.entry(*p).or_default().push(i);
    }
    let mut used = vec![false; edges.len()];
    let mut rings: Vec<Vec<IPt>> = Vec::new();
    let mut dropped = 0usize;
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ring = vec![edges[start].0];
        let mut taken = vec![start];
        let mut current = start;
        let mut closed = false;
        loop {
            let (p, q) = edges[current];
            if q == edges[start].0 {
                closed = true;
                break;
            }
            ring.push(q);
            // the next edge: of those that start here and are free, the one that turns most to the right, which
            // keeps rings that only touch at a corner as separate rings
            let next = from.get(&q).and_then(|candidates| {
                candidates
                    .iter()
                    .copied()
                    .filter(|&c| !used[c])
                    .min_by(|&c1, &c2| {
                        turn_key(p, q, edges[c1].1)
                            .partial_cmp(&turn_key(p, q, edges[c2].1))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
            });
            match next {
                Some(n) => {
                    used[n] = true;
                    taken.push(n);
                    current = n;
                }
                None => break,
            }
        }
        if closed {
            rings.push(ring);
        } else {
            dropped += taken.len();
        }
    }
    // tidy: no corner on a straight line, no ring without area, a fixed starting point and order
    let mut out: Vec<Vec<Pt>> = Vec::new();
    for ring in rings {
        let ring = drop_straight(ring);
        if ring.len() < 3 || ring_area2(&ring) == 0 {
            continue;
        }
        // a ring that is on average no wider than one grid step is a sliver left by the rounding of two edges that
        // were meant to coincide, not a shape
        let perimeter: f64 = (0..ring.len())
            .map(|i| {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                ((q.0 - p.0) as f64).hypot((q.1 - p.1) as f64)
            })
            .sum();
        if (ring_area2(&ring).unsigned_abs() as f64) <= perimeter {
            continue;
        }
        let first = ring
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| **p)
            .map_or(0, |(i, _)| i);
        let rotated: Vec<Pt> = ring
            .iter()
            .cycle()
            .skip(first)
            .take(ring.len())
            .map(|p| (anchor.0 + p.0 as f64 * grid, anchor.1 + p.1 as f64 * grid))
            .collect();
        out.push(rotated);
    }
    out.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.len().cmp(&b.len()))
    });
    Combined {
        region: Region { rings: out },
        dropped_edges: dropped,
    }
}

fn drop_straight(mut ring: Vec<IPt>) -> Vec<IPt> {
    loop {
        let n = ring.len();
        if n < 3 {
            return ring;
        }
        let mut removed = false;
        let mut i = 0;
        while i < ring.len() && ring.len() >= 3 {
            let m = ring.len();
            let (a, b, c) = (ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]);
            if cross(a, b, c) == 0 {
                ring.remove(i);
                removed = true;
            } else {
                i += 1;
            }
        }
        if !removed {
            return ring;
        }
    }
}

/// The rings of a region with whether each has an area on the grid. A ring with an area comes back turned so the
/// filled side is on its left (outer rings counterclockwise, holes clockwise); repeated points are removed and the
/// points are not moved to the grid. A ring without area (fewer than three points, all on a line, or lobes that
/// cancel) comes back as it is.
///
/// The depth of a ring is asked at the middle of an edge that lies on no other ring, so rings that share an edge
/// are turned the right way.
pub(crate) fn oriented(
    region: &Region,
    options: &BooleanOptions,
) -> Result<Vec<(Vec<Pt>, bool)>, BooleanError> {
    if options.grid.is_nan() || options.grid <= 0.0 || !options.grid.is_finite() {
        return Err(BooleanError::BadGrid);
    }
    let deadline = Deadline::new(options.max_ms);
    let all: Vec<Pt> = region.rings.iter().flatten().copied().collect();
    let anchor = anchor_of(&all)?;
    let mut rings: Vec<(Vec<Pt>, Vec<IPt>, bool)> = Vec::new();
    let mut edges = 0usize;
    for ring in &region.rings {
        let mut pts: Vec<Pt> = Vec::with_capacity(ring.len());
        let mut grid: Vec<IPt> = Vec::with_capacity(ring.len());
        for p in ring {
            let q = to_grid(*p, anchor, options.grid)?;
            if pts.last() != Some(p) {
                pts.push(*p);
            }
            if grid.last() != Some(&q) {
                grid.push(q);
            }
        }
        while pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        while grid.len() > 1 && grid.first() == grid.last() {
            grid.pop();
        }
        let solid = grid.len() >= 3 && ring_area2(&grid) != 0;
        edges = edges.saturating_add(pts.len());
        rings.push((pts, grid, solid));
    }
    if edges > options.max_edges {
        return Err(BooleanError::TooComplex {
            edges,
            limit: options.max_edges,
        });
    }
    let boxes: Vec<[i64; 4]> = rings.iter().map(|r| ring_box(&r.1)).collect();
    let mut reverse = vec![false; rings.len()];
    for (i, (_, ring, solid)) in rings.iter().enumerate() {
        if !solid {
            continue;
        }
        deadline.check()?;
        let mut depth = 0usize;
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let probe = (a.0 + b.0, a.1 + b.1);
            let mut clear = true;
            let mut holders = 0usize;
            for (j, (_, other, other_solid)) in rings.iter().enumerate() {
                if j == i || !other_solid || !in_box(boxes[j], probe) {
                    continue;
                }
                if on_ring(other, probe) {
                    clear = false;
                    break;
                }
                if inside2(std::slice::from_ref(other), probe) {
                    holders += 1;
                }
            }
            if clear {
                depth = holders;
                break;
            }
        }
        reverse[i] = (ring_area2(ring) > 0) != depth.is_multiple_of(2);
    }
    Ok(rings
        .into_iter()
        .zip(reverse)
        .map(|((mut pts, _, solid), turn)| {
            if turn {
                pts.reverse();
            }
            (pts, solid)
        })
        .collect())
}

/// The middle of the box of some points, the point the grid is laid round.
fn anchor_of(points: &[Pt]) -> Result<Pt, BooleanError> {
    match crate::polygon::bounds(points) {
        Some(bx) if bx.iter().all(|v| v.is_finite()) => {
            Ok(((bx[0] + bx[2]) / 2.0, (bx[1] + bx[3]) / 2.0))
        }
        Some(_) => Err(BooleanError::OutOfRange),
        None => Ok((0.0, 0.0)),
    }
}

/// A piece of an arrangement: from the smaller point to the larger one, what it adds to the winding number on its
/// left (negative when the edges run the other way) and whether it changed in the last round.
#[derive(Clone, Copy)]
struct Piece {
    a: IPt,
    b: IPt,
    weight: i32,
    changed: bool,
}

/// The same pieces once each, their weights added; the ones that cancel are dropped.
fn merged(mut pieces: Vec<Piece>) -> Vec<Piece> {
    pieces.sort_unstable_by_key(|p| (p.a, p.b));
    let mut out: Vec<Piece> = Vec::with_capacity(pieces.len());
    for p in pieces {
        match out.last_mut() {
            Some(last) if last.a == p.a && last.b == p.b => {
                last.weight += p.weight;
                last.changed |= p.changed;
            }
            _ => out.push(p),
        }
    }
    out.retain(|p| p.weight != 0);
    out
}

fn piece(p: IPt, q: IPt, weight: i32, changed: bool) -> Piece {
    if p < q {
        Piece {
            a: p,
            b: q,
            weight,
            changed,
        }
    } else {
        Piece {
            a: q,
            b: p,
            weight: -weight,
            changed,
        }
    }
}

/// The most rounds of cutting before the pieces are given up as not settling.
const MAX_ROUNDS: usize = 32;

/// Cuts the pieces until none crosses, touches or passes within a grid step of a corner of another. The points a
/// cut makes are moved to the grid, which can make new meetings, so it goes on until a round changes nothing. A
/// pair of pieces that did not change in the round before is not looked at again.
fn arrange(
    mut pieces: Vec<Piece>,
    max_pieces: usize,
    deadline: &Deadline,
) -> Result<Vec<Piece>, BooleanError> {
    let too_many = |edges: usize| BooleanError::TooComplex {
        edges,
        limit: max_pieces,
    };
    for _ in 0..MAX_ROUNDS {
        let segs: Vec<Seg> = pieces
            .iter()
            .map(|p| Seg {
                a: p.a,
                b: p.b,
                source: 0,
            })
            .collect();
        let mut cuts: Vec<Vec<IPt>> = vec![Vec::new(); segs.len()];
        let mut found = 0usize;
        let mut order: Vec<usize> = (0..segs.len()).collect();
        order.sort_by_key(|&i| segs[i].a.0);
        let (mut ci, mut cj) = (Vec::new(), Vec::new());
        for (k, &i) in order.iter().enumerate() {
            deadline.check()?;
            let si = segs[i];
            let max_x = si.b.0;
            let (min_y, max_y) = (si.a.1.min(si.b.1), si.a.1.max(si.b.1));
            for &j in &order[k + 1..] {
                let sj = segs[j];
                if sj.a.0 > max_x {
                    break;
                }
                if !(pieces[i].changed || pieces[j].changed)
                    || sj.a.1.min(sj.b.1) > max_y
                    || sj.a.1.max(sj.b.1) < min_y
                {
                    continue;
                }
                split_points(&si, &sj, &mut ci, &mut cj);
                found += ci.len() + cj.len();
                cuts[i].append(&mut ci);
                cuts[j].append(&mut cj);
            }
            if found > max_pieces {
                return Err(too_many(found));
            }
        }
        // snap rounding, as in `combine`: a corner within one grid step of a piece cuts it
        let mut corners: Vec<(IPt, bool)> = pieces
            .iter()
            .flat_map(|p| [(p.a, p.changed), (p.b, p.changed)])
            .collect();
        corners.sort_unstable();
        // of the two entries of a point the changed one is kept
        corners.reverse();
        corners.dedup_by_key(|c| c.0);
        corners.reverse();
        for (i, s) in segs.iter().enumerate() {
            deadline.check()?;
            let (lo, hi) = (s.a.0 - 1, s.b.0 + 1);
            let (ylo, yhi) = (s.a.1.min(s.b.1) - 1, s.a.1.max(s.b.1) + 1);
            let (dx, dy) = (i128::from(s.b.0 - s.a.0), i128::from(s.b.1 - s.a.1));
            let len2 = dx * dx + dy * dy;
            let first = corners.partition_point(|c| (c.0).0 < lo);
            for &(v, changed) in &corners[first..] {
                if v.0 > hi {
                    break;
                }
                if !(changed || pieces[i].changed) || v.1 < ylo || v.1 > yhi || v == s.a || v == s.b
                {
                    continue;
                }
                let c = cross(s.a, s.b, v).abs();
                let along = dx * i128::from(v.0 - s.a.0) + dy * i128::from(v.1 - s.a.1);
                if c <= dx.abs() + dy.abs() && along > 0 && along < len2 {
                    cuts[i].push(v);
                    found += 1;
                }
            }
            if found > max_pieces {
                return Err(too_many(found));
            }
        }
        let snapped = cluster_map(
            segs.iter()
                .flat_map(|s| [s.a, s.b])
                .chain(cuts.iter().flatten().copied())
                .collect(),
        );
        let mut next: Vec<Piece> = Vec::with_capacity(pieces.len() + found);
        let mut any = false;
        for (i, p) in pieces.iter().enumerate() {
            let (a, b) = (snapped[&p.a], snapped[&p.b]);
            let mut points: Vec<IPt> = std::mem::take(&mut cuts[i])
                .into_iter()
                .map(|q| snapped[&q])
                .filter(|q| *q != a && *q != b)
                .collect();
            let changed = a != p.a || b != p.b || !points.is_empty();
            any |= changed;
            if a == b {
                continue;
            }
            sort_along(a, b, &mut points);
            let mut from = a;
            for to in points.into_iter().chain(std::iter::once(b)) {
                if to != from {
                    next.push(piece(from, to, p.weight, changed));
                    from = to;
                }
            }
        }
        pieces = merged(next);
        if pieces.len() > max_pieces {
            return Err(too_many(pieces.len()));
        }
        if !any {
            return Ok(pieces);
        }
    }
    Err(BooleanError::Unjoinable)
}

/// The region of the points round which the closed rings turn a positive number of times. The rings may cross each
/// other and themselves. All of them are handled at once, so no point is rounded to the grid twice. More than
/// `max_pieces` cuts or pieces is refused with [`BooleanError::TooComplex`], and more than `max_ms` milliseconds
/// with [`BooleanError::TooSlow`].
pub(crate) fn fill_positive(
    rings: &[Vec<Pt>],
    grid: f64,
    max_pieces: usize,
    max_ms: u64,
) -> Result<Region, BooleanError> {
    let deadline = Deadline::new(max_ms);
    if grid.is_nan() || grid <= 0.0 || !grid.is_finite() {
        return Err(BooleanError::BadGrid);
    }
    let all: Vec<Pt> = rings.iter().flatten().copied().collect();
    let anchor = anchor_of(&all)?;
    let mut pieces = Vec::with_capacity(all.len());
    for ring in rings {
        let mut pts: Vec<IPt> = Vec::with_capacity(ring.len());
        for p in ring {
            let q = to_grid(*p, anchor, grid)?;
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        for i in 0..pts.len() {
            let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
            if p != q {
                pieces.push(piece(p, q, 1, true));
            }
        }
    }
    let pieces = arrange(merged(pieces), max_pieces, &deadline)?;
    let strips = Strips::new(pieces.iter().map(|p| (p.a, p.b, p.weight)).collect());
    let mut kept: Vec<(IPt, IPt)> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        if i % 256 == 0 {
            deadline.check()?;
        }
        let beside = strips.winding((p.a.0 + p.b.0, p.a.1 + p.b.1), i);
        // `beside` is the winding right of a piece that goes up, left of one that goes down and above a horizontal
        // one, which is its left
        let (left, right) = if p.b.1 > p.a.1 {
            (beside + p.weight, beside)
        } else {
            (beside, beside - p.weight)
        };
        if (left > 0) != (right > 0) {
            kept.push(if left > 0 { (p.a, p.b) } else { (p.b, p.a) });
        }
    }
    let done = stitch(kept, anchor, grid);
    if done.dropped_edges == 0 {
        Ok(done.region)
    } else {
        Err(BooleanError::Unjoinable)
    }
}

/// The factors of the grid that an operation is tried again with when edges of its result could not be joined. Where two edges that were meant to meet
/// are rounded to the grid, the edges of the pieces of a thin region (a track thinner than twice the distance of its offset, with hundreds of short sides
/// that overlap each other) can end up crossing by a grid step; the same operation on another grid rounds them elsewhere. Inputs whose rings really cross
/// fail on every grid and are refused as before.
const RETRY_GRIDS: [f64; 6] = [1.37, 0.73, 2.11, 0.53, 3.17, 0.31];

/// An operation whose result is joined into rings, tried again on other grids (see [`RETRY_GRIDS`]) when some edges could not be joined.
fn settled(
    op: Operation,
    a: &Region,
    b: &Region,
    options: &BooleanOptions,
) -> Result<Region, BooleanError> {
    let deadline = Deadline::new(options.max_ms);
    let first = combine_by(op, a, b, options, &deadline)?;
    if first.dropped_edges == 0 {
        return Ok(first.region);
    }
    for factor in RETRY_GRIDS {
        let grid = options.grid * factor;
        if !grid.is_finite() || grid <= 0.0 {
            continue;
        }
        let again = BooleanOptions { grid, ..*options };
        match combine_by(op, a, b, &again, &deadline) {
            Ok(c) if c.dropped_edges == 0 => return Ok(c.region),
            Err(e @ BooleanError::TooSlow { .. }) => return Err(e),
            _ => {}
        }
    }
    Err(BooleanError::Unjoinable)
}

/// The union of two regions.
pub fn union(a: &Region, b: &Region, options: &BooleanOptions) -> Result<Region, BooleanError> {
    settled(Operation::Union, a, b, options)
}

/// What two regions have in common.
pub fn intersection(
    a: &Region,
    b: &Region,
    options: &BooleanOptions,
) -> Result<Region, BooleanError> {
    settled(Operation::Intersection, a, b, options)
}

/// The first region without the second.
pub fn difference(
    a: &Region,
    b: &Region,
    options: &BooleanOptions,
) -> Result<Region, BooleanError> {
    settled(Operation::Difference, a, b, options)
}

/// What is in one of the regions and not in the other.
pub fn xor(a: &Region, b: &Region, options: &BooleanOptions) -> Result<Region, BooleanError> {
    settled(Operation::Xor, a, b, options)
}

/// The union of many regions, joined two by two as a tree so no region is joined to a very large one more than
/// needed.
pub fn union_all(regions: &[Region], options: &BooleanOptions) -> Result<Region, BooleanError> {
    let mut level: Vec<Region> = regions.to_vec();
    if level.is_empty() {
        return Ok(Region::new());
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            match pair {
                [a, b] => next.push(union(a, b, options)?),
                [a] => next.push(a.clone()),
                _ => {}
            }
        }
        level = next;
    }
    // a single region still goes through the same clean-up as the others
    let only = level.remove(0);
    union(&only, &Region::new(), options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> BooleanOptions {
        BooleanOptions::default()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn two_overlapping_squares_in_the_four_operations() {
        let a = Region::rectangle(0.0, 0.0, 4.0, 4.0);
        let b = Region::rectangle(2.0, 2.0, 6.0, 6.0);
        assert!(near(union(&a, &b, &opts()).unwrap().area(), 28.0));
        assert!(near(intersection(&a, &b, &opts()).unwrap().area(), 4.0));
        assert!(near(difference(&a, &b, &opts()).unwrap().area(), 12.0));
        assert!(near(difference(&b, &a, &opts()).unwrap().area(), 12.0));
        assert!(near(xor(&a, &b, &opts()).unwrap().area(), 24.0));
        let u = union(&a, &b, &opts()).unwrap();
        assert_eq!(u.rings.len(), 1);
        assert_eq!(
            u.rings[0].len(),
            8,
            "the L-shaped outline has eight corners"
        );
    }

    #[test]
    fn a_square_inside_another_makes_a_hole_in_a_difference_and_vanishes_in_a_union() {
        let big = Region::rectangle(0.0, 0.0, 10.0, 10.0);
        let small = Region::rectangle(3.0, 3.0, 5.0, 5.0);
        let hole = difference(&big, &small, &opts()).unwrap();
        assert_eq!(hole.rings.len(), 2);
        assert!(near(hole.area(), 96.0));
        let outer = hole
            .rings
            .iter()
            .find(|r| r.len() == 4 && crate::polygon::signed_area(r) > 0.0);
        let inner = hole
            .rings
            .iter()
            .find(|r| crate::polygon::signed_area(r) < 0.0);
        assert!(
            outer.is_some() && inner.is_some(),
            "outer counterclockwise, hole clockwise"
        );
        assert!(near(union(&big, &small, &opts()).unwrap().area(), 100.0));
        assert!(near(
            intersection(&big, &small, &opts()).unwrap().area(),
            4.0
        ));
        assert!(difference(&small, &big, &opts()).unwrap().is_empty());
    }

    #[test]
    fn a_region_with_a_hole_can_be_cut_by_a_bar_through_the_hole() {
        let mut ring = Region::rectangle(0.0, 0.0, 10.0, 10.0);
        ring.rings
            .push(vec![(3.0, 3.0), (7.0, 3.0), (7.0, 7.0), (3.0, 7.0)]);
        assert!(near(ring.area(), 84.0));
        let bar = Region::rectangle(-1.0, 4.0, 11.0, 6.0);
        let cut = difference(&ring, &bar, &opts()).unwrap();
        // the bar removes the sides of the frame at that height: two pieces, the top and the bottom
        assert!(near(cut.area(), 84.0 - (10.0 * 2.0 - 4.0 * 2.0)));
        assert_eq!(cut.rings.len(), 2, "{cut:?}");
        let both = intersection(&ring, &bar, &opts()).unwrap();
        assert!(near(both.area(), 12.0));
        assert_eq!(
            both.rings.len(),
            2,
            "two bars of the frame, one at each side of the hole"
        );
    }

    #[test]
    fn regions_that_touch_along_an_edge_are_merged_and_have_nothing_in_common() {
        let a = Region::rectangle(0.0, 0.0, 2.0, 2.0);
        let b = Region::rectangle(2.0, 0.0, 4.0, 2.0);
        let u = union(&a, &b, &opts()).unwrap();
        assert_eq!(u.rings.len(), 1);
        assert_eq!(
            u.rings[0].len(),
            4,
            "the shared edge and its corners disappear"
        );
        assert!(near(u.area(), 8.0));
        assert!(intersection(&a, &b, &opts()).unwrap().is_empty());
        assert!(near(difference(&a, &b, &opts()).unwrap().area(), 4.0));
        assert!(xor(&a, &b, &opts()).unwrap().rings.len() == 1);
        // touching at one corner only
        let c = Region::rectangle(2.0, 2.0, 4.0, 4.0);
        let corner = union(&a, &c, &opts()).unwrap();
        assert!(near(corner.area(), 8.0));
        assert!(intersection(&a, &c, &opts()).unwrap().is_empty());
    }

    #[test]
    fn identical_regions_and_empty_regions() {
        let a = Region::rectangle(0.0, 0.0, 3.0, 3.0);
        let empty = Region::new();
        assert!(near(union(&a, &a, &opts()).unwrap().area(), 9.0));
        assert!(near(intersection(&a, &a, &opts()).unwrap().area(), 9.0));
        assert!(difference(&a, &a, &opts()).unwrap().is_empty());
        assert!(xor(&a, &a, &opts()).unwrap().is_empty());
        assert!(near(union(&a, &empty, &opts()).unwrap().area(), 9.0));
        assert!(intersection(&a, &empty, &opts()).unwrap().is_empty());
        assert!(near(difference(&a, &empty, &opts()).unwrap().area(), 9.0));
        assert!(difference(&empty, &a, &opts()).unwrap().is_empty());
        assert!(union(&empty, &empty, &opts()).unwrap().is_empty());
    }

    #[test]
    fn a_figure_of_eight_with_equal_lobes_is_dropped_as_a_ring_of_no_area() {
        // not valid input: the two lobes cancel in the signed area, so the ring counts as empty and nothing is said
        let eight = Region::from_ring(vec![(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)]);
        assert_eq!(crate::polygon::signed_area(&eight.rings[0]), 0.0);
        let square = Region::rectangle(2.0, 2.0, 8.0, 8.0);
        assert!(near(union(&eight, &square, &opts()).unwrap().area(), 36.0));
        assert!(intersection(&eight, &square, &opts()).unwrap().is_empty());
        assert!(difference(&eight, &square, &opts()).unwrap().is_empty());
    }

    #[test]
    fn the_positive_fill_is_the_union_of_counterclockwise_rings_and_bounded() {
        let a = Region::rectangle(0.0, 0.0, 4.0, 4.0);
        let b = Region::rectangle(2.0, 2.0, 6.0, 6.0);
        let mut rings = vec![a.rings[0].clone(), b.rings[0].clone()];
        let both = fill_positive(&rings, 1e-6, 1000, u64::MAX).unwrap();
        assert_eq!(both, union(&a, &b, &opts()).unwrap());
        // the same ring twice is the same ring
        rings.push(a.rings[0].clone());
        assert_eq!(fill_positive(&rings, 1e-6, 1000, u64::MAX).unwrap(), both);
        // a clockwise ring takes away
        rings.truncate(1);
        rings.push(b.rings[0].iter().rev().copied().collect());
        let less = fill_positive(&rings, 1e-6, 1000, u64::MAX).unwrap();
        assert_eq!(less, difference(&a, &b, &opts()).unwrap());
        assert!(matches!(
            fill_positive(&rings, 1e-6, 3, u64::MAX),
            Err(BooleanError::TooComplex { limit: 3, .. })
        ));
    }

    #[test]
    fn rings_that_share_an_edge_are_turned_the_same_way() {
        let two = Region {
            rings: vec![
                vec![(0.0, 0.0), (2.0, 0.0), (2.0, 4.0), (0.0, 4.0)],
                vec![(2.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 4.0)],
            ],
        };
        for (ring, solid) in oriented(&two, &opts()).unwrap() {
            assert!(solid);
            assert!(crate::polygon::signed_area(&ring) > 0.0, "{ring:?}");
        }
    }

    #[test]
    fn the_orientation_of_the_input_rings_does_not_matter() {
        let a = Region::rectangle(0.0, 0.0, 4.0, 4.0);
        let mut b = Region::rectangle(2.0, 2.0, 6.0, 6.0);
        b.rings[0].reverse();
        assert!(near(union(&a, &b, &opts()).unwrap().area(), 28.0));
        let mut holey = Region::rectangle(0.0, 0.0, 10.0, 10.0);
        holey
            .rings
            .push(vec![(3.0, 3.0), (7.0, 3.0), (7.0, 7.0), (3.0, 7.0)]);
        let mut flipped = holey.clone();
        flipped.rings[1].reverse();
        let probe = Region::rectangle(5.0, 5.0, 12.0, 12.0);
        assert_eq!(
            difference(&holey, &probe, &opts()).unwrap(),
            difference(&flipped, &probe, &opts()).unwrap()
        );
    }

    #[test]
    fn the_same_input_always_gives_the_same_output() {
        let a = Region::regular_polygon((0.0, 0.0), 5.0, 17);
        let b = Region::regular_polygon((2.0, 1.0), 4.0, 11);
        let first = union(&a, &b, &opts()).unwrap();
        for _ in 0..5 {
            assert_eq!(union(&a, &b, &opts()).unwrap(), first);
        }
        // and the starting point of every ring is its smallest point
        for ring in &first.rings {
            let min = ring
                .iter()
                .copied()
                .fold(ring[0], |m, p| if p < m { p } else { m });
            assert_eq!(ring[0], min);
        }
    }

    #[test]
    fn the_options_and_the_input_are_checked() {
        let a = Region::rectangle(0.0, 0.0, 1.0, 1.0);
        let bad = BooleanOptions {
            grid: 0.0,
            ..opts()
        };
        assert_eq!(union(&a, &a, &bad), Err(BooleanError::BadGrid));
        let nan = BooleanOptions {
            grid: f64::NAN,
            ..opts()
        };
        assert_eq!(union(&a, &a, &nan), Err(BooleanError::BadGrid));
        let far = Region::rectangle(0.0, 0.0, 1.0e9, 1.0);
        assert_eq!(union(&a, &far, &opts()), Err(BooleanError::OutOfRange));
        let nan_pt = Region::from_ring(vec![(0.0, 0.0), (f64::NAN, 1.0), (1.0, 0.0)]);
        assert_eq!(union(&a, &nan_pt, &opts()), Err(BooleanError::OutOfRange));
        let small = BooleanOptions {
            max_edges: 5,
            ..opts()
        };
        let refused = BooleanError::TooComplex { edges: 8, limit: 5 };
        assert_eq!(union(&a, &a, &small), Err(refused));
        assert!(refused.to_string().contains("limit"));
        assert!(BooleanError::Unjoinable.to_string().contains("cross"));
    }

    #[test]
    fn the_union_of_many_pieces_is_the_union_one_by_one() {
        let pieces: Vec<Region> = (0..9)
            .map(|i| Region::rectangle(f64::from(i), 0.0, f64::from(i) + 1.5, 1.0))
            .collect();
        let all = union_all(&pieces, &opts()).unwrap();
        assert!(near(all.area(), 9.5));
        assert_eq!(all.rings.len(), 1);
        assert!(union_all(&[], &opts()).unwrap().is_empty());
        assert!(near(union_all(&pieces[..1], &opts()).unwrap().area(), 1.5));
    }

    #[test]
    fn far_from_the_origin_the_result_keeps_its_precision() {
        let far = 1.5e6;
        let a = Region::rectangle(far, far, far + 4.0, far + 4.0);
        let b = Region::rectangle(far + 2.0, far + 2.0, far + 6.0, far + 6.0);
        assert!(near(union(&a, &b, &opts()).unwrap().area(), 28.0));
        assert!(near(intersection(&a, &b, &opts()).unwrap().area(), 4.0));
    }
}
