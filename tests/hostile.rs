// =============================================================================
// EH3D-PHOENIX-LASER - tests/hostile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Hostile input to every reader of a file, from a fixed seed so a failure comes back the same: the samples of the repository are damaged byte by byte (flipped, cut, doubled, filled with
//! NUL bytes, given numbers of a thousand digits or past the range of an integer) and given to the reader. What is asked: no panic and no loop (a time limit for each input). Other tests
//! read a file near the default limits and ask that it is read well inside the time limit of the program (`max_ms`), and that a time that is spent stops the reading with the name of the
//! limit. The overflow checks of the release profile are run with `cargo test --profile release-checked --test hostile`.

mod corpus_helper;

use std::time::{Duration, Instant};

use corpus_helper::{
    inventory_lbrn2, quietly, read_config, read_dump, read_dxf, read_gcode, read_lbrn2, read_svg,
    short_hash, Reader,
};
use eh3d_phoenix_laser::vector::{Clock, Collector, Limits, ReadOptions, Source};

/// The seed of every test: the same inputs on every computer.
const SEED: u64 = 0x5EED_1A5E_2026_0006;

/// The inputs a reader is given in one test.
const ROUNDS: usize = 250;

/// The longest a reader may take for one input.
const LIMIT: Duration = Duration::from_secs(10);

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What a damaged copy may be given in the middle: numbers that break a sum.
const NUMBERS: [&str; 8] = [
    "99999999999999999999999999999",
    "-9223372036854775808",
    "9223372036854775807",
    "4294967296",
    "1e999",
    "-1e308",
    "0.0000000000000000000000001",
    "nan",
];

/// A damaged copy of `base`, from one to eight damages.
fn damage(rng: &mut Rng, base: &[u8]) -> Vec<u8> {
    let mut out = base.to_vec();
    for _ in 0..=rng.below(8) {
        let at = rng.below(out.len() + 1);
        match rng.below(8) {
            0 if !out.is_empty() => {
                let i = at.min(out.len() - 1);
                out[i] ^= 1 << rng.below(8);
            }
            1 => {
                let n = rng.below(16);
                for _ in 0..n {
                    out.insert(at.min(out.len()), rng.next() as u8);
                }
            }
            2 => out.truncate(at),
            3 if !out.is_empty() => {
                let end = (at + rng.below(64)).min(out.len());
                out.drain(at.min(end)..end);
            }
            4 if !out.is_empty() => {
                let end = (at + rng.below(200)).min(out.len());
                let piece = out[at.min(end)..end].to_vec();
                for _ in 0..=rng.below(20) {
                    out.splice(at.min(out.len())..at.min(out.len()), piece.clone());
                }
            }
            5 => {
                let number = NUMBERS[rng.below(NUMBERS.len())];
                out.splice(at.min(out.len())..at.min(out.len()), number.bytes());
            }
            6 => {
                let n = rng.below(2000);
                out.splice(
                    at.min(out.len())..at.min(out.len()),
                    std::iter::repeat_n(0, n),
                );
            }
            _ => {
                let digits = vec![b'9'; 1 + rng.below(1500)];
                out.splice(at.min(out.len())..at.min(out.len()), digits);
            }
        }
    }
    out
}

/// Runs `read` over the damaged copies of every sample, with the time limit for each.
fn hold(name: &str, samples: &[&str], read: impl Fn(&[u8])) {
    let mut rng = Rng(name
        .bytes()
        .fold(SEED, |h, b| h.rotate_left(5) ^ u64::from(b)));
    for (n, sample) in samples.iter().enumerate() {
        for round in 0..ROUNDS {
            let copy = damage(&mut rng, sample.as_bytes());
            let start = Instant::now();
            let done = quietly(|| read(&copy));
            let tag = format!("{name} #{n} round {round} ({})", short_hash(&copy));
            assert!(done.is_ok(), "{tag}: Panic");
            assert!(start.elapsed() < LIMIT, "{tag}: Slow");
        }
    }
}

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

const LBRN2: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LightBurnProject AppVersion=\"9.9.00\" FormatVersion=\"1\" MirrorY=\"True\">\n    <CutSetting type=\"Cut\">\n        <index Value=\"0\"/>\n        <name Value=\"C00\"/>\n        <maxPower Value=\"50\"/>\n        <speed Value=\"20\"/>\n    </CutSetting>\n    <Shape Type=\"Rect\" CutIndex=\"0\" W=\"20\" H=\"10\" Cr=\"2\">\n        <XForm>1 0 0 1 20 10</XForm>\n    </Shape>\n    <Shape Type=\"Ellipse\" CutIndex=\"0\" Rx=\"5\" Ry=\"3\">\n        <XForm>1 0 0 1 40 10</XForm>\n    </Shape>\n</LightBurnProject>\n";

const GCODE: &str =
    "G0 X1 Y1\nG21\nG90\nM4 S0\nG1 X10 Y1 F1000 S500\nG2 X10 Y10 I0 J4.5\nG1 X1 Y10\nM5\nM2\n";

const DUMP: &str =
    "$13=0\n$30=1000\n$31=0\n$32=1\n$110=6000.000\n$111=6000.000\n$130=400\n$131=300\nok\n";

const CSV: &str = "name,count\n\"Ann, the first\",1\nBob,2\n";

#[test]
fn every_drawing_survives_the_same_damage() {
    let svg = example("plate.svg");
    let dxf = example("plate.dxf");
    hold("svg", &[&svg], |b| {
        let _ = read_svg(b);
    });
    hold("dxf", &[&dxf], |b| {
        let _ = read_dxf(b);
    });
    hold("lbrn2", &[LBRN2], |b| {
        let _ = read_lbrn2(b);
        let _ = inventory_lbrn2(b);
    });
}

#[test]
fn a_program_a_listing_of_a_controller_and_a_file_of_settings_survive_the_same_damage() {
    hold("gcode", &[GCODE], |b| {
        let _ = read_gcode(b);
    });
    hold("dump", &[DUMP], |b| {
        let _ = read_dump(b);
    });
    let plate = example("plate.cfg");
    let safety = example("safety.cfg");
    hold("config", &[&plate, &safety], |b| {
        let _ = read_config(b);
    });
}

#[test]
fn the_other_files_of_the_program_survive_the_same_damage() {
    let materials = example("materials.cfg");
    let starter = example("materials-starter.cfg");
    hold("materials", &[&materials, &starter], |b| {
        let _ = eh3d_phoenix_laser::materials::parse(&String::from_utf8_lossy(b));
    });
    hold("csv", &[CSV], |b| {
        let _ =
            eh3d_phoenix_laser::vartext::parse_csv(&String::from_utf8_lossy(b), &Limits::default());
    });
    hold(
        "book",
        &["[preset birch cut]\nmaterial = wood/birch-plywood\npower = 70\nspeed = 600\npasses = 2\n"],
        |b| {
            let _ = eh3d_phoenix_laser::presets::Book::from_text(&String::from_utf8_lossy(b));
        },
    );
}

/// A drawing that is read well inside the time limit: the reader, the text and what it holds, near the default limits.
fn near_the_limits(name: &str, read: Reader, text: &str) {
    let limits = Limits::default();
    assert!(
        text.len() <= limits.max_file_bytes,
        "{name}: the sample is over the byte limit"
    );
    let start = Instant::now();
    let got = read(text.as_bytes());
    let spent = start.elapsed();
    assert!(
        spent < Duration::from_millis(limits.max_ms * 3),
        "{name}: Slow ({spent:?})"
    );
    // the reading either ends or stops with the name of a limit: never with a panic or without a word
    if let Err(message) = got {
        assert!(message.contains("max_"), "{name}: {message}");
    }
}

#[test]
fn a_drawing_near_the_limits_is_read_inside_the_time_limit() {
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"500mm\" height=\"500mm\" viewBox=\"0 0 500 500\">",
    );
    for i in 0..50_000 {
        svg.push_str(&format!(
            "<path d=\"M{} 0 L{} 10 L{} 20 Z\"/>",
            i % 400,
            i % 400 + 5,
            i % 400 + 2
        ));
    }
    svg.push_str("</svg>");
    near_the_limits("svg", read_svg, &svg);

    let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
    for i in 0..60_000 {
        dxf.push_str(&format!(
            "0\nLINE\n10\n{}\n20\n0\n11\n{}\n21\n5\n",
            i % 900,
            i % 900 + 1
        ));
    }
    dxf.push_str("0\nENDSEC\n0\nEOF\n");
    near_the_limits("dxf", read_dxf, &dxf);

    let mut lbrn2 = String::from(
        "<?xml version=\"1.0\"?>\n<LightBurnProject FormatVersion=\"1\">\n<CutSetting type=\"Cut\"><index Value=\"0\"/><name Value=\"C00\"/><maxPower Value=\"50\"/><speed Value=\"20\"/></CutSetting>\n",
    );
    for i in 0..30_000 {
        lbrn2.push_str(&format!(
            "<Shape Type=\"Rect\" CutIndex=\"0\" W=\"3\" H=\"2\" Cr=\"0\"><XForm>1 0 0 1 {} 5</XForm></Shape>\n",
            i % 400
        ));
    }
    lbrn2.push_str("</LightBurnProject>\n");
    near_the_limits("lbrn2", read_lbrn2, &lbrn2);
    near_the_limits("lbrn2 inventory", inventory_lbrn2, &lbrn2);

    let mut gcode = String::from("G21\nG90\nM4 S0\n");
    for i in 0..200_000 {
        gcode.push_str(&format!("G1 X{} Y{} F1000 S300\n", i % 300, (i * 3) % 200));
    }
    gcode.push_str("M5\nM2\n");
    near_the_limits("gcode", read_gcode, &gcode);
}

#[test]
fn a_time_that_is_spent_stops_the_reading_with_the_name_of_the_limit() {
    // the readers check the time at every element, entity and shape through the collector, whose clock is the one the limit starts
    let limits = Limits {
        max_ms: 0,
        ..Limits::default()
    };
    std::thread::sleep(Duration::from_millis(5));
    let mut col = Collector::new(Source::Svg, limits);
    std::thread::sleep(Duration::from_millis(5));
    let pts = || vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)];
    let message = col.push("default", None, pts(), true).unwrap_err();
    assert!(message.contains("max_ms"), "{message}");
    assert!(col.tick().unwrap_err().contains("max_ms"));
    let clock = Clock::start(&limits);
    std::thread::sleep(Duration::from_millis(5));
    assert!(clock.check().unwrap_err().contains("max_ms"));
    // with the default time the same shape is taken
    let mut col = Collector::new(Source::Svg, Limits::default());
    assert!(col.push("default", None, pts(), true).is_ok());
}

#[test]
fn the_time_limit_is_a_setting_with_a_range() {
    let mut options = ReadOptions::default();
    assert_eq!(options.limits.max_ms, 10_000);
    options.limits.max_ms = 99;
    assert!(options.validate().is_err());
    options.limits.max_ms = 600_001;
    assert!(options.validate().is_err());
    options.limits.max_ms = 600_000;
    assert!(options.validate().is_ok());
    let loaded = eh3d_phoenix_laser::vconfig::parse("[limits]\nmax_ms = 2500\n").unwrap();
    assert_eq!(loaded.read.limits.max_ms, 2500);
    assert!(eh3d_phoenix_laser::vconfig::parse("[limits]\nmax_ms = 5\n").is_err());
    assert!(eh3d_phoenix_laser::vconfig::parse("[limits]\nmax_ms = soon\n").is_err());
}
