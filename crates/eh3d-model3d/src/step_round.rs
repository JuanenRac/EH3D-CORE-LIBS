// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_round.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Whole balls and whole tori of a STEP file (ISO 10303-42, `SPHERICAL_SURFACE` and
//! `TOROIDAL_SURFACE`), with the exact volume, centre of mass and tensor of inertia of the round
//! solid.
//!
//! In STEP the material of a solid lies on the side of a face that its normal turns away from. The
//! normal of a sphere points away from its centre and the normal of a torus points away from the
//! circle that runs down the middle of its tube; the `same_sense` of the face turns it round, and so
//! does a shell that is reversed (an `ORIENTED_CLOSED_SHELL` with `.F.`). A whole ball or a whole
//! torus is only a solid when the normal that results points away from the material of the
//! ball or the tube: with the other side the material would be outside the surface and have no end.
//! That is not guessed: the reader refuses it with `PHOENIX-CAD-070`.

use std::f64::consts::{PI, TAU};

use crate::mesh::P3;
use crate::step_curved::{Frame, ON_NM};
use crate::CadError;

/// The text of a refusal about the side of the material, with its code.
pub(crate) fn side_refused(why: &str) -> String {
    let e = CadError::StepSide(why.to_owned());
    format!("[{}] {e}", e.code())
}

/// The text of a refusal of a round face that is not read as a whole, with its code.
pub(crate) fn round_refused(why: &str) -> String {
    let e = CadError::StepRound(why.to_owned());
    format!("[{}] {e}", e.code())
}

/// The shape of a whole round solid, with its sizes in nanometres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoundShape {
    /// A ball of this radius.
    Ball {
        /// The radius.
        radius_nm: f64,
    },
    /// A torus: the circle of the middle of its tube has the major radius and the tube the minor one.
    Torus {
        /// The radius of the circle that runs down the middle of the tube.
        major_nm: f64,
        /// The radius of the tube.
        minor_nm: f64,
    },
}

/// A whole ball or a whole torus that a file holds as a solid with no other face, with the values
/// that its formulas give (the faceted surface that the reader makes is a little smaller).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactSolid {
    /// The shape and its sizes.
    pub shape: RoundShape,
    /// The centre, in nanometres: the centre of mass of both shapes.
    pub centre_nm: P3,
    /// The unit axis of the placement (the axis of the torus).
    pub axis: P3,
}

impl ExactSolid {
    /// The volume in cubic nanometres: `4/3 pi r^3` of a ball and `2 pi^2 R r^2` of a torus.
    pub fn volume_nm3(&self) -> f64 {
        match self.shape {
            RoundShape::Ball { radius_nm: r } => 4.0 * PI * r * r * r / 3.0,
            RoundShape::Torus {
                major_nm: big,
                minor_nm: r,
            } => 2.0 * PI * PI * big * r * r,
        }
    }

    /// The centre of mass, in nanometres.
    pub fn centroid_nm(&self) -> P3 {
        self.centre_nm
    }

    /// The tensor of inertia about the centre of mass for a density of one, in nanometres to the
    /// fifth power, with the axes of the world: `2/5 m r^2` of a ball, and `m (R^2 + 3/4 r^2)` about
    /// the axis and `m (R^2/2 + 5/8 r^2)` about a diameter of a torus.
    pub fn inertia_nm5(&self) -> [[f64; 3]; 3] {
        let m = self.volume_nm3();
        let (about, across) = match self.shape {
            RoundShape::Ball { radius_nm: r } => (0.4 * m * r * r, 0.4 * m * r * r),
            RoundShape::Torus {
                major_nm: big,
                minor_nm: r,
            } => (
                m * (big * big + 0.75 * r * r),
                m * (0.5 * big * big + 0.625 * r * r),
            ),
        };
        let z = self.axis;
        let mut t = [[0.0; 3]; 3];
        for (i, row) in t.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let same = if i == j { 1.0 } else { 0.0 };
                *cell = across * same + (about - across) * z[i] * z[j];
            }
        }
        t
    }
}

/// A whole round face that was accepted, with what is needed to cut it into triangles.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Round {
    pub frame: Frame,
    pub shape: RoundShape,
}

impl Round {
    pub(crate) fn exact(&self) -> ExactSolid {
        ExactSolid {
            shape: self.shape,
            centre_nm: self.frame.origin(),
            axis: self.frame.axis(),
        }
    }
}

/// Whether a corner (angle about the axis, distance from it, height along it) lies on a torus
/// of the given radii, within `ON_NM`.
pub(crate) fn on_torus(radial: f64, height: f64, major: f64, minor: f64) -> bool {
    ((radial - major).hypot(height) - minor).abs() <= ON_NM
}

/// The triangles of a whole torus, counter-clockwise seen from outside it: a ring of `segments`
/// corners round the axis for each of `segments` places round the tube, the first at the angle `u0`
/// about the axis and the angle `v0` about the tube (from the outward direction towards the axis
/// direction), so that a corner of the file is a corner of the surface. The corners are made by
/// `vertex`.
pub(crate) fn torus_whole(
    frame: &Frame,
    (major, minor): (f64, f64),
    (u0, v0): (f64, f64),
    segments: u32,
    vertex: &mut dyn FnMut(P3) -> u32,
) -> Vec<[u32; 3]> {
    let n = segments.max(3) as usize;
    let mut ids = vec![0u32; n * n];
    for i in 0..n {
        let u = u0 + TAU * i as f64 / n as f64;
        for j in 0..n {
            let v = v0 + TAU * j as f64 / n as f64;
            ids[i * n + j] = vertex(frame.point(u, major + minor * v.cos(), minor * v.sin()));
        }
    }
    let at = |i: usize, j: usize| ids[(i % n) * n + (j % n)];
    let mut out = Vec::with_capacity(2 * n * n);
    for i in 0..n {
        for j in 0..n {
            out.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            out.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    out
}
