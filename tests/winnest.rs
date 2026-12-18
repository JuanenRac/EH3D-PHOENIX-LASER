// =============================================================================
// EH3D-PHOENIX-LASER - tests/winnest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Nesting in the window, without a screen: the boxes of the sheet, the checks that stop a layout (no drawing, a number that is not one, a file that is not `.svg` or `.dxf`, the drawing that is
//! open, a part that does not fit), the file that is written and opened again, and that what the window lays out is what the command `nest` lays out. Drawings written for the tests;
//! nothing is burnt.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::window::Window;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200mm\" height=\"120mm\" viewBox=\"0 0 200 120\"><rect id=\"a\" x=\"150\" y=\"90\" width=\"30\" height=\"20\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"100\" y=\"10\" width=\"10\" height=\"40\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"c\" x=\"1\" y=\"1\" width=\"25\" height=\"25\" stroke=\"#ff0000\" fill=\"none\"/></svg>";

fn folder(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("winnest_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(tag: &str) -> (Window, PathBuf) {
    let dir = folder(tag);
    let drawing = dir.join("parts.svg");
    fs::write(&drawing, DRAWING).unwrap();
    let mut w = Window::new(Lang::En);
    assert!(w.open_vector(&drawing));
    (w, dir)
}

fn message(w: &Window) -> String {
    w.nest_pane.message.clone().unwrap_or_default()
}

#[test]
fn with_no_drawing_open_nothing_is_laid_out() {
    let mut w = Window::new(Lang::En);
    w.nest_pane.file_text = "x.svg".to_string();
    assert!(!w.nest_run());
    assert!(w.nest_pane.refused);
    assert!(message(&w).contains("no drawing"), "{}", message(&w));
    assert!(w.nest_pane.written.is_none());
    assert!(!w.nest_open_result());
}

#[test]
fn the_boxes_of_the_sheet_start_with_values_that_the_rules_accept() {
    let w = Window::new(Lang::En);
    let s = w.nest_settings().unwrap();
    assert_eq!(
        (s.sheet_w_mm, s.sheet_h_mm, s.gap_mm, s.margin_mm),
        (300.0, 200.0, 2.0, 3.0)
    );
}

#[test]
fn a_box_that_is_not_a_number_or_is_out_of_range_stops_the_layout_before_anything_is_written() {
    let (mut w, dir) = open("numbers");
    let out = dir.join("out.svg");
    w.nest_pane.file_text = out.to_string_lossy().into_owned();
    for (field, value, word) in [
        ("w", "wide", "width of the sheet"),
        ("h", "", "height of the sheet"),
        ("gap", "1e999", "gap"),
        ("margin", "NaN", "margin"),
        ("w", "0", "sheet width"),
        ("gap", "-1", "gap"),
        ("margin", "500", "margin"),
    ] {
        let mut v = Window::new(Lang::En);
        assert!(v.open_vector(&dir.join("parts.svg")));
        v.nest_pane.file_text = w.nest_pane.file_text.clone();
        match field {
            "w" => v.nest_pane.sheet_w = value.to_string(),
            "h" => v.nest_pane.sheet_h = value.to_string(),
            "gap" => v.nest_pane.gap = value.to_string(),
            _ => v.nest_pane.margin = value.to_string(),
        }
        assert!(!v.nest_run(), "{field}={value}");
        assert!(v.nest_pane.refused);
        assert!(
            message(&v).contains(word),
            "{field}={value}: {}",
            message(&v)
        );
        assert!(!out.exists(), "{field}={value}");
    }
}

#[test]
fn a_decimal_comma_is_read_as_a_point() {
    let (mut w, dir) = open("comma");
    w.nest_pane.gap = "2,5".to_string();
    assert_eq!(w.nest_settings().unwrap().gap_mm, 2.5);
    w.nest_pane.file_text = dir.join("out.svg").to_string_lossy().into_owned();
    assert!(w.nest_run(), "{}", message(&w));
}

#[test]
fn the_file_to_write_must_be_named_be_a_drawing_and_not_the_one_that_is_open() {
    let (mut w, dir) = open("files");
    assert!(!w.nest_run());
    assert!(message(&w).contains("not named"), "{}", message(&w));
    w.nest_pane.file_text = dir.join("out.txt").to_string_lossy().into_owned();
    assert!(!w.nest_run());
    assert!(message(&w).contains(".svg or .dxf"), "{}", message(&w));
    assert!(!dir.join("out.txt").exists());
    w.nest_pane.file_text = dir.join("parts.svg").to_string_lossy().into_owned();
    assert!(!w.nest_run());
    assert!(
        message(&w).contains("never written over"),
        "{}",
        message(&w)
    );
    assert_eq!(fs::read_to_string(dir.join("parts.svg")).unwrap(), DRAWING);
}

#[test]
fn the_parts_are_laid_out_inside_the_sheet_and_the_file_is_the_one_the_command_writes() {
    let (mut w, dir) = open("same");
    w.nest_pane.sheet_w = "120".to_string();
    w.nest_pane.sheet_h = "80".to_string();
    w.nest_pane.quarter = true;
    let out = dir.join("window.dxf");
    w.nest_pane.file_text = out.to_string_lossy().into_owned();
    assert!(w.nest_run(), "{}", message(&w));
    assert!(!w.nest_pane.refused);
    assert!(message(&w).contains("3 parts"), "{}", message(&w));
    assert_eq!(w.nest_pane.written.as_deref(), Some(out.as_path()));
    let by_command = dir.join("command.dxf");
    let done = Command::new(BIN)
        .args([
            "nest", "--sheet", "120,80", "--gap", "2", "--margin", "3", "--rotate", "quarter",
        ])
        .arg(dir.join("parts.svg"))
        .arg(&by_command)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert_eq!(fs::read(&out).unwrap(), fs::read(&by_command).unwrap());
}

#[test]
fn by_outlines_is_what_the_command_does_with_by_shape() {
    let (mut w, dir) = open("shape");
    w.nest_pane.by_shape = true;
    let out = dir.join("window.svg");
    w.nest_pane.file_text = out.to_string_lossy().into_owned();
    assert!(w.nest_run(), "{}", message(&w));
    let by_command = dir.join("command.svg");
    let done = Command::new(BIN)
        .args(["nest", "--sheet", "300,200", "--by", "shape"])
        .arg(dir.join("parts.svg"))
        .arg(&by_command)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert_eq!(fs::read(&out).unwrap(), fs::read(&by_command).unwrap());
}

#[test]
fn a_part_that_does_not_fit_writes_nothing_and_says_so() {
    let (mut w, dir) = open("toosmall");
    w.nest_pane.sheet_w = "20".to_string();
    w.nest_pane.sheet_h = "20".to_string();
    let out = dir.join("small.svg");
    w.nest_pane.file_text = out.to_string_lossy().into_owned();
    assert!(!w.nest_run());
    assert!(w.nest_pane.refused);
    assert!(w.nest_pane.written.is_none());
    assert!(!out.exists());
}

#[test]
fn the_result_can_be_opened_as_the_drawing_of_the_work_and_a_refusal_forgets_it() {
    let (mut w, dir) = open("reopen");
    let out = dir.join("laid.svg");
    w.nest_pane.file_text = out.to_string_lossy().into_owned();
    assert!(w.nest_run(), "{}", message(&w));
    assert!(w.nest_open_result(), "{}", message(&w));
    assert_eq!(w.vector.as_ref().unwrap().path, out);
    assert_eq!(w.vector.as_ref().unwrap().drawing.shapes.len(), 3);
    // a second layout of the drawing that is open now may not write over it
    assert!(!w.nest_run());
    assert!(w.nest_pane.written.is_none());
    assert!(!w.nest_open_result());
}

#[test]
fn a_file_of_settings_is_never_written_over() {
    let (mut w, dir) = open("config");
    let cfg = dir.join("settings.svg");
    fs::write(&cfg, "[machine]\n").unwrap();
    w.config_path = Some(cfg.clone());
    w.nest_pane.file_text = cfg.to_string_lossy().into_owned();
    assert!(!w.nest_run());
    assert_eq!(fs::read_to_string(&cfg).unwrap(), "[machine]\n");
}
