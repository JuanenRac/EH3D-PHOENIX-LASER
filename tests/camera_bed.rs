// =============================================================================
// EH3D-PHOENIX-LASER - tests/camera_bed.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The calibration of a camera over the bed, on pictures that the simulator draws with a known perspective and lens. No camera is read and no real picture is used.

use eh3d_phoenix_laser::camera::{
    calibrate, example_camera, rectify, simulate, Board, Calibration,
};
use eh3d_phoenix_laser::frame::marks_strokes;
use eh3d_phoenix_laser::register;
use std::path::PathBuf;
use std::process::Command;

/// The furthest, mm, that a calibration puts a pixel from where the true camera has it, over a grid of the board.
fn worst_mm(truth: &Calibration, found: &Calibration, board: &Board) -> f64 {
    board
        .points()
        .iter()
        .map(|&p| {
            let px = truth.pixel_of(p);
            let q = found.machine_of(px).unwrap();
            (q.0 - p.0).hypot(q.1 - p.1)
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_tilted_camera_with_a_bent_lens_is_found_again_under_the_limit_of_the_settings() {
    let board = Board::default();
    for (tilt, k1, k2) in [(0.0, 0.0, 0.0), (0.1, -0.08, 0.01), (-0.12, 0.06, 0.0)] {
        let truth = example_camera(&board, 1280, 960, tilt, k1, k2).unwrap();
        let picture = simulate(&truth, &board, 10.0).unwrap();
        let found = calibrate(&picture, &board, 128).unwrap();
        assert!(found.rms_px < board.max_error_px / 2.0, "{}", found.rms_px);
        let worst = worst_mm(&truth, &found, &board);
        assert!(worst < 0.5, "tilt {tilt}: {worst} mm");
    }
}

#[test]
fn a_fit_worse_than_the_limit_is_refused_and_a_picture_that_is_not_the_board_too() {
    let board = Board::default();
    let truth = example_camera(&board, 1280, 960, 0.1, -0.08, 0.01).unwrap();
    let picture = simulate(&truth, &board, 10.0).unwrap();
    let strict = Board {
        max_error_px: 0.05,
        ..board
    };
    // the middle of a dot seen through a perspective and a lens is not where the middle of the dot goes, so no fit is this good
    let bent = example_camera(&board, 320, 240, 0.25, -0.2, 0.0).unwrap();
    let rough = simulate(&bent, &board, 30.0).unwrap();
    let e = calibrate(&rough, &strict, 128).unwrap_err();
    assert!(e.contains("reprojection error"), "{e}");
    let other = Board {
        columns: 4,
        ..board
    };
    assert!(calibrate(&picture, &other, 128)
        .unwrap_err()
        .contains("20 dark spots"));
    let blank = eh3d_phoenix_laser::image::Gray::blank(200, 200, 230).unwrap();
    assert!(calibrate(&blank, &board, 128).is_err());
    assert!(calibrate(
        &picture,
        &Board {
            columns: 2,
            ..board
        },
        128
    )
    .is_err());
}

#[test]
fn the_text_of_a_calibration_reads_back_and_a_damaged_one_is_refused() {
    let board = Board::default();
    let cal = example_camera(&board, 640, 480, 0.1, -0.05, 0.0).unwrap();
    let text = cal.text();
    assert_eq!(Calibration::parse(&text).unwrap(), cal);
    for bad in [
        String::new(),
        "width_px=1\n".to_string(),
        text.replace("k1=", "k9="),
        text.replace("width_px=640", "width_px=-1"),
        text.replace("width_px=640", "width_px=640\nwidth_px=640"),
        text.replace("scale_mm=", "scale_mm=NaN;"),
        text.replace("k1=-0.05", "k1=-5"),
        format!("{text}extra=1\n"),
        format!("{text}{}", " ".repeat(5000)),
    ] {
        assert!(Calibration::parse(&bad).is_err(), "{bad:.200}");
    }
}

#[test]
fn a_redrawn_picture_gives_the_marks_where_they_are_on_the_bed() {
    let board = Board::default();
    let truth = example_camera(&board, 1280, 960, 0.08, -0.06, 0.0).unwrap();
    let found = calibrate(&simulate(&truth, &board, 10.0).unwrap(), &board, 128).unwrap();
    // marks burnt 1.5 mm to the right and 2 mm up of their place, seen by the true camera
    let strokes = marks_strokes((100.0, 80.0), (50.0, 50.0), &Default::default()).unwrap();
    let mut shot = eh3d_phoenix_laser::image::Gray::blank(1280, 960, 230).unwrap();
    for stroke in &strokes {
        for pair in stroke.windows(2) {
            for k in 0..=400 {
                let t = f64::from(k) / 400.0;
                let p = (
                    pair[0].0 + (pair[1].0 - pair[0].0) * t + 1.5,
                    pair[0].1 + (pair[1].1 - pair[0].1) * t + 2.0,
                );
                let px = truth.pixel_of(p);
                shot.disc(px.0, px.1, 2.0, 20);
            }
        }
    }
    let flat = rectify(&shot, &found, (240.0, 200.0), 4.0).unwrap();
    assert_eq!((flat.w, flat.h), (960, 800));
    let r = register::register(&flat, &strokes, &register::Search::new(4.0)).unwrap();
    assert!(
        (r.dx_mm - 1.5).abs() < 0.6 && (r.dy_mm - 2.0).abs() < 0.6,
        "{r:?}"
    );
    // a picture of another size is not redrawn with this calibration
    let small = eh3d_phoenix_laser::image::Gray::blank(64, 64, 255).unwrap();
    assert!(rectify(&small, &found, (240.0, 200.0), 4.0).is_err());
    assert!(rectify(&shot, &found, (0.0, 200.0), 4.0).is_err());
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_command_simulates_calibrates_and_redraws_and_never_writes_over_its_sources() {
    let dir = Scratch(
        std::env::temp_dir().join(format!("eh3d_phoenix_laser_camera_{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = |n: &str| dir.0.join(n).to_string_lossy().into_owned();
    let (shot, cal, flat) = (path("board.pgm"), path("bed.cal"), path("flat.pgm"));
    let (ok, out, err) = run(&["camera", "simulate", &shot, "--lang", "en"]);
    assert!(ok, "{err}");
    assert!(out.contains("no camera"), "{out}");
    let (ok, out, err) = run(&["camera", "calibrate", &shot, &cal, "--lang", "es"]);
    assert!(ok, "{err}");
    assert!(out.contains("error de reproyecci"), "{out}");
    let (ok, _, err) = run(&[
        "camera",
        "rectify",
        &shot,
        &cal,
        &flat,
        "--px-per-mm",
        "2",
        "--bed",
        "240,200",
    ]);
    assert!(ok, "{err}");
    assert!(std::fs::read(&flat).unwrap().starts_with(b"P5\n480 400\n"));
    let before = std::fs::read(&shot).unwrap();
    assert!(!run(&["camera", "calibrate", &shot, &shot]).0);
    assert_eq!(std::fs::read(&shot).unwrap(), before);
    assert!(
        !run(&[
            "camera",
            "rectify",
            &shot,
            &cal,
            &cal,
            "--px-per-mm",
            "2",
            "--bed",
            "1,1"
        ])
        .0
    );
    assert!(!run(&["camera"]).0);
    assert!(!run(&["camera", "look"]).0);
    assert!(!run(&["camera", "calibrate", &shot, &cal, "--lang", "xx"]).0);
}
