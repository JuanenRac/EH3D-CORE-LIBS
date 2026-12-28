// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_import/style.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The colours and the layers that a STEP file gives its solids.
//!
//! A STEP file paints a solid with a `STYLED_ITEM` (or an `OVER_RIDING_STYLED_ITEM`) whose item is
//! the solid and whose styles go down a fixed chain: the `PRESENTATION_STYLE_ASSIGNMENT`, a
//! `SURFACE_STYLE_USAGE`, a `SURFACE_SIDE_STYLE` and then either a `SURFACE_STYLE_FILL_AREA` (with
//! its `FILL_AREA_STYLE` and `FILL_AREA_STYLE_COLOUR`) or a `SURFACE_STYLE_RENDERING`, which end in
//! a `COLOUR_RGB` (three numbers from 0 to 1) or a `DRAUGHTING_PRE_DEFINED_COLOUR` (one of eight
//! names). A `PRESENTATION_LAYER_ASSIGNMENT` names a layer and lists the items that are on it.
//!
//! The rules are fixed, so that a file gives the same answer every time it is read:
//!
//! * the colour of a solid is the first one (in the order of the entities) of the styled items whose
//!   item is the solid; a colour that cannot be read (a number outside 0 to 1, a name that is not
//!   one of the eight, a link that leads nowhere) is not guessed and counts as no colour;
//! * a face that has a colour of its own is counted, never mixed into the colour of the solid;
//! * the layers of a solid are those that list the solid itself or one of its styled items, in the
//!   order of the file, each once, and no more than [`MAX_LAYERS`] of them;
//! * the colour of a styled `MAPPED_ITEM` is that of the places it makes, read only when the
//!   placements are (`mesh.step_place_occurrences`); see the module `mapped`.
//!
//! Reading the styles never fails the reading of the solids.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::names::{reference, text};
use super::{Arg, Entity};

/// The most layers that are kept for one solid.
pub const MAX_LAYERS: usize = 16;

/// The most styles or elements that are followed from one entity.
const MAX_LINKS: usize = 64;

/// What a file says about the colour and the layers of one solid.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Style {
    /// The colour of the solid, as red, green and blue from 0 to 255.
    pub colour: Option<[u8; 3]>,
    /// The layers the solid is on.
    pub layers: Vec<String>,
    /// How many of its faces have a colour of their own.
    pub coloured_faces: usize,
}

/// The references of a list argument, no more than [`MAX_LINKS`].
fn links(arg: Option<&Arg>) -> impl Iterator<Item = usize> + '_ {
    let items: &[Arg] = match arg {
        Some(Arg::List(v)) => v,
        _ => &[],
    };
    items
        .iter()
        .filter_map(|a| match a {
            Arg::Ref(r) => Some(*r),
            _ => None,
        })
        .take(MAX_LINKS)
}

fn number(arg: Option<&Arg>) -> Option<f64> {
    match arg {
        Some(Arg::Num(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

/// The colour that a `COLOUR_RGB` or a `DRAUGHTING_PRE_DEFINED_COLOUR` says.
fn colour(map: &BTreeMap<usize, Entity>, id: usize) -> Option<[u8; 3]> {
    let e = map.get(&id)?;
    match e.name.as_str() {
        "COLOUR_RGB" => {
            let mut out = [0u8; 3];
            for (k, slot) in out.iter_mut().enumerate() {
                let v = number(e.args.get(k + 1))?;
                if !(0.0..=1.0).contains(&v) {
                    return None;
                }
                *slot = (v * 255.0).round() as u8;
            }
            Some(out)
        }
        "DRAUGHTING_PRE_DEFINED_COLOUR" => match text(e.args.first()).to_lowercase().as_str() {
            "red" => Some([255, 0, 0]),
            "green" => Some([0, 255, 0]),
            "blue" => Some([0, 0, 255]),
            "yellow" => Some([255, 255, 0]),
            "cyan" => Some([0, 255, 255]),
            "magenta" => Some([255, 0, 255]),
            "black" => Some([0, 0, 0]),
            "white" => Some([255, 255, 255]),
            _ => None,
        },
        _ => None,
    }
}

/// The colour of one element of a `SURFACE_SIDE_STYLE`.
fn element_colour(map: &BTreeMap<usize, Entity>, id: usize) -> Option<[u8; 3]> {
    let e = map.get(&id)?;
    match e.name.as_str() {
        "SURFACE_STYLE_FILL_AREA" => {
            let fill = map.get(&reference(e.args.first())?)?;
            if fill.name != "FILL_AREA_STYLE" {
                return None;
            }
            links(fill.args.get(1)).find_map(|r| {
                let c = map.get(&r)?;
                (c.name == "FILL_AREA_STYLE_COLOUR")
                    .then(|| colour(map, reference(c.args.get(1))?))
                    .flatten()
            })
        }
        "SURFACE_STYLE_RENDERING" | "SURFACE_STYLE_RENDERING_WITH_PROPERTIES" => {
            colour(map, reference(e.args.get(1))?)
        }
        _ => None,
    }
}

/// The colour that one presentation style says.
fn style_colour(map: &BTreeMap<usize, Entity>, id: usize) -> Option<[u8; 3]> {
    let e = map.get(&id)?;
    if !matches!(
        e.name.as_str(),
        "PRESENTATION_STYLE_ASSIGNMENT" | "PRESENTATION_STYLE_BY_CONTEXT"
    ) {
        return None;
    }
    links(e.args.first()).find_map(|usage| {
        let u = map.get(&usage)?;
        if u.name != "SURFACE_STYLE_USAGE" {
            return None;
        }
        let side = map.get(&reference(u.args.get(1))?)?;
        if side.name != "SURFACE_SIDE_STYLE" {
            return None;
        }
        links(side.args.get(1)).find_map(|element| element_colour(map, element))
    })
}

/// The colour of a styled item, from the first of its styles that has one.
fn styled_colour(map: &BTreeMap<usize, Entity>, styled: &Entity) -> Option<[u8; 3]> {
    links(styled.args.get(1)).find_map(|style| style_colour(map, style))
}

/// The faces of a solid: those of its outer shell and of its voids.
fn faces_of(map: &BTreeMap<usize, Entity>, solid: &Entity) -> Vec<usize> {
    let mut shells: Vec<usize> = reference(solid.args.get(1)).into_iter().collect();
    if solid.name == "BREP_WITH_VOIDS" {
        shells.extend(links(solid.args.get(2)));
    }
    let mut faces = Vec::new();
    for shell in shells {
        let Some(mut e) = map.get(&shell) else {
            continue;
        };
        if e.name == "ORIENTED_CLOSED_SHELL" {
            match reference(e.args.get(2)).and_then(|r| map.get(&r)) {
                Some(inner) => e = inner,
                None => continue,
            }
        }
        if e.name == "CLOSED_SHELL" {
            if let Some(Arg::List(items)) = e.args.get(1) {
                faces.extend(items.iter().filter_map(|a| match a {
                    Arg::Ref(r) => Some(*r),
                    _ => None,
                }));
            }
        }
    }
    faces
}

/// The colour of every face that has one of its own: the first (in the order of the entities)
/// styled item of the face whose colour can be read.
pub(super) fn face_colours(map: &BTreeMap<usize, Entity>) -> BTreeMap<usize, [u8; 3]> {
    item_colours(map, &["ADVANCED_FACE", "FACE_SURFACE", "FACE"])
}

/// The colour of every item of one of the `kinds` that has one of its own.
pub(super) fn item_colours(
    map: &BTreeMap<usize, Entity>,
    kinds: &[&str],
) -> BTreeMap<usize, [u8; 3]> {
    let mut out = BTreeMap::new();
    for e in map.values() {
        if !matches!(e.name.as_str(), "STYLED_ITEM" | "OVER_RIDING_STYLED_ITEM") {
            continue;
        }
        let Some(item) = reference(e.args.get(2)) else {
            continue;
        };
        let wanted = map
            .get(&item)
            .is_some_and(|f| kinds.contains(&f.name.as_str()));
        if !wanted || out.contains_key(&item) {
            continue;
        }
        if let Some(c) = styled_colour(map, e) {
            out.insert(item, c);
        }
    }
    out
}

/// The colour and the layers of the solids given, in the same order.
pub(super) fn solid_styles(map: &BTreeMap<usize, Entity>, solids: &[usize]) -> Vec<Style> {
    // the styled items of each item, and the layers each item is on, in the order of the file
    let mut styled: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    // a layer may list millions of items: they share one copy of its name
    let mut layers: BTreeMap<usize, Vec<Rc<str>>> = BTreeMap::new();
    for (id, e) in map {
        match e.name.as_str() {
            "STYLED_ITEM" | "OVER_RIDING_STYLED_ITEM" => {
                if let Some(item) = reference(e.args.get(2)) {
                    styled.entry(item).or_default().push(*id);
                }
            }
            "PRESENTATION_LAYER_ASSIGNMENT" => {
                let name: Rc<str> = text(e.args.first()).into();
                if name.is_empty() {
                    continue;
                }
                if let Some(Arg::List(items)) = e.args.get(2) {
                    for item in items {
                        if let Arg::Ref(r) = item {
                            layers.entry(*r).or_default().push(name.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let own_colour = |item: usize| -> Option<[u8; 3]> {
        styled
            .get(&item)?
            .iter()
            .find_map(|s| styled_colour(map, map.get(s)?))
    };
    solids
        .iter()
        .map(|solid| {
            let mut out = Style {
                colour: own_colour(*solid),
                ..Style::default()
            };
            if let Some(e) = map.get(solid) {
                out.coloured_faces = faces_of(map, e)
                    .into_iter()
                    .filter(|f| own_colour(*f).is_some())
                    .count();
            }
            let mut on: Vec<usize> = vec![*solid];
            on.extend(styled.get(solid).into_iter().flatten().copied());
            for item in on {
                for name in layers.get(&item).into_iter().flatten() {
                    if out.layers.len() < MAX_LAYERS
                        && !out.layers.iter().any(|l| l.as_str() == &**name)
                    {
                        out.layers.push(name.to_string());
                    }
                }
            }
            out
        })
        .collect()
}
