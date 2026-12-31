// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/tests/boolean_limits.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The limits of the booleans: what they say when they refuse, and a copper plane with many holes.

use eh3d_geometry::boolean::{difference, union, BooleanError, BooleanOptions};
use eh3d_geometry::polygon::{signed_area, Region};

/// `columns` x `rows` round holes of 40 sides and 1 of diameter, 2 apart.
fn holes(columns: u32, rows: u32) -> Region {
    let mut region = Region::new();
    for i in 0..columns {
        for j in 0..rows {
            let centre = (2.0 + 2.0 * f64::from(i), 2.0 + 2.0 * f64::from(j));
            region
                .rings
                .extend(Region::regular_polygon(centre, 0.5, 40).rings);
        }
    }
    region
}

#[test]
fn a_refusal_for_too_many_edges_says_both_figures() {
    let square = Region::rectangle(0.0, 0.0, 1.0, 1.0);
    let small = BooleanOptions {
        max_edges: 5,
        ..BooleanOptions::default()
    };
    let refused = union(&square, &square, &small).unwrap_err();
    assert_eq!(refused, BooleanError::TooComplex { edges: 8, limit: 5 });
    let said = refused.to_string();
    assert!(said.contains('8') && said.contains('5'), "{said}");
}

#[test]
fn an_operation_that_takes_longer_than_allowed_is_refused() {
    let plane = Region::rectangle(0.0, 0.0, 100.0, 100.0);
    let short = BooleanOptions {
        max_ms: 1,
        max_edges: 1_000_000,
        ..BooleanOptions::default()
    };
    assert_eq!(
        difference(&plane, &holes(40, 40), &short),
        Err(BooleanError::TooSlow { max_ms: 1 })
    );
}

#[test]
fn a_copper_plane_with_six_hundred_round_holes_is_cut() {
    let plane = Region::rectangle(0.0, 0.0, 62.0, 42.0);
    let cut = difference(&plane, &holes(30, 20), &BooleanOptions::default()).unwrap();
    assert_eq!(cut.rings.len(), 601);
    // the area of a polygon of 40 sides inscribed in a circle of radius 0.5
    let hole = 20.0 * 0.25 * (std::f64::consts::TAU / 40.0).sin();
    let area: f64 = cut.rings.iter().map(|r| signed_area(r)).sum();
    assert!((area - (62.0 * 42.0 - 600.0 * hole)).abs() < 0.01, "{area}");
}

#[test]
fn a_long_edge_across_many_small_ones_is_cut_by_all_of_them() {
    // the diagonal of a triangle goes through many squares
    let triangle = Region::from_ring(vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]);
    let mut squares = Region::new();
    for i in 0..50 {
        let at = 2.0 * f64::from(i);
        squares
            .rings
            .extend(Region::rectangle(at, at, at + 1.0, at + 1.0).rings);
    }
    let cut = difference(&triangle, &squares, &BooleanOptions::default()).unwrap();
    let area: f64 = cut.rings.iter().map(|r| signed_area(r)).sum();
    // each square loses the half that is under the diagonal
    assert!((area - (5000.0 - 25.0)).abs() < 1e-3, "{area}");
}
