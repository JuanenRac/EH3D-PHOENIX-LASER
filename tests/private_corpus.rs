// =============================================================================
// EH3D-PHOENIX-LASER - tests/private_corpus.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The same ten damaged copies, made from files of a private folder of samples, and the damaged files that were made from them beforehand. The folder is named by the environment variable
//! `EH3D_CORPUS`; without it every test here is ignored and, if it is run anyway, says `SKIPPED` and passes
//! (or fails when `EH3D_CORPUS_REQUIRED` is set). With the folder named, a test that reads no sample, or meets a file it cannot read, fails. Nothing in the folder is copied into the repository, and a failure says only the
//! variant, a stable code and a short hash of the sample, never the name of a file.
//!
//! Run them with `EH3D_CORPUS=<folder> cargo test --test private_corpus -- --ignored`. The folder holds a `laser` folder with the projects, drawings and programs, and a `rechazo_generados`
//! folder with a folder for each extension, whose files are named `<sample>__<variant>.<extension>`.

mod corpus_helper;

use corpus_helper::{
    files_in, judge, judge_cli, label, mutate, outcome, reader_of, require_samples, root_or_skip,
    run_cli_on, Cli, Outcome, Variant, ALL,
};

/// The extensions of the files of the folder `laser` that the readers take.
const LASER_EXTENSIONS: [&str; 6] = ["lbrn2", "svg", "dxf", "nc", "ngc", "gcode"];

/// The extensions of the damaged files made beforehand.
const GENERATED_EXTENSIONS: [&str; 7] = ["lbrn2", "svg", "dxf", "nc", "ngc", "gcode", "cfg"];

/// The most files of an extension that go through the command line (a process for each copy).
const CLI_FILES_PER_EXTENSION: usize = 12;

/// The largest sample that goes through the command line, in bytes.
const CLI_MAX_BYTES: usize = 512 * 1024;

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_samples_of_the_laser_folder_get_the_ten_copies() {
    let Some(root) = root_or_skip("the_samples_of_the_laser_folder_get_the_ten_copies") else {
        return;
    };
    let mut failed = Vec::new();
    let mut samples = 0usize;
    let mut unreadable = 0usize;
    for ext in LASER_EXTENSIONS {
        let Some((reader, kind)) = reader_of(ext) else {
            continue;
        };
        for path in files_in(&root, "laser", ext) {
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            samples += 1;
            let base = outcome(|| reader(&bytes));
            if matches!(base, Outcome::Panic | Outcome::Slow) {
                failed.push(label(
                    Variant::Crlf,
                    &format!("sample: {}", base.shown()),
                    &bytes,
                ));
            }
            for variant in ALL {
                let copy = mutate(&bytes, variant);
                let got = outcome(|| reader(&copy));
                if let Some(why) = judge(kind, variant, &base, &got) {
                    failed.push(label(variant, &why, &bytes));
                }
            }
        }
    }
    eprintln!(
        "{samples} samples of the laser folder, {} failures",
        failed.len()
    );
    assert!(failed.is_empty(), "{failed:#?}");
    require_samples(
        "the_samples_of_the_laser_folder_get_the_ten_copies",
        samples,
        unreadable,
    );
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn a_few_samples_of_the_laser_folder_get_the_ten_copies_through_the_command_line() {
    let Some(root) = root_or_skip(
        "a_few_samples_of_the_laser_folder_get_the_ten_copies_through_the_command_line",
    ) else {
        return;
    };
    let mut failed = Vec::new();
    let mut samples = 0usize;
    let mut unreadable = 0usize;
    for ext in LASER_EXTENSIONS {
        let Some((_, kind)) = reader_of(ext) else {
            continue;
        };
        let mut taken = 0usize;
        for path in files_in(&root, "laser", ext) {
            if taken >= CLI_FILES_PER_EXTENSION {
                break;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            if bytes.len() > CLI_MAX_BYTES {
                continue;
            }
            taken += 1;
            samples += 1;
            let base = run_cli_on(kind, ext, &bytes);
            if matches!(base, Cli::Slow | Cli::Crashed) {
                failed.push(label(Variant::Crlf, &format!("sample: {base:?}"), &bytes));
            }
            for variant in ALL {
                let got = run_cli_on(kind, ext, &mutate(&bytes, variant));
                if let Some(why) = judge_cli(kind, variant, &base, &got) {
                    failed.push(label(variant, &why, &bytes));
                }
            }
        }
    }
    eprintln!(
        "{samples} samples through the command line, {} failures",
        failed.len()
    );
    assert!(failed.is_empty(), "{failed:#?}");
    require_samples(
        "a_few_samples_of_the_laser_folder_get_the_ten_copies_through_the_command_line",
        samples,
        unreadable,
    );
}

/// The variant that the name of a damaged file made beforehand says: the word after the last `__` of its stem.
fn variant_of(path: &std::path::Path) -> Option<Variant> {
    let stem = path.file_stem()?.to_str()?;
    let (_, word) = stem.rsplit_once("__")?;
    Variant::from_name(word)
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn the_damaged_files_made_beforehand_are_refused_or_read_and_nothing_panics() {
    let Some(root) =
        root_or_skip("the_damaged_files_made_beforehand_are_refused_or_read_and_nothing_panics")
    else {
        return;
    };
    let mut failed = Vec::new();
    let mut files = 0usize;
    let mut unreadable = 0usize;
    for ext in GENERATED_EXTENSIONS {
        let Some((reader, kind)) = reader_of(ext) else {
            continue;
        };
        for path in files_in(&root, &format!("rechazo_generados/{ext}"), ext) {
            let Some(variant) = variant_of(&path) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            files += 1;
            // the sample it was made from is not at hand, so the copies that must read as it does are only held to not being refused as text
            let unknown = Outcome::Refused("other".to_string());
            let got = outcome(|| reader(&bytes));
            if let Some(why) = judge(kind, variant, &unknown, &got) {
                failed.push(label(variant, &why, &bytes));
            }
        }
    }
    eprintln!(
        "{files} damaged files made beforehand, {} failures",
        failed.len()
    );
    assert!(failed.is_empty(), "{failed:#?}");
    require_samples(
        "the_damaged_files_made_beforehand_are_refused_or_read_and_nothing_panics",
        files,
        unreadable,
    );
}

#[test]
#[ignore = "needs EH3D_CORPUS"]
fn a_few_damaged_files_made_beforehand_go_through_the_command_line() {
    let Some(root) =
        root_or_skip("a_few_damaged_files_made_beforehand_go_through_the_command_line")
    else {
        return;
    };
    let mut failed = Vec::new();
    let mut files = 0usize;
    let mut unreadable = 0usize;
    for ext in GENERATED_EXTENSIONS {
        let Some((_, kind)) = reader_of(ext) else {
            continue;
        };
        let mut taken = 0usize;
        for path in files_in(&root, &format!("rechazo_generados/{ext}"), ext) {
            if taken >= CLI_FILES_PER_EXTENSION * ALL.len() {
                break;
            }
            let Some(variant) = variant_of(&path) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                unreadable += 1;
                continue;
            };
            if bytes.len() > CLI_MAX_BYTES {
                continue;
            }
            taken += 1;
            files += 1;
            // what the sample gets is not known, so only the variants with a stable code are held to it, and for the rest nothing may crash or hang
            let got = run_cli_on(kind, ext, &bytes);
            let base = got.clone();
            let held = if variant.text_code().is_some() {
                judge_cli(kind, variant, &base, &got)
            } else {
                matches!(got, Cli::Slow | Cli::Crashed).then(|| format!("{got:?}"))
            };
            if let Some(why) = held {
                failed.push(label(variant, &why, &bytes));
            }
        }
    }
    eprintln!(
        "{files} damaged files through the command line, {} failures",
        failed.len()
    );
    assert!(failed.is_empty(), "{failed:#?}");
    require_samples(
        "a_few_damaged_files_made_beforehand_go_through_the_command_line",
        files,
        unreadable,
    );
}
