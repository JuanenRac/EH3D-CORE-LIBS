// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/vrml.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A reader of VRML 2.0 (`#VRML V2.0 utf8`, ISO/IEC 14772-1:1997), written from the
//! specification, for the shapes of a component: grouping nodes and `Transform`, `DEF` and `USE`,
//! `Shape` with the diffuse colour of its `Material`, `IndexedFaceSet`, `Box`, `Cylinder`, `Cone`
//! and `Sphere`. Nodes that draw nothing (viewpoints, lights, information) are passed over in
//! silence; nodes that would draw something and are not read are named in the notes.
//!
//! The text is parsed into a list of nodes first, where a `USE` is the number of a node already
//! complete, so a file cannot make a loop. Then the nodes are walked from the top, with a budget
//! of visits, so a file that uses a node again and again cannot take more than the limits.

use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::sin_cos;
use crate::triangulate::{self, Pt};
use crate::{
    ErrorKind, Format, Limits, Model, ModelError, Note, NoteKind, Part, MAX_COORDINATE_NM,
};

const HEADER: &str = "#VRML V2.0 utf8";
/// The deepest nesting that is ever followed, whatever the limits say, so the stack is safe.
const DEPTH_CAP: usize = 128;
/// The most notes that are kept.
const MAX_NOTES: usize = 32;

fn invalid(line: usize, what: impl Into<String>) -> ModelError {
    ModelError::new(ErrorKind::Invalid, format!("line {line}: {}", what.into()))
}

fn limit(what: impl Into<String>) -> ModelError {
    ModelError::new(ErrorKind::Limit, what)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token<'a> {
    Word(&'a str),
    Text(&'a str),
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
}

struct Lexer<'a> {
    text: &'a str,
    at: usize,
    line: usize,
    peeked: Option<Option<Token<'a>>>,
}

impl<'a> Lexer<'a> {
    fn read(&mut self) -> Result<Option<Token<'a>>, ModelError> {
        let bytes = self.text.as_bytes();
        // white space, commas and comments between the tokens
        while let Some(&b) = bytes.get(self.at) {
            if b == b'#' {
                while bytes
                    .get(self.at)
                    .is_some_and(|&c| c != b'\n' && c != b'\r')
                {
                    self.at += 1;
                }
            } else if b.is_ascii_whitespace() || b == b',' {
                if b == b'\n' {
                    self.line += 1;
                }
                self.at += 1;
            } else {
                break;
            }
        }
        let Some(&b) = bytes.get(self.at) else {
            return Ok(None);
        };
        let single = match b {
            b'{' => Some(Token::OpenBrace),
            b'}' => Some(Token::CloseBrace),
            b'[' => Some(Token::OpenBracket),
            b']' => Some(Token::CloseBracket),
            _ => None,
        };
        if let Some(token) = single {
            self.at += 1;
            return Ok(Some(token));
        }
        if b == b'"' {
            let start = self.at + 1;
            let mut i = start;
            loop {
                match bytes.get(i) {
                    None => return Err(invalid(self.line, "a text that is never closed")),
                    Some(b'"') => break,
                    Some(b'\\') => i += 2,
                    Some(&c) => {
                        if c == b'\n' {
                            self.line += 1;
                        }
                        i += 1;
                    }
                }
            }
            self.at = i + 1;
            // the quote and the first byte are ASCII, so both ends are between characters
            return Ok(Some(Token::Text(self.text.get(start..i).unwrap_or(""))));
        }
        let start = self.at;
        while bytes.get(self.at).is_some_and(|&c| {
            !(c.is_ascii_whitespace()
                || matches!(c, b',' | b'{' | b'}' | b'[' | b']' | b'"' | b'#'))
        }) {
            self.at += 1;
        }
        Ok(Some(Token::Word(
            self.text.get(start..self.at).unwrap_or(""),
        )))
    }

    fn peek(&mut self) -> Result<Option<Token<'a>>, ModelError> {
        if let Some(token) = self.peeked {
            return Ok(token);
        }
        let token = self.read()?;
        self.peeked = Some(token);
        Ok(token)
    }

    fn next(&mut self) -> Result<Token<'a>, ModelError> {
        let token = match self.peeked.take() {
            Some(token) => token,
            None => self.read()?,
        };
        token.ok_or_else(|| invalid(self.line, "the file ends in the middle of a node"))
    }

    fn word(&mut self) -> Result<&'a str, ModelError> {
        match self.next()? {
            Token::Word(w) => Ok(w),
            _ => Err(invalid(self.line, "a name was expected")),
        }
    }
}

#[derive(Debug, Default)]
enum Value {
    #[default]
    None,
    Numbers(Vec<f64>),
    Nodes(Vec<usize>),
    Bool(bool),
    Text,
}

#[derive(Debug)]
struct Node {
    kind: String,
    name: String,
    fields: BTreeMap<String, Value>,
}

impl Node {
    fn numbers(&self, field: &str) -> &[f64] {
        match self.fields.get(field) {
            Some(Value::Numbers(n)) => n,
            _ => &[],
        }
    }

    fn vector<const N: usize>(&self, field: &str, default: [f64; N]) -> [f64; N] {
        let n = self.numbers(field);
        match n.get(..N) {
            Some(first) => std::array::from_fn(|i| first[i]),
            None => default,
        }
    }

    fn nodes(&self, field: &str) -> &[usize] {
        match self.fields.get(field) {
            Some(Value::Nodes(n)) => n,
            _ => &[],
        }
    }

    fn flag(&self, field: &str, default: bool) -> bool {
        match self.fields.get(field) {
            Some(Value::Bool(b)) => *b,
            _ => default,
        }
    }
}

fn looks_numeric(word: &str) -> bool {
    word.bytes()
        .next()
        .is_some_and(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.'))
}

fn number(word: &str, line: usize) -> Result<f64, ModelError> {
    let hex = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"));
    let value = match hex {
        Some(digits) => u32::from_str_radix(digits, 16).ok().map(f64::from),
        None => word.parse::<f64>().ok(),
    };
    value.filter(|v| v.is_finite()).ok_or_else(|| {
        let shown: String = word.chars().take(30).collect();
        invalid(line, format!("{shown} is not a number"))
    })
}

struct Parser<'a, 'l> {
    lexer: Lexer<'a>,
    limits: &'l Limits,
    nodes: Vec<Node>,
    names: BTreeMap<String, usize>,
    prototypes: BTreeSet<String>,
    values: usize,
    started: std::time::Instant,
}

impl<'a> Parser<'a, '_> {
    fn line(&self) -> usize {
        self.lexer.line
    }

    fn count_value(&mut self) -> Result<(), ModelError> {
        self.values += 1;
        if self.started.elapsed().as_millis() > u128::from(self.limits.max_ms) {
            return Err(limit(format!(
                "the reading took more than {} ms (max_ms)",
                self.limits.max_ms
            )));
        }
        if self.values > self.limits.max_values {
            return Err(limit(format!(
                "more than {} numbers",
                self.limits.max_values
            )));
        }
        Ok(())
    }

    /// Passes over a block that starts with the bracket or brace that comes next.
    fn skip_block(&mut self) -> Result<(), ModelError> {
        let mut open = 0usize;
        loop {
            match self.lexer.next()? {
                Token::OpenBrace | Token::OpenBracket => open += 1,
                Token::CloseBrace | Token::CloseBracket => {
                    open = open
                        .checked_sub(1)
                        .ok_or_else(|| invalid(self.line(), "a bracket that was never opened"))?;
                }
                _ => {}
            }
            if open == 0 {
                return Ok(());
            }
        }
    }

    /// `PROTO`, `EXTERNPROTO` and `ROUTE`, whose keyword was just read. True when it was one.
    fn skip_declaration(&mut self, keyword: &str) -> Result<bool, ModelError> {
        match keyword {
            "PROTO" => {
                let name = self.lexer.word()?;
                self.prototypes.insert(name.to_owned());
                self.skip_block()?;
                self.skip_block()?;
            }
            "EXTERNPROTO" => {
                let name = self.lexer.word()?;
                self.prototypes.insert(name.to_owned());
                self.skip_block()?;
                if self.lexer.peek()? == Some(Token::OpenBracket) {
                    self.skip_block()?;
                } else {
                    self.lexer.next()?;
                }
            }
            "ROUTE" => {
                for _ in 0..3 {
                    self.lexer.word()?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The node that starts with `first`; `None` for `NULL`.
    fn node(&mut self, first: &'a str, depth: usize) -> Result<Option<usize>, ModelError> {
        if depth >= self.limits.max_depth.min(DEPTH_CAP) {
            return Err(limit(format!(
                "nodes nested more than {} deep",
                self.limits.max_depth.min(DEPTH_CAP)
            )));
        }
        match first {
            "NULL" => return Ok(None),
            "USE" => {
                let name = self.lexer.word()?;
                return match self.names.get(name) {
                    Some(&i) => Ok(Some(i)),
                    None => Err(invalid(
                        self.line(),
                        "USE of a name that no complete node has",
                    )),
                };
            }
            _ => {}
        }
        let (name, kind) = if first == "DEF" {
            let name = self.lexer.word()?;
            (name, self.lexer.word()?)
        } else {
            ("", first)
        };
        if self.lexer.next()? != Token::OpenBrace {
            return Err(invalid(self.line(), "a { was expected after the node type"));
        }
        let mut fields = BTreeMap::new();
        loop {
            let field = match self.lexer.next()? {
                Token::CloseBrace => break,
                Token::Word(w) => w,
                _ => return Err(invalid(self.line(), "a field name was expected")),
            };
            if self.skip_declaration(field)? {
                continue;
            }
            // the fields that a Script node declares for itself
            if matches!(field, "field" | "eventIn" | "eventOut" | "exposedField") {
                self.lexer.word()?;
                self.lexer.word()?;
                if matches!(field, "field" | "exposedField") {
                    self.value(depth)?;
                }
                continue;
            }
            let value = self.value(depth)?;
            fields.insert(field.to_owned(), value);
        }
        if self.nodes.len() >= self.limits.max_nodes {
            return Err(limit(format!("more than {} nodes", self.limits.max_nodes)));
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            kind: kind.to_owned(),
            name: name.chars().take(80).collect(),
            fields,
        });
        if !name.is_empty() {
            self.names.insert(name.to_owned(), index);
        }
        Ok(Some(index))
    }

    fn value(&mut self, depth: usize) -> Result<Value, ModelError> {
        match self.lexer.next()? {
            Token::Text(_) => Ok(Value::Text),
            Token::OpenBracket => {
                let mut numbers = Vec::new();
                let mut nodes = Vec::new();
                let mut texts = false;
                loop {
                    match self.lexer.next()? {
                        Token::CloseBracket => break,
                        Token::Text(_) => texts = true,
                        Token::Word(w) if looks_numeric(w) => {
                            self.count_value()?;
                            numbers.push(number(w, self.line())?);
                        }
                        Token::Word("TRUE" | "FALSE") => self.count_value()?,
                        Token::Word(w) => {
                            if let Some(i) = self.node(w, depth + 1)? {
                                self.count_value()?;
                                nodes.push(i);
                            }
                        }
                        _ => return Err(invalid(self.line(), "a value was expected in a list")),
                    }
                }
                Ok(if !numbers.is_empty() {
                    Value::Numbers(numbers)
                } else if texts {
                    Value::Text
                } else {
                    Value::Nodes(nodes)
                })
            }
            Token::Word(w) if looks_numeric(w) => {
                self.count_value()?;
                let mut numbers = vec![number(w, self.line())?];
                while let Some(Token::Word(w)) = self.lexer.peek()? {
                    if !looks_numeric(w) {
                        break;
                    }
                    self.lexer.next()?;
                    self.count_value()?;
                    numbers.push(number(w, self.line())?);
                }
                Ok(Value::Numbers(numbers))
            }
            Token::Word("TRUE") => Ok(Value::Bool(true)),
            Token::Word("FALSE") => Ok(Value::Bool(false)),
            Token::Word("IS") => {
                self.lexer.word()?;
                Ok(Value::None)
            }
            Token::Word(w) => Ok(match self.node(w, depth + 1)? {
                Some(i) => Value::Nodes(vec![i]),
                None => Value::None,
            }),
            _ => Err(invalid(self.line(), "a value was expected")),
        }
    }

    fn scene(&mut self) -> Result<Vec<usize>, ModelError> {
        let mut top = Vec::new();
        while self.lexer.peek()?.is_some() {
            let word = self.lexer.word()?;
            if self.skip_declaration(word)? {
                continue;
            }
            if let Some(i) = self.node(word, 0)? {
                if top.len() >= self.limits.max_nodes {
                    return Err(limit(format!("more than {} nodes", self.limits.max_nodes)));
                }
                top.push(i);
            }
        }
        Ok(top)
    }
}

/// A point goes to `m * p + t`.
#[derive(Debug, Clone, Copy)]
struct Motion {
    m: [[f64; 3]; 3],
    t: [f64; 3],
}

impl Motion {
    const IDENTITY: Motion = Motion {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| {
            self.m[i][0] * p[0] + self.m[i][1] * p[1] + self.m[i][2] * p[2] + self.t[i]
        })
    }

    /// This motion after `inner`: `inner` is applied first.
    fn after(&self, inner: &Motion) -> Motion {
        Motion {
            m: std::array::from_fn(|i| {
                std::array::from_fn(|j| (0..3).map(|k| self.m[i][k] * inner.m[k][j]).sum())
            }),
            t: self.apply(inner.t),
        }
    }

    fn translation(t: [f64; 3]) -> Motion {
        Motion {
            t,
            ..Motion::IDENTITY
        }
    }

    fn scale(s: [f64; 3]) -> Motion {
        let mut m = Motion::IDENTITY;
        for (i, row) in m.m.iter_mut().enumerate() {
            row[i] = s[i];
        }
        m
    }

    /// A turn of `angle` radians around an axis through the origin (an `SFRotation`).
    fn rotation([x, y, z, angle]: [f64; 4]) -> Motion {
        let length = (x * x + y * y + z * z).sqrt();
        if !(length > 1e-12 && length.is_finite()) {
            return Motion::IDENTITY;
        }
        let (x, y, z) = (x / length, y / length, z / length);
        let (s, c) = sin_cos(angle);
        let k = 1.0 - c;
        Motion {
            m: [
                [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
                [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
                [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
            ],
            t: [0.0; 3],
        }
    }

    fn mirrors(&self) -> bool {
        let m = &self.m;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
            < 0.0
    }
}

/// The motion of a `Transform` node: T C R SR S -SR -C, as the specification says.
fn transform_of(node: &Node) -> Motion {
    let centre: [f64; 3] = node.vector("center", [0.0; 3]);
    let translation: [f64; 3] = node.vector("translation", [0.0; 3]);
    let rotation: [f64; 4] = node.vector("rotation", [0.0, 0.0, 1.0, 0.0]);
    let scale: [f64; 3] = node.vector("scale", [1.0; 3]);
    let around: [f64; 4] = node.vector("scaleOrientation", [0.0, 0.0, 1.0, 0.0]);
    let back = [around[0], around[1], around[2], -around[3]];
    Motion::translation(translation)
        .after(&Motion::translation(centre))
        .after(&Motion::rotation(rotation))
        .after(&Motion::rotation(around))
        .after(&Motion::scale(scale))
        .after(&Motion::rotation(back))
        .after(&Motion::translation([-centre[0], -centre[1], -centre[2]]))
}

/// The faces of a shape in its own frame: the corners and, for each triangle, its colour when the
/// geometry gives one.
#[derive(Default)]
struct Surface {
    points: Vec<[f64; 3]>,
    triangles: Vec<([u32; 3], Option<[u8; 3]>)>,
}

struct Walker<'p> {
    nodes: &'p [Node],
    limits: &'p Limits,
    prototypes: &'p BTreeSet<String>,
    visits: usize,
    triangles: usize,
    vertices: usize,
    /// The numbers of the face sets copied so far, also those of a set that draws nothing.
    work: usize,
    started: std::time::Instant,
    parts: Vec<Part>,
    notes: Vec<Note>,
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rgb(c: &[f64]) -> [u8; 3] {
    [byte(c[0]), byte(c[1]), byte(c[2])]
}

impl Walker<'_> {
    fn note(&mut self, kind: NoteKind, detail: &str) {
        let detail: String = detail
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect();
        let note = Note { kind, detail };
        if self.notes.len() < MAX_NOTES && !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn in_time(&self) -> Result<(), ModelError> {
        if self.started.elapsed().as_millis() > u128::from(self.limits.max_ms) {
            return Err(limit(format!(
                "the reading took more than {} ms (max_ms)",
                self.limits.max_ms
            )));
        }
        Ok(())
    }

    fn child(&self, node: &Node, field: &str) -> Option<usize> {
        node.nodes(field).first().copied()
    }

    fn walk(&mut self, index: usize, motion: Motion, depth: usize) -> Result<(), ModelError> {
        let nodes = self.nodes;
        let Some(node) = nodes.get(index) else {
            return Ok(());
        };
        self.visits += 1;
        self.in_time()?;
        if self.visits > self.limits.max_nodes {
            return Err(limit(format!(
                "the nodes are used more than {} times",
                self.limits.max_nodes
            )));
        }
        if depth >= self.limits.max_depth.min(DEPTH_CAP) {
            return Err(limit("nodes used inside each other too deeply"));
        }
        let below = |walker: &mut Self, list: &[usize], motion: Motion| {
            list.iter()
                .try_for_each(|&i| walker.walk(i, motion, depth + 1))
        };
        match node.kind.as_str() {
            "Transform" => {
                let motion = motion.after(&transform_of(node));
                below(self, node.nodes("children"), motion)
            }
            "Group" | "Anchor" | "Billboard" | "Collision" => {
                below(self, node.nodes("children"), motion)
            }
            "Switch" => {
                let which = node.numbers("whichChoice").first().copied().unwrap_or(-1.0);
                if which >= 0.0 {
                    match node.nodes("choice").get(which as usize) {
                        Some(&i) => self.walk(i, motion, depth + 1),
                        None => Ok(()),
                    }
                } else {
                    Ok(())
                }
            }
            // the first level is the most detailed one
            "LOD" => match node.nodes("level").first() {
                Some(&i) => self.walk(i, motion, depth + 1),
                None => Ok(()),
            },
            "Shape" => self.shape(node, motion),
            "WorldInfo"
            | "Viewpoint"
            | "NavigationInfo"
            | "Background"
            | "Fog"
            | "DirectionalLight"
            | "PointLight"
            | "SpotLight"
            | "TimeSensor"
            | "TouchSensor"
            | "ProximitySensor"
            | "VisibilitySensor"
            | "PlaneSensor"
            | "SphereSensor"
            | "CylinderSensor"
            | "Script"
            | "PositionInterpolator"
            | "OrientationInterpolator"
            | "ColorInterpolator"
            | "CoordinateInterpolator"
            | "NormalInterpolator"
            | "ScalarInterpolator"
            | "Sound"
            | "AudioClip"
            | "Appearance"
            | "Material"
            | "Coordinate"
            | "Color"
            | "Normal"
            | "TextureCoordinate" => Ok(()),
            other => {
                // the name is cut first: a very long one must not be copied at every use
                let short: String = other.chars().take(60).collect();
                let named = if self.prototypes.contains(other) {
                    format!("PROTO {short}")
                } else {
                    short
                };
                self.note(NoteKind::SkippedNode, &named);
                Ok(())
            }
        }
    }

    fn shape(&mut self, node: &Node, motion: Motion) -> Result<(), ModelError> {
        let nodes = self.nodes;
        let mut colour = None;
        if let Some(appearance) = self.child(node, "appearance").and_then(|i| nodes.get(i)) {
            if let Some(material) = self
                .child(appearance, "material")
                .and_then(|i| nodes.get(i))
            {
                // 0.8 grey is the diffuse colour of a material that says none
                let c: [f64; 3] = material.vector("diffuseColor", [0.8; 3]);
                colour = Some(rgb(&c));
            }
            if self.child(appearance, "texture").is_some() {
                self.note(NoteKind::TextureIgnored, "");
            }
        }
        let Some(geometry) = self.child(node, "geometry").and_then(|i| nodes.get(i)) else {
            return Ok(());
        };
        let surface = match geometry.kind.as_str() {
            "IndexedFaceSet" => self.face_set(geometry)?,
            "Box" => box_surface(geometry.vector("size", [2.0; 3])),
            "Cylinder" => round_surface(
                self.limits.segments_per_turn,
                geometry.numbers("radius").first().copied().unwrap_or(1.0),
                geometry.numbers("height").first().copied().unwrap_or(2.0),
                false,
            ),
            "Cone" => round_surface(
                self.limits.segments_per_turn,
                geometry
                    .numbers("bottomRadius")
                    .first()
                    .copied()
                    .unwrap_or(1.0),
                geometry.numbers("height").first().copied().unwrap_or(2.0),
                true,
            ),
            "Sphere" => sphere_surface(
                self.limits.segments_per_turn,
                geometry.numbers("radius").first().copied().unwrap_or(1.0),
            ),
            other => {
                let other: String = other.chars().take(60).collect();
                self.note(NoteKind::SkippedNode, &other);
                return Ok(());
            }
        };
        self.add(&node.name, colour, surface, motion)
    }

    /// Places a surface and adds it to the model, one part for each of its colours.
    fn add(
        &mut self,
        name: &str,
        colour: Option<[u8; 3]>,
        surface: Surface,
        motion: Motion,
    ) -> Result<(), ModelError> {
        if surface.triangles.is_empty() {
            return Ok(());
        }
        self.triangles += surface.triangles.len();
        if self.triangles > self.limits.max_triangles {
            return Err(limit(format!(
                "more than {} triangles",
                self.limits.max_triangles
            )));
        }
        // a surface used again takes its corners again
        self.vertices += surface.points.len();
        if self.vertices > self.limits.max_triangles.saturating_mul(3) {
            return Err(limit("more corners than the triangles allowed could use"));
        }
        let unit = self.limits.vrml_unit_nm as f64;
        let mut placed = Vec::with_capacity(surface.points.len());
        for p in &surface.points {
            let q = motion.apply(*p);
            let mut point = [0i64; 3];
            for (slot, v) in point.iter_mut().zip(q) {
                let nm = v * unit;
                if !(nm.is_finite() && nm.abs() <= MAX_COORDINATE_NM as f64) {
                    return Err(ModelError::new(
                        ErrorKind::Invalid,
                        "a coordinate that is farther than a kilometre",
                    ));
                }
                *slot = nm.round() as i64;
            }
            placed.push(point);
        }
        let mirrored = motion.mirrors();
        let mut by_colour: BTreeMap<Option<[u8; 3]>, Vec<[u32; 3]>> = BTreeMap::new();
        for (mut t, own) in surface.triangles {
            if mirrored {
                t.swap(1, 2);
            }
            by_colour.entry(own.or(colour)).or_default().push(t);
        }
        for (colour, triangles) in by_colour {
            if self.parts.len() >= self.limits.max_parts {
                return Err(limit(format!(
                    "more than {} coloured parts",
                    self.limits.max_parts
                )));
            }
            let mut numbers = BTreeMap::new();
            let mut vertices = Vec::new();
            let triangles = triangles
                .into_iter()
                .map(|t| {
                    t.map(|old| {
                        *numbers.entry(old).or_insert_with(|| {
                            vertices.push(placed[old as usize]);
                            (vertices.len() - 1) as u32
                        })
                    })
                })
                .collect();
            self.parts.push(Part {
                name: name.to_owned(),
                colour,
                vertices,
                triangles,
            });
        }
        Ok(())
    }

    fn face_set(&mut self, set: &Node) -> Result<Surface, ModelError> {
        let nodes = self.nodes;
        let bad =
            |what: &str| ModelError::new(ErrorKind::Invalid, format!("IndexedFaceSet: {what}"));
        let Some(coordinates) = self.child(set, "coord").and_then(|i| nodes.get(i)) else {
            return Ok(Surface::default());
        };
        let numbers = coordinates.numbers("point");
        if numbers.len() % 3 != 0 {
            return Err(bad("the points are not groups of three numbers"));
        }
        let count = numbers.len() / 3;
        if count > self.limits.max_triangles.saturating_mul(3) {
            return Err(limit("more points than the triangles allowed could use"));
        }
        // a set used again and again is paid for each time, whether it draws or not
        self.work = self
            .work
            .saturating_add(numbers.len())
            .saturating_add(set.numbers("coordIndex").len());
        if self.work > self.limits.max_values.saturating_mul(4) {
            return Err(limit(
                "the face sets are used again more often than the numbers allowed (max_values)",
            ));
        }
        let points: Vec<[f64; 3]> = (0..count)
            .map(|i| [numbers[3 * i], numbers[3 * i + 1], numbers[3 * i + 2]])
            .collect();
        let colours: &[f64] = self
            .child(set, "color")
            .and_then(|i| nodes.get(i))
            .map_or(&[], |c| c.numbers("color"));
        // the index comes from the file: it may be as large as a number can be
        let colour_at = |i: usize| {
            let start = i.checked_mul(3)?;
            colours.get(start..start.checked_add(3)?).map(rgb)
        };
        let per_vertex = set.flag("colorPerVertex", true);
        if per_vertex && !colours.is_empty() {
            self.note(NoteKind::VertexColours, "");
        }
        let colour_index = set.numbers("colorIndex");
        let ccw = set.flag("ccw", true);
        let indices = set.numbers("coordIndex");
        let mut out = Surface {
            points,
            triangles: Vec::new(),
        };
        let mut face: Vec<u32> = Vec::new();
        let (mut face_number, mut first_of_face) = (0usize, 0usize);
        // the list may end with or without the last -1
        for at in 0..=indices.len() {
            let value = indices.get(at).copied().unwrap_or(-1.0);
            if value == -1.0 {
                if !face.is_empty() {
                    let colour = if colours.is_empty() {
                        None
                    } else {
                        let chosen = if per_vertex {
                            // the colour of the first corner stands for the face
                            colour_index
                                .get(first_of_face)
                                .copied()
                                .unwrap_or(f64::from(face[0]))
                        } else {
                            colour_index
                                .get(face_number)
                                .copied()
                                .unwrap_or(face_number as f64)
                        };
                        (chosen >= 0.0)
                            .then(|| colour_at(chosen as usize))
                            .flatten()
                    };
                    self.in_time()?;
                    self.cut_face(&mut face, ccw, colour, &mut out)?;
                    face_number += 1;
                    face.clear();
                }
                first_of_face = at + 1;
                continue;
            }
            if value < 0.0 || value.fract() != 0.0 || value >= count as f64 {
                return Err(bad("an index that names no point"));
            }
            if face.len() >= self.limits.max_face_corners {
                return Err(limit(format!(
                    "a face with more than {} corners",
                    self.limits.max_face_corners
                )));
            }
            face.push(value as u32);
        }
        Ok(out)
    }

    fn cut_face(
        &mut self,
        face: &mut [u32],
        ccw: bool,
        colour: Option<[u8; 3]>,
        out: &mut Surface,
    ) -> Result<(), ModelError> {
        if !ccw {
            face.reverse();
        }
        if face.len() < 3 {
            self.note(NoteKind::BadFace, "");
            return Ok(());
        }
        if self.triangles + out.triangles.len() + face.len() - 2 > self.limits.max_triangles {
            return Err(limit(format!(
                "more than {} triangles",
                self.limits.max_triangles
            )));
        }
        let fan = |out: &mut Surface, face: &[u32]| {
            for i in 1..face.len() - 1 {
                out.triangles
                    .push(([face[0], face[i], face[i + 1]], colour));
            }
        };
        if face.len() == 3 {
            fan(out, face);
            return Ok(());
        }
        // the normal of the outline (Newell), then the plane that sees most of it
        let mut n = [0.0f64; 3];
        for (i, &a) in face.iter().enumerate() {
            let p = out.points[a as usize];
            let q = out.points[face[(i + 1) % face.len()] as usize];
            n[0] += (p[1] - q[1]) * (p[2] + q[2]);
            n[1] += (p[2] - q[2]) * (p[0] + q[0]);
            n[2] += (p[0] - q[0]) * (p[1] + q[1]);
        }
        let axis = (0..3)
            .max_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs()))
            .unwrap_or(2);
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        // the size of the outline, so that the smallest area told apart does not depend on the unit
        let span = face
            .iter()
            .flat_map(|&a| {
                let first = out.points[face[0] as usize];
                let p = out.points[a as usize];
                [(p[u] - first[u]).abs(), (p[v] - first[v]).abs()]
            })
            .fold(0.0f64, f64::max);
        let stretch = if span > 0.0 && span.is_finite() {
            100.0 / span
        } else {
            1.0
        };
        let flip = n[axis] < 0.0;
        let outline: Vec<Pt> = face
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let p = out.points[a as usize];
                let y = if flip { -p[v] } else { p[v] };
                (i as u32, p[u] * stretch, y * stretch)
            })
            .collect();
        match triangulate::triangulate(&outline, &[]) {
            Some(triangles) => {
                for t in triangles {
                    out.triangles.push((t.map(|i| face[i as usize]), colour));
                }
            }
            None => {
                self.note(NoteKind::BadFace, "");
                fan(out, face);
            }
        }
        Ok(())
    }
}

/// Adds a flat convex outline, counter-clockwise seen from outside.
fn polygon(out: &mut Surface, corners: &[[f64; 3]]) {
    let base = out.points.len() as u32;
    out.points.extend_from_slice(corners);
    for i in 1..corners.len() as u32 - 1 {
        out.triangles.push(([base, base + i, base + i + 1], None));
    }
}

fn box_surface(size: [f64; 3]) -> Surface {
    let [x, y, z] = size.map(|s| s.abs() / 2.0);
    let mut out = Surface::default();
    polygon(&mut out, &[[-x, -y, z], [x, -y, z], [x, y, z], [-x, y, z]]);
    polygon(
        &mut out,
        &[[x, -y, -z], [-x, -y, -z], [-x, y, -z], [x, y, -z]],
    );
    polygon(&mut out, &[[x, -y, z], [x, -y, -z], [x, y, -z], [x, y, z]]);
    polygon(
        &mut out,
        &[[-x, -y, -z], [-x, -y, z], [-x, y, z], [-x, y, -z]],
    );
    polygon(&mut out, &[[-x, y, z], [x, y, z], [x, y, -z], [-x, y, -z]]);
    polygon(
        &mut out,
        &[[-x, -y, -z], [x, -y, -z], [x, -y, z], [-x, -y, z]],
    );
    out
}

/// A cylinder, or a cone when `pointed`, along the Y axis and centred on the origin.
fn round_surface(segments: u32, radius: f64, height: f64, pointed: bool) -> Surface {
    let n = segments.clamp(8, 720) as usize;
    let (r, h) = (radius.abs(), height.abs() / 2.0);
    let ring = |i: usize, y: f64| {
        let (s, c) = sin_cos(std::f64::consts::TAU * (i % n) as f64 / n as f64);
        [r * s, y, r * c]
    };
    let mut out = Surface::default();
    for i in 0..n {
        if pointed {
            polygon(&mut out, &[ring(i, -h), ring(i + 1, -h), [0.0, h, 0.0]]);
        } else {
            polygon(
                &mut out,
                &[ring(i, -h), ring(i + 1, -h), ring(i + 1, h), ring(i, h)],
            );
        }
    }
    let bottom: Vec<[f64; 3]> = (0..n).rev().map(|i| ring(i, -h)).collect();
    polygon(&mut out, &bottom);
    if !pointed {
        let top: Vec<[f64; 3]> = (0..n).map(|i| ring(i, h)).collect();
        polygon(&mut out, &top);
    }
    out
}

fn sphere_surface(segments: u32, radius: f64) -> Surface {
    let n = segments.clamp(8, 72) as usize;
    let bands = n / 2;
    let r = radius.abs();
    let at = |band: usize, i: usize| {
        let latitude =
            -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * band as f64 / bands as f64;
        let (s, c) = sin_cos(std::f64::consts::TAU * (i % n) as f64 / n as f64);
        let (up, out) = sin_cos(latitude);
        [r * out * s, r * up, r * out * c]
    };
    let mut surface = Surface::default();
    for band in 0..bands {
        for i in 0..n {
            if band == 0 {
                polygon(&mut surface, &[at(0, i), at(1, i + 1), at(1, i)]);
            } else if band == bands - 1 {
                polygon(&mut surface, &[at(band, i), at(band, i + 1), at(bands, i)]);
            } else {
                polygon(
                    &mut surface,
                    &[
                        at(band, i),
                        at(band, i + 1),
                        at(band + 1, i + 1),
                        at(band + 1, i),
                    ],
                );
            }
        }
    }
    surface
}

/// Reads a VRML 2.0 file as coloured triangles.
pub fn read_vrml(text: &str, limits: &Limits) -> Result<Model, ModelError> {
    if text.len() > limits.max_bytes {
        return Err(limit(format!(
            "the file is {} bytes, the limit is {}",
            text.len(),
            limits.max_bytes
        )));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if !text.starts_with(HEADER) {
        return Err(ModelError::new(
            ErrorKind::NotRecognised,
            format!("the file does not start with {HEADER}"),
        ));
    }
    if limits.vrml_unit_nm <= 0 {
        return Err(limit("the unit of VRML must be above 0"));
    }
    let mut parser = Parser {
        lexer: Lexer {
            text,
            at: 0,
            line: 1,
            peeked: None,
        },
        limits,
        nodes: Vec::new(),
        names: BTreeMap::new(),
        prototypes: BTreeSet::new(),
        values: 0,
        started: std::time::Instant::now(),
    };
    let top = parser.scene()?;
    let mut walker = Walker {
        nodes: &parser.nodes,
        limits,
        prototypes: &parser.prototypes,
        visits: 0,
        triangles: 0,
        vertices: 0,
        work: 0,
        started: parser.started,
        parts: Vec::new(),
        notes: Vec::new(),
    };
    for index in top {
        walker.walk(index, Motion::IDENTITY, 0)?;
    }
    if walker.parts.is_empty() {
        let left: Vec<&str> = walker.notes.iter().map(|n| n.detail.as_str()).collect();
        return Err(ModelError::new(
            ErrorKind::Empty,
            if left.is_empty() {
                "the file has no face to show".to_owned()
            } else {
                format!(
                    "the file has no face to show; not read: {}",
                    left.join(", ")
                )
            },
        ));
    }
    Ok(Model {
        format: Format::Vrml,
        parts: walker.parts,
        notes: walker.notes,
    })
}
