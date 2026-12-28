// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-CORE-LIBS - eh3d-geometry.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
#![forbid(unsafe_code)]
//! The shapes of a layer in millimetres, with y up as in the file (`scene`): the `Shape` kinds, the `Scene` that holds them and the notes of what was not drawn, the
//! `Bounds` of a set of shapes, and the conversion of Gerber layers and Excellon drill files into scenes. The viewer and the CAM programs of the suite share these types.
//!
//! The 2D geometry with no dependency: `polygon` (regions with holes, area, centroid, orientation, point in polygon and the simplification of
//! Douglas and Peucker), `boolean` (union, intersection, difference and exclusive or), `offset` (grow, shrink and thick lines with a tolerance)
//! and `arcfit` (the arcs recovered from chains of short lines). `fill` gives the straight cuts that clear the inside of closed shapes with a tool.

pub mod arcfit;
pub mod boolean;
pub mod fill;
mod macros;
pub mod offset;
pub mod polygon;
pub mod scene;
