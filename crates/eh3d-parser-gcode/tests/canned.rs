// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/canned.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The canned drilling cycles `G81`, `G82` and `G83` followed as the moves they stand for, each trace compared with the one worked out by hand for a known
//! program, and what is refused (a cycle with no depth, in incremental mode, with no peck) moving nothing.

use eh3d_parser_gcode::{
    codes, interpret, interpret_with_cycles, parse, CycleOptions, Dialect, InterpretOptions,
    Motion, Trace, MAX_CYCLE_MOVES,
};

fn run(text: &str) -> Trace {
    interpret_with_cycles(
        &parse(text, Dialect::Grbl),
        &InterpretOptions::default(),
        &CycleOptions::default(),
    )
}

/// The trace as (rapid or cut, x, y, z of the end).
fn path(trace: &Trace) -> Vec<(char, f64, f64, f64)> {
    trace
        .segments
        .iter()
        .map(|s| {
            let kind = if s.motion == Motion::Rapid { 'R' } else { 'L' };
            (kind, s.to.x, s.to.y, s.to.z)
        })
        .collect()
}

fn errors(trace: &Trace) -> Vec<&'static str> {
    trace
        .diagnostics
        .iter()
        .filter(|d| d.severity == eh3d_parser_gcode::Severity::Error)
        .map(|d| d.code)
        .collect()
}

#[test]
fn a_drilling_cycle_is_a_rapid_to_the_hole_a_cut_down_and_a_rapid_up() {
    let trace = run("G21 G90 F100\nG0 Z5\nG98 G81 X10 Y10 Z-2 R2\nX20\nG80\n");
    assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
    assert_eq!(
        path(&trace),
        [
            ('R', 0.0, 0.0, 5.0),
            // the first hole: across at the height the tool had, down to R, cut to the depth, back to the height it had (G98)
            ('R', 10.0, 10.0, 5.0),
            ('R', 10.0, 10.0, 2.0),
            ('L', 10.0, 10.0, -2.0),
            ('R', 10.0, 10.0, 5.0),
            // the next hole of the same cycle: only the position is written
            ('R', 20.0, 10.0, 5.0),
            ('R', 20.0, 10.0, 2.0),
            ('L', 20.0, 10.0, -2.0),
            ('R', 20.0, 10.0, 5.0),
        ]
    );
    assert!((trace.cutting_length_mm - 8.0).abs() < 1e-9);
    assert!(trace.segments.iter().all(|s| s.feed == 100.0));
}

#[test]
fn with_g99_the_tool_comes_back_to_the_retract_plane() {
    let trace = run("G90 F50\nG0 Z5\nG99 G81 X1 Y1 Z-1 R2\nG80\nG0 X0 Y0\n");
    let p = path(&trace);
    assert_eq!(p[4], ('R', 1.0, 1.0, 2.0));
    // G80 ends the cycle: the next line is a plain rapid
    assert_eq!(p[5], ('R', 0.0, 0.0, 2.0));
}

#[test]
fn a_tool_below_the_retract_plane_goes_up_to_it_before_it_moves_across() {
    let trace = run("G90 F50\nG0 Z-4\nG81 X3 Y3 Z-2 R1\n");
    assert_eq!(
        path(&trace)[..3],
        [
            ('R', 0.0, 0.0, -4.0),
            ('R', 0.0, 0.0, 1.0),
            ('R', 3.0, 3.0, 1.0)
        ]
    );
}

#[test]
fn the_dwell_cycle_has_the_same_moves_as_the_plain_one() {
    let plain = run("G90 F50\nG0 Z5\nG81 X1 Y2 Z-1 R1\n");
    let dwell = run("G90 F50\nG0 Z5\nG82 X1 Y2 Z-1 R1 P0.5\n");
    assert_eq!(path(&plain), path(&dwell));
    assert!(dwell.diagnostics.is_empty());
}

#[test]
fn a_peck_cycle_goes_up_to_the_retract_plane_after_each_peck() {
    let trace = run("G90 F50\nG0 Z5\nG83 X5 Y5 Z-3 R2 Q1\n");
    assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
    let mut expected = vec![
        ('R', 0.0, 0.0, 5.0),
        ('R', 5.0, 5.0, 5.0),
        ('R', 5.0, 5.0, 2.0),
    ];
    // five pecks of one millimetre from R at 2 down to Z at -3, each followed by up to R and back to where it stopped
    for depth in [1.0, 0.0, -1.0, -2.0] {
        expected.push(('L', 5.0, 5.0, depth));
        expected.push(('R', 5.0, 5.0, 2.0));
        expected.push(('R', 5.0, 5.0, depth));
    }
    expected.push(('L', 5.0, 5.0, -3.0));
    expected.push(('R', 5.0, 5.0, 5.0));
    assert_eq!(path(&trace), expected);
}

#[test]
fn the_clearance_of_a_peck_cycle_stops_the_rapid_above_the_last_depth() {
    let program = parse("G90 F50\nG0 Z5\nG83 X5 Y5 Z-1 R1 Q1\n", Dialect::Grbl);
    let trace = interpret_with_cycles(
        &program,
        &InterpretOptions::default(),
        &CycleOptions {
            clearance_mm: 0.25,
            ..CycleOptions::default()
        },
    );
    let p = path(&trace);
    // R at 1, a peck to 0, up to 1, down to 0.25 above 0
    assert!(p.contains(&('R', 5.0, 5.0, 0.25)), "{p:?}");
}

#[test]
fn inches_and_the_stored_values_are_followed() {
    let trace = run("G20 G90 F10\nG0 Z1\nG81 X1 Y1 Z-0.1 R0.1\nX2\n");
    let last = trace.segments.last().unwrap();
    assert!((last.to.x - 50.8).abs() < 1e-9 && (last.to.y - 25.4).abs() < 1e-9);
    assert!(trace.segments.iter().any(|s| (s.to.z + 2.54).abs() < 1e-9));
}

#[test]
fn a_cycle_that_cannot_be_followed_moves_nothing_and_says_why() {
    // no retract plane
    let t = run("G90 F50\nG81 X1 Y1 Z-1\n");
    assert!(t.segments.is_empty());
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_MISSING]);
    // no depth
    let t = run("G90 F50\nG81 X1 Y1 R1\n");
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_MISSING]);
    // a depth that is not below the plane
    let t = run("G90 F50\nG81 X1 Y1 Z2 R1\n");
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_INVALID]);
    // no peck
    let t = run("G90 F50\nG83 X1 Y1 Z-2 R1\n");
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_MISSING]);
    // a peck that would take more than the limit
    let t = run("G90 F50\nG83 X1 Y1 Z-2000 R1 Q0.001\n");
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_INVALID]);
    // incremental distance
    let t = run("G91 F50\nG81 X1 Y1 Z-2 R1\n");
    assert!(t.segments.is_empty());
    assert_eq!(errors(&t), [codes::CYCLE_PARAMETER_INVALID]);
    // the cycles that are not followed stay unsupported
    let t = run("G90 F50\nG84 X1 Y1 Z-2 R1\n");
    assert_eq!(errors(&t), [codes::CANNED_CYCLE_UNSUPPORTED]);
    // cutter compensation is still not followed
    let t = run("G90 F50\nG41 X1 Y1\n");
    assert_eq!(errors(&t), [codes::CUTTER_COMPENSATION_UNSUPPORTED]);
}

#[test]
fn without_the_option_a_cycle_is_still_refused_as_before() {
    let program = parse("G90 F50\nG0 Z5\nG81 X1 Y1 Z-2 R1\n", Dialect::Grbl);
    let trace = interpret(&program);
    assert_eq!(errors(&trace), [codes::CANNED_CYCLE_UNSUPPORTED]);
    assert_eq!(trace.segments.len(), 1);
}

#[test]
fn a_motion_code_ends_the_cycle() {
    let trace = run("G90 F50\nG0 Z5\nG81 X1 Y1 Z-1 R1\nG1 X9 Y9\nX10\n");
    // after G1 the words are plain linear moves, not holes
    let p = path(&trace);
    assert_eq!(p[p.len() - 2], ('L', 9.0, 9.0, 5.0));
    assert_eq!(p[p.len() - 1], ('L', 10.0, 9.0, 5.0));
}

/// A line of three bytes under a `G83` stands for thousands of moves: the trace of all the cycles of a program is bounded.
#[test]
fn a_program_of_many_deep_pecks_cannot_make_an_endless_trace() {
    let mut text = String::from("G21 G90\nF100\nG83 X0 Y0 Z-999 R1 Q1\n");
    text.push_str(&"X1\n".repeat(2000));
    let program = parse(&text, Dialect::Grbl);
    let trace = interpret_with_cycles(
        &program,
        &InterpretOptions::default(),
        &CycleOptions::default(),
    );
    assert!(trace.segments.len() <= MAX_CYCLE_MOVES);
    assert!(trace.segments.len() > MAX_CYCLE_MOVES - 20_000);
    assert!(trace
        .diagnostics
        .iter()
        .any(|d| d.code == codes::PROGRAM_TOO_LONG));
}
