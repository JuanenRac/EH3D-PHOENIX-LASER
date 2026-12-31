// =============================================================================
// EH3D-PHOENIX-LASER - tests/raster_more.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! How the lines of a picture are burnt (grayscale, one way, the offset of the returning lines, the width of the beam), the test program of the offset and the dose of a program.

use std::path::PathBuf;
use std::process::Command;

use eh3d_phoenix_laser::calibrate::{scan_offset_test, Grid};
use eh3d_phoenix_laser::density::Density;
use eh3d_phoenix_laser::dither::Dots;
use eh3d_phoenix_laser::image::Gray;
use eh3d_phoenix_laser::preview::{self, Move};
use eh3d_phoenix_laser::raster::{engrave, engrave_cells, Cells, Params, Sweep};
use eh3d_phoenix_laser::vconfig;
use eh3d_phoenix_laser::window::{Key, Mode, Window};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// Dots of 1 mm, no run-up.
fn params() -> Params {
    Params {
        pixel_mm: 1.0,
        overscan_mm: 0.0,
        power_percent: 50.0,
        ..Params::default()
    }
}

/// Two full lines of four dots.
fn block() -> Dots {
    Dots {
        w: 4,
        h: 2,
        burn: vec![true; 8],
    }
}

fn burns(gcode: &str) -> Vec<Move> {
    preview::read(gcode)
        .moves
        .into_iter()
        .filter(|m| m.power > 0.0)
        .collect()
}

#[test]
fn the_defaults_write_the_same_program_as_before() {
    let p = params();
    let plain = engrave(&block(), &p).unwrap();
    let cells = Cells::of_dots(&block(), &p);
    let swept = engrave_cells(&cells, &p, &Sweep::default()).unwrap();
    assert_eq!(plain, swept);
    assert_eq!(
        plain.gcode,
        "G21\nG90\nG54\nG94\nM4 S0\nF3000\nG0 X0 Y1\nG1 X4 S500\nS0\nG0 X4 Y0\nG1 X0 S500\nM5\nM2\n"
    );
}

#[test]
fn grayscale_burns_each_level_in_proportion_and_leaves_white_alone() {
    let p = params();
    let img = Gray {
        w: 4,
        h: 1,
        data: vec![0, 51, 204, 255],
    };
    let cells = Cells::grayscale(&img, &p, 10.0).unwrap();
    // black at 50 %, a grey 80 % dark at 10 + 40 * 0.8 = 42 %, one 20 % dark at 18 %, white not burnt
    assert_eq!(cells.s, vec![Some(500), Some(420), Some(180), None]);
    let e = engrave_cells(&cells, &p, &Sweep::default()).unwrap();
    assert_eq!(e.runs, 3);
    assert!((e.burn_mm - 3.0).abs() < 1e-9);
    assert!(
        e.gcode.contains("G1 X1 S500\nG1 X2 S420\nG1 X3 S180\n"),
        "{}",
        e.gcode
    );
    // the least power must be a part of the power of the engraving
    assert!(Cells::grayscale(&img, &p, 50.1).is_err());
    assert!(Cells::grayscale(&img, &p, -1.0).is_err());
    assert!(Cells::grayscale(&img, &p, f64::NAN).is_err());
    // no dot gets more than the power asked
    assert!(cells.s.iter().flatten().all(|&s| s <= 500));
}

#[test]
fn a_dot_weaker_than_one_step_is_not_burnt() {
    let p = Params {
        s_max: 10,
        power_percent: 20.0,
        ..params()
    };
    let img = Gray {
        w: 2,
        h: 1,
        data: vec![0, 254],
    };
    let cells = Cells::grayscale(&img, &p, 0.0).unwrap();
    assert_eq!(cells.s, vec![Some(2), None]);
}

#[test]
fn one_way_runs_every_line_from_left_to_right_with_the_laser_off_on_the_way_back() {
    let p = params();
    let sweep = Sweep {
        one_way: true,
        ..Sweep::default()
    };
    let e = engrave_cells(&Cells::of_dots(&block(), &p), &p, &sweep).unwrap();
    let burns = burns(&e.gcode);
    assert_eq!(burns.len(), 2);
    assert!(burns.iter().all(|m| m.from.0 < m.to.0), "{}", e.gcode);
    let program = preview::read(&e.gcode);
    assert!(program
        .moves
        .iter()
        .filter(|m| m.rapid)
        .all(|m| m.power == 0.0));
}

#[test]
fn the_offset_moves_only_the_returning_lines() {
    let p = params();
    let sweep = Sweep {
        scan_offset_mm: 0.25,
        ..Sweep::default()
    };
    let e = engrave_cells(&Cells::of_dots(&block(), &p), &p, &sweep).unwrap();
    let burns = burns(&e.gcode);
    assert_eq!((burns[0].from.0, burns[0].to.0), (0.0, 4.0));
    assert_eq!((burns[1].from.0, burns[1].to.0), (4.25, 0.25));
    assert!(Sweep {
        scan_offset_mm: 2.5,
        ..Sweep::default()
    }
    .validate(1.0)
    .is_err());
}

#[test]
fn the_width_of_the_beam_shortens_each_run_once_at_each_end() {
    let p = params();
    let sweep = Sweep {
        dot_correction_mm: 0.4,
        ..Sweep::default()
    };
    // one run of two levels: only its outer ends move
    let cells = Cells {
        w: 3,
        h: 1,
        s: vec![Some(100), Some(200), Some(200)],
    };
    let e = engrave_cells(&cells, &p, &sweep).unwrap();
    let burns = burns(&e.gcode);
    assert_eq!((burns[0].from.0, burns[0].to.0), (0.2, 1.0));
    assert_eq!((burns[1].from.0, burns[1].to.0), (1.0, 2.8));
    // more than half a dot could leave a burn with the head standing
    assert!(sweep.validate(0.5).is_err());
    assert!(engrave_cells(&cells, &Params { pixel_mm: 0.5, ..p }, &sweep).is_err());
}

#[test]
fn the_offset_test_moves_the_returning_lines_of_each_square_by_its_offset() {
    let g = Grid {
        square_mm: 4.0,
        gap_mm: 2.0,
        s_max: 1000,
        ..Grid::default()
    };
    let program = scan_offset_test(&[-0.5, 0.5], 1.0, 30.0, 2000.0, 1.0, &g, None).unwrap();
    let burns = burns(&program);
    // five lines in each square, one after the other; the left edge is past the run-up and the largest offset
    assert_eq!(burns.len(), 10);
    assert_eq!((burns[0].from.0, burns[0].to.0), (3.0, 7.0));
    assert_eq!((burns[1].from.0, burns[1].to.0), (6.5, 2.5));
    assert_eq!((burns[6].from.0, burns[6].to.0), (13.5, 9.5));
    assert!(preview::read(&program).moves.iter().all(|m| m.to.0 >= 0.0));
    assert!(scan_offset_test(&[3.0], 1.0, 30.0, 2000.0, 1.0, &g, None).is_err());
    assert!(scan_offset_test(&[], 1.0, 30.0, 2000.0, 1.0, &g, None).is_err());
    assert!(scan_offset_test(&[0.0], 0.0, 30.0, 2000.0, 1.0, &g, None).is_err());
    let labelled = scan_offset_test(&[-0.1, 0.1], 1.0, 30.0, 2000.0, 1.0, &g, Some(2.0)).unwrap();
    assert!(labelled.len() > program.len() / 2 && labelled.ends_with("M5\nM2\n"));
}

#[test]
fn the_dose_adds_up_what_each_place_gets() {
    // 10 mm at full power and 600 mm/min (1 s), then the same line again
    let program = preview::read("G21\nG90\nM4 S0\nF600\nG0 X0 Y0\nG1 X10 S1000\nM5\nM2\n");
    let once = Density::of(&program, 1000, Some(10.0), 1.0).unwrap();
    let total: f64 = once.dose.iter().sum::<f64>() * 1.0;
    assert!((total - 10.0).abs() < 1e-9, "1 s of 10 W is 10 J: {total}");
    let twice =
        preview::read("G21\nG90\nM4 S0\nF600\nG0 X0 Y0\nG1 X10 S1000\nG1 X0 S1000\nM5\nM2\n");
    let twice = Density::of(&twice, 1000, Some(10.0), 1.0).unwrap();
    assert!((twice.peak() - 2.0 * once.peak()).abs() < 1e-9);
    assert_eq!(twice.unit(), "J/mm2");
    let picture = twice.svg("a <b>", 600.0).unwrap();
    assert!(picture.starts_with("<svg") && picture.contains("a &lt;b&gt;"));
    assert!(picture.ends_with("</svg>\n"));
    // no power in watts: seconds of full power
    let plain = Density::of(&program, 1000, None, 1.0).unwrap();
    assert!((plain.dose.iter().sum::<f64>() - 1.0).abs() < 1e-9);
}

#[test]
fn a_dose_that_cannot_be_worked_out_is_refused() {
    let none = preview::read("G21\nG90\nM4 S0\nF600\nG0 X10\nM5\nM2\n");
    assert!(Density::of(&none, 1000, None, 1.0).is_err());
    let wide = preview::read("G21\nG90\nM4 S0\nF600\nG0 X0 Y0\nG1 X100000 Y100000 S10\nM5\nM2\n");
    assert!(Density::of(&wide, 1000, None, 0.05).is_err());
    let line = preview::read("G21\nG90\nM4 S0\nF600\nG1 X10 S10\nM5\nM2\n");
    assert!(Density::of(&line, 1000, None, 0.0).is_err());
    assert!(Density::of(&line, 0, None, 1.0).is_err());
    assert!(Density::of(&line, 1000, Some(0.0), 1.0).is_err());
}

#[test]
fn the_raster_section_is_off_unless_the_file_says_otherwise() {
    let s = vconfig::Settings::default();
    assert!(!s.raster.grayscale && !s.raster.one_way);
    assert_eq!(
        (s.raster.scan_offset_mm, s.raster.dot_correction_mm),
        (0.0, 0.0)
    );
    let s = vconfig::parse("[raster]\ngrayscale = on\nmin_power_percent = 5\none_way = on\nscan_offset_mm = -0.2\ndot_correction_mm = 0.05\n").unwrap();
    assert!(s.raster.grayscale && s.raster.one_way);
    assert_eq!(
        (s.raster.min_power_percent, s.raster.scan_offset_mm),
        (5.0, -0.2)
    );
    for bad in [
        "[raster]\nmin_power_percent = 101\n",
        "[raster]\nscan_offset_mm = 3\n",
        "[raster]\ndot_correction_mm = -1\n",
        "[raster]\ngrayscale = maybe\n",
        "[raster]\nnothing = 1\n",
    ] {
        assert!(vconfig::parse(bad).is_err(), "{bad}");
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("eh3d_burn_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(BIN)
        .args(args)
        .output()
        .expect("the program runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_command_line_engraves_in_grayscale_and_refuses_what_does_not_go_together() {
    let t = Scratch::new("cli");
    let (pgm, nc, cfg) = (t.file("a.pgm"), t.file("a.nc"), t.file("a.cfg"));
    std::fs::write(&pgm, "P2\n4 1\n255\n0 51 204 255\n").unwrap();
    let base = ["engrave", &pgm, &nc, "--width-mm", "4", "--dot-mm", "1"];
    let with = |more: &[&str]| {
        let mut all = base.to_vec();
        all.extend_from_slice(more);
        run(&all)
    };
    let (ok, _, err) = with(&["--grayscale", "--min-power", "10", "--power", "50"]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&nc).unwrap();
    assert!(
        text.contains("grayscale 10 to 50 %") && text.contains("S420"),
        "{text}"
    );
    for bad in [
        &["--grayscale", "--dither", "fs"][..],
        &["--grayscale", "--threshold", "10"],
        &["--min-power", "10"],
        &["--grayscale", "--min-power", "90"],
        &["--scan-offset", "9"],
        &["--dot-correction", "0.9"],
        &["--grayscale", "--power", "50", "--max-power", "40"],
    ] {
        let (ok, _, err) = with(bad);
        assert!(!ok && !err.is_empty(), "{bad:?}");
    }
    // the file asks for grayscale, and a dither asked for on the command line wins
    std::fs::write(&cfg, "[raster]\ngrayscale = on\n").unwrap();
    assert!(with(&["--config", &cfg, "--replace"]).0);
    assert!(std::fs::read_to_string(&nc)
        .unwrap()
        .contains("grayscale 0 to 50 %"));
    assert!(with(&["--config", &cfg, "--dither", "threshold", "--replace"]).0);
    assert!(!std::fs::read_to_string(&nc).unwrap().contains("grayscale"));
}

#[test]
fn the_offset_test_and_the_dose_run_from_the_command_line() {
    let t = Scratch::new("scan");
    let (nc, svg) = (t.file("s.nc"), t.file("s.svg"));
    let (ok, out, err) = run(&[
        "scantest",
        &nc,
        "--offsets",
        "-0.2:0.2:0.1",
        "--power",
        "20",
        "--feed",
        "2000",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("5 squares"), "{out}");
    let (ok, _, _) = run(&["verify", &nc]);
    assert!(ok);
    let (ok, out, err) = run(&["preview", &nc, &svg, "--density", "1", "--laser-watts", "5"]);
    assert!(ok, "{err}");
    assert!(out.contains("J/mm2"), "{out}");
    assert!(std::fs::read_to_string(&svg)
        .unwrap()
        .contains("dose in cells"));
    // over the limit of power nothing is written
    let refused = t.file("no.nc");
    let (ok, _, _) = run(&[
        "scantest",
        &refused,
        "--offsets",
        "0",
        "--power",
        "50",
        "--feed",
        "2000",
        "--max-power",
        "40",
    ]);
    assert!(!ok && !std::path::Path::new(&refused).exists());
}

#[test]
fn the_window_burns_in_grayscale_and_reads_the_raster_section() {
    let t = Scratch::new("window");
    let (pgm, cfg) = (t.file("a.pgm"), t.file("a.cfg"));
    std::fs::write(&pgm, "P2\n4 1\n255\n0 51 204 255\n").unwrap();
    std::fs::write(
        &cfg,
        "[raster]\ngrayscale = on\nmin_power_percent = 10\none_way = on\nscan_offset_mm = 0.1\n",
    )
    .unwrap();
    let mut w = Window::new(eh3d_phoenix_laser::lang::Lang::En);
    assert!(w.load_config(std::path::Path::new(&cfg)));
    assert!(w.grayscale && w.one_way);
    let field = |w: &Window, key| {
        w.fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| f.text.clone())
            .unwrap()
    };
    assert_eq!(field(&w, Key::MinPower), "10");
    assert_eq!(field(&w, Key::ScanOffset), "0.1");
    assert!(w.open_image(std::path::Path::new(&pgm)));
    w.set_mode(Mode::Engrave);
    for (key, text) in [(Key::WidthMm, "4"), (Key::DotMm, "1")] {
        let i = w.fields.iter().position(|f| f.key == key).unwrap();
        w.set_field(i, text.to_string());
    }
    let sweep = w.sweep().unwrap();
    assert!(sweep.one_way && sweep.scan_offset_mm == 0.1);
    w.set_one_way(false);
    assert!(!w.sweep().unwrap().one_way);
    w.set_grayscale(false);
    assert!(!w.grayscale);
}
