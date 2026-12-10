// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/error.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The refusals of the STEP geometry, as the code under `step_import` words them.

use std::fmt;

/// Why the STEP geometry refused something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CadError {
    /// The side of the material of a whole round solid is not known or is the wrong one.
    StepSide(String),
    /// A round face that is not read as a whole.
    StepRound(String),
    /// A B-spline that is not valid.
    StepSpline(String),
    /// A B-spline that goes over a limit.
    StepSplineLimit(String),
    /// An outline that cannot be cut into triangles.
    MeshShape(String),
    /// More triangles than the limit.
    ExportLimit(String),
}

impl CadError {
    /// A short stable name of the kind of refusal.
    pub(crate) fn code(&self) -> &'static str {
        match self {
            CadError::StepSide(_) => "step-side",
            CadError::StepRound(_) => "step-round",
            CadError::StepSpline(_) => "step-spline",
            CadError::StepSplineLimit(_) => "step-spline-limit",
            CadError::MeshShape(_) => "mesh-shape",
            CadError::ExportLimit(_) => "mesh-limit",
        }
    }
}

impl fmt::Display for CadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CadError::StepSide(why)
            | CadError::StepRound(why)
            | CadError::StepSpline(why)
            | CadError::StepSplineLimit(why)
            | CadError::MeshShape(why)
            | CadError::ExportLimit(why) => f.write_str(why),
        }
    }
}
