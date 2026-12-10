// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/src/step_import/mapped.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The places that mapped items give the solids of a STEP file.
//!
//! Some files repeat a part without a product structure: a `REPRESENTATION_MAP` names an origin
//! placement and the representation that holds the solid, and each `MAPPED_ITEM` of another
//! representation puts what it maps at its target placement. The part is moved so that the origin
//! falls on the target, and a representation that is itself mapped is followed up to the one that
//! no map uses.
//!
//! Only a target that is an `AXIS2_PLACEMENT_3D` is taken, so the motion is a turn and a shift. A
//! target of another kind (a `CARTESIAN_TRANSFORMATION_OPERATOR_3D`, which can scale or mirror), a
//! placement that cannot be read, a chain that turns round or goes deeper than [`MAX_DEPTH`] and a
//! solid with more than [`MAX_PATHS`] places give no motion, and nothing is guessed in their place.
//! These places are looked for only with `mesh.step_place_occurrences` on, and only for a solid
//! that no occurrence of a product places.
//!
//! A `MAPPED_ITEM` that a `STYLED_ITEM` paints gives its colour to the places it makes; on a path
//! of several mapped items the painted one that is highest wins. Faces with a colour of their own
//! keep it.

use std::collections::BTreeMap;

use super::names::{reference, text, MAX_DEPTH, MAX_PATHS};
use super::place::Affine;
use super::{Arg, Reader};

/// A path of mapped items from the top down, its motion and its colour.
type Path = (Vec<String>, Option<Affine>, Option<[u8; 3]>);

/// One place of a solid.
pub(super) struct Place {
    /// The path as it is told.
    pub path: String,
    /// The motion that carries the solid there.
    pub motion: Option<Affine>,
    /// The colour that the mapped items of the path give it.
    pub colour: Option<[u8; 3]>,
}

/// What the file says about representations and maps.
pub(super) struct Mapped<'a, 'm> {
    reader: &'a Reader<'m>,
    /// For each item, the representations that list it.
    holders: BTreeMap<usize, Vec<usize>>,
    /// For each representation, the maps of it.
    maps: BTreeMap<usize, Vec<usize>>,
    /// For each map, the mapped items that use it.
    uses: BTreeMap<usize, Vec<usize>>,
    /// The colour of each mapped item that has one.
    colours: BTreeMap<usize, [u8; 3]>,
}

impl<'a, 'm> Mapped<'a, 'm> {
    pub(super) fn new(reader: &'a Reader<'m>) -> Mapped<'a, 'm> {
        let mut out = Mapped {
            reader,
            holders: BTreeMap::new(),
            maps: BTreeMap::new(),
            uses: BTreeMap::new(),
            colours: super::style::item_colours(reader.map, &["MAPPED_ITEM"]),
        };
        for (id, e) in reader.map {
            let name = e.name.as_str();
            if name == "REPRESENTATION_MAP" {
                if let Some(representation) = reference(e.args.get(1)) {
                    out.maps.entry(representation).or_default().push(*id);
                }
            } else if name == "MAPPED_ITEM" {
                if let Some(map) = reference(e.args.get(1)) {
                    out.uses.entry(map).or_default().push(*id);
                }
            } else if name.ends_with("REPRESENTATION")
                && name != "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION"
            {
                if let Some(Arg::List(items)) = e.args.get(1) {
                    for item in items {
                        if let Arg::Ref(item) = item {
                            out.holders.entry(*item).or_default().push(*id);
                        }
                    }
                }
            }
        }
        out
    }

    /// The motion of one mapped item: its map's origin carried onto its target.
    fn motion(&self, item: usize) -> Option<Affine> {
        let map = self.reader.map;
        let item = map.get(&item)?;
        let source = map.get(&reference(item.args.get(1))?)?;
        let origin = self.reader.frame(reference(source.args.first())?).ok()?;
        let target = self.reader.frame(reference(item.args.get(2))?).ok()?;
        Some(Affine::between(&origin, &target))
    }

    /// Adds to `out` the paths by which a representation is mapped; `below` are the names and the
    /// motion from the solid up to it. Nothing is added for a representation that no item maps.
    fn walk(
        &self,
        representation: usize,
        below: &Path,
        seen: &mut Vec<usize>,
        out: &mut Vec<Path>,
    ) {
        for map in self.maps.get(&representation).into_iter().flatten() {
            for item in self.uses.get(map).into_iter().flatten() {
                for parent in self.holders.get(item).into_iter().flatten() {
                    // one more than the most, so that too many places are seen and refused
                    if out.len() > MAX_PATHS {
                        return;
                    }
                    let own = self
                        .reader
                        .map
                        .get(item)
                        .map_or_else(String::new, |e| text(e.args.first()));
                    let mut names = below.0.clone();
                    names.insert(
                        0,
                        if own.is_empty() {
                            "item".to_owned()
                        } else {
                            own
                        },
                    );
                    let motion = below.1.and_then(|a| self.motion(*item).map(|b| a.then(&b)));
                    // the walk goes up, so a higher item's colour replaces the one below
                    let colour = self.colours.get(item).copied().or(below.2);
                    let path = (names, motion, colour);
                    if seen.contains(parent) || seen.len() >= MAX_DEPTH {
                        out.push((path.0, None, path.2));
                        continue;
                    }
                    let before = out.len();
                    seen.push(*parent);
                    self.walk(*parent, &path, seen, out);
                    seen.pop();
                    if out.len() == before {
                        out.push(path);
                    }
                }
            }
        }
    }

    /// The places that mapped items give a solid.
    pub(super) fn places(&self, solid: usize) -> Vec<Place> {
        let mut out = Vec::new();
        for representation in self.holders.get(&solid).into_iter().flatten() {
            let below = (Vec::new(), Some(Affine::IDENTITY), None);
            self.walk(
                *representation,
                &below,
                &mut vec![*representation],
                &mut out,
            );
        }
        let too_many = out.len() > MAX_PATHS;
        out.truncate(MAX_PATHS);
        out.into_iter()
            .map(|(names, motion, colour)| Place {
                path: names.join(" / "),
                motion: motion.filter(|_| !too_many),
                colour,
            })
            .collect()
    }
}
