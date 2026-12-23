// =============================================================================
// EH3D-PHOENIX-LASER - tests/nest_rotary_more.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The layout of parts on several sheets, around zones and filling a sheet, and the rotary with rollers and with a program stretched for the controller. All on drawings and programs
//! written here: nothing was cut and no rotary was turned.

use eh3d_phoenix_laser::nest::{nest_partial, NestSettings, Rotate};
use eh3d_phoenix_laser::rotary::{simulate, stretch, Rotary};
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// Squares of 20 mm side by side.
fn squares(n: usize) -> String {
    let body: String = (0..n)
        .map(|i| {
            format!(
                "<rect x=\"{}\" y=\"0\" width=\"20\" height=\"20\" fill=\"none\" stroke=\"black\"/>",
                i * 25
            )
        })
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"20mm\" viewBox=\"0 0 {w} 20\">{body}</svg>",
        w = n * 25
    )
}

fn drawing(n: usize) -> Drawing {
    read_svg(squares(n).as_bytes(), &ReadOptions::default()).unwrap()
}

fn sheet(w: f64, h: f64) -> NestSettings {
    NestSettings {
        sheet_w_mm: w,
        sheet_h_mm: h,
        gap_mm: 2.0,
        margin_mm: 2.0,
        rotate: Rotate::None,
    }
}

#[test]
fn what_does_not_fit_a_sheet_is_given_back_and_a_zone_is_left_free() {
    for by_shape in [false, true] {
        let all = nest_partial(&drawing(3), &sheet(100.0, 30.0), &[], by_shape).unwrap();
        assert_eq!((all.nested.parts, all.left.shapes.len()), (3, 0));
        let two = nest_partial(&drawing(3), &sheet(50.0, 30.0), &[], by_shape).unwrap();
        assert_eq!(
            (two.nested.parts, two.left.shapes.len()),
            (2, 1),
            "{by_shape}"
        );
        // a zone over the left of the sheet: the parts start beyond it
        let zone = ((0.0, 0.0), (30.0, 30.0));
        let kept = nest_partial(&drawing(2), &sheet(100.0, 30.0), &[zone], by_shape).unwrap();
        assert_eq!(kept.nested.parts, 2);
        assert!(kept
            .nested
            .drawing
            .shapes
            .iter()
            .flat_map(|s| &s.pts)
            .all(|p| p.0 > 30.0));
        // a zone over the whole sheet: nothing fits
        let all = ((0.0, 0.0), (100.0, 30.0));
        assert!(nest_partial(&drawing(1), &sheet(100.0, 30.0), &[all], by_shape).is_err());
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("eh3d-laser-nestmore-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn several_sheets_a_full_sheet_and_the_report() {
    let d = Dir::new("sheets");
    std::fs::write(d.0.join("p.svg"), squares(5)).unwrap();
    let nest = |extra: &[&str]| {
        let mut args = vec!["nest", "p.svg", "o.svg", "--sheet", "50,30"];
        args.extend(extra);
        d.run(&args)
    };
    assert!(!nest(&[]).status.success());
    assert!(!nest(&["--sheets", "2"]).status.success());
    assert!(!d.0.join("o_1.svg").exists() && !d.0.join("o.svg").exists());
    let r = nest(&["--sheets", "3", "--json"]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let said: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    let parts: Vec<u64> = said["sheets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["parts"].as_u64().unwrap())
        .collect();
    assert_eq!(parts, [2, 2, 1]);
    assert!(d.0.join("o_1.svg").exists() && d.0.join("o_3.svg").exists());
    // one square filled into a sheet of 90 x 50: three in a row, two rows
    std::fs::write(d.0.join("one.svg"), squares(1)).unwrap();
    let r = d.run(&["nest", "one.svg", "f.svg", "--sheet", "70,50", "--fill"]);
    let said = String::from_utf8_lossy(&r.stdout);
    assert!(
        r.status.success() && said.contains("6 copies fill the sheet"),
        "{said}"
    );
    assert!(!nest(&["--fill", "--copies", "2"]).status.success());
    assert!(!nest(&["--keep-out"]).status.success());
}

const PROGRAM: &str =
    "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X30 Y40 S500\nG1 X40 Y40 S500\nS0\nM5\nM2\n";

fn rotary() -> Rotary {
    Rotary {
        diameter_mm: 40.0,
        steps_per_rev: Some(3200.0),
        y_steps_per_mm: Some(80.0),
        max_rpm: None,
        roller_diameter_mm: None,
    }
}

#[test]
fn on_rollers_the_steps_and_the_turns_come_from_the_roller() {
    let pi = std::f64::consts::PI;
    let on_rollers = Rotary {
        roller_diameter_mm: Some(20.0),
        y_steps_per_mm: None,
        ..rotary()
    };
    let need = on_rollers.required_y_steps_per_mm().unwrap();
    assert!((need - 3200.0 / (20.0 * pi)).abs() < 1e-9);
    // the work changes and the steps do not
    let other = Rotary {
        diameter_mm: 90.0,
        ..on_rollers
    };
    assert_eq!(other.required_y_steps_per_mm(), Some(need));
    let report = simulate(PROGRAM, &on_rollers).unwrap();
    assert!((report.roller_turns - 40.0 / (20.0 * pi)).abs() < 1e-9);
    assert!((report.burn_turns - 40.0 / (40.0 * pi)).abs() < 1e-9);
    let bad = Rotary {
        roller_diameter_mm: Some(0.0),
        ..rotary()
    };
    assert!(simulate(PROGRAM, &bad).is_err());
}

#[test]
fn a_program_is_stretched_for_the_steps_that_the_controller_has() {
    let r = rotary();
    let factor = r.required_y_steps_per_mm().unwrap() / 80.0;
    let out = stretch(PROGRAM, &r).unwrap();
    assert!(
        out.contains(
            &format!("Y{:.4}", 40.0 * factor)
                .trim_end_matches('0')
                .to_string()
        ),
        "{out}"
    );
    // the first move goes mostly along Y: its feed changes so that the skin passes as fast; the second goes along X only
    let feed = 600.0 * (30.0f64).hypot(40.0 * factor) / 50.0;
    assert!(out.contains(&format!("F{feed:.1}")), "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("G1 X40") && l.ends_with("F600")),
        "{out}"
    );
    for bad in [
        "G21\nG90\nG2 X1 Y1 I1 F100\n",
        "G92 Y0\n",
        "G20\n",
        "nonsense 1\n",
    ] {
        assert!(stretch(bad, &r).is_err(), "{bad}");
    }
    let unknown = Rotary {
        y_steps_per_mm: None,
        ..r
    };
    assert!(stretch(PROGRAM, &unknown).is_err());
}

#[test]
fn the_command_writes_the_stretched_program_only_when_the_check_passes() {
    let d = Dir::new("rotary");
    std::fs::write(d.0.join("p.nc"), PROGRAM).unwrap();
    let go = |diameter: &str| {
        d.run(&[
            "rotary",
            "p.nc",
            "--diameter",
            diameter,
            "--steps-per-rev",
            "3200",
            "--y-steps",
            "80",
            "--write",
            "s.nc",
            "--json",
        ])
    };
    assert!(!go("10").status.success());
    assert!(!d.0.join("s.nc").exists());
    let r = go("40");
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let said: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    assert_eq!(said["passes"], true);
    assert!(d.0.join("s.nc").exists());
    let same = d.run(&[
        "rotary",
        "p.nc",
        "--diameter",
        "40",
        "--steps-per-rev",
        "3200",
        "--y-steps",
        "80",
        "--write",
        "p.nc",
    ]);
    assert!(!same.status.success());
    assert_eq!(std::fs::read_to_string(d.0.join("p.nc")).unwrap(), PROGRAM);
}
