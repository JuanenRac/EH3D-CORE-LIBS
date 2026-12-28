// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to the reader, from a fixed seed so a failure comes back the same: the sample is damaged byte by byte (flipped, cut, doubled, filled with NUL bytes, given numbers of a
//! thousand digits or past the range of an integer) and given to the reader. What is asked: no panic and no loop (a time limit for each input). Other tests read a file near the default
//! limits and ask that it is read well inside the time limit (`max_ms`), and that a time that is spent stops the reading with the same error as any other limit. The overflow checks of the
//! release profile are run with `cargo test --profile release-checked -p eh3d-model3d --test hostile`.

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

use eh3d_model3d::{read_model, read_step, read_vrml, ErrorKind, Format, Limits};

const VRML: &str = "#VRML V2.0 utf8\nShape { appearance Appearance { material Material { diffuseColor 1 0.5 0 } } geometry IndexedFaceSet { coordIndex [ 0, 1, 2, 3, -1 ] coord Coordinate { point [ 0 0 0, 2 0 0, 2 1 0, 0 1 0 ] } } }\nTransform { translation 1 2 3 children [ Shape { geometry IndexedFaceSet { coordIndex [ 0, 1, 2, -1 ] coord Coordinate { point [ 0 0 0, 1 0 0, 0 1 0 ] } } } ] }\n";

/// A tetrahedron of 10 mm as a faceted solid, the lines of the data section of a STEP file.
fn step_text(count: usize) -> String {
    let mut out = String::from("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a.stp','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n");
    for c in 0..count {
        let b = c * 200 + 1;
        let points = [[0, 0, 0], [10, 0, 0], [0, 10, 0], [0, 0, 10]];
        let faces: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        for (i, p) in points.iter().enumerate() {
            out.push_str(&format!(
                "#{}=CARTESIAN_POINT('',({}.,{}.,{}.));\n",
                b + i,
                p[0],
                p[1],
                p[2]
            ));
        }
        let mut list = Vec::new();
        for (k, f) in faces.iter().enumerate() {
            let refs: Vec<String> = f.iter().map(|i| format!("#{}", b + i)).collect();
            out.push_str(&format!(
                "#{}=POLY_LOOP('',({}));\n#{}=FACE_OUTER_BOUND('',#{},.T.);\n#{}=FACE('',(#{}));\n",
                b + 10 + k,
                refs.join(","),
                b + 20 + k,
                b + 10 + k,
                b + 30 + k,
                b + 20 + k
            ));
            list.push(format!("#{}", b + 30 + k));
        }
        out.push_str(&format!(
            "#{}=CLOSED_SHELL('',({}));\n#{}=FACETED_BREP('a',#{});\n",
            b + 90,
            list.join(","),
            b + 100,
            b + 90
        ));
    }
    out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    out
}

#[test]
fn the_readers_survive_damage_and_huge_numbers() {
    let step = step_text(1);
    let limits = Limits {
        vrml_unit_nm: 1_000_000,
        max_bytes: 1 << 20,
        ..Limits::default()
    };
    hold("vrml", &[VRML], |b| {
        let _ = read_model(b, &limits);
        let _ = read_vrml(&String::from_utf8_lossy(b), &limits);
    });
    hold("step", &[&step], |b| {
        let _ = read_model(b, &limits);
        let _ = read_step(&String::from_utf8_lossy(b), &limits);
    });
}

#[test]
fn a_face_with_more_corners_than_the_limit_is_refused_at_once() {
    let corners = 5_000;
    let mut text = String::from("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a.stp','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n");
    let mut refs = Vec::new();
    for i in 0..corners {
        let a = i as f64 * std::f64::consts::TAU / corners as f64;
        text.push_str(&format!(
            "#{}=CARTESIAN_POINT('',({:.6},{:.6},0.));\n",
            i + 1,
            100.0 * a.cos(),
            100.0 * a.sin()
        ));
        refs.push(format!("#{}", i + 1));
    }
    let n = corners + 1;
    text.push_str(&format!(
        "#{n}=POLY_LOOP('',({}));\n#{}=FACE_OUTER_BOUND('',#{n},.T.);\n#{}=FACE('',(#{}));\n#{}=CLOSED_SHELL('',(#{}));\n#{}=FACETED_BREP('a',#{});\n",
        refs.join(","),
        n + 1,
        n + 2,
        n + 1,
        n + 3,
        n + 2,
        n + 4,
        n + 3
    ));
    text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    let limits = Limits::default();
    assert!(limits.max_face_corners < corners);
    let start = Instant::now();
    let got = read_step(&text, &limits);
    assert!(start.elapsed() < LIMIT);
    assert!(
        got.as_ref().is_err_and(|e| e.kind == ErrorKind::Limit),
        "{got:?}"
    );
}

#[test]
fn a_file_near_the_default_limits_is_read_inside_the_time_limit() {
    let limits = Limits::default();
    let budget = Duration::from_millis(limits.max_ms * 3);
    let step = step_text(2_000);
    assert!(step.len() <= limits.max_bytes);
    let start = Instant::now();
    let got = read_step(&step, &limits);
    assert!(
        start.elapsed() < budget,
        "step: Slow ({:?})",
        start.elapsed()
    );
    assert!(got.is_ok() || got.as_ref().is_err_and(|e| e.kind == ErrorKind::Limit));

    let mut vrml = String::from("#VRML V2.0 utf8\nShape { geometry IndexedFaceSet { coordIndex [");
    for i in 0..60_000 {
        vrml.push_str(&format!(" {}, {}, {}, -1,", i * 3, i * 3 + 1, i * 3 + 2));
    }
    vrml.push_str(" ] coord Coordinate { point [");
    for i in 0..180_000 {
        vrml.push_str(&format!(" {} {} {},", i % 500, (i / 500) % 500, i % 7));
    }
    vrml.push_str(" ] } } }\n");
    let wide = Limits {
        max_bytes: 64 << 20,
        max_triangles: 400_000,
        max_values: 8_000_000,
        ..Limits::default()
    };
    let start = Instant::now();
    let got = read_vrml(&vrml, &wide);
    assert!(
        start.elapsed() < budget,
        "vrml: Slow ({:?})",
        start.elapsed()
    );
    assert!(got.is_ok() || got.as_ref().is_err_and(|e| e.kind == ErrorKind::Limit));
}

#[test]
fn a_time_that_is_spent_stops_the_reading_with_a_limit_error() {
    let limits = Limits {
        max_ms: 0,
        max_bytes: 64 << 20,
        max_values: 8_000_000,
        ..Limits::default()
    };
    let mut vrml = String::from(
        "#VRML V2.0 utf8\nShape { geometry IndexedFaceSet { coord Coordinate { point [",
    );
    for i in 0..200_000 {
        vrml.push_str(&format!(" {} {} {},", i % 500, (i / 500) % 500, i % 7));
    }
    vrml.push_str(" ] } } }\n");
    let e = read_vrml(&vrml, &limits).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Limit);
    assert!(e.to_string().contains("max_ms"), "{e}");
    let step = step_text(3_000);
    let e = read_step(&step, &limits).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Limit);
    assert!(e.to_string().contains("max_ms"), "{e}");
    let _ = Format::Step;
    assert_eq!(Limits::default().max_ms, 10_000);
}

/// `step_text(1)` with more lines at the end of its data section.
fn step_with(lines: &str) -> String {
    let base = step_text(1);
    let data = base
        .strip_suffix("ENDSEC;\nEND-ISO-10303-21;\n")
        .expect("the end of the sample");
    format!("{data}{lines}ENDSEC;\nEND-ISO-10303-21;\n")
}

/// The solids named, in a representation that is the shape of a product definition placed by two
/// occurrences on each of 30 levels: a billion chains from the solid to the top.
fn doubled_assembly(solids: &[usize], name: &str) -> String {
    let items: Vec<String> = solids.iter().map(|s| format!("#{s}")).collect();
    let mut out = format!(
        "#500=SHAPE_REPRESENTATION('',({}),$);\n#501=SHAPE_DEFINITION_REPRESENTATION(#502,#500);\n#502=PRODUCT_DEFINITION_SHAPE('','',#1000);\n",
        items.join(",")
    );
    for level in 0..30 {
        let (child, parent) = (1000 + level, 1001 + level);
        out.push_str(&format!("#{child}=PRODUCT_DEFINITION('','',$,$);\n"));
        for side in 0..2 {
            out.push_str(&format!(
                "#{}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','{name}','',#{parent},#{child},$);\n",
                2000 + 2 * level + side
            ));
        }
    }
    out.push_str("#1030=PRODUCT_DEFINITION('','',$,$);\n");
    out
}

#[test]
fn a_colour_index_past_every_number_is_no_colour_and_no_overflow() {
    for per_vertex in ["TRUE", "FALSE"] {
        let text = format!(
            "#VRML V2.0 utf8\nShape {{ geometry IndexedFaceSet {{ colorPerVertex {per_vertex} colorIndex [ 1e300, 0 ] color Color {{ color [ 1 0 0 ] }} coordIndex [ 0, 1, 2, -1 ] coord Coordinate {{ point [ 0 0 0, 1 0 0, 0 1 0 ] }} }} }}\n"
        );
        let model = read_vrml(&text, &Limits::default()).unwrap();
        assert_eq!(model.parts[0].colour, None);
    }
}

#[test]
fn a_face_set_that_draws_nothing_cannot_be_used_without_end() {
    let text = format!(
        "#VRML V2.0 utf8\nDEF S Shape {{ geometry IndexedFaceSet {{ coordIndex [ 0 1 -1 ] coord Coordinate {{ point [ {} ] }} }} }}\n{}",
        "0 0 0 ".repeat(1_000),
        "USE S\n".repeat(1_000)
    );
    let limits = Limits {
        max_values: 10_000,
        ..Limits::default()
    };
    let e = read_vrml(&text, &limits).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Limit, "{e}");
}

#[test]
fn chains_of_assemblies_with_no_names_are_not_walked_without_end() {
    let text = step_with(&doubled_assembly(&[101], ""));
    let start = Instant::now();
    let got = read_step(&text, &Limits::default());
    assert!(start.elapsed() < LIMIT, "Slow ({:?})", start.elapsed());
    assert!(got.is_ok(), "{got:?}");
}

#[test]
fn many_solids_with_long_paths_are_refused_before_they_fill_the_memory() {
    let mut lines = String::new();
    let mut solids = vec![101];
    for i in 0..100 {
        lines.push_str(&format!("#{}=FACETED_BREP('',#91);\n", 3000 + i));
        solids.push(3000 + i);
    }
    lines.push_str(&doubled_assembly(&solids, &"n".repeat(200)));
    let start = Instant::now();
    let got = read_step(&step_with(&lines), &Limits::default());
    assert!(start.elapsed() < LIMIT, "Slow ({:?})", start.elapsed());
    assert!(
        got.as_ref().is_err_and(|e| e.kind == ErrorKind::Limit),
        "{got:?}"
    );
}

#[test]
fn a_name_of_thousands_of_escapes_that_never_end_is_read_at_once() {
    let name = "\\X2\\".repeat(200_000);
    let text = step_text(1).replace("FACETED_BREP('a'", &format!("FACETED_BREP('{name}'"));
    let start = Instant::now();
    let got = read_step(&text, &Limits::default());
    assert!(start.elapsed() < LIMIT, "Slow ({:?})", start.elapsed());
    assert!(got.is_ok());
}

#[test]
fn an_entity_of_millions_of_arguments_is_refused() {
    let text = step_with(&format!("#9000=A({});\n", "$".repeat(1_000_001)));
    let limits = Limits {
        max_step_entities: 1_000,
        ..Limits::default()
    };
    let e = read_step(&text, &limits).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Limit, "{e}");
}

#[test]
fn more_solids_than_faces_allowed_are_refused_before_their_names_are_read() {
    let lines: String = (0..10)
        .map(|i| format!("#{}=FACETED_BREP('',#91);\n", 3000 + i))
        .collect();
    let limits = Limits {
        max_step_faces: 10,
        ..Limits::default()
    };
    let e = read_step(&step_with(&lines), &limits).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Limit, "{e}");
}
