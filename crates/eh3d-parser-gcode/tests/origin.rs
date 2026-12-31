// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/origin.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The readers that do not follow the coordinate offsets say that a program changes its origin.

use eh3d_parser_gcode::{
    interpret, interpret_compensated, interpret_coordinates, interpret_with_cycles,
    interpret_with_more_cycles, parse, CoordinateOptions, CycleOptions, Dialect, InterpretOptions,
    MoreCycles, Severity, ToolTable, Trace,
};

const CODE: &str = "origin-changed";

fn walk(text: &str) -> Trace {
    interpret(&parse(text, Dialect::Grbl))
}

/// The line and severity of every notice of a change of origin.
fn told(t: &Trace) -> Vec<(usize, Severity)> {
    t.diagnostics
        .iter()
        .filter(|d| d.code == CODE)
        .map(|d| (d.line, d.severity))
        .collect()
}

#[test]
fn another_work_system_is_never_clean() {
    for word in ["G55", "G56", "G57", "G58", "G59", "G92.1", "G92.2"] {
        for dialect in [Dialect::Grbl, Dialect::Marlin, Dialect::PlanetCnc] {
            let t = interpret(&parse(&format!("G21 G90\n{word}\nG0 X1\nM2\n"), dialect));
            assert_eq!(told(&t), vec![(2, Severity::Warning)], "{word} {dialect:?}");
            let message = &t.diagnostics[0].message;
            assert!(message.contains(word), "{word}: {message}");
        }
    }
}

#[test]
fn the_first_work_system_stays_clean() {
    let t = walk("G21 G90 G54\nG0 X1\nG54\nG1 X2 F100\nM2\n");
    assert!(t.diagnostics.is_empty(), "{:?}", t.diagnostics);
}

#[test]
fn each_code_is_told_once_at_its_first_line() {
    let text = "G55 G0 X1\nG55 X2\nG92.1\nG55 X3\nG92.1\nG56 X4\n";
    let t = walk(text);
    let lines: Vec<usize> = told(&t).into_iter().map(|(line, _)| line).collect();
    assert_eq!(lines, vec![1, 3, 6]);
    assert_eq!(t.diagnostics.len(), 3);
    // the moves are read as before
    assert_eq!(t.segments.len(), 4);
}

#[test]
fn nothing_is_told_of_what_comes_after_the_end() {
    assert!(told(&walk("G0 X1\nM2\nG55\n")).is_empty());
}

#[test]
fn the_canned_cycle_readers_tell_it_too() {
    let program = parse("G55\nG0 Z5\nG81 X1 Y1 Z-1 R1 F100\nG80\n", Dialect::Grbl);
    let options = InterpretOptions::default();
    let cycles = CycleOptions::default();
    let t = interpret_with_cycles(&program, &options, &cycles);
    assert_eq!(told(&t), vec![(1, Severity::Warning)]);
    let t = interpret_with_more_cycles(&program, &options, &cycles, &MoreCycles::default());
    assert_eq!(told(&t), vec![(1, Severity::Warning)]);
}

#[test]
fn an_origin_selected_before_the_compensation_does_not_refuse_the_path() {
    let mut tools = ToolTable::new();
    tools.set_radius(1, 1.0);
    let options = InterpretOptions::default();
    for text in [
        "G55\nG0 X0 Y0\nG41 D1 G1 X5 Y5 F100\nX20\nG40 X25 Y0\n",
        "G55\nG0 X1\n",
    ] {
        let t = interpret_compensated(&parse(text, Dialect::Grbl), &options, &tools)
            .unwrap_or_else(|d| panic!("{text}: {d:?}"));
        assert_eq!(told(&t), vec![(1, Severity::Warning)], "{text}");
    }
}

#[test]
fn the_reader_that_follows_the_offsets_has_nothing_to_tell() {
    let program = parse("G55\nG0 X1\nG92 X0\nG92.2\nG92.3\nG92.1\n", Dialect::Grbl);
    let t = interpret_coordinates(
        &program,
        &InterpretOptions::default(),
        &CoordinateOptions::default(),
    );
    assert!(t.trace.diagnostics.is_empty(), "{:?}", t.trace.diagnostics);
}
