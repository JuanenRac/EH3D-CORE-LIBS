// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/tests/large_offsets.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Offsets of large inputs: a circle of many sides and the copper of made-up boards of many shapes, which have to be
//! grown and shrunk, not refused, and in the time of a test.

use std::time::Instant;

use eh3d_geometry::boolean::{union_all, BooleanOptions};
use eh3d_geometry::offset::{offset, OffsetOptions};
use eh3d_geometry::polygon::{Containment, Pt, Region};

fn booleans() -> BooleanOptions {
    BooleanOptions {
        max_edges: 2_000_000,
        ..BooleanOptions::default()
    }
}

fn options() -> OffsetOptions {
    OffsetOptions {
        tolerance: 0.001,
        boolean: booleans(),
    }
}

#[test]
fn a_circle_of_2000_sides_is_grown_and_shrunk() {
    let circle = Region::regular_polygon((0.0, 0.0), 5.0, 2000);
    // the default options, with their limit of edges
    let defaults = OffsetOptions::default();
    for distance in [0.5, -0.2, 3.0, -4.0] {
        let done =
            offset(&circle, distance, &defaults).unwrap_or_else(|e| panic!("{distance}: {e}"));
        assert_eq!(done.rings.len(), 1, "{distance}");
        let exact = std::f64::consts::PI * (5.0 + distance) * (5.0 + distance);
        assert!(
            (done.area() - exact).abs() < 0.05,
            "{distance}: {} against {exact}",
            done.area()
        );
    }
}

/// A number from 0 to 1 from a fixed seed, so every run makes the same board.
fn next(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 1_000_000) as f64 / 1_000_000.0
}

fn circle(x: f64, y: f64, r: f64) -> Vec<Pt> {
    Region::regular_polygon((x, y), r, 16).rings.remove(0)
}

/// A track with round ends.
fn capsule(a: Pt, b: Pt, width: f64) -> Vec<Pt> {
    let r = width / 2.0;
    let along = (b.1 - a.1).atan2(b.0 - a.0);
    let mut out = Vec::new();
    for (centre, from) in [(b, -0.5), (a, 0.5)] {
        for i in 0..=8 {
            let t = along + std::f64::consts::PI * (from + f64::from(i) / 8.0);
            out.push((centre.0 + r * t.cos(), centre.1 + r * t.sin()));
        }
    }
    out
}

/// Round and square pads and tracks, about one shape for each 4 square units.
fn board(count: usize) -> Vec<Region> {
    let side = (count as f64 * 4.0).sqrt();
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    (0..count)
        .map(|n| {
            let (x, y) = (next(&mut seed) * side, next(&mut seed) * side);
            Region::from_ring(match n % 3 {
                0 => circle(x, y, 0.4 + next(&mut seed) * 0.4),
                1 => {
                    let (w, h) = (0.5 + next(&mut seed), 0.5 + next(&mut seed));
                    Region::rectangle(x, y, x + w, y + h).rings.remove(0)
                }
                _ => {
                    let end = (
                        x + next(&mut seed) * 4.0 - 2.0,
                        y + next(&mut seed) * 4.0 - 2.0,
                    );
                    capsule((x, y), end, 0.25)
                }
            })
        })
        .collect()
}

fn grown_board(count: usize) {
    let shapes = board(count);
    let started = Instant::now();
    let copper = union_all(&shapes, &booleans()).unwrap();
    let joined = started.elapsed();
    let started = Instant::now();
    let grown = offset(&copper, 0.2, &options()).unwrap();
    let taken = started.elapsed();
    let started = Instant::now();
    let shrunk = offset(&copper, -0.05, &options()).unwrap();
    println!(
        "{count} shapes: union {joined:?}, grown {taken:?}, shrunk {:?}",
        started.elapsed()
    );
    assert!(grown.area() > copper.area() && shrunk.area() < copper.area());
    // every corner of the copper is inside the grown one, and none of them inside the shrunk one
    for ring in &copper.rings {
        assert_eq!(grown.contains(ring[0]), Containment::Inside);
        assert_eq!(shrunk.contains(ring[0]), Containment::Outside);
    }
    // a generous limit that a method of the wrong order would pass even in a build for tests
    assert!(taken.as_secs() < 120, "{taken:?}");
}

#[test]
fn a_board_of_100_shapes_is_grown_and_shrunk() {
    grown_board(100);
}

#[test]
fn a_board_of_1000_shapes_is_grown_and_shrunk() {
    grown_board(1000);
}

#[test]
fn a_board_of_4000_shapes_is_grown_and_shrunk() {
    grown_board(4000);
}
