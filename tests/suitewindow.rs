// =============================================================================
// EH3D-PHOENIX-LASER - tests/suitewindow.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the menu File of the window does with a project file of the suite (`.eh3d`), without a screen: open, save, save under another
//! name, import, take from another branch and extract, what is asked before a write and what is told afterwards. Every project here is
//! made up.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use eh3d_container::AtomicOptions;
use eh3d_phoenix_laser::eh3dfile::{self, Identity, Inputs};
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::suitecore;
use eh3d_phoenix_laser::suitetext::S;
use eh3d_phoenix_laser::suitewin::{Source, Step};
use eh3d_phoenix_laser::vector::ReadOptions;
use eh3d_phoenix_laser::window::{Job, Key, Mode, Status, Window};
use eh3d_phoenix_laser::{materials, objects, vconfig};
use eh3d_project::{
    BranchUpdate, Ed25519Signer, NewProject, OpenOptions, Project, SaveOptions, Writer,
};

const OUTLINE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"30mm\" viewBox=\"0 0 40 30\"><rect x=\"1\" y=\"1\" width=\"38\" height=\"28\" stroke=\"#000000\" fill=\"none\"/></svg>";
const OTHER: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20mm\" height=\"20mm\" viewBox=\"0 0 20 20\"><rect x=\"2\" y=\"2\" width=\"16\" height=\"16\" stroke=\"#ff0000\" fill=\"none\"/></svg>";

fn folder(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("suitewin_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn write_branch(path: &Path, branch: &str, entries: &[(&str, &[u8])]) {
    let project = Project::open(path, &OpenOptions::default()).unwrap();
    let mut update = BranchUpdate::new(branch, "1.0", "0.1.0");
    for (rel, bytes) in entries {
        update = update.with_entry(rel, bytes);
    }
    let writer = Writer::new(branch, &[branch]);
    project
        .save_branch(&writer, update, &SaveOptions::default())
        .unwrap();
}

/// A project with the branches of other programs and none of this one.
fn foreign(path: &Path) {
    let new = NewProject {
        id: "00000000-0000-4000-8000-000000000002".into(),
        name: "Made up".into(),
        units: "millimetres".into(),
        created: None,
    };
    Project::create(
        path,
        new,
        &OpenOptions::default(),
        &AtomicOptions::default(),
    )
    .unwrap();
    write_branch(path, "cad", &[("outline.svg", OUTLINE.as_bytes())]);
    write_branch(path, "pcb", &[("board.json", b"{}")]);
    write_branch(path, "x-vendor", &[("blob", b"anything")]);
}

/// Saves the project the way another program does: the change is made on a copy and the file is replaced with it, so this
/// process has no memory of that write.
fn saved_by_another(project: &Path) {
    let copy = project.with_file_name("another.eh3d");
    fs::copy(project, &copy).unwrap();
    write_branch(&copy, "pcb", &[("board.json", b"{\"made\":\"up\"}")]);
    fs::copy(&copy, project).unwrap();
    fs::remove_file(&copy).unwrap();
}

/// Every file of every branch but `laser`.
fn others(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut project = Project::open(path, &OpenOptions::default()).unwrap();
    let names: Vec<(String, String)> = project
        .branches()
        .filter(|b| b.id != "laser")
        .flat_map(|b| b.files.keys().map(|f| (b.id.clone(), f.clone())))
        .collect();
    names
        .into_iter()
        .map(|(b, f)| (format!("{b}/{f}"), project.read_entry(&b, &f).unwrap()))
        .collect()
}

fn window_with_drawing(dir: &Path) -> Window {
    let mut w = Window::new(Lang::En);
    assert!(w.run_job(Job::OpenImage, &file(dir, "plate.svg", OUTLINE)));
    w
}

fn words(w: &Window) -> Vec<S> {
    w.suite.notes.iter().map(|n| n.0).collect()
}

fn warned(w: &Window) -> Vec<S> {
    let pending = w.suite.pending.as_ref().expect("a write waits");
    pending.warnings.iter().map(|n| n.0).collect()
}

fn said(w: &Window) -> S {
    match &w.status {
        Status::Suite(said) => said.0,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_project_is_saved_with_the_work_and_opened_again() {
    let dir = folder("new");
    let mut w = window_with_drawing(&dir);
    assert_eq!(w.suite_save(), Step::NeedsName);
    assert_eq!(w.suite_suggested_name(), "plate.eh3d");
    assert!(w.suite_banner().is_empty());
    assert_eq!(w.suite_save_as(&dir.join("job.zip")), Step::Refused);
    assert_eq!(w.suite_save_as(&dir.join("job")), Step::Done);
    let project = dir.join("job.eh3d");
    assert_eq!(w.suite.file.as_deref(), Some(project.as_path()));
    assert_eq!(said(&w), S::Saved);
    assert!(w.suite_banner()[0].0.contains("job.eh3d"));
    // nothing changed: nothing is written
    let before = fs::read(&project).unwrap();
    assert_eq!(w.suite_save(), Step::Done);
    assert_eq!(said(&w), S::NothingNew);
    assert_eq!(fs::read(&project).unwrap(), before);
    // the program that is worked out goes with the next save
    assert!(w.compute(), "{:?}", w.status);
    assert_eq!(w.suite_save(), Step::Done);
    let held = eh3dfile::held(&project).unwrap();
    assert_eq!(held.programs, ["programs/plate.nc"]);
    assert_eq!(held.settings, None);
    assert_eq!(held.files["drawing/plate.svg"], OUTLINE.as_bytes());

    let mut again = Window::new(Lang::Es);
    assert!(
        again.run_job(Job::SuiteOpen, &project),
        "{:?}",
        again.status
    );
    assert_eq!(again.mode, Mode::Cut);
    assert_eq!(again.vector.as_ref().unwrap().name, "plate.svg");
    assert_eq!(said(&again), S::Opened);
    assert!(again.status.text(Lang::Es).contains("job.eh3d"));
}

#[test]
fn a_project_of_other_programs_is_taken_as_it_is_and_keeps_its_branches() {
    let dir = folder("foreign");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let before = others(&project);
    let bytes = fs::read(&project).unwrap();
    // what the window held before does not go into the project that is opened
    let mut w = window_with_drawing(&dir);
    assert!(w.suite_open(&project), "{:?}", w.status);
    assert_eq!(said(&w), S::NoWork);
    assert!(w.vector.is_none());
    assert_eq!(w.suite_save(), Step::Done);
    assert_eq!(said(&w), S::NothingToSave);
    assert_eq!(fs::read(&project).unwrap(), bytes);
    assert!(w.run_job(Job::OpenImage, &file(&dir, "other.svg", OTHER)));
    assert_eq!(w.suite_save(), Step::Done);
    assert_eq!(others(&project), before);
    assert_eq!(
        eh3dfile::held(&project).unwrap().drawing.as_deref(),
        Some("drawing/other.svg")
    );
}

#[test]
fn saving_under_another_name_keeps_every_branch_and_another_project_is_asked_about() {
    let dir = folder("saveas");
    let first = dir.join("first.eh3d");
    foreign(&first);
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&first));
    assert!(w.run_job(Job::OpenImage, &file(&dir, "plate.svg", OUTLINE)));
    assert_eq!(w.suite_save(), Step::Done);
    let second = dir.join("second.eh3d");
    assert_eq!(w.suite_save_as(&second), Step::Done);
    assert_eq!(others(&second), others(&first));
    assert_eq!(fs::read(&second).unwrap(), fs::read(&first).unwrap());
    assert_eq!(w.suite.file.as_deref(), Some(second.as_path()));

    let theirs = dir.join("theirs.eh3d");
    foreign(&theirs);
    let bytes = fs::read(&theirs).unwrap();
    assert_eq!(w.suite_save_as(&theirs), Step::Asked);
    assert_eq!(warned(&w), [S::WarnForeign]);
    assert_eq!(fs::read(&theirs).unwrap(), bytes);
    w.suite_cancel();
    assert!(w.suite.pending.is_none());
    assert_eq!(w.suite_confirm(), Step::Refused);
    assert_eq!(fs::read(&theirs).unwrap(), bytes);
    let kept = others(&theirs);
    assert!(w.run_job(Job::SuiteSaveAs, &theirs));
    assert_eq!(w.suite_confirm(), Step::Done);
    assert_eq!(others(&theirs), kept);
    assert_eq!(w.suite.file.as_deref(), Some(theirs.as_path()));
}

#[test]
fn a_branch_that_changed_or_is_signed_is_asked_about_and_the_signature_is_told() {
    let dir = folder("signed");
    let project = dir.join("job.eh3d");
    let mut w = window_with_drawing(&dir);
    assert_eq!(w.suite_save_as(&project), Step::Done);

    // another window writes the branch
    let inputs = Inputs {
        drawing: Some(file(&dir, "other.svg", OTHER).display().to_string()),
        ..Inputs::default()
    };
    eh3dfile::save(
        &project,
        &inputs,
        &Identity::default(),
        &ReadOptions::default(),
    )
    .unwrap();
    let bytes = fs::read(&project).unwrap();
    assert_eq!(w.suite_save(), Step::Asked);
    assert!(warned(&w).contains(&S::WarnChanged));
    assert_eq!(fs::read(&project).unwrap(), bytes);
    assert_eq!(w.suite_confirm(), Step::Done);

    let key = Ed25519Signer::from_seed(&[9; 32]);
    Project::open(&project, &OpenOptions::default())
        .unwrap()
        .sign_branch("laser", &key, &SaveOptions::default())
        .unwrap();
    w.suite_refresh();
    assert!(w
        .suite_banner()
        .iter()
        .any(|(line, attention)| *attention && line.contains("is signed")));
    assert!(w.compute(), "{:?}", w.status);
    let bytes = fs::read(&project).unwrap();
    assert_eq!(w.suite_save(), Step::Asked);
    assert!(warned(&w).contains(&S::SignedBranch));
    assert_eq!(fs::read(&project).unwrap(), bytes);
    assert_eq!(w.suite_confirm(), Step::Done);
    assert!(
        words(&w).contains(&S::NoticeBranchSignature),
        "{:?}",
        w.suite
    );
    let view = suitecore::view(&project, "laser").unwrap();
    assert!(!view.branch("laser").unwrap().signed);
}

#[test]
fn a_file_taken_from_cad_is_told_as_out_of_date_and_a_save_keeps_its_reference() {
    let dir = folder("take");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let mut w = Window::new(Lang::En);
    assert_eq!(w.suite_take("cad", "outline.svg"), Step::Refused);
    assert!(w.suite_open(&project));
    let view = w.suite.view.clone().unwrap();
    assert!(view
        .takeable
        .contains(&("cad".to_owned(), "outline.svg".to_owned())));
    assert_eq!(w.suite_take("cad", "outline.svg"), Step::Done);
    assert_eq!(said(&w), S::Taken);
    assert_eq!(w.vector.as_ref().unwrap().name, "outline.svg");
    write_branch(&project, "cad", &[("outline.svg", OTHER.as_bytes())]);
    w.suite_refresh();
    assert!(
        w.suite_banner().iter().any(|(line, attention)| *attention
            && line.starts_with("OUT OF DATE: laser was derived from cad")),
        "{:?}",
        w.suite_banner()
    );
    let view = w.suite.view.clone().unwrap();
    let state = suitecore::state_text(view.branch("laser").unwrap(), "en");
    assert_eq!(state, "out of date: cad has changed");
    assert_eq!(w.suite_save(), Step::Done);
    assert_eq!(said(&w), S::NothingNew);
    assert_eq!(
        eh3dfile::held(&project).unwrap().drawing.as_deref(),
        Some("taken/cad/outline.svg")
    );
    // taking it again brings it up to date
    assert_eq!(w.suite_take("cad", "outline.svg"), Step::Done);
    assert!(w.suite.view.as_ref().unwrap().stale.is_empty());
}

#[test]
fn an_import_keeps_the_original_and_a_branch_is_extracted_without_writing_over() {
    let dir = folder("import");
    let source = file(&dir, "part.svg", OTHER);
    let mut w = window_with_drawing(&dir);
    assert_eq!(w.suite_import(&source), Step::Refused);
    let project = dir.join("job.eh3d");
    assert_eq!(w.suite_save_as(&project), Step::Done);
    assert_eq!(w.suite_import(&source), Step::Done, "{:?}", w.status);
    assert_eq!(said(&w), S::Imported);
    assert_eq!(words(&w).first(), Some(&S::Original));
    assert_eq!(w.vector.as_ref().unwrap().name, "part.svg");
    let held = eh3dfile::held(&project).unwrap();
    assert_eq!(held.files["origin/part.svg"], OTHER.as_bytes());

    w.suite.extract_branch = "laser".to_owned();
    assert_eq!(w.suite_extract_name(), "job-laser");
    let out = dir.join("job-laser");
    assert!(w.run_job(Job::SuiteExtract, &out), "{:?}", w.status);
    assert_eq!(said(&w), S::Extracted);
    assert_eq!(
        fs::read(out.join("origin/part.svg")).unwrap(),
        OTHER.as_bytes()
    );
    fs::write(out.join("origin/part.svg"), "mine").unwrap();
    assert!(!w.suite_extract("laser", &out));
    assert_eq!(fs::read(out.join("origin/part.svg")).unwrap(), b"mine");
}

/// Keys that this version does not know in the files of a project are told, left out and written back; the same keys in a file of the
/// person refuse it, and a known key with a bad value refuses both.
fn keys_of_a_newer_version_are_told_and_stay_in_the_project_only() {
    let cfg = "viewer.later_mb = 3\n[interlocks]\nlater = on\n[machine]\nmax_power_percent = 90\n";
    let library = "[material ply]\nlater = 1\npower = 30\n";
    let objects =
        "[objects]\nlater = 1\n\n[object a]\npower = 20\nglow = 2\n\n[object b]\nglow = 3\n";
    assert!(vconfig::parse(cfg).is_err());
    assert!(materials::parse(library).is_err());
    assert!(objects::parse(objects).is_err());
    assert_eq!(vconfig::parse_project(cfg).unwrap().1.len(), 2);
    assert!(vconfig::parse_project("[machine]\nmax_power_percent = 500\n").is_err());
    assert!(vconfig::parse_project("[later]\nx = 1\n").is_err());
    let (read, told) = objects::parse_project(objects).unwrap();
    assert_eq!((read.overrides.len(), told.len()), (1, 3));
    let (again, told) = objects::parse_project(&objects::to_project_text(&read)).unwrap();
    assert_eq!((again, told.len()), (read, 3));

    let dir = folder("newer");
    let project = dir.join("job.eh3d");
    foreign(&project);
    write_branch(
        &project,
        "laser",
        &[
            ("settings/laser.cfg", cfg.as_bytes()),
            ("settings/materials.cfg", library.as_bytes()),
            ("settings/objects.cfg", objects.as_bytes()),
            (
                "laser.json",
                br#"{"schema":1,"settings":"settings/laser.cfg","materials":"settings/materials.cfg","objects":"settings/objects.cfg"}"#,
            ),
        ],
    );
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&project), "{:?}", w.status);
    assert_eq!(w.settings.machine.max_power_percent, 90.0);
    let warnings = w.suite.extra.join("\n");
    for key in [
        "viewer.later_mb",
        "'later'",
        "'glow'",
        "settings/objects.cfg",
    ] {
        assert!(warnings.contains(key), "{key}: {warnings}");
    }
    let copy = dir.join("copy.eh3d");
    assert_eq!(w.suite_save_as(&copy), Step::Done, "{:?}", w.status);
    let saved = eh3dfile::held(&copy).unwrap();
    assert_eq!(saved.files["settings/laser.cfg"], cfg.as_bytes());
    assert_eq!(saved.files["settings/materials.cfg"], library.as_bytes());
    let kept = String::from_utf8(saved.files["settings/objects.cfg"].clone()).unwrap();
    assert!(kept.contains("glow = 2") && kept.contains("glow = 3") && kept.contains("later = 1"));
    let inputs = Inputs {
        config: Some(file(&dir, "mine.cfg", cfg).display().to_string()),
        ..Inputs::default()
    };
    let refused = eh3dfile::save(
        &dir.join("no.eh3d"),
        &inputs,
        &Identity::default(),
        &ReadOptions::default(),
    );
    assert!(refused.is_err() && !dir.join("no.eh3d").exists());
}

#[test]
fn a_project_never_loosens_the_limits_of_the_person_and_no_token_goes_into_one() {
    a_project_only_tightens_the_scale_the_passes_the_live_range_and_the_limits_of_reading();
    a_project_does_not_loosen_a_limit_typed_in_the_window();
    the_files_of_a_project_keep_the_size_limits_of_files_on_disk();
    no_secret_of_the_server_goes_into_a_project();
    keys_of_a_newer_version_are_told_and_stay_in_the_project_only();
    let dir = folder("limits");
    let theirs = file(
        &dir,
        "theirs.cfg",
        "[machine]\nmax_power_percent = 90\nmax_speed_mm_min = 20000\n[server]\nserver_address = 10.0.0.9:18200\n",
    );
    let project = dir.join("job.eh3d");
    let inputs = Inputs {
        config: Some(theirs.display().to_string()),
        ..Inputs::default()
    };
    eh3dfile::save(
        &project,
        &inputs,
        &Identity::default(),
        &ReadOptions::default(),
    )
    .unwrap();
    let mine = file(&dir, "mine.cfg", "[machine]\nmax_power_percent = 50\n");
    let mut w = Window::new(Lang::En);
    assert!(w.run_job(Job::OpenConfig, &mine));
    assert_eq!(w.suite.settings, Source::Chosen);
    let address = w.settings.server.clone();
    assert!(w.suite_open(&project), "{:?}", w.status);
    assert_eq!(w.settings.machine.max_power_percent, 50.0);
    assert_eq!(w.settings.machine.max_speed_mm_min, 20000.0);
    assert!(w.settings.server == address);
    assert!(words(&w).contains(&S::LimitsKept));
    assert!(matches!(w.suite.settings, Source::Kept(_)));
    // the settings of the project stay in it as they were, and those of the person come back with another project
    let bytes = fs::read(&project).unwrap();
    assert_eq!(w.suite_save(), Step::Done);
    assert_eq!(fs::read(&project).unwrap(), bytes);
    let empty = dir.join("empty.eh3d");
    foreign(&empty);
    assert!(w.suite_open(&empty));
    assert_eq!(w.settings.machine.max_speed_mm_min, 30000.0);
    assert_eq!(w.settings.machine.max_power_percent, 50.0);
    assert_eq!(w.suite.settings, Source::Nothing);

    // a settings file the window read by itself stays out, and so does one with a token
    let mut quiet = window_with_drawing(&dir);
    assert!(quiet.load_config(&mine));
    assert_eq!(quiet.suite_save_as(&dir.join("quiet.eh3d")), Step::Done);
    assert_eq!(
        eh3dfile::held(&dir.join("quiet.eh3d")).unwrap().settings,
        None
    );
    let sample = ["abc", "123"].concat();
    let with_token = file(
        &dir,
        "token.cfg",
        &format!("[server]\nserver_token = {sample}\n"),
    );
    assert!(quiet.run_job(Job::OpenConfig, &with_token));
    assert_eq!(quiet.suite_save_as(&dir.join("token.eh3d")), Step::Done);
    assert!(words(&quiet).contains(&S::SettingsWithToken));
    assert_eq!(
        eh3dfile::held(&dir.join("token.eh3d")).unwrap().settings,
        None
    );
}

#[test]
fn the_air_boxes_are_saved_with_the_project_and_an_older_one_reads_the_same() {
    let dir = folder("air");
    let project = dir.join("job.eh3d");
    let mut w = window_with_drawing(&dir);
    assert_eq!(w.suite_save_as(&project), Step::Done);
    // a project with no choice holds no file of them, as before
    assert_eq!(eh3dfile::held(&project).unwrap().air, None);
    let mut again = Window::new(Lang::En);
    assert!(again.suite_open(&project), "{:?}", again.status);
    assert!(!again.rows[0].air);

    w.set_layer_air(0, true);
    assert_eq!(w.suite_save(), Step::Done, "{:?}", w.status);
    let held = eh3dfile::held(&project).unwrap();
    assert_eq!(held.air.as_deref(), Some("settings/air.json"));
    assert_eq!(held.files["settings/air.json"], br##"{"#000000":true}"##);
    let mut again = Window::new(Lang::En);
    assert!(again.suite_open(&project), "{:?}", again.status);
    assert!(again.rows[0].air);
    // saving what was opened changes nothing
    let bytes = fs::read(&project).unwrap();
    assert_eq!(again.suite_save(), Step::Done);
    assert_eq!(said(&again), S::NothingNew);
    assert_eq!(fs::read(&project).unwrap(), bytes);

    // a box that is cleared again is kept as cleared
    again.set_layer_air(0, false);
    assert_eq!(again.suite_save(), Step::Done, "{:?}", again.status);
    let mut last = Window::new(Lang::En);
    assert!(last.suite_open(&project), "{:?}", last.status);
    assert!(!last.rows[0].air);
}

#[test]
fn a_damaged_project_leaves_the_window_as_it_was() {
    let dir = folder("damaged");
    let junk = file(&dir, "junk.eh3d", "not a project");
    let mut w = window_with_drawing(&dir);
    assert!(!w.suite_open(&junk));
    assert!(matches!(w.status, Status::Failed(_)));
    assert!(w.vector.is_some() && w.suite.file.is_none());
    assert!(!w.open_dropped(&junk));
    assert_eq!(w.suite_save_as(&junk), Step::Refused);
    assert_eq!(fs::read(&junk).unwrap(), b"not a project");
}

#[test]
fn a_project_another_program_saved_is_not_written_over_and_can_be_read_again_or_saved_apart() {
    let dir = folder("changed");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&project));
    assert!(w.run_job(Job::OpenImage, &file(&dir, "plate.svg", OUTLINE)));
    saved_by_another(&project);
    // looking at it again for the bar is not reading the work again
    w.suite_refresh();
    let bytes = fs::read(&project).unwrap();
    assert_eq!(w.suite_save(), Step::Refused);
    assert_eq!(said(&w), S::ChangedOnDisk);
    assert!(w.status.is_problem());
    assert_eq!(w.suite.changed.as_deref(), Some(project.as_path()));
    assert!(w.suite.pending.is_none());
    assert_eq!(fs::read(&project).unwrap(), bytes);
    // under another name the work is saved beside what the other program saved
    let apart = dir.join("mine.eh3d");
    assert_eq!(w.suite_save_as(&apart), Step::Done);
    assert!(w.suite.changed.is_none());
    assert_eq!(others(&apart), others(&project));
    assert_eq!(fs::read(&project).unwrap(), bytes);
    // reading the project again lets it be saved
    assert!(w.suite_open(&project));
    assert!(w.run_job(Job::OpenImage, &dir.join("plate.svg")));
    assert_eq!(w.suite_save(), Step::Done);
}

#[test]
fn a_save_by_another_program_while_a_question_waits_refuses_the_agreed_write() {
    let dir = folder("while");
    let theirs = dir.join("theirs.eh3d");
    foreign(&theirs);
    let mut w = window_with_drawing(&dir);
    assert_eq!(w.suite_save_as(&theirs), Step::Asked);
    saved_by_another(&theirs);
    let bytes = fs::read(&theirs).unwrap();
    assert_eq!(w.suite_confirm(), Step::Refused);
    assert_eq!(said(&w), S::ChangedOnDisk);
    assert_eq!(fs::read(&theirs).unwrap(), bytes);
    // read again, and the file is the one of the window
    assert!(w.suite_reopen());
    assert!(w.suite.changed.is_none());
    assert_eq!(w.suite.file.as_deref(), Some(theirs.as_path()));
    assert!(!w.suite_reopen());
}

#[test]
fn a_take_and_an_import_do_not_write_over_what_another_program_saved() {
    let dir = folder("bring");
    let project = dir.join("job.eh3d");
    foreign(&project);
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&project));
    saved_by_another(&project);
    let bytes = fs::read(&project).unwrap();
    assert_eq!(w.suite_take("cad", "outline.svg"), Step::Refused);
    assert_eq!(said(&w), S::ChangedOnDisk);
    assert_eq!(
        w.suite_import(&file(&dir, "other.svg", OTHER)),
        Step::Refused
    );
    assert_eq!(said(&w), S::ChangedOnDisk);
    assert_eq!(fs::read(&project).unwrap(), bytes);
    w.suite_dismiss_changed();
    assert!(w.suite.changed.is_none());
}

/// A project that holds these settings, saved by the writer of the program.
fn project_with(dir: &Path, name: &str, settings: &str) -> PathBuf {
    let config = file(dir, &format!("{name}.cfg"), settings);
    let project = dir.join(format!("{name}.eh3d"));
    let inputs = Inputs {
        config: Some(config.display().to_string()),
        ..Inputs::default()
    };
    eh3dfile::save(
        &project,
        &inputs,
        &Identity::default(),
        &ReadOptions::default(),
    )
    .unwrap();
    project
}

fn a_project_only_tightens_the_scale_the_passes_the_live_range_and_the_limits_of_reading() {
    let dir = folder("tighten");
    let loose = project_with(
        &dir,
        "loose",
        "[machine]\ns_max = 100000\nmax_passes = 1000\n[live]\npower_min_percent = 1\npower_max_percent = 200\nspeed_min_percent = 1\nspeed_max_percent = 200\n[limits]\nmax_file_bytes = 1073741824\nmax_depth = 1000\nmax_nodes = 50000000\nmax_points = 100000000\nmax_ms = 600000\n[order]\ntwo_opt_budget = 10000000000\n[hatch]\nmax_lines = 10000000\n",
    );
    let mut w = Window::new(Lang::En);
    let before = w.settings.clone();
    assert!(w.suite_open(&loose), "{:?}", w.status);
    assert_eq!(w.settings.machine.s_max, before.machine.s_max);
    assert_eq!(w.settings.machine.max_passes, before.machine.max_passes);
    assert_eq!(w.settings.live, before.live);
    assert_eq!(w.settings.read.limits, before.read.limits);
    assert_eq!(w.settings.two_opt_budget, before.two_opt_budget);
    assert_eq!(w.settings.max_hatch_lines, before.max_hatch_lines);

    // what the project holds tighter than the person stays
    let tight = project_with(
        &dir,
        "tight",
        "[machine]\ns_max = 255\nmax_passes = 2\n[live]\npower_max_percent = 60\nspeed_min_percent = 80\n[limits]\nmax_nodes = 100\n",
    );
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&tight), "{:?}", w.status);
    // `s_max` is the `$30` of the controller of the person, not a limit: theirs is kept
    assert_eq!(w.settings.machine.s_max, before.machine.s_max);
    assert_eq!(w.settings.machine.max_passes, 2);
    assert_eq!(w.settings.live.power_max_percent, 60.0);
    assert_eq!(w.settings.live.speed_min_percent, 80.0);
    assert_eq!(w.settings.read.limits.max_nodes, 100);
}

fn a_project_does_not_loosen_a_limit_typed_in_the_window() {
    let dir = folder("typed");
    let loose = project_with(
        &dir,
        "loose",
        "[machine]\nmax_power_percent = 100\nmax_speed_mm_min = 30000\ns_max = 1000\n",
    );
    let mut w = Window::new(Lang::En);
    for (key, text) in [
        (Key::MaxPower, "20"),
        (Key::MaxSpeed, "900"),
        (Key::SMax, "255"),
    ] {
        let i = w.fields.iter().position(|f| f.key == key).unwrap();
        w.set_field(i, text.to_owned());
    }
    assert!(w.suite_open(&loose), "{:?}", w.status);
    assert_eq!(w.limits().unwrap(), (20.0, 900.0));
    let smax = w.fields.iter().find(|f| f.key == Key::SMax).unwrap();
    assert_eq!(smax.text, "255");
}

fn the_files_of_a_project_keep_the_size_limits_of_files_on_disk() {
    let dir = folder("sizes");
    let comment = |bytes: usize| format!("#{}\n", "x".repeat(99)).repeat(bytes / 101 + 1);
    let cases: [(&str, &str, usize); 3] = [
        ("settings", "settings/laser.cfg", 1 << 20),
        ("materials", "settings/materials.cfg", 1 << 20),
        ("objects", "settings/objects.cfg", 256 << 10),
    ];
    for (what, rel, limit) in cases {
        let big = file(&dir, &format!("{what}.cfg"), &comment(limit));
        let project = dir.join(format!("{what}.eh3d"));
        let path = Some(big.display().to_string());
        let mut inputs = Inputs::default();
        match what {
            "settings" => inputs.config = path,
            "materials" => inputs.materials = path,
            _ => inputs.objects = path,
        }
        eh3dfile::save(
            &project,
            &inputs,
            &Identity::default(),
            &ReadOptions::default(),
        )
        .unwrap();
        let mut w = Window::new(Lang::En);
        assert!(!w.suite_open(&project), "{rel} over its limit was read");
    }
}

fn no_secret_of_the_server_goes_into_a_project() {
    let dir = folder("secrets");
    let sample = ["made", "up"].concat();
    for (n, line) in [
        format!("[server]\nserver_station_key = eh3dst_{sample}\n"),
        format!("[server]\n# server_token = {sample}\n"),
        format!("[server]\n;; SERVER_STATION_KEY=eh3dst_{sample}\n"),
    ]
    .iter()
    .enumerate()
    {
        let config = file(&dir, &format!("{n}.cfg"), line);
        let project = dir.join(format!("{n}.eh3d"));
        let inputs = Inputs {
            config: Some(config.display().to_string()),
            ..Inputs::default()
        };
        let refused = eh3dfile::save(
            &project,
            &inputs,
            &Identity::default(),
            &ReadOptions::default(),
        )
        .unwrap_err();
        assert!(!refused.contains(&sample), "{refused}");
        assert!(!project.exists(), "{line}");

        let mut w = window_with_drawing(&dir);
        assert!(w.run_job(Job::OpenConfig, &config), "{:?}", w.status);
        let saved = dir.join(format!("window-{n}.eh3d"));
        assert_eq!(w.suite_save_as(&saved), Step::Done);
        assert!(words(&w).contains(&S::SettingsWithToken), "{line}");
        assert_eq!(eh3dfile::held(&saved).unwrap().settings, None);
    }
}

#[test]
fn a_project_never_names_a_file_of_macros_or_a_book_of_presets_for_the_window() {
    let dir = folder("named_files");
    let project = project_with(
        &dir,
        "named",
        "[macros]\nfile = theirs.txt\n[presets]\nbook = theirs.cfg\n",
    );
    let mut w = Window::new(Lang::En);
    assert!(w.suite_open(&project), "{:?}", w.status);
    assert_eq!(w.settings.macros_file, "");
    assert_eq!(w.settings.presets_book, "default");
    assert!(w.macro_list.is_empty() && w.macro_note.is_none());
    assert_eq!(w.presets_pane.kept, None);
}

#[test]
fn a_project_leaves_the_default_book_of_the_person_where_it_is() {
    let dir = folder("default_book");
    let project = project_with(&dir, "named", "[presets]\nbook = theirs.cfg\n");
    let mut w = Window::new(Lang::En);
    w.set_book_home(Some(dir.join("mine")));
    assert!(w.suite_open(&project), "{:?}", w.status);
    assert_eq!(w.settings.presets_book, "default");
    assert!(!dir.join("theirs.cfg").exists());
    assert!(!dir.join("mine").exists(), "nothing is written by opening");
}
