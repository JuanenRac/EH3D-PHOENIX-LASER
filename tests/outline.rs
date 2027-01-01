// =============================================================================
// EH3D-PHOENIX-LASER - tests/outline.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `outline`: one line round the closed shapes of a drawing, on drawings written here by hand.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// A folder of its own for each test, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-outline-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, name: &str, text: &str) -> String {
        let p = self.0.join(name);
        fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(BIN)
        .args(args)
        .output()
        .expect("the program starts");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A closed square as a light polyline of a DXF, on the layer `layer`.
fn square(layer: &str, x: f64, y: f64, side: f64) -> String {
    let (x2, y2) = (x + side, y + side);
    format!(
        "0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{x2}\n20\n{y}\n10\n{x2}\n20\n{y2}\n10\n{x}\n20\n{y2}\n"
    )
}

fn dxf(entities: &[String]) -> String {
    format!(
        "0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n",
        entities.concat()
    )
}

#[test]
fn the_line_round_two_squares_that_overlap_is_one_and_goes_with_the_drawing() {
    let s = Scratch::new("overlap");
    let input = s.write(
        "two.dxf",
        &dxf(&[square("l", 0.0, 0.0, 10.0), square("l", 5.0, 5.0, 10.0)]),
    );
    let out = s.path("with.dxf");
    let (code, stdout, stderr) = run(&["outline", &input, &out, "--offset", "0"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("2 shape(s) joined into 1 outline(s), 0 mm out"),
        "{stdout}"
    );
    let (code, listing, _) = run(&["layers", &out]);
    assert_eq!(code, Some(0));
    assert!(
        listing.contains("outline: 1 shapes (1 closed), 60.0 mm"),
        "{listing}"
    );
    assert!(
        listing.contains("l: 2 shapes (2 closed), 80.0 mm"),
        "{listing}"
    );
    // alone, in a layer with the name that was asked for
    let alone = s.path("alone.svg");
    let (code, _, stderr) = run(&[
        "outline",
        &input,
        &alone,
        "--offset",
        "0",
        "--outline-only",
        "--name",
        "cutline",
    ]);
    assert_eq!(code, Some(0), "{stderr}");
    let svg = fs::read_to_string(&alone).unwrap();
    assert!(
        svg.contains("cutline") && !svg.contains("inkscape:label=\"l\""),
        "{svg}"
    );
}

#[test]
fn the_offset_decides_whether_two_shapes_have_one_line_or_two() {
    let s = Scratch::new("gap");
    let input = s.write(
        "gap.dxf",
        &dxf(&[square("l", 0.0, 0.0, 10.0), square("l", 12.0, 0.0, 10.0)]),
    );
    let out = s.path("o.dxf");
    let (code, stdout, stderr) = run(&["outline", &input, &out, "--offset", "1.5"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("joined into 1 outline(s)"), "{stdout}");
    let (code, stdout, stderr) = run(&["outline", &input, &out, "--offset", "0.5", "--replace"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("joined into 2 outline(s)"), "{stdout}");
}

#[test]
fn only_the_layer_that_was_asked_for_is_joined() {
    let s = Scratch::new("layer");
    let input = s.write(
        "two.dxf",
        &dxf(&[
            square("logo", 0.0, 0.0, 10.0),
            square("ring", 5.0, 5.0, 10.0),
            square("other", 40.0, 0.0, 10.0),
        ]),
    );
    let out = s.path("o.dxf");
    let (code, stdout, stderr) =
        run(&["outline", &input, &out, "--offset", "0", "--layer", "LOGO"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("1 shape(s) joined into 1 outline(s)"),
        "{stdout}"
    );
    let (code, _, err) = run(&[
        "outline", &input, &out, "--offset", "0", "--layer", "nothing",
    ]);
    assert_eq!(code, Some(1));
    assert!(err.contains("has no closed shape"), "{err}");
}

#[test]
fn what_the_command_cannot_do_is_refused_and_the_files_stay_as_they_were() {
    let s = Scratch::new("refuse");
    let text = dxf(&[square("l", 0.0, 0.0, 10.0)]);
    let input = s.write("sq.dxf", &text);
    let out = s.path("o.dxf");
    let (code, _, err) = run(&["outline", &input, &out]);
    assert_eq!(code, Some(2));
    assert!(err.contains("needs --offset"), "{err}");
    let (code, _, err) = run(&["outline", &input, &input, "--offset", "1"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("never written over"), "{err}");
    assert_eq!(fs::read_to_string(&input).unwrap(), text);
    let (code, _, err) = run(&["outline", &input, &s.path("o.nc"), "--offset", "1"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("must end in .svg or .dxf"), "{err}");
    let (code, _, err) = run(&["outline", &input, &out, "--offset", "-1"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("from 0 up"), "{err}");
    let (code, _, err) = run(&["outline", &input, &out, "--offset", "1", "--name", ""]);
    assert_eq!(code, Some(1));
    assert!(err.contains("--name"), "{err}");
    let (code, _, err) = run(&["outline", &input, &out, "--offset", "1", "extra"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("unexpected argument"), "{err}");
    // a drawing with open lines only has nothing to go round
    let open = s.write(
        "open.dxf",
        "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nl\n90\n2\n70\n0\n10\n0\n20\n0\n10\n10\n20\n0\n0\nENDSEC\n0\nEOF\n",
    );
    let (code, _, err) = run(&["outline", &open, &out, "--offset", "1"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("no closed shape"), "{err}");
    assert!(!PathBuf::from(&out).exists());
}
