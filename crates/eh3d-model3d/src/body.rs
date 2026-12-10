// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/body.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! One solid as the STEP geometry gives it.

use crate::mesh::Mesh;
use crate::step_import::StepNames;

/// One solid read from a STEP file: its name, its surface in nanometres and what the file says of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Body {
    /// The name of the solid.
    pub name: String,
    /// The surface of the solid, in nanometres.
    pub mesh: Mesh,
    /// The names, colours and places that the file gives the solid.
    pub names: Option<StepNames>,
}
