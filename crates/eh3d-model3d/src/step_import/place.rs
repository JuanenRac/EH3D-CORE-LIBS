// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_import/place.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Putting the parts of a STEP assembly where the file puts them.
//!
//! A STEP file lists each part once, in the frame of its own, and says where an assembly uses it
//! with a `NEXT_ASSEMBLY_USAGE_OCCURRENCE`. The place comes with the occurrence: its
//! `PRODUCT_DEFINITION_SHAPE` is the subject of a `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION`, which
//! names a relationship between the shape representation of the part and that of the assembly,
//! with an `ITEM_DEFINED_TRANSFORMATION` of two `AXIS2_PLACEMENT_3D`: the placement that belongs to
//! the part (in its representation) and the one that belongs to the assembly. The part is moved so
//! that its placement falls on the other one (a rotation and a translation, never a scale or a
//! mirror, so the surface stays closed and keeps its sense). The motion of a part in an assembly
//! of several levels is the motions of its occurrences one after the other, from the part up to
//! the top product (see [`crate::step_import::StepNames::placements`]).
//!
//! Which of the two placements is the part's is decided by the file itself: the representation
//! that is the shape of the part (the related product definition of the occurrence) and the one
//! that is the shape of the assembly are looked for among the two of the relationship, in
//! whichever order the file lists them. A relationship that does not match them, a transformation
//! of another kind (`FUNCTIONALLY_DEFINED_TRANSFORMATION`), a placement that cannot be read, an
//! occurrence with no relationship and a chain that does not reach a top product give no motion,
//! and nothing is guessed in their place: reading with the placements on refuses the file and
//! names the solid (see `mesh.step_place_occurrences`).
//!
//! A solid that no occurrence places can be placed by mapped items instead (see the module
//! `mapped`).
//!
//! The reading with the placements on gives one solid for each place of each part, so a screw used
//! four times is four solids, each named by its path. It is off by default, and it has only been
//! tried on files written for the tests, so the reports of the reading say so.

use crate::body::Body;
use crate::mesh::Mesh;
use crate::step_curved::Frame;
use crate::step_round::ExactSolid;

use super::names::{make_different, shown, StepNames};

/// A rigid motion of the space: a turn and then a translation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    /// The turn, as the rows of the matrix: a point `v` goes to `rotation * v` before the offset.
    pub rotation: [[f64; 3]; 3],
    /// What is added after the turn, in nanometres.
    pub offset_nm: [f64; 3],
}

impl Affine {
    /// The motion that leaves every point where it is.
    pub const IDENTITY: Affine = Affine {
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        offset_nm: [0.0; 3],
    };

    /// Where a point (in nanometres) goes, rounded to a whole nanometre.
    pub fn apply(&self, v: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0; 3];
        for (o, (row, offset)) in out.iter_mut().zip(self.rotation.iter().zip(self.offset_nm)) {
            *o = (row[0] * v[0] + row[1] * v[1] + row[2] * v[2] + offset).round() + 0.0;
        }
        out
    }

    /// The motion that does this one first and then `outer`.
    pub fn then(&self, outer: &Affine) -> Affine {
        let mut rotation = [[0.0; 3]; 3];
        for (row, outer_row) in rotation.iter_mut().zip(&outer.rotation) {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| outer_row[k] * self.rotation[k][j]).sum();
            }
        }
        let mut offset_nm = [0.0; 3];
        for (o, (row, offset)) in offset_nm
            .iter_mut()
            .zip(outer.rotation.iter().zip(outer.offset_nm))
        {
            *o = row[0] * self.offset_nm[0]
                + row[1] * self.offset_nm[1]
                + row[2] * self.offset_nm[2]
                + offset;
        }
        Affine {
            rotation,
            offset_nm,
        }
    }

    /// The motion that carries the frame `from` onto the frame `onto`: what a point has in the
    /// first it has in the second.
    pub(crate) fn between(from: &Frame, onto: &Frame) -> Affine {
        let (fx, fy) = from.plane_axes();
        let from_axes = [fx, fy, from.axis()];
        let (tx, ty) = onto.plane_axes();
        let onto_axes = [tx, ty, onto.axis()];
        let mut rotation = [[0.0; 3]; 3];
        for (i, row) in rotation.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| onto_axes[k][i] * from_axes[k][j]).sum();
            }
        }
        let origin = from.origin();
        let target = onto.origin();
        let mut offset_nm = [0.0; 3];
        for (o, (row, t)) in offset_nm.iter_mut().zip(rotation.iter().zip(target)) {
            *o = t - (row[0] * origin[0] + row[1] * origin[1] + row[2] * origin[2]);
        }
        Affine {
            rotation,
            offset_nm,
        }
    }
}

type Solid = (Body, Option<ExactSolid>);

/// The solids of a file with each part put in each of its places: a solid that no occurrence
/// places stays as it is, and one that occurrences place becomes one solid for each path, moved by
/// the motion of the path and named by it (made different from every other name). Whether any solid
/// was placed is the second value. A path with no motion refuses the file, and so does a total of
/// triangles over `max_triangles`. The exact values of a moved solid are left out.
pub(super) fn place_solids(
    solids: Vec<Solid>,
    max_triangles: usize,
) -> Result<(Vec<Solid>, bool), String> {
    let mut bodies: Vec<Solid> = Vec::with_capacity(solids.len());
    let mut names: Vec<StepNames> = Vec::with_capacity(solids.len());
    let mut any = false;
    let mut triangles = 0usize;
    for (mut body, exact) in solids {
        let own = body.names.take().unwrap_or_default();
        if own.occurrences.is_empty() {
            triangles += body.mesh.triangles.len();
            names.push(own);
            bodies.push((body, exact));
            continue;
        }
        any = true;
        for (number, (path, motion)) in own.occurrences.iter().zip(&own.placements).enumerate() {
            let Some(motion) = motion else {
                return Err(format!(
                    "{}: the solid is placed as {path}, but the file does not say where in a way \
                     that is read (an occurrence with no ITEM_DEFINED_TRANSFORMATION between the \
                     representations of the part and of the assembly, a mapped item whose \
                     target is not a placement, or a placement that cannot be read)",
                    own.label
                ));
            };
            triangles += body.mesh.triangles.len();
            if triangles > max_triangles {
                return Err(format!(
                    "the placed solids have more than the {max_triangles} triangles that the \
                     settings allow"
                ));
            }
            let mut instance = own.clone();
            instance.occurrences = vec![path.clone()];
            instance.placements = vec![Some(*motion)];
            let of_place = own.placement_colours.get(number).copied().flatten();
            instance.colour = of_place.or(own.colour);
            instance.placement_colours = Vec::new();
            instance.label = shown(&instance);
            let mesh = Mesh {
                vertices: body
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| motion.apply(*v))
                    .collect(),
                triangles: body.mesh.triangles.clone(),
            };
            bodies.push((
                Body {
                    name: String::new(),
                    mesh,
                    names: None,
                },
                None,
            ));
            names.push(instance);
        }
    }
    make_different(&mut names);
    for ((body, _), n) in bodies.iter_mut().zip(names) {
        body.name = n.label.clone();
        body.names = Some(n);
    }
    Ok((bodies, any))
}
