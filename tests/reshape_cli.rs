// =============================================================================
// EH3D-PHOENIX-LASER - tests/reshape_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The options of the command line that change a drawing before it is used: the layers that are taken, the size and which way round it lies.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A drawing with the layers CUT (a square of 10 mm) and MARK (a line of 5 mm).
const DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nCUT\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n0\nLINE\n8\nMARK\n10\n20\n20\n0\n11\n25\n21\n0\n0\nENDSEC\n0\nEOF\n";

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eh3d_laser_reshape_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.dxf"), DXF).unwrap();
    dir
}

/// Runs the program in `dir`: whether it succeeded, what it said and what it complained of.
fn run(dir: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn only_the_layers_asked_for_are_taken() {
    let dir = folder("layers");
    let (ok, out, err) = run(&dir, &["layers", "part.dxf", "--only-layer", "mark"]);
    assert!(ok, "{err}");
    assert!(out.contains("mark:") && !out.contains("cut:"), "{out}");
    let (ok, out, err) = run(&dir, &["layers", "part.dxf", "--skip-layer", "MARK"]);
    assert!(ok, "{err}");
    assert!(out.contains("cut:") && !out.contains("mark:"), "{out}");
    // the program holds only what was taken
    let (ok, out, err) = run(&dir, &["cut", "part.dxf", "one.nc", "--only-layer", "MARK"]);
    assert!(ok, "{err}");
    assert!(out.contains("1 paths"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layer_that_is_not_there_or_a_choice_of_nothing_is_refused_and_nothing_is_written() {
    let dir = folder("refused");
    let (ok, _, err) = run(&dir, &["cut", "part.dxf", "no.nc", "--skip-layer", "MARQ"]);
    assert!(
        !ok && err.contains("no layer 'MARQ'") && err.contains("mark"),
        "{err}"
    );
    let (ok, _, err) = run(
        &dir,
        &[
            "cut",
            "part.dxf",
            "no.nc",
            "--skip-layer",
            "CUT",
            "--skip-layer",
            "MARK",
        ],
    );
    assert!(!ok && err.contains("leave nothing"), "{err}");
    assert!(!dir.join("no.nc").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_drawing_is_cut_at_the_scale_asked_for_from_the_same_corner() {
    let dir = folder("scale");
    let (ok, out, err) = run(
        &dir,
        &[
            "layers",
            "part.dxf",
            "--only-layer",
            "CUT",
            "--scale",
            "250",
        ],
    );
    assert!(ok, "{err}");
    assert!(out.contains("100.0 mm"), "{out}");
    let (ok, _, err) = run(&dir, &["convert", "part.dxf", "big.dxf", "--scale", "200"]);
    assert!(ok, "{err}");
    let (ok, out, _) = run(&dir, &["layers", "big.dxf"]);
    assert!(
        ok && out.contains("80.0 mm") && out.contains("10.0 mm"),
        "{out}"
    );
    for bad in ["0", "-5", "20000", "x"] {
        let (ok, _, _) = run(&dir, &["cut", "part.dxf", "no.nc", "--scale", bad]);
        assert!(!ok, "{bad}");
    }
    assert!(!dir.join("no.nc").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The box of the points of a drawing that `convert` writes: lowest x, lowest y, highest x, highest y.
fn bounds(dir: &Path, name: &str) -> (f64, f64, f64, f64) {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let d = eh3d_phoenix_laser::dxf::read_dxf(&bytes, &Default::default()).unwrap();
    let ((x0, y0), (x1, y1)) = d.bounds().unwrap();
    (x0, y0, x1, y1)
}

#[test]
fn a_drawing_is_turned_and_mirrored_from_the_same_corner() {
    let dir = folder("turn");
    // the drawing is 25 mm wide and 10 mm high
    let (ok, _, err) = run(&dir, &["convert", "part.dxf", "turned.dxf", "--turn", "90"]);
    assert!(ok, "{err}");
    let b = bounds(&dir, "turned.dxf");
    assert!(
        (b.0, b.1) == (0.0, 0.0) && (b.2 - 10.0).abs() < 1e-6 && (b.3 - 25.0).abs() < 1e-6,
        "{b:?}"
    );
    // mirrored left for right, the line of MARK is at the left
    let (ok, _, err) = run(
        &dir,
        &[
            "convert",
            "part.dxf",
            "flipped.dxf",
            "--flip",
            "horizontal",
            "--only-layer",
            "MARK",
        ],
    );
    assert!(ok, "{err}");
    let (ok, _, err) = run(
        &dir,
        &["convert", "part.dxf", "both.dxf", "--flip", "horizontal"],
    );
    assert!(ok, "{err}");
    let both = eh3d_phoenix_laser::dxf::read_dxf(
        &std::fs::read(dir.join("both.dxf")).unwrap(),
        &Default::default(),
    )
    .unwrap();
    let mark = both.shapes.iter().find(|s| s.layer == "MARK").unwrap();
    assert!(mark.pts.iter().all(|p| p.0 <= 5.0 + 1e-6), "{:?}", mark.pts);
    for bad in [["--turn", "45"], ["--flip", "x"]] {
        let (ok, _, _) = run(&dir, &["cut", "part.dxf", "no.nc", bad[0], bad[1]]);
        assert!(!ok, "{bad:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sheet_is_filled_with_the_copies_asked_for_or_nothing_is_written() {
    let dir = folder("copies");
    let (ok, out, err) = run(
        &dir,
        &[
            "nest",
            "part.dxf",
            "sheet.dxf",
            "--sheet",
            "200,100",
            "--copies",
            "4",
            "--only-layer",
            "CUT",
        ],
    );
    assert!(ok, "{err}");
    assert!(out.starts_with("4 parts"), "{out}");
    let (ok, out, _) = run(&dir, &["layers", "sheet.dxf"]);
    assert!(ok && out.contains("4 shapes (4 closed), 160.0 mm"), "{out}");
    // copies that do not fit, and a number that is none
    for (copies, sheet) in [
        ("50", "30,30"),
        ("0", "200,100"),
        ("201", "200,100"),
        ("2.5", "200,100"),
    ] {
        let (ok, _, _) = run(
            &dir,
            &[
                "nest", "part.dxf", "no.dxf", "--sheet", sheet, "--copies", copies,
            ],
        );
        assert!(!ok, "{copies}");
    }
    assert!(!dir.join("no.dxf").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
