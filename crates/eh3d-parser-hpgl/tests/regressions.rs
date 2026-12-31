// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-hpgl/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Plots that were once read wrong.

use eh3d_parser_hpgl::{codes, parse, Severity};

#[test]
fn a_bad_number_drops_the_rest_of_its_command_and_a_missing_semicolon_loses_nothing() {
    let plot = parse("IN;SP1;PU0,0;PD100,0;PD200,0,x,20,30;");
    assert_eq!(plot.paths.len(), 1);
    assert_eq!(plot.paths[0].points, [(0, 0), (100, 0), (200, 0)]);
    assert!(plot
        .diagnostics
        .iter()
        .any(|d| d.code == codes::HPGL_NUMBER_INVALID && d.severity == Severity::Error));
    let joined = parse("IN;SP1;PU0,0PD100,0;");
    assert_eq!(joined.paths.len(), 1);
    assert_eq!(joined.paths[0].points, [(0, 0), (100, 0)]);
}

#[test]
fn small_relative_moves_in_a_scaled_plot_add_up() {
    let text = format!(
        "IN;IP0,0,400,400;SC0,1000,0,1000;SP1;PU0,0;PD;PR;{}",
        "PR1,0;".repeat(1000)
    );
    let plot = parse(&text);
    let last = plot.paths.last().and_then(|p| p.points.last().copied());
    assert_eq!(last, Some((400, 0)));
}

#[test]
fn a_dot_a_negative_radius_and_a_pen_out_of_range_are_not_lost() {
    let dot = parse("IN;SP1;PU10,10;PD;PU;");
    assert_eq!(dot.paths.len(), 1);
    assert_eq!(dot.paths[0].points, [(10, 10), (10, 10)]);
    let circle = parse("IN;SP1;PA0,0;CI-100;");
    assert_eq!(circle.paths.len(), 1);
    let pen = parse("IN;SP999;PU0,0;PD10,10;");
    assert!(pen
        .diagnostics
        .iter()
        .any(|d| d.code == codes::HPGL_NUMBER_INVALID && d.severity == Severity::Warning));
}
