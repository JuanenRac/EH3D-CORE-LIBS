// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-hpgl/tests/hpgl.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The plot reader: pens and paths, absolute and relative coordinates, arcs and circles, scaling, what it tells and what it refuses.

use eh3d_parser_common::{localize, Language};
use eh3d_parser_hpgl::{
    codes, parse, parse_bytes, parse_bytes_with, parse_with, InputLimits, ParseLimits, Severity,
    UNIT_MM,
};

fn kinds(text: &str) -> Vec<(usize, &'static str)> {
    parse(text)
        .diagnostics
        .iter()
        .map(|d| (d.line, d.code))
        .collect()
}

#[test]
fn a_plot_file_is_read_with_its_pens_and_paths() {
    let plot = parse("IN;SP1;PU0,0;PD400,0,400,800;SP2;PU40,40;PD80,80;PU;SP0;");
    assert_eq!(plot.paths.len(), 2);
    assert_eq!(plot.paths[0].pen, 1);
    assert_eq!(plot.paths[0].points, [(0, 0), (400, 0), (400, 800)]);
    assert_eq!(plot.paths[1].pen, 2);
    assert_eq!(plot.paths[1].points, [(40, 40), (80, 80)]);
    assert_eq!(plot.pens(), [1, 2]);
    assert!(plot.diagnostics.is_empty());
    // 800 units of 0.025 mm are 20 mm
    let (min_x, min_y, max_x, max_y) = plot.bounds_mm().unwrap();
    assert_eq!((min_x, min_y), (0.0, 0.0));
    assert!((max_x - 10.0).abs() < 1e-9 && (max_y - 20.0).abs() < 1e-9);
    assert!((plot.cut_length_mm() - (10.0 + 20.0 + 40.0 * UNIT_MM * 2f64.sqrt())).abs() < 1e-6);
}

#[test]
fn a_plot_written_back_is_read_back_the_same() {
    let plot = parse("IN;SP3;PU10,10;PD10,90,90,90,90,10,10,10;SP4;PU200,200;PD300,250;");
    assert_eq!(parse(&plot.to_hpgl()).paths, plot.paths);
}

#[test]
fn relative_coordinates_follow_the_pen() {
    let plot = parse("IN;PU100,100;PR;PD50,0,0,50;PA;PD0,0;");
    assert_eq!(
        plot.paths[0].points,
        [(100, 100), (150, 100), (150, 150), (0, 0)]
    );
    // `IN` puts the absolute mode back
    let again = parse("PR;PU5,5;IN;PU5,5;PD10,10;");
    assert_eq!(again.paths[0].points, [(5, 5), (10, 10)]);
}

#[test]
fn a_circle_is_cut_into_chords_and_leaves_the_pen_where_it_was() {
    let plot = parse("IN;SP1;PU100,100;CI50;PU200,200;PD300,300;");
    assert_eq!(plot.paths.len(), 2);
    // 72 chords make 73 points of a closed circle
    assert_eq!(plot.paths[0].points.len(), 73);
    assert_eq!(plot.paths[0].points[0], (150, 100));
    assert_eq!(
        plot.paths[0].points[0],
        *plot.paths[0].points.last().unwrap()
    );
    assert_eq!(plot.paths[1].points, [(200, 200), (300, 300)]);
    let coarse = parse_with("PU0,0;CI100;", 12, &ParseLimits::default());
    assert_eq!(coarse.paths[0].points.len(), 13);
}

#[test]
fn an_arc_goes_round_its_centre_the_way_it_is_asked() {
    // a quarter of a circle of radius 100 round the origin, from (100, 0) to (0, 100)
    let plot = parse("PU100,0;PD;AA0,0,90;");
    let last = *plot.paths[0].points.last().unwrap();
    assert_eq!(last, (0, 100));
    // the same arc with the centre as a distance from the pen
    let relative = parse("PU100,0;PD;AR-100,0,90;");
    assert_eq!(relative.paths[0].points.last(), Some(&(0, 100)));
    // pen up: the pen goes along the arc and draws nothing
    let up = parse("PU100,0;AA0,0,90;PD;PA50,50;");
    assert_eq!(up.paths[0].points, [(0, 100), (50, 50)]);
}

#[test]
fn user_units_are_laid_on_the_plotter_points() {
    // 0..10 in both axes laid on 0..400 plotter units
    let plot = parse("IP0,0,400,400;SC0,10,0,10;PU0,0;PD10,10;");
    assert_eq!(plot.paths[0].points, [(0, 0), (400, 400)]);
    assert!(plot.diagnostics.is_empty());
}

#[test]
fn what_is_dropped_or_not_followed_is_told_with_its_line() {
    assert_eq!(
        kinds("IN;\nPU0,0;\nPD10,x,20,30;\n"),
        [(3, codes::HPGL_NUMBER_INVALID)]
    );
    // the pair a coordinate lacks
    assert_eq!(
        kinds("PU0,0;\nPD10,10,20;"),
        [(2, codes::HPGL_COORDINATES_ODD)]
    );
    // a rotation changes the cut and is not followed; with no argument it only puts things back
    assert_eq!(kinds("IN;\nRO90;"), [(2, codes::HPGL_GEOMETRY_UNFOLLOWED)]);
    assert!(kinds("RO;IW;IR;CT;RO0;").is_empty());
    // a rectangle and a character
    assert_eq!(
        kinds("EA10,10;\nLBtext\u{3};"),
        [
            (1, codes::HPGL_GEOMETRY_UNFOLLOWED),
            (2, codes::HPGL_GEOMETRY_UNFOLLOWED)
        ]
    );
    // user units with nothing to lay them on, told once
    assert_eq!(
        kinds("SC0,10,0,10;\nPU1,1;\nPD2,2;"),
        [(2, codes::HPGL_SCALING_MISREAD)]
    );
    // a scaling that is not the usual four values
    assert_eq!(kinds("IP0,0,10;"), [(1, codes::HPGL_SCALING_MISREAD)]);
    assert_eq!(kinds("SC0,0,0,10;"), [(1, codes::HPGL_SCALING_MISREAD)]);
    // a pen that is only a line type or a speed draws nothing and is only counted
    let plot = parse("LT2;VS5;PU0,0;PD1,1;");
    assert_eq!(plot.ignored, 2);
    assert!(plot.diagnostics.is_empty());
}

#[test]
fn every_notice_has_its_eight_headlines() {
    for code in [
        codes::HPGL_NUMBER_INVALID,
        codes::HPGL_COORDINATES_ODD,
        codes::HPGL_GEOMETRY_UNFOLLOWED,
        codes::HPGL_SCALING_MISREAD,
    ] {
        let d = eh3d_parser_hpgl::Diagnostic::new(4, Severity::Warning, code, "x");
        for language in Language::ALL {
            let text = localize(&d, language);
            assert!(text.contains(code) && text.len() > code.len() + 8, "{text}");
        }
    }
}

#[test]
fn a_command_of_a_million_bad_fields_keeps_short_diagnostics() {
    let started = std::time::Instant::now();
    let text = format!("PU{};PU0,0;", "x,".repeat(500_000));
    let plot = parse(&text);
    assert!(started.elapsed().as_secs() < 20);
    let bytes: usize = plot.diagnostics.iter().map(|d| d.message.len()).sum();
    assert!(plot.diagnostics.len() <= 4097, "{}", plot.diagnostics.len());
    assert!(bytes < 1_000_000, "{bytes}");
    assert!(plot.diagnostics.iter().all(|d| d.message.len() < 200));
}

#[test]
fn a_plot_with_too_many_points_stops_at_the_limit() {
    let limits = ParseLimits {
        max_points: 10,
        ..ParseLimits::default()
    };
    let mut text = String::from("PU0,0;PD");
    for i in 0..50 {
        text.push_str(&format!("{i},{i},"));
        if i % 5 == 4 {
            text.push_str(";PD");
        }
    }
    let plot = parse_with(&text, 72, &limits);
    let points: usize = plot.paths.iter().map(|p| p.points.len()).sum();
    assert!(points <= 12, "{points}");
    assert!(plot
        .diagnostics
        .iter()
        .any(|d| d.code == codes::LIMIT_EXCEEDED && d.severity == Severity::Error));
}

#[test]
fn a_reading_that_takes_too_long_is_stopped() {
    let limits = ParseLimits {
        max_ms: 0,
        ..ParseLimits::default()
    };
    std::thread::sleep(std::time::Duration::from_millis(5));
    let text = "PU0,0;PD1,1;".repeat(200_000);
    let plot = parse_with(&text, 72, &limits);
    assert!(plot.paths.len() < 200_000);
    assert!(plot
        .diagnostics
        .iter()
        .any(|d| d.code == codes::LIMIT_EXCEEDED));
}

#[test]
fn bytes_are_read_as_utf8_or_latin1_and_a_big_input_is_refused() {
    let plot = parse_bytes(b"\xEF\xBB\xBFPU0,0;PD5,5;").unwrap();
    assert_eq!(plot.paths.len(), 1);
    let latin = parse_bytes(b"PU0,0;LB\xE9;PD5,5;").unwrap();
    assert_eq!(latin.diagnostics[0].code, codes::INPUT_NOT_UTF8);
    let small = InputLimits { max_bytes: 4 };
    assert!(parse_bytes_with(b"PU0,0;PD1,1;", 72, &ParseLimits::default(), &small).is_err());
}

#[test]
fn nothing_panics_on_odd_input() {
    for text in [
        "",
        ";;;",
        "P",
        "PU",
        "PD1e999,1e999;",
        "PA1e300,1e300;PD;PR1e300,1e300;",
        "AA1,1,1e308,0;",
        "CI1e308;",
        "SP-5;SP999;",
        "PD-2147483649,5;",
        "é;ÿPU1,1;",
        "PUnan,inf;",
    ] {
        let _ = parse(text);
    }
}

#[test]
fn a_command_written_over_several_lines_is_one_command() {
    let whole = parse("IN;SP1;PU0,0;PD100,0,100,100,0,100,0,0;PU;");
    assert_eq!(whole.paths[0].points.len(), 5);
    for end in ["\n", "\r\n", "\r", "\n\n  "] {
        let text = format!("IN;SP1;PU0,0;PD100,0,{end}100,100,0,100,{end}0,0;PU;");
        let split = parse(&text);
        assert_eq!(split.paths, whole.paths, "{text:?}");
        assert_eq!(split.ignored, 0, "{text:?}");
        assert!(split.diagnostics.is_empty(), "{:?}", split.diagnostics);
    }
    // the letters on one line and the numbers on the next, in each of the pen commands
    let plot = parse("PU\n10,10;PD\n20,10;PR\n0,10;PA\n10,20;");
    assert_eq!(
        plot.paths[0].points,
        [(10, 10), (20, 10), (20, 20), (10, 20)]
    );
    assert_eq!(plot.ignored, 0);
}

#[test]
fn a_command_at_the_start_of_a_line_ends_the_one_before() {
    let plot = parse("IN\nSP2\nPU0,0\n  PD10,0\r\n10,10\r\nPU\n");
    assert_eq!(plot.paths.len(), 1);
    assert_eq!(plot.paths[0].pen, 2);
    assert_eq!(plot.paths[0].points, [(0, 0), (10, 0), (10, 10)]);
    assert!(plot.diagnostics.is_empty(), "{:?}", plot.diagnostics);
    // the notices still count the lines
    assert_eq!(
        kinds("PU0,0;PD1,1,\n2,2;\n\nRO90;"),
        [(4, codes::HPGL_GEOMETRY_UNFOLLOWED)]
    );
}

#[test]
fn coordinates_with_no_command_are_told_as_an_error() {
    for text in ["PU0,0;PD1,1;\n2,2,3,3;", "PU0,0;PD1,1;\n5;"] {
        let plot = parse(text);
        assert_eq!(plot.ignored, 1, "{text:?}");
        assert_eq!(kinds(text), [(2, codes::HPGL_GEOMETRY_UNFOLLOWED)]);
        assert_eq!(plot.diagnostics[0].severity, Severity::Error);
    }
}
