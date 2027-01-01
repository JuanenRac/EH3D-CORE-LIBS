// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-post/src/rules.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The rules of a post-processor, read from a text of `key = value` lines. There is no script: a value is a text written as it is, with at most
//! the placeholder of its key.

use crate::{codes, PostError};

/// How a comment is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    /// `; text`
    Semicolon,
    /// `(text)`
    Parentheses,
    /// Comments are left out.
    None,
}

/// How an arc is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcStyle {
    /// `G2`/`G3` with the centre as `I`/`J` from the start.
    CentreOffsets,
    /// Cut into straight lines, within `arc_tolerance_mm`.
    Lines,
}

/// The unit of the `P` of `G4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DwellUnit {
    /// Seconds.
    Seconds,
    /// Milliseconds.
    Milliseconds,
}

/// How one family of controllers writes a program. An empty rule means that the family has none: an operation that needs it is refused.
#[derive(Debug, Clone, PartialEq)]
pub struct PostRules {
    /// The name of the family.
    pub name: String,
    /// How a comment is written.
    pub comment: CommentStyle,
    /// How an arc is written.
    pub arcs: ArcStyle,
    /// How far a line may be from the arc it stands for, with [`ArcStyle::Lines`].
    pub arc_tolerance_mm: f64,
    /// The unit of the wait.
    pub dwell_unit: DwellUnit,
    /// The longest line the controller takes, in characters.
    pub max_line_length: usize,
    /// The lines at the start of every program.
    pub preamble: Vec<String>,
    /// The lines at the end of every program.
    pub postamble: Vec<String>,
    /// The spindle on, clockwise; `{speed}` is the S value.
    pub spindle_cw: String,
    /// The spindle on, counter-clockwise; `{speed}` is the S value.
    pub spindle_ccw: String,
    /// The spindle off.
    pub spindle_off: String,
    /// The change of tool; `{tool}` is its number.
    pub tool_change: String,
}

/// The rules of GRBL (and of the firmwares that take the same programs), as the text [`PostRules::parse`] reads. It has no tool change: GRBL
/// has no `M6`. The longest line is the 80 characters of the line buffer of GRBL.
pub const GRBL_RULES: &str = "\
name = GRBL
comment = semicolon
arcs = ij
arc_tolerance_mm = 0.002
dwell_unit = s
max_line_length = 80
preamble = G21 G90 G17 G94
spindle_cw = M3 S{speed}
spindle_ccw = M4 S{speed}
spindle_off = M5
postamble = M5
postamble = M2
";

/// The rules of LinuxCNC, written from its public G-code documentation: comments in parentheses, arc centres from the start (`G91.1`), a wait in
/// seconds and `T M6` for a change of tool. No controller was run.
pub const LINUXCNC_RULES: &str = "\
name = LinuxCNC
comment = parentheses
arcs = ij
arc_tolerance_mm = 0.002
dwell_unit = s
max_line_length = 255
preamble = G21 G90 G17 G94 G40 G49
preamble = G91.1
spindle_cw = M3 S{speed}
spindle_ccw = M4 S{speed}
spindle_off = M5
tool_change = T{tool} M6
postamble = M5
postamble = M2
";

/// The rules of Marlin, written from its public G-code documentation: `G4 P` is in milliseconds, arcs are cut into lines (`G2`/`G3` is a choice of
/// each build of the firmware), the line is the 96 characters of its default buffer and there is no change of tool. No controller was run.
pub const MARLIN_RULES: &str = "\
name = Marlin
comment = semicolon
arcs = lines
arc_tolerance_mm = 0.002
dwell_unit = ms
max_line_length = 95
preamble = G21
preamble = G90
spindle_cw = M3 S{speed}
spindle_ccw = M4 S{speed}
spindle_off = M5
postamble = M5
";

/// The largest rules text read, in bytes.
const MAX_RULES_BYTES: usize = 64 * 1024;

impl PostRules {
    /// The built-in rules of [`GRBL_RULES`].
    pub fn grbl() -> PostRules {
        PostRules::built_in(GRBL_RULES)
    }

    /// The built-in rules of [`LINUXCNC_RULES`].
    pub fn linuxcnc() -> PostRules {
        PostRules::built_in(LINUXCNC_RULES)
    }

    /// The built-in rules of [`MARLIN_RULES`].
    pub fn marlin() -> PostRules {
        PostRules::built_in(MARLIN_RULES)
    }

    fn built_in(text: &str) -> PostRules {
        match PostRules::parse(text) {
            Ok(rules) => rules,
            Err(why) => unreachable!("the built-in rules are read by the tests: {why}"),
        }
    }

    /// Reads rules: one `key = value` per line, `#` starts a line of comment, `preamble` and `postamble` may be repeated (one line each).
    /// `name` and `max_line_length` are required.
    ///
    /// # Errors
    ///
    /// `post-rules-invalid` for a key that is not known or repeated, a value that is not one of those of its key or a placeholder that the key
    /// does not have.
    pub fn parse(text: &str) -> Result<PostRules, PostError> {
        let bad =
            |line: Option<usize>, why: String| PostError::new(codes::POST_RULES_INVALID, line, why);
        if text.len() > MAX_RULES_BYTES {
            return Err(bad(None, "the rules are too long".to_string()));
        }
        let mut rules = PostRules {
            name: String::new(),
            comment: CommentStyle::None,
            arcs: ArcStyle::Lines,
            arc_tolerance_mm: 0.002,
            dwell_unit: DwellUnit::Seconds,
            max_line_length: 0,
            preamble: Vec::new(),
            postamble: Vec::new(),
            spindle_cw: String::new(),
            spindle_ccw: String::new(),
            spindle_off: String::new(),
            tool_change: String::new(),
        };
        let mut seen: Vec<&str> = Vec::new();
        for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let at = Some(index + 1);
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(bad(at, "a line is `key = value`".to_string()));
            };
            let (key, value) = (key.trim(), value.trim());
            if !matches!(key, "preamble" | "postamble") {
                if seen.contains(&key) {
                    return Err(bad(at, format!("`{key}` is written twice")));
                }
                seen.push(key);
            }
            if !value.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
                return Err(bad(
                    at,
                    format!("`{key}` holds a character a controller cannot take"),
                ));
            }
            let placeholder = match key {
                "spindle_cw" | "spindle_ccw" => "{speed}",
                "tool_change" => "{tool}",
                _ => "",
            };
            // a command without its value would be written for every speed or tool alike
            if !placeholder.is_empty() && !value.is_empty() && !value.contains(placeholder) {
                return Err(bad(at, format!("`{key}` does not carry {placeholder}")));
            }
            let rest = if placeholder.is_empty() {
                value.to_string()
            } else {
                value.replace(placeholder, "")
            };
            if rest.contains(['{', '}']) {
                return Err(bad(at, format!("`{key}` has a placeholder it cannot fill")));
            }
            let unknown = || bad(at, format!("`{value}` is not a value of `{key}`"));
            match key {
                "name" => rules.name = value.to_string(),
                "comment" => {
                    rules.comment = match value {
                        "semicolon" => CommentStyle::Semicolon,
                        "parentheses" => CommentStyle::Parentheses,
                        "none" => CommentStyle::None,
                        _ => return Err(unknown()),
                    }
                }
                "arcs" => {
                    rules.arcs = match value {
                        "ij" => ArcStyle::CentreOffsets,
                        "lines" => ArcStyle::Lines,
                        _ => return Err(unknown()),
                    }
                }
                "arc_tolerance_mm" => {
                    rules.arc_tolerance_mm = value
                        .parse()
                        .ok()
                        .filter(|v: &f64| v.is_finite() && *v > 0.0)
                        .ok_or_else(unknown)?;
                }
                "dwell_unit" => {
                    rules.dwell_unit = match value {
                        "s" => DwellUnit::Seconds,
                        "ms" => DwellUnit::Milliseconds,
                        _ => return Err(unknown()),
                    }
                }
                "max_line_length" => {
                    rules.max_line_length = value
                        .parse()
                        .ok()
                        .filter(|v| (32..=4096).contains(v))
                        .ok_or_else(unknown)?;
                }
                "preamble" => rules.preamble.push(value.to_string()),
                "postamble" => rules.postamble.push(value.to_string()),
                "spindle_cw" => rules.spindle_cw = value.to_string(),
                "spindle_ccw" => rules.spindle_ccw = value.to_string(),
                "spindle_off" => rules.spindle_off = value.to_string(),
                "tool_change" => rules.tool_change = value.to_string(),
                _ => return Err(bad(at, format!("`{key}` is not a key of the rules"))),
            }
        }
        if rules.name.is_empty() || rules.max_line_length == 0 {
            return Err(bad(
                None,
                "`name` and `max_line_length` are required".to_string(),
            ));
        }
        Ok(rules)
    }
}
