// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-common/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to the shared readers of texts (limits, numbers, coordinates, bytes), from a fixed seed so a failure comes back the same.

use eh3d_parser_common::{
    decode_coordinate, decode_input, parse_number, InputLimits, TextLimits, ZeroSuppression,
    MAX_NUMBER_MAGNITUDE,
};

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

#[test]
fn damaged_texts_are_refused_or_read_and_never_panic() {
    let config = "# limits\nmax_bytes = 100\nmax_lines = 5\nwarn_bytes = 50\nwarn_lines = 3\n";
    let number = "-12345.6789";
    let limits = InputLimits { max_bytes: 4096 };
    let mut rng = Rng(SEED);
    for _ in 0..1500 {
        let copy = damage(&mut rng, config.as_bytes());
        if let Ok(read) = TextLimits::from_config(&String::from_utf8_lossy(&copy)) {
            assert!(read.warn_lines <= read.max_lines);
            let _ = read.check(&String::from_utf8_lossy(&copy));
        }
        let _ = decode_input(&copy, &limits);
        let copy = damage(&mut rng, number.as_bytes());
        let text = String::from_utf8_lossy(&copy);
        if let Ok(value) = parse_number(&text) {
            assert!(value.abs() <= MAX_NUMBER_MAGNITUDE, "{value}");
        }
        for zeros in [ZeroSuppression::Leading, ZeroSuppression::Trailing] {
            let (integer, decimal) = (rng.below(80) as u32, rng.below(80) as u32);
            if let Some(value) = decode_coordinate(&text, integer, decimal, zeros) {
                assert!(value.is_finite(), "{text}");
            }
        }
    }
}
