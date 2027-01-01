// =============================================================================
// EH3D-PHOENIX-LASER - tests/readme.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the README and the scripts run.sh / run.bat promise can be run: the three say the same, and the command works on the files of examples/.

use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn of_run_sh() -> Vec<String> {
    let t = read("run.sh");
    let line = t
        .lines()
        .find(|l| l.contains("set -- "))
        .expect("run.sh has the sample");
    words(
        line.split("set -- ")
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap(),
    )
}

fn of_run_bat() -> Vec<String> {
    let t = read("run.bat");
    let line = t
        .lines()
        .find(|l| l.contains("set \"ARGS=") && !l.contains("%*"))
        .expect("run.bat has the sample");
    words(
        line.split("set \"ARGS=")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap(),
    )
}

fn of_readme() -> Vec<Vec<String>> {
    read("README.md")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("cargo run --release -- ").map(words))
        .collect()
}

/// Runs the command in the folder of the repository; a file of examples/ that does not exist yet is an output, which goes to a temporary folder instead.
fn run(args: &[String], tag: &str) -> (bool, String, String) {
    let dir = std::env::temp_dir().join(format!(
        "eh3d_phoenix_laser_readme_{tag}_{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let args: Vec<String> = args
        .iter()
        .map(|a| {
            if a.starts_with("examples/") && !root().join(a).exists() {
                dir.join(a.replace('/', "_")).to_string_lossy().into_owned()
            } else {
                a.clone()
            }
        })
        .collect();
    let out = Command::new(BIN)
        .args(&args)
        .current_dir(root())
        .output()
        .expect("the program runs");
    let _ = std::fs::remove_dir_all(&dir);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_scripts_and_the_readme_run_the_same_sample() {
    let sh = of_run_sh();
    assert!(!sh.is_empty());
    assert_eq!(sh, of_run_bat(), "run.sh and run.bat differ");
    assert!(
        of_readme().contains(&sh),
        "the README does not show the sample of run.sh"
    );
}

#[test]
fn the_sample_command_works() {
    for (i, args) in of_readme().iter().enumerate() {
        let (ok, out, err) = run(args, &i.to_string());
        assert!(ok, "{args:?}: {err}");
        assert!(!out.trim().is_empty(), "{args:?} printed nothing");
    }
}

#[test]
fn the_help_runs() {
    let (ok, out, _) = run(&["help".to_string()], "help");
    assert!(ok && out.contains("phoenix-laser"), "{out}");
}

#[test]
fn every_command_of_the_help_has_its_line_in_the_eight_readmes() {
    let (ok, help, _) = run(&["help".to_string()], "commands");
    assert!(ok);
    let mut commands: Vec<String> = help
        .lines()
        .filter_map(|l| l.strip_prefix("  phoenix-laser "))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter(|w| w.chars().all(|c| c.is_ascii_lowercase()) && *w != "gui")
        .map(str::to_string)
        .collect();
    commands.dedup();
    for needed in [
        "engrave",
        "calibrate",
        "text",
        "qr",
        "barcode",
        "marks",
        "frame",
        "focus",
        "preview",
        "verify",
    ] {
        assert!(
            commands.iter().any(|c| c == needed),
            "{needed} is not in the help: {commands:?}"
        );
    }
    for name in [
        "README.md",
        "README_spa.md",
        "README_deu.md",
        "README_fra.md",
        "README_ita.md",
        "README_jpn.md",
        "README_zho.md",
        "README_por.md",
    ] {
        let text = read(name);
        for c in &commands {
            let line = format!("phoenix-laser {c} ");
            assert!(
                text.lines().any(|l| l.starts_with(&line)),
                "{name} has no line for the command {c}"
            );
        }
    }
}

/// The number of tests that the eight READMEs and the status page state is the number of tests written in `src/`, `tests/`.
#[test]
fn the_documents_state_the_number_of_tests_that_exist() {
    fn count(dir: &std::path::Path, marker: &str, total: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    count(&path, marker, total);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                *total += text.lines().filter(|l| l.trim() == marker).count();
            }
        }
    }
    // the marker is built here so that this line is not counted
    let marker = format!("#[{}]", "test");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut total = 0;
    for dir in ["src", "tests"] {
        count(&root.join(dir), &marker, &mut total);
    }
    let read = |name: &str| {
        std::fs::read_to_string(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    for name in [
        "README.md",
        "README_spa.md",
        "README_deu.md",
        "README_fra.md",
        "README_ita.md",
        "README_jpn.md",
        "README_zho.md",
        "README_por.md",
    ] {
        let text = read(name);
        assert!(
            text.contains(&format!("| {total} |")),
            "{name} does not say {total} tests in At a glance"
        );
        assert!(
            text.matches(&total.to_string()).count() >= 3,
            "{name} does not say {total} tests in each of its places"
        );
    }
    assert!(
        read("docs/STATUS.md").contains(&format!("* {total} tests ")),
        "docs/STATUS.md does not say {total} tests"
    );
}

#[test]
fn the_downloads_of_the_readmes_name_only_the_systems_that_are_published() {
    for name in [
        "README.md",
        "README_spa.md",
        "README_deu.md",
        "README_fra.md",
        "README_ita.md",
        "README_jpn.md",
        "README_zho.md",
        "README_por.md",
    ] {
        let text = read(name);
        let line = text
            .lines()
            .find(|l| l.contains("build-manifest.json"))
            .unwrap_or_else(|| panic!("{name} has no line of downloads"));
        assert!(!line.contains("macOS"), "{name}: {line}");
    }
}

#[test]
fn no_document_says_that_the_window_was_never_built() {
    for (name, words) in [
        ("README.md", "without a compiler"),
        ("README_spa.md", "sin compilador"),
        ("README_deu.md", "ohne Compiler"),
        ("README_deu.md", "Ohne Compiler"),
        ("README_fra.md", "sans compilateur"),
        ("README_ita.md", "senza compilatore"),
        ("README_ita.md", "senza un compilatore"),
        ("README_jpn.md", "コンパイラなし"),
        ("README_zho.md", "没有编译器"),
        ("README_por.md", "sem compilador"),
        ("docs/NOT_YET.md", "without a compiler"),
        ("docs/THREAT_MODEL.md", "do not read the limits"),
    ] {
        assert!(!read(name).contains(words), "{name} still says '{words}'");
    }
}

/// The tests of this file compare the documents with the program, so a change of the documents only runs them too.
#[test]
fn a_change_of_a_document_alone_runs_the_tests() {
    let workflow = read(".github/workflows/rust.yml");
    assert!(workflow.contains("cargo test"));
    assert!(
        !workflow.contains(".md"),
        "the workflow leaves the documents out"
    );
}

/// The tree of the repository names every source and every test file.
#[test]
fn the_tree_of_the_repository_names_every_source_and_test_file() {
    let tree = read("docs/structure.json");
    for folder in ["src", "tests"] {
        let from = tree
            .find(&format!("\"name\": \"{folder}/\""))
            .unwrap_or_else(|| panic!("no card of {folder}/"));
        let card = &tree[from..];
        let card = &card[..card.find("\n    {").unwrap_or(card.len())];
        for entry in std::fs::read_dir(root().join(folder)).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".rs") {
                assert!(
                    card.contains(&format!("\"name\": \"{name}\"")),
                    "docs/structure.json does not list {folder}/{name}"
                );
            }
        }
    }
}
