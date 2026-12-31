// =============================================================================
// EH3D-PHOENIX-LASER - src/series.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - what a series of texts, QR codes or barcodes needs besides its texts: dates, rows, file names and a sheet.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The parts of a series that are the same for `text`, `qr` and `barcode`: the places `{date}` and `{time}` of the text, the choice of some rows, the names of the files and the
//! programs of all the rows put together on one sheet. Nothing is ever executed, and nothing here reads the clock of the computer unless no date or time was given.

use crate::gcode_out::MODES;
use crate::preview;
use crate::vartext::{Csv, CODE_FIELD, CODE_SERIES};

/// The most columns of a sheet.
pub const MAX_SHEET_COLUMNS: usize = 100;
/// The widest gap between the cells of a sheet, mm.
pub const MAX_SHEET_GAP_MM: f64 = 100.0;
/// The longest name that a field gives to a file, in characters.
pub const MAX_NAME_CHARS: usize = 64;

// ---------------------------------------------------------------- date and time

/// A moment, as it is written in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

fn is_leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 31,
    }
}

impl Stamp {
    /// The moment `seconds` after 1970-01-01 00:00, in universal time.
    pub fn from_unix(seconds: u64) -> Stamp {
        let mut days = seconds / 86_400;
        let rest = seconds % 86_400;
        let mut year = 1970i64;
        loop {
            let n = if is_leap(year) { 366 } else { 365 };
            if days < n {
                break;
            }
            days -= n;
            year += 1;
        }
        let mut month = 1u32;
        while days >= u64::from(days_in_month(year, month)) {
            days -= u64::from(days_in_month(year, month));
            month += 1;
        }
        Stamp {
            year,
            month,
            day: days as u32 + 1,
            hour: (rest / 3600) as u32,
            minute: (rest % 3600 / 60) as u32,
        }
    }

    /// The stamp with the date written as `YYYY-MM-DD`.
    pub fn with_date(mut self, text: &str) -> Result<Stamp, String> {
        let bad = || format!("--date is '{text}': it must be a date as YYYY-MM-DD");
        let mut it = text.split('-');
        let (y, m, d) = (it.next(), it.next(), it.next());
        let (Some(y), Some(m), Some(d), None) = (y, m, d, it.next()) else {
            return Err(bad());
        };
        self.year = y
            .parse()
            .ok()
            .filter(|y| (1970..=9999).contains(y))
            .ok_or_else(bad)?;
        self.month = m
            .parse()
            .ok()
            .filter(|m| (1..=12).contains(m))
            .ok_or_else(bad)?;
        self.day = d
            .parse()
            .ok()
            .filter(|d| (1..=days_in_month(self.year, self.month)).contains(d))
            .ok_or_else(bad)?;
        Ok(self)
    }

    /// The stamp with the time written as `HH:MM`.
    pub fn with_time(mut self, text: &str) -> Result<Stamp, String> {
        let bad = || format!("--time is '{text}': it must be a time as HH:MM");
        let (h, m) = text.split_once(':').ok_or_else(bad)?;
        self.hour = h.parse().ok().filter(|h| *h < 24).ok_or_else(bad)?;
        self.minute = m.parse().ok().filter(|m| *m < 60).ok_or_else(bad)?;
        Ok(self)
    }

    /// The day of the year, from 1.
    pub fn day_of_year(&self) -> u32 {
        (1..self.month)
            .map(|m| days_in_month(self.year, m))
            .sum::<u32>()
            + self.day
    }

    /// The ISO 8601 week (weeks start on Monday, the first one holds the first Thursday) and the year that the week belongs to.
    pub fn iso_week(&self) -> (i64, u32) {
        // 0 is Monday; the first of January of 1970 was a Thursday
        let years: i64 = (1970..self.year)
            .map(|y| if is_leap(y) { 366 } else { 365 })
            .sum();
        let weekday = (years + i64::from(self.day_of_year()) - 1 + 3).rem_euclid(7);
        // the Thursday of the week says which year it is of
        let mut year = self.year;
        let mut thursday = i64::from(self.day_of_year()) - weekday + 3;
        if thursday < 1 {
            year -= 1;
            thursday += if is_leap(year) { 366 } else { 365 };
        } else if thursday > if is_leap(year) { 366 } else { 365 } {
            thursday -= if is_leap(year) { 366 } else { 365 };
            year += 1;
        }
        (year, ((thursday - 1) / 7 + 1) as u32)
    }

    /// The moment written with a format: `YYYY`, `YY`, `MM`, `DD`, `DDD` (day of the year), `WW` (ISO week), `GGGG` and `GG` (the year of that week), `HH` and `mm`; every other
    /// character is written as it is.
    pub fn format(&self, format: &str) -> String {
        let (week_year, week) = self.iso_week();
        let mut out = String::new();
        let mut rest = format;
        while !rest.is_empty() {
            let (used, value) = if rest.starts_with("YYYY") {
                (4, format!("{:04}", self.year))
            } else if rest.starts_with("GGGG") {
                (4, format!("{week_year:04}"))
            } else if rest.starts_with("DDD") {
                (3, format!("{:03}", self.day_of_year()))
            } else if rest.starts_with("YY") {
                (2, format!("{:02}", self.year % 100))
            } else if rest.starts_with("GG") {
                (2, format!("{:02}", week_year % 100))
            } else if rest.starts_with("MM") {
                (2, format!("{:02}", self.month))
            } else if rest.starts_with("DD") {
                (2, format!("{:02}", self.day))
            } else if rest.starts_with("WW") {
                (2, format!("{week:02}"))
            } else if rest.starts_with("HH") {
                (2, format!("{:02}", self.hour))
            } else if rest.starts_with("mm") {
                (2, format!("{:02}", self.minute))
            } else {
                let c = rest.chars().next().unwrap_or(' ');
                (c.len_utf8(), c.to_string())
            };
            out.push_str(&value);
            rest = &rest[used..];
        }
        out
    }
}

/// Writes the places `{date}`, `{date:FORMAT}`, `{time}` and `{time:FORMAT}` of a template, before the other places are filled. A column of the CSV file of the same name keeps the
/// place for itself, `{{` is left as it is, and the braces that a format writes are written twice so that they stay braces.
pub fn expand_stamp(template: &str, stamp: &Stamp, columns: &[String]) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("{{") {
            out.push_str("{{");
            rest = after;
            continue;
        }
        let Some(end) = rest.find('}') else {
            break;
        };
        let inside = rest[1..end].trim();
        let (name, format) = match inside.split_once(':') {
            Some((n, f)) => (n.trim(), Some(f)),
            None => (inside, None),
        };
        let usual = match name {
            "date" => Some("YYYY-MM-DD"),
            "time" => Some("HH:mm"),
            _ => None,
        };
        match usual {
            Some(usual) if !columns.iter().any(|c| c == name) => {
                let format = format.unwrap_or(usual);
                if format.is_empty() || format.chars().count() > 64 || format.contains('{') {
                    return Err(format!(
                        "{CODE_FIELD}: the format of {{{name}}} is from 1 to 64 characters with no brace"
                    ));
                }
                out.push_str(&stamp.format(format));
            }
            _ => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

// ---------------------------------------------------------------- rows and names

/// `--rows N`, `FIRST-LAST`, `FIRST-` or `-LAST` of a series of `total` rows: the places of the first and the last row, from 0.
pub fn parse_rows(spec: &str, total: usize) -> Result<(usize, usize), String> {
    let bad = || {
        format!("{CODE_SERIES}: --rows is '{spec}': it must be a row or a range FIRST-LAST from 1 to {total}")
    };
    let number = |t: &str, usual: usize| {
        if t.trim().is_empty() {
            Ok(usual)
        } else {
            t.trim().parse::<usize>().map_err(|_| bad())
        }
    };
    let (first, last) = match spec.split_once('-') {
        Some((a, b)) if !(a.trim().is_empty() && b.trim().is_empty()) => {
            (number(a, 1)?, number(b, total)?)
        }
        Some(_) => return Err(bad()),
        None => {
            let n = spec.trim().parse::<usize>().map_err(|_| bad())?;
            (n, n)
        }
    };
    if first == 0 || first > last || last > total {
        return Err(bad());
    }
    Ok((first - 1, last - 1))
}

/// A field as part of the name of a file: letters, digits, `-`, `_` and `.` are kept, everything else becomes `_`, no dot stands at either end and the name is cut at
/// [`MAX_NAME_CHARS`].
pub fn file_part(field: &str) -> String {
    let s: String = field
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(MAX_NAME_CHARS)
        .collect();
    s.trim_matches('.').to_string()
}

/// The part that `--name-by COLUMN` gives to the name of the file of each row. Two rows with the same name (also when only the case differs, as some file systems see it) are an
/// error, and so is an empty one.
pub fn names_by_column(csv: &Csv, column: &str) -> Result<Vec<String>, String> {
    let at = csv
        .column(column)
        .ok_or_else(|| format!("{CODE_SERIES}: the CSV file has no column {column}"))?;
    let mut seen = std::collections::HashSet::new();
    csv.rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let name = file_part(row.get(at).map_or("", String::as_str));
            if name.is_empty() {
                return Err(format!(
                    "{CODE_SERIES}: row {}: the column {column} gives no name for a file",
                    i + 1
                ));
            }
            if !seen.insert(name.to_lowercase()) {
                return Err(format!(
                    "{CODE_SERIES}: row {}: the name {name} was given by an earlier row",
                    i + 1
                ));
            }
            Ok(name)
        })
        .collect()
}

/// The quantity of each row, from a column of whole numbers (0 leaves the row out); all together at most `max`.
pub fn quantities(csv: &Csv, column: &str, max: usize) -> Result<Vec<usize>, String> {
    let at = csv
        .column(column)
        .ok_or_else(|| format!("{CODE_SERIES}: the CSV file has no column {column}"))?;
    let mut total = 0usize;
    csv.rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let field = row.get(at).map_or("", String::as_str).trim();
            let n = field.parse::<usize>().ok().filter(|n| *n <= max).ok_or_else(|| {
                format!(
                    "{CODE_SERIES}: row {}: the quantity '{field}' is not a whole number from 0 to {max}",
                    i + 1
                )
            })?;
            total += n;
            if total > max {
                return Err(format!(
                    "{CODE_SERIES}: the quantities add up to more than {max} (max_csv_rows)"
                ));
            }
            Ok(n)
        })
        .collect()
}

// ---------------------------------------------------------------- all the rows on one sheet

/// How the rows are laid out on one sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub columns: usize,
    pub gap_x_mm: f64,
    pub gap_y_mm: f64,
}

impl Sheet {
    /// `--sheet COLUMNS[,GAP[,GAP_Y]]`, with a gap of 5 mm unless it says another.
    pub fn parse(spec: &str) -> Result<Sheet, String> {
        let bad = || {
            format!("{CODE_SERIES}: --sheet is '{spec}': it must be COLUMNS[,GAP[,GAP_Y]] with 1 to {MAX_SHEET_COLUMNS} columns and gaps from 0 to {MAX_SHEET_GAP_MM} mm")
        };
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        if parts.len() > 3 {
            return Err(bad());
        }
        let columns = parts[0]
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=MAX_SHEET_COLUMNS).contains(n))
            .ok_or_else(bad)?;
        let gap = |t: &str| {
            t.parse::<f64>()
                .ok()
                .filter(|v| (0.0..=MAX_SHEET_GAP_MM).contains(v))
                .ok_or_else(bad)
        };
        let gap_x_mm = parts.get(1).map_or(Ok(5.0), |t| gap(t))?;
        let gap_y_mm = parts.get(2).map_or(Ok(gap_x_mm), |t| gap(t))?;
        Ok(Sheet {
            columns,
            gap_x_mm,
            gap_y_mm,
        })
    }

    /// The lower left corner of each of `n` cells of `cell` mm: the rows of the series are read from left to right and from the top down, as on paper, and the lowest row of the
    /// sheet starts at `origin`.
    pub fn places(&self, n: usize, cell: (f64, f64), origin: (f64, f64)) -> Vec<(f64, f64)> {
        let lines = n.div_ceil(self.columns);
        (0..n)
            .map(|i| {
                let (row, column) = (i / self.columns, i % self.columns);
                (
                    origin.0 + column as f64 * (cell.0 + self.gap_x_mm),
                    origin.1 + (lines - 1 - row) as f64 * (cell.1 + self.gap_y_mm),
                )
            })
            .collect()
    }
}

/// The moves of a program of `text`, `qr` or `barcode` without the lines that open and end it.
fn body(program: &str) -> &str {
    let start = program
        .strip_prefix(MODES)
        .and_then(|rest| rest.strip_prefix("M4 S0\n"))
        .unwrap_or(program);
    start.strip_suffix("S0\nM5\nM2\n").unwrap_or(start)
}

/// One program of the programs of the rows, in their order: the laser is off between one and the next.
pub fn join(programs: &[String]) -> String {
    let mut out = format!("{MODES}M4 S0\n");
    for p in programs {
        out.push_str(body(p));
        out.push_str("S0\n");
    }
    out.push_str("M5\nM2\n");
    out
}

/// The minutes that the beam of a program is on, at the feeds that the program gives.
pub fn burn_minutes(program: &str) -> f64 {
    preview::read(program)
        .moves
        .iter()
        .filter(|m| !m.rapid && m.power > 0.0 && m.feed > 0.0)
        .map(|m| m.length() / m.feed)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_of_the_clock_of_unix() {
        let s = Stamp::from_unix(0);
        assert_eq!(
            (s.year, s.month, s.day, s.hour, s.minute),
            (1970, 1, 1, 0, 0)
        );
        // 2024-02-29 13:45
        let s = Stamp::from_unix(1_709_214_300);
        assert_eq!(
            (s.year, s.month, s.day, s.hour, s.minute),
            (2024, 2, 29, 13, 45)
        );
        assert_eq!(s.day_of_year(), 60);
    }

    #[test]
    fn the_iso_week_at_the_turn_of_the_year() {
        let week = |d: &str| Stamp::from_unix(0).with_date(d).unwrap().iso_week();
        assert_eq!(week("1970-01-01"), (1970, 1));
        assert_eq!(week("2021-01-03"), (2020, 53));
        assert_eq!(week("2024-12-30"), (2025, 1));
        assert_eq!(week("2026-12-23"), (2026, 52));
        assert_eq!(week("2026-12-31"), (2026, 53));
    }

    #[test]
    fn a_body_is_what_stands_between_the_opening_and_the_end() {
        let one =
            "G21\nG90\nG54\nG94\nM4 S0\nG0 X1 Y1\nG1 X2 Y1 S10 F600\nS0\nM5\nM2\n".to_string();
        let two = join(&[one.clone(), one]);
        assert_eq!(two.matches("G21").count(), 1);
        assert_eq!(two.matches("M2").count(), 1);
        assert_eq!(two.matches("G1 X2").count(), 2);
        assert!((burn_minutes(&two) - 2.0 / 600.0).abs() < 1e-9);
    }
}
