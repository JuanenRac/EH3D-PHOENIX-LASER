// =============================================================================
// EH3D-PHOENIX-LASER - tests/corpus_helper/mod.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the tests of damaged files share: the ten damaged copies of a sample (the same ten that every program of the suite is held to), a way to say what went wrong without naming a file,
//! the readers that are held to them and the private folder of samples that some tests read when `EH3D_CORPUS` names it.
//!
//! A copy of the table of the common helper of the suite, kept here on purpose: the tests need nothing else of the sibling folder. The behaviour is the same, variant by variant.
//! The samples are never copied into the repository, and a failure shows the variant, a stable code and a short hash, never the name of a file.

#![allow(dead_code)]

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eh3d_phoenix_laser::vector::{
    CODE_TEXT_EMPTY, CODE_TEXT_NOT_UTF8, CODE_TEXT_NUL, CODE_TEXT_UTF16,
};

/// A damaged copy of a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Empty,
    TruncatedHalf,
    Truncated10,
    NulFill,
    TrailingGarbage,
    BomUtf8,
    Crlf,
    Utf16Le,
    Utf16Be,
    Latin1,
}

/// The ten variants.
pub const ALL: [Variant; 10] = [
    Variant::Empty,
    Variant::TruncatedHalf,
    Variant::Truncated10,
    Variant::NulFill,
    Variant::TrailingGarbage,
    Variant::BomUtf8,
    Variant::Crlf,
    Variant::Utf16Le,
    Variant::Utf16Be,
    Variant::Latin1,
];

impl Variant {
    /// The name the variant has in the file names of the private folder.
    pub fn name(self) -> &'static str {
        match self {
            Variant::Empty => "vacio",
            Variant::TruncatedHalf => "trunc_mitad",
            Variant::Truncated10 => "trunc_10b",
            Variant::NulFill => "nul_relleno",
            Variant::TrailingGarbage => "basura_final",
            Variant::BomUtf8 => "bom_utf8",
            Variant::Crlf => "crlf",
            Variant::Utf16Le => "utf16le",
            Variant::Utf16Be => "utf16be",
            Variant::Latin1 => "latin1",
        }
    }

    /// The variant that a name of the private folder says.
    pub fn from_name(name: &str) -> Option<Variant> {
        ALL.into_iter().find(|v| v.name() == name)
    }

    /// The code a reader of text must refuse the variant with, whatever the sample was (the check of the text comes before the reading); `None` where the reading may go either way.
    pub fn text_code(self) -> Option<&'static str> {
        match self {
            Variant::Empty => Some(CODE_TEXT_EMPTY),
            Variant::Utf16Le | Variant::Utf16Be => Some(CODE_TEXT_UTF16),
            Variant::Latin1 => Some(CODE_TEXT_NOT_UTF8),
            Variant::NulFill | Variant::TrailingGarbage => Some(CODE_TEXT_NUL),
            _ => None,
        }
    }
}

/// Whether a code is one of the four that the check of the text gives.
pub fn is_text_code(code: &str) -> bool {
    [
        CODE_TEXT_EMPTY,
        CODE_TEXT_UTF16,
        CODE_TEXT_NUL,
        CODE_TEXT_NOT_UTF8,
    ]
    .contains(&code)
}

/// The sample as text: as UTF-8 when it is, otherwise each byte as the character of the same number.
fn as_text(base: &[u8]) -> String {
    match std::str::from_utf8(base) {
        Ok(text) => text.to_string(),
        Err(_) => base.iter().map(|&byte| byte as char).collect(),
    }
}

/// The damaged copy of `base` for `variant`.
pub fn mutate(base: &[u8], variant: Variant) -> Vec<u8> {
    match variant {
        Variant::Empty => Vec::new(),
        Variant::TruncatedHalf => base[..base.len() / 2].to_vec(),
        Variant::Truncated10 => base[..base.len().min(10)].to_vec(),
        Variant::NulFill => {
            let mut out = base[..base.len() / 2].to_vec();
            out.resize(out.len() + 4096, 0);
            out
        }
        Variant::TrailingGarbage => {
            let mut out = base.to_vec();
            for _ in 0..8 {
                out.extend_from_slice(b"\xff\xfe\x00garbage\x00");
            }
            out
        }
        Variant::BomUtf8 => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(base);
            out
        }
        // Byte by byte: a sample that is not UTF-8 stays not UTF-8.
        Variant::Crlf => {
            let mut out = Vec::with_capacity(base.len());
            let mut before = 0u8;
            for &byte in base {
                if byte == b'\n' && before != b'\r' {
                    out.push(b'\r');
                }
                out.push(byte);
                before = byte;
            }
            out
        }
        Variant::Utf16Le => {
            let mut out = vec![0xFF, 0xFE];
            for unit in as_text(base).encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        Variant::Utf16Be => {
            let mut out = vec![0xFE, 0xFF];
            for unit in as_text(base).encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
        Variant::Latin1 => {
            let mut text = as_text(base);
            text.push_str("\n; caf\u{e9} \u{f1} \u{fc}\n");
            text.chars()
                .map(|c| {
                    if (c as u32) <= 0xFF {
                        c as u32 as u8
                    } else {
                        b'?'
                    }
                })
                .collect()
        }
    }
}

/// A short stable hash of some bytes (FNV-1a, eight hex digits) to name a sample in a message without naming its file.
pub fn short_hash(bytes: &[u8]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for &byte in bytes {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// The words of a failure that may be shown in public: the variant, a stable code and the hash of the sample.
pub fn label(variant: Variant, code: &str, base: &[u8]) -> String {
    format!("{}: {} ({})", variant.name(), code, short_hash(base))
}

/// The stable code a refusal carries: the `PHOENIX-LASER-...` word of its message, or `other` when the message has none.
pub fn code_of(message: &str) -> String {
    const PREFIX: &str = "PHOENIX-LASER-";
    match message.find(PREFIX) {
        Some(at) => message[at..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
            .collect(),
        None => "other".to_string(),
    }
}

/// The longest a reading of one copy may take.
pub const TIME_LIMIT: Duration = Duration::from_secs(10);

/// What a reader did with a copy: it gave something (`Read`, with a number that says how much), refused with a code (`Refused`), panicked (`Panic`) or took too long (`Slow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Read(usize),
    Refused(String),
    Panic,
    Slow,
}

impl Outcome {
    /// The words of the outcome that may be shown in public.
    pub fn shown(&self) -> String {
        match self {
            Outcome::Read(_) => "read".to_string(),
            Outcome::Refused(code) => code.clone(),
            Outcome::Panic => "panic".to_string(),
            Outcome::Slow => "slow".to_string(),
        }
    }
}

/// Runs a reader on a copy and says what it did; a panic is caught and told as `Panic`, so the failure can be shown without the text of the panic.
pub fn outcome(run: impl FnOnce() -> Result<usize, String>) -> Outcome {
    let started = Instant::now();
    let result = quietly(run);
    if started.elapsed() > TIME_LIMIT {
        return Outcome::Slow;
    }
    match result {
        Ok(Ok(count)) => Outcome::Read(count),
        Ok(Err(message)) => Outcome::Refused(code_of(&message)),
        Err(_) => Outcome::Panic,
    }
}

/// A reader of one kind of file: how much it found, or why it refused.
pub type Reader = fn(&[u8]) -> Result<usize, String>;

fn options() -> eh3d_phoenix_laser::vector::ReadOptions {
    eh3d_phoenix_laser::vector::ReadOptions::default()
}

/// The reader of LBRN2 projects.
pub fn read_lbrn2(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::lbrn2::read_lbrn2(bytes, &options()).map(|d| d.shapes.len())
}

/// The reader of the inventory of an LBRN2 project.
pub fn inventory_lbrn2(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::lbrn2::inventory(bytes, &options()).map(|_| 1)
}

/// The reader of SVG drawings.
pub fn read_svg(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::svg::read_svg(bytes, &options()).map(|d| d.shapes.len())
}

/// The reader of DXF drawings.
pub fn read_dxf(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::dxf::read_dxf(bytes, &options()).map(|d| d.shapes.len())
}

/// The check of a G-code program.
pub fn read_gcode(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::verify::verify(bytes, &eh3d_phoenix_laser::verify::Limits::default())
        .map(|v| v.moves)
}

/// The reader of a saved listing of the settings of a controller.
pub fn read_dump(bytes: &[u8]) -> Result<usize, String> {
    eh3d_phoenix_laser::vector::decode_text(bytes)
        .and_then(eh3d_phoenix_laser::grblset::parse)
        .map(|d| d.len())
}

/// The loader of a settings file (it goes through a file of its own, as the program loads it).
pub fn read_config(bytes: &[u8]) -> Result<usize, String> {
    let file = Temp::new("cfg", bytes);
    eh3d_phoenix_laser::vconfig::load(file.path()).map(|s| s.machine.s_max as usize)
}

/// The reader that a file with this extension (any case) is held to, and the kind of command line that reads it.
pub fn reader_of(ext: &str) -> Option<(Reader, Kind)> {
    match ext.to_ascii_lowercase().as_str() {
        "lbrn2" | "lbrn" => Some((read_lbrn2 as Reader, Kind::Drawing)),
        "svg" => Some((read_svg as Reader, Kind::Drawing)),
        "dxf" => Some((read_dxf as Reader, Kind::Drawing)),
        "nc" | "ngc" | "gcode" | "gc" | "gco" => Some((read_gcode as Reader, Kind::Gcode)),
        "cfg" => Some((read_config as Reader, Kind::Config)),
        _ => None,
    }
}

/// What a file is for, which says the command of the command line that reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Drawing,
    Gcode,
    Config,
    Dump,
}

/// A file in the temporary folder of the tests that is removed when it goes out of scope; its name is its own, so tests that run together never share one.
pub struct Temp(PathBuf);

static COUNTER: AtomicUsize = AtomicUsize::new(0);

impl Temp {
    /// Writes `bytes` to a new file with the extension `ext`.
    pub fn new(ext: &str, bytes: &[u8]) -> Temp {
        let name = format!(
            "corpus-{}-{}.{ext}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::write(&path, bytes).expect("a file of the temporary folder is written");
        Temp(path)
    }

    /// Where the file is.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Where the file is, as text.
    pub fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// What the command line did with a file: whether it succeeded, or why it did not (the stable code of its message), or that it took too long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    Ok,
    Refused(String),
    Slow,
    Crashed,
}

/// Runs the command line on `args` and says what it did. The messages go to a file of the temporary folder, so a long one never blocks the program; a run that takes more than [`TIME_LIMIT`] is killed.
pub fn run_cli(args: &[&str]) -> Cli {
    let errors = Temp::new("err", b"");
    let sink = std::fs::File::create(errors.path()).expect("the file of messages is made");
    let mut child = Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(sink)
        .spawn()
        .expect("the program starts");
    let started = Instant::now();
    let status = loop {
        match child.try_wait().expect("the program can be waited for") {
            Some(status) => break status,
            None if started.elapsed() > TIME_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Cli::Slow;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    if status.success() {
        return Cli::Ok;
    }
    match status.code() {
        Some(_) => {
            let text = String::from_utf8_lossy(&std::fs::read(errors.path()).unwrap_or_default())
                .into_owned();
            if text.contains("panicked at") {
                Cli::Crashed
            } else {
                Cli::Refused(code_of(&text))
            }
        }
        None => Cli::Crashed,
    }
}

/// Whether the outcome of a reader on a damaged copy is what it must be; the answer is `None` when it is, or the words of the failure (never the name of a file).
pub fn judge(kind: Kind, variant: Variant, base: &Outcome, got: &Outcome) -> Option<String> {
    if matches!(got, Outcome::Panic | Outcome::Slow) {
        return Some(got.shown());
    }
    // a settings file with nothing in it means the defaults
    let empty_settings = kind == Kind::Config && variant == Variant::Empty;
    if empty_settings {
        return (!matches!(got, Outcome::Read(_)))
            .then(|| format!("expected read, got {}", got.shown()));
    }
    if let Some(code) = variant.text_code() {
        return (*got != Outcome::Refused(code.to_string()))
            .then(|| format!("expected {code}, got {}", got.shown()));
    }
    if matches!(variant, Variant::BomUtf8 | Variant::Crlf) {
        return match (base, got) {
            (Outcome::Read(a), Outcome::Read(b)) if a == b => None,
            // the sample itself is refused as text: its copy keeps that refusal
            (Outcome::Refused(before), Outcome::Refused(code)) if before == code => None,
            (Outcome::Read(_), _) => Some(format!("reads as the sample, got {}", got.shown())),
            (_, Outcome::Refused(code)) if is_text_code(code) => {
                Some(format!("refused as text: {code}"))
            }
            _ => None,
        };
    }
    None
}

/// Whether what the command line did with a damaged copy is what it must be, as [`judge`] says it for a reader.
pub fn judge_cli(kind: Kind, variant: Variant, base: &Cli, got: &Cli) -> Option<String> {
    if matches!(got, Cli::Slow | Cli::Crashed) {
        return Some(format!("{got:?}"));
    }
    if kind == Kind::Config && variant == Variant::Empty {
        return (got != base).then(|| format!("expected {base:?}, got {got:?}"));
    }
    if let Some(code) = variant.text_code() {
        return (*got != Cli::Refused(code.to_string()))
            .then(|| format!("expected {code}, got {got:?}"));
    }
    if matches!(variant, Variant::BomUtf8 | Variant::Crlf) {
        return (got != base).then(|| format!("expected {base:?}, got {got:?}"));
    }
    None
}

/// A small program that passes the check, for the commands that read a settings file along with a program.
pub const PROGRAM: &str =
    "G21\nG90\nM4 S0\nG0 X1 Y1\nG1 X10 Y1 F1000 S500\nG1 X10 Y10\nG1 X1 Y10\nM5\nM2\n";

/// The command line that reads a file of this kind, as the arguments that follow the program name; `program` is the path of a program for the kinds that need one.
pub fn cli_args(kind: Kind, file: &str, program: &str) -> Vec<String> {
    match kind {
        Kind::Drawing => vec!["layers".to_string(), file.to_string()],
        Kind::Gcode => vec!["verify".to_string(), file.to_string()],
        Kind::Config => vec![
            "verify".to_string(),
            program.to_string(),
            "--config".to_string(),
            file.to_string(),
        ],
        Kind::Dump => vec!["controller".to_string(), file.to_string()],
    }
}

/// Runs the command line that reads a file of this kind on the bytes given, and says what it did.
pub fn run_cli_on(kind: Kind, ext: &str, bytes: &[u8]) -> Cli {
    let file = Temp::new(ext, bytes);
    let program = Temp::new("nc", PROGRAM.as_bytes());
    let args = cli_args(kind, &file.text(), &program.text());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_cli(&refs)
}

/// The most files a walk of the private folder returns.
pub const MAX_FILES: usize = 5000;

/// The largest file a walk of the private folder returns, in bytes.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// The private folder named by `EH3D_CORPUS`, when the variable is set and names a folder with no `..` in its path.
pub fn corpus_root() -> Option<PathBuf> {
    let raw = std::env::var_os("EH3D_CORPUS")?;
    let path = Path::new(&raw);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return None;
    }
    let full = path.canonicalize().ok()?;
    full.is_dir().then_some(full)
}

/// The files with the extension `ext` (any case) inside the folder `sub` of `root`, sorted, at most [`MAX_FILES`], none larger than [`MAX_FILE_BYTES`]. Links are not followed.
pub fn files_in(root: &Path, sub: &str, ext: &str) -> Vec<PathBuf> {
    let relative = Path::new(sub);
    if relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::Prefix(_) | Component::RootDir
            )
        })
    {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut pending = vec![root.join(relative)];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                let same = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext));
                let small = entry.metadata().is_ok_and(|m| m.len() <= MAX_FILE_BYTES);
                if same && small {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found.truncate(MAX_FILES);
    found
}

/// The variable that turns a missing private folder into a failure instead of a skipped test (the workflow of the private samples sets it).
#[allow(dead_code)]
pub const ENV_CORPUS_REQUIRED: &str = "EH3D_CORPUS_REQUIRED";

/// The private folder for the test `test`. When `EH3D_CORPUS` names no folder the test is skipped (it prints `SKIPPED` and gets `None`), unless `EH3D_CORPUS_REQUIRED` is set:
/// then the test fails, so a run that was meant to read the samples can never pass without them.
#[allow(dead_code)]
pub fn root_or_skip(test: &str) -> Option<PathBuf> {
    let root = corpus_root();
    if root.is_none() {
        assert!(
            std::env::var_os(ENV_CORPUS_REQUIRED).is_none(),
            "{test}: EH3D_CORPUS does not name a folder and EH3D_CORPUS_REQUIRED is set"
        );
        println!("SKIPPED: {test}: EH3D_CORPUS does not name a folder");
    }
    root
}

/// The end of a walk of the private folder: prints how many samples were read and fails when none was (the folder is named but holds nothing where the test looks: a folder
/// missing, renamed or empty) or when a file of the folder could not be read. Only counts are printed, never a name.
#[allow(dead_code)]
pub fn require_samples(test: &str, read: usize, unreadable: usize) {
    println!("CORPUS-COUNT {test} read={read} unreadable={unreadable}");
    assert_eq!(
        unreadable, 0,
        "{test}: {unreadable} files of the private folder could not be read"
    );
    assert!(
        read > 0,
        "{test}: no sample was read, the private folder holds nothing where this test looks"
    );
}

std::thread_local! {
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `run` and catches a panic without printing its message: the text of a panic of a reader may hold a piece of a private file, and the log of the tests is kept. Panics
/// outside of it (the failures of the test itself, which only carry the variant, a code and a hash) are printed as before.
#[allow(dead_code)]
pub fn quietly<T>(run: impl FnOnce() -> T) -> std::thread::Result<T> {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.with(std::cell::Cell::get) {
                previous(info);
            }
        }));
    });
    let was = QUIET.with(|quiet| quiet.replace(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    QUIET.with(|quiet| quiet.set(was));
    result
}
