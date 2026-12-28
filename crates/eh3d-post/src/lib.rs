// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-post/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! # eh3d-post
//!
//! A [`Toolpath`] says what a tool does, in millimetres and with no machine in it; [`PostRules`] say how one family of controllers writes it, as a
//! list of `key = value` lines and never as a script; [`post`] puts the two together into G-code, or says why it cannot. Nothing is guessed: an
//! operation with no rule, a value that is not finite or a line too long for the controller refuses the whole program.
//!
//! Three sets of rules are built in: [`PostRules::grbl`] (GRBL and the firmwares that take the same programs), [`PostRules::linuxcnc`] and
//! [`PostRules::marlin`]. Nothing here was run on a machine.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod rules;

pub use eh3d_parser_common::codes;
pub use rules::{
    ArcStyle, CommentStyle, DwellUnit, PostRules, GRBL_RULES, LINUXCNC_RULES, MARLIN_RULES,
};

use eh3d_parser_gcode::emit::number;

/// A point in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
    /// Z.
    pub z: f64,
}

/// One thing a tool does. Positions are absolute, in millimetres; feeds are millimetres per minute.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A text for the person who reads the program.
    Comment(String),
    /// A positioning move.
    Rapid {
        /// Where it goes.
        to: Point,
    },
    /// A straight cut.
    Line {
        /// Where it goes.
        to: Point,
        /// The feed.
        feed: f64,
    },
    /// A cut along a circle in the XY plane (Z changes evenly along it). An end equal to the start is a whole circle.
    Arc {
        /// Where it goes.
        to: Point,
        /// The centre of the circle.
        center: (f64, f64),
        /// Clockwise seen from above.
        clockwise: bool,
        /// The feed.
        feed: f64,
    },
    /// A wait.
    Dwell {
        /// How long, in seconds.
        seconds: f64,
    },
    /// The spindle (or laser) on.
    SpindleOn {
        /// The S value.
        speed: f64,
        /// Counter-clockwise (`M4` in most controllers).
        ccw: bool,
    },
    /// The spindle off.
    SpindleOff,
    /// A change of tool.
    ToolChange {
        /// The number of the tool.
        number: u32,
    },
}

/// A program of operations.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Toolpath {
    /// Where the tool is before the first operation: an arc needs it.
    pub start: Point,
    /// The operations in order.
    pub ops: Vec<Op>,
}

/// Why a program was not written.
#[derive(Debug, Clone, PartialEq)]
pub struct PostError {
    /// The stable code (`post-...`).
    pub code: &'static str,
    /// The operation (from 0) or, for a rules file, the line (from 1); `None` when it is about the whole.
    pub at: Option<usize>,
    /// What happened.
    pub message: String,
}

impl PostError {
    fn new(code: &'static str, at: Option<usize>, message: impl Into<String>) -> Self {
        PostError {
            code,
            at,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for PostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.at {
            Some(at) => write!(f, "{} ({at}): {}", self.code, self.message),
            None => write!(f, "{}: {}", self.code, self.message),
        }
    }
}

impl std::error::Error for PostError {}

/// The width of the cut of a V bit at a depth: `tip + 2 |depth| tan(angle / 2)`, the angle being the whole one of the point in degrees.
/// `None` for a value that is not finite, a negative tip or an angle outside 0 to 180 (both left out).
pub fn v_bit_width(tip_mm: f64, angle_deg: f64, depth_mm: f64) -> Option<f64> {
    let width = tip_mm + 2.0 * depth_mm.abs() * (angle_deg.to_radians() / 2.0).tan();
    (tip_mm >= 0.0 && angle_deg > 0.0 && angle_deg < 180.0 && width.is_finite()).then_some(width)
}

/// The largest difference of radius between the two ends of an arc that is written, in millimetres.
const MAX_ARC_MISMATCH: f64 = 0.005;

/// The most chords one arc is cut into.
const MAX_CHORDS: usize = 100_000;

struct Writer<'a> {
    rules: &'a PostRules,
    out: String,
}

impl Writer<'_> {
    fn line(&mut self, text: &str, at: Option<usize>) -> Result<(), PostError> {
        let max = self.rules.max_line_length;
        if text.chars().count() > max {
            return Err(PostError::new(
                codes::POST_LINE_TOO_LONG,
                at,
                format!("a line would be longer than the {max} characters of the rules: {text}"),
            ));
        }
        self.out.push_str(text);
        self.out.push('\n');
        Ok(())
    }

    /// A comment, with nothing in it that a controller could obey or that could end it; cut to the length of a line.
    fn comment(&mut self, text: &str) -> Result<(), PostError> {
        let clean: String = text
            .chars()
            .map(|c| match c {
                '!' | '~' | '?' | '(' | ')' => '_',
                c if c == ' ' || c.is_ascii_graphic() => c,
                _ => '_',
            })
            .take(self.rules.max_line_length.saturating_sub(2))
            .collect();
        match self.rules.comment {
            CommentStyle::Semicolon => self.line(&format!("; {clean}"), None),
            CommentStyle::Parentheses => self.line(&format!("({clean})"), None),
            CommentStyle::None => Ok(()),
        }
    }
}

fn written(v: f64, at: usize) -> Result<String, PostError> {
    number(v).map_err(|why| PostError::new(codes::POST_VALUE_INVALID, Some(at), why))
}

fn position(p: Point, at: usize) -> Result<[String; 3], PostError> {
    Ok([written(p.x, at)?, written(p.y, at)?, written(p.z, at)?])
}

fn rule<'a>(lines: &'a str, what: &str, at: usize) -> Result<&'a str, PostError> {
    if lines.is_empty() {
        Err(PostError::new(
            codes::POST_RULE_MISSING,
            Some(at),
            format!("the rules have no {what}"),
        ))
    } else {
        Ok(lines)
    }
}

fn feed_word(feed: f64, at: usize) -> Result<String, PostError> {
    let text = written(feed, at)?;
    if feed > 0.0 && text != "0" {
        Ok(format!("F{text}"))
    } else {
        Err(PostError::new(
            codes::POST_VALUE_INVALID,
            Some(at),
            "a cut needs a feed above zero",
        ))
    }
}

/// Writes a toolpath as the rules say.
///
/// # Errors
///
/// The first operation that cannot be written refuses the whole program (see [`PostError`]).
pub fn post(path: &Toolpath, rules: &PostRules) -> Result<String, PostError> {
    let mut w = Writer {
        rules,
        out: String::new(),
    };
    for text in &rules.preamble {
        w.line(text, None)?;
    }
    let mut here = path.start;
    for (at, op) in path.ops.iter().enumerate() {
        match op {
            Op::Comment(text) => w.comment(text)?,
            Op::Rapid { to } => {
                let [x, y, z] = position(*to, at)?;
                w.line(&format!("G0 X{x} Y{y} Z{z}"), Some(at))?;
                here = *to;
            }
            Op::Line { to, feed } => {
                let [x, y, z] = position(*to, at)?;
                let f = feed_word(*feed, at)?;
                w.line(&format!("G1 X{x} Y{y} Z{z} {f}"), Some(at))?;
                here = *to;
            }
            Op::Arc {
                to,
                center,
                clockwise,
                feed,
            } => {
                arc(&mut w, at, here, *to, *center, *clockwise, *feed)?;
                here = *to;
            }
            Op::Dwell { seconds } => {
                if !(seconds.is_finite() && *seconds >= 0.0) {
                    return Err(PostError::new(
                        codes::POST_VALUE_INVALID,
                        Some(at),
                        "a wait is a finite number of seconds, not below zero",
                    ));
                }
                let p = match rules.dwell_unit {
                    DwellUnit::Seconds => written(*seconds, at)?,
                    DwellUnit::Milliseconds => written(*seconds * 1000.0, at)?,
                };
                w.line(&format!("G4 P{p}"), Some(at))?;
            }
            Op::SpindleOn { speed, ccw } => {
                if !(speed.is_finite() && *speed >= 0.0) {
                    return Err(PostError::new(
                        codes::POST_VALUE_INVALID,
                        Some(at),
                        "a spindle speed is a finite number, not below zero",
                    ));
                }
                let (template, what) = if *ccw {
                    (&rules.spindle_ccw, "spindle_ccw")
                } else {
                    (&rules.spindle_cw, "spindle_cw")
                };
                let text = rule(template, what, at)?.replace("{speed}", &written(*speed, at)?);
                w.line(&text, Some(at))?;
            }
            Op::SpindleOff => {
                let text = rule(&rules.spindle_off, "spindle_off", at)?;
                w.line(text, Some(at))?;
            }
            Op::ToolChange { number } => {
                let text = rule(&rules.tool_change, "tool_change", at)?
                    .replace("{tool}", &number.to_string());
                w.line(&text, Some(at))?;
            }
        }
    }
    for text in &rules.postamble {
        w.line(text, None)?;
    }
    Ok(w.out)
}

fn arc(
    w: &mut Writer<'_>,
    at: usize,
    from: Point,
    to: Point,
    center: (f64, f64),
    clockwise: bool,
    feed: f64,
) -> Result<(), PostError> {
    let [x, y, z] = position(to, at)?;
    let [from_x, from_y, _] = position(from, at)?;
    written(center.0, at)?;
    written(center.1, at)?;
    let f = feed_word(feed, at)?;
    let radius = (from.x - center.0).hypot(from.y - center.1);
    let end_radius = (to.x - center.0).hypot(to.y - center.1);
    if !(radius > MAX_ARC_MISMATCH && (radius - end_radius).abs() <= MAX_ARC_MISMATCH) {
        return Err(PostError::new(
            codes::POST_ARC_INVALID,
            Some(at),
            format!("the arc is {radius:.3} mm from its centre at the start and {end_radius:.3} mm at the end"),
        ));
    }
    let start_angle = (from.y - center.1).atan2(from.x - center.0);
    let end_angle = (to.y - center.1).atan2(to.x - center.0);
    let way = if clockwise { -1.0 } else { 1.0 };
    let whole = (from.x - to.x).hypot(from.y - to.y) < 1e-9;
    let sweep = if whole {
        std::f64::consts::TAU
    } else {
        (way * (end_angle - start_angle)).rem_euclid(std::f64::consts::TAU)
    };
    // two ends that are written alike are a whole circle for the controller: a short arc between them is a line
    if !whole && x == from_x && y == from_y {
        if sweep > std::f64::consts::PI {
            return Err(PostError::new(
                codes::POST_ARC_INVALID,
                Some(at),
                "the ends of an almost whole circle are written alike: write it as a whole circle",
            ));
        }
        return w.line(&format!("G1 X{x} Y{y} Z{z} {f}"), Some(at));
    }
    match w.rules.arcs {
        ArcStyle::CentreOffsets => {
            let code = if clockwise { "G2" } else { "G3" };
            let i = written(center.0 - from.x, at)?;
            let j = written(center.1 - from.y, at)?;
            w.line(&format!("{code} X{x} Y{y} Z{z} I{i} J{j} {f}"), Some(at))
        }
        ArcStyle::Lines => {
            // the widest step whose chord stays within the tolerance of the circle
            let tolerance = w.rules.arc_tolerance_mm.min(radius);
            let step = 2.0 * (1.0 - tolerance / radius).acos();
            let chords = (sweep / step).ceil().max(1.0);
            if !(chords.is_finite() && chords <= MAX_CHORDS as f64) {
                return Err(PostError::new(
                    codes::POST_ARC_INVALID,
                    Some(at),
                    format!("the arc would be cut into more than {MAX_CHORDS} lines"),
                ));
            }
            let n = chords as usize;
            for k in 1..n {
                let t = k as f64 / n as f64;
                let a = start_angle + way * sweep * t;
                let p = Point {
                    x: center.0 + radius * a.cos(),
                    y: center.1 + radius * a.sin(),
                    z: from.z + (to.z - from.z) * t,
                };
                let [px, py, pz] = position(p, at)?;
                w.line(&format!("G1 X{px} Y{py} Z{pz} {f}"), Some(at))?;
            }
            w.line(&format!("G1 X{x} Y{y} Z{z} {f}"), Some(at))
        }
    }
}
