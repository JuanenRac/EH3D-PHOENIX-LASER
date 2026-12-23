// =============================================================================
// EH3D-PHOENIX-LASER - tests/series_more.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What a series of texts, QR codes and barcodes can do besides one program for each row: dates, counters in other writings, some rows, names from a column, one sheet, a counter kept in
//! a file and a text made to fit a width. Only programs are written; nothing was burnt.

use eh3d_phoenix_laser::series::{expand_stamp, parse_rows, Sheet, Stamp};
use eh3d_phoenix_laser::vartext::{parse_csv, render};
use eh3d_phoenix_laser::vector::Limits;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("eh3d-laser-series-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let r = self.run(args);
        assert!(
            r.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        String::from_utf8_lossy(&r.stdout).into_owned()
    }

    fn fails(&self, args: &[&str], with: &str) {
        let r = self.run(args);
        let said = String::from_utf8_lossy(&r.stderr);
        assert!(!r.status.success(), "{args:?} passed");
        assert!(said.contains(with), "{args:?}: {said}");
    }

    fn has(&self, name: &str) -> bool {
        Path::new(&self.0).join(name).exists()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_places_of_the_date_and_the_time() {
    let s = Stamp::from_unix(0)
        .with_date("2026-03-05")
        .unwrap()
        .with_time("07:09")
        .unwrap();
    let write = |t: &str| expand_stamp(t, &s, &[]).unwrap();
    assert_eq!(write("{date} {time}"), "2026-03-05 07:09");
    assert_eq!(write("L{date:YYWW}-{date:DDD}"), "L2610-064");
    assert_eq!(write("{{date}} {name}"), "{{date}} {name}");
    // a column of the same name keeps its place
    assert_eq!(
        expand_stamp("{date}", &s, &["date".to_string()]).unwrap(),
        "{date}"
    );
    assert!(expand_stamp("{date:}", &s, &[]).is_err());
    for bad in ["2026-02-29", "2026-13-01", "26-1-1", "2026-01-01-1", "x"] {
        assert!(Stamp::from_unix(0).with_date(bad).is_err(), "{bad}");
    }
    for bad in ["24:00", "10:60", "10"] {
        assert!(Stamp::from_unix(0).with_time(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_counter_in_hexadecimal_base_36_and_letters() {
    let one = |t: &str, v: i64| render(t, None, Some(v), 1).unwrap();
    assert_eq!(one("{counter:x}", 255), "ff");
    assert_eq!(one("{counter:4X}", 255), "00FF");
    assert_eq!(one("{counter:b36}", 35), "Z");
    assert_eq!(one("{counter:3b36}", 36), "010");
    assert_eq!(one("{counter:A}", 1), "A");
    assert_eq!(one("{counter:A}", 26), "Z");
    assert_eq!(one("{counter:A}", 27), "AA");
    assert_eq!(one("{counter:a}", 703), "aaa");
    assert_eq!(one("{counter:x}", -10), "-a");
    for bad in ["{counter:A}", "{counter:3a}"] {
        assert!(render(bad, None, Some(0), 1).is_err(), "{bad}");
    }
}

#[test]
fn a_column_filled_with_zeros_or_in_another_case() {
    let c = parse_csv("n\tname\n7\tAna\n", &Limits::default()).unwrap();
    assert_eq!(c.header, ["n", "name"]);
    let row = Some((&c, c.rows[0].as_slice()));
    let text = render("{n:4}-{name:upper}-{name:lower}", row, None, 1).unwrap();
    assert_eq!(text, "0007-ANA-ana");
    assert!(render("{name:4}", row, None, 1).is_err());
    assert!(render("{n:13}", row, None, 1).is_err());
}

#[test]
fn some_rows_and_the_places_of_a_sheet() {
    assert_eq!(parse_rows("3", 5).unwrap(), (2, 2));
    assert_eq!(parse_rows("2-4", 5).unwrap(), (1, 3));
    assert_eq!(parse_rows("4-", 5).unwrap(), (3, 4));
    assert_eq!(parse_rows("-2", 5).unwrap(), (0, 1));
    for bad in ["0", "6", "4-2", "-", "a", "1-9"] {
        assert!(parse_rows(bad, 5).is_err(), "{bad}");
    }
    let s = Sheet::parse("2,1,3").unwrap();
    // three cells of 10 x 4: two on the upper line, one below on the left
    assert_eq!(
        s.places(3, (10.0, 4.0), (5.0, 5.0)),
        [(5.0, 12.0), (16.0, 12.0), (5.0, 5.0)]
    );
    for bad in ["0", "101", "2,-1", "2,1,1,1", "x"] {
        assert!(Sheet::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn some_rows_are_written_again_and_files_are_named_after_a_column() {
    let d = Dir::new("rows");
    std::fs::write(d.0.join("p.csv"), "name\nAna\nBo b\nCy\n").unwrap();
    d.ok(&[
        "text", "o.nc", "--text", "{name}", "--csv", "p.csv", "--rows", "2-3",
    ]);
    assert!(!d.has("o_001.nc") && d.has("o_002.nc") && d.has("o_003.nc"));
    d.ok(&[
        "text",
        "n.nc",
        "--text",
        "{name}",
        "--csv",
        "p.csv",
        "--name-by",
        "name",
    ]);
    assert!(d.has("n_Ana.nc") && d.has("n_Bo_b.nc") && d.has("n_Cy.nc"));
    std::fs::write(d.0.join("t.csv"), "name\nAna\nana\n").unwrap();
    d.fails(
        &[
            "text",
            "t.nc",
            "--text",
            "{name}",
            "--csv",
            "t.csv",
            "--name-by",
            "name",
        ],
        "earlier row",
    );
    d.fails(
        &["text", "o.nc", "--text", "A", "--rows", "1"],
        "for a series",
    );
}

#[test]
fn all_the_rows_on_one_sheet() {
    let d = Dir::new("sheet");
    let said = d.ok(&[
        "text",
        "s.nc",
        "--text",
        "N{counter}",
        "--counter",
        "1,1,4",
        "--sheet",
        "2",
    ]);
    assert!(said.contains("4 rows on one sheet"), "{said}");
    let program = std::fs::read_to_string(d.0.join("s.nc")).unwrap();
    assert_eq!(program.matches("\nM2").count(), 1);
    assert_eq!(program.matches("\nM4").count(), 1);
    // two columns reach further to the right than one
    d.ok(&[
        "text",
        "one.nc",
        "--text",
        "N{counter}",
        "--counter",
        "1,1,4",
        "--sheet",
        "1",
    ]);
    let right = |p: &str| {
        p.lines()
            .filter_map(|l| {
                l.strip_prefix("G0 X")?
                    .split(' ')
                    .next()?
                    .parse::<f64>()
                    .ok()
            })
            .fold(0.0f64, f64::max)
    };
    let one = std::fs::read_to_string(d.0.join("one.nc")).unwrap();
    assert!(right(&program) > right(&one) + 10.0);
    d.fails(
        &[
            "text",
            "big.nc",
            "--text",
            "N{counter}",
            "--counter",
            "1,1,4",
            "--sheet",
            "4",
            "--bed",
            "30,30",
        ],
        "outside of the bed",
    );
    assert!(!d.has("big.nc"));
    d.fails(
        &[
            "text",
            "long.nc",
            "--text",
            "N{counter}",
            "--counter",
            "1,1,50",
            "--sheet",
            "5",
            "--max-minutes",
            "0.2",
        ],
        "sheet",
    );
}

#[test]
fn the_quantity_column_repeats_a_row_on_the_sheet() {
    let d = Dir::new("qty");
    std::fs::write(d.0.join("p.csv"), "name,qty\nAna,2\nBo,0\nCy,3\n").unwrap();
    let go = [
        "text",
        "s.nc",
        "--text",
        "{name}",
        "--csv",
        "p.csv",
        "--sheet",
        "2",
        "--qty-column",
        "qty",
    ];
    assert!(d.ok(&go).contains("5 rows on one sheet"));
    std::fs::write(d.0.join("p.csv"), "name,qty\nAna,two\n").unwrap();
    d.fails(&go, "whole number");
    std::fs::write(d.0.join("p.csv"), "name,qty\nAna,0\n").unwrap();
    d.fails(&go, "asks for nothing");
    d.fails(
        &[
            "text",
            "o.nc",
            "--text",
            "{name}",
            "--csv",
            "p.csv",
            "--qty-column",
            "qty",
        ],
        "--sheet",
    );
}

#[test]
fn a_picture_is_turned_and_sized_by_its_height() {
    let d = Dir::new("turn");
    std::fs::write(d.0.join("p.pgm"), "P2\n4 2\n255\n0 0 0 0 0 0 0 0\n").unwrap();
    let size = |extra: &[&str]| {
        let mut args = vec!["engrave", "p.pgm", "--dry-run", "--dot-mm", "1"];
        args.extend(extra);
        let r = d.run(&args);
        assert!(
            r.status.success(),
            "{extra:?}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        String::from_utf8_lossy(&r.stdout).into_owned()
    };
    // 4 x 2 dots: 20 mm of width are 10 of height, and the other way round after a quarter turn
    assert_eq!(size(&["--width-mm", "20"]), size(&["--height-mm", "10"]));
    assert_eq!(
        size(&["--width-mm", "20"]),
        size(&["--width-mm", "50", "--height-mm", "10"])
    );
    assert_eq!(
        size(&["--width-mm", "10", "--turn", "90"]),
        size(&["--height-mm", "20", "--turn", "270"])
    );
    assert_ne!(
        size(&["--width-mm", "20"]),
        size(&["--width-mm", "20", "--turn", "90"])
    );
    d.fails(
        &[
            "engrave",
            "p.pgm",
            "--dry-run",
            "--width-mm",
            "10",
            "--turn",
            "45",
        ],
        "--turn",
    );
    d.fails(
        &[
            "engrave",
            "p.pgm",
            "--dry-run",
            "--width-mm",
            "10",
            "--turn",
            "90",
            "--flip",
            "vertical",
        ],
        "together",
    );
    d.fails(
        &["engrave", "p.pgm", "--dry-run", "--height-mm", "0"],
        "--height-mm",
    );
}

#[test]
fn a_counter_that_a_file_keeps_moves_on_only_when_the_programs_are_written() {
    let d = Dir::new("file");
    let go = [
        "text",
        "c.nc",
        "--text",
        "{counter:3}",
        "--counter-file",
        "n.txt",
        "--counter-count",
        "2",
    ];
    d.ok(&go);
    assert!(d.has("c_001.nc") && d.has("c_002.nc"));
    d.ok(&go);
    assert!(d.has("c_003.nc") && d.has("c_004.nc"));
    let kept = || std::fs::read_to_string(d.0.join("n.txt")).unwrap();
    assert_eq!(kept(), "5\n");
    let mut preview = go.to_vec();
    preview.push("--preview");
    assert!(d.ok(&preview).contains("005"));
    d.fails(
        &[
            "text",
            "x.nc",
            "--text",
            "{counter}",
            "--counter-file",
            "n.txt",
            "--power",
            "101",
        ],
        "power",
    );
    assert_eq!(kept(), "5\n");
    std::fs::write(d.0.join("bad.txt"), "five").unwrap();
    d.fails(
        &[
            "text",
            "x.nc",
            "--text",
            "{counter}",
            "--counter-file",
            "bad.txt",
        ],
        "whole number",
    );
}

#[test]
fn a_qr_code_and_a_barcode_have_series_too() {
    let d = Dir::new("codes");
    d.ok(&[
        "qr",
        "q.nc",
        "--text",
        "SN-{counter:4}",
        "--counter",
        "1,1,2",
    ]);
    assert!(d.has("q_001.nc") && d.has("q_002.nc"));
    d.ok(&[
        "barcode",
        "b.nc",
        "--text",
        "L{date:YYMM}-{counter}",
        "--date",
        "2026-05-01",
        "--counter",
        "1,1,3",
        "--sheet",
        "1",
    ]);
    assert!(d.has("b.nc"));
    let said = d.ok(&[
        "qr",
        "q.nc",
        "--text",
        "{date}",
        "--date",
        "2026-05-01",
        "--counter",
        "1,1,1",
        "--preview",
    ]);
    assert!(said.contains("row 1: 2026-05-01"), "{said}");
    // without a series and without a date the data is taken as it is written
    d.ok(&["qr", "raw.nc", "--text", "{a}"]);
}

#[test]
fn a_text_is_made_to_fit_a_width() {
    let d = Dir::new("fit");
    let wide = d.ok(&["text", "w.nc", "--text", "ABCDEFGHIJ"]);
    let fitted = d.ok(&["text", "f.nc", "--text", "ABCDEFGHIJ", "--fit-width", "30"]);
    assert!(fitted.contains(" 30.0 x "), "{wide} / {fitted}");
    // a text that fits already keeps its height
    assert!(d
        .ok(&["text", "k.nc", "--text", "A", "--fit-width", "30"])
        .contains(" x 10.0 mm"));
    d.fails(
        &["text", "f.nc", "--text", "A", "--fit-width", "0"],
        "--fit-width",
    );
}
