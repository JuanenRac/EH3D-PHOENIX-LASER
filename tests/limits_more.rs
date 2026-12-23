// =============================================================================
// EH3D-PHOENIX-LASER - tests/limits_more.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The limits that hold the matrix project, the margin of a forbidden zone and the words of a program that move in a way the check cannot follow.

use eh3d_phoenix_laser::guard::{program_problems, Zone, ZoneKind};
use eh3d_phoenix_laser::preview::read;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

#[test]
fn a_matrix_over_the_limits_of_the_machine_is_not_written() {
    let dir = std::env::temp_dir().join(format!("phoenix_matrix_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("m.cfg");
    std::fs::write(
        &config,
        "[machine]\nmax_power_percent = 60\nmax_speed_mm_min = 3000\n",
    )
    .unwrap();
    let out = dir.join("m.lbrn2");
    let run = |powers: &str, feeds: &str, extra: &[&str]| {
        Command::new(BIN)
            .arg("matrix")
            .arg(&out)
            .args(["--powers", powers, "--feeds", feeds])
            .args(extra)
            .output()
            .unwrap()
    };
    let config = config.to_str().unwrap();
    for (powers, feeds, extra) in [
        ("20,70", "600", vec!["--config", config]),
        ("20", "600,4000", vec!["--config", config]),
        ("80", "600", vec!["--max-power", "70"]),
        ("20", "600", vec!["--max-speed", "500"]),
    ] {
        let r = run(powers, feeds, &extra);
        assert!(!r.status.success(), "{powers} {feeds} {extra:?}");
        assert!(!out.exists());
    }
    assert!(run("20,40", "600,3000", &["--config", config])
        .status
        .success());
    assert!(out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_margin_of_a_zone_keeps_the_beam_away() {
    let mut zone = Zone {
        name: "clamp".to_string(),
        x_mm: 10.0,
        y_mm: 10.0,
        width_mm: 5.0,
        height_mm: 5.0,
        kind: ZoneKind::NoBurn,
        margin_mm: 0.0,
    };
    let program = read("G21\nG90\nM4 S0\nF600\nG0 X0 Y9 S0\nG1 X30 Y9 S100\nS0\nM5\nM2\n");
    assert!(program_problems(&program, std::slice::from_ref(&zone)).is_empty());
    zone.margin_mm = 1.5;
    assert_eq!(
        program_problems(&program, std::slice::from_ref(&zone)).len(),
        1
    );
    assert!(zone.describe().contains("kept 1.5 mm away"));
    for bad in [-1.0, 101.0, f64::NAN] {
        zone.margin_mm = bad;
        assert!(zone.validate().is_err(), "{bad}");
    }
}

#[test]
fn a_probe_move_fails_the_check_and_g80_forgets_the_way_of_moving() {
    for word in ["G38.2", "G38.3", "G38.4", "G38.5"] {
        let p = read(&format!("G21\nG90\nF100\n{word} X5 Y5\nM2\n"));
        assert!(p.faults.iter().any(|f| f.contains("probe")), "{word}");
    }
    // after G80 a line with only X and Y is not a move the check can follow, and with the laser on it is a fault
    let p = read("G21\nG90\nM4 S100\nF600\nG1 X1 Y1\nG80\nX20 Y20\nM5\nM2\n");
    assert!(
        p.faults.iter().any(|f| f.contains("before any G0 or G1")),
        "{:?}",
        p.faults
    );
}
