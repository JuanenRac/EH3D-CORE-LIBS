// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/src/fill.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The straight cuts of a tool that clear the inside of closed shapes, one way for every program that drives a tool: horizontal lines from left
//! to right, a shape inside another one left standing, and the centre of the tool never closer to an outline than its radius.
//!
//! The lengths are in any unit (millimetres, plotter units...), the same one for everything.

type Pt = (f64, f64);

/// The most tests of a line of the fill against a side of a shape that one fill may ask for.
pub const MAX_FILL_WORK: f64 = 2.0e7;

/// What the cuts of [`straight_fill`] are like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StraightFill {
    /// The diameter of the tool. Above zero.
    pub tool: f64,
    /// The most there is between two lines. Above zero; above the tool it leaves uncut strips.
    pub step: f64,
    /// The most cuts that are made.
    pub max_cuts: usize,
    /// Every line and every end of a cut on a whole unit, the ends rounded to the inner side (for a machine that only knows whole units).
    pub whole_units: bool,
}

/// Why a fill was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillRefused {
    /// More than [`MAX_FILL_WORK`] tests would be needed.
    TooMuchWork,
    /// More than [`StraightFill::max_cuts`] cuts would be made.
    TooManyCuts,
}

/// The x for which `lo <= k * x + c <= hi`.
fn solve(k: f64, c: f64, lo: f64, hi: f64) -> Option<(f64, f64)> {
    if k.abs() < 1e-12 {
        return (lo <= c && c <= hi).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let (p, q) = ((lo - c) / k, (hi - c) / k);
    Some((p.min(q), p.max(q)))
}

/// The run of the horizontal line `y` that is closer than `r` to the side from `a` to `b`, if there is one (what is within `r` of a segment
/// is convex, so it is one run).
fn near(a: Pt, b: Pt, y: f64, r: f64) -> Option<(f64, f64)> {
    let mut run: Option<(f64, f64)> = None;
    let mut add = |lo: f64, hi: f64| {
        if lo <= hi {
            run = Some(run.map_or((lo, hi), |(l, h)| (l.min(lo), h.max(hi))));
        }
    };
    for p in [a, b] {
        let dy = y - p.1;
        if dy.abs() <= r {
            let half = (r * r - dy * dy).sqrt();
            add(p.0 - half, p.0 + half);
        }
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len > 0.0 {
        let (ux, uy) = (dx / len, dy / len);
        // how far along the side and how far across it, both linear in x
        if let (Some(along), Some(across)) = (
            solve(ux, (y - a.1) * uy, 0.0, len),
            solve(-uy, (y - a.1) * ux, -r, r),
        ) {
            add(a.0 + along.0.max(across.0), a.0 + along.1.min(across.1));
        }
    }
    run
}

/// The cuts that fill `rings`, from the lowest line up. A ring is closed by itself (a last point equal to the first one changes nothing).
/// A tool or a step that is not above zero, no ring, or shapes narrower than the tool give no cut.
///
/// # Errors
///
/// [`FillRefused`] when the fill would take too much work or too many cuts.
pub fn straight_fill(rings: &[&[Pt]], how: &StraightFill) -> Result<Vec<[Pt; 2]>, FillRefused> {
    let sides: Vec<(Pt, Pt)> = rings
        .iter()
        .flat_map(|ring| (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()])))
        .collect();
    let mut out = Vec::new();
    if sides.is_empty() || !(how.tool > 0.0 && how.step > 0.0) {
        return Ok(out);
    }
    let (low, high) = sides
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (a, _)| {
            (l.min(a.1), h.max(a.1))
        });
    let radius = how.tool / 2.0;
    // the first line and how far the last one is from it
    let (first, span) = if how.whole_units {
        let first = (low + radius - 1e-6).ceil();
        let last = (high - radius + 1e-6).floor();
        if last < first {
            return Ok(out);
        }
        (first, last - first)
    } else {
        let span = high - low - how.tool;
        if span < -1e-9 {
            return Ok(out);
        }
        (low + radius, span.max(0.0))
    };
    let gaps = (span / how.step - 1e-9).ceil().max(0.0);
    if (gaps + 1.0) * sides.len() as f64 > MAX_FILL_WORK {
        return Err(FillRefused::TooMuchWork);
    }
    // a cut may touch the outline: what is refused is coming closer than the radius
    let clear = radius - 1e-7;
    let mut before = f64::NEG_INFINITY;
    for line in 0..=gaps as usize {
        let part = if gaps > 0.0 { line as f64 / gaps } else { 0.0 };
        let mut y = first + span * part;
        if how.whole_units {
            y = y.round();
            if y <= before {
                continue;
            }
            before = y;
        }
        let mut crossings: Vec<f64> = sides
            .iter()
            .filter(|(a, b)| (a.1 <= y) != (b.1 <= y))
            .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
            .collect();
        crossings.sort_by(f64::total_cmp);
        let mut banned: Vec<(f64, f64)> = sides
            .iter()
            .filter_map(|&(a, b)| near(a, b, y, clear))
            .collect();
        banned.sort_by(|p, q| p.0.total_cmp(&q.0));
        for inside in crossings.as_chunks::<2>().0 {
            let mut from = inside[0];
            let end = (f64::INFINITY, f64::INFINITY);
            for &(lo, hi) in banned.iter().chain([&end]) {
                let to = lo.min(inside[1]);
                let (a, b, long_enough) = if how.whole_units {
                    let (a, b) = ((from - 1e-6).ceil(), (to + 1e-6).floor());
                    (a, b, b > a)
                } else {
                    (from, to, to - from > 1e-6)
                };
                if long_enough {
                    if out.len() >= how.max_cuts {
                        return Err(FillRefused::TooManyCuts);
                    }
                    out.push([(a, y), (b, y)]);
                }
                from = from.max(hi);
                if from >= inside[1] {
                    break;
                }
            }
        }
    }
    Ok(out)
}
