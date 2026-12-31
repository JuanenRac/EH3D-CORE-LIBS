// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-writer-excellon/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Files that were once written wrong.

use eh3d_parser_excellon::{parse, Units};
use eh3d_writer_excellon::{write, ExcellonOptions};

#[test]
fn units_that_differ_from_those_of_the_file_are_refused() {
    let file = parse("M48\nINCH,LZ\nT01C0.0315\n%\nT01\nX0.5Y0.25\nM30\n");
    let options = ExcellonOptions {
        units: Some(Units::Millimetres),
        ..Default::default()
    };
    assert!(write(&file, &options).is_err());
}
