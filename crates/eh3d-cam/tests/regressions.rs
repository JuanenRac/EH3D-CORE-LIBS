// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-cam/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Places of the CAM operations that were once wrong.

use eh3d_cam::fill::{rubout_contours, Fill};
use eh3d_cam::isolate::close_pieces;
use eh3d_cam::transform::Axis;
use eh3d_geometry::scene::{Scene, Shape};

#[test]
fn the_place_where_two_pieces_come_close_is_between_them() {
    let track = |x1: f64, y1: f64| Shape::Stroke {
        x0: 0.0,
        y0: 0.0,
        x1,
        y1,
        w: 1.0,
    };
    let scene = Scene {
        shapes: vec![
            track(30.0, 0.0),
            track(0.0, 30.0),
            Shape::Disc {
                x: 31.2,
                y: 0.0,
                r: 0.5,
            },
        ],
        notes: Vec::new(),
    };
    let close = close_pieces(&scene, 0.4, 0.05).unwrap();
    assert_eq!(close.len(), 1, "{close:?}");
    assert!(
        (close[0].x - 30.6).abs() < 0.3 && close[0].y.abs() < 0.4,
        "{close:?}"
    );
}

/// The distance from `p` to the segment from `a` to `b`.
fn to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

#[test]
fn the_tool_of_the_lines_keeps_its_radius_from_every_edge() {
    let contours = [
        vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)],
        vec![(8.0, 7.5), (12.0, 7.5), (12.0, 12.5), (8.0, 12.5)],
    ];
    let fill = Fill {
        tool_mm: 2.0,
        overlap: 0.0,
        direction: Axis::Horizontal,
        margin_mm: 0.0,
        res_mm: 0.05,
    };
    let pass = rubout_contours(&contours, None, &fill).unwrap();
    assert!(!pass.open.is_empty());
    for run in &pass.open {
        for step in 0..=100 {
            let t = f64::from(step) / 100.0;
            let p = (
                run[0].0 + (run[1].0 - run[0].0) * t,
                run[0].1 + (run[1].1 - run[0].1) * t,
            );
            for c in &contours {
                for (&from, &to) in c.iter().zip(c.iter().cycle().skip(1)) {
                    let d = to_segment(p, from, to);
                    assert!(d >= 1.0 - 1e-3, "{p:?} is {d} from an edge");
                }
            }
        }
    }
}
