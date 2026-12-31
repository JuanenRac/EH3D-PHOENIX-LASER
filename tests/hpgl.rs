// =============================================================================
// EH3D-PHOENIX-LASER - tests/hpgl.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! HP-GL plot files as drawings to cut, written here as text: the pens are layers, the units are those of the plotter, and the program takes them as any drawing.

use std::process::Command;

use eh3d_phoenix_laser::hpgl::read_hpgl;
use eh3d_phoenix_laser::vector::{GroupBy, ReadOptions};

/// A square of 10 mm with pen 1 and a line of 20 mm with pen 2 (40 plotter units to the millimetre).
const PLOT: &str = "IN;SP1;PU0,0;PD400,0,400,400,0,400,0,0;PU;SP2;PU800,0;PD1600,0;PU;SP0;";

#[test]
fn the_pens_of_a_plot_are_layers_and_a_contour_that_returns_is_closed() {
    let d = read_hpgl(PLOT.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(d.shapes.len(), 2, "{:?}", d.warnings);
    assert_eq!(d.keys(GroupBy::Auto), ["pen1", "pen2"]);
    let square = &d.shapes[0];
    assert!(square.closed && square.pts.len() == 4);
    assert_eq!(square.pts[2], (10.0, 10.0));
    assert!(!d.shapes[1].closed);
    assert_eq!(d.shapes[1].pts, [(20.0, 0.0), (40.0, 0.0)]);
}

#[test]
fn a_plot_that_draws_nothing_is_an_error_and_what_is_not_followed_is_said() {
    let opts = ReadOptions::default();
    assert!(read_hpgl(b"IN;PU10,10;", &opts).is_err());
    assert!(read_hpgl(b"", &opts).is_err());
    // a label is not followed and moves the pen, so what comes after it may be cut in another place: the plot is refused
    assert!(read_hpgl(b"IN;SP1;PU0,0;PD400,0;LBHELLO\x03", &opts).is_err());
    // a note of less weight is passed on with the drawing
    let d = read_hpgl(b"IN;SP1;PU0,0;PD400,0,5;", &opts).unwrap();
    assert!(
        d.warnings
            .iter()
            .any(|w| w.starts_with("line 1 of the plot")),
        "{:?}",
        d.warnings
    );
}

#[test]
fn a_plot_with_more_points_than_the_limit_is_refused_whole() {
    let mut opts = ReadOptions::default();
    opts.limits.max_points = 3;
    assert!(read_hpgl(PLOT.as_bytes(), &opts).is_err());
}

#[test]
fn the_command_line_cuts_a_plot_and_the_program_passes_its_check() {
    let dir = std::env::temp_dir().join(format!("eh3d_laser_hpgl_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plot = dir.join("part.plt");
    let out = dir.join("part.nc");
    std::fs::write(&plot, PLOT).unwrap();
    let run = |args: &[&std::ffi::OsStr]| {
        Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
            .args(args)
            .output()
            .unwrap()
    };
    let cut = run(&["cut".as_ref(), plot.as_os_str(), out.as_os_str()]);
    assert!(
        cut.status.success(),
        "{}",
        String::from_utf8_lossy(&cut.stderr)
    );
    let check = run(&["verify".as_ref(), out.as_os_str()]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
