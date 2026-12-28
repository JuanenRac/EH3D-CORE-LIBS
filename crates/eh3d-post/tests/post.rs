// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-post/tests/post.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The GRBL rules compared with a program written by hand, what is read back by the G-code reader, and what is refused.

use eh3d_parser_gcode::{interpret, parse, Dialect};
use eh3d_post::{codes, post, v_bit_width, Op, Point, PostRules, Toolpath, GRBL_RULES};

fn at(x: f64, y: f64, z: f64) -> Point {
    Point { x, y, z }
}

fn path(ops: Vec<Op>) -> Toolpath {
    Toolpath {
        start: at(0.0, 0.0, 0.0),
        ops,
    }
}

/// A square corner with a round one, the spindle and a wait.
fn sample() -> Toolpath {
    path(vec![
        Op::Comment("outline (test)! one".to_string()),
        Op::SpindleOn {
            speed: 12000.0,
            ccw: false,
        },
        Op::Dwell { seconds: 1.5 },
        Op::Rapid {
            to: at(0.0, 0.0, 5.0),
        },
        Op::Line {
            to: at(0.0, 0.0, -0.1),
            feed: 60.0,
        },
        Op::Line {
            to: at(10.0, 0.0, -0.1),
            feed: 300.0,
        },
        Op::Arc {
            to: at(10.0, 10.0, -0.1),
            center: (10.0, 5.0),
            clockwise: false,
            feed: 300.0,
        },
        Op::Rapid {
            to: at(10.0, 10.0, 5.0),
        },
        Op::SpindleOff,
    ])
}

#[test]
fn a_toolpath_is_written_for_grbl_as_the_program_written_by_hand() {
    let text = post(&sample(), &PostRules::grbl()).expect("written");
    assert_eq!(
        text,
        "G21 G90 G17 G94\n\
         ; outline _test__ one\n\
         M3 S12000\n\
         G4 P1.5\n\
         G0 X0 Y0 Z5\n\
         G1 X0 Y0 Z-0.1 F60\n\
         G1 X10 Y0 Z-0.1 F300\n\
         G3 X10 Y10 Z-0.1 I0 J5 F300\n\
         G0 X10 Y10 Z5\n\
         M5\n\
         M5\n\
         M2\n"
    );
    // the reader of the suite runs it the same way: the arc ends where the toolpath says, half a circle of radius 5
    let program = parse(&text, Dialect::Grbl);
    let trace = interpret(&program);
    assert!(trace.diagnostics.is_empty(), "{:?}", trace.diagnostics);
    assert!(trace.ended);
    assert!((trace.max.x - 15.0).abs() < 1e-9 && (trace.max.y - 10.0).abs() < 1e-9);
    let cut = 5.1 + 10.0 + 5.0 * std::f64::consts::PI;
    assert!((trace.cutting_length_mm - cut).abs() < 1e-9);
}

#[test]
fn arcs_can_be_cut_into_lines_within_the_tolerance() {
    let rules = PostRules::parse(&GRBL_RULES.replace("arcs = ij", "arcs = lines")).expect("rules");
    let text = post(&sample(), &rules).expect("written");
    assert!(!text.contains("G3"));
    let trace = interpret(&parse(&text, Dialect::Grbl));
    let mut on_arc = 0;
    for s in trace
        .segments
        .iter()
        .filter(|s| s.from.x >= 10.0 && s.to.x > 10.0)
    {
        // the middle of each chord is within the tolerance (and the rounding of three decimals) of the circle
        let (x, y) = ((s.from.x + s.to.x) / 2.0, (s.from.y + s.to.y) / 2.0);
        assert!((5.0 - (x - 10.0).hypot(y - 5.0)).abs() < 0.0035, "{s:?}");
        on_arc += 1;
    }
    assert!(on_arc > 20, "{on_arc}");
}

#[test]
fn an_arc_too_short_to_be_written_is_a_line_and_never_a_whole_circle() {
    let short = path(vec![Op::Arc {
        to: at(0.0001, 0.0, 0.0),
        center: (0.0, 5.0),
        clockwise: false,
        feed: 100.0,
    }]);
    let text = post(&short, &PostRules::grbl()).expect("written");
    assert!(
        text.contains("G1 X0 Y0 Z0 F100") && !text.contains("G3"),
        "{text}"
    );
    // the same ends the other way round are almost a whole circle: refused
    let long = path(vec![Op::Arc {
        to: at(0.0001, 0.0, 0.0),
        center: (0.0, 5.0),
        clockwise: true,
        feed: 100.0,
    }]);
    let why = post(&long, &PostRules::grbl()).expect_err("refused");
    assert_eq!(why.code, codes::POST_ARC_INVALID);
    // a whole circle stays one
    let whole = path(vec![Op::Arc {
        to: at(0.0, 0.0, 0.0),
        center: (0.0, 5.0),
        clockwise: false,
        feed: 100.0,
    }]);
    let text = post(&whole, &PostRules::grbl()).expect("written");
    assert!(text.contains("G3 X0 Y0 Z0 I0 J5 F100"), "{text}");
}

#[test]
fn what_cannot_be_written_refuses_the_program() {
    let grbl = PostRules::grbl();
    let line = |to, feed| Op::Line { to, feed };
    for (op, code) in [
        (Op::ToolChange { number: 2 }, codes::POST_RULE_MISSING),
        (
            line(at(f64::NAN, 0.0, 0.0), 100.0),
            codes::POST_VALUE_INVALID,
        ),
        (line(at(1.0, 0.0, 0.0), 0.0), codes::POST_VALUE_INVALID),
        (line(at(1.0, 0.0, 0.0), 0.0001), codes::POST_VALUE_INVALID),
        (Op::Dwell { seconds: -1.0 }, codes::POST_VALUE_INVALID),
        (
            Op::Arc {
                to: at(3.0, 0.0, 0.0),
                center: (1.0, 0.0),
                clockwise: true,
                feed: 100.0,
            },
            codes::POST_ARC_INVALID,
        ),
        (line(at(1e30, 1e30, 1e30), 100.0), codes::POST_LINE_TOO_LONG),
    ] {
        let why = post(&path(vec![op.clone()]), &grbl).expect_err("refused");
        assert_eq!((why.code, why.at), (code, Some(0)), "{op:?}");
    }
}

#[test]
fn rules_that_are_not_understood_are_refused_with_their_line() {
    let ok = "name = x\nmax_line_length = 80\n";
    assert!(PostRules::parse(ok).is_ok());
    for (extra, line) in [
        ("colour = red\n", Some(3)),
        ("name = y\n", Some(3)),
        ("arcs = radius\n", Some(3)),
        ("spindle_off = M5 S{speed}\n", Some(3)),
        ("tool_change = T{number} M6\n", Some(3)),
        ("arc_tolerance_mm = 0\n", Some(3)),
        ("just a line\n", Some(3)),
        ("preamble = G21\u{1}\n", Some(3)),
    ] {
        let why = PostRules::parse(&format!("{ok}{extra}")).expect_err(extra);
        assert_eq!(
            (why.code, why.at),
            (codes::POST_RULES_INVALID, line),
            "{extra}"
        );
    }
    assert!(PostRules::parse("name = x\n").is_err());
    let with_change = format!("{ok}tool_change = T{{tool}} M6\n");
    let rules = PostRules::parse(&with_change).expect("rules");
    let text = post(&path(vec![Op::ToolChange { number: 7 }]), &rules).expect("written");
    assert_eq!(text, "T7 M6\n");
}

#[test]
fn the_width_of_a_v_bit_grows_with_the_depth() {
    let width = v_bit_width(0.1, 90.0, -0.2).expect("width");
    assert!((width - 0.5).abs() < 1e-12);
    assert_eq!(v_bit_width(0.1, 0.0, 0.2), None);
    assert_eq!(v_bit_width(0.1, 180.0, 0.2), None);
    assert_eq!(v_bit_width(-0.1, 30.0, 0.2), None);
    assert_eq!(v_bit_width(0.1, 30.0, f64::NAN), None);
}

#[test]
fn the_programs_for_linuxcnc_and_marlin_are_read_back() {
    for (rules, dialect) in [
        (PostRules::linuxcnc(), Dialect::PlanetCnc),
        (PostRules::marlin(), Dialect::Marlin),
    ] {
        let text = post(&sample(), &rules).expect("written");
        let trace = interpret(&parse(&text, dialect));
        assert!(
            trace.diagnostics.is_empty(),
            "{}: {:?}\n{text}",
            rules.name,
            trace.diagnostics
        );
        assert!((trace.max.x - 15.0).abs() < 0.0035, "{}", rules.name);
        let cut = 5.1 + 10.0 + 5.0 * std::f64::consts::PI;
        assert!(
            (trace.cutting_length_mm - cut).abs() < 0.01,
            "{}",
            rules.name
        );
    }
    let marlin = post(&sample(), &PostRules::marlin()).expect("written");
    assert!(marlin.contains("G4 P1500\n") && !marlin.contains("G3 "));
    let change = path(vec![Op::ToolChange { number: 3 }]);
    assert!(post(&change, &PostRules::linuxcnc())
        .expect("written")
        .contains("T3 M6\n"));
    assert_eq!(
        post(&change, &PostRules::marlin()).unwrap_err().code,
        codes::POST_RULE_MISSING
    );
}
