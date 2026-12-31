// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-post/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Rules that were once accepted and lost a value.

use eh3d_post::PostRules;

#[test]
fn a_command_without_the_value_it_has_to_carry_is_refused() {
    let ok = "name = x\nmax_line_length = 80\n";
    for extra in [
        "spindle_cw = M3\n",
        "spindle_ccw = M4\n",
        "tool_change = M6\n",
    ] {
        assert!(
            PostRules::parse(&format!("{ok}{extra}")).is_err(),
            "{extra}"
        );
    }
}
