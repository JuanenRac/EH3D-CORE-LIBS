// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-post/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile rules files, from a fixed seed so a failure comes back the same: a text is refused or read, and what is read writes a program or says why not.

use eh3d_post::{post, Op, Point, PostRules, Toolpath, GRBL_RULES};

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

fn path() -> Toolpath {
    let to = |x, y, z| Point { x, y, z };
    Toolpath {
        start: Point::default(),
        ops: vec![
            Op::Comment("a (comment) of the program".into()),
            Op::SpindleOn {
                speed: 1000.0,
                ccw: false,
            },
            Op::Rapid {
                to: to(10.0, 0.0, 1.0),
            },
            Op::Line {
                to: to(10.0, 0.0, -0.1),
                feed: 100.0,
            },
            Op::Arc {
                to: to(0.0, 10.0, -0.1),
                center: (0.0, 0.0),
                clockwise: false,
                feed: 100.0,
            },
            Op::Dwell { seconds: 0.5 },
            Op::ToolChange { number: 2 },
            Op::SpindleOff,
        ],
    }
}

#[test]
fn damaged_rules_are_refused_or_write_lines_that_fit() {
    let rules =
        format!("{GRBL_RULES}tool_change = T{{tool}} M6\n").replace("arcs = ij", "arcs = lines");
    assert!(post(&path(), &PostRules::parse(&rules).expect("the rules")).is_ok());
    let mut rng = Rng(SEED);
    for round in 0..600 {
        let copy = damage(&mut rng, rules.as_bytes());
        let Ok(read) = PostRules::parse(&String::from_utf8_lossy(&copy)) else {
            continue;
        };
        if let Ok(program) = post(&path(), &read) {
            assert!(
                program.lines().all(|l| l.len() <= read.max_line_length),
                "round {round}: a line past the limit"
            );
        }
    }
}
