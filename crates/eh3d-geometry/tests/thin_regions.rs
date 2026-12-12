// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/tests/thin_regions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The offset of a region thinner than twice the distance: a thin track grown or shrunk by more than half its width must give a region (empty when it
//! shrinks away), never a refusal to join the pieces.

use eh3d_geometry::offset::{offset, stroke, OffsetOptions};
use eh3d_geometry::polygon::Region;

fn opts() -> OffsetOptions {
    OffsetOptions {
        tolerance: 0.0005,
        ..OffsetOptions::default()
    }
}

fn path_length(path: &[(f64, f64)]) -> f64 {
    path.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

fn tracks() -> Vec<(Vec<(f64, f64)>, f64)> {
    vec![
        (vec![(0.0, 0.0), (10.0, 0.0)], 0.1),
        (vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)], 0.1),
        (vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)], 0.05),
        (vec![(0.0, 0.0), (5.0, 3.0), (10.0, 0.0), (15.0, 3.0)], 0.2),
        (
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 0.001), (0.0, 0.001)],
            0.1,
        ),
        (vec![(0.0, 0.0), (10.0, 0.0), (0.0, 0.0001)], 0.1),
    ]
}

#[test]
fn a_thin_track_shrunk_by_more_than_half_its_width_is_gone() {
    for (path, width) in tracks() {
        let track = stroke(&path, width, false, &opts()).unwrap();
        for factor in [0.51, 0.6, 1.0, 2.0, 10.0] {
            let shrunk = offset(&track, -(width * factor), &opts());
            let shrunk =
                shrunk.unwrap_or_else(|e| panic!("{path:?} width {width} factor {factor}: {e}"));
            // nothing is left but a sliver within the tolerance of the centre line
            let sliver = opts().tolerance * path_length(&path);
            assert!(
                shrunk.area() <= sliver,
                "{path:?} width {width} factor {factor}: area left {} of {sliver}",
                shrunk.area()
            );
        }
    }
}

#[test]
fn a_thin_track_grown_by_more_than_half_its_width_is_a_wider_track() {
    for (path, width) in tracks() {
        let track = stroke(&path, width, false, &opts()).unwrap();
        for factor in [0.51, 1.0, 3.0] {
            let grown = offset(&track, width * factor, &opts())
                .unwrap_or_else(|e| panic!("{path:?} width {width} factor {factor}: {e}"));
            let wider = stroke(&path, width + 2.0 * width * factor, false, &opts()).unwrap();
            let diff = (grown.area() - wider.area()).abs();
            assert!(
                diff <= 0.01 * wider.area().max(1e-9) + 1e-6,
                "{path:?} width {width} factor {factor}: {} against {}",
                grown.area(),
                wider.area()
            );
        }
    }
}

#[test]
fn a_thin_rectangle_shrunk_past_half_its_width_is_gone() {
    for h in [0.001, 0.01, 0.1] {
        let thin = Region::rectangle(0.0, 0.0, 20.0, h);
        for factor in [0.51, 1.0, 5.0] {
            let shrunk = offset(&thin, -(h * factor), &opts())
                .unwrap_or_else(|e| panic!("height {h} factor {factor}: {e}"));
            assert!(shrunk.is_empty(), "height {h} factor {factor}");
        }
    }
}
