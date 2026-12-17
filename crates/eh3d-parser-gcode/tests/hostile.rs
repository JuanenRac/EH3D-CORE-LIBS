// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gcode/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to the reader, from a fixed seed so a failure comes back the same: the sample is damaged byte by byte (flipped, cut, doubled, filled with NUL bytes, given numbers of a
//! thousand digits or past the range of an integer) and given to the reader. What is asked: no panic and no loop (a time limit for each input). Other tests read a file near the default
//! limits and ask that it is read well inside the time limit (`max_ms`), and that a time that is spent stops the reading with the same error as any other limit. The overflow checks of the
//! release profile are run with `cargo test --profile release-checked -p eh3d-parser-gcode --test hostile`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

/// The seed of every test: the same inputs on every computer.
const SEED: u64 = 0x5EED_C0DE_2026_0006;

/// The inputs a reader is given in one test.
const ROUNDS: usize = 250;

/// The longest a reader may take for one input.
const LIMIT: Duration = Duration::from_secs(10);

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
const NUMBERS: [&str; 8] = [
    "99999999999999999999999999999",
    "-9223372036854775808",
    "9223372036854775807",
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
        match rng.below(8) {
            0 if !out.is_empty() => {
                let i = at.min(out.len() - 1);
                out[i] ^= 1 << rng.below(8);
            }
            1 => {
                let n = rng.below(16);
                for _ in 0..n {
                    out.insert(at.min(out.len()), rng.next() as u8);
                }
            }
            2 => out.truncate(at),
            3 if !out.is_empty() => {
                let end = (at + rng.below(64)).min(out.len());
                out.drain(at.min(end)..end);
            }
            4 if !out.is_empty() => {
                let end = (at + rng.below(200)).min(out.len());
                let piece = out[at.min(end)..end].to_vec();
                for _ in 0..=rng.below(20) {
                    out.splice(at.min(out.len())..at.min(out.len()), piece.clone());
                }
            }
            5 => {
                let number = NUMBERS[rng.below(NUMBERS.len())];
                out.splice(at.min(out.len())..at.min(out.len()), number.bytes());
            }
            6 => {
                let n = rng.below(2000);
                out.splice(at.min(out.len())..at.min(out.len()), vec![0u8; n]);
            }
            _ => {
                let digits = vec![b'9'; 1 + rng.below(1500)];
                out.splice(at.min(out.len())..at.min(out.len()), digits);
            }
        }
    }
    out
}

/// A short stable name of a damaged copy, so that a failure says which one without printing it.
fn short_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Runs `read` over the damaged copies of every sample, with the time limit for each.
fn hold(name: &str, samples: &[&str], read: impl Fn(&[u8])) {
    let mut rng = Rng(name
        .bytes()
        .fold(SEED, |h, b| h.rotate_left(5) ^ u64::from(b)));
    for (n, sample) in samples.iter().enumerate() {
        for round in 0..ROUNDS {
            let copy = damage(&mut rng, sample.as_bytes());
            let start = Instant::now();
            let done = catch_unwind(AssertUnwindSafe(|| read(&copy)));
            let tag = format!("{name} #{n} round {round} ({})", short_hash(&copy));
            assert!(done.is_ok(), "{tag}: Panic");
            assert!(start.elapsed() < LIMIT, "{tag}: Slow");
        }
    }
}

use eh3d_parser_common::codes;
use eh3d_parser_gcode::{parse, parse_bytes, parse_with_limits, Dialect, ParseLimits};

const SAMPLE: &str = "%\n(MACH3 drilling)\nG21 G90 G17 G40 G49 G80\nT1 M6\nS12000 M3\nG0 X0 Y0 Z5\nG81 X10 Y10 Z-5 R2 F100\nX20 Y10\nG80\nG2 X10 Y0 I5 J0 F200\nG0 Z5\nM5\nM30\n%\n";

#[test]
fn the_reader_survives_damage_and_huge_numbers() {
    hold("gcode", &[SAMPLE], |b| {
        let _ = parse_bytes(b, Dialect::Grbl);
        let _ = parse(&String::from_utf8_lossy(b), Dialect::Grbl);
    });
}

fn long_program(n: usize) -> String {
    let mut text = String::from("G21 G90 G17\n");
    for i in 0..n {
        text.push_str(&format!("G1 X{} Y{} Z-1 F300\n", i % 300, (i * 3) % 200));
    }
    text.push_str("M30\n");
    text
}

#[test]
fn a_program_near_the_default_limits_is_read_inside_the_time_limit() {
    let limits = ParseLimits::default();
    let text = long_program(300_000);
    let start = Instant::now();
    let program = parse_with_limits(&text, Dialect::Grbl, &limits);
    assert!(
        start.elapsed() < Duration::from_millis(limits.max_ms * 3),
        "Slow ({:?})",
        start.elapsed()
    );
    assert!(program.blocks.len() > 250_000);
    assert!(!program
        .diagnostics
        .iter()
        .any(|d| d.code == codes::PROGRAM_TOO_LONG));
}

#[test]
fn a_time_that_is_spent_stops_the_reading_with_the_error_of_a_limit() {
    let limits = ParseLimits {
        max_ms: 0,
        ..ParseLimits::default()
    };
    let text = long_program(300_000);
    let program = parse_with_limits(&text, Dialect::Grbl, &limits);
    let hit = program
        .diagnostics
        .iter()
        .find(|d| d.code == codes::PROGRAM_TOO_LONG)
        .expect("the program was cut");
    assert!(hit.message.contains("max_ms"), "{}", hit.message);
    assert!(program.blocks.len() < 300_000);
    assert_eq!(ParseLimits::default().max_ms, 10_000);
}
