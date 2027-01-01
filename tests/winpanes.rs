// =============================================================================
// EH3D-PHOENIX-LASER - tests/winpanes.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The presets linked to the layers, the live adjustment and the journal of the jobs in the window, without a screen: a preset is copied or linked into the table of layers with the limits of
//! the boxes holding, a change of a preset reaches the layers linked to it or none, a value is raised by the live adjustment only when the settings allow it and the raise is confirmed, and
//! the journal never writes over a file that is not a journal. Drawings written for the tests; nothing is burnt.

use std::fs;
use std::path::PathBuf;

use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::window::{Key, LayerField, Window};
use eh3d_phoenix_laser::winpresets::LinkState;
use eh3d_phoenix_laser::{panels, userkeys, vconfig};

const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"><rect id=\"a\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"20\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/></svg>";

fn folder(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("winpanes_{tag}_{}", std::process::id()));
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
    assert!(!w.rows.is_empty());
    (w, dir)
}

fn row_power(w: &Window) -> String {
    w.rows[0].fields[LayerField::Power as usize].clone()
}

fn set_box(w: &mut Window, key: Key, text: &str) {
    let at = w.fields.iter().position(|f| f.key == key).unwrap();
    w.set_field(at, text.to_string());
}

/// A window with a preset made from the first layer (power 30, speed 600, one pass).
fn with_preset(tag: &str) -> (Window, PathBuf) {
    let (mut w, dir) = open(tag);
    w.set_layer_field(0, LayerField::Power, "30".to_string());
    w.set_layer_field(0, LayerField::Speed, "600".to_string());
    w.set_layer_field(0, LayerField::Passes, "1".to_string());
    w.presets_pane.new_name = "birch".to_string();
    w.presets_pane.new_material = "wood/birch-plywood".to_string();
    assert!(w.preset_from_row(0), "{:?}", w.presets_pane.notes);
    (w, dir)
}

#[test]
fn a_preset_is_made_from_a_layer_and_a_name_is_taken_only_once() {
    let (mut w, _) = with_preset("make");
    assert_eq!(w.presets_pane.book.presets.len(), 1);
    let p = &w.presets_pane.book.presets[0];
    assert_eq!(
        (p.power_percent, p.speed_mm_min, p.passes),
        (30.0, 600.0, 1)
    );
    // it was not tried on a machine, and says so
    assert!(!p.verified && p.warning(Lang::En).is_some());
    assert_eq!(w.presets_pane.values, ["30", "600", "1"]);
    assert!(!w.preset_from_row(0));
    assert!(w.presets_pane.refused);
    assert_eq!(w.presets_pane.book.presets.len(), 1);
    // no name, no preset
    w.presets_pane.new_name = String::new();
    assert!(!w.preset_from_row(0));
}

#[test]
fn a_layer_is_given_a_preset_by_copy_or_by_link_and_shows_how_it_stands() {
    let (mut w, _) = with_preset("give");
    assert_eq!(w.link_state(0), LinkState::Free);
    w.set_layer_field(0, LayerField::Power, "10".to_string());
    assert!(w.preset_give(0, false), "{:?}", w.presets_pane.notes);
    assert_eq!(row_power(&w), "30");
    assert_eq!(w.link_state(0), LinkState::Copy);
    w.set_layer_field(0, LayerField::Power, "10".to_string());
    assert!(w.preset_give(0, true));
    assert_eq!(w.link_state(0), LinkState::Linked);
    assert_eq!(w.preset_of_row(0).as_deref(), Some("birch"));
    // the warning of a preset nobody tried comes with the link
    assert!(w.presets_pane.notes.iter().any(|n| n.contains("birch")));
    // a box changed by hand is told, and the links taken up again bring the values back
    w.set_layer_field(0, LayerField::Power, "12".to_string());
    assert_eq!(w.link_state(0), LinkState::Changed);
    assert!(w.presets_apply_links(), "{:?}", w.presets_pane.notes);
    assert_eq!(row_power(&w), "30");
    assert_eq!(w.link_state(0), LinkState::Linked);
    // a cut link keeps the values and follows no more
    assert!(w.preset_unlink(0));
    assert_eq!(w.link_state(0), LinkState::Copy);
    assert!(!w.preset_unlink(0));
}

#[test]
fn a_change_of_a_preset_reaches_the_linked_layer_or_nothing_changes() {
    let (mut w, _) = with_preset("change");
    set_box(&mut w, Key::MaxPower, "55");
    assert!(w.preset_give(0, true), "{:?}", w.presets_pane.notes);
    w.presets_pane.values = ["25".to_string(), "700".to_string(), "2".to_string()];
    assert!(w.preset_change(), "{:?}", w.presets_pane.notes);
    assert_eq!(row_power(&w), "25");
    assert_eq!(w.rows[0].fields[LayerField::Passes as usize], "2");
    assert_eq!(w.link_state(0), LinkState::Linked);
    // a power over the limit of the machine is refused as a whole: the preset and the layer stay
    w.presets_pane.values = ["60".to_string(), "700".to_string(), "2".to_string()];
    assert!(!w.preset_change());
    assert!(w.presets_pane.refused);
    assert_eq!(row_power(&w), "25");
    assert_eq!(w.presets_pane.book.presets[0].power_percent, 25.0);
    // a box that is not a number changes nothing either
    w.presets_pane.values = ["x".to_string(), "700".to_string(), "2".to_string()];
    assert!(!w.preset_change());
    assert_eq!(w.presets_pane.book.presets[0].power_percent, 25.0);
}

#[test]
fn the_book_is_written_to_its_own_file_and_never_over_another_one() {
    let (mut w, dir) = with_preset("file");
    let book = dir.join("book.cfg");
    assert!(w.book_save(&book), "{:?}", w.presets_pane.notes);
    assert!(book.is_file());
    // the file of the book may be written again, a file that is another one never
    assert!(w.book_save(&book));
    let other = dir.join("two.svg");
    let before = fs::read(&other).unwrap();
    assert!(!w.book_save(&other));
    assert_eq!(fs::read(&other).unwrap(), before);
    // read back in a window of its own
    let (mut again, _) = open("file_again");
    assert!(again.book_load(&book), "{:?}", again.presets_pane.notes);
    assert_eq!(again.presets_pane.book, w.presets_pane.book);
    assert_eq!(again.presets_pane.values, ["30", "600", "1"]);
    // a text that is not a book is refused and the book in use stays
    let junk = dir.join("junk.cfg");
    fs::write(&junk, "[preset x]\npower = banana\n").unwrap();
    assert!(!again.book_load(&junk));
    assert_eq!(again.presets_pane.book, w.presets_pane.book);
    assert!(!again.book_load(&dir.join("not_there.cfg")));
}

#[test]
fn the_live_adjustment_only_lowers_unless_the_settings_let_it_raise() {
    let (mut w, _) = open("live");
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    assert!(!w.live_may_raise());
    w.live_pane.power_text = "50".to_string();
    w.live_pane.speed_text = "80".to_string();
    let view = w.live_view().unwrap();
    assert!(view.is_ok() && !view.raises());
    assert!(w.live_apply());
    assert_eq!(row_power(&w), "10");
    assert_eq!(w.rows[0].fields[LayerField::Speed as usize], "800");
    // what was asked is the new hundred percent
    assert_eq!(w.live_pane.power_text, "100");
    // more than the program has is held at what the program has, and is no raise
    w.live_pane.power_text = "150".to_string();
    let view = w.live_view().unwrap();
    assert!(!view.raises());
    assert!(w.live_apply());
    assert_eq!(row_power(&w), "10");
    // nothing can be confirmed when the settings do not allow a raise
    assert!(!w.live_confirm());
    // a percent that is not a number writes nothing
    w.live_pane.power_text = "abc".to_string();
    assert!(!w.live_apply());
    assert_eq!(row_power(&w), "10");
}

#[test]
fn a_raise_needs_the_settings_the_confirmation_and_stays_under_the_limits() {
    let (mut w, _) = open("raise");
    w.settings.live.power_max_percent = 150.0;
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    assert!(w.live_may_raise());
    w.live_pane.power_text = "120".to_string();
    assert!(w.live_view().unwrap().raises());
    // not written until it is confirmed
    assert!(!w.live_apply());
    assert_eq!(row_power(&w), "20");
    assert!(w.live_confirm());
    assert!(w.live_confirmed());
    // a different percent loses the confirmation
    w.live_pane.power_text = "130".to_string();
    assert!(!w.live_confirmed());
    assert!(!w.live_apply());
    assert!(w.live_confirm());
    assert!(w.live_apply(), "{:?}", w.live_pane.note);
    assert_eq!(row_power(&w), "26");
    // the limit of the boxes holds over the range: nothing goes over the power of the machine
    set_box(&mut w, Key::MaxPower, "30");
    w.live_pane.power_text = "150".to_string();
    let view = w.live_view().unwrap();
    let held = view.power.unwrap();
    assert!(held.value <= 30.0 + 1e-9, "{held:?}");
}

#[test]
fn the_journal_notes_the_program_that_was_worked_out_and_is_never_written_over_a_file_that_is_not_one(
) {
    let (mut w, dir) = open("journal");
    let log = dir.join("jobs.journal");
    w.journal_pane.file_text = log.display().to_string();
    // nothing worked out, nothing noted
    assert!(!w.journal_add());
    assert!(!log.exists());
    assert!(w.compute(), "{:?}", w.status);
    w.journal_pane.material = "birch".to_string();
    w.journal_pane.who = "me".to_string();
    assert!(w.journal_add(), "{:?}", w.journal_pane.message);
    assert_eq!(w.journal_pane.entries.len(), 1);
    assert!(w.journal_has_program());
    assert!(w.journal_add());
    assert_eq!(w.journal_pane.entries.len(), 2);
    // read back by another window
    let mut other = Window::new(Lang::En);
    other.journal_pane.file_text = log.display().to_string();
    assert!(other.journal_load());
    assert_eq!(other.journal_pane.entries.len(), 2);
    assert_eq!(other.journal_pane.entries[0].who, "me");
    // a box with a line break is refused
    w.journal_pane.note = "a\nb".to_string();
    assert!(!w.journal_add());
    assert_eq!(w.journal_pane.entries.len(), 2);
    w.journal_pane.note = String::new();
    // a change of a box makes the program old: it is not noted until it is worked out again
    w.set_layer_field(0, LayerField::Power, "5".to_string());
    assert!(!w.journal_add());
    // a file that is not a journal is left as it is
    let notes = dir.join("notes.txt");
    fs::write(&notes, "shopping list\n").unwrap();
    assert!(w.compute());
    w.journal_pane.file_text = notes.display().to_string();
    assert!(!w.journal_add());
    assert_eq!(fs::read_to_string(&notes).unwrap(), "shopping list\n");
    assert!(!w.journal_load());
}

#[test]
fn the_window_repeats_the_drawing_in_a_grid_and_goes_back_to_one_copy() {
    let (mut w, _) = open("grid");
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    assert!(w.compute(), "{:?}", w.status);
    let one = w.done.as_ref().unwrap().gcode.clone();
    w.shop.grid = ["2".to_string(), "3".to_string(), "5".to_string()];
    assert!(w.repeat_drawing(), "{:?}", w.status);
    assert_eq!(w.rows[0].shapes, 12);
    // what was typed in the table stays, and the program is the one of the whole grid
    assert_eq!(row_power(&w), "20");
    assert!(w.compute(), "{:?}", w.status);
    assert!(w.done.as_ref().unwrap().gcode.len() > one.len() * 3);
    // a second grid starts from one copy of the file, not from the grid
    assert!(w.repeat_drawing());
    assert_eq!(w.rows[0].shapes, 12);
    assert!(w.repeat_undo(), "{:?}", w.status);
    assert_eq!(w.rows[0].shapes, 2);
    assert!(w.compute(), "{:?}", w.status);
    assert_eq!(w.done.as_ref().unwrap().gcode, one);
    // a box that is not a count or a grid too large changes nothing
    for bad in [
        ["0", "1", "1"],
        ["1", "1", "1"],
        ["x", "2", "1"],
        ["2", "2", "-1"],
    ] {
        w.shop.grid = bad.map(str::to_string);
        assert!(!w.repeat_drawing(), "{bad:?}");
        assert!(w.shop.repeated.is_none());
        assert_eq!(w.rows[0].shapes, 2);
    }
}

#[test]
fn the_passes_of_the_window_are_written_into_the_settings_file_and_nothing_else_changes() {
    let (mut w, dir) = open("passes");
    w.shop.new_label = "outline".to_string();
    assert!(w.add_pass(), "{:?}", w.status);
    // no settings file, nothing to write into
    assert!(!w.save_passes());
    let config = dir.join("shop.cfg");
    let before = "# mine\r\n[machine]\r\nmax_power_percent = 80\r\n[layer #00ff00]\r\npower = 10\r\n[sublayer #00ff00/keep]\r\npower = 11\r\n";
    fs::write(&config, before).unwrap();
    assert!(w.load_config(&config), "{:?}", w.status);
    w.shop.new_label = "outline".to_string();
    if w.shop.passes.is_empty() {
        assert!(w.add_pass(), "{:?}", w.status);
    }
    w.set_pass_field(0, 0, "33".to_string());
    assert!(w.save_passes(), "{:?}", w.status);
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.starts_with(before), "{text}");
    assert!(
        text.contains("[layer #ff0000]\r\n") && text.contains("[sublayer #ff0000/outline]\r\n")
    );
    // written again, the section is replaced and not doubled
    w.set_pass_field(0, 0, "44".to_string());
    assert!(w.save_passes(), "{:?}", w.status);
    let text = fs::read_to_string(&config).unwrap();
    assert_eq!(text.matches("[sublayer #ff0000/outline]").count(), 1);
    let mut again = Window::new(Lang::En);
    assert!(again.open_vector(&dir.join("two.svg")));
    assert!(again.load_config(&config), "{:?}", again.status);
    assert_eq!(again.shop.passes.len(), 1);
    assert_eq!(again.shop.passes[0].fields[0], "44");
    // a pass over a limit of the file is refused and the file stays
    w.set_pass_field(0, 0, "95".to_string());
    assert!(!w.save_passes());
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    // a pass that was removed leaves the file too
    w.remove_pass(0);
    assert!(w.save_passes(), "{:?}", w.status);
    assert!(!fs::read_to_string(&config).unwrap().contains("/outline"));
}

#[test]
fn the_tabs_and_the_perforation_go_only_to_a_server_that_takes_them() {
    use eh3d_phoenix_laser::{server, svg, vconfig};
    let drawing = svg::read_svg(DRAWING.as_bytes(), &vconfig::Settings::default().read).unwrap();
    for (text, sent) in [
        ("tabs = 2\ntab_width = 3\n", "\"tabs\":2,\"tab_width_mm\":3"),
        (
            "perf_cut = 5\nperf_gap = 1\n",
            "\"perf_cut_mm\":5,\"perf_gap_mm\":1",
        ),
    ] {
        let s = vconfig::parse(&format!("[defaults]\n{text}")).unwrap();
        let (job, notes) = server::vector_job(&drawing, &s).unwrap();
        assert!(server::asks_bridges(&job, &s));
        assert!(!server::vector_request("m", "n", &job).contains(sent));
        assert!(notes.iter().any(|n| n.contains("not applied")), "{notes:?}");
        let (job, notes) = server::vector_job_for(&drawing, &s, true).unwrap();
        assert!(server::vector_request("m", "n", &job).contains(sent));
        assert!(
            !notes.iter().any(|n| n.contains("not applied")),
            "{notes:?}"
        );
        // an engraving takes none
        let s = vconfig::parse(&format!("[defaults]\nmode = engrave\n{text}")).unwrap();
        let (job, _) = server::vector_job_for(&drawing, &s, true).unwrap();
        assert!(!server::asks_bridges(&job, &s));
        assert!(!server::vector_request("m", "n", &job).contains(sent));
    }
    let s = vconfig::parse("[defaults]\ntabs = 2\nperf_cut = 5\nperf_gap = 1\n").unwrap();
    assert!(server::vector_job_for(&drawing, &s, true).is_err());
}

/// A follower of a long job on the stand-in of the server (the job is held at once, so that it is still there when the window asks to adjust it).
fn held_job(w: &mut Window, sim: &eh3d_phoenix_laser::server::sim::LaserSim) {
    use eh3d_phoenix_laser::server::{Conn, Follow};
    use eh3d_phoenix_laser::window::ServerJob;
    let mut link = eh3d_serverclient::Settings::default();
    link.set("server_address", "10.0.0.2:18200").unwrap();
    link.set("server_token", "op").unwrap();
    link.set("server_machine", "laser-1").unwrap();
    link.set("server_retries", "0").unwrap();
    let conn = Conn::over(
        eh3d_serverclient::Client::new(link, Box::new(sim.clone())),
        "laser-1",
        eh3d_serverclient::Lang::En,
    );
    let long = format!(
        "G21\nG90\nM4 S0\n{}M5\nM2\n",
        "G1 X1 Y1 S100 F600\n".repeat(50)
    );
    let f = Follow::start_over(conn, "long".to_string(), long);
    f.pause();
    w.server_job = Some(ServerJob(f));
    for _ in 0..400 {
        if w.server_held() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the job was not held: {:?}", w.server_lines());
}

fn answered(w: &Window) -> Result<String, String> {
    for _ in 0..400 {
        if let Some(a) = w.live_answer() {
            return a;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the server gave no answer to the adjustment");
}

#[test]
fn the_live_adjustment_is_sent_to_the_job_that_runs_with_a_confirmation_for_what_burns_more() {
    use eh3d_phoenix_laser::server::sim::LaserSim;
    let (mut w, _) = open("live-send");
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    // no job is followed: nothing is sent and the table is left as it is
    assert!(!w.live_send());
    assert!(w.live_pane.note.as_deref().unwrap().contains("no job"));
    let sim = LaserSim::new("op", "adm");
    sim.allow_adjust(100.0, 100.0);
    held_job(&mut w, &sim);
    // a lower power goes without a question
    w.live_pane.power_text = "50".to_string();
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).unwrap().contains("50 %"));
    assert_eq!(sim.adjusted(), (50.0, 100.0));
    assert_eq!(row_power(&w), "20", "the table is not written by a send");
    // a slower head burns more: it is confirmed first, even with the range of [live] ending at 100 %
    w.live_pane.speed_text = "80".to_string();
    assert!(!w.live_send());
    assert!(w.live_pane.note.as_deref().unwrap().contains("confirmed"));
    assert!(w.live_confirm());
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    // the server does not allow a slower head by default: it says so and the job is as it was
    let refused = answered(&w).unwrap_err();
    assert!(refused.contains("under the least"), "{refused}");
    assert_eq!(sim.adjusted(), (50.0, 100.0));
    assert!(w.server_active(), "a refusal does not stop the job");
    // a server that lets the speed go down takes it
    sim.allow_adjust(100.0, 50.0);
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    assert_eq!(sim.adjusted(), (50.0, 80.0));
    // a different percent loses the confirmation
    w.live_pane.speed_text = "70".to_string();
    assert!(!w.live_send());
    assert_eq!(sim.adjusted(), (50.0, 80.0));
}

#[test]
fn a_raise_sent_to_the_job_stays_under_every_limit_and_needs_the_settings_the_confirmation_and_the_server(
) {
    use eh3d_phoenix_laser::server::sim::LaserSim;
    let (mut w, _) = open("live-send-raise");
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    let sim = LaserSim::new("op", "adm");
    sim.allow_adjust(100.0, 100.0);
    held_job(&mut w, &sim);
    // with the default range a raise is held at what the program has and goes as 100 %
    w.live_pane.power_text = "150".to_string();
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    assert_eq!(sim.adjusted(), (100.0, 100.0));
    // a range over 100 % lets the window ask, after a confirmation, and the server still holds its own bound
    w.settings.live.power_max_percent = 150.0;
    w.live_pane.power_text = "120".to_string();
    assert!(!w.live_send());
    assert_eq!(sim.adjusted(), (100.0, 100.0));
    assert!(w.live_confirm());
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    let held = answered(&w).unwrap_err();
    assert!(held.contains("over the most"), "{held}");
    assert_eq!(sim.adjusted(), (100.0, 100.0));
    sim.allow_adjust(150.0, 100.0);
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    assert_eq!(sim.adjusted(), (120.0, 100.0));
    // the limit of the machine holds over the range and over what is asked: 25 % of full power is 125 % of a program of 20 %
    set_box(&mut w, Key::MaxPower, "25");
    w.live_pane.power_text = "150".to_string();
    assert!(w.live_confirm());
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    let (power, _) = sim.adjusted();
    assert!(
        power <= 125.0 && 20.0 * power / 100.0 <= 25.0 + 1e-9,
        "{power}"
    );
}

#[test]
fn the_percents_that_go_to_the_server_are_cut_so_that_no_limit_is_passed() {
    use eh3d_phoenix_laser::live::{Adjusted, Quantity};
    use eh3d_phoenix_laser::winlive::whole_percents;
    let made = |quantity, applied: f64| Adjusted {
        quantity,
        programmed: 30.0,
        asked_percent: applied,
        applied_percent: applied,
        value: 0.0,
        held: None,
    };
    // 40 % of full power over a program of 30 % is 133.33 %: 133 never passes it
    let (p, s) = whole_percents(
        &made(Quantity::Power, 40.0 / 30.0 * 100.0),
        &made(Quantity::Speed, 85.5),
    );
    assert_eq!((p, s), (133.0, 86.0));
    assert!(30.0 * p / 100.0 <= 40.0);
    // never under the floor and never over the ceiling of the server
    let (p, s) = whole_percents(&made(Quantity::Power, 1.0), &made(Quantity::Speed, 900.0));
    assert_eq!((p, s), (10.0, 200.0));
}

const TWO_LAYERS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"><rect id=\"a\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"20\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#0000ff\" fill=\"none\"/></svg>";

#[test]
fn a_raise_sent_to_the_job_is_held_by_the_hottest_layer_and_not_by_the_one_that_is_chosen() {
    use eh3d_phoenix_laser::server::sim::LaserSim;
    let dir = folder("live-layers");
    let drawing = dir.join("layers.svg");
    fs::write(&drawing, TWO_LAYERS).unwrap();
    let mut w = Window::new(Lang::En);
    assert!(w.open_vector(&drawing));
    assert_eq!(w.rows.len(), 2);
    w.settings.live.power_max_percent = 200.0;
    w.settings.send.max_power_percent = 100.0;
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    w.set_layer_field(1, LayerField::Power, "40".to_string());
    w.set_layer_field(1, LayerField::Speed, "1000".to_string());
    set_box(&mut w, Key::MaxPower, "50");
    let sim = LaserSim::new("op", "adm");
    sim.allow_adjust(200.0, 100.0);
    held_job(&mut w, &sim);
    // the layer that is chosen burns at 20 %: twice that is under the limit of 50 %, but the percent reaches the layer of 40 % as well
    w.live_pane.row = 0;
    w.live_pane.power_text = "200".to_string();
    assert!(w.live_confirm());
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    let (power, _) = sim.adjusted();
    assert!(
        power <= 125.0 && 40.0 * power / 100.0 <= 50.0 + 1e-9,
        "{power}"
    );
}

#[test]
fn the_links_are_kept_in_the_book_of_the_settings_and_come_back_in_another_window() {
    let (mut w, dir) = with_preset("kept");
    let book = dir.join("kept.cfg");
    let settings = dir.join("laser.cfg");
    fs::write(&settings, format!("[presets]\nbook = {}\n", book.display())).unwrap();
    // without the key nothing is written on its own
    assert!(w.preset_give(0, true));
    assert!(!book.exists());

    let (mut w, _) = open("kept_first");
    assert!(w.load_config(&settings), "{:?}", w.status);
    // a book that is not there yet is made at the first change
    assert!(!book.exists());
    w.set_layer_field(0, LayerField::Power, "30".to_string());
    w.set_layer_field(0, LayerField::Speed, "600".to_string());
    w.presets_pane.new_name = "birch".to_string();
    w.presets_pane.new_material = "wood/birch-plywood".to_string();
    assert!(w.preset_from_row(0), "{:?}", w.presets_pane.notes);
    assert!(w.preset_give(0, true), "{:?}", w.presets_pane.notes);
    assert!(fs::read_to_string(&book).unwrap().contains("linked = on"));

    // another window: the drawing takes the values of the link again, opened before or after the settings
    for settings_first in [true, false] {
        let dir = folder(&format!("kept_again_{settings_first}"));
        let drawing = dir.join("two.svg");
        fs::write(&drawing, DRAWING).unwrap();
        let mut again = Window::new(Lang::En);
        if settings_first {
            assert!(again.load_config(&settings));
        }
        assert!(again.open_vector(&drawing));
        if !settings_first {
            assert!(again.load_config(&settings));
        }
        assert_eq!(row_power(&again), "30");
        assert_eq!(again.link_state(0), LinkState::Linked);
        assert_eq!(again.preset_of_row(0).as_deref(), Some("birch"));
    }

    // a cut link is kept too
    assert!(w.preset_unlink(0));
    assert!(fs::read_to_string(&book).unwrap().contains("linked = off"));
}

#[test]
fn a_book_of_the_settings_that_cannot_be_read_is_told_and_never_written_over() {
    let (_, dir) = open("kept_junk");
    let book = dir.join("junk.cfg");
    let settings = dir.join("laser.cfg");
    fs::write(&book, "[preset x]\npower = banana\n").unwrap();
    fs::write(&settings, format!("[presets]\nbook = {}\n", book.display())).unwrap();
    let (mut w, _) = with_preset("kept_junk_window");
    assert!(w.load_config(&settings));
    assert!(w.presets_pane.refused);
    // nothing of the book of before goes into the one of the settings
    assert!(w.presets_pane.book.presets.is_empty());
    w.presets_pane.new_name = "birch".to_string();
    w.presets_pane.new_material = "wood/birch-plywood".to_string();
    assert!(w.preset_from_row(0), "{:?}", w.presets_pane.notes);
    assert!(w.preset_give(0, true));
    assert_eq!(
        fs::read_to_string(&book).unwrap(),
        "[preset x]\npower = banana\n"
    );
}

#[test]
fn the_book_is_on_by_default_in_the_settings_folder_of_the_person() {
    use eh3d_phoenix_laser::vconfig::{self, Settings};
    assert_eq!(Settings::default().presets_book, "default");
    assert_eq!(
        vconfig::parse("[presets]\nbook = none\n")
            .unwrap()
            .presets_book,
        ""
    );

    // a window that was given no folder keeps no book of its own
    let (w, _) = with_preset("book_no_home");
    assert_eq!(w.presets_pane.book_path, None);

    let (mut w, dir) = with_preset("book_home");
    let home = dir.join("settings").join("EH3D");
    let book = home.join("presets-phoenix-laser.cfg");
    w.set_book_home(Some(home.clone()));
    // nothing is made until there is something to keep
    assert!(!home.exists());
    w.set_layer_field(0, LayerField::Power, "30".to_string());
    w.presets_pane.new_name = "birch".to_string();
    w.presets_pane.new_material = "wood/birch-plywood".to_string();
    assert!(w.preset_from_row(0), "{:?}", w.presets_pane.notes);
    assert!(w.preset_give(0, true), "{:?}", w.presets_pane.notes);
    assert!(fs::read_to_string(&book).unwrap().contains("linked = on"));

    // the next window takes it from the same place
    let mut again = Window::new(Lang::En);
    again.set_book_home(Some(home.clone()));
    assert_eq!(again.presets_pane.book.presets.len(), 1);

    // and with none in the settings nothing is read
    let off = dir.join("off.cfg");
    fs::write(&off, "[presets]\nbook = none\n").unwrap();
    let mut without = Window::new(Lang::En);
    assert!(without.load_config(&off));
    without.set_book_home(Some(home));
    assert!(without.presets_pane.book.presets.is_empty());
}

fn menu_key<A>(items: &[eh3d_dock::menu::Item<A>], id: &str) -> Option<String> {
    use eh3d_dock::menu::Item;
    items.iter().find_map(|item| match item {
        Item::Entry(e) if e.id == id => e.shortcut.as_ref().map(ToString::to_string),
        Item::Submenu(m) => menu_key(&m.items, id),
        _ => None,
    })
}

#[test]
fn the_keys_of_the_entries_can_be_changed_but_never_the_one_of_the_stop() {
    let text = "key.tools.compute = Ctrl+K\nkey.tools.fit = none\nkey.tools.report = F12\n\
                key.tools.send = G\nkey.tools.stop = F9\n";
    // the settings file that holds them is still read, and writing passes into it keeps them
    vconfig::parse(text).unwrap();
    let mut bar = panels::menu_bar();
    let why: Vec<userkeys::Why> = userkeys::apply(&mut bar, text, &userkeys::frame_keys(text))
        .iter()
        .map(|r| r.why)
        .collect();
    let key = |id: &str| bar.menus.iter().find_map(|m| menu_key(&m.items, id));
    assert_eq!(key("tools.compute").as_deref(), Some("Ctrl+K"));
    assert_eq!(key("tools.fit"), None);
    assert_eq!(key("tools.stop").as_deref(), Some("F12"));
    assert_eq!(key("tools.report"), None, "F12 belongs to the stop");
    assert_eq!(why.len(), 3, "{why:?}");
    for expected in [
        userkeys::Why::Alone,
        userkeys::Why::Fixed,
        userkeys::Why::Taken,
    ] {
        assert!(why.contains(&expected), "{expected:?}");
    }
    let refused = userkeys::Refused {
        line: "key.tools.stop = F9".to_string(),
        why: userkeys::Why::Fixed,
    };
    let mut said: Vec<String> = Lang::ALL
        .iter()
        .map(|l| userkeys::message(&refused, l.code()))
        .collect();
    said.sort();
    said.dedup();
    assert_eq!(said.len(), 8);
}

#[test]
fn a_file_changed_outside_is_not_written_over_without_a_second_order() {
    let (mut w, dir) = open("outside");
    // the settings file, when the extra passes are written into it
    let config = dir.join("shop.cfg");
    fs::write(&config, "[machine]\nmax_power_percent = 80\n").unwrap();
    assert!(w.load_config(&config), "{:?}", w.status);
    w.shop.new_label = "outline".to_string();
    assert!(w.add_pass(), "{:?}", w.status);
    let mine = "# added in an editor\n[machine]\nmax_power_percent = 80\n";
    fs::write(&config, mine).unwrap();
    assert!(!w.save_passes());
    assert_eq!(fs::read_to_string(&config).unwrap(), mine);
    assert!(w.save_passes(), "{:?}", w.status);
    assert!(fs::read_to_string(&config)
        .unwrap()
        .starts_with("# added in an editor\n"));
    // a file of objects
    let objects = dir.join("objects.cfg");
    assert!(w.save_objects(&objects), "{:?}", w.status);
    // a file that is there is replaced when the order is given again
    assert!(!w.save_objects(&objects));
    assert!(w.save_objects(&objects), "{:?}", w.status);
    fs::write(&objects, "# mine\n").unwrap();
    assert!(!w.save_objects(&objects));
    assert_eq!(fs::read_to_string(&objects).unwrap(), "# mine\n");
    assert!(w.save_objects(&objects), "{:?}", w.status);
    // the book of presets
    let (mut p, pdir) = with_preset("outside_book");
    let book = pdir.join("book.cfg");
    assert!(p.book_save(&book), "{:?}", p.presets_pane.notes);
    fs::write(&book, "# mine\n").unwrap();
    assert!(!p.book_save(&book));
    assert_eq!(fs::read_to_string(&book).unwrap(), "# mine\n");
    assert!(p.book_save(&book), "{:?}", p.presets_pane.notes);
}

#[test]
fn a_raise_sent_to_the_job_is_worked_from_the_program_that_runs_and_not_from_the_table_of_now() {
    use eh3d_phoenix_laser::server::sim::LaserSim;
    let (mut w, _) = open("live-send-sent-job");
    for row in 0..w.rows.len() {
        w.set_layer_field(row, LayerField::Power, "35".to_string());
        w.set_layer_field(row, LayerField::Speed, "1000".to_string());
    }
    let sim = LaserSim::new("op", "adm");
    sim.allow_adjust(200.0, 100.0);
    // the program of the window goes through the send of the window, which keeps what was sent
    let mut link = eh3d_serverclient::Settings::default();
    link.set("server_address", "10.0.0.2:18200").unwrap();
    link.set("server_token", "op").unwrap();
    link.set("server_machine", "laser-1").unwrap();
    link.set("server_retries", "0").unwrap();
    let conn = eh3d_phoenix_laser::server::Conn::over(
        eh3d_serverclient::Client::new(link, Box::new(sim.clone())),
        "laser-1",
        eh3d_serverclient::Lang::En,
    );
    assert!(
        w.send_with(|name, gcode| {
            let follow = eh3d_phoenix_laser::server::Follow::start_over(
                conn,
                name.to_string(),
                gcode.to_string(),
            );
            follow.pause();
            follow
        }),
        "{:?}",
        w.status
    );
    for _ in 0..400 {
        if w.server_held() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(w.server_held(), "{:?}", w.server_lines());
    // the table is made gentler after the send: the job still has 35 % of power
    for row in 0..w.rows.len() {
        w.set_layer_field(row, LayerField::Power, "20".to_string());
    }
    w.settings.live.power_max_percent = 200.0;
    set_box(&mut w, Key::MaxPower, "40");
    w.live_pane.power_text = "200".to_string();
    assert!(w.live_confirm());
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    let (power, _) = sim.adjusted();
    assert!(35.0 * power / 100.0 <= 40.0 + 1e-9, "{power}");
}

#[test]
fn the_refusals_of_the_live_adjustment_are_in_the_language_of_the_window() {
    let (mut w, _) = open("live-send-language");
    w.lang = eh3d_phoenix_laser::lang::Lang::Es;
    assert!(!w.live_send());
    let note = w.live_pane.note.clone().unwrap();
    assert!(note.contains("no se sigue ningún trabajo"), "{note}");
}

#[test]
fn a_job_this_window_did_not_send_only_takes_a_power_at_or_under_its_plan() {
    use eh3d_phoenix_laser::server::{sim::LaserSim, Conn, Follow, MachineLook};
    let sim = LaserSim::new("op", "adm");
    sim.slow_jobs();
    sim.allow_adjust(150.0, 50.0);
    let conn = || {
        let mut link = eh3d_serverclient::Settings::default();
        link.set("server_address", "10.0.0.2:18200").unwrap();
        link.set("server_token", "op").unwrap();
        link.set("server_machine", "laser-1").unwrap();
        link.set("server_retries", "0").unwrap();
        Conn::over(
            eh3d_serverclient::Client::new(link, Box::new(sim.clone())),
            "laser-1",
            eh3d_serverclient::Lang::En,
        )
    };
    let program = format!("G21\nG90\n{}", "M5\n".repeat(2000));
    conn().send("other.nc", &program).unwrap();
    // the table of this window says 20 % of power: it says nothing of the job of somebody else
    let (mut w, _) = open("live-taken-up");
    w.set_layer_field(0, LayerField::Power, "20".to_string());
    w.set_layer_field(0, LayerField::Speed, "1000".to_string());
    w.settings.live.power_max_percent = 150.0;
    w.settings.live.speed_max_percent = 150.0;
    w.server_look_with(MachineLook::start_over(conn()));
    for _ in 0..400 {
        if !w.server_look_pending() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(w.server_attach_with(|id| Follow::attach_over(conn(), id.to_string())));
    for (power, speed) in [("150", "100"), ("50", "80"), ("50", "120")] {
        w.live_pane.power_text = power.to_string();
        w.live_pane.speed_text = speed.to_string();
        w.live_confirm();
        assert!(!w.live_send(), "{power} % {speed} %");
        let note = w.live_pane.note.clone().unwrap();
        assert!(note.contains("did not send"), "{note}");
    }
    assert_eq!(sim.adjusted(), (100.0, 100.0));
    w.live_pane.power_text = "50".to_string();
    w.live_pane.speed_text = "100".to_string();
    assert!(w.live_send(), "{:?}", w.live_pane.note);
    assert!(answered(&w).is_ok());
    assert_eq!(sim.adjusted(), (50.0, 100.0));
}

#[test]
fn a_speed_over_the_limit_is_refused_in_the_language_of_the_window() {
    let (mut w, _) = open("over-limit-es");
    w.lang = eh3d_phoenix_laser::lang::Lang::Es;
    let refused = eh3d_phoenix_laser::safety::check_speed("the speed", 9000.0, 3000.0).unwrap_err();
    w.status = eh3d_phoenix_laser::window::Status::Failed(refused);
    let said = w.status.text(w.lang);
    assert!(said.contains("la velocidad es 9000 mm/min"), "{said}");
    assert!(!said.contains("limit of speed"), "{said}");
}

#[test]
fn what_the_panes_refuse_is_said_in_the_language_of_the_window() {
    let mut w = Window::new(Lang::Es);
    assert!(!w.nest_run());
    assert_eq!(
        w.nest_pane.message.as_deref(),
        Some("no hay ningún dibujo abierto para repartir")
    );
    assert!(!w.preset_give(0, false));
    assert!(
        w.presets_pane
            .notes
            .iter()
            .any(|n| n.contains("no hay ninguna capa")),
        "{:?}",
        w.presets_pane.notes
    );
}

#[test]
fn a_box_of_the_grid_that_is_not_a_number_is_said_in_the_language_of_the_window() {
    let (mut w, _) = open("grid-language");
    w.lang = eh3d_phoenix_laser::lang::Lang::Es;
    w.shop.grid = ["x".to_string(), "2".to_string(), "1".to_string()];
    assert!(!w.repeat_drawing());
    let said = format!("{:?}", w.status);
    assert!(said.contains("Columnas: 'x' no es un número"), "{said}");
    w.shop.grid = ["2".to_string(), "2.5".to_string(), "1".to_string()];
    assert!(!w.repeat_drawing());
    let said = format!("{:?}", w.status);
    assert!(said.contains("Filas: 2.5 no es un número entero"), "{said}");
}
