// =============================================================================
// EH3D-PHOENIX-LASER - tests/grblset.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The saved listing of the settings of a controller compared with a program, and the meaning of its alarms and errors. No machine and no port: the listings are written here.

use eh3d_phoenix_laser::grblcodes::{explain, read_answer, Answer, ALARMS, ERRORS};
use eh3d_phoenix_laser::grblset::{
    arc_side, check, parse, ArcSide, Expect, Kind, ARC_COARSER_FACTOR, MAX_DUMP_BYTES,
};
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::verify::{verify, Limits};
use std::process::Command;

const GOOD: &str =
    "$13=0\n$30=1000\n$31=0\n$32=1\n$110=6000.000\n$111=6000.000\n$130=400\n$131=300\nok\n";

fn expect() -> Expect {
    Expect {
        s_max: 1000,
        bed_mm: Some((400.0, 300.0)),
        max_feed_mm_min: Some(3000.0),
        arc_tolerance_mm: None,
    }
}

fn kinds(listing: &str) -> Vec<Kind> {
    check(&parse(listing).unwrap(), &expect())
        .iter()
        .map(|f| f.kind)
        .collect()
}

#[test]
fn a_listing_is_read_with_its_comments_and_everything_else_is_left_alone() {
    let d = parse(
        "\u{feff}[VER:1.1h]\r\n$N0=G54\r\n$32=1 (laser mode)\r\n  $30 = 255  \r\nok\r\n$32=1\r\n",
    );
    let d = d.unwrap();
    assert_eq!(d.len(), 2);
    assert_eq!(
        (d.get(32), d.get(30), d.get(0)),
        (Some(1.0), Some(255.0), None)
    );
}

#[test]
fn a_listing_that_cannot_be_believed_is_an_error() {
    for (text, words) in [
        ("$32=on\n", "line 1"),
        ("$30=1000\n$32=\n", "line 2"),
        ("$32=1\n$32=0\n", "twice"),
        ("$30=inf\n", "not a number"),
        ("ok\n", "no setting"),
        ("", "no setting"),
    ] {
        let e = parse(text).unwrap_err();
        assert!(e.contains(words), "{text:?}: {e}");
    }
    assert!(parse(&"x".repeat(MAX_DUMP_BYTES + 1)).is_err());
}

#[test]
fn a_listing_that_agrees_finds_nothing() {
    assert!(kinds(GOOD).is_empty(), "{:?}", kinds(GOOD));
}

#[test]
fn each_setting_that_disagrees_is_found_and_the_unknown_is_serious() {
    let swap = |from: &str, to: &str| kinds(&GOOD.replace(from, to));
    assert_eq!(swap("$32=1", "$32=0"), vec![Kind::LaserModeOff]);
    assert_eq!(swap("$32=1", "$32=2"), vec![Kind::LaserModeOff]);
    assert_eq!(swap("$32=1\n", ""), vec![Kind::LaserModeUnknown]);
    assert_eq!(swap("$30=1000", "$30=255"), vec![Kind::SMaxDiffers]);
    assert_eq!(swap("$30=1000\n", ""), vec![Kind::SMaxUnknown]);
    assert_eq!(swap("$31=0", "$31=10"), vec![Kind::MinPower]);
    assert_eq!(swap("$13=0", "$13=1"), vec![Kind::Inches]);
    assert_eq!(swap("$130=400", "$130=300"), vec![Kind::BedSmaller]);
    assert_eq!(swap("$111=6000.000", "$111=2000"), vec![Kind::SpeedLower]);
    for kind in Kind::ALL {
        assert_eq!(
            kind.serious(),
            matches!(
                kind,
                Kind::LaserModeOff | Kind::LaserModeUnknown | Kind::SMaxDiffers | Kind::SMaxUnknown
            )
        );
    }
}

#[test]
fn soft_limits_that_do_not_fit_the_homing_are_a_warning_and_never_serious() {
    let with = |extra: &str| kinds(&format!("{GOOD}{extra}"));
    assert_eq!(with("$20=0\n$22=1\n"), vec![Kind::SoftLimitsOff]);
    assert_eq!(with("$20=1\n$22=0\n"), vec![Kind::SoftLimitsNoHoming]);
    assert!(with("$20=1\n$22=1\n").is_empty());
    assert!(with("$20=0\n$22=0\n").is_empty());
    // what the listing does not give is not guessed
    assert!(with("$20=0\n").is_empty());
    assert!(with("$22=1\n").is_empty());
    assert!(!Kind::SoftLimitsOff.serious() && !Kind::SoftLimitsNoHoming.serious());
    // a warning is a note of the verdict: the program still passes, and the serious findings still stop it
    let program = b"G21\nG90\nF3000\nM4 S100\nG1 X10\nM5\nM2\n";
    let limits = Limits::default();
    let mut v = verify(program, &limits).unwrap();
    v.add_controller(
        &parse(&format!("{GOOD}$20=0\n$22=1\n")).unwrap(),
        &limits,
        false,
    );
    assert!(v.passes(), "{:?}", v.problems);
    assert!(v.notes.iter().any(|n| n.contains("$20=0")), "{:?}", v.notes);
    let mut v = verify(program, &limits).unwrap();
    v.add_controller(
        &parse(&format!("{}$20=0\n$22=1\n", GOOD.replace("$32=1", "$32=0"))).unwrap(),
        &limits,
        false,
    );
    assert!(!v.passes());
}

#[test]
fn an_arc_check_much_coarser_than_the_controller_is_a_warning_for_a_program_with_arcs() {
    let with = |tolerance: Option<f64>, extra: &str| -> Vec<Kind> {
        let expect = Expect {
            arc_tolerance_mm: tolerance,
            ..expect()
        };
        check(&parse(&format!("{GOOD}{extra}")).unwrap(), &expect)
            .iter()
            .map(|f| f.kind)
            .collect()
    };
    assert_eq!(with(Some(0.05), "$12=0.002\n"), vec![Kind::ArcCoarse]);
    assert_eq!(with(Some(0.021), "$12=0.002\n"), vec![Kind::ArcCoarse]);
    // within ten times of the controller, a $12 that is not listed or is 0, and no program with arcs: nothing to say
    assert!(with(Some(0.019), "$12=0.002\n").is_empty());
    assert!(with(Some(0.05), "").is_empty());
    assert!(with(Some(0.05), "$12=0\n").is_empty());
    assert!(with(None, "$12=0.002\n").is_empty());
    assert!(!Kind::ArcCoarse.serious() && !Kind::ArcFine.serious());
    // the same factor the other way round: a check much finer than the controller is said too
    assert_eq!(with(Some(0.0001), "$12=0.002\n"), vec![Kind::ArcFine]);
    assert_eq!(with(Some(0.000199), "$12=0.002\n"), vec![Kind::ArcFine]);
    assert!(with(Some(0.0003), "$12=0.002\n").is_empty());
    // the verdict of a program says it when the program has an arc, and passes all the same
    let limits = Limits {
        arc_tolerance_mm: 0.05,
        ..Limits::default()
    };
    let listing = parse(&format!("{GOOD}$12=0.002\n")).unwrap();
    let arc = b"G21\nG90\nF600\nM4 S100\nG2 X10 Y0 I5 J0\nM5\nM2\n";
    let mut v = verify(arc, &limits).unwrap();
    assert!(v.arcs);
    v.add_controller(&listing, &limits, false);
    assert!(v.passes(), "{:?}", v.problems);
    assert!(v.notes.iter().any(|n| n.contains("$12")), "{:?}", v.notes);
    let straight = b"G21\nG90\nF600\nM4 S100\nG1 X10\nM5\nM2\n";
    let mut v = verify(straight, &limits).unwrap();
    assert!(!v.arcs);
    v.add_controller(&listing, &limits, false);
    assert!(!v.notes.iter().any(|n| n.contains("$12")), "{:?}", v.notes);
    // an arc is a word G2 or G3 (also G02 and G03) outside of a comment and not G2.1
    for (text, arcs) in [
        ("G3 X1 Y1 I1 J0", true),
        ("g02 x1 y1 i1", true),
        ("G1 X1 G03 X2", true),
        ("G1 X1 ; G2 X2", false),
        ("G1 X1 (G3) Y2", false),
        ("G1 X1 (a (nested) G2) Y2", false),
        ("G21 G20 G92 X0", false),
        ("G2.1 X1", false),
        ("G12 X1", false),
    ] {
        let program = format!("G90\nF600\n{text}\nM2\n");
        assert_eq!(
            verify(program.as_bytes(), &Limits::default()).unwrap().arcs,
            arcs,
            "{text}"
        );
    }
}

#[test]
fn the_motion_of_the_controller_is_the_slower_axis_and_is_never_guessed() {
    let motion = |text: &str| parse(text).unwrap().motion();
    let m = motion("$32=1\n$110=8000\n$111=6000\n$120=500\n$121=300\n");
    assert_eq!(m.accel_mm_s2, Some(300.0));
    assert_eq!(m.max_rate_mm_min, Some(6000.0));
    // one axis alone says nothing about the other, and a value the program does not work with is left out
    let m = motion("$32=1\n$110=8000\n$120=500\n");
    assert_eq!((m.accel_mm_s2, m.max_rate_mm_min), (None, None));
    let m = motion("$32=1\n$110=0\n$111=6000\n$120=0.5\n$121=200000\n");
    assert_eq!((m.accel_mm_s2, m.max_rate_mm_min), (None, None));
    assert_eq!(motion("$32=1\n"), Default::default());
    // the limits take what the controller lists and keep the rest
    let limits = Limits::default();
    let m = motion("$32=1\n$120=500\n$121=300\n");
    let taken = limits.with_motion(&m);
    assert_eq!(taken.accel_mm_s2, 300.0);
    assert_eq!(taken.rapid_mm_min, limits.rapid_mm_min);
    let m = motion("$32=1\n$110=4000\n$111=5000\n");
    let taken = limits.with_motion(&m);
    assert_eq!(taken.rapid_mm_min, 4000.0);
    assert_eq!(taken.accel_mm_s2, limits.accel_mm_s2);
    assert_eq!(limits.with_motion(&Default::default()), limits);
}

#[test]
fn the_time_of_a_program_follows_the_acceleration_that_the_controller_lists() {
    let program = file(
        "corners.nc",
        "G21\nG90\nF600\nM4 S100\nG1 X20\nG1 Y20\nG1 X0\nG1 Y0\nM5\nM2\n",
    );
    let base = "$13=0\n$30=1000\n$31=0\n$32=1\n";
    let slow = file("slow.txt", &format!("{base}$120=50\n$121=50\n"));
    let quick = file("quick.txt", &format!("{base}$120=20000\n$121=20000\n"));
    let seconds = |args: &[&str]| -> f64 {
        let (ok, out, err) = run(args);
        assert!(ok, "{out}{err}");
        let at = out.find("\"seconds\": ").expect("the record has the time") + 11;
        out[at..]
            .split([',', '\n'])
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    };
    let by_slow = seconds(&["verify", &program, "--controller", &slow, "--json"]);
    let by_quick = seconds(&["verify", &program, "--controller", &quick, "--json"]);
    let by_default = seconds(&["verify", &program, "--json"]);
    assert!(
        by_slow > by_default && by_default > by_quick,
        "{by_slow} {by_default} {by_quick}"
    );
    // an acceleration that the person gave is not taken over by the controller
    let given = seconds(&["verify", &program, "--accel", "1000", "--json"]);
    let kept = seconds(&[
        "verify",
        &program,
        "--accel",
        "1000",
        "--controller",
        &slow,
        "--json",
    ]);
    assert_eq!(given, kept);
    // the report says where the numbers came from, in each language
    let both = file(
        "both.txt",
        &format!("{base}$110=4000\n$111=5000\n$120=500\n$121=300\n"),
    );
    let (ok, out, err) = run(&["report", &program, "--controller", &both, "--lang", "en"]);
    assert!(ok, "{out}{err}");
    assert!(
        out.contains("Time: between") && out.contains("300 mm/s2") && out.contains("4000 mm/min"),
        "{out}"
    );
    let (ok, out, _) = run(&["report", &program, "--controller", &slow, "--lang", "es"]);
    assert!(
        ok && out.contains("solo lista parte de lo necesario"),
        "{out}"
    );
    let (ok, out, _) = run(&[
        "report",
        &program,
        "--controller",
        &file("none.txt", base),
        "--lang",
        "de",
    ]);
    assert!(
        ok && out.contains("weder Beschleunigung noch Höchstgeschwindigkeit"),
        "{out}"
    );
    // with no answer of the controller the report has no such line
    let (ok, out, _) = run(&["report", &program, "--lang", "en"]);
    assert!(ok && !out.contains("Time: between"), "{out}");
}

#[test]
fn every_finding_is_said_in_the_eight_languages_with_the_same_places() {
    for kind in Kind::ALL {
        let s = kind.sentences();
        for (i, text) in s.iter().enumerate() {
            assert!(!text.trim().is_empty(), "{kind:?} {i}");
            for place in ["{0}", "{1}"] {
                assert_eq!(
                    text.contains(place),
                    s[0].contains(place),
                    "{kind:?} {i} {place}"
                );
            }
            // a line of the report, not a page
            assert!(text.chars().count() <= 200, "{kind:?} {i}: {text}");
            assert!(!s[..i].contains(text), "{kind:?} {i} repeats a language");
        }
    }
}

#[test]
fn the_verdict_of_a_program_takes_the_listing_into_account() {
    let program = b"G21\nG90\nF3000\nM4 S100\nG1 X10\nM5\nM2\n";
    let limits = Limits::default();
    let mut v = verify(program, &limits).unwrap();
    v.add_controller(&parse(GOOD).unwrap(), &limits, false);
    assert!(v.passes(), "{:?}", v.problems);
    assert!(v.guards.contains(&"controller_settings"));
    let mut v = verify(program, &limits).unwrap();
    v.add_controller(
        &parse(&GOOD.replace("$32=1", "$32=0").replace("=6000.000", "=1000")).unwrap(),
        &limits,
        false,
    );
    assert!(!v.passes());
    assert!(
        v.problems.iter().any(|p| p.contains("$32=0")),
        "{:?}",
        v.problems
    );
    assert!(v.notes.iter().any(|n| n.contains("3000")), "{:?}", v.notes);
}

#[test]
fn every_alarm_and_error_of_the_table_is_said_in_the_eight_languages() {
    for (table, prefix) in [(ALARMS, "ALARM:"), (ERRORS, "error:")] {
        for (k, (number, sentences)) in table.iter().enumerate() {
            assert!(
                table[..k].iter().all(|(n, _)| n < number),
                "{prefix}{number}"
            );
            for (i, lang) in Lang::ALL.into_iter().enumerate() {
                let got = explain(&format!("{prefix}{number}"), lang).unwrap();
                assert_eq!(got, sentences[i]);
                assert!(
                    !got.trim().is_empty() && got.chars().count() <= 200,
                    "{got}"
                );
                assert!(!sentences[..i].contains(&sentences[i]), "{prefix}{number}");
            }
        }
    }
    assert_eq!(ALARMS.len(), 9);
}

#[test]
fn an_answer_is_read_in_its_ways_and_an_unknown_number_is_never_guessed() {
    assert_eq!(read_answer("ALARM:2"), Some((Answer::Alarm, 2)));
    assert_eq!(read_answer(" alarm 9 "), Some((Answer::Alarm, 9)));
    assert_eq!(read_answer("Error:11"), Some((Answer::Error, 11)));
    for bad in [
        "",
        "ALARM",
        "error:",
        "error:x",
        "ok",
        "alarm:-1",
        "error:99999999999",
    ] {
        assert_eq!(read_answer(bad), None, "{bad}");
        assert!(explain(bad, Lang::En).is_err(), "{bad}");
    }
    assert!(explain("error:200", Lang::En)
        .unwrap_err()
        .contains("not in the table"));
}

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .output()
        .expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn file(name: &str, text: &str) -> String {
    let path = format!("{}/controller-{name}", env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn the_command_line_compares_a_listing_and_ties_it_to_the_check_of_a_program() {
    let good = file("good.txt", GOOD);
    let off = file("off.txt", &GOOD.replace("$32=1", "$32=0"));
    let (ok, out, err) = run(&["controller", &good, "--lang", "es"]);
    assert!(ok, "{err}");
    assert!(out.contains("0 finding(s)"), "{out}");
    let (ok, out, err) = run(&["controller", &off, "--lang", "es"]);
    assert!(!ok);
    assert!(out.contains("modo láser"), "{out}");
    assert!(err.contains("serious"), "{err}");
    let (ok, out, _) = run(&["controller", &good, "--smax", "255", "--lang", "en"]);
    assert!(
        !ok && out.contains("S1000") && out.contains("S255"),
        "{out}"
    );
    let program = file("p.nc", "G21\nG90\nF600\nM4 S100\nG1 X10\nM5\nM2\n");
    let (ok, out, err) = run(&["verify", &program, "--controller", &good]);
    assert!(ok, "{out}{err}");
    let (ok, out, _) = run(&["verify", &program, "--controller", &off, "--json"]);
    assert!(!ok);
    assert!(
        out.contains("controller_settings") && out.contains("$32=0"),
        "{out}"
    );
    let (ok, _, err) = run(&["verify", &program, "--controller", "no-such-file"]);
    assert!(!ok && err.contains("no-such-file"), "{err}");
}

#[test]
fn the_command_line_explains_an_answer() {
    let (ok, out, err) = run(&["explain", "ALARM:1", "--lang", "de"]);
    assert!(ok, "{err}");
    assert!(out.contains("Endschalter"), "{out}");
    let (ok, out, _) = run(&["explain", "error", "11", "--lang", "en"]);
    assert!(ok && out.contains("longer"), "{out}");
    let (ok, _, err) = run(&["explain", "error:200"]);
    assert!(!ok && err.contains("not in the table"), "{err}");
    assert!(!run(&["explain"]).0);
}

#[test]
fn the_checklist_of_the_first_run_is_said_in_the_eight_languages_and_checks_nothing() {
    let codes = ["en", "es", "de", "fr", "it", "ja", "zh", "pt"];
    let mut said: Vec<String> = Vec::new();
    for code in codes {
        let (ok, out, err) = run(&["checklist", "--lang", code]);
        assert!(ok, "{code}: {err}");
        let lines: Vec<&str> = out.lines().collect();
        // a heading, nine steps and a closing line
        assert_eq!(lines.len(), 11, "{code}: {out}");
        for (n, line) in lines[1..10].iter().enumerate() {
            assert!(line.starts_with(&format!("{}. ", n + 1)), "{code}: {line}");
        }
        for line in &lines {
            assert!(line.chars().count() <= 260, "{code}: {line}");
        }
        assert!(!said.contains(&out), "{code} repeats another language");
        said.push(out);
    }
    // the steps that name a command of the program name the same ones in every language
    for out in &said {
        for word in [
            "phoenix-laser controller",
            "phoenix-laser verify",
            "phoenix-laser frame",
            "phoenix-laser record",
        ] {
            assert!(out.contains(word), "{word} is missing");
        }
        assert!(out.contains("$32") && out.contains("$30"));
    }
    // it only prints: it takes no file, and a wrong language or argument is refused
    assert!(!run(&["checklist", "--lang", "xx"]).0);
    assert!(!run(&["checklist", "something"]).0);
}

#[test]
fn the_arc_factor_is_the_same_both_ways_and_exactly_the_factor_is_close() {
    assert_eq!(ARC_COARSER_FACTOR, 10.0);
    // the controller cuts 0.01 mm from the arc: from 0.001 to 0.1 mm is close, either side of it is said
    assert_eq!(arc_side(0.1, 0.01), ArcSide::Close);
    assert_eq!(arc_side(0.001, 0.01), ArcSide::Close);
    assert_eq!(arc_side(0.1001, 0.01), ArcSide::Coarse);
    assert_eq!(arc_side(0.00099, 0.01), ArcSide::Fine);
    assert_eq!(arc_side(0.01, 0.01), ArcSide::Close);
    // a value that is not a positive finite number is never judged
    for bad in [0.0, -0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(arc_side(bad, 0.01), ArcSide::Close, "{bad}");
        assert_eq!(arc_side(0.01, bad), ArcSide::Close, "{bad}");
    }
    // the extremes of the setting (0.0005 to 1 mm) against an ordinary `$12`
    assert_eq!(arc_side(1.0, 0.002), ArcSide::Coarse);
    assert_eq!(arc_side(0.0005, 0.01), ArcSide::Fine);
    assert_eq!(arc_side(0.0005, 0.005), ArcSide::Close);
}

#[test]
fn arc_side_with_a_fixed_seed_is_symmetric_and_agrees_with_the_listing() {
    // a small generator with a fixed seed: a failure is the same failure every time
    let mut state: u64 = 0x5eed_0a2c_1d3f_9b77;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    // numbers over six orders of magnitude, from 0.0001 to 100
    let mut value = move || 10f64.powf((next() % 6000) as f64 / 1000.0 - 4.0);
    for _ in 0..2000 {
        let (a, b) = (value(), value());
        // the swap of the two values swaps the side: coarse becomes fine and close stays close
        let (ab, ba) = (arc_side(a, b), arc_side(b, a));
        let mirrored = match ab {
            ArcSide::Close => ArcSide::Close,
            ArcSide::Coarse => ArcSide::Fine,
            ArcSide::Fine => ArcSide::Coarse,
        };
        assert_eq!(ba, mirrored, "{a} {b}");
        // the finding of a listing says what arc_side says, and says nothing else
        let expect = Expect {
            arc_tolerance_mm: Some(a),
            ..expect()
        };
        let found: Vec<Kind> = check(&parse(&format!("{GOOD}$12={b}\n")).unwrap(), &expect)
            .iter()
            .map(|f| f.kind)
            .collect();
        let want = match ab {
            ArcSide::Close => vec![],
            ArcSide::Coarse => vec![Kind::ArcCoarse],
            ArcSide::Fine => vec![Kind::ArcFine],
        };
        assert_eq!(found, want, "{a} {b}");
    }
}
