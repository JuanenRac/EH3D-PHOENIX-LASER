// =============================================================================
// EH3D-PHOENIX-LASER - tests/corpus_variants.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The ten damaged copies of a small file (empty, cut in half, cut at ten bytes, cut and padded with zeros, with garbage at the end, with a UTF-8 byte order mark, with CR LF line ends, in
//! UTF-16 of both orders and in Latin-1) given to every reader of the program and to the command line. Nothing here reads a private file: the samples are written below, small and of plain ASCII.
//!
//! What a copy must get: a byte order mark and CR LF line ends change nothing (the copy is read as the sample is, with the same number of shapes or moves); a file in UTF-16, one with 8-bit
//! text, one with a NUL byte and an empty one are refused with a stable code, never decoded halfway; a cut copy is read or refused, and nothing panics or takes more than ten seconds.
//! Nothing was run on a real laser: the G-code here is a sample for the checks, not a program to burn.

mod corpus_helper;

use corpus_helper::{
    inventory_lbrn2, judge, judge_cli, mutate, outcome, read_config, read_dump, read_dxf,
    read_gcode, read_lbrn2, read_svg, run_cli_on, Cli, Kind, Outcome, Reader, Variant, ALL,
};
use eh3d_phoenix_laser::vector::{
    decode_text, decode_text_or_empty, CODE_TEXT_EMPTY, CODE_TEXT_NOT_UTF8, CODE_TEXT_NUL,
    CODE_TEXT_UTF16,
};

/// A project of the laser software of the kind that real projects are: a layer for cutting, a layer for engraving and two shapes.
const LBRN2: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LightBurnProject AppVersion=\"9.9.00\" DeviceName=\"Test bench\" FormatVersion=\"1\" MaterialHeight=\"0\" MirrorX=\"False\" MirrorY=\"True\">\n    <CutSetting type=\"Cut\">\n        <index Value=\"0\"/>\n        <name Value=\"C00\"/>\n        <maxPower Value=\"50\"/>\n        <speed Value=\"20\"/>\n    </CutSetting>\n    <CutSetting type=\"Scan\">\n        <index Value=\"1\"/>\n        <name Value=\"C01\"/>\n        <maxPower Value=\"20\"/>\n        <speed Value=\"100\"/>\n        <interval Value=\"0.1\"/>\n    </CutSetting>\n    <Shape Type=\"Rect\" CutIndex=\"0\" W=\"20\" H=\"10\" Cr=\"0\">\n        <XForm>1 0 0 1 20 10</XForm>\n    </Shape>\n    <Shape Type=\"Rect\" CutIndex=\"1\" W=\"8\" H=\"8\" Cr=\"0\">\n        <XForm>1 0 0 1 20 10</XForm>\n    </Shape>\n    <Notes ShowOnLoad=\"0\" Notes=\"\"/>\n</LightBurnProject>\n";

/// A drawing with a rectangle to cut and a line of text.
const SVG: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50mm\" height=\"30mm\" viewBox=\"0 0 50 30\">\n  <rect x=\"2\" y=\"2\" width=\"20\" height=\"10\" fill=\"none\" stroke=\"#ff0000\"/>\n  <rect x=\"26\" y=\"2\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"#0000ff\"/>\n  <text x=\"5\" y=\"25\" font-size=\"6\" fill=\"none\" stroke=\"#00ff00\">Hi</text>\n</svg>\n";

/// A small plate in DXF: two contours.
const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nCUT\n90\n4\n70\n1\n10\n1\n20\n1\n10\n39\n20\n1\n10\n39\n20\n24\n10\n1\n20\n24\n0\nCIRCLE\n8\nCUT\n10\n7\n20\n18\n40\n1.5\n0\nENDSEC\n0\nEOF\n";

/// A program for a laser in the dynamic mode (`M4`) of the kind that GRBL runs: it starts with a move, so a byte order mark would hide it.
const GCODE: &str =
    "G0 X1 Y1\nG21\nG90\nM4 S0\nG1 X10 Y1 F1000 S500\nG1 X10 Y10\nG1 X1 Y10\nM5\nM2\n";

/// A settings file: the bed and the full power of the machine.
const CONFIG: &str = "# the machine\n[machine]\nbed_x_mm = 300\nbed_y_mm = 200\ns_max = 1000\nmax_power_percent = 60\n";

/// The saved answer of a controller to `$$` with the laser mode on (`$32=1`).
const DUMP: &str =
    "$13=0\n$30=1000\n$31=0\n$32=1\n$110=6000.000\n$111=6000.000\n$130=400\n$131=300\nok\n";

/// A sample, the reader that it is held to and what the command line makes of it.
struct Sample {
    name: &'static str,
    ext: &'static str,
    text: &'static str,
    reader: Reader,
    kind: Kind,
}

fn samples() -> Vec<Sample> {
    vec![
        Sample {
            name: "lbrn2",
            ext: "lbrn2",
            text: LBRN2,
            reader: read_lbrn2,
            kind: Kind::Drawing,
        },
        Sample {
            name: "lbrn2 inventory",
            ext: "lbrn2",
            text: LBRN2,
            reader: inventory_lbrn2,
            kind: Kind::Drawing,
        },
        Sample {
            name: "svg",
            ext: "svg",
            text: SVG,
            reader: read_svg,
            kind: Kind::Drawing,
        },
        Sample {
            name: "dxf",
            ext: "dxf",
            text: DXF,
            reader: read_dxf,
            kind: Kind::Drawing,
        },
        Sample {
            name: "gcode",
            ext: "nc",
            text: GCODE,
            reader: read_gcode,
            kind: Kind::Gcode,
        },
        Sample {
            name: "settings",
            ext: "cfg",
            text: CONFIG,
            reader: read_config,
            kind: Kind::Config,
        },
        Sample {
            name: "controller listing",
            ext: "txt",
            text: DUMP,
            reader: read_dump,
            kind: Kind::Dump,
        },
    ]
}

/// The failures of every sample and variant, as words that carry no file name.
fn failures_of(only: &[Variant]) -> Vec<String> {
    let mut failed = Vec::new();
    for sample in samples() {
        let base = outcome(|| (sample.reader)(sample.text.as_bytes()));
        for &variant in only {
            let copy = mutate(sample.text.as_bytes(), variant);
            let got = outcome(|| (sample.reader)(&copy));
            if let Some(why) = judge(sample.kind, variant, &base, &got) {
                failed.push(format!("{} / {}: {why}", sample.name, variant.name()));
            }
        }
    }
    failed
}

#[test]
fn every_sample_is_read_as_it_is() {
    for sample in samples() {
        let got = outcome(|| (sample.reader)(sample.text.as_bytes()));
        match got {
            Outcome::Read(count) => assert!(count > 0, "{}: nothing was found", sample.name),
            other => panic!("{}: {}", sample.name, other.shown()),
        }
    }
}

#[test]
fn the_ten_copies_get_what_they_must_from_every_reader() {
    let failed = failures_of(&ALL);
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn an_empty_file_is_refused_with_its_own_code_except_a_settings_file_that_means_the_defaults() {
    for sample in samples() {
        let got = outcome(|| (sample.reader)(b""));
        if sample.kind == Kind::Config {
            assert!(matches!(got, Outcome::Read(_)), "{}", sample.name);
        } else {
            assert_eq!(
                got,
                Outcome::Refused(CODE_TEXT_EMPTY.to_string()),
                "{}",
                sample.name
            );
        }
    }
}

#[test]
fn a_file_in_utf16_or_latin1_is_refused_and_never_decoded_halfway() {
    for sample in samples() {
        for (variant, code) in [
            (Variant::Utf16Le, CODE_TEXT_UTF16),
            (Variant::Utf16Be, CODE_TEXT_UTF16),
            (Variant::Latin1, CODE_TEXT_NOT_UTF8),
        ] {
            let copy = mutate(sample.text.as_bytes(), variant);
            assert_eq!(
                outcome(|| (sample.reader)(&copy)),
                Outcome::Refused(code.to_string()),
                "{} / {}",
                sample.name,
                variant.name()
            );
        }
    }
}

#[test]
fn a_copy_cut_and_padded_with_zeros_or_with_garbage_at_the_end_is_refused_for_its_nul() {
    for sample in samples() {
        for variant in [Variant::NulFill, Variant::TrailingGarbage] {
            let copy = mutate(sample.text.as_bytes(), variant);
            assert_eq!(
                outcome(|| (sample.reader)(&copy)),
                Outcome::Refused(CODE_TEXT_NUL.to_string()),
                "{} / {}",
                sample.name,
                variant.name()
            );
        }
    }
}

#[test]
fn a_byte_order_mark_and_cr_lf_line_ends_do_not_change_what_is_read() {
    for sample in samples() {
        let base = outcome(|| (sample.reader)(sample.text.as_bytes()));
        for variant in [Variant::BomUtf8, Variant::Crlf] {
            let copy = mutate(sample.text.as_bytes(), variant);
            assert_eq!(
                outcome(|| (sample.reader)(&copy)),
                base,
                "{} / {}",
                sample.name,
                variant.name()
            );
        }
    }
}

#[test]
fn a_copy_that_is_cut_is_read_or_refused_and_nothing_panics() {
    for sample in samples() {
        for variant in [Variant::TruncatedHalf, Variant::Truncated10] {
            let copy = mutate(sample.text.as_bytes(), variant);
            let got = outcome(|| (sample.reader)(&copy));
            assert!(
                !matches!(got, Outcome::Panic | Outcome::Slow),
                "{} / {}: {}",
                sample.name,
                variant.name(),
                got.shown()
            );
        }
    }
}

#[test]
fn a_byte_order_mark_does_not_hide_the_first_word_of_a_program_or_a_listing() {
    // the first move of the program and the first setting of the listing are the ones a mark in front of the text used to hide
    let with = format!("\u{feff}{GCODE}");
    let a = read_gcode(GCODE.as_bytes()).unwrap();
    let b = read_gcode(with.as_bytes()).unwrap();
    assert_eq!(a, b);
    let with = format!("\u{feff}{DUMP}");
    assert_eq!(
        read_dump(DUMP.as_bytes()).unwrap(),
        read_dump(with.as_bytes()).unwrap()
    );
    let dump = eh3d_phoenix_laser::grblset::parse(decode_text(with.as_bytes()).unwrap()).unwrap();
    assert_eq!(dump.get(13), Some(0.0));
    assert_eq!(dump.get(32), Some(1.0));
}

#[test]
fn the_check_of_the_text_says_one_code_for_each_thing_that_is_wrong() {
    let code = |bytes: &[u8]| code_of_error(decode_text(bytes));
    assert_eq!(code(b""), CODE_TEXT_EMPTY);
    assert_eq!(code(&[0xFF, 0xFE, b'a', 0]), CODE_TEXT_UTF16);
    assert_eq!(code(&[0xFE, 0xFF, 0, b'a']), CODE_TEXT_UTF16);
    assert_eq!(code(b"G0 X1\0\0"), CODE_TEXT_NUL);
    assert_eq!(code(b"; caf\xe9\n"), CODE_TEXT_NOT_UTF8);
    // text in UTF-8 with letters of other languages is text, and so is a file with a mark
    assert_eq!(
        decode_text("; caf\u{e9} \u{3042}\n".as_bytes()),
        Ok("; caf\u{e9} \u{3042}\n")
    );
    assert_eq!(decode_text(b"\xef\xbb\xbfG0 X1\n"), Ok("G0 X1\n"));
    // an empty settings file is allowed to be empty, and refused for everything else
    assert_eq!(decode_text_or_empty(b""), Ok(""));
    assert_eq!(code_of_error(decode_text_or_empty(b"a\0")), CODE_TEXT_NUL);
}

fn code_of_error(result: Result<&str, String>) -> String {
    let message = result.expect_err("the file is refused");
    corpus_helper::code_of(&message)
}

/// The command line does the same with the ten copies: it succeeds or fails as with the sample for a mark and for CR LF, and it refuses the rest with the same stable codes.
#[test]
fn the_command_line_holds_to_the_same_rules() {
    let mut failed = Vec::new();
    for sample in samples()
        .into_iter()
        .filter(|s| s.name != "lbrn2 inventory")
    {
        let base = run_cli_on(sample.kind, sample.ext, sample.text.as_bytes());
        assert!(
            !matches!(base, Cli::Slow | Cli::Crashed),
            "{}: {base:?}",
            sample.name
        );
        for &variant in &ALL {
            let copy = mutate(sample.text.as_bytes(), variant);
            let got = run_cli_on(sample.kind, sample.ext, &copy);
            if let Some(why) = judge_cli(sample.kind, variant, &base, &got) {
                failed.push(format!("{} / {}: {why}", sample.name, variant.name()));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn the_samples_that_the_command_line_reads_pass_without_a_word_of_complaint() {
    // the base of the comparison above: a drawing, a program, a settings file and a listing that are fine are not refused
    for sample in samples()
        .into_iter()
        .filter(|s| s.name != "lbrn2 inventory")
    {
        assert_eq!(
            run_cli_on(sample.kind, sample.ext, sample.text.as_bytes()),
            Cli::Ok,
            "{}",
            sample.name
        );
    }
}
