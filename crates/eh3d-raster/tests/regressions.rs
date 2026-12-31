// =============================================================================
// EH3D-CORE-LIBS - crates/eh3d-raster/tests/regressions.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Distances that were once wrong on long grids.

use eh3d_raster::edt::distance_mm;

#[test]
fn the_distances_along_a_very_long_row_are_exact() {
    const W: usize = 10_000;
    let mut state = 0x5EED_u64;
    let seeded: Vec<bool> = (0..W)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 63) == 1
        })
        .collect();
    let mut one_end = vec![false; W];
    one_end[0] = true;
    for row in [seeded, vec![true; W], one_end] {
        let got = distance_mm(&row, W, 1, 1.0);
        let mut want = vec![W as f64 * 2.0; W];
        let mut last: Option<usize> = None;
        for x in 0..W {
            if row[x] {
                last = Some(x);
            }
            if let Some(l) = last {
                want[x] = (x - l) as f64;
            }
        }
        last = None;
        for x in (0..W).rev() {
            if row[x] {
                last = Some(x);
            }
            if let Some(l) = last {
                want[x] = want[x].min((l - x) as f64);
            }
        }
        for x in 0..W {
            assert!(
                (f64::from(got[x]) - want[x]).abs() < 0.01,
                "cell {x}: {} instead of {}",
                got[x],
                want[x]
            );
        }
    }
}
