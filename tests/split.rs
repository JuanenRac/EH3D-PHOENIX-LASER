// =============================================================================
// EH3D-PHOENIX-LASER - tests/split.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `split`: a drawing worked into the programs of a grid of zones, on a drawing written here by hand.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// A rectangle of 40 x 20 mm as a light polyline of a DXF.
const RECTANGLE_DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nl\n90\n4\n70\n1\n10\n0\n20\n0\n10\n40\n20\n0\n10\n40\n20\n20\n10\n0\n20\n20\n0\nENDSEC\n0\nEOF\n";

/// A folder of its own for each test, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-split-{}-{tag}", std::process::id()));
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

#[test]
fn a_rectangle_is_split_in_two_programs_that_pass_the_check_and_burn_all_its_edge() {
    let s = Scratch::new("two");
    let input = s.write("rect.dxf", RECTANGLE_DXF);
    let out = s.path("job.nc");
    let (code, stdout, stderr) = run(&["split", &input, &out, "--zone", "25,25"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("2 zone(s) of 25 x 25 mm") && stdout.contains("70 mm burnt"),
        "{stdout}"
    );
    assert!(stdout.contains("50 mm burnt"), "{stdout}");
    for (zone, col) in [("job-r1c1.nc", 1), ("job-r1c2.nc", 2)] {
        let path = s.path(zone);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{zone}: {e}"));
        let tools = format!("; tools: laser, S 0-1000, vector layers, zone r1c{col}");
        assert!(
            text.starts_with("; generator: phoenix-laser ") && text.contains(&tools),
            "{text}"
        );
        // each program passes the check of the program like any other
        let (code, _, stderr) = run(&["verify", &path]);
        assert_eq!(code, Some(0), "{zone}: {stderr}");
    }
    assert!(!PathBuf::from(s.path("job.nc")).exists());
}

#[test]
fn a_dry_run_lists_the_zones_and_writes_nothing() {
    let s = Scratch::new("dry");
    let input = s.write("rect.dxf", RECTANGLE_DXF);
    let (code, stdout, stderr) = run(&["split", &input, "--zone", "25,25", "--dry-run"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("zone r1c1: x 0.0 to 25.0 mm") && stdout.contains("nothing written"),
        "{stdout}"
    );
    assert!(!PathBuf::from(s.path("job-r1c1.nc")).exists());
}

#[test]
fn what_cannot_be_split_is_refused_and_nothing_is_written() {
    let s = Scratch::new("refuse");
    let input = s.write("rect.dxf", RECTANGLE_DXF);
    let out = s.path("job.nc");
    let (code, _, err) = run(&["split", &input, &out]);
    assert_eq!(code, Some(1));
    assert!(err.contains("needs --zone"), "{err}");
    let (code, _, err) = run(&["split", &input, &out, "--zone", "25"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("--zone needs W,H"), "{err}");
    let (code, _, err) = run(&["split", &input, &out, "--zone", "50,50"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("nothing to split"), "{err}");
    let (code, _, err) = run(&["split", &input, &out, "--zone", "0.5,5"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("must be from"), "{err}");
    let (code, _, err) = run(&["split", &input, &out, "--zone", "1,1"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("more than 400"), "{err}");
    let (code, _, err) = run(&["split", &input, "--zone", "25,25"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("an output file"), "{err}");
    let (code, _, err) = run(&["split", &input, &out, "--zone", "25,25", "--nope"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("unknown option"), "{err}");
    assert!(!PathBuf::from(s.path("job-r1c1.nc")).exists());
    // a zone that would be written over the drawing it is made from
    let same = s.write("a-r1c1.dxf", RECTANGLE_DXF);
    let (code, _, err) = run(&["split", &same, &s.path("a.dxf"), "--zone", "25,25"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("written over a file it is made from"), "{err}");
    assert_eq!(fs::read_to_string(&same).unwrap(), RECTANGLE_DXF);
}
