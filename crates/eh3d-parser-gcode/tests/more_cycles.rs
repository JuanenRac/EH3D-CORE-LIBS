// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/more_cycles.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The canned cycles `G73`, `G84`, `G85`, `G86` and `G89` that only `interpret_with_more_cycles` follows, each trace compared with the one
//! worked out by hand, that the other ways of walking a program read them as before, and the bare `I` of the inline laser mode of Marlin.

use eh3d_parser_gcode::{
    codes, interpret, interpret_with_cycles, interpret_with_more_cycles, parse, CycleOptions,
    Dialect, InterpretOptions, MoreCycles, Motion, Severity, Trace,
};

fn run_with(text: &str, chip_break_mm: f64) -> Trace {
    interpret_with_more_cycles(
        &parse(text, Dialect::Grbl),
        &InterpretOptions::default(),
        &CycleOptions::default(),
        &MoreCycles { chip_break_mm },
    )
}

fn run(text: &str) -> Trace {
    run_with(text, 0.5)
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
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code)
        .collect()
}

#[test]
fn g73_breaks_the_chip_with_a_short_retract_and_goes_on() {
    let trace = run("G21 G90 F100\nG0 Z5\nG99 G73 X10 Y0 Z-3 R1 Q2\n");
    assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
    assert_eq!(
        path(&trace),
        [
            ('R', 0.0, 0.0, 5.0),
            ('R', 10.0, 0.0, 5.0),
            ('R', 10.0, 0.0, 1.0),
            ('L', 10.0, 0.0, -1.0),
            ('R', 10.0, 0.0, -0.5),
            ('L', 10.0, 0.0, -3.0),
            ('R', 10.0, 0.0, 1.0),
        ]
    );
    let none = run_with("G90 F100\nG0 Z5\nG99 G73 X10 Y0 Z-3 R1 Q2\n", 0.0);
    assert_eq!(path(&none).len(), 6);
    assert_eq!(
        errors(&run("G90 F1\nG73 X1 Z-1 R1\n")),
        [codes::CYCLE_PARAMETER_MISSING]
    );
}

#[test]
fn g84_g85_and_g89_come_out_at_the_feed_and_then_go_up() {
    for code in ["G84", "G85", "G89"] {
        let trace = run(&format!("G90 F100\nM3 S500\nG0 Z5\n{code} X2 Y3 Z-4 R1\n"));
        assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
        assert_eq!(
            path(&trace),
            [
                ('R', 0.0, 0.0, 5.0),
                ('R', 2.0, 3.0, 5.0),
                ('R', 2.0, 3.0, 1.0),
                ('L', 2.0, 3.0, -4.0),
                ('L', 2.0, 3.0, 1.0),
                ('R', 2.0, 3.0, 5.0),
            ],
            "{code}"
        );
    }
}

#[test]
fn g86_comes_out_with_the_spindle_stopped_and_it_turns_again_afterwards() {
    let trace = run("G90 F100\nM3 S500\nG0 Z5\nG86 X2 Y3 Z-4 R1\nG0 X0\n");
    assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
    let on: Vec<bool> = trace.segments.iter().map(|s| s.spindle_on).collect();
    assert_eq!(on, [true, true, true, true, false, true]);
    assert_eq!(path(&trace)[4], ('R', 2.0, 3.0, 5.0));
}

#[test]
fn a_cycle_that_is_not_followed_ends_the_one_in_force_and_moves_nothing() {
    for code in ["G87", "G88"] {
        let trace = run(&format!("G90 F100\nG85 X1 Z-1 R1\n{code} X2 Z-1 R1\nX8\n"));
        assert_eq!(
            errors(&trace),
            [codes::CANNED_CYCLE_UNSUPPORTED, codes::UNKNOWN_WORD]
        );
        assert!(trace.segments.iter().all(|s| s.to.x <= 1.0), "{code}");
    }
}

#[test]
fn the_other_ways_of_walking_a_program_read_these_cycles_as_before() {
    for code in ["G73", "G84", "G85", "G86", "G89"] {
        let program = parse(&format!("G90 F100\n{code} X1 Z-1 R1 Q1\n"), Dialect::Grbl);
        let plain = interpret(&program);
        let drilling = interpret_with_cycles(
            &program,
            &InterpretOptions::default(),
            &CycleOptions::default(),
        );
        for trace in [plain, drilling] {
            assert!(trace.segments.is_empty(), "{code}");
            assert!(!errors(&trace).is_empty(), "{code}");
        }
    }
}

#[test]
fn the_inline_mode_of_marlin_is_an_i_with_no_number() {
    for text in ["M3 I S0", "M4 I", "M5 I", "M3I S0"] {
        let program = parse(text, Dialect::Marlin);
        assert!(program.is_clean(), "{text}: {:?}", program.diagnostics);
        assert!(program.blocks[0].get('I').is_none(), "{text}");
        assert!(interpret(&program).diagnostics.is_empty(), "{text}");
    }
    // anywhere else an I with no number is still an error
    for (text, dialect) in [
        ("M3 I S0", Dialect::Grbl),
        ("M3 I S0", Dialect::PlanetCnc),
        ("G2 X1 I J1", Dialect::Marlin),
        ("M106 I", Dialect::Marlin),
        ("I M3", Dialect::Marlin),
        ("M3 J", Dialect::Marlin),
    ] {
        let program = parse(text, dialect);
        assert!(
            program
                .diagnostics
                .iter()
                .any(|d| d.code == codes::WORD_NUMBER_INVALID),
            "{text} {dialect:?}"
        );
    }
}
