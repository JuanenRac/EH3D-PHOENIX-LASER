// =============================================================================
// EH3D-PHOENIX-LASER - tests/winobjects.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The objects of a drawing in the window, without a screen: the list, the settings of one object with the rules of the command line, the preview of what is refused with its code,
//! the file of objects and the project. Drawings written for the tests; nothing is burnt.

use std::fs;
use std::path::PathBuf;

use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::objects::{self, OnExcess};
use eh3d_phoenix_laser::suitewin::Step;
use eh3d_phoenix_laser::window::{Job, Window};

const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"><rect id=\"a\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"20\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/></svg>";

fn folder(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("winobjects_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(tag: &str) -> (Window, PathBuf) {
    let dir = folder(tag);
    let drawing = dir.join("two.svg");
    fs::write(&drawing, DRAWING).unwrap();
    let mut w = Window::new(Lang::En);
    assert!(w.open_vector(&drawing));
    (w, dir)
}

fn set_power(w: &mut Window, id: &str, power: &str) -> bool {
    w.select_object(id);
    w.objects_pane.power = power.to_string();
    w.apply_object_boxes()
}

#[test]
fn the_window_lists_the_objects_and_a_safer_override_goes_into_the_program() {
    let (mut w, _) = open("list");
    let ids: Vec<String> = w.object_rows().iter().map(|r| r.info.id.clone()).collect();
    assert_eq!(ids, ["a", "b"]);
    assert!(w.compute());
    let before = w.done.as_ref().unwrap().gcode.clone();
    assert!(set_power(&mut w, "a", "5"));
    assert!(w.stale);
    let row = &w.object_rows()[0];
    assert_eq!(row.ov.as_ref().unwrap().power_percent, Some(5.0));
    assert!(row.refused.is_none(), "{:?}", row.refused);
    assert!(w.compute());
    assert_ne!(w.done.as_ref().unwrap().gcode.clone(), before);
}

#[test]
fn what_the_rules_refuse_is_shown_with_its_code_and_stops_the_program() {
    let (mut w, _) = open("refused");
    assert!(set_power(&mut w, "a", "100"));
    let refused = w.object_rows()[0].refused.clone().unwrap();
    assert!(
        refused.starts_with(objects::CODE_POWER_ABOVE_LAYER),
        "{refused}"
    );
    assert!(!w.compute());
    w.set_object_excess(OnExcess::Clamp);
    let row = w.object_rows()[0].clone();
    assert!(row.refused.is_none());
    assert!(row.clamped[0].starts_with(objects::CODE_POWER_ABOVE_LAYER));
    assert!(w.compute());
}

#[test]
fn a_value_that_is_not_valid_changes_nothing_and_empty_boxes_remove_the_override() {
    let (mut w, _) = open("boxes");
    assert!(!set_power(&mut w, "a", "abc"));
    assert!(w.settings.objects.overrides.is_empty());
    assert!(set_power(&mut w, "a", "5"));
    assert!(set_power(&mut w, "a", ""));
    assert!(w.settings.objects.overrides.is_empty());
}

#[test]
fn the_file_of_objects_is_saved_and_read_back_and_an_unknown_object_is_listed() {
    let (mut w, dir) = open("file");
    assert!(set_power(&mut w, "b", "5"));
    let file = dir.join("objects.cfg");
    assert!(w.run_job(Job::SaveObjects, &file));
    let saved = w.settings.objects.clone();
    assert_eq!(objects::load(&file).unwrap(), saved);
    w.remove_object_override("b");
    assert!(w.run_job(Job::OpenObjects, &file));
    assert_eq!(w.settings.objects, saved);
    fs::write(&file, "[object zz]\npower = 5\n").unwrap();
    assert!(w.run_job(Job::OpenObjects, &file));
    let first = w.object_rows()[0].clone();
    assert_eq!(first.info.id, "zz");
    assert!(first.refused.unwrap().starts_with(objects::CODE_UNKNOWN_ID));
    assert!(!w.run_job(Job::SaveObjects, &dir.join("two.svg")));
}

#[test]
fn the_project_keeps_the_objects_and_forgets_the_removed_ones() {
    let (mut w, dir) = open("project");
    assert!(set_power(&mut w, "a", "5"));
    let project = dir.join("job.eh3d");
    assert_eq!(w.suite_save_as(&project), Step::Done);
    let mut again = Window::new(Lang::En);
    assert!(again.suite_open(&project));
    assert_eq!(again.settings.objects, w.settings.objects);
    again.remove_object_override("a");
    assert_eq!(again.suite_save_as(&project), Step::Done);
    let mut last = Window::new(Lang::En);
    assert!(last.suite_open(&project));
    assert!(last.settings.objects.overrides.is_empty());
}

#[test]
fn every_kind_of_override_written_as_text_is_read_back_the_same() {
    let text = "[objects]\non_excess = clamp\nmax_overrides = 7\n\n[object a]\npower = 12.5\nspeed = 600\npasses = 3\nmode = engrave\nlayer = #ff0000\n";
    let parsed = objects::parse(text).unwrap();
    assert_eq!(objects::parse(&objects::to_text(&parsed)).unwrap(), parsed);
}
