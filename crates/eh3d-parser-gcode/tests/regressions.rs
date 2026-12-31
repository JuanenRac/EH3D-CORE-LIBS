// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! States of a program that were once forgotten.

use eh3d_parser_gcode::modal::ModalState;
use eh3d_parser_gcode::{parse, Dialect};

fn state_of(text: &str) -> ModalState {
    let mut state = ModalState::default();
    for block in &parse(text, Dialect::Grbl).blocks {
        state.apply_block(block);
    }
    state
}

#[test]
fn a_moved_origin_a_length_offset_and_inverse_time_feed_are_part_of_the_state() {
    assert_ne!(state_of("G92 X10"), ModalState::default());
    assert_ne!(state_of("G43 H1"), ModalState::default());
    assert_eq!(state_of("G92 X10\nG92.1"), ModalState::default());
    assert_eq!(state_of("G43 H1\nG49"), ModalState::default());
    assert!(state_of("G93")
        .restore_lines(false)
        .iter()
        .any(|line| line.contains("G93")));
}
