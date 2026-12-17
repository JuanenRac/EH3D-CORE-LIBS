// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/compensation.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Cutter radius compensation (`G41`, `G42`): each path of the centre of the tool is compared with the one worked out by hand for a known
//! program, and what cannot be followed gives no path at all.

use eh3d_parser_gcode::{
    codes, interpret, interpret_compensated, interpret_with, parse, Dialect, InterpretOptions,
    Motion, ToolTable, Trace,
};

/// The tool 1 of 1 mm of radius.
fn tools() -> ToolTable {
    let mut t = ToolTable::new();
    t.set_radius(1, 1.0);
    t
}

fn run(text: &str) -> Trace {
    let trace = interpret_compensated(
        &parse(text, Dialect::Grbl),
        &InterpretOptions::default(),
        &tools(),
    );
    trace.unwrap_or_else(|d| panic!("refused: {d:?}"))
}

/// The codes of the errors of a program that is refused.
fn refused(text: &str) -> Vec<&'static str> {
    match interpret_compensated(
        &parse(text, Dialect::Grbl),
        &InterpretOptions::default(),
        &tools(),
    ) {
        Ok(trace) => panic!("accepted: {text:?} {:?}", trace.segments),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

/// The trace as (kind, x, y of the end): R rapid, L line, W arc clockwise, C arc counter-clockwise.
fn assert_path(trace: &Trace, expected: &[(char, f64, f64)]) {
    let path: Vec<(char, f64, f64)> = trace
        .segments
        .iter()
        .map(|s| {
            let kind = match s.motion {
                Motion::Rapid => 'R',
                Motion::Linear => 'L',
                Motion::ArcCw { .. } => 'W',
                Motion::ArcCcw { .. } => 'C',
            };
            (kind, s.to.x, s.to.y)
        })
        .collect();
    assert_eq!(path.len(), expected.len(), "{path:?}");
    for (got, want) in path.iter().zip(expected) {
        assert!(
            got.0 == want.0 && (got.1 - want.1).abs() < 1e-9 && (got.2 - want.2).abs() < 1e-9,
            "{path:?}"
        );
    }
    // the path has no jumps
    for pair in trace.segments.windows(2) {
        assert!(
            (pair[0].to.x - pair[1].from.x).abs() < 1e-9
                && (pair[0].to.y - pair[1].from.y).abs() < 1e-9
                && (pair[0].to.z - pair[1].from.z).abs() < 1e-9,
            "{pair:?}"
        );
    }
}

#[test]
fn a_compensated_path_is_followed_outside_a_square_with_g42() {
    let trace = run("G21 G90 F100\nG0 X-5 Y0\nG42 D1 G1 X0 Y0\nX10\nY10\nX0\nY0\nG40 X-5\n");
    assert_path(
        &trace,
        &[
            ('R', -5.0, 0.0),
            // the lead-in ends beside the start of the first side
            ('L', 0.0, -1.0),
            ('L', 10.0, -1.0),
            ('C', 11.0, 0.0),
            ('L', 11.0, 10.0),
            ('C', 10.0, 11.0),
            ('L', 0.0, 11.0),
            ('C', -1.0, 10.0),
            ('L', -1.0, 0.0),
            ('L', -5.0, 0.0),
        ],
    );
    assert!(matches!(trace.segments[3].motion, Motion::ArcCcw { center } if center == (10.0, 0.0)));
}

#[test]
fn a_clockwise_square_with_g41_is_cut_outside_with_clockwise_corners() {
    let trace = run("G90 F100\nG0 X0 Y-5\nG41 D1 G1 X0 Y0\nY10\nX10\nY0\nX0\nG40 Y-5\n");
    assert_path(
        &trace,
        &[
            ('R', 0.0, -5.0),
            ('L', -1.0, 0.0),
            ('L', -1.0, 10.0),
            ('W', 0.0, 11.0),
            ('L', 10.0, 11.0),
            ('W', 11.0, 10.0),
            ('L', 11.0, 0.0),
            ('W', 10.0, -1.0),
            ('L', 0.0, -1.0),
            ('L', 0.0, -5.0),
        ],
    );
}

#[test]
fn inside_corners_are_cut_where_the_offsets_cross() {
    let trace = run("G90 F100\nG0 X5 Y5\nG41 D1 G1 X5 Y0\nX10\nY10\nX0\nY0\nX5\nG40 Y5\n");
    assert_path(
        &trace,
        &[
            ('R', 5.0, 5.0),
            ('L', 5.0, 1.0),
            ('L', 9.0, 1.0),
            ('L', 9.0, 9.0),
            ('L', 1.0, 9.0),
            ('L', 1.0, 1.0),
            ('L', 5.0, 1.0),
            ('L', 5.0, 5.0),
        ],
    );
    assert!((trace.cutting_length_mm - (4.0 + 4.0 + 8.0 + 8.0 + 8.0 + 4.0 + 4.0)).abs() < 1e-9);
}

#[test]
fn a_circle_shrinks_inside_and_grows_outside() {
    for (word, x) in [("G41", 4.0), ("G42", 6.0)] {
        let trace = run(&format!(
            "G90 F100\nG0 X0 Y0\n{word} D1 G1 X5 Y0\nG3 X5 Y0 I-5 J0\nG40 G1 X0 Y0\n"
        ));
        assert_path(
            &trace,
            &[
                ('R', 0.0, 0.0),
                ('L', x, 0.0),
                ('C', x, 0.0),
                ('L', 0.0, 0.0),
            ],
        );
        assert!((trace.max.y - x).abs() < 1e-9 && (trace.min.x + x).abs() < 1e-9);
    }
}

#[test]
fn a_tangent_line_and_arc_need_no_corner() {
    let trace = run("G90 F100\nG0 X0 Y5\nG41 D1 G1 X0 Y0\nX10\nG3 X10 Y10 I0 J5\nG1 X0\nG40 Y5\n");
    assert_path(
        &trace,
        &[
            ('R', 0.0, 5.0),
            ('L', 0.0, 1.0),
            ('L', 10.0, 1.0),
            ('C', 10.0, 9.0),
            ('L', 0.0, 9.0),
            ('L', 0.0, 5.0),
        ],
    );
}

#[test]
fn an_inside_corner_between_a_line_and_an_arc_is_cut_where_they_cross() {
    let trace = run("G90 F100\nG0 X0 Y5\nG41 D1 G1 X0 Y0\nX10\nG3 X0 Y10 I-10 J0\nG40 G1 Y5\n");
    assert_path(
        &trace,
        &[
            ('R', 0.0, 5.0),
            ('L', 0.0, 1.0),
            // the line y = 1 meets the circle of radius 9
            ('L', 80.0_f64.sqrt(), 1.0),
            ('C', 0.0, 9.0),
            ('L', 0.0, 5.0),
        ],
    );
}

#[test]
fn an_inside_corner_between_two_arcs_is_cut_where_they_cross() {
    let trace = run(
        "G90 F100\nG0 X0 Y0\nG41 D1 G1 X0 Y-4\nG3 X0 Y4 I-3 J4\nG3 X0 Y-4 I3 J-4\nG40 G1 X0 Y0\n",
    );
    assert_path(
        &trace,
        &[
            ('R', 0.0, 0.0),
            ('L', -0.6, -3.2),
            ('C', 0.0, 7.0_f64.sqrt()),
            ('C', 0.6, -3.2),
            ('L', 0.0, 0.0),
        ],
    );
}

#[test]
fn moves_along_z_are_made_where_the_tool_is() {
    let trace =
        run("G90 F100\nG0 X-5 Y0 Z5\nG42 D1 G1 X0 Y0\nZ-1\nX10\nG0 Z5\nG40 G1 X15\nG0 X0\n");
    assert_path(
        &trace,
        &[
            ('R', -5.0, 0.0),
            ('L', 0.0, -1.0),
            ('L', 0.0, -1.0),
            ('L', 10.0, -1.0),
            ('R', 10.0, -1.0),
            ('L', 15.0, 0.0),
            ('R', 0.0, 0.0),
        ],
    );
    let z: Vec<f64> = trace.segments.iter().map(|s| s.to.z).collect();
    assert_eq!(z, [5.0, 5.0, -1.0, -1.0, 5.0, 5.0, 5.0]);
}

#[test]
fn the_radius_is_in_millimetres_whatever_the_units_of_the_program() {
    let trace = run("G20 G90 F10\nG0 X-1 Y0\nG42 D1 G1 X0 Y0\nX1\nG40 X2\n");
    assert!((trace.segments[2].to.x - 25.4).abs() < 1e-9);
    assert!((trace.segments[2].to.y + 1.0).abs() < 1e-9);
}

#[test]
fn without_a_tool_of_the_table_the_program_is_refused() {
    for line in [
        "G41 G1 X0",
        "G41 D2 G1 X0",
        "G42 D1.5 G1 X0",
        "G41 D-1 G1 X0",
    ] {
        let codes_found = refused(&format!("G90 F100\nG0 X-5\n{line}\nX10\nG40 X15\n"));
        assert!(
            codes_found.contains(&codes::CUTTER_COMPENSATION_TOOL),
            "{line}: {codes_found:?}"
        );
    }
    let mut table = ToolTable::new();
    table.set_diameter(3, 6.0);
    assert_eq!(table.radius(3), Some(3.0));
    table.set_radius(3, 0.0);
    assert_eq!(table.radius(3), None);
    table.set_radius(3, f64::NAN);
    assert_eq!(table.radius(3), None);
}

#[test]
fn a_path_that_cannot_be_followed_gives_no_path() {
    let lead = "G90 F100\nG0 X0 Y5\n";
    for body in [
        // no G40, and a G40 with nothing compensated
        "G41 D1 G1 X0 Y0\nX10\n",
        "G41 D1 G1 X0 Y0\nG40 X10\n",
        "G41 D1 G40 G1 X0 Y0\n",
        // the compensation given twice
        "G41 D1 G1 X0 Y0\nX10\nG41 D1 Y10\nG40 X0\n",
        "G41 D1 G1 X0 Y0\nX10\nG42 D1 Y10\nG40 X0\n",
        // a lead-in or a lead-out that is an arc or is shorter than the radius
        "G41 D1 G2 X5 Y0 R10\nG1 X10\nG40 Y10\n",
        "G41 D1 G1 X0 Y4.5\nX10\nG40 Y10\n",
        "G41 D1 G1 X0 Y0\nX10\nG40 Y0.5\n",
        // a square too small for the tool inside, and a path that turns back
        "G41 D1 G1 X0 Y0\nX1.5\nY1.5\nX0\nY0\nG40 Y5\n",
        "G41 D1 G1 X0 Y0\nX10\nX5\nG40 Y5\n",
        // what shifts the positions or changes the tool while the compensation is in force
        "G41 D1 G1 X0 Y0\nX10\nG92 X0\nG40 Y5\n",
        "G41 D1 G1 X0 Y0\nX10\nG55\nG40 Y5\n",
        "G41 D1 G1 X0 Y0\nX10\nM6\nG40 Y5\n",
        "G41 D1 G1 X0 Y0\nX10\nD1 Y10\nG40 X0\n",
        "G41 D1 G1 X0 Y0\nX10\nG18\nG40 Y5\n",
        // an untracked height before it
        "G43 H1\nG41 D1 G1 X0 Y0\nX10\nG40 Y5\n",
    ] {
        let found = refused(&format!("{lead}{body}"));
        assert!(!found.is_empty(), "{body:?}");
    }
    // a circle that the tool does not fit in
    let mut big = ToolTable::new();
    big.set_radius(1, 5.0);
    let program = parse(
        "G90 F100\nG0 X-9 Y0\nG41 D1 G1 X5 Y0\nG3 X5 Y0 I-5 J0\nG40 G1 X-9 Y0\n",
        Dialect::Grbl,
    );
    let refusal = interpret_compensated(&program, &InterpretOptions::default(), &big);
    assert!(refusal.is_err_and(|d| d
        .iter()
        .any(|d| d.code == codes::CUTTER_COMPENSATION_INVALID)));
}

#[test]
fn a_program_without_compensation_is_read_as_before() {
    let text = "G90 F100\nG0 X5\nG40\nG1 Y5\nG2 X5 Y-5 I0 J-5\nG92 X0\nG1 X1\n";
    let program = parse(text, Dialect::Grbl);
    let plain = interpret_with(&program, &InterpretOptions::default());
    let same = interpret_compensated(&program, &InterpretOptions::default(), &tools());
    assert_eq!(same, Ok(plain));
    // and the reading without a table still refuses the compensation
    let old = interpret(&parse("G41 D1 G1 X5 F10\n", Dialect::Grbl));
    assert!(old.segments.is_empty());
    assert_eq!(
        old.diagnostics[0].code,
        codes::CUTTER_COMPENSATION_UNSUPPORTED
    );
}
