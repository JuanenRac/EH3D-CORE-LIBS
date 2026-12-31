// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-excellon/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Drill files that were once read wrong.

use eh3d_parser_excellon::parse;

#[test]
fn a_route_opened_again_without_being_closed_keeps_its_first_points() {
    let file = parse(
        "M48\nMETRIC\nT1C2.0\n%\nT1\nG00X0Y0\nM15\nG01X1.0Y0.0\nM15\nG01X2.0Y0.0\nM16\nM30\n",
    );
    assert_eq!(file.routes.len(), 1, "{:?}", file.routes);
    assert_eq!(file.routes[0].points.len(), 3);
    assert!(!file.diagnostics.is_empty());
}
