// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gerber/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Gerber files that were once read wrong.

use eh3d_parser_gerber::arc::arc_geometry;
use eh3d_parser_gerber::attributes::ObjectAttribute;
use eh3d_parser_gerber::{codes, parse, Attribute, Operation, Point, QuadrantMode, Severity};

const HEAD: &str = "%FSLAX24Y24*%\n%MOMM*%\n";

fn has(text: &str, code: &str, severity: Severity) -> bool {
    parse(text)
        .diagnostics
        .iter()
        .any(|d| d.code == code && d.severity == severity)
}

#[test]
fn a_quarter_circle_with_rounded_coordinates_is_found() {
    let round = |v: f64| (v * 1e4).round() / 1e4;
    let mut state = 0x5EED_u64;
    let mut unit = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..1000 {
        let radius = 0.5 + unit() * 19.5;
        let start = unit() * std::f64::consts::TAU;
        let end = start + std::f64::consts::FRAC_PI_2;
        let from = Point {
            x: round(radius * start.cos()),
            y: round(radius * start.sin()),
        };
        let to = Point {
            x: round(radius * end.cos()),
            y: round(radius * end.sin()),
        };
        let offset = (round(from.x.abs()), round(from.y.abs()));
        let arc = arc_geometry(from, to, offset, false, QuadrantMode::Single)
            .unwrap_or_else(|| panic!("radius {radius} from {start}"));
        assert!(
            (arc.sweep.abs() - std::f64::consts::FRAC_PI_2).abs() < 0.01
                && arc.center.x.abs() < 0.001
                && arc.center.y.abs() < 0.001
        );
    }
}

#[test]
fn a_definition_that_changes_under_its_use_is_an_error() {
    let aperture = format!("{HEAD}%ADD10C,0.5*%\nD10*\nX0Y0D03*\n%ADD10C,0.8*%\nM02*\n");
    assert!(has(&aperture, codes::APERTURE_REDEFINED, Severity::Error));
    let shape =
        format!("{HEAD}%AMA*1,1,1.0,0,0*%\n%ADD10A*%\n%AMA*1,1,2.0,0,0*%\nD10*\nX0Y0D03*\nM02*\n");
    assert!(has(&shape, codes::APERTURE_REDEFINED, Severity::Error));
}

#[test]
fn a_comment_written_with_a_short_code_or_a_line_number_draws_nothing() {
    for comment in ["G4 PAD D03*", "N10G04 D03*"] {
        let text = format!("{HEAD}%ADD10C,0.5*%\nD10*\nX0Y0D02*\n{comment}\nM02*\n");
        let flashes = parse(&text)
            .commands
            .iter()
            .filter(|c| matches!(c.op, Operation::Flash { .. }))
            .count();
        assert_eq!(flashes, 0, "{comment}");
    }
}

#[test]
fn a_multi_quadrant_arc_whose_radii_differ_is_told() {
    let text = format!(
        "{HEAD}%ADD10C,0.5*%\nD10*\nG75*\nX100000Y0D02*\nG03*\nX0Y200000I-100000J0D01*\nM02*\n"
    );
    assert!(has(&text, codes::ARC_RADIUS_MISMATCH, Severity::Warning));
}

#[test]
fn a_rotation_or_height_that_is_not_finite_stays_as_written() {
    for (name, value) in [(".CRot", "nan"), (".CHgt", "inf")] {
        let read = ObjectAttribute::parse(&Attribute {
            kind: "TO".into(),
            name: name.into(),
            values: vec![value.into()],
        });
        assert!(
            matches!(read, ObjectAttribute::Other { .. }),
            "{name}: {read:?}"
        );
    }
}
