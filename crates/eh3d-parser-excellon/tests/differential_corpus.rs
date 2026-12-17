// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-excellon/tests/differential_corpus.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The Excellon reader of this crate and the reader of the Bungard formats of EH3D-COMMON (`ncd`) on the private collection of drill files named by `EH3D_CORPUS`
//! (the same files, read by both). Without the variable the test says `SKIPPED` and passes. With it, the test compares what both readers must agree on, how many holes each tool
//! drills and in which order the tools come, over every file that is plain drilling for this reader and that the other reader accepts, and fails when they disagree. A sample is
//! named by its number and a short hash only: the name and the content of a private file never reach the log.

use eh3d_bungard_formats::ncd;
use eh3d_corpus_private::{files_in, require_samples, short_hash, skip_unless_corpus};
use eh3d_parser_excellon::{parse_bytes, ExcellonFile, Severity};

/// A file that is plain drilling: holes only, and no error among the diagnostics.
fn plain(file: &ExcellonFile) -> bool {
    file.slots.is_empty()
        && file.routes.is_empty()
        && !file
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
}

#[test]
fn both_readers_agree_on_the_holes_of_every_private_drill_file() {
    let root = skip_unless_corpus!();
    let mut files: Vec<std::path::PathBuf> = ["ncd", "drl", "xln", "exc", "drd"]
        .iter()
        .flat_map(|e| files_in(&root, "", e))
        .collect();
    files.sort();
    files.dedup();
    let (mut read, mut unreadable, mut compared) = (0usize, 0usize, 0usize);
    let (mut left_to_ours, mut left_to_theirs) = (0usize, 0usize);
    let mut disagreements = Vec::new();
    for (n, path) in files.iter().enumerate() {
        let Ok(bytes) = std::fs::read(path) else {
            unreadable += 1;
            continue;
        };
        read += 1;
        let Ok(ours) = parse_bytes(&bytes) else {
            left_to_ours += 1;
            continue;
        };
        if !plain(&ours) {
            left_to_ours += 1;
            continue;
        }
        let text: String = bytes.iter().map(|&b| b as char).collect();
        let Ok(theirs) = ncd::parse(&text) else {
            left_to_theirs += 1;
            continue;
        };
        compared += 1;
        let ours_tools: Vec<u32> = ours.drills.iter().map(|h| h.tool).collect();
        let theirs_tools: Vec<u32> = theirs.holes.iter().map(|h| u32::from(h.tool)).collect();
        if ours_tools != theirs_tools {
            disagreements.push(format!(
                "sample {n} ({}): {} holes here, {} there",
                short_hash(&bytes),
                ours_tools.len(),
                theirs_tools.len()
            ));
        }
    }
    println!(
        "DIFFERENTIAL both_readers_agree_on_the_holes_of_every_private_drill_file compared={compared} not_plain_here={left_to_ours} refused_there={left_to_theirs} disagreements={}",
        disagreements.len()
    );
    require_samples(
        "both_readers_agree_on_the_holes_of_every_private_drill_file",
        read,
        unreadable,
    );
    assert!(
        disagreements.is_empty(),
        "the readers disagree on {} of {compared} files: {}",
        disagreements.len(),
        disagreements.join("; ")
    );
}
