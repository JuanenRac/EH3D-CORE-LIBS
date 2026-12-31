// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/tests/step.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! STEP files written for these tests: a part, an assembly with places and colours, and damaged
//! input. No CAD program wrote or opened them.

use std::collections::BTreeSet;

use eh3d_model3d::{read_model, read_step, ErrorKind, Format, Limits, Model, NoteKind};

const MM: i64 = 1_000_000;

/// A tetrahedron of 10 mm as a `FACETED_BREP` named `name`, with its entities numbered from
/// `base`; the number of the solid is `base + 100` and its faces are `base + 30` to `base + 33`.
fn tetra(base: usize, name: &str) -> Vec<String> {
    let points = [[0, 0, 0], [10, 0, 0], [0, 10, 0], [0, 0, 10]];
    let faces: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        out.push(format!(
            "#{}=CARTESIAN_POINT('',({}.,{}.,{}.));",
            base + i,
            p[0],
            p[1],
            p[2]
        ));
    }
    let mut list = Vec::new();
    for (k, f) in faces.iter().enumerate() {
        let refs: Vec<String> = f.iter().map(|i| format!("#{}", base + i)).collect();
        out.push(format!(
            "#{}=POLY_LOOP('',({}));",
            base + 10 + k,
            refs.join(",")
        ));
        out.push(format!(
            "#{}=FACE_OUTER_BOUND('',#{},.T.);",
            base + 20 + k,
            base + 10 + k
        ));
        out.push(format!("#{}=FACE('',(#{}));", base + 30 + k, base + 20 + k));
        list.push(format!("#{}", base + 30 + k));
    }
    out.push(format!(
        "#{}=CLOSED_SHELL('',({}));",
        base + 90,
        list.join(",")
    ));
    out.push(format!(
        "#{}=FACETED_BREP('{name}',#{});",
        base + 100,
        base + 90
    ));
    out
}

/// The product chain of a part that holds the solid `solid`; its definition is `base + 2` and its
/// representation `base + 4`.
fn product(base: usize, name: &str, items: &str) -> Vec<String> {
    vec![
        format!("#{base}=PRODUCT('{name}','{name}','',());"),
        format!("#{}=PRODUCT_DEFINITION_FORMATION('','',#{base});", base + 1),
        format!(
            "#{}=PRODUCT_DEFINITION('design','',#{},$);",
            base + 2,
            base + 1
        ),
        format!(
            "#{}=PRODUCT_DEFINITION_SHAPE('','',#{});",
            base + 3,
            base + 2
        ),
        format!(
            "#{}=ADVANCED_BREP_SHAPE_REPRESENTATION('{name} shape',({items}),$);",
            base + 4
        ),
        format!(
            "#{}=SHAPE_DEFINITION_REPRESENTATION(#{},#{});",
            base + 5,
            base + 3,
            base + 4
        ),
    ]
}

/// An occurrence of the part `child` in `parent` (each the base of its product), moved to `at`
/// millimetres with its x axis along `x`.
fn occurrence(
    base: usize,
    name: &str,
    parent: usize,
    child: usize,
    at: [i32; 3],
    x: [i32; 3],
) -> Vec<String> {
    vec![
        format!(
            "#{base}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('{base}','{name}','',#{},#{},$);",
            parent + 2,
            child + 2
        ),
        format!("#{}=PRODUCT_DEFINITION_SHAPE('','',#{base});", base + 1),
        format!("#{}=CARTESIAN_POINT('',(0.,0.,0.));", base + 2),
        format!("#{}=DIRECTION('',(0.,0.,1.));", base + 3),
        format!("#{}=DIRECTION('',(1.,0.,0.));", base + 4),
        format!(
            "#{}=AXIS2_PLACEMENT_3D('',#{},#{},#{});",
            base + 5,
            base + 2,
            base + 3,
            base + 4
        ),
        format!(
            "#{}=CARTESIAN_POINT('',({}.,{}.,{}.));",
            base + 6,
            at[0],
            at[1],
            at[2]
        ),
        format!("#{}=DIRECTION('',(0.,0.,1.));", base + 7),
        format!(
            "#{}=DIRECTION('',({}.,{}.,{}.));",
            base + 8,
            x[0],
            x[1],
            x[2]
        ),
        format!(
            "#{}=AXIS2_PLACEMENT_3D('',#{},#{},#{});",
            base + 9,
            base + 6,
            base + 7,
            base + 8
        ),
        format!(
            "#{}=ITEM_DEFINED_TRANSFORMATION('','',#{},#{});",
            base + 10,
            base + 5,
            base + 9
        ),
        format!(
            "#{}=(REPRESENTATION_RELATIONSHIP('','',#{},#{}) \
             REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{}) \
             SHAPE_REPRESENTATION_RELATIONSHIP());",
            base + 11,
            child + 4,
            parent + 4,
            base + 10
        ),
        format!(
            "#{}=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{},#{});",
            base + 12,
            base + 11,
            base + 1
        ),
    ]
}

/// A colour for the item `item`, numbered from `base`.
fn paint(base: usize, item: usize, rgb: [u8; 3]) -> Vec<String> {
    let c = |v: u8| format!("{:.6}", f64::from(v) / 255.0);
    vec![
        format!("#{base}=STYLED_ITEM('',(#{}),#{item});", base + 1),
        format!(
            "#{}=PRESENTATION_STYLE_ASSIGNMENT((#{}));",
            base + 1,
            base + 2
        ),
        format!("#{}=SURFACE_STYLE_USAGE(.BOTH.,#{});", base + 2, base + 3),
        format!("#{}=SURFACE_SIDE_STYLE('',(#{}));", base + 3, base + 4),
        format!("#{}=SURFACE_STYLE_FILL_AREA(#{});", base + 4, base + 5),
        format!("#{}=FILL_AREA_STYLE('',(#{}));", base + 5, base + 6),
        format!("#{}=FILL_AREA_STYLE_COLOUR('',#{});", base + 6, base + 7),
        format!(
            "#{}=COLOUR_RGB('',{},{},{});",
            base + 7,
            c(rgb[0]),
            c(rgb[1]),
            c(rgb[2])
        ),
    ]
}

fn file(parts: &[Vec<String>]) -> String {
    let mut s =
        String::from("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nENDSEC;\nDATA;\n");
    s.push_str("#9000=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n");
    for line in parts.iter().flatten() {
        s.push_str(line);
        s.push('\n');
    }
    s.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    s
}

/// A body at the origin of the assembly and two pins placed in it, the second turned a quarter.
fn assembly() -> String {
    file(&[
        tetra(1000, "body"),
        product(1300, "Body", "#1100"),
        tetra(2000, "pin"),
        product(2300, "Pin", "#2100"),
        product(3300, "Component", ""),
        occurrence(4000, "B", 3300, 1300, [0, 0, 0], [1, 0, 0]),
        occurrence(4100, "P1", 3300, 2300, [20, 0, 0], [1, 0, 0]),
        occurrence(4200, "P2", 3300, 2300, [0, 30, 5], [0, 1, 0]),
        paint(5000, 1100, [20, 20, 20]),
        paint(5100, 2100, [200, 180, 60]),
        paint(5200, 1030, [255, 0, 0]),
    ])
}

fn corners(model: &Model, part: usize) -> BTreeSet<[i64; 3]> {
    model.parts[part].vertices.iter().copied().collect()
}

#[test]
fn a_part_is_read_as_its_triangles() {
    let model = read_step(&file(&[tetra(1000, "body")]), &Limits::default()).unwrap();
    assert_eq!(model.format, Format::Step);
    assert_eq!(model.parts.len(), 1);
    assert_eq!(model.parts[0].name, "body");
    assert_eq!(model.parts[0].colour, None);
    assert_eq!(model.triangle_count(), 4);
    assert_eq!(model.bounds(), Some(([0; 3], [10 * MM; 3])));
    assert!(model.notes.is_empty());
}

#[test]
fn a_solid_with_a_face_missing_is_loaded_and_noted_as_open() {
    let mut body = tetra(1000, "body");
    let last = format!(",#{}", 1033);
    for line in body.iter_mut().filter(|l| l.contains("CLOSED_SHELL")) {
        *line = line.replace(&last, "");
    }
    let model = read_step(&file(&[body]), &Limits::default()).unwrap();
    assert_eq!(model.triangle_count(), 3);
    assert_eq!(model.notes.len(), 1, "{:?}", model.notes);
    assert_eq!(model.notes[0].kind, NoteKind::OpenSolid);
    assert_eq!(model.notes[0].detail, "body");
}

#[test]
fn an_assembly_puts_each_part_in_its_places_with_its_colours() {
    let model = read_step(&assembly(), &Limits::default()).unwrap();
    assert_eq!(model.triangle_count(), 12);
    let red = model
        .parts
        .iter()
        .position(|p| p.colour == Some([255, 0, 0]))
        .expect("the face with a colour of its own");
    assert_eq!(model.parts[red].triangles.len(), 1);
    let pins: Vec<usize> = (0..model.parts.len())
        .filter(|&i| model.parts[i].colour == Some([200, 180, 60]))
        .collect();
    assert_eq!(pins.len(), 2);
    let first: BTreeSet<[i64; 3]> = [[20, 0, 0], [30, 0, 0], [20, 10, 0], [20, 0, 10]]
        .map(|p| p.map(|v: i64| v * MM))
        .into();
    let second: BTreeSet<[i64; 3]> = [[0, 30, 5], [0, 40, 5], [-10, 30, 5], [0, 30, 15]]
        .map(|p| p.map(|v: i64| v * MM))
        .into();
    assert_eq!(corners(&model, pins[0]), first);
    assert_eq!(corners(&model, pins[1]), second);
    assert_eq!(
        model.bounds(),
        Some(([-10 * MM, 0, 0], [30 * MM, 40 * MM, 15 * MM]))
    );
    assert!(model
        .notes
        .iter()
        .any(|n| n.kind == NoteKind::PlacementUnverified));
}

#[test]
fn a_part_placed_by_an_occurrence_with_no_motion_refuses_the_file() {
    let text = file(&[
        tetra(1000, "body"),
        product(1300, "Body", "#1100"),
        product(3300, "Component", ""),
        vec!["#4000=NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','B','',#3302,#1302,$);".to_owned()],
    ]);
    let error = read_step(&text, &Limits::default()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Invalid, "{error}");
}

#[test]
fn limits_and_damaged_files_are_refused_with_a_code() {
    let text = assembly();
    let of = |limits: Limits| read_step(&text, &limits).unwrap_err().kind;
    let base = Limits::default();
    assert_eq!(
        of(Limits {
            max_bytes: 100,
            ..base
        }),
        ErrorKind::Limit
    );
    assert_eq!(
        of(Limits {
            max_step_entities: 20,
            ..base
        }),
        ErrorKind::Limit
    );
    assert_eq!(
        of(Limits {
            max_triangles: 6,
            ..base
        }),
        ErrorKind::Limit
    );
    assert_eq!(
        of(Limits {
            max_step_faces: 3,
            ..base
        }),
        ErrorKind::Limit
    );
    assert_eq!(
        of(Limits {
            max_parts: 1,
            ..base
        }),
        ErrorKind::Limit
    );
    assert_eq!(
        read_step("hello", &base).unwrap_err().code(),
        "model3d-not-recognised"
    );
    assert_eq!(
        read_step(&file(&[]), &base).unwrap_err().kind,
        ErrorKind::Empty
    );
    let broken = text.replace("#1090=CLOSED_SHELL", "#1091=CLOSED_SHELL");
    assert_eq!(
        read_step(&broken, &base).unwrap_err().kind,
        ErrorKind::Invalid
    );
    let deep = file(&[vec![format!(
        "#1=THING({}{});",
        "(".repeat(50_000),
        ")".repeat(50_000)
    )]]);
    assert_eq!(
        read_step(&deep, &base).unwrap_err().kind,
        ErrorKind::Invalid
    );
    let far = text.replace("(20.,0.,0.)", "(2.E300,0.,0.)");
    assert!(read_step(&far, &base).is_err());
}

fn next(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 3) as usize
}

#[test]
fn damaged_copies_are_read_or_refused_and_never_panic() {
    let good = assembly();
    for cut in (0..good.len()).step_by(7) {
        let _ = read_model(&good.as_bytes()[..cut], &Limits::default());
    }
    const POOL: [&str; 12] = [
        "#", "(", ")", ",", ";", "'", "#1100", "1.E308", "-1", "$", "*", "/*",
    ];
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..1_500 {
        let mut text = good.clone().into_bytes();
        for _ in 0..1 + next(&mut state) % 4 {
            let at = next(&mut state) % text.len();
            let piece = POOL[next(&mut state) % POOL.len()].bytes();
            let end = (at + next(&mut state) % 6).min(text.len());
            text.splice(at..end, piece);
        }
        let _ = read_model(&text, &Limits::default());
    }
}

#[test]
fn every_occurrence_of_a_part_placed_many_times_is_drawn() {
    let mut parts = vec![
        tetra(1000, "body"),
        product(1300, "Body", "#1100"),
        tetra(2000, "pin"),
        product(2300, "Pin", "#2100"),
        product(3300, "Component", ""),
        occurrence(4000, "B", 3300, 1300, [0, 0, 0], [1, 0, 0]),
    ];
    for i in 0..65 {
        parts.push(occurrence(
            10_000 + i as usize * 20,
            &format!("P{i}"),
            3300,
            2300,
            [20 * (i + 1), 0, 0],
            [1, 0, 0],
        ));
    }
    let model = read_step(&file(&parts), &Limits::default()).unwrap();
    assert_eq!(model.triangle_count(), 4 + 65 * 4);
}
