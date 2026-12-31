// =============================================================================
// EH3D-PHOENIX-LASER - tests/send_checks.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the check of a program says before it is sent: units and mode, an origin left moved, a beam that stays over one spot and an arc the controller refuses. Nothing is run on a machine.

use eh3d_phoenix_laser::verify::{verify, Limits};

fn refused_for(program: &str, needle: &str) {
    let v = verify(program.as_bytes(), &Limits::default()).unwrap();
    assert!(
        v.problems.iter().any(|p| p.contains(needle)),
        "{needle}: {:?} {:?}",
        v.problems,
        v.notes
    );
}

#[test]
fn a_program_that_moves_before_it_sets_its_units_and_mode_is_refused() {
    refused_for(
        "M4 S0\nG0 X0 Y0\nG1 X10 Y0 F600 S100\nM5\nM2\n",
        "before the program has set its units",
    );
}

#[test]
fn an_origin_left_moved_by_g92_is_refused() {
    refused_for(
        "G21\nG90\nM4 S0\nG92 X5 Y5\nG1 X10 Y0 F600 S100\nM5\nM2\n",
        "moved by G92",
    );
}

#[test]
fn a_move_of_the_height_alone_with_the_beam_on_in_m4_is_refused() {
    refused_for(
        "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 Z5 F600 S300\nS0\nM5\nM2\n",
        "only the height moves with the laser on (M4)",
    );
}

#[test]
fn an_arc_whose_ends_are_not_at_one_distance_from_its_centre_is_refused() {
    refused_for(
        "G21\nG90\nM4 S0\nG0 X0 Y0\nG2 X10 Y0 I4 J0 F600 S100\nS0\nM5\nM2\n",
        "not at the same distance",
    );
}
