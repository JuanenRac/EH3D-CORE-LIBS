// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-parser-gerber/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to the reader, from a fixed seed so a failure comes back the same: the sample is damaged byte by byte (flipped, cut, doubled, filled with NUL bytes, given numbers of a
//! thousand digits or past the range of an integer) and given to the reader. What is asked: no panic and no loop (a time limit for each input). Other tests read a file near the default
//! limits and ask that it is read well inside the time limit (`max_ms`), and that a time that is spent stops the reading with the same error as any other limit. The overflow checks of the
//! release profile are run with `cargo test --profile release-checked -p eh3d-parser-gerber --test hostile`.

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
use eh3d_parser_gerber::{parse, parse_bytes, parse_with_limits, ParseLimits};

const SAMPLE: &str = "%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,0.5*%\n%ADD11R,0.6X0.4*%\n%AMBOX*21,1,$1,$2,0,0,0*%\n%ADD12BOX,1X0.5*%\nD10*\nX0Y0D02*\nX100000Y0D01*\nX100000Y100000D01*\nG75*\nG03*\nX0Y100000I-50000J0D01*\nD11*\nX50000Y50000D03*\nG36*\nX0Y0D02*\nX200000Y0D01*\nX200000Y200000D01*\nG37*\n%SRX3Y2I10J10*%\nM02*\n";

#[test]
fn the_reader_survives_damage_and_huge_numbers() {
    hold("gerber", &[SAMPLE], |b| {
        let _ = parse_bytes(b);
        let _ = parse(&String::from_utf8_lossy(b));
    });
}

/// A file of `n` lines, each a draw.
fn long_file(n: usize) -> String {
    let mut text = String::from("%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,0.2*%\nD10*\nX0Y0D02*\n");
    for i in 0..n {
        text.push_str(&format!(
            "X{}Y{}D01*\n",
            (i % 900) * 100,
            (i / 900) * 100 % 90_000
        ));
    }
    text.push_str("M02*\n");
    text
}

#[test]
fn a_file_near_the_default_limits_is_read_inside_the_time_limit() {
    let limits = ParseLimits::default();
    let text = long_file(300_000);
    let start = Instant::now();
    let file = parse_with_limits(&text, &limits);
    assert!(
        start.elapsed() < Duration::from_millis(limits.max_ms * 3),
        "Slow ({:?})",
        start.elapsed()
    );
    assert!(file.commands.len() > 250_000);
    assert!(!file
        .diagnostics
        .iter()
        .any(|d| d.code == codes::LIMIT_EXCEEDED));
}

#[test]
fn a_time_that_is_spent_stops_the_reading_with_the_error_of_a_limit() {
    let limits = ParseLimits {
        max_ms: 0,
        ..ParseLimits::default()
    };
    let text = long_file(400_000);
    let file = parse_with_limits(&text, &limits);
    let hit = file
        .diagnostics
        .iter()
        .find(|d| d.code == codes::LIMIT_EXCEEDED)
        .expect("a limit was exceeded");
    assert!(hit.message.contains("max_ms"), "{}", hit.message);
    assert!(file.commands.len() < 400_000);
    assert_eq!(ParseLimits::default().max_ms, 10_000);
}

const HEADER: &str = "%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,1*%\nD10*\n";

/// A repeat that opens while another is open ends it: thousands of them neither nest (the stack) nor multiply their copies.
#[test]
fn repeats_that_are_never_closed_do_not_nest() {
    let text = format!(
        "{HEADER}{}X0Y0D03*\nM02*\n",
        "%SRX2Y2I1J1*%\n".repeat(20_000)
    );
    let file = parse(&text);
    let image = eh3d_parser_gerber::image::resolve(&file);
    // only the last repeat holds the flash
    assert_eq!(image.items.len(), 4);
}

/// Repeats of nothing draw nothing, so the limit on the objects never stops them: the steps do.
#[test]
fn repeats_of_nothing_stop_at_the_limit_of_steps() {
    let text = format!(
        "{HEADER}{}X0Y0D03*\nM02*\n",
        "%SRX1000Y1000I1J1*%\n%SR*%\n".repeat(110)
    );
    let file = parse(&text);
    let image = eh3d_parser_gerber::image::resolve(&file);
    assert!(image.items.is_empty());
    assert!(image
        .diagnostics
        .iter()
        .any(|d| d.code == codes::IMAGE_TOO_LARGE));
}

/// A region counts once for each of its pieces, so repeats of a long one cannot fill the memory.
#[test]
fn a_repeated_region_counts_its_pieces() {
    let outline = "X10000Y0D01*\nX0Y0D01*\n".repeat(50);
    let text = format!("{HEADER}%SRX100Y100I1J1*%\nG36*\nX0Y0D02*\n{outline}G37*\n%SR*%\nM02*\n");
    let file = parse(&text);
    let image = eh3d_parser_gerber::image::resolve_with(
        &file,
        &eh3d_parser_gerber::image::ResolveLimits {
            max_items: 1000,
            ..Default::default()
        },
    );
    assert_eq!(image.items.len(), 10);
    assert!(image
        .diagnostics
        .iter()
        .any(|d| d.code == codes::IMAGE_TOO_LARGE));
}

/// A macro of a hundred kilobytes named by thousands of apertures is more work than any board asks for.
#[test]
fn many_apertures_of_a_huge_macro_stop_the_reading() {
    let body = "$5=1+1*\n".repeat(10_000);
    let apertures: String = (20..3000).map(|n| format!("%ADD{n}BIG,1*%\n")).collect();
    for text in [
        format!("%FSLAX24Y24*%\n%MOMM*%\n%AMBIG*\n{body}%\n{apertures}M02*\n"),
        // the macro defined after the apertures that name it counts the same
        format!("%FSLAX24Y24*%\n%MOMM*%\n{apertures}%AMBIG*\n{body}%\nM02*\n"),
    ] {
        let file = parse(&text);
        assert!(file
            .diagnostics
            .iter()
            .any(|d| d.code == codes::LIMIT_EXCEEDED));
    }
}

fn stopped_by_a_limit(text: &str) -> bool {
    parse(text)
        .diagnostics
        .iter()
        .any(|d| d.code == codes::LIMIT_EXCEEDED)
}

/// A block of nothing but letters made one word for each letter, fifty times its size in memory.
#[test]
fn a_block_of_letters_stops_at_its_length() {
    let text = format!("{HEADER}{}*\nM02*\n", "N".repeat(200_000));
    assert!(stopped_by_a_limit(&text));
    // a long block that a damaged file could still hold, and a comment of any length, are read
    let text = format!(
        "{HEADER}{}*\nG04 {}*\nX0Y0D03*\nM02*\n",
        "N1".repeat(30_000),
        "c".repeat(200_000)
    );
    assert!(!stopped_by_a_limit(&text));
}

/// An extended command of a million empty words kept one string for each two bytes.
#[test]
fn an_extended_command_of_many_blocks_stops_the_reading() {
    let text = format!("{HEADER}%{}%\nM02*\n", "a*".repeat(100_000));
    assert!(stopped_by_a_limit(&text));
}

/// The longest macros of real files, one line of thousands of vertices or thousands of lines, are read.
#[test]
fn a_long_real_macro_is_read() {
    let vertices = "0.123456,-0.123456,".repeat(4001);
    let lines = "1,1,0.1,0,0*\n".repeat(4000);
    let text = format!(
        "{HEADER}%AMOUTLINE*\n4,1,4000,{vertices}0*%\n%AMMANY*\n{lines}%\n%ADD10OUTLINE*%\nM02*\n"
    );
    assert!(!stopped_by_a_limit(&text));
}

/// The lines of all the macros together have a limit, also when no aperture names them.
#[test]
fn many_long_macros_stop_the_reading() {
    let body = "1*".repeat(60_000);
    let macros: String = (0..20).map(|n| format!("%AMM{n}*{body}%\n")).collect();
    assert!(stopped_by_a_limit(&format!("{HEADER}{macros}M02*\n")));
}

/// An attribute of millions of empty values kept one string for each.
#[test]
fn an_attribute_of_millions_of_values_stops_the_reading() {
    let text = format!("{HEADER}%TF.Part{}*%\nM02*\n", ",a".repeat(4_100_000));
    // told by its own words: a reading that only ran out of time says another thing
    let file = parse(&text);
    assert!(file
        .diagnostics
        .iter()
        .any(|d| d.message.contains("attribute values")));
}

/// Flashes of blocks that draw nothing kept a group each, with no limit: a few kilobytes asked for a hundred million of them.
#[test]
fn flashes_of_blocks_that_draw_nothing_stop_at_the_limit_of_objects() {
    let mut text = format!("{HEADER}%ABD10*%\n%AB*%\n");
    for level in 11..14 {
        let flashes = "X0Y0D03*\n".repeat(100);
        text.push_str(&format!("%ABD{level}*%\nD{}*\n{flashes}%AB*%\n", level - 1));
    }
    text.push_str("D13*\nX0Y0D03*\nM02*\n");
    let file = parse(&text);
    let image = eh3d_parser_gerber::image::resolve_with(
        &file,
        &eh3d_parser_gerber::image::ResolveLimits {
            max_items: 1000,
            ..Default::default()
        },
    );
    assert!(image.items.is_empty());
    assert!(image.groups.len() <= 1000, "{} groups", image.groups.len());
    assert!(image
        .diagnostics
        .iter()
        .any(|d| d.code == codes::IMAGE_TOO_LARGE));
}

/// The groups of the blocks that draw are limited like the objects.
#[test]
fn the_groups_of_blocks_count_against_the_limit_of_objects() {
    let text = format!(
        "{HEADER}%ADD10C,1*%\n%ABD11*%\nD10*\nX0Y0D03*\n%AB*%\n%ABD12*%\nD11*\nX0Y0D03*\n%AB*%\n%ABD13*%\nD12*\nX0Y0D03*\n%AB*%\nD13*\n{}M02*\n",
        "X0Y0D03*\n".repeat(10)
    );
    let file = parse(&text);
    let image = eh3d_parser_gerber::image::resolve_with(
        &file,
        &eh3d_parser_gerber::image::ResolveLimits {
            max_items: 10,
            ..Default::default()
        },
    );
    assert!(image.groups.len() <= 10, "{} groups", image.groups.len());
    assert!(image
        .diagnostics
        .iter()
        .any(|d| d.code == codes::IMAGE_TOO_LARGE));
}
