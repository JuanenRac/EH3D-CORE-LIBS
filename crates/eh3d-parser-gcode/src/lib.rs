// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! # eh3d-parser-gcode
//!
//! A tolerant reader of G-code with a **modal interpreter**: [`parse`] reads the text of a program and
//! [`interpret`] walks it the way a machine controller does, keeping the modal state (units, distance mode,
//! feed rate, spindle, tool, work coordinate system) and turning every motion into a [`Segment`] with absolute
//! coordinates in **millimetres**, whatever the units of the file.
//!
//! Three dialects are known ([`Dialect`]): GRBL, Marlin and PlanetCNC. They differ in comments, checksums and in a few
//! M-codes; what a dialect does not know is reported as a warning, never silently dropped.
//!
//! Nothing here panics on any input. A line that cannot be understood becomes a [`Diagnostic`] with its line number and the
//! reading goes on with the next one.
//!
//! [`interpret_coordinates`] also follows `G92`, `G28`, `G30`, `G53` and `G54`..`G59` with the positions and limits of a
//! [`CoordinateOptions`]; [`interpret`] leaves them untracked and says so (`position-untracked`, and `origin-changed` for
//! `G55`..`G59`, `G92.1` and `G92.2`; `G54`, the system in force from the start, says nothing).
//!
//! [`interpret_compensated`] follows the cutter-radius compensation (`G41`/`G42`) with a tool table of your own.
//!
//! Not done: the canned cycles other than the drilling ones of [`interpret_with_cycles`] and [`interpret_with_more_cycles`] (which
//! asks for `G73`, `G84`, `G85`, `G86` and `G89` too), tool length offsets and the Z-probing cycles; they are reported as unsupported.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::string_slice)]

pub mod compensation;
pub mod emit;
pub mod modal;

pub use compensation::{interpret_compensated, ToolTable};
pub use modal::ModalState;

pub use eh3d_parser_common::{
    codes, read_file_limited, Diagnostic, InputError, InputLimits, ReadError, Severity,
};
use eh3d_parser_common::{decode_input, parse_number, NumberError};

/// The flavour of G-code of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// GRBL: `;` and `( )` comments, laser mode with M3/M4, `$` system commands. Spaces and comments count for nothing, so `X1 000` is `X1000`, as the controller reads it.
    Grbl,
    /// Marlin: `;` comments, an optional line number and checksum (`N12 G1 X1*45`), M104/M109 and friends.
    Marlin,
    /// PlanetCNC: `;` and `( )` comments and its own M-codes for outputs.
    PlanetCnc,
}

/// One word of a block: a letter and its number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    /// The letter, in upper case.
    pub letter: char,
    /// The value.
    pub value: f64,
}

/// A line of the program, split into words.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// The line in the file.
    pub line: usize,
    /// The words in the order they were written.
    pub words: Vec<Word>,
    /// The text of the comment of the line, if it had one.
    pub comment: Option<String>,
}

impl Block {
    /// The value of the last word with this letter.
    pub fn get(&self, letter: char) -> Option<f64> {
        self.words
            .iter()
            .rev()
            .find(|w| w.letter == letter)
            .map(|w| w.value)
    }
}

/// A program as it was read.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// The dialect it was read as.
    pub dialect: Dialect,
    /// The blocks that carry something to execute (blank and comment-only lines are left out).
    pub blocks: Vec<Block>,
    /// What the reader noticed.
    pub diagnostics: Vec<Diagnostic>,
}

impl Program {
    /// True when no diagnostic is of severity `Error`.
    pub fn is_clean(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|d| d.severity < Severity::Error)
    }
}

/// The longest line the reader looks at, in characters; a longer one is cut and reported.
pub const MAX_LINE_CHARS: usize = 512;

/// Reads a program from bytes: UTF-8 (with or without a byte order mark) or, with a warning
/// (`input-not-utf8`), Latin-1. An input above the default limit of 256 MiB is refused.
pub fn parse_bytes(bytes: &[u8], dialect: Dialect) -> Result<Program, InputError> {
    parse_bytes_with(bytes, dialect, &InputLimits::default())
}

/// Like [`parse_bytes`] with a limit of your own.
pub fn parse_bytes_with(
    bytes: &[u8],
    dialect: Dialect,
    limits: &InputLimits,
) -> Result<Program, InputError> {
    let input = decode_input(bytes, limits)?;
    let mut program = parse(&input.text, dialect);
    program.diagnostics.splice(0..0, input.diagnostics);
    Ok(program)
}

/// Reads a program. Never fails: problems are in [`Program::diagnostics`].
pub fn parse(text: &str, dialect: Dialect) -> Program {
    parse_with_limits(text, dialect, &ParseLimits::default())
}

/// The most blocks the reader keeps by default.
pub const MAX_BLOCKS: usize = 5_000_000;

/// The most diagnostics the reader keeps by default.
pub const MAX_DIAGNOSTICS: usize = 100_000;

/// How much a program may grow in memory while it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseLimits {
    /// The most blocks kept; the rest of the program is not read (program-too-long).
    pub max_blocks: usize,
    /// The most diagnostics kept; the rest are dropped (`too-many-diagnostics`).
    pub max_diagnostics: usize,
    /// The longest one reading may take, in milliseconds: past it the rest of the program is not read (program-too-long).
    pub max_ms: u64,
}

impl Default for ParseLimits {
    fn default() -> Self {
        ParseLimits {
            max_blocks: MAX_BLOCKS,
            max_diagnostics: MAX_DIAGNOSTICS,
            max_ms: eh3d_parser_common::DEFAULT_MAX_MS,
        }
    }
}

/// Like [parse] with the limits given.
pub fn parse_with_limits(text: &str, dialect: Dialect, limits: &ParseLimits) -> Program {
    let mut blocks = Vec::new();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut cut = false;
    let deadline = eh3d_parser_common::Deadline::start(limits.max_ms);
    // a carriage return ends a line for a controller wherever it stands: what follows it is not part of a comment
    let lines = text
        .split_terminator('\n')
        .flat_map(|l| l.strip_suffix('\r').unwrap_or(l).split('\r'));
    for (index, raw) in lines.enumerate() {
        let line = index + 1;
        let raw = raw.trim_start_matches('\u{feff}');
        let mut raw = raw;
        if raw.chars().count() > MAX_LINE_CHARS {
            let cut = raw
                .char_indices()
                .nth(MAX_LINE_CHARS)
                .map(|(i, _)| i)
                .unwrap_or(raw.len());
            // losing the end of a comment changes nothing; losing code means that part of the program was not looked at
            let severity = if code_past(raw, cut) {
                Severity::Error
            } else {
                Severity::Warning
            };
            raw = raw.get(..cut).unwrap_or(raw);
            diagnostics.push(Diagnostic {
                line,
                severity,
                code: codes::LINE_TOO_LONG,
                message: format!("the line is longer than {MAX_LINE_CHARS} characters and was cut"),
            });
        }
        if deadline.expired() {
            diagnostics.push(Diagnostic::new(
                line,
                Severity::Error,
                codes::PROGRAM_TOO_LONG,
                format!(
                    "the reading took more than {} ms (max_ms): the rest of the program was not read",
                    limits.max_ms
                ),
            ));
            break;
        }
        if blocks.len() >= limits.max_blocks {
            diagnostics.push(Diagnostic::new(
                line,
                Severity::Error,
                codes::PROGRAM_TOO_LONG,
                format!(
                    "the program has more than {} blocks: the rest was not read",
                    limits.max_blocks
                ),
            ));
            break;
        }
        if let Some(block) = parse_line(raw, line, dialect, &mut diagnostics) {
            blocks.push(block);
        }
        if cut {
            diagnostics.truncate(limits.max_diagnostics + 1);
        } else if diagnostics.len() > limits.max_diagnostics {
            diagnostics.truncate(limits.max_diagnostics);
            diagnostics.push(Diagnostic::new(
                line,
                Severity::Error,
                codes::TOO_MANY_DIAGNOSTICS,
                format!(
                    "more than {} diagnostics: the rest are not kept",
                    limits.max_diagnostics
                ),
            ));
            cut = true;
        }
    }
    Program {
        dialect,
        blocks,
        diagnostics,
    }
}

/// Whether anything outside the comments of `line` stands at or after the byte `from`.
fn code_past(line: &str, from: usize) -> bool {
    let mut open = false;
    for (at, c) in line.char_indices() {
        match c {
            ';' if !open => return false,
            '(' if !open => open = true,
            ')' if open => open = false,
            _ if open || c.is_whitespace() => {}
            _ if at >= from => return true,
            _ => {}
        }
    }
    false
}

/// The characters of a comment that GRBL obeys at once if the comment reaches the controller: `!`, `~`, `?` and the control characters. Accented
/// letters and the other characters outside ASCII are taken in a comment: a sender has to drop or clean the comments, because GRBL takes some of
/// their bytes as commands too. Outside a comment every one of them is refused as a character left out of the code.
fn is_realtime(c: char) -> bool {
    matches!(c, '!' | '~' | '?') || (c.is_control() && c != '\t')
}

/// The `$` commands of GRBL that only ask. Every other one moves the machine or changes how it behaves.
const GRBL_QUESTIONS: [&str; 6] = ["$", "$$", "$#", "$G", "$I", "$N"];

/// The code of a line without its comments, and the text of the comments.
struct SplitLine {
    code: Vec<char>,
    comment: Option<String>,
    unclosed: bool,
    /// A character the controller obeys at once stands inside a comment.
    realtime_comment: bool,
}

/// Takes the comments out of a line. With `join` (GRBL) the blanks of the code are taken out too: the controller reads `S1 000` as `S1000`.
fn split_line(body: &str, join: bool) -> SplitLine {
    let mut out = SplitLine {
        code: Vec::new(),
        comment: None,
        unclosed: false,
        realtime_comment: false,
    };
    let keep = |comment: &mut Option<String>, text: String| {
        *comment = Some(match comment.take() {
            Some(old) => format!("{old} {text}"),
            None => text,
        });
    };
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c == ';' {
            let text: String = chars.by_ref().collect();
            out.realtime_comment |= text.chars().any(is_realtime);
            keep(&mut out.comment, text.trim().to_string());
        } else if c == '(' {
            let mut text = String::new();
            let mut closed = false;
            for d in chars.by_ref() {
                if d == ')' {
                    closed = true;
                    break;
                }
                text.push(d);
            }
            out.unclosed |= !closed;
            out.realtime_comment |= text.chars().any(is_realtime);
            keep(&mut out.comment, text);
            // where the blanks count, a comment keeps two words apart
            if !join {
                out.code.push(' ');
            }
        } else if !(join && (c == ' ' || c == '\t')) {
            out.code.push(c);
        }
    }
    out
}

fn parse_line(
    raw: &str,
    line: usize,
    dialect: Dialect,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Block> {
    let mut body = raw.trim();
    if let Some(after) = body.strip_prefix('/') {
        diagnostics.push(Diagnostic {
            line,
            severity: Severity::Info,
            code: codes::BLOCK_DELETE_READ,
            message: "a block-delete line was read as if the switch were off".to_string(),
        });
        body = after.trim_start();
    }
    // a line with only % starts or ends the program in Mach3 and PlanetCNC: it is not a character to complain about
    if body == "%" {
        return None;
    }
    // Marlin: a checksum after '*' is verified and cut
    if dialect == Dialect::Marlin {
        // a '*' after a ';' belongs to the comment, not to a checksum
        let star = body.find('*').filter(|&s| match body.find(';') {
            Some(c) => s < c,
            None => true,
        });
        if let Some((content, sum)) = star.and_then(|_| body.split_once('*')) {
            let computed = content.bytes().fold(0u8, |a, b| a ^ b);
            match sum
                .trim()
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .parse::<u32>()
            {
                Ok(expected) if expected == u32::from(computed) => {}
                Ok(_) => diagnostics.push(Diagnostic {
                    line,
                    severity: Severity::Error,
                    code: codes::CHECKSUM_MISMATCH,
                    message: "the checksum of the line does not match".to_string(),
                }),
                Err(_) => diagnostics.push(Diagnostic {
                    line,
                    severity: Severity::Error,
                    code: codes::CHECKSUM_INVALID,
                    message: "the checksum of the line is not a number".to_string(),
                }),
            }
            body = content;
        }
    }
    if dialect == Dialect::Marlin {
        if let Some(block) = text_command(body, line) {
            return Some(block);
        }
    }
    let grbl = dialect == Dialect::Grbl;
    let split = split_line(body, grbl);
    if split.unclosed {
        diagnostics.push(Diagnostic {
            line,
            severity: Severity::Warning,
            code: codes::COMMENT_UNCLOSED,
            message: "a comment in parentheses is not closed".to_string(),
        });
    }
    if grbl && split.realtime_comment {
        diagnostics.push(Diagnostic {
            line,
            severity: Severity::Warning,
            code: codes::REALTIME_CHARACTER,
            message: "a comment holds a character that GRBL obeys at once if it reaches the controller (!, ~, ? or a control character)".to_string(),
        });
    }
    let comment = split.comment;
    let chars = split.code;
    if grbl && chars.first() == Some(&'$') {
        let command: String = chars.iter().collect::<String>().to_ascii_uppercase();
        let asks = GRBL_QUESTIONS.contains(&command.as_str());
        let (severity, message) = if asks {
            (Severity::Info, "a GRBL question ($) was left out")
        } else {
            (Severity::Error, "a GRBL system command ($) is not part of a program: it can move the machine or change its settings")
        };
        diagnostics.push(Diagnostic {
            line,
            severity,
            code: codes::SYSTEM_COMMAND_IGNORED,
            message: message.to_string(),
        });
        return None;
    }
    let mut words = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_alphabetic() {
            let letter = c.to_ascii_uppercase();
            i += 1;
            let start = i;
            while i < chars.len() && matches!(chars[i], '0'..='9' | '.' | '-' | '+') {
                i += 1;
            }
            let number: String = chars[start..i].iter().collect();
            // Marlin: `M3 I`, `M4 I` and `M5 I` switch the inline power mode of a laser; this `I` is a flag with no number
            if dialect == Dialect::Marlin
                && letter == 'I'
                && number.is_empty()
                && words
                    .iter()
                    .any(|w: &Word| w.letter == 'M' && [3.0, 4.0, 5.0].contains(&w.value))
            {
                continue;
            }
            match parse_number(&number) {
                Ok(value) => words.push(Word { letter, value }),
                Err(why) => diagnostics.push(Diagnostic {
                    line,
                    severity: Severity::Error,
                    code: match why {
                        NumberError::TooLarge => codes::NUMBER_TOO_LARGE,
                        NumberError::Invalid => codes::WORD_NUMBER_INVALID,
                    },
                    message: format!("the word '{letter}{number}' has no valid number"),
                }),
            }
        } else {
            diagnostics.push(Diagnostic {
                line,
                severity: Severity::Error,
                code: codes::CHARACTER_IGNORED,
                message: format!(
                    "the character '{}' could not be read and was left out",
                    c.escape_default()
                ),
            });
            i += 1;
        }
    }
    if words.is_empty() {
        return None;
    }
    Some(Block {
        line,
        words,
        comment,
    })
}

/// The Marlin commands whose argument is text (M117 Hello, M23 file.gco): the line is one word and the text is kept as its comment, not read as words.
fn text_command(body: &str, line: usize) -> Option<Block> {
    let mut rest = body.trim_start();
    // an optional line number
    if rest.starts_with(['N', 'n']) {
        rest = rest
            .get(1..)?
            .trim_start_matches(|c: char| c.is_ascii_digit());
        rest = rest.trim_start();
    }
    if !rest.starts_with(['M', 'm']) {
        return None;
    }
    let digits: String = rest
        .get(1..)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let code: u32 = digits.parse().ok()?;
    if ![23, 28, 29, 32, 117, 118, 550, 551].contains(&code) {
        return None;
    }
    let text = rest.get(1 + digits.len()..)?;
    // M1170 is another command: the code ends at a space or at the end
    if text.chars().next().is_some_and(|c| !c.is_whitespace()) {
        return None;
    }
    let text = text.trim();
    Some(Block {
        line,
        words: vec![Word {
            letter: 'M',
            value: f64::from(code),
        }],
        comment: (!text.is_empty()).then(|| text.to_string()),
    })
}

/// A point in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point3 {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
    /// Z.
    pub z: f64,
}

/// What kind of motion a [`Segment`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    /// Rapid positioning (G0).
    Rapid,
    /// Straight cut at the feed rate (G1).
    Linear,
    /// Circular cut, clockwise (G2); `center` is the centre of the arc in millimetres.
    ArcCw {
        /// The centre of the arc.
        center: (f64, f64),
    },
    /// Circular cut, counter-clockwise (G3).
    ArcCcw {
        /// The centre of the arc.
        center: (f64, f64),
    },
}

/// One motion with absolute coordinates in millimetres and the state it was made in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// The line in the file.
    pub line: usize,
    /// The kind of motion.
    pub motion: Motion,
    /// Where it starts.
    pub from: Point3,
    /// Where it ends.
    pub to: Point3,
    /// The feed rate in millimetres per minute (0 when none was set).
    pub feed: f64,
    /// The spindle speed (S word), 0 when none was set.
    pub spindle_speed: f64,
    /// Whether the spindle (or laser) was on.
    pub spindle_on: bool,
    /// The tool selected.
    pub tool: Option<u32>,
}

/// The result of walking a program.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trace {
    /// The motions in order.
    pub segments: Vec<Segment>,
    /// The smallest corner of everything that moved, in millimetres.
    pub min: Point3,
    /// The largest corner of everything that moved, in millimetres.
    pub max: Point3,
    /// The length of the cutting motions (everything but rapids) in millimetres; arcs by their arc length.
    pub cutting_length_mm: f64,
    /// The length of the rapids in millimetres.
    pub rapid_length_mm: f64,
    /// Whether the program ended with M2 or M30.
    pub ended: bool,
    /// What the interpreter noticed.
    pub diagnostics: Vec<Diagnostic>,
}

const MM_PER_INCH: f64 = 25.4;

struct State {
    inches: bool,
    absolute: bool,
    absolute_arc_centre: bool,
    position: Point3,
    feed: f64,
    speed: f64,
    spindle_on: bool,
    tool: Option<u32>,
    motion: Option<u32>,
    /// True after `G80` until the next motion code: axis words alone move nothing.
    cancelled: bool,
    seen_move: bool,
    /// False after G18 or G19: arcs are not interpreted.
    plane_xy: bool,
    /// A spindle speed of 0 means off (the laser mode of GRBL: `M3 S0` and `M4 S0` do not burn).
    s0_is_off: bool,
    /// True only for [`interpret_coordinates`]: `G92`, `G28`, `G30`, `G53` and `G54`..`G59` are followed.
    track: bool,
    coord: CoordinateOptions,
    /// The index of the active work coordinate system (0 is G54).
    work: usize,
    /// The stored `G92` offset, in millimetres.
    g92: Point3,
    /// Whether the stored `G92` offset is applied (`G92.2` suspends it, `G92.3` applies it again).
    g92_on: bool,
    /// The options of the canned cycles, when [`interpret_with_cycles`] asked for them.
    cycles: Option<CycleOptions>,
    /// The canned cycle in force: 81, 82 or 83, and with `more` also 73, 84, 85, 86 or 89.
    cycle: Option<u32>,
    /// The values of the other cycles, when [`interpret_with_more_cycles`] asked for them.
    more: Option<MoreCycles>,
    /// The retract plane, the depth and the peck of the cycle, as written (in the units of the program, kept for the next hole).
    cycle_r: Option<f64>,
    cycle_z: Option<f64>,
    cycle_q: Option<f64>,
    /// `G99`: the tool comes back to the retract plane and not to the height it had before the cycle.
    cycle_to_r: bool,
    /// The moves the canned cycles have stood for so far, against [`MAX_CYCLE_MOVES`].
    cycle_moves: usize,
    /// True for [`interpret_compensated`]: `G41`/`G42` are taken and the moves are the programmed ones, offset afterwards.
    compensate: bool,
    /// The words of [`ORIGIN_WORDS`] that have been told, one bit each.
    origins_told: u8,
}

/// `G55` to `G59`, `G92.1` and `G92.2`, as [`g_code`] gives them: the readers that do not follow the offsets tell each of them once.
const ORIGIN_WORDS: [i64; 7] = [550, 560, 570, 580, 590, 921, 922];

/// The largest offset of `G92` that [`CoordinateOptions::default`] accepts, in millimetres.
pub const DEFAULT_MAX_OFFSET_MM: f64 = 100_000.0;

/// What [`interpret_coordinates`] needs to follow `G92`, `G28`, `G30`, `G53` and `G54`..`G59`.
///
/// Nothing here is invented: the default has no reference position and every work coordinate system at the machine
/// origin. Fill it from the machine configuration of your program. All positions are machine coordinates in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoordinateOptions {
    /// Where `G28` goes (`None`: not configured, `G28` is told with `reference-position-unset` and moves nothing).
    pub reference_g28: Option<Point3>,
    /// Where `G30` goes (`None`: not configured).
    pub reference_g30: Option<Point3>,
    /// The origin of each work coordinate system `G54`..`G59` in machine coordinates.
    pub work_offsets: [Point3; 6],
    /// The largest absolute value a `G92` offset may take, in millimetres (`offset-out-of-range` above it).
    pub max_offset_mm: f64,
}

impl Default for CoordinateOptions {
    fn default() -> Self {
        CoordinateOptions {
            reference_g28: None,
            reference_g30: None,
            work_offsets: [Point3::default(); 6],
            max_offset_mm: DEFAULT_MAX_OFFSET_MM,
        }
    }
}

/// The coordinate offsets in force at the end of a program walked by [`interpret_coordinates`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoordinateState {
    /// The active work coordinate system: 54 for `G54`, up to 59.
    pub work_system: u8,
    /// The origin of the active work coordinate system in machine coordinates.
    pub work_offset: Point3,
    /// The stored `G92` offset (zero after `G92.1`).
    pub g92_offset: Point3,
    /// Whether the `G92` offset is applied (it is not after `G92.2`).
    pub g92_active: bool,
    /// What is added to a work coordinate to get the machine coordinate: the work offset plus the `G92` offset when applied.
    pub offset: Point3,
}

impl Default for CoordinateState {
    fn default() -> Self {
        CoordinateState {
            work_system: 54,
            work_offset: Point3::default(),
            g92_offset: Point3::default(),
            g92_active: false,
            offset: Point3::default(),
        }
    }
}

/// The result of [`interpret_coordinates`]: the trace, with its positions in machine coordinates, and the offsets at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct CoordinateTrace {
    /// The motions and the notices, as [`interpret`] gives them.
    pub trace: Trace,
    /// The offsets in force at the end of the program.
    pub state: CoordinateState,
}

/// The most moves all the canned cycles of one program may stand for together. A line of a few bytes under a `G83` can stand for thousands of moves, so the
/// limit on the blocks of a program does not bound its trace: a hole that would pass this is refused with `program-too-long` and moves nothing.
pub const MAX_CYCLE_MOVES: usize = 2_000_000;

/// How [`interpret_with`] reads the state of the spindle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InterpretOptions {
    /// With `true`, `M3` or `M4` with a spindle speed of 0 do not count as the spindle (or laser) being on: in the laser mode of GRBL the power is the S word. The default is `false`.
    pub s0_is_off: bool,
}

/// How [`interpret_with_cycles`] follows the canned cycles `G81` (drill), `G82` (drill with a dwell) and `G83` (peck drill).
///
/// The rule is the one of a drilling cycle of a CNC controller in the XY plane with absolute distances: every hole goes to the position of its
/// block (the rest of the axes stay), the tool goes to the retract plane `R`, feeds down to `Z` and comes back up with a rapid; with `G98` (the
/// default of the controller) it comes back to the height it had before the cycle when that was higher than `R`, with `G99` to `R`. `Z`, `R` and
/// `Q` stay in force for the next hole. `G83` feeds down `Q` at a time and after each peck goes up to `R` with a rapid and comes back down with
/// a rapid to `clearance_mm` above the depth it had reached. A dwell (`P` of `G82`) moves nothing and is not part of the trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CycleOptions {
    /// How far above the depth of the last peck a `G83` stops its rapid move down, in millimetres (0: down to the depth itself). Not below zero.
    pub clearance_mm: f64,
    /// The most pecks one hole of `G83` may take (a `Q` far smaller than the depth is refused with `cycle-parameter-invalid`).
    pub max_pecks: usize,
}

impl Default for CycleOptions {
    fn default() -> Self {
        CycleOptions {
            clearance_mm: 0.0,
            max_pecks: 1000,
        }
    }
}

/// What [`interpret_with_more_cycles`] needs for the cycles that [`interpret_with_cycles`] does not follow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoreCycles {
    /// How far a `G73` comes back up after a peck to break the chip, in millimetres (0: it does not come back). It is a setting of the
    /// controller: take it from the machine configuration of your program. Not below zero.
    pub chip_break_mm: f64,
}

impl Default for MoreCycles {
    fn default() -> Self {
        MoreCycles { chip_break_mm: 0.5 }
    }
}

/// Walks a program like [`interpret_with_cycles`] and also follows `G73`, `G84`, `G85`, `G86` and `G89`, by the description of the cycles that
/// the RS274/NGC interpreter of NIST and the documentation of LinuxCNC give:
///
/// * `G73`: like `G83`, but after a peck the tool comes back up only [`MoreCycles::chip_break_mm`].
/// * `G84`, `G85`, `G89`: down at the feed, up to the retract plane at the feed, then a rapid to the return height. The turn of the spindle
///   backwards of a `G84` (tapping) is not part of a trace, and neither are dwells.
/// * `G86`: down at the feed, then the spindle is off while the tool comes up with a rapid.
///
/// `G87` and `G88` need a move by hand or an oriented spindle: they stay unsupported, move nothing and end the cycle in force. Every other
/// program is read as [`interpret_with_cycles`] reads it. Nothing was run on a machine.
pub fn interpret_with_more_cycles(
    program: &Program,
    options: &InterpretOptions,
    cycles: &CycleOptions,
    more: &MoreCycles,
) -> Trace {
    walk(program, options, None, Some(cycles), Some(more)).0
}

/// Walks a program like [`interpret_with`] and also follows the canned cycles `G81`, `G82` and `G83` as the moves they stand for (see [`CycleOptions`]).
/// Every other canned cycle (`G73`, `G84`..`G89`) and cutter compensation (`G41`, `G42`) are told as unsupported and move nothing, as in [`interpret`].
/// A cycle with no `R` or no `Z`, a depth that is not below `R`, a `G83` without a positive `Q`, or a cycle in incremental distance mode is
/// `cycle-parameter-missing` or `cycle-parameter-invalid` and moves nothing.
pub fn interpret_with_cycles(
    program: &Program,
    options: &InterpretOptions,
    cycles: &CycleOptions,
) -> Trace {
    walk(program, options, None, Some(cycles), None).0
}

/// Walks a program, keeping the modal state, and returns its motions.
pub fn interpret(program: &Program) -> Trace {
    interpret_with(program, &InterpretOptions::default())
}

/// Like [`interpret`] with the options of your own.
pub fn interpret_with(program: &Program, options: &InterpretOptions) -> Trace {
    walk(program, options, None, None, None).0
}

/// Like [`interpret_with`], and also follows the commands that move the origin: `G92` (and `G92.1`, `G92.2`, `G92.3`), `G28` and
/// `G30` (to the reference positions of `coordinates`), `G53` (machine coordinates for that block) and `G54`..`G59` (the
/// work offsets of `coordinates`).
///
/// The positions of the trace are machine coordinates in millimetres; the machine starts at X0 Y0 Z0. A program that uses none
/// of these commands gives the same trace as [`interpret_with`]. What cannot be followed is told with a diagnostic
/// (`reference-position-unset`, `g53-motion-unsupported`, `g92-axes-missing`, `offset-out-of-range`).
pub fn interpret_coordinates(
    program: &Program,
    options: &InterpretOptions,
    coordinates: &CoordinateOptions,
) -> CoordinateTrace {
    let (trace, state) = walk(program, options, Some(coordinates), None, None);
    CoordinateTrace { trace, state }
}

fn initial_state(
    options: &InterpretOptions,
    coordinates: Option<&CoordinateOptions>,
    cycles: Option<&CycleOptions>,
) -> State {
    State {
        inches: false,
        absolute: true,
        absolute_arc_centre: false,
        position: Point3::default(),
        feed: 0.0,
        speed: 0.0,
        spindle_on: false,
        tool: None,
        motion: None,
        cancelled: false,
        seen_move: false,
        plane_xy: true,
        s0_is_off: options.s0_is_off,
        track: coordinates.is_some(),
        coord: coordinates.copied().unwrap_or_default(),
        work: 0,
        g92: Point3::default(),
        g92_on: false,
        cycles: cycles.copied(),
        cycle: None,
        more: None,
        cycle_r: None,
        cycle_z: None,
        cycle_q: None,
        cycle_to_r: false,
        cycle_moves: 0,
        compensate: false,
        origins_told: 0,
    }
}

fn walk(
    program: &Program,
    options: &InterpretOptions,
    coordinates: Option<&CoordinateOptions>,
    cycles: Option<&CycleOptions>,
    more: Option<&MoreCycles>,
) -> (Trace, CoordinateState) {
    let mut state = initial_state(options, coordinates, cycles);
    state.more = more.copied();
    let mut trace = Trace {
        diagnostics: program.diagnostics.clone(),
        ..Trace::default()
    };
    for block in &program.blocks {
        if trace.ended {
            diag(
                &mut trace,
                block.line,
                Severity::Error,
                codes::TEXT_AFTER_END,
                "the program went on after M2/M30: a controller runs what it is sent, and it was not looked at",
            );
            break;
        }
        run_block(block, &mut state, &mut trace, program.dialect);
    }
    let end = coordinate_state(&state);
    (trace, end)
}

fn add(a: Point3, b: Point3) -> Point3 {
    Point3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}

/// What is added to a work coordinate to get the machine one (zero when the coordinates are not followed).
fn active_offset(st: &State) -> Point3 {
    if !st.track {
        return Point3::default();
    }
    let work = st.coord.work_offsets[st.work];
    if st.g92_on {
        add(work, st.g92)
    } else {
        work
    }
}

fn coordinate_state(st: &State) -> CoordinateState {
    CoordinateState {
        work_system: 54 + st.work as u8,
        work_offset: st.coord.work_offsets[st.work],
        g92_offset: st.g92,
        g92_active: st.g92_on,
        offset: active_offset(st),
    }
}

/// A coordinate shifted by an offset; a zero offset leaves it as it is (a negative zero stays one).
fn shifted(value: f64, offset: f64) -> f64 {
    if offset == 0.0 {
        value
    } else {
        value + offset
    }
}

/// What a G word does to the coordinates when they are followed.
enum CoordWord {
    /// Not a word about coordinates: the usual rules read it.
    Unhandled,
    /// Done.
    Handled,
    /// Done, and the axis words of the block are not a move.
    SkipMotion,
    /// `G53`: the move of this block is in machine coordinates.
    Machine,
    /// `G28` (false) or `G30` (true): go to its reference position after the move through the point of the block.
    Reference(bool),
}

fn word_mm(st: &State, v: f64) -> f64 {
    if st.inches {
        v * MM_PER_INCH
    } else {
        v
    }
}

fn coordinate_word(code: i64, block: &Block, st: &mut State, trace: &mut Trace) -> CoordWord {
    match code {
        540 | 550 | 560 | 570 | 580 | 590 => {
            st.work = ((code - 540) / 10) as usize;
            CoordWord::Handled
        }
        920 => {
            set_g92(block, st, trace);
            CoordWord::SkipMotion
        }
        921 => {
            st.g92 = Point3::default();
            st.g92_on = false;
            CoordWord::SkipMotion
        }
        922 => {
            st.g92_on = false;
            CoordWord::SkipMotion
        }
        923 => {
            st.g92_on = true;
            CoordWord::SkipMotion
        }
        530 => CoordWord::Machine,
        280 | 300 => {
            let reference = if code == 280 {
                st.coord.reference_g28
            } else {
                st.coord.reference_g30
            };
            let usable =
                reference.is_some_and(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
            if usable {
                CoordWord::Reference(code == 300)
            } else {
                diag(
                    trace,
                    block.line,
                    Severity::Warning,
                    codes::REFERENCE_POSITION_UNSET,
                    format!(
                        "G{} was read but no reference position is configured for it: it moved nothing and the positions after it may be wrong",
                        code / 10
                    ),
                );
                CoordWord::SkipMotion
            }
        }
        _ => CoordWord::Unhandled,
    }
}

/// `G92`: the work position of the axes written becomes the value given, without moving.
fn set_g92(block: &Block, st: &mut State, trace: &mut Trace) {
    let work = st.coord.work_offsets[st.work];
    let limit = st.coord.max_offset_mm;
    let axes = [
        ('X', st.position.x, work.x),
        ('Y', st.position.y, work.y),
        ('Z', st.position.z, work.z),
    ];
    let mut next = [st.g92.x, st.g92.y, st.g92.z];
    let mut any_axis = false;
    let mut accepted = false;
    for (slot, (letter, position, origin)) in next.iter_mut().zip(axes) {
        let Some(v) = block.get(letter) else {
            continue;
        };
        any_axis = true;
        let candidate = position - origin - word_mm(st, v);
        if candidate.abs() > limit {
            diag(
                trace,
                block.line,
                Severity::Error,
                codes::OFFSET_OUT_OF_RANGE,
                format!("the G92 offset of {letter} would be {candidate:.3} mm, more than the limit of {limit} mm: it was not changed"),
            );
        } else {
            *slot = candidate;
            accepted = true;
        }
    }
    st.g92 = Point3 {
        x: next[0],
        y: next[1],
        z: next[2],
    };
    if accepted {
        st.g92_on = true;
    } else if !any_axis
        && !block
            .words
            .iter()
            .any(|w| matches!(w.letter, 'A' | 'B' | 'C' | 'E' | 'U' | 'V' | 'W'))
    {
        diag(
            trace,
            block.line,
            Severity::Warning,
            codes::G92_AXES_MISSING,
            "G92 has no axis word: the offset was not changed",
        );
    }
}

/// `G28` / `G30`: the move through the point of the block (not in Marlin, where the axes only say which ones go home), then the
/// axes written (all of them when there is none) go to the reference position.
fn run_reference(
    block: &Block,
    st: &mut State,
    trace: &mut Trace,
    g30: bool,
    dialect: Dialect,
    scale: impl Fn(&State, f64) -> f64,
) {
    let reference = if g30 {
        st.coord.reference_g30
    } else {
        st.coord.reference_g28
    };
    let Some(home) = reference else {
        return;
    };
    let listed = |letter: char| block.get(letter).is_some();
    let any_listed = listed('X') || listed('Y') || listed('Z');
    if any_listed && dialect != Dialect::Marlin {
        run_motion(block, st, trace, 0, false, scale);
    }
    let from = st.position;
    let pick = |letter: char, current: f64, target: f64| {
        if any_listed && !listed(letter) {
            current
        } else {
            target
        }
    };
    let to = Point3 {
        x: pick('X', from.x, home.x),
        y: pick('Y', from.y, home.y),
        z: pick('Z', from.z, home.z),
    };
    if to != from {
        st.seen_move = true;
        st.position = to;
        push(block, st, trace, Motion::Rapid, from, to);
    }
}

fn diag(
    trace: &mut Trace,
    line: usize,
    severity: Severity,
    code: &'static str,
    message: impl Into<String>,
) {
    if trace.diagnostics.len() > MAX_DIAGNOSTICS {
        return;
    }
    if trace.diagnostics.len() == MAX_DIAGNOSTICS {
        trace.diagnostics.push(Diagnostic::new(
            line,
            Severity::Error,
            codes::TOO_MANY_DIAGNOSTICS,
            format!("more than {MAX_DIAGNOSTICS} diagnostics: the rest are not kept"),
        ));
        return;
    }
    trace
        .diagnostics
        .push(Diagnostic::new(line, severity, code, message));
}

/// A G word as ten times its number (`G91.1` is 911); a number with more decimals is no code at all.
fn g_code(v: f64) -> i64 {
    let tenths = (v * 10.0).round();
    if (v * 10.0 - tenths).abs() < 1e-6 && v >= 0.0 {
        tenths as i64
    } else {
        -1
    }
}

/// What a controller refuses before it runs anything of the block: a word written twice, and two codes that cannot both hold.
fn check_words(block: &Block, trace: &mut Trace, dialect: Dialect) {
    let mut seen = [false; 26];
    let mut twice = None;
    for w in &block.words {
        if matches!(w.letter, 'G' | 'M') || !w.letter.is_ascii_uppercase() {
            continue;
        }
        let at = usize::from(w.letter as u8 - b'A');
        if std::mem::replace(&mut seen[at], true) {
            twice = Some(w.letter);
        }
    }
    if let Some(letter) = twice {
        diag(
            trace,
            block.line,
            Severity::Error,
            codes::WORD_REPEATED,
            format!("the word '{letter}' is written twice: the controller refuses the line"),
        );
    }
    let count = |letter: char, group: &[i64]| {
        block
            .words
            .iter()
            .filter(|w| w.letter == letter && group.contains(&g_code(w.value)))
            .count()
    };
    // Marlin takes one command a line, so its groups are not those of a CNC controller
    if dialect != Dialect::Marlin
        && (count('G', &[0, 10, 20, 30, 800]) > 1
            || count('G', &[200, 210]) > 1
            || count('G', &[900, 910]) > 1
            || count('G', &[170, 180, 190]) > 1
            || count('M', &[30, 40, 50]) > 1)
    {
        diag(
            trace,
            block.line,
            Severity::Error,
            codes::WORD_REPEATED,
            "two codes of the same group on one line: the controller refuses the line",
        );
    }
}

/// A word that moves the origin the positions are measured from, in a reader that does not follow it: told at its first line only,
/// as some programs write the work system again and again.
fn tell_origin_change(code: i64, line: usize, st: &mut State, trace: &mut Trace) {
    let Some(at) = ORIGIN_WORDS.iter().position(|&word| word == code) else {
        return;
    };
    if st.origins_told & (1 << at) != 0 {
        return;
    }
    st.origins_told |= 1 << at;
    let message = match code {
        921 | 922 => format!(
            "G92.{} cancels the offset of G92, which is not followed: the machine may move from another origin than the one read",
            code % 10
        ),
        _ => format!(
            "G{} selects another work origin, which is not followed: the positions are read as written",
            code / 10
        ),
    };
    diag(
        trace,
        line,
        Severity::Warning,
        codes::ORIGIN_CHANGED,
        message,
    );
}

fn run_block(block: &Block, st: &mut State, trace: &mut Trace, dialect: Dialect) {
    let scale = |st: &State, v: f64| if st.inches { v * MM_PER_INCH } else { v };
    // the units of the block come first, wherever G20/G21 are written: the feed of `F10 G20` is in inches (as the controller reads it)
    for word in &block.words {
        if word.letter == 'G' {
            match g_code(word.value) {
                200 => st.inches = true,
                210 => st.inches = false,
                _ => {}
            }
        }
    }
    // a block with a feature that is not supported does not move anything
    let mut skip_motion = false;
    // G53: the move of this block is in machine coordinates
    let mut machine = false;
    // G28 (false) or G30 (true) with a reference position
    let mut reference: Option<bool> = None;
    check_words(block, trace, dialect);
    // 1. the modal words, in the order of the block
    for word in &block.words {
        let v = word.value;
        match word.letter {
            'G' => {
                let code = g_code(v); // G91.1 -> 911
                if st.track {
                    match coordinate_word(code, block, st, trace) {
                        CoordWord::Unhandled => {}
                        CoordWord::Handled => continue,
                        CoordWord::SkipMotion => {
                            skip_motion = true;
                            continue;
                        }
                        CoordWord::Machine => {
                            machine = true;
                            continue;
                        }
                        CoordWord::Reference(g30) => {
                            skip_motion = true;
                            reference = Some(g30);
                            continue;
                        }
                    }
                }
                match code {
                    0 | 10 | 20 | 30 => {
                        st.motion = Some((code / 10) as u32);
                        st.cancelled = false;
                        st.cycle = None;
                    }
                    800 => {
                        st.motion = None;
                        st.cancelled = true;
                        st.cycle = None;
                    }
                    810 | 820 | 830 if st.cycles.is_some() => {
                        st.motion = None;
                        st.cancelled = false;
                        st.cycle = Some((code / 10) as u32);
                    }
                    730 | 840 | 850 | 860 | 890 if st.more.is_some() => {
                        st.motion = None;
                        st.cancelled = false;
                        st.cycle = Some((code / 10) as u32);
                    }
                    980 | 990 if st.cycles.is_some() => st.cycle_to_r = code == 990,
                    930 | 950 => diag(
                        trace,
                        block.line,
                        Severity::Error,
                        codes::FEED_MODE_UNSUPPORTED,
                        format!(
                            "G{v} changes what F means: the speeds of this program cannot be told"
                        ),
                    ),
                    430 | 431 | 440 => {
                        // G43.1 takes the axis word as the offset: it is not a move
                        skip_motion |= code == 431;
                        diag(
                            trace,
                            block.line,
                            Severity::Warning,
                            codes::POSITION_UNTRACKED,
                            format!("the tool length offset of G{v} is not tracked: the heights after it may be wrong"),
                        );
                    }
                    200 => st.inches = true,
                    210 => st.inches = false,
                    900 => st.absolute = true,
                    910 => st.absolute = false,
                    901 => st.absolute_arc_centre = true,
                    911 => st.absolute_arc_centre = false,
                    170 => st.plane_xy = true,
                    180 | 190 => {
                        st.plane_xy = false;
                        diag(
                            trace,
                            block.line,
                            Severity::Error,
                            codes::PLANE_UNSUPPORTED,
                            "only the XY plane (G17) is supported for arcs: the arcs after G18/G19 are drawn as lines",
                        );
                    }
                    40 | 400 | 540 | 940 | 500 | 610 | 640 | 490 => {}
                    // the offsets are not followed here (see `coordinate_word` for the reader that does)
                    550 | 560 | 570 | 580 | 590 | 921 | 922 => {
                        tell_origin_change(code, block.line, st, trace);
                    }
                    // The words of these blocks are not a move of the modal motion: reading them as one would invent a cut.
                    // Their effect on the position is not tracked, so what comes after may be offset.
                    280 | 300 | 920 | 530 | 100 | 380..=395 => {
                        skip_motion = true;
                        diag(
                            trace,
                            block.line,
                            Severity::Warning,
                            codes::POSITION_UNTRACKED,
                            format!(
                                "G{} was read but its effect on the position is not tracked: the positions after it may be wrong",
                                v
                            ),
                        );
                    }
                    410 | 420 if st.compensate => {}
                    410 | 420 => {
                        skip_motion = true;
                        diag(
                            trace,
                            block.line,
                            Severity::Error,
                            codes::CUTTER_COMPENSATION_UNSUPPORTED,
                            "cutter radius compensation (G41/G42) is not supported",
                        );
                    }
                    c if (810..=890).contains(&c) => {
                        skip_motion = true;
                        // the holes written after it are not holes of the cycle that was in force before
                        if st.more.is_some() {
                            st.cycle = None;
                            st.motion = None;
                            st.cancelled = true;
                        }
                        diag(
                            trace,
                            block.line,
                            Severity::Error,
                            codes::CANNED_CYCLE_UNSUPPORTED,
                            format!("canned cycles (G{v}) are not supported"),
                        );
                    }
                    _ => {
                        // with axis words the unknown code may say what they mean: reading them as the modal move would invent one
                        let takes_axes = block
                            .words
                            .iter()
                            .any(|w| matches!(w.letter, 'X' | 'Y' | 'Z'));
                        skip_motion |= takes_axes;
                        let severity = if takes_axes {
                            Severity::Error
                        } else {
                            Severity::Warning
                        };
                        diag(
                            trace,
                            block.line,
                            severity,
                            codes::UNKNOWN_G_CODE,
                            format!("G{v} is not known and was ignored"),
                        );
                    }
                }
            }
            'M' if v.fract() != 0.0 || v < 0.0 => diag(
                trace,
                block.line,
                Severity::Error,
                codes::UNKNOWN_M_CODE,
                format!("M{v} is not known and was ignored"),
            ),
            'M' => match v as i64 {
                0 | 1 => {}
                2 | 30 => trace.ended = true,
                3 | 4 => st.spindle_on = true,
                5 => st.spindle_on = false,
                6 => {}
                7..=9 => {}
                104 | 109 | 140 | 190 | 106 | 107 | 23 | 28 | 29 | 32 | 117 | 118 | 550 | 551
                    if dialect == Dialect::Marlin => {}
                _ => diag(
                    trace,
                    block.line,
                    Severity::Warning,
                    codes::UNKNOWN_M_CODE,
                    format!("M{v} is not known and was ignored"),
                ),
            },
            'F' => {
                if v < 0.0 {
                    diag(
                        trace,
                        block.line,
                        Severity::Error,
                        codes::NEGATIVE_FEED,
                        "a negative feed rate was ignored",
                    );
                } else {
                    st.feed = scale(st, v);
                }
            }
            'S' => {
                if v < 0.0 {
                    diag(
                        trace,
                        block.line,
                        Severity::Error,
                        codes::NEGATIVE_SPINDLE,
                        "a negative spindle speed was ignored",
                    );
                } else {
                    st.speed = v;
                }
            }
            'T' => {
                if v >= 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) {
                    st.tool = Some(v as u32);
                } else {
                    diag(
                        trace,
                        block.line,
                        Severity::Error,
                        codes::TOOL_NUMBER_INVALID,
                        "a tool number that is not a whole number was ignored",
                    );
                }
            }
            'E' if dialect == Dialect::Grbl => diag(
                trace,
                block.line,
                Severity::Error,
                codes::UNKNOWN_WORD,
                "GRBL has no word 'E': it refuses the line",
            ),
            'P' | 'L' | 'N' | 'H' | 'D' | 'E' | 'R' | 'X' | 'Y' | 'Z' | 'I' | 'J' | 'K' | 'A'
            | 'B' | 'C' | 'U' | 'V' | 'W' | 'Q' => {}
            other => diag(
                trace,
                block.line,
                Severity::Warning,
                codes::UNKNOWN_WORD,
                format!("the word '{other}' is not known and was ignored"),
            ),
        }
    }
    // 2. the motion of the block
    if let Some(g30) = reference {
        run_reference(block, st, trace, g30, dialect, scale);
        return;
    }
    let has_axis = block
        .words
        .iter()
        .any(|w| matches!(w.letter, 'X' | 'Y' | 'Z'));
    if !has_axis || skip_motion {
        return;
    }
    if let (Some(cycle), false) = (st.cycle, machine) {
        run_cycle(block, st, trace, cycle, scale);
        return;
    }
    let code = match st.motion {
        Some(code) => code,
        // G80 took the motion mode away
        None if st.cancelled => {
            diag(
                trace,
                block.line,
                Severity::Error,
                codes::UNKNOWN_WORD,
                "axis words after G80 with no new G0/G1/G2/G3: the controller refuses the line",
            );
            return;
        }
        None => {
            if !st.seen_move {
                diag(
                    trace,
                    block.line,
                    Severity::Warning,
                    codes::IMPLIED_RAPID,
                    "an axis word comes before any G0/G1/G2/G3: it was taken as a rapid (G0)",
                );
            }
            st.motion = Some(0);
            0
        }
    };
    if machine && code > 1 {
        diag(
            trace,
            block.line,
            Severity::Error,
            codes::G53_MOTION_UNSUPPORTED,
            "G53 moves only with G0 or G1: the block moved nothing",
        );
        return;
    }
    run_motion(block, st, trace, code, machine, scale);
}

/// One move of a cycle from `here`, which is where the tool is afterwards.
fn cycle_step(
    block: &Block,
    st: &mut State,
    trace: &mut Trace,
    here: &mut Point3,
    motion: Motion,
    to: Point3,
) {
    if to != *here {
        st.position = to;
        push(block, st, trace, motion, *here, to);
        *here = to;
    }
}

/// A hole of a canned cycle at the position of the block (see [`CycleOptions`] and [`MoreCycles`]).
fn run_cycle(
    block: &Block,
    st: &mut State,
    trace: &mut Trace,
    cycle: u32,
    scale: impl Fn(&State, f64) -> f64,
) {
    let options = st.cycles.unwrap_or_default();
    let refuse = |trace: &mut Trace, code: &'static str, why: String| {
        diag(trace, block.line, Severity::Error, code, why);
    };
    if !st.absolute {
        refuse(
            trace,
            codes::CYCLE_PARAMETER_INVALID,
            format!("G{cycle} in incremental distance mode (G91) is not followed: the block moved nothing"),
        );
        return;
    }
    if !st.plane_xy {
        refuse(
            trace,
            codes::PLANE_UNSUPPORTED,
            format!("G{cycle} outside the XY plane is not followed: the block moved nothing"),
        );
        return;
    }
    if let Some(v) = block.get('R') {
        st.cycle_r = Some(v);
    }
    if let Some(v) = block.get('Z') {
        st.cycle_z = Some(v);
    }
    if let Some(v) = block.get('Q') {
        st.cycle_q = Some(v);
    }
    let (Some(r), Some(z)) = (st.cycle_r, st.cycle_z) else {
        refuse(
            trace,
            codes::CYCLE_PARAMETER_MISSING,
            format!(
                "G{cycle} needs the retract plane (R) and the depth (Z): the block moved nothing"
            ),
        );
        return;
    };
    let (r, z) = (scale(st, r), scale(st, z));
    let offset = active_offset(st);
    let (r, z) = (shifted(r, offset.z), shifted(z, offset.z));
    if !r.is_finite() || !z.is_finite() || z >= r {
        refuse(
            trace,
            codes::CYCLE_PARAMETER_INVALID,
            format!("the depth of G{cycle} ({z:.3} mm) is not below its retract plane ({r:.3} mm): the block moved nothing"),
        );
        return;
    }
    let peck = if cycle == 83 || cycle == 73 {
        let q = st.cycle_q.map(|q| scale(st, q)).unwrap_or(0.0);
        if !(q > 0.0 && q.is_finite()) {
            refuse(
                trace,
                codes::CYCLE_PARAMETER_MISSING,
                format!("G{cycle} needs a peck (Q) above zero: the block moved nothing"),
            );
            return;
        }
        if ((r - z) / q).ceil() > options.max_pecks as f64 {
            refuse(
                trace,
                codes::CYCLE_PARAMETER_INVALID,
                format!(
                    "G{cycle} would take more than {} pecks: the block moved nothing",
                    options.max_pecks
                ),
            );
            return;
        }
        Some(q)
    } else {
        None
    };
    // at most four moves to reach the hole and leave it, and three for each peck (the float cast saturates)
    let pecks = peck.map_or(1.0, |q| ((r - z) / q).ceil()) as usize;
    let moves = pecks.saturating_mul(3).saturating_add(4);
    if moves > MAX_CYCLE_MOVES - st.cycle_moves {
        refuse(
            trace,
            codes::PROGRAM_TOO_LONG,
            format!(
                "the canned cycles of the program stand for more than {MAX_CYCLE_MOVES} moves: the block moved nothing"
            ),
        );
        return;
    }
    st.cycle_moves += moves;
    st.seen_move = true;
    let start = st.position;
    let at = |letter: char, current: f64, shift: f64| match block.get(letter) {
        Some(v) => shifted(scale(st, v), shift),
        None => current,
    };
    let (x, y) = (at('X', start.x, offset.x), at('Y', start.y, offset.y));
    // up to the retract plane first when the tool is below it, then across
    let safe = start.z.max(r);
    let mut here = start;
    let mut go = |st: &mut State, trace: &mut Trace, motion: Motion, to: Point3| {
        cycle_step(block, st, trace, &mut here, motion, to);
    };
    go(st, trace, Motion::Rapid, Point3 { z: safe, ..start });
    go(st, trace, Motion::Rapid, Point3 { x, y, z: safe });
    go(st, trace, Motion::Rapid, Point3 { x, y, z: r });
    if st.feed == 0.0 {
        diag(
            trace,
            block.line,
            Severity::Warning,
            codes::FEED_MISSING,
            "a cutting move was made with no feed rate set",
        );
    }
    match peck {
        None => go(st, trace, Motion::Linear, Point3 { x, y, z }),
        Some(q) => {
            let mut depth = r;
            while depth > z {
                let next = (depth - q).max(z);
                go(st, trace, Motion::Linear, Point3 { x, y, z: next });
                depth = next;
                if depth > z && cycle == 73 {
                    let chip_break = st.more.map_or(0.0, |m| m.chip_break_mm.max(0.0));
                    let up = (depth + chip_break).min(r);
                    go(st, trace, Motion::Rapid, Point3 { x, y, z: up });
                } else if depth > z {
                    go(st, trace, Motion::Rapid, Point3 { x, y, z: r });
                    let down = (depth + options.clearance_mm.max(0.0)).min(r);
                    go(st, trace, Motion::Rapid, Point3 { x, y, z: down });
                }
            }
        }
    }
    let back = if st.cycle_to_r { r } else { safe };
    // a tap and a boring bar that does not stop come out at the feed; G86 stops the spindle while it comes out
    if matches!(cycle, 84 | 85 | 89) {
        go(st, trace, Motion::Linear, Point3 { x, y, z: r });
    }
    let spindle_on = st.spindle_on;
    if cycle == 86 {
        st.spindle_on = false;
    }
    go(st, trace, Motion::Rapid, Point3 { x, y, z: back });
    st.spindle_on = spindle_on;
}

fn run_motion(
    block: &Block,
    st: &mut State,
    trace: &mut Trace,
    code: u32,
    machine: bool,
    scale: impl Fn(&State, f64) -> f64,
) {
    st.seen_move = true;
    let from = st.position;
    // G53 is in machine coordinates, and then so is the distance mode of the block: absolute
    let offset = if machine {
        Point3::default()
    } else {
        active_offset(st)
    };
    let target = |letter: char, current: f64, shift: f64, st: &State| -> f64 {
        match block.get(letter) {
            Some(v) => {
                let mm = scale(st, v);
                if st.absolute || machine {
                    shifted(mm, shift)
                } else {
                    current + mm
                }
            }
            None => current,
        }
    };
    let to = Point3 {
        x: target('X', from.x, offset.x, st),
        y: target('Y', from.y, offset.y, st),
        z: target('Z', from.z, offset.z, st),
    };
    let motion = match code {
        0 => Motion::Rapid,
        1 => Motion::Linear,
        2 | 3 => {
            let (i, j, r) = (block.get('I'), block.get('J'), block.get('R'));
            let centre = if !st.plane_xy {
                diag(
                    trace,
                    block.line,
                    Severity::Error,
                    codes::PLANE_UNSUPPORTED,
                    "an arc outside the XY plane was drawn as a straight line",
                );
                None
            } else if i.is_some() || j.is_some() {
                let i_mm = scale(st, i.unwrap_or(0.0));
                let j_mm = scale(st, j.unwrap_or(0.0));
                let c = if st.absolute_arc_centre {
                    (shifted(i_mm, offset.x), shifted(j_mm, offset.y))
                } else {
                    (from.x + i_mm, from.y + j_mm)
                };
                // the centre must be as far from the start as from the end (a controller refuses an arc that is not)
                let (r0, r1) = (
                    (from.x - c.0).hypot(from.y - c.1),
                    (to.x - c.0).hypot(to.y - c.1),
                );
                let delta = (r0 - r1).abs();
                if delta > 0.005 && (delta > 0.5 || delta > 0.001 * r0) {
                    diag(
                        trace,
                        block.line,
                        Severity::Error,
                        codes::ARC_RADIUS_MISMATCH,
                        format!("the arc is {r0:.3} mm from its centre at the start and {r1:.3} mm at the end"),
                    );
                }
                Some(c)
            } else if let Some(r) = r {
                match centre_from_radius(from, to, scale(st, r), code == 2) {
                    Some(c) => Some(c),
                    None => {
                        diag(trace, block.line, Severity::Error, codes::ARC_RADIUS_UNREACHABLE, "an arc with a radius (R) that does not reach from its start to its end was drawn as a straight line");
                        None
                    }
                }
            } else {
                diag(
                    trace,
                    block.line,
                    Severity::Error,
                    codes::ARC_CENTRE_MISSING,
                    "an arc has no centre (I/J) and no radius (R): it was drawn as a straight line",
                );
                None
            };
            match centre {
                Some(center) if code == 2 => Motion::ArcCw { center },
                Some(center) => Motion::ArcCcw { center },
                None => Motion::Linear,
            }
        }
        _ => Motion::Linear,
    };
    if !matches!(motion, Motion::Rapid) && st.feed == 0.0 {
        diag(
            trace,
            block.line,
            Severity::Warning,
            codes::FEED_MISSING,
            "a cutting move was made with no feed rate set",
        );
    }
    st.position = to;
    push(block, st, trace, motion, from, to);
}

fn push(block: &Block, st: &State, trace: &mut Trace, motion: Motion, from: Point3, to: Point3) {
    let segment = Segment {
        line: block.line,
        motion,
        from,
        to,
        feed: st.feed,
        spindle_speed: st.speed,
        spindle_on: st.spindle_on && !(st.s0_is_off && st.speed == 0.0),
        tool: st.tool,
    };
    account(trace, segment);
}

/// Adds a segment to the trace, with its length and its box.
fn account(trace: &mut Trace, segment: Segment) {
    let (from, to, motion) = (segment.from, segment.to, segment.motion);
    let length = match motion {
        Motion::ArcCw { center } | Motion::ArcCcw { center } => arc_length(&segment, center),
        _ => ((to.x - from.x).powi(2) + (to.y - from.y).powi(2) + (to.z - from.z).powi(2)).sqrt(),
    };
    if matches!(motion, Motion::Rapid) {
        trace.rapid_length_mm += length;
    } else {
        trace.cutting_length_mm += length;
    }
    if trace.segments.is_empty() {
        trace.min = from;
        trace.max = from;
    }
    let mut reached = vec![from, to];
    if let Motion::ArcCw { center } | Motion::ArcCcw { center } = motion {
        reached.extend(arc_extremes(
            from,
            to,
            center,
            matches!(motion, Motion::ArcCw { .. }),
        ));
    }
    for p in reached {
        trace.min = Point3 {
            x: trace.min.x.min(p.x),
            y: trace.min.y.min(p.y),
            z: trace.min.z.min(p.z),
        };
        trace.max = Point3 {
            x: trace.max.x.max(p.x),
            y: trace.max.y.max(p.y),
            z: trace.max.z.max(p.z),
        };
    }
    trace.segments.push(segment);
}

/// The points of an arc where it reaches the most extreme X or Y (the four points of its circle that lie within its sweep): the arc bulges out
/// past its two ends, and the box of the motion has to hold that.
fn arc_extremes(from: Point3, to: Point3, center: (f64, f64), clockwise: bool) -> Vec<Point3> {
    let r = (from.x - center.0).hypot(from.y - center.1);
    if r == 0.0 {
        return Vec::new();
    }
    let tau = std::f64::consts::TAU;
    let a0 = (from.y - center.1).atan2(from.x - center.0);
    let a1 = (to.y - center.1).atan2(to.x - center.0);
    // the angle covered, counter-clockwise positive; a start that is also the end is a whole circle
    let mut sweep = (a1 - a0).rem_euclid(tau);
    if clockwise {
        sweep = if sweep == 0.0 { -tau } else { sweep - tau };
    } else if sweep == 0.0 {
        sweep = tau;
    }
    let mut out = Vec::new();
    for k in 0..4 {
        let cardinal = f64::from(k) * std::f64::consts::FRAC_PI_2;
        // how far from the start, going the way of the arc, this point of the circle is
        let away = if sweep >= 0.0 {
            (cardinal - a0).rem_euclid(tau)
        } else {
            -((a0 - cardinal).rem_euclid(tau))
        };
        if away.abs() <= sweep.abs() {
            out.push(Point3 {
                x: center.0 + r * cardinal.cos(),
                y: center.1 + r * cardinal.sin(),
                z: from.z,
            });
        }
    }
    out
}

/// The centre of the arc that goes from `from` to `to` with radius `r` (positive: the smaller arc, negative: the larger one), or None when the points are
/// further apart than the diameter or coincide.
fn centre_from_radius(from: Point3, to: Point3, r: f64, clockwise: bool) -> Option<(f64, f64)> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let d2 = dx * dx + dy * dy;
    if d2 == 0.0 || r == 0.0 {
        return None;
    }
    let radius = r.abs();
    let h2 = radius * radius - d2 / 4.0;
    if h2 < -1e-9 {
        return None;
    }
    let h = h2.max(0.0).sqrt();
    let d = d2.sqrt();
    let (mx, my) = ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    // seen from the start, the centre of a clockwise minor arc is to the right of the chord and that of a counter-clockwise one to the left
    let (nx, ny) = if clockwise {
        (dy / d, -dx / d)
    } else {
        (-dy / d, dx / d)
    };
    let side = if r > 0.0 { 1.0 } else { -1.0 };
    Some((mx + side * h * nx, my + side * h * ny))
}

/// The length of the arc of a segment around `center`; a full circle when the end is the start.
fn arc_length(segment: &Segment, center: (f64, f64)) -> f64 {
    let (from, to) = (segment.from, segment.to);
    let radius = ((from.x - center.0).powi(2) + (from.y - center.1).powi(2)).sqrt();
    let a0 = (from.y - center.1).atan2(from.x - center.0);
    let a1 = (to.y - center.1).atan2(to.x - center.0);
    let tau = std::f64::consts::TAU;
    let mut sweep = match segment.motion {
        Motion::ArcCw { .. } => a0 - a1,
        _ => a1 - a0,
    };
    while sweep <= 0.0 {
        sweep += tau;
    }
    while sweep > tau {
        sweep -= tau;
    }
    if (from.x - to.x).abs() < 1e-9 && (from.y - to.y).abs() < 1e-9 {
        sweep = tau;
    }
    let flat = radius * sweep;
    (flat * flat + (to.z - from.z).powi(2)).sqrt()
}
