// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-hpgl/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to the reader, from a fixed seed so a failure comes back the same: no panic, the limits hold, and what is read can be written and read back the same.

use eh3d_parser_hpgl::{parse, parse_bytes_with, InputLimits, ParseLimits, MAX_FIELDS};

/// The seed of every test: the same inputs on every computer.
const SEED: u64 = 0x5EED_C0DE_2026_0045;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What a damaged copy may be given in the middle: numbers that break a sum.
const NUMBERS: [&str; 7] = [
    "99999999999999999999999999999",
    "-9223372036854775808",
    "4294967296",
    "1e999",
    "-1e308",
    "0.0000000000000000000000001",
    "nan",
];

/// A damaged copy of `base`, from one to eight damages.
fn damage(rng: &mut Rng, base: &[u8]) -> Vec<u8> {
    let mut out = base.to_vec();
    for _ in 0..=rng.below(8) {
        let at = rng.below(out.len() + 1);
        match rng.below(6) {
            0 if !out.is_empty() => {
                let i = at.min(out.len() - 1);
                out[i] ^= 1 << rng.below(8);
            }
            1 => {
                for _ in 0..rng.below(16) {
                    out.insert(at, rng.next() as u8);
                }
            }
            2 => out.truncate(at),
            3 => {
                let end = (at + rng.below(64)).min(out.len());
                out.drain(at..end);
            }
            4 => {
                let end = (at + rng.below(200)).min(out.len());
                let piece = out[at..end].to_vec();
                for _ in 0..=rng.below(20) {
                    out.splice(at..at, piece.iter().copied());
                }
            }
            _ => {
                let number = NUMBERS[rng.below(NUMBERS.len())];
                out.splice(at..at, number.bytes());
            }
        }
    }
    out
}

const PLOT: &str = "IN;IP0,0,4000,4000;SC0,100,0,100;SP1;PU10,10;PD90,10,90,90,10,90,10,10;PU;SP2;PA50,50;CI10;AA50,50,90;PR5,5;PD;AR0,10,-180,5;PU;SP0;\n";

#[test]
fn damaged_plots_are_read_within_the_limits_and_never_panic() {
    let mut rng = Rng(SEED);
    let limits = ParseLimits {
        max_points: 500,
        max_diagnostics: 20,
        ..ParseLimits::default()
    };
    let input = InputLimits { max_bytes: 1 << 16 };
    for round in 0..600 {
        let copy = damage(&mut rng, PLOT.as_bytes());
        let Ok(plot) = parse_bytes_with(&copy, 72, &limits, &input) else {
            continue;
        };
        let points: usize = plot.paths.iter().map(|p| p.points.len()).sum();
        // each path also keeps the point it starts from
        assert!(points <= 2 * limits.max_points, "round {round}: {points}");
        // the notices of the decoding come before the ones of the reading
        assert!(
            plot.diagnostics.len() <= limits.max_diagnostics + 3,
            "round {round}"
        );
        let _ = (plot.bounds_mm(), plot.cut_length_mm(), plot.pens());
        assert_eq!(
            parse(&plot.to_hpgl()).paths,
            plot.paths,
            "round {round}: written and read back"
        );
    }
}

#[test]
fn a_path_longer_than_one_command_holds_is_written_and_read_back_whole() {
    let mut text = String::from("PU0,0;");
    for i in 1..=MAX_FIELDS {
        text.push_str(&format!("PD{i},{};", i % 7));
    }
    let plot = parse(&text);
    assert_eq!(plot.paths.len(), 1);
    assert_eq!(plot.paths[0].points.len(), MAX_FIELDS + 1);
    let back = parse(&plot.to_hpgl());
    assert_eq!(back.paths, plot.paths);
    assert!(back.diagnostics.is_empty(), "{:?}", back.diagnostics);
}
