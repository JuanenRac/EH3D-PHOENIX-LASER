// =============================================================================
// EH3D-PHOENIX-LASER - src/winpresets.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the presets and their links to the layers, in the window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for the book of presets: the book that was read from a file (or made in the window), which preset is chosen, which layer of the table it is given to
//! and the boxes of the values of a preset. The rules are the ones of `presets`: to copy a preset into a layer or to link the layer to it, a value over a limit of the machine is refused, a
//! preset that nobody tried carries its warning, and a change of a preset reaches every layer linked to it or none. The window only reads the settings the table of layers makes, hands them to
//! the book and writes back into the table what the book says. All of it is tested without a screen.

use std::path::{Path, PathBuf};

use crate::commonmat::What;
use crate::presets::{Book, Preset, Target};
use crate::vconfig::{LayerMode, Settings};
use crate::window::{same_file, write_atomic, LayerRow, Window};
use crate::winwords::Word;

/// The largest book that is read.
pub const MAX_BOOK_BYTES: u64 = 1024 * 1024;

/// What the window keeps for the book of presets.
#[derive(Debug, Clone, Default)]
pub struct PresetsPane {
    /// The book in use.
    pub book: Book,
    /// The file the book was read from (it is the only file the window writes the book over).
    pub book_path: Option<PathBuf>,
    /// The book of the settings (`[presets] book`), when there is one: the window reads it and writes the links into it.
    pub kept: Option<PathBuf>,
    /// The name of the file as it is typed.
    pub file_text: String,
    /// The preset that is chosen, as its place in the book.
    pub chosen: usize,
    /// The row of the table of layers that is chosen.
    pub row: usize,
    /// The boxes of a new preset: its name and its material.
    pub new_name: String,
    pub new_material: String,
    /// The boxes of the values of the chosen preset: power, speed and passes.
    pub values: [String; 3],
    /// What the last action said, one line each (a warning, a note or the reason of a refusal).
    pub notes: Vec<String>,
    /// The last action was refused.
    pub refused: bool,
}

const SAVED: [&str; 8] = [
    "the links are kept in {0}",
    "los enlaces quedan guardados en {0}",
    "die Verknüpfungen sind in {0} gespeichert",
    "les liens sont conservés dans {0}",
    "i collegamenti sono salvati in {0}",
    "リンクは {0} に保存されました",
    "链接已保存到 {0}",
    "as ligações ficam guardadas em {0}",
];

const NOT_SAVED: [&str; 8] = [
    "the change was made but the links were not saved:",
    "el cambio se ha hecho pero los enlaces no se han guardado:",
    "die Änderung wurde übernommen, aber die Verknüpfungen wurden nicht gespeichert:",
    "la modification est faite mais les liens n'ont pas été enregistrés :",
    "la modifica è stata fatta ma i collegamenti non sono stati salvati:",
    "変更は反映されましたが、リンクは保存されていません:",
    "更改已生效，但链接未保存：",
    "a alteração foi feita, mas as ligações não foram guardadas:",
];

/// How a layer stands against the preset it is given to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// The layer has no preset.
    Free,
    /// The layer has the values of a preset by copy.
    Copy,
    /// The layer follows a preset and has its values.
    Linked,
    /// The layer follows a preset but its boxes were changed by hand since.
    Changed,
}

/// The name of the book of `[presets] book = default` in the settings folder of the user.
pub const BOOK_NAME: &str = "presets-phoenix-laser.cfg";

impl Window {
    fn presets_say(&mut self, refused: bool, notes: Vec<String>) -> bool {
        self.presets_pane.refused = refused;
        self.presets_pane.notes = notes;
        !refused
    }

    fn presets_refuse(&mut self, why: String) -> bool {
        self.presets_say(true, vec![why])
    }

    /// The settings of the work as the table of layers makes them, with the names of the layers in lower case as the book names them.
    fn presets_settings(&self) -> Result<Settings, String> {
        let mut s = self.layer_settings().map_err(|e| e.text(self.lang))?;
        for (name, _) in &mut s.layers {
            *name = name.to_lowercase();
        }
        Ok(s)
    }

    /// The place in the table of the layer a target names (a sub-layer is not a row of the table).
    fn presets_row_of(&self, target: &Target) -> Option<usize> {
        if !target.label.is_empty() {
            return None;
        }
        self.rows
            .iter()
            .position(|r| r.key.to_lowercase() == target.layer)
    }

    /// Writes the values of a layer, as the settings hold them, into its row of the table.
    fn presets_write_row(&mut self, at: usize, s: &Settings) {
        let Some(row) = self.rows.get(at) else {
            return;
        };
        let (key, shapes) = (row.key.clone(), row.shapes);
        let (air, chosen) = (row.air, row.air_chosen);
        let mut p = s.params_for(&key);
        // the boxes that a preset does not give stay as they were typed
        if let Ok(mine) = self.layer_params(&self.rows[at]) {
            p = crate::vconfig::LayerParams {
                mode: p.mode,
                power_percent: p.power_percent,
                speed_mm_min: p.speed_mm_min,
                passes: p.passes,
                // a preset that says whether it wants the air moves the box of the row
                air: p.air,
                ..mine
            };
        }
        self.rows[at] = LayerRow::new(&key, shapes, &p);
        self.rows[at].air_chosen = chosen || p.air != air;
        self.mark_stale();
    }

    /// Reads a book from a file. A book that is larger than a megabyte, that is not text or that has a mistake in a line is refused and the book in use stays.
    pub fn book_load(&mut self, path: &Path) -> bool {
        let read = crate::window::read_file_up_to(path, MAX_BOOK_BYTES)
            .and_then(|bytes| {
                String::from_utf8(bytes)
                    .map_err(|_| Word::NotText.with(self.lang, &[&path.display().to_string()]))
            })
            .and_then(|text| {
                Book::from_text(&text).map_err(|e| format!("{}: {e}", path.display()))
            });
        match read {
            Ok(book) => {
                let notes = book.describe(self.lang);
                let n = book.presets.len();
                self.presets_pane.book = book;
                self.presets_pane.book_path = Some(path.to_path_buf());
                self.outside.remember(path);
                self.presets_pane.file_text = path.display().to_string();
                self.presets_pane.chosen = 0;
                self.presets_fill_values();
                let mut said = vec![format!("{}: {n}", path.display())];
                said.extend(notes);
                self.presets_say(false, said)
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// Writes the book into the file it was read from, or into a file that is not there yet. A file that is there and is not the one of the book is never written over.
    pub fn book_save(&mut self, path: &Path) -> bool {
        let text = match self.presets_pane.book.to_text() {
            Ok(t) => t,
            Err(e) => return self.presets_refuse(e),
        };
        let own = self
            .presets_pane
            .book_path
            .as_deref()
            .is_some_and(|p| same_file(p, path));
        if path.exists() && !own {
            let why = Word::BookNotOwn.with(self.lang, &[&path.display().to_string()]);
            return self.presets_refuse(why);
        }
        if self
            .config_path
            .as_deref()
            .is_some_and(|p| same_file(p, path))
        {
            let why = Word::BookIsSettings.with(self.lang, &[&path.display().to_string()]);
            return self.presets_refuse(why);
        }
        if own && self.outside.refuse_once(path) {
            return self.presets_refuse(crate::outside::refusal(path, self.lang));
        }
        match write_atomic(path, &text) {
            Ok(()) => {
                self.outside.remember(path);
                self.presets_pane.book_path = Some(path.to_path_buf());
                self.presets_say(false, vec![path.display().to_string()])
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// Gives the window the settings folder of the user, and takes the book of the settings again.
    pub fn set_book_home(&mut self, folder: Option<PathBuf>) {
        self.book_home = folder;
        let book = self.settings.presets_book.clone();
        self.load_presets_book(&book);
    }

    /// Takes the book that the settings name (`[presets] book`). A file that is not there yet is made at the first link; a file that cannot be read is told and never written over. The book in
    /// use is not read again while the settings name the same file.
    pub(crate) fn load_presets_book(&mut self, file: &str) {
        let named = if file == crate::vconfig::DEFAULT_BOOK {
            self.book_home.as_ref().map(|folder| folder.join(BOOK_NAME))
        } else {
            (!file.is_empty()).then(|| PathBuf::from(file))
        };
        let Some(path) = named else {
            self.presets_pane.kept = None;
            return;
        };
        if self.presets_pane.kept.as_deref() == Some(path.as_path()) {
            return;
        }
        self.presets_pane.kept = Some(path.clone());
        self.presets_pane.file_text = path.display().to_string();
        // nothing of another book goes into the one of the settings
        self.presets_pane.book = Book::default();
        self.presets_pane.book_path = None;
        self.presets_pane.chosen = 0;
        self.presets_fill_values();
        if let Err(e) = crate::pathlist::check_read(&path) {
            self.presets_refuse(format!("{}: {e}", path.display()));
        } else if path.exists() {
            self.book_load(&path);
        } else {
            self.presets_pane.book_path = Some(path);
        }
    }

    /// Gives the linked layers of the table the values of their presets again, from the book of the settings. A book opened by hand waits for the button.
    pub(crate) fn presets_restore_links(&mut self) {
        let pane = &self.presets_pane;
        let kept = pane.kept.is_some() && pane.kept == pane.book_path;
        if kept && !self.rows.is_empty() && pane.book.bindings.iter().any(|b| b.linked) {
            self.presets_apply_links();
        }
    }

    /// After a change of the book: writes it into the file of the settings, when the book in use is that one.
    fn presets_keep(&mut self, mut notes: Vec<String>) -> bool {
        let Some(path) = self.presets_pane.kept.clone() else {
            return self.presets_say(false, notes);
        };
        if self.presets_pane.book_path.as_ref() != Some(&path) {
            return self.presets_say(false, notes);
        }
        let shown = path.display().to_string();
        // the folder of the user may not be there before the first book; a failure to make it is told by the save
        if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(folder);
        }
        if self.book_save(&path) {
            notes.push(crate::wincamera::word(&SAVED, self.lang).replace("{0}", &shown));
            self.presets_say(false, notes)
        } else {
            notes.push(crate::wincamera::word(&NOT_SAVED, self.lang).to_string());
            notes.append(&mut self.presets_pane.notes);
            // the change itself was made; only the file does not have it
            self.presets_pane.refused = true;
            self.presets_pane.notes = notes;
            true
        }
    }

    /// The boxes of the values take the ones of the chosen preset.
    pub fn presets_fill_values(&mut self) {
        let values = self
            .presets_pane
            .book
            .presets
            .get(self.presets_pane.chosen)
            .map(|p| {
                [
                    p.power_percent.to_string(),
                    p.speed_mm_min.to_string(),
                    p.passes.to_string(),
                ]
            })
            .unwrap_or_default();
        self.presets_pane.values = values;
    }

    /// Chooses a preset of the book.
    pub fn presets_choose(&mut self, at: usize) {
        if at < self.presets_pane.book.presets.len() {
            self.presets_pane.chosen = at;
            self.presets_fill_values();
        }
    }

    /// Makes a preset from the values of a layer of the table, with the name and the material typed. It is marked as not tried on a machine.
    pub fn preset_from_row(&mut self, at: usize) -> bool {
        let Some(row) = self.rows.get(at) else {
            return self.presets_refuse(Word::NoLayerInTable.tr(self.lang).to_string());
        };
        let p = match self.layer_params(row) {
            Ok(p) => p,
            Err(e) => return self.presets_refuse(e.text(self.lang)),
        };
        let what = match p.mode {
            LayerMode::Cut => What::Cut,
            LayerMode::Engrave => What::Engrave,
            LayerMode::Skip => {
                return self.presets_refuse(Word::SkippedNoPreset.tr(self.lang).to_string())
            }
        };
        let preset = Preset {
            name: self.presets_pane.new_name.trim().to_string(),
            material: self.presets_pane.new_material.trim().to_string(),
            thickness_mm: None,
            what,
            power_percent: p.power_percent,
            speed_mm_min: p.speed_mm_min,
            passes: p.passes,
            air_assist: None,
            verified: false,
            alternative: false,
        };
        match self.presets_pane.book.add(preset) {
            Ok(()) => {
                self.presets_pane.chosen = self.presets_pane.book.presets.len() - 1;
                self.presets_fill_values();
                self.presets_keep(Vec::new())
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// Gives the chosen preset to a layer of the table, by copy (`linked` false) or by link. The values go into the boxes of the row.
    pub fn preset_give(&mut self, at: usize, linked: bool) -> bool {
        let Some(row) = self.rows.get(at) else {
            return self.presets_refuse(Word::NoLayerInTable.tr(self.lang).to_string());
        };
        let key = row.key.clone();
        let Some(preset) = self
            .presets_pane
            .book
            .presets
            .get(self.presets_pane.chosen)
            .map(|p| p.name.clone())
        else {
            return self.presets_refuse(Word::NoPresetChosen.tr(self.lang).to_string());
        };
        let mut s = match self.presets_settings() {
            Ok(s) => s,
            Err(e) => return self.presets_refuse(e),
        };
        let target = Target::layer(&key);
        let lang = self.lang;
        let mut book = std::mem::take(&mut self.presets_pane.book);
        let done = if linked {
            book.link(&mut s, &target, &preset, false, lang)
        } else {
            book.assign(&mut s, &target, &preset, false, lang)
        };
        self.presets_pane.book = book;
        match done {
            Ok(mut notes) => {
                self.presets_write_row(at, &s);
                if let Some(warning) = self
                    .presets_pane
                    .book
                    .presets
                    .get(self.presets_pane.chosen)
                    .and_then(|p| crate::commonmat::hazard_warning(&p.material, self.lang))
                {
                    notes.insert(0, warning);
                }
                self.presets_keep(notes)
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// Cuts the link of a layer: it keeps its values and follows the preset no more.
    pub fn preset_unlink(&mut self, at: usize) -> bool {
        let Some(row) = self.rows.get(at) else {
            return self.presets_refuse(Word::NoLayerInTable.tr(self.lang).to_string());
        };
        let target = Target::layer(&row.key);
        if self.presets_pane.book.unlink(&target) {
            self.presets_keep(Vec::new())
        } else {
            self.presets_refuse(Word::NotLinked.tr(self.lang).to_string())
        }
    }

    /// Takes the links of the book up again: every linked layer gets the values of its preset back (what was changed by hand is written over), and the warnings come back.
    pub fn presets_apply_links(&mut self) -> bool {
        let mut s = match self.presets_settings() {
            Ok(s) => s,
            Err(e) => return self.presets_refuse(e),
        };
        let book = self.presets_pane.book.clone();
        match book.apply_links(&mut s, self.lang) {
            Ok(notes) => {
                let linked: Vec<usize> = book
                    .bindings
                    .iter()
                    .filter(|b| b.linked)
                    .filter_map(|b| self.presets_row_of(&b.target))
                    .collect();
                for at in linked {
                    self.presets_write_row(at, &s);
                }
                self.presets_say(false, notes)
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// Changes the values of the chosen preset from its boxes and, with them, every layer linked to it. Nothing changes when the preset or a linked layer cannot take them.
    pub fn preset_change(&mut self) -> bool {
        let Some(name) = self
            .presets_pane
            .book
            .presets
            .get(self.presets_pane.chosen)
            .map(|p| p.name.clone())
        else {
            return self.presets_refuse(Word::NoPresetChosen.tr(self.lang).to_string());
        };
        let [power, speed, passes] = self.presets_pane.values.clone();
        let power = match power.trim().parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => return self.presets_refuse(Word::PowerNotNumber.with(self.lang, &[power.trim()])),
        };
        let speed = match speed.trim().parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => return self.presets_refuse(Word::SpeedNotNumber.with(self.lang, &[speed.trim()])),
        };
        let passes = match passes.trim().parse::<u32>() {
            Ok(v) => v,
            Err(_) => {
                return self.presets_refuse(Word::PassesNotWhole.with(self.lang, &[passes.trim()]))
            }
        };
        let mut s = match self.presets_settings() {
            Ok(s) => s,
            Err(e) => return self.presets_refuse(e),
        };
        let mut book = std::mem::take(&mut self.presets_pane.book);
        let done = book.change(&mut s, &name, Some(power), Some(speed), Some(passes));
        self.presets_pane.book = book;
        match done {
            Ok(updates) => {
                let mut notes = vec![Book::updated_text(&name, &updates, self.lang)];
                for u in &updates {
                    if let Some(at) = self.presets_row_of(&u.target) {
                        self.presets_write_row(at, &s);
                    } else {
                        notes.push(u.target.name());
                    }
                }
                self.presets_keep(notes)
            }
            Err(e) => self.presets_refuse(e),
        }
    }

    /// How a layer of the table stands against the book.
    pub fn link_state(&self, at: usize) -> LinkState {
        let Some(row) = self.rows.get(at) else {
            return LinkState::Free;
        };
        let book = &self.presets_pane.book;
        let Some(binding) = book.binding(&Target::layer(&row.key)) else {
            return LinkState::Free;
        };
        if !binding.linked {
            return LinkState::Copy;
        }
        let (Some(preset), Ok(mine)) = (book.find(&binding.preset), self.layer_params(row)) else {
            return LinkState::Changed;
        };
        let same = mine.mode == preset.apply_to(&mine).mode
            && mine.power_percent == preset.power_percent
            && mine.speed_mm_min == preset.speed_mm_min
            && mine.passes == preset.passes;
        if same {
            LinkState::Linked
        } else {
            LinkState::Changed
        }
    }

    /// The name of the preset a layer of the table is given to, when it has one.
    pub fn preset_of_row(&self, at: usize) -> Option<String> {
        let row = self.rows.get(at)?;
        let binding = self.presets_pane.book.binding(&Target::layer(&row.key))?;
        self.presets_pane
            .book
            .find(&binding.preset)
            .map(|p| p.name.clone())
    }
}
