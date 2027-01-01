// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-excellon/tests/routes_and_refusals.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Where a route ends, and the codes whose positions are not holes.

use eh3d_parser_excellon::{codes, parse, ExcellonFile, Severity};

const HEAD: &str = "M48\nMETRIC\nT1C0.8\nT2C2.0\n%\n";

fn holes(file: &ExcellonFile) -> Vec<(f64, f64)> {
    file.drills.iter().map(|h| (h.at.x, h.at.y)).collect()
}

fn errors(file: &ExcellonFile) -> Vec<&'static str> {
    file.diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code)
        .collect()
}

#[test]
fn m17_lifts_the_tool_so_the_next_move_is_not_cut() {
    let file = parse(&format!(
        "{HEAD}T2\nG00X0.0Y0.0\nM15\nG01X10.0Y0.0\nM17\nG00X50.0Y50.0\nG05\nT1\nX1.0Y1.0\nM30\n"
    ));
    assert!(file.is_clean(), "{:?}", file.diagnostics);
    assert_eq!(file.routes.len(), 1);
    assert_eq!(file.routes[0].points.len(), 2);
    assert_eq!(holes(&file), [(1.0, 1.0)]);
}

#[test]
fn g05_lifts_a_tool_that_was_left_down_so_no_later_hole_is_lost() {
    let file = parse(&format!(
        "{HEAD}T2\nG00X0.0Y0.0\nM15\nG01X10.0Y0.0\nG05\nG00X50.0Y50.0\nX60.0Y60.0\nM30\n"
    ));
    assert_eq!(file.routes.len(), 1);
    assert_eq!(holes(&file), [(60.0, 60.0)]);
}

#[test]
fn a_hole_after_a_route_with_no_g05_is_told_once_and_can_be_refused() {
    let text =
        format!("{HEAD}T2\nG00X0.0Y0.0\nM15\nG01X10.0Y0.0\nM16\nT1\nX1.0Y1.0\nX2.0Y1.0\nM30\n");
    let mut file = parse(&text);
    assert_eq!(holes(&file), [(1.0, 1.0), (2.0, 1.0)]);
    assert!(file.is_clean(), "{:?}", file.diagnostics);
    assert_eq!(
        file.assumptions().map(|d| d.code).collect::<Vec<_>>(),
        [codes::DRILL_MODE_ASSUMED]
    );
    assert!(file.refuse_assumptions());
    assert_eq!(errors(&file), [codes::DRILL_MODE_ASSUMED]);
    // with the G05 nothing is supposed
    let file = parse(&text.replace("M16\n", "M16\nG05\n"));
    assert_eq!(file.assumptions().count(), 0, "{:?}", file.diagnostics);
}

#[test]
fn a_canned_shape_pattern_or_text_makes_no_hole_and_is_an_error() {
    for line in [
        "G32X5.0Y5.0A2.0",
        "G33X5.0Y5.0A2.0",
        "G84X5.0Y5.0",
        "G82X5.0Y5.0",
        "G83X5.0Y5.0",
        "G87X5.0Y5.0",
        "M97,PART 7",
        "M98,PART 7",
    ] {
        let file = parse(&format!("{HEAD}T1\nX1.0Y1.0\n{line}\nM30\n"));
        assert_eq!(holes(&file), [(1.0, 1.0)], "{line}");
        assert_eq!(errors(&file), [codes::CANNED_CYCLE_UNSUPPORTED], "{line}");
    }
}

#[test]
fn compensation_mirroring_and_limited_depth_are_errors_and_g40_is_not() {
    for (line, code) in [
        ("G41", codes::CUTTER_COMPENSATION_UNSUPPORTED),
        ("G42", codes::CUTTER_COMPENSATION_UNSUPPORTED),
        ("M70", codes::GEOMETRY_COMMAND_UNSUPPORTED),
        ("M80", codes::GEOMETRY_COMMAND_UNSUPPORTED),
        ("M90", codes::GEOMETRY_COMMAND_UNSUPPORTED),
        ("M14", codes::GEOMETRY_COMMAND_UNSUPPORTED),
    ] {
        let file = parse(&format!("{HEAD}T1\n{line}\nX1.0Y1.0\nM30\n"));
        assert_eq!(errors(&file), [code], "{line}");
    }
    let file = parse(&format!("{HEAD}T1\nG40\nX1.0Y1.0\nM30\n"));
    assert!(file.diagnostics.is_empty(), "{:?}", file.diagnostics);
}
