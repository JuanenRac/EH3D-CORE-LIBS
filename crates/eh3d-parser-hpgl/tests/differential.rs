// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-hpgl/tests/differential.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The same plots read by this crate and by the reader of the Bungard formats of EH3D-COMMON (`hpgl`, the one ROUTEPRO and BUNGARD-GUI use), compared path
//! by path and notice by notice: on a fixed set of plots and on plots made from a generator with a fixed seed, the paths, the pens, the count of commands
//! left out and the problems told (by line and kind) must be the same. A number such as `inf` or `1e999` is the one thing left out of the comparison: the
//! other reader takes it as the largest whole number, this one tells it as not a number. A
//! command that goes on over several lines is left out too: it is checked in `tests/hpgl.rs`. So are the cases where this reader differs on purpose: a
//! field that is not a number, a dot (a path of two equal points), and the paths of plots with a negative radius or with relative moves in fractions or
//! in user units (their problems are still compared).

use eh3d_bungard_formats::error::Code;
use eh3d_bungard_formats::hpgl as theirs;
use eh3d_parser_hpgl::{codes, parse_with, ParseLimits};

/// A small deterministic generator (SplitMix64): the same seed always gives the same numbers.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn number(&mut self) -> String {
        match self.below(6) {
            0 => format!("{}", self.below(2000) as i64 - 500),
            1 => format!("{}.{}", self.below(900), self.below(100)),
            2 => format!("-{}.5", self.below(300)),
            3 => format!("{}", self.below(40)),
            4 => format!("{}", self.below(30000)),
            _ => format!("+{}", self.below(80)),
        }
    }

    fn list(&mut self, count: u64) -> String {
        let mut parts = Vec::new();
        for _ in 0..count {
            parts.push(self.number());
        }
        parts.join(if self.below(5) == 0 { " " } else { "," })
    }

    /// A list of `base + times * (a number below spread)` fields.
    fn list_n(&mut self, base: u64, spread: u64, times: u64) -> String {
        let count = base + times * self.below(spread);
        self.list(count)
    }

    fn command(&mut self) -> String {
        match self.below(26) {
            0 => "IN".into(),
            1 => "DF".into(),
            2 | 3 => format!("SP{}", self.below(9)),
            4..=8 => format!("PU{}", self.list_n(0, 4, 2)),
            9..=14 => format!("PD{}", self.list_n(0, 6, 2)),
            15 => format!("PA{}", self.list_n(0, 3, 2)),
            16 => format!("PR{}", self.list_n(0, 3, 2)),
            17 => format!("PD{}", self.list_n(1, 3, 2)),
            18 => format!("CI{}", self.list_n(1, 2, 1)),
            19 => format!("AA{}", self.list_n(3, 2, 1)),
            20 => format!("AR{}", self.list_n(3, 2, 1)),
            21 => format!("SC{}", self.list(4)),
            22 => format!("IP{}", self.list(4)),
            23 => [
                "LT2",
                "VS5",
                "FS3",
                "SM",
                "RO90",
                "RO",
                "EA10,10",
                "LBab",
                "IW0,0,9,9",
            ][self.below(9) as usize]
                .to_string(),
            24 => format!("SC{}", self.list_n(0, 6, 1)),
            _ => format!("pu{}", self.list(2)),
        }
    }

    fn plot(&mut self) -> String {
        let mut text = String::new();
        for _ in 0..1 + self.below(40) {
            text.push_str(&self.command());
            text.push_str(match self.below(5) {
                0 => "\n",
                1 => ";\n",
                2 => " ;",
                3 => ";\r\n",
                _ => ";",
            });
        }
        text
    }
}

fn fixed() -> Vec<&'static str> {
    vec![
        "IN;SP1;PU0,0;PD400,0,400,800;SP2;PU40,40;PD80,80;PU;SP0;",
        "IN;PU100,100;PR;PD50,0,0,50;PA;PD0,0;",
        "IN;SP1;PU100,100;CI50;PU200,200;PD300,300;",
        "PU100,0;PD;AA0,0,90;PU0,0;AR10,10,-720,3;",
        "IP0,0,400,400;SC0,10,0,10;PU0,0;PD10,10;AA5,5,360;CI2;",
        "SC0,10,0,10;PU1,1;PD2,2;IP0,0,100,100;PD3,3;",
        "IN;\nPU0,0;\nPD10,20,30;\nPD1,2,3;\nRO90;EA1,1;",
        "PU\nPD1,1\r\nPD2,2;SP;PD3,3;",
        "",
        ";;;;",
    ]
}

fn is_dot(points: &[(i32, i32)]) -> bool {
    points.len() == 2 && points[0] == points[1]
}

fn compare(text: &str, chords: u32) {
    let ours = parse_with(text, chords, &ParseLimits::default());
    let other = theirs::parse_with(text, chords);
    let mine: Vec<_> = ours
        .paths
        .iter()
        .filter(|p| !is_dot(&p.points))
        .map(|p| (p.pen, p.points.clone()))
        .collect();
    let their_paths: Vec<_> = other
        .paths
        .iter()
        .filter(|p| !is_dot(&p.points))
        .map(|p| (p.pen, p.points.clone()))
        .collect();
    let relative_differs = text.contains("PR") && (text.contains('.') || text.contains("SC"));
    if !text.contains("CI-") && !relative_differs {
        assert_eq!(mine, their_paths, "the paths of {text:?}");
    }
    assert_eq!(
        ours.ignored, other.ignored,
        "the commands left out of {text:?}"
    );
    let mut told: Vec<(usize, &str)> = ours.diagnostics.iter().map(|d| (d.line, d.code)).collect();
    let mut they: Vec<(usize, &str)> = theirs::diagnose(text)
        .iter()
        .map(|e| {
            let code = match e.code {
                Code::HpglBadNumber => codes::HPGL_NUMBER_INVALID,
                Code::HpglOddCoordinates => codes::HPGL_COORDINATES_ODD,
                Code::HpglUnsupportedGeometry => codes::HPGL_GEOMETRY_UNFOLLOWED,
                Code::HpglScaling => codes::HPGL_SCALING_MISREAD,
                other => panic!(
                    "a problem the other reader tells that this one has no word for: {other:?}"
                ),
            };
            (e.line.unwrap_or(0), code)
        })
        .collect();
    told.sort_unstable();
    they.sort_unstable();
    assert_eq!(told, they, "the problems told for {text:?}");
}

#[test]
fn both_readers_find_the_same_paths_and_problems_in_the_fixed_plots() {
    for text in fixed() {
        compare(text, 72);
        compare(text, 12);
    }
}

#[test]
fn both_readers_agree_on_plots_from_a_generator_with_a_fixed_seed() {
    let mut random = Seeded(0x5EED_0001);
    for _ in 0..600 {
        let text = random.plot();
        compare(&text, 72);
    }
    let mut random = Seeded(0x5EED_0002);
    for _ in 0..200 {
        let text = random.plot();
        compare(&text, 20);
    }
}
