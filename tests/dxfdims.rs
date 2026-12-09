// =============================================================================
// EH3D-PHOENIX-LASER - tests/dxfdims.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The measurements of a DXF (`DIMENSION`) are never cut or engraved: they are skipped, and the reading says how many it left out. Drawings written for the tests; nothing is burnt.

use eh3d_phoenix_laser::dxf::{ignored_dimensions, read_dxf};
use eh3d_phoenix_laser::lang::{localize_note, Lang};
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};

const LINE: &str = "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n";
const DIMENSION: &str = "0\nDIMENSION\n8\n0\n10\n0\n20\n5\n11\n5\n21\n5\n";

fn read(entities: &str) -> Drawing {
    let text = format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
    read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap()
}

#[test]
fn the_dimensions_of_a_drawing_are_skipped_and_counted_in_one_note() {
    let arc = DIMENSION.replace("DIMENSION", "ARC_DIMENSION");
    let large = DIMENSION.replace("DIMENSION", "LARGE_RADIAL_DIMENSION");
    let d = read(&format!("{LINE}{DIMENSION}{DIMENSION}{arc}{large}"));
    assert_eq!(d.shapes.len(), 1);
    assert_eq!(ignored_dimensions(&d), 4);
    assert_eq!(d.warnings.len(), 1, "{:?}", d.warnings);
    assert!(
        d.warnings[0].starts_with("4 DIMENSION"),
        "{}",
        d.warnings[0]
    );
}

#[test]
fn a_drawing_without_dimensions_says_nothing_about_them() {
    let d = read(LINE);
    assert_eq!(ignored_dimensions(&d), 0);
    assert!(d.warnings.is_empty());
}

#[test]
fn the_note_of_the_dimensions_is_said_in_each_language() {
    let d = read(&format!("{DIMENSION}{DIMENSION}"));
    let note = &d.warnings[0];
    for lang in Lang::ALL {
        let said = localize_note(note, lang);
        assert!(said.contains('2') && said.contains("DIMENSION"), "{said}");
        if lang != Lang::En {
            assert_ne!(&said, note, "{}", lang.code());
        }
    }
}
