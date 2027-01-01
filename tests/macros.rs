// =============================================================================
// EH3D-PHOENIX-LASER - tests/macros.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The macros of the person never turn the laser on, and the theme of the preview for orange goggles has no blue.

use eh3d_phoenix_laser::macros::{self, safe_line};
use eh3d_phoenix_laser::server;
use eh3d_phoenix_laser::vconfig::{self, PreviewTheme, Settings};
use eh3d_phoenix_laser::window::{burn_colour, line_colours};

#[test]
fn every_way_of_turning_the_laser_on_is_refused() {
    for line in [
        "M3",
        "M4 S1",
        "M03 S100",
        "m 3",
        "M3.0",
        "S100",
        "S0",
        "G1 X10",
        "G01 X10 F100",
        "G2 X1 I1",
        "G3 X1 I1",
        "G0 X1 G1",
        "X10",
        "Y-1 F100",
        "M106 S255",
        "M7",
        "$32=0",
        "$H",
        "$J=G91 X1 F100",
        "G92 X0",
        "G10 L2 P1 X0",
        "G54",
        "G0.5 X1",
        "M5 M3",
        "M5(x)M3",
        "G4 S1",
        "G0 X1 P1",
        "G4",
        "G4 P1 G0",
        "G53",
        "~",
        "!",
        "?",
        "G0 X1\u{18}",
        "G0 X1 (open",
        "G0 X1 (a (b) M3)",
        "%",
        "N10 M5",
        "M5*71",
        "G0 X",
        "G0 X1e999",
        "Ｍ3",
    ] {
        assert!(safe_line(line).is_err(), "{line:?} passed");
    }
}

#[test]
fn moves_dwell_and_air_pass_and_only_the_words_that_were_read_are_sent() {
    assert_eq!(safe_line("g0x10 y-5 f3000").unwrap(), "G0 X10 Y-5 F3000");
    assert_eq!(safe_line("G0 X1 ; M3 S100").unwrap(), "G0 X1");
    assert_eq!(safe_line("(M3) M8").unwrap(), "M8");
    assert_eq!(safe_line("G4 P0.5").unwrap(), "G4 P0.5");
    assert_eq!(safe_line("G53 G0 Z0").unwrap(), "G53 G0 Z0");
    assert_eq!(safe_line("; only a comment").unwrap(), "");
    for line in ["G90", "G91", "G20", "G21", "M5", "M9"] {
        assert_eq!(safe_line(line).unwrap(), line);
    }
}

#[test]
fn a_file_gives_named_macros_whose_program_passes_the_check_before_sending() {
    let list =
        macros::parse("# mine\n\nPark = G0 X0 Y0 | M9 ; done\nAir = M8 | G4 P1 | M9\n").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "Park");
    assert_eq!(list[0].lines, ["G0 X0 Y0", "M9"]);
    let program = list[0].program();
    assert!(
        program.starts_with("G21\nG90\nG54\nG94\nM5\n") && program.ends_with("M5\nG21\nG90\nM2\n")
    );
    for m in &list {
        server::check_macro_before_send(&m.program(), &Settings::default()).unwrap();
    }
    // a move off the bed is refused by the same check as any program
    let off = macros::parse("Off = G0 X-50 Y0").unwrap();
    let mut s = Settings::default();
    s.machine.bed_mm = Some((300.0, 200.0));
    assert!(server::check_macro_before_send(&off[0].program(), &s).is_err());
    // and the interlocks hold for a macro too
    let pressed = vconfig::parse("[interlocks]\nestop = pressed\n").unwrap();
    assert!(server::check_macro_before_send(&list[1].program(), &pressed).is_err());
}

#[test]
fn one_bad_line_refuses_the_whole_file() {
    for text in [
        "Park = G0 X0\nFire = M3 S100",
        "no sign",
        "= G0 X0",
        "Empty =",
        "A = M5\nA = M9",
    ] {
        assert!(macros::parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn the_settings_name_the_file_and_the_theme() {
    let s = vconfig::parse("[macros]\nfile = m.txt\n[machine]\npreview_theme = goggles_450nm\n")
        .unwrap();
    assert_eq!(s.macros_file, "m.txt");
    assert_eq!(s.machine.preview_theme, PreviewTheme::Goggles450);
    let d = Settings::default();
    assert_eq!(
        (d.macros_file.as_str(), d.machine.preview_theme),
        ("", PreviewTheme::Normal)
    );
    assert!(vconfig::parse("[machine]\npreview_theme = dark\n").is_err());
}

#[test]
fn the_theme_for_orange_goggles_has_no_blue_and_tells_power_by_red() {
    let mut last = 0;
    for k in 0..=20 {
        let [r, _, b] = burn_colour(PreviewTheme::Goggles450, f64::from(k) / 20.0);
        assert_eq!(b, 0);
        assert!(r >= last);
        last = r;
    }
    let [travel, edge, cut] = line_colours(PreviewTheme::Goggles450);
    assert!([travel, edge, cut].iter().all(|c| c[2] == 0));
    // a travel is dimmer than the weakest burn
    assert!(travel[0] < burn_colour(PreviewTheme::Goggles450, 0.0)[0]);
}
