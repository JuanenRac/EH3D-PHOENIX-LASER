// =============================================================================
// EH3D-PHOENIX-LASER - tests/gcode_modes.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Every G-code program sets the modes it counts on before anything moves: millimetres (`G21`), absolute positions (`G90`), the first work coordinates (`G54`) and a feed by the minute (`G94`).
//! The checks of a program take the four words.

use eh3d_phoenix_laser::calibrate::{grid, Grid};
use eh3d_phoenix_laser::cut::{plan, verify_gcode};
use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::job::split_program;
use eh3d_phoenix_laser::macros;
use eh3d_phoenix_laser::series::join;
use eh3d_phoenix_laser::vconfig::parse;
use eh3d_phoenix_laser::vector::ReadOptions;

const OPENING: &str = "G21\nG90\nG54\nG94\n";

const SQUARE_DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nl\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n0\nENDSEC\n0\nEOF\n";

#[test]
fn every_program_opens_with_millimetres_absolute_the_first_origin_and_feed_by_the_minute() {
    let drawing = read_dxf(SQUARE_DXF.as_bytes(), &ReadOptions::default()).unwrap();
    let settings = parse("[layer l]\nmode = cut\npower = 40\nspeed = 300\n").unwrap();
    let cut = plan(&drawing, &settings).unwrap().gcode;
    assert!(cut.starts_with(OPENING), "{cut}");
    let squares = grid(&[10.0, 50.0], &[600.0], &Grid::default()).unwrap();
    assert!(squares.starts_with(OPENING), "{squares}");
    let series = join(&[cut.clone(), cut]);
    assert!(series.starts_with(OPENING), "{series}");
    assert_eq!(series.matches("G54").count(), 1, "{series}");
    let list = macros::parse("Park = G0 X0 Y0").unwrap();
    let parked = list[0].program();
    assert!(parked.starts_with(OPENING), "{parked}");
}

#[test]
fn the_checks_of_a_program_take_the_words_of_the_origin_and_of_the_feed() {
    let program = "G21\nG90\nG54\nG94\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X20 Y0 S500\nS0\nM5\nM2\n";
    verify_gcode(program, 1000, None).unwrap();
    let zones = split_program(program, (0.0, 0.0), 10.0, 10.0).unwrap();
    assert!(!zones.is_empty());
}
