// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! STEP files that were once read wrong.

use eh3d_model3d::{read_step, ErrorKind, Limits};

const MM: i64 = 1_000_000;
const METRIC: &str = "#9000=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n";
const INCH: &str = "#9001=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#9000);\n#9002=(CONVERSION_BASED_UNIT('INCH',#9001)LENGTH_UNIT()NAMED_UNIT(*));\n";

fn file(data: &str) -> String {
    format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nENDSEC;\nDATA;\n{data}ENDSEC;\nEND-ISO-10303-21;\n")
}

/// A tetrahedron of 10 units as a `FACETED_BREP`, the entities numbered from 1.
fn tetra() -> String {
    let mut out = String::new();
    for (i, p) in [[0, 0, 0], [10, 0, 0], [0, 10, 0], [0, 0, 10]]
        .iter()
        .enumerate()
    {
        out.push_str(&format!(
            "#{}=CARTESIAN_POINT('',({}.,{}.,{}.));\n",
            i + 1,
            p[0],
            p[1],
            p[2]
        ));
    }
    let faces: [[usize; 3]; 4] = [[1, 3, 2], [1, 2, 4], [1, 4, 3], [2, 3, 4]];
    for (k, f) in faces.iter().enumerate() {
        out.push_str(&format!(
            "#{}=POLY_LOOP('',(#{},#{},#{}));\n",
            11 + k,
            f[0],
            f[1],
            f[2]
        ));
        out.push_str(&format!(
            "#{}=FACE_OUTER_BOUND('',#{},.T.);\n",
            21 + k,
            11 + k
        ));
        out.push_str(&format!("#{}=FACE('',(#{}));\n", 31 + k, 21 + k));
    }
    out.push_str("#90=CLOSED_SHELL('',(#31,#32,#33,#34));\n#100=FACETED_BREP('body',#90);\n");
    out
}

#[test]
fn the_unit_is_the_one_of_the_context_and_two_units_are_refused() {
    let context = "#9003=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#9002))REPRESENTATION_CONTEXT('',''));\n";
    let text = file(&format!("{METRIC}{INCH}{context}{}", tetra()));
    let model = read_step(&text, &Limits::default()).unwrap();
    let (min, max) = model.bounds().unwrap();
    assert_eq!(max[0] - min[0], 254 * MM);
    let both = file(&format!("{METRIC}{INCH}{}", tetra()));
    let why = read_step(&both, &Limits::default()).unwrap_err();
    assert_eq!(why.kind, ErrorKind::Invalid);
}

#[test]
fn a_face_with_too_many_corners_in_total_is_refused() {
    let bounds = vec!["#9002"; 40].join(",");
    let data = format!(
        "{METRIC}{}#9001=FACE('',({bounds}));\n#9002=FACE_OUTER_BOUND('',#11,.T.);\n#9003=CLOSED_SHELL('',(#9001));\n#9004=FACETED_BREP('b',#9003);\n",
        tetra()
    );
    let limits = Limits {
        max_face_corners: 30,
        ..Limits::default()
    };
    let why = read_step(&file(&data), &limits).unwrap_err();
    assert_eq!(why.kind, ErrorKind::Limit, "{why:?}");
}
