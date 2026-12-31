// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gerber/tests/differential_spec.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Synthetic outlines with the box that the format gives, read by this crate and by the Gerber reader of the Bungard formats of EH3D-COMMON (`gerber::outline`): both must give the
//! same box. Each file is a point where the two readers once disagreed or might.

use eh3d_bungard_formats::gerber;
use eh3d_parser_gerber::image::resolve;
use eh3d_parser_gerber::{codes, parse, Units};

/// The box of the image in millimetres; it includes the width of the thin aperture the files draw with.
fn ours(text: &str) -> [f64; 4] {
    let file = parse(text);
    let units = file.units.unwrap_or(Units::Millimetres);
    let image = resolve(&file);
    image.bounds(&file).expect(text).map(|v| units.to_mm(v))
}

fn theirs(text: &str) -> [f64; 4] {
    let b = gerber::outline(text, 64)
        .expect(text)
        .bounds_mm()
        .expect(text);
    [b.0, b.1, b.2, b.3]
}

#[test]
fn both_readers_give_the_box_of_the_format() {
    // a sibling from before these rules of its readers has 14 codes: there is nothing to compare yet
    if eh3d_bungard_formats::error::Code::ALL.len() < 15 {
        assert!(
            std::env::var_os("CI").is_none(),
            "EH3D-COMMON is older than this comparison, and in CI it is compared with its main branch"
        );
        eprintln!("EH3D-COMMON is older than this comparison: skipped");
        return;
    }
    let mm = "%FSLAX33Y33*%\n%MOMM*%\n%ADD10C,0.01*%\nD10*\nG01*\n";
    let square = "X10000Y0D01*\nX0Y10000D01*\nX-10000Y0D01*\nX0Y-10000D01*\nM02*";
    let cases: [(&str, String, [f64; 4]); 7] = [
        (
            "G71 instead of MOMM",
            "%FSLAX33Y33*%\nG71*\n%ADD10C,0.01*%\nD10*\nX0Y0D02*\nX10000Y10000D01*\nM02*".into(),
            [0.0, 0.0, 10.0, 10.0],
        ),
        (
            "G70 instead of MOIN",
            "%FSLAX24Y24*%\nG70*\n%ADD10C,0.0004*%\nD10*\nX0Y0D02*\nX10000Y10000D01*\nM02*".into(),
            [0.0, 0.0, 25.4, 25.4],
        ),
        (
            "increments of the format statement",
            format!(
                "{}X0Y0D02*\n{square}",
                mm.replace("FSLAX", "FSLIX")
            ),
            [0.0, 0.0, 10.0, 10.0],
        ),
        (
            "increments with G91",
            format!("{mm}X0Y0D02*\nG91*\n{square}"),
            [0.0, 0.0, 10.0, 10.0],
        ),
        (
            "a single quadrant arc",
            format!("{mm}G74*\nX10000Y0D02*\nG03*\nX0Y10000I10000J0D01*\nM02*"),
            [0.0, 0.0, 10.0, 10.0],
        ),
        (
            "a step and repeat",
            format!("{mm}%SRX3Y2I20.0J15.0*%\nX0Y0D02*\nX10000Y0D01*\nX10000Y5000D01*\n%SR*%\nM02*"),
            [0.0, 0.0, 50.0, 20.0],
        ),
        (
            "a block that is defined and never flashed",
            format!("{mm}%ABD12*%\nD10*\nX90000Y90000D02*\nX99000Y99000D01*\n%AB*%\nX0Y0D02*\nX10000Y10000D01*\nM02*"),
            [0.0, 0.0, 10.0, 10.0],
        ),
    ];
    for (name, text, wanted) in cases {
        for (who, found) in [("this reader", ours(&text)), ("Bungard", theirs(&text))] {
            for k in 0..4 {
                assert!(
                    (found[k] - wanted[k]).abs() < 0.05,
                    "{name}: {who} gives {found:?}, the format {wanted:?}"
                );
            }
        }
    }
}

#[test]
fn both_readers_reject_a_file_that_declares_no_unit() {
    let text = "%FSLAX33Y33*%\n%ADD10C,0.01*%\nD10*\nX0Y0D02*\nX10000Y10000D01*\nM02*";
    let file = parse(text);
    assert!(!file.is_clean());
    assert!(file
        .diagnostics
        .iter()
        .any(|d| d.code == codes::UNITS_UNDECLARED));
    // a sibling from before this rule has 15 codes: there is nothing to compare yet
    if eh3d_bungard_formats::error::Code::ALL.len() < 16 {
        assert!(
            std::env::var_os("CI").is_none(),
            "EH3D-COMMON is older than this comparison, and in CI it is compared with its main branch"
        );
        eprintln!("EH3D-COMMON is older than this comparison: skipped");
        return;
    }
    let told = gerber::outline(text, 64).unwrap_err();
    assert!(told.starts_with("EH3D-FORMATS-016"), "{told}");
}

#[test]
fn a_decimal_point_and_an_arc_without_a_centre_are_told() {
    let head = "%FSLAX33Y33*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\n";
    let file = parse(&format!("{head}X0Y0D02*\nX1.5Y0D01*\nX2.5Y0D01*\nM02*"));
    let told: Vec<_> = file
        .diagnostics
        .iter()
        .filter(|d| d.code == codes::COORDINATE_INVALID)
        .collect();
    assert_eq!(told.len(), 1, "{:?}", file.diagnostics);
    assert!(file.is_clean(), "a warning: the value is read as written");
    let arc = parse(&format!("{head}X0Y0D02*\nG03*\nX10000Y10000D01*\nM02*"));
    assert!(arc
        .diagnostics
        .iter()
        .any(|d| d.code == codes::ARC_CENTRE_MISSING));
    assert!(!arc.is_clean());
}
