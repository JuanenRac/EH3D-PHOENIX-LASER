// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/toolwin.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The windows that the ribbon opens: the presets linked to the layers, the live adjustment of the power and of the speed, the journal of the jobs, the layout on a sheet and the material tests of
//! the server. They draw the state that `winpresets`, `winlive`, `winjournal`, `winnest` and `winshop` keep and do nothing else: every rule (the limits, the confirmation of a raise, the refusal to write over a file) is decided there, in code that
//! is tested without a screen. Every word is in the eight languages.

use std::path::PathBuf;

use eframe::egui::{self, RichText};
use eh3d_dock::texts::Text8;

use super::glyphs::Glyph;
use super::ribbon::{Tint, Tool, Word};
use super::ribbonui::panel_button;
use super::{view_lang, App, DANGER, DIM, OK};
use crate::journal;
use crate::window::Window;
use crate::winpresets::LinkState;
use crate::winshop::{TestBox, TEST_KINDS};

/// Which of the windows are open.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Tools {
    pub(super) presets: bool,
    pub(super) live: bool,
    pub(super) journal: bool,
    pub(super) nest: bool,
    pub(super) tests: bool,
}

impl Tools {
    /// Opens a window (and leaves the others as they are).
    pub(super) fn open(&mut self, tool: Tool) {
        match tool {
            Tool::Presets => self.presets = true,
            Tool::Live => self.live = true,
            Tool::Journal => self.journal = true,
            Tool::Nest => self.nest = true,
            Tool::MaterialTests => self.tests = true,
        }
    }
}

fn state_word(state: LinkState) -> Word {
    match state {
        LinkState::Free => W_FREE,
        LinkState::Copy => W_COPIED,
        LinkState::Linked => W_LINKED,
        LinkState::Changed => W_CHANGED,
    }
}

impl App {
    /// Draws the windows that are open.
    pub(super) fn tool_windows(&mut self, ctx: &egui::Context) {
        let vl = view_lang(self.win.lang);
        let mut open = self.tools.presets;
        egui::Window::new(T_PRESETS.get(vl))
            .id(egui::Id::unique("tool-presets"))
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| self.presets_body(ui));
        self.tools.presets = open;
        let mut open = self.tools.live;
        egui::Window::new(T_LIVE.get(vl))
            .id(egui::Id::unique("tool-live"))
            .open(&mut open)
            .default_width(460.0)
            .show(ctx, |ui| self.live_body(ui));
        self.tools.live = open;
        let mut open = self.tools.journal;
        if open {
            self.win.journal_default_file();
        }
        egui::Window::new(T_JOURNAL.get(vl))
            .id(egui::Id::unique("tool-journal"))
            .open(&mut open)
            .default_width(620.0)
            .show(ctx, |ui| self.journal_body(ui));
        self.tools.journal = open;
        let mut open = self.tools.nest;
        egui::Window::new(T_NEST.get(vl))
            .id(egui::Id::unique("tool-nest"))
            .open(&mut open)
            .default_width(460.0)
            .show(ctx, |ui| self.nest_body(ui));
        self.tools.nest = open;
        // the answer of a request is taken whether or not the window is still open
        if self.win.tests_poll() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = self.tools.tests;
        egui::Window::new(T_TESTS.get(vl))
            .id(egui::Id::unique("tool-material-tests"))
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| self.tests_body(ui));
        self.tools.tests = open;
    }

    fn tests_body(&mut self, ui: &mut egui::Ui) {
        let vl = view_lang(self.win.lang);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(W_TESTS_ONLY.get(vl)).color(DIM).small());
            let free = !self.win.tests_busy();
            ui.horizontal_wrapped(|ui| {
                ui.label(W_MATERIAL.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.tests_pane.filter)
                        .desired_width(140.0),
                );
                let read = ui
                    .add_enabled_ui(free, |ui| {
                        panel_button(ui, Glyph::OpenFile, Tint::Amber, W_READ.get(vl))
                    })
                    .inner;
                if read {
                    self.win.tests_load();
                }
            });
            if !free {
                ui.label(RichText::new(W_WAITING.get(vl)).color(DIM));
            }
            // what the last action said
            let colour = if self.win.tests_pane.refused {
                DANGER
            } else {
                OK
            };
            for note in &self.win.tests_pane.notes {
                ui.label(RichText::new(note.as_str()).color(colour).small());
            }
            ui.separator();
            if self.win.tests_pane.tests.is_empty() {
                ui.label(RichText::new(W_NO_TESTS.get(vl)).color(DIM));
            } else {
                let mut pick = None;
                egui::Grid::new("material-tests-list")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("ID").strong());
                        for head in [W_MATERIAL, W_POWER, W_SPEED, W_PASSES] {
                            ui.label(RichText::new(head.get(vl)).strong());
                        }
                        ui.end_row();
                        let pane = &self.win.tests_pane;
                        for (i, test) in pane.tests.iter().enumerate() {
                            if ui
                                .selectable_label(pane.chosen == Some(i), test.id.as_str())
                                .clicked()
                            {
                                pick = Some(i);
                            }
                            ui.label(test.material.as_str());
                            for value in [test.power_pct, test.speed_mm_min, test.passes] {
                                ui.label(value.map(|v| v.to_string()).unwrap_or_default());
                            }
                            ui.end_row();
                        }
                    });
                if pick.is_some() {
                    self.win.tests_pane.chosen = pick;
                }
            }
            // everything of the chosen test, and the layer it can be written into
            let pane = &self.win.tests_pane;
            if let Some(test) = pane.chosen.and_then(|i| pane.tests.get(i)) {
                let number = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
                let kind = TEST_KINDS
                    .iter()
                    .position(|k| *k == test.kind)
                    .map_or(test.kind.as_str(), |i| KIND_WORDS[i].get(vl));
                for (label, value) in [
                    (W_KIND, kind.to_string()),
                    (W_THICKNESS, number(test.thickness_mm)),
                    (W_INTERVAL, number(test.interval_mm)),
                    (W_KERF, number(test.kerf_mm)),
                    (W_MACHINE, test.machine.clone()),
                    (W_NOTE, test.note.clone()),
                    (W_BY, test.by.clone()),
                ] {
                    if !value.is_empty() {
                        ui.label(format!("{}: {value}", label.get(vl)));
                    }
                }
                let keys: Vec<String> = self.win.rows.iter().map(|r| r.key.clone()).collect();
                if keys.is_empty() {
                    ui.label(RichText::new(W_NO_LAYERS.get(vl)).color(DIM));
                } else {
                    let mut row = self.win.tests_pane.row.min(keys.len() - 1);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(W_LAYER.get(vl));
                        egui::ComboBox::from_id_salt("material-tests-layer")
                            .selected_text(keys[row].as_str())
                            .show_ui(ui, |ui| {
                                for (i, key) in keys.iter().enumerate() {
                                    ui.selectable_value(&mut row, i, key.as_str());
                                }
                            });
                        if panel_button(ui, Glyph::Preset, Tint::Violet, W_WRITE_LIVE.get(vl)) {
                            self.win.tests_apply(row);
                        }
                    });
                    self.win.tests_pane.row = row;
                }
            }
            ui.separator();
            // a new result, typed by the person
            ui.label(RichText::new(W_NEW_TEST.get(vl)).strong());
            ui.horizontal_wrapped(|ui| {
                ui.label(W_KIND.get(vl));
                let kind = self.win.tests_pane.kind.min(KIND_WORDS.len() - 1);
                egui::ComboBox::from_id_salt("material-tests-kind")
                    .selected_text(KIND_WORDS[kind].get(vl))
                    .show_ui(ui, |ui| {
                        for (i, word) in KIND_WORDS.iter().enumerate() {
                            ui.selectable_value(&mut self.win.tests_pane.kind, i, word.get(vl));
                        }
                    });
            });
            for (label, which, width) in [
                (W_MATERIAL, TestBox::Material, 160.0),
                (W_THICKNESS, TestBox::Thickness, 70.0),
                (W_POWER, TestBox::Power, 70.0),
                (W_SPEED, TestBox::Speed, 70.0),
                (W_PASSES, TestBox::Passes, 70.0),
                (W_INTERVAL, TestBox::Interval, 70.0),
                (W_KERF, TestBox::Kerf, 70.0),
                (W_MACHINE, TestBox::Machine, 160.0),
                (W_NOTE, TestBox::Note, 260.0),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(label.get(vl));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.win.tests_pane.form[which as usize])
                            .desired_width(width),
                    );
                });
            }
            let add = ui
                .add_enabled_ui(free, |ui| {
                    panel_button(ui, Glyph::Export, Tint::Blue, W_ADD_TEST.get(vl))
                })
                .inner;
            if add {
                self.win.tests_add();
            }
        });
    }

    fn nest_body(&mut self, ui: &mut egui::Ui) {
        let vl = view_lang(self.win.lang);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.win.vector.is_none() {
                ui.label(RichText::new(W_NEST_NO_DRAWING.get(vl)).color(DIM));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(W_SHEET.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.nest_pane.sheet_w).desired_width(60.0),
                );
                ui.label("x");
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.nest_pane.sheet_h).desired_width(60.0),
                );
                ui.label("mm");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(W_GAP.get(vl));
                ui.add(egui::TextEdit::singleline(&mut self.win.nest_pane.gap).desired_width(50.0));
                ui.label(W_MARGIN.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.nest_pane.margin).desired_width(50.0),
                );
                ui.label("mm");
            });
            ui.checkbox(&mut self.win.nest_pane.quarter, W_QUARTER.get(vl));
            ui.checkbox(&mut self.win.nest_pane.by_shape, W_BY_SHAPE.get(vl));
            ui.checkbox(&mut self.win.nest_pane.in_holes, W_IN_HOLES.get(vl));
            ui.label(RichText::new(W_NEST_KERF.get(vl)).color(DIM).small());
            ui.horizontal_wrapped(|ui| {
                ui.label(W_FILE.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.nest_pane.file_text)
                        .desired_width(300.0),
                );
            });
            let ready =
                self.win.vector.is_some() && !self.win.nest_pane.file_text.trim().is_empty();
            let lay = ui
                .add_enabled_ui(ready, |ui| {
                    panel_button(ui, Glyph::Nest, Tint::Blue, W_NEST_RUN.get(vl))
                })
                .inner;
            if lay {
                self.off_ui(Window::nest_run, |_, _| ());
            }
            if self.win.nest_pane.written.is_some() {
                let open = panel_button(ui, Glyph::OpenFile, Tint::Amber, W_NEST_OPEN.get(vl));
                if open {
                    self.win.nest_open_result();
                }
            }
            if let Some(message) = &self.win.nest_pane.message {
                let colour = if self.win.nest_pane.refused {
                    DANGER
                } else {
                    OK
                };
                ui.label(RichText::new(message.as_str()).color(colour));
            }
        });
    }

    fn presets_body(&mut self, ui: &mut egui::Ui) {
        let vl = view_lang(self.win.lang);
        let lang = self.win.lang;
        egui::ScrollArea::vertical().show(ui, |ui| {
            // the file of the book
            ui.horizontal_wrapped(|ui| {
                ui.label(W_FILE.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.presets_pane.file_text)
                        .desired_width(280.0),
                );
                let named = !self.win.presets_pane.file_text.trim().is_empty();
                let path = PathBuf::from(self.win.presets_pane.file_text.trim());
                let load = ui
                    .add_enabled_ui(named, |ui| {
                        panel_button(ui, Glyph::OpenFile, Tint::Amber, W_LOAD.get(vl))
                    })
                    .inner;
                if load {
                    self.win.book_load(&path);
                }
                let save = ui
                    .add_enabled_ui(named, |ui| {
                        panel_button(ui, Glyph::Export, Tint::Blue, W_SAVE.get(vl))
                    })
                    .inner;
                if save {
                    self.win.book_save(&path);
                }
            });
            ui.separator();
            // the presets of the book
            let list: Vec<(String, String, String, String, String, bool)> = self
                .win
                .presets_pane
                .book
                .presets
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        p.material.clone(),
                        p.power_percent.to_string(),
                        p.speed_mm_min.to_string(),
                        p.passes.to_string(),
                        p.verified,
                    )
                })
                .collect();
            if list.is_empty() {
                ui.label(RichText::new(W_NO_PRESETS.get(vl)).color(DIM));
            } else {
                let mut pick = None;
                egui::Grid::new("presets-list")
                    .striped(true)
                    .show(ui, |ui| {
                        for head in [W_NAME, W_MATERIAL, W_POWER, W_SPEED, W_PASSES, W_TRIED] {
                            ui.label(RichText::new(head.get(vl)).strong());
                        }
                        ui.end_row();
                        for (i, (name, material, power, speed, passes, tried)) in
                            list.iter().enumerate()
                        {
                            if ui
                                .selectable_label(i == self.win.presets_pane.chosen, name.as_str())
                                .clicked()
                            {
                                pick = Some(i);
                            }
                            ui.label(material.as_str());
                            ui.label(power.as_str());
                            ui.label(speed.as_str());
                            ui.label(passes.as_str());
                            ui.label(if *tried { W_YES.get(vl) } else { W_NO.get(vl) });
                            ui.end_row();
                        }
                    });
                if let Some(i) = pick {
                    self.win.presets_choose(i);
                }
                // the values of the chosen preset: a change reaches the layers linked to it
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in [W_POWER, W_SPEED, W_PASSES].into_iter().enumerate() {
                        ui.label(label.get(vl));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.win.presets_pane.values[i])
                                .desired_width(70.0),
                        );
                    }
                    if panel_button(ui, Glyph::Preset, Tint::Violet, W_CHANGE.get(vl)) {
                        self.win.preset_change();
                    }
                });
            }
            ui.separator();
            // the layers of the table
            let keys: Vec<String> = self.win.rows.iter().map(|r| r.key.clone()).collect();
            if keys.is_empty() {
                ui.label(RichText::new(W_NO_LAYERS.get(vl)).color(DIM));
            } else {
                let mut row = self.win.presets_pane.row.min(keys.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    ui.label(W_LAYER.get(vl));
                    egui::ComboBox::from_id_salt("presets-layer")
                        .selected_text(keys[row].as_str())
                        .show_ui(ui, |ui| {
                            for (i, key) in keys.iter().enumerate() {
                                ui.selectable_value(&mut row, i, key.as_str());
                            }
                        });
                });
                self.win.presets_pane.row = row;
                let state = self.win.link_state(row);
                let given = self.win.preset_of_row(row).unwrap_or_default();
                let colour = if state == LinkState::Changed {
                    DANGER
                } else {
                    DIM
                };
                ui.label(
                    RichText::new(format!(
                        "{}: {} {}",
                        W_STATE.get(vl),
                        state_word(state).get(vl),
                        given
                    ))
                    .color(colour),
                );
                let has_preset = !list.is_empty();
                ui.horizontal_wrapped(|ui| {
                    let copy = ui
                        .add_enabled_ui(has_preset, |ui| {
                            panel_button(ui, Glyph::Stock, Tint::Amber, W_COPY.get(vl))
                        })
                        .inner;
                    if copy {
                        self.win.preset_give(row, false);
                    }
                    let link = ui
                        .add_enabled_ui(has_preset, |ui| {
                            panel_button(ui, Glyph::Link, Tint::Violet, W_LINK.get(vl))
                        })
                        .inner;
                    if link {
                        self.win.preset_give(row, true);
                    }
                    let cut = ui
                        .add_enabled_ui(
                            state == LinkState::Linked || state == LinkState::Changed,
                            |ui| panel_button(ui, Glyph::Frame, Tint::Plain, W_UNLINK.get(vl)),
                        )
                        .inner;
                    if cut {
                        self.win.preset_unlink(row);
                    }
                    if panel_button(ui, Glyph::Compute, Tint::Green, W_APPLY_LINKS.get(vl)) {
                        self.win.presets_apply_links();
                    }
                });
                ui.separator();
                // a preset made from the layer
                ui.horizontal_wrapped(|ui| {
                    ui.label(W_NAME.get(vl));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.win.presets_pane.new_name)
                            .desired_width(120.0),
                    );
                    ui.label(W_MATERIAL.get(vl));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.win.presets_pane.new_material)
                            .desired_width(140.0),
                    );
                    if panel_button(ui, Glyph::Preset, Tint::Green, W_MAKE.get(vl)) {
                        self.win.preset_from_row(row);
                    }
                });
            }
            // what the last action said, and what the book holds
            let pane = &self.win.presets_pane;
            let colour = if pane.refused { DANGER } else { DIM };
            for note in &pane.notes {
                ui.label(RichText::new(note.as_str()).color(colour).small());
            }
            for line in pane.book.describe(lang) {
                ui.label(RichText::new(line).small());
            }
        });
    }

    fn live_body(&mut self, ui: &mut egui::Ui) {
        let vl = view_lang(self.win.lang);
        let lang = self.win.lang;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(W_NOT_SENT.get(vl)).color(DIM).small());
            let may_raise = self.win.live_may_raise();
            ui.label(
                RichText::new(if may_raise {
                    W_MAY_RAISE.get(vl)
                } else {
                    W_ONLY_LOWERS.get(vl)
                })
                .small(),
            );
            ui.separator();
            // what is adjusted
            let targets = self.win.live_targets();
            let mut row = self.win.live_pane.row.min(targets.len().saturating_sub(1));
            ui.horizontal_wrapped(|ui| {
                ui.label(W_TARGET.get(vl));
                let shown = match targets.get(row) {
                    Some(k) if !k.is_empty() => k.as_str(),
                    _ => W_ENGRAVING.get(vl),
                };
                egui::ComboBox::from_id_salt("live-target")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (i, key) in targets.iter().enumerate() {
                            let name = if key.is_empty() {
                                W_ENGRAVING.get(vl)
                            } else {
                                key.as_str()
                            };
                            ui.selectable_value(&mut row, i, name);
                        }
                    });
            });
            self.win.live_pane.row = row;
            match self.win.live_programmed() {
                Ok((power, speed)) => {
                    ui.label(format!(
                        "{}: {power} %, {speed} mm/min",
                        W_PROGRAM_HAS.get(vl)
                    ));
                }
                Err(e) => {
                    ui.label(RichText::new(e).color(DANGER));
                }
            }
            // what is asked
            for (label, quick, power) in [
                (W_ASKED_POWER, [90, 75, 50], true),
                (W_ASKED_SPEED, [90, 75, 50], false),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(label.get(vl));
                    let text = if power {
                        &mut self.win.live_pane.power_text
                    } else {
                        &mut self.win.live_pane.speed_text
                    };
                    ui.add(egui::TextEdit::singleline(&mut *text).desired_width(60.0));
                    for percent in quick {
                        if ui.small_button(format!("{percent} %")).clicked() {
                            *text = percent.to_string();
                        }
                    }
                    if ui.small_button("100 %").clicked() {
                        *text = "100".to_string();
                    }
                });
            }
            ui.separator();
            // what the limits make of it
            let view = self.win.live_view();
            let mut can_write = false;
            let mut can_send = false;
            match &view {
                Err(e) => {
                    ui.label(RichText::new(e.as_str()).color(DANGER));
                }
                Ok(v) => {
                    for (label, result) in [(W_POWER, &v.power), (W_SPEED, &v.speed)] {
                        match result {
                            Ok(a) => {
                                ui.label(format!(
                                    "{}: {:.3} ({:.1} %)",
                                    label.get(vl),
                                    a.value,
                                    a.applied_percent
                                ));
                                if let Some(w) = a.warning(lang) {
                                    ui.label(RichText::new(w).color(DIM).small());
                                }
                            }
                            Err(e) => {
                                ui.label(RichText::new(e.as_str()).color(DANGER));
                            }
                        }
                    }
                    can_write = v.is_ok();
                    can_send = v.is_ok() && self.win.server_active();
                    if v.needs_confirmation_to_send() {
                        let warn = if v.raises() {
                            W_RAISE_WARN
                        } else {
                            W_SLOW_WARN
                        };
                        ui.label(RichText::new(warn.get(vl)).color(DANGER).strong());
                        let (confirm, confirmed) = confirm_words(v.raises());
                        if self.win.live_confirmed() {
                            ui.label(RichText::new(confirmed.get(vl)).color(OK));
                        } else {
                            can_send = false;
                            can_write = can_write && !v.raises();
                            if panel_button(ui, Glyph::Frame, Tint::Amber, confirm.get(vl)) {
                                self.win.live_confirm();
                            }
                        }
                    }
                }
            }
            let write = ui
                .add_enabled_ui(can_write, |ui| {
                    panel_button(ui, Glyph::Live, Tint::Amber, W_WRITE_LIVE.get(vl))
                })
                .inner;
            if write {
                self.win.live_apply();
            }
            let send = ui
                .add_enabled_ui(can_send, |ui| {
                    panel_button(ui, Glyph::Live, Tint::Amber, W_SEND_LIVE.get(vl))
                })
                .inner;
            if send {
                self.win.live_send();
            }
            if let Some(note) = &self.win.live_pane.note {
                ui.label(RichText::new(note.as_str()).color(DANGER).small());
            }
            match self.win.live_answer() {
                Some(Ok(said)) => {
                    ui.label(RichText::new(said).color(OK).small());
                }
                Some(Err(why)) => {
                    ui.label(RichText::new(why).color(DANGER).small());
                }
                None => {}
            }
        });
    }

    fn journal_body(&mut self, ui: &mut egui::Ui) {
        let vl = view_lang(self.win.lang);
        let lang = self.win.lang;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new(journal::Word::Reminder.text(lang))
                    .color(DIM)
                    .small(),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(W_FILE.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.journal_pane.file_text)
                        .desired_width(300.0),
                );
                let named = !self.win.journal_pane.file_text.trim().is_empty();
                let load = ui
                    .add_enabled_ui(named, |ui| {
                        panel_button(ui, Glyph::OpenFile, Tint::Amber, W_LOAD.get(vl))
                    })
                    .inner;
                if load {
                    self.win.journal_load();
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(W_MATERIAL.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.journal_pane.material)
                        .desired_width(110.0),
                );
                ui.label(W_WHO.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.journal_pane.who).desired_width(90.0),
                );
                ui.label(W_NOTE.get(vl));
                ui.add(
                    egui::TextEdit::singleline(&mut self.win.journal_pane.note)
                        .desired_width(160.0),
                );
            });
            let ready = self.win.done.is_some() && !self.win.stale;
            let named = !self.win.journal_pane.file_text.trim().is_empty();
            let add = ui
                .add_enabled_ui(ready && named, |ui| {
                    panel_button(ui, Glyph::Journal, Tint::Violet, W_ADD_LINE.get(vl))
                })
                .inner;
            if add {
                self.win.journal_add();
            }
            if self.win.done.is_some() {
                let word = if self.win.journal_has_program() {
                    journal::Word::Found
                } else {
                    journal::Word::Missing
                };
                ui.label(RichText::new(word.text(lang)).color(DIM).small());
            }
            if let Some(message) = &self.win.journal_pane.message {
                let colour = if self.win.journal_pane.refused {
                    DANGER
                } else {
                    OK
                };
                ui.label(RichText::new(message.as_str()).color(colour));
            }
            ui.separator();
            if self.win.journal_pane.entries.is_empty() {
                ui.label(RichText::new(journal::Word::Empty.text(lang)).color(DIM));
            } else {
                egui::Grid::new("journal-list")
                    .striped(true)
                    .show(ui, |ui| {
                        for head in [W_TIME, W_RESULT, W_PROGRAM, W_MATERIAL, W_WHO, W_NOTE] {
                            ui.label(RichText::new(head.get(vl)).strong());
                        }
                        ui.end_row();
                        for e in self.win.journal_pane.entries.iter().rev() {
                            let verdict = if e.passed {
                                journal::Word::Passed
                            } else {
                                journal::Word::Failed
                            };
                            ui.label(e.time.as_str());
                            ui.label(verdict.text(lang));
                            ui.label(e.program.as_str());
                            ui.label(e.material.as_str());
                            ui.label(e.who.as_str());
                            ui.label(e.note.as_str());
                            ui.end_row();
                        }
                    });
            }
        });
    }
}

// the titles of the windows
const T_PRESETS: Word = Text8([
    "Presets linked to the layers",
    "Preajustes enlazados a las capas",
    "Preset collegati ai livelli",
    "Mit den Ebenen verknüpfte Voreinstellungen",
    "Préréglages liés aux calques",
    "Predefinições ligadas às camadas",
    "与图层关联的预设",
    "レイヤーに連動するプリセット",
]);
const T_LIVE: Word = Text8([
    "Live adjustment of power and speed",
    "Ajuste en vivo de potencia y velocidad",
    "Regolazione in diretta di potenza e velocità",
    "Live-Anpassung von Leistung und Geschwindigkeit",
    "Réglage direct de la puissance et de la vitesse",
    "Ajuste em direto da potência e da velocidade",
    "功率与速度的实时调整",
    "出力と速度のライブ調整",
]);
const T_JOURNAL: Word = Text8([
    "Job log",
    "Diario de trabajos",
    "Registro dei lavori",
    "Auftragsbuch",
    "Journal des travaux",
    "Diário de trabalhos",
    "作业日志",
    "ジョブの記録",
]);

const T_NEST: Word = Text8([
    "Nest the parts",
    "Anidar las piezas",
    "Disponi i pezzi",
    "Teile verschachteln",
    "Imbriquer les pièces",
    "Aninhar as peças",
    "零件排料",
    "部品のネスト",
]);

// the words of the windows
const W_NEST_NO_DRAWING: Word = Text8([
    "Open a drawing (SVG, DXF or a project) to lay its parts out.",
    "Abre un dibujo (SVG, DXF o un proyecto) para colocar sus piezas.",
    "Apri un disegno (SVG, DXF o un progetto) per disporne i pezzi.",
    "Öffne eine Zeichnung (SVG, DXF oder ein Projekt), um ihre Teile anzuordnen.",
    "Ouvrez un dessin (SVG, DXF ou un projet) pour en placer les pièces.",
    "Abra um desenho (SVG, DXF ou um projeto) para dispor as suas peças.",
    "请先打开图纸（SVG、DXF 或项目）再排料。",
    "部品を配置するには図面（SVG、DXF、プロジェクト）を開いてください。",
]);
const W_SHEET: Word = Text8([
    "Sheet", "Plancha", "Foglio", "Platte", "Plaque", "Chapa", "板材", "板材",
]);
const W_GAP: Word = Text8([
    "Gap",
    "Separación",
    "Distanza",
    "Abstand",
    "Écart",
    "Afastamento",
    "间距",
    "間隔",
]);
const W_MARGIN: Word = Text8([
    "Margin", "Margen", "Margine", "Rand", "Marge", "Margem", "边距", "余白",
]);
const W_QUARTER: Word = Text8([
    "Parts may be turned a quarter turn",
    "Las piezas pueden girar un cuarto de vuelta",
    "I pezzi possono ruotare di un quarto di giro",
    "Teile dürfen um eine Vierteldrehung gedreht werden",
    "Les pièces peuvent pivoter d'un quart de tour",
    "As peças podem rodar um quarto de volta",
    "零件可旋转 90 度",
    "部品を90度回転してよい",
]);
const W_BY_SHAPE: Word = Text8([
    "By outlines, not by boxes",
    "Por contornos, no por cajas",
    "Per contorni, non per riquadri",
    "Nach Konturen, nicht nach Rahmen",
    "Par contours, pas par boîtes",
    "Por contornos, não por caixas",
    "按外形排料，而非按外框",
    "外枠ではなく輪郭で配置",
]);
const W_IN_HOLES: Word = Text8([
    "Put small parts into the holes of larger ones",
    "Meter las piezas pequeñas en los agujeros de las grandes",
    "Mettere i pezzi piccoli nei fori di quelli grandi",
    "Kleine Teile in die Löcher großer Teile legen",
    "Placer les petites pièces dans les trous des grandes",
    "Colocar as peças pequenas nos furos das grandes",
    "将小零件放入大零件的孔内",
    "小さい部品を大きい部品の穴に入れる",
]);
const W_NEST_KERF: Word = Text8([
    "The gap has to be more than the kerf of every layer, or neighbours cut into each other.",
    "La separación debe ser mayor que el ancho de corte de cada capa, o las vecinas se cortan entre sí.",
    "La distanza deve superare il taglio di ogni livello, o i pezzi vicini si tagliano a vicenda.",
    "Der Abstand muss größer als die Schnittbreite jeder Ebene sein, sonst schneiden sich Nachbarn an.",
    "L'écart doit dépasser la largeur de coupe de chaque calque, sinon les voisines se coupent.",
    "O afastamento tem de ser maior do que a largura de corte de cada camada, ou as vizinhas cortam-se.",
    "间距必须大于每个图层的切缝宽度，否则相邻零件会互相切到。",
    "間隔は各レイヤーの切り幅より大きくしてください。そうしないと隣の部品を切ってしまいます。",
]);
const W_NEST_RUN: Word = Text8([
    "Lay out and write",
    "Colocar y escribir",
    "Disponi e scrivi",
    "Anordnen und schreiben",
    "Placer et écrire",
    "Dispor e escrever",
    "排料并写入",
    "配置して書き出す",
]);
const W_NEST_OPEN: Word = Text8([
    "Open the result",
    "Abrir el resultado",
    "Apri il risultato",
    "Ergebnis öffnen",
    "Ouvrir le résultat",
    "Abrir o resultado",
    "打开结果",
    "結果を開く",
]);
const W_FILE: Word = Text8([
    "File",
    "Archivo",
    "File",
    "Datei",
    "Fichier",
    "Ficheiro",
    "文件",
    "ファイル",
]);
const W_LOAD: Word = Text8([
    "Load", "Cargar", "Carica", "Laden", "Charger", "Carregar", "加载", "読込",
]);
const W_SAVE: Word = Text8([
    "Save",
    "Guardar",
    "Salva",
    "Speichern",
    "Enregistrer",
    "Guardar",
    "保存",
    "保存",
]);
const W_NAME: Word = Text8([
    "Name", "Nombre", "Nome", "Name", "Nom", "Nome", "名称", "名前",
]);
const W_MATERIAL: Word = Text8([
    "Material",
    "Material",
    "Materiale",
    "Material",
    "Matériau",
    "Material",
    "材料",
    "素材",
]);
const W_POWER: Word = Text8([
    "Power %",
    "Potencia %",
    "Potenza %",
    "Leistung %",
    "Puissance %",
    "Potência %",
    "功率 %",
    "出力 %",
]);
const W_SPEED: Word = Text8([
    "Speed mm/min",
    "Velocidad mm/min",
    "Velocità mm/min",
    "Geschwindigkeit mm/min",
    "Vitesse mm/min",
    "Velocidade mm/min",
    "速度 mm/min",
    "速度 mm/min",
]);
const W_PASSES: Word = Text8([
    "Passes",
    "Pasadas",
    "Passate",
    "Durchgänge",
    "Passes",
    "Passagens",
    "次数",
    "回数",
]);
const W_TRIED: Word = Text8([
    "Tried",
    "Probado",
    "Provato",
    "Erprobt",
    "Essayé",
    "Testado",
    "已试用",
    "試験済み",
]);
const W_YES: Word = Text8(["yes", "sí", "sì", "ja", "oui", "sim", "是", "はい"]);
const W_NO: Word = Text8(["no", "no", "no", "nein", "non", "não", "否", "いいえ"]);
const W_NO_PRESETS: Word = Text8([
    "The book has no preset yet: load a file or make one from a layer.",
    "El libro aún no tiene preajustes: cargue un archivo o cree uno desde una capa.",
    "Il libro non ha ancora preset: carica un file o creane uno da un livello.",
    "Das Buch hat noch keine Voreinstellung: eine Datei laden oder eine aus einer Ebene erstellen.",
    "Le livre n'a pas encore de préréglage : chargez un fichier ou créez-en un depuis un calque.",
    "O livro ainda não tem predefinições: carregue um ficheiro ou crie uma a partir de uma camada.",
    "预设簿中还没有预设:请加载文件,或从图层创建一个。",
    "まだプリセットがありません。ファイルを読み込むか、レイヤーから作成してください。",
]);
const W_NO_LAYERS: Word = Text8([
    "There are no layers: open a drawing first.",
    "No hay capas: abra antes un dibujo.",
    "Non ci sono livelli: apri prima un disegno.",
    "Es gibt keine Ebenen: zuerst eine Zeichnung öffnen.",
    "Il n'y a pas de calques : ouvrez d'abord un dessin.",
    "Não há camadas: abra primeiro um desenho.",
    "没有图层:请先打开图纸。",
    "レイヤーがありません。先に図面を開いてください。",
]);
const W_CHANGE: Word = Text8([
    "Change the preset and its linked layers",
    "Cambiar el preajuste y sus capas enlazadas",
    "Cambia il preset e i livelli collegati",
    "Voreinstellung und verknüpfte Ebenen ändern",
    "Changer le préréglage et ses calques liés",
    "Alterar a predefinição e as camadas ligadas",
    "修改预设及其关联图层",
    "プリセットと連動レイヤーを変更",
]);
const W_LAYER: Word = Text8([
    "Layer",
    "Capa",
    "Livello",
    "Ebene",
    "Calque",
    "Camada",
    "图层",
    "レイヤー",
]);
const W_STATE: Word = Text8([
    "Layer state",
    "Estado de la capa",
    "Stato del livello",
    "Zustand der Ebene",
    "État du calque",
    "Estado da camada",
    "图层状态",
    "レイヤーの状態",
]);
const W_FREE: Word = Text8([
    "no preset",
    "sin preajuste",
    "senza preset",
    "ohne Voreinstellung",
    "sans préréglage",
    "sem predefinição",
    "无预设",
    "プリセットなし",
]);
const W_COPIED: Word = Text8([
    "copy of",
    "copia de",
    "copia di",
    "Kopie von",
    "copie de",
    "cópia de",
    "复制自",
    "コピー元:",
]);
const W_LINKED: Word = Text8([
    "linked to",
    "enlazada a",
    "collegato a",
    "verknüpft mit",
    "liée à",
    "ligada a",
    "关联到",
    "連動:",
]);
const W_CHANGED: Word = Text8([
    "linked to, changed by hand since",
    "enlazada a, cambiada a mano desde entonces",
    "collegato a, modificato a mano da allora",
    "verknüpft mit, seitdem von Hand geändert",
    "liée à, modifiée à la main depuis",
    "ligada a, alterada à mão desde então",
    "关联到,之后被手动修改",
    "連動:その後手で変更",
]);
const W_COPY: Word = Text8([
    "Copy to the layer",
    "Copiar a la capa",
    "Copia nel livello",
    "In die Ebene kopieren",
    "Copier dans le calque",
    "Copiar para a camada",
    "复制到图层",
    "レイヤーにコピー",
]);
const W_LINK: Word = Text8([
    "Link to the layer",
    "Enlazar a la capa",
    "Collega al livello",
    "Mit der Ebene verknüpfen",
    "Lier au calque",
    "Ligar à camada",
    "关联到图层",
    "レイヤーに連動",
]);
const W_UNLINK: Word = Text8([
    "Cut the link",
    "Cortar el enlace",
    "Interrompi il collegamento",
    "Verknüpfung lösen",
    "Couper le lien",
    "Cortar a ligação",
    "断开关联",
    "連動を解除",
]);
const W_APPLY_LINKS: Word = Text8([
    "Update the links",
    "Actualizar los enlaces",
    "Aggiorna i collegamenti",
    "Verknüpfungen aktualisieren",
    "Mettre à jour les liens",
    "Atualizar as ligações",
    "更新关联",
    "連動を更新",
]);
const W_MAKE: Word = Text8([
    "Make a preset from the layer",
    "Crear un preajuste desde la capa",
    "Crea un preset dal livello",
    "Voreinstellung aus der Ebene erstellen",
    "Créer un préréglage depuis le calque",
    "Criar uma predefinição a partir da camada",
    "由图层创建预设",
    "レイヤーからプリセットを作成",
]);

// the live adjustment
const W_NOT_SENT: Word = Text8([
    "\"Write into the layer\" changes the table of layers (work the program out and send it again). \"Send to the running job\" asks the server to change the job that runs now, inside its limits.",
    "«Escribir en la capa» cambia la tabla de capas (calcule el programa y envíelo de nuevo). «Enviar al trabajo en marcha» pide al servidor que cambie el trabajo que corre ahora, dentro de sus límites.",
    "«Scrivi nel livello» modifica la tabella dei livelli (ricalcola il programma e invialo di nuovo). «Invia al lavoro in corso» chiede al server di modificare il lavoro in esecuzione, entro i suoi limiti.",
    "„In die Ebene schreiben“ ändert die Ebenentabelle (Programm neu berechnen und erneut senden). „An den laufenden Auftrag senden“ bittet den Server, den laufenden Auftrag innerhalb seiner Grenzen zu ändern.",
    "« Écrire dans le calque » modifie la table des calques (recalculez le programme et renvoyez-le). « Envoyer au travail en cours » demande au serveur de modifier le travail qui tourne, dans ses limites.",
    "«Escrever na camada» altera a tabela de camadas (calcule o programa e envie-o de novo). «Enviar ao trabalho em curso» pede ao servidor que altere o trabalho que corre agora, dentro dos seus limites.",
    "“写入图层”会修改图层表(请重新计算程序并再次发送)。“发送到运行中的作业”会请求服务器在其限制内修改当前正在运行的作业。",
    "「レイヤーに書き込む」はレイヤー表を変更します(プログラムを再計算して送り直してください)。「実行中のジョブに送る」は、サーバーに上限の範囲内で現在のジョブを変更するよう依頼します。",
]);
const W_SEND_LIVE: Word = Text8([
    "Send to the running job",
    "Enviar al trabajo en marcha",
    "Invia al lavoro in corso",
    "An den laufenden Auftrag senden",
    "Envoyer au travail en cours",
    "Enviar ao trabalho em curso",
    "发送到运行中的作业",
    "実行中のジョブに送る",
]);
const W_SLOW_WARN: Word = Text8([
    "This slows the head: a slower head burns more.",
    "Esto frena el cabezal: un cabezal más lento quema más.",
    "Questo rallenta la testa: una testa più lenta brucia di più.",
    "Das verlangsamt den Kopf: ein langsamerer Kopf brennt mehr.",
    "Cela ralentit la tête : une tête plus lente brûle davantage.",
    "Isto abranda a cabeça: uma cabeça mais lenta queima mais.",
    "这会使激光头变慢:越慢烧得越多。",
    "ヘッドが遅くなります。遅いほど多く焼けます。",
]);
const W_ONLY_LOWERS: Word = Text8([
    "The settings only let this lower a value: the range of [live] ends at 100 %.",
    "Los ajustes solo permiten bajar un valor: el rango de [live] acaba en 100 %.",
    "Le impostazioni permettono solo di abbassare un valore: l'intervallo di [live] termina al 100 %.",
    "Die Einstellungen erlauben nur, einen Wert zu senken: der Bereich von [live] endet bei 100 %.",
    "Les réglages ne permettent que de baisser une valeur : la plage de [live] s'arrête à 100 %.",
    "As definições só permitem baixar um valor: o intervalo de [live] termina em 100 %.",
    "设置只允许降低数值:[live] 的范围止于 100 %。",
    "設定では値を下げることしかできません。[live] の範囲は 100 % までです。",
]);
const W_MAY_RAISE: Word = Text8([
    "The settings let this raise a value (the range of [live] goes over 100 %), after a confirmation and never over the limits of the machine or of the server.",
    "Los ajustes permiten subir un valor (el rango de [live] pasa de 100 %), con confirmación y nunca por encima de los límites de la máquina o del servidor.",
    "Le impostazioni permettono di alzare un valore (l'intervallo di [live] supera il 100 %), con conferma e mai oltre i limiti della macchina o del server.",
    "Die Einstellungen erlauben, einen Wert zu erhöhen (der Bereich von [live] liegt über 100 %), nach einer Bestätigung und nie über den Grenzen der Maschine oder des Servers.",
    "Les réglages permettent d'augmenter une valeur (la plage de [live] dépasse 100 %), avec confirmation et jamais au-delà des limites de la machine ou du serveur.",
    "As definições permitem subir um valor (o intervalo de [live] passa de 100 %), com confirmação e nunca acima dos limites da máquina ou do servidor.",
    "设置允许提高数值([live] 的范围超过 100 %),需要确认,且绝不超过机器或服务器的上限。",
    "設定で値を上げられます([live] の範囲が 100 % を超えています)。確認が必要で、機械やサーバーの上限は超えません。",
]);
const W_TARGET: Word = Text8([
    "What is adjusted",
    "Qué se ajusta",
    "Cosa si regola",
    "Was angepasst wird",
    "Ce qui est réglé",
    "O que se ajusta",
    "调整对象",
    "調整の対象",
]);
const W_ENGRAVING: Word = Text8([
    "the engraving of the picture",
    "el grabado de la imagen",
    "l'incisione dell'immagine",
    "die Gravur des Bildes",
    "la gravure de l'image",
    "a gravação da imagem",
    "图片雕刻",
    "画像の彫刻",
]);
const W_PROGRAM_HAS: Word = Text8([
    "The program has",
    "El programa tiene",
    "Il programma ha",
    "Das Programm hat",
    "Le programme a",
    "O programa tem",
    "程序当前值",
    "プログラムの値",
]);
const W_ASKED_POWER: Word = Text8([
    "Power, % of what the program has",
    "Potencia, % de la del programa",
    "Potenza, % di quella del programma",
    "Leistung, % des Programmwerts",
    "Puissance, % de celle du programme",
    "Potência, % da do programa",
    "功率,占程序值的 %",
    "出力(プログラム値の %)",
]);
const W_ASKED_SPEED: Word = Text8([
    "Speed, % of what the program has",
    "Velocidad, % de la del programa",
    "Velocità, % di quella del programma",
    "Geschwindigkeit, % des Programmwerts",
    "Vitesse, % de celle du programme",
    "Velocidade, % da do programa",
    "速度,占程序值的 %",
    "速度(プログラム値の %)",
]);
const W_RAISE_WARN: Word = Text8([
    "This raises the value over what the program has.",
    "Esto sube el valor por encima del que tiene el programa.",
    "Questo alza il valore oltre quello del programma.",
    "Das erhöht den Wert über den des Programms.",
    "Cela augmente la valeur au-delà de celle du programme.",
    "Isto sobe o valor acima do que o programa tem.",
    "这会使数值高于程序当前值。",
    "プログラムの値より高くなります。",
]);
const W_CONFIRM_RAISE: Word = Text8([
    "I confirm the raise",
    "Confirmo la subida",
    "Confermo l'aumento",
    "Ich bestätige die Erhöhung",
    "Je confirme l'augmentation",
    "Confirmo o aumento",
    "确认提高",
    "引き上げを確認",
]);
const W_CONFIRMED: Word = Text8([
    "Raise confirmed for these percents.",
    "Subida confirmada para estos porcentajes.",
    "Aumento confermato per queste percentuali.",
    "Erhöhung für diese Prozente bestätigt.",
    "Augmentation confirmée pour ces pourcentages.",
    "Aumento confirmado para estas percentagens.",
    "已确认这些百分比的提高。",
    "この割合での引き上げを確認済み。",
]);
/// The button and the note of the confirmation: they say what is being confirmed, more power or less speed.
fn confirm_words(raises: bool) -> (Word, Word) {
    if raises {
        (W_CONFIRM_RAISE, W_CONFIRMED)
    } else {
        (W_CONFIRM_SLOW, W_CONFIRMED_SLOW)
    }
}

const W_CONFIRM_SLOW: Word = Text8([
    "I confirm the slower head",
    "Confirmo el cabezal más lento",
    "Confermo la testa più lenta",
    "Ich bestätige den langsameren Kopf",
    "Je confirme la tête plus lente",
    "Confirmo a cabeça mais lenta",
    "确认降低速度",
    "ヘッドの減速を確認",
]);
const W_CONFIRMED_SLOW: Word = Text8([
    "Slower head confirmed for these percents.",
    "Cabezal más lento confirmado para estos porcentajes.",
    "Testa più lenta confermata per queste percentuali.",
    "Langsamerer Kopf für diese Prozente bestätigt.",
    "Tête plus lente confirmée pour ces pourcentages.",
    "Cabeça mais lenta confirmada para estas percentagens.",
    "已确认这些百分比下的降速。",
    "この割合での減速を確認済み。",
]);
const W_WRITE_LIVE: Word = Text8([
    "Write into the layer",
    "Escribir en la capa",
    "Scrivi nel livello",
    "In die Ebene schreiben",
    "Écrire dans le calque",
    "Escrever na camada",
    "写入图层",
    "レイヤーに書き込む",
]);

// the journal
const W_WHO: Word = Text8([
    "Person",
    "Persona",
    "Persona",
    "Person",
    "Personne",
    "Pessoa",
    "人员",
    "担当者",
]);
const W_NOTE: Word = Text8([
    "Note", "Nota", "Nota", "Notiz", "Note", "Nota", "备注", "メモ",
]);
const W_ADD_LINE: Word = Text8([
    "Note the program",
    "Anotar el programa",
    "Annota il programma",
    "Programm vermerken",
    "Noter le programme",
    "Anotar o programa",
    "记录该程序",
    "プログラムを記録",
]);
const W_TIME: Word = Text8([
    "Time (UTC)",
    "Hora (UTC)",
    "Ora (UTC)",
    "Zeit (UTC)",
    "Heure (UTC)",
    "Hora (UTC)",
    "时间 (UTC)",
    "時刻 (UTC)",
]);
const W_RESULT: Word = Text8([
    "Check",
    "Comprobación",
    "Verifica",
    "Prüfung",
    "Contrôle",
    "Verificação",
    "检查",
    "検査",
]);
const W_PROGRAM: Word = Text8([
    "Program",
    "Programa",
    "Programma",
    "Programm",
    "Programme",
    "Programa",
    "程序",
    "プログラム",
]);

// the material tests of the server
const T_TESTS: Word = Text8([
    "Material tests",
    "Pruebas de material",
    "Prove di materiale",
    "Materialtests",
    "Essais de matériau",
    "Ensaios de material",
    "材料测试",
    "材料テスト",
]);
const W_TESTS_ONLY: Word = Text8([
    "Records kept on the server. It is only asked when a button is pressed, and nothing is sent to the laser.",
    "Registros guardados en el servidor. Solo se le pide algo al pulsar un botón, y no se envía nada al láser.",
    "Registrazioni conservate sul server. Viene interrogato solo premendo un pulsante e nulla è inviato al laser.",
    "Auf dem Server gespeicherte Einträge. Er wird nur auf Knopfdruck gefragt, und nichts geht an den Laser.",
    "Enregistrements conservés sur le serveur. Il n'est interrogé qu'au clic sur un bouton et rien n'est envoyé au laser.",
    "Registos guardados no servidor. Só é consultado quando se prime um botão e nada é enviado ao laser.",
    "保存在服务器上的记录。只有按下按钮时才向服务器请求,且不会向激光机发送任何内容。",
    "サーバーに保存された記録です。ボタンを押したときだけ問い合わせ、レーザーには何も送りません。",
]);
const W_READ: Word = Text8([
    "Read from the server",
    "Leer del servidor",
    "Leggi dal server",
    "Vom Server lesen",
    "Lire sur le serveur",
    "Ler do servidor",
    "从服务器读取",
    "サーバーから読み込む",
]);
const W_WAITING: Word = Text8([
    "Waiting for the server...",
    "Esperando al servidor...",
    "In attesa del server...",
    "Warten auf den Server...",
    "En attente du serveur...",
    "A aguardar o servidor...",
    "正在等待服务器……",
    "サーバーの応答待ち…",
]);
const W_NO_TESTS: Word = Text8([
    "No test to show: read the list from the server.",
    "No hay pruebas que mostrar: lea la lista del servidor.",
    "Nessuna prova da mostrare: leggere l'elenco dal server.",
    "Kein Test anzuzeigen: die Liste vom Server lesen.",
    "Aucun essai à afficher : lisez la liste sur le serveur.",
    "Não há ensaios para mostrar: leia a lista do servidor.",
    "没有可显示的测试:请从服务器读取列表。",
    "表示するテストがありません。サーバーから一覧を読み込んでください。",
]);
const W_KIND: Word = Text8([
    "Kind", "Tipo", "Tipo", "Art", "Type", "Tipo", "类型", "種類",
]);
const KIND_WORDS: [Word; 4] = [
    Text8([
        "power and speed",
        "potencia y velocidad",
        "potenza e velocità",
        "Leistung und Geschwindigkeit",
        "puissance et vitesse",
        "potência e velocidade",
        "功率与速度",
        "出力と速度",
    ]),
    Text8([
        "line interval",
        "intervalo de líneas",
        "intervallo tra le linee",
        "Linienabstand",
        "intervalle des lignes",
        "intervalo entre linhas",
        "线间距",
        "線間隔",
    ]),
    Text8([
        "kerf",
        "ancho del haz",
        "larghezza del taglio",
        "Schnittfuge",
        "trait de coupe",
        "largura do corte",
        "切缝",
        "切りしろ",
    ]),
    Text8([
        "cut", "corte", "taglio", "Schnitt", "découpe", "corte", "切割", "切断",
    ]),
];
const W_THICKNESS: Word = Text8([
    "Thickness mm",
    "Grosor mm",
    "Spessore mm",
    "Dicke mm",
    "Épaisseur mm",
    "Espessura mm",
    "厚度 mm",
    "厚さ mm",
]);
const W_INTERVAL: Word = Text8([
    "Interval mm",
    "Intervalo mm",
    "Intervallo mm",
    "Abstand mm",
    "Intervalle mm",
    "Intervalo mm",
    "间距 mm",
    "間隔 mm",
]);
const W_KERF: Word = Text8([
    "Kerf mm",
    "Ancho del haz mm",
    "Taglio mm",
    "Schnittfuge mm",
    "Trait de coupe mm",
    "Largura do corte mm",
    "切缝 mm",
    "切りしろ mm",
]);
const W_MACHINE: Word = Text8([
    "Machine", "Máquina", "Macchina", "Maschine", "Machine", "Máquina", "机器", "機械",
]);
const W_BY: Word = Text8([
    "Kept by",
    "Guardada por",
    "Salvata da",
    "Gespeichert von",
    "Enregistré par",
    "Guardado por",
    "保存者",
    "保存した人",
]);
const W_NEW_TEST: Word = Text8([
    "New result of a test",
    "Nuevo resultado de una prueba",
    "Nuovo risultato di una prova",
    "Neues Testergebnis",
    "Nouveau résultat d'essai",
    "Novo resultado de um ensaio",
    "新的测试结果",
    "新しいテスト結果",
]);
const W_ADD_TEST: Word = Text8([
    "Keep on the server",
    "Guardar en el servidor",
    "Salva sul server",
    "Auf dem Server speichern",
    "Conserver sur le serveur",
    "Guardar no servidor",
    "保存到服务器",
    "サーバーに保存",
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slower_head_is_not_confirmed_as_a_raise() {
        let (raise, raised) = confirm_words(true);
        let (slow, slowed) = confirm_words(false);
        assert_eq!(raise.0[0], "I confirm the raise");
        assert_eq!(slow.0[0], "I confirm the slower head");
        let asked = slow.0.iter().zip(raise.0.iter());
        for (a, b) in asked.chain(slowed.0.iter().zip(raised.0.iter())) {
            assert_ne!(a, b);
        }
    }

    const ALL_WORDS: &[Word] = &[
        T_TESTS,
        W_TESTS_ONLY,
        W_READ,
        W_WAITING,
        W_NO_TESTS,
        W_KIND,
        KIND_WORDS[0],
        KIND_WORDS[1],
        KIND_WORDS[2],
        KIND_WORDS[3],
        W_THICKNESS,
        W_INTERVAL,
        W_KERF,
        W_MACHINE,
        W_BY,
        W_NEW_TEST,
        W_ADD_TEST,
        T_PRESETS,
        T_LIVE,
        T_JOURNAL,
        T_NEST,
        W_NEST_NO_DRAWING,
        W_SHEET,
        W_GAP,
        W_MARGIN,
        W_QUARTER,
        W_BY_SHAPE,
        W_IN_HOLES,
        W_NEST_KERF,
        W_NEST_RUN,
        W_NEST_OPEN,
        W_FILE,
        W_LOAD,
        W_SAVE,
        W_NAME,
        W_MATERIAL,
        W_POWER,
        W_SPEED,
        W_PASSES,
        W_TRIED,
        W_YES,
        W_NO,
        W_NO_PRESETS,
        W_NO_LAYERS,
        W_CHANGE,
        W_LAYER,
        W_STATE,
        W_FREE,
        W_COPIED,
        W_LINKED,
        W_CHANGED,
        W_COPY,
        W_LINK,
        W_UNLINK,
        W_APPLY_LINKS,
        W_MAKE,
        W_NOT_SENT,
        W_SEND_LIVE,
        W_SLOW_WARN,
        W_ONLY_LOWERS,
        W_MAY_RAISE,
        W_TARGET,
        W_ENGRAVING,
        W_PROGRAM_HAS,
        W_ASKED_POWER,
        W_ASKED_SPEED,
        W_RAISE_WARN,
        W_CONFIRM_RAISE,
        W_CONFIRMED,
        W_CONFIRM_SLOW,
        W_CONFIRMED_SLOW,
        W_WRITE_LIVE,
        W_WHO,
        W_NOTE,
        W_ADD_LINE,
        W_TIME,
        W_RESULT,
        W_PROGRAM,
    ];

    #[test]
    fn every_word_of_the_three_windows_is_in_the_eight_languages() {
        for word in ALL_WORDS {
            for text in word.0 {
                assert!(!text.trim().is_empty(), "{word:?}");
            }
        }
        assert_eq!(crate::lang::fill("a {0} b", &["x"]), "a x b");
    }

    #[test]
    fn every_tool_opens_its_own_window_and_only_that_one() {
        for tool in [
            Tool::Presets,
            Tool::Live,
            Tool::Journal,
            Tool::Nest,
            Tool::MaterialTests,
        ] {
            let mut t = Tools::default();
            t.open(tool);
            let open = [t.presets, t.live, t.journal, t.nest, t.tests];
            assert_eq!(open.iter().filter(|o| **o).count(), 1, "{tool:?}");
        }
    }

    #[test]
    fn every_state_of_a_layer_has_its_words() {
        for state in [
            LinkState::Free,
            LinkState::Copy,
            LinkState::Linked,
            LinkState::Changed,
        ] {
            for text in state_word(state).0 {
                assert!(!text.trim().is_empty(), "{state:?}");
            }
        }
    }
}
