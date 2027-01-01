// =============================================================================
// EH3D-PHOENIX-LASER - src/postproc.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - post-processors: a program written again for another firmware, from a description that is only data.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A program of this program (GRBL, dynamic power) written again for another firmware. What differs between firmwares is data: the full scale of the power, how many decimals it has,
//! the lines that open and close a program and the words of the air assist. There is one built in for Smoothie (`smoothie`) and one for Marlin with inline power (`marlin`), and a file
//! of `key = value` lines describes another (`base`, `name`, `power_max`, `decimals`, `start`, `end`, `air_on`, `air_off`; several lines of one key are written with `|`).
//!
//! Nothing here can turn a laser on by itself: the lines of a description may only choose units and modes, switch the beam with `S0` and work the air. The program that is read passes
//! the check of the program first, every move carries its own power, a rapid move carries `S0`, a power is never rounded up, and what is written is read back with the G-code reader
//! of the suite. The result is a file: it is never sent to a machine, and none of these words was tried on a controller.

use std::path::Path;

use eh3d_parser_gcode::{interpret, parse, Dialect, Severity};

use crate::gcode_out::number as n;
use crate::vector::Pt;

/// The largest description that is read.
pub const MAX_POST_BYTES: u64 = 64 * 1024;
const MAX_LINES: usize = 20;

/// How a program is written for a firmware.
#[derive(Debug, Clone, PartialEq)]
pub struct Post {
    pub name: String,
    /// The value of `S` that is full power.
    pub power_max: f64,
    /// Decimals of `S`, from 0 to 3.
    pub decimals: u32,
    pub start: Vec<String>,
    pub end: Vec<String>,
    pub air_on: Vec<String>,
    pub air_off: Vec<String>,
}

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|l| (*l).to_string()).collect()
}

/// The words of a line, as letter and number; `I` alone (the inline power of Marlin) has no number.
fn words(line: &str) -> Result<Vec<(char, Option<f64>)>, String> {
    line.split_whitespace()
        .map(|token| {
            let mut chars = token.chars();
            let letter = chars.next().unwrap_or(' ').to_ascii_uppercase();
            let rest = chars.as_str();
            if rest.is_empty() && letter == 'I' {
                return Ok((letter, None));
            }
            rest.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && letter.is_ascii_uppercase())
                .map(|v| (letter, Some(v)))
                .ok_or_else(|| format!("'{token}' is not a word"))
        })
        .collect()
}

/// A line that opens or closes a program: units and modes, the beam switched with `S0`, and the air.
fn check_frame_line(line: &str) -> Result<(), String> {
    let ws = words(line)?;
    let mut beam_on_word = false;
    let mut zero = false;
    for (letter, value) in ws {
        match (letter, value) {
            ('G', Some(v)) if [21.0, 90.0, 54.0, 94.0].contains(&v) => {}
            ('M', Some(v)) if v == 3.0 || v == 4.0 => beam_on_word = true,
            ('M', Some(v)) if [2.0, 5.0, 7.0, 8.0, 9.0, 400.0].contains(&v) => {}
            ('S', Some(0.0)) => zero = true,
            ('I', None) => {}
            _ => {
                return Err(format!(
                    "'{line}': only G21, G90, G54, G94, M2, M3, M4, M5, M7, M8, M9, M400, I and S0 are taken"
                ))
            }
        }
    }
    if beam_on_word && !zero {
        return Err(format!("'{line}': M3 and M4 need S0 on the same line"));
    }
    Ok(())
}

/// A line that works the air: `M7`, `M8` or `M9` and nothing else.
fn check_air_line(line: &str) -> Result<(), String> {
    match words(line)?.as_slice() {
        [('M', Some(v))] if [7.0, 8.0, 9.0].contains(v) => Ok(()),
        _ => Err(format!("'{line}': a line of the air is M7, M8 or M9")),
    }
}

impl Post {
    /// The one that comes with the program for a name (`smoothie` or `marlin`).
    pub fn built_in(name: &str) -> Option<Post> {
        match name.trim().to_ascii_lowercase().as_str() {
            "smoothie" => Some(Post {
                name: "smoothie".to_string(),
                power_max: 1.0,
                decimals: 3,
                start: lines(&["G21", "G90", "G54", "G94"]),
                end: lines(&["M400"]),
                air_on: lines(&["M8"]),
                air_off: lines(&["M9"]),
            }),
            "marlin" => Some(Post {
                name: "marlin".to_string(),
                power_max: 255.0,
                decimals: 0,
                start: lines(&["G21", "G90", "G54", "G94", "M3 I S0"]),
                end: lines(&["M5", "M400"]),
                air_on: lines(&["M8"]),
                air_off: lines(&["M9"]),
            }),
            _ => None,
        }
    }

    /// Reads a description. A key that is not known, a value out of range and a line that could turn the laser on are errors that name the line.
    pub fn from_text(text: &str) -> Result<Post, String> {
        let mut pairs = Vec::new();
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: not a key = value", number + 1))?;
            pairs.push((number + 1, key.trim().to_ascii_lowercase(), value.trim()));
        }
        let mut post = match pairs.iter().find(|p| p.1 == "base") {
            Some((at, _, v)) => {
                Post::built_in(v).ok_or_else(|| format!("line {at}: base is smoothie or marlin"))?
            }
            None => Post::built_in("smoothie").ok_or("no base")?,
        };
        for (at, key, value) in pairs {
            let fail = |why: String| format!("line {at}: {why}");
            let list = || -> Result<Vec<String>, String> {
                let out: Vec<String> = value
                    .split('|')
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect();
                if out.len() > MAX_LINES {
                    return Err(format!("line {at}: more than {MAX_LINES} lines"));
                }
                Ok(out)
            };
            let checked = |check: fn(&str) -> Result<(), String>| -> Result<Vec<String>, String> {
                let out = list()?;
                out.iter().try_for_each(|l| check(l)).map_err(fail)?;
                Ok(out)
            };
            match key.as_str() {
                "base" => {}
                "name" => {
                    let ok = !value.is_empty()
                        && value.len() <= 40
                        && value
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || " -_.".contains(c));
                    if !ok {
                        return Err(fail(
                            "a name is up to 40 letters, figures, spaces, '-', '_' and '.'"
                                .to_string(),
                        ));
                    }
                    post.name = value.to_string();
                }
                "power_max" => {
                    post.power_max = value
                        .parse::<f64>()
                        .ok()
                        .filter(|v| (0.001..=100_000.0).contains(v))
                        .ok_or_else(|| fail("power_max is from 0.001 to 100000".to_string()))?;
                }
                "decimals" => {
                    post.decimals = value
                        .parse::<u32>()
                        .ok()
                        .filter(|v| *v <= 3)
                        .ok_or_else(|| fail("decimals is from 0 to 3".to_string()))?;
                }
                "start" => post.start = checked(check_frame_line)?,
                "end" => post.end = checked(check_frame_line)?,
                "air_on" => post.air_on = checked(check_air_line)?,
                "air_off" => post.air_off = checked(check_air_line)?,
                _ => return Err(fail(format!("'{key}' is not a key of a post-processor"))),
            }
        }
        let has = |lines: &[String], word: &str| {
            lines
                .iter()
                .flat_map(|l| l.split_whitespace())
                .any(|w| w.eq_ignore_ascii_case(word))
        };
        if (has(&post.start, "M3") || has(&post.start, "M4"))
            && !(has(&post.end, "M5") || has(&post.end, "S0"))
        {
            return Err(
                "the start turns the laser on: the end has to turn it off with M5 or S0"
                    .to_string(),
            );
        }
        Ok(post)
    }

    /// Reads the description from a file of at most [`MAX_POST_BYTES`].
    pub fn load(path: &Path) -> Result<Post, String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.len() > MAX_POST_BYTES {
            return Err(format!("{}: the file is too large", path.display()));
        }
        let text =
            crate::pathlist::read_text(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Post::from_text(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The power of the program (`s` of `s_max`) in the scale of the firmware, never rounded up. A burn that would be rounded to nothing is an error.
    fn power(&self, s: f64, s_max: u32) -> Result<f64, String> {
        let q = 10f64.powi(self.decimals as i32);
        let v = (s * self.power_max / f64::from(s_max.max(1)) * q + 1e-6).floor() / q;
        if s > 0.0 && v <= 0.0 {
            return Err(format!(
                "the power S{s} is nothing in the scale of {}: more decimals or a larger power_max are needed",
                self.name
            ));
        }
        Ok(v)
    }

    /// Whether the program is written with constant power (`M3`): the program it comes from is in dynamic power (`M4`), which follows the speed of the head.
    pub fn burns_at_constant_power(&self) -> bool {
        self.start
            .iter()
            .flat_map(|l| l.split_whitespace())
            .any(|w| w.eq_ignore_ascii_case("M3"))
    }

    /// Writes a program of this program again. The program must pass the check of the program with `s_max` and `bed` (so it is in dynamic power, `M4`).
    pub fn convert(&self, program: &str, s_max: u32, bed: Option<Pt>) -> Result<String, String> {
        crate::cut::verify_gcode(program, s_max, bed)?;
        let mut out = format!(
            "; written again for {}: never sent by this program and never tried on a controller\n",
            self.name
        );
        let push = |out: &mut String, list: &[String]| {
            for l in list {
                out.push_str(l);
                out.push('\n');
            }
        };
        if self.burns_at_constant_power() {
            out.push_str("; constant power (M3): the head burns more where it starts and in corners than with the dynamic power of the program\n");
        }
        push(&mut out, &self.start);
        let (mut s, mut feed, mut written_feed) = (0.0f64, 0.0f64, 0.0f64);
        let mut linear = false;
        for raw in program.lines() {
            if raw.trim_start().starts_with(';') {
                out.push_str(raw.trim());
                out.push('\n');
                continue;
            }
            let code = raw.split(';').next().unwrap_or("").trim();
            let (mut x, mut y, mut z) = (None, None, None);
            for (letter, value) in words(code)? {
                let Some(v) = value else { continue };
                match letter {
                    'G' if v == 0.0 => linear = false,
                    'G' if v == 1.0 => linear = true,
                    'M' if v == 7.0 || v == 8.0 => push(&mut out, &self.air_on),
                    'M' if v == 9.0 => push(&mut out, &self.air_off),
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    'Z' => z = Some(v),
                    'F' => feed = v,
                    'S' => s = v,
                    _ => {}
                }
            }
            if x.is_none() && y.is_none() && z.is_none() {
                continue;
            }
            out.push_str(if linear { "G1" } else { "G0" });
            for (letter, value) in [('X', x), ('Y', y), ('Z', z)] {
                if let Some(v) = value {
                    out.push_str(&format!(" {letter}{}", n(v)?));
                }
            }
            let power = if linear { self.power(s, s_max)? } else { 0.0 };
            out.push_str(&format!(" S{}", n(power)?));
            if linear && feed > 0.0 && (feed - written_feed).abs() > 1e-9 {
                out.push_str(&format!(" F{}", n(feed)?));
                written_feed = feed;
            }
            out.push('\n');
        }
        push(&mut out, &self.end);
        // the inline switch of Marlin is a letter with no number, which the reader does not take: it is left out of the copy that is read back
        let readable: Vec<String> = out
            .lines()
            .map(|l| {
                let words: Vec<&str> = l.split_whitespace().filter(|w| *w != "I").collect();
                words.join(" ")
            })
            .collect();
        let trace = interpret(&parse(&readable.join("\n"), Dialect::Marlin));
        if let Some(d) = trace
            .diagnostics
            .iter()
            .find(|d| d.severity >= Severity::Error)
        {
            return Err(format!(
                "the program that was written does not read back: line {}: {}",
                d.line, d.message
            ));
        }
        Ok(out)
    }
}
