// =============================================================================
// EH3D-PHOENIX-LASER - tests/gcode_edge_cases.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Programs that move the head where the two ends of a move do not show (an arc outside of the XY plane, a place that the controller keeps, a work offset) and a setting that the line of a
//! write cuts to something else than what was asked. The check must not pass a program whose burn it cannot follow, and the write must judge the value that is sent. Nothing is sent anywhere.

use eh3d_phoenix_laser::grblport::{Confirm, Session, SimGrbl};
use eh3d_phoenix_laser::verify::{verify, Limits};

fn limits() -> Limits {
    Limits {
        bed_mm: Some((100.0, 100.0)),
        ..Limits::default()
    }
}

fn problems(program: &str) -> Vec<String> {
    verify(program.as_bytes(), &limits()).unwrap().problems
}

fn passes(program: &str) -> bool {
    problems(program).is_empty()
}

#[test]
fn an_arc_in_another_plane_is_not_judged_by_its_ends_and_fails() {
    // the ends are at x = 0 but the centre is at x = 5 and the arc swings the head to x = 12, past the bed of 10
    for plane in ["G18", "G19"] {
        let text =
            format!("G21\nG90\n{plane}\nF1000\nG0 X0 Y0\nM4 S100\nG2 X0 Y0 Z10 I5 K5 J5\nM5\nM2\n");
        let p = problems(&text);
        assert!(p.iter().any(|m| m.contains("G18 or G19")), "{plane}: {p:?}");
    }
    // the same arc in the plane of the work is judged by where it goes
    assert!(passes(
        "G21\nG90\nG17\nF1000\nG0 X20 Y20\nM4 S100\nG2 X20 Y20 I5 J0\nM5\nM2\n"
    ));
}

#[test]
fn a_move_to_a_place_the_controller_keeps_with_the_laser_on_fails() {
    for word in ["G28", "G30"] {
        let on = format!("G21\nG90\nF1000\nG0 X1 Y1\nM3 S100\n{word}\nM5\nM2\n");
        let p = problems(&on);
        assert!(p.iter().any(|m| m.contains("G28 or G30")), "{word}: {p:?}");
        let on4 = format!("G21\nG90\nF1000\nG0 X1 Y1\nM4 S100\n{word}\nM5\nM2\n");
        assert!(!passes(&on4), "{word} with M4");
    }
    // with the laser off it is a move of the head and nothing else
    assert!(passes("G21\nG90\nF1000\nG0 X1 Y1\nG28\nM2\n"));
}

#[test]
fn a_burn_after_the_head_was_sent_to_a_place_it_cannot_follow_fails_until_the_place_is_said_again()
{
    // relative moves from a place that is not known
    let lost = "G21\nG90\nF1000\nG0 X1 Y1\nG28\nG91\nM4 S100\nG1 X50\nM5\nM2\n";
    let p = problems(lost);
    assert!(p.iter().any(|m| m.contains("cannot see the head")), "{p:?}");
    // one axis said again is not both
    let one = "G21\nG90\nF1000\nG0 X1 Y1\nG30\nG0 X5\nM4 S100\nG1 X50 F1000\nM5\nM2\n";
    assert!(!passes(one));
    // both axes said by an absolute move: the place is known again
    let found = "G21\nG90\nF1000\nG0 X1 Y1\nG28\nG0 X5 Y5\nM4 S100\nG1 X50\nM5\nM2\n";
    assert!(passes(found), "{:?}", problems(found));
    // G92 only renames the place: the head is still where the controller took it
    let named = "G21\nG90\nF1000\nG0 X1 Y1\nG28\nG92 X0 Y0\nM4 S100\nG1 X50\nM5\nM2\n";
    assert!(!passes(named), "{:?}", problems(named));
}

#[test]
fn a_burn_in_the_coordinates_of_the_machine_or_in_another_work_offset_fails() {
    let g53 = "G21\nG90\nF1000\nG0 X1 Y1\nM4 S100\nG53 G1 X50 Y50\nM5\nM2\n";
    assert!(!passes(g53));
    for offset in ["G55", "G56", "G57", "G58", "G59", "G59.3"] {
        let text = format!("G21\nG90\nF1000\n{offset}\nG0 X1 Y1\nM4 S100\nG1 X50\nM5\nM2\n");
        let p = problems(&text);
        assert!(
            p.iter().any(|m| m.contains("work offset")),
            "{offset}: {p:?}"
        );
    }
    // travelling with the laser off in them, and the usual G54, say nothing against the program
    assert!(passes(
        "G21\nG90\nF1000\nG55\nG0 X1 Y1\nG54\nM4 S100\nG1 X50\nM5\nM2\n"
    ));
    assert!(passes(
        "G21\nG90\nF1000\nG0 X1 Y1\nG53 G0 X0 Y0\nG0 X5 Y5\nM2\n"
    ));
}

#[test]
fn a_setting_is_judged_as_the_line_sends_it() {
    // 1e-7 is sent as 0: the full power would be written as 0 and the check "more than 0" passed it
    let mut s = Session::new(SimGrbl::new());
    let confirm = Confirm {
        write: true,
        dangerous: true,
    };
    let e = s.write(&[(30, 1e-7)], confirm).unwrap_err();
    assert!(e.contains("$30"), "{e}");
    let link = s.into_link();
    assert!(
        link.seen.iter().all(|l| !l.starts_with("$30=")),
        "{:?}",
        link.seen
    );
    assert_eq!(link.settings[&30], 1000.0);
    // the least power cut to 0 is still a least power of 0
    let mut s = Session::new(SimGrbl::new());
    assert!(s.write(&[(31, 4e-7)], confirm).is_ok());
}
