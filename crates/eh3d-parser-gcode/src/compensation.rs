// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/src/compensation.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Cutter radius compensation (`G41` left, `G42` right of the way of the cut), followed as the path of the centre of the tool in the XY plane.
//!
//! The radius is the entry of the [`ToolTable`] named by the `D` word of the `G41`/`G42` block. The rules, all of them refusing the program when
//! they do not hold:
//!
//! * Lead-in: the first move in XY from `G41`/`G42` on is a straight one at least as long as the radius; it ends beside the start of the first
//!   compensated move (perpendicular to it).
//! * Lead-out: `G40` ends the compensation beside the end of the last compensated move; the first move in XY from there is a straight one at least as
//!   long as the radius, to the position it says.
//! * Outside corners get an arc of the radius around the corner; inside corners cut both moves at the point where their offsets cross.
//! * A move along Z alone is made where the tool is.
//!
//! Only neighbouring moves are looked at: a part of the program that comes closer to another part than the radius is not found.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use crate::{
    account, codes, diag, g_code, initial_state, run_block, Block, Diagnostic, InterpretOptions,
    Motion, Point3, Program, Segment, Severity, Trace,
};

/// The tools a program may name with `D`, with their radius in millimetres (whatever the units of the program).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolTable {
    radii: BTreeMap<u32, f64>,
}

impl ToolTable {
    /// An empty table: every `G41`/`G42` is refused.
    pub fn new() -> Self {
        ToolTable::default()
    }

    /// Sets the radius of the tool `d`, in millimetres. A radius that is not a positive finite number removes the entry.
    pub fn set_radius(&mut self, d: u32, radius_mm: f64) {
        if radius_mm.is_finite() && radius_mm > 0.0 {
            self.radii.insert(d, radius_mm);
        } else {
            self.radii.remove(&d);
        }
    }

    /// Sets the tool `d` by its diameter, in millimetres (see [`ToolTable::set_radius`]).
    pub fn set_diameter(&mut self, d: u32, diameter_mm: f64) {
        self.set_radius(d, diameter_mm / 2.0);
    }

    /// The radius of the tool `d`, in millimetres.
    pub fn radius(&self, d: u32) -> Option<f64> {
        self.radii.get(&d).copied()
    }
}

/// Walks a program like [`crate::interpret_with`] and follows `G41`, `G42` and `G40`: the segments are those of the centre of the tool.
///
/// A program that uses no compensation gives the same trace as [`crate::interpret_with`].
///
/// # Errors
///
/// A program that uses `G41` or `G42` and cannot be followed **as a whole** (no `D`, a tool that is not in the table, a tool too large for the path,
/// a lead-in or lead-out that does not hold, any other error of the program or a position that is not tracked) gives no path at all, only the
/// diagnostics: a path compensated in part is not to be cut.
pub fn interpret_compensated(
    program: &Program,
    options: &InterpretOptions,
    tools: &ToolTable,
) -> Result<Trace, Vec<Diagnostic>> {
    let mut state = initial_state(options, None, None);
    state.compensate = true;
    let mut trace = Trace {
        diagnostics: program.diagnostics.clone(),
        ..Trace::default()
    };
    let mut events = Vec::new();
    let mut used = false;
    let mut in_force = false;
    let mut last_line = 0;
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
        last_line = block.line;
        let has = |code: i64| {
            block
                .words
                .iter()
                .any(|w| w.letter == 'G' && g_code(w.value) == code)
        };
        let (off, left, right) = (has(400), has(410), has(420));
        if left || right {
            used = true;
        }
        if in_force || left || right {
            check_allowed(block, &mut trace, left || right);
        }
        if u8::from(off) + u8::from(left) + u8::from(right) > 1 {
            diag(
                &mut trace,
                block.line,
                Severity::Error,
                codes::WORD_REPEATED,
                "G40, G41 and G42 on one line: the controller refuses the line",
            );
        } else if off {
            events.push(Event::Off(block.line));
            in_force = false;
        } else if left || right {
            if let Some(radius) = radius_of(block, tools, &mut trace) {
                events.push(Event::On {
                    line: block.line,
                    side: if left { 1.0 } else { -1.0 },
                    radius,
                });
                in_force = true;
            }
        }
        let before = trace.segments.len();
        run_block(block, &mut state, &mut trace, program.dialect);
        events.extend(trace.segments[before..].iter().copied().map(Event::Move));
    }
    if !used {
        return Ok(trace);
    }
    let mut out = Trace {
        diagnostics: std::mem::take(&mut trace.diagnostics),
        ended: trace.ended,
        ..Trace::default()
    };
    if !refused(&out) {
        compensate(&events, last_line, &mut out);
    }
    if refused(&out) {
        Err(out.diagnostics)
    } else {
        Ok(out)
    }
}

fn refused(trace: &Trace) -> bool {
    trace
        .diagnostics
        .iter()
        .any(|d| d.severity >= Severity::Error || d.code == codes::POSITION_UNTRACKED)
}

fn invalid(trace: &mut Trace, line: usize, why: impl Into<String>) {
    diag(
        trace,
        line,
        Severity::Error,
        codes::CUTTER_COMPENSATION_INVALID,
        why,
    );
}

/// What a block may hold while the compensation is in force: moves, units, distance modes and nothing that shifts the positions or changes the tool.
fn check_allowed(block: &Block, trace: &mut Trace, starts: bool) {
    for word in &block.words {
        let bad = match word.letter {
            'G' => ![
                0, 10, 20, 30, 40, 170, 200, 210, 400, 410, 420, 610, 640, 900, 901, 910, 911, 940,
            ]
            .contains(&g_code(word.value)),
            'M' => word.value == 6.0,
            'D' => !starts,
            _ => false,
        };
        if bad {
            invalid(
                trace,
                block.line,
                format!(
                    "{}{} is not followed while the cutter compensation is in force",
                    word.letter, word.value
                ),
            );
        }
    }
}

fn radius_of(block: &Block, tools: &ToolTable, trace: &mut Trace) -> Option<f64> {
    let tool = |why: String, trace: &mut Trace| {
        diag(
            trace,
            block.line,
            Severity::Error,
            codes::CUTTER_COMPENSATION_TOOL,
            why,
        );
    };
    let Some(d) = block.get('D') else {
        tool(
            "G41/G42 has no D word: the radius of the tool is not known".to_string(),
            trace,
        );
        return None;
    };
    let radius = if d >= 0.0 && d.fract() == 0.0 && d <= f64::from(u32::MAX) {
        tools.radius(d as u32)
    } else {
        None
    };
    if radius.is_none() {
        tool(format!("D{d} is not a tool of the tool table"), trace);
    }
    radius
}

enum Event {
    On { line: usize, side: f64, radius: f64 },
    Off(usize),
    Move(Segment),
}

/// One thing of a compensated stretch, in the order of the program.
enum Item {
    Cut(Box<Element>),
    /// A move along Z alone.
    Plunge(Segment),
}

enum Stage {
    Idle,
    /// After `G41`/`G42`, before the lead-in.
    Engaging {
        side: f64,
        radius: f64,
    },
    Running {
        side: f64,
        radius: f64,
        lead_in: Segment,
        items: Vec<Item>,
    },
    /// After `G40`, before the lead-out: where the tool is, and the radius it had.
    Leaving {
        at: (f64, f64),
        radius: f64,
    },
}

fn xy(p: Point3) -> (f64, f64) {
    (p.x, p.y)
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn moved(p: Point3, to: (f64, f64)) -> Point3 {
    Point3 {
        x: to.0,
        y: to.1,
        z: p.z,
    }
}

fn is_arc(motion: Motion) -> bool {
    matches!(motion, Motion::ArcCw { .. } | Motion::ArcCcw { .. })
}

fn along_z_only(s: &Segment) -> bool {
    !is_arc(s.motion) && distance(xy(s.from), xy(s.to)) < 1e-9
}

/// Why `s` cannot be a lead-in or a lead-out for a tool of `radius`.
fn lead_fault(s: &Segment, radius: f64) -> Option<String> {
    if is_arc(s.motion) {
        return Some("the move that starts or ends the compensation is an arc".to_string());
    }
    let length = distance(xy(s.from), xy(s.to));
    (length < radius - 1e-9).then(|| {
        format!("the move that starts or ends the compensation is {length:.3} mm long, shorter than the radius of the tool ({radius:.3} mm)")
    })
}

fn compensate(events: &[Event], last_line: usize, out: &mut Trace) {
    let mut stage = Stage::Idle;
    for event in events {
        match event {
            Event::On { line, side, radius } => match stage {
                Stage::Idle => {
                    stage = Stage::Engaging {
                        side: *side,
                        radius: *radius,
                    }
                }
                _ => {
                    invalid(out, *line, "G41/G42 while a compensation is in force or has not been led out: write G40 and its lead-out first");
                    return;
                }
            },
            Event::Off(line) => match std::mem::replace(&mut stage, Stage::Idle) {
                Stage::Idle => {}
                Stage::Leaving { at, radius } => stage = Stage::Leaving { at, radius },
                Stage::Engaging { .. } => {
                    invalid(out, *line, "G40 before any move was compensated");
                    return;
                }
                Stage::Running {
                    side,
                    radius,
                    lead_in,
                    items,
                } => match finish(side, radius, lead_in, items, out) {
                    Some(at) => stage = Stage::Leaving { at, radius },
                    None => return,
                },
            },
            Event::Move(s) => match &mut stage {
                Stage::Idle => account(out, *s),
                Stage::Engaging { side, radius } => {
                    if along_z_only(s) {
                        account(out, *s);
                    } else if let Some(why) = lead_fault(s, *radius) {
                        invalid(out, s.line, why);
                        return;
                    } else {
                        stage = Stage::Running {
                            side: *side,
                            radius: *radius,
                            lead_in: *s,
                            items: Vec::new(),
                        };
                    }
                }
                Stage::Running {
                    side,
                    radius,
                    items,
                    ..
                } => {
                    if along_z_only(s) {
                        items.push(Item::Plunge(*s));
                    } else {
                        match Element::new(*s, *side, *radius) {
                            Some(e) => items.push(Item::Cut(Box::new(e))),
                            None => {
                                invalid(out, s.line, format!("the radius of the tool ({radius:.3} mm) does not fit inside this arc"));
                                return;
                            }
                        }
                    }
                }
                Stage::Leaving { at, radius } => {
                    let at = *at;
                    if along_z_only(s) {
                        account(
                            out,
                            Segment {
                                from: moved(s.from, at),
                                to: moved(s.to, at),
                                ..*s
                            },
                        );
                    } else if let Some(why) = lead_fault(s, *radius) {
                        invalid(out, s.line, why);
                        return;
                    } else {
                        account(
                            out,
                            Segment {
                                from: moved(s.from, at),
                                ..*s
                            },
                        );
                        stage = Stage::Idle;
                    }
                }
            },
        }
    }
    if matches!(stage, Stage::Engaging { .. } | Stage::Running { .. }) {
        invalid(
            out,
            last_line,
            "the program ended with the cutter compensation in force (no G40)",
        );
    }
}

/// The circle an arc of the offset path runs on: its centre, its way (1 counter-clockwise, -1 clockwise), the angle it starts at and its radius at
/// both ends.
#[derive(Clone, Copy)]
struct Circle {
    centre: (f64, f64),
    way: f64,
    start_angle: f64,
    start_radius: f64,
    end_radius: f64,
}

/// A move with its offset. `lo` and `hi` are the part of it that stays, in millimetres along a line or radians along an arc.
struct Element {
    source: Segment,
    circle: Option<Circle>,
    start: (f64, f64),
    end: (f64, f64),
    /// The unit tangent of the programmed move at its start and at its end.
    tangent_in: (f64, f64),
    tangent_out: (f64, f64),
    lo: f64,
    hi: f64,
    length: f64,
}

fn left(v: (f64, f64)) -> (f64, f64) {
    (-v.1, v.0)
}

fn unit(from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let d = distance(from, to);
    ((to.0 - from.0) / d, (to.1 - from.1) / d)
}

fn shift(p: (f64, f64), v: (f64, f64), by: f64) -> (f64, f64) {
    (p.0 + v.0 * by, p.1 + v.1 * by)
}

fn angle(centre: (f64, f64), p: (f64, f64)) -> f64 {
    (p.1 - centre.1).atan2(p.0 - centre.0)
}

/// An angle brought into (-pi, pi].
fn signed(a: f64) -> f64 {
    let a = a.rem_euclid(TAU);
    if a > PI {
        a - TAU
    } else {
        a
    }
}

impl Element {
    /// `None` when the radius of the tool does not fit inside the arc.
    fn new(source: Segment, side: f64, radius: f64) -> Option<Element> {
        let (from, to) = (xy(source.from), xy(source.to));
        let arc = match source.motion {
            Motion::ArcCw { center } => Some((center, -1.0)),
            Motion::ArcCcw { center } => Some((center, 1.0)),
            _ => None,
        };
        let (tangent_in, tangent_out, circle, length) = match arc {
            None => {
                let t = unit(from, to);
                (t, t, None, distance(from, to))
            }
            Some((centre, way)) => {
                let tangent = |p| {
                    let t = left(unit(centre, p));
                    (t.0 * way, t.1 * way)
                };
                let shrink = side * way * radius;
                let (start_radius, end_radius) = (
                    distance(centre, from) - shrink,
                    distance(centre, to) - shrink,
                );
                if !(start_radius > 1e-6 && end_radius > 1e-6) {
                    return None;
                }
                let start_angle = angle(centre, from);
                let sweep = if distance(from, to) < 1e-9 {
                    TAU
                } else {
                    (way * (angle(centre, to) - start_angle)).rem_euclid(TAU)
                };
                let circle = Circle {
                    centre,
                    way,
                    start_angle,
                    start_radius,
                    end_radius,
                };
                (tangent(from), tangent(to), Some(circle), sweep)
            }
        };
        Some(Element {
            source,
            circle,
            start: shift(from, left(tangent_in), side * radius),
            end: shift(to, left(tangent_out), side * radius),
            tangent_in,
            tangent_out,
            lo: 0.0,
            hi: length,
            length,
        })
    }

    /// How far a point of the offset line or circle is past the start of the element (negative: before it).
    fn past_start(&self, p: (f64, f64)) -> f64 {
        match self.circle {
            Some(c) => signed(c.way * (angle(c.centre, p) - c.start_angle)),
            None => {
                (p.0 - self.start_original().0) * self.tangent_in.0
                    + (p.1 - self.start_original().1) * self.tangent_in.1
            }
        }
    }

    /// How far a point of the offset line or circle is before the end of the element (negative: past it). Only before the end is trimmed.
    fn before_end(&self, p: (f64, f64)) -> f64 {
        match self.circle {
            Some(c) => signed(c.way * (c.start_angle + c.way * self.length - angle(c.centre, p))),
            None => {
                (self.end.0 - p.0) * self.tangent_out.0 + (self.end.1 - p.1) * self.tangent_out.1
            }
        }
    }

    /// The start of the offset before any trimming (`end` is only trimmed after it has been looked at).
    fn start_original(&self) -> (f64, f64) {
        shift(self.end, self.tangent_in, -self.length)
    }
}

/// The offset curve of an element near one of its ends, as a line (a point and a direction) or a circle.
#[derive(Clone, Copy)]
enum Curve {
    Line((f64, f64), (f64, f64)),
    Circle((f64, f64), f64),
}

fn crossings(a: Curve, b: Curve) -> Vec<(f64, f64)> {
    match (a, b) {
        (Curve::Line(p, u), Curve::Line(q, v)) => {
            let cross = u.0 * v.1 - u.1 * v.0;
            if cross.abs() < 1e-12 {
                return Vec::new();
            }
            let t = ((q.0 - p.0) * v.1 - (q.1 - p.1) * v.0) / cross;
            vec![shift(p, u, t)]
        }
        (Curve::Line(p, u), Curve::Circle(c, r)) | (Curve::Circle(c, r), Curve::Line(p, u)) => {
            let w = (p.0 - c.0, p.1 - c.1);
            let along = w.0 * u.0 + w.1 * u.1;
            let under = along * along - (w.0 * w.0 + w.1 * w.1 - r * r);
            if under < -1e-9 {
                return Vec::new();
            }
            let root = under.max(0.0).sqrt();
            vec![shift(p, u, -along - root), shift(p, u, -along + root)]
        }
        (Curve::Circle(c, r), Curve::Circle(d, s)) => {
            let between = distance(c, d);
            if between < 1e-9 {
                return Vec::new();
            }
            let a = (r * r - s * s + between * between) / (2.0 * between);
            let under = r * r - a * a;
            if under < -1e-9 {
                return Vec::new();
            }
            let h = under.max(0.0).sqrt();
            let u = unit(c, d);
            let m = shift(c, u, a);
            vec![shift(m, left(u), h), shift(m, left(u), -h)]
        }
    }
}

/// How the offsets of two moves are joined.
struct Link {
    from: (f64, f64),
    to: (f64, f64),
    motion: Motion,
}

/// Joins two elements: trims them at an inside corner, or says what goes between them. `Err` says why they cannot be joined.
fn join(
    a: &mut Element,
    b: &mut Element,
    side: f64,
    radius: f64,
) -> Result<Option<Link>, &'static str> {
    let corner = xy(a.source.to);
    let (t, u) = (a.tangent_out, b.tangent_in);
    let cross = t.0 * u.1 - t.1 * u.0;
    let dot = t.0 * u.0 + t.1 * u.1;
    let gap = distance(a.end, b.start);
    let straight = |from, to| {
        (distance(from, to) > 1e-9).then_some(Link {
            from,
            to,
            motion: Motion::Linear,
        })
    };
    if cross.abs() < 1e-6 {
        if dot < 0.0 {
            return Err("the path turns back on itself");
        }
        return Ok(straight(a.end, b.start));
    }
    // the ends of rounded coordinates that nearly touch are joined as they are: an arc or a crossing this small is noise
    if gap < 0.002 {
        return Ok(straight(a.end, b.start));
    }
    if cross * side < 0.0 {
        let motion = if side > 0.0 {
            Motion::ArcCw { center: corner }
        } else {
            Motion::ArcCcw { center: corner }
        };
        debug_assert!((distance(corner, a.end) - radius).abs() < 1e-6);
        return Ok(Some(Link {
            from: a.end,
            to: b.start,
            motion,
        }));
    }
    let first = match a.circle {
        Some(c) => Curve::Circle(c.centre, c.end_radius),
        None => Curve::Line(a.end, a.tangent_out),
    };
    let second = match b.circle {
        Some(c) => Curve::Circle(c.centre, c.start_radius),
        None => Curve::Line(b.start, b.tangent_in),
    };
    const GOUGE: &str = "the tool is too large for this inside corner: it would cut into the part";
    let Some(x) = crossings(first, second)
        .into_iter()
        .min_by(|p, q| distance(*p, corner).total_cmp(&distance(*q, corner)))
    else {
        return Err(GOUGE);
    };
    let (back, ahead) = (a.before_end(x), b.past_start(x));
    let (hi, lo) = (a.hi - back, ahead);
    if back < -1e-6 || ahead < -1e-6 || hi < a.lo - 1e-6 || lo > b.hi + 1e-6 {
        return Err(GOUGE);
    }
    a.hi = hi;
    a.end = x;
    b.lo = lo;
    b.start = x;
    Ok(None)
}

/// Writes a compensated stretch with its lead-in and gives the point the tool is left at. `None` when it was refused.
fn finish(
    side: f64,
    radius: f64,
    lead_in: Segment,
    items: Vec<Item>,
    out: &mut Trace,
) -> Option<(f64, f64)> {
    let mut cuts = Vec::new();
    let mut order = Vec::new();
    for item in items {
        match item {
            Item::Cut(e) => {
                order.push(None);
                cuts.push(*e);
            }
            Item::Plunge(s) => order.push(Some(s)),
        }
    }
    let Some(first) = cuts.first() else {
        invalid(
            out,
            lead_in.line,
            "no move was compensated after the lead-in",
        );
        return None;
    };
    let mut at = first.start;
    let mut links = Vec::new();
    for i in 1..cuts.len() {
        let (head, tail) = cuts.split_at_mut(i);
        match join(&mut head[i - 1], &mut tail[0], side, radius) {
            Ok(link) => links.push(link),
            Err(why) => {
                invalid(out, tail[0].source.line, why);
                return None;
            }
        }
    }
    account(
        out,
        Segment {
            to: moved(lead_in.to, at),
            ..lead_in
        },
    );
    let mut next = 0;
    for plunge in order {
        if let Some(s) = plunge {
            account(
                out,
                Segment {
                    from: moved(s.from, at),
                    to: moved(s.to, at),
                    ..s
                },
            );
            continue;
        }
        let e = &cuts[next];
        let link = next.checked_sub(1).and_then(|i| links[i].as_ref());
        next += 1;
        if let Some(link) = link {
            account(
                out,
                Segment {
                    motion: link.motion,
                    from: moved(e.source.from, link.from),
                    to: moved(e.source.from, link.to),
                    ..e.source
                },
            );
        }
        at = e.end;
        // a move trimmed to nothing is left out (as an arc with equal ends it would be read as a whole circle)
        if e.hi - e.lo <= 1e-9 {
            continue;
        }
        account(
            out,
            Segment {
                from: moved(e.source.from, e.start),
                to: moved(e.source.to, e.end),
                ..e.source
            },
        );
    }
    Some(at)
}
