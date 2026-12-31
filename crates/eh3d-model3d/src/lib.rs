// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Readers of the 3D models that electronic components come with, as coloured triangles in whole
//! nanometres:
//!
//! * VRML 2.0 (`.wrl`, ISO/IEC 14772-1), the text format of many footprint libraries: groups and
//!   transforms, `DEF`/`USE`, shapes with their diffuse colour, indexed face sets and the four
//!   basic solids. What is not read (textures, extrusions, prototypes, inline files and so on) is
//!   told in the notes of the model and left out, never guessed.
//! * STEP (ISO 10303-21): the solids of a boundary representation with plane, cylindrical, conical,
//!   spherical, toroidal (whole) and B-spline faces, each part of an assembly in every place the
//!   file puts it, with the colours of the solids and of the faces. A file with a shape that is not
//!   read is refused as a whole, with the entity named.
//!
//! The text may come from anyone: every reader has limits on the size of the file, the depth of its
//! nesting, the number of its elements and the number of triangles, answers a file it cannot take
//! with a [`ModelError`] that has a stable code, and does not panic. The readers have only been
//! tried on files written for the tests; no model of a CAD program has been compared with what
//! that program shows.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;

mod body;
mod error;
// the geometry of the STEP reader is shared with a CAD program that uses more of it than this crate
#[allow(dead_code)]
mod mesh;
#[allow(dead_code)]
mod step_curved;
#[allow(dead_code)]
mod step_import;
#[allow(dead_code)]
mod step_round;
#[allow(dead_code)]
mod step_spline;
#[allow(dead_code)]
mod triangulate;

mod step;
mod vrml;

pub(crate) use error::CadError;
pub use step::read_step;
pub use vrml::read_vrml;

/// The farthest a coordinate of a model may be from its origin, in nanometres (one kilometre).
pub const MAX_COORDINATE_NM: i64 = 1_000_000_000_000;

/// The limits of a reading. [`Limits::default`] is made for the model of one component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes of the file.
    pub max_bytes: usize,
    /// The most triangles of the whole model.
    pub max_triangles: usize,
    /// The most entities of a STEP file.
    pub max_step_entities: usize,
    /// The most faces of a STEP file.
    pub max_step_faces: usize,
    /// The most nodes of a VRML file, and the most times its nodes may be used again.
    pub max_nodes: usize,
    /// The most numbers of a VRML file.
    pub max_values: usize,
    /// The deepest the nodes of a VRML file may be nested (never more than 128).
    pub max_depth: usize,
    /// The most corners of one face of a VRML file.
    pub max_face_corners: usize,
    /// The most coloured parts of a model.
    pub max_parts: usize,
    /// The straight pieces that stand for a whole turn of a circle (from 8 to 720).
    pub segments_per_turn: u32,
    /// The nanometres of one unit of a VRML file. The specification says metres; the footprint
    /// libraries that use VRML write tenths of an inch, which is the default (2 540 000).
    pub vrml_unit_nm: i64,
    /// The longest one reading may take, in milliseconds (a VRML or STEP file that takes longer is refused with the kind `Limit`).
    pub max_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_bytes: 16 * 1024 * 1024,
            max_triangles: 200_000,
            max_step_entities: 1_000_000,
            max_step_faces: 20_000,
            max_nodes: 100_000,
            max_values: 4_000_000,
            max_depth: 64,
            max_face_corners: 2_000,
            max_parts: 4_096,
            segments_per_turn: 24,
            vrml_unit_nm: 2_540_000,
            max_ms: 10_000,
        }
    }
}

/// The format of a model file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// VRML 2.0.
    Vrml,
    /// STEP.
    Step,
}

/// The format that the first bytes of a file say, or `None` for anything else.
pub fn detect(bytes: &[u8]) -> Option<Format> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.starts_with(b"#VRML V2.0") {
        return Some(Format::Vrml);
    }
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    bytes[start..]
        .starts_with(b"ISO-10303-21")
        .then_some(Format::Step)
}

/// One piece of a model with one colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The name the file gives it, possibly empty.
    pub name: String,
    /// Red, green and blue, or `None` when the file gives no colour.
    pub colour: Option<[u8; 3]>,
    /// The corners, in nanometres, in the frame of the model.
    pub vertices: Vec<[i64; 3]>,
    /// The triangles, as three places in `vertices`, counter-clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// What a reading left out or cannot promise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteKind {
    /// A VRML node that is not read was left out; the detail is its name.
    SkippedNode,
    /// A texture was left out: the shape keeps the colour of its material.
    TextureIgnored,
    /// Colours given to each corner were reduced to one colour for each face.
    VertexColours,
    /// A face that could not be cut into triangles properly (it crosses itself or has no area).
    BadFace,
    /// Parts of a STEP assembly were moved to their places; this has only been checked against
    /// files written for the tests.
    PlacementUnverified,
    /// A face on a surface of revolution or of linear extrusion; only checked against files written
    /// for the tests.
    SweptSurfaceUnverified,
    /// The surface of a STEP solid is not closed (a face is missing or does not meet its neighbours): it is loaded
    /// as it is, and its volume and which side is outside cannot be trusted. The detail is the name of the solid.
    OpenSolid,
}

/// A note of a reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// What it is about.
    pub kind: NoteKind,
    /// The name of what it is about, possibly empty.
    pub detail: String,
}

/// The model of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// The format of the file.
    pub format: Format,
    /// The pieces, in the order of the file.
    pub parts: Vec<Part>,
    /// What the reading left out or cannot promise, each once.
    pub notes: Vec<Note>,
}

impl Model {
    /// The least and the greatest corner of all the triangles, or `None` when there is none.
    pub fn bounds(&self) -> Option<([i64; 3], [i64; 3])> {
        let mut min = [i64::MAX; 3];
        let mut max = [i64::MIN; 3];
        let mut any = false;
        for part in &self.parts {
            for triangle in &part.triangles {
                for &i in triangle {
                    let Some(v) = part.vertices.get(i as usize) else {
                        continue;
                    };
                    any = true;
                    for k in 0..3 {
                        min[k] = min[k].min(v[k]);
                        max[k] = max[k].max(v[k]);
                    }
                }
            }
        }
        any.then_some((min, max))
    }

    /// The number of triangles of all the parts.
    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.triangles.len()).sum()
    }
}

/// The kind of a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The file is not of the format asked for.
    NotRecognised,
    /// The file is damaged or holds something that is not read.
    Invalid,
    /// The file goes over a limit.
    Limit,
    /// The file has nothing to show.
    Empty,
}

/// Why a file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelError {
    /// The kind.
    pub kind: ErrorKind,
    /// What exactly, in English.
    pub detail: String,
}

impl ModelError {
    pub(crate) fn new(kind: ErrorKind, detail: impl Into<String>) -> ModelError {
        ModelError {
            kind,
            detail: detail.into(),
        }
    }

    /// The stable code of the refusal.
    pub fn code(&self) -> &'static str {
        match self.kind {
            ErrorKind::NotRecognised => "model3d-not-recognised",
            ErrorKind::Invalid => "model3d-invalid",
            ErrorKind::Limit => "model3d-limit",
            ErrorKind::Empty => "model3d-empty",
        }
    }
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail)
    }
}

impl std::error::Error for ModelError {}

/// Reads a VRML or a STEP file, told apart by its first bytes.
pub fn read_model(bytes: &[u8], limits: &Limits) -> Result<Model, ModelError> {
    if bytes.len() > limits.max_bytes {
        return Err(ModelError::new(
            ErrorKind::Limit,
            format!(
                "the file is {} bytes, the limit is {}",
                bytes.len(),
                limits.max_bytes
            ),
        ));
    }
    match detect(bytes) {
        Some(Format::Vrml) => read_vrml(&String::from_utf8_lossy(bytes), limits),
        Some(Format::Step) => read_step(&String::from_utf8_lossy(bytes), limits),
        None => Err(ModelError::new(
            ErrorKind::NotRecognised,
            "the file is neither VRML 2.0 nor STEP",
        )),
    }
}
