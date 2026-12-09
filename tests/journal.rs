// =============================================================================
// EH3D-PHOENIX-LASER - tests/journal.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The journal of the jobs and the comparison of two saved listings of a controller, on files written here by hand.

use eh3d_phoenix_laser::grblset::{self, Weight};
use eh3d_phoenix_laser::journal::{self, Entry, HEADER};
use eh3d_phoenix_laser::lang::Lang;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

fn entry(note: &str) -> Entry {
    Entry {
        time: journal::utc(0),
        sha256: "a".repeat(64),
        passed: true,
        program: "part.nc".to_string(),
        material: "birch".to_string(),
        who: String::new(),
        note: note.to_string(),
    }
}

/// A folder of its own for each test, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-journal-{}-{tag}", std::process::id()));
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
fn a_journal_keeps_its_lines_as_they_were() {
    let one = journal::append("", &entry("first")).unwrap();
    assert!(one.starts_with(HEADER));
    let two = journal::append(&one, &entry("second")).unwrap();
    assert!(two.starts_with(&one));
    let read = journal::parse(&two).unwrap();
    assert_eq!(read, [entry("first"), entry("second")]);
}

#[test]
fn a_file_that_is_not_a_journal_or_is_damaged_is_refused() {
    for text in [
        "G0 X0\n".to_string(),
        format!("{HEADER}\nonly\ttwo\n"),
        format!("{HEADER}\nt\tnothex\tpass\tp\t\t\t\n"),
        format!("{HEADER}\nt\t{}\tmaybe\tp\t\t\t\n", "0".repeat(64)),
    ] {
        assert!(journal::parse(&text).is_err(), "{text}");
        assert!(journal::append(&text, &entry("x")).is_err(), "{text}");
    }
    assert!(journal::field("note", "a\tb").is_err());
    assert!(journal::field("note", "a\nb").is_err());
    assert!(journal::field("note", &"x".repeat(201)).is_err());
}

#[test]
fn the_journal_command_notes_a_program_and_finds_it_again() {
    let dir = Scratch::new("command");
    let program = dir.write(
        "part.nc",
        "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X5 F600 S100\nM5\n",
    );
    let other = dir.write("other.nc", "G21\nM5\n");
    let log = dir.path("jobs.log");
    let (code, _, err) = run(&["journal", "list", &log]);
    assert_eq!(code, Some(1), "{err}");
    let (code, out, err) = run(&[
        "journal",
        "add",
        &log,
        &program,
        "--material",
        "birch",
        "--who",
        "J",
        "--lang",
        "es",
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("anotado en el diario"), "{out}");
    let (code, out, _) = run(&["journal", "check", &log, &program, "--lang", "en"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("part.nc") && out.contains("birch"), "{out}");
    let (code, _, err) = run(&["journal", "check", &log, &other, "--lang", "en"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("is not in the journal"), "{err}");
    // the journal is never written over the program, and a program is not turned into a journal
    let before = fs::read_to_string(&program).unwrap();
    assert_eq!(run(&["journal", "add", &program, &program]).0, Some(1));
    assert_eq!(run(&["journal", "add", &program, &other]).0, Some(1));
    assert_eq!(fs::read_to_string(&program).unwrap(), before);
}

#[test]
fn two_listings_are_compared_with_the_beam_first() {
    let old = grblset::parse("$3=0\n$11=0.01\n$32=1\n$30=1000\n").unwrap();
    let new = grblset::parse("$3=1\n$11=0.02\n$32=0\n$30=1000\n$130=400\n").unwrap();
    let found = grblset::changes(&old, &new);
    let numbers: Vec<u32> = found.iter().map(|c| c.number).collect();
    assert_eq!(numbers, [32, 3, 130, 11]);
    assert_eq!(grblset::weight(32), Weight::Beam);
    assert_eq!(grblset::weight(130), Weight::Motion);
    assert_eq!(grblset::weight(11), Weight::Other);
    let lines = grblset::changes_text(&found, Lang::En);
    assert!(lines[1].starts_with("!! $32: 1 -> 0"), "{lines:?}");
    assert!(lines[3].contains("not listed -> 400"), "{lines:?}");
    for lang in Lang::ALL {
        assert_eq!(grblset::changes_text(&[], lang).len(), 1);
    }
}

#[test]
fn the_controller_command_lists_what_changed() {
    let dir = Scratch::new("compare");
    let old = dir.write("old.txt", "$30=1000\n$31=0\n$32=0\n");
    let new = dir.write("new.txt", "$30=1000\n$31=0\n$32=1\n");
    let (_, out, err) = run(&["controller", &new, "--compare", &old, "--lang", "en"]);
    assert!(out.contains("!! $32: 0 -> 1"), "{out} {err}");
}
