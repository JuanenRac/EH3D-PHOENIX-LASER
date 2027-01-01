// =============================================================================
// EH3D-PHOENIX-LASER - tests/outputs.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The air assist words of a program (off unless both the machine and the layer say so), the post-processors (a file is written, nothing is sent) and the small parts that are put
//! into the holes of larger ones. Everything is text made and read back on a computer: nothing was burnt or tried on a controller.

use std::path::PathBuf;
use std::process::Command;

use eh3d_parser_gcode::{interpret, parse, Dialect, Severity};
use eh3d_phoenix_laser::cut::{self, verify_gcode};
use eh3d_phoenix_laser::nest::{self, NestSettings, Rotate};
use eh3d_phoenix_laser::postproc::Post;
use eh3d_phoenix_laser::vconfig::{self, Settings};
use eh3d_phoenix_laser::vector::{bounds_of, Drawing, Pt, Shape, Source};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

fn square(layer: &str, id: &str, x: f64, y: f64, w: f64, h: f64) -> Shape {
    let mut s = Shape::new(
        layer,
        None,
        vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        true,
    );
    s.id = id.to_string();
    s
}

fn drawing(shapes: Vec<Shape>) -> Drawing {
    Drawing {
        source: Source::Dxf,
        shapes,
        warnings: Vec::new(),
        page_height_mm: None,
    }
}

fn two_layers() -> Drawing {
    drawing(vec![
        square("air", "a", 10.0, 10.0, 10.0, 10.0),
        square("still", "b", 40.0, 10.0, 10.0, 10.0),
    ])
}

const AIR: &str =
    "[machine]\nair_command = m8\n[layer air]\nair = on\norder = 0\n[layer still]\norder = 1\n";

fn program(text: &str) -> (Settings, String, Vec<String>) {
    let s = vconfig::parse(text).unwrap();
    let plan = cut::plan(&two_layers(), &s).unwrap();
    (s, plan.gcode, plan.warnings)
}

fn air_words(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|l| matches!(*l, "M7" | "M8" | "M9"))
        .collect()
}

#[test]
fn no_air_word_is_written_unless_the_machine_and_the_layer_both_say_so() {
    let (_, plain, _) = program("");
    assert!(air_words(&plain).is_empty(), "{plain}");
    // the machine alone turns nothing on
    let (_, machine_only, _) = program("[machine]\nair_command = m8\n");
    assert!(air_words(&machine_only).is_empty(), "{machine_only}");
    // the layer alone writes nothing and says why
    let (_, layer_only, notes) = program("[layer air]\nair = on\n");
    assert!(air_words(&layer_only).is_empty(), "{layer_only}");
    assert!(notes.iter().any(|n| n.contains("air_command")), "{notes:?}");
    assert!(vconfig::parse("[machine]\nair_command = m6\n").is_err());
    assert_eq!(Settings::default().machine.air_command, None);
}

#[test]
fn the_air_blows_for_its_layer_only_and_the_program_reads_back() {
    let (s, g, _) = program(AIR);
    assert_eq!(air_words(&g), ["M8", "M9"], "{g}");
    let on = g.find("\nM8\n").unwrap();
    let off = g.find("\nM9\n").unwrap();
    let second = g.find("; layer still").unwrap();
    assert!(on < off && off > second, "{g}");
    assert!(!g[..on].contains("\nG1 "), "a burn before the air: {g}");
    verify_gcode(&g, s.machine.s_max, s.machine.bed_mm).unwrap();
    let trace = interpret(&parse(&g, Dialect::Grbl));
    assert!(
        trace
            .diagnostics
            .iter()
            .all(|d| d.severity < Severity::Warning),
        "{:?}",
        trace.diagnostics
    );
    // the last layer switches it off before the laser is switched off for good
    let (_, last, _) = program("[machine]\nair_command = m7\n[layer still]\nair = on\norder = 1\n");
    assert!(last.ends_with("M9\nM5\nM2\n"), "{last}");
    assert_eq!(air_words(&last), ["M7", "M9"]);
}

#[test]
fn the_air_stays_right_in_constant_power_and_in_the_zones_of_a_split_job() {
    let (_, constant, _) = program(&format!("{AIR}[machine]\nlaser_mode = m3\n"));
    assert_eq!(air_words(&constant), ["M8", "M9"], "{constant}");
    let s = vconfig::parse(AIR).unwrap();
    let plan = cut::plan_unmoded(&two_layers(), &s).unwrap();
    let zones =
        eh3d_phoenix_laser::job::split_program(&plan.gcode, (0.0, 0.0), 25.0, 100.0).unwrap();
    assert_eq!(zones.len(), 2);
    assert_eq!(
        air_words(&zones[0].gcode),
        ["M8", "M9"],
        "{}",
        zones[0].gcode
    );
    assert!(air_words(&zones[1].gcode).is_empty(), "{}", zones[1].gcode);
    for z in &zones {
        verify_gcode(&z.gcode, s.machine.s_max, None).unwrap();
    }
}

#[test]
fn a_project_never_switches_the_air_word_of_the_machine_on() {
    let mine = Settings::default();
    let theirs = vconfig::parse(AIR).unwrap();
    let kept = eh3d_phoenix_laser::suitewin::keep_my_limits(&mine, theirs);
    assert_eq!(kept.machine.air_command, None);
}

const PROGRAM: &str = "G21\nG90\nM4 S0\n; layer a\nM8\nG0 X1 Y2 S0\nF600\nG1 X11 Y2 S500\nG1 X11 Y12\nS0\nM9\nM5\nM2\n";

#[test]
fn smoothie_and_marlin_get_their_own_power_and_the_laser_stays_off_on_rapid_moves() {
    let smoothie = Post::built_in("smoothie")
        .unwrap()
        .convert(PROGRAM, 1000, None)
        .unwrap();
    assert!(
        smoothie.contains("\nM8\nG0 X1 Y2 S0\nG1 X11 Y2 S0.5 F600\nG1 X11 Y12 S0.5\nM9\n"),
        "{smoothie}"
    );
    assert!(
        !smoothie.contains("M3") && !smoothie.contains("M4 "),
        "{smoothie}"
    );
    let marlin = Post::built_in("marlin")
        .unwrap()
        .convert(PROGRAM, 1000, None)
        .unwrap();
    assert!(marlin.contains("\nM3 I S0\n"), "{marlin}");
    // 127.5 is never rounded up
    assert!(marlin.contains("G1 X11 Y2 S127 F600\n"), "{marlin}");
    assert!(marlin.ends_with("M9\nM5\nM400\n"), "{marlin}");
    for text in [&smoothie, &marlin] {
        for line in text.lines().filter(|l| l.starts_with("G0")) {
            assert!(line.ends_with(" S0"), "{line}");
        }
        // the inline switch of Marlin has no number, and the reader of the suite does not take it
        let trace = interpret(&parse(&text.replace(" I ", " "), Dialect::Marlin));
        assert!(
            trace
                .diagnostics
                .iter()
                .all(|d| d.severity < Severity::Error),
            "{:?}",
            trace.diagnostics
        );
        assert_eq!(trace.segments.len(), 3, "{text}");
    }
}

#[test]
fn a_program_that_does_not_pass_the_check_is_not_written_again() {
    let post = Post::built_in("marlin").unwrap();
    for bad in [
        "G21\nM3 S100\nM5\nM2\n",
        "G21\nG90\nM4 S0\nF600\nG0 X1 Y1 S500\nM5\nM2\n",
        "G21\nG90\nM4 S0\nF600\nG1 X1 Y1 S2000\nM5\nM2\n",
    ] {
        assert!(post.convert(bad, 1000, None).is_err(), "{bad}");
    }
    // a burn that would be rounded to nothing is said, not written dark
    let faint = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X1 Y1 S1\nS0\nM5\nM2\n";
    assert!(post.convert(faint, 1000, None).is_err());
}

#[test]
fn a_description_of_your_own_cannot_turn_the_laser_on() {
    let ok = Post::from_text("# mine\nbase = marlin\nname = my board\npower_max = 100\ndecimals = 1\nstart = G21|G90|M3 I S0\nair_on = M7\n").unwrap();
    assert_eq!(
        (ok.name.as_str(), ok.power_max, ok.decimals),
        ("my board", 100.0, 1)
    );
    assert_eq!(ok.air_on, ["M7"]);
    for bad in [
        "start = M3 S100",
        "start = M3 I",
        "start = G1 X10 S0",
        "start = G0 Z5",
        "end = M106 S255",
        "air_on = M106 S255",
        "air_on = M3 S0",
        "name = a\u{7f}b",
        "power_max = 0",
        "decimals = 9",
        "base = ruida",
        "speed = 1",
    ] {
        assert!(Post::from_text(bad).is_err(), "{bad}");
    }
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "eh3d_phoenix_laser_out_{tag}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_command_writes_a_file_and_never_over_the_one_it_reads() {
    let dir = folder("post");
    let (input, output) = (dir.join("a.nc"), dir.join("b.gcode"));
    std::fs::write(&input, PROGRAM).unwrap();
    let run = |out: &PathBuf, post: &str| {
        Command::new(BIN)
            .arg("post")
            .arg(&input)
            .arg(out)
            .args(["--post", post])
            .output()
            .unwrap()
    };
    let done = run(&output, "marlin");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(std::fs::read_to_string(&output)
        .unwrap()
        .contains("M3 I S0"));
    assert!(!run(&input, "marlin").status.success());
    assert_eq!(std::fs::read_to_string(&input).unwrap(), PROGRAM);
    assert!(!run(&dir.join("c.gcode"), "ruida").status.success());
    assert!(!dir.join("c.gcode").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

fn sheet(rotate: Rotate) -> NestSettings {
    NestSettings {
        sheet_w_mm: 400.0,
        sheet_h_mm: 400.0,
        gap_mm: 2.0,
        margin_mm: 3.0,
        rotate,
    }
}

fn box_of(d: &Drawing, id: &str) -> (Pt, Pt) {
    bounds_of(
        d.shapes
            .iter()
            .filter(|s| s.id == id)
            .flat_map(|s| s.pts.iter().copied()),
    )
    .unwrap()
}

fn within(a: (Pt, Pt), b: (Pt, Pt), gap: f64) -> bool {
    a.0 .0 >= b.0 .0 + gap - 1e-6
        && a.0 .1 >= b.0 .1 + gap - 1e-6
        && a.1 .0 <= b.1 .0 - gap + 1e-6
        && a.1 .1 <= b.1 .1 - gap + 1e-6
}

fn plate() -> Vec<Shape> {
    vec![
        square("cut", "plate", 0.0, 0.0, 100.0, 100.0),
        square("cut", "hole", 20.0, 20.0, 60.0, 60.0),
    ]
}

#[test]
fn small_parts_go_into_an_empty_hole_and_travel_with_their_plate() {
    let mut shapes = plate();
    shapes.push(square("cut", "one", 200.0, 0.0, 20.0, 20.0));
    shapes.push(square("cut", "two", 240.0, 0.0, 20.0, 20.0));
    shapes.push(square("cut", "big", 300.0, 0.0, 70.0, 70.0));
    let d = drawing(shapes);
    let (filled, count) = nest::fill_holes(&d, &sheet(Rotate::None)).unwrap();
    assert_eq!(count, 2);
    let hole = box_of(&filled, "hole");
    for id in ["one", "two"] {
        assert!(within(box_of(&filled, id), hole, 2.0), "{id}");
    }
    let (a, b) = (box_of(&filled, "one"), box_of(&filled, "two"));
    assert!(a.1 .0 + 2.0 <= b.0 .0 + 1e-6 || a.1 .1 + 2.0 <= b.0 .1 + 1e-6);
    assert_eq!(box_of(&filled, "big"), box_of(&d, "big"));
    for by_shape in [false, true] {
        let laid = if by_shape {
            nest::nest_by_shape(&filled, &sheet(Rotate::None)).unwrap()
        } else {
            nest::nest(&filled, &sheet(Rotate::None)).unwrap()
        };
        assert_eq!(laid.parts, 2);
        for id in ["one", "two"] {
            assert!(within(
                box_of(&laid.drawing, id),
                box_of(&laid.drawing, "hole"),
                2.0
            ));
        }
    }
    // a second look moves nothing
    assert_eq!(
        nest::fill_holes(&filled, &sheet(Rotate::None)).unwrap().1,
        0
    );
}

#[test]
fn a_part_turns_to_fit_a_hole_when_quarter_turns_are_allowed() {
    let d = drawing(vec![
        square("cut", "plate", 0.0, 0.0, 100.0, 100.0),
        square("cut", "hole", 40.0, 10.0, 14.0, 60.0),
        square("cut", "bar", 200.0, 0.0, 40.0, 8.0),
    ]);
    assert_eq!(nest::fill_holes(&d, &sheet(Rotate::None)).unwrap().1, 0);
    let (filled, count) = nest::fill_holes(&d, &sheet(Rotate::Quarter)).unwrap();
    assert_eq!(count, 1);
    assert!(within(box_of(&filled, "bar"), box_of(&filled, "hole"), 2.0));
}

#[test]
fn a_shape_that_is_not_an_empty_hole_on_the_cut_layer_is_never_filled() {
    let small = square("cut", "one", 200.0, 0.0, 20.0, 20.0);
    // an engraved square is not a hole
    let engraved = drawing(vec![
        square("cut", "plate", 0.0, 0.0, 100.0, 100.0),
        square("mark", "logo", 20.0, 20.0, 60.0, 60.0),
        small.clone(),
    ]);
    // a hole with a line drawn across it is not empty
    let mut lined = plate();
    lined.push(Shape::new(
        "mark",
        None,
        vec![(10.0, 50.0), (90.0, 50.0)],
        false,
    ));
    lined.push(small.clone());
    for d in [engraved, drawing(lined)] {
        let (filled, count) = nest::fill_holes(&d, &sheet(Rotate::None)).unwrap();
        assert_eq!(count, 0);
        assert_eq!(box_of(&filled, "one"), box_of(&d, "one"));
    }
}

#[test]
fn a_round_hole_takes_a_part_the_gap_away_from_its_edge() {
    let round: Vec<Pt> = (0..90)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 90.0;
            (50.0 + 30.0 * a.cos(), 50.0 + 30.0 * a.sin())
        })
        .collect();
    let mut hole = Shape::new("cut", None, round, true);
    hole.id = "hole".to_string();
    let d = drawing(vec![
        square("cut", "plate", 0.0, 0.0, 100.0, 100.0),
        hole,
        square("cut", "one", 200.0, 0.0, 20.0, 20.0),
    ]);
    let (filled, count) = nest::fill_holes(&d, &sheet(Rotate::None)).unwrap();
    assert_eq!(count, 1);
    for s in filled.shapes.iter().filter(|s| s.id == "one") {
        for p in &s.pts {
            assert!((p.0 - 50.0).hypot(p.1 - 50.0) <= 28.0 + 0.05, "{p:?}");
        }
    }
}

#[test]
fn a_file_whose_name_reads_like_a_wrong_use_is_still_a_failure_of_the_work() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(["layers", "no such file that is needed.svg"])
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
}

#[test]
fn a_firmware_that_is_given_constant_power_is_said_to_burn_more_in_the_corners() {
    let marlin = Post::built_in("marlin").unwrap();
    assert!(marlin.burns_at_constant_power());
    let written = marlin.convert(PROGRAM, 1000, None).unwrap();
    // the first line says which firmware it was written for, the warning comes right after it
    let second = written.lines().nth(1).unwrap_or("");
    assert!(second.starts_with("; constant power (M3)"), "{written}");
    let smoothie = Post::built_in("smoothie").unwrap();
    assert!(!smoothie.burns_at_constant_power());
    assert!(!smoothie
        .convert(PROGRAM, 1000, None)
        .unwrap()
        .contains("constant power"));
}
