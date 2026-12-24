// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-cam/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile values of the options a person types, from a fixed seed so a failure comes back the same.

use eh3d_cam::fiducial::{parse_pair, Model};
use eh3d_cam::legacy::{Format, Zeros};
use eh3d_cam::transform::{Axis, HolePattern};
use eh3d_raster::units::{parse_length, Unit};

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
fn damaged_options_are_refused_or_read_and_never_panic() {
    let samples = [
        "1.5mm, 2in, 30 mil, 4\"",
        "25.4 millimetres",
        "vertical",
        "leading",
        "3:3",
        "affine",
    ];
    let mut rng = Rng(SEED);
    for _ in 0..500 {
        for sample in samples {
            let copy = damage(&mut rng, sample.as_bytes());
            let text = String::from_utf8_lossy(&copy);
            if let Ok(mm) = parse_length(&text, Unit::Mm) {
                assert!(mm.is_finite(), "{text}");
            }
            let _ = parse_pair(&text, Unit::Inch);
            let _ = Unit::parse(&text);
            let _ = Model::parse(&text);
            let _ = Zeros::parse(&text);
            let _ = Format::parse_digits(&text);
            let _ = Axis::parse_option(&text);
            let _ = HolePattern::parse(&text);
        }
    }
}

#[test]
fn one_letter_of_two_bytes_is_not_a_number_format() {
    for text in ["é", " ß ", "µ"] {
        assert!(Format::parse_digits(text).is_err(), "{text}");
    }
    assert_eq!(Format::parse_digits("23"), Ok((2, 3)));
}
