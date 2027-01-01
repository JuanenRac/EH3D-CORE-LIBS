// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-writer-gerber/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Files that were once written wrong.

use eh3d_parser_gerber::{parse, Operation, Units};
use eh3d_writer_gerber::{write, GerberOptions};

#[test]
fn units_that_differ_from_those_of_the_file_are_refused() {
    let file = parse("%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n");
    let options = GerberOptions {
        units: Some(Units::Inches),
        ..Default::default()
    };
    assert!(write(&file, &options).is_err());
}

#[test]
fn an_arc_too_short_for_the_format_does_not_become_a_full_circle() {
    let mut file = parse("%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nG75*\nX10000000Y0D02*\nG03*\nX0Y10000000I-10000000J0D01*\nM02*\n");
    for command in &mut file.commands {
        if let Operation::Arc { from, to, .. } = &mut command.op {
            to.x = from.x;
            to.y = from.y + 1e-8;
        }
    }
    let back = parse(&write(&file, &GerberOptions::default()).unwrap().text);
    assert!(!back
        .commands
        .iter()
        .any(|c| matches!(c.op, Operation::Arc { .. })));
}
