// =============================================================================
// EH3D-PHOENIX-LASER - src/macros.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the macros of the person: buttons with lines of their own for the machine.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A macro is a name and a few lines of G-code that the window sends to the machine of the server as a job. A macro never turns the laser on: the lines are read against a list of what is
//! allowed (and not against a list of what is forbidden), so a word that is not on the list is refused whatever it means to a controller. Allowed are the rapid move `G0` (with `X`, `Y`, `Z`,
//! `F` and `G53`), the dwell `G4 P`, the units `G20`/`G21`, the distance mode `G90`/`G91`, the laser off `M5` and the air assist `M8`/`M9`. `M3`, `M4`, the burning moves `G1`, `G2` and `G3`,
//! the power word `S`, the commands that start with `$`, the words that move the zero (`G10`, `G54`..`G59`, `G92`), a bare `X10` (it repeats the last mode of the controller, which can be a
//! burning move) and the real-time characters are all refused. What is sent is not the text of the file but the words that were read from it, with `M5` first and last. The program then passes
//! the same check as any other one before it is sent (bed, limits, interlocks). Nothing of this was tried on a real controller.

/// The most macros a file holds.
pub const MAX_MACROS: usize = 16;
/// The most lines a macro has.
pub const MAX_LINES: usize = 32;
/// The most characters a line or a name has.
pub const MAX_TEXT: usize = 80;
/// The largest file of macros that is read.
pub const MAX_FILE_BYTES: u64 = 65_536;

/// A button of the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    pub name: String,
    /// The lines as they are sent: comments removed, words in capitals, one space between them.
    pub lines: Vec<String>,
}

impl Macro {
    /// The program that is sent: the laser off before and after the lines of the person.
    pub fn program(&self) -> String {
        // the units are put back too: the controller keeps them for the next program
        format!(
            "G21\nG90\nM5\n{}\nM5\nG21\nG90\nM2\n",
            self.lines.join("\n")
        )
    }
}

fn strip_comments(line: &str) -> Result<String, String> {
    let mut code = String::new();
    let mut inside = false;
    for c in line.chars() {
        match c {
            '(' if !inside => inside = true,
            '(' => return Err("a comment inside a comment".to_string()),
            ')' if inside => inside = false,
            ')' => return Err("a ) without its (".to_string()),
            _ if inside => {}
            ';' => break,
            c => code.push(c),
        }
    }
    if inside {
        return Err("a comment is not closed".to_string());
    }
    Ok(code)
}

/// The words of a line: a letter and its number.
fn words(code: &str) -> Result<Vec<(char, String)>, String> {
    let mut out: Vec<(char, String)> = Vec::new();
    for c in code.chars() {
        if c == ' ' || c == '\t' {
            continue;
        }
        if c.is_ascii_alphabetic() {
            out.push((c.to_ascii_uppercase(), String::new()));
        } else if c.is_ascii_digit() || matches!(c, '.' | '-' | '+') {
            out.last_mut()
                .ok_or_else(|| format!("'{c}' has no letter before it"))?
                .1
                .push(c);
        } else {
            return Err(format!(
                "'{}' is not allowed in a macro",
                c.escape_default()
            ));
        }
    }
    Ok(out)
}

/// One line of a macro as it is sent (empty for a line that only had a comment), or why it is refused.
pub fn safe_line(line: &str) -> Result<String, String> {
    if line.len() > MAX_TEXT {
        return Err(format!("a line is longer than {MAX_TEXT} characters"));
    }
    let code = strip_comments(line)?;
    let mut said = Vec::new();
    let (mut rapid, mut dwell) = (false, false);
    let (mut axes, mut p) = (false, false);
    let mut machine = false;
    for (letter, number) in words(&code)? {
        let v: f64 = number
            .parse()
            .ok()
            .filter(|v: &f64| v.is_finite())
            .ok_or_else(|| format!("'{letter}{number}' is not a word with a number"))?;
        let word = format!("{letter}{number}");
        let is = |n: f64| (v - n).abs() < 1e-9;
        match letter {
            'G' if is(0.0) => rapid = true,
            'G' if is(4.0) => dwell = true,
            'G' if is(53.0) => machine = true,
            'G' if is(20.0) || is(21.0) || is(90.0) || is(91.0) => {}
            'M' if is(5.0) || is(8.0) || is(9.0) => {}
            'X' | 'Y' | 'Z' => axes = true,
            'F' if v > 0.0 => {}
            'P' if v >= 0.0 => p = true,
            _ => return Err(format!("'{word}' is not allowed in a macro")),
        }
        said.push(word);
    }
    if (axes || machine) && !rapid {
        return Err("a move in a macro is written with G0 on its line".to_string());
    }
    if (p && !dwell) || (dwell && (!p || rapid)) {
        return Err("a dwell is written as G4 P on a line of its own".to_string());
    }
    Ok(said.join(" "))
}

/// The macros of a file: one a line, `name = line | line`; empty lines and lines that start with `#` are passed over.
pub fn parse(text: &str) -> Result<Vec<Macro>, String> {
    let mut out: Vec<Macro> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let at = |e: String| format!("line {}: {e}", n + 1);
        let t = raw.trim().trim_start_matches('\u{feff}');
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (name, body) = t
            .split_once('=')
            .ok_or_else(|| at("a macro is written as name = lines".to_string()))?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_TEXT || name.chars().any(char::is_control)
        {
            return Err(at("the name of a macro is empty or too long".to_string()));
        }
        if out.iter().any(|m| m.name == name) {
            return Err(at(format!("there are two macros named '{name}'")));
        }
        let mut lines = Vec::new();
        for part in body.split('|') {
            let line = safe_line(part.trim()).map_err(&at)?;
            if !line.is_empty() {
                lines.push(line);
            }
        }
        if lines.is_empty() || lines.len() > MAX_LINES {
            return Err(at(format!("a macro has from 1 to {MAX_LINES} lines")));
        }
        if out.len() == MAX_MACROS {
            return Err(at(format!("a file holds {MAX_MACROS} macros at the most")));
        }
        out.push(Macro {
            name: name.to_string(),
            lines,
        });
    }
    Ok(out)
}
