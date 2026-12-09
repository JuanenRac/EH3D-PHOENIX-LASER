// =============================================================================
// EH3D-PHOENIX-LASER - tests/repeat.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Step and repeat: copies of a drawing in a grid, on drawings written here by hand.

use eh3d_phoenix_laser::repeat::{self, MAX_COPIES};
use eh3d_phoenix_laser::vector::{Drawing, Shape, Source};
use std::fs;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// One closed square of 10 x 5 mm with its lower left corner at the origin of the file.
fn drawing(source: Source) -> Drawing {
    let mut shape = Shape::new(
        "cut",
        Some("#ff0000"),
        vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)],
        true,
    );
    shape.id = "part".to_string();
    Drawing {
        source,
        shapes: vec![shape],
        warnings: Vec::new(),
        page_height_mm: None,
    }
}

#[test]
fn the_copies_stand_to_the_right_and_upwards_with_the_gap() {
    for (source, lo, hi) in [
        (Source::Dxf, (0.0, 0.0), (34.0, 12.0)),
        (Source::Svg, (0.0, -7.0), (34.0, 5.0)),
    ] {
        let made = repeat::grid(&drawing(source), 3, 2, (2.0, 2.0)).unwrap();
        assert_eq!(made.copies, 6);
        assert_eq!(made.drawing.shapes.len(), 6);
        assert_eq!(made.one_mm, (10.0, 5.0));
        assert_eq!(made.all_mm, (34.0, 12.0));
        assert_eq!(made.drawing.bounds(), Some((lo, hi)));
    }
}

#[test]
fn every_copy_has_an_identity_of_its_own() {
    let made = repeat::grid(&drawing(Source::Dxf), 2, 2, (0.0, 1.0)).unwrap();
    let ids: Vec<&str> = made.drawing.shapes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["part", "part~r1c2", "part~r2c1", "part~r2c2"]);
}

#[test]
fn a_grid_that_is_not_one_is_refused() {
    let d = drawing(Source::Dxf);
    assert!(repeat::grid(&d, 1, 1, (1.0, 1.0)).is_err());
    assert!(repeat::grid(&d, 0, 4, (1.0, 1.0)).is_err());
    assert!(repeat::grid(&d, 101, 1, (1.0, 1.0)).is_err());
    assert!(repeat::grid(&d, MAX_COPIES / 4 + 1, 4, (1.0, 1.0)).is_err());
    assert!(repeat::grid(&d, 2, 2, (-1.0, 0.0)).is_err());
    assert!(repeat::grid(&d, 2, 2, (0.0, f64::NAN)).is_err());
    let mut empty = d.clone();
    empty.shapes.clear();
    assert!(repeat::grid(&empty, 2, 2, (1.0, 1.0)).is_err());
}

#[test]
fn the_repeat_command_writes_the_grid_and_never_over_the_drawing() {
    let dir = std::env::temp_dir().join(format!("eh3d-laser-repeat-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("part.svg");
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="5mm" viewBox="0 0 10 5"><path d="M0 0H10V5H0Z" stroke="#ff0000" fill="none"/></svg>"##;
    fs::write(&input, svg).unwrap();
    let output = dir.join("grid.dxf");
    let run = |args: &[&str]| {
        Command::new(BIN)
            .args(args)
            .output()
            .expect("the program starts")
    };
    let (i, o) = (input.to_str().unwrap(), output.to_str().unwrap());
    let made = run(&["repeat", i, o, "--grid", "3x2", "--gap", "2"]);
    assert!(made.status.success(), "{made:?}");
    let said = String::from_utf8_lossy(&made.stdout);
    assert!(said.contains("6 copies (3 x 2)"), "{said}");
    assert!(said.contains("34.00 x 12.00 mm in all"), "{said}");
    assert!(fs::read_to_string(&output).unwrap().contains("EOF"));
    let over = run(&["repeat", i, i, "--grid", "2x1"]);
    assert!(!over.status.success());
    assert_eq!(fs::read_to_string(&input).unwrap(), svg);
    assert!(!run(&["repeat", i, o, "--grid", "3"]).status.success());
    assert!(!run(&["repeat", i, o]).status.success());
    let _ = fs::remove_dir_all(&dir);
}
