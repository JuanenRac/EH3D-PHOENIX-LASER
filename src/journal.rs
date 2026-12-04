// EH3D-PHOENIX-LASER - the journal of the jobs: which program, with what, noted by whom.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A plain text file that a person grows one line at a time, to find again what was burnt and with what: the time (UTC), the SHA-256 of the program, whether the program passed the check
//! when it was noted, its file name, the material, who noted it and a note. It is a record of what a person said, never a proof that anything was burnt, and nothing is written in it
//! unless a command asks for it. A file that is not a journal, or has a damaged line, is refused and never written over.

use crate::lang::Lang;

/// The first line of every journal.
pub const HEADER: &str = "# phoenix-laser journal v1";
/// A journal larger than this is not read or grown.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The longest text of a field, in characters.
pub const MAX_FIELD_CHARS: usize = 200;

/// One line of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub time: String,
    pub sha256: String,
    pub passed: bool,
    pub program: String,
    pub material: String,
    pub who: String,
    pub note: String,
}

/// A text of a field: no tab, line break or other control character, and not too long.
pub fn field(name: &str, text: &str) -> Result<String, String> {
    if text.chars().any(char::is_control) {
        return Err(format!(
            "{name} holds a tab, a line break or a control character"
        ));
    }
    if text.chars().count() > MAX_FIELD_CHARS {
        return Err(format!(
            "{name} is longer than {MAX_FIELD_CHARS} characters"
        ));
    }
    Ok(text.trim().to_string())
}

/// The time `seconds` after the start of 1970, as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // the civil date of a count of days, over the eras of 400 years that start on the first of March
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

impl Entry {
    fn line(&self) -> String {
        [
            self.time.as_str(),
            &self.sha256,
            if self.passed { "pass" } else { "fail" },
            &self.program,
            &self.material,
            &self.who,
            &self.note,
        ]
        .join("\t")
    }
}

/// The lines of a journal. An empty text is an empty journal.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("the journal is larger than {MAX_BYTES} bytes"));
    }
    let text = text.trim_start_matches('\u{feff}');
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!(
            "it is not a journal: the first line is not '{HEADER}'"
        ));
    }
    let mut out = Vec::new();
    for (i, line) in lines.enumerate() {
        if line.is_empty() {
            continue;
        }
        let n = i + 2;
        let cells: Vec<&str> = line.split('\t').collect();
        let [time, sha, verdict, program, material, who, note] = cells.as_slice() else {
            return Err(format!("line {n}: it does not have seven fields"));
        };
        if sha.len() != 64 || !sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("line {n}: the SHA-256 is not 64 hex digits"));
        }
        let passed = match *verdict {
            "pass" => true,
            "fail" => false,
            _ => return Err(format!("line {n}: the check is neither pass nor fail")),
        };
        let take = |t: &str| field(&format!("line {n}"), t);
        out.push(Entry {
            time: take(time)?,
            sha256: sha.to_string(),
            passed,
            program: take(program)?,
            material: take(material)?,
            who: take(who)?,
            note: take(note)?,
        });
    }
    Ok(out)
}

/// The text of the journal `before` with one more line at the end. What was there is kept as it was.
pub fn append(before: &str, entry: &Entry) -> Result<String, String> {
    parse(before)?;
    let mut out = if before.is_empty() {
        format!("{HEADER}\n")
    } else {
        before.to_string()
    };
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&entry.line());
    out.push('\n');
    if out.len() > MAX_BYTES {
        return Err(format!(
            "the journal would be larger than {MAX_BYTES} bytes: start a new one"
        ));
    }
    Ok(out)
}

/// The words of the answers of the command, in the order of [`Lang::ALL`].
const WORDS: [[&str; 8]; 7] = [
    [
        "noted in the journal",
        "anotado en el diario",
        "im Journal vermerkt",
        "noté dans le journal",
        "annotato nel registro",
        "記録簿に記入しました",
        "已记入日志",
        "anotado no diário",
    ],
    [
        "the program passed the check",
        "el programa pasó la comprobación",
        "das Programm hat die Prüfung bestanden",
        "le programme a passé la vérification",
        "il programma ha superato il controllo",
        "プログラムは検査に合格しました",
        "程序通过了检查",
        "o programa passou a verificação",
    ],
    [
        "the program FAILED the check",
        "el programa NO pasó la comprobación",
        "das Programm hat die Prüfung NICHT bestanden",
        "le programme a ÉCHOUÉ à la vérification",
        "il programma NON ha superato il controllo",
        "プログラムは検査に不合格です",
        "程序未通过检查",
        "o programa NÃO passou a verificação",
    ],
    [
        "this exact program is in the journal",
        "este programa exacto está en el diario",
        "genau dieses Programm steht im Journal",
        "ce programme exact est dans le journal",
        "questo programma esatto è nel registro",
        "このプログラムそのものが記録簿にあります",
        "日志中有这个完全相同的程序",
        "este programa exato está no diário",
    ],
    [
        "this exact program is not in the journal",
        "este programa exacto no está en el diario",
        "genau dieses Programm steht nicht im Journal",
        "ce programme exact n'est pas dans le journal",
        "questo programma esatto non è nel registro",
        "このプログラムそのものは記録簿にありません",
        "日志中没有这个完全相同的程序",
        "este programa exato não está no diário",
    ],
    [
        "the journal is empty",
        "el diario está vacío",
        "das Journal ist leer",
        "le journal est vide",
        "il registro è vuoto",
        "記録簿は空です",
        "日志为空",
        "o diário está vazio",
    ],
    [
        "A line says what a person noted, not that anything was burnt.",
        "Una línea dice lo que anotó una persona, no que se haya quemado nada.",
        "Eine Zeile sagt, was eine Person notiert hat, nicht dass etwas gebrannt wurde.",
        "Une ligne dit ce qu'une personne a noté, pas que quelque chose a été gravé.",
        "Una riga dice ciò che una persona ha annotato, non che qualcosa sia stato inciso.",
        "各行は人が記入した内容であり、加工が行われた証明ではありません。",
        "每一行只表示某人所记录的内容，并不证明已经加工。",
        "Uma linha diz o que uma pessoa anotou, não que algo tenha sido queimado.",
    ],
];

/// A sentence of the command.
#[derive(Debug, Clone, Copy)]
pub enum Word {
    Noted,
    Passed,
    Failed,
    Found,
    Missing,
    Empty,
    Reminder,
}

impl Word {
    pub fn text(self, lang: Lang) -> &'static str {
        let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
        WORDS[self as usize][at]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_written_as_a_civil_date() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_827_696), "2000-02-29T12:34:56Z");
        assert_eq!(utc(4_107_542_399), "2100-02-28T23:59:59Z");
        assert_eq!(utc(4_107_542_400), "2100-03-01T00:00:00Z");
    }

    #[test]
    fn every_sentence_is_there_in_each_language() {
        for row in WORDS {
            assert!(row.iter().all(|w| !w.trim().is_empty()));
        }
    }
}
