// =============================================================================
// EH3D-PHOENIX-LASER - src/winjournal.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the journal of the jobs, in the window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for the journal of the jobs: the file of the journal, its lines, and the line that a person adds for the program that was worked out (with the check of
//! the window, the hash of the exact program and the material, the person and the note typed). The rules are the ones of `journal`: a line says what a person says was burnt and is no proof
//! that anything was, a file that is not a journal is never written over, and a line is added to what was there, which is kept as it was. All of it is tested without a screen.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::gcode_out::sha256_hex;
use crate::journal::{self, Entry};
use crate::window::{read_file_up_to, same_file, write_atomic, Window};

/// What the window keeps for the journal.
#[derive(Debug, Clone, Default)]
pub struct JournalPane {
    /// The name of the file of the journal as it is typed.
    pub file_text: String,
    /// The lines that were read, oldest first.
    pub entries: Vec<Entry>,
    /// The boxes of the line that is added.
    pub material: String,
    pub who: String,
    pub note: String,
    /// What the last action said, and whether it was a refusal.
    pub message: Option<String>,
    pub refused: bool,
}

impl Window {
    fn journal_say(&mut self, refused: bool, text: String) -> bool {
        self.journal_pane.refused = refused;
        self.journal_pane.message = Some(text);
        !refused
    }

    /// The file of the journal that the settings name, when the box is still empty.
    pub fn journal_default_file(&mut self) {
        if self.journal_pane.file_text.trim().is_empty() && !self.settings.journal.file.is_empty() {
            self.journal_pane.file_text = self.settings.journal.file.clone();
        }
    }

    /// The text of a journal that is there (an empty one when the file is not there yet). A file that is not a journal is an error.
    fn journal_text(path: &Path) -> Result<String, String> {
        match std::fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("{}: {e}", path.display())),
            Ok(_) => {
                let bytes = read_file_up_to(path, journal::MAX_BYTES as u64)?;
                String::from_utf8(bytes)
                    .map_err(|_| format!("{}: it is not a journal (not text)", path.display()))
            }
        }
    }

    /// The line to add for a program, with the boxes as they are typed; a box that cannot go in a line is an error.
    fn journal_entry(
        &self,
        seconds: u64,
        gcode: &str,
        name: &str,
        passed: bool,
    ) -> Result<Entry, String> {
        let pane = &self.journal_pane;
        Ok(Entry {
            time: journal::utc(seconds),
            sha256: sha256_hex(gcode.as_bytes()),
            passed,
            program: journal::field("the name of the program", name)?,
            material: journal::field("the material", &pane.material)?,
            who: journal::field("the person", &pane.who)?,
            note: journal::field("the note", &pane.note)?,
        })
    }

    /// Reads the lines of the journal in the file that is typed. A file that is not a journal is refused and the lines that were shown stay.
    pub fn journal_load(&mut self) -> bool {
        let path = PathBuf::from(self.journal_pane.file_text.trim());
        if path.as_os_str().is_empty() {
            return self.journal_say(true, "the file of the journal is not named".to_string());
        }
        let read = Window::journal_text(&path)
            .and_then(|text| journal::parse(&text).map_err(|e| format!("{}: {e}", path.display())));
        match read {
            Ok(entries) => {
                let n = entries.len();
                self.journal_pane.entries = entries;
                self.journal_say(false, format!("{}: {n}", path.display()))
            }
            Err(e) => self.journal_say(true, e),
        }
    }

    /// Adds a line for the program that was worked out, with the verdict of the check of the window. Nothing is added when there is no program, when the check cannot be made or when the file is
    /// not a journal; a program that fails the check is added as a failure, never as a pass. The file is not written over the file of settings.
    pub fn journal_add(&mut self) -> bool {
        let path = PathBuf::from(self.journal_pane.file_text.trim());
        if path.as_os_str().is_empty() {
            return self.journal_say(true, "the file of the journal is not named".to_string());
        }
        let Some(done) = self.done.clone() else {
            return self.journal_say(
                true,
                "there is no program yet: work it out first".to_string(),
            );
        };
        if self.stale {
            return self.journal_say(
                true,
                "the program is not the one of the boxes any more: work it out again".to_string(),
            );
        }
        if self
            .config_path
            .as_deref()
            .is_some_and(|p| same_file(p, &path))
        {
            return self.journal_say(
                true,
                format!(
                    "{}: it is the file of settings; the journal is kept in a file of its own",
                    path.display()
                ),
            );
        }
        let Some(verdict) = self.verdict_of(&done.gcode, done.s_max) else {
            return self.journal_say(
                true,
                "the check of the program could not be made".to_string(),
            );
        };
        let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs(),
            Err(_) => {
                return self
                    .journal_say(true, "the clock of the computer is before 1970".to_string())
            }
        };
        let name = done
            .source
            .as_ref()
            .map_or_else(|| "program.nc".to_string(), |(name, _)| name.clone());
        let entry = self.journal_entry(seconds, &done.gcode, &name, verdict.passes());
        let entry = match entry {
            Ok(e) => e,
            Err(e) => return self.journal_say(true, e),
        };
        let written = Window::journal_text(&path)
            .and_then(|before| {
                journal::append(&before, &entry).map_err(|e| format!("{}: {e}", path.display()))
            })
            .and_then(|text| write_atomic(&path, &text));
        match written {
            Ok(()) => {
                let passed = entry.passed;
                self.journal_pane.entries.push(entry);
                self.journal_say(
                    false,
                    if passed {
                        "noted: the program passed the check".to_string()
                    } else {
                        "noted: the program FAILED the check".to_string()
                    },
                )
            }
            Err(e) => self.journal_say(true, e),
        }
    }

    /// Whether the exact program that was worked out is in the lines that were read (the same SHA-256).
    pub fn journal_has_program(&self) -> bool {
        self.done.as_ref().is_some_and(|d| {
            let hash = sha256_hex(d.gcode.as_bytes());
            self.journal_pane.entries.iter().any(|e| e.sha256 == hash)
        })
    }
}
