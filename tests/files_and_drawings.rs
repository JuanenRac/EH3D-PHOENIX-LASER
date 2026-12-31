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

/// What a file is read as and what is written from it: pictures with transparency, lengths in percent, layer names, projects of another
/// laser program, post-processors and the frame.
mod readings_and_exports {
    use eh3d_phoenix_laser::export::to_dxf;
    use eh3d_phoenix_laser::frame::{gcode, Frame};
    use eh3d_phoenix_laser::lang::Lang;
    use eh3d_phoenix_laser::lbrn2::read_project;
    use eh3d_phoenix_laser::picfmt::{from_any, from_bmp};
    use eh3d_phoenix_laser::postproc::Post;
    use eh3d_phoenix_laser::presets::{Binding, Book, Target};
    use eh3d_phoenix_laser::svg::read_svg;
    use eh3d_phoenix_laser::vector::ReadOptions;
    use eh3d_phoenix_laser::window::Window;
    use std::fs;

    fn svg(body: &str) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\">{body}</svg>")
    }

    #[test]
    fn layers_with_names_that_are_not_latin_stay_apart_in_a_dxf() {
        let text =
            svg("<path d=\"M0 0 L10 0\" stroke=\"#f00\"/><path d=\"M0 5 L10 5\" stroke=\"#00f\"/>");
        let mut d = read_svg(text.as_bytes(), &ReadOptions::default()).unwrap();
        d.shapes[0].layer = "切割".to_string();
        d.shapes[1].layer = "雕刻".to_string();
        let dxf = to_dxf(&d);
        assert_eq!(dxf.matches("0\nLAYER\n2\n").count(), 2, "{dxf}");
    }

    #[test]
    fn a_description_that_starts_the_laser_has_to_end_it() {
        assert!(Post::from_text("base = marlin\nend = M400\n").is_err());
        assert!(Post::from_text("base = marlin\nend = M5|M400\n").is_ok());
        assert!(Post::from_text("base = smoothie\nend = M400\n").is_ok());
    }

    #[test]
    fn a_layer_that_fills_and_cuts_says_that_the_outline_is_not_cut() {
        let project = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LightBurnProject FormatVersion=\"1\">\n<CutSetting type=\"Scan+Cut\">\n<index Value=\"0\"/>\n</CutSetting>\n</LightBurnProject>\n";
        let p = read_project(project.as_bytes(), &ReadOptions::default()).unwrap();
        assert!(
            p.drawing.warnings.iter().any(|w| w.contains("Scan+Cut")),
            "{:?}",
            p.drawing.warnings
        );
    }

    #[test]
    fn the_pilot_is_not_lit_while_the_head_stands_still() {
        let frame = Frame {
            lo: (5.0, 10.0),
            hi: (25.0, 30.0),
            feed_mm_min: 1000.0,
            laps: 1,
            s_max: 1000,
            pilot_s: 20,
        };
        let program = gcode(&frame, None).unwrap();
        assert!(program.contains("M3 S0\nG1 X25 Y10 S20\n"), "{program}");
        assert!(!program.contains("M3 S20"), "{program}");
    }

    #[test]
    fn a_length_in_percent_is_not_read_as_zero() {
        let text = svg("<circle cx=\"50%\" cy=\"50%\" r=\"10\" stroke=\"#f00\"/>");
        let d = read_svg(text.as_bytes(), &ReadOptions::default()).unwrap();
        assert!(d.shapes.is_empty(), "{} shapes", d.shapes.len());
        assert!(
            d.warnings.iter().any(|w| w.contains("percent")),
            "{:?}",
            d.warnings
        );
    }

    #[test]
    fn a_layer_with_a_slash_in_its_name_keeps_its_binding() {
        let mut book = Book::from_text(
            "[preset p]\nmaterial = m\nwhat = cut\npower = 5\nspeed = 5\npasses = 1\n",
        )
        .unwrap();
        book.bindings.push(Binding {
            target: Target::layer("a/b"),
            preset: "p".to_string(),
            linked: true,
        });
        let again = Book::from_text(&book.to_text().unwrap()).unwrap();
        assert_eq!(again.bindings[0].target, Target::layer("a/b"));
    }

    #[test]
    fn the_transparent_part_of_a_bmp_of_32_bits_is_paper() {
        let mut file = b"BM".to_vec();
        file.extend(62u32.to_le_bytes());
        file.extend([0; 4]);
        file.extend(54u32.to_le_bytes());
        file.extend(40u32.to_le_bytes());
        file.extend(2i32.to_le_bytes());
        file.extend(1i32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(32u16.to_le_bytes());
        file.extend([0; 24]);
        // a dot that is not there, then a black one that is
        file.extend([0, 0, 0, 0, 0, 0, 0, 255]);
        assert_eq!(from_bmp(&file, 100).unwrap().data, [255, 0]);
    }

    #[test]
    fn a_tiff_with_its_colours_already_multiplied_is_not_multiplied_again() {
        let strip = [128u8, 128];
        // tag, type, value: width, height, bits, compression, photometric, strip, samples, strip length, extra sample
        let entries: [(u16, u16, u32); 9] = [
            (256, 3, 1),
            (257, 3, 1),
            (258, 3, 8),
            (259, 3, 1),
            (262, 3, 1),
            (273, 4, 8),
            (277, 3, 2),
            (279, 4, 2),
            (338, 3, 1),
        ];
        let mut file = b"II*\0".to_vec();
        file.extend(10u32.to_le_bytes());
        file.extend(strip);
        file.extend(9u16.to_le_bytes());
        for (tag, kind, value) in entries {
            file.extend(tag.to_le_bytes());
            file.extend(kind.to_le_bytes());
            file.extend(1u32.to_le_bytes());
            file.extend(value.to_le_bytes());
        }
        file.extend(0u32.to_le_bytes());
        assert_eq!(from_any(&file, 100).unwrap().data, [255]);
    }

    #[test]
    fn a_program_that_is_opened_is_drawn_where_it_goes() {
        let dir = std::env::temp_dir().join(format!("eh3d-laser-opened-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("inch.nc");
        fs::write(&file, "G20\nG90\nF10\nG0 X0 Y0\nM3 S500\nG1X1Y0\nM5\nM2\n").unwrap();
        let mut w = Window::new(Lang::En);
        assert!(w.open_gcode(&file), "{:?}", w.status);
        let far = w.segs.iter().map(|s| s.x1).fold(0.0, f64::max);
        assert!((far - 25.4).abs() < 1e-6, "{far}");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_other_files_a_command_reads_are_kept_to_the_allowed_folders() {
    let s = Scratch::new("allowed-others");
    let inside = s.0.join("inside");
    fs::create_dir_all(&inside).unwrap();
    let config = inside.join("laser.cfg");
    fs::write(
        &config,
        format!("[paths]\nallowed = {}\n", inside.to_string_lossy()),
    )
    .unwrap();
    let drawing = inside.join("part.svg");
    fs::write(
        &drawing,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20mm\" height=\"20mm\" viewBox=\"0 0 20 20\"><path d=\"M2 2 L18 2\" stroke=\"#f00\"/></svg>",
    )
    .unwrap();
    let program = inside.join("part.nc");
    fs::write(&program, "G21\nG90\nM5\n").unwrap();
    let out = inside.join("out.nc");
    let objects = s.write("objects.cfg", "# outside\n");
    let post = s.write("post.cfg", "# outside\n");
    let dump = s.write("dump.txt", "$30=1000\n");
    let text = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (cfg, drawing, program, out_name) =
        (text(&config), text(&drawing), text(&program), text(&out));
    let (objects, post, dump) = (text(&objects), text(&post), text(&dump));
    for mut args in [
        vec!["cut", &drawing, &out_name, "--objects", &objects],
        vec!["post", &program, &out_name, "--post", &post],
        vec!["controller", &dump],
    ] {
        args.extend(["--config", cfg.as_str()]);
        let o = run(&args);
        assert!(!o.status.success(), "{args:?}");
        assert!(
            said(&o).contains("[paths] allowed"),
            "{args:?} {}",
            said(&o)
        );
    }
    assert!(!out.exists());
}

/// The reads of a file that do not go through `pathlist`, by file, with the test modules left out. Each one here reads after `check_read`, or reads the settings file itself, a font of the
/// system or a file the window has already read or written. A new one has to use `pathlist::read_file` or `read_text`, or be added here with its reason.
#[test]
fn a_new_read_of_a_file_goes_through_the_allowed_folders() {
    fn sources(dir: &std::path::Path, into: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|e| e == "rs") {
                into.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut found = std::collections::BTreeMap::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let mut in_tests = false;
        let mut marked = false;
        let mut reads = 0;
        for line in text.lines() {
            if in_tests {
                in_tests = line != "}";
                continue;
            }
            if marked && (line.starts_with("mod ") || line.starts_with("pub mod ")) {
                in_tests = line.ends_with('{');
            }
            marked = line == "#[cfg(test)]";
            let code = line.trim_start();
            if !code.starts_with("//")
                && ["fs::read(", "fs::read_to_string(", "File::open("]
                    .iter()
                    .any(|w| code.contains(w))
            {
                reads += 1;
            }
        }
        if reads > 0 {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            found.insert(name, reads);
        }
    }
    let known = [
        ("gui.rs", 1),
        ("main.rs", 1),
        ("materials.rs", 1),
        ("outside.rs", 3),
        ("pathlist.rs", 2),
        ("vconfig.rs", 1),
        ("window.rs", 4),
    ];
    let known = known.map(|(f, n)| (f.to_string(), n));
    assert_eq!(found, std::collections::BTreeMap::from(known));
}
