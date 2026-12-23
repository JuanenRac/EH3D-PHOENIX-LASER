// =============================================================================
// EH3D-PHOENIX-LASER - tests/reshape_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The options of the command line that change a drawing before it is used: the layers that are taken and the size.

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
    assert!(!ok && err.contains("no layer 'MARQ'") && err.contains("mark"), "{err}");
    let (ok, _, err) = run(
        &dir,
        &["cut", "part.dxf", "no.nc", "--skip-layer", "CUT", "--skip-layer", "MARK"],
    );
    assert!(!ok && err.contains("leave nothing"), "{err}");
    assert!(!dir.join("no.nc").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_drawing_is_cut_at_the_scale_asked_for_from_the_same_corner() {
    let dir = folder("scale");
    let (ok, out, err) = run(&dir, &["layers", "part.dxf", "--only-layer", "CUT", "--scale", "250"]);
    assert!(ok, "{err}");
    assert!(out.contains("100.0 mm"), "{out}");
    let (ok, _, err) = run(&dir, &["convert", "part.dxf", "big.dxf", "--scale", "200"]);
    assert!(ok, "{err}");
    let (ok, out, _) = run(&dir, &["layers", "big.dxf"]);
    assert!(ok && out.contains("80.0 mm") && out.contains("10.0 mm"), "{out}");
    for bad in ["0", "-5", "20000", "x"] {
        let (ok, _, _) = run(&dir, &["cut", "part.dxf", "no.nc", "--scale", bad]);
        assert!(!ok, "{bad}");
    }
    assert!(!dir.join("no.nc").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
