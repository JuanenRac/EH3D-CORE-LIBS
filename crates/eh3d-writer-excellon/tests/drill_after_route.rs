// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-writer-excellon/tests/drill_after_route.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The holes written after a route are read back as holes with nothing supposed.

use eh3d_parser_excellon::parse;
use eh3d_writer_excellon::{write, ExcellonOptions};

#[test]
fn the_writer_returns_to_drill_mode_after_the_routes_of_a_tool() {
    let source = parse(
        "M48\nMETRIC\nT1C2.0\nT2C0.8\n%\nT1\nG00X0.0Y0.0\nM15\nG01X10.0Y0.0\nM16\nG05\nT2\nX1.0Y1.0\nM30\n",
    );
    let text = write(&source, &ExcellonOptions::default()).unwrap();
    assert!(text.contains("M16\nG05\n"), "{text}");
    let back = parse(&text);
    assert_eq!(back.assumptions().count(), 0, "{:?}", back.diagnostics);
    assert_eq!(back.drills.len(), 1);
    assert_eq!(back.routes.len(), 1);
}
