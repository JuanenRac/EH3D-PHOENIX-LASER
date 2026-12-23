// =============================================================================
// EH3D-PHOENIX-LASER - tests/json_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The lists that a program can read: `--json` of the commands that describe a drawing.

use std::process::Command;

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"><path id=\"frame\" fill=\"none\" stroke=\"#ff0000\" d=\"M0 0 H10 V10 H0 Z\"/><path fill=\"none\" stroke=\"#0000ff\" d=\"M20 0 H25\"/></svg>";

/// The output of a command on the drawing, read as JSON.
fn json(tag: &str, args: &[&str]) -> serde_json::Value {
    let dir = std::env::temp_dir().join(format!("eh3d_laser_json_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.svg"), SVG).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .current_dir(&dir)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn the_objects_of_a_drawing_are_listed_for_a_program() {
    let v = json("objects", &["objects", "part.svg", "--json"]);
    let list = v["objects"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["id"], "frame");
    assert_eq!(list[0]["layer"], "#ff0000");
    assert_eq!(list[0]["closed"], 1);
    assert!((list[0]["length_mm"].as_f64().unwrap() - 40.0).abs() < 1e-6);
}

#[test]
fn the_layers_of_a_drawing_are_listed_with_their_settings_and_their_time() {
    let v = json("layers", &["layers", "part.svg", "--json"]);
    let list = v["layers"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1]["layer"], "#0000ff");
    assert_eq!(list[1]["shapes"], 1);
    assert_eq!(list[1]["mode"], "cut");
    assert!(list[1]["power_percent"].as_f64().unwrap() > 0.0);
    assert!(list[1]["seconds"].is_null());
    assert!(list[1]["sublayers"].as_array().unwrap().is_empty());
    let timed = json("timed", &["layers", "part.svg", "--json", "--accel", "500"]);
    assert!(timed["layers"][0]["seconds"].as_f64().unwrap() > 0.0);
}
