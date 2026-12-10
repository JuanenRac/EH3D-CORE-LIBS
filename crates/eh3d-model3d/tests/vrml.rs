// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-model3d/tests/vrml.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! VRML 2.0 files written for these tests: shapes, transforms, colours and damaged input.

use eh3d_model3d::{detect, read_model, read_vrml, ErrorKind, Format, Limits, NoteKind};

/// One unit of the file is one millimetre, so the numbers of the tests read as millimetres.
fn limits() -> Limits {
    Limits {
        vrml_unit_nm: 1_000_000,
        ..Limits::default()
    }
}

fn file(body: &str) -> String {
    format!("#VRML V2.0 utf8\n# written for the tests\n{body}\n")
}

const SQUARE: &str = "geometry IndexedFaceSet { coordIndex [ 0, 1, 2, 3, -1 ] \
    coord Coordinate { point [ 0 0 0, 2 0 0, 2 1 0, 0 1 0 ] } }";

const MM: i64 = 1_000_000;

#[test]
fn a_shape_is_read_with_its_colour_and_its_size() {
    let text = file(&format!(
        "Shape {{ appearance Appearance {{ material DEF GOLD Material {{ diffuseColor 1 0.5 0 }} }} {SQUARE} }}"
    ));
    let model = read_vrml(&text, &limits()).unwrap();
    assert_eq!(model.format, Format::Vrml);
    assert_eq!(model.parts.len(), 1);
    assert_eq!(model.parts[0].colour, Some([255, 128, 0]));
    assert_eq!(model.parts[0].triangles.len(), 2);
    assert_eq!(model.bounds(), Some(([0, 0, 0], [2 * MM, MM, 0])));
    assert!(model.notes.is_empty());
}

#[test]
fn the_default_unit_is_a_tenth_of_an_inch() {
    let text = file(&format!("Shape {{ {SQUARE} }}"));
    let model = read_vrml(&text, &Limits::default()).unwrap();
    assert_eq!(model.bounds(), Some(([0, 0, 0], [5_080_000, 2_540_000, 0])));
    assert_eq!(model.parts[0].colour, None);
}

#[test]
fn transforms_nest_in_the_order_of_the_specification() {
    // scaled by 2, turned a quarter around z, then moved 10 along x
    let text = file(&format!(
        "Transform {{ translation 10 0 0 children [ Transform {{ rotation 0 0 1 1.5707963267948966 \
         children [ Transform {{ scale 2 2 2 children Shape {{ {SQUARE} }} }} ] }} ] }}"
    ));
    let model = read_vrml(&text, &limits()).unwrap();
    assert_eq!(model.bounds(), Some(([8 * MM, 0, 0], [10 * MM, 4 * MM, 0])));
}

#[test]
fn a_centre_is_the_point_that_a_turn_leaves_in_its_place() {
    let text = file(&format!(
        "Transform {{ center 1 0.5 0 rotation 0 0 1 3.141592653589793 children Shape {{ {SQUARE} }} }}"
    ));
    let model = read_vrml(&text, &limits()).unwrap();
    assert_eq!(model.bounds(), Some(([0, 0, 0], [2 * MM, MM, 0])));
}

#[test]
fn a_shape_used_again_is_drawn_again_with_its_material() {
    let text = file(&format!(
        "DEF PIN Shape {{ appearance Appearance {{ material DEF M Material {{ diffuseColor 0 1 0 }} }} {SQUARE} }}\n\
         Transform {{ translation 0 0 5 children [ USE PIN ] }}\n\
         Shape {{ appearance Appearance {{ material USE M }} {SQUARE} }}"
    ));
    let model = read_vrml(&text, &limits()).unwrap();
    assert_eq!(model.parts.len(), 3);
    assert!(model.parts.iter().all(|p| p.colour == Some([0, 255, 0])));
    assert_eq!(model.parts[0].name, "PIN");
    assert_eq!(model.bounds().unwrap().1[2], 5 * MM);
}

#[test]
fn colours_of_faces_split_the_shape_into_parts() {
    let text = file(
        "Shape { geometry IndexedFaceSet { colorPerVertex FALSE color Color { color [1 0 0, 0 0 1] } \
         coordIndex [0 1 2 -1 0 2 3] coord Coordinate { point [0 0 0 1 0 0 1 1 0 0 1 0] } } }",
    );
    let model = read_vrml(&text, &limits()).unwrap();
    let colours: Vec<_> = model.parts.iter().map(|p| p.colour).collect();
    assert_eq!(colours, vec![Some([0, 0, 255]), Some([255, 0, 0])]);
    assert_eq!(model.triangle_count(), 2);
}

#[test]
fn a_face_that_is_not_convex_is_cut_without_covering_its_notch() {
    // an L of area 3 square millimetres
    let text = file(
        "Shape { geometry IndexedFaceSet { convex FALSE coordIndex [0 1 2 3 4 5 -1] \
         coord Coordinate { point [0 0 0, 2 0 0, 2 1 0, 1 1 0, 1 2 0, 0 2 0] } } }",
    );
    let model = read_vrml(&text, &limits()).unwrap();
    let part = &model.parts[0];
    let area: f64 = part
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| part.vertices[i as usize]);
            let (ux, uy) = ((b[0] - a[0]) as f64, (b[1] - a[1]) as f64);
            let (vx, vy) = ((c[0] - a[0]) as f64, (c[1] - a[1]) as f64);
            (ux * vy - uy * vx) / 2.0 / 1.0e12
        })
        .sum();
    assert!((area - 3.0).abs() < 1e-9, "{area}");
}

#[test]
fn the_basic_solids_have_their_sizes() {
    for (geometry, half) in [
        ("Box { size 2 4 6 }", [1, 2, 3]),
        ("Cylinder { radius 3 height 4 }", [3, 2, 3]),
        ("Cone { bottomRadius 3 height 4 }", [3, 2, 3]),
        ("Sphere { radius 5 }", [5, 5, 5]),
    ] {
        let model = read_vrml(
            &file(&format!("Shape {{ geometry {geometry} }}")),
            &limits(),
        )
        .unwrap();
        let (min, max) = model.bounds().unwrap();
        for k in 0..3 {
            assert_eq!(max[k], i64::from(half[k]) * MM, "{geometry} axis {k}");
            assert_eq!(min[k], -i64::from(half[k]) * MM, "{geometry} axis {k}");
        }
    }
}

#[test]
fn what_is_not_read_is_named_and_the_rest_is_read() {
    let text = file(&format!(
        "WorldInfo {{ title \"a }} title\" }}\n\
         Viewpoint {{ position 0 0 10 }}\n\
         PROTO Thing [ field SFFloat size 1 ] {{ Box {{}} }}\n\
         Thing {{ size 2 }}\n\
         Inline {{ url [ \"other.wrl\" ] }}\n\
         Shape {{ geometry Extrusion {{ }} }}\n\
         Shape {{ appearance Appearance {{ texture ImageTexture {{ url \"a.png\" }} }} {SQUARE} }}\n\
         ROUTE a.b TO c.d"
    ));
    let model = read_vrml(&text, &limits()).unwrap();
    assert_eq!(model.parts.len(), 1);
    let skipped: Vec<&str> = model
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::SkippedNode)
        .map(|n| n.detail.as_str())
        .collect();
    assert_eq!(skipped, vec!["PROTO Thing", "Inline", "Extrusion"]);
    assert!(model
        .notes
        .iter()
        .any(|n| n.kind == NoteKind::TextureIgnored));
}

#[test]
fn the_format_is_told_by_the_first_bytes() {
    assert_eq!(detect(b"#VRML V2.0 utf8\n"), Some(Format::Vrml));
    assert_eq!(detect(b"\xEF\xBB\xBF#VRML V2.0 utf8\n"), Some(Format::Vrml));
    assert_eq!(detect(b"\nISO-10303-21;"), Some(Format::Step));
    assert_eq!(detect(b"#VRML V1.0 ascii\n"), None);
    assert_eq!(detect(b""), None);
    let error = read_model(b"solid stl", &Limits::default()).unwrap_err();
    assert_eq!(error.code(), "model3d-not-recognised");
}

#[test]
fn damaged_files_are_refused_with_a_code() {
    let kind = |body: &str| read_vrml(&file(body), &limits()).unwrap_err().kind;
    for body in [
        "Shape {",
        "Shape }",
        "}",
        "USE nothing",
        "DEF A Group { children USE A }",
        "Shape { geometry IndexedFaceSet { coordIndex [0 1 7] coord Coordinate { point [0 0 0 1 0 0 1 1 0] } } }",
        "Shape { geometry IndexedFaceSet { coordIndex [0 1 -2] coord Coordinate { point [0 0 0 1 0 0 1 1 0] } } }",
        "Shape { geometry IndexedFaceSet { coordIndex [0 1 2] coord Coordinate { point [0 0 0 1 0 0 1 1] } } }",
        "Shape { geometry Box { size 1e300 1 1 } }",
        "Shape { geometry Box { size 1 1e999 1 } }",
        "WorldInfo { title \"never closed }",
        "ROUTE a",
    ] {
        let got = kind(body);
        assert!(
            matches!(got, ErrorKind::Invalid | ErrorKind::Empty),
            "{body}: {got:?}"
        );
    }
    assert_eq!(kind(""), ErrorKind::Empty);
    assert_eq!(kind("Group {}"), ErrorKind::Empty);
}

#[test]
fn every_limit_refuses_the_file() {
    let square = file(&format!("Shape {{ {SQUARE} }}"));
    let of = |limits: Limits, text: &str| read_vrml(text, &limits).unwrap_err().kind;
    let base = limits();
    assert_eq!(
        of(
            Limits {
                max_bytes: 20,
                ..base
            },
            &square
        ),
        ErrorKind::Limit
    );
    assert_eq!(
        of(
            Limits {
                max_triangles: 1,
                ..base
            },
            &square
        ),
        ErrorKind::Limit
    );
    assert_eq!(
        of(
            Limits {
                max_nodes: 2,
                ..base
            },
            &square
        ),
        ErrorKind::Limit
    );
    assert_eq!(
        of(
            Limits {
                max_values: 5,
                ..base
            },
            &square
        ),
        ErrorKind::Limit
    );
    assert_eq!(
        of(
            Limits {
                max_face_corners: 3,
                ..base
            },
            &square
        ),
        ErrorKind::Limit
    );
    let two = file(&format!("Shape {{ {SQUARE} }} Shape {{ {SQUARE} }}"));
    assert_eq!(
        of(
            Limits {
                max_parts: 1,
                ..base
            },
            &two
        ),
        ErrorKind::Limit
    );
}

#[test]
fn deep_nesting_is_refused_before_the_stack_runs_out() {
    let deep = file(&"Group { children [ ".repeat(100_000));
    assert_eq!(
        read_vrml(&deep, &limits()).unwrap_err().kind,
        ErrorKind::Limit
    );
    let wide_limits = Limits {
        max_depth: usize::MAX,
        ..limits()
    };
    assert_eq!(
        read_vrml(&deep, &wide_limits).unwrap_err().kind,
        ErrorKind::Limit
    );
}

#[test]
fn a_node_used_over_and_over_cannot_grow_without_end() {
    // each group uses the one before ten times: ten to the twentieth shapes
    let mut body = format!("DEF G0 Group {{ children Shape {{ {SQUARE} }} }}\n");
    for i in 1..20 {
        let uses = format!("USE G{} ", i - 1).repeat(10);
        body.push_str(&format!("DEF G{i} Group {{ children [ {uses}] }}\n"));
    }
    assert_eq!(
        read_vrml(&file(&body), &limits()).unwrap_err().kind,
        ErrorKind::Limit
    );
    // the same with nothing to draw is stopped by the number of visits
    let empty = body.replace(SQUARE, "");
    assert_eq!(
        read_vrml(&file(&empty), &limits()).unwrap_err().kind,
        ErrorKind::Limit
    );
}

/// A small generator with a fixed seed, so a failure can be repeated.
fn next(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 3) as usize
}

#[test]
fn damaged_copies_are_read_or_refused_and_never_panic() {
    let good = file(&format!(
        "DEF T Transform {{ translation 1 2 3 rotation 0 1 0 1 children [ DEF S Shape {{ appearance \
         Appearance {{ material Material {{ diffuseColor 0.1 0.2 0.3 }} }} {SQUARE} }} \
         Shape {{ geometry Sphere {{ radius 2 }} }} USE S ] }}"
    ));
    for cut in 0..good.len() {
        if good.is_char_boundary(cut) {
            let _ = read_vrml(&good[..cut], &limits());
        }
    }
    const POOL: [&str; 12] = [
        "{",
        "}",
        "[",
        "]",
        "\"",
        "-1",
        "999999999",
        "USE S",
        "DEF T",
        "#",
        "-1e308",
        "PROTO",
    ];
    let mut state = 0x1234_5678_9abc_def1u64;
    for _ in 0..3_000 {
        let mut text = good.clone();
        for _ in 0..1 + next(&mut state) % 4 {
            let mut at = next(&mut state) % text.len();
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            text.insert_str(at, POOL[next(&mut state) % POOL.len()]);
        }
        let _ = read_vrml(&text, &limits());
    }
}
