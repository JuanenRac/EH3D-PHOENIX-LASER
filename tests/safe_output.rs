// =============================================================================
// EH3D-PHOENIX-LASER - tests/safe_output.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! `engrave` and `calibrate` write like `cut` does: never over their own input, a whole `--smax`, and no half file.

use std::process::Command;

fn run(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .output()
        .expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn engrave_never_writes_over_the_image_it_is_made_from() {
    let copy = format!("{}/safe-output-image.pgm", env!("CARGO_TARGET_TMPDIR"));
    let source = format!("{}/examples/gradient.pgm", env!("CARGO_MANIFEST_DIR"));
    std::fs::copy(&source, &copy).unwrap();
    let before = std::fs::read(&copy).unwrap();
    let (ok, err) = run(&[
        "engrave",
        &copy,
        &copy,
        "--width-mm",
        "16",
        "--dot-mm",
        "0.5",
    ]);
    assert!(!ok);
    assert!(err.contains("written over"), "{err}");
    assert_eq!(std::fs::read(&copy).unwrap(), before);
    std::fs::remove_file(&copy).unwrap();
}

#[test]
fn smax_takes_a_whole_number_in_engrave_and_in_calibrate() {
    let out = format!(
        "{}/safe-output-smax-{}.nc",
        env!("CARGO_TARGET_TMPDIR"),
        std::process::id()
    );
    let source = format!("{}/examples/gradient.pgm", env!("CARGO_MANIFEST_DIR"));
    let (ok, err) = run(&[
        "engrave",
        &source,
        &out,
        "--width-mm",
        "16",
        "--dot-mm",
        "0.5",
        "--smax",
        "1000.7",
    ]);
    assert!(!ok);
    assert!(err.contains("--smax"), "{err}");
    let (ok, err) = run(&[
        "calibrate",
        &out,
        "--powers",
        "10,20",
        "--feeds",
        "1000,2000",
        "--smax",
        "255.5",
    ]);
    assert!(!ok);
    assert!(err.contains("--smax"), "{err}");
    assert!(!std::path::Path::new(&out).exists());
}

#[test]
fn calibrate_writes_a_complete_program() {
    let out = format!(
        "{}/safe-output-grid-{}.nc",
        env!("CARGO_TARGET_TMPDIR"),
        std::process::id()
    );
    let (ok, err) = run(&[
        "calibrate",
        &out,
        "--powers",
        "10,20",
        "--feeds",
        "1000,2000",
    ]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.trim_end().ends_with("M2"), "{text}");
    std::fs::remove_file(&out).unwrap();
}

/// A folder of this run with the square of the examples in it, so that nothing is there from a run before.
fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("safe-output-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_that_is_there_is_written_over_only_with_replace() {
    let dir = scratch("replace");
    let drawing = format!("{}/examples/plate.svg", env!("CARGO_MANIFEST_DIR"));
    for (command, name) in [("cut", "a.nc"), ("convert", "a.dxf")] {
        let out = dir.join(name).to_string_lossy().into_owned();
        std::fs::write(&out, "work of the person\n").unwrap();
        let (ok, err) = run(&[command, &drawing, &out]);
        assert!(!ok && err.contains("--replace"), "{command}: {err}");
        assert_eq!(
            std::fs::read_to_string(&out).unwrap(),
            "work of the person\n"
        );
        let (ok, err) = run(&[command, &drawing, &out, "--replace"]);
        assert!(ok, "{command}: {err}");
        assert_ne!(
            std::fs::read_to_string(&out).unwrap(),
            "work of the person\n"
        );
    }
    let grid = dir.join("grid.nc").to_string_lossy().into_owned();
    let args = ["calibrate", &grid, "--powers", "20,40", "--feeds", "1000"];
    let (ok, err) = run(&args);
    assert!(ok, "{err}");
    let (ok, err) = run(&args);
    assert!(!ok && err.contains("--replace"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replace_does_not_let_a_file_that_is_read_be_written_over() {
    let dir = scratch("source");
    let copy = dir.join("image.pgm").to_string_lossy().into_owned();
    let source = format!("{}/examples/gradient.pgm", env!("CARGO_MANIFEST_DIR"));
    std::fs::copy(&source, &copy).unwrap();
    let before = std::fs::read(&copy).unwrap();
    let (ok, err) = run(&["engrave", &copy, &copy, "--width-mm", "10", "--replace"]);
    assert!(!ok && err.contains("written over"), "{err}");
    assert_eq!(std::fs::read(&copy).unwrap(), before);
    std::fs::remove_dir_all(&dir).unwrap();
}
