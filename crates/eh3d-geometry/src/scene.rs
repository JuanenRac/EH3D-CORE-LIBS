// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-geometry/src/scene.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The shapes of a layer, in millimetres, with y up as in the file.

use eh3d_parser_excellon::ExcellonFile;
use eh3d_parser_gerber::arc::arc_geometry;
use eh3d_parser_gerber::{
    Aperture, GerberFile, Operation, Point, Polarity, QuadrantMode, StepRepeat, Units,
};

/// The fewest segments an arc is cut in when it is drawn.
const ARC_STEPS: usize = 32;
/// The most segments an arc is cut in.
const ARC_STEPS_MAX: usize = 20_000;

/// The largest distance, in millimetres, between a drawn arc and the true one when nothing else
/// is asked for.
pub const DEFAULT_ARC_TOLERANCE_MM: f64 = 0.005;

/// How a layer is turned into shapes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneOptions {
    /// The largest distance, in millimetres, between a drawn arc and the true one (the polygon that
    /// replaces an arc lies inside it): a larger radius gets more segments. An arc never has fewer
    /// than 32 segments.
    pub arc_tolerance_mm: f64,
}

/// The most shapes (a region counts once for each of its points) a scene holds when nothing else is asked for.
pub const DEFAULT_MAX_SHAPES: usize = 10_000_000;

/// The note a scene carries when the layer needed more shapes than the limit given.
pub const SHAPE_LIMIT_NOTE: &str =
    "the layer has more shapes than the limit allows: the rest was not drawn";

impl Default for SceneOptions {
    fn default() -> Self {
        SceneOptions {
            arc_tolerance_mm: DEFAULT_ARC_TOLERANCE_MM,
        }
    }
}

/// A layer that needs more shapes than the limit of the options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeLimitError {
    pub limit: usize,
}

impl std::fmt::Display for ShapeLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the layer needs more than {} shapes (shape-limit)",
            self.limit
        )
    }
}

impl std::error::Error for ShapeLimitError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Bounds {
    pub fn empty() -> Bounds {
        Bounds {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.min_x > self.max_x || self.min_y > self.max_y
    }
    pub fn include(&mut self, x: f64, y: f64) {
        self.min_x = self.min_x.min(x);
        self.max_x = self.max_x.max(x);
        self.min_y = self.min_y.min(y);
        self.max_y = self.max_y.max(y);
    }
    pub fn union(&self, other: &Bounds) -> Bounds {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        Bounds {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
    pub fn width(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            self.max_x - self.min_x
        }
    }
    pub fn height(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            self.max_y - self.min_y
        }
    }
    pub fn center(&self) -> (f64, f64) {
        (
            (self.min_x + self.max_x) / 2.0,
            (self.min_y + self.max_y) / 2.0,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Disc {
        x: f64,
        y: f64,
        r: f64,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    Obround {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    /// A track: a line drawn with a round pen of width `w`.
    Stroke {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        w: f64,
    },
    Region {
        pts: Vec<(f64, f64)>,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub shapes: Vec<Shape>,
    /// What was not drawn, once each, with the reason.
    pub notes: Vec<String>,
}

impl Scene {
    pub fn bounds(&self) -> Bounds {
        let mut b = Bounds::empty();
        for s in &self.shapes {
            match s {
                Shape::Disc { x, y, r } => {
                    b.include(x - r, y - r);
                    b.include(x + r, y + r);
                }
                Shape::Rect { x, y, w, h } | Shape::Obround { x, y, w, h } => {
                    b.include(x - w / 2.0, y - h / 2.0);
                    b.include(x + w / 2.0, y + h / 2.0);
                }
                Shape::Stroke { x0, y0, x1, y1, w } => {
                    for (x, y) in [(x0, y0), (x1, y1)] {
                        b.include(x - w / 2.0, y - w / 2.0);
                        b.include(x + w / 2.0, y + w / 2.0);
                    }
                }
                Shape::Region { pts } => pts.iter().for_each(|(x, y)| b.include(*x, *y)),
            }
        }
        b
    }

    /// Whether something of the file is not in the scene (a shape, a command or a hole that was left out): the output made from a lossy scene is missing parts of the work.
    pub fn is_lossy(&self) -> bool {
        !self.notes.is_empty()
    }

    /// Whether the scene stopped at the shape limit: what follows in the file is not in it.
    pub fn is_truncated(&self) -> bool {
        self.notes.iter().any(|n| n == SHAPE_LIMIT_NOTE)
    }

    fn note(&mut self, text: &str) {
        if !self.notes.iter().any(|n| n == text) {
            self.notes.push(text.to_string());
        }
    }
}

/// A shape of a macro drawn at the origin, moved to `(x, y)`.
fn moved(shape: &Shape, x: f64, y: f64) -> Shape {
    let mut shape = shape.clone();
    match &mut shape {
        Shape::Disc { x: cx, y: cy, .. }
        | Shape::Rect { x: cx, y: cy, .. }
        | Shape::Obround { x: cx, y: cy, .. } => {
            *cx += x;
            *cy += y;
        }
        Shape::Stroke { x0, y0, x1, y1, .. } => {
            *x0 += x;
            *y0 += y;
            *x1 += x;
            *y1 += y;
        }
        Shape::Region { pts } => pts.iter_mut().for_each(|p| *p = (p.0 + x, p.1 + y)),
    }
    shape
}

/// The outline of a rectangle of `w` x `h` (sides parallel to the axes) dragged from `a` to `b`: the Minkowski sum of the segment and the rectangle, a convex polygon of up to six corners.
pub fn swept_rectangle(a: (f64, f64), b: (f64, f64), w: f64, h: f64) -> Vec<(f64, f64)> {
    let (hx, hy) = (w / 2.0, h / 2.0);
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(8);
    for c in [a, b] {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pts.push((c.0 + sx * hx, c.1 + sy * hy));
        }
    }
    convex_hull(pts)
}

/// The convex hull, counter-clockwise, of a few points (Andrew's monotone chain).
fn convex_hull(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    pts.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    pts.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-12 && (p.1 - q.1).abs() < 1e-12);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let order: Vec<(f64, f64)> = if pass == 0 {
            pts.clone()
        } else {
            pts.iter().rev().cloned().collect()
        };
        for q in order {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 1e-12
            {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    hull
}

/// The points of an arc from `from` to `to` around the centre given as an offset from `from`.
pub fn arc_points(
    from: (f64, f64),
    to: (f64, f64),
    offset: (f64, f64),
    clockwise: bool,
    quadrant: QuadrantMode,
) -> Vec<(f64, f64)> {
    arc_points_with(
        from,
        to,
        offset,
        clockwise,
        quadrant,
        DEFAULT_ARC_TOLERANCE_MM,
    )
}

/// Like [`arc_points`] with the largest distance between the polygon and the true arc given in millimetres.
pub fn arc_points_with(
    from: (f64, f64),
    to: (f64, f64),
    offset: (f64, f64),
    clockwise: bool,
    quadrant: QuadrantMode,
    tolerance_mm: f64,
) -> Vec<(f64, f64)> {
    let best = match quadrant {
        QuadrantMode::Multi => (from.0 + offset.0, from.1 + offset.1),
        // in single quadrant mode the offsets have no sign and the arc is a quarter turn at most, the same
        // centre the reader of the file works out; a start that is the end is a point
        QuadrantMode::Single => {
            let point = |p: (f64, f64)| Point { x: p.0, y: p.1 };
            match arc_geometry(point(from), point(to), offset, clockwise, quadrant) {
                Some(arc) if from != to => (arc.center.x, arc.center.y),
                _ => return vec![from, to],
            }
        }
    };
    let r = ((from.0 - best.0).powi(2) + (from.1 - best.1).powi(2)).sqrt();
    if r < 1e-9 {
        return vec![from, to];
    }
    let a0 = (from.1 - best.1).atan2(from.0 - best.0);
    let mut a1 = (to.1 - best.1).atan2(to.0 - best.0);
    if clockwise {
        while a1 >= a0 {
            a1 -= 2.0 * std::f64::consts::PI;
        }
    } else {
        while a1 <= a0 {
            a1 += 2.0 * std::f64::consts::PI;
        }
    }
    let steps = arc_steps(r, (a1 - a0).abs(), tolerance_mm);
    (0..=steps)
        .map(|i| a0 + (a1 - a0) * i as f64 / steps as f64)
        .map(|a| (best.0 + r * a.cos(), best.1 + r * a.sin()))
        .collect()
}

/// The segments an arc of radius `r` and sweep `sweep` (radians) needs so that the sagitta stays within `tolerance`.
fn arc_steps(r: f64, sweep: f64, tolerance: f64) -> usize {
    if tolerance <= 0.0 || !tolerance.is_finite() || tolerance >= r {
        return ARC_STEPS;
    }
    let step = 2.0 * (1.0 - tolerance / r).acos();
    if step <= 0.0 || step.is_nan() {
        return ARC_STEPS_MAX;
    }
    ((sweep / step).ceil() as usize).clamp(ARC_STEPS, ARC_STEPS_MAX)
}

/// What a shape counts for against the shape limit: a region counts once for each of its points.
fn weight(shape: &Shape) -> usize {
    match shape {
        Shape::Region { pts } => pts.len().max(1),
        _ => 1,
    }
}

/// Adds the copies of a step and repeat whose first one is `shapes[start..]`, up to `room` more shapes.
fn repeat_shapes(scene: &mut Scene, start: usize, sr: &StepRepeat, k: f64, mut room: usize) {
    let block = scene.shapes[start..].to_vec();
    let cost = block
        .iter()
        .fold(0usize, |sum, s| sum.saturating_add(weight(s)));
    if cost == 0 {
        return;
    }
    for ix in 0..sr.x_repeats {
        for iy in 0..sr.y_repeats {
            if ix == 0 && iy == 0 {
                continue;
            }
            if cost > room {
                scene.note(SHAPE_LIMIT_NOTE);
                return;
            }
            room -= cost;
            let (dx, dy) = (f64::from(ix) * sr.x_step * k, f64::from(iy) * sr.y_step * k);
            scene
                .shapes
                .extend(block.iter().map(|shape| moved(shape, dx, dy)));
        }
    }
}

/// The shapes of a Gerber layer, every copy of a step and repeat included. Dark drawing only: clear polarity and the macro primitives that clear or have a shape of their own (moire, thermal) are noted, not drawn. Macro apertures made of circles, lines, outlines and polygons (the rounded pads of KiCad, for one) are drawn.
pub fn from_gerber(file: &GerberFile) -> Scene {
    from_gerber_with(file, &SceneOptions::default())
}

/// Like [`from_gerber`] with the options given.
pub fn from_gerber_with(file: &GerberFile, options: &SceneOptions) -> Scene {
    from_gerber_limited(file, options, DEFAULT_MAX_SHAPES)
}

/// Like [`from_gerber_with`] with the most shapes the scene may hold given (a region counts once for each of its points; `usize::MAX` takes the limit away). When the layer needs more, the scene stops there and says so in its notes (`Scene::is_truncated`).
pub fn from_gerber_limited(file: &GerberFile, options: &SceneOptions, max_shapes: usize) -> Scene {
    let k = file.units.unwrap_or(Units::Millimetres).to_mm(1.0);
    let limit = max_shapes;
    let mut used: usize = 0;
    let mut counted: usize = 0;
    let mut scene = Scene::default();
    let mut aperture: Option<&Aperture> = None;
    let mut selected = 0;
    // a macro is evaluated once for each aperture, at the origin, and moved to each flash
    let mut drawn_at_origin: std::collections::BTreeMap<u32, crate::macros::MacroShapes> =
        Default::default();
    let mut region: Option<Vec<(f64, f64)>> = None;
    // the step and repeat that is open, with the place of its first shape
    let mut repeat: Option<(StepRepeat, usize)> = None;
    let p = |pt: &Point| (pt.x * k, pt.y * k);
    if file.image.negative {
        scene.note("a negative image is drawn as positive");
    }
    if eh3d_parser_gerber::image::image_transform(file)
        != eh3d_parser_gerber::image::Affine::IDENTITY
    {
        scene.note(
            "the offset, scale, mirror, turn or axis exchange of the whole image is not applied",
        );
    }
    for c in &file.commands {
        // the shapes drawn so far, a region counting once for each of its points, and the region being built
        for s in &scene.shapes[counted..] {
            used = used.saturating_add(weight(s));
        }
        counted = scene.shapes.len();
        if used.saturating_add(region.as_ref().map_or(0, Vec::len)) >= limit {
            scene.note(SHAPE_LIMIT_NOTE);
            break;
        }
        match &c.op {
            Operation::SelectAperture(n) => {
                selected = *n;
                aperture = file.apertures.get(n);
            }
            Operation::Polarity(Polarity::Clear) => scene.note("clear polarity is drawn as dark"),
            // a repeat ends at its closing `SR` or where the next one opens: repeats do not nest
            Operation::StepRepeat(next) => {
                if let Some((sr, start)) = repeat.take() {
                    let pending = scene.shapes[counted..]
                        .iter()
                        .fold(used, |sum, s| sum.saturating_add(weight(s)));
                    repeat_shapes(&mut scene, start, &sr, k, limit.saturating_sub(pending));
                }
                repeat = next.map(|sr| (sr, scene.shapes.len()));
            }
            Operation::RegionStart => region = Some(Vec::new()),
            Operation::RegionEnd => {
                if let Some(pts) = region.take() {
                    if pts.len() >= 3 {
                        scene.shapes.push(Shape::Region { pts });
                    }
                }
            }
            Operation::Move { to } => {
                if let Some(pts) = region.as_mut() {
                    if pts.len() >= 3 {
                        scene.shapes.push(Shape::Region {
                            pts: std::mem::take(pts),
                        });
                    }
                    pts.clear();
                    pts.push(p(to));
                }
            }
            Operation::Flash { at } => {
                let (x, y) = p(at);
                if let Some(
                    Aperture::Circle { hole, .. }
                    | Aperture::Rectangle { hole, .. }
                    | Aperture::Obround { hole, .. }
                    | Aperture::Polygon { hole, .. },
                ) = aperture
                {
                    if hole.is_some_and(|h| h > 0.0) {
                        scene.note("the hole of an aperture is not drawn");
                    }
                }
                match aperture {
                    Some(Aperture::Circle { diameter, .. }) => scene.shapes.push(Shape::Disc {
                        x,
                        y,
                        r: diameter * k / 2.0,
                    }),
                    Some(Aperture::Rectangle { x: w, y: h, .. }) => {
                        scene.shapes.push(Shape::Rect {
                            x,
                            y,
                            w: w * k,
                            h: h * k,
                        })
                    }
                    Some(Aperture::Obround { x: w, y: h, .. }) => {
                        scene.shapes.push(Shape::Obround {
                            x,
                            y,
                            w: w * k,
                            h: h * k,
                        })
                    }
                    Some(Aperture::Polygon { diameter, .. }) => {
                        scene.note("a polygon aperture is drawn as a circle");
                        scene.shapes.push(Shape::Disc {
                            x,
                            y,
                            r: diameter * k / 2.0,
                        });
                    }
                    Some(Aperture::Macro { name, params }) => match file.macros.get(name) {
                        Some(def) => {
                            let drawn = drawn_at_origin
                                .entry(selected)
                                .or_insert_with(|| crate::macros::draw(def, params, (0.0, 0.0), k));
                            if drawn.shapes.is_empty() || !drawn.skipped.is_empty() {
                                scene.note("a macro aperture is not drawn");
                            }
                            scene
                                .shapes
                                .extend(drawn.shapes.iter().map(|shape| moved(shape, x, y)));
                        }
                        None => scene.note("a macro aperture is not drawn"),
                    },
                    Some(Aperture::Block { .. }) => scene.note("a block aperture is not drawn"),
                    None => scene.note("a flash with no aperture selected is not drawn"),
                }
            }
            Operation::Line { from, to } => {
                if let Some(pts) = region.as_mut() {
                    if pts.is_empty() {
                        pts.push(p(from));
                    }
                    pts.push(p(to));
                } else {
                    let ((x0, y0), (x1, y1)) = (p(from), p(to));
                    let w = match aperture {
                        Some(Aperture::Circle { diameter, .. }) => diameter * k,
                        Some(Aperture::Rectangle { x, y, .. }) => {
                            scene.shapes.push(Shape::Region {
                                pts: swept_rectangle((x0, y0), (x1, y1), x * k, y * k),
                            });
                            continue;
                        }
                        Some(Aperture::Obround { x, y, .. }) => {
                            scene.note("a track with an obround pen is drawn with the rectangle that holds the pen");
                            scene.shapes.push(Shape::Region {
                                pts: swept_rectangle((x0, y0), (x1, y1), x * k, y * k),
                            });
                            continue;
                        }
                        _ => {
                            scene.note("a track with no usable aperture is not drawn");
                            continue;
                        }
                    };
                    scene.shapes.push(Shape::Stroke { x0, y0, x1, y1, w });
                }
            }
            Operation::Arc {
                from,
                to,
                center_offset,
                clockwise,
                quadrant,
            } => {
                let pts = arc_points_with(
                    p(from),
                    p(to),
                    (center_offset.0 * k, center_offset.1 * k),
                    *clockwise,
                    *quadrant,
                    options.arc_tolerance_mm,
                );
                if let Some(r) = region.as_mut() {
                    if r.is_empty() {
                        r.push(pts[0]);
                    }
                    r.extend(pts.iter().skip(1));
                } else if let Some(Aperture::Circle { diameter, .. }) = aperture {
                    for pair in pts.windows(2) {
                        scene.shapes.push(Shape::Stroke {
                            x0: pair[0].0,
                            y0: pair[0].1,
                            x1: pair[1].0,
                            y1: pair[1].1,
                            w: diameter * k,
                        });
                    }
                } else {
                    scene.note("an arc with no round pen is not drawn");
                }
            }
            Operation::LoadMirror(m) if *m != eh3d_parser_gerber::Mirror::None => {
                scene.note("a mirror of the apertures is not drawn")
            }
            Operation::LoadRotation(r) if *r != 0.0 => {
                scene.note("a rotation of the apertures is not drawn")
            }
            Operation::LoadScale(s) if *s != 1.0 => {
                scene.note("a scale of the apertures is not drawn")
            }
            Operation::Polarity(_)
            | Operation::LoadMirror(_)
            | Operation::LoadRotation(_)
            | Operation::LoadScale(_) => {}
        }
    }
    // a repeat that the file never closes is repeated all the same
    if let Some((sr, start)) = repeat {
        if !scene.is_truncated() {
            let total = scene
                .shapes
                .iter()
                .fold(0usize, |sum, s| sum.saturating_add(weight(s)));
            repeat_shapes(&mut scene, start, &sr, k, limit.saturating_sub(total));
        }
    }
    // the last command may have gone over the limit (an arc or a macro adds many shapes at once)
    if scene.shapes.len() > limit {
        scene.shapes.truncate(limit);
        scene.note(SHAPE_LIMIT_NOTE);
    }
    scene
}

/// Like [`from_gerber_limited`], but a layer that needs more shapes than `max_shapes` is an error instead of a scene that stops short.
pub fn try_from_gerber_with(
    file: &GerberFile,
    options: &SceneOptions,
    max_shapes: usize,
) -> Result<Scene, ShapeLimitError> {
    let scene = from_gerber_limited(file, options, max_shapes);
    if scene.is_truncated() {
        Err(ShapeLimitError { limit: max_shapes })
    } else {
        Ok(scene)
    }
}

/// The holes of a drill file as discs of the diameter of their tool (and slots as tracks).
pub fn from_excellon(file: &ExcellonFile) -> Scene {
    let k = file.units.map(|u| u.to_mm(1.0)).unwrap_or(1.0);
    let mut scene = Scene::default();
    let diameter = |tool: u32| file.tools.get(&tool).map(|t| t.diameter * k).unwrap_or(0.0);
    // the reader does not keep a hole of a tool that was never defined: the scene says that it is not all there
    if file.diagnostics.iter().any(|d| {
        d.code == eh3d_parser_excellon::codes::TOOL_UNDEFINED && d.message.starts_with("a hole")
    }) {
        scene.note("a hole with a tool that is not defined was left out");
    }
    for h in &file.drills {
        if !file.tools.contains_key(&h.tool) {
            scene.note("a hole with a tool that is not defined has no diameter");
        }
        scene.shapes.push(Shape::Disc {
            x: h.at.x * k,
            y: h.at.y * k,
            r: diameter(h.tool) / 2.0,
        });
    }
    for s in &file.slots {
        if !file.tools.contains_key(&s.tool) {
            scene.note("a hole with a tool that is not defined has no diameter");
        }
        scene.shapes.push(Shape::Stroke {
            x0: s.from.x * k,
            y0: s.from.y * k,
            x1: s.to.x * k,
            y1: s.to.y * k,
            w: diameter(s.tool),
        });
    }
    if !file.routes.is_empty() {
        scene.note("routes of the drill file are not drawn");
    }
    scene
}
