// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-hpgl/src/lib.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! # eh3d-parser-hpgl
//!
//! A tolerant reader of HP-GL plot files and of the plot files of the Bungard machines (the same language, 40 plotter units to the millimetre).
//!
//! [`parse`] reads the text of a plot and returns the paths the pen draws, each with its pen, in whole plotter units: `IN`, `DF`, `SP`, `PU`, `PD`, `PA`,
//! `PR`, the arcs and the circles (`AA`, `AR`, `CI`, cut into chords) and the scaling of user units (`SC` laid on the two points of `IP`). `PA` and `PR`
//! set how the coordinates of the following `PU` and `PD` are read, until the other one, `IN` or `DF`. One plotter unit is [`UNIT_MM`] of a millimetre and
//! the origin is the lower left corner (the HP 7475A convention).
//!
//! A command ends at a `;` or where the next one starts: a line break is a blank, so a command may go on over several lines, and a line that starts with
//! the two letters of a command ends the one before. A pen command also ends where another one the reader knows follows it on the same line.
//! At the first field of a pen command that is not a number the rest of that command is left out, so no number takes the place of another.
//!
//! Nothing here panics on any input, and nothing is dropped in silence: a field that is not a number, a coordinate without its pair, numbers that belong to
//! no command, a command that changes
//! what is cut and is not followed (a rotation, a rectangle, a window, a character) and a scaling that is not applied as written are each a [`Diagnostic`]
//! with its line, with the codes `hpgl-number-invalid`, `hpgl-coordinates-odd`, `hpgl-geometry-unfollowed` and `hpgl-scaling-misread`.
//! Other commands that draw nothing (a line type, a pen speed) are counted in [`Plot::ignored`].
//!
//! A reading is bounded: [`ParseLimits`] holds the most points, the most diagnostics and the most time one reading may take.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::string_slice)]

use eh3d_parser_common::decode_input;
pub use eh3d_parser_common::{
    codes, Deadline, Diagnostic, InputError, InputLimits, Severity, DEFAULT_MAX_MS,
};

/// The length of one plotter unit, in millimetres.
pub const UNIT_MM: f64 = 0.025;

/// The number of chords of a whole circle that a reading cuts arcs and circles into by default (one every 5 degrees).
pub const SEGMENTS_PER_CIRCLE: u32 = 72;

/// The most points a reading keeps by default.
pub const MAX_POINTS: usize = 20_000_000;

/// The most diagnostics a reading keeps by default.
pub const MAX_DIAGNOSTICS: usize = 100_000;

/// A run of points the pen draws with one pen.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The pen, which selects the tool of a routing machine.
    pub pen: u8,
    /// The points, in plotter units.
    pub points: Vec<(i32, i32)>,
}

/// What a reading returns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plot {
    /// The paths, in the order they were drawn. A path has at least two points.
    pub paths: Vec<Path>,
    /// How many commands were left out because they draw nothing the reader follows.
    pub ignored: usize,
    /// What the reader noticed.
    pub diagnostics: Vec<Diagnostic>,
}

impl Plot {
    /// The bounding box in millimetres: (min x, min y, max x, max y).
    pub fn bounds_mm(&self) -> Option<(f64, f64, f64, f64)> {
        let mut points = self.paths.iter().flat_map(|p| p.points.iter());
        let first = points.next()?;
        let mut b = (first.0, first.1, first.0, first.1);
        for &(x, y) in points {
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
        Some((
            f64::from(b.0) * UNIT_MM,
            f64::from(b.1) * UNIT_MM,
            f64::from(b.2) * UNIT_MM,
            f64::from(b.3) * UNIT_MM,
        ))
    }

    /// The length the pen draws, in millimetres.
    pub fn cut_length_mm(&self) -> f64 {
        self.paths
            .iter()
            .map(|p| {
                p.points
                    .windows(2)
                    .map(|w| {
                        (f64::from(w[1].0) - f64::from(w[0].0))
                            .hypot(f64::from(w[1].1) - f64::from(w[0].1))
                    })
                    .sum::<f64>()
            })
            .sum::<f64>()
            * UNIT_MM
    }

    /// The pens used, in the order they first draw.
    pub fn pens(&self) -> Vec<u8> {
        let mut pens: Vec<u8> = Vec::new();
        for path in &self.paths {
            if !pens.contains(&path.pen) {
                pens.push(path.pen);
            }
        }
        pens
    }

    /// The plot as the text of a plot file: each path with its pen, the pen lifted to the first point and put down along the rest.
    pub fn to_hpgl(&self) -> String {
        let mut out = String::from("IN;\n");
        for path in &self.paths {
            let Some(first) = path.points.first() else {
                continue;
            };
            out.push_str(&format!("SP{};PU{},{};PD", path.pen, first.0, first.1));
            // one command holds MAX_FIELDS fields at most: a longer path goes on in the next `PD`
            for (n, chunk) in path.points[1..].chunks(MAX_FIELDS / 2).enumerate() {
                if n > 0 {
                    out.push_str(";\nPD");
                }
                let rest: Vec<String> = chunk.iter().map(|(x, y)| format!("{x},{y}")).collect();
                out.push_str(&rest.join(","));
            }
            out.push_str(";\n");
        }
        out.push_str("PU;SP0;\n");
        out
    }
}

/// How much a reading may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseLimits {
    /// The most points kept; the rest of the plot is not read (`limit-exceeded`).
    pub max_points: usize,
    /// The most diagnostics kept; the rest are dropped (`too-many-diagnostics`).
    pub max_diagnostics: usize,
    /// The longest one reading may take, in milliseconds: past it the rest of the plot is not read (`limit-exceeded`).
    pub max_ms: u64,
}

impl Default for ParseLimits {
    fn default() -> Self {
        ParseLimits {
            max_points: MAX_POINTS,
            max_diagnostics: MAX_DIAGNOSTICS,
            max_ms: DEFAULT_MAX_MS,
        }
    }
}

/// Whether the two letters name a pen command (or `IN`/`DF`).
fn is_pen_command(op: &[u8]) -> bool {
    NUMERIC
        .iter()
        .chain(&["IN", "DF"])
        .any(|known| known.as_bytes().eq_ignore_ascii_case(op))
}

/// Whether a command the reader knows starts at `at`, stuck to the numbers of the one before.
fn starts_stuck(bytes: &[u8], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|before| bytes.get(before))
        .is_some_and(|&b| b.is_ascii_digit() || b == b'.' || b == b',' || b == b' ' || b == b'\t')
        && bytes.get(at..at + 2).is_some_and(is_pen_command)
        // `inf` and `infinity` are bad numbers, not the command `IN`
        && !bytes.get(at + 2).is_some_and(u8::is_ascii_alphabetic)
}

/// The length in bytes of the first command of `text`, with what ends it: a `;`, the line breaks before a line that starts a command (two letters), or,
/// after a pen command, the next command the reader knows. A line break on its own ends nothing.
fn command_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let start = text.len() - text.trim_start().len();
    let numeric = bytes.get(start..start + 2).is_some_and(|op| {
        NUMERIC
            .iter()
            .any(|known| known.as_bytes().eq_ignore_ascii_case(op))
    });
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if numeric && i >= start + 2 && starts_stuck(bytes, i) {
            return i;
        }
        i += 1;
        if b == b';' {
            return i;
        }
        if b == b'\n' || b == b'\r' {
            // all the blanks are passed at once: many empty lines are looked at only once
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            if bytes
                .get(i..i + 2)
                .is_some_and(|op| op.iter().all(u8::is_ascii_alphabetic))
            {
                return i;
            }
        }
    }
    bytes.len()
}

/// Reads a plot, cutting the arcs and the circles into [`SEGMENTS_PER_CIRCLE`] chords to a whole circle.
pub fn parse(text: &str) -> Plot {
    parse_with(text, SEGMENTS_PER_CIRCLE, &ParseLimits::default())
}

/// Reads the bytes of a plot file (UTF-8, or Latin-1 with a notice) with the default limits.
pub fn parse_bytes(bytes: &[u8]) -> Result<Plot, InputError> {
    parse_bytes_with(
        bytes,
        SEGMENTS_PER_CIRCLE,
        &ParseLimits::default(),
        &InputLimits::default(),
    )
}

/// Reads the bytes of a plot file with the limits given.
pub fn parse_bytes_with(
    bytes: &[u8],
    segments_per_circle: u32,
    limits: &ParseLimits,
    input: &InputLimits,
) -> Result<Plot, InputError> {
    let decoded = decode_input(bytes, input)?;
    let mut plot = parse_with(&decoded.text, segments_per_circle, limits);
    plot.diagnostics.splice(0..0, decoded.diagnostics);
    Ok(plot)
}

/// The pen commands: the ones whose arguments are numbers.
const NUMERIC: [&str; 10] = ["SP", "SC", "IP", "CI", "AA", "AR", "PU", "PD", "PA", "PR"];

/// The commands that move the pen or cut, and so use the scaling in force.
const DRAWING: [&str; 7] = ["CI", "AA", "AR", "PU", "PD", "PA", "PR"];

/// The commands that move or cut the work and that the reader does not follow.
const UNFOLLOWED: [&str; 23] = [
    "LB", "CP", "EA", "ER", "RA", "RR", "EW", "WG", "PM", "EP", "FP", "AT", "RT", "BZ", "BR", "PE",
    "UC", "RP", "RO", "IW", "IR", "CT", "SM",
];

/// Whether a command that is not followed changes what is cut: `RO`, `IW`, `IR` and `CT` with no argument (or the usual value, zero) only put things back.
fn changes_geometry(op: &str, args: &str) -> bool {
    if op == "SM" {
        return !args.trim().is_empty();
    }
    if matches!(op, "RO" | "IW" | "IR" | "CT") {
        let usual = args.trim().is_empty()
            || (matches!(op, "RO" | "CT") && fields(args).first().is_some_and(|f| *f == Ok(0.0)));
        return !usual;
    }
    UNFOLLOWED.contains(&op)
}

/// The most fields of one command that are read; a command with more is cut there and told once.
pub const MAX_FIELDS: usize = 4096;

/// The first characters of a text, for a message: a diagnostic never carries a whole command of a hostile file.
fn short(text: &str) -> &str {
    const SHORT: usize = 24;
    match text.char_indices().nth(SHORT) {
        Some((end, _)) => text.get(..end).unwrap_or(""),
        None => text,
    }
}

/// The fields of an argument list, cut at a comma or a blank, each as a number or as the text that is not one.
fn fields(args: &str) -> Vec<Result<f64, &str>> {
    args.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .take(MAX_FIELDS + 1)
        .map(|s| match s.parse::<f64>() {
            Ok(v) if v.is_finite() => Ok(v),
            _ => Err(s),
        })
        .collect()
}

fn round(p: (f64, f64)) -> (i32, i32) {
    (p.0.round() as i32, p.1.round() as i32)
}

/// The points of an arc round `center` from the point `from`, `sweep` degrees counterclockwise, in chords of at most `chord` degrees (the first point,
/// `from`, is not in the list). A whole turn at most: a damaged file must not ask for millions of points.
fn arc_points(from: (f64, f64), center: (f64, f64), sweep: f64, chord: f64) -> Vec<(f64, f64)> {
    let (dx, dy) = (from.0 - center.0, from.1 - center.1);
    let r = dx.hypot(dy);
    if r == 0.0 || sweep == 0.0 || !sweep.is_finite() || !r.is_finite() {
        return Vec::new();
    }
    let sweep = sweep.clamp(-360.0, 360.0);
    let a0 = dy.atan2(dx);
    let chord = chord.abs().clamp(0.5, 90.0);
    let n = (sweep.abs() / chord).ceil().max(1.0) as usize;
    (1..=n)
        .map(|k| {
            let a = a0 + sweep.to_radians() * k as f64 / n as f64;
            (center.0 + r * a.cos(), center.1 + r * a.sin())
        })
        .collect()
}

/// The reading in progress.
struct Reader {
    plot: Plot,
    limits: ParseLimits,
    pen: u8,
    down: bool,
    pos: (i32, i32),
    /// The pen position before rounding, which relative moves add up from.
    exact: (f64, f64),
    cur: Option<Path>,
    relative: bool,
    /// The window of the user units (`SC`) and the two plotter points it is laid on (`IP`).
    sc: Option<[f64; 4]>,
    ip: Option<[f64; 4]>,
    points: usize,
    /// The scaling asked for and the points it is laid on, for the notice of user units with no `IP`.
    scaled: bool,
    laid: bool,
    told_scaling: bool,
    full: bool,
}

impl Reader {
    fn note(&mut self, line: usize, severity: Severity, code: &'static str, message: String) {
        let n = self.plot.diagnostics.len();
        if n > self.limits.max_diagnostics {
            return;
        }
        if n == self.limits.max_diagnostics {
            self.plot.diagnostics.push(Diagnostic::new(
                line,
                Severity::Error,
                eh3d_parser_common::codes::TOO_MANY_DIAGNOSTICS,
                format!(
                    "more than {} diagnostics: the rest are not kept",
                    self.limits.max_diagnostics
                ),
            ));
            return;
        }
        self.plot
            .diagnostics
            .push(Diagnostic::new(line, severity, code, message));
    }

    fn finish(&mut self) {
        if let Some(p) = self.cur.take() {
            if p.points.len() > 1 {
                self.plot.paths.push(p);
            }
        }
    }

    /// Adds a point to the path being drawn, or stops the reading at the limit.
    fn draw_to(&mut self, to: (i32, i32)) {
        if self.points >= self.limits.max_points {
            self.full = true;
            return;
        }
        self.points += 1;
        let (pen, from) = (self.pen, self.pos);
        self.cur
            .get_or_insert_with(|| Path {
                pen,
                points: vec![from],
            })
            .points
            .push(to);
    }

    /// What brings user units to plotter units: factor x, factor y, offset x, offset y (none while there is no scaling).
    fn map(&self) -> Option<(f64, f64, f64, f64)> {
        match (self.sc, self.ip) {
            (Some(s), Some(i)) if s[1] != s[0] && s[3] != s[2] => {
                let (kx, ky) = ((i[2] - i[0]) / (s[1] - s[0]), (i[3] - i[1]) / (s[3] - s[2]));
                Some((kx, ky, i[0] - s[0] * kx, i[1] - s[2] * ky))
            }
            _ => None,
        }
    }
}

/// Reads a plot with the number of chords of a whole circle that the configuration of the machine asks for and the limits given.
pub fn parse_with(text: &str, segments_per_circle: u32, limits: &ParseLimits) -> Plot {
    let default_chord = 360.0 / f64::from(segments_per_circle.clamp(4, 3600));
    let deadline = Deadline::start(limits.max_ms);
    let mut r = Reader {
        plot: Plot::default(),
        limits: *limits,
        pen: 1,
        down: false,
        pos: (0, 0),
        exact: (0.0, 0.0),
        cur: None,
        relative: false,
        sc: None,
        ip: None,
        points: 0,
        scaled: false,
        laid: false,
        told_scaling: false,
        full: false,
    };
    let mut line = 1usize;
    let mut rest = text;
    while !rest.is_empty() {
        let (raw, after) = rest.split_at(command_end(rest));
        rest = after;
        // the line of a command is the one it starts on
        let blank = raw.len() - raw.trim_start().len();
        let start_line = line + raw.bytes().take(blank).filter(|&b| b == b'\n').count();
        line += raw.bytes().filter(|&b| b == b'\n').count();
        let command = raw.trim().trim_end_matches(';').trim_end();
        if command.is_empty() {
            continue;
        }
        if r.full || deadline.expired() {
            let why = if r.full {
                format!("more than {} points", limits.max_points)
            } else {
                format!("the reading took more than {} ms (max_ms)", limits.max_ms)
            };
            r.note(
                start_line,
                Severity::Error,
                eh3d_parser_common::codes::LIMIT_EXCEEDED,
                format!("{why}: the rest of the plot was not read"),
            );
            break;
        }
        // a command written over several lines is told on one
        let command = command.replace(['\r', '\n'], " ");
        run_command(&mut r, &command, start_line, default_chord);
    }
    r.finish();
    r.plot
}

fn run_command(r: &mut Reader, command: &str, line: usize, default_chord: f64) {
    // numbers with no command before them may be points of the drawing: they are not dropped in silence
    if !command.starts_with(|c: char| c.is_ascii_alphabetic())
        && fields(command).first().is_some_and(Result::is_ok)
    {
        r.plot.ignored += 1;
        r.note(
            line,
            Severity::Error,
            eh3d_parser_common::codes::HPGL_GEOMETRY_UNFOLLOWED,
            format!(
                "'{}' has coordinates with no command and was left out",
                short(command)
            ),
        );
        return;
    }
    if command.len() < 2 || !command.is_char_boundary(2) {
        return;
    }
    let (op, args) = command.split_at(2);
    let op = op.to_ascii_uppercase();
    let mut all = fields(args);
    // a command with a million fields is cut where the reader stops following it, and it says so once
    let too_many = all.len() > MAX_FIELDS;
    all.truncate(MAX_FIELDS);
    let numeric = NUMERIC.contains(&op.as_str());
    // a command with a problem of its own is not told again for its odd coordinate
    let mut flagged = false;
    let mut bad_field = false;
    if numeric {
        if too_many {
            flagged = true;
            r.note(
                line,
                Severity::Warning,
                eh3d_parser_common::codes::HPGL_NUMBER_INVALID,
                format!(
                    "{op} has more than {MAX_FIELDS} fields: the rest of the command was left out"
                ),
            );
        }
        let first_bad = all
            .iter()
            .enumerate()
            .find_map(|(at, f)| f.err().map(|text| (at, text)));
        if let Some((at, bad)) = first_bad {
            (flagged, bad_field) = (true, true);
            r.note(
                line,
                Severity::Error,
                eh3d_parser_common::codes::HPGL_NUMBER_INVALID,
                format!(
                    "'{}' in {} is not a number: the rest of the command was left out",
                    short(bad),
                    short(command)
                ),
            );
            all.truncate(at);
        }
    }
    let f: Vec<f64> = all
        .iter()
        .filter_map(|f| f.as_ref().ok().copied())
        .collect();
    if changes_geometry(&op, args) {
        r.note(
            line,
            Severity::Error,
            eh3d_parser_common::codes::HPGL_GEOMETRY_UNFOLLOWED,
            format!("{op} changes what is cut and is not followed: the paths after it may be in another place"),
        );
    }
    // the scaling of the command, told once for the drawing that follows
    if numeric && matches!(op.as_str(), "SC" | "IP") && !bad_field && f.len() == all.len() {
        let usable = if op == "SC" {
            (r.scaled, r.told_scaling) = (f.len() >= 4, false);
            f.is_empty()
                || ((f.len() == 4 || (f.len() == 5 && f[4] == 0.0)) && f[0] != f[1] && f[2] != f[3])
        } else {
            r.laid = f.len() >= 4;
            f.is_empty() || f.len() == 4
        };
        if !usable {
            flagged = true;
            r.note(
                line,
                Severity::Error,
                eh3d_parser_common::codes::HPGL_SCALING_MISREAD,
                format!(
                    "{} is not applied as it is written: the coordinates are read as plotter units",
                    short(command)
                ),
            );
            r.told_scaling = true;
        }
    }
    if r.scaled && !r.laid && !r.told_scaling && DRAWING.contains(&op.as_str()) {
        flagged = true;
        r.note(
            line,
            Severity::Error,
            eh3d_parser_common::codes::HPGL_SCALING_MISREAD,
            format!("{} draws in user units (SC) with no IP to lay them on: the coordinates are read as plotter units", short(command)),
        );
        r.told_scaling = true;
    }
    if numeric && matches!(op.as_str(), "PU" | "PD" | "PA" | "PR") && !flagged && f.len() % 2 == 1 {
        r.note(
            line,
            Severity::Warning,
            eh3d_parser_common::codes::HPGL_COORDINATES_ODD,
            format!(
                "{} has a coordinate without its pair: the last one was left out",
                short(command)
            ),
        );
    }
    let map = r.map();
    match op.as_str() {
        "IN" => {
            r.finish();
            r.down = false;
            r.sc = None;
            r.ip = None;
            r.relative = false;
            (r.scaled, r.laid, r.told_scaling) = (false, false, false);
        }
        // the default values: absolute coordinates and no scaling (the two plotter points stay)
        "DF" => {
            r.finish();
            r.sc = None;
            r.relative = false;
            (r.scaled, r.told_scaling) = (false, false);
        }
        "SP" => {
            r.finish();
            let asked = f.first().copied().unwrap_or(0.0).round();
            let pen = asked.clamp(0.0, 255.0);
            if pen != asked {
                r.note(
                    line,
                    Severity::Warning,
                    eh3d_parser_common::codes::HPGL_NUMBER_INVALID,
                    format!("SP{asked} is not a pen from 0 to 255: pen {pen} is used"),
                );
            }
            r.pen = pen as u8;
        }
        "SC" => r.sc = (f.len() >= 4).then(|| [f[0], f[1], f[2], f[3]]),
        "IP" => r.ip = (f.len() >= 4).then(|| [f[0], f[1], f[2], f[3]]),
        "CI" => {
            // a circle round the pen, whatever the pen does: its own path, and the pen stays where it was
            r.finish();
            let radius = f.first().copied().unwrap_or(0.0) * map.map_or(1.0, |m| m.0.abs());
            let chord = f.get(1).copied().unwrap_or(default_chord);
            // a negative radius draws the same circle, starting on its other side
            if radius != 0.0 {
                let c = (f64::from(r.pos.0), f64::from(r.pos.1));
                let start = (c.0 + radius, c.1);
                let mut points = vec![round(start)];
                points.extend(arc_points(start, c, 360.0, chord).into_iter().map(round));
                if r.points + points.len() > r.limits.max_points {
                    r.full = true;
                } else {
                    r.points += points.len();
                    let pen = r.pen;
                    r.plot.paths.push(Path { pen, points });
                }
            }
        }
        "AA" | "AR" => {
            let (cx, cy) = (
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            );
            let sweep = f.get(2).copied().unwrap_or(0.0);
            let chord = f.get(3).copied().unwrap_or(default_chord);
            let from = (f64::from(r.pos.0), f64::from(r.pos.1));
            let center = if op == "AR" {
                let (kx, ky) = map.map_or((1.0, 1.0), |m| (m.0, m.1));
                (from.0 + cx * kx, from.1 + cy * ky)
            } else {
                map.map_or((cx, cy), |m| (cx * m.0 + m.2, cy * m.1 + m.3))
            };
            for p in arc_points(from, center, sweep, chord) {
                let to = round(p);
                if r.down {
                    r.draw_to(to);
                }
                r.pos = to;
                r.exact = (f64::from(to.0), f64::from(to.1));
            }
            if !r.down {
                r.finish();
            }
        }
        "PU" | "PD" | "PA" | "PR" => {
            let new_down = match op.as_str() {
                "PU" => false,
                "PD" => true,
                _ => r.down,
            };
            if new_down != r.down {
                // a pen put down and lifted in one place leaves a dot
                if !new_down && r.cur.as_ref().is_some_and(|p| p.points.len() == 1) {
                    r.draw_to(r.pos);
                }
                r.finish();
            }
            r.down = new_down;
            match op.as_str() {
                "PA" => r.relative = false,
                "PR" => r.relative = true,
                _ => {}
            }
            for pair in f.as_chunks::<2>().0 {
                let (x, y) = (pair[0], pair[1]);
                let (px, py) = r.exact;
                let exact = match (r.relative, map) {
                    (true, Some(m)) => (px + x * m.0, py + y * m.1),
                    (true, None) => (px + x, py + y),
                    (false, Some(m)) => (x * m.0 + m.2, y * m.1 + m.3),
                    (false, None) => (x, y),
                };
                let to = round(exact);
                let (low, high) = (f64::from(i32::MIN), f64::from(i32::MAX));
                r.exact = if r.relative {
                    (exact.0.clamp(low, high), exact.1.clamp(low, high))
                } else {
                    (f64::from(to.0), f64::from(to.1))
                };
                if r.down {
                    r.draw_to(to);
                } else {
                    r.finish();
                }
                r.pos = to;
            }
            if r.down && f.is_empty() && r.cur.is_none() {
                let (pen, pos) = (r.pen, r.pos);
                r.cur = Some(Path {
                    pen,
                    points: vec![pos],
                });
            }
        }
        _ => r.plot.ignored += 1,
    }
}
