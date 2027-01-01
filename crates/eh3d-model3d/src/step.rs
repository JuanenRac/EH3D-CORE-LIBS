// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A STEP file as a [`Model`]: the solids of the file, each part of an assembly in each of its
//! places, cut into parts of one colour.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::body::Body;
use crate::step_import::{read_step_with_notes, StepLimits};
use crate::step_spline::SplineLimits;
use crate::{
    ErrorKind, Format, Limits, Model, ModelError, Note, NoteKind, Part, MAX_COORDINATE_NM,
};

fn step_limits(limits: &Limits) -> StepLimits {
    StepLimits {
        max_bytes: limits.max_bytes,
        max_entities: limits.max_step_entities,
        max_faces: limits.max_step_faces,
        max_triangles: limits.max_triangles,
        max_face_corners: limits.max_face_corners,
        max_ms: limits.max_ms,
        segments_per_turn: limits.segments_per_turn.clamp(8, 720),
        spline: SplineLimits {
            max_degree: 12,
            max_control: 20_000,
            max_knots: 4_096,
            max_pieces: 200,
            tolerance_um: 10,
            on_um: 100,
        },
        place: true,
    }
}

/// The kind of a refusal, from its words: a limit says that it is one.
fn refusal(detail: String) -> ModelError {
    let kind = if detail.contains("settings allow") {
        ErrorKind::Limit
    } else if detail.starts_with("the file has no solid") {
        ErrorKind::Empty
    } else if detail.starts_with("the file is not a STEP file") {
        ErrorKind::NotRecognised
    } else {
        ErrorKind::Invalid
    };
    ModelError::new(kind, detail.chars().take(400).collect::<String>())
}

/// The place of the part of a colour, and the new number of each corner used in it.
type Place = (usize, BTreeMap<u32, u32>);

/// The parts of one solid: one for each colour of its triangles, in the order they appear.
fn parts_of(body: &Body, out: &mut Vec<Part>, max_parts: usize) -> Result<(), ModelError> {
    let names = body.names.as_ref();
    let solid_colour = names.and_then(|n| n.colour);
    let mut colours = vec![solid_colour; body.mesh.triangles.len()];
    if let Some(n) = names.filter(|n| n.triangles_read == body.mesh.triangles.len()) {
        for face in &n.face_colours {
            let end = face.end.min(colours.len());
            if let Some(range) = colours.get_mut(face.start.min(end)..end) {
                range.fill(Some(face.colour));
            }
        }
    }
    let mut places: BTreeMap<Option<[u8; 3]>, Place> = BTreeMap::new();
    for (triangle, colour) in body.mesh.triangles.iter().zip(colours) {
        if let Entry::Vacant(slot) = places.entry(colour) {
            if out.len() >= max_parts {
                return Err(ModelError::new(
                    ErrorKind::Limit,
                    format!("more than {max_parts} coloured parts"),
                ));
            }
            slot.insert((out.len(), BTreeMap::new()));
            out.push(Part {
                name: body.name.clone(),
                colour,
                vertices: Vec::new(),
                triangles: Vec::new(),
            });
        }
        let Some((at, numbers)) = places.get_mut(&colour) else {
            continue;
        };
        let part = &mut out[*at];
        let mut corners = [0u32; 3];
        for (slot, &old) in corners.iter_mut().zip(triangle) {
            if let Some(&new) = numbers.get(&old) {
                *slot = new;
                continue;
            }
            let v =
                body.mesh.vertices.get(old as usize).ok_or_else(|| {
                    ModelError::new(ErrorKind::Invalid, "a corner that is not there")
                })?;
            let mut point = [0i64; 3];
            for (p, &x) in point.iter_mut().zip(v) {
                if !(x.is_finite() && x.abs() <= MAX_COORDINATE_NM as f64) {
                    return Err(ModelError::new(
                        ErrorKind::Invalid,
                        "a coordinate that is not a number or is farther than a kilometre",
                    ));
                }
                *p = x.round() as i64;
            }
            let new = part.vertices.len() as u32;
            part.vertices.push(point);
            numbers.insert(old, new);
            *slot = new;
        }
        part.triangles.push(corners);
    }
    Ok(())
}

/// Reads the solids of a STEP file as coloured triangles, with the parts of an assembly in their
/// places.
pub fn read_step(text: &str, limits: &Limits) -> Result<Model, ModelError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (bodies, notes) = read_step_with_notes(text, &step_limits(limits)).map_err(refusal)?;
    let mut parts = Vec::new();
    for body in &bodies {
        parts_of(body, &mut parts, limits.max_parts)?;
    }
    if parts.iter().all(|p| p.triangles.is_empty()) {
        return Err(ModelError::new(
            ErrorKind::Empty,
            "the solids of the file have no surface",
        ));
    }
    let mut told = Vec::new();
    if notes.placed {
        told.push(Note {
            kind: NoteKind::PlacementUnverified,
            detail: String::new(),
        });
    }
    if notes.swept {
        told.push(Note {
            kind: NoteKind::SweptSurfaceUnverified,
            detail: String::new(),
        });
    }
    // once for each name: every place of a part repeats the same surface
    let mut open = BTreeSet::new();
    for body in &bodies {
        if !open.contains(&body.name) && body.mesh.check_closed().is_err() {
            open.insert(body.name.clone());
        }
    }
    told.extend(open.into_iter().map(|detail| Note {
        kind: NoteKind::OpenSolid,
        detail,
    }));
    Ok(Model {
        format: Format::Step,
        parts,
        notes: told,
    })
}
