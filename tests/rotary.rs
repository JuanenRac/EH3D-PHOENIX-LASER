// =============================================================================
// EH3D-PHOENIX-LASER - tests/rotary.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The rotary: a program played on a simulated roller. The command writes nothing, says how far round the work the burns go and how fast the roller has to turn, and ends with the exit code of
//! a verification that did not pass when the program cannot be used on the rotary. Nothing here was tried on a real rotary.

use std::fs;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

const PROGRAM: &str =
    "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X10 Y0 S500\nG1 X10 Y50 S500\nS0\nM5\nM2\n";

fn run(dir: &std::path::Path, extra: &[&str]) -> std::process::Output {
    let file = dir.join("p.nc");
    fs::write(&file, PROGRAM).unwrap();
    Command::new(BIN)
        .arg("rotary")
        .arg(&file)
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn the_command_judges_a_program_for_the_roller_and_writes_nothing() {
    let dir = std::env::temp_dir().join(format!("phoenix_rotary_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let before = fs::read_dir(&dir).unwrap().count();
    // a work of 40 mm: the burn of 50 mm of Y is a third of a turn, the steps give the $101 the work needs
    let r = run(
        &dir,
        &[
            "--diameter",
            "40",
            "--steps-per-rev",
            "3200",
            "--max-rpm",
            "60",
        ],
    );
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let out = String::from_utf8_lossy(&r.stdout);
    assert!(out.contains("circumference 125.664 mm"), "{out}");
    assert!(out.contains("the work needs $101 = 25.4648"), "{out}");
    // only the program that was written for the test is in the folder
    assert_eq!(fs::read_dir(&dir).unwrap().count(), before + 1);
    // a work that is too thin: the burn goes round more than once, exit code 1
    let r = run(&dir, &["--diameter", "10"]);
    assert_eq!(r.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&r.stdout).contains("goes round at most once"));
    // a $101 of a flat bed is not the one of the roller
    let r = run(
        &dir,
        &[
            "--diameter",
            "40",
            "--steps-per-rev",
            "3200",
            "--y-steps",
            "80",
        ],
    );
    assert_eq!(r.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&r.stdout).contains("shorter"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_command_without_a_diameter_or_with_one_that_cannot_be_used_is_an_error() {
    let dir = std::env::temp_dir().join(format!("phoenix_rotary_bad_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for extra in [
        vec![],
        vec!["--diameter", "0"],
        vec!["--diameter", "abc"],
        vec!["--diameter", "40", "--steps-per-rev", "-5"],
        vec!["--diameter", "40", "--bogus"],
    ] {
        let r = run(&dir, &extra);
        assert!(matches!(r.status.code(), Some(1 | 2)), "{extra:?}");
    }
    // a file that is not there
    let r = Command::new(BIN)
        .args(["rotary", "no_such_file.nc", "--diameter", "40"])
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(1));
    let _ = fs::remove_dir_all(&dir);
}
