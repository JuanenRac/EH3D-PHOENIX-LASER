// =============================================================================
// EH3D-PHOENIX-LASER - tests/object_overrides.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings of a single object: an override of the power, the speed, the passes, the mode or the layer of an object of a drawing, named by its identity, is one more operation of the
//! program, and it can only make the object safer than its layer: a power over the layer's, a speed under the layer's, passes over the limit of the machine, an object the drawing does
//! not have and a file that is not written as it should be are refused with a stable code (or brought back to the limit, with a note that has the code, when the job says so). Every
//! drawing and every file here is written by hand, and the random ones use a fixed seed.

use eh3d_phoenix_laser::cut::{plan, verify_gcode};
use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::objects::{
    self, merge, parse, parse_spec, ObjectOverride, ObjectSettings, OnExcess, CODES,
    MAX_FILE_BYTES, MAX_OVERRIDES,
};
use eh3d_phoenix_laser::vconfig::{parse as parse_settings, LayerMode, Settings};
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

/// A square of 10 mm at `x`, with the handle given, on the layer `l`.
fn square_at(handle: &str, x: u32) -> String {
    let x2 = x + 10;
    format!("0\nLWPOLYLINE\n5\n{handle}\n8\nl\n90\n4\n70\n1\n10\n{x}\n20\n0\n10\n{x2}\n20\n0\n10\n{x2}\n20\n10\n10\n{x}\n20\n10\n")
}

fn dxf_text() -> String {
    format!(
        "0\nSECTION\n2\nENTITIES\n{}{}{}0\nENDSEC\n0\nEOF\n",
        square_at("A1", 0),
        square_at("B2", 20),
        square_at("C3", 40)
    )
}

fn drawing() -> Drawing {
    read_dxf(dxf_text().as_bytes(), &ReadOptions::default()).unwrap()
}

const BASE: &str = "[layer l]\nmode = cut\npower = 40\nspeed = 300\n[layer m]\nmode = cut\npower = 10\nspeed = 300\n";

fn settings(machine: &str, overrides: &str) -> Settings {
    let mut s = parse_settings(&format!("{machine}{BASE}")).unwrap_or_else(|e| panic!("{e}"));
    s.objects = parse(overrides).unwrap_or_else(|e| panic!("{e}"));
    s.validate().unwrap_or_else(|e| panic!("{e}"));
    s
}

/// The program cut at the comment that opens each operation: the whole comment and the lines under it.
fn sections(g: &str) -> Vec<(String, Vec<&str>)> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for line in g.lines() {
        if let Some(rest) = line.strip_prefix("; layer ") {
            out.push((rest.to_string(), Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line);
        }
    }
    out
}

fn words_of(lines: &[&str], letter: char) -> Vec<f64> {
    lines
        .iter()
        .flat_map(|l| l.split_whitespace())
        .filter_map(|w| w.strip_prefix(letter))
        .filter_map(|v| v.parse::<f64>().ok())
        .collect()
}

#[test]
fn an_override_that_lowers_the_power_is_one_more_operation_after_its_layer() {
    let s = settings("", "[object hB2]\npower = 20\n");
    let p = plan(&drawing(), &s).unwrap();
    let sec = sections(&p.gcode);
    assert_eq!(sec.len(), 2, "{}", p.gcode);
    assert!(sec[0].0.starts_with("l: cut, 40 %"), "{}", sec[0].0);
    assert!(sec[1].0.starts_with("l/@hB2: cut, 20 %"), "{}", sec[1].0);
    // the two squares of the layer burn at S400 and the one of the object at S200
    let first = words_of(&sec[0].1, 'S');
    assert!(
        first.contains(&400.0) && !first.contains(&200.0),
        "{first:?}"
    );
    let second = words_of(&sec[1].1, 'S');
    assert!(
        second.contains(&200.0) && !second.contains(&400.0),
        "{second:?}"
    );
    // the same work as without the override: the object is burnt once, not twice
    let plain = plan(&drawing(), &settings("", "")).unwrap();
    assert_eq!(plain.stats.contours, p.stats.contours);
    assert!(verify_gcode(&p.gcode, 1000, None).is_ok());
}

#[test]
fn a_job_without_overrides_is_worked_as_it_always_was() {
    let s = settings("", "");
    let p = plan(&drawing(), &s).unwrap();
    let sec = sections(&p.gcode);
    assert_eq!(sec.len(), 1);
    assert!(sec[0].0.starts_with("l: cut, 40 %"));
    assert_eq!(p, plan(&drawing(), &s).unwrap());
}

#[test]
fn an_override_of_the_layer_alone_works_the_object_with_that_layer() {
    let s = settings("", "[object hB2]\nlayer = M\n");
    let p = plan(&drawing(), &s).unwrap();
    let sec = sections(&p.gcode);
    let names: Vec<&str> = sec.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0].starts_with("l: cut, 40 %"), "{names:?}");
    assert!(names[1].starts_with("m: cut, 10 %"), "{names:?}");
    assert!(words_of(&sec[1].1, 'S').contains(&100.0));
    // a layer that the job does not have is refused
    let s = settings("", "[object hB2]\nlayer = nowhere\n");
    let e = plan(&drawing(), &s).unwrap_err();
    assert!(e.contains(objects::CODE_UNKNOWN_LAYER), "{e}");
}

#[test]
fn an_override_that_raises_the_power_is_refused_or_brought_back_with_its_code() {
    let file = "[object hB2]\npower = 60\n";
    let e = plan(&drawing(), &settings("", file)).unwrap_err();
    assert!(e.starts_with(objects::CODE_POWER_ABOVE_LAYER), "{e}");
    assert!(e.contains("hB2") && e.contains("40"), "{e}");
    let clamped = settings("", &format!("[objects]\non_excess = clamp\n{file}"));
    let p = plan(&drawing(), &clamped).unwrap();
    assert!(
        p.warnings
            .iter()
            .any(|w| w.starts_with(objects::CODE_POWER_ABOVE_LAYER)),
        "{:?}",
        p.warnings
    );
    // nothing burns above the power of the layer
    assert!(words_of(&p.gcode.lines().collect::<Vec<_>>(), 'S')
        .iter()
        .all(|s| *s <= 400.0));
    // exactly the power of the layer is allowed
    let same = settings("", "[object hB2]\npower = 40\n");
    assert!(plan(&drawing(), &same).is_ok());
}

#[test]
fn the_speed_cannot_go_under_the_layers_or_over_the_machines() {
    let machine = "[machine]\nmax_speed_mm_min = 1500\n";
    let slow = settings(machine, "[object hB2]\nspeed = 200\n");
    let e = plan(&drawing(), &slow).unwrap_err();
    assert!(e.starts_with(objects::CODE_SPEED_BELOW_LAYER), "{e}");
    let fast = settings(machine, "[object hB2]\nspeed = 2000\n");
    let e = plan(&drawing(), &fast).unwrap_err();
    assert!(e.starts_with(objects::CODE_SPEED_OVER_LIMIT), "{e}");
    let ok = settings(machine, "[object hB2]\nspeed = 900\n");
    let p = plan(&drawing(), &ok).unwrap();
    let sec = sections(&p.gcode);
    assert!(words_of(&sec[1].1, 'F').iter().all(|f| *f == 900.0));
    // brought back: the speed of the layer for the one under it and the limit for the one over it
    let c = |v: &str| {
        let s = settings(
            machine,
            &format!("[objects]\non_excess = clamp\n[object hB2]\nspeed = {v}\n"),
        );
        let p = plan(&drawing(), &s).unwrap();
        let sec = sections(&p.gcode);
        let f = words_of(&sec[1].1, 'F');
        assert!(!p.warnings.is_empty());
        f
    };
    assert!(c("200").iter().all(|f| *f == 300.0));
    assert!(c("2000").iter().all(|f| *f == 1500.0));
}

#[test]
fn the_passes_can_go_up_within_the_limit_and_not_over_it() {
    let machine = "[machine]\nmax_passes = 3\n";
    let ok = settings(machine, "[object hB2]\npasses = 3\npower = 20\n");
    let p = plan(&drawing(), &ok).unwrap();
    assert!(p
        .gcode
        .contains("l/@hB2: cut, 20 %, 300 mm/min, 3 pass(es)"));
    let e = plan(&drawing(), &settings(machine, "[object hB2]\npasses = 4\n")).unwrap_err();
    assert!(e.starts_with(objects::CODE_PASSES_OVER_LIMIT), "{e}");
    let clamped = settings(
        machine,
        "[objects]\non_excess = clamp\n[object hB2]\npasses = 9\n",
    );
    let p = plan(&drawing(), &clamped).unwrap();
    assert!(p.gcode.contains("3 pass(es)"));
    assert!(p
        .warnings
        .iter()
        .any(|w| w.starts_with(objects::CODE_PASSES_OVER_LIMIT)));
}

#[test]
fn the_mode_of_an_object_may_leave_it_out_or_engrave_it() {
    let skip = settings("", "[object hB2]\nmode = skip\n");
    let p = plan(&drawing(), &skip).unwrap();
    let plain = plan(&drawing(), &settings("", "")).unwrap();
    assert_eq!(sections(&p.gcode).len(), 1);
    assert!(p.stats.cut_mm < plain.stats.cut_mm);
    let engrave = settings("", "[object hB2]\nmode = engrave\npower = 15\n");
    let p = plan(&drawing(), &engrave).unwrap();
    assert!(p.gcode.contains("l/@hB2: engrave, 15 %"), "{}", p.gcode);
    assert!(verify_gcode(&p.gcode, 1000, None).is_ok());
}

#[test]
fn an_object_the_drawing_does_not_have_is_an_error_and_so_is_a_shape_without_identity() {
    let s = settings("", "[object nothing]\npower = 5\n");
    let e = plan(&drawing(), &s).unwrap_err();
    assert!(e.starts_with(objects::CODE_UNKNOWN_ID), "{e}");
    assert!(e.contains("nothing"));
    // a drawing that no file gave identities to cannot be reached by an override
    let mut d = drawing();
    for sh in &mut d.shapes {
        sh.id.clear();
    }
    let s = settings("", "[object hB2]\npower = 5\n");
    let e = plan(&d, &s).unwrap_err();
    assert!(e.starts_with(objects::CODE_UNKNOWN_ID), "{e}");
}

#[test]
fn a_malformed_file_of_objects_is_refused_with_the_code_of_what_is_wrong() {
    let long = format!("[object a]\npower = {}1\n", "0".repeat(600));
    let cases: Vec<(String, &str)> = vec![
        ("power = 5\n".into(), objects::CODE_SYNTAX),
        ("[object]\npower = 5\n".into(), objects::CODE_SYNTAX),
        ("[object a\npower = 5\n".into(), objects::CODE_SYNTAX),
        ("[weird]\n".into(), objects::CODE_SYNTAX),
        ("[object a]\npower\n".into(), objects::CODE_SYNTAX),
        (long, objects::CODE_SYNTAX),
        ("[object a b]\npower = 5\n".into(), objects::CODE_BAD_ID),
        ("[object a=b]\npower = 5\n".into(), objects::CODE_BAD_ID),
        ("[object a]\npower = abc\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\npower = NaN\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\npower = 0\n".into(), objects::CODE_BAD_VALUE),
        (
            "[object a]\npower = 100.5\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        ("[object a]\nspeed = 0.5\n".into(), objects::CODE_BAD_VALUE),
        (
            "[object a]\nspeed = 30001\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        ("[object a]\npasses = 1.5\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\npasses = 0\n".into(), objects::CODE_BAD_VALUE),
        (
            "[object a]\npasses = 1001\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        ("[object a]\nmode = fast\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\nlayer =\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\nlayer = a,b\n".into(), objects::CODE_BAD_VALUE),
        ("[object a]\nsize = 3\n".into(), objects::CODE_BAD_KEY),
        (
            "[object a]\npower = 1\npower = 2\n".into(),
            objects::CODE_BAD_KEY,
        ),
        (
            "[object a]\npower = 1\n[object a]\npower = 2\n".into(),
            objects::CODE_DUPLICATE,
        ),
        ("[object a]\n".into(), objects::CODE_EMPTY),
        (
            "[object a]\n[object b]\npower = 1\n".into(),
            objects::CODE_EMPTY,
        ),
        (
            "[objects]\non_excess = maybe\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        (
            "[objects]\nmax_overrides = 0\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        (
            "[objects]\nmax_overrides = 1001\n".into(),
            objects::CODE_BAD_VALUE,
        ),
        ("[objects]\nfoo = 1\n".into(), objects::CODE_BAD_KEY),
        (
            "[objects]\nmax_overrides = 1\n[object a]\npower = 1\n[object b]\npower = 1\n".into(),
            objects::CODE_TOO_MANY,
        ),
    ];
    for (text, code) in cases {
        let e = parse(&text).expect_err(&text);
        assert!(e.contains(code), "{text:?} gave {e}");
    }
    // what is right
    let ok = parse("# a note\n; another\n[objects]\non_excess = clamp\nmax_overrides = 5\n[object a.b]\npower = 20.5\nspeed = 900\npasses = 2\nmode = engrave\nlayer = Red\n").unwrap();
    assert_eq!(ok.on_excess, OnExcess::Clamp);
    assert_eq!(ok.max_overrides, 5);
    let o = &ok.overrides[0];
    assert_eq!(o.id, "a.b");
    assert_eq!(
        (o.power_percent, o.speed_mm_min, o.passes, o.mode),
        (Some(20.5), Some(900.0), Some(2), Some(LayerMode::Engrave))
    );
    assert_eq!(o.layer.as_deref(), Some("red"));
    // an empty file is no overrides, and the identity is read as written
    assert!(parse("").unwrap().overrides.is_empty());
    let caps = parse("[object Abc]\npower = 1\n").unwrap();
    assert_eq!(caps.overrides[0].id, "Abc");
}

#[test]
fn an_override_on_the_command_line_is_written_id_equals_key_colon_value() {
    let o = parse_spec("logo=power:20,passes:2,mode:Engrave,layer:Red").unwrap();
    assert_eq!(o.id, "logo");
    assert_eq!(o.power_percent, Some(20.0));
    assert_eq!(o.passes, Some(2));
    assert_eq!(o.mode, Some(LayerMode::Engrave));
    assert_eq!(o.layer.as_deref(), Some("red"));
    for (bad, code) in [
        ("logo", objects::CODE_SYNTAX),
        ("logo=power", objects::CODE_SYNTAX),
        ("logo=", objects::CODE_SYNTAX),
        ("a b=power:1", objects::CODE_BAD_ID),
        ("=power:1", objects::CODE_BAD_ID),
        ("x=power:1,power:2", objects::CODE_BAD_KEY),
        ("x=colour:red", objects::CODE_BAD_KEY),
        ("x=power:200", objects::CODE_BAD_VALUE),
    ] {
        let e = parse_spec(bad).unwrap_err();
        assert!(e.starts_with(code), "{bad}: {e}");
    }
}

#[test]
fn the_number_of_overrides_and_the_size_of_the_file_are_limited() {
    let mut set = ObjectSettings::default();
    for i in 0..MAX_OVERRIDES {
        set.add(ObjectOverride {
            id: format!("o{i}"),
            power_percent: Some(1.0),
            ..ObjectOverride::default()
        })
        .unwrap();
    }
    let e = set
        .add(ObjectOverride {
            id: "one-more".into(),
            power_percent: Some(1.0),
            ..ObjectOverride::default()
        })
        .unwrap_err();
    assert!(e.starts_with(objects::CODE_TOO_MANY), "{e}");
    // a file may lower the most, and two sets may be merged only without the same object twice
    let mut a = parse("[objects]\nmax_overrides = 2\n[object a]\npower = 1\n").unwrap();
    let b = parse("[object b]\npower = 2\n[object c]\npower = 3\n").unwrap();
    let e = merge(&mut a, b).unwrap_err();
    assert!(e.contains(objects::CODE_TOO_MANY), "{e}");
    let mut a = parse("[object a]\npower = 1\n").unwrap();
    let e = merge(&mut a, parse("[object a]\npower = 2\n").unwrap()).unwrap_err();
    assert!(e.contains(objects::CODE_DUPLICATE), "{e}");
    // too many lines
    let many = "# note\n".repeat(20_001);
    assert!(parse(&many).unwrap_err().contains(objects::CODE_TOO_LARGE));
    // the settings refuse a set that is over its own limit
    let mut s = Settings::default();
    s.objects.max_overrides = 0;
    assert!(s.validate().unwrap_err().contains(objects::CODE_TOO_MANY));
    assert_eq!(CODES.len(), 15);
    assert!(CODES.iter().all(|c| c.starts_with("PHOENIX-LASER-OBJ-")));
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "eh3d-laser-objects-overrides-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.0.join(name);
        fs::write(&p, bytes).unwrap();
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

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(BIN)
        .args(args)
        .output()
        .expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_file_of_objects_is_read_from_disk_within_its_limits() {
    let dir = Scratch::new("load");
    let ok = dir.write("ok.txt", b"[object a]\npower = 5\n");
    assert_eq!(
        objects::load(std::path::Path::new(&ok))
            .unwrap()
            .overrides
            .len(),
        1
    );
    let big = dir.write("big.txt", &vec![b'#'; MAX_FILE_BYTES as usize + 1]);
    let e = objects::load(std::path::Path::new(&big)).unwrap_err();
    assert!(e.contains(objects::CODE_TOO_LARGE), "{e}");
    let utf16 = dir.write("u16.txt", &[0xFF, 0xFE, b'[', 0]);
    let e = objects::load(std::path::Path::new(&utf16)).unwrap_err();
    assert!(e.contains("PHOENIX-LASER-TEXT-UTF16"), "{e}");
    assert!(objects::load(std::path::Path::new(&dir.path("missing.txt"))).is_err());
}

#[test]
fn the_command_line_takes_overrides_and_still_refuses_what_the_layer_does_not_allow() {
    let dir = Scratch::new("cli");
    let drawing = dir.write("d.dxf", dxf_text().as_bytes());
    let out = dir.path("out.nc");
    let (ok, _, e) = run(&[
        "cut",
        &drawing,
        &out,
        "--power",
        "40",
        "--object",
        "hB2=power:20",
    ]);
    assert!(ok, "{e}");
    let program = fs::read_to_string(&out).unwrap();
    assert!(program.contains("l/@hB2: cut, 20 %"), "{program}");
    // more than the layer: an error with the code, and nothing written
    let out2 = dir.path("out2.nc");
    let (ok, _, e) = run(&[
        "cut",
        &drawing,
        &out2,
        "--power",
        "40",
        "--object",
        "hB2=power:60",
    ]);
    assert!(!ok);
    assert!(e.contains(objects::CODE_POWER_ABOVE_LAYER), "{e}");
    assert!(!std::path::Path::new(&out2).exists());
    // brought back with a note
    let (ok, _, e) = run(&[
        "cut",
        &drawing,
        &out2,
        "--power",
        "40",
        "--object",
        "hB2=power:60",
        "--object-excess",
        "clamp",
    ]);
    assert!(ok, "{e}");
    assert!(e.contains(objects::CODE_POWER_ABOVE_LAYER), "{e}");
    // an object the drawing does not have
    let (ok, _, e) = run(&["cut", &drawing, &out2, "--object", "nope=power:5"]);
    assert!(!ok);
    assert!(e.contains(objects::CODE_UNKNOWN_ID), "{e}");
    // a file of objects, and the same object in the file and on the line
    let file = dir.write("objects.txt", b"[object hC3]\nmode = skip\n");
    let out3 = dir.path("out3.nc");
    let (ok, _, e) = run(&["cut", &drawing, &out3, "--objects", &file]);
    assert!(ok, "{e}");
    let (ok, _, e) = run(&[
        "cut",
        &drawing,
        &out3,
        "--objects",
        &file,
        "--object",
        "hC3=power:5",
    ]);
    assert!(!ok);
    assert!(e.contains(objects::CODE_DUPLICATE), "{e}");
    // a damaged file
    let bad = dir.write("bad.txt", b"[object hC3]\npower = lots\n");
    let (ok, _, e) = run(&["cut", &drawing, &out3, "--objects", &bad]);
    assert!(!ok);
    assert!(e.contains(objects::CODE_BAD_VALUE), "{e}");
    let (ok, _, e) = run(&["cut", &drawing, &out3, "--object-excess", "maybe"]);
    assert!(!ok, "{e}");
}

/// A small generator with a fixed seed.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

#[test]
fn random_overrides_never_burn_above_the_layer_or_slower_than_it() {
    let mut rng = Lcg(0xC0FFEE);
    let machine = "[machine]\nmax_speed_mm_min = 1500\nmax_passes = 5\n";
    let ids = ["hA1", "hB2", "hC3"];
    for round in 0..120 {
        let clamp = rng.below(2) == 0;
        let mut text = format!(
            "[objects]\non_excess = {}\n",
            if clamp { "clamp" } else { "reject" }
        );
        let mut allowed = true;
        for id in ids {
            if rng.below(3) == 0 {
                continue;
            }
            text.push_str(&format!("[object {id}]\n"));
            let power = 1 + rng.below(100);
            let speed = 100 + rng.below(2_000);
            let passes = 1 + rng.below(8);
            text.push_str(&format!(
                "power = {power}\nspeed = {speed}\npasses = {passes}\n"
            ));
            allowed &= power <= 40 && (300..=1500).contains(&speed) && passes <= 5;
        }
        let mut s = parse_settings(&format!("{machine}{BASE}")).unwrap();
        s.objects = parse(&text).unwrap();
        s.validate().unwrap();
        let result = plan(&drawing(), &s);
        if clamp || allowed {
            let p = result.unwrap_or_else(|e| panic!("round {round}: {e}\n{text}"));
            // nothing burns above 40 % (S400) nor with a feed under 300 or over 1500
            let lines: Vec<&str> = p.gcode.lines().collect();
            assert!(
                words_of(&lines, 'S').iter().all(|v| *v <= 400.0),
                "round {round}"
            );
            assert!(
                words_of(&lines, 'F')
                    .iter()
                    .all(|v| (300.0..=1500.0).contains(v)),
                "round {round}"
            );
            assert!(verify_gcode(&p.gcode, 1000, None).is_ok(), "round {round}");
            assert_eq!(p, plan(&drawing(), &s).unwrap(), "round {round}");
        } else {
            let e = result.expect_err(&text);
            assert!(CODES.iter().any(|c| e.starts_with(c)), "round {round}: {e}");
        }
    }
}
