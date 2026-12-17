// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gerber/tests/differential_corpus.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The outline of a board read by this crate and by the Gerber reader of the Bungard formats of EH3D-COMMON (`gerber::outline`) on the private collection named by `EH3D_CORPUS`.
//! Without the variable the test says `SKIPPED` and passes. With it, the ends of the outline read here must lie inside the box of the path of the other reader (see
//! `differential.rs`) for every file that the other reader tells as an outline and accepts; the test prints how many files were compared and fails when one is not. A sample is
//! named by its number and a short hash only: the name and the content of a private file never reach the log.

use eh3d_bungard_formats::gerber;
use eh3d_corpus_private::{files_in, require_samples, short_hash, skip_unless_corpus};
use eh3d_parser_gerber::{parse_bytes, Operation};

#[test]
fn the_ends_of_every_private_outline_lie_inside_the_path_the_bungard_reader_makes() {
    let root = skip_unless_corpus!();
    let mut files: Vec<std::path::PathBuf> = gerber::OUTLINE_EXTENSIONS
        .iter()
        .flat_map(|e| files_in(&root, "", e))
        .collect();
    files.sort();
    files.dedup();
    let (mut read, mut unreadable, mut compared) = (0usize, 0usize, 0usize);
    let (mut not_outline_there, mut refused_there, mut refused_here) = (0usize, 0usize, 0usize);
    let mut outside = Vec::new();
    for (n, path) in files.iter().enumerate() {
        let Ok(bytes) = std::fs::read(path) else {
            unreadable += 1;
            continue;
        };
        read += 1;
        let name = path
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        let text: String = bytes.iter().map(|&b| b as char).collect();
        if !gerber::looks_like_outline(&name, &text) {
            not_outline_there += 1;
            continue;
        }
        let Ok(theirs) = gerber::outline(&text, 64) else {
            refused_there += 1;
            continue;
        };
        let Some((x0, y0, x1, y1)) = theirs.bounds_mm() else {
            continue;
        };
        let Ok(ours) = parse_bytes(&bytes) else {
            refused_here += 1;
            continue;
        };
        let units = ours.units.unwrap_or(eh3d_parser_gerber::Units::Millimetres);
        let mut points: Vec<(f64, f64)> = Vec::new();
        for c in &ours.commands {
            match &c.op {
                Operation::Move { to } => points.push((to.x, to.y)),
                Operation::Line { from, to } | Operation::Arc { from, to, .. } => {
                    points.push((from.x, from.y));
                    points.push((to.x, to.y));
                }
                _ => {}
            }
        }
        if points.is_empty() {
            continue;
        }
        compared += 1;
        let tolerance = 0.05;
        let far = points.iter().any(|&(x, y)| {
            let (x, y) = (units.to_mm(x), units.to_mm(y));
            !(x >= x0 - tolerance
                && x <= x1 + tolerance
                && y >= y0 - tolerance
                && y <= y1 + tolerance)
        });
        if far {
            outside.push(format!("sample {n} ({})", short_hash(&bytes)));
        }
    }
    println!(
        "DIFFERENTIAL the_ends_of_every_private_outline_lie_inside_the_path_the_bungard_reader_makes compared={compared} not_outline_there={not_outline_there} refused_there={refused_there} refused_here={refused_here} outside={}",
        outside.len()
    );
    require_samples(
        "the_ends_of_every_private_outline_lie_inside_the_path_the_bungard_reader_makes",
        read,
        unreadable,
    );
    assert!(
        outside.is_empty(),
        "{} of {compared} outlines have an end outside the box of the other reader: {}",
        outside.len(),
        outside.join("; ")
    );
}
