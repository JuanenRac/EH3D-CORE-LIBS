// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/tests/fill.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The straight fill of closed shapes: the cuts of a known square worked out by hand, on whole units and not, what is refused, and on shapes from
//! a generator with a fixed seed that no point of a cut is closer to an outline than the radius of the tool.

use eh3d_geometry::fill::{straight_fill, FillRefused, StraightFill};

type Pt = (f64, f64);

fn how(tool: f64, step: f64) -> StraightFill {
    StraightFill {
        tool,
        step,
        max_cuts: 100_000,
        whole_units: false,
    }
}

const SQUARE: [Pt; 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];

fn assert_cuts(found: &[[Pt; 2]], expected: &[[Pt; 2]]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (f, e) in found.iter().zip(expected) {
        for (p, q) in f.iter().zip(e) {
            assert!(
                (p.0 - q.0).abs() < 1e-5 && (p.1 - q.1).abs() < 1e-5,
                "{found:?}"
            );
        }
    }
}

#[test]
fn a_square_is_filled_from_the_lowest_line_up_a_radius_away_from_its_sides() {
    let cuts = straight_fill(&[&SQUARE], &how(2.0, 2.0)).unwrap();
    let expected: Vec<[Pt; 2]> = [1.0, 3.0, 5.0, 7.0, 9.0]
        .iter()
        .map(|&y| [(1.0, y), (9.0, y)])
        .collect();
    assert_cuts(&cuts, &expected);
}

#[test]
fn a_ring_that_ends_where_it_starts_is_the_same_ring() {
    let mut closed = SQUARE.to_vec();
    closed.push(SQUARE[0]);
    assert_eq!(
        straight_fill(&[&closed], &how(2.0, 1.5)),
        straight_fill(&[&SQUARE], &how(2.0, 1.5))
    );
}

#[test]
fn a_shape_inside_another_one_is_left_standing() {
    let island: [Pt; 4] = [(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)];
    let cuts = straight_fill(&[&SQUARE, &island], &how(2.0, 4.0)).unwrap();
    assert_cuts(
        &cuts,
        &[
            [(1.0, 1.0), (9.0, 1.0)],
            [(1.0, 5.0), (3.0, 5.0)],
            [(7.0, 5.0), (9.0, 5.0)],
            [(1.0, 9.0), (9.0, 9.0)],
        ],
    );
}

#[test]
fn on_whole_units_the_lines_and_the_ends_are_whole_and_on_the_inner_side() {
    let square: [Pt; 4] = [(0.0, 0.0), (11.0, 0.0), (11.0, 11.0), (0.0, 11.0)];
    let way = StraightFill {
        whole_units: true,
        ..how(3.0, 1.5)
    };
    let cuts = straight_fill(&[&square], &way).unwrap();
    assert!(!cuts.is_empty());
    for [a, b] in &cuts {
        assert!(a.1.fract() == 0.0 && a.0.fract() == 0.0 && b.0.fract() == 0.0);
        assert!(a.0 >= 2.0 && b.0 <= 9.0 && a.1 >= 2.0 && a.1 <= 9.0);
    }
}

#[test]
fn what_cannot_be_filled_gives_no_cut_or_the_reason() {
    assert_eq!(straight_fill(&[], &how(1.0, 1.0)), Ok(Vec::new()));
    for way in [
        how(0.0, 1.0),
        how(1.0, 0.0),
        how(f64::NAN, 1.0),
        how(20.0, 1.0),
    ] {
        assert_eq!(straight_fill(&[&SQUARE], &way), Ok(Vec::new()), "{way:?}");
    }
    let few = StraightFill {
        max_cuts: 2,
        ..how(2.0, 2.0)
    };
    assert_eq!(
        straight_fill(&[&SQUARE], &few),
        Err(FillRefused::TooManyCuts)
    );
    assert_eq!(
        straight_fill(&[&SQUARE], &how(2.0, 1e-7)),
        Err(FillRefused::TooMuchWork)
    );
}

/// A small generator with a fixed seed: the same shapes on every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d2 = dx * dx + dy * dy;
    let t = if d2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / d2).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

#[test]
fn no_point_of_a_cut_is_closer_to_an_outline_than_the_radius() {
    let mut rng = Rng(0x00C0_FFEE);
    let mut made = 0;
    for _ in 0..300 {
        let ring: Vec<Pt> = (0..3 + rng.below(6))
            .map(|_| (rng.below(200) as f64, rng.below(200) as f64))
            .collect();
        let tool = 1.0 + rng.below(12) as f64;
        for whole_units in [false, true] {
            let way = StraightFill {
                whole_units,
                ..how(tool, tool / 2.0)
            };
            for [a, b] in straight_fill(&[&ring], &way).unwrap() {
                made += 1;
                for k in 0..=20 {
                    let t = f64::from(k) / 20.0;
                    let p = (a.0 + (b.0 - a.0) * t, a.1);
                    for i in 0..ring.len() {
                        let gap = distance(p, ring[i], ring[(i + 1) % ring.len()]);
                        assert!(gap >= tool / 2.0 - 1e-5, "{ring:?} {way:?}: {p:?} {gap}");
                    }
                }
            }
        }
    }
    assert!(made > 1000, "{made}");
}
