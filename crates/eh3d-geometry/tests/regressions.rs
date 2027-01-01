// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Shapes that were once built wrong.

use eh3d_geometry::arcfit::{recover_arcs, ArcRecovery, Piece};
use eh3d_geometry::boolean::{union, BooleanOptions};
use eh3d_geometry::polygon::{signed_area, Region};
use eh3d_geometry::scene::{arc_points, from_gerber};
use eh3d_parser_gerber::{parse, QuadrantMode};

#[test]
fn two_rectangles_that_share_an_edge_are_joined_into_one() {
    let a = Region {
        rings: vec![
            vec![(0.0, 0.0), (2.0, 0.0), (2.0, 4.0), (0.0, 4.0)],
            vec![(2.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 4.0)],
        ],
    };
    let joined = union(&a, &Region::new(), &BooleanOptions::default()).unwrap();
    assert_eq!(joined.rings.len(), 1, "{:?}", joined.rings);
    assert!((signed_area(&joined.rings[0]).abs() - 16.0).abs() < 1e-6);
}

#[test]
fn a_single_quadrant_arc_keeps_its_radius_and_a_point_stays_a_point() {
    let points = arc_points(
        (-3.0, 4.0),
        (3.0, 4.0),
        (3.0, 4.0),
        true,
        QuadrantMode::Single,
    );
    assert!(points.len() > 2);
    for (x, y) in &points {
        assert!((x.hypot(*y) - 5.0).abs() < 1e-6, "{x} {y}");
    }
    let point = arc_points(
        (2.0, 0.0),
        (2.0, 0.0),
        (1.0, 0.0),
        false,
        QuadrantMode::Single,
    );
    assert_eq!(point.len(), 2);
}

#[test]
fn a_polygon_of_a_macro_turns_round_the_origin_with_its_centre() {
    let file = parse(
        "%FSLAX24Y24*%\n%MOMM*%\n%AMPOLY*5,1,6,2,0,1,90*%\n%ADD10POLY*%\nD10*\nX0Y0D03*\nM02*\n",
    );
    let bounds = from_gerber(&file).bounds();
    let centre = bounds.center();
    assert!(
        centre.0.abs() < 0.01 && (centre.1 - 2.0).abs() < 0.01,
        "{centre:?}"
    );
}

#[test]
fn a_closed_circle_recovered_as_an_arc_turns_a_whole_turn() {
    let mut points: Vec<(f64, f64)> = (0..37)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 37.0;
            (5.0 * a.cos(), 5.0 * a.sin())
        })
        .collect();
    points.push(points[0]);
    let pieces = recover_arcs(&points, &ArcRecovery::default());
    let sweeps: Vec<f64> = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Arc { sweep, .. } => Some(*sweep),
            _ => None,
        })
        .collect();
    assert!(
        !sweeps.is_empty() && sweeps.iter().all(|s| *s > 1.0),
        "{sweeps:?}"
    );
}
