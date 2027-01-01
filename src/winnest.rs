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
use crate::lang::Lang;
use crate::nest::{self, NestSettings, Rotate};
use crate::window::{same_file, write_atomic, Window};
use crate::winwords::Word;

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

fn number(lang: Lang, what: Word, text: &str) -> Result<f64, String> {
    let v: f64 = text
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| Word::NumberBad.with(lang, &[what.tr(lang), text.trim()]))?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(Word::NumberNotFinite.with(lang, &[what.tr(lang)]))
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
            sheet_w_mm: number(self.lang, Word::SheetWidth, &p.sheet_w)?,
            sheet_h_mm: number(self.lang, Word::SheetHeight, &p.sheet_h)?,
            gap_mm: number(self.lang, Word::Gap, &p.gap)?,
            margin_mm: number(self.lang, Word::Margin, &p.margin)?,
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
            return self.nest_say(true, Word::NoDrawing.tr(self.lang).to_string());
        };
        let (source, drawing) = (v.path.clone(), v.drawing.clone());
        let settings = match self.nest_settings() {
            Ok(s) => s,
            Err(e) => return self.nest_say(true, e),
        };
        let out = PathBuf::from(self.nest_pane.file_text.trim());
        if out.as_os_str().is_empty() {
            return self.nest_say(true, Word::OutNotNamed.tr(self.lang).to_string());
        }
        let ext = out
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(format) = export::Format::from_extension(&ext) else {
            let why = Word::OutExtension.with(self.lang, &[&out.display().to_string()]);
            return self.nest_say(true, why);
        };
        if same_file(&source, &out) {
            let why = Word::OutIsDrawing.with(self.lang, &[&out.display().to_string()]);
            return self.nest_say(true, why);
        }
        if self
            .config_path
            .as_deref()
            .is_some_and(|p| same_file(p, &out))
        {
            let why = Word::IsSettings.with(self.lang, &[&out.display().to_string()]);
            return self.nest_say(true, why);
        }
        if self.keeps_in(&out) {
            let why = Word::KeepsOwnData.with(self.lang, &[&out.display().to_string()]);
            return self.nest_say(true, why);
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
        let mut text = Word::NestDone.with(
            self.lang,
            &[
                &made.parts.to_string(),
                &made.turned.to_string(),
                &settings.sheet_w_mm.to_string(),
                &settings.sheet_h_mm.to_string(),
                &format!("{:.2}", made.used_mm.0),
                &format!("{:.2}", made.used_mm.1),
                &format!("{:.0}", made.fill * 100.0),
                &out.display().to_string(),
                format.name(),
            ],
        );
        if in_holes > 0 {
            text.push_str(&Word::NestInHoles.with(self.lang, &[&in_holes.to_string()]));
        }
        if self
            .settings
            .machine
            .bed_mm
            .is_some_and(|(w, h)| settings.sheet_w_mm > w || settings.sheet_h_mm > h)
        {
            text.push_str(Word::SheetLargerThanBed.tr(self.lang));
        }
        self.nest_say(false, text);
        self.nest_pane.written = Some(out);
        true
    }

    /// Opens the drawing that the last nesting wrote, as the drawing of the work.
    pub fn nest_open_result(&mut self) -> bool {
        let Some(path) = self.nest_pane.written.clone() else {
            return self.nest_say(true, Word::NothingLaidOut.tr(self.lang).to_string());
        };
        let path: &Path = path.as_path();
        if self.open_vector(path) {
            let said = Word::Opened.with(self.lang, &[&path.display().to_string()]);
            self.nest_say(false, said)
        } else {
            let said = Word::NotOpened.with(self.lang, &[&path.display().to_string()]);
            self.nest_say(true, said)
        }
    }
}
