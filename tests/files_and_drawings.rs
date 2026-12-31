// =============================================================================
// EH3D-PHOENIX-LASER - tests/files_and_drawings.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What must not be lost or read wrong: a file that is there is not written over at once, a drawing is read and laid out as it is drawn, and the commands keep to what they are
//! allowed to read and say when something failed.

use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::nest::{nest, NestSettings, Rotate};
use eh3d_phoenix_laser::suitewin::Step;
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::vector::ReadOptions;
use eh3d_phoenix_laser::window::{write_atomic, Mode, Window};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-files-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env("PHOENIX_LASER_SERVER_TOKEN", "operator-token-0001")
        .output()
        .expect("the program starts")
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn entities(body: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n")
}

const PICTURE: &str = "P2\n2 2\n255\n0 255 255 0\n";

#[test]
fn a_program_is_not_written_over_a_file_that_is_there_until_it_is_asked_again() {
    let s = Scratch::new("export");
    let out = s.write("grid.nc", "; touched up by hand\n");
    let mut w = Window::new(Lang::En);
    w.set_mode(Mode::Calibrate);
    assert!(!w.export(&out), "{:?}", w.status);
    assert_eq!(fs::read_to_string(&out).unwrap(), "; touched up by hand\n");
    assert!(w.export(&out), "{:?}", w.status);
    assert!(fs::read_to_string(&out).unwrap().contains("M2\n"));
    // and it is asked again the next time
    assert!(!w.export(&out), "{:?}", w.status);
}

#[test]
fn a_file_of_objects_that_is_there_is_not_written_over_at_once() {
    let s = Scratch::new("objects");
    let out = s.write("objects.cfg", "# mine\n");
    let mut w = Window::new(Lang::En);
    assert!(!w.save_objects(&out), "{:?}", w.status);
    assert_eq!(fs::read_to_string(&out).unwrap(), "# mine\n");
    assert!(w.save_objects(&out), "{:?}", w.status);
}

#[test]
fn writing_a_file_leaves_a_neighbour_with_the_name_of_a_temporary_file_alone() {
    let s = Scratch::new("temporary");
    let out = s.0.join("settings.cfg");
    let neighbour = s.write("settings.cfg.tmp", "mine");
    write_atomic(&out, "new").unwrap();
    assert_eq!(fs::read_to_string(&out).unwrap(), "new");
    assert_eq!(fs::read_to_string(&neighbour).unwrap(), "mine");
}

#[test]
fn saving_a_project_says_that_the_picture_is_not_in_it() {
    let s = Scratch::new("project");
    let picture = s.write("pic.pgm", PICTURE);
    let mut w = Window::new(Lang::En);
    assert!(w.open_image(&picture), "{:?}", w.status);
    assert!(w.compute(), "{:?}", w.status);
    let done = w.suite_save_as(&s.0.join("job.eh3d"));
    assert_eq!(done, Step::Done, "{:?}", w.status);
    assert!(
        w.warnings
            .iter()
            .any(|x| x.contains("picture is not in the project")),
        "{:?}",
        w.warnings
    );
}

#[test]
fn a_spline_with_control_points_and_fit_points_is_cut_along_its_curve() {
    // the parabola of the control points (0,0) (5,10) (10,0), given with its two ends as fit points too
    let text = entities("0\nSPLINE\n8\n0\n70\n8\n71\n2\n72\n6\n73\n3\n74\n2\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n5\n20\n10\n10\n10\n20\n0\n11\n0\n21\n0\n11\n10\n21\n0\n");
    let d = read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap();
    let top = d.shapes[0].pts.iter().fold(0.0_f64, |a, p| a.max(p.1));
    assert!((top - 5.0).abs() < 0.05, "{top}");
}

#[test]
fn a_spline_with_only_fit_points_is_drawn_as_a_curve_and_says_so() {
    let text = entities(
        "0\nSPLINE\n8\n0\n70\n0\n71\n3\n74\n3\n11\n0\n21\n0\n11\n5\n21\n5\n11\n10\n21\n0\n",
    );
    let d = read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(d.shapes[0].pts.len() > 3, "{:?}", d.shapes[0].pts);
    assert!(
        d.warnings.iter().any(|x| x.contains("fit points")),
        "{:?}",
        d.warnings
    );
}

#[test]
fn a_part_drawn_with_loose_lines_is_laid_out_as_one_part() {
    let line = |a: (u32, u32), b: (u32, u32)| {
        format!(
            "0\nLINE\n8\ncut\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n",
            a.0, a.1, b.0, b.1
        )
    };
    let body = [
        line((0, 0), (20, 0)),
        line((20, 20), (0, 20)),
        line((20, 0), (20, 20)),
        line((0, 20), (0, 0)),
    ]
    .concat();
    let d = read_dxf(entities(&body).as_bytes(), &ReadOptions::default()).unwrap();
    let sheet = NestSettings {
        sheet_w_mm: 100.0,
        sheet_h_mm: 100.0,
        gap_mm: 2.0,
        margin_mm: 3.0,
        rotate: Rotate::None,
    };
    let made = nest(&d, &sheet).unwrap();
    assert_eq!(made.parts, 1);
}

#[test]
fn a_drawing_with_a_view_box_and_no_size_says_what_size_it_is_read_as() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 283.46 283.46\"><path d=\"M0 0 L283.46 0\" stroke=\"#f00\"/></svg>";
    let d = read_svg(svg.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(
        d.warnings.iter().any(|x| x.contains("75.0 x 75.0 mm")),
        "{:?}",
        d.warnings
    );
}

#[test]
fn a_material_test_outside_the_allowed_folders_is_not_read() {
    let s = Scratch::new("allowed");
    let inside = s.0.join("inside");
    fs::create_dir_all(&inside).unwrap();
    let test = s.write("test.json", "{\"material\":\"birch\"}");
    let config = inside.join("laser.cfg");
    fs::write(
        &config,
        format!(
            "[paths]\nallowed = {}\n[server]\nserver_address = 127.0.0.1:1\nserver_machine = laser-1\nserver_token_keychain = off\n",
            inside.to_string_lossy()
        ),
    )
    .unwrap();
    let out = run(&[
        "server",
        "material-test-add",
        &test.to_string_lossy(),
        "--config",
        &config.to_string_lossy(),
    ]);
    assert!(!out.status.success());
    assert!(said(&out).contains("[paths] allowed"), "{}", said(&out));
}

#[test]
fn the_listing_of_the_controller_is_never_written_over_the_settings_file() {
    let s = Scratch::new("listing");
    let config = s.write("laser.cfg", "[machine]\nmax_power_percent = 80\n");
    let name = config.to_string_lossy().into_owned();
    let out = run(&[
        "grbl",
        "read",
        "--simulator",
        "--config",
        &name,
        "--save",
        &name,
    ]);
    assert!(!out.status.success(), "{}", said(&out));
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        "[machine]\nmax_power_percent = 80\n"
    );
}

#[test]
fn a_threshold_out_of_range_is_refused() {
    let s = Scratch::new("threshold");
    let picture = s.write("pic.pgm", PICTURE);
    let out = s.0.join("out.nc");
    let done = run(&[
        "engrave",
        &picture.to_string_lossy(),
        &out.to_string_lossy(),
        "--width-mm",
        "10",
        "--dither",
        "threshold",
        "--threshold",
        "300",
    ]);
    assert!(!done.status.success(), "{}", said(&done));
    assert!(said(&done).contains("--threshold"), "{}", said(&done));
    assert!(!out.exists());
}

#[test]
fn a_program_that_the_journal_only_knows_as_failed_is_not_a_success() {
    let s = Scratch::new("journal");
    let program = s.write("bad.nc", "G21\nG90\nM3 S100\nG0 X0 Y0\nG1 X5 F600\n");
    let program = program.to_string_lossy().into_owned();
    let log = s.0.join("jobs.log").to_string_lossy().into_owned();
    run(&["journal", "add", &log, &program]);
    let out = run(&["journal", "check", &log, &program, "--lang", "en"]);
    assert!(said(&out).contains("bad.nc"), "{}", said(&out));
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
}

/// The script is run with a `cargo` that fails (a system program that refuses the arguments, under that name).
#[cfg(windows)]
#[test]
fn the_build_script_ends_with_the_error_of_a_build_that_failed() {
    let s = Scratch::new("build");
    let system = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build.bat"),
        s.0.join("build.bat"),
    )
    .unwrap();
    fs::copy(system.join("findstr.exe"), s.0.join("cargo.exe")).unwrap();
    let out = Command::new(system.join("cmd.exe"))
        .args(["/d", "/c", "build.bat"])
        .current_dir(&s.0)
        .env("PATH", format!("{};{}", s.0.display(), system.display()))
        .env("NOPAUSE", "1")
        .env("PRETTY_RUN", "1")
        .output()
        .unwrap();
    assert!(said(&out).contains("Build FAILED"), "{}", said(&out));
    assert!(!out.status.success(), "{}", said(&out));
}

#[test]
fn a_journal_outside_the_allowed_folders_is_not_read_when_a_program_is_noted() {
    let s = Scratch::new("auto-journal");
    let inside = s.0.join("inside");
    fs::create_dir_all(&inside).unwrap();
    let log = s.write("jobs.log", "not a journal\n");
    let drawing = inside.join("part.svg");
    fs::write(
        &drawing,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20mm\" height=\"20mm\" viewBox=\"0 0 20 20\"><path d=\"M2 2 L18 2\" stroke=\"#f00\"/></svg>",
    )
    .unwrap();
    let config = inside.join("laser.cfg");
    fs::write(
        &config,
        format!(
            "[paths]\nallowed = {}\n[journal]\nauto = on\nfile = {}\n",
            inside.to_string_lossy(),
            log.to_string_lossy()
        ),
    )
    .unwrap();
    let out = run(&[
        "cut",
        &drawing.to_string_lossy(),
        &inside.join("part.nc").to_string_lossy(),
        "--config",
        &config.to_string_lossy(),
    ]);
    assert!(said(&out).contains("[paths] allowed"), "{}", said(&out));
}
