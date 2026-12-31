// =============================================================================
// EH3D-PHOENIX-LASER - src/winnest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - nesting, in the window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for nesting: the boxes of the sheet (its size, the gap between parts and the margin), whether the parts may be turned a quarter, whether they are laid
//! out by their boxes or by their outlines, and the file the laid-out drawing is written to. It does what the command `nest` does with the drawing that is open, with the same rules: the
//! numbers are checked by `NestSettings::validate`, the file must end in `.svg` or `.dxf`, the drawing that is open is never written over, and nothing is written when a part does not fit.
//! The laid-out drawing is a file of its own; opening it is a second step the person takes. All of it is tested without a screen.

use std::path::{Path, PathBuf};

use crate::export;
use crate::nest::{self, NestSettings, Rotate};
use crate::window::{same_file, write_atomic, Window};

/// What the window keeps for nesting.
#[derive(Debug, Clone)]
pub struct NestPane {
    /// The sheet (mm), the gap between the parts (mm) and the margin of the sheet (mm), as they are typed.
    pub sheet_w: String,
    pub sheet_h: String,
    pub gap: String,
    pub margin: String,
    /// The parts may be turned a quarter of a turn.
    pub quarter: bool,
    /// The parts are laid out by their outlines, not by their boxes.
    pub by_shape: bool,
    /// Small parts are first put into the holes of larger ones (off by default).
    pub in_holes: bool,
    /// The file to write (`.svg` or `.dxf`), as it is typed.
    pub file_text: String,
    /// What the last action said, and whether it was a refusal.
    pub message: Option<String>,
    pub refused: bool,
    /// The file that was written by the last nesting, when it was not refused: the one that can be opened.
    pub written: Option<PathBuf>,
}

impl Default for NestPane {
    fn default() -> NestPane {
        NestPane {
            sheet_w: "300".to_string(),
            sheet_h: "200".to_string(),
            gap: "2".to_string(),
            margin: "3".to_string(),
            quarter: false,
            by_shape: false,
            in_holes: false,
            file_text: String::new(),
            message: None,
            refused: false,
            written: None,
        }
    }
}

fn number(what: &str, text: &str) -> Result<f64, String> {
    let v: f64 = text
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| format!("{what} is '{}': it must be a number", text.trim()))?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what} must be a finite number"))
    }
}

impl Window {
    fn nest_say(&mut self, refused: bool, text: String) -> bool {
        self.nest_pane.refused = refused;
        self.nest_pane.message = Some(text);
        if refused {
            self.nest_pane.written = None;
        }
        !refused
    }

    /// The settings of the boxes of the window, checked.
    pub fn nest_settings(&self) -> Result<NestSettings, String> {
        let p = &self.nest_pane;
        let s = NestSettings {
            sheet_w_mm: number("the width of the sheet", &p.sheet_w)?,
            sheet_h_mm: number("the height of the sheet", &p.sheet_h)?,
            gap_mm: number("the gap", &p.gap)?,
            margin_mm: number("the margin", &p.margin)?,
            rotate: if p.quarter {
                Rotate::Quarter
            } else {
                Rotate::None
            },
        };
        s.validate()?;
        Ok(s)
    }

    /// Lays out the parts of the drawing that is open and writes the result to the file that is typed. Nothing is written when there is no drawing, when the boxes are not numbers in range,
    /// when the file does not end in `.svg` or `.dxf`, when it is the drawing that is open or when a part does not fit on the sheet.
    pub fn nest_run(&mut self) -> bool {
        let Some(v) = self.vector.as_ref() else {
            return self.nest_say(true, "there is no drawing open to lay out".to_string());
        };
        let (source, drawing) = (v.path.clone(), v.drawing.clone());
        let settings = match self.nest_settings() {
            Ok(s) => s,
            Err(e) => return self.nest_say(true, e),
        };
        let out = PathBuf::from(self.nest_pane.file_text.trim());
        if out.as_os_str().is_empty() {
            return self.nest_say(true, "the file to write is not named".to_string());
        }
        let ext = out
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(format) = export::Format::from_extension(&ext) else {
            return self.nest_say(
                true,
                format!(
                    "{}: the file to write must end in .svg or .dxf",
                    out.display()
                ),
            );
        };
        if same_file(&source, &out) {
            return self.nest_say(
                true,
                format!(
                    "{} is the drawing that is open: it is never written over",
                    out.display()
                ),
            );
        }
        if self
            .config_path
            .as_deref()
            .is_some_and(|p| same_file(p, &out))
        {
            return self.nest_say(
                true,
                format!("{}: it is the file of settings", out.display()),
            );
        }
        if self.keeps_in(&out) {
            return self.nest_say(
                true,
                format!("{}: the program keeps its own data there", out.display()),
            );
        }
        let (drawing, in_holes) = if self.nest_pane.in_holes {
            match nest::fill_holes(&drawing, &settings) {
                Ok(filled) => filled,
                Err(e) => return self.nest_say(true, e),
            }
        } else {
            (drawing, 0)
        };
        let made = if self.nest_pane.by_shape {
            nest::nest_by_shape(&drawing, &settings)
        } else {
            nest::nest(&drawing, &settings)
        };
        let made = match made {
            Ok(m) => m,
            Err(e) => return self.nest_say(true, e),
        };
        if let Some(why) = self.outside.refuse_write(&out, self.lang) {
            return self.nest_say(true, why);
        }
        let written =
            export::write(&made.drawing, format).and_then(|text| write_atomic(&out, &text));
        if let Err(e) = written {
            return self.nest_say(true, e);
        }
        self.outside.remember(&out);
        let mut text = format!(
            "{} parts ({} turned) laid out on a sheet of {} x {} mm, using {:.2} x {:.2} mm; the boxes of the parts cover {:.0} % of the sheet; written to {} as {}",
            made.parts,
            made.turned,
            settings.sheet_w_mm,
            settings.sheet_h_mm,
            made.used_mm.0,
            made.used_mm.1,
            made.fill * 100.0,
            out.display(),
            format.name()
        );
        if in_holes > 0 {
            text.push_str(&format!("; {in_holes} part(s) put into holes"));
        }
        if self
            .settings
            .machine
            .bed_mm
            .is_some_and(|(w, h)| settings.sheet_w_mm > w || settings.sheet_h_mm > h)
        {
            text.push_str("; the sheet is larger than the bed of the settings");
        }
        self.nest_say(false, text);
        self.nest_pane.written = Some(out);
        true
    }

    /// Opens the drawing that the last nesting wrote, as the drawing of the work.
    pub fn nest_open_result(&mut self) -> bool {
        let Some(path) = self.nest_pane.written.clone() else {
            return self.nest_say(true, "nothing was laid out yet".to_string());
        };
        let path: &Path = path.as_path();
        if self.open_vector(path) {
            self.nest_say(false, format!("{}: opened", path.display()))
        } else {
            self.nest_say(true, format!("{}: it could not be opened", path.display()))
        }
    }
}
