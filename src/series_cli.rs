// =============================================================================
// EH3D-PHOENIX-LASER - src/series_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the options of a series on the command line, shared by `text`, `qr` and `barcode`.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.

use super::{flag, held_to, note_in_journal, switch, whole};
use eh3d_phoenix_laser::gate;
use eh3d_phoenix_laser::gcode_out::{header, sha256_hex, Header};
use eh3d_phoenix_laser::guard::Zone;
use eh3d_phoenix_laser::lbrn2::read_project;
use eh3d_phoenix_laser::pathlist;
use eh3d_phoenix_laser::series::{self, Sheet, Stamp};
use eh3d_phoenix_laser::vartext;
use eh3d_phoenix_laser::vconfig;
use eh3d_phoenix_laser::vector::ReadOptions;
use eh3d_phoenix_laser::window::{same_file, write_atomic};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// What the command line says of a series and of the dates of a text.
#[derive(Debug, Default)]
pub struct SeriesArgs {
    csv: Option<String>,
    counter: Option<String>,
    counter_project: Option<String>,
    counter_file: Option<String>,
    counter_step: Option<String>,
    counter_count: Option<String>,
    rows: Option<String>,
    name_by: Option<String>,
    sheet: Option<String>,
    qty_column: Option<String>,
    date: Option<String>,
    time: Option<String>,
    preview: bool,
}

impl SeriesArgs {
    /// Takes the options out of the arguments and refuses the ones that do not go together.
    pub fn take(args: &mut Vec<String>) -> Result<SeriesArgs, String> {
        let a = SeriesArgs {
            csv: flag(args, "--csv")?,
            counter: flag(args, "--counter")?,
            counter_project: flag(args, "--counter-project")?,
            counter_file: flag(args, "--counter-file")?,
            counter_step: flag(args, "--counter-step")?,
            counter_count: flag(args, "--counter-count")?,
            rows: flag(args, "--rows")?,
            name_by: flag(args, "--name-by")?,
            sheet: flag(args, "--sheet")?,
            qty_column: flag(args, "--qty-column")?,
            date: flag(args, "--date")?,
            time: flag(args, "--time")?,
            preview: switch(args, "--preview"),
        };
        let counters = [&a.counter, &a.counter_project, &a.counter_file]
            .iter()
            .filter(|c| c.is_some())
            .count();
        if counters > 1 {
            return Err(
                "--counter, --counter-project and --counter-file cannot be given together".into(),
            );
        }
        if a.counter_file.is_none() && (a.counter_step.is_some() || a.counter_count.is_some()) {
            return Err("--counter-step and --counter-count are for --counter-file".into());
        }
        if !a.is_series() {
            let lone = [
                (a.preview, "--preview"),
                (a.rows.is_some(), "--rows"),
                (a.name_by.is_some(), "--name-by"),
                (a.sheet.is_some(), "--sheet"),
            ];
            if let Some((_, name)) = lone.iter().find(|(given, _)| *given) {
                return Err(format!(
                    "{name} is for a series: it needs --csv, --counter, --counter-project or --counter-file"
                ));
            }
        }
        if a.name_by.is_some() && (a.csv.is_none() || a.sheet.is_some()) {
            return Err(
                "--name-by names one file for each row of a --csv file: not with --sheet".into(),
            );
        }
        if a.qty_column.is_some() && (a.csv.is_none() || a.sheet.is_none()) {
            return Err(
                "--qty-column says how many of each row of a --csv file go on the --sheet".into(),
            );
        }
        if a.counter_file.is_some() && a.rows.is_some() {
            return Err(
                "--rows cannot be used with --counter-file: the file counts whole runs".into(),
            );
        }
        Ok(a)
    }

    pub fn is_series(&self) -> bool {
        self.csv.is_some()
            || self.counter.is_some()
            || self.counter_project.is_some()
            || self.counter_file.is_some()
    }

    /// Whether a date or a time was given.
    pub fn has_stamp(&self) -> bool {
        self.date.is_some() || self.time.is_some()
    }

    /// The moment of the texts: the one that was given, and the clock of the computer in universal time for what was not.
    fn stamp(&self) -> Result<Stamp, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "the clock of the computer is before 1970".to_string())?;
        let mut s = Stamp::from_unix(now.as_secs());
        if let Some(d) = &self.date {
            s = s.with_date(d)?;
        }
        if let Some(t) = &self.time {
            s = s.with_time(t)?;
        }
        Ok(s)
    }

    /// The template with its `{date}` and `{time}` written.
    pub fn stamped(&self, template: &str, columns: &[String]) -> Result<String, String> {
        series::expand_stamp(template, &self.stamp()?, columns)
    }
}

/// What the programs of a series are held to and said of.
pub struct SeriesJob<'a> {
    pub machine: &'a vconfig::Machine,
    pub zones: &'a [Zone],
    pub overscan_mm: f64,
    pub journal: &'a vconfig::JournalSettings,
    /// The most minutes a sheet may take to burn.
    pub max_minutes: f64,
    pub config: Option<&'a str>,
    pub read: &'a ReadOptions,
    /// What the header of a program says it is made with.
    pub what: &'a str,
}

/// What makes the program of a text with its lower left corner at a place, with its size in millimetres.
pub type Make<'a> = dyn Fn(&str, (f64, f64)) -> Result<(String, (f64, f64)), String> + 'a;

/// `--counter START[,STEP[,COUNT]]`: the first value, the step (1) and how many values (the rows of the CSV file when there is one).
fn counter_from_spec(spec: &str, rows: Option<usize>) -> Result<vartext::Counter, String> {
    let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
    if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.is_empty()) {
        return Err("--counter needs START[,STEP[,COUNT]]".into());
    }
    let start = whole_number(parts[0], "the start of --counter")?;
    let step = match parts.get(1) {
        Some(t) => whole_number(t, "the step of --counter")?,
        None => 1,
    };
    let count = match parts.get(2) {
        Some(t) => usize::try_from(whole_number(t, "the count of --counter")?)
            .map_err(|_| "the count of --counter is not negative".to_string())?,
        None => {
            rows.ok_or("--counter needs a count (START,STEP,COUNT) when there is no CSV file")?
        }
    };
    vartext::Counter::new(start, step, count)
}

fn whole_number(t: &str, what: &str) -> Result<i64, String> {
    t.parse::<i64>()
        .map_err(|_| format!("{what} is '{t}': it must be a whole number"))
}

/// The counter that a file keeps between runs: the file holds the next value, and 1 is the first when there is no file yet.
fn counter_of_file(
    args: &SeriesArgs,
    path: &str,
    rows: Option<usize>,
) -> Result<vartext::Counter, String> {
    let start = match fs::metadata(path) {
        Ok(meta) if meta.len() > 64 => {
            return Err(format!(
                "{path}: this is not a counter file: it holds one number"
            ))
        }
        Ok(_) => {
            let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
            let text = String::from_utf8_lossy(&bytes);
            whole_number(text.trim(), &format!("{path}: the counter"))?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 1,
        Err(e) => return Err(format!("{path}: {e}")),
    };
    let step = match &args.counter_step {
        Some(t) => whole_number(t, "--counter-step")?,
        None => 1,
    };
    let count = match &args.counter_count {
        Some(t) => whole(t, "--counter-count")? as usize,
        None => rows.unwrap_or(1),
    };
    vartext::Counter::new(start, step, count)
}

/// Writes the programs of a series: one for each row, or one with all of them on a sheet. `make` gives the program of a text with its lower left corner at a place and its size in
/// millimetres. Every program is worked out and checked before the first one is written.
pub fn run(
    out: Option<&String>,
    template: &str,
    args: &SeriesArgs,
    job: &SeriesJob,
    make: &Make,
) -> Result<(), String> {
    let lim = job.read.limits;
    let (csv, csv_bytes) = match &args.csv {
        Some(path) => {
            let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
            if meta.len() > lim.max_csv_bytes as u64 {
                return Err(format!(
                    "{path}: {}: the file is larger than {} bytes (max_csv_bytes)",
                    vartext::CODE_CSV,
                    lim.max_csv_bytes
                ));
            }
            let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
            let text = String::from_utf8(bytes.clone()).map_err(|_| {
                format!("{path}: {}: the file is not UTF-8 text", vartext::CODE_CSV)
            })?;
            (
                Some(vartext::parse_csv(&text, &lim).map_err(|e| format!("{path}: {e}"))?),
                Some((path, bytes)),
            )
        }
        None => (None, None),
    };
    let rows = csv.as_ref().map(|c| c.rows.len());
    let counter = match (&args.counter, &args.counter_project, &args.counter_file) {
        (Some(spec), _, _) => Some(counter_from_spec(spec, rows)?),
        (None, Some(path), _) => {
            let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
            let project = read_project(&bytes, job.read).map_err(|e| format!("{path}: {e}"))?;
            let vt = project
                .variable_text
                .ok_or_else(|| format!("{path}: the project has no variable text"))?;
            Some(vt.counter().map_err(|e| format!("{path}: {e}"))?)
        }
        (None, None, Some(path)) => Some(counter_of_file(args, path, rows)?),
        (None, None, None) => None,
    };
    let columns = csv.as_ref().map_or(&[][..], |c| c.header.as_slice());
    let template = args.stamped(template, columns)?;
    let texts = vartext::plan(&template, csv.as_ref(), counter.as_ref(), &lim)?;
    let (first, last) = match &args.rows {
        Some(spec) => series::parse_rows(spec, texts.len())?,
        None => (0, texts.len() - 1),
    };
    let chosen = &texts[first..=last];
    if args.preview {
        for (i, text) in chosen.iter().enumerate() {
            println!("row {}: {}", first + i + 1, text.replace('\n', " / "));
        }
        println!("{} rows, nothing written", chosen.len());
        return Ok(());
    }
    let sheet = args.sheet.as_deref().map(Sheet::parse).transpose()?;
    let out = out.ok_or("a series needs an output file")?;
    let out_path = Path::new(out);
    let made_from: Vec<&str> = [
        job.config,
        args.csv.as_deref(),
        args.counter_project.as_deref(),
        args.counter_file.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let names = args
        .name_by
        .as_deref()
        .map(|column| {
            let csv = csv.as_ref().ok_or("--name-by needs a --csv file")?;
            series::names_by_column(csv, column)
        })
        .transpose()?;
    let origin = job.machine.origin;
    // the programs, each with the place of its row (or the one of the sheet)
    let mut programs: Vec<(PathBuf, String)> = Vec::new();
    // what an error of a program is called: its row, or the file of the sheet
    let mut called: Vec<String> = Vec::new();
    let mut on_sheet = 0;
    if let Some(sheet) = sheet {
        // the rows as many times as their quantity says
        let repeated: Vec<String>;
        let chosen = match (&args.qty_column, &csv) {
            (Some(column), Some(csv)) => {
                let quantities = series::quantities(csv, column, lim.max_csv_rows)?;
                repeated = chosen
                    .iter()
                    .zip(&quantities[first..=last])
                    .flat_map(|(text, &n)| std::iter::repeat_n(text.clone(), n))
                    .collect();
                if repeated.is_empty() {
                    return Err(format!("the column {column} asks for nothing"));
                }
                &repeated[..]
            }
            _ => chosen,
        };
        on_sheet = chosen.len();
        let mut cell = (0.0f64, 0.0f64);
        for (i, text) in chosen.iter().enumerate() {
            let (_, size) =
                make(text, origin).map_err(|e| format!("row {}: {e}", first + i + 1))?;
            cell = (cell.0.max(size.0), cell.1.max(size.1));
        }
        let mut parts = Vec::with_capacity(chosen.len());
        for (i, (text, place)) in chosen
            .iter()
            .zip(sheet.places(chosen.len(), cell, origin))
            .enumerate()
        {
            let (gcode, _) =
                make(text, place).map_err(|e| format!("row {}: {e}", first + i + 1))?;
            parts.push(gcode);
        }
        let joined = series::join(&parts);
        let minutes = series::burn_minutes(&joined);
        if minutes > job.max_minutes + 1e-9 {
            return Err(format!(
                "burning the sheet would take about {minutes:.1} minutes: it can take at most {} (max_minutes)",
                job.max_minutes
            ));
        }
        called.push(out.to_string());
        programs.push((out_path.to_path_buf(), joined));
    } else {
        let width = texts.len().to_string().len().max(3);
        let stem = out_path
            .file_stem()
            .map_or_else(|| "text".to_string(), |s| s.to_string_lossy().into_owned());
        let ext = out_path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        for (i, text) in chosen.iter().enumerate() {
            let row = first + i;
            let (gcode, _) = make(text, origin).map_err(|e| format!("row {}: {e}", row + 1))?;
            let part = match (&names, &counter, &args.counter_file) {
                (Some(n), _, _) => n[row].clone(),
                (None, Some(k), Some(_)) => format!("{:0width$}", k.value(row)?),
                _ => format!("{:0width$}", row + 1),
            };
            called.push(format!("row {}", row + 1));
            programs.push((
                out_path.with_file_name(format!("{stem}_{part}{ext}")),
                gcode,
            ));
        }
    }
    for file in programs.iter().map(|p| p.0.as_path()).chain([out_path]) {
        if made_from.iter().any(|c| same_file(Path::new(c), file)) {
            return Err(format!(
                "{}: the output would be written over a file it is made from",
                file.display()
            ));
        }
    }
    let tools = format!("laser, S 0-{}, {}", job.machine.s_max, job.what);
    let source = csv_bytes.as_ref().map(|(path, bytes)| {
        let name = Path::new(path)
            .file_name()
            .map_or((*path).to_string(), |n| n.to_string_lossy().into_owned());
        (name, sha256_hex(bytes))
    });
    // every program is checked before the first one is written
    let limits = held_to(job.machine, job.overscan_mm);
    let mut checked: Vec<(&PathBuf, String)> = Vec::new();
    for ((file, gcode), called) in programs.iter().zip(&called) {
        let gcode = job
            .machine
            .laser_mode
            .apply(gcode, job.machine.overscan_mm)
            .map_err(|e| format!("{called}: {e}"))?
            .gcode;
        let head = header(&Header {
            generator: "phoenix-laser",
            version: env!("CARGO_PKG_VERSION"),
            source: source.as_ref().map(|(n, h)| (n.as_str(), h.clone())),
            tools: &tools,
        });
        let text = format!("{head}{gcode}");
        gate::before_write(&text, &limits, job.zones).map_err(|e| format!("{called}: {e}"))?;
        checked.push((file, text));
    }
    // every program is free before the first is written; the counter is kept up to date on purpose
    for (file, _) in &checked {
        crate::outfile::free(file)?;
    }
    for (file, text) in &checked {
        crate::outfile::write_text(file, text)?;
        note_in_journal(job.journal, &file.to_string_lossy(), text, "auto: written");
    }
    // the counter moves on only once the programs are written
    if let (Some(path), Some(k)) = (&args.counter_file, &counter) {
        write_atomic(Path::new(path), &format!("{}\n", k.value(k.count)?))?;
    }
    let shown =
        |p: Option<&(PathBuf, String)>| p.map_or(String::new(), |p| p.0.display().to_string());
    if sheet.is_some() {
        println!("{on_sheet} rows on one sheet, written to {out}");
    } else {
        println!(
            "{} programs written next to {out}, from {} to {}",
            programs.len(),
            shown(programs.first()),
            shown(programs.last())
        );
    }
    Ok(())
}
