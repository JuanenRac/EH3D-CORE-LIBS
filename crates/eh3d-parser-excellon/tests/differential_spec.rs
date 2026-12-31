// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-excellon/tests/differential_spec.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Synthetic drill files with the holes that the format gives, read by this crate and by the reader of the Bungard formats of EH3D-COMMON (`ncd`): both must give the same
//! holes, in mils. Each file is a point where the two readers once disagreed or might.

use eh3d_bungard_formats::ncd;
use eh3d_parser_excellon::parse;

type Holes = Vec<(u32, i64, i64)>;

fn ours(text: &str) -> Holes {
    let file = parse(text);
    let units = file.effective_units();
    file.drills
        .iter()
        .map(|h| {
            let mils = |v: f64| (units.to_mm(v) / ncd::MIL_MM).round() as i64;
            (h.tool, mils(h.at.x), mils(h.at.y))
        })
        .collect()
}

fn theirs(text: &str) -> Holes {
    ncd::parse(text)
        .expect(text)
        .holes
        .iter()
        .map(|h| (u32::from(h.tool), i64::from(h.x_mil), i64::from(h.y_mil)))
        .collect()
}

#[test]
fn both_readers_give_the_holes_of_the_format() {
    // a sibling from before these rules of its readers has 14 codes: there is nothing to compare yet
    if eh3d_bungard_formats::error::Code::ALL.len() < 15 {
        assert!(
            std::env::var_os("CI").is_none(),
            "EH3D-COMMON is older than this comparison, and in CI it is compared with its main branch"
        );
        eprintln!("EH3D-COMMON is older than this comparison: skipped");
        return;
    }
    let cases: [(&str, &str, Holes); 8] = [
        (
            "comments in the header and in the body",
            "M48\nINCH,TZ\n;a comment\nT1C0.032\n%\n; another\nT1\nX010000Y020000\nM30\n",
            vec![(1, 1000, 2000)],
        ),
        (
            "increments with G91 and back with G90",
            "M48\nMETRIC,TZ\nT1C0.8\n%\nT1\nX025400Y025400\nG91\nX025400\nG90\nX025400Y025400\nM30\n",
            vec![(1, 1000, 1000), (1, 2000, 1000), (1, 1000, 1000)],
        ),
        (
            "increments with ICI",
            "M48\nMETRIC,TZ\nICI,ON\nT1C0.8\n%\nT1\nX025400Y000000\nX025400Y000000\nM30\n",
            vec![(1, 1000, 0), (1, 2000, 0)],
        ),
        (
            "a unit and tools without M48",
            "INCH,TZ\nT1C0.032\n%\nT1\nX010000Y020000\nM30\n",
            vec![(1, 1000, 2000)],
        ),
        (
            "a tool defined in the body",
            "M48\nMETRIC,TZ\n%\nT1C0.8\nX025400Y050800\nM30\n",
            vec![(1, 1000, 2000)],
        ),
        (
            "numbers with a point after INCH alone",
            "M48\nINCH\nT1C0.032\n%\nT1\nX1.5Y0.25\nM30\n",
            vec![(1, 1500, 250)],
        ),
        (
            "a routed move is not a hole",
            "M48\nINCH,TZ\nT1C0.032\n%\nT1\nX010000Y010000\nG00X050000Y050000\nM15\nG01X090000Y050000\nX090000Y060000\nM16\nG05\nX070000\nM30\n",
            vec![(1, 1000, 1000), (1, 7000, 6000)],
        ),
        (
            "nothing is drilled after M30",
            "M48\nINCH,TZ\nT1C0.032\n%\nT1\nX010000Y010000\nM30\nX020000Y020000\n",
            vec![(1, 1000, 1000)],
        ),
    ];
    for (name, text, holes) in cases {
        assert_eq!(ours(text), holes, "{name}: this reader");
        assert_eq!(theirs(text), holes, "{name}: the Bungard reader");
    }
}
