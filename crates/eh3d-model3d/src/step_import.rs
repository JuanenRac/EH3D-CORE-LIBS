// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_import.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Reading a STEP file (ISO 10303-21) of solids made of flat faces.
//!
//! The reader takes the solids a file names (`MANIFOLD_SOLID_BREP`, `BREP_WITH_VOIDS` and
//! `FACETED_BREP`) and gives the triangles of each one, as the readers of the other interchange
//! formats do. It reads what a turned or milled part is mostly made of: planes (`PLANE`),
//! cylinders (`CYLINDRICAL_SURFACE`), cones (`CONICAL_SURFACE`) and spheres
//! (`SPHERICAL_SURFACE`, as a cap, a belt or a whole ball) and whole tori (`TOROIDAL_SURFACE`) bounded by loops of straight
//! edges (`LINE`) and arcs of circles (`CIRCLE`) or by a `POLY_LOOP`, with holes in the planes as
//! further bounds and with the voids of a `BREP_WITH_VOIDS`. The unit of the file (millimetre,
//! centimetre, metre, micron or inch) is read from its length unit and every coordinate is rounded
//! to a whole nanometre. A curve becomes straight pieces (`Limits::segments_per_turn` for each
//! whole turn), so a curved face is flat pieces and its volume is that of the pieces; which shapes
//! of a curved face are read is told in the module `step_curved`.
//! A whole ball or a whole torus (one face, bounded by one vertex of the surface, the seam of the
//! ball or the four seam edges of the torus) is only read when the sense of the face and of the
//! shell put the material inside; the other side is refused with `step-side` (see the module
//! `step_round`, which also gives the exact volume, centre of mass and inertia of such a solid).
//!
//! Faces on B-spline surfaces (`B_SPLINE_SURFACE_WITH_KNOTS`, with the weights of a
//! `RATIONAL_B_SPLINE_SURFACE`) and edges on B-spline curves (`B_SPLINE_CURVE_WITH_KNOTS`, with the
//! weights of a `RATIONAL_B_SPLINE_CURVE`) are read too: they are evaluated as the NURBS of the
//! theory and cut into pieces no farther from the curve or the surface than
//! `SplineLimits::tolerance_um`, as the module `step_spline` tells. Their degree, their
//! number of control points and of knots and the pieces of a curve are limited by the settings
//! (`SplineLimits::max_degree`, `SplineLimits::max_control`, `SplineLimits::max_knots` and
//! `SplineLimits::max_pieces`); a B-spline that is not valid is refused with `step-spline`
//! and one that goes over a limit with `step-spline-limit`.
//!
//! Every solid keeps all the names the file gives it (its own, that of its representation, of its
//! product and of the occurrences of an assembly that place it) and is shown by one that is
//! different from the others, as the module `names` tells: see [`read_step_names`].
//!
//! The colour and the layers of each solid are read too (see the module `style`), and the motion
//! that each occurrence of an assembly gives a part is worked out and, when `StepLimits::place` is
//! on, applied (see the module `place`).
//!
//! Everything else is refused, in order, with the number and the name of the first entity that
//! cannot be read: a part of a torus, a surface of revolution or of linear extrusion of a line or of
//! a curve that is neither a B-spline nor a circle or an ellipse, an edge on a hyperbola or a
//! parabola, a B-spline without its knots, an open shell, and the solids that are not a boundary representation. Nothing is guessed
//! and nothing is left out, so a file that is read is the whole of what it holds.
//!
//! The size of the file, the number of its entities, the number of its faces and the number of
//! triangles are limited by the settings (`Limits::max_bytes`, `Limits::max_step_entities`,
//! `Limits::max_step_faces` and `Limits::max_triangles`), and a file that goes over a limit is refused
//! before the rest of it is looked at.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use crate::body::Body;
use crate::mesh::{Builder, Loop, Mesh, Role, P3};
use crate::step_curved::{self, Corner, Frame, ON_NM};
use crate::step_round::{self, ExactSolid, Round, RoundShape};
use crate::step_spline::SplineLimits;

mod mapped;
mod names;
mod place;
mod spline;
mod style;

pub use names::StepNames;

/// The limits of a STEP file that is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepLimits {
    /// The most bytes of the file.
    pub max_bytes: usize,
    /// The most entities of its data section.
    pub max_entities: usize,
    /// The most faces of all its solids.
    pub max_faces: usize,
    /// The most triangles of all its solids.
    pub max_triangles: usize,
    /// The most corners one face may have (the corners of the loops of its bounds together).
    pub max_face_corners: usize,
    /// The longest the reading of the entities may take, in milliseconds.
    pub max_ms: u64,
    /// The straight pieces that stand for a whole turn of a circle.
    pub segments_per_turn: u32,
    /// The limits of the B-spline curves and surfaces.
    pub spline: SplineLimits,
    /// Whether each part of an assembly is given in each of its places, moved by the motion that
    /// the file gives its occurrences (see the module `place`), instead of once in its own frame.
    pub place: bool,
}

/// The deepest nesting of lists in the arguments of an entity.
const MAX_DEPTH: usize = 16;

/// The farthest a coordinate may be from the origin, in nanometres (a thousand kilometres).
const FAR_NM: f64 = 1.0e15;

/// How far from its plane a corner of a flat face may be, in nanometres (a micron).
const FLAT_NM: f64 = 1000.0;

#[derive(Debug, Clone, PartialEq)]
enum Arg {
    Null,
    Star,
    Ref(usize),
    Num(f64),
    Text(String),
    Enum(String),
    List(Vec<Arg>),
    Typed(String, Vec<Arg>),
}

#[derive(Debug, Clone)]
struct Entity {
    /// The name of the entity, empty for one made of several (`(LENGTH_UNIT() ...)`).
    name: String,
    /// Its arguments; for an entity of several names, one `Typed` for each.
    args: Vec<Arg>,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The arguments that the entities of the file may still have.
    args_left: usize,
}

impl Cursor<'_> {
    fn skip_space(&mut self) {
        while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn word(&mut self) -> String {
        let start = self.at;
        while self.at < self.bytes.len()
            && (self.bytes[self.at].is_ascii_alphanumeric() || self.bytes[self.at] == b'_')
        {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned()
    }

    /// A list of values up to the closing bracket, which is taken. A comma between values is
    /// optional so that the parts of an entity of several names can follow one another.
    fn list(&mut self, depth: usize) -> Result<Vec<Arg>, String> {
        if depth > MAX_DEPTH {
            return Err("lists are nested too deeply".to_owned());
        }
        let mut items = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                None => return Err("a list is not closed".to_owned()),
                Some(b')') => {
                    self.at += 1;
                    return Ok(items);
                }
                Some(b',') => {
                    self.at += 1;
                }
                Some(_) => {
                    self.args_left = self
                        .args_left
                        .checked_sub(1)
                        .ok_or("the file has more arguments than the settings allow")?;
                    items.push(self.value(depth)?);
                }
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<Arg, String> {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Err("an argument is missing".to_owned());
        };
        match c {
            b'$' => {
                self.at += 1;
                Ok(Arg::Null)
            }
            b'*' => {
                self.at += 1;
                Ok(Arg::Star)
            }
            b'#' => {
                self.at += 1;
                let digits = self.word();
                digits
                    .parse::<usize>()
                    .map(Arg::Ref)
                    .map_err(|_| format!("#{digits} is not a reference"))
            }
            b'\'' => {
                self.at += 1;
                let mut text = Vec::new();
                loop {
                    match self.peek() {
                        None => return Err("a text is not closed".to_owned()),
                        Some(b'\'') => {
                            self.at += 1;
                            if self.peek() == Some(b'\'') {
                                text.push(b'\'');
                                self.at += 1;
                            } else {
                                break;
                            }
                        }
                        Some(b) => {
                            text.push(b);
                            self.at += 1;
                        }
                    }
                }
                Ok(Arg::Text(String::from_utf8_lossy(&text).into_owned()))
            }
            b'(' => {
                self.at += 1;
                Ok(Arg::List(self.list(depth + 1)?))
            }
            b'.' if self
                .bytes
                .get(self.at + 1)
                .is_some_and(|b| b.is_ascii_uppercase()) =>
            {
                self.at += 1;
                let name = self.word();
                if self.peek() != Some(b'.') {
                    return Err(format!(".{name} is not closed"));
                }
                self.at += 1;
                Ok(Arg::Enum(name))
            }
            b'-' | b'+' | b'.' | b'0'..=b'9' => {
                let start = self.at;
                self.at += 1;
                while self.at < self.bytes.len()
                    && (self.bytes[self.at].is_ascii_digit()
                        || matches!(self.bytes[self.at], b'.' | b'e' | b'E')
                        || (matches!(self.bytes[self.at], b'-' | b'+')
                            && matches!(self.bytes[self.at - 1], b'e' | b'E')))
                {
                    self.at += 1;
                }
                let text = String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned();
                match text.parse::<f64>() {
                    Ok(v) if v.is_finite() => Ok(Arg::Num(v)),
                    _ => Err(format!("{text} is not a finite number")),
                }
            }
            b if b.is_ascii_alphabetic() => {
                let name = self.word().to_ascii_uppercase();
                self.skip_space();
                if self.peek() == Some(b'(') {
                    self.at += 1;
                    Ok(Arg::Typed(name, self.list(depth + 1)?))
                } else {
                    Err(format!("{name} has no arguments"))
                }
            }
            other => Err(format!("unexpected character {:?}", other as char)),
        }
    }
}

/// The statements of the data section of a file: the text between `DATA;` and `ENDSEC;`, cut at
/// the semicolons that are not inside a text, with the comments taken out.
fn statements(text: &str) -> Result<Vec<String>, String> {
    let upper_start = text
        .match_indices("DATA;")
        .map(|(i, _)| i)
        .find(|&i| i == 0 || !text.as_bytes()[i - 1].is_ascii_alphanumeric())
        .ok_or("the file has no DATA section")?;
    let body = &text[upper_start + 5..];
    let mut out = Vec::new();
    let (mut start, mut in_text, mut in_comment) = (0usize, false, false);
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_comment {
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                in_comment = false;
                i += 1;
            }
        } else if in_text {
            if b == b'\'' {
                in_text = false;
            }
        } else if b == b'\'' {
            in_text = true;
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            in_comment = true;
            i += 1;
        } else if b == b';' {
            let statement = without_comments(&body[start..i]);
            let statement = statement.trim();
            if statement.eq_ignore_ascii_case("ENDSEC") {
                return Ok(out);
            }
            if !statement.is_empty() {
                out.push(statement.to_owned());
            }
            start = i + 1;
        }
        i += 1;
    }
    Err("the DATA section has no ENDSEC".to_owned())
}

/// A statement without its comments (`/* ... */`); a comment that is not closed runs to the end.
fn without_comments(statement: &str) -> String {
    let mut out = String::new();
    let mut rest = statement;
    let mut in_text = false;
    while !rest.is_empty() {
        if !in_text && rest.starts_with("/*") {
            rest = rest[2..].split_once("*/").map_or("", |(_, r)| r);
            out.push(' ');
            continue;
        }
        let c = rest.chars().next().unwrap_or(' ');
        if c == '\'' {
            in_text = !in_text;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The entities of a file by their number.
fn entities(text: &str, limits: &StepLimits) -> Result<BTreeMap<usize, Entity>, String> {
    let mut map: BTreeMap<usize, Entity> = BTreeMap::new();
    let started = std::time::Instant::now();
    // an argument takes far more memory than its byte of the file
    let mut args_left = limits.max_entities.saturating_mul(8).max(1_000_000);
    for statement in statements(text)? {
        if started.elapsed().as_millis() > u128::from(limits.max_ms) {
            return Err(format!(
                "the reading took longer than the {} ms that the settings allow (max_ms)",
                limits.max_ms
            ));
        }
        let Some(rest) = statement.strip_prefix('#') else {
            return Err(format!(
                "a statement of the data section does not start with a number: {}",
                statement.chars().take(40).collect::<String>()
            ));
        };
        let (digits, body) = rest
            .split_once('=')
            .ok_or_else(|| format!("#{}: there is no = after the number", rest.trim()))?;
        let id: usize = digits
            .trim()
            .parse()
            .map_err(|_| format!("#{}: not a number", digits.trim()))?;
        if map.len() >= limits.max_entities {
            return Err(format!(
                "the file has more than the {} entities that the settings allow",
                limits.max_entities
            ));
        }
        let mut cursor = Cursor {
            bytes: body.as_bytes(),
            at: 0,
            args_left,
        };
        cursor.skip_space();
        let entity = if cursor.peek() == Some(b'(') {
            cursor.at += 1;
            Entity {
                name: String::new(),
                args: cursor.list(0).map_err(|e| format!("#{id}: {e}"))?,
            }
        } else {
            let name = cursor.word().to_ascii_uppercase();
            if name.is_empty() {
                return Err(format!("#{id}: the entity has no name"));
            }
            cursor.skip_space();
            if cursor.peek() != Some(b'(') {
                return Err(format!("#{id}: {name} has no arguments"));
            }
            cursor.at += 1;
            Entity {
                name,
                args: cursor.list(0).map_err(|e| format!("#{id}: {e}"))?,
            }
        };
        args_left = cursor.args_left;
        if map.insert(id, entity).is_some() {
            return Err(format!("#{id} is defined twice"));
        }
    }
    Ok(map)
}

/// The nanometres of a unit of length named by its entity.
fn unit_nm(entity: &Entity) -> Option<f64> {
    let parts: Vec<(&str, &[Arg])> = if entity.name.is_empty() {
        entity
            .args
            .iter()
            .filter_map(|a| match a {
                Arg::Typed(n, v) => Some((n.as_str(), v.as_slice())),
                _ => None,
            })
            .collect()
    } else {
        vec![(entity.name.as_str(), entity.args.as_slice())]
    };
    if !parts.iter().any(|(n, _)| *n == "LENGTH_UNIT") {
        return None;
    }
    for (name, args) in &parts {
        if *name == "SI_UNIT" {
            let prefix = match args.first() {
                Some(Arg::Enum(p)) => p.as_str(),
                _ => "",
            };
            return Some(match prefix {
                "MILLI" => 1.0e6,
                "CENTI" => 1.0e7,
                "MICRO" => 1.0e3,
                "KILO" => 1.0e12,
                "" => 1.0e9,
                _ => return None,
            });
        }
        if *name == "CONVERSION_BASED_UNIT" {
            if let Some(Arg::Text(t)) = args.first() {
                return match t.to_ascii_uppercase().as_str() {
                    "INCH" => Some(25.4e6),
                    "FOOT" => Some(304.8e6),
                    "MILLIMETRE" | "MILLIMETER" => Some(1.0e6),
                    _ => None,
                };
            }
        }
    }
    None
}

/// The units that the representation contexts of the file assign to their coordinates.
fn context_units(map: &BTreeMap<usize, Entity>) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for e in map.values() {
        for a in &e.args {
            let Arg::Typed(name, values) = a else {
                continue;
            };
            if name == "GLOBAL_UNIT_ASSIGNED_CONTEXT" {
                if let Some(Arg::List(units)) = values.first() {
                    out.extend(units.iter().filter_map(|u| match u {
                        Arg::Ref(r) => Some(*r),
                        _ => None,
                    }));
                }
            }
        }
    }
    out
}

/// The unit of length of the file in nanometres: the one its representation contexts assign, or
/// the one it names when no context says, millimetres when it names none. A file with several
/// units of length is refused, since its coordinates are read with one.
fn length_unit(map: &BTreeMap<usize, Entity>) -> Result<f64, String> {
    let assigned = context_units(map);
    let of_contexts = assigned
        .iter()
        .any(|id| map.get(id).and_then(unit_nm).is_some());
    let mut found: Option<f64> = None;
    for (id, e) in map {
        if of_contexts && !assigned.contains(id) {
            continue;
        }
        let names_length = e.name == "LENGTH_UNIT"
            || e.name == "SI_UNIT"
            || e.name == "CONVERSION_BASED_UNIT"
            || e.args
                .iter()
                .any(|a| matches!(a, Arg::Typed(n, _) if n == "LENGTH_UNIT"));
        if names_length {
            if let Some(nm) = unit_nm(e) {
                if found.is_some_and(|other| other != nm) {
                    return Err(format!(
                        "#{id}: the file has several units of length, and only one can be read"
                    ));
                }
                found = Some(nm);
                continue;
            }
            if e.args
                .iter()
                .any(|a| matches!(a, Arg::Typed(n, _) if n == "LENGTH_UNIT"))
            {
                return Err(format!(
                    "#{id}: the unit of length is not one this reader knows"
                ));
            }
        }
    }
    Ok(found.unwrap_or(1.0e6))
}

/// The radians of one unit of the angles of the file: degrees when it names them.
fn angle_unit(map: &BTreeMap<usize, Entity>) -> f64 {
    let degrees = map.values().any(|e| {
        let plane = e
            .args
            .iter()
            .any(|a| matches!(a, Arg::Typed(n, _) if n == "PLANE_ANGLE_UNIT"));
        plane
            && e.args.iter().any(|a| {
                matches!(a, Arg::Typed(n, v) if n == "CONVERSION_BASED_UNIT"
                    && matches!(v.first(), Some(Arg::Text(t)) if t.eq_ignore_ascii_case("DEGREE")))
            })
    });
    if degrees {
        TAU / 360.0
    } else {
        1.0
    }
}

struct Reader<'a> {
    map: &'a BTreeMap<usize, Entity>,
    unit_nm: f64,
    /// The radians of one unit of angle.
    angle: f64,
    /// The straight pieces of a whole turn of a circle.
    segments: u32,
    /// The limits of the B-spline curves and surfaces.
    spline: SplineLimits,
    /// The corners that the edges may still give: a file cannot ask for more than its triangles
    /// could use, however often it names an edge.
    corners_left: Cell<usize>,
    /// The corners that the loops of the face being read have given so far.
    face_corners: Cell<usize>,
    /// The most corners of one face, and the time the whole reading may take.
    max_face_corners: usize,
    started: std::time::Instant,
    max_ms: u64,
    /// The whole ball or torus that the last face read was, for the exact values of a solid that
    /// is nothing else.
    round: RefCell<Option<Round>>,
    /// Whether a face on a surface of revolution or of linear extrusion was read, whose sense and
    /// parametrisation are only checked against files written for the tests.
    swept: Cell<bool>,
}

/// Which side of its faces the material of a shell lies on, as the shell says.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// The shell is the outer one of a solid (not a void).
    outer: bool,
    /// The shell is an `ORIENTED_CLOSED_SHELL` turned round (`.F.`).
    reversed: bool,
    /// Whether the sense of the face and of the shell are both said as `.T.` or `.F.`.
    known: bool,
}

/// Whether the normal of a whole ball or torus points away from its material, as the outer shell of
/// a solid needs, or the file leaves the side undecided or on the wrong side (refused).
fn check_side(what: &str, sense: bool, side: Side) -> Result<(), String> {
    if !side.known {
        return Err(step_round::side_refused(&format!(
            "the sense of the face or of the shell is not said as .T. or .F., so the side of the material of the {what} is not known"
        )));
    }
    let away = sense != side.reversed;
    if side.outer && !away {
        return Err(step_round::side_refused(&format!(
            "the normal of the face turns towards the inside of the {what} (the sense of the face is {} and the shell is {}), so the material of the solid would lie outside it, without end; the file may be turned inside out, and that is not guessed",
            if sense { ".T." } else { ".F." },
            if side.reversed { "reversed" } else { "not reversed" }
        )));
    }
    Ok(())
}

/// The names of the surfaces, curves and solids that are known and are not read, for the messages.
const SURFACES: [&str; 12] = [
    "CYLINDRICAL_SURFACE",
    "CONICAL_SURFACE",
    "SPHERICAL_SURFACE",
    "TOROIDAL_SURFACE",
    "SURFACE_OF_REVOLUTION",
    "SURFACE_OF_LINEAR_EXTRUSION",
    "B_SPLINE_SURFACE_WITH_KNOTS",
    "RATIONAL_B_SPLINE_SURFACE",
    "BEZIER_SURFACE",
    "DEGENERATE_TOROIDAL_SURFACE",
    "OFFSET_SURFACE",
    "ELLIPTIC_CYLINDER_SURFACE",
];

impl Reader<'_> {
    fn in_time(&self) -> Result<(), String> {
        if self.started.elapsed().as_millis() > u128::from(self.max_ms) {
            return Err(format!(
                "the reading took longer than the {} ms that the settings allow (max_ms)",
                self.max_ms
            ));
        }
        Ok(())
    }

    fn entity(&self, id: usize) -> Result<&Entity, String> {
        self.map
            .get(&id)
            .ok_or_else(|| format!("#{id} is used but never defined"))
    }

    fn typed(&self, id: usize, names: &[&str]) -> Result<&Entity, String> {
        let e = self.entity(id)?;
        if names.contains(&e.name.as_str()) {
            Ok(e)
        } else {
            Err(format!(
                "#{id} is {} where {} was expected",
                if e.name.is_empty() {
                    "an entity of several names"
                } else {
                    &e.name
                },
                names.join(" or ")
            ))
        }
    }

    fn reference(args: &[Arg], at: usize, id: usize, name: &str) -> Result<usize, String> {
        match args.get(at) {
            Some(Arg::Ref(r)) => Ok(*r),
            _ => Err(format!(
                "#{id} {name}: argument {} is not a reference",
                at + 1
            )),
        }
    }

    fn references(args: &[Arg], at: usize, id: usize, name: &str) -> Result<Vec<usize>, String> {
        match args.get(at) {
            Some(Arg::List(items)) => items
                .iter()
                .map(|a| match a {
                    Arg::Ref(r) => Ok(*r),
                    _ => Err(format!(
                        "#{id} {name}: a list holds something that is not a reference"
                    )),
                })
                .collect(),
            _ => Err(format!("#{id} {name}: argument {} is not a list", at + 1)),
        }
    }

    fn flag(args: &[Arg], at: usize) -> bool {
        // a missing or unknown flag is the usual sense
        !matches!(args.get(at), Some(Arg::Enum(f)) if f == "F")
    }

    fn coordinates(&self, args: &[Arg], id: usize) -> Result<[f64; 3], String> {
        match args.get(1) {
            Some(Arg::List(v)) if v.len() == 3 => {
                let mut out = [0.0; 3];
                for (o, a) in out.iter_mut().zip(v) {
                    match a {
                        Arg::Num(n) => *o = *n,
                        _ => return Err(format!("#{id}: a coordinate is not a number")),
                    }
                }
                Ok(out)
            }
            _ => Err(format!("#{id}: a point needs three coordinates")),
        }
    }

    /// A point of the file in nanometres.
    fn point_nm(&self, id: usize) -> Result<P3, String> {
        let e = self.typed(id, &["CARTESIAN_POINT"])?;
        let c = self.coordinates(&e.args, id)?;
        let mut out = [0.0; 3];
        for (o, v) in out.iter_mut().zip(c) {
            let nm = (v * self.unit_nm).round();
            if !nm.is_finite() || nm.abs() > FAR_NM {
                return Err(format!("#{id}: a coordinate is too far from the origin"));
            }
            *o = nm + 0.0;
        }
        Ok(out)
    }

    fn direction(&self, id: usize) -> Result<P3, String> {
        let e = self.typed(id, &["DIRECTION"])?;
        let c = self.coordinates(&e.args, id)?;
        let length = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        if length <= 0.0 || !length.is_finite() {
            return Err(format!("#{id}: a direction has no length"));
        }
        Ok([c[0] / length, c[1] / length, c[2] / length])
    }

    fn vertex(&self, id: usize) -> Result<P3, String> {
        let e = self.typed(id, &["VERTEX_POINT"])?;
        let p = Self::reference(&e.args, 1, id, "VERTEX_POINT")?;
        self.point_nm(p)
    }

    /// Whether an argument says `.T.` or `.F.`.
    fn said(args: &[Arg], at: usize) -> bool {
        matches!(args.get(at), Some(Arg::Enum(f)) if f == "T" || f == "F")
    }

    /// The point of a loop that is a single vertex (`VERTEX_LOOP`), or `None` for any other loop.
    fn vertex_loop(&self, id: usize) -> Result<Option<P3>, String> {
        let e = self.entity(id)?;
        if e.name != "VERTEX_LOOP" {
            return Ok(None);
        }
        let v = Self::reference(&e.args, 1, id, "VERTEX_LOOP")?;
        self.vertex(v).map(Some)
    }

    /// The name of the curve of an edge, looking through a `SURFACE_CURVE` to the curve in space.
    fn curve_name(&self, edge: usize) -> Result<String, String> {
        let ee = self.typed(edge, &["EDGE_CURVE"])?;
        let curve = Self::reference(&ee.args, 3, edge, "EDGE_CURVE")?;
        let c = self.entity(curve)?;
        if matches!(
            c.name.as_str(),
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE"
        ) {
            let inner = Self::reference(&c.args, 1, curve, &c.name)?;
            return Ok(self.entity(inner)?.name.clone());
        }
        Ok(c.name.clone())
    }

    /// The edges of an `EDGE_LOOP` as the edge and whether it is walked the way it runs.
    fn loop_edges(&self, id: usize) -> Result<Vec<(usize, bool)>, String> {
        let e = self.typed(id, &["EDGE_LOOP"])?;
        let mut out = Vec::new();
        for o in Self::references(&e.args, 1, id, "EDGE_LOOP")? {
            let oe = self.typed(o, &["ORIENTED_EDGE"])?;
            let edge = Self::reference(&oe.args, 3, o, "ORIENTED_EDGE")?;
            if !Self::said(&oe.args, 4) {
                return Err(format!(
                    "#{o}: the edge is not said to be walked as .T. or .F."
                ));
            }
            out.push((edge, Self::flag(&oe.args, 4)));
        }
        Ok(out)
    }

    /// Counts the corners a loop gives against what the face and the whole file may have, and
    /// looks at the time.
    fn take_corners(&self, count: usize, id: usize) -> Result<(), String> {
        let of_face = self.face_corners.get().saturating_add(count);
        self.face_corners.set(of_face);
        if of_face > self.max_face_corners {
            return Err(format!(
                "#{id}: the loops of the face have more than the {} corners of a face that the settings allow",
                self.max_face_corners
            ));
        }
        let left = self
            .corners_left
            .get()
            .checked_sub(count)
            .ok_or("the file has more corners than the triangles that the settings allow")?;
        self.corners_left.set(left);
        if self.started.elapsed().as_millis() > u128::from(self.max_ms) {
            return Err(format!(
                "the reading took longer than the {} ms that the settings allow (max_ms)",
                self.max_ms
            ));
        }
        Ok(())
    }

    /// The corners of a loop in the order it is walked.
    fn loop_points(&self, id: usize) -> Result<Vec<P3>, String> {
        let e = self.entity(id)?;
        match e.name.as_str() {
            "POLY_LOOP" => {
                let points = Self::references(&e.args, 1, id, "POLY_LOOP")?;
                if points.len() > self.max_face_corners {
                    return Err(format!(
                        "#{id}: the loop has more than the {} corners of a face that the settings allow",
                        self.max_face_corners
                    ));
                }
                self.take_corners(points.len(), id)?;
                points.into_iter().map(|p| self.point_nm(p)).collect()
            }
            "EDGE_LOOP" => {
                let oriented = Self::references(&e.args, 1, id, "EDGE_LOOP")?;
                let mut corners: Vec<P3> = Vec::new();
                let mut last_end: Option<P3> = None;
                for o in oriented {
                    let oe = self.typed(o, &["ORIENTED_EDGE"])?;
                    let edge = Self::reference(&oe.args, 3, o, "ORIENTED_EDGE")?;
                    let forward = Self::flag(&oe.args, 4);
                    let mut along = self.edge_points(edge)?;
                    if !forward {
                        along.reverse();
                    }
                    let (Some(start), Some(end)) = (along.first().copied(), along.pop()) else {
                        return Err(format!("#{edge}: the edge has no ends"));
                    };
                    if let Some(previous) = last_end {
                        if previous != start {
                            return Err(format!(
                                "#{id}: the edges of the loop do not meet end to end"
                            ));
                        }
                    }
                    self.take_corners(along.len(), id)?;
                    corners.append(&mut along);
                    last_end = Some(end);
                }
                if corners.first().copied() != last_end {
                    return Err(format!("#{id}: the loop is not closed"));
                }
                Ok(corners)
            }
            other => Err(format!(
                "#{id}: a bound of {} is not read, only EDGE_LOOP and POLY_LOOP",
                if other.is_empty() {
                    "several names"
                } else {
                    other
                }
            )),
        }
    }

    /// The corners of an edge from its first vertex to its second: the two of a straight edge,
    /// and the pieces of an arc of a circle or of an ellipse.
    fn edge_points(&self, edge: usize) -> Result<Vec<P3>, String> {
        let ee = self.typed(edge, &["EDGE_CURVE"])?;
        let a = self.vertex(Self::reference(&ee.args, 1, edge, "EDGE_CURVE")?)?;
        let b = self.vertex(Self::reference(&ee.args, 2, edge, "EDGE_CURVE")?)?;
        let mut curve = Self::reference(&ee.args, 3, edge, "EDGE_CURVE")?;
        let mut c = self.entity(curve)?;
        // a curve that also says how it runs on its surfaces: the curve in space is its second
        // argument
        if matches!(
            c.name.as_str(),
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE"
        ) {
            curve = Self::reference(&c.args, 1, curve, &c.name)?;
            c = self.entity(curve)?;
        }
        if spline::is_curve(c) {
            return self
                .spline_edge_points(curve, a, b, Self::flag(&ee.args, 4))
                .map_err(|e| format!("#{edge}: {e}"));
        }
        match c.name.as_str() {
            "LINE" => Ok(vec![a, b]),
            "CIRCLE" => {
                let placement = Self::reference(&c.args, 1, curve, "CIRCLE")?;
                let radius = self.length(&c.args, 2, curve)?;
                let frame = self.frame(placement)?;
                // whether the edge goes the way its curve does
                let with_axis = Self::flag(&ee.args, 4);
                step_curved::arc_points(&frame, radius, a, b, with_axis, self.segments)
                    .map_err(|e| format!("#{edge}: {e}"))
            }
            "ELLIPSE" => {
                let placement = Self::reference(&c.args, 1, curve, "ELLIPSE")?;
                let semi = (
                    self.length(&c.args, 2, curve)?,
                    self.length(&c.args, 3, curve)?,
                );
                let frame = self.frame(placement)?;
                let with_axis = Self::flag(&ee.args, 4);
                step_curved::ellipse_points(&frame, semi, a, b, with_axis, self.segments)
                    .map_err(|e| format!("#{edge}: {e}"))
            }
            other => Err(format!(
                "#{edge}: the edge lies on {}, and only straight, circular and elliptical edges are read",
                if other.is_empty() { "a curve" } else { other }
            )),
        }
    }

    /// A length that is an argument of an entity, in nanometres.
    fn length(&self, args: &[Arg], at: usize, id: usize) -> Result<f64, String> {
        match args.get(at) {
            Some(Arg::Num(n)) if (n * self.unit_nm).abs() <= FAR_NM => Ok(n * self.unit_nm),
            _ => Err(format!("#{id}: argument {} is not a length", at + 1)),
        }
    }

    /// The place and the directions of an `AXIS2_PLACEMENT_3D`.
    fn frame(&self, id: usize) -> Result<Frame, String> {
        let p = self.typed(id, &["AXIS2_PLACEMENT_3D"])?;
        let origin = self.point_nm(Self::reference(&p.args, 1, id, "AXIS2_PLACEMENT_3D")?)?;
        let direction = |at: usize| match p.args.get(at) {
            Some(Arg::Ref(r)) => self.direction(*r).map(Some),
            _ => Ok(None),
        };
        Frame::new(origin, direction(2)?, direction(3)?)
            .ok_or_else(|| format!("#{id}: the two directions of the placement are one"))
    }

    /// The axis of a cylinder or a cone, its radius at the origin of the axis and how much the
    /// radius grows for each unit of height.
    fn curved_surface(&self, surface: usize) -> Result<(Frame, f64, f64), String> {
        let e = self.entity(surface)?;
        let placement = Self::reference(&e.args, 1, surface, &e.name)?;
        let radius = self.length(&e.args, 2, surface)?;
        let slope = if e.name == "CONICAL_SURFACE" {
            match e.args.get(3) {
                Some(Arg::Num(a)) if (a * self.angle).abs() < TAU / 4.0 => (a * self.angle).tan(),
                _ => return Err(format!("#{surface}: the angle of the cone is not one")),
            }
        } else {
            0.0
        };
        Ok((self.frame(placement)?, radius, slope))
    }

    /// The normal of the plane of a face, or an error naming what the surface is.
    fn plane_normal(&self, surface: usize, face: usize) -> Result<P3, String> {
        let e = self.entity(surface)?;
        if e.name != "PLANE" {
            let kind = if SURFACES.contains(&e.name.as_str()) {
                e.name.as_str()
            } else if e.name.is_empty() {
                "a surface of several names"
            } else {
                e.name.as_str()
            };
            return Err(format!(
                "#{face}: the face lies on {kind} (#{surface}), and only planes, cylinders, \
                 cones, spheres and whole tori are read"
            ));
        }
        let placement = Self::reference(&e.args, 1, surface, "PLANE")?;
        let p = self.typed(placement, &["AXIS2_PLACEMENT_3D"])?;
        let axis = Self::reference(&p.args, 2, placement, "AXIS2_PLACEMENT_3D")?;
        self.direction(axis)
    }
}

fn newell(points: &[P3]) -> P3 {
    let mut n = [0.0f64; 3];
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

fn norm(v: P3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Adds the triangles of one face to the builder of its shell.
fn add_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    faces_seen: &mut usize,
    limits: &StepLimits,
    side: Side,
) -> Result<(), String> {
    *faces_seen += 1;
    r.face_corners.set(0);
    if r.started.elapsed().as_millis() > u128::from(r.max_ms) {
        return Err(format!(
            "the reading took longer than the {} ms that the settings allow (max_ms)",
            r.max_ms
        ));
    }
    if *faces_seen > limits.max_faces {
        return Err(format!(
            "the file has more than the {} faces that the settings allow",
            limits.max_faces
        ));
    }
    let e = r.typed(id, &["ADVANCED_FACE", "FACE_SURFACE", "FACE"])?;
    let bounds = Reader::references(&e.args, 1, id, &e.name)?;
    let sense = if e.name == "FACE" {
        true
    } else {
        Reader::flag(&e.args, 3)
    };
    let surface = if e.name == "FACE" {
        None
    } else {
        Some(Reader::reference(&e.args, 2, id, &e.name)?)
    };
    if let Some(s) = surface {
        let kind = r.entity(s)?.name.clone();
        if kind == "CYLINDRICAL_SURFACE" || kind == "CONICAL_SURFACE" {
            return add_curved_face(r, b, id, s, &bounds, sense)
                .map_err(|e| format!("#{id}: the face on a {kind} (#{s}): {e}"));
        }
        let side = Side {
            known: side.known && Reader::said(&e.args, 3),
            ..side
        };
        if kind == "SPHERICAL_SURFACE" {
            return add_sphere_face(r, b, id, s, &bounds, sense, side)
                .map_err(|e| format!("#{id}: the face on a {kind} (#{s}): {e}"));
        }
        if kind == "TOROIDAL_SURFACE" {
            return add_torus_face(r, b, id, s, &bounds, sense, side)
                .map_err(|e| format!("#{id}: the face on a {kind} (#{s}): {e}"));
        }
        if kind == "SURFACE_OF_REVOLUTION" || kind == "SURFACE_OF_LINEAR_EXTRUSION" {
            spline::add_swept_face(r, b, id, s, &bounds, sense, limits)
                .map_err(|e| format!("#{id}: the face on a {kind} (#{s}): {e}"))?;
            r.swept.set(true);
            return Ok(());
        }
        if spline::is_surface(r.entity(s)?) {
            let what = if kind.is_empty() {
                "a B-spline surface of several names"
            } else {
                kind.as_str()
            };
            return spline::add_spline_face(r, b, id, s, &bounds, sense, limits)
                .map_err(|e| format!("#{id}: the face on {what} (#{s}): {e}"));
        }
    }
    let plane = match surface {
        Some(s) => Some(r.plane_normal(s, id)?),
        None => None,
    };
    let mut loops: Vec<(bool, Vec<P3>)> = Vec::new();
    for bound in bounds {
        let be = r.typed(bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
        let outer = be.name == "FACE_OUTER_BOUND";
        let l = Reader::reference(&be.args, 1, bound, &be.name)?;
        let mut points = r.loop_points(l)?;
        if !Reader::flag(&be.args, 2) {
            points.reverse();
        }
        // a closing corner repeated at the end of a polygon is the same corner
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 {
            return Err(format!(
                "#{id}: a bound of the face has fewer than three corners"
            ));
        }
        loops.push((outer, points));
    }
    if loops.is_empty() {
        return Err(format!("#{id}: the face has no bounds"));
    }
    // the outer bound is the one that says so, or else the one with the most area
    let outer_at = loops.iter().position(|(o, _)| *o).unwrap_or_else(|| {
        (0..loops.len())
            .max_by(|&i, &j| norm(newell(&loops[i].1)).total_cmp(&norm(newell(&loops[j].1))))
            .unwrap_or(0)
    });
    let outer_normal = newell(&loops[outer_at].1);
    let size = norm(outer_normal);
    if size <= 0.0 || !size.is_finite() {
        return Err(format!("#{id}: the face has no area"));
    }
    let unit = [
        outer_normal[0] / size,
        outer_normal[1] / size,
        outer_normal[2] / size,
    ];
    let origin = loops[outer_at].1[0];
    for (_, points) in &loops {
        for p in points {
            let d = (p[0] - origin[0]) * unit[0]
                + (p[1] - origin[1]) * unit[1]
                + (p[2] - origin[2]) * unit[2];
            if d.abs() > FLAT_NM {
                return Err(format!("#{id}: the face is not flat"));
            }
        }
    }
    let normal = match plane {
        Some(n) => {
            let n = if sense { n } else { [-n[0], -n[1], -n[2]] };
            // the plane and the corners must agree on the direction of the face
            if n[0] * unit[0] + n[1] * unit[1] + n[2] * unit[2] == 0.0 {
                return Err(format!(
                    "#{id}: the plane of the face is not the plane of its corners"
                ));
            }
            n
        }
        None => unit,
    };
    let mut region: Vec<Loop> = Vec::new();
    for (i, (_, points)) in loops.iter().enumerate() {
        let ids = b.ring(points);
        let role = if i == outer_at {
            Role::Boundary
        } else {
            Role::Cut
        };
        region.push(Loop::new(ids, role, &format!("a bound of the face #{id}")));
    }
    b.plane(&region, normal).map_err(|e| format!("#{id}: {e}"))
}

/// Adds the triangles of a face on a cylinder or a cone.
fn add_curved_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surface: usize,
    bounds: &[usize],
    sense: bool,
) -> Result<(), String> {
    let (frame, radius, slope) = r.curved_surface(surface)?;
    let mut loops: Vec<Vec<Corner>> = Vec::with_capacity(bounds.len());
    for &bound in bounds {
        let be = r.typed(bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
        let l = Reader::reference(&be.args, 1, bound, &be.name)?;
        let mut points = r.loop_points(l)?;
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let mut corners = Vec::with_capacity(points.len());
        for p in points {
            let (angle, radial, height) = frame.coordinates(p);
            if (radial - (radius + slope * height)).abs() > ON_NM {
                return Err(format!("a corner of #{id} is not on the surface"));
            }
            corners.push(Corner {
                id: b.vertex(p),
                angle: (radial > ON_NM).then_some(angle),
                height,
            });
        }
        loops.push(corners);
    }
    let widest = 2.5 * TAU / f64::from(r.segments.max(3));
    for [one, two, three] in step_curved::band(&loops, widest)? {
        // the pieces face away from the axis; a face of the other sense faces towards it
        let (two, three) = if sense { (two, three) } else { (three, two) };
        b.triangle(one, two, three).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Adds the triangles of a face on a sphere: a cap bounded by one circle about the axis of the
/// sphere, or the zone between two such circles.
fn add_sphere_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surface: usize,
    bounds: &[usize],
    sense: bool,
    side: Side,
) -> Result<(), String> {
    let e = r.entity(surface)?;
    let placement = Reader::reference(&e.args, 1, surface, &e.name)?;
    let radius = r.length(&e.args, 2, surface)?;
    if radius <= ON_NM {
        return Err(format!("#{surface}: the sphere has no radius"));
    }
    let frame = r.frame(placement)?;
    // a face whose only bound is one vertex is the whole sphere but for that point
    if let [bound] = bounds {
        let be = r.typed(*bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
        let l = Reader::reference(&be.args, 1, *bound, &be.name)?;
        if let Some(p) = r.vertex_loop(l)? {
            let (angle, radial, height) = frame.coordinates(p);
            if (radial.hypot(height) - radius).abs() > ON_NM {
                return Err(step_round::round_refused(
                    "the vertex that is the only bound is not on the sphere, so the bound does not say that the face is the whole sphere",
                ));
            }
            let start = if radial > ON_NM { angle } else { 0.0 };
            return whole_ball(r, b, &frame, radius, start, sense, side);
        }
    }
    let mut loops: Vec<Vec<Corner>> = Vec::with_capacity(bounds.len());
    let mut places: Vec<Vec<P3>> = Vec::with_capacity(bounds.len());
    for &bound in bounds {
        let be = r.typed(bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
        let l = Reader::reference(&be.args, 1, bound, &be.name)?;
        let mut points = r.loop_points(l)?;
        // the side of a circle that the face takes depends on the way it is walked
        if !Reader::flag(&be.args, 2) {
            points.reverse();
        }
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let mut corners = Vec::with_capacity(points.len());
        for &p in &points {
            let (angle, radial, height) = frame.coordinates(p);
            if (radial.hypot(height) - radius).abs() > ON_NM {
                return Err(format!("a corner of #{id} is not on the surface"));
            }
            // the vertex is made once it is known what shape the face is
            corners.push(Corner {
                id: 0,
                angle: (radial > ON_NM).then_some(angle),
                height,
            });
        }
        loops.push(corners);
        places.push(points);
    }
    let widest = 2.5 * TAU / f64::from(r.segments.max(3));
    // a ball: the face has no bound but its seam, a half circle from one pole to the other that
    // is walked there and back
    if let Some(start) = step_curved::whole_sphere(&loops, radius) {
        return whole_ball(r, b, &frame, radius, start, sense, side);
    }
    for (corners, points) in loops.iter_mut().zip(&places) {
        for (corner, &p) in corners.iter_mut().zip(points) {
            corner.id = b.vertex(p);
        }
    }
    let triangles = step_curved::sphere_band(
        &frame,
        radius,
        &loops,
        sense,
        r.segments,
        widest,
        &mut |p| b.vertex(p),
    )?;
    for [one, two, three] in triangles {
        // the pieces face away from the centre; a face of the other sense faces towards it
        let (two, three) = if sense { (two, three) } else { (three, two) };
        b.triangle(one, two, three).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Adds the triangles of a whole ball, if the sense of its face and of its shell put the material
/// inside it.
fn whole_ball(
    r: &Reader<'_>,
    b: &mut Builder,
    frame: &Frame,
    radius: f64,
    start: f64,
    sense: bool,
    side: Side,
) -> Result<(), String> {
    check_side("sphere", sense, side)?;
    let triangles =
        step_curved::sphere_whole(frame, radius, start, r.segments, &mut |p| b.vertex(p));
    for [one, two, three] in triangles {
        b.triangle(one, two, three).map_err(|e| e.to_string())?;
    }
    *r.round.borrow_mut() = Some(Round {
        frame: *frame,
        shape: RoundShape::Ball { radius_nm: radius },
    });
    Ok(())
}

/// The first corner of the four seam edges of a whole torus, checked: the loop walks one circle
/// round the axis and one circle round the tube, then each backwards (`a b a' b'`), and every
/// corner lies on the torus.
fn torus_seam(
    r: &Reader<'_>,
    frame: &Frame,
    (major, minor): (f64, f64),
    l: usize,
) -> Result<P3, String> {
    let edges = r.loop_edges(l).map_err(|e| step_round::round_refused(&e))?;
    let &[(a, fa), (c, fc), (a2, fa2), (c2, fc2)] = edges.as_slice() else {
        return Err(step_round::round_refused(&format!(
            "the bound has {} edges and only the four seam edges of a whole torus are read, so a part of a torus is refused (it has two sides that the file does not tell apart)",
            edges.len()
        )));
    };
    if a != a2 || c != c2 || a == c || fa == fa2 || fc == fc2 {
        return Err(step_round::round_refused(
            "the four edges of the bound are not the two seams of a torus, each walked there and back (a, b, a reversed, b reversed)",
        ));
    }
    let (mut round_axis, mut round_tube) = (false, false);
    for edge in [a, c] {
        let curve = r
            .curve_name(edge)
            .map_err(|e| step_round::round_refused(&e))?;
        if curve != "CIRCLE" {
            return Err(step_round::round_refused(&format!(
                "#{edge}: a seam of the torus lies on {}, and only circles are read",
                if curve.is_empty() {
                    "a curve"
                } else {
                    curve.as_str()
                }
            )));
        }
        let points = r.edge_points(edge)?;
        let (mut level, mut meridian) = (true, true);
        let Some(&begin) = points.first() else {
            return Err(step_round::round_refused("a seam edge has no corners"));
        };
        let (angle0, radial0, height0) = frame.coordinates(begin);
        for p in &points {
            let (angle, radial, height) = frame.coordinates(*p);
            if !step_round::on_torus(radial, height, major, minor) {
                return Err(step_round::round_refused(&format!(
                    "#{edge}: a corner of a seam is not on the torus"
                )));
            }
            level &= (height - height0).abs() <= ON_NM && (radial - radial0).abs() <= ON_NM;
            let apart = (angle - angle0).rem_euclid(TAU);
            meridian &= apart.min(TAU - apart) * radial <= ON_NM;
        }
        match (level, meridian) {
            (true, false) => round_axis = true,
            (false, true) => round_tube = true,
            _ => {
                return Err(step_round::round_refused(&format!(
                    "#{edge}: a seam of the torus is neither a circle round the axis nor a circle round the tube"
                )))
            }
        }
    }
    if !round_axis || !round_tube {
        return Err(step_round::round_refused(
            "the two seams are both round the axis or both round the tube, so they do not cut the torus open into one piece",
        ));
    }
    // the corners also tell whether the edges meet end to end and close
    let corners = r.loop_points(l)?;
    corners
        .first()
        .copied()
        .ok_or_else(|| step_round::round_refused("the bound has no corners"))
}

/// Adds the triangles of a whole torus (a face on a `TOROIDAL_SURFACE` whose only bound is a vertex
/// of the surface or its four seam edges) if the sense of its face and of its shell put the
/// material inside the tube.
fn add_torus_face(
    r: &Reader<'_>,
    b: &mut Builder,
    id: usize,
    surface: usize,
    bounds: &[usize],
    sense: bool,
    side: Side,
) -> Result<(), String> {
    let e = r.entity(surface)?;
    let placement = Reader::reference(&e.args, 1, surface, &e.name)?;
    let major = r.length(&e.args, 2, surface)?;
    let minor = r.length(&e.args, 3, surface)?;
    if minor <= ON_NM || major - minor <= ON_NM {
        return Err(step_round::round_refused(
            "the torus has no tube or no hole (its minor radius must be positive and smaller than its major radius by more than ten microns), and only such a torus is read",
        ));
    }
    if major + minor > FAR_NM / 2.0 {
        return Err(step_round::round_refused(
            "the torus is larger than the files read can place",
        ));
    }
    let frame = r.frame(placement)?;
    let [bound] = bounds else {
        return Err(step_round::round_refused(&format!(
            "the face has {} bounds, and only a torus whose face has the one bound of the whole surface (a vertex on it, or its four seam edges) is read: a part of a torus has two sides that the file does not tell apart",
            bounds.len()
        )));
    };
    let be = r.typed(*bound, &["FACE_OUTER_BOUND", "FACE_BOUND"])?;
    let l = Reader::reference(&be.args, 1, *bound, &be.name)?;
    let first = match r.vertex_loop(l)? {
        Some(p) => p,
        None => torus_seam(r, &frame, (major, minor), l)?,
    };
    let (angle, radial, height) = frame.coordinates(first);
    if !step_round::on_torus(radial, height, major, minor) {
        return Err(step_round::round_refused(
            "the corner of the bound is not on the torus, so the bound does not say that the face is the whole torus",
        ));
    }
    check_side("torus", sense, side)?;
    let start = (angle, height.atan2(radial - major));
    let triangles = step_round::torus_whole(&frame, (major, minor), start, r.segments, &mut |p| {
        b.vertex(p)
    });
    for [one, two, three] in triangles {
        b.triangle(one, two, three)
            .map_err(|e| format!("#{id}: {e}"))?;
    }
    *r.round.borrow_mut() = Some(Round {
        frame,
        shape: RoundShape::Torus {
            major_nm: major,
            minor_nm: minor,
        },
    });
    Ok(())
}

/// The triangles of one shell, turned so that its normals point out of the material (`outward`)
/// or into a void (`!outward`).
fn shell_mesh(
    r: &Reader<'_>,
    shell: usize,
    outward: bool,
    faces_seen: &mut usize,
    triangles_left: &mut usize,
    limits: &StepLimits,
    ranges: &mut Vec<(usize, usize, usize)>,
) -> Result<Mesh, String> {
    let mut id = shell;
    let mut e = r.entity(id)?;
    let mut side = Side {
        outer: outward,
        reversed: false,
        known: true,
    };
    if e.name == "ORIENTED_CLOSED_SHELL" {
        side.reversed = !Reader::flag(&e.args, 3);
        side.known = Reader::said(&e.args, 3);
        id = Reader::reference(&e.args, 2, id, "ORIENTED_CLOSED_SHELL")?;
        e = r.entity(id)?;
    }
    match e.name.as_str() {
        "CLOSED_SHELL" => {}
        "OPEN_SHELL" | "ORIENTED_OPEN_SHELL" => {
            return Err(format!("#{id}: an open shell is not a solid"));
        }
        other => {
            return Err(format!(
                "#{id}: {} where a closed shell was expected",
                if other.is_empty() {
                    "an entity of several names"
                } else {
                    other
                }
            ));
        }
    }
    let faces = Reader::references(&e.args, 1, id, "CLOSED_SHELL")?;
    if faces.is_empty() {
        return Err(format!("#{id}: the shell has no faces"));
    }
    let mut builder = Builder::new(*triangles_left);
    for face in faces {
        let start = builder.triangle_count();
        add_face(r, &mut builder, face, faces_seen, limits, side)?;
        ranges.push((face, start, builder.triangle_count()));
    }
    let mut mesh = builder.finish();
    *triangles_left = triangles_left.saturating_sub(mesh.triangles.len());
    let volume = mesh.volume_nm3();
    if (volume < 0.0) == outward {
        for t in &mut mesh.triangles {
            t.swap(1, 2);
        }
    }
    Ok(mesh)
}

/// The names of the solids of a file that are not a boundary representation.
const OTHER_SOLIDS: [&str; 7] = [
    "SHELL_BASED_SURFACE_MODEL",
    "GEOMETRIC_SET",
    "GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION",
    "TESSELLATED_SOLID",
    "TESSELLATED_SHELL",
    "CSG_SOLID",
    "SWEPT_FACE_SOLID",
];

/// The solids of a STEP file with the unit read and the limits kept; see the module. Each solid
/// carries every name that the file gives it (see the module `names`).
pub fn read_step(text: &str, limits: &StepLimits) -> Result<Vec<Body>, String> {
    Ok(read_step_noted(text, limits)?.0)
}

/// The solids of `read_step` and whether any face of them lies on a `SURFACE_OF_REVOLUTION` or a
/// `SURFACE_OF_LINEAR_EXTRUSION`, whose sense and parametrisation have not been checked against
/// real files (only against files written for the tests), so that the report can say so.
pub fn read_step_noted(text: &str, limits: &StepLimits) -> Result<(Vec<Body>, bool), String> {
    let (bodies, notes) = read_step_with_notes(text, limits)?;
    Ok((bodies, notes.swept))
}

/// What a reading of a STEP file noted besides its solids, for the report to tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StepNotes {
    /// A face lies on a surface of revolution or of linear extrusion (see [`read_step_noted`]).
    pub swept: bool,
    /// A part was moved to a place that an occurrence of an assembly gives it (`StepLimits::place`
    /// on and at least one solid placed), by motions that have only been checked against files
    /// written for the tests.
    pub placed: bool,
}

/// The solids of `read_step` and the notes of the reading.
pub fn read_step_with_notes(
    text: &str,
    limits: &StepLimits,
) -> Result<(Vec<Body>, StepNotes), String> {
    let (solids, notes) = read_all(text, limits)?;
    Ok((solids.into_iter().map(|(b, _)| b).collect(), notes))
}

/// For each solid of `read_step`, in the same order, every name the file gives it and the name
/// that `read_step` shows for it (see the module `names`). A file that `read_step` refuses is
/// refused here with the same message.
pub fn read_step_names(text: &str, limits: &StepLimits) -> Result<Vec<StepNames>, String> {
    Ok(read_all(text, limits)?
        .0
        .into_iter()
        .map(|(b, _)| b.names.unwrap_or_default())
        .collect())
}

/// For each solid of `read_step`, in the same order, the exact volume, centre of mass and tensor of
/// inertia of its round shape when the solid is nothing but a whole ball (`SPHERICAL_SURFACE`) or a
/// whole torus (`TOROIDAL_SURFACE`) with no voids, and `None` for every other solid. The sides of
/// the faces are checked as `read_step` checks them, so a file that one refuses the other refuses.
pub fn read_step_exact(text: &str, limits: &StepLimits) -> Result<Vec<Option<ExactSolid>>, String> {
    Ok(read_all(text, limits)?
        .0
        .into_iter()
        .map(|(_, x)| x)
        .collect())
}

type Solid = (Body, Option<ExactSolid>);

/// Refuses a file whose solids name more faces than the limit, counting a face each time a solid
/// names it. A solid or a shell that names none counts as one, so the work stays within the limit.
fn check_faces(map: &BTreeMap<usize, Entity>, solids: &[usize], most: usize) -> Result<(), String> {
    fn list(arg: Option<&Arg>) -> &[Arg] {
        match arg {
            Some(Arg::List(v)) => v,
            _ => &[],
        }
    }
    let faces_of = |shell: Option<&Arg>| {
        let entity = |a: Option<&Arg>| match a {
            Some(Arg::Ref(r)) => map.get(r),
            _ => None,
        };
        let mut e = entity(shell);
        if let Some(oriented) = e.filter(|e| e.name == "ORIENTED_CLOSED_SHELL") {
            e = entity(oriented.args.get(2));
        }
        e.map_or(0, |e| list(e.args.get(1)).len()).max(1)
    };
    let mut total = 0usize;
    for id in solids {
        let Some(e) = map.get(id) else {
            continue;
        };
        total = total.saturating_add(faces_of(e.args.get(1)));
        if e.name == "BREP_WITH_VOIDS" {
            for void in list(e.args.get(2)) {
                total = total.saturating_add(faces_of(Some(void)));
                if total > most {
                    break;
                }
            }
        }
        if total > most {
            return Err(format!(
                "the file has more than the {most} faces that the settings allow"
            ));
        }
    }
    Ok(())
}

fn read_all(text: &str, limits: &StepLimits) -> Result<(Vec<Solid>, StepNotes), String> {
    if text.len() > limits.max_bytes {
        return Err(format!(
            "the file is larger than the {} KiB that the settings allow",
            limits.max_bytes / 1024
        ));
    }
    if !text.trim_start().starts_with("ISO-10303-21") {
        return Err("the file is not a STEP file (it does not start with ISO-10303-21)".to_owned());
    }
    let map = entities(text, limits)?;
    let reader = Reader {
        map: &map,
        unit_nm: length_unit(&map)?,
        angle: angle_unit(&map),
        segments: limits.segments_per_turn,
        spline: limits.spline,
        corners_left: Cell::new(limits.max_triangles.saturating_mul(6).saturating_add(64)),
        face_corners: Cell::new(0),
        max_face_corners: limits.max_face_corners,
        started: std::time::Instant::now(),
        max_ms: limits.max_ms,
        round: RefCell::new(None),
        swept: Cell::new(false),
    };
    let solids: Vec<usize> = map
        .iter()
        .filter(|(_, e)| {
            matches!(
                e.name.as_str(),
                "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" | "FACETED_BREP"
            )
        })
        .map(|(id, _)| *id)
        .collect();
    if solids.is_empty() {
        if let Some((id, e)) = map
            .iter()
            .find(|(_, e)| OTHER_SOLIDS.contains(&e.name.as_str()))
        {
            return Err(format!(
                "#{id}: {} is not a boundary representation, and only those are read",
                e.name
            ));
        }
        return Err(
            "the file has no solid (MANIFOLD_SOLID_BREP, BREP_WITH_VOIDS or FACETED_BREP)"
                .to_owned(),
        );
    }
    let mut bodies: Vec<Solid> = Vec::new();
    let (mut faces_seen, mut triangles_left) = (0usize, limits.max_triangles);
    // before the names, whose cost grows with the solids and the faces each one names
    check_faces(&map, &solids, limits.max_faces)?;
    let step_names = names::solid_names(&reader, &solids)?;
    let painted = style::face_colours(&map);
    let mapped = limits.place.then(|| mapped::Mapped::new(&reader));
    let mut mapped_bytes = 0usize;
    for (id, mut step_names) in solids.iter().copied().zip(step_names) {
        let e = &map[&id];
        *reader.round.borrow_mut() = None;
        // the places of mapped items, for a solid that no occurrence places
        if let Some(mapped) = mapped
            .as_ref()
            .filter(|_| step_names.occurrences.is_empty())
        {
            reader.in_time()?;
            for place in mapped.places(id) {
                mapped_bytes = mapped_bytes.saturating_add(place.path.len());
                if mapped_bytes > names::MAX_PATH_BYTES {
                    return Err(format!(
                        "the paths of the mapped items are longer than the {} MiB that the settings allow",
                        names::MAX_PATH_BYTES / (1024 * 1024)
                    ));
                }
                step_names.occurrences.push(place.path);
                step_names.placements.push(place.motion);
                step_names.placement_colours.push(place.colour);
            }
        }
        let faces_before = faces_seen;
        let name = step_names.label.clone();
        let outer = Reader::reference(&e.args, 1, id, &e.name)?;
        let mut parts = vec![(outer, true)];
        if e.name == "BREP_WITH_VOIDS" {
            for v in Reader::references(&e.args, 2, id, "BREP_WITH_VOIDS")? {
                parts.push((v, false));
            }
        }
        let mut mesh = Mesh::default();
        for (shell, outward) in parts {
            let mut ranges = Vec::new();
            let part = shell_mesh(
                &reader,
                shell,
                outward,
                &mut faces_seen,
                &mut triangles_left,
                limits,
                &mut ranges,
            )?;
            let first = mesh.triangles.len();
            step_names
                .face_colours
                .extend(ranges.iter().filter_map(|(face, start, end)| {
                    painted.get(face).map(|colour| names::FaceColour {
                        start: first + start,
                        end: first + end,
                        colour: *colour,
                    })
                }));
            let base = mesh.vertices.len() as u32;
            mesh.vertices.extend(part.vertices);
            mesh.triangles.extend(
                part.triangles
                    .iter()
                    .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
            );
        }
        step_names.triangles_read = mesh.triangles.len();
        // a solid that is one whole round face, and nothing else, has exact values
        let exact = if e.name == "MANIFOLD_SOLID_BREP" && faces_seen - faces_before == 1 {
            reader.round.take().map(|round| round.exact())
        } else {
            None
        };
        bodies.push((
            Body {
                name,
                mesh,
                names: Some(step_names),
            },
            exact,
        ));
    }
    let mut notes = StepNotes {
        swept: reader.swept.get(),
        placed: false,
    };
    if limits.place {
        let (placed, any) = place::place_solids(bodies, limits.max_triangles)?;
        notes.placed = any;
        return Ok((placed, notes));
    }
    Ok((bodies, notes))
}
