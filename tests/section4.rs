// =============================================================================
// EH3D-PHOENIX-LASER - tests/section4.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The limits and the interlocks that keep a laser safe, each tried against the program that would be sent: power and speed over a limit, zones, the cooling and the first run, the lower cap of
//! what goes to the server, rapid moves with the beam on and what a project may not loosen. Everything is text and a stand-in: no laser.

use eh3d_phoenix_laser::guard::MAX_ZONES;
use eh3d_phoenix_laser::server::{check_before_send, check_test_fire, send_power_cap};
use eh3d_phoenix_laser::suitewin::keep_my_limits;
use eh3d_phoenix_laser::vconfig::{self, Settings};
use eh3d_phoenix_laser::verify::{guard_of, verify, verify_with, Limits};
use std::path::PathBuf;
use std::process::Command;

const PROGRAM: &str = "G21\nG90\nM4 S0\nF600\nG0 X5 Y5\nG1 X45 Y5 S200\nS0\nM5\nM2\n";

fn settings(text: &str) -> Settings {
    vconfig::parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

#[test]
fn a_power_or_a_speed_over_the_limit_is_an_error_that_names_the_layer_and_is_never_lowered() {
    for (key, value) in [("power", "60"), ("speed", "900")] {
        // the file itself is refused: a limit is never applied by lowering what a layer asks
        let text = format!(
            "[machine]\nmax_power_percent = 50\nmax_speed_mm_min = 800\n[defaults]\npower = 20\nspeed = 600\n[layer #ff0000]\n{key} = {value}\n"
        );
        let e = vconfig::parse(&text).unwrap_err();
        assert!(e.contains("#ff0000") && e.contains(value), "{e}");
    }
}

#[test]
fn what_goes_to_the_server_is_held_by_the_lower_of_the_two_limits_of_power() {
    assert_eq!(send_power_cap(&Settings::default()), 40.0);
    assert_eq!(
        send_power_cap(&settings(
            "[machine]\nmax_power_percent = 30\n[defaults]\npower = 20\n"
        )),
        30.0
    );
    assert_eq!(
        send_power_cap(&settings("[send]\nmax_power_percent = 70\n")),
        70.0
    );
    // S500 of 1000 is 50 %: over the 40 % that goes to the server, though the machine allows it
    let program = PROGRAM.replace("S200", "S500");
    let e = check_before_send(&program, &Settings::default()).unwrap_err();
    assert!(e.contains("max_power_percent of [send]"), "{e}");
    assert!(check_before_send(PROGRAM, &Settings::default()).is_ok());
}

#[test]
fn a_required_interlock_that_is_not_known_to_be_safe_stops_the_send_and_the_test_fire() {
    let cases = [
        ("require_enclosure", "enclosure", "closed", "open"),
        ("require_air_assist", "air_assist", "on", "off"),
        ("require_cooling", "cooling", "on", "off"),
        ("require_first_run", "first_run", "done", "pending"),
    ];
    for (require, key, safe, unsafe_word) in cases {
        for state in [None, Some(unsafe_word), Some(safe)] {
            let mut text = format!("[interlocks]\n{require} = on\n");
            if let Some(word) = state {
                text.push_str(&format!("{key} = {word}\n"));
            }
            let s = settings(&text);
            let expected = state == Some(safe);
            assert_eq!(check_before_send(PROGRAM, &s).is_ok(), expected, "{text}");
            assert_eq!(check_test_fire(1.0, 0.05, &s).is_ok(), expected, "{text}");
            let v = verify_with(PROGRAM.as_bytes(), &Limits::default(), &guard_of(&s)).unwrap();
            assert_eq!(v.passes(), expected, "{text}: {:?}", v.problems);
        }
        // not required: its state is not looked at
        let loose = settings(&format!("[interlocks]\n{key} = {unsafe_word}\n"));
        assert!(check_before_send(PROGRAM, &loose).is_ok(), "{key}");
    }
    // nothing is required by default
    assert!(!Settings::default().interlocks.is_active());
}

#[test]
fn a_word_that_is_no_state_of_an_interlock_is_refused() {
    for text in [
        "[interlocks]\ncooling = yes\n",
        "[interlocks]\nfirst_run = on\n",
        "[machine]\nlaser_class = 5\n",
        "[profile a]\nlaser_class = x\n",
    ] {
        assert!(vconfig::parse(text).is_err(), "{text}");
    }
}

#[test]
fn a_move_with_the_beam_on_during_a_rapid_fails_in_both_modes() {
    for mode in ["M3", "M4"] {
        let program = format!("G21\nG90\n{mode} S200\nF600\nG0 X5 Y5\nS0\nM5\nM2\n");
        let v = verify(program.as_bytes(), &Limits::default()).unwrap();
        assert!(!v.passes(), "{mode}");
    }
}

#[test]
fn there_can_be_no_more_zones_than_the_most() {
    let zones = |n: usize| {
        (0..n)
            .map(|i| format!("[zone z{i}]\nx_mm = {i}\ny_mm = 0\nwidth_mm = 1\nheight_mm = 1\n"))
            .collect::<String>()
    };
    assert!(vconfig::parse(&zones(MAX_ZONES)).is_ok());
    assert!(vconfig::parse(&zones(MAX_ZONES + 1)).is_err());
}

#[test]
fn a_project_never_loosens_an_interlock_or_hides_the_class_of_the_laser() {
    let mine = settings(
        "[machine]\nlaser_class = 4\n[interlocks]\nrequire_cooling = on\nrequire_first_run = on\n",
    );
    let theirs = settings("[machine]\nlaser_class = 1\n[interlocks]\nfirst_run = done\n");
    let kept = keep_my_limits(&mine, theirs);
    assert_eq!(kept.interlocks, mine.interlocks);
    assert_eq!(kept.machine.laser_class, mine.machine.laser_class);
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!(
            "eh3d_phoenix_laser_section4_{tag}_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, name: &str, text: &str) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_report_warns_of_the_dangers_and_tells_the_class_the_cooling_and_the_first_run() {
    let s = Scratch::new("report");
    let program = s.write("p.nc", PROGRAM);
    let config = s.write(
        "c.cfg",
        "[machine]\nlaser_class = 4\n[interlocks]\nrequire_cooling = on\ncooling = on\nfirst_run = done\n",
    );
    let (ok, out, err) = run(&["report", &program, "--config", &config, "--lang", "en"]);
    assert!(ok, "{out}{err}");
    for expected in [
        "Laser class 4",
        "Cooling: on",
        "First run: the settings file says",
        "not a safety system",
    ] {
        assert!(out.contains(expected), "{expected}:\n{out}");
    }
    // with nothing said the warning and the missing class are still told, in every language
    let mut said = Vec::new();
    for code in ["en", "es", "de", "fr", "it", "ja", "zh", "pt"] {
        let (ok, out, err) = run(&["report", &program, "--lang", code]);
        assert!(ok, "{code}: {err}");
        assert!(out.contains("laser_class"), "{code}: {out}");
        assert!(!said.contains(&out), "{code}");
        said.push(out);
    }
}

#[test]
fn signing_the_list_of_the_first_run_writes_a_line_in_the_journal_and_changes_no_setting() {
    let s = Scratch::new("sign");
    let log = s.path("journal.tsv");
    let (ok, out, err) = run(&[
        "checklist",
        "--sign",
        "A person",
        "--journal",
        &log,
        "--lang",
        "en",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("checked no step"), "{out}");
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("first-run-list") && text.contains("A person"),
        "{text}"
    );
    assert!(run(&["journal", "list", &log]).0);
    // a name and a journal go together, and an empty name signs nothing
    assert!(!run(&["checklist", "--sign", "A person"]).0);
    assert!(!run(&["checklist", "--journal", &log]).0);
    assert!(!run(&["checklist", "--sign", " ", "--journal", &log]).0);
    // a file that is not a journal is not written over
    let other = s.write("notes.txt", "mine\n");
    assert!(!run(&["checklist", "--sign", "A", "--journal", &other]).0);
    assert_eq!(std::fs::read_to_string(other).unwrap(), "mine\n");
}
